// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The reply-bearing bridge between the API's threads and the window's one
//! live editing session.
//!
//! The window's session may only be touched on the event-loop thread. An
//! API caller asks the bridge; the event loop drains it with [`poll`] and
//! answers; the caller waits for the answer with a deadline. Nothing here
//! creates a second session, and nothing here flushes what the person is in
//! the middle of typing.
//!
//! Two queues keep control alive when data is full: a `cancel` or `revoke`
//! is admitted while every data slot is taken, so a stuck preparation can
//! still be stopped. Queues and waiters are bounded; a caller that is gone
//! is dropped, not kept forever.
//!
//! [`poll`]: AuthorityBridge::poll

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use concat_project::authority::{
    AuthorityError, DocumentHandle, PreparedView, Principal, Receipt, RevokeOutcome, ScopedView,
    Submission,
};

/// What the API asks the window to do.
#[derive(Clone, Debug)]
pub enum BridgeRequest {
    /// Bind an authenticated principal to the live document.
    Attach {
        /// The caller.
        principal: Principal,
    },
    /// Read what a handle may reach.
    Read {
        /// The caller's handle.
        handle: DocumentHandle,
    },
    /// Stage a submission against the live document.
    Prepare {
        /// The caller's handle.
        handle: DocumentHandle,
        /// What to prepare.
        submission: Submission,
    },
    /// Atomically install a submission.
    Submit {
        /// The caller's handle.
        handle: DocumentHandle,
        /// What to submit.
        submission: Submission,
    },
    /// Read one own-operation outcome.
    Operation {
        /// The caller's handle.
        handle: DocumentHandle,
        /// The operation.
        operation_id: String,
    },
    /// Stop one operation.
    Cancel {
        /// The caller's handle.
        handle: DocumentHandle,
        /// The operation.
        operation_id: String,
    },
    /// Stop a task's later operations.
    Revoke {
        /// The caller's handle.
        handle: DocumentHandle,
        /// The task grant.
        task_id: String,
    },
    /// Undo one top receipt.
    Undo {
        /// The caller's handle.
        handle: DocumentHandle,
        /// The receipt to undo.
        target: Receipt,
        /// The undo's own operation id.
        operation_id: String,
    },
}

impl BridgeRequest {
    /// Whether it is a control operation that must not starve behind data:
    /// cancelling, revoking and looking up an outcome stay possible while
    /// data work is queued or running.
    pub fn is_control(&self) -> bool {
        matches!(
            self,
            BridgeRequest::Cancel { .. }
                | BridgeRequest::Revoke { .. }
                | BridgeRequest::Operation { .. }
        )
    }
}

/// What the window answers.
#[derive(Clone, Debug, PartialEq)]
pub enum BridgeReply {
    /// An attach succeeded.
    Handle(DocumentHandle),
    /// A scoped read.
    Read(ScopedView),
    /// A preparation.
    Prepared(PreparedView),
    /// A commit or undo.
    Receipt(Receipt),
    /// A cancel's result.
    Cancelled(Option<Receipt>),
    /// An operation lookup.
    Operation(Option<Receipt>),
    /// A revoke's result.
    Revoked(RevokeOutcome),
    /// The person is in the middle of something; nothing was done.
    Busy,
    /// The caller's lane is at its finite limit; nothing was queued.
    Full,
    /// The window or project is gone.
    Closed,
    /// The caller's deadline passed. The operation may still commit; look it
    /// up rather than assuming it did not.
    TimedOut,
    /// The authority refused.
    Refused(AuthorityError),
}

/// Finite bridge resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeLimits {
    /// Data requests in flight.
    pub max_data: usize,
    /// Control requests in flight.
    pub max_control: usize,
    /// How long a caller waits for an answer.
    pub wait: Duration,
}

impl Default for BridgeLimits {
    fn default() -> Self {
        BridgeLimits {
            max_data: 16,
            max_control: 8,
            wait: Duration::from_secs(5),
        }
    }
}

/// Counts what the person has in progress: an inspector gesture, a text
/// preedit, an uncommitted preview echo. While it is nonzero, data requests
/// answer [`BridgeReply::Busy`] and are not served; control requests are.
#[derive(Clone, Default)]
pub struct InteractionGate {
    pending: Arc<AtomicUsize>,
    synced: Arc<AtomicBool>,
}

impl InteractionGate {
    /// Marks an interaction as begun; the guard ends it.
    pub fn begin(&self) -> InteractionGuard {
        self.pending.fetch_add(1, Ordering::SeqCst);
        InteractionGuard {
            pending: Arc::clone(&self.pending),
        }
    }

    /// Whether anything is in progress: a guard held, or the window's
    /// own synced judgement says so.
    pub fn is_pending(&self) -> bool {
        self.synced.load(Ordering::SeqCst) || self.pending.load(Ordering::SeqCst) != 0
    }

    /// Sets the synced half of the gate from a window that judges
    /// pending-ness itself - an inspector commit held, a preview echo
    /// on screen, a gesture in flight - instead of taking and dropping
    /// guards at every site. Guards from [`begin`](Self::begin) count
    /// separately and are untouched.
    pub fn sync(&self, pending: bool) {
        self.synced.store(pending, Ordering::SeqCst);
    }
}

/// Ends one interaction when dropped.
pub struct InteractionGuard {
    pending: Arc<AtomicUsize>,
}

impl Drop for InteractionGuard {
    fn drop(&mut self) {
        self.pending.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Releases a queue slot when its call leaves the bridge, served or not.
struct Slot {
    count: Arc<AtomicUsize>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
    }
}

fn reserve(count: &Arc<AtomicUsize>, cap: usize) -> Option<Slot> {
    let mut taken = count.load(Ordering::SeqCst);
    loop {
        if taken >= cap {
            return None;
        }
        match count.compare_exchange(taken, taken + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => {
                return Some(Slot {
                    count: Arc::clone(count),
                });
            }
            Err(now) => taken = now,
        }
    }
}

/// One waiting call.
struct Call {
    request: BridgeRequest,
    reply: SyncSender<BridgeReply>,
    _slot: Slot,
}

struct Queues {
    data: VecDeque<Call>,
    control: VecDeque<Call>,
}

/// The bridge: one half for the API's threads, one for the window's.
/// Cloning is sharing: both halves reach the same queues.
#[derive(Clone)]
pub struct AuthorityBridge {
    document: String,
    queues: Arc<Mutex<Queues>>,
    data: Arc<AtomicUsize>,
    control: Arc<AtomicUsize>,
    interaction: InteractionGate,
    closed: Arc<AtomicBool>,
    limits: BridgeLimits,
}

impl AuthorityBridge {
    /// A bridge for the living document at `document`, with the given
    /// limits and its own interaction gate.
    pub fn new(document: impl Into<String>, limits: BridgeLimits) -> Self {
        AuthorityBridge {
            document: document.into(),
            queues: Arc::new(Mutex::new(Queues {
                data: VecDeque::new(),
                control: VecDeque::new(),
            })),
            data: Arc::new(AtomicUsize::new(0)),
            control: Arc::new(AtomicUsize::new(0)),
            interaction: InteractionGate::default(),
            closed: Arc::new(AtomicBool::new(false)),
            limits,
        }
    }

    /// The interaction gate the window marks and the bridge reads.
    pub fn interaction(&self) -> InteractionGate {
        self.interaction.clone()
    }

    /// The advertised limits.
    pub fn limits(&self) -> &BridgeLimits {
        &self.limits
    }

    /// The project folder this bridge serves. A request for another path is
    /// not routed here.
    pub fn document_path(&self) -> &str {
        &self.document
    }

    /// Whether the bridge was closed.
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// How many calls wait in (data, control), not yet taken by `poll`.
    pub fn queued(&self) -> (usize, usize) {
        match self.queues.lock() {
            Ok(queues) => (queues.data.len(), queues.control.len()),
            Err(_) => (0, 0),
        }
    }

    /// Asks the window and waits, at most the limit's wait.
    pub fn request(&self, request: BridgeRequest) -> BridgeReply {
        if self.is_closed() {
            return BridgeReply::Closed;
        }
        let (control, cap, count) = if request.is_control() {
            (true, self.limits.max_control, Arc::clone(&self.control))
        } else {
            (false, self.limits.max_data, Arc::clone(&self.data))
        };
        let Some(slot) = reserve(&count, cap) else {
            return BridgeReply::Full;
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        let call = Call {
            request,
            reply: sender,
            _slot: slot,
        };
        {
            let Ok(mut queues) = self.queues.lock() else {
                return BridgeReply::Closed;
            };
            if self.is_closed() {
                return BridgeReply::Closed;
            }
            if control {
                queues.control.push_back(call);
            } else {
                queues.data.push_back(call);
            }
        }
        match receiver.recv_timeout(self.limits.wait) {
            Ok(reply) => reply,
            Err(mpsc::RecvTimeoutError::Timeout) => BridgeReply::TimedOut,
            Err(mpsc::RecvTimeoutError::Disconnected) => BridgeReply::Closed,
        }
    }

    /// Serves queued calls on the window's thread and never blocks on a caller.
    /// Control goes first. A data call while the person is interacting is
    /// answered `Busy` without being served. Returns how many were answered.
    pub fn poll(&self, mut serve: impl FnMut(BridgeRequest) -> BridgeReply) -> usize {
        let mut served = 0;
        loop {
            let call = self.pop_one(true).or_else(|| self.pop_one(false));
            let Some(call) = call else {
                return served;
            };
            served += self.answer(call, &mut serve);
        }
    }

    /// Like [`poll`](Self::poll), data calls only: a caller stuck in one
    /// data serve step holds this lane, never the control lane.
    pub fn poll_data(&self, mut serve: impl FnMut(BridgeRequest) -> BridgeReply) -> usize {
        let mut served = 0;
        while let Some(call) = self.pop_one(false) {
            served += self.answer(call, &mut serve);
        }
        served
    }

    /// Like [`poll`](Self::poll), control calls only.
    pub fn poll_control(&self, mut serve: impl FnMut(BridgeRequest) -> BridgeReply) -> usize {
        let mut served = 0;
        while let Some(call) = self.pop_one(true) {
            served += self.answer(call, &mut serve);
        }
        served
    }

    fn pop_one(&self, control: bool) -> Option<Call> {
        let Ok(mut queues) = self.queues.lock() else {
            return None;
        };
        if control {
            queues.control.pop_front()
        } else {
            queues.data.pop_front()
        }
    }

    fn answer(&self, call: Call, serve: &mut impl FnMut(BridgeRequest) -> BridgeReply) -> usize {
        let reply = if !call.request.is_control() && self.interaction.is_pending() {
            BridgeReply::Busy
        } else {
            serve(call.request)
        };
        // The caller may be gone; that is not the window's problem.
        let _ = call.reply.send(reply);
        1
    }

    /// Ends the bridge: every queued and later call is answered `Closed`.
    /// Used when the window closes or the project changes.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let (data, control) = match self.queues.lock() {
            Ok(mut queues) => (
                std::mem::take(&mut queues.data),
                std::mem::take(&mut queues.control),
            ),
            Err(_) => return,
        };
        for call in control.into_iter().chain(data) {
            let _ = call.reply.send(BridgeReply::Closed);
        }
    }

    /// The project on screen changed: same as closing this document's bridge.
    pub fn switch_project(&self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::authority::{Authority, AuthorityCommand, Intent, IntentKind};

    fn owner_handle() -> DocumentHandle {
        let authority = Authority::new("doc", 1);
        authority.attach(Principal::Owner).expect("owner")
    }

    fn read() -> BridgeRequest {
        BridgeRequest::Read {
            handle: owner_handle(),
        }
    }

    fn revoke() -> BridgeRequest {
        BridgeRequest::Revoke {
            handle: owner_handle(),
            task_id: "t1".to_owned(),
        }
    }

    fn read_reply() -> BridgeReply {
        BridgeReply::Refused(AuthorityError::Unauthorized)
    }

    /// Waits until a call is actually in its queue, not merely counted.
    fn wait_queued(bridge: &AuthorityBridge, control: bool) {
        loop {
            let ready = {
                let queues = bridge.queues.lock().expect("queues");
                if control {
                    !queues.control.is_empty()
                } else {
                    !queues.data.is_empty()
                }
            };
            if ready {
                return;
            }
            std::thread::yield_now();
        }
    }

    #[test]
    fn an_interaction_makes_data_busy_but_not_control() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                wait: Duration::from_secs(1),
                ..BridgeLimits::default()
            },
        );
        let gate = bridge.interaction();
        let guard = gate.begin();
        let served: Arc<Mutex<Vec<bool>>> = Arc::default();
        std::thread::scope(|scope| {
            let call = scope.spawn(|| bridge.request(read()));
            wait_queued(&bridge, false);
            let seen = Arc::clone(&served);
            assert_eq!(
                bridge.poll(move |request| {
                    seen.lock().expect("seen").push(request.is_control());
                    read_reply()
                }),
                1
            );
            assert_eq!(call.join().expect("joins"), BridgeReply::Busy);
        });
        assert!(
            served.lock().expect("seen").is_empty(),
            "the data call was not served"
        );

        // Control still runs while the person interacts.
        std::thread::scope(|scope| {
            let call = scope.spawn(|| bridge.request(revoke()));
            wait_queued(&bridge, true);
            assert_eq!(
                bridge.poll(|request| {
                    assert!(request.is_control());
                    BridgeReply::Cancelled(None)
                }),
                1
            );
            assert_eq!(call.join().expect("joins"), BridgeReply::Cancelled(None));
        });
        drop(guard);
    }

    #[test]
    fn control_is_admitted_when_every_data_slot_is_full() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                max_data: 1,
                max_control: 1,
                wait: Duration::from_millis(20),
            },
        );
        // One data caller waits without a window.
        let data = {
            let bridge = &bridge;
            std::thread::scope(|scope| {
                let call = scope.spawn(|| bridge.request(read()));
                wait_queued(bridge, false);
                // A second data call is refused, not queued.
                assert_eq!(bridge.request(read()), BridgeReply::Full);
                // Control is still admitted.
                let control = scope.spawn(|| bridge.request(revoke()));
                wait_queued(bridge, true);
                let served = bridge.poll(|request| {
                    if request.is_control() {
                        BridgeReply::Cancelled(None)
                    } else {
                        read_reply()
                    }
                });
                assert_eq!(served, 2);
                (call.join().expect("joins"), control.join().expect("joins"))
            })
        };
        assert_eq!(data.1, BridgeReply::Cancelled(None));
        assert_eq!(data.0, read_reply());
    }

    #[test]
    fn closing_the_window_completes_pending_calls() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                max_data: 2,
                ..BridgeLimits::default()
            },
        );
        std::thread::scope(|scope| {
            let first = scope.spawn(|| bridge.request(read()));
            let second = scope.spawn(|| bridge.request(read()));
            wait_queued(&bridge, false);
            wait_queued(&bridge, false);
            bridge.close();
            assert_eq!(first.join().expect("joins"), BridgeReply::Closed);
            assert_eq!(second.join().expect("joins"), BridgeReply::Closed);
        });
        assert_eq!(bridge.request(read()), BridgeReply::Closed);
        assert_eq!(bridge.data.load(Ordering::SeqCst), 0, "slots returned");
    }

    #[test]
    fn switching_project_completes_pending_calls() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                wait: Duration::from_secs(1),
                ..BridgeLimits::default()
            },
        );
        std::thread::scope(|scope| {
            let call = scope.spawn(|| bridge.request(read()));
            wait_queued(&bridge, false);
            bridge.switch_project();
            assert_eq!(call.join().expect("joins"), BridgeReply::Closed);
        });
    }

    #[test]
    fn a_scheduling_failure_is_a_deadline_and_the_slot_is_reclaimed() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                max_data: 1,
                wait: Duration::from_millis(10),
                ..BridgeLimits::default()
            },
        );
        assert_eq!(bridge.request(read()), BridgeReply::TimedOut);
        assert_eq!(bridge.data.load(Ordering::SeqCst), 1, "still queued");
        // The window eventually drains it; the caller is gone but the slot
        // comes back.
        assert_eq!(bridge.poll(|_| read_reply()), 1);
        assert_eq!(bridge.data.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn the_bridge_does_not_flush_or_commit_a_pending_interaction() {
        let bridge = AuthorityBridge::new(
            "doc",
            BridgeLimits {
                wait: Duration::from_secs(1),
                ..BridgeLimits::default()
            },
        );
        let gate = bridge.interaction();
        let _guard = gate.begin();
        let mut commands_seen = 0;
        let call = std::thread::scope(|scope| {
            let call = scope.spawn(|| {
                bridge.request(BridgeRequest::Submit {
                    handle: owner_handle(),
                    submission: Submission {
                        session_epoch: 1,
                        base_revision: 0,
                        operation_id: "1".to_owned(),
                        intent: Intent {
                            kind: IntentKind::Edit,
                            semantic_target: "document".to_owned(),
                            task_id: None,
                            base_revision: 0,
                            commands: vec![AuthorityCommand::SetOpacity {
                                clip_id: "c1".to_owned(),
                                opacity: 0.5,
                            }],
                            dependencies: Vec::new(),
                        },
                        payload_digest: None,
                        prepared: None,
                    },
                })
            });
            wait_queued(&bridge, false);
            bridge.poll(|_| {
                commands_seen += 1;
                BridgeReply::Cancelled(None)
            });
            call.join().expect("joins")
        });
        assert_eq!(call, BridgeReply::Busy);
        assert_eq!(commands_seen, 0, "the command was never run");
    }
}
