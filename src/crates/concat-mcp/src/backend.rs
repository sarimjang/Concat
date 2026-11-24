// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Where a tool's request goes: the window's server, or an API of this
//! process's own.
//!
//! Both take a [`Request`] and give back its result as JSON, so a tool
//! cannot tell them apart and the meaning of every request stays the
//! API's. A third backend - the window's own open project, once the
//! window can be asked to edit it ("live mode", #337) - is one more
//! implementation of [`Backend`], with nothing above it changing.
//!
//! - [`Window`]: a JSON-RPC connection to the server the Automation page
//!   runs. Found through the listing the window writes
//!   (`concat_server::discovery`) or named by `CONCAT_API_ADDRESS` and
//!   `CONCAT_API_TOKEN`. Goes through the window's register of open
//!   projects, so the project on screen cannot be opened here and saved
//!   over, and through its one export slot.
//! - [`Headless`]: an [`Api`] in this process, writing under the user's
//!   home (or `CONCAT_MCP_ROOTS`). Nothing to start first, and nothing
//!   shared with a window: a project open in the window can be opened here
//!   too, which is why the window's server is preferred when it is there.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use concat_api::{Api, ApiError, AppDirs, Request, Response, Stopper};
use concat_server::client::Client;
use concat_server::discovery;
use serde_json::Value;

/// How long a connection to the window's server may take to open.
const PATIENCE: Duration = Duration::from_secs(3);

/// What a tool's request is handed to.
pub trait Backend: Send {
    /// Runs one request; its result as the JSON the API replies with.
    fn call(&mut self, request: Request) -> Result<Value, ApiError>;

    /// What this backend is, for the agent and the log: "window" or
    /// "headless", and where.
    fn describe(&self) -> Value;

    /// The session is over: stop what is running, and wait for it.
    fn finish(&mut self) {}

    /// Whether the Concat behind this backend lists `capability` in its
    /// `version`. An API in this process is this build, and serves all.
    fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
        let _ = capability;
        Ok(true)
    }
}

/// The capability a Concat lists when it takes `timelineId`, `queue` and
/// `release` on `export.run` and answers `export.enqueue` and
/// `export.list`. An older one reads past the fields it does not know.
pub const EXPORT_QUEUE: &str = "export-queue";

/// The capability a Concat lists when it answers `timeline.mapSourceTime`.
/// An older one refuses the method as unknown.
pub const SOURCE_TIME: &str = "source-time";

/// The capability a Concat lists when it serves `transcription.*`: one
/// whose API was lent a transcriber. An older window refuses the methods
/// as unknown, and a server built without whisper - the bare `concat-mcp`
/// - as ones it cannot serve.
pub const TRANSCRIPTION: &str = "transcription";

/// The capability a Concat lists when it answers `jev.status`. An older
/// one refuses the method as unknown.
pub const JEV: &str = "jev";

/// The capability a Concat lists when it answers `media.frames`. An older
/// one refuses the method as unknown.
pub const MEDIA_FRAMES: &str = "media-frames";

/// The capability a Concat lists when it answers `ocr.*`. An older one
/// refuses the methods as unknown.
pub const OCR_REDACTION: &str = "ocr-redaction";

/// The capability a Concat lists when it answers `maskTrack.*`. An older one
/// refuses the methods as unknown.
pub const MASK_TRACKING: &str = "mask-tracking";

/// Whether a request is sent again on a fresh connection when the first
/// dropped mid-call. Not one that starts an export: it may have been
/// queued before the connection went, and a second would render twice.
/// Nor one that starts a transcription, which may have begun: a second
/// would be refused as busy, or transcribe it all again.
pub fn resendable(request: &Request) -> bool {
    !matches!(
        request,
        Request::ExportRun { .. }
            | Request::ExportEnqueue { .. }
            | Request::TranscriptionStart { .. }
            | Request::OcrStart { .. }
            | Request::MaskTrackStart { .. }
    )
}

/// What an agent is told of a request that was on its way when the
/// connection dropped and is not sent again: whether it got there is
/// unknown, and how to find out.
fn not_resent(request: &Request) -> &'static str {
    match request {
        Request::TranscriptionStart { .. } => {
            "while the transcription was being started, so it may or may not have begun: call transcription_wait with no job, which reports the last one started, before starting it again"
        }
        Request::OcrStart { .. } => {
            "while the OCR job was being started, so it may or may not have begun: call ocr_redaction with no arguments, which reports the last job started, before starting it again"
        }
        Request::MaskTrackStart { .. } => {
            "while the mask-tracking job was being started, so it may or may not have begun: call mask_track with no arguments, which reports the last job started, before starting it again"
        }
        _ => {
            "while the export was being sent, so it may or may not have been queued: look with export_list before sending it again"
        }
    }
}

/// Which backend `concat --mcp` uses.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// The window's server when it can be reached, this process otherwise.
    #[default]
    Auto,
    /// The window's server, or an error saying how to turn it on.
    Window,
    /// This process, whatever else is running.
    Headless,
}

impl Mode {
    /// The mode a word names: "auto", "window" or "headless".
    pub fn parse(word: &str) -> Option<Mode> {
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Mode::Auto),
            "window" => Some(Mode::Window),
            "headless" => Some(Mode::Headless),
            _ => None,
        }
    }
}

/// The backend `mode` asks for, with the reason for whatever was not
/// chosen written to standard error, where an MCP client shows a server's
/// log.
pub fn open(mode: Mode) -> Result<Box<dyn Backend>, String> {
    open_with(mode, |_| {})
}

/// [`open`], with `prepare` given the API before it serves when the
/// backend is one in this process; a window's server is the window's, and
/// `prepare` is not called for it.
pub fn open_with(mode: Mode, prepare: impl FnOnce(&mut Api)) -> Result<Box<dyn Backend>, String> {
    match mode {
        Mode::Headless => Ok(Box::new(Headless::start_with(prepare)?)),
        Mode::Window => Ok(Box::new(Window::find()?)),
        Mode::Auto => match Window::find() {
            Ok(window) => Ok(Box::new(window)),
            Err(why) => {
                eprintln!("concat mcp: working headless: {why}");
                Ok(Box::new(Headless::start_with(prepare)?))
            }
        },
    }
}

/// Where the window's server is, and its token: the environment's if it
/// names them, the window's listing otherwise.
fn locate() -> Result<(SocketAddr, String), String> {
    let address = std::env::var("CONCAT_API_ADDRESS")
        .ok()
        .filter(|text| !text.is_empty());
    let token = std::env::var("CONCAT_API_TOKEN")
        .ok()
        .filter(|text| !text.is_empty());
    if let (Some(address), Some(token)) = (&address, &token) {
        let address = address.parse().map_err(|_| {
            format!("CONCAT_API_ADDRESS {address:?} is not an address like 127.0.0.1:7420")
        })?;
        return Ok((address, token.clone()));
    }
    if address.is_some() != token.is_some() {
        return Err("CONCAT_API_ADDRESS and CONCAT_API_TOKEN go together".to_owned());
    }
    let dirs = AppDirs::locate()?;
    let path = discovery::path_in(&dirs.config);
    match discovery::read(&path)? {
        Some(listing) => Ok((listing.address, listing.token)),
        None => Err(
            "the Concat window is not serving the API: open Concat, then Settings > Automation, and turn on Scripts and apps"
                .to_owned(),
        ),
    }
}

/// The window's server, over a connection that is reopened once if it
/// drops - the window restarted its server, say.
pub struct Window {
    client: Client,
    /// What the window's `version` lists, once asked; asked again of a
    /// new connection, since the window may be another build by then.
    capabilities: Option<Vec<String>>,
}

impl Window {
    /// Connects to the window's server.
    pub fn find() -> Result<Window, String> {
        let (address, token) = locate()?;
        let client = Client::connect(address, &token, PATIENCE)
            .map_err(|error| format!("{error} (if the window has closed, its listing is stale)"))?;
        Ok(Window {
            client,
            capabilities: None,
        })
    }

    /// Connects to the server at `address` with `token`.
    pub fn connect(address: SocketAddr, token: &str) -> Result<Window, String> {
        Ok(Window {
            client: Client::connect(address, token, PATIENCE)?,
            capabilities: None,
        })
    }
}

impl Backend for Window {
    fn call(&mut self, request: Request) -> Result<Value, ApiError> {
        match self.client.call(&request) {
            Err(error)
                if error
                    .message
                    .starts_with("the connection to the Concat server") =>
            {
                let again = Window::find().map_err(|why| {
                    ApiError::failed(format!(
                        "{} - and reconnecting failed: {why}",
                        error.message
                    ))
                })?;
                *self = again;
                if !resendable(&request) {
                    return Err(ApiError::failed(format!(
                        "{} {}",
                        error.message,
                        not_resent(&request)
                    )));
                }
                self.client.call(&request)
            }
            outcome => outcome,
        }
    }

    fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
        if self.capabilities.is_none() {
            let version = self.call(Request::Version)?;
            let listed = version["capabilities"]
                .as_array()
                .map(|names| {
                    names
                        .iter()
                        .filter_map(|name| name.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            // A reconnect inside that call made a new Window; this is it.
            self.capabilities = Some(listed);
        }
        Ok(self
            .capabilities
            .as_ref()
            .is_some_and(|names| names.iter().any(|name| name == capability)))
    }

    fn describe(&self) -> Value {
        serde_json::json!({ "mode": "window", "address": self.client.address().to_string() })
    }
}

/// An API in this process.
pub struct Headless {
    api: Api,
    stopper: Stopper,
}

impl Headless {
    /// An API over this machine's app directories, writing under the
    /// roots `CONCAT_MCP_ROOTS` names (the platform's path-list syntax),
    /// or the user's home.
    pub fn start() -> Result<Headless, String> {
        Headless::start_with(|_| {})
    }

    /// [`Headless::start`], with `prepare` given the API first: how the
    /// `concat` program lends it the transcriber this crate does not link.
    pub fn start_with(prepare: impl FnOnce(&mut Api)) -> Result<Headless, String> {
        let mut api = Api::new(Arc::new(|_| {}))?;
        prepare(&mut api);
        Ok(Headless::with_api(api))
    }

    /// An API made by the caller - a test's, over a scratch folder.
    pub fn with_api(mut api: Api) -> Headless {
        let roots: Vec<PathBuf> = std::env::var_os("CONCAT_MCP_ROOTS")
            .map(|roots| std::env::split_paths(&roots).collect())
            .filter(|roots: &Vec<PathBuf>| !roots.is_empty())
            .unwrap_or_else(concat_server::home_root);
        api.add_capability("mcp");
        if api.roots().is_empty() {
            api.restrict_writes_to(roots);
        }
        let stopper = api.stopper();
        Headless { api, stopper }
    }
}

impl Backend for Headless {
    fn call(&mut self, request: Request) -> Result<Value, ApiError> {
        match self.api.dispatch(request) {
            Response::Result(reply) => serde_json::to_value(&reply)
                .map_err(|error| ApiError::failed(format!("the reply did not encode: {error}"))),
            Response::Error(error) => Err(error),
        }
    }

    fn describe(&self) -> Value {
        let roots: Vec<String> = self
            .api
            .roots()
            .iter()
            .map(|root| root.display().to_string())
            .collect();
        serde_json::json!({ "mode": "headless", "writesUnder": roots })
    }

    fn finish(&mut self) {
        self.stopper.cancel_all();
        self.api.finish();
    }

    /// This build serves all it knows of but transcription, which only an
    /// API lent a transcriber serves: `concat --mcp headless`, not the
    /// bare `concat-mcp`.
    fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
        Ok(capability != TRANSCRIPTION
            || self
                .api
                .version()
                .capabilities
                .iter()
                .any(|name| name == capability))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use concat_api::{
        TranscriptSegment, Transcription, TranscriptionModel, TranscriptionOrder,
        TranscriptionStage,
    };
    use serde_json::json;
    use std::sync::{Condvar, Mutex};
    use std::time::{Duration, Instant};

    /// A transcriber for tests: `tiny` and the default model installed; a
    /// run says it is working, waits while it is held, then answers with
    /// its segments.
    #[derive(Default)]
    pub(crate) struct FakeTranscriber {
        state: Mutex<Held>,
        turn: Condvar,
    }

    #[derive(Default)]
    struct Held {
        held: bool,
        cancelled: bool,
        segments: Vec<TranscriptSegment>,
    }

    impl FakeTranscriber {
        /// One whose runs answer with `segments`.
        pub(crate) fn saying(segments: Vec<TranscriptSegment>) -> Arc<FakeTranscriber> {
            let fake = FakeTranscriber::default();
            fake.state.lock().expect("the fake").segments = segments;
            Arc::new(fake)
        }

        /// Holds the runs to come, or lets one waiting go.
        pub(crate) fn hold(&self, held: bool) {
            self.state.lock().expect("the fake").held = held;
            self.turn.notify_all();
        }
    }

    impl Transcription for FakeTranscriber {
        fn models(&self, _dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
            Ok(["tiny", concat_api::transcription::DEFAULT_MODEL]
                .map(|id| TranscriptionModel {
                    id: id.to_owned(),
                    label: id.to_owned(),
                    bytes: 1024,
                    english_only: false,
                    installed: true,
                })
                .to_vec())
        }

        fn knows_language(&self, code: &str) -> bool {
            matches!(code, "en" | "zh")
        }

        fn fetch(
            &self,
            _dirs: &AppDirs,
            _model: &str,
            _progress: Box<dyn FnMut(u64, Option<u64>) + Send>,
        ) -> Result<(), String> {
            Ok(())
        }

        fn cancel_fetch(&self) {}

        fn transcribe(
            &self,
            _dirs: &AppDirs,
            _order: &TranscriptionOrder,
            mut progress: Box<dyn FnMut(TranscriptionStage) + Send>,
        ) -> Result<Vec<TranscriptSegment>, String> {
            self.state.lock().expect("the fake").cancelled = false;
            progress(TranscriptionStage::Working { done: 0.5 });
            let deadline = Instant::now() + Duration::from_secs(30);
            let mut state = self.state.lock().expect("the fake");
            while state.held && !state.cancelled {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err("the test held the fake too long".to_owned());
                }
                state = self.turn.wait_timeout(state, left).expect("the fake").0;
            }
            if state.cancelled {
                return Err("transcription cancelled".to_owned());
            }
            Ok(state.segments.clone())
        }

        fn cancel(&self) {
            self.state.lock().expect("the fake").cancelled = true;
            self.turn.notify_all();
        }
    }

    /// An API over `scratch`, writing only under it.
    pub(crate) fn scratch_api(scratch: &tempfile::TempDir) -> Api {
        let mut api = Api::with_dirs(
            AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            Arc::new(|_| {}),
        );
        api.restrict_writes_to(vec![scratch.path().to_path_buf()]);
        api
    }

    /// The bare `concat-mcp` has no transcriber and says so before any
    /// request is sent; `concat --mcp headless`, lent one, serves it. What
    /// else the build serves is as it was.
    #[test]
    fn headless_serves_transcription_only_when_lent_a_transcriber() {
        let scratch = tempfile::tempdir().expect("scratch");
        let mut bare = Headless::with_api(scratch_api(&scratch));
        assert!(!bare.serves(TRANSCRIPTION).expect("asked"));
        assert!(bare.serves(EXPORT_QUEUE).expect("asked"));
        assert!(bare.serves(SOURCE_TIME).expect("asked"));

        let mut api = scratch_api(&scratch);
        api.provide_transcription(FakeTranscriber::saying(Vec::new()));
        let mut lent = Headless::with_api(api);
        assert!(lent.serves(TRANSCRIPTION).expect("asked"));
        assert!(lent.serves(EXPORT_QUEUE).expect("asked"));
    }

    /// A start may have begun before the connection dropped, so it is not
    /// sent again, and the agent is told how to find the job; asking how
    /// one stands, or stopping it, is sent again.
    #[test]
    fn a_transcription_is_not_started_twice_after_a_reconnect() {
        let request = |value: serde_json::Value| -> Request {
            serde_json::from_value(value).expect("a request")
        };
        let start =
            request(json!({ "method": "transcription.start", "path": "/p", "mediaId": "m1" }));
        assert!(!resendable(&start));
        for again in [
            json!({ "method": "transcription.status" }),
            json!({ "method": "transcription.cancel", "job": "t1" }),
            json!({ "method": "transcription.models" }),
        ] {
            assert!(resendable(&request(again.clone())), "{again}");
        }
        let told = not_resent(&start);
        assert!(told.contains("may or may not have begun"), "{told}");
        assert!(told.contains("transcription_wait with no job"), "{told}");
        let export = request(json!({ "method": "export.run", "path": "/p", "output": "/o.mp4" }));
        assert!(not_resent(&export).contains("export_list"));
    }
}
