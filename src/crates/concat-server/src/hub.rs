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

use concat_api::{Api, ApiError, ErrorCode, Event, EventSink, Request, Response, Stopper};

/// A way to hand an event to one caller. Returns false once the caller is
/// gone, after which it is dropped.
pub type Subscriber = Arc<dyn Fn(&Event) -> bool + Send + Sync>;

/// One call waiting its turn.
struct Task {
    request: Request,
    respond: Box<dyn FnOnce(Response) + Send>,
}

/// The API's front door, shared by every transport. Cheap to clone.
#[derive(Clone)]
pub struct Hub {
    tasks: Arc<Mutex<Option<Sender<Task>>>>,
    subscribers: Arc<Mutex<Vec<Subscriber>>>,
}

impl Hub {
    /// Starts the API's thread. `make` runs on it, given the sink; if it
    /// fails, so does this.
    pub(crate) fn start(
        make: impl FnOnce(EventSink) -> Result<Api, String> + Send + 'static,
    ) -> Result<(Hub, JoinHandle<()>, Stopper), String> {
        let (tasks, queue) = mpsc::channel::<Task>();
        let subscribers: Arc<Mutex<Vec<Subscriber>>> = Arc::new(Mutex::new(Vec::new()));
        let sink: EventSink = {
            let subscribers = Arc::clone(&subscribers);
            Arc::new(move |event: Event| {
                // Called with the list unlocked: a caller slow to take an
                // event holds up the job's thread and nobody's subscribe.
                let listening: Vec<Subscriber> = match subscribers.lock() {
                    Ok(list) => list.clone(),
                    Err(_) => return,
                };
                let gone: Vec<&Subscriber> = listening
                    .iter()
                    .filter(|subscriber| !subscriber(&event))
                    .collect();
                if !gone.is_empty()
                    && let Ok(mut list) = subscribers.lock()
                {
                    list.retain(|kept| !gone.iter().any(|left| Arc::ptr_eq(kept, left)));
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
        let gone = || {
            Response::Error(ApiError::new(
                ErrorCode::Failed,
                "the server is shutting down",
            ))
        };
        let (answer, wait) = mpsc::channel::<Response>();
        let task = Task {
            request,
            respond: Box::new(move |response| {
                let _ = answer.send(response);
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

    /// Registers a way to hand events to one caller.
    pub fn subscribe(&self, subscriber: Subscriber) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.push(subscriber);
        }
    }

    /// Forgets a subscriber at once, for a caller that has hung up: the
    /// fan-out would only notice at the next event, which may be never.
    pub fn unsubscribe(&self, subscriber: &Subscriber) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|kept| !Arc::ptr_eq(kept, subscriber));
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
