// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What crosses the API boundary: a [`Request`] in, a [`Response`] out,
//! and [`Event`]s along the way.
//!
//! All three are serde types with a fixed JSON shape, and that shape is the
//! contract: a transport is free to carry it over stdin, a socket or a
//! function call, but never to reinterpret it. Requests are tagged by
//! `method`, events by `event`, and a response is `{"result": ...}` or
//! `{"error": {"code": ..., "message": ...}}`. Fields are camelCase,
//! matching the document and the command layer, so a caller learns one
//! spelling. On a line or a socket the three travel inside the JSON-RPC 2.0
//! envelope [`crate::rpc`] describes, which adds an id to tie a response to
//! its request and nothing else.
//!
//! A method that takes longer than a caller should wait - an export - is a
//! job: the response names it at once, and everything that happens to it
//! comes back as [`Event`]s carrying that name, ending in `export.done` or
//! `export.failed`. A refusal is an [`ApiError`]: a [`ErrorCode`] a program
//! can branch on and the sentence a person would be shown.
//!
//! The edit vocabulary is not redefined here. [`Request::EditApply`] carries
//! a `concat_project` [`Command`] as it is, so every operation the window
//! can perform is one an API caller can perform, with the same clamps and
//! the same refusals, and a new command needs nothing added here.

use concat_host::export::Progress;
use concat_host::media::MediaSummary;
use concat_host::module_workspace::ModuleHandle;
use concat_host::session::EditorView;
use concat_host::templates::TemplateInfo;
use concat_host::{AppDirs, ProjectInfo};
use concat_project::Command;
use concat_project::authority::{
    DocumentHandle, Intent, PreparedView, Principal, Receipt, RevokeOutcome, ScopedView,
};
use concat_project::model::VideoSettings;
use concat_project::modules::{
    Access, Definition, DraftHandle, EditOp, PublishReceipt, PublishTarget, PublishedRecord,
    ResourceDescriptor, ValidationEvidence, read_descriptor,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The version of this contract. Bumped when a method's shape changes in a
/// way a caller written against the previous one would misread; adding a
/// method or an optional field does not bump it.
pub const API_VERSION: &str = "0.2";

/// The most source times one [`Request::TimelineMapSourceTime`] takes:
/// several hours of captions' starts and ends in one call. More is refused
/// as invalid; a caller with more asks in parts.
pub const MAX_SOURCE_TIMES: usize = 10_000;

/// What a caller asks for. One variant per method, named `area.verb`.
///
/// Every method that touches a project names it by its folder, the same
/// path [`Request::ProjectOpen`] took; the API keeps one session per folder
/// and a method on a folder that is not open is an error, not a silent
/// open, so a caller always knows what it is editing.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "method", rename_all_fields = "camelCase")]
pub enum Request {
    /// The API's version, the build behind it, and what that build
    /// serves. The one method to call first: its reply's `capabilities`
    /// names the transports and optional features this server has, so a
    /// caller knows what to ask for before it asks.
    #[serde(rename = "version")]
    Version,

    /// Creates a project folder under `location`, named `name`, and opens
    /// it. Refuses a folder that already holds a project.
    #[serde(rename = "project.create")]
    ProjectCreate {
        /// The directory the project folder is made in.
        location: String,
        /// The project's name; the folder is named after it.
        name: String,
        /// Frame and rate; 1080p at 30 when absent.
        #[serde(default)]
        video: Option<VideoSettings>,
    },
    /// Opens a project folder. Opening one already open returns its state
    /// as it stands, edits and all.
    #[serde(rename = "project.open")]
    ProjectOpen {
        /// Project folder.
        path: String,
    },
    /// Closes an open project, saving first when asked. Unsaved edits are
    /// dropped otherwise.
    #[serde(rename = "project.close")]
    ProjectClose {
        /// Project folder.
        path: String,
        /// Whether to write the document before closing.
        #[serde(default)]
        save: bool,
    },
    /// The projects this machine opened most recently, newest first.
    #[serde(rename = "project.list")]
    ProjectList,
    /// The state of an open project.
    #[serde(rename = "project.get")]
    ProjectGet {
        /// Project folder.
        path: String,
    },
    /// The document exactly as a save would write it.
    #[serde(rename = "project.document")]
    ProjectDocument {
        /// Project folder.
        path: String,
    },
    /// Writes the document to the project folder.
    #[serde(rename = "project.save")]
    ProjectSave {
        /// Project folder.
        path: String,
        /// A new name for the project, when renaming.
        #[serde(default)]
        name: Option<String>,
    },
    /// Sets the active timeline's frame and rate, as an undoable edit.
    #[serde(rename = "project.setVideo")]
    ProjectSetVideo {
        /// Project folder.
        path: String,
        /// The frame and rate.
        video: VideoSettings,
    },

    /// Applies one edit command. The command's own notes say what each
    /// does; a refusal comes back as the sentence the window would show.
    #[serde(rename = "edit.apply")]
    EditApply {
        /// Project folder.
        path: String,
        /// The edit. Boxed because a command is the largest thing a
        /// request carries; the JSON is the command as it is.
        command: Box<Command>,
    },
    /// Steps the history back one edit.
    #[serde(rename = "edit.undo")]
    EditUndo {
        /// Project folder.
        path: String,
    },
    /// Steps the history forward one edit.
    #[serde(rename = "edit.redo")]
    EditRedo {
        /// Project folder.
        path: String,
    },

    /// Reports what is inside a media file without touching any project.
    #[serde(rename = "media.probe")]
    MediaProbe {
        /// The file.
        path: String,
    },
    /// Probes a file and adds it to a project's bin: what dropping a file
    /// on the window does. A path already in the bin is a no-op.
    #[serde(rename = "media.import")]
    MediaImport {
        /// Project folder.
        path: String,
        /// The file to import.
        file: String,
    },

    /// Every effect package the build knows, with its parameters, so a
    /// caller can build a valid chain without reading a manifest.
    #[serde(rename = "catalogue.list")]
    CatalogueList {
        /// Restrict to one kind: "effect", "filter", "audio", "transition"
        /// or "generator".
        #[serde(default)]
        kind: Option<String>,
        /// Search the packages by what they do, in any language: the
        /// substring matches, with Jev's semantic picks first where Jev is
        /// in use. With it the reply is a [`Search`], not the plain list.
        #[serde(default)]
        query: Option<String>,
    },

    /// The template library.
    #[serde(rename = "template.list")]
    TemplateList,
    /// Makes a project from a template with every slot filled, and opens
    /// it. Every slot must be filled; a set that leaves one empty makes
    /// nothing.
    #[serde(rename = "template.instantiate")]
    TemplateInstantiate {
        /// The template bundle folder.
        template: String,
        /// The directory the project folder is made in.
        location: String,
        /// The project's name.
        name: String,
        /// The file for each slot.
        fills: Vec<Fill>,
    },
    /// Packs an open project into a new template bundle.
    #[serde(rename = "template.save")]
    TemplateSave {
        /// Project folder.
        path: String,
        /// The template's name.
        name: String,
    },

    /// Renders one timeline of an open project - `timelineId`'s, else the
    /// active one - to a file, exactly as the window's Export does:
    /// cutouts analysed, stabilized clips' camera shake measured, titles
    /// painted, then the frame loop and the mix. Returns at once with the
    /// job's name; the render runs on its own thread and reports through
    /// [`Event`]s, ending in [`Event::ExportDone`] or
    /// [`Event::ExportFailed`]. One export runs at a time: with `queue`
    /// the job waits its turn behind the others, without it a busy slot -
    /// or anyone waiting for it - is refused as [`ErrorCode::Busy`].
    #[serde(rename = "export.run")]
    ExportRun {
        /// Project folder.
        path: String,
        /// How to render it.
        #[serde(flatten)]
        spec: ExportSpec,
    },
    /// Stops the named export and no other: a queued one at once, without
    /// it ever running, a running one at its next frame. The job then
    /// ends with [`Event::ExportFailed`] carrying [`ErrorCode::Cancelled`].
    #[serde(rename = "export.cancel")]
    ExportCancel {
        /// The job [`Started`] named.
        job: String,
    },
    /// How a job stands: queued, running and how far along, or how it ended. The
    /// same news the events carry, for a caller that was not listening
    /// when it came; the last few finished jobs are remembered.
    #[serde(rename = "export.status")]
    ExportStatus {
        /// The job [`Started`] named.
        job: String,
    },
    /// Every job this API knows of: the queued and running ones in the
    /// order they were sent, then the last few finished, newest first.
    #[serde(rename = "export.list")]
    ExportList,
    /// Several exports of one project at once - a series, a timeline an
    /// episode - checked together, queued in the order given and run one
    /// after another. Any that fails its checks refuses the lot, its
    /// message naming it as `jobs[i]`; nothing is started then. The
    /// project is released once, after all are queued, when `release`
    /// asks and nothing keeps it (see [`ExportSpec::release`]). Each
    /// spec's own `queue` and `release` are not read.
    #[serde(rename = "export.enqueue")]
    ExportEnqueue {
        /// Project folder.
        path: String,
        /// Releases the project once the jobs are queued. False when absent.
        #[serde(default)]
        release: Option<bool>,
        /// The exports, in the order they run.
        jobs: Vec<ExportSpec>,
    },

    /// Composites the true frame at one instant. Written as a PNG to
    /// `output` when there is one, and handed back inline as a
    /// [`Picture`] otherwise, for a caller on the far side of a socket.
    #[serde(rename = "preview.frame")]
    PreviewFrame {
        /// Project folder.
        path: String,
        /// The timeline instant, in seconds.
        time: f64,
        /// The file to write; absent means the picture comes back inline.
        #[serde(default)]
        output: Option<String>,
        /// Frame width; the timeline's when absent.
        #[serde(default)]
        width: Option<u32>,
        /// Frame height; the timeline's when absent.
        #[serde(default)]
        height: Option<u32>,
    },

    /// Where a media item's source times play on one timeline of an open
    /// project, `timelineId`'s or else the active one: every clip that plays
    /// each, through the engine's source-to-timeline map and the export's
    /// speed curve, on the clip's timing to the microsecond. Reads only; the
    /// project, its undo history and its unsaved state are left as they were.
    #[serde(rename = "timeline.mapSourceTime")]
    TimelineMapSourceTime {
        /// Project folder.
        path: String,
        /// The bin item the source times are in.
        media_id: String,
        /// Seconds into the media, none negative, at most 10000 of them.
        /// One past every clip's reach plays nowhere.
        source_times: Vec<f64>,
        /// The timeline to look on; the active one when absent.
        #[serde(default)]
        timeline_id: Option<String>,
    },

    /// The speech-to-text models, in table order, each with whether it is
    /// installed, and the one a start uses when it names none. Served when
    /// `version` lists `transcription`.
    #[serde(rename = "transcription.models")]
    TranscriptionModels,
    /// Starts transcribing the speech of a media item of an open project in
    /// the background and answers at once with the job's name ("t1", ...);
    /// a model not installed is downloaded first. One runs at a time.
    /// Served when `version` lists `transcription`.
    #[serde(rename = "transcription.start")]
    TranscriptionStart {
        /// Project folder.
        path: String,
        /// The bin item whose speech is transcribed.
        media_id: String,
        /// Which audio stream of the file, by its index, as a clip's
        /// `audioStream` holds it; the first when absent.
        #[serde(default)]
        audio_stream: Option<u32>,
        /// Where to begin, in seconds into the media; 0 when absent.
        #[serde(default)]
        source_start: Option<f64>,
        /// How many seconds from `sourceStart`, cut at the media's end; to
        /// the end when absent.
        #[serde(default)]
        duration: Option<f64>,
        /// The model's id; "large-v3-turbo-q8_0" when absent.
        #[serde(default)]
        model: Option<String>,
        /// Whisper's code for the language spoken ("en", "zh", ...);
        /// "auto", or absent, detects it once. A ".en" model hears English
        /// only.
        #[serde(default)]
        language: Option<String>,
    },
    /// How a transcription stands. Once finished: one page of its segments,
    /// each `sourceStart` and `sourceEnd` in seconds of the media with its
    /// `text`, plus `count` (all segments) and `next` (where the next page
    /// begins; absent on the last). The last four jobs to end are kept.
    #[serde(rename = "transcription.status")]
    TranscriptionStatus {
        /// The job; the one started last when absent.
        #[serde(default)]
        job: Option<String>,
        /// The index of the page's first segment; 0 when absent.
        #[serde(default)]
        from: Option<u32>,
    },
    /// Stops a transcription: a download as it stops, a run at whisper's
    /// next check. It reports `cancelled` once stopped, and is busy until
    /// then; an ended job is left as it was. Replies with its status.
    #[serde(rename = "transcription.cancel")]
    TranscriptionCancel {
        /// The job; the one started last when absent.
        #[serde(default)]
        job: Option<String>,
    },

    /// Whether Jev, the classification model features may embed, is in
    /// use: `state` "enabled" or "disabled" with its `reason`, where the
    /// key is looked for (`keySource`), the `model` asked, and this
    /// month's `usage`. Never the key, and nothing is sent to TypeSafe.
    /// Served when `version` lists `jev`.
    #[serde(rename = "jev.status")]
    JevStatus,

    /// The YouTube chapter text of a timeline's chapter markers. Reads
    /// only.
    #[serde(rename = "timeline.chapters")]
    TimelineChapters {
        /// Project folder.
        path: String,
        /// The timeline; the active one when absent.
        #[serde(default)]
        timeline_id: Option<String>,
    },

    /// Pictures of a bin video at source times, written into the
    /// project's cache, one page at a time.
    #[serde(rename = "media.frames")]
    MediaFrames {
        /// Project folder.
        path: String,
        /// The bin item, a video.
        media_id: String,
        /// Seconds between frames, from `start` to before `end`; or give `times`.
        #[serde(default)]
        every: Option<f64>,
        /// Where `every` begins, in source seconds. 0 when absent.
        #[serde(default)]
        start: Option<f64>,
        /// Where `every` stops, not included. The media's end when absent.
        #[serde(default)]
        end: Option<f64>,
        /// Source seconds, at most 10000; or give `every`.
        #[serde(default)]
        times: Option<Vec<f64>>,
        /// The frames' longer side in px, at most the media's. Its own pixels when absent.
        #[serde(default)]
        size: Option<u32>,
        /// "jpeg" when absent, or "png" for the decoded pixels exactly.
        #[serde(default)]
        format: Option<concat_host::frames::Format>,
        /// This page's first frame: the last reply's `next`. 0 when absent.
        #[serde(default)]
        from: Option<usize>,
        /// Frames in this page, 1 to 100. 100 when absent.
        #[serde(default)]
        limit: Option<usize>,
    },
    /// Keyword spans to redact, found by on-device OCR over a bin video's
    /// pictures: a background job, asked after with `ocr.status`.
    #[serde(rename = "ocr.start")]
    OcrStart {
        /// Project folder.
        path: String,
        /// The bin item, a video.
        media_id: String,
        /// The keywords and what each covers: `id`, `keywords` (spellings of one keyword, list the simplified one too: the recognizer often reads Traditional text as Simplified), `minScore` (0.05), `region` (`left`, `top`, `right`, `bottom`: media-source px added to the text box's edge, or "frame"; the text box when absent), `hold` (seconds a span is kept while text stays inside its region, after the keyword has gone and back before it appeared; 0 to 600, 0 when absent).
        rules: Vec<concat_vision::redact::Rule>,
        /// The first sample, source seconds. 0 when absent.
        #[serde(default)]
        start: Option<f64>,
        /// Where the samples stop, not included. The media's end when absent.
        #[serde(default)]
        end: Option<f64>,
        /// Seconds between samples, 0.04 or more. 0.5 when absent.
        #[serde(default)]
        every: Option<f64>,
        /// The overlap with a span's last region a match needs to join it. 0.3 when absent.
        #[serde(default)]
        iou: Option<f64>,
        /// The most seconds between two matches of one span. 2 when absent.
        #[serde(default)]
        bridge: Option<f64>,
    },

    /// An OCR job's state; when finished, one page of spans and the report.
    #[serde(rename = "ocr.status")]
    OcrStatus {
        /// The job; the last one started when absent.
        #[serde(default)]
        job: Option<String>,
        /// The page's first span: the last reply's `next`. 0 when absent.
        #[serde(default)]
        from: Option<usize>,
    },

    /// Stops an OCR job.
    #[serde(rename = "ocr.cancel")]
    OcrCancel {
        /// The job; the last one started when absent.
        #[serde(default)]
        job: Option<String>,
    },

    /// Starts a background ROI mask-tracking job over a bin video's pictures.
    #[serde(rename = "maskTrack.start")]
    MaskTrackStart {
        /// The open project folder.
        path: String,
        /// The bin item, a video.
        media_id: String,
        /// Initial rectangle around the target to track.
        seed_rect: concat_project::mask_rect::MaskRect,
        /// Coordinate space of `seedRect`: `media-source` or `output-frame`.
        #[serde(default = "default_media_source_space")]
        space: concat_project::mask_rect::MaskSpace,
        /// Coordinate unit of `seedRect`: `px` or `fraction`.
        #[serde(default = "default_px_unit")]
        unit: concat_project::mask_rect::MaskUnit,
        /// First sample time in `sourceTime` seconds (0 when absent).
        #[serde(default)]
        start: Option<f64>,
        /// Exclusive end time in `sourceTime` seconds (media length when absent).
        #[serde(default)]
        end: Option<f64>,
        /// Seconds between samples (defaults to one frame at the media's FPS).
        #[serde(default)]
        every: Option<f64>,
        /// Simplification deviation tolerance in `media-source` pixels.
        #[serde(default)]
        tolerance_px: Option<f64>,
    },

    /// Reports the status and simplified trajectory of a mask-tracking job.
    #[serde(rename = "maskTrack.status")]
    MaskTrackStatus {
        /// The job; the last one started when absent.
        #[serde(default)]
        job: Option<String>,
    },

    /// Cancels a running mask-tracking job.
    #[serde(rename = "maskTrack.cancel")]
    MaskTrackCancel {
        /// The job; the last one started when absent.
        #[serde(default)]
        job: Option<String>,
    },

    /// Binds a handle to the live document of an open project. The
    /// principal is the transport's, never a field here: this build has one
    /// shared token and therefore attaches the owner.
    #[serde(rename = "document.attach")]
    DocumentAttach {
        /// The open project folder.
        path: String,
    },

    /// Reads only the clips the handle may reach, never a whole editor view
    /// or a media path.
    #[serde(rename = "document.read")]
    DocumentRead {
        /// The open project folder.
        path: String,
        /// The caller's handle from `document.attach`.
        handle: DocumentHandle,
    },

    /// Stages the strict M0 command subset against an immutable snapshot and
    /// mints a handle bound to caller, epoch, base, intent and dependencies.
    #[serde(rename = "document.prepare")]
    DocumentPrepare {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The epoch the handle names.
        session_epoch: u64,
        /// The public revision this intent is based on.
        base_revision: u64,
        /// The caller's operation id, unique per principal and epoch.
        operation_id: String,
        /// What the operation means.
        intent: Intent,
        /// The caller's digest, if it computed one; the server recomputes.
        #[serde(default)]
        payload_digest: Option<String>,
    },

    /// Revalidates every precondition and installs the complete prepared
    /// diff atomically, or returns the original receipt for a retry.
    #[serde(rename = "document.submit")]
    DocumentSubmit {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The epoch the handle names.
        session_epoch: u64,
        /// The public revision this intent is based on.
        base_revision: u64,
        /// The caller's operation id.
        operation_id: String,
        /// What the operation means.
        intent: Intent,
        /// The caller's digest, if it computed one.
        #[serde(default)]
        payload_digest: Option<String>,
        /// A handle from `document.prepare`, when one was prepared.
        #[serde(default)]
        prepared: Option<String>,
    },

    /// Reads one own-operation's minimal outcome.
    #[serde(rename = "document.operation")]
    DocumentOperation {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The operation id to look up.
        operation_id: String,
    },

    /// Cancels one operation, or reserves a tombstone before admission.
    #[serde(rename = "document.cancel")]
    DocumentCancel {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The operation id to cancel.
        operation_id: String,
    },

    /// Revokes a task authorization. Committed operations stay committed.
    #[serde(rename = "document.revoke")]
    DocumentRevoke {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The task grant to revoke.
        task_id: String,
    },

    /// Undoes one top receipt as its own operation identity.
    #[serde(rename = "document.undo")]
    DocumentUndo {
        /// The open project folder.
        path: String,
        /// The caller's handle.
        handle: DocumentHandle,
        /// The receipt to undo; it must be the top of history.
        target: Receipt,
        /// The undo's own operation id.
        operation_id: String,
    },
    /// Binds the transport-authenticated principal to the module
    /// workspace. Identity comes from the transport, never a field. The
    /// whole reply is the `handle` of every operation that takes one. From
    /// there a module is published by `createDraft`, `validateDraft` and
    /// `publish`.
    #[serde(rename = "module.attach")]
    ModuleAttach,

    /// The module registry index, capability boundaries and limits.
    #[serde(rename = "module.discover")]
    ModuleDiscover,

    /// Creates one immutable module draft. Needs the `submit` entry.
    #[serde(rename = "module.createDraft")]
    ModuleCreateDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The definition to snapshot.
        definition: Definition,
        /// Every definition called, directly or further down, by its digest.
        /// What the caller can read as published may be left out.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Applies one atomic generic edit batch to a draft. Needs `submit`.
    #[serde(rename = "module.transformDraft")]
    ModuleTransformDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to transform: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// The batch; only a fully valid final graph is exposed.
        ops: Vec<EditOp>,
        /// Every definition called, directly or further down, by its digest.
        /// What the caller can read as published may be left out.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Reads a draft the caller may reach. Needs `read`.
    #[serde(rename = "module.readDraft")]
    ModuleReadDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to read: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
    },

    /// Validates a draft exactly and returns its evidence. Needs `prepare`.
    #[serde(rename = "module.validateDraft")]
    ModuleValidateDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to validate: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// Every definition called, directly or further down, by its digest.
        /// What the caller can read as published may be left out.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Shares a draft with another principal. Needs `grant`.
    #[serde(rename = "module.shareDraft")]
    ModuleShareDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to share: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// The recipient principal.
        to: Principal,
        /// Read or copy access.
        access: Access,
    },

    /// Copies a draft into the caller's own snapshot. Needs `read`.
    #[serde(rename = "module.copyDraft")]
    ModuleCopyDraft {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to copy: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// The recipient principal (the caller, in this build).
        to: Principal,
    },

    /// Stages a publication, for `commitPublish` to make later or never;
    /// `publish` does both at once. Needs `prepare`.
    #[serde(rename = "module.preparePublish")]
    ModulePreparePublish {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to publish: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// The whole reply of `validateDraft` for that draft.
        evidence: ValidationEvidence,
        /// `scope`, `label` and `audience` of the publication.
        target: PublishTarget,
        /// A name the caller chooses, for one intent only: one that was
        /// published under is refused.
        operation_id: String,
        /// The task grant it runs under, if any.
        #[serde(default)]
        task_id: Option<String>,
        /// Every definition called, directly or further down, by its digest.
        /// What the caller can read as published may be left out.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Commits one staged publication. Needs `submit`.
    #[serde(rename = "module.commitPublish")]
    ModuleCommitPublish {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The staging id from `module.preparePublish`.
        staging_id: String,
    },

    /// Publishes one draft in one call. Needs `submit`.
    #[serde(rename = "module.publish")]
    ModulePublish {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The draft to publish: the whole reply of `createDraft`,
        /// `transformDraft` or `copyDraft`.
        draft: DraftHandle,
        /// The whole reply of `validateDraft` for that draft.
        evidence: ValidationEvidence,
        /// `scope`, `label` and `audience` of the publication.
        target: PublishTarget,
        /// A name the caller chooses, for one intent only: the same call
        /// again gives the same receipt, any other is refused.
        operation_id: String,
        /// The task grant it runs under, if any.
        #[serde(default)]
        task_id: Option<String>,
        /// Every definition called, directly or further down, by its digest.
        /// What the caller can read as published may be left out.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Reads one own-operation outcome. Needs `operation`.
    #[serde(rename = "module.operation")]
    ModuleOperation {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The operation id to look up.
        operation_id: String,
    },

    /// Cancels one operation. Needs `cancel`.
    #[serde(rename = "module.cancel")]
    ModuleCancel {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The operation id to cancel.
        operation_id: String,
    },

    /// Revokes a task authorization. Needs `revokeTask`.
    #[serde(rename = "module.revokeTask")]
    ModuleRevokeTask {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The task grant to revoke.
        task_id: String,
    },

    /// Reads one published record. Needs `read`; unreadable and unknown
    /// digests answer alike.
    #[serde(rename = "module.readPublished")]
    ModuleReadPublished {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The definition digest to read.
        digest: String,
    },

    /// Freezes resource bytes into the module store. Needs `submit`.
    #[serde(rename = "module.ingestResource")]
    ModuleIngestResource {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The resource descriptor to freeze under.
        #[serde(deserialize_with = "read_descriptor")]
        descriptor: ResourceDescriptor,
        /// The bytes in hex, two digits each, in either case.
        bytes_hex: String,
    },

    /// Builds a standalone package for a definition. Needs `artifact`.
    #[serde(rename = "module.buildPackage")]
    ModuleBuildPackage {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The definition to package.
        definition: Definition,
        /// Every definition called, directly or further down, by its digest:
        /// here the published ones as well.
        #[serde(default)]
        resolver: BTreeMap<String, Definition>,
    },

    /// Parses a standalone package strictly. Needs `read`.
    #[serde(rename = "module.openPackage")]
    ModuleOpenPackage {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The package text.
        text: String,
    },

    /// Stages a package delivery for a published record. Needs `read`.
    #[serde(rename = "module.prepareDelivery")]
    ModulePrepareDelivery {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The published definition digest.
        digest: String,
    },

    /// Delivers one staged package, rechecking authorization now.
    /// Needs `artifact`; a refused delivery discards the content.
    #[serde(rename = "module.deliver")]
    ModuleDeliver {
        /// The whole reply of `attach`.
        handle: ModuleHandle,
        /// The delivery id from `module.prepareDelivery`.
        delivery_id: String,
    },

    /// The JSON schema of one registry kind, or of what holds the nodes.
    #[serde(rename = "module.nodeSchema")]
    ModuleNodeSchema {
        /// The registry kind name, `definition` or `editOps`; over MCP also
        /// `operations`.
        kind: String,
    },
}

fn default_media_source_space() -> concat_project::mask_rect::MaskSpace {
    concat_project::mask_rect::MaskSpace::MediaSource
}

fn default_px_unit() -> concat_project::mask_rect::MaskUnit {
    concat_project::mask_rect::MaskUnit::Px
}

/// One template slot and the file that takes it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    /// The placeholder's media id in the template.
    pub media_id: String,
    /// The file to put there; probed on the way in.
    pub file: String,
}

/// How an export is rendered. Everything but the output is optional and
/// defaults to what the window's sheet defaults to.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSpec {
    /// The file to write.
    pub output: String,
    /// Constant rate factor; lower is better and bigger. 20 when absent.
    #[serde(default)]
    pub crf: Option<u8>,
    /// The x264 preset name. "medium" when absent.
    #[serde(default)]
    pub preset: Option<String>,
    /// Output width; the timeline's when absent.
    #[serde(default)]
    pub width: Option<u32>,
    /// Output height; the timeline's when absent.
    #[serde(default)]
    pub height: Option<u32>,
    /// Frame rate numerator; the timeline's when absent.
    #[serde(default)]
    pub rate_num: Option<i64>,
    /// Frame rate denominator; the timeline's when absent.
    #[serde(default)]
    pub rate_den: Option<i64>,
    /// "h264", "hevc" or "av1", which write an MP4; or "prores-4444" to a
    /// .mov or "vp9-alpha" to a .webm, which keep the picture's
    /// transparency (an output with another extension fails the job).
    /// H.264 when absent - HEVC for an HDR file, which H.264 does not carry.
    #[serde(default)]
    pub codec: Option<String>,
    /// Ten bits a channel. Eight when absent.
    #[serde(default)]
    pub ten_bit: Option<bool>,
    /// "limited" (16-235, what every player and YouTube expect) or "full"
    /// (0-255, for screen content bound for a PC player that reads the
    /// tag). Limited when absent.
    /// https://github.com/jub0t/Concat/issues/103
    #[serde(default)]
    pub color_range: Option<String>,
    /// For an HDR timeline: written as HDR, its own HLG or PQ in ten bits
    /// (true, the default), or tone-mapped to SDR (false). Nothing for an
    /// SDR timeline.
    #[serde(default)]
    pub hdr: Option<bool>,
    /// The id of the timeline to render; the active one when absent. The
    /// project's active timeline is left as it is. An id naming no
    /// timeline of the project is refused as not found.
    #[serde(default)]
    pub timeline_id: Option<String>,
    /// Waits for a busy export slot instead of failing as busy: the job is
    /// queued and runs when every job accepted before it has run. False
    /// when absent.
    #[serde(default)]
    pub queue: Option<bool>,
    /// Releases the project once the job is accepted, as `project.close`
    /// without saving does, unless a job on it needs cutout or stabilize
    /// analysis or the session has unsaved edits; the reply says which.
    /// The job renders from its own copy either way. False when absent.
    #[serde(default)]
    pub release: Option<bool>,
}

/// What a request hands back. Serialised as the payload alone: the variant
/// is implied by the method, so a caller that sent `project.get` reads an
/// editor view and nothing wraps it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Reply {
    /// [`Request::Version`].
    Version(VersionInfo),
    /// The project after a change, or as it stands.
    View(Box<EditorView>),
    /// [`Request::ProjectList`].
    Projects(Vec<ProjectInfo>),
    /// [`Request::ProjectDocument`].
    Document(Value),
    /// [`Request::MediaProbe`].
    Media(MediaSummary),
    /// [`Request::CatalogueList`].
    Packages(Vec<PackageInfo>),
    /// [`Request::TemplateList`].
    Templates(Vec<TemplateInfo>),
    /// [`Request::TemplateSave`].
    Template(TemplateInfo),
    /// [`Request::ExportRun`]: the job that is now running.
    Started(Started),
    /// [`Request::ExportStatus`].
    Job(JobStatus),
    /// [`Request::ExportList`].
    Jobs(Vec<JobStatus>),
    /// [`Request::ExportEnqueue`].
    Enqueued(Enqueued),
    /// [`Request::PreviewFrame`] with an output: the file written.
    Written(Written),
    /// [`Request::PreviewFrame`] without one: the picture itself.
    Picture(Picture),
    /// Methods with nothing to say beyond having worked.
    Done(Done),
    /// [`Request::TimelineMapSourceTime`].
    SourceTimes(SourceTimes),
    /// [`Request::TranscriptionModels`].
    TranscriptionModels(TranscriptionModels),
    /// [`Request::TranscriptionStart`]: the job that is now running.
    TranscriptionStarted(TranscriptionStarted),
    /// [`Request::TranscriptionStatus`] and [`Request::TranscriptionCancel`].
    Transcription(TranscriptionStatus),
    /// [`Request::JevStatus`].
    JevStatus(concat_host::jev::JevStatus),
    /// [`Request::CatalogueList`] with a `query`.
    Search(Search),
    /// [`Request::TimelineChapters`].
    Chapters(concat_project::commands::Chapters),
    /// [`Request::MediaFrames`].
    MediaFrames(crate::frames::MediaFrames),
    /// [`Request::OcrStart`].
    OcrStarted(crate::ocr::OcrStarted),
    /// [`Request::OcrStatus`] and [`Request::OcrCancel`].
    Ocr(crate::ocr::OcrStatus),
    /// [`Request::MaskTrackStart`].
    MaskTrackStarted(crate::mask_track::MaskTrackStarted),
    /// [`Request::MaskTrackStatus`] and [`Request::MaskTrackCancel`].
    MaskTrack(crate::mask_track::MaskTrackStatus),
    /// [`Request::DocumentAttach`].
    AuthorityHandle(DocumentHandle),
    /// [`Request::DocumentRead`].
    AuthorityRead(ScopedView),
    /// [`Request::DocumentPrepare`].
    AuthorityPrepared(PreparedView),
    /// [`Request::DocumentSubmit`] and [`Request::DocumentUndo`].
    AuthorityReceipt(Receipt),
    /// [`Request::DocumentOperation`].
    AuthorityOperation(Option<Receipt>),
    /// [`Request::DocumentRevoke`].
    AuthorityRevoked(RevokeOutcome),
    /// [`Request::ModuleAttach`].
    ModuleHandle(ModuleHandle),
    /// [`Request::ModuleDiscover`] and [`Request::ModuleNodeSchema`].
    ModuleDiscovery(String),
    /// [`Request::ModuleCreateDraft`], [`Request::ModuleTransformDraft`]
    /// and [`Request::ModuleCopyDraft`].
    ModuleDraft(DraftHandle),
    /// [`Request::ModuleReadDraft`].
    ModuleDefinition(Definition),
    /// [`Request::ModuleValidateDraft`].
    ModuleEvidence(ValidationEvidence),
    /// [`Request::ModulePreparePublish`] and
    /// [`Request::ModulePrepareDelivery`]: the staging/delivery id.
    ModuleStaged(String),
    /// [`Request::ModulePublish`], [`Request::ModuleCommitPublish`] and
    /// [`Request::ModuleOperation`].
    ModuleReceipt(PublishReceipt),
    /// [`Request::ModuleReadPublished`].
    ModulePublished(PublishedRecord),
    /// [`Request::ModuleIngestResource`]: the frozen blob digest.
    ModuleDigest(String),
    /// [`Request::ModuleBuildPackage`] and [`Request::ModuleDeliver`]:
    /// the standalone package text.
    ModulePackage(String),
    /// [`Request::ModuleOpenPackage`].
    ModuleParsedPackage(concat_project::modules::ParsedPackage),
}

/// The build and the contract it speaks.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    /// [`API_VERSION`].
    pub api_version: String,
    /// The Concat build.
    pub concat: String,
    /// Where this machine keeps recents, templates and models.
    pub dirs: Dirs,
    /// What this build serves, as names a caller tests for membership:
    /// what the API itself provides in every build, `events`,
    /// `export-queue` (`export.run`'s `timelineId`, `queue` and `release`,
    /// `export.enqueue` and `export.list`; a build without it reads past
    /// those fields and renders the active timeline) and `source-time`
    /// (`timeline.mapSourceTime`, which a build without it refuses as an
    /// unknown method), and what
    /// only some builds do, `gpu` when frames composite on one and
    /// `hardware-decode` when readers decode on the platform's device where
    /// it is faster (none is chosen by default on Linux); then what
    /// the transport around it adds, `json-rpc`, `unix-socket` and `grpc`
    /// for each of the socket transports listening. A name absent from
    /// the list is not served, whatever the build; a name added later is
    /// not a version bump, so a caller ignores names it does not know.
    ///
    /// The program embedding the API adds `transcription` when it provides
    /// whisper (`Api::provide_transcription`): the Concat app does, in its
    /// window and as `concat --mcp headless`.
    pub capabilities: Vec<String>,
}

/// The app's directories, as paths.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dirs {
    /// Small state: recents, settings, the template library.
    pub config: String,
    /// Large state: downloaded models, painted titles.
    pub data: String,
}

impl From<&AppDirs> for Dirs {
    fn from(dirs: &AppDirs) -> Self {
        Dirs {
            config: dirs.config.to_string_lossy().into_owned(),
            data: dirs.data.to_string_lossy().into_owned(),
        }
    }
}

/// A file the API wrote.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    /// The file's path.
    pub path: String,
    /// Its picture size.
    pub width: u32,
    /// Its picture size.
    pub height: u32,
}

/// A job the API has begun. Every event about it carries `job`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    /// The job's name, unique for the life of the API: "j1", "j2", ...
    pub job: String,
    /// The project it works on.
    pub path: String,
    /// The file it will write.
    pub output: String,
    /// Whether the project was released when the job was accepted, so
    /// another holder - the window - can open it while the job renders.
    /// False when `release` was not asked, and when it was refused.
    #[serde(default)]
    pub released: bool,
    /// Why a release that was asked for was refused: "analysis-cache"
    /// while a job on the project needs cutout or stabilize analysis,
    /// "unsaved" while the session has edits not saved. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The jobs [`Request::ExportEnqueue`] queued, and whether it let go of
/// the project.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enqueued {
    /// One per export asked for, in the order they run.
    pub jobs: Vec<EnqueuedJob>,
    /// As [`Started::released`], for the batch as a whole.
    #[serde(default)]
    pub released: bool,
    /// As [`Started::reason`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// One job [`Request::ExportEnqueue`] queued.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueuedJob {
    /// Its name; every event about it carries it.
    pub job: String,
    /// The file it will write.
    pub output: String,
}

/// Where a job is in its life.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    /// Still working.
    Running,
    /// Wrote its file.
    Done,
    /// Stopped by [`Request::ExportCancel`].
    Cancelled,
    /// Ended without its file; `error` says why.
    Failed,
    /// Waiting for the export slot behind another job; it has not begun.
    Queued,
}

impl JobState {
    /// Done, failed or cancelled: the job will not change again.
    pub fn ended(self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Cancelled | JobState::Failed
        )
    }
}

/// How one job stands: [`Request::ExportStatus`]'s reply.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStatus {
    /// The job's name.
    pub job: String,
    /// The project it works on.
    pub path: String,
    /// The file it writes.
    pub output: String,
    /// Queued, running, or how it ended.
    pub state: JobState,
    /// What it is doing: "queued" while it waits for the slot, "cutout"
    /// while masks are found, "stabilize" while
    /// shake is measured, then "rendering", "mixing audio" and "muxing";
    /// "rendering in software" when the hardware encoder stopped part way
    /// and the video is rendered again from its first frame on the CPU.
    /// Absent until it has said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Frames rendered, in the video stage.
    pub frame: i64,
    /// Frames in all, in the video stage; 0 until known.
    pub total: i64,
    /// How far along the current stage is, `0..=1`; 1 once done.
    pub fraction: f64,
    /// The written file's picture size, once done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The written file's picture size, once done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Why it failed, or that it was cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
    /// The written file's size in bytes, once done; absent when it could
    /// not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

impl JobStatus {
    /// A job that has just begun.
    pub fn running(job: &str, path: &str, output: &str) -> JobStatus {
        JobStatus {
            job: job.to_owned(),
            path: path.to_owned(),
            output: output.to_owned(),
            state: JobState::Running,
            stage: None,
            frame: 0,
            total: 0,
            fraction: 0.0,
            width: None,
            height: None,
            error: None,
            bytes: None,
        }
    }

    /// A job waiting for the export slot.
    pub fn queued(job: &str, path: &str, output: &str) -> JobStatus {
        JobStatus {
            state: JobState::Queued,
            stage: Some("queued".to_owned()),
            ..JobStatus::running(job, path, output)
        }
    }
}

/// A frame handed back without touching the disk.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    /// Its picture size.
    pub width: u32,
    /// Its picture size.
    pub height: u32,
    /// The PNG, base64 in the standard alphabet with padding.
    pub png: String,
}

/// The empty reply, an object so every reply is one.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Done {}

/// One effect package, as a caller building a chain needs it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageInfo {
    /// The id a clip's chain stores, `author.name`.
    pub id: String,
    /// What the catalogue card says.
    pub name: String,
    /// "effect", "filter", "audio", "transition" or "generator".
    pub kind: String,
    /// The shelf the card sits on.
    pub category: String,
    /// A sentence about it.
    pub description: String,
    /// The parameter the simple view shows as the one slider, if any.
    pub intensity: Option<String>,
    /// The knobs, in the order the inspector shows them.
    pub params: Vec<ParamInfo>,
}

/// One parameter of a package.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamInfo {
    /// The key a chain entry's `params` stores it under.
    pub key: String,
    /// What the control is labelled.
    pub label: String,
    /// "float", "int", "bool", "enum", "color" or "point".
    #[serde(rename = "type")]
    pub kind: String,
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
    /// The value an untouched control means.
    pub default: f64,
    /// Slider increment; 0 means continuous.
    pub step: f64,
    /// Displayed after the number.
    pub unit: String,
    /// Whether the control can carry keyframes.
    pub animate: bool,
    /// For "enum": the values the document may hold.
    pub values: Vec<f64>,
    /// For "enum": what each value is called, in `values` order.
    pub labels: Vec<String>,
}

/// Where source times play: [`Request::TimelineMapSourceTime`]'s reply.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTimes {
    /// One per source time asked, in the order asked.
    pub times: Vec<SourceTime>,
}

/// One source time asked, and every place it plays.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTime {
    /// The value as asked.
    pub source_time: f64,
    /// The clips that play it, by timeline time and then from the top lane
    /// down. Empty when none does: it was cut out, or the media is not on
    /// the timeline.
    pub hits: Vec<SourceHit>,
}

/// One clip that plays a source time.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceHit {
    /// The clip.
    pub clip_id: String,
    /// Its lane.
    pub track_id: String,
    /// The timeline second at which the clip shows the source time.
    pub timeline_time: f64,
    /// The clip's start on the timeline, in seconds, as the map placed it:
    /// `timelineTime` lies in `clipStart..clipEnd`.
    pub clip_start: f64,
    /// The clip's end on the timeline, in seconds.
    pub clip_end: f64,
    /// The clip's lane is hidden: its picture is left out of the frame,
    /// though its sound still plays.
    pub hidden: bool,
    /// The run the clip is part of, named by its first clip's id: clips
    /// that carry on from one another without a visible cut - on one lane,
    /// each starting where the one before ends and playing the item on from
    /// where it stops, as a clip split and left in place does. Left out
    /// when the clip is in no run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Where the run's last clip ends, in timeline seconds. Left out when
    /// the clip is in no run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_end: Option<f64>,
}

/// Why a request has no reply, as a program reads it. The JSON-RPC number
/// each maps to is [`ErrorCode::number`].
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The line was not JSON.
    Parse,
    /// The JSON was not a request: an unknown method, a missing or
    /// ill-typed field, a value out of range.
    Invalid,
    /// The project named is not open; open it first.
    NotOpen,
    /// A job, template or package named does not exist.
    NotFound,
    /// The edit layer said no. The message is the sentence the window
    /// would show, and the state is as it was.
    Refused,
    /// A one-at-a-time job is already running.
    Busy,
    /// The job was stopped by [`Request::ExportCancel`].
    Cancelled,
    /// The transport wanted a token and did not get the right one. Never
    /// raised by the API itself.
    Unauthorized,
    /// Everything else: a file that could not be read or written, a decode
    /// that failed, a model that did not download.
    Failed,
}

impl ErrorCode {
    /// The code's JSON-RPC 2.0 number: the standard ones for the standard
    /// meanings, and server-defined ones (-32000 downwards) for the rest.
    pub fn number(self) -> i64 {
        match self {
            ErrorCode::Parse => -32700,
            ErrorCode::Invalid => -32600,
            ErrorCode::Failed => -32000,
            ErrorCode::NotOpen => -32001,
            ErrorCode::NotFound => -32002,
            ErrorCode::Refused => -32003,
            ErrorCode::Busy => -32004,
            ErrorCode::Cancelled => -32005,
            ErrorCode::Unauthorized => -32006,
        }
    }
}

/// A refusal: what kind, and the sentence a person would be shown.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    /// What kind of refusal.
    pub code: ErrorCode,
    /// The sentence.
    pub message: String,
}

impl ApiError {
    /// An error of `code` saying `message`.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> ApiError {
        ApiError {
            code,
            message: message.into(),
        }
    }

    /// [`ErrorCode::Invalid`].
    pub fn invalid(message: impl Into<String>) -> ApiError {
        ApiError::new(ErrorCode::Invalid, message)
    }

    /// [`ErrorCode::Failed`].
    pub fn failed(message: impl Into<String>) -> ApiError {
        ApiError::new(ErrorCode::Failed, message)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

/// A request's outcome. `{"result": ...}` when it worked, `{"error":
/// {"code": ..., "message": ...}}` when it did not.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum Response {
    /// The reply.
    Result(Reply),
    /// Why there is none.
    Error(ApiError),
}

impl Reply {
    /// Whether this reply carries an artifact: a file path (written
    /// frame, export job) or picture content (an inline frame, media
    /// frames). Delivery of an artifact reply needs the caller's
    /// Artifact entry for its project; everything else - views,
    /// summaries, spans, boxes, diagnostics, errors - is content the
    /// ordinary entries already govern. Owner-confirmed classification
    /// (M0 4.1): `Written` and `Picture` both count (a PNG either way),
    /// `Started`/`Job`/`Jobs`/`Enqueued` count because they carry the
    /// project path and the output file, `MediaFrames` counts as
    /// picture content.
    pub fn is_artifact(&self) -> bool {
        matches!(
            self,
            Reply::Started(_)
                | Reply::Job(_)
                | Reply::Jobs(_)
                | Reply::Enqueued(_)
                | Reply::Written(_)
                | Reply::Picture(_)
                | Reply::MediaFrames(_)
        )
    }
}

impl From<Result<Reply, ApiError>> for Response {
    fn from(result: Result<Reply, ApiError>) -> Self {
        match result {
            Ok(reply) => Response::Result(reply),
            Err(error) => Response::Error(error),
        }
    }
}

/// Something that happened to a job. A transport forwards these to every
/// caller as they come; each names its job and its project, so a caller
/// keeps the ones it asked for and ignores the rest.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all_fields = "camelCase")]
pub enum Event {
    /// A cutout's masks are being found ahead of an export.
    #[serde(rename = "cutout.progress")]
    CutoutProgress {
        /// The job.
        job: String,
        /// Project folder.
        path: String,
        /// The media being analysed.
        media_id: String,
        /// True while a model downloads, false while it runs.
        fetching: bool,
        /// How far along, `0..=1`.
        fraction: f32,
    },
    /// A stabilized clip's media is being measured ahead of an export.
    #[serde(rename = "stabilize.progress")]
    StabilizeProgress {
        /// The job.
        job: String,
        /// Project folder.
        path: String,
        /// The media being measured.
        media_id: String,
        /// How far along, `0..=1`.
        fraction: f32,
    },
    /// The export moved on.
    #[serde(rename = "export.progress")]
    ExportProgress {
        /// The job.
        job: String,
        /// Project folder.
        path: String,
        /// Frames done.
        frame: i64,
        /// Frames in total.
        total: i64,
        /// "rendering", "rendering in software", "mixing audio" or
        /// "muxing".
        stage: String,
    },
    /// The export wrote its file. The job is over.
    #[serde(rename = "export.done")]
    ExportDone {
        /// The job.
        job: String,
        /// Project folder.
        path: String,
        /// The file written.
        output: String,
        /// Its picture size.
        width: u32,
        /// Its picture size.
        height: u32,
        /// The written file's size in bytes; absent when it could not be
        /// read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bytes: Option<u64>,
    },
    /// The export did not write its file. The job is over.
    #[serde(rename = "export.failed")]
    ExportFailed {
        /// The job.
        job: String,
        /// Project folder.
        path: String,
        /// Why: [`ErrorCode::Cancelled`] when asked to stop, otherwise what
        /// went wrong.
        error: ApiError,
    },
}

impl Event {
    /// [`Event::ExportProgress`] for one report from the renderer.
    pub fn progress(job: &str, path: &str, progress: Progress) -> Event {
        Event::ExportProgress {
            job: job.to_owned(),
            path: path.to_owned(),
            frame: progress.frame,
            total: progress.total,
            stage: progress.stage.to_owned(),
        }
    }

    /// Whether this event carries an artifact: `ExportDone` names the
    /// finished file beside its project. Progress events name only the
    /// project folder and the work, so they are not artifacts.
    pub fn is_artifact(&self) -> bool {
        matches!(self, Event::ExportDone { .. })
    }

    /// The job this event is about.
    pub fn job(&self) -> &str {
        match self {
            Event::CutoutProgress { job, .. }
            | Event::StabilizeProgress { job, .. }
            | Event::ExportProgress { job, .. }
            | Event::ExportDone { job, .. }
            | Event::ExportFailed { job, .. } => job,
        }
    }
}

/// The transcription models: [`Request::TranscriptionModels`]'s reply.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionModels {
    /// Every model of the transcription table, in its order.
    pub models: Vec<crate::transcription::TranscriptionModel>,
    /// The model a start uses when it names none.
    #[serde(rename = "default")]
    pub default_model: String,
}

/// A transcription [`Request::TranscriptionStart`] began, and what it
/// transcribes, with every default filled in.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionStarted {
    /// The job's name, unique for the life of the API: "t1", "t2", ...
    pub job: String,
    /// The bin item transcribed.
    pub media_id: String,
    /// Where it begins, in seconds into the media.
    pub source_start: f64,
    /// How many seconds it covers: as asked, cut at the media's end.
    pub duration: f64,
    /// The model's id.
    pub model: String,
    /// What whisper is told: "auto" to detect the language, otherwise its
    /// code; "en" for a model that hears English only.
    pub language: String,
}

/// Where a transcription is in its life.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscriptionState {
    /// Downloading the model it needs.
    Fetching,
    /// Transcribing.
    Running,
    /// Done: its segments can be read, a page at a time.
    Finished,
    /// Ended without a transcript; `error` says why.
    Failed,
    /// Stopped by [`Request::TranscriptionCancel`], or by the server
    /// stopping. It has no segments.
    Cancelled,
}

impl TranscriptionState {
    /// Finished, failed or cancelled: the job will not change again.
    pub fn ended(self) -> bool {
        matches!(
            self,
            TranscriptionState::Finished
                | TranscriptionState::Failed
                | TranscriptionState::Cancelled
        )
    }
}

/// How one transcription stands: the reply of
/// [`Request::TranscriptionStatus`] and [`Request::TranscriptionCancel`].
/// What it is and what it transcribes, then what its state carries.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionStatus {
    /// The job's name.
    pub job: String,
    /// Fetching, running, or how it ended.
    pub state: TranscriptionState,
    /// The bin item transcribed.
    pub media_id: String,
    /// Where it begins, in seconds into the media.
    pub source_start: f64,
    /// How many seconds it covers.
    pub duration: f64,
    /// The model's id.
    pub model: String,
    /// "auto", or the language's code.
    pub language: String,
    /// While fetching: the model's bytes received so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received: Option<u64>,
    /// While fetching: the model's size in bytes, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// While running: "reading" the sound in, "loading" the model, or
    /// "working" through the speech.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// While running: how much of it is transcribed, `0..=1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<f64>,
    /// Once finished: one page of the transcript, in the order whisper
    /// heard it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<SourceSegment>>,
    /// Once finished: how many segments the transcript holds in all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// Once finished: the index the next page begins at, for `from`;
    /// absent on the last page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u32>,
    /// Once failed: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
}

/// One stretch of a transcript, timed in seconds of the media it was
/// heard in: the shape a caption in source seconds takes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSegment {
    /// When it begins, in seconds into the media, to the millisecond.
    pub source_start: f64,
    /// When it ends, in seconds into the media; after `sourceStart`.
    pub source_end: f64,
    /// What was said.
    pub text: String,
}

/// A search of the catalogue: what was found, and how.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    /// Jev's picks, best first, then every other package whose name or
    /// description holds the query, in id order.
    pub packages: Vec<PackageInfo>,
    /// Whether Jev ranked them, or why not.
    pub jev: Searched,
}

/// Whether Jev took part in a [`Search`].
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Searched {
    /// Jev answered: the model, and its winning choice as a judgement,
    /// a package id or `no_match`.
    Ranked {
        /// The model that answered.
        model: String,
        /// The winner, its `jevConfidence` and its `jevBand`.
        judgement: concat_host::jev::JevJudgement<String>,
    },
    /// The substring matches alone.
    Fallback {
        /// Jev's client's reason (`no_key`, `timeout`, ...), or
        /// `key_unreadable`, `enough_matches` (not asked: the substring
        /// search found enough) or `no_candidates` (no tab of that kind).
        reason: String,
    },
}
