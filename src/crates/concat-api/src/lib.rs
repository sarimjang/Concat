// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The Concat API: the one dispatcher every way of driving the editor
//! without its window goes through.
//!
//! The command line, a daemon on a socket, an MCP server, a plugin: each is
//! a transport, and a transport is a loop that reads a [`Request`], hands
//! it to [`Api::dispatch`], and writes the [`Response`] back, forwarding
//! the [`Event`]s the API's jobs raise as they come. Nothing about what a
//! request *means* lives in a transport, so two of them cannot disagree,
//! and a method added here reaches all of them. What a line transport puts
//! around the three is the JSON-RPC 2.0 envelope in [`rpc`].
//!
//! The crate decides nothing about the edit either. Edits are
//! `concat_project` [`Command`]s carried as they are; projects, media,
//! templates, titles, cutouts and exports are `concat_host`'s. What this
//! crate owns is the choreography the window performs by hand - probe then
//! add, find masks and paint titles before rendering, save through the
//! session - stated once so a file exported here is the file the window
//! would have written.
//!
//! One [`Api`] holds one session per open project folder. It is not
//! thread-safe by design: a transport that serves several callers owns the
//! one `Api` and serialises through it, the way the window's event loop
//! does. A method that would keep everyone waiting - an export - runs as a
//! job on its own thread instead: [`Api::dispatch`] returns its name at
//! once and the job reports through the [`EventSink`] the API was made
//! with, from that thread, which is why the sink must be `Send + Sync`.

#[cfg(feature = "schema")]
mod contract;
mod frames;
mod jev;
mod job;
mod mask_track;
pub mod message;
mod ocr;
pub mod rpc;
mod search;
pub mod transcription;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use base64::Engine as _;
use concat_effects::Catalogue;
use concat_effects::manifest::Kind;
use concat_export::{ExportClip, ExportRequest};
pub use concat_host::AppDirs;
use concat_host::bridge::{AuthorityBridge, BridgeReply, BridgeRequest};
use concat_host::cutout::{self, AnalyseRequest, Cutouts};
use concat_host::export::{self, Exporter};
use concat_host::jobs::Claim as SlotClaim;
use concat_host::module_workspace::ModuleWorkspaceService;
use concat_host::preview::{FrameSpec, Monitor};
use concat_host::session::EditorView;
use concat_host::stabilize::{StabilizeRequest, Stabilizers};
use concat_host::templates::{self, SlotFill};
use concat_host::{ProjectInfo, Session, Titles, lock, media, projects};
use concat_project::authority::{AuthorityError, Submission};
pub use concat_project::authority::{EntryPoint, Principal};
use concat_project::model::VideoSettings;
use concat_project::modules::ModuleError;
pub use concat_project::request_identity;
use concat_project::request_identity::EpochStore;
use concat_project::{Command, Project};

pub use frames::{FrameSize, MAX_FRAMES_PER_CALL, MediaFrame, MediaFrames};
pub use mask_track::{MaskTrackStarted, MaskTrackState, MaskTrackStatus};
pub use message::{
    API_VERSION, ApiError, Dirs, Done, Enqueued, EnqueuedJob, ErrorCode, Event, ExportSpec, Fill,
    JobState, JobStatus, PackageInfo, ParamInfo, Picture, Reply, Request, Response, Started,
    VersionInfo, Written,
};
pub use message::{MAX_SOURCE_TIMES, SourceHit, SourceTime, SourceTimes};
pub use message::{Search, Searched};
pub use message::{
    SourceSegment, TranscriptionModels, TranscriptionStarted, TranscriptionState,
    TranscriptionStatus,
};
pub use ocr::{OcrStarted, OcrState, OcrStatus};
pub use search::Respond;
pub use transcription::{
    TranscriptSegment, Transcription, TranscriptionModel, TranscriptionOrder, TranscriptionStage,
};

/// The export sheet's middle quality, and what an export gets when the
/// caller says nothing.
const DEFAULT_CRF: u8 = 20;
/// The x264 preset every export uses unless told otherwise.
const DEFAULT_PRESET: &str = "medium";

/// What every build of the API serves, before what is decided by the
/// build or the embedder is added; see [`VersionInfo::capabilities`].
const CAPABILITIES: &[&str] = &[
    "events",
    "export-queue",
    "source-time",
    "jev",
    "media-frames",
    "ocr-redaction",
    "mask-tracking",
    // This transport has one shared token: the caller is the owner and no
    // delegated entry point exists. Named so a client never assumes
    // delegation silently.
    "shared-token",
];

/// The JSON Schema of [`Request`]: one alternative per method, each the
/// object its params are with `method` naming it, and every type a request
/// carries - an edit [`Command`] and all it holds - under `$defs`. The
/// descriptions are this crate's and `concat_project`'s doc comments, so
/// what a caller is told about a field is what its maintainer wrote next
/// to it. Generated, never written by hand: a method or a command field
/// added to the types is in the schema on the next build.
#[cfg(feature = "schema")]
pub use contract::contract_schema;

/// The JSON Schema of [`Request`] alone; see [`contract_schema`] for the
/// whole contract.
#[cfg(feature = "schema")]
pub fn request_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(Request)).unwrap_or_default()
}

/// Where a job's events go. Called from the job's thread, so a transport
/// that writes them to a caller locks its writer inside.
pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// The largest frame a preview or an export may ask for, a side: 8K, the
/// engine's own ceiling. A caller with the token is trusted to edit, not
/// to ask the machine for seventeen gigabytes of pixels (audit 2026-09-23,
/// #4).
pub const MAX_SIDE: u32 = concat_core::frame::MAX_SIDE;
/// The highest constant rate factor any codec here takes.
const MAX_CRF: u8 = 63;
/// The fastest frame rate an export may ask for.
const MAX_RATE: f64 = 240.0;

/// Who holds a project folder open on this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The window, on screen.
    Window,
    /// The API, for a caller on a socket.
    Api,
}

impl std::fmt::Display for Holder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Holder::Window => "the window",
            Holder::Api => "the API",
        })
    }
}

/// Why a project folder could not be claimed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The other side of this process has it: the window, or the API it
    /// serves.
    Here(lock::Owner),
    /// Another process has it - a second window, `concat --mcp`, the CLI -
    /// as its lock file says.
    Elsewhere(lock::Owner),
    /// This process took the operating-system lock but could not finish its
    /// owner record, so opening without a dependable lock is refused.
    Unsafe(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Here(owner) => {
                let holder = if owner.role == "window" {
                    Holder::Window
                } else {
                    Holder::Api
                };
                write!(f, "open in {holder}")?;
                if let Some(held) = owner.started_ms.map(held_for) {
                    write!(f, " (held {held})")?;
                }
                Ok(())
            }
            Refusal::Elsewhere(owner) if owner.is_unknown() => {
                f.write_str("being opened or closed by another Concat process right now")
            }
            Refusal::Elsewhere(owner) => {
                let what = match owner.role.as_str() {
                    "window" => "a Concat window",
                    "api" => "another Concat process's API",
                    _ => "another Concat process",
                };
                write!(f, "open in {what}")?;
                let held = owner.started_ms.map(held_for);
                match (owner.pid, held) {
                    (Some(pid), Some(held)) => write!(f, " (process {pid}, held {held})"),
                    (Some(pid), None) => write!(f, " (process {pid})"),
                    (None, Some(held)) => write!(f, " (held {held})"),
                    (None, None) => Ok(()),
                }
            }
            Refusal::Unsafe(why) => f.write_str(why),
        }
    }
}

/// How long a holder that began at `started_ms` (epoch milliseconds) has
/// held its project, in words a person or an agent reads: "for 12 minutes".
fn held_for(started_ms: u64) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0);
    held_between(started_ms, now_ms)
}

fn held_between(started_ms: u64, now_ms: u64) -> String {
    let minutes = now_ms.saturating_sub(started_ms) / 60_000;
    let (count, unit) = match minutes {
        0 => return "for under a minute".to_owned(),
        m if m < 60 => (m, "minute"),
        m if m < 48 * 60 => (m / 60, "hour"),
        m => (m / (24 * 60), "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("for {count} {unit}{plural}")
}

#[cfg(test)]
mod refusal_text_tests {
    use super::*;

    #[test]
    fn a_hold_reads_as_a_duration_not_a_timestamp() {
        let start = 1_730_000_000_000;
        assert_eq!(held_between(start, start + 30_000), "for under a minute");
        assert_eq!(held_between(start, start + 60_000), "for 1 minute");
        assert_eq!(held_between(start, start + 12 * 60_000), "for 12 minutes");
        assert_eq!(held_between(start, start + 3 * 3_600_000), "for 3 hours");
        assert_eq!(held_between(start, start + 3 * 86_400_000), "for 3 days");
        // A clock that went backwards is not a negative hold.
        assert_eq!(held_between(start, start - 5_000), "for under a minute");
    }

    #[test]
    fn another_process_refusal_names_its_role_process_and_hold() {
        let owner = lock::Owner {
            pid: Some(4242),
            role: "window".to_owned(),
            started_ms: Some(1_730_000_000_000),
        };
        let text = Refusal::Elsewhere(owner).to_string();
        assert!(
            text.starts_with("open in a Concat window (process 4242, held for "),
            "{text}"
        );
        assert!(!text.contains("1730000000000"), "{text}");

        let text = Refusal::Elsewhere(lock::Owner {
            pid: Some(4242),
            role: "api".to_owned(),
            started_ms: None,
        })
        .to_string();
        assert_eq!(text, "open in another Concat process's API (process 4242)");
    }

    /// A claim that lost the lock file to another process on every try
    /// knows no owner: the folder is busy, and waiting is what helps, not
    /// closing a process that cannot be named.
    #[test]
    fn a_refusal_that_names_nobody_says_the_project_is_busy() {
        let text = Refusal::Elsewhere(lock::Owner {
            pid: None,
            role: String::new(),
            started_ms: None,
        })
        .to_string();
        assert_eq!(
            text,
            "being opened or closed by another Concat process right now"
        );
        assert!(!text.contains("process ?"), "{text}");
    }
}

/// One claimed folder: who has it in this process, and the lock that
/// keeps every other process off it.
struct Claim {
    holder: Holder,
    owner: lock::Owner,
    /// `None` where the folder would not take a lock file - one that
    /// cannot be written - which costs the guard, not the open.
    _lock: Option<lock::ProjectLock>,
}

/// The project folders open on this machine and who has each, shared
/// between a window and the API it embeds, so neither opens a folder the
/// other is editing and saves over its work (audit 2026-09-23, #5). Cheap
/// to clone; every clone is the same register.
///
/// Each claimed folder is also locked against every other process
/// ([`lock::ProjectLock`]): a second window, `concat --mcp` working on its
/// own, the CLI. The lock goes with the claim, and with the process if it
/// dies, so a crash leaves a folder the next opener takes over.
#[derive(Clone, Default)]
pub struct OpenProjects(Arc<Mutex<BTreeMap<String, Claim>>>);

impl OpenProjects {
    /// Claims `path` for `holder`. Refused, naming who has it, when the
    /// other side of this process does or another process does; claiming
    /// again what one already holds is fine.
    pub fn claim(&self, path: &str, holder: Holder) -> Result<(), Refusal> {
        let key = key_of(path);
        let mut open = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match open.get(&key) {
            Some(claim) if claim.holder != holder => Err(Refusal::Here(claim.owner.clone())),
            Some(_) => Ok(()),
            None => {
                let role = match holder {
                    Holder::Window => "window",
                    Holder::Api => "api",
                };
                let lock = match lock::ProjectLock::acquire(Path::new(path), role) {
                    Ok(lock) => Some(lock),
                    Err(lock::LockError::Held(owner)) => return Err(Refusal::Elsewhere(owner)),
                    Err(lock::LockError::Unsafe(why)) => return Err(Refusal::Unsafe(why)),
                    // A folder that will not take the file: a read-only
                    // one, which nobody can save over anyway. Contention
                    // is never this: it comes back as `Held`.
                    Err(lock::LockError::Io(_)) => None,
                };
                let owner = lock
                    .as_ref()
                    .map(|lock| lock.owner().clone())
                    .unwrap_or_else(|| lock::Owner::now(role));
                open.insert(
                    key,
                    Claim {
                        holder,
                        owner,
                        _lock: lock,
                    },
                );
                Ok(())
            }
        }
    }

    /// Gives `path` back, whoever had it.
    pub fn release(&self, path: &str) {
        let key = key_of(path);
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&key);
    }

    /// Who has `path` open, if anyone.
    pub fn holder(&self, path: &str) -> Option<Holder> {
        let key = key_of(path);
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&key)
            .map(|claim| claim.holder)
    }
}

/// The shared slot a window bridge lives in: the window swaps the
/// bridge as its project changes, and an embedded API follows.
pub type DocumentBridgeSlot = Arc<Mutex<Option<Arc<AuthorityBridge>>>>;

/// The dispatcher: the open sessions and the services behind them.
pub struct Api {
    dirs: AppDirs,
    /// Open projects by canonical folder path.
    sessions: BTreeMap<String, Session>,
    /// The window's live-document bridge slot, when this API serves
    /// one: shared with the window, which swaps the bridge inside it
    /// as projects open and close, so this API need not be rebuilt.
    bridge_slot: Option<DocumentBridgeSlot>,
    /// Where this API may write: a created project, an instantiated
    /// template, an export or a preview file lands under one of these.
    /// Empty means anywhere, for the process's own owner at a terminal.
    roots: Vec<PathBuf>,
    /// Which project folders are open on this machine, across this API
    /// and a window it is embedded in.
    open: OpenProjects,
    /// Shared with the export threads, which paint an export's titles
    /// when its turn comes. Thread-safe by itself: no lock around it.
    titles: Arc<Titles>,
    cutouts: Arc<Cutouts>,
    stabilizers: Arc<Stabilizers>,
    monitor: Monitor,
    exporter: Exporter,
    events: EventSink,
    jobs: Jobs,
    /// Every job's last known state and each running one's stop flag, fed
    /// by the events on their way to `events`.
    book: Arc<job::Book>,
    /// [`VersionInfo::capabilities`], in the order they were added.
    capabilities: Vec<String>,
    /// The transcriber the embedder lent, if any, and its jobs.
    transcriptions: transcription::Transcriptions,
    /// The OCR job and the recognizer it runs.
    ocrs: ocr::Ocrs,
    mask_tracks: mask_track::MaskTracks,
    /// Where Jev's key is read from: the environment unless the embedder
    /// says otherwise ([`Api::read_jev_key_from`]).
    jev_keys: concat_host::jev::KeySource,
    jev_desktop: Option<Arc<concat_host::jev::DesktopControl>>,
    /// What Jev answered to searches, and the client they ask it with.
    searches: search::Searches,
    /// The module workspace service: lazily built, its own authority
    /// separate from every document session's.
    modules: Option<ModuleWorkspaceService>,
    /// An export to this output fails to start, as a thread that cannot
    /// be spawned would: how a test reaches that road.
    #[cfg(test)]
    refuse_launch: Option<String>,
}

/// A way to stop the jobs of one [`Api`] from any thread, without waiting
/// for its thread to be free: what a server that is shutting down calls
/// before it waits for that thread. Cheap to clone.
#[derive(Clone)]
pub struct Stopper {
    book: Arc<job::Book>,
    cutouts: Arc<Cutouts>,
    exporter: Exporter,
    transcriptions: Arc<transcription::Record>,
}

impl Stopper {
    /// Asks every job this API started to stop - its own and no other,
    /// even where the export slot is shared with a window: a running one
    /// at its next frame, a queued one at once, without waiting for
    /// whoever holds the slot. Each then ends with
    /// [`ErrorCode::Cancelled`]; a running transcription is stopped as
    /// `transcription.cancel` stops it. How many were queued or running.
    pub fn cancel_all(&self) -> usize {
        let live = self.book.cancel_all();
        if live > 0 {
            // A job still finding masks is in the analysis, not the
            // render; the analysis is this API's own.
            self.cutouts.cancel();
            self.exporter.wake();
        }
        live + self.transcriptions.cancel_running()
    }
}

impl Api {
    /// An API over this machine's app directories, reporting its jobs
    /// through `events`, decoding as the window does: on the platform's
    /// hardware where it is faster, a file it will not take in software.
    /// The window turns that on from its settings pane, which an agent's
    /// MCP server, the command line and the server never open, so their
    /// exports decoded on the CPU alone (concat-egy.1.3).
    pub fn new(events: EventSink) -> Result<Api, String> {
        concat_media::set_hardware_decode(true);
        Ok(Api::with_dirs(AppDirs::locate()?, events))
    }

    /// An API over the given directories: a test's scratch, or an embedder
    /// with a home of its own.
    pub fn with_dirs(dirs: AppDirs, events: EventSink) -> Api {
        let book = Arc::new(job::Book::default());
        let events: EventSink = {
            let book = Arc::clone(&book);
            Arc::new(move |event: Event| {
                book.record(&event);
                events(event);
            })
        };
        Api {
            book,
            titles: Arc::new(Titles::new(&dirs)),
            cutouts: Arc::new(Cutouts::new(&dirs.data)),
            stabilizers: Arc::new(Stabilizers::new()),
            monitor: Monitor::new(),
            exporter: Exporter::new(),
            sessions: BTreeMap::new(),
            bridge_slot: None,
            roots: Vec::new(),
            open: OpenProjects::default(),
            events,
            jobs: Jobs::default(),
            dirs,
            capabilities: CAPABILITIES.iter().map(|name| (*name).to_owned()).collect(),
            transcriptions: transcription::Transcriptions::default(),
            ocrs: ocr::Ocrs::default(),
            mask_tracks: mask_track::MaskTracks::default(),
            jev_keys: concat_host::jev::KeySource::default(),
            jev_desktop: None,
            searches: search::Searches::default(),
            modules: None,
            #[cfg(test)]
            refuse_launch: None,
        }
    }

    /// Serves document.* calls through the window's live-document bridge
    /// instead of this API's own sessions.
    pub fn with_bridge(mut self, bridge: AuthorityBridge) -> Api {
        self.bridge_slot = Some(Arc::new(Mutex::new(Some(Arc::new(bridge)))));
        self
    }

    /// Serves document.* calls through a bridge slot shared with the
    /// window: the window swaps the bridge inside the slot as projects
    /// open and close, and this API follows without being rebuilt.
    pub fn with_bridge_slot(mut self, slot: DocumentBridgeSlot) -> Api {
        self.bridge_slot = Some(slot);
        self
    }

    /// The bridge currently in the slot, when there is one.
    pub fn bridge(&self) -> Option<Arc<AuthorityBridge>> {
        let slot = self.bridge_slot.as_ref()?;
        let held = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        held.clone()
    }

    fn current_bridge(&self) -> Option<Arc<AuthorityBridge>> {
        self.bridge()
    }

    /// The directories this API works under.
    pub fn dirs(&self) -> &AppDirs {
        &self.dirs
    }

    /// Adds a name to [`VersionInfo::capabilities`]: what the transport
    /// or embedder around this API serves that the API cannot know of
    /// itself, such as the sockets it is listening on. A name already
    /// there is not repeated.
    pub fn add_capability(&mut self, name: &str) {
        if !self.capabilities.iter().any(|known| known == name) {
            self.capabilities.push(name.to_owned());
        }
    }

    /// What stops this API's jobs from another thread; see [`Stopper`].
    pub fn stopper(&self) -> Stopper {
        Stopper {
            book: Arc::clone(&self.book),
            cutouts: Arc::clone(&self.cutouts),
            exporter: self.exporter.clone(),
            transcriptions: self.transcriptions.record(),
        }
    }

    /// [`Request::ExportStatus`].
    pub fn job_status(&mut self, job: &str) -> Result<JobStatus, ApiError> {
        self.jobs.reap(&self.book);
        self.book.status(job).ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("no job {job}: it never ran, or ended long ago"),
            )
        })
    }

    /// [`Request::ExportList`].
    pub fn job_list(&mut self) -> Vec<JobStatus> {
        self.jobs.reap(&self.book);
        self.book.list()
    }

    /// The export slot, for an embedder that shares it with a window.
    pub fn exporter(&self) -> Exporter {
        self.exporter.clone()
    }

    /// Takes an embedder's export slot in place of its own, so "one export
    /// at a time" holds across a window and this API together.
    pub fn share_exporter(&mut self, exporter: Exporter) {
        self.exporter = exporter;
    }

    /// Takes an embedder's register of open projects in place of its own,
    /// so a folder the window has open is refused here, and the other way
    /// round.
    pub fn share_open_projects(&mut self, open: OpenProjects) {
        self.open = open;
    }

    /// Confines every write to `roots`: from here on a created project, an
    /// instantiated template, an export and a preview file must land under
    /// one of them, and any other path is `refused`. Reads - a probe, a
    /// project opened by path - are not confined. An empty list confines
    /// nothing, which is right for the process's own owner at a terminal
    /// and wrong for a socket.
    pub fn restrict_writes_to(&mut self, roots: Vec<PathBuf>) {
        self.roots = roots
            .into_iter()
            .map(|root| root.canonicalize().unwrap_or(root))
            .collect();
    }

    /// The roots writes are confined to; empty when they are not.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// `path` as somewhere this API may write, or why not.
    fn writable(&self, path: &str) -> Result<(), ApiError> {
        if self.roots.is_empty() {
            return Ok(());
        }
        let outside = || {
            let roots = self
                .roots
                .iter()
                .map(|root| root.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            ApiError::new(
                ErrorCode::Refused,
                format!("{path} is outside where this API writes ({roots})"),
            )
        };
        let given = Path::new(path);
        // A `..` past the part of the path that exists cannot be resolved
        // and would walk out of a root on paper while staying under it in
        // this check; there is no reason a caller needs one.
        if given
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err(outside());
        }
        let target = resolved(given);
        if self.roots.iter().any(|root| target.starts_with(root)) {
            Ok(())
        } else {
            Err(outside())
        }
    }

    /// How many jobs are still running.
    pub fn running(&mut self) -> usize {
        self.jobs.reap(&self.book);
        self.jobs.threads.len()
    }

    /// Waits for every running job to end. A transport calls this before
    /// it exits, so an export begun on its last line still finishes.
    pub fn finish(&mut self) {
        self.jobs.finish();
        self.transcriptions.finish();
        self.ocrs.finish();
        self.mask_tracks.finish();
    }

    /// Runs one request. The response is what the request is worth; a job
    /// it begins reports through the sink from then on.
    pub fn dispatch(&mut self, request: Request) -> Response {
        self.jobs.reap(&self.book);
        self.run(request).into()
    }

    fn run(&mut self, request: Request) -> Result<Reply, ApiError> {
        let view = |view: EditorView| Ok(Reply::View(Box::new(view)));
        if let Some(bridge) = self.current_bridge()
            && let Some(path) = Self::document_path(&request).map(str::to_owned)
        {
            if path != bridge.document_path() {
                return Err(ApiError::new(
                    ErrorCode::NotOpen,
                    format!("{path} is not the document this window has open"),
                ));
            }
            return Self::document_via_bridge(&bridge, request);
        }
        match request {
            Request::Version => Ok(Reply::Version(self.version())),
            Request::ProjectCreate {
                location,
                name,
                video,
            } => view(self.create(&location, &name, video.unwrap_or_default())?),
            Request::ProjectOpen { path } => view(self.open(&path)?),
            Request::ProjectClose { path, save } => {
                self.close(&path, save)?;
                Ok(Reply::Done(Done {}))
            }
            Request::ProjectList => Ok(Reply::Projects(self.recents())),
            Request::ProjectGet { path } => view(self.session(&path)?.view()),
            Request::ProjectDocument { path } => {
                Ok(Reply::Document(self.session(&path)?.document()))
            }
            Request::ProjectSave { path, name } => {
                self.save(&path, name.as_deref())?;
                Ok(Reply::Done(Done {}))
            }
            Request::ProjectSetVideo { path, video } => {
                view(self.session_mut(&path)?.set_video(video).map_err(refused)?)
            }
            Request::EditApply { path, command } => view(self.apply(&path, *command)?),
            Request::EditUndo { path } => view(self.session_mut(&path)?.undo()),
            Request::EditRedo { path } => view(self.session_mut(&path)?.redo()),
            Request::MediaProbe { path } => {
                Ok(Reply::Media(media::probe(&path).map_err(ApiError::failed)?))
            }
            Request::MediaImport { path, file } => view(self.import(&path, &file)?),
            Request::CatalogueList { kind, query: None } => {
                Ok(Reply::Packages(catalogue(kind.as_deref())?))
            }
            Request::TemplateList => Ok(Reply::Templates(templates::list(&self.dirs.config))),
            Request::TemplateInstantiate {
                template,
                location,
                name,
                fills,
            } => view(self.instantiate(&template, &location, &name, fills)?),
            Request::TemplateSave { path, name } => {
                Ok(Reply::Template(self.save_template(&path, &name)?))
            }
            Request::ExportRun { path, spec } => Ok(Reply::Started(self.export(&path, &spec)?)),
            Request::ExportCancel { job } => {
                self.cancel(&job)?;
                Ok(Reply::Done(Done {}))
            }
            Request::ExportStatus { job } => Ok(Reply::Job(self.job_status(&job)?)),
            Request::ExportList => Ok(Reply::Jobs(self.job_list())),
            Request::ExportEnqueue {
                path,
                release,
                jobs,
            } => Ok(Reply::Enqueued(self.enqueue(
                &path,
                &jobs,
                release.unwrap_or(false),
            )?)),
            Request::PreviewFrame {
                path,
                time,
                output,
                width,
                height,
            } => {
                let size = width.zip(height);
                match output {
                    Some(output) => Ok(Reply::Written(self.frame(&path, time, &output, size)?)),
                    None => Ok(Reply::Picture(self.picture(&path, time, size)?)),
                }
            }
            Request::TimelineMapSourceTime {
                path,
                media_id,
                source_times,
                timeline_id,
            } => Ok(Reply::SourceTimes(self.map_source_times(
                &path,
                &media_id,
                &source_times,
                timeline_id.as_deref(),
            )?)),
            Request::TranscriptionModels => {
                Ok(Reply::TranscriptionModels(self.transcription_models()?))
            }
            Request::TranscriptionStart {
                path,
                media_id,
                audio_stream,
                source_start,
                duration,
                model,
                language,
            } => Ok(Reply::TranscriptionStarted(self.transcription_start(
                &path,
                &media_id,
                transcription::Ask {
                    audio_stream,
                    source_start,
                    duration,
                    model,
                    language,
                },
            )?)),
            Request::TranscriptionStatus { job, from } => Ok(Reply::Transcription(
                self.transcription_status(job.as_deref(), from)?,
            )),
            Request::TranscriptionCancel { job } => Ok(Reply::Transcription(
                self.transcription_cancel(job.as_deref())?,
            )),
            Request::JevStatus => Ok(Reply::JevStatus(self.jev_status())),
            Request::TimelineChapters { path, timeline_id } => Ok(Reply::Chapters(
                self.chapters(&path, timeline_id.as_deref())?,
            )),
            Request::MediaFrames {
                path,
                media_id,
                every,
                start,
                end,
                times,
                size,
                format,
                from,
                limit,
            } => Ok(Reply::MediaFrames(self.media_frames(
                &path,
                &media_id,
                frames::Ask {
                    every,
                    start,
                    end,
                    times,
                    size,
                    format: format.unwrap_or_default(),
                    from: from.unwrap_or(0),
                    limit,
                },
            )?)),
            Request::CatalogueList {
                kind,
                query: Some(query),
            } => self.search_now(kind.as_deref(), &query),
            Request::OcrStart {
                path,
                media_id,
                rules,
                start,
                end,
                every,
                iou,
                bridge,
            } => Ok(Reply::OcrStarted(self.ocr_start(
                &path,
                &media_id,
                ocr::Ask {
                    rules,
                    start,
                    end,
                    every,
                    iou,
                    bridge,
                },
            )?)),
            Request::OcrStatus { job, from } => {
                Ok(Reply::Ocr(self.ocr_status(job.as_deref(), from)?))
            }
            Request::OcrCancel { job } => Ok(Reply::Ocr(self.ocr_cancel(job.as_deref())?)),
            Request::MaskTrackStart {
                path,
                media_id,
                seed_rect,
                space,
                unit,
                start,
                end,
                every,
                tolerance_px,
            } => Ok(Reply::MaskTrackStarted(self.mask_track_start(
                &path,
                &media_id,
                mask_track::Ask {
                    seed_rect,
                    space,
                    unit,
                    start,
                    end,
                    every,
                    tolerance_px,
                },
            )?)),
            Request::MaskTrackStatus { job } => {
                Ok(Reply::MaskTrack(self.mask_track_status(job.as_deref())?))
            }
            Request::MaskTrackCancel { job } => {
                Ok(Reply::MaskTrack(self.mask_track_cancel(job.as_deref())?))
            }
            // The transport authenticates the connection. This build has one
            // shared token, so an API attach is the owner; a request field can
            // never name a principal.
            Request::DocumentAttach { path } => Ok(Reply::AuthorityHandle(
                self.session(&path)?
                    .attach(Principal::Owner)
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentRead { path, handle } => Ok(Reply::AuthorityRead(
                self.session(&path)?
                    .scoped_view(&handle)
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentPrepare {
                path,
                handle,
                session_epoch,
                base_revision,
                operation_id,
                intent,
                payload_digest,
            } => Ok(Reply::AuthorityPrepared(
                self.session_mut(&path)?
                    .prepare(
                        &handle,
                        Submission {
                            session_epoch,
                            base_revision,
                            operation_id,
                            intent,
                            payload_digest,
                            prepared: None,
                        },
                    )
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentSubmit {
                path,
                handle,
                session_epoch,
                base_revision,
                operation_id,
                intent,
                payload_digest,
                prepared,
            } => Ok(Reply::AuthorityReceipt(
                self.session_mut(&path)?
                    .submit(
                        &handle,
                        Submission {
                            session_epoch,
                            base_revision,
                            operation_id,
                            intent,
                            payload_digest,
                            prepared,
                        },
                    )
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentOperation {
                path,
                handle,
                operation_id,
            } => Ok(Reply::AuthorityOperation(
                self.session(&path)?
                    .operation(&handle, &operation_id)
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentCancel {
                path,
                handle,
                operation_id,
            } => {
                self.session_mut(&path)?
                    .cancel(&handle, &operation_id)
                    .map_err(Self::document_refused)?;
                Ok(Reply::Done(Done {}))
            }
            Request::DocumentRevoke {
                path,
                handle,
                task_id,
            } => Ok(Reply::AuthorityRevoked(
                self.session_mut(&path)?
                    .revoke_task(&handle, &task_id)
                    .map_err(Self::document_refused)?,
            )),
            Request::DocumentUndo {
                path,
                handle,
                target,
                operation_id,
            } => Ok(Reply::AuthorityReceipt(
                self.session_mut(&path)?
                    .undo_receipt(&handle, &target, &operation_id)
                    .map_err(Self::document_refused)?,
            )),
            // The module workspace is its own authority, separate from
            // any document session: served in-process here, never routed
            // to the window's document bridge. The principal is the
            // transport's (this build's shared token attaches the owner);
            // a request field can never name one.
            Request::ModuleAttach => Ok(Reply::ModuleHandle(
                self.module_service()
                    .attach(
                        Principal::Owner,
                        concat_project::authority::ScopeGrant::owner(),
                    )
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleDiscover => Ok(Reply::ModuleDiscovery(
                concat_project::modules::discovery_json(self.module_service().workspace().limits()),
            )),
            Request::ModuleCreateDraft {
                handle,
                definition,
                resolver,
            } => Ok(Reply::ModuleDraft(
                self.module_service()
                    .create_draft(&handle, &definition, &resolver)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleTransformDraft {
                handle,
                draft,
                ops,
                resolver,
            } => Ok(Reply::ModuleDraft(
                self.module_service()
                    .transform_draft(&handle, &draft, ops, &resolver)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleReadDraft { handle, draft } => Ok(Reply::ModuleDefinition(
                self.module_service()
                    .read_draft(&handle, &draft)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleValidateDraft {
                handle,
                draft,
                resolver,
            } => Ok(Reply::ModuleEvidence(
                self.module_service()
                    .validate_draft(&handle, &draft, &resolver)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleShareDraft {
                handle,
                draft,
                to,
                access,
            } => {
                self.module_service()
                    .share_draft(&handle, &draft, to, access)
                    .map_err(Self::module_refused)?;
                Ok(Reply::Done(Done {}))
            }
            Request::ModuleCopyDraft { handle, draft, to } => Ok(Reply::ModuleDraft(
                self.module_service()
                    .copy_draft(&handle, &draft, &to)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModulePreparePublish {
                handle,
                draft,
                evidence,
                target,
                operation_id,
                task_id,
                resolver,
            } => Ok(Reply::ModuleStaged(
                self.module_service()
                    .prepare_publish(
                        &handle,
                        &draft,
                        &evidence,
                        &target,
                        &operation_id,
                        task_id.as_deref(),
                        &resolver,
                    )
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleCommitPublish { handle, staging_id } => Ok(Reply::ModuleReceipt(
                self.module_service()
                    .commit_publish(&handle, &staging_id)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModulePublish {
                handle,
                draft,
                evidence,
                target,
                operation_id,
                task_id,
                resolver,
            } => Ok(Reply::ModuleReceipt(
                self.module_service()
                    .publish(
                        &handle,
                        &draft,
                        &evidence,
                        &target,
                        &operation_id,
                        task_id.as_deref(),
                        &resolver,
                    )
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleOperation {
                handle,
                operation_id,
            } => Ok(Reply::ModuleReceipt(
                self.module_service()
                    .operation_outcome(&handle, &operation_id)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleCancel {
                handle,
                operation_id,
            } => {
                self.module_service()
                    .cancel_operation(&handle, &operation_id)
                    .map_err(Self::module_refused)?;
                Ok(Reply::Done(Done {}))
            }
            Request::ModuleRevokeTask { handle, task_id } => {
                self.module_service()
                    .revoke_task(&handle, &task_id)
                    .map_err(Self::module_refused)?;
                Ok(Reply::Done(Done {}))
            }
            Request::ModuleReadPublished { handle, digest } => Ok(Reply::ModulePublished(
                self.module_service()
                    .read_published(&handle, &digest)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleIngestResource {
                handle,
                descriptor,
                bytes_hex,
            } => {
                let bytes = hex_bytes(&bytes_hex)?;
                Ok(Reply::ModuleDigest(
                    self.module_service()
                        .ingest_resource(&handle, descriptor, &bytes)
                        .map_err(Self::module_refused)?,
                ))
            }
            Request::ModuleBuildPackage {
                handle,
                definition,
                resolver,
            } => Ok(Reply::ModulePackage(
                self.module_service()
                    .build_package(&handle, &definition, &resolver)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleOpenPackage { handle, text } => Ok(Reply::ModuleParsedPackage(
                self.module_service()
                    .open_package(&handle, &text)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModulePrepareDelivery { handle, digest } => Ok(Reply::ModuleStaged(
                self.module_service()
                    .prepare_delivery(&handle, &digest)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleDeliver {
                handle,
                delivery_id,
            } => Ok(Reply::ModulePackage(
                self.module_service()
                    .deliver(&handle, &delivery_id)
                    .map_err(Self::module_refused)?,
            )),
            Request::ModuleNodeSchema { kind } => Ok(Reply::ModuleDiscovery(
                concat_project::modules::node_schema(&kind).map_err(Self::module_refused)?,
            )),
        }
    }

    /// Hands a `document.*` request for the window's document to a
    /// thread of its own, which asks the bridge and answers when the
    /// window does, and returns `None` - nothing left for
    /// [`dispatch`](Api::dispatch) to run here. What the hub calls after
    /// [`search_later`](Api::search_later), so a document request
    /// waiting on the window holds up no later cancel, revoke or
    /// lookup, and this thread never waits for the window itself. A
    /// thread that cannot be started answers the caller at once, as a
    /// terminal scheduling failure. Without a bridge for this path,
    /// hands both back for dispatch.
    pub fn document_later(
        &mut self,
        request: Request,
        respond: search::Respond,
    ) -> Option<(Request, search::Respond)> {
        let Some(bridge) = self.current_bridge() else {
            return Some((request, respond));
        };
        let Some(path) = Self::document_path(&request) else {
            return Some((request, respond));
        };
        if path != bridge.document_path() {
            return Some((request, respond));
        }
        // The thread owns the request and the reply; on a scheduling
        // failure the closure is dropped unrun, so both ride in a slot
        // the failure branch can still take them back from and answer.
        let held = Arc::new(Mutex::new(Some((request, respond))));
        let worker = {
            let held = Arc::clone(&held);
            let bridge = Arc::clone(&bridge);
            move || {
                let Some((request, respond)) = held
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .take()
                else {
                    return;
                };
                let response: Response = Self::document_via_bridge(&bridge, request).into();
                respond(response);
            }
        };
        match std::thread::Builder::new()
            .name("concat document".to_owned())
            .spawn(worker)
        {
            Ok(_) => None,
            Err(_) => {
                let back = held
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .take();
                if let Some((_, respond)) = back {
                    respond(Response::Error(ApiError::new(
                        ErrorCode::Failed,
                        "could not schedule the document request",
                    )));
                }
                None
            }
        }
    }

    /// The document method's path, if it is one.
    fn document_path(request: &Request) -> Option<&str> {
        match request {
            Request::DocumentAttach { path }
            | Request::DocumentRead { path, .. }
            | Request::DocumentPrepare { path, .. }
            | Request::DocumentSubmit { path, .. }
            | Request::DocumentOperation { path, .. }
            | Request::DocumentCancel { path, .. }
            | Request::DocumentRevoke { path, .. }
            | Request::DocumentUndo { path, .. } => Some(path),
            _ => None,
        }
    }

    /// Runs a document method on the window's own session, through the
    /// bounded bridge. The API thread never touches that session.
    fn document_via_bridge(bridge: &AuthorityBridge, request: Request) -> Result<Reply, ApiError> {
        let asked = match request {
            Request::DocumentAttach { .. } => BridgeRequest::Attach {
                principal: Principal::Owner,
            },
            Request::DocumentRead { handle, .. } => BridgeRequest::Read { handle },
            Request::DocumentPrepare {
                handle,
                session_epoch,
                base_revision,
                operation_id,
                intent,
                payload_digest,
                ..
            } => BridgeRequest::Prepare {
                handle,
                submission: Submission {
                    session_epoch,
                    base_revision,
                    operation_id,
                    intent,
                    payload_digest,
                    prepared: None,
                },
            },
            Request::DocumentSubmit {
                handle,
                session_epoch,
                base_revision,
                operation_id,
                intent,
                payload_digest,
                prepared,
                ..
            } => BridgeRequest::Submit {
                handle,
                submission: Submission {
                    session_epoch,
                    base_revision,
                    operation_id,
                    intent,
                    payload_digest,
                    prepared,
                },
            },
            Request::DocumentOperation {
                handle,
                operation_id,
                ..
            } => BridgeRequest::Operation {
                handle,
                operation_id,
            },
            Request::DocumentCancel {
                handle,
                operation_id,
                ..
            } => BridgeRequest::Cancel {
                handle,
                operation_id,
            },
            Request::DocumentRevoke {
                handle, task_id, ..
            } => BridgeRequest::Revoke { handle, task_id },
            Request::DocumentUndo {
                handle,
                target,
                operation_id,
                ..
            } => BridgeRequest::Undo {
                handle,
                target,
                operation_id,
            },
            _ => unreachable!("only document methods are routed here"),
        };
        Ok(match bridge.request(asked) {
            BridgeReply::Handle(handle) => Reply::AuthorityHandle(handle),
            BridgeReply::Read(view) => Reply::AuthorityRead(view),
            BridgeReply::Prepared(prepared) => Reply::AuthorityPrepared(prepared),
            BridgeReply::Receipt(receipt) => Reply::AuthorityReceipt(receipt),
            BridgeReply::Cancelled(receipt) => Reply::AuthorityOperation(receipt),
            BridgeReply::Operation(receipt) => Reply::AuthorityOperation(receipt),
            BridgeReply::Revoked(outcome) => Reply::AuthorityRevoked(outcome),
            BridgeReply::Busy => {
                return Err(ApiError::new(
                    ErrorCode::Busy,
                    "busy: userInteractionPending; finish the edit in the window, then read and prepare again",
                ));
            }
            BridgeReply::Full => {
                return Err(ApiError::new(
                    ErrorCode::Busy,
                    "the document bridge is at its finite limit; nothing was changed",
                ));
            }
            BridgeReply::Closed => {
                return Err(ApiError::new(
                    ErrorCode::Refused,
                    "the document session changed; attach again",
                ));
            }
            BridgeReply::TimedOut => {
                return Err(ApiError::new(
                    ErrorCode::Busy,
                    "the window did not answer in time; the operation may still commit, so look it up instead of assuming it did not",
                ));
            }
            BridgeReply::Refused(error) => return Err(Self::document_refused(error)),
        })
    }

    /// Maps an authority refusal onto the API's finite error model. No
    /// message carries a credential, a snapshot or unauthorized data.
    fn document_refused(error: AuthorityError) -> ApiError {
        match error {
            AuthorityError::Unauthorized => ApiError::new(
                ErrorCode::Unauthorized,
                "the caller is not authorized for this document entry",
            ),
            AuthorityError::WrongEpoch { .. } => ApiError::new(
                ErrorCode::Refused,
                "the document session changed; attach again",
            ),
            AuthorityError::RevisionConflict { expected, actual } => ApiError::new(
                ErrorCode::Refused,
                format!("revision conflict: based on {expected}, the document is {actual}"),
            ),
            AuthorityError::ScopeViolation { .. } => ApiError::new(
                ErrorCode::Refused,
                "the operation is outside the caller's grant",
            ),
            AuthorityError::PayloadMismatch => {
                ApiError::invalid("the payload digest does not match the canonical intent")
            }
            AuthorityError::OperationConflict => ApiError::new(
                ErrorCode::Refused,
                "the operation id was used for another intent",
            ),
            AuthorityError::ResourceLimit => ApiError::new(
                ErrorCode::Busy,
                "the document authority is at a finite limit; nothing was changed",
            ),
            AuthorityError::TaskRevoked => {
                ApiError::new(ErrorCode::Refused, "the task grant is revoked")
            }
            AuthorityError::TaskNotFound => {
                ApiError::new(ErrorCode::NotFound, "no such task grant")
            }
            AuthorityError::Cancelled => {
                ApiError::new(ErrorCode::Cancelled, "the operation was cancelled")
            }
            AuthorityError::AlreadyCommitted(_) => ApiError::new(
                ErrorCode::Refused,
                "the operation already committed; look it up instead of cancelling",
            ),
            AuthorityError::UndoConflict => ApiError::new(
                ErrorCode::Refused,
                "the receipt is not the top of history, or a later revision exists",
            ),
            AuthorityError::UnknownPrepared => ApiError::new(
                ErrorCode::Refused,
                "the prepared handle is unknown, expired or not this caller's",
            ),
            AuthorityError::InvalidCommand(why) => {
                ApiError::invalid(format!("invalid document command: {why}"))
            }
            AuthorityError::DependencyMissing(id) => ApiError::new(
                ErrorCode::Refused,
                format!("dependency {id} has not committed"),
            ),
        }
    }

    /// The module workspace service, built on first module use. It is
    /// its own authority (epoch 1 of this process's module workspace),
    /// independent of every document session.
    fn module_service(&mut self) -> &mut ModuleWorkspaceService {
        self.modules.get_or_insert_with(|| {
            ModuleWorkspaceService::new("module-workspace", 1, Self::module_limits())
        })
    }

    fn module_limits() -> concat_project::modules::Limits {
        concat_project::modules::Limits::default()
    }

    /// Maps a module refusal onto the API's finite error model. No
    /// message carries snapshot content, private locators or another
    /// principal's data: unreadable and unknown digests answer alike.
    ///
    /// What is wrong with the definition itself leads with the code of the
    /// refusal, as decoding one does.
    fn module_refused(error: ModuleError) -> ApiError {
        let code = error.code();
        let is_capacity = error.is_capacity();
        match error {
            ModuleError::ScopeViolation => ApiError::new(
                ErrorCode::Unauthorized,
                "the caller is not authorized for this module entry",
            ),
            // Of the caller's own request and publications, and no other's.
            ModuleError::DependencyRefused(_) => {
                ApiError::new(ErrorCode::Unauthorized, error.to_string())
            }
            ModuleError::NotReadable => ApiError::new(ErrorCode::NotFound, "not readable"),
            ModuleError::SessionChanged => ApiError::new(
                ErrorCode::Refused,
                "the module session changed; attach again",
            ),
            ModuleError::Cancelled => {
                ApiError::new(ErrorCode::Cancelled, "the operation was cancelled")
            }
            ModuleError::ResourceLimit(what) => {
                let most = Self::module_limits().named(what);
                let most = most.map_or(String::new(), |most| format!(" of {most}"));
                let over = format!("{code}: over the {what} limit{most} for");
                if is_capacity {
                    let why = format!("{over} the whole workspace; nothing was changed");
                    ApiError::new(ErrorCode::Busy, why)
                } else {
                    ApiError::invalid(format!("{over} one definition or batch"))
                }
            }
            ModuleError::LabelConflict => ApiError::new(
                ErrorCode::Refused,
                "the scoped label already names a different definition",
            ),
            ModuleError::OperationCollision => ApiError::new(
                ErrorCode::Refused,
                "the operation id was used for another intent",
            ),
            ModuleError::EvidenceMismatch => ApiError::new(
                ErrorCode::Refused,
                "validation evidence does not match the current graph; validate again",
            ),
            ModuleError::EmptyGraph => ApiError::invalid("an empty graph cannot be published"),
            // The digest is of what the caller gave or can read, and the same is
            // said of one that exists where they cannot see it.
            ModuleError::MissingDependency(_) => {
                let help = "attach or publish the definition, or ingest the resource (publishing a digest again does not change who can read it)";
                let why = format!("{code}: nothing you can read has the digest {error}; {help}");
                ApiError::new(ErrorCode::Refused, why)
            }
            ModuleError::AssetMismatch(_) => ApiError::invalid(
                "a definition or resource does not match the digest or descriptor it is given under",
            ),
            ModuleError::StoreFault => ApiError::new(
                ErrorCode::Failed,
                "a recoverable module store failure happened before commit; nothing was published",
            ),
            unsupported @ ModuleError::UnsupportedCapability(_) => {
                ApiError::new(ErrorCode::Refused, format!("{code}: {unsupported}"))
            }
            other => ApiError::invalid(format!("{code}: {other}")),
        }
    }

    /// [`Request::Version`].
    pub fn version(&self) -> VersionInfo {
        VersionInfo {
            api_version: API_VERSION.to_owned(),
            concat: env!("CARGO_PKG_VERSION").to_owned(),
            dirs: Dirs::from(&self.dirs),
            capabilities: {
                let mut capabilities = self.capabilities.clone();
                if self.monitor.has_gpu() {
                    capabilities.push("gpu".to_owned());
                }
                if concat_media::hardware_decode() {
                    capabilities.push("hardware-decode".to_owned());
                }
                capabilities
            },
        }
    }

    /// [`Request::ProjectCreate`]: the folder, its manifest, and a session
    /// on it, remembered in recents like a project the window made.
    pub fn create(
        &mut self,
        location: &str,
        name: &str,
        video: VideoSettings,
    ) -> Result<EditorView, ApiError> {
        self.writable(location)?;
        let info = projects::create(
            location,
            name,
            video.width,
            video.height,
            video.rate_num,
            video.rate_den,
            video.canvas,
        )
        .map_err(ApiError::failed)?;
        self.adopt(info)
    }

    /// [`Request::ProjectOpen`].
    pub fn open(&mut self, path: &str) -> Result<EditorView, ApiError> {
        let key = key_of(path);
        if let Some(session) = self.sessions.get(&key) {
            return Ok(session.view());
        }
        let info = projects::open(path).map_err(ApiError::failed)?;
        self.adopt(info)
    }

    /// Opens a session on a project the host just described and puts it at
    /// the front of the recents list.
    fn adopt(&mut self, info: ProjectInfo) -> Result<EditorView, ApiError> {
        if let Err(refusal) = self.open.claim(&info.path, Holder::Api) {
            // A window holding it is the case an agent meets: say how to
            // go through that window instead of around it.
            let how = match &refusal {
                Refusal::Elsewhere(owner) if owner.role == "window" => {
                    ". To work on it from an agent, turn on Settings > Automation in that window and run the agent with `concat --mcp window`; the project on screen stays the window's until live mode lands"
                }
                Refusal::Elsewhere(owner) if owner.is_unknown() => ". Try again in a moment",
                Refusal::Elsewhere(_) => ". Close it there first",
                Refusal::Here(_) | Refusal::Unsafe(_) => "",
            };
            return Err(ApiError::new(
                ErrorCode::Refused,
                format!("{} is {refusal}{how}", info.path),
            ));
        }
        // A persisted, monotonic epoch: a restart never reuses one. If the
        // config folder cannot be written, opening still edits with a fresh
        // process epoch rather than failing the whole project.
        let epoch = EpochStore::new(self.dirs.config.join("authority-epoch")).next();
        let session = match epoch {
            Ok(epoch) => Session::open_info_with_epoch(&info, epoch),
            Err(_) => Session::open_info(&info),
        };
        let session = match session {
            Ok(session) => session,
            Err(error) => {
                self.open.release(&info.path);
                return Err(ApiError::failed(error));
            }
        };
        // Recents are a convenience for the launch screen; a machine whose
        // config folder cannot be written still edits.
        let _ = projects::remember(&self.dirs.config, &info);
        let view = session.view();
        self.sessions.insert(key_of(&info.path), session);
        Ok(view)
    }

    /// [`Request::ProjectClose`].
    pub fn close(&mut self, path: &str, save: bool) -> Result<(), ApiError> {
        if save {
            self.save(path, None)?;
        }
        let closed = self
            .sessions
            .remove(&key_of(path))
            .map(drop)
            .ok_or_else(|| not_open(path));
        if closed.is_ok() {
            self.open.release(path);
        }
        closed
    }

    /// [`Request::ProjectList`].
    pub fn recents(&self) -> Vec<ProjectInfo> {
        projects::list(&self.dirs.config)
    }

    /// [`Request::ProjectSave`].
    pub fn save(&mut self, path: &str, name: Option<&str>) -> Result<(), ApiError> {
        self.session_mut(path)?.save(name).map_err(ApiError::failed)
    }

    /// [`Request::EditApply`].
    pub fn apply(&mut self, path: &str, command: Command) -> Result<EditorView, ApiError> {
        self.session_mut(path)?.apply(command).map_err(refused)
    }

    /// [`Request::MediaImport`]: the probe and the add, as one.
    pub fn import(&mut self, path: &str, file: &str) -> Result<EditorView, ApiError> {
        let item = media::probe(file).map_err(ApiError::failed)?.to_new_media();
        self.apply(path, Command::AddMedia { item })
    }

    /// [`Request::TemplateInstantiate`].
    pub fn instantiate(
        &mut self,
        template: &str,
        location: &str,
        name: &str,
        fills: Vec<Fill>,
    ) -> Result<EditorView, ApiError> {
        self.writable(location)?;
        // Every file is probed before anything is made, so a bad path
        // refuses the whole request rather than leaving a folder behind.
        let fills = fills
            .into_iter()
            .map(|fill| {
                Ok(SlotFill {
                    media_id: fill.media_id,
                    item: media::probe(&fill.file)
                        .map_err(ApiError::failed)?
                        .to_new_media(),
                })
            })
            .collect::<Result<Vec<SlotFill>, ApiError>>()?;
        let info =
            templates::instantiate(template, location, name, fills).map_err(ApiError::failed)?;
        self.adopt(info)
    }

    /// [`Request::TemplateSave`].
    pub fn save_template(
        &mut self,
        path: &str,
        name: &str,
    ) -> Result<concat_host::templates::TemplateInfo, ApiError> {
        let session = self.session(path)?;
        templates::save(
            &self.dirs.config,
            &session.document(),
            &session.settings(),
            session.path(),
            name,
        )
        .map_err(ApiError::failed)
    }

    /// [`Request::ExportRun`]: what the window's Export sheet does, in its
    /// order, on a thread of its own. Masks first, because the frame loop
    /// reads whatever is in the project's cache and draws the picture as
    /// shot where there is none; then the render, with the titles already
    /// painted here and rejoining the clip list as stills.
    pub fn export(&mut self, path: &str, spec: &ExportSpec) -> Result<Started, ApiError> {
        let prepared = self.prepare(path, spec)?;
        let analysis = prepared.analysis;
        let mut started = self.launch(prepared, spec.queue.unwrap_or(false))?;
        if spec.release.unwrap_or(false) {
            let reason = self.release(&started.path, analysis);
            started.released = reason.is_none();
            started.reason = reason.map(str::to_owned);
        }
        Ok(started)
    }

    /// Lets go of the project at `path` after its exports were accepted,
    /// as `project.close` without saving does, or says why not: a job on
    /// it needs cutout or stabilize analysis, whose caches the window's
    /// own analysis would write at the same time (DD-7), or the session
    /// has edits nobody saved, which nothing here saves for the caller
    /// (DD-8). Analysis first: it is the one that harms a render.
    /// `analysis` says the exports just accepted need it themselves:
    /// asked of them directly, since one that failed at once is no longer
    /// in the book to be asked.
    fn release(&mut self, path: &str, analysis: bool) -> Option<&'static str> {
        if analysis || self.book.analysis_on(path) {
            return Some("analysis-cache");
        }
        if self.session(path).is_ok_and(Session::unsaved) {
            return Some("unsaved");
        }
        // The session was there a moment ago; were it not, there would be
        // nothing of this API's left holding the project anyway.
        let _ = self.close(path, false);
        None
    }

    /// [`Request::ExportEnqueue`]: several exports of one project, each
    /// checked as [`Api::export`] checks one before any is started, then
    /// queued in the order given, and the project released once, after.
    pub fn enqueue(
        &mut self,
        path: &str,
        specs: &[ExportSpec],
        release: bool,
    ) -> Result<Enqueued, ApiError> {
        if specs.is_empty() {
            return Err(ApiError::invalid("jobs is empty: name one export or more"));
        }
        for (index, spec) in specs.iter().enumerate() {
            if specs[..index]
                .iter()
                .any(|earlier| earlier.output == spec.output)
            {
                return Err(ApiError::invalid(format!(
                    "jobs[{index}]: {} is written by an earlier job too",
                    spec.output
                )));
            }
        }
        let at = |index: usize| {
            move |error: ApiError| {
                ApiError::new(error.code, format!("jobs[{index}]: {}", error.message))
            }
        };
        let prepared = specs
            .iter()
            .enumerate()
            .map(|(index, spec)| self.prepare(path, spec).map_err(at(index)))
            .collect::<Result<Vec<_>, _>>()?;
        let analysis = prepared.iter().any(|one| one.analysis);
        let mut jobs: Vec<Started> = Vec::with_capacity(prepared.len());
        for (index, one) in prepared.into_iter().enumerate() {
            match self.launch(one, true) {
                Ok(started) => jobs.push(started),
                Err(error) => {
                    // All or nothing: those of the batch already started
                    // stop, the one holding the slot included.
                    for started in &jobs {
                        if let Some(flag) = self.book.flag(&started.job) {
                            flag.store(true, Ordering::Relaxed);
                        }
                    }
                    self.exporter.wake();
                    return Err(at(index)(error));
                }
            }
        }
        let path = jobs
            .first()
            .map(|started| started.path.clone())
            .unwrap_or_default();
        let reason = if release {
            self.release(&path, analysis)
        } else {
            None
        };
        Ok(Enqueued {
            jobs: jobs
                .into_iter()
                .map(|started| EnqueuedJob {
                    job: started.job,
                    output: started.output,
                })
                .collect(),
            released: release && reason.is_none(),
            reason: reason.map(str::to_owned),
        })
    }

    /// Checks an export, as of now, and takes what it will render: a copy
    /// of the project with the exported timeline active, and the settled
    /// spec. Nothing is started.
    fn prepare(&self, path: &str, spec: &ExportSpec) -> Result<Prepared, ApiError> {
        self.writable(&spec.output)?;
        let session = self.session(path)?;
        let project = exported(session.project(), spec.timeline_id.as_deref())?;
        let timeline = project.active();
        if timeline.clips.is_empty() {
            return Err(ApiError::new(
                ErrorCode::Refused,
                "There is nothing on the timeline to export",
            ));
        }
        let settings = timeline.video;
        let (width, height) = checked_size(
            spec.width.unwrap_or(settings.width),
            spec.height.unwrap_or(settings.height),
        )?;
        if let Some(crf) = spec.crf
            && crf > MAX_CRF
        {
            return Err(ApiError::invalid(format!("crf {crf} is over {MAX_CRF}")));
        }
        let rate_num = spec.rate_num.unwrap_or(settings.rate_num);
        let rate_den = spec.rate_den.unwrap_or(settings.rate_den);
        checked_rate(rate_num, rate_den)?;
        let hdr = settings.color_space.is_hdr() && spec.hdr.unwrap_or(true);
        let codec = match spec.codec.as_deref() {
            None if hdr => export::VideoCodec::Hevc,
            None => export::VideoCodec::H264,
            Some(name) => export::VideoCodec::parse(name).ok_or_else(|| {
                ApiError::invalid(format!(
                    "unknown codec {name:?}: h264, hevc, av1, prores-4444 or vp9-alpha"
                ))
            })?,
        };
        if hdr && codec == export::VideoCodec::H264 {
            return Err(ApiError::invalid(
                "H.264 does not carry HDR: hevc or av1, or hdr false for SDR".to_owned(),
            ));
        }
        let color_range = match spec.color_range.as_deref() {
            None => export::ColorRange::Limited,
            Some(name) => export::ColorRange::parse(name).ok_or_else(|| {
                ApiError::invalid(format!("unknown colour range {name:?}: limited or full"))
            })?,
        };
        let host_spec = export::ExportSpec {
            output: spec.output.clone(),
            crf: spec.crf.unwrap_or(DEFAULT_CRF),
            preset: spec
                .preset
                .clone()
                .unwrap_or_else(|| DEFAULT_PRESET.to_owned()),
            codec,
            ten_bit: spec.ten_bit.unwrap_or(false),
            rate_mode: export::RateMode::Vbr,
            bitrate_kbps: 0,
            color_range,
            hdr,
        };

        let project_path = session.path().to_owned();
        let folder = PathBuf::from(&project_path);
        // The same lists the job's pre-analysis is drawn from: a timeline
        // with any cutout or stabilized clip writes those caches.
        let analysis = !Cutouts::requests(&project, &folder).is_empty()
            || !Stabilizers::requests(&project, &folder).is_empty();
        Ok(Prepared {
            path: project_path,
            output: spec.output.clone(),
            snapshot: Snapshot {
                project,
                folder,
                spec: host_spec,
                size: (width, height),
                rate: (rate_num, rate_den),
            },
            analysis,
        })
    }

    /// Starts a prepared export's job - running, or queued behind the
    /// slot's holder when `queue` - without letting go of the project.
    fn launch(&mut self, prepared: Prepared, queue: bool) -> Result<Started, ApiError> {
        #[cfg(test)]
        if self.refuse_launch.as_deref() == Some(prepared.output.as_str()) {
            return Err(ApiError::failed(
                "could not start the export: refused by the test",
            ));
        }
        // A job that does not wait is refused while the slot is held or
        // anyone waits for it; one that waits holds a free slot at once,
        // so its reply already says running, or takes a ticket in line.
        let claim = if queue {
            self.exporter
                .enqueue(Arc::new(AtomicBool::new(false)))
                .map_err(ApiError::failed)?
        } else {
            SlotClaim::Now(
                self.exporter
                    .begin()
                    .map_err(|message| ApiError::new(ErrorCode::Busy, message))?,
            )
        };
        let (cancel, status): (_, fn(&str, &str, &str) -> JobStatus) = match &claim {
            SlotClaim::Now(slot) => (slot.cancel_handle(), JobStatus::running),
            SlotClaim::Queued(ticket) => (ticket.cancel_handle(), JobStatus::queued),
        };
        let started = Started {
            job: self.jobs.mint(),
            path: prepared.path,
            output: prepared.output,
            released: false,
            reason: None,
        };
        self.book.start(
            status(&started.job, &started.path, &started.output),
            cancel,
            prepared.analysis,
        );
        let job = ExportJob {
            name: started.job.clone(),
            path: started.path.clone(),
            snapshot: prepared.snapshot,
            titles: Arc::clone(&self.titles),
            cutouts: Arc::clone(&self.cutouts),
            stabilizers: Arc::clone(&self.stabilizers),
            events: Arc::clone(&self.events),
        };
        let book = Arc::clone(&self.book);
        let name = started.job.clone();
        let thread = std::thread::Builder::new()
            .name(format!("export {}", started.job))
            .spawn({
                let book = Arc::clone(&self.book);
                move || job.take(claim, &book)
            })
            .map_err(|error| {
                book.abandon(&name);
                ApiError::failed(format!("could not start the export: {error}"))
            })?;
        self.jobs.threads.push((started.job.clone(), thread));
        Ok(started)
    }

    /// [`Request::ExportCancel`]: raises the named job's own flag and no
    /// other - not that of an export the window started in the shared
    /// slot. A queued job is woken to leave the line at once; a running
    /// one stops at its next check.
    pub fn cancel(&mut self, job: &str) -> Result<(), ApiError> {
        self.jobs.reap(&self.book);
        let flag = self.book.flag(job).ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("no job {job} is queued or running"),
            )
        })?;
        flag.store(true, Ordering::Relaxed);
        if self.exporter.holds(&flag) {
            // Holding the slot, it can be in its analysis ahead of the
            // render, which the analysis's own cancel stops sooner.
            self.cutouts.cancel();
            self.stabilizers.cancel();
        }
        self.exporter.wake();
        Ok(())
    }

    /// The timeline's titles painted for a `width` × `height` frame, as
    /// the stills that stand in for them.
    fn title_clips(&self, session: &Session, width: u32, height: u32) -> Vec<ExportClip> {
        self.titles
            .clips(session.project(), width, height)
            .into_iter()
            .map(|title| title.clip)
            .collect()
    }

    /// [`Request::PreviewFrame`] with an output: the paused monitor's true
    /// frame, to a file.
    pub fn frame(
        &mut self,
        path: &str,
        time: f64,
        output: &str,
        size: Option<(u32, u32)>,
    ) -> Result<Written, ApiError> {
        self.writable(output)?;
        let (width, height, pixels) = self.pixels(path, time, size)?;
        write_png(Path::new(output), width, height, &pixels)?;
        Ok(Written {
            path: output.to_owned(),
            width,
            height,
        })
    }

    /// [`Request::PreviewFrame`] without one: the same frame, inline.
    pub fn picture(
        &mut self,
        path: &str,
        time: f64,
        size: Option<(u32, u32)>,
    ) -> Result<Picture, ApiError> {
        let (width, height, pixels) = self.pixels(path, time, size)?;
        let mut png = Vec::new();
        encode_png(&mut png, width, height, &pixels)
            .map_err(|error| ApiError::failed(format!("could not encode the frame: {error}")))?;
        Ok(Picture {
            width,
            height,
            png: base64::engine::general_purpose::STANDARD.encode(png),
        })
    }

    /// The composited RGBA frame at `time`.
    fn pixels(
        &mut self,
        path: &str,
        time: f64,
        size: Option<(u32, u32)>,
    ) -> Result<(u32, u32, Vec<u8>), ApiError> {
        let session = self.session(path)?;
        let settings = session.settings();
        let (width, height) = size.unwrap_or((settings.width, settings.height));
        let (width, height) = checked_size(width, height)?;
        let mut clips = session.flattened_clips();
        clips.extend(self.title_clips(session, width, height));
        let pixels = self
            .monitor
            .frame(
                Arc::new(clips),
                &settings,
                FrameSpec {
                    time,
                    width,
                    height,
                    moving: false,
                    proxy: false,
                    color_space: session.video().color_space,
                    canvas: session.video().canvas,
                    nearest: false,
                },
            )
            .map_err(ApiError::failed)?;
        Ok((width, height, pixels))
    }

    fn session(&self, path: &str) -> Result<&Session, ApiError> {
        self.sessions
            .get(&key_of(path))
            .ok_or_else(|| not_open(path))
    }

    fn session_mut(&mut self, path: &str) -> Result<&mut Session, ApiError> {
        self.sessions
            .get_mut(&key_of(path))
            .ok_or_else(|| not_open(path))
    }

    /// [`Request::TimelineChapters`]: the project layer writes them; this
    /// only finds the timeline, and touches nothing.
    fn chapters(
        &self,
        path: &str,
        timeline_id: Option<&str>,
    ) -> Result<concat_project::commands::Chapters, ApiError> {
        let project = self.session(path)?.project();
        let timeline = match timeline_id {
            Some(id) => project
                .timelines
                .iter()
                .find(|timeline| timeline.id == id)
                .ok_or_else(|| {
                    ApiError::new(
                        ErrorCode::NotFound,
                        format!("no timeline {id:?} in this project"),
                    )
                })?,
            None => project.active(),
        };
        concat_project::commands::chapters(timeline)
            .map_err(|why| ApiError::invalid(why.to_string()))
    }

    /// [`Request::TimelineMapSourceTime`]: asks the project layer, which
    /// asks the engine, and touches nothing.
    fn map_source_times(
        &self,
        path: &str,
        media_id: &str,
        source_times: &[f64],
        timeline_id: Option<&str>,
    ) -> Result<SourceTimes, ApiError> {
        let project = self.session(path)?.project();
        if !project.media.iter().any(|media| media.id == media_id) {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                format!("no media {media_id:?} in this project's bin"),
            ));
        }
        let timeline = match timeline_id {
            Some(id) => project
                .timelines
                .iter()
                .find(|timeline| timeline.id == id)
                .ok_or_else(|| {
                    ApiError::new(
                        ErrorCode::NotFound,
                        format!("no timeline {id:?} in this project"),
                    )
                })?,
            None => project.active(),
        };
        if source_times.is_empty() {
            return Err(ApiError::invalid(
                "sourceTimes is empty: name one source time or more",
            ));
        }
        if source_times.len() > MAX_SOURCE_TIMES {
            return Err(ApiError::invalid(format!(
                "sourceTimes holds {} values, over the {MAX_SOURCE_TIMES} one call takes: ask in parts",
                source_times.len()
            )));
        }
        if let Some(index) = source_times
            .iter()
            .position(|time| !time.is_finite() || *time < 0.0)
        {
            return Err(ApiError::invalid(format!(
                "sourceTimes[{index}] is {}: a source time is a number of seconds, 0 or more",
                source_times[index]
            )));
        }
        let found = concat_project::source_map::map_source_times(timeline, media_id, source_times);
        let times = source_times
            .iter()
            .zip(found)
            .map(|(&source_time, hits)| SourceTime {
                source_time,
                hits: hits
                    .into_iter()
                    .map(|hit| SourceHit {
                        clip_id: hit.clip_id,
                        track_id: hit.track_id,
                        timeline_time: hit.timeline_time,
                        clip_start: hit.clip_start,
                        clip_end: hit.clip_end,
                        hidden: hit.hidden,
                        run: hit.run,
                        run_end: hit.run_end,
                    })
                    .collect(),
            })
            .collect();
        Ok(SourceTimes { times })
    }
}

/// A copy of `project` whose active timeline is the one an export renders:
/// `timeline_id`'s, or the active one when there is none. Everything that
/// reads the active timeline - the flattening, the titles, the cutout and
/// stabilize requests, the frame and rate - then reads the exported one,
/// and the session's own project keeps its active timeline. The copy is
/// cheap: the timelines are shared, not cloned.
fn exported(project: &Project, timeline_id: Option<&str>) -> Result<Project, ApiError> {
    let mut copy = project.clone();
    if let Some(id) = timeline_id {
        if !project.timelines.iter().any(|timeline| timeline.id == id) {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                format!("no timeline {id:?} in this project"),
            ));
        }
        copy.active_timeline_id = id.to_owned();
    }
    Ok(copy)
}

/// The jobs the API has begun, by name, with the thread each runs on.
#[derive(Default)]
struct Jobs {
    minted: u64,
    threads: Vec<(String, JoinHandle<()>)>,
}

impl Jobs {
    /// The next name.
    fn mint(&mut self) -> String {
        self.minted += 1;
        format!("j{}", self.minted)
    }

    /// Forgets the threads that have ended. One that ended without its
    /// last event - a panic in the render - is booked as failed.
    fn reap(&mut self, book: &job::Book) {
        self.threads.retain(|(name, thread)| {
            let ended = thread.is_finished();
            if ended {
                book.abandon(name);
            }
            !ended
        });
    }

    /// Waits for the rest.
    fn finish(&mut self) {
        for (_, thread) in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

// The title painter is shared with the export threads with no lock of
// its own around it; it has to be safe to share as it is.
const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<Titles>();
};

/// An export checked and ready to start.
struct Prepared {
    path: String,
    output: String,
    snapshot: Snapshot,
    /// The exported timeline has cutouts or stabilization to analyse.
    analysis: bool,
}

/// What an export renders, as it stood when the export was accepted: a
/// copy of the project with the exported timeline active, where its media
/// are, and the settled spec. The render input is built from it only when
/// the job's turn comes, so titles painted for it cannot have been swept
/// away while it waited.
struct Snapshot {
    project: Project,
    folder: PathBuf,
    spec: export::ExportSpec,
    size: (u32, u32),
    rate: (i64, i64),
}

impl Snapshot {
    /// The render input and the analyses still outstanding for it.
    fn build(&self, titles: &Titles) -> Built {
        let (width, height) = self.size;
        let masks = Cutouts::requests(&self.project, &self.folder)
            .into_iter()
            .filter(|(_, request)| Cutouts::outstanding(request) != 0)
            .collect();
        let steadies = Stabilizers::requests(&self.project, &self.folder)
            .into_iter()
            .filter(|(_, request)| !Stabilizers::outstanding(request).is_empty())
            .collect();
        let stills = titles
            .clips(&self.project, width, height)
            .into_iter()
            .map(|title| title.clip)
            .collect();
        let mut request = export::request_of(&self.project, &self.folder, &self.spec, stills);
        request.width = width;
        request.height = height;
        (request.rate_num, request.rate_den) = self.rate;
        Built {
            request,
            masks,
            steadies,
        }
    }
}

/// A snapshot made ready to render.
struct Built {
    request: ExportRequest,
    masks: Vec<(String, AnalyseRequest)>,
    steadies: Vec<(String, StabilizeRequest)>,
}

/// An export in flight: everything its thread needs, owned.
struct ExportJob {
    name: String,
    path: String,
    snapshot: Snapshot,
    titles: Arc<Titles>,
    cutouts: Arc<Cutouts>,
    stabilizers: Arc<Stabilizers>,
    events: EventSink,
}

impl ExportJob {
    /// Waits for the job's turn when it is queued, then runs it; a job
    /// cancelled while it waits ends there, having rendered nothing.
    fn take(self, claim: SlotClaim, book: &job::Book) {
        let slot = match claim {
            SlotClaim::Now(slot) => slot,
            SlotClaim::Queued(ticket) => match ticket.wait() {
                Some(slot) => {
                    book.began(&self.name);
                    slot
                }
                None => {
                    (self.events)(self.cancelled());
                    return;
                }
            },
        };
        self.run(slot);
    }

    /// How a job that was stopped ends.
    fn cancelled(&self) -> Event {
        Event::ExportFailed {
            job: self.name.clone(),
            path: self.path.clone(),
            error: ApiError::new(ErrorCode::Cancelled, "The export was cancelled"),
        }
    }

    /// The whole job, start to end, on the thread it is called from. The
    /// slot is held until this returns, so the next export waits its turn.
    /// The job's own flag is looked at before each phase: a cancel that
    /// came as the slot was taken stops it before any analysis.
    fn run(self, slot: concat_host::jobs::Job) {
        if slot.cancelled() {
            (self.events)(self.cancelled());
            return;
        }
        let built = self.snapshot.build(&self.titles);
        let outcome = self
            .masks(&built.masks, &slot)
            .and_then(|()| self.steadies(&built.steadies, &slot))
            .and_then(|()| {
                export::run(&built.request, slot.cancel_flag(), |progress| {
                    (self.events)(Event::progress(&self.name, &self.path, progress));
                })
            });
        let event = match outcome {
            Ok(output) => Event::ExportDone {
                job: self.name.clone(),
                path: self.path.clone(),
                // Read once it is in place: a size the file system will
                // not tell is left out rather than failing a written file.
                bytes: std::fs::metadata(&output).ok().map(|meta| meta.len()),
                output,
                width: built.request.width,
                height: built.request.height,
            },
            Err(message) => Event::ExportFailed {
                job: self.name.clone(),
                path: self.path.clone(),
                error: if slot.cancelled() {
                    ApiError::new(ErrorCode::Cancelled, "The export was cancelled")
                } else {
                    ApiError::failed(message)
                },
            },
        };
        (self.events)(event);
    }

    /// Runs every cutout analysis the timeline still needs, one after the
    /// other, so the render that follows cuts every clip it should.
    fn masks(
        &self,
        masks: &[(String, AnalyseRequest)],
        slot: &concat_host::jobs::Job,
    ) -> Result<(), String> {
        for (media_id, request) in masks {
            if slot.cancelled() {
                return Err("cancelled".to_owned());
            }
            self.cutouts
                .analyse_until(request, slot.cancel_flag(), &mut |progress| {
                    let (fetching, fraction) = match progress {
                        cutout::Progress::Fetching { received, total } => {
                            (true, received as f32 / total.max(1) as f32)
                        }
                        cutout::Progress::Analysing(fraction) => (false, fraction),
                    };
                    (self.events)(Event::CutoutProgress {
                        job: self.name.clone(),
                        path: self.path.clone(),
                        media_id: media_id.clone(),
                        fetching,
                        fraction,
                    });
                })?;
        }
        Ok(())
    }
}

impl ExportJob {
    /// Measures every stabilized clip's media the timeline still needs,
    /// one after the other, so the render that follows steadies every
    /// clip it should.
    fn steadies(
        &self,
        steadies: &[(String, StabilizeRequest)],
        slot: &concat_host::jobs::Job,
    ) -> Result<(), String> {
        for (media_id, request) in steadies {
            if slot.cancelled() {
                return Err("cancelled".to_owned());
            }
            self.stabilizers
                .analyse_until(request, slot.cancel_flag(), &mut |fraction| {
                    (self.events)(Event::StabilizeProgress {
                        job: self.name.clone(),
                        path: self.path.clone(),
                        media_id: media_id.clone(),
                        fraction,
                    });
                })?;
        }
        Ok(())
    }
}

/// [`Request::CatalogueList`]: the built-in packages plus whatever
/// [`Catalogue::install`] added, in id order.
fn catalogue(kind: Option<&str>) -> Result<Vec<PackageInfo>, ApiError> {
    let kind = match kind {
        None => None,
        Some("effect") => Some(Kind::Effect),
        Some("filter") => Some(Kind::Filter),
        Some("audio") => Some(Kind::Audio),
        Some("transition") => Some(Kind::Transition),
        Some("generator") => Some(Kind::Generator),
        Some(other) => {
            return Err(ApiError::invalid(format!(
                "{other:?} is not a kind: effect, filter, audio, transition or generator"
            )));
        }
    };
    let mut packages: Vec<PackageInfo> = Catalogue::builtin()
        .packages()
        .filter(|package| kind.is_none_or(|kind| package.kind() == kind))
        .map(|package| {
            let meta = &package.manifest.effect;
            PackageInfo {
                id: meta.id.clone(),
                name: meta.name.clone(),
                kind: format!("{:?}", meta.kind).to_ascii_lowercase(),
                category: meta.category.clone(),
                description: meta.description.clone(),
                intensity: meta.intensity.clone(),
                params: package
                    .manifest
                    .params
                    .iter()
                    .map(|param| ParamInfo {
                        key: param.key.clone(),
                        label: param.label.clone(),
                        kind: format!("{:?}", param.kind).to_ascii_lowercase(),
                        min: param.min,
                        max: param.max,
                        default: param.default,
                        step: param.step,
                        unit: param.unit.clone(),
                        animate: param.animate,
                        values: param.values.clone(),
                        labels: param.labels.clone(),
                    })
                    .collect(),
            }
        })
        .collect();
    packages.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(packages)
}

/// The key a project folder is held under: its canonical path where the
/// folder exists, so `.` and an absolute spelling of it are one session,
/// and the path as given where it does not yet.
impl Drop for Api {
    /// The register is shared with an embedder that outlives this API:
    /// what it held open is given back.
    fn drop(&mut self) {
        for key in self.sessions.keys() {
            self.open.release(key);
        }
    }
}

/// A frame size a caller may ask for, or why not.
/// Lower-case (or any-case) hex to bytes, for `module.ingestResource`.
fn hex_bytes(text: &str) -> Result<Vec<u8>, ApiError> {
    let raw = text.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return Err(ApiError::invalid("hex bytes have odd length"));
    }
    let digit = |b: u8| -> Result<u8, ApiError> {
        (b as char)
            .to_digit(16)
            .map(|d| d as u8)
            .ok_or_else(|| ApiError::invalid("bad hex byte"))
    };
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.as_chunks::<2>().0 {
        out.push(digit(pair[0])? * 16 + digit(pair[1])?);
    }
    Ok(out)
}

fn checked_size(width: u32, height: u32) -> Result<(u32, u32), ApiError> {
    if width == 0 || height == 0 {
        return Err(ApiError::invalid("A frame needs a width and a height"));
    }
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(ApiError::invalid(format!(
            "{width}×{height} is over {MAX_SIDE} a side"
        )));
    }
    Ok((width, height))
}

/// A frame rate a caller may ask for, or why not.
fn checked_rate(num: i64, den: i64) -> Result<(), ApiError> {
    if num <= 0 || den <= 0 {
        return Err(ApiError::invalid(
            "A frame rate needs a positive numerator and denominator",
        ));
    }
    if num as f64 / den as f64 > MAX_RATE {
        return Err(ApiError::invalid(format!(
            "{num}/{den} is over {MAX_RATE} frames a second"
        )));
    }
    Ok(())
}

/// `path` with its symlinks resolved as far as it exists: the deepest
/// ancestor that is there, canonicalised, with the rest appended. A file
/// not written yet still says where it would land.
fn resolved(path: &Path) -> PathBuf {
    let mut existing = path;
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(real) = existing.canonicalize() {
            let mut out = real;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

fn key_of(path: &str) -> String {
    std::fs::canonicalize(path)
        .map(|canonical| canonical.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_owned())
}

fn not_open(path: &str) -> ApiError {
    ApiError::new(
        ErrorCode::NotOpen,
        format!("{path} is not open - open it first"),
    )
}

/// The edit layer's no, as the code that says so.
fn refused(message: String) -> ApiError {
    ApiError::new(ErrorCode::Refused, message)
}

/// Writes RGBA pixels as a PNG, creating the folder above the file.
fn write_png(output: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<(), ApiError> {
    let could_not = |error: &dyn std::fmt::Display| {
        ApiError::failed(format!("could not write {}: {error}", output.display()))
    };
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            ApiError::failed(format!("could not create {}: {error}", parent.display()))
        })?;
    }
    let file = std::fs::File::create(output).map_err(|error| could_not(&error))?;
    encode_png(std::io::BufWriter::new(file), width, height, pixels)
        .map_err(|error| could_not(&error))
}

/// Encodes RGBA pixels as a PNG into `sink`.
fn encode_png(
    sink: impl std::io::Write,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<(), png::EncodingError> {
    let mut encoder = png::Encoder::new(sink, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::commands::NewMedia;
    use concat_project::model::MediaKind;
    use serde_json::json;
    use std::sync::Mutex;

    /// An API whose config and data live in a scratch folder that goes
    /// away with the test, and whose events pile up where a test can read
    /// them.
    fn api() -> (Api, tempfile::TempDir, Arc<Mutex<Vec<Event>>>) {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let api = Api::with_dirs(
            dirs,
            Arc::new(move |event| sink.lock().expect("events").push(event)),
        );
        (api, scratch, events)
    }

    fn ok(response: Response) -> Reply {
        match response {
            Response::Result(reply) => reply,
            Response::Error(error) => panic!("refused: {error}"),
        }
    }

    fn err(response: Response) -> ApiError {
        match response {
            Response::Result(_) => panic!("worked, unexpectedly"),
            Response::Error(error) => error,
        }
    }

    fn view(reply: Reply) -> EditorView {
        match reply {
            Reply::View(view) => *view,
            _ => panic!("not a view"),
        }
    }

    fn still(path: &str) -> NewMedia {
        NewMedia {
            path: path.to_owned(),
            name: "still.png".to_owned(),
            duration: None,
            kind: MediaKind::Image,
            width: Some(640),
            height: Some(360),
            frame_rate: None,
            frame_rate_fraction: None,
            video_codec: None,
            audio_codec: None,
            has_audio: false,
            audio_tracks: Vec::new(),
            origin: None,
            color_space: Default::default(),
        }
    }

    /// A project named `name` under the scratch folder, open.
    fn project(api: &mut Api, scratch: &tempfile::TempDir, name: &str) -> String {
        let location = scratch.path().to_string_lossy().into_owned();
        ok(api.dispatch(Request::ProjectCreate {
            location: location.clone(),
            name: name.to_owned(),
            video: None,
        }));
        scratch.path().join(name).to_string_lossy().into_owned()
    }

    #[test]
    fn version_names_what_the_build_serves() {
        let (mut api, _scratch, _events) = api();
        let base = api.version();
        assert_eq!(base.api_version, API_VERSION);
        assert_eq!(
            base.capabilities,
            vec![
                "events".to_owned(),
                "export-queue".to_owned(),
                "source-time".to_owned(),
                "jev".to_owned(),
                "media-frames".to_owned(),
                "ocr-redaction".to_owned(),
                "mask-tracking".to_owned(),
                "shared-token".to_owned()
            ]
        );
        assert!(!base.capabilities.iter().any(|name| name == "gpu"));

        api.add_capability("json-rpc");
        api.add_capability("json-rpc");
        api.add_capability("grpc");
        let served = serde_json::to_value(ok(api.dispatch(Request::Version))).expect("JSON");
        assert_eq!(
            served["capabilities"],
            json!([
                "events",
                "export-queue",
                "source-time",
                "jev",
                "media-frames",
                "ocr-redaction",
                "mask-tracking",
                "shared-token",
                "json-rpc",
                "grpc"
            ]),
            "each name once, in the order added"
        );
    }

    #[test]
    fn a_request_parses_by_method_and_carries_a_command_verbatim() {
        let request: Request = serde_json::from_value(json!({
            "method": "edit.apply",
            "path": "/p",
            "command": { "op": "addTextClip", "start": 1.5 }
        }))
        .expect("parses");
        assert_eq!(
            request,
            Request::EditApply {
                path: "/p".to_owned(),
                command: Box::new(Command::AddTextClip {
                    above: false,
                    track_id: None,
                    start: 1.5,
                    style: None,
                    duration: None,
                    offset_y: None,
                }),
            }
        );
    }

    #[test]
    fn a_response_is_a_result_or_an_error_object() {
        let worked = serde_json::to_value(Response::Result(Reply::Done(Done {}))).expect("json");
        assert_eq!(worked, json!({ "result": {} }));
        let refused =
            serde_json::to_value(Response::Error(ApiError::new(ErrorCode::Refused, "no")))
                .expect("json");
        assert_eq!(
            refused,
            json!({ "error": { "code": "refused", "message": "no" } })
        );
    }

    #[test]
    fn create_edit_save_and_reopen_round_trip() {
        let (mut api, scratch, _) = api();
        let location = scratch.path().join("projects");
        std::fs::create_dir_all(&location).expect("location");
        let location = location.to_string_lossy().into_owned();

        let created = view(ok(api.dispatch(Request::ProjectCreate {
            location: location.clone(),
            name: "Round trip".to_owned(),
            video: Some(VideoSettings {
                canvas: [0, 0, 0, 255],
                width: 1080,
                height: 1920,
                rate_num: 60,
                rate_den: 1,
                color_space: Default::default(),
            }),
        })));
        assert_eq!(created.settings.width, 1080);
        assert_eq!(created.settings.height, 1920);
        assert_eq!(created.settings.rate_num, 60);
        let path = format!("{location}/Round trip");
        assert!(projects::is_project(Path::new(&path)));

        let added = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddMedia {
                item: still("/nowhere/still.png"),
            }),
        })));
        let media_id = added.created_id.expect("minted");
        let placed = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddClipAtFirstFree {
                media_id,
                start: 2.0,
            }),
        })));
        assert!(placed.can_undo);
        assert_eq!(placed.project.active().clips.len(), 1);

        ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: true,
        }));
        assert_eq!(
            err(api.dispatch(Request::ProjectGet { path: path.clone() })),
            not_open(&path)
        );

        let reopened = view(ok(api.dispatch(Request::ProjectOpen { path: path.clone() })));
        assert_eq!(reopened.project.active().clips.len(), 1);
        assert_eq!(reopened.project.active().clips[0].start, 2.0);
        assert!(!reopened.can_undo, "history does not survive a save");

        let recents = match ok(api.dispatch(Request::ProjectList)) {
            Reply::Projects(list) => list,
            _ => panic!("not a list"),
        };
        assert_eq!(recents.len(), 1);
        assert_eq!(recents[0].name, "Round trip");
    }

    /// A clip's mask over the wire, as a caller writes it: put on through
    /// `updateClip`'s patch, its numbers keyed through `setClipKey`, and
    /// read back in the project the reply carries (#239).
    #[test]
    fn a_mask_is_set_and_keyed_through_the_api() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Masked");
        let added = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddMedia {
                item: still("/nowhere/still.png"),
            }),
        })));
        let placed = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddClipAtFirstFree {
                media_id: added.created_id.expect("minted"),
                start: 0.0,
            }),
        })));
        let clip_id = placed.project.active().clips[0].id.clone();
        for command in [
            json!({ "op": "updateClip", "clipId": clip_id,
                    "patch": { "mask": { "shape": "star", "feather": 0.3, "invert": true } } }),
            json!({ "op": "setClipKey", "clipId": clip_id, "property": "maskWidth",
                    "at": 0.0, "value": 0.2 }),
            json!({ "op": "setClipKey", "clipId": clip_id, "property": "maskWidth",
                    "at": 1.0, "value": 1.2 }),
        ] {
            let request: Request = serde_json::from_value(json!({
                "method": "edit.apply", "path": path, "command": command
            }))
            .expect("parses");
            ok(api.dispatch(request));
        }
        let got = view(ok(api.dispatch(Request::ProjectGet { path })));
        let clip = &got.project.active().clips[0];
        let mask = clip.mask.expect("a mask");
        assert_eq!(mask.shape, concat_project::model::MaskShape::Star);
        assert!(mask.invert && (mask.feather - 0.3).abs() < 1e-12);
        let width = clip.value_at(concat_project::model::KeyProperty::MaskWidth, 0.5);
        assert!((width - 0.7).abs() < 1e-12, "the key rides: {width}");
    }

    #[test]
    fn a_refusal_is_the_command_layers_sentence_with_its_code() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Refused");
        let created = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        let track_id = created.project.active().tracks[0].id.clone();
        let refused = err(api.dispatch(Request::EditApply {
            path,
            command: Box::new(Command::AddClip {
                media_id: "m999".to_owned(),
                track_id,
                start: 0.0,
                ripple: false,
            }),
        }));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert_eq!(refused.message, "That media is no longer in the bin.");
    }

    #[test]
    fn creating_over_a_project_is_refused() {
        let (mut api, scratch, _) = api();
        let location = scratch.path().to_string_lossy().into_owned();
        let create = || Request::ProjectCreate {
            location: location.clone(),
            name: "Twice".to_owned(),
            video: None,
        };
        ok(api.dispatch(create()));
        let again = err(api.dispatch(create()));
        assert_eq!(again.code, ErrorCode::Failed);
        assert!(again.message.contains("already exists"));
    }

    #[test]
    fn the_catalogue_lists_packages_with_their_knobs() {
        let packages = catalogue(Some("filter")).expect("kind");
        assert!(!packages.is_empty());
        assert!(packages.iter().all(|package| package.kind == "filter"));
        assert!(packages.windows(2).all(|pair| pair[0].id < pair[1].id));
        assert_eq!(
            catalogue(Some("look")).expect_err("not a kind").code,
            ErrorCode::Invalid
        );
        let all = catalogue(None).expect("all");
        assert!(all.len() > packages.len());
        assert!(all.iter().any(|package| !package.params.is_empty()));
    }

    #[test]
    fn a_method_on_a_closed_project_says_so() {
        let (mut api, _scratch, _) = api();
        let refused = err(api.dispatch(Request::EditUndo {
            path: "/never".to_owned(),
        }));
        assert_eq!(refused, not_open("/never"));
        assert_eq!(refused.code, ErrorCode::NotOpen);
    }

    #[test]
    fn undo_and_redo_step_the_history() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "History");
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddTextClip {
                above: false,
                track_id: None,
                start: 0.0,
                style: None,
                duration: Some(3.0),
                offset_y: None,
            }),
        }));
        let undone = view(ok(api.dispatch(Request::EditUndo { path: path.clone() })));
        assert!(undone.project.active().clips.is_empty());
        assert!(undone.can_redo);
        let redone = view(ok(api.dispatch(Request::EditRedo { path })));
        assert_eq!(redone.project.active().clips.len(), 1);
    }

    #[test]
    fn the_document_is_what_a_save_writes() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Doc");
        let document = match ok(api.dispatch(Request::ProjectDocument { path: path.clone() })) {
            Reply::Document(document) => document,
            _ => panic!("not a document"),
        };
        ok(api.dispatch(Request::ProjectSave {
            path: path.clone(),
            name: None,
        }));
        assert_eq!(
            projects::read_document(&path)
                .expect("saved")
                .expect("a document"),
            document
        );
    }

    #[test]
    fn an_empty_timeline_has_nothing_to_export_and_no_job_to_cancel() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Empty");
        let refused = err(api.dispatch(Request::ExportRun {
            path,
            spec: ExportSpec {
                output: scratch
                    .path()
                    .join("out.mp4")
                    .to_string_lossy()
                    .into_owned(),
                ..ExportSpec::default()
            },
        }));
        assert_eq!(refused.code, ErrorCode::Refused);
        let missing = err(api.dispatch(Request::ExportCancel {
            job: "j1".to_owned(),
        }));
        assert_eq!(missing.code, ErrorCode::NotFound);
        assert_eq!(api.running(), 0);
    }

    #[test]
    fn an_export_is_a_job_that_reports_how_it_ended() {
        let (mut api, scratch, events) = api();
        let path = project(&mut api, &scratch, "Job");
        // A still that does not exist: the job starts, since the timeline
        // has a clip, and fails in the render, which is an event.
        let added = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddMedia {
                item: still("/nowhere/still.png"),
            }),
        })));
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddClipAtFirstFree {
                media_id: added.created_id.expect("minted"),
                start: 0.0,
            }),
        }));
        let started = match ok(api.dispatch(Request::ExportRun {
            path: path.clone(),
            spec: ExportSpec {
                output: scratch
                    .path()
                    .join("out.mp4")
                    .to_string_lossy()
                    .into_owned(),
                ..ExportSpec::default()
            },
        })) {
            Reply::Started(started) => started,
            _ => panic!("not a job"),
        };
        assert_eq!(started.job, "j1");
        api.finish();
        let events = events.lock().expect("events");
        let last = events.last().expect("the job said how it ended");
        assert_eq!(last.job(), "j1");
        match last {
            Event::ExportFailed {
                path: at, error, ..
            } => {
                assert_eq!(at, &path);
                assert_eq!(error.code, ErrorCode::Failed);
            }
            other => panic!("ended with {other:?}"),
        }
        drop(events);
        assert_eq!(api.running(), 0);
        // Asked afterwards, by a caller who was not listening, the job
        // says the same.
        let status = match ok(api.dispatch(Request::ExportStatus {
            job: "j1".to_owned(),
        })) {
            Reply::Job(status) => status,
            _ => panic!("not a job's status"),
        };
        assert_eq!(status.state, JobState::Failed);
        assert_eq!(status.path, path);
        assert_eq!(
            status.error.map(|error| error.code),
            Some(ErrorCode::Failed)
        );
        let unknown = err(api.dispatch(Request::ExportStatus {
            job: "j9".to_owned(),
        }));
        assert_eq!(unknown.code, ErrorCode::NotFound);
        assert_eq!(api.stopper().cancel_all(), 0, "nothing left to stop");
    }

    /// Sets `timeline`'s frame to `width` × `height`, then puts a text
    /// title of `seconds` on it.
    fn shape_timeline(api: &mut Api, path: &str, timeline: &str, size: (u32, u32), seconds: f64) {
        let got = view(ok(api.dispatch(Request::ProjectGet {
            path: path.to_owned(),
        })));
        let mut video = got.project.active().video;
        (video.width, video.height) = size;
        ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::SetTimelineVideo {
                timeline_id: timeline.to_owned(),
                video,
            }),
        }));
        ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::AddTextClip {
                above: false,
                track_id: None,
                start: 0.0,
                style: None,
                duration: Some(seconds),
                offset_y: None,
            }),
        }));
    }

    #[test]
    fn an_export_renders_the_named_timeline_and_leaves_the_active_one() {
        let (mut api, scratch, events) = api();
        let path = project(&mut api, &scratch, "Pick");
        let first = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        shape_timeline(&mut api, &path, &first, (64, 36), 1.0);
        let second = view(ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddTimeline),
        })))
        .project
        .active_timeline_id;
        assert_ne!(first, second);
        shape_timeline(&mut api, &path, &second, (48, 64), 2.0);
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::SelectTimeline {
                timeline_id: first.clone(),
            }),
        }));

        let output = scratch.path().join("second.mp4");
        ok(api.dispatch(Request::ExportRun {
            path: path.clone(),
            spec: ExportSpec {
                output: output.to_string_lossy().into_owned(),
                timeline_id: Some(second.clone()),
                ..ExportSpec::default()
            },
        }));
        api.finish();
        match events.lock().expect("events").last() {
            Some(Event::ExportDone { width, height, .. }) => {
                assert_eq!((*width, *height), (48, 64), "the named timeline's frame");
            }
            other => panic!("ended with {other:?}"),
        }
        let written = media::probe(&output.to_string_lossy())
            .expect("probes")
            .to_new_media();
        let seconds = written.duration.expect("a length");
        assert!(
            (seconds - 2.0).abs() < 0.2,
            "the named timeline's length: {seconds}"
        );

        let after = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        assert_eq!(after.project.active_timeline_id, first, "still active");
        ok(api.dispatch(Request::ProjectSave {
            path: path.clone(),
            name: None,
        }));
        let saved = projects::read_document(&path)
            .expect("saved")
            .expect("a document");
        assert_eq!(saved["activeTimelineId"], json!(first));
    }

    #[test]
    fn an_export_renders_the_project_as_it_was_when_it_was_accepted() {
        let (mut api, scratch, events) = api();
        let path = project(&mut api, &scratch, "Kept");
        let timeline = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        shape_timeline(&mut api, &path, &timeline, (64, 36), 2.0);
        let output = scratch.path().join("kept.mp4");
        ok(api.dispatch(Request::ExportRun {
            path: path.clone(),
            spec: ExportSpec {
                output: output.to_string_lossy().into_owned(),
                ..ExportSpec::default()
            },
        }));
        // Reframed and saved straight away, while the job may not even
        // have built its render yet.
        let got = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        let mut video = got.project.active().video;
        (video.width, video.height) = (32, 32);
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::SetTimelineVideo {
                timeline_id: timeline,
                video,
            }),
        }));
        ok(api.dispatch(Request::ProjectSave { path, name: None }));
        api.finish();
        match events.lock().expect("events").last() {
            Some(Event::ExportDone { width, height, .. }) => {
                assert_eq!((*width, *height), (64, 36), "the frame it was sent with");
            }
            other => panic!("ended with {other:?}"),
        }
    }

    /// A saved project whose active timeline holds a short title, and
    /// that timeline's id.
    fn titled(api: &mut Api, scratch: &tempfile::TempDir, name: &str) -> (String, String) {
        let path = project(api, scratch, name);
        let timeline = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        shape_timeline(api, &path, &timeline, (64, 36), 0.5);
        ok(api.dispatch(Request::ProjectSave {
            path: path.clone(),
            name: None,
        }));
        (path, timeline)
    }

    fn run_export(api: &mut Api, path: &str, spec: ExportSpec) -> Response {
        api.dispatch(Request::ExportRun {
            path: path.to_owned(),
            spec,
        })
    }

    fn queued_to(scratch: &tempfile::TempDir, file: &str) -> ExportSpec {
        ExportSpec {
            output: scratch.path().join(file).to_string_lossy().into_owned(),
            queue: Some(true),
            ..ExportSpec::default()
        }
    }

    fn state(api: &mut Api, job: &str) -> JobState {
        match ok(api.dispatch(Request::ExportStatus {
            job: job.to_owned(),
        })) {
            Reply::Job(status) => status.state,
            _ => panic!("not a job's status"),
        }
    }

    /// Which jobs the events speak of, in the order they first spoke.
    fn speakers(events: &Mutex<Vec<Event>>) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        for event in events.lock().expect("events").iter() {
            if seen.last().map(String::as_str) != Some(event.job()) {
                seen.push(event.job().to_owned());
            }
        }
        seen
    }

    #[test]
    fn queued_exports_run_one_after_another_in_the_order_sent() {
        let (mut api, scratch, events) = api();
        let (path, _) = titled(&mut api, &scratch, "Three");
        // Held by someone else for now, so all three wait their turn.
        let holder = api.exporter().begin().expect("free");
        for (index, file) in ["1.mp4", "2.mp4", "3.mp4"].into_iter().enumerate() {
            match ok(run_export(&mut api, &path, queued_to(&scratch, file))) {
                Reply::Started(started) => assert_eq!(started.job, format!("j{}", index + 1)),
                _ => panic!("not a job"),
            }
        }
        for job in ["j1", "j2", "j3"] {
            assert_eq!(state(&mut api, job), JobState::Queued);
        }
        drop(holder);
        api.finish();
        for job in ["j1", "j2", "j3"] {
            assert_eq!(state(&mut api, job), JobState::Done, "{job}");
        }
        // One at a time: once a job has spoken, the one before is silent.
        assert_eq!(speakers(&events), ["j1", "j2", "j3"]);
    }

    #[test]
    fn a_queued_export_on_a_free_slot_holds_it_before_the_call_returns() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        // Never queued: running when the reply came, or already done.
        assert_ne!(state(&mut api, "j1"), JobState::Queued);
        api.finish();
        assert_eq!(state(&mut api, "j1"), JobState::Done);
    }

    #[test]
    fn an_export_that_does_not_wait_is_busy_while_one_is_queued() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Busy");
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        let busy = err(run_export(
            &mut api,
            &path,
            ExportSpec {
                queue: None,
                ..queued_to(&scratch, "2.mp4")
            },
        ));
        assert_eq!(busy.code, ErrorCode::Busy);
        assert!(busy.message.contains("already running"));
        let unknown = err(api.dispatch(Request::ExportStatus {
            job: "j2".to_owned(),
        }));
        assert_eq!(
            unknown.code,
            ErrorCode::NotFound,
            "a refused export mints no job"
        );
        drop(holder);
        api.finish();
    }

    #[test]
    fn a_queued_export_renders_the_project_as_it_was_when_it_was_sent() {
        let (mut api, scratch, events) = api();
        let (path, timeline) = titled(&mut api, &scratch, "Waits");
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        let got = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        let mut video = got.project.active().video;
        (video.width, video.height) = (32, 32);
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::SetTimelineVideo {
                timeline_id: timeline,
                video,
            }),
        }));
        ok(api.dispatch(Request::ProjectSave { path, name: None }));
        drop(holder);
        api.finish();
        match events.lock().expect("events").last() {
            Some(Event::ExportDone { width, height, .. }) => {
                assert_eq!((*width, *height), (64, 36));
            }
            other => panic!("ended with {other:?}"),
        }
    }

    /// Waits up to two seconds for `job` to reach `wanted`.
    fn settles(api: &mut Api, job: &str, wanted: JobState) -> bool {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < until {
            if state(api, job) == wanted {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn cancelling_a_queued_export_ends_it_at_once_and_leaves_the_rest() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Cancel");
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        ok(run_export(&mut api, &path, queued_to(&scratch, "2.mp4")));
        ok(api.dispatch(Request::ExportCancel {
            job: "j2".to_owned(),
        }));
        assert!(
            settles(&mut api, "j2", JobState::Cancelled),
            "j2 ends while the slot is still held"
        );
        assert_eq!(state(&mut api, "j1"), JobState::Queued, "j1 keeps its turn");
        assert!(
            !holder.cancelled(),
            "the slot's holder is not the API's to stop"
        );
        let again = err(api.dispatch(Request::ExportCancel {
            job: "j2".to_owned(),
        }));
        assert_eq!(again.code, ErrorCode::NotFound);
        assert!(again.message.contains("queued or running"));
        drop(holder);
        api.finish();
        assert_eq!(state(&mut api, "j1"), JobState::Done);
    }

    #[test]
    fn cancelling_the_running_export_by_id_stops_it_and_the_next_runs() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Long");
        let timeline = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        // Long enough to still be rendering when the cancel lands.
        shape_timeline(&mut api, &path, &timeline, (64, 36), 600.0);
        ok(api.dispatch(Request::ProjectSave {
            path: path.clone(),
            name: None,
        }));
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        ok(run_export(&mut api, &path, queued_to(&scratch, "2.mp4")));
        assert!(settles(&mut api, "j1", JobState::Running), "j1 renders");
        ok(api.dispatch(Request::ExportCancel {
            job: "j1".to_owned(),
        }));
        assert!(
            settles(&mut api, "j1", JobState::Cancelled),
            "the running job ends as cancelled"
        );
        // Only j1 was asked to stop: j2 takes the slot and renders.
        assert!(settles(&mut api, "j2", JobState::Running), "j2 runs next");
        ok(api.dispatch(Request::ExportCancel {
            job: "j2".to_owned(),
        }));
        api.finish();
        assert_eq!(state(&mut api, "j2"), JobState::Cancelled);
    }

    #[test]
    fn a_failed_export_does_not_stop_the_ones_after_it() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Fails");
        // A file where j2's folder would be: it cannot be written.
        std::fs::write(scratch.path().join("a file"), b"").expect("writes");
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        ok(run_export(
            &mut api,
            &path,
            ExportSpec {
                output: scratch
                    .path()
                    .join("a file")
                    .join("2.mp4")
                    .to_string_lossy()
                    .into_owned(),
                ..queued_to(&scratch, "unused")
            },
        ));
        ok(run_export(&mut api, &path, queued_to(&scratch, "3.mp4")));
        drop(holder);
        api.finish();
        assert_eq!(state(&mut api, "j1"), JobState::Done);
        assert_eq!(state(&mut api, "j2"), JobState::Failed);
        assert_eq!(state(&mut api, "j3"), JobState::Done);
    }

    #[test]
    fn stopping_the_api_ends_its_queue_without_waiting_for_the_holder() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Stop");
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        ok(run_export(&mut api, &path, queued_to(&scratch, "2.mp4")));
        assert_eq!(api.stopper().cancel_all(), 2);
        let started = std::time::Instant::now();
        api.finish();
        assert!(
            started.elapsed() < std::time::Duration::from_millis(400),
            "joined without waiting for the holder ({:?})",
            started.elapsed()
        );
        assert_eq!(state(&mut api, "j1"), JobState::Cancelled);
        assert_eq!(state(&mut api, "j2"), JobState::Cancelled);
        assert!(!holder.cancelled());
    }

    #[test]
    fn a_done_export_says_how_big_its_file_is() {
        let (mut api, scratch, events) = api();
        let (path, _) = titled(&mut api, &scratch, "Size");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        api.finish();
        let written = std::fs::metadata(scratch.path().join("1.mp4"))
            .expect("written")
            .len();
        let status = match ok(api.dispatch(Request::ExportStatus {
            job: "j1".to_owned(),
        })) {
            Reply::Job(status) => status,
            _ => panic!("not a job's status"),
        };
        assert_eq!(status.bytes, Some(written));
        match events.lock().expect("events").last() {
            Some(Event::ExportDone { bytes, .. }) => assert_eq!(*bytes, Some(written)),
            other => panic!("ended with {other:?}"),
        }
    }

    #[test]
    fn the_list_shows_live_jobs_in_order_then_finished_ones() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "List");
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        api.finish();
        let holder = api.exporter().begin().expect("free");
        ok(run_export(&mut api, &path, queued_to(&scratch, "2.mp4")));
        ok(run_export(&mut api, &path, queued_to(&scratch, "3.mp4")));
        let listed = match ok(api.dispatch(Request::ExportList)) {
            Reply::Jobs(jobs) => jobs,
            _ => panic!("not a list"),
        };
        let seen: Vec<_> = listed
            .iter()
            .map(|status| (status.job.as_str(), status.state))
            .collect();
        assert_eq!(
            seen,
            [
                ("j2", JobState::Queued),
                ("j3", JobState::Queued),
                ("j1", JobState::Done)
            ]
        );
        drop(holder);
        api.finish();
    }

    fn released_to(scratch: &tempfile::TempDir, file: &str) -> ExportSpec {
        ExportSpec {
            release: Some(true),
            ..queued_to(scratch, file)
        }
    }

    fn started(response: Response) -> Started {
        match ok(response) {
            Reply::Started(started) => started,
            _ => panic!("not a job"),
        }
    }

    /// Puts a still with a cutout on `path`'s active timeline; its clip id.
    fn cut_out(api: &mut Api, path: &str) -> String {
        let added = view(ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::AddMedia {
                item: still("/nowhere/still.png"),
            }),
        })));
        let placed = view(ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::AddClipAtFirstFree {
                media_id: added.created_id.expect("minted"),
                start: 0.0,
            }),
        })));
        let clip_id = placed.created_id.expect("minted");
        ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::SetClipCutout {
                clip_id: clip_id.clone(),
                cutout: Some(
                    serde_json::from_value(json!({ "mode": "auto", "subject": "person" }))
                        .expect("a cutout"),
                ),
            }),
        }));
        clip_id
    }

    fn saves(api: &mut Api, path: &str) {
        ok(api.dispatch(Request::ProjectSave {
            path: path.to_owned(),
            name: None,
        }));
    }

    fn still_open(api: &mut Api, path: &str) -> bool {
        matches!(
            api.dispatch(Request::ProjectGet {
                path: path.to_owned()
            }),
            Response::Result(_)
        )
    }

    #[test]
    fn a_saved_project_is_released_and_another_holder_can_open_it() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Released");
        let (mut other, _other_scratch, _) = super::tests::api();
        let refused = err(other.dispatch(Request::ProjectOpen { path: path.clone() }));
        assert_ne!(
            refused.code,
            ErrorCode::NotFound,
            "held: {}",
            refused.message
        );
        let reply = started(run_export(&mut api, &path, released_to(&scratch, "1.mp4")));
        assert!(reply.released);
        assert_eq!(reply.reason, None);
        assert!(!still_open(&mut api, &path), "the API let it go");
        // Another holder - as the window would - opens it while it renders.
        ok(other.dispatch(Request::ProjectOpen { path: path.clone() }));
        api.finish();
        assert_eq!(state(&mut api, "j1"), JobState::Done);
    }

    #[test]
    fn unsaved_edits_keep_the_project() {
        let (mut api, scratch, _) = api();
        let (path, timeline) = titled(&mut api, &scratch, "Unsaved");
        shape_timeline(&mut api, &path, &timeline, (64, 36), 0.5);
        let reply = started(run_export(&mut api, &path, released_to(&scratch, "1.mp4")));
        assert!(!reply.released);
        assert_eq!(reply.reason.as_deref(), Some("unsaved"));
        assert!(
            still_open(&mut api, &path),
            "still the API's, edits and all"
        );
        api.finish();
    }

    #[test]
    fn analysis_keeps_the_project_before_unsaved_edits_do() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Analysis");
        cut_out(&mut api, &path);
        // Unsaved as well: analysis is the reason given.
        let reply = started(run_export(&mut api, &path, released_to(&scratch, "1.mp4")));
        assert!(!reply.released);
        assert_eq!(reply.reason.as_deref(), Some("analysis-cache"));
        assert!(still_open(&mut api, &path));
        api.finish();

        saves(&mut api, &path);
        let reply = started(run_export(&mut api, &path, released_to(&scratch, "2.mp4")));
        assert_eq!(reply.reason.as_deref(), Some("analysis-cache"), "saved too");
        api.finish();
    }

    #[test]
    fn an_earlier_jobs_analysis_keeps_the_project() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Earlier");
        let clip_id = cut_out(&mut api, &path);
        let holder = api.exporter().begin().expect("free");
        // j1 waits with a cutout to find; then the cutout is taken off.
        ok(run_export(&mut api, &path, queued_to(&scratch, "1.mp4")));
        ok(api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::SetClipCutout {
                clip_id,
                cutout: None,
            }),
        }));
        saves(&mut api, &path);
        let reply = started(run_export(&mut api, &path, released_to(&scratch, "2.mp4")));
        assert!(!reply.released);
        assert_eq!(reply.reason.as_deref(), Some("analysis-cache"));
        drop(holder);
        api.finish();
    }

    #[test]
    fn without_release_nothing_is_released_and_no_reason_given() {
        let (mut api, scratch, _) = api();
        let (path, _) = titled(&mut api, &scratch, "Kept");
        for release in [None, Some(false)] {
            let reply = started(run_export(
                &mut api,
                &path,
                ExportSpec {
                    release,
                    ..queued_to(&scratch, "1.mp4")
                },
            ));
            assert!(!reply.released);
            assert_eq!(reply.reason, None);
            assert!(still_open(&mut api, &path));
            api.finish();
        }
    }

    /// A saved project with three timelines, each holding a title, and
    /// their ids.
    fn series(api: &mut Api, scratch: &tempfile::TempDir) -> (String, Vec<String>) {
        let (path, first) = titled(api, scratch, "Series");
        let mut timelines = vec![first];
        for _ in 0..2 {
            let id = view(ok(api.dispatch(Request::EditApply {
                path: path.clone(),
                command: Box::new(Command::AddTimeline),
            })))
            .project
            .active_timeline_id;
            shape_timeline(api, &path, &id, (64, 36), 0.5);
            timelines.push(id);
        }
        saves(api, &path);
        (path, timelines)
    }

    fn episode(scratch: &tempfile::TempDir, timeline: &str, file: &str) -> ExportSpec {
        ExportSpec {
            output: scratch.path().join(file).to_string_lossy().into_owned(),
            timeline_id: Some(timeline.to_owned()),
            ..ExportSpec::default()
        }
    }

    fn enqueue(api: &mut Api, path: &str, jobs: Vec<ExportSpec>) -> Response {
        api.dispatch(Request::ExportEnqueue {
            path: path.to_owned(),
            release: Some(true),
            jobs,
        })
    }

    #[test]
    fn a_series_is_queued_in_one_call_and_the_project_released_once() {
        let (mut api, scratch, events) = api();
        let (path, timelines) = series(&mut api, &scratch);
        let specs = timelines
            .iter()
            .enumerate()
            .map(|(index, id)| episode(&scratch, id, &format!("ep{index}.mp4")))
            .collect();
        let reply = match ok(enqueue(&mut api, &path, specs)) {
            Reply::Enqueued(reply) => reply,
            _ => panic!("not a batch"),
        };
        let names: Vec<_> = reply.jobs.iter().map(|job| job.job.as_str()).collect();
        assert_eq!(names, ["j1", "j2", "j3"]);
        assert!(reply.released);
        assert_eq!(reply.reason, None);
        assert!(!still_open(&mut api, &path));
        api.finish();
        for job in ["j1", "j2", "j3"] {
            assert_eq!(state(&mut api, job), JobState::Done);
        }
        assert_eq!(speakers(&events), ["j1", "j2", "j3"]);
    }

    #[test]
    fn one_bad_spec_refuses_the_whole_batch() {
        let (mut api, scratch, _) = api();
        let (path, timelines) = series(&mut api, &scratch);
        let refused = err(enqueue(
            &mut api,
            &path,
            vec![
                episode(&scratch, &timelines[0], "ep0.mp4"),
                episode(&scratch, "nope", "ep1.mp4"),
                episode(&scratch, &timelines[2], "ep2.mp4"),
            ],
        ));
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(refused.message.contains("jobs[1]"), "{}", refused.message);
        assert!(refused.message.contains("nope"), "{}", refused.message);
        assert!(api.job_list().is_empty(), "no job was made");
        assert!(still_open(&mut api, &path), "nor the project let go");

        let empty = err(enqueue(&mut api, &path, Vec::new()));
        assert_eq!(empty.code, ErrorCode::Invalid);
        let twice = err(enqueue(
            &mut api,
            &path,
            vec![
                episode(&scratch, &timelines[0], "same.mp4"),
                episode(&scratch, &timelines[1], "same.mp4"),
            ],
        ));
        assert_eq!(twice.code, ErrorCode::Invalid);
        assert!(twice.message.contains("jobs[1]"), "{}", twice.message);
        assert!(api.job_list().is_empty());
    }

    #[test]
    fn a_batch_that_cannot_start_a_job_stops_the_ones_it_started() {
        let (mut api, scratch, _) = api();
        let (path, timelines) = series(&mut api, &scratch);
        let second = episode(&scratch, &timelines[1], "ep1.mp4");
        api.refuse_launch = Some(second.output.clone());
        // j1 would take the free slot at once: held here, it waits.
        let holder = api.exporter().begin().expect("free");
        let refused = err(enqueue(
            &mut api,
            &path,
            vec![episode(&scratch, &timelines[0], "ep0.mp4"), second],
        ));
        assert_eq!(refused.code, ErrorCode::Failed);
        assert!(refused.message.contains("jobs[1]"), "{}", refused.message);
        assert!(
            settles(&mut api, "j1", JobState::Cancelled),
            "the batch's first job is stopped"
        );
        assert!(still_open(&mut api, &path), "nothing released");
        drop(holder);
        api.finish();
    }

    #[test]
    fn an_unknown_timeline_is_not_found_and_starts_nothing() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Unknown");
        let first = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        shape_timeline(&mut api, &path, &first, (64, 36), 1.0);
        let refused = err(api.dispatch(Request::ExportRun {
            path,
            spec: ExportSpec {
                output: scratch
                    .path()
                    .join("out.mp4")
                    .to_string_lossy()
                    .into_owned(),
                timeline_id: Some("nope".to_owned()),
                ..ExportSpec::default()
            },
        }));
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(refused.message.contains("nope"), "{}", refused.message);
        assert_eq!(api.running(), 0, "no job");
        assert!(api.stopper().cancel_all() == 0);
    }

    #[test]
    // spectra-scenario: preview-rendering / Manual and headless independence
    fn a_frame_comes_back_inline_when_no_output_is_named() {
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Frame");
        let picture = match ok(api.dispatch(Request::PreviewFrame {
            path: path.clone(),
            time: 0.0,
            output: None,
            width: Some(16),
            height: Some(9),
        })) {
            Reply::Picture(picture) => picture,
            _ => panic!("not a picture"),
        };
        assert_eq!((picture.width, picture.height), (16, 9));
        let png = base64::engine::general_purpose::STANDARD
            .decode(picture.png)
            .expect("base64");
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let reader = decoder.read_info().expect("a PNG");
        assert_eq!((reader.info().width, reader.info().height), (16, 9));

        let refused = err(api.dispatch(Request::PreviewFrame {
            path,
            time: 0.0,
            output: None,
            width: Some(0),
            height: Some(9),
        }));
        assert_eq!(refused.code, ErrorCode::Invalid);
    }

    #[test]
    fn writes_stay_under_the_roots() {
        let (mut api, scratch, _events) = api();
        let allowed = scratch.path().join("allowed");
        std::fs::create_dir_all(&allowed).expect("allowed");
        api.restrict_writes_to(vec![allowed.clone()]);
        let outside = scratch
            .path()
            .join("elsewhere")
            .to_string_lossy()
            .into_owned();
        let refused = err(api.dispatch(Request::ProjectCreate {
            location: outside.clone(),
            name: "Out".to_owned(),
            video: None,
        }));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(!scratch.path().join("elsewhere").exists(), "nothing made");
        let inside = allowed.to_string_lossy().into_owned();
        ok(api.dispatch(Request::ProjectCreate {
            location: inside.clone(),
            name: "In".to_owned(),
            video: None,
        }));
        let path = format!("{inside}/In");
        for output in [
            format!("{inside}/../elsewhere/frame.png"),
            format!("{outside}/frame.png"),
        ] {
            let refused = err(api.dispatch(Request::PreviewFrame {
                path: path.clone(),
                time: 0.0,
                output: Some(output.clone()),
                width: None,
                height: None,
            }));
            assert_eq!(refused.code, ErrorCode::Refused, "{output}");
        }
        // Under the root, into a folder not there yet, is fine.
        let written = serde_json::to_value(ok(api.dispatch(Request::PreviewFrame {
            path,
            time: 0.0,
            output: Some(format!("{inside}/frames/first.png")),
            width: Some(16),
            height: Some(9),
        })))
        .expect("JSON");
        assert!(
            written["path"]
                .as_str()
                .is_some_and(|written| written.ends_with("first.png"))
        );
    }

    #[test]
    fn a_frame_over_8k_a_side_is_invalid() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Big");
        let refused = err(api.dispatch(Request::PreviewFrame {
            path,
            time: 0.0,
            output: None,
            width: Some(65_535),
            height: Some(65_535),
        }));
        assert_eq!(refused.code, ErrorCode::Invalid);
    }

    #[test]
    fn a_project_the_window_holds_is_refused_and_the_other_way_round() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Mine");
        ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: false,
        }));
        let open = OpenProjects::default();
        api.share_open_projects(open.clone());
        open.claim(&path, Holder::Window)
            .expect("the window has it");
        let refused = err(api.dispatch(Request::ProjectOpen { path: path.clone() }));
        assert_eq!(refused.code, ErrorCode::Refused);
        open.release(&path);
        ok(api.dispatch(Request::ProjectOpen { path: path.clone() }));
        assert_eq!(open.holder(&path), Some(Holder::Api));
        let Err(Refusal::Here(owner)) = open.claim(&path, Holder::Window) else {
            panic!("the window was not refused by the API owner");
        };
        assert_eq!(
            (owner.pid, owner.role.as_str()),
            (Some(std::process::id()), "api")
        );
        assert!(
            owner.started_ms.is_some(),
            "the in-process claim has a start time"
        );
        assert!(
            Path::new(&path).join(lock::FILE).exists(),
            "and every other process by the lock"
        );
        ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: false,
        }));
        assert_eq!(open.holder(&path), None, "closing gives it back");
        assert!(!Path::new(&path).join(lock::FILE).exists(), "lock and all");
    }

    /// Two registers are two processes as far as the lock goes: an API
    /// that does not share the window's register - `concat --mcp` on its
    /// own - is kept off a folder the window has, and told the way in.
    #[test]
    fn a_project_another_process_holds_is_refused_with_the_way_in() {
        let (mut other, _other_scratch, _other_events) = api();
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Held");
        ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: false,
        }));
        let window = lock::ProjectLock::acquire(Path::new(&path), "window").expect("the window");
        let refused = err(api.dispatch(Request::ProjectOpen { path: path.clone() }));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(
            refused.message.contains("a Concat window (process"),
            "{}",
            refused.message
        );
        assert!(
            refused.message.contains("concat --mcp window"),
            "{}",
            refused.message
        );
        drop(window);
        ok(api.dispatch(Request::ProjectOpen { path: path.clone() }));

        let refused = err(other.dispatch(Request::ProjectOpen { path: path.clone() }));
        assert!(
            refused.message.contains("another Concat process"),
            "{}",
            refused.message
        );
    }

    /// A folder that will not take `concat.lock` is still claimed, without a
    /// lock: only contention is refused, never a read-only folder.
    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_is_claimed_without_a_lock() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = tempfile::tempdir().expect("scratch");
        let folder = scratch.path().join("ReadOnly");
        std::fs::create_dir(&folder).expect("folder");
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))
            .expect("read-only");
        let path = folder.to_string_lossy().into_owned();
        let open = OpenProjects::default();
        let claimed = open.claim(&path, Holder::Api);
        let lock_written = folder.join(lock::FILE).exists();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755))
            .expect("writable again");
        assert_eq!(claimed, Ok(()), "a read-only folder still opens");
        assert_eq!(open.holder(&path), Some(Holder::Api));
        assert!(!lock_written, "and holds no lock file");
    }

    /// Thirty seconds of video in the bin, described rather than probed:
    /// the source map reads ids and clips, never the file.
    fn footage(path: &str) -> NewMedia {
        NewMedia {
            path: path.to_owned(),
            name: "footage.mp4".to_owned(),
            duration: Some(30.0),
            kind: MediaKind::Video,
            width: Some(640),
            height: Some(360),
            frame_rate: Some(30.0),
            frame_rate_fraction: Some("30/1".to_owned()),
            video_codec: Some("h264".to_owned()),
            audio_codec: None,
            has_audio: false,
            audio_tracks: Vec::new(),
            origin: None,
            color_space: Default::default(),
        }
    }

    fn edit(api: &mut Api, path: &str, command: Command) -> EditorView {
        view(ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(command),
        })))
    }

    /// A cut of `media` on `track` from `start`, its head trimmed by `head`
    /// seconds (the start kept) and its tail by `tail`.
    fn cut(
        api: &mut Api,
        path: &str,
        media: &str,
        track: &str,
        start: f64,
        head: f64,
        tail: f64,
    ) -> String {
        let clip = edit(
            api,
            path,
            Command::AddClip {
                media_id: media.to_owned(),
                track_id: track.to_owned(),
                start,
                ripple: false,
            },
        )
        .created_id
        .expect("placed");
        for (edge, delta, ripple) in [
            (concat_project::commands::TrimEdge::Start, head, true),
            (concat_project::commands::TrimEdge::End, -tail, false),
        ] {
            edit(
                api,
                path,
                Command::TrimClip {
                    clip_id: clip.clone(),
                    edge,
                    delta,
                    ripple,
                },
            );
        }
        clip
    }

    /// The source map's example timeline: media M plays source 10..20 in
    /// clip A at 0 on the bottom lane, and 15..25 in B at 30 on the lane
    /// above. The project, M, A and B.
    fn footage_twice(
        api: &mut Api,
        scratch: &tempfile::TempDir,
    ) -> (String, String, String, String) {
        let path = project(api, scratch, "Twice");
        let media = edit(
            api,
            &path,
            Command::AddMedia {
                item: footage("/nowhere/m.mp4"),
            },
        )
        .created_id
        .expect("minted");
        let tracks: Vec<String> =
            view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
                .project
                .active()
                .tracks
                .iter()
                .map(|track| track.id.clone())
                .collect();
        let a = cut(api, &path, &media, &tracks[0], 0.0, 10.0, 10.0);
        let b = cut(api, &path, &media, &tracks[1], 30.0, 15.0, 5.0);
        let placed = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        let timing = |id: &str| {
            let clip = placed.project.active().clip(id).expect("placed");
            (clip.start, clip.source_start, clip.duration)
        };
        assert_eq!(
            (timing(&a), timing(&b)),
            ((0.0, 10.0, 10.0), (30.0, 15.0, 10.0))
        );
        (path, media, a, b)
    }

    fn map(path: &str, media: &str, source_times: Vec<f64>, timeline_id: Option<&str>) -> Request {
        Request::TimelineMapSourceTime {
            path: path.to_owned(),
            media_id: media.to_owned(),
            source_times,
            timeline_id: timeline_id.map(str::to_owned),
        }
    }

    fn mapped(response: Response) -> SourceTimes {
        match ok(response) {
            Reply::SourceTimes(times) => times,
            _ => panic!("not source times"),
        }
    }

    fn places(time: &SourceTime) -> Vec<(&str, f64)> {
        time.hits
            .iter()
            .map(|hit| (hit.clip_id.as_str(), hit.timeline_time))
            .collect()
    }

    #[test]
    fn source_times_map_to_every_clip_that_plays_them() {
        let (mut api, scratch, _) = api();
        let (path, media, a, b) = footage_twice(&mut api, &scratch);
        // Not on the microsecond grid: mapped as 17 s, echoed as asked.
        let asked = 17.000_000_4;
        let found = mapped(api.dispatch(map(&path, &media, vec![asked, 30.0], None)));
        assert_eq!(found.times.len(), 2);
        assert_eq!(found.times[0].source_time, asked);
        assert_eq!(
            places(&found.times[0]),
            [(a.as_str(), 7.0), (b.as_str(), 32.0)]
        );
        let hit = &found.times[0].hits[1];
        assert_eq!(
            (hit.clip_start, hit.clip_end, hit.hidden),
            (30.0, 40.0, false)
        );
        assert_eq!(found.times[1].source_time, 30.0);
        assert!(found.times[1].hits.is_empty(), "cut out");

        // A hidden lane still answers, and says so.
        let lane = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active()
            .tracks[1]
            .id
            .clone();
        edit(
            &mut api,
            &path,
            Command::SetTrackFlag {
                track_id: lane,
                flag: concat_project::commands::TrackFlag::Visible,
                value: false,
            },
        );
        let found = mapped(api.dispatch(map(&path, &media, vec![22.0], None)));
        assert_eq!(places(&found.times[0]), [(b.as_str(), 37.0)]);
        assert!(found.times[0].hits[0].hidden);
    }

    #[test]
    fn source_times_map_on_the_timeline_named() {
        let (mut api, scratch, _) = api();
        let (path, media, a, _) = footage_twice(&mut api, &scratch);
        let first = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id;
        let second = edit(&mut api, &path, Command::AddTimeline).project;
        let lane = second.active().tracks[0].id.clone();
        let second = second.active_timeline_id;
        let other = cut(&mut api, &path, &media, &lane, 5.0, 0.0, 0.0);
        edit(
            &mut api,
            &path,
            Command::SelectTimeline {
                timeline_id: first.clone(),
            },
        );
        let named = mapped(api.dispatch(map(&path, &media, vec![17.0], Some(&second))));
        assert_eq!(places(&named.times[0]), [(other.as_str(), 22.0)]);
        let active = mapped(api.dispatch(map(&path, &media, vec![17.0], None)));
        assert_eq!(places(&active.times[0])[0], (a.as_str(), 7.0));
        let after = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        assert_eq!(after.project.active_timeline_id, first, "still active");
    }

    #[test]
    fn mapping_source_times_refuses_what_it_cannot_find_or_read() {
        let (mut api, scratch, _) = api();
        let (path, media, _, _) = footage_twice(&mut api, &scratch);
        let refused = err(api.dispatch(map(&path, "m404", vec![1.0], None)));
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(refused.message.contains("m404"), "{}", refused.message);
        let refused = err(api.dispatch(map(&path, &media, vec![1.0], Some("tl404"))));
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(refused.message.contains("tl404"), "{}", refused.message);

        let refused = err(api.dispatch(map(&path, &media, Vec::new(), None)));
        assert_eq!(refused.code, ErrorCode::Invalid);
        let most = mapped(api.dispatch(map(&path, &media, vec![12.0; MAX_SOURCE_TIMES], None)));
        assert_eq!(most.times.len(), MAX_SOURCE_TIMES);
        let refused = err(api.dispatch(map(&path, &media, vec![12.0; MAX_SOURCE_TIMES + 1], None)));
        assert_eq!(refused.code, ErrorCode::Invalid);
        assert!(refused.message.contains("10001"), "{}", refused.message);
        for (times, index) in [
            (vec![1.0, -0.5], 1),
            (vec![f64::NAN], 0),
            (vec![2.0, 3.0, f64::INFINITY], 2),
        ] {
            let refused = err(api.dispatch(map(&path, &media, times, None)));
            assert_eq!(refused.code, ErrorCode::Invalid);
            assert!(
                refused.message.contains(&format!("sourceTimes[{index}]")),
                "{}",
                refused.message
            );
        }

        // Past every clip's reach is nowhere, not an error.
        let far = mapped(api.dispatch(map(&path, &media, vec![7_000_000.0], None)));
        assert!(far.times[0].hits.is_empty());

        let closed = scratch.path().join("Closed").to_string_lossy().into_owned();
        let refused = err(api.dispatch(map(&closed, &media, vec![1.0], None)));
        assert_eq!(refused.code, ErrorCode::NotOpen);
    }

    #[test]
    fn mapping_source_times_reads_and_changes_nothing() {
        let (mut api, scratch, _) = api();
        let (path, media, _, _) = footage_twice(&mut api, &scratch);
        ok(api.dispatch(Request::ProjectSave {
            path: path.clone(),
            name: None,
        }));
        let document =
            |api: &mut Api| ok(api.dispatch(Request::ProjectDocument { path: path.clone() }));
        let before = serde_json::to_value(document(&mut api)).expect("JSON");
        let undo_before =
            view(ok(api.dispatch(Request::ProjectGet { path: path.clone() }))).can_undo;
        assert!(!api.session(&path).expect("open").unsaved());

        mapped(api.dispatch(map(&path, &media, vec![17.0, 30.0], None)));

        assert_eq!(
            serde_json::to_value(document(&mut api)).expect("JSON"),
            before
        );
        let after = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        assert_eq!(after.can_undo, undo_before);
        assert!(!api.session(&path).expect("open").unsaved());

        // Had the map left a step in the history, undo would take that one
        // and leave the document as it was; it takes the last edit instead.
        ok(api.dispatch(Request::EditUndo { path: path.clone() }));
        assert_ne!(
            serde_json::to_value(document(&mut api)).expect("JSON"),
            before
        );
    }

    fn chapters(api: &mut Api, path: &str, timeline_id: Option<&str>) -> Response {
        api.dispatch(Request::TimelineChapters {
            path: path.to_owned(),
            timeline_id: timeline_id.map(str::to_owned),
        })
    }

    fn marker(time: f64, label: &str, kind: concat_project::model::MarkerKind) -> Command {
        Command::AddMarker {
            timeline_id: None,
            time,
            label: label.to_owned(),
            kind: Some(kind),
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Save and cross-surface reopening
    fn chapters_are_the_text_youtube_reads_and_change_nothing() {
        use concat_project::model::MarkerKind::{Chapter, Note};
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Chapters");
        edit(&mut api, &path, marker(65.4, "法則 01", Chapter));
        let intro = edit(&mut api, &path, marker(0.0, "Intro", Chapter))
            .created_id
            .expect("an id");
        edit(&mut api, &path, marker(30.0, "check", Note));
        let unsaved_before = api.session(&path).expect("open").unsaved();
        let undo_before =
            view(ok(api.dispatch(Request::ProjectGet { path: path.clone() }))).can_undo;
        let Reply::Chapters(found) = ok(chapters(&mut api, &path, None)) else {
            panic!("not chapters");
        };
        assert_eq!(found.text, "0:00 Intro\n1:05 法則 01");
        assert_eq!(found.chapters.len(), 2);
        assert_eq!(found.chapters[1].stamp, "1:05");
        let wire = serde_json::to_value(Reply::Chapters(found)).expect("JSON");
        assert_eq!(wire["chapters"][0]["markerId"], json!(intro), "{wire}");
        assert_eq!(wire["chapters"][1]["time"], json!(65.4), "{wire}");
        let after = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })));
        assert_eq!(after.can_undo, undo_before);
        assert_eq!(api.session(&path).expect("open").unsaved(), unsaved_before);
    }

    #[test]
    fn chapters_are_refused_without_a_chapter_at_zero_or_a_timeline() {
        use concat_project::model::MarkerKind::{Chapter, Note};
        let (mut api, scratch, _) = api();
        let path = project(&mut api, &scratch, "Chapters");
        let none = err(chapters(&mut api, &path, None));
        assert_eq!(none.code, ErrorCode::Invalid, "{}", none.message);
        edit(&mut api, &path, marker(0.0, "a note", Note));
        edit(&mut api, &path, marker(4.0, "Intro", Chapter));
        let late = err(chapters(&mut api, &path, None));
        assert_eq!(late.code, ErrorCode::Invalid);
        assert!(late.message.contains("0:04"), "{}", late.message);
        let elsewhere = err(chapters(&mut api, &path, Some("tl404")));
        assert_eq!(elsewhere.code, ErrorCode::NotFound);
        let active = view(ok(api.dispatch(Request::ProjectGet { path: path.clone() })))
            .project
            .active_timeline_id
            .clone();
        edit(&mut api, &path, marker(0.0, "Start", Chapter));
        let Reply::Chapters(named) = ok(chapters(&mut api, &path, Some(&active))) else {
            panic!("not chapters");
        };
        assert_eq!(named.text, "0:00 Start\n0:04 Intro");
    }

    fn attach(api: &mut Api, path: &str) -> concat_project::authority::DocumentHandle {
        match ok(api.dispatch(Request::DocumentAttach {
            path: path.to_owned(),
        })) {
            Reply::AuthorityHandle(handle) => handle,
            _ => panic!("not a handle"),
        }
    }

    fn title(api: &mut Api, path: &str) -> String {
        let reply = ok(api.dispatch(Request::EditApply {
            path: path.to_owned(),
            command: Box::new(Command::AddTextClip {
                above: false,
                track_id: None,
                start: 0.0,
                style: None,
                duration: Some(1.0),
                offset_y: None,
            }),
        }));
        view(reply).created_id.expect("an id")
    }

    fn revision(
        api: &mut Api,
        path: &str,
        handle: &concat_project::authority::DocumentHandle,
    ) -> u64 {
        match ok(api.dispatch(Request::DocumentRead {
            path: path.to_owned(),
            handle: handle.clone(),
        })) {
            Reply::AuthorityRead(view) => view.revision,
            _ => panic!("not a read"),
        }
    }

    fn opacity_intent(base: u64, clip: &str, opacity: f64) -> concat_project::authority::Intent {
        concat_project::authority::Intent {
            kind: concat_project::authority::IntentKind::Edit,
            semantic_target: "document".to_owned(),
            task_id: None,
            base_revision: base,
            commands: vec![concat_project::authority::AuthorityCommand::SetOpacity {
                clip_id: clip.to_owned(),
                opacity,
            }],
            dependencies: Vec::new(),
        }
    }

    fn prepare(
        api: &mut Api,
        path: &str,
        handle: &concat_project::authority::DocumentHandle,
        operation: &str,
        intent: concat_project::authority::Intent,
    ) -> concat_project::authority::PreparedView {
        match ok(api.dispatch(Request::DocumentPrepare {
            path: path.to_owned(),
            handle: handle.clone(),
            session_epoch: handle.epoch.0,
            base_revision: intent.base_revision,
            operation_id: operation.to_owned(),
            intent,
            payload_digest: None,
        })) {
            Reply::AuthorityPrepared(prepared) => prepared,
            _ => panic!("not prepared"),
        }
    }

    fn submit(
        api: &mut Api,
        path: &str,
        handle: &concat_project::authority::DocumentHandle,
        operation: &str,
        intent: concat_project::authority::Intent,
        prepared: Option<String>,
    ) -> Response {
        api.dispatch(Request::DocumentSubmit {
            path: path.to_owned(),
            handle: handle.clone(),
            session_epoch: handle.epoch.0,
            base_revision: intent.base_revision,
            operation_id: operation.to_owned(),
            intent,
            payload_digest: None,
            prepared,
        })
    }

    #[test]
    fn document_attach_binds_the_owner_and_a_payload_cannot_claim_one() {
        use concat_project::authority::Principal;

        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let handle = attach(&mut api, &path);
        assert_eq!(handle.principal, Principal::Owner);

        let spoofed = serde_json::from_value::<Request>(json!({
            "method": "document.attach",
            "path": path,
            "principal": "delegated",
        }));
        if let Ok(request) = spoofed {
            match ok(api.dispatch(request)) {
                Reply::AuthorityHandle(handle) => {
                    assert_eq!(
                        handle.principal,
                        Principal::Owner,
                        "the payload was ignored"
                    )
                }
                _ => panic!("not a handle"),
            }
        }
    }

    #[test]
    fn document_prepare_submit_read_and_retry() {
        use concat_project::authority::ReceiptStatus;

        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);
        let handle = attach(&mut api, &path);
        let base = revision(&mut api, &path, &handle);
        let intent = opacity_intent(base, &clip, 0.5);
        let prepared = prepare(&mut api, &path, &handle, "1", intent.clone());
        assert_eq!(prepared.base_revision, base);
        let receipt = match ok(submit(
            &mut api,
            &path,
            &handle,
            "1",
            intent.clone(),
            Some(prepared.prepared),
        )) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        assert!(matches!(receipt.status, ReceiptStatus::Committed { .. }));

        let read = match ok(api.dispatch(Request::DocumentRead {
            path: path.clone(),
            handle: handle.clone(),
        })) {
            Reply::AuthorityRead(view) => view,
            _ => panic!("not a read"),
        };
        assert_eq!(read.clips.len(), 1);
        assert_eq!(read.clips[0].opacity, 0.5);

        let found = match ok(api.dispatch(Request::DocumentOperation {
            path: path.clone(),
            handle: handle.clone(),
            operation_id: "1".to_owned(),
        })) {
            Reply::AuthorityOperation(found) => found,
            _ => panic!("not an operation"),
        };
        assert_eq!(found, Some(receipt.clone()));

        let retried = match ok(submit(&mut api, &path, &handle, "1", intent, None)) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        assert_eq!(retried, receipt, "a retry returns the original");
    }

    #[test]
    fn document_refuses_a_stale_base_without_a_partial_apply() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);
        let handle = attach(&mut api, &path);
        let base = revision(&mut api, &path, &handle);
        let first = opacity_intent(base, &clip, 0.5);
        let second = opacity_intent(base, &clip, 0.25);
        let first_prepared = prepare(&mut api, &path, &handle, "1", first.clone());
        let second_prepared = prepare(&mut api, &path, &handle, "2", second.clone());
        ok(submit(
            &mut api,
            &path,
            &handle,
            "1",
            first,
            Some(first_prepared.prepared),
        ));
        let refused = err(submit(
            &mut api,
            &path,
            &handle,
            "2",
            second,
            Some(second_prepared.prepared),
        ));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(
            refused.message.contains("revision conflict"),
            "{}",
            refused.message
        );

        let read = match ok(api.dispatch(Request::DocumentRead { path, handle })) {
            Reply::AuthorityRead(view) => view,
            _ => panic!("not a read"),
        };
        assert_eq!(read.clips[0].opacity, 0.5, "the first edit stands");
    }

    #[test]
    fn document_cancel_reserves_before_admission_and_unknown_task_is_not_found() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);
        let handle = attach(&mut api, &path);
        let base = revision(&mut api, &path, &handle);
        match ok(api.dispatch(Request::DocumentCancel {
            path: path.clone(),
            handle: handle.clone(),
            operation_id: "9".to_owned(),
        })) {
            Reply::Done(_) => {}
            _ => panic!("not done"),
        }
        let refused = err(submit(
            &mut api,
            &path,
            &handle,
            "9",
            opacity_intent(base, &clip, 0.5),
            None,
        ));
        assert_eq!(refused.code, ErrorCode::Cancelled);

        let unknown = err(api.dispatch(Request::DocumentRevoke {
            path,
            handle,
            task_id: "no-such-task".to_owned(),
        }));
        assert_eq!(unknown.code, ErrorCode::NotFound);
    }

    #[test]
    fn document_undo_is_top_only_and_retries_once() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);
        let handle = attach(&mut api, &path);
        let base = revision(&mut api, &path, &handle);
        let first = match ok(submit(
            &mut api,
            &path,
            &handle,
            "1",
            opacity_intent(base, &clip, 0.5),
            None,
        )) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        let second = match ok(submit(
            &mut api,
            &path,
            &handle,
            "2",
            opacity_intent(base + 1, &clip, 0.25),
            None,
        )) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        let not_top = err(api.dispatch(Request::DocumentUndo {
            path: path.clone(),
            handle: handle.clone(),
            target: first,
            operation_id: "u1".to_owned(),
        }));
        assert_eq!(not_top.code, ErrorCode::Refused);

        let undone = match ok(api.dispatch(Request::DocumentUndo {
            path: path.clone(),
            handle: handle.clone(),
            target: second.clone(),
            operation_id: "u1".to_owned(),
        })) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        let retried = match ok(api.dispatch(Request::DocumentUndo {
            path,
            handle,
            target: second,
            operation_id: "u1".to_owned(),
        })) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        assert_eq!(retried, undone, "the retry does not undo again");
    }

    #[test]
    fn the_shared_token_mode_is_named_and_attach_is_the_owner() {
        use concat_project::authority::Principal;

        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let capabilities = api.version().capabilities;
        assert!(capabilities.iter().any(|name| name == "shared-token"));
        assert!(
            !capabilities.iter().any(|name| name == "delegation"),
            "one shared token cannot present a delegation"
        );
        let handle = attach(&mut api, &path);
        assert_eq!(handle.principal, Principal::Owner);
    }

    #[test]
    fn the_authority_epoch_is_persisted_and_an_old_prepared_is_refused() {
        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);
        let handle = attach(&mut api, &path);
        let base = revision(&mut api, &path, &handle);
        let intent = opacity_intent(base, &clip, 0.5);
        let prepared = prepare(&mut api, &path, &handle, "1", intent.clone());
        ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: true,
        }));
        ok(api.dispatch(Request::ProjectOpen { path: path.clone() }));
        let reopened = attach(&mut api, &path);
        assert!(
            reopened.epoch.0 > handle.epoch.0,
            "a reopen takes a new epoch: {:?} -> {:?}",
            handle.epoch,
            reopened.epoch
        );
        let refused = err(submit(
            &mut api,
            &path,
            &handle,
            "1",
            intent,
            Some(prepared.prepared),
        ));
        assert_eq!(refused.code, ErrorCode::Unauthorized);
        assert!(
            !refused.message.contains("prep-"),
            "no prepared handle leaks: {}",
            refused.message
        );
    }

    /// The full M0 journey at the API layer, in one sitting: attach,
    /// scoped read, prepare, submit, receipt by operation lookup,
    /// same-intent retry executing once, stale epoch and stale base
    /// refused, top-receipt undo, and a reopened session under a
    /// strictly newer epoch. Piecewise coverage lives in the
    /// document_* tests above and in concat-project's authority and
    /// epoch-store tests; this pins them into one causal chain.
    #[test]
    fn document_authority_journey_attach_read_prepare_submit_lookup_and_undo() {
        use concat_project::authority::{Epoch, Principal, ReceiptStatus};

        let (mut api, scratch, _events) = api();
        let path = project(&mut api, &scratch, "Doc");
        let clip = title(&mut api, &path);

        // Attach: the caller is the transport-authenticated owner, and
        // the handle names the live epoch.
        let handle = attach(&mut api, &path);
        assert_eq!(handle.principal, Principal::Owner);
        let epoch0 = handle.epoch.0;
        assert!(
            epoch0 >= 1,
            "a persisted epoch, not a default zero: {epoch0}"
        );

        // Scoped read: this caller, this epoch, only its clips.
        let read = match ok(api.dispatch(Request::DocumentRead {
            path: path.clone(),
            handle: handle.clone(),
        })) {
            Reply::AuthorityRead(view) => view,
            _ => panic!("not a read"),
        };
        assert_eq!(read.authority, handle.authority);
        assert_eq!(read.epoch, handle.epoch);
        assert!(read.clips.iter().any(|c| c.id == clip), "{read:?}");
        let base = read.revision;
        let opacity_before = read
            .clips
            .iter()
            .find(|c| c.id == clip)
            .expect("the clip is readable")
            .opacity;

        // Prepare, then submit under the prepared handle.
        let intent = opacity_intent(base, &clip, 0.5);
        let digest = intent.digest();
        let prepared = prepare(&mut api, &path, &handle, "journey-1", intent.clone());
        assert_eq!(prepared.digest, digest);
        assert_eq!(prepared.base_revision, base);
        let receipt = match ok(submit(
            &mut api,
            &path,
            &handle,
            "journey-1",
            intent.clone(),
            Some(prepared.prepared.clone()),
        )) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        // The receipt is this caller's, for exactly this operation and
        // intent, and carries nothing else: no snapshot, no path, no
        // credential, no prepared handle.
        assert_eq!(receipt.operation_id, "journey-1");
        assert_eq!(receipt.digest, digest);
        assert!(matches!(
            receipt.status,
            ReceiptStatus::Committed { revision, .. } if revision == base + 1
        ));
        let value = serde_json::to_value(&receipt).expect("serialises");
        let keys: std::collections::BTreeSet<&str> = value
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            ["digest", "operationId", "status"].into_iter().collect()
        );
        let text = value.to_string();
        for private in ["snapshot", "token", "credential", "secret", "prepared"] {
            assert!(!text.contains(private), "{private} in {text}");
        }
        assert!(!text.contains(&path), "no filesystem path in {text}");
        assert_eq!(revision(&mut api, &path, &handle), base + 1);

        // Same intent, same operation id: the ledger answers the
        // original receipt and nothing executes twice.
        let retried = match ok(submit(
            &mut api,
            &path,
            &handle,
            "journey-1",
            intent.clone(),
            None,
        )) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        assert_eq!(retried, receipt, "a matching retry returns the original");
        assert_eq!(revision(&mut api, &path, &handle), base + 1);

        // Operation lookup by id returns that same receipt.
        let found = match ok(api.dispatch(Request::DocumentOperation {
            path: path.clone(),
            handle: handle.clone(),
            operation_id: "journey-1".to_owned(),
        })) {
            Reply::AuthorityOperation(found) => found,
            _ => panic!("not an operation"),
        };
        assert_eq!(found, Some(receipt.clone()));

        // An old epoch is refused before anything is consulted, and an
        // old base conflicts - neither moves the document.
        let mut stale_epoch = handle.clone();
        stale_epoch.epoch = Epoch(epoch0 - 1);
        let now = revision(&mut api, &path, &handle);
        let refused = err(submit(
            &mut api,
            &path,
            &stale_epoch,
            "journey-old-epoch",
            opacity_intent(now, &clip, 0.25),
            None,
        ));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("session changed"), "{refused}");

        let refused = err(submit(
            &mut api,
            &path,
            &handle,
            "journey-old-base",
            opacity_intent(base, &clip, 0.25),
            None,
        ));
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("revision conflict"), "{refused}");
        assert_eq!(revision(&mut api, &path, &handle), base + 1);

        // Undo the top receipt as its own operation: the document
        // returns to the pre-submit opacity under a new revision.
        let undone = match ok(api.dispatch(Request::DocumentUndo {
            path: path.clone(),
            handle: handle.clone(),
            target: receipt.clone(),
            operation_id: "journey-undo".to_owned(),
        })) {
            Reply::AuthorityReceipt(receipt) => receipt,
            _ => panic!("not a receipt"),
        };
        assert!(matches!(
            undone.status,
            ReceiptStatus::Committed { revision, .. } if revision == base + 2
        ));
        let read = match ok(api.dispatch(Request::DocumentRead {
            path: path.clone(),
            handle: handle.clone(),
        })) {
            Reply::AuthorityRead(view) => view,
            _ => panic!("not a read"),
        };
        assert_eq!(read.revision, base + 2);
        assert_eq!(
            read.clips
                .iter()
                .find(|c| c.id == clip)
                .expect("clip")
                .opacity,
            opacity_before
        );

        // Reopen the same project: the epoch store has moved on, so the
        // new handle is strictly newer and the old handle is refused
        // against the new session rather than silently revived.
        match ok(api.dispatch(Request::ProjectClose {
            path: path.clone(),
            save: true,
        })) {
            Reply::Done(_) => {}
            _ => panic!("not done"),
        }
        match ok(api.dispatch(Request::ProjectOpen { path: path.clone() })) {
            Reply::View(_) => {}
            _ => panic!("not a view"),
        }
        let reopened = attach(&mut api, &path);
        assert!(
            reopened.epoch.0 > epoch0,
            "epoch monotonic across reopen: {} -> {}",
            epoch0,
            reopened.epoch.0
        );
        // A reopened session is a new authority under a new epoch, so
        // the old handle is refused outright (its authority no longer
        // exists here), never silently carried over.
        let refused = err(api.dispatch(Request::DocumentRead { path, handle }));
        assert_eq!(refused.code, ErrorCode::Unauthorized, "{refused}");
    }

    #[test]
    fn document_errors_name_no_credential_or_snapshot() {
        use concat_project::authority::{AuthorityError, Receipt, ReceiptStatus};

        let receipt = Receipt {
            operation_id: "1".to_owned(),
            digest: "abc".to_owned(),
            status: ReceiptStatus::Committed {
                revision: 2,
                history: 3,
            },
        };
        let errors = [
            AuthorityError::Unauthorized,
            AuthorityError::WrongEpoch { handle: 1, live: 2 },
            AuthorityError::RevisionConflict {
                expected: 1,
                actual: 2,
            },
            AuthorityError::ScopeViolation {
                diff: "clips +0 -1 ~0".to_owned(),
            },
            AuthorityError::PayloadMismatch,
            AuthorityError::OperationConflict,
            AuthorityError::ResourceLimit,
            AuthorityError::TaskRevoked,
            AuthorityError::TaskNotFound,
            AuthorityError::Cancelled,
            AuthorityError::AlreadyCommitted(receipt),
            AuthorityError::UndoConflict,
            AuthorityError::UnknownPrepared,
            AuthorityError::InvalidCommand("opacity is outside 0..=1".to_owned()),
            AuthorityError::DependencyMissing("1".to_owned()),
        ];
        for error in errors {
            let mapped = Api::document_refused(error);
            let text = mapped.message.to_lowercase();
            for private in [
                "token",
                "signature",
                "snapshot",
                "prep-",
                "secret",
                "credential",
            ] {
                assert!(!text.contains(private), "{private} in {text}");
            }
        }
    }

    #[test]
    fn document_calls_go_through_the_window_bridge() {
        use concat_host::bridge::{AuthorityBridge, BridgeLimits, BridgeReply, BridgeRequest};
        use concat_host::session::Session;
        use concat_project::DocumentSettings;
        use std::sync::atomic::{AtomicBool, Ordering};

        let scratch = tempfile::tempdir().expect("scratch");
        let folder = scratch.path().join("Doc");
        std::fs::create_dir_all(&folder).expect("folder");
        let path = folder.to_string_lossy().into_owned();
        let settings = DocumentSettings {
            name: "Doc".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
            canvas: [0, 0, 0, 255],
        };
        let bridge = AuthorityBridge::new(&path, BridgeLimits::default());
        let gate = bridge.interaction();
        let stop = Arc::new(AtomicBool::new(false));
        let gui = {
            let bridge = bridge.clone();
            let stop = Arc::clone(&stop);
            let path = path.clone();
            std::thread::spawn(move || {
                let session = Session::open(&path, settings).expect("the window's session");
                while !stop.load(Ordering::SeqCst) {
                    bridge.poll(|request| match request {
                        BridgeRequest::Attach { principal } => match session.attach(principal) {
                            Ok(handle) => BridgeReply::Handle(handle),
                            Err(error) => BridgeReply::Refused(error),
                        },
                        BridgeRequest::Read { handle } => match session.scoped_view(&handle) {
                            Ok(view) => BridgeReply::Read(view),
                            Err(error) => BridgeReply::Refused(error),
                        },
                        _ => BridgeReply::Refused(
                            concat_project::authority::AuthorityError::Unauthorized,
                        ),
                    });
                    std::thread::yield_now();
                }
            })
        };

        let (api, _scratch, _events) = api();
        let mut api = api.with_bridge(bridge);
        let handle = match ok(api.dispatch(Request::DocumentAttach { path: path.clone() })) {
            Reply::AuthorityHandle(handle) => handle,
            _ => panic!("not a handle"),
        };
        let read = match ok(api.dispatch(Request::DocumentRead {
            path: path.clone(),
            handle: handle.clone(),
        })) {
            Reply::AuthorityRead(view) => view,
            _ => panic!("not a read"),
        };
        assert_eq!(read.revision, 0);
        assert_eq!(read.clips.len(), 0);

        let guard = gate.begin();
        let busy = err(api.dispatch(Request::DocumentRead {
            path: path.clone(),
            handle: handle.clone(),
        }));
        assert_eq!(busy.code, ErrorCode::Busy);
        drop(guard);

        api.bridge().expect("a bridge").close();
        let closed = err(api.dispatch(Request::DocumentRead { path, handle }));
        assert_eq!(closed.code, ErrorCode::Refused);
        assert!(
            closed.message.contains("session changed"),
            "a closed bridge is a session change, not a missing project: {closed}"
        );
        stop.store(true, Ordering::SeqCst);
        gui.join().expect("the window thread");
    }
    #[test]
    fn module_operations_journey_over_dispatch() {
        use concat_project::modules::{Limits as ModuleLimits, PublishTarget, parse_definition};
        let (mut api, _scratch, _events) = api();
        let discovery = match ok(api.dispatch(Request::ModuleDiscover)) {
            Reply::ModuleDiscovery(text) => text,
            _other => panic!("discovery: not a discovery reply"),
        };
        assert!(discovery.contains("shape.rectangle"), "{discovery}");
        assert!(discovery.contains("\"evaluation\":false"), "{discovery}");

        let handle = match ok(api.dispatch(Request::ModuleAttach)) {
            Reply::ModuleHandle(handle) => handle,
            _other => panic!("attach: not a module handle"),
        };
        assert_eq!(handle.principal, Principal::Owner);

        let tile = parse_definition(
            r#"{"schemaVersion":1,"parameters":[],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
            &ModuleLimits::default(),
        )
        .unwrap();
        let draft = match ok(api.dispatch(Request::ModuleCreateDraft {
            handle: handle.clone(),
            definition: tile.clone(),
            resolver: Default::default(),
        })) {
            Reply::ModuleDraft(draft) => draft,
            _other => panic!("create: not a draft reply"),
        };
        let evidence = match ok(api.dispatch(Request::ModuleValidateDraft {
            handle: handle.clone(),
            draft: draft.clone(),
            resolver: Default::default(),
        })) {
            Reply::ModuleEvidence(evidence) => evidence,
            _other => panic!("validate: not evidence"),
        };
        let target = PublishTarget {
            scope: "team".into(),
            label: "tile".into(),
            audience: [Principal::Owner].into_iter().collect(),
        };
        let receipt = match ok(api.dispatch(Request::ModulePublish {
            handle: handle.clone(),
            draft: draft.clone(),
            evidence: evidence.clone(),
            target,
            operation_id: "api-1".into(),
            task_id: None,
            resolver: Default::default(),
        })) {
            Reply::ModuleReceipt(receipt) => receipt,
            _other => panic!("publish: not a receipt"),
        };
        assert_eq!(receipt.definition_digest, tile.digest());
        let record = match ok(api.dispatch(Request::ModuleReadPublished {
            handle,
            digest: tile.digest(),
        })) {
            Reply::ModulePublished(record) => record,
            _other => panic!("read published: not a record"),
        };
        assert_eq!(record.label, "tile");
    }

    #[test]
    fn module_read_of_unknown_digest_leaks_nothing() {
        let (mut api, _scratch, _events) = api();
        let handle = match ok(api.dispatch(Request::ModuleAttach)) {
            Reply::ModuleHandle(handle) => handle,
            _other => panic!("attach: not a module handle"),
        };
        let unknown = "e".repeat(64);
        let refused = err(api.dispatch(Request::ModuleReadPublished {
            handle,
            digest: unknown.clone(),
        }));
        // Same answer shape as any unreadable digest: nothing about what
        // exists, and the guessed digest is not echoed back as a oracle.
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert!(!refused.message.contains(&unknown), "{}", refused.message);
    }
    #[test]
    fn module_existing_but_unreadable_matches_unknown() {
        use concat_project::modules::{Limits as ModuleLimits, PublishTarget, parse_definition};
        let (mut api, _scratch, _events) = api();
        let handle = match ok(api.dispatch(Request::ModuleAttach)) {
            Reply::ModuleHandle(handle) => handle,
            _other => panic!("attach: not a module handle"),
        };
        let tile = parse_definition(
            r#"{"schemaVersion":1,"parameters":[],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
            &ModuleLimits::default(),
        )
        .unwrap();
        let draft = match ok(api.dispatch(Request::ModuleCreateDraft {
            handle: handle.clone(),
            definition: tile.clone(),
            resolver: Default::default(),
        })) {
            Reply::ModuleDraft(draft) => draft,
            _other => panic!("create: not a draft reply"),
        };
        let evidence = match ok(api.dispatch(Request::ModuleValidateDraft {
            handle: handle.clone(),
            draft: draft.clone(),
            resolver: Default::default(),
        })) {
            Reply::ModuleEvidence(evidence) => evidence,
            _other => panic!("validate: not evidence"),
        };
        // Published for somebody else only: even the publishing owner,
        // not being in the audience, reads it as unknown.
        ok(api.dispatch(Request::ModulePublish {
            handle: handle.clone(),
            draft,
            evidence,
            target: PublishTarget {
                scope: "team".into(),
                label: "theirs".into(),
                audience: [Principal::Delegated("other".into())].into_iter().collect(),
            },
            operation_id: "api-other".into(),
            task_id: None,
            resolver: Default::default(),
        }));
        let existing = err(api.dispatch(Request::ModuleReadPublished {
            handle: handle.clone(),
            digest: tile.digest(),
        }));
        let unknown = err(api.dispatch(Request::ModuleReadPublished {
            handle,
            digest: "f".repeat(64),
        }));
        assert_eq!(existing, unknown);
    }

    /// A request as a caller writes it, and how it is answered.
    fn asked(api: &mut Api, method: &str, params: serde_json::Value) -> Result<Reply, ApiError> {
        let line =
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let call = crate::rpc::Call::parse(&line.to_string()).map_err(|(_, error)| error)?;
        match api.dispatch(call.request) {
            Response::Result(reply) => Ok(reply),
            Response::Error(error) => Err(error),
        }
    }

    /// The reply to one `module.*` request of the owner as JSON, or its error.
    fn module(
        api: &mut Api,
        method: &str,
        mut params: serde_json::Value,
    ) -> Result<serde_json::Value, ApiError> {
        let Ok(Reply::ModuleHandle(handle)) = asked(api, "module.attach", serde_json::json!({}))
        else {
            panic!("attach: not a module handle");
        };
        params["handle"] = serde_json::to_value(handle).unwrap();
        let reply = asked(api, &format!("module.{method}"), params)?;
        Ok(serde_json::to_value(reply).unwrap())
    }

    /// Drafts, validates and publishes `definition` for `audience`; `label` is
    /// the operation too. The reply is the draft and its evidence.
    fn publish_module(
        api: &mut Api,
        definition: &serde_json::Value,
        label: &str,
        audience: serde_json::Value,
    ) -> Result<[serde_json::Value; 2], ApiError> {
        use serde_json::json;
        let draft = module(api, "createDraft", json!({ "definition": definition }))?;
        let evidence = module(api, "validateDraft", json!({ "draft": draft }))?;
        let target = json!({"scope": "team", "label": label, "audience": audience});
        let params =
            json!({"draft": draft, "evidence": evidence, "target": target, "operationId": label});
        module(api, "publish", params)?;
        Ok([draft, evidence])
    }

    // spectra-scenario: module-authoring / Own published module is reused
    // spectra-scenario: module-authoring / Wider audience than a dependency allows
    #[test]
    fn a_published_module_is_called_published_and_packaged() {
        use serde_json::{Value, json};
        let scenes: Value =
            serde_json::from_str(include_str!("fixtures/module_calls.json")).unwrap();
        for kind in ["compound.call", "compound.timedCall", "compound.repeat"] {
            let (mut api, _scratch, _events) = api();
            let [child, _] =
                publish_module(&mut api, &scenes[kind]["child"], "child", json!(["owner"]))
                    .unwrap();
            let child = child["digest"].as_str().unwrap();
            let parent = scenes[kind]["parent"].to_string().replace("CHILD", child);
            let parent: Value = serde_json::from_str(&parent).unwrap();
            let wide = json!(["owner", {"delegated": "w1"}]);
            let refused = publish_module(&mut api, &parent, "wide", wide).unwrap_err();
            assert_eq!(refused.code, ErrorCode::Unauthorized, "{kind}: {refused}");
            assert_eq!(
                refused.message,
                format!(
                    "not readable by all of the target audience: {child} (delegated:w1); publish to a narrower audience, or publish a changed copy of each to this audience (publishing the same digest again never widens it)"
                )
            );
            let [draft, _] = publish_module(&mut api, &parent, "parent", json!(["owner"]))
                .unwrap_or_else(|e| panic!("{kind}: {e}"));
            let digest = &draft["digest"];
            let record = module(&mut api, "readPublished", json!({ "digest": digest })).unwrap();
            assert_eq!(record["label"], "parent", "the refused one left no record");
            let held = |of: &Value| {
                of["closure"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_eq!(held(&record), [child]);
            let staged = module(&mut api, "prepareDelivery", json!({ "digest": digest })).unwrap();
            let text = module(&mut api, "deliver", json!({ "deliveryId": staged })).unwrap();
            let opened = module(&mut api, "openPackage", json!({ "text": text })).unwrap();
            assert_eq!(opened["definition"], record["definition"]);
            assert_eq!(opened["closure"], record["closure"]);
        }
    }

    /// Published for others only, a module is to its own publisher as one that
    /// does not exist; and which one is missing is told.
    // spectra-scenario: module-authoring / Wider audience than a dependency allows
    #[test]
    fn a_missing_module_is_named_whether_or_not_it_exists() {
        use serde_json::{Value, json};
        let scenes: Value =
            serde_json::from_str(include_str!("fixtures/module_calls.json")).unwrap();
        let (mut api, _scratch, _events) = api();
        let child = &scenes["compound.call"]["child"];
        let [hidden, _] =
            publish_module(&mut api, child, "child", json!([{"delegated": "w1"}])).unwrap();
        for digest in [hidden["digest"].as_str().unwrap(), &"f".repeat(64)] {
            let parent = scenes["compound.call"]["parent"].to_string();
            let parent: Value = serde_json::from_str(&parent.replace("CHILD", digest)).unwrap();
            let refused = module(&mut api, "createDraft", json!({ "definition": parent }));
            let refused = refused.unwrap_err();
            assert_eq!(refused.code, ErrorCode::Refused);
            assert_eq!(
                refused.message,
                format!(
                    "missingDependency: nothing you can read has the digest {digest}; attach or publish the definition, or ingest the resource (publishing a digest again does not change who can read it)"
                )
            );
        }
    }

    /// Two groups of six modules and five principals without a right, as long
    /// as they come: the message arrives as the kernel made it.
    #[test]
    fn a_refusal_of_many_modules_arrives_whole() {
        use serde_json::{Value, json};
        let scenes: Value =
            serde_json::from_str(include_str!("fixtures/module_calls.json")).unwrap();
        let made: Vec<Value> = (0..12)
            .map(|at| {
                let mut child = scenes["compound.call"]["child"].clone();
                child["surfaces"][0]["width"]["value"] = json!(20 + at);
                child
            })
            .collect();
        // Where the owner published all of them, for the evidence alone.
        let (mut other, _scratch, _events) = api();
        let mut digests = Vec::new();
        for (at, child) in made.iter().enumerate() {
            let [draft, _] =
                publish_module(&mut other, child, &format!("c{at}"), json!(["owner"])).unwrap();
            digests.push(draft["digest"].as_str().unwrap().to_owned());
        }
        let mut parent = scenes["compound.call"]["parent"].clone();
        let nodes = parent["nodes"].as_array_mut().unwrap();
        let call = nodes.remove(1);
        nodes.extend(digests.iter().enumerate().map(|(at, digest)| {
            let mut call = call.clone();
            let id = if at == 0 {
                "inner".to_owned()
            } else {
                format!("inner{at}")
            };
            (call["id"], call["definitionDigest"]) = (json!(id), json!(digest));
            call
        }));
        let [_, evidence] = publish_module(&mut other, &parent, "all", json!(["owner"])).unwrap();

        let (mut api, _scratch, _events) = api();
        for (at, child) in made[6..].iter().enumerate() {
            publish_module(&mut api, child, &format!("c{at}"), json!(["owner"])).unwrap();
        }
        let attached: serde_json::Map<String, Value> =
            digests.iter().cloned().zip(made).take(6).collect();
        let ids: Vec<String> = (0..5)
            .map(|at| format!("{at}{}{at}", "x".repeat(5000)))
            .collect();
        let mut audience: Vec<Value> = ids.iter().map(|id| json!({ "delegated": id })).collect();
        audience.push(json!("owner"));
        let params = json!({"definition": parent, "resolver": attached});
        let draft = module(&mut api, "createDraft", params).unwrap();
        let refused = module(
            &mut api,
            "publish",
            json!({"draft": draft, "evidence": evidence,
            "target": {"scope": "team", "label": "all", "audience": audience},
            "operationId": "all", "resolver": attached}),
        )
        .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Unauthorized);

        let x = "x".repeat(61);
        let lacking = format!("(delegated:0{x}...{x}0, delegated:1{x}...{x}1 and 3 more)");
        let four = |digests: &mut [String], after: &str| {
            digests.sort();
            let named: Vec<String> = digests[..4]
                .iter()
                .map(|digest| format!("{digest}{after}"))
                .collect();
            format!("{} and 2 more", named.join(", "))
        };
        let (unknown, narrow) = digests.split_at_mut(6);
        let (unknown, narrow) = (four(unknown, ""), four(narrow, &format!(" {lacking}")));
        assert_eq!(
            refused.message,
            format!(
                "not first published by you, or not readable by you: {unknown}; publish each, or change it so it gets a new digest and publish that (publishing a digest again changes neither its publisher nor its readers); not readable by all of the target audience: {narrow}; publish to a narrower audience, or publish a changed copy of each to this audience (publishing the same digest again never widens it)"
            )
        );
    }

    // spectra-scenario: composition-evaluation / Structural validity is insufficient
    #[test]
    fn a_module_refusal_says_its_code_the_node_and_the_limit() {
        use serde_json::json;
        let (mut api, _scratch, _events) = api();
        let Ok(Reply::ModuleHandle(handle)) = asked(&mut api, "module.attach", json!({})) else {
            panic!("attach: not a module handle");
        };
        let mut create = |nodes: serde_json::Value| {
            let made = asked(
                &mut api,
                "module.createDraft",
                json!({"handle": handle, "definition": {"schemaVersion": 1,
                "nodes": nodes, "outputs": [{"id": "o", "node": "n", "port": "value", "ty": {"kind": "scalar", "unit": "px"}}]}}),
            );
            made.map(|_| ())
                .map_err(|error| (error.code, error.message))
        };
        let curve = |version: u32, keys: usize| {
            let key = |at: usize| json!({"at": at as f64 / 1000.0, "value": 1, "ease": {"tag": "linear"}});
            json!({"kind": "scalar.curve", "id": "n", "version": version, "unit": "px", "inputs": {},
                "keys": (0..keys).map(key).collect::<Vec<_>>()})
        };
        assert_eq!(create(json!([curve(2, 256)])), Ok(()));
        let literal = |id: usize| json!({"kind": "literal.scalar", "id": format!("n{id}"), "version": 1, "value": 1, "unit": "px"});
        let long = "x".repeat(1_000_000);
        let (invalid, refused) = (ErrorCode::Invalid, ErrorCode::Refused);
        for (nodes, code, led, named) in [
            (
                json!([curve(2, 257)]),
                invalid,
                "resourceLimit",
                &["curvePoints", "256"][..],
            ),
            (
                (0..257).map(literal).collect(),
                invalid,
                "resourceLimit",
                &["nodes", "256"],
            ),
            (
                json!([curve(1, 1)]),
                refused,
                "unsupportedCapability",
                &["node n", "scalar.curve@1"],
            ),
            (
                json!([{"kind": "effect.glow", "id": "n", "version": 1}]),
                invalid,
                "unknownNodeKind",
                &["node n", "effect.glow"],
            ),
            (
                json!([{"kind": long, "id": "n", "version": 1}]),
                invalid,
                "unknownNodeKind",
                &["node n"],
            ),
            (
                json!([{"kind": "literal.scalar", "id": "n", "version": 1, "value": 1, "unit": long}]),
                invalid,
                "invalidDefinition",
                &["node n"],
            ),
            (
                json!([{"kind": "scalar.curve", "id": "n", "version": 2, "unit": "px", "inputs": {}, "keys": []}]),
                invalid,
                "invalidValue",
                &["node n"],
            ),
        ] {
            let (got, message) = create(nodes).unwrap_err();
            assert_eq!(got, code, "{message}");
            assert!(
                message.starts_with(&format!("{led}: ")) && message.len() <= 4096,
                "{message}"
            );
            assert!(named.iter().all(|part| message.contains(part)), "{message}");
        }
        // Only a full workspace is busy: it may have room again later.
        let most = concat_project::modules::Limits::default().max_snapshots;
        for _ in 1..most {
            assert_eq!(create(json!([curve(2, 1)])), Ok(()));
        }
        let (code, message) = create(json!([curve(2, 1)])).unwrap_err();
        assert_eq!(code, ErrorCode::Busy, "{message}");
        assert!(
            message.starts_with("resourceLimit: ") && message.contains("snapshots"),
            "{message}"
        );
        // What another caller holds stays out of every message.
        for (error, text) in [
            (
                ModuleError::ScopeViolation,
                "the caller is not authorized for this module entry",
            ),
            (ModuleError::NotReadable, "not readable"),
            (
                ModuleError::MissingDependency("d".repeat(64)),
                "missingDependency: nothing you can read has the digest \
                 dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd; attach or \
                 publish the definition, or ingest the resource (publishing a digest again does not \
                 change who can read it)",
            ),
            (
                ModuleError::AssetMismatch("secret".into()),
                "a definition or resource does not match the digest or descriptor it is given under",
            ),
        ] {
            assert_eq!(Api::module_refused(error).message, text);
        }
    }

    /// The descriptor of a resource and the lists of a package, in each form
    /// serde would let through.
    #[test]
    fn a_descriptor_and_a_package_have_one_form() {
        use serde_json::json;
        let (mut api, _scratch, _events) = api();
        let Ok(Reply::ModuleHandle(handle)) = asked(&mut api, "module.attach", json!({})) else {
            panic!("attach: not a module handle");
        };
        let clip = json!({"id": "clip", "blobDigest": "67905ad3cc2dd52b1f5f6a6d2814de0396618b29b4238b9af5207aeb69936e6d", "kind": "blob", "packing": "allowed"});
        let mut ingest = |descriptor: &serde_json::Value, bytes: &str| {
            let params = json!({"handle": handle, "descriptor": descriptor, "bytesHex": bytes});
            let made = asked(&mut api, "module.ingestResource", params);
            made.map(|_| ())
                .map_err(|error| (error.code, error.message))
        };
        for bytes in ["636c6970", "636C6970"] {
            assert_eq!(ingest(&clip, bytes), Ok(()));
        }
        for (field, value) in [
            ("kind", json!({"blob": null})),
            ("kind", json!({"blob": {}})),
            ("kind", json!(0)),
            ("packing", json!({"allowed": null})),
            ("packing", json!({"allowed": {}})),
            ("", json!(["clip", clip["blobDigest"], "blob", "allowed"])),
            ("", json!(null)),
        ] {
            let mut descriptor = clip.clone();
            if field.is_empty() {
                descriptor = value.clone();
            } else {
                descriptor[field] = value.clone();
            }
            let (code, message) =
                ingest(&descriptor, "636c6970").expect_err(&descriptor.to_string());
            assert_eq!(code, ErrorCode::Invalid, "{message}");
            assert!(
                message.starts_with("invalidDefinition: descriptor: "),
                "{message}"
            );
            assert!(message.contains(field), "{field}: {message}");
        }
        let empty = json!({"schemaVersion": 1, "requiredFeatures": [], "definition": {"schemaVersion": 1},
            "closure": [], "resources": []});
        let mut open = |package: &serde_json::Value| {
            let params = json!({"handle": handle, "text": package.to_string()});
            let made = asked(&mut api, "module.openPackage", params);
            made.map(|_| ())
                .map_err(|error| (error.code, error.message))
        };
        assert_eq!(open(&empty), Ok(()));
        for list in ["closure", "resources"] {
            for value in [json!(null), json!(true), json!(0), json!(""), json!({})] {
                let mut package = empty.clone();
                package[list] = value;
                let (code, message) = open(&package).expect_err(&package.to_string());
                assert_eq!(code, ErrorCode::Invalid, "{message}");
                assert!(
                    message.starts_with(&format!("invalidDefinition: {list}: ")),
                    "{message}"
                );
            }
        }
    }

    #[test]
    fn node_schema_answers_for_every_kind_without_the_schema_feature() {
        use serde_json::json;
        let (mut api, _scratch, _events) = api();
        let kinds = concat_project::modules::registry_index();
        let names = kinds.iter().map(|entry| entry.kind.as_str());
        for name in names.chain(["definition", "editOps"]) {
            let Ok(Reply::ModuleDiscovery(text)) =
                asked(&mut api, "module.nodeSchema", json!({"kind": name}))
            else {
                panic!("{name}: no schema");
            };
            eprintln!("node_schema {name}: {} bytes", text.len());
            assert!(
                serde_json::from_str::<serde_json::Value>(&text).unwrap()["description"]
                    .is_string(),
                "{name}"
            );
        }
        let Err(refused) = asked(
            &mut api,
            "module.nodeSchema",
            json!({"kind": "effect.glow"}),
        ) else {
            panic!("a schema for no kind");
        };
        assert_eq!(refused.code, ErrorCode::Invalid);
        assert!(
            refused.message.starts_with("unknownNodeKind: ")
                && refused.message.contains("effect.glow"),
            "{refused}"
        );
    }
}
