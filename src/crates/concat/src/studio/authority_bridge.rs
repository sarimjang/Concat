// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The window side of the document authority bridge: the event loop
//! drains the bridge [`poll_document_bridge`](Studio::poll_document_bridge)
//! against the one session this window already holds, so an agent's
//! `document.*` calls land on the document on screen - never a second
//! API session, and never through a flush of the person's own draft.
//!
//! While an interaction is pending - a held inspector commit, a preview
//! echo, a marker echo, a pointer gesture in flight - data calls answer
//! busy from the bridge's gate and are not served at all; control calls
//! (cancel, revoke, lookup) still run. A committed submit or receipt
//! undo ends in the same `after_change` bookkeeping a local edit gets,
//! and the caller of this pump publishes, so the window redraws what
//! the engine just changed.

use super::*;

use concat_host::bridge::{AuthorityBridge, BridgeLimits, BridgeReply, BridgeRequest};
use concat_project::authority::ReceiptStatus;

impl Studio {
    /// Whether the person has something in flight an external call must
    /// not run over: a held inspector/text commit, a preview or marker
    /// echo on screen, or a pointer gesture being previewed. Nothing
    /// here is flushed on a caller's behalf - the gate answers busy and
    /// the draft stays the person's until their own commit lands it.
    pub(super) fn interaction_pending(&self) -> bool {
        self.commit_pending
            || self.echo.is_some()
            || self.marker_echo
            || !matches!(&self.gesture, Gesture::None)
    }

    /// Keeps the bridge matched to the open project: a switch or close
    /// ends the old bridge (its queued callers are answered `Closed`)
    /// and a newly opened project gets a fresh one in the shared slot
    /// the embedded API reads.
    fn sync_document_bridge(&mut self) {
        let want = self.session.as_ref().map(|session| session.path().to_owned());
        let current = self
            .host
            .document_bridge
            .as_ref()
            .map(|bridge| bridge.document_path().to_owned());
        if current == want {
            return;
        }
        if let Some(old) = self.host.document_bridge.take() {
            old.close();
        }
        let bridge = want.map(|path| {
            std::sync::Arc::new(AuthorityBridge::new(path, BridgeLimits::default()))
        });
        match self.host.document_bridge_slot.lock() {
            Ok(mut slot) => *slot = bridge.clone(),
            Err(poisoned) => *poisoned.into_inner() = bridge.clone(),
        }
        self.host.document_bridge = bridge;
    }

    /// Serves what the bridge has queued, on this thread, and says
    /// whether anything was answered (so the caller publishes). Control
    /// calls go first; data calls wait out a pending interaction at the
    /// gate, unserved and unflushed.
    pub(crate) fn poll_document_bridge(&mut self) -> bool {
        self.sync_document_bridge();
        let Some(bridge) = self.host.document_bridge.clone() else {
            return false;
        };
        bridge.interaction().sync(self.interaction_pending());
        let mut changed = false;
        let slot: &mut Option<Session> = &mut self.session;
        let served = bridge.poll(|request| {
            let Some(session) = slot.as_mut() else {
                return BridgeReply::Closed;
            };
            match request {
                BridgeRequest::Attach { principal } => session
                    .attach(principal)
                    .map(BridgeReply::Handle)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Read { handle } => session
                    .scoped_view(&handle)
                    .map(BridgeReply::Read)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Prepare {
                    handle,
                    submission,
                } => session
                    .prepare(&handle, submission)
                    .map(BridgeReply::Prepared)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Submit {
                    handle,
                    submission,
                } => match session.submit(&handle, submission) {
                    Ok(receipt) => {
                        changed |= matches!(receipt.status, ReceiptStatus::Committed { .. });
                        BridgeReply::Receipt(receipt)
                    }
                    Err(error) => BridgeReply::Refused(error),
                },
                BridgeRequest::Operation {
                    handle,
                    operation_id,
                } => session
                    .operation(&handle, &operation_id)
                    .map(BridgeReply::Operation)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Cancel {
                    handle,
                    operation_id,
                } => session
                    .cancel(&handle, &operation_id)
                    .map(BridgeReply::Cancelled)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Revoke { handle, task_id } => session
                    .revoke_task(&handle, &task_id)
                    .map(BridgeReply::Revoked)
                    .unwrap_or_else(BridgeReply::Refused),
                BridgeRequest::Undo {
                    handle,
                    target,
                    operation_id,
                } => match session.undo_receipt(&handle, &target, &operation_id) {
                    Ok(receipt) => {
                        changed |= matches!(receipt.status, ReceiptStatus::Committed { .. });
                        BridgeReply::Receipt(receipt)
                    }
                    Err(error) => BridgeReply::Refused(error),
                },
            }
        });
        if changed {
            self.after_change();
        }
        served > 0
    }
}
