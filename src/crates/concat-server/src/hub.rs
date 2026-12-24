// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The one API, and the queue every caller stands in.
//!
//! [`Api`] is not thread-safe, and this is where that is honoured: it
//! lives on one thread, made there and dropped there, and a [`Hub::call`]
//! from any other thread is a message to it and a wait for the answer. A
//! transport thread blocks in `call` for as long as the method takes,
//! which is what it would do anyway; the long ones are jobs and return at
//! once.
//!
//! Events leave the other way. The API's sink is a fan-out over every
//! [`Subscriber`] a transport registered, called on the job's thread; a
//! subscriber that can no longer deliver says so by returning false and is
//! forgotten.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use concat_api::{
    Api, ApiError, EntryPoint, ErrorCode, Event, EventSink, Reply, Request, Response, Stopper,
};

use crate::identity::{IdentityGate, now};

/// A way to hand an event to one caller. Returns false once the caller is
/// gone, after which it is dropped.
pub type Subscriber = Arc<dyn Fn(&Event) -> bool + Send + Sync>;

/// One call waiting its turn.
struct Task {
    request: Request,
    respond: Box<dyn FnOnce(Response) + Send>,
}

/// A subscriber and the identity it delivers as.
#[derive(Clone)]
struct Waiting {
    gate: IdentityGate,
    subscriber: Subscriber,
}

/// The project a request is scoped to, for the artifact check: the
/// requests that can produce an artifact reply name their project.
fn request_project(request: &Request) -> Option<String> {
    match request {
        Request::PreviewFrame { path, .. }
        | Request::MediaFrames { path, .. }
        | Request::ExportRun { path, .. }
        | Request::ExportEnqueue { path, .. } => Some(path.clone()),
        _ => None,
    }
}

/// Whether an artifact event may be delivered to this identity now:
/// the Artifact entry, in the event's own project scope.
fn event_artifact_allowed(gate: &IdentityGate, event: &Event, at: u64) -> bool {
    match event {
        Event::ExportDone { path, .. } => gate.allows(EntryPoint::Artifact, at, Some(path)),
        _ => true,
    }
}

/// The delivery gate for one reply. An artifact reply is delivered
/// only when the caller's identity is live and holds the Artifact
/// entry for every project the reply concerns (its own paths where it
/// carries them, else the requesting project's); otherwise the caller
/// gets a generic refusal naming no path and no content. Non-artifact
/// replies pass through untouched - their entries are checked at
/// admission and by the live check at delivery.
fn gate_delivery(gate: &IdentityGate, request_scope: &[String], response: Response) -> Response {
    let Response::Result(reply) = response else {
        return response;
    };
    if !reply.is_artifact() {
        return Response::Result(reply);
    }
    let paths: Vec<String> = match &reply {
        Reply::Started(started) => vec![started.path.clone()],
        Reply::Job(job) => vec![job.path.clone()],
        Reply::Jobs(jobs) => jobs.iter().map(|job| job.path.clone()).collect(),
        _ => request_scope.to_vec(),
    };
    let empty_jobs = matches!(&reply, Reply::Jobs(jobs) if jobs.is_empty());
    let allowed = empty_jobs
        || (!paths.is_empty()
            && paths
                .iter()
                .all(|path| gate.allows(EntryPoint::Artifact, now(), Some(path))));
    if allowed {
        Response::Result(reply)
    } else {
        Response::Error(ApiError::new(
            ErrorCode::Unauthorized,
            "the caller has no artifact grant for this project",
        ))
    }
}

/// The API's front door, shared by every transport. Cheap to clone.
#[derive(Clone)]
pub struct Hub {
    tasks: Arc<Mutex<Option<Sender<Task>>>>,
    subscribers: Arc<Mutex<Vec<Waiting>>>,
}

impl Hub {
    /// Starts the API's thread. `make` runs on it, given the sink; if it
    /// fails, so does this.
    pub(crate) fn start(
        make: impl FnOnce(EventSink) -> Result<Api, String> + Send + 'static,
    ) -> Result<(Hub, JoinHandle<()>, Stopper), String> {
        let (tasks, queue) = mpsc::channel::<Task>();
        let subscribers: Arc<Mutex<Vec<Waiting>>> = Arc::new(Mutex::new(Vec::new()));
        let sink: EventSink = {
            let subscribers = Arc::clone(&subscribers);
            Arc::new(move |event: Event| {
                // Called with the list unlocked: a caller slow to take an
                // event holds up the job's thread and nobody's subscribe.
                let listening: Vec<Waiting> = match subscribers.lock() {
                    Ok(list) => list.clone(),
                    Err(_) => return,
                };
                let at = now();
                let gone: Vec<Waiting> = listening
                    .into_iter()
                    .filter(|waiting| {
                        // Re-checked at delivery: a revoked or expired
                        // identity gets no event, and is forgotten. An
                        // artifact event (a finished export's file)
                        // additionally needs the Artifact entry for its
                        // project; without it the event is skipped for
                        // this caller alone, the subscription stands.
                        if !waiting.gate.allows(EntryPoint::Event, at, None) {
                            return true;
                        }
                        if event.is_artifact() && !event_artifact_allowed(&waiting.gate, &event, at)
                        {
                            return false;
                        }
                        !(waiting.subscriber)(&event)
                    })
                    .collect();
                if !gone.is_empty()
                    && let Ok(mut list) = subscribers.lock()
                {
                    list.retain(|kept| {
                        !gone
                            .iter()
                            .any(|left| Arc::ptr_eq(&kept.subscriber, &left.subscriber))
                    });
                }
            })
        };
        let (made, ready) = mpsc::channel::<Result<Stopper, String>>();
        let thread = std::thread::Builder::new()
            .name("concat api".to_owned())
            .spawn(move || {
                let mut api = match make(sink) {
                    Ok(api) => {
                        let _ = made.send(Ok(api.stopper()));
                        api
                    }
                    Err(error) => {
                        let _ = made.send(Err(error));
                        return;
                    }
                };
                for task in queue {
                    // A search that has to ask Jev answers from a thread of
                    // its own, so the callers behind it do not wait on Jev.
                    let Some((request, respond)) = api.search_later(task.request, task.respond)
                    else {
                        continue;
                    };
                    // A document request with a window bridge behind it
                    // is answered from the window, on its own thread, so
                    // it holds up no later cancel, revoke or lookup.
                    let Some((request, respond)) = api.document_later(request, respond) else {
                        continue;
                    };
                    let task = Task { request, respond };
                    // A panic in one method is that caller's error, not the
                    // end of the thread every later caller waits on. The
                    // documents a method had half-edited stay as they are,
                    // which is what a crash of the whole window would have
                    // left on disk anyway. Only where panics unwind: the
                    // CLI's server and the tests, not the window built
                    // with `--profile app`, which aborts on any panic.
                    let response = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        api.dispatch(task.request)
                    }))
                    .unwrap_or_else(|panic| {
                        let what = panic
                            .downcast_ref::<&str>()
                            .map(|text| (*text).to_owned())
                            .or_else(|| panic.downcast_ref::<String>().cloned())
                            .unwrap_or_else(|| "an unknown panic".to_owned());
                        Response::Error(ApiError::new(
                            ErrorCode::Failed,
                            format!("the method failed inside the server: {what}"),
                        ))
                    });
                    (task.respond)(response);
                }
                api.finish();
            })
            .map_err(|error| format!("could not start the API's thread: {error}"))?;
        let stopper = ready
            .recv()
            .unwrap_or_else(|_| Err("the API's thread ended before it began".to_owned()))?;
        Ok((
            Hub {
                tasks: Arc::new(Mutex::new(Some(tasks))),
                subscribers,
            },
            thread,
            stopper,
        ))
    }

    /// Runs one request on the API's thread and waits for its response.
    pub fn call(&self, request: Request) -> Response {
        self.call_as(IdentityGate::owner(), request)
    }

    /// [`Hub::call`] as an authenticated identity. Search is checked before
    /// it is admitted, and its deferred reply is checked again before it is
    /// sent.
    pub fn call_as(&self, gate: IdentityGate, request: Request) -> Response {
        if matches!(&request, Request::CatalogueList { query: Some(_), .. })
            && !gate.allows(EntryPoint::Search, now(), None)
        {
            return Response::Error(ApiError::new(
                ErrorCode::Unauthorized,
                "the caller has no search grant",
            ));
        }
        let gone = || {
            Response::Error(ApiError::new(
                ErrorCode::Failed,
                "the server is shutting down",
            ))
        };
        let (answer, wait) = mpsc::channel::<Response>();
        let delivering = gate;
        let scope: Vec<String> = request_project(&request).into_iter().collect();
        let task = Task {
            request,
            respond: Box::new(move |response| {
                // A deferred reply for a revoked or expired identity is
                // dropped, not delivered; an artifact reply is
                // additionally gated on the Artifact entry and scope.
                if delivering.is_live(now()) {
                    let _ = answer.send(gate_delivery(&delivering, &scope, response));
                }
            }),
        };
        let sent = match self.tasks.lock() {
            Ok(tasks) => tasks.as_ref().is_some_and(|tasks| tasks.send(task).is_ok()),
            Err(_) => false,
        };
        if !sent {
            return gone();
        }
        wait.recv().unwrap_or_else(|_| gone())
    }

    /// Hands one request to the API's thread without waiting for its
    /// answer: `respond` is called with the response when it comes -
    /// from the API thread, a deferred branch, or the window bridge -
    /// or with an unauthorized error if this identity is no longer live
    /// by then, and is always called exactly once when the task was
    /// admitted. `Err` carries the response to give the caller at once
    /// (identity refused before admission, or the server shutting
    /// down); `respond` is not called then. For a reader that
    /// multiplexes many outstanding requests by id - the authority
    /// channel - and must go on reading the next line instead of
    /// waiting for this answer.
    pub fn call_later_as(
        &self,
        gate: IdentityGate,
        request: Request,
        respond: Box<dyn FnOnce(Response) + Send>,
    ) -> Result<(), ApiError> {
        if matches!(&request, Request::CatalogueList { query: Some(_), .. })
            && !gate.allows(EntryPoint::Search, now(), None)
        {
            return Err(ApiError::new(
                ErrorCode::Unauthorized,
                "the caller has no search grant",
            ));
        }
        let delivering = gate;
        let scope: Vec<String> = request_project(&request).into_iter().collect();
        let task = Task {
            request,
            respond: Box::new(move |response| {
                // A deferred reply for a revoked or expired identity is
                // not delivered; the caller hears unauthorized instead,
                // and its admission accounting still settles. A live
                // caller's artifact reply is gated the same way.
                if delivering.is_live(now()) {
                    respond(gate_delivery(&delivering, &scope, response));
                } else {
                    respond(Response::Error(ApiError::new(
                        ErrorCode::Unauthorized,
                        "the caller is no longer authorized",
                    )));
                }
            }),
        };
        let sent = match self.tasks.lock() {
            Ok(tasks) => tasks.as_ref().is_some_and(|tasks| tasks.send(task).is_ok()),
            Err(_) => false,
        };
        if sent {
            Ok(())
        } else {
            Err(ApiError::new(
                ErrorCode::Failed,
                "the server is shutting down",
            ))
        }
    }

    /// Registers a way to hand events to one caller.
    pub fn subscribe(&self, subscriber: Subscriber) {
        self.subscribe_as(IdentityGate::owner(), subscriber);
    }

    /// [`Hub::subscribe`] as an authenticated identity; every event is
    /// checked against it before delivery.
    pub fn subscribe_as(&self, gate: IdentityGate, subscriber: Subscriber) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.push(Waiting { gate, subscriber });
        }
    }

    /// Forgets a subscriber at once, for a caller that has hung up: the
    /// fan-out would only notice at the next event, which may be never.
    pub fn unsubscribe(&self, subscriber: &Subscriber) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|kept| !Arc::ptr_eq(&kept.subscriber, subscriber));
        }
    }

    /// How many callers are receiving events.
    pub fn subscribers(&self) -> usize {
        self.subscribers.lock().map(|list| list.len()).unwrap_or(0)
    }

    /// Ends the queue. Calls after this are refused, and the API's thread
    /// finishes its jobs and returns.
    pub(crate) fn close(&self) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use concat_api::{AppDirs, Reply, Searched};
    use concat_host::jev::KeySource;
    use concat_host::secrets::{Secret, save_jev_key};

    use super::*;

    fn delegated_gate(
        entries: &[EntryPoint],
        projects: &[&str],
    ) -> (IdentityGate, crate::identity::IdentitySource) {
        use concat_api::Principal;
        use concat_api::request_identity::{
            Delegation, IdentityLimits, PresentedCredential, ProjectScope,
        };
        use concat_host::identity::{HmacVerifier, ServerKey};

        let verifier = HmacVerifier::new(ServerKey::from_bytes([7u8; 32]));
        let source = crate::identity::IdentitySource::delegating(
            Arc::new(verifier.clone()),
            IdentityLimits::default(),
        );
        let at = now();
        let mut delegation = Delegation {
            version: 1,
            id: "d-art".to_owned(),
            grantor: Principal::Owner,
            subject: Principal::Delegated("w1".to_owned()),
            entries: entries.iter().copied().collect(),
            project: ProjectScope::Only(projects.iter().map(|p| (*p).to_owned()).collect()),
            issued_at: at.saturating_sub(1),
            expires_at: at + 3600,
            depth: 1,
            signature: String::new(),
        };
        delegation.signature = verifier.sign(&delegation.canonical_bytes());
        let gate = source
            .identify(PresentedCredential::Delegation(Box::new(delegation)), at)
            .expect("delegated");
        (gate, source)
    }

    fn written(path: &str) -> Response {
        Response::Result(Reply::Written(concat_api::Written {
            path: path.to_owned(),
            width: 16,
            height: 16,
        }))
    }

    // spectra-scenario: document-authority / Revoked queued content (artifact replies)
    #[test]
    fn an_artifact_reply_needs_the_artifact_entry_in_scope() {
        // The owner always may.
        let owner = IdentityGate::owner();
        assert!(matches!(
            gate_delivery(&owner, &["/proj".to_owned()], written("/proj/out.png")),
            Response::Result(Reply::Written(_))
        ));

        // A delegate without the Artifact entry gets a refusal that
        // names no path - not the output, not the project.
        let (gate, _source) = delegated_gate(&[EntryPoint::Read], &["/proj"]);
        let refused = gate_delivery(&gate, &["/proj".to_owned()], written("/proj/out.png"));
        let text = serde_json::to_string(&refused).expect("serialises");
        assert!(
            matches!(
                refused,
                Response::Error(ApiError {
                    code: ErrorCode::Unauthorized,
                    ..
                })
            ),
            "{text}"
        );
        assert!(!text.contains("/proj"), "no path leaks: {text}");

        // The entry alone is not enough: the project must be in scope.
        let (gate, _source) = delegated_gate(&[EntryPoint::Artifact], &["/other"]);
        let refused = gate_delivery(&gate, &["/proj".to_owned()], written("/proj/out.png"));
        let text = serde_json::to_string(&refused).expect("serialises");
        assert!(
            matches!(
                refused,
                Response::Error(ApiError {
                    code: ErrorCode::Unauthorized,
                    ..
                })
            ),
            "{text}"
        );
        assert!(!text.contains("/proj"), "no path leaks: {text}");

        // Entry plus scope delivers.
        let (gate, _source) = delegated_gate(&[EntryPoint::Artifact], &["/proj"]);
        assert!(matches!(
            gate_delivery(&gate, &["/proj".to_owned()], written("/proj/out.png")),
            Response::Result(Reply::Written(_))
        ));

        // A non-artifact reply needs no Artifact entry.
        let (gate, _source) = delegated_gate(&[EntryPoint::Read], &["/proj"]);
        assert!(matches!(
            gate_delivery(
                &gate,
                &["/proj".to_owned()],
                Response::Result(Reply::Done(concat_api::Done {}))
            ),
            Response::Result(Reply::Done(_))
        ));

        // Revocation lands between queueing and delivery: the late
        // artifact result is dropped behind the same generic refusal.
        let (gate, source) = delegated_gate(&[EntryPoint::Artifact], &["/proj"]);
        source.registry().lock().expect("registry").revoke("d-art");
        let refused = gate_delivery(&gate, &["/proj".to_owned()], written("/proj/out.png"));
        let text = serde_json::to_string(&refused).expect("serialises");
        assert!(
            matches!(
                refused,
                Response::Error(ApiError {
                    code: ErrorCode::Unauthorized,
                    ..
                })
            ),
            "{text}"
        );
        assert!(
            !text.contains("/proj"),
            "no path leaks after revoke: {text}"
        );
    }

    #[test]
    fn an_artifact_event_is_not_delivered_without_the_artifact_entry() {
        use concat_api::Event;
        use std::sync::Mutex as StdMutex;

        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(scratch.path());
        let kept: Arc<StdMutex<Option<concat_api::EventSink>>> = Arc::new(StdMutex::new(None));
        let keep = Arc::clone(&kept);
        let (hub, thread, _stopper) = Hub::start(move |events| {
            *keep.lock().expect("kept") = Some(Arc::clone(&events));
            Ok(Api::with_dirs(dirs, events))
        })
        .expect("starts");

        let project = "/proj";
        let (gate, _source) = delegated_gate(&[EntryPoint::Event], &[project]);
        let seen_delegate: Arc<StdMutex<Vec<String>>> = Arc::new(StdMutex::new(Vec::new()));
        let seen = Arc::clone(&seen_delegate);
        let delegate_sub: Subscriber = Arc::new(move |event| {
            seen.lock().expect("seen").push(
                serde_json::to_value(event).expect("event")["event"]
                    .as_str()
                    .unwrap_or("?")
                    .to_owned(),
            );
            true
        });
        hub.subscribe_as(gate, Arc::clone(&delegate_sub));

        let seen_owner: Arc<StdMutex<Vec<String>>> = Arc::new(StdMutex::new(Vec::new()));
        let seen = Arc::clone(&seen_owner);
        let owner_sub: Subscriber = Arc::new(move |event| {
            seen.lock().expect("seen").push(
                serde_json::to_value(event).expect("event")["event"]
                    .as_str()
                    .unwrap_or("?")
                    .to_owned(),
            );
            true
        });
        hub.subscribe(owner_sub);

        let sink = kept.lock().expect("kept").clone().expect("the sink");
        sink(Event::ExportDone {
            job: "j1".to_owned(),
            path: project.to_owned(),
            output: "/proj/out.mp4".to_owned(),
            width: 1920,
            height: 1080,
            bytes: Some(42),
        });
        sink(Event::ExportProgress {
            job: "j1".to_owned(),
            path: project.to_owned(),
            frame: 3,
            total: 10,
            stage: "rendering".to_owned(),
        });

        let delegate_events = seen_delegate.lock().expect("seen").clone();
        assert!(
            delegate_events.contains(&"export.progress".to_owned()),
            "ordinary events still flow: {delegate_events:?}"
        );
        assert!(
            !delegate_events.contains(&"export.done".to_owned()),
            "the finished file's event is artifact-gated: {delegate_events:?}"
        );
        let owner_events = seen_owner.lock().expect("seen").clone();
        assert!(
            owner_events.contains(&"export.done".to_owned()),
            "{owner_events:?}"
        );

        hub.close();
        thread.join().expect("the API's thread");
    }

    #[test]
    fn a_delegated_preview_frame_answer_is_refused_without_the_path() {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(scratch.path());
        let (hub, thread, _stopper) =
            Hub::start(move |events| Ok(Api::with_dirs(dirs, events))).expect("starts");
        let location = scratch.path().to_string_lossy().into_owned();
        let path = scratch.path().join("Frames").to_string_lossy().into_owned();
        let created = hub.call(Request::ProjectCreate {
            location,
            name: "Frames".to_owned(),
            video: None,
        });
        assert!(matches!(created, Response::Result(_)), "created");
        let edit: Request = serde_json::from_value(serde_json::json!({
            "method": "edit.apply",
            "path": path.clone(),
            "command": { "op": "addTextClip", "start": 0.0, "duration": 1.0 }
        }))
        .expect("edit request");
        assert!(matches!(hub.call(edit), Response::Result(_)));

        let output = scratch
            .path()
            .join("frame.png")
            .to_string_lossy()
            .into_owned();
        let preview: Request = serde_json::from_value(serde_json::json!({
            "method": "preview.frame",
            "path": path.clone(),
            "time": 0.0,
            "output": output,
        }))
        .expect("preview request");

        // The owner gets the written frame.
        let owned = hub.call(preview.clone());
        assert!(
            matches!(owned, Response::Result(Reply::Written(_))),
            "owner preview"
        );

        // A delegate scoped to this project but without the Artifact
        // entry is refused, and the refusal names no path.
        let (gate, _source) = delegated_gate(&[EntryPoint::Read], &[&path]);
        let refused = hub.call_as(gate, preview);
        let text = serde_json::to_string(&refused).expect("serialises");
        assert!(
            matches!(
                refused,
                Response::Error(ApiError {
                    code: ErrorCode::Unauthorized,
                    ..
                })
            ),
            "{text}"
        );
        assert!(!text.contains(&path), "no project path leaks: {text}");
        assert!(!text.contains("frame.png"), "no output path leaks: {text}");

        hub.close();
        thread.join().expect("the API's thread");
    }

    #[test]
    fn a_worker_can_save_close_and_release_an_api_project_before_reopen() {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(&scratch.path().join("app"));
        let (hub, thread, _stopper) =
            Hub::start(move |events| Ok(Api::with_dirs(dirs, events))).expect("starts");
        let location = scratch.path().join("projects");
        std::fs::create_dir_all(&location).unwrap();
        let path = location.join("Taken").to_string_lossy().into_owned();
        let Response::Result(Reply::View(_)) = hub.call(Request::ProjectCreate {
            location: location.to_string_lossy().into_owned(),
            name: "Taken".to_owned(),
            video: None,
        }) else {
            panic!("not created");
        };
        let edit: Request = serde_json::from_value(serde_json::json!({
            "method": "edit.apply",
            "path": path.clone(),
            "command": {"op": "addMarker", "time": 1.0, "label": "handoff edit"}
        }))
        .expect("edit request");
        let Response::Result(Reply::View(_)) = hub.call(edit) else {
            panic!("not edited");
        };
        let closing = {
            let hub = hub.clone();
            let path = path.clone();
            std::thread::spawn(move || hub.call(Request::ProjectClose { path, save: true }))
        };
        assert!(matches!(closing.join().unwrap(), Response::Result(_)));
        assert!(matches!(
            hub.call(Request::ProjectGet { path: path.clone() }),
            Response::Error(ApiError {
                code: ErrorCode::NotOpen,
                ..
            })
        ));
        let reopened = hub.call(Request::ProjectOpen { path });
        assert!(
            serde_json::to_string(&reopened)
                .unwrap()
                .contains("handoff edit"),
            "the saved API edit reaches the reopened project"
        );
        hub.close();
        thread.join().unwrap();
    }

    /// One client searches while Jev takes the connection and never
    /// answers; another asks for the version meanwhile, and is not kept
    /// waiting for Jev.
    #[test]
    fn a_search_waiting_on_jev_holds_up_no_other_request() {
        let silent = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let url = format!("http://{}", silent.local_addr().expect("an address"));
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs::under(scratch.path());
        save_jev_key(&dirs, &Secret::new("ts_hub_secret").expect("a key")).expect("saved");
        let (hub, thread, _stopper) = Hub::start(move |events| {
            let mut api = Api::with_dirs(dirs, events);
            api.read_jev_key_from(KeySource::Saved);
            api.ask_jev_at(&url)
                .map_err(|refused| refused.to_string())?;
            Ok(api)
        })
        .expect("starts");

        let began = Instant::now();
        let searching = {
            let hub = hub.clone();
            std::thread::spawn(move || {
                let response = hub.call(Request::CatalogueList {
                    kind: Some("effect".to_owned()),
                    query: Some("馬賽克".to_owned()),
                });
                (response, began.elapsed())
            })
        };
        // The search is in the hub's hands before the version is asked.
        std::thread::sleep(Duration::from_millis(200));
        let Response::Result(Reply::Version(_)) = hub.call(Request::Version) else {
            panic!("no version");
        };
        let version_took = began.elapsed();
        let (response, search_took) = searching.join().expect("the search");
        let Response::Result(Reply::Search(found)) = response else {
            panic!("not a search");
        };
        assert_eq!(
            found.jev,
            Searched::Fallback {
                reason: "timeout".to_owned()
            }
        );
        assert!(found.packages.is_empty());
        assert!(
            version_took < Duration::from_millis(1000),
            "the version waited {version_took:?}"
        );
        assert!(
            version_took < search_took,
            "{version_took:?} {search_took:?}"
        );
        assert!(search_took < Duration::from_secs(4), "{search_took:?}");
        drop(silent);
        hub.close();
        thread.join().expect("the API's thread");
    }
}
