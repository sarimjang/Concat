// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The tools: which API method or edit command each one is, and what an
//! agent is told about it.
//!
//! Every tool is a [`concat_api::Request`] in the end. Most are one method
//! or one edit command as it is, their arguments that request's fields and
//! their schema cut from the API's ([`crate::schema`]); a handful compose,
//! as captions are a batch of titles and waiting on an export is asking its
//! status until it ends, and say so. None decides what an edit means.
//!
//! Names are stable: an agent's instructions and a user's allow-list name
//! them. A tool is added, never renamed; a removed one would be a version
//! bump of this server.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use concat_api::{ApiError, ErrorCode, Request};
use serde_json::{Map, Value, json};

use crate::backend::SOURCE_TIME;
use crate::backend::TRANSCRIPTION;
use crate::backend::{Backend, EXPORT_QUEUE};
use crate::schema::{Schemas, first_sentence};
use crate::summary;

/// The longest preview side handed back when the agent names no size: a
/// frame an agent can look at without a 4K PNG in its context.
const PREVIEW_SIDE: f64 = 1280.0;
/// How often a wait asks how an export stands.
const POLL: Duration = Duration::from_millis(250);
/// How long `export_wait` waits when told nothing, and at most.
const WAIT_DEFAULT: f64 = 60.0;
const WAIT_LONGEST: f64 = 600.0;
/// How many stages an export has, for one progress figure across them.
const STAGES: usize = 5;

/// Where a stage comes in an export, from 0. A job's status names the
/// stage the exporter reports - "rendering" (or "rendering in software",
/// going again after the hardware encoder stopped), "mixing audio",
/// "muxing" - and the API's documentation names them "video", "audio" and "mux"; both
/// are known here, and one this does not know counts as the first.
fn stage_place(stage: &str) -> usize {
    match stage {
        "cutout" => 0,
        "stabilize" => 1,
        "video" | "rendering" | "rendering in software" => 2,
        "audio" | "mixing audio" => 3,
        "mux" | "muxing" => 4,
        _ => 0,
    }
}

/// The `export.run` fields this server sets to true when an agent leaves
/// them out, where the API itself reads an absent one as false, and what
/// the agent is told of each.
const DEFAULTED: [(&str, &str); 2] = [
    (
        "queue",
        "Waits behind a running or queued export instead of being refused as busy. True by default here.",
    ),
    (
        "release",
        "Releases the project once the export is accepted, so the person can open it in the Concat window while it renders; refused, with `reason`, while it has unsaved edits or a cutout or stabilized clip. True by default here.",
    ),
];

/// `arguments` with each of `keys` that the agent left out set to true.
fn defaulted(mut arguments: Value, keys: &[&str]) -> Value {
    if let Some(fields) = arguments.as_object_mut() {
        for key in keys {
            if fields.get(*key).is_none_or(Value::is_null) {
                fields.insert((*key).to_owned(), json!(true));
            }
        }
    }
    arguments
}

/// What an agent is told when the window behind this server is a build
/// that does not know `what`.
fn too_old(what: &str) -> ApiError {
    ApiError::invalid(format!(
        "the Concat window this server goes through is an older build that does not know {what} (its version lacks \"{EXPORT_QUEUE}\"): update Concat, or export the active timeline with export_start and no timelineId, queue or release"
    ))
}

/// `export_start`'s request.
fn export_start(arguments: Value) -> Result<Request, ApiError> {
    request("export.run", defaulted(arguments, &["queue", "release"]))
}

/// `export_queue`'s request.
fn export_queue(arguments: Value) -> Result<Request, ApiError> {
    request("export.enqueue", defaulted(arguments, &["release"]))
}

/// What an agent is told when the tool `tool` needs source times mapped
/// and the window behind this server is a build that cannot map them.
/// Kept apart from [`too_old`], which names the export queue.
fn no_source_time(tool: &str) -> ApiError {
    let instead = if tool == "captions_add" {
        ", or give each caption `start` and `end` in timeline seconds instead"
    } else {
        ""
    };
    ApiError::invalid(format!(
        "the Concat window this server goes through is an older build that cannot map source times to the timeline (its version lacks \"{SOURCE_TIME}\"): update Concat{instead}"
    ))
}

/// What a tool does with its arguments.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// An API method, its arguments the method's params.
    Method {
        /// The method's name, `area.verb`.
        method: &'static str,
        /// What the reply is shown as.
        reply: Reply,
    },
    /// One edit command on a project: `edit.apply` with the command's
    /// fields as arguments, beside the project's `path`.
    Command {
        /// The command's `op`.
        op: &'static str,
    },
    /// `version`, with how this server reaches Concat added.
    Version,
    /// `project.get`, summarised.
    TimelineRead,
    /// Titles at the given times, as one batch.
    Captions,
    /// `export.status` until the job ends or the time is up.
    ExportWait,
    /// `export.run`, queued and releasing unless the agent says otherwise.
    ExportStart,
    /// `export.enqueue`, releasing unless the agent says otherwise.
    ExportQueue,
    /// `updateClip` with only a mask.
    Mask,
    /// `preview.frame`, as an image.
    PreviewFrame,
    /// A `transcription.*` method as it is, once the backend says it
    /// transcribes.
    Transcription {
        /// The method's name.
        method: &'static str,
    },
    /// `transcription.start`, then waiting as [`Action::TranscriptionWait`]
    /// does.
    TranscriptionStart,
    /// `transcription.status` until the job ends or the time is up.
    TranscriptionWait,
    /// `jev.status`, once the backend says it knows it.
    JevStatus,
    /// One edit command's whole schema, from the API's own; no request.
    EditSchema,
    /// `ocr.start`, `ocr.status` or `ocr.cancel` by the arguments, then
    /// waiting until the job ends or the time is up.
    Ocr,
    /// `maskTrack.start`, `maskTrack.status` or `maskTrack.cancel` by the
    /// arguments, then waiting until the job ends or the time is up.
    MaskTrack,
    /// The document authority's compact operation index, or one
    /// operation's schema on demand; no request.
    AuthorityIndex,
    /// The generic module-authoring operations over `module.*` methods,
    /// picked by the `operation` argument; identity is the transport's.
    ModuleAuthor,
}

/// How a reply is shown to the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// As the API sent it.
    Raw,
    /// An editor view, as [`summary::view`].
    Summary,
}

/// One tool.
#[derive(Clone, Debug)]
pub struct Tool {
    /// The name an agent calls it by.
    pub name: &'static str,
    /// The name a person is shown.
    pub title: &'static str,
    /// What the agent is told: what it does, its units, its ranges.
    pub description: &'static str,
    /// Changes nothing.
    pub read_only: bool,
    /// May remove or overwrite something.
    pub destructive: bool,
    /// Calling it twice is calling it once.
    pub idempotent: bool,
    /// What it does.
    pub action: Action,
}

const fn method(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    method: &'static str,
    reply: Reply,
) -> Tool {
    Tool {
        name,
        title,
        description,
        read_only: false,
        destructive: false,
        idempotent: false,
        action: Action::Method { method, reply },
    }
}

const fn command(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    op: &'static str,
) -> Tool {
    Tool {
        name,
        title,
        description,
        read_only: false,
        destructive: false,
        idempotent: false,
        action: Action::Command { op },
    }
}

impl Tool {
    const fn reading(mut self) -> Tool {
        self.read_only = true;
        self.idempotent = true;
        self
    }

    const fn destroying(mut self) -> Tool {
        self.destructive = true;
        self
    }

    const fn idempotent(mut self) -> Tool {
        self.idempotent = true;
        self
    }
}

/// Every tool, in the order `tools/list` gives them.
pub fn catalogue() -> Vec<Tool> {
    use Reply::{Raw, Summary};
    vec![
        Tool {
            name: "concat_version",
            title: "Concat version",
            description: "What this Concat speaks: the API version, the build, its capabilities, and how this MCP server reaches it (`mcp.mode`: \"window\" when it goes through the open Concat window's server, \"headless\" when it runs the editor engine itself). Call it first if unsure what is available.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::Version,
        },
        method(
            "project_list",
            "Recent projects",
            "The projects this machine opened most recently, newest first: each one's folder `path`, name, frame size and rate. A project is a folder; every other project tool names it by that `path`.",
            "project.list",
            Raw,
        )
        .reading(),
        method(
            "project_create",
            "Create a project",
            "Creates a project folder named `name` inside the existing directory `location`, and opens it. `video` sets the frame and rate (1920×1080 at 30 fps when absent). Returns the project summary; its folder is `location/name`, which is the `path` later tools take. Refuses a folder that already holds a project.",
            "project.create",
            Summary,
        ),
        method(
            "project_open",
            "Open a project",
            "Opens a project folder so it can be read and edited. Opening one already open returns it as it stands, unsaved edits included. Refused when the Concat window has that project open. Returns the project summary.",
            "project.open",
            Summary,
        )
        .idempotent(),
        method(
            "project_save",
            "Save a project",
            "Writes an open project's document to its folder; edits are only in memory until this is called. `name` renames the project as it saves.",
            "project.save",
            Raw,
        )
        .idempotent(),
        method(
            "project_close",
            "Close a project",
            "Closes an open project. With `save: true` it is saved first; otherwise unsaved edits are dropped.",
            "project.close",
            Raw,
        )
        .destroying(),
        Tool {
            name: "timeline_read",
            title: "Read the timeline",
            description: "An open project's active timeline as a compact summary: frame size and fps, the lanes (`tracks` with their ids, bottom to top: index 0 is the bottom lane, the last is drawn on top), every clip in time order with its id, kind, track, start, duration and end in seconds and whatever is not at its default (speed, volume, opacity, transform, effects, keyframed properties, text), and the media bin with each item's id. Read this to learn the ids other tools need. It is a summary, not the whole document: `project_get` returns every field. `timeline.linkage` true means a ripple, trim or speed change on the main lane moves the other lanes with it (`timeline_linkage` turns it off).",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::TimelineRead,
        },
        method(
            "project_get",
            "Get the whole project",
            "An open project's full state: every timeline, clip field, media item and setting, as the editor holds it. Large; `timeline_read` is usually enough.",
            "project.get",
            Raw,
        )
        .reading(),
        method(
            "timeline_map_source",
            "Find source times on the timeline",
            "Where moments of a media item's own time - seconds into the file, as a transcript or an SRT gives them - play on a timeline, after cutting and speed changes: for each of `sourceTimes` (seconds into media `mediaId`, from the bin), every clip that plays it, as `{clipId, trackId, timelineTime, clipStart, clipEnd, hidden}`, earliest first and, at the same time, the lane drawn on top first. `timelineTime`, `clipStart` and `clipEnd` are seconds on the timeline; `hidden` means that lane's picture is switched off (its sound still plays). No hits means that moment was cut out. The timeline is `timelineId`'s, else the active one. Up to 10000 times a call, none negative; changes nothing. A hit whose clip is one of a run - clips carrying on from one another without a visible cut, as a clip split and left in place does - also has `run` (the run's first clip's id) and `runEnd` (where its last clip ends).",
            "timeline.mapSourceTime",
            Raw,
        )
        .reading(),
        method(
            "project_set_video",
            "Set frame size and rate",
            "Sets the active timeline's frame (width, height in pixels) and rate (rateNum/rateDen frames a second, e.g. 30000/1001 for 29.97) as one undoable edit.",
            "project.setVideo",
            Summary,
        ),
        method(
            "media_probe",
            "Probe a media file",
            "Reports what is inside a video, audio or image file - duration in seconds, streams, frame size and rate, codecs - without changing any project.",
            "media.probe",
            Raw,
        )
        .reading(),
        method(
            "media_import",
            "Import media",
            "Adds a file (an absolute path) to an open project's media bin, as dropping it on the window does. The new item's id is the summary's `createdId`; place it on the timeline with `clip_add`. Importing a path already in the bin changes nothing.",
            "media.import",
            Summary,
        )
        .idempotent(),
        method(
            "edit_apply",
            "Apply an edit",
            "Applies any one edit command to an open project, as one undoable step. Commands are listed by `op` and one sentence only: edit_schema {\"op\": \"<op>\"} gives a command's fields. `command` is an object tagged by `op` - every edit the window can make is one, with the same limits and refusals; the typed tools below are the common ones. `{\"op\": \"batch\", \"commands\": [...]}` applies several commands as one atomic, undoable step: all land or none does, and `createdId` is the last id minted inside. A refusal comes back as the sentence the window would show, with nothing changed. Returns the project summary; a command that creates something puts its id in `createdId`.",
            "edit.apply",
            Summary,
        ),
        method(
            "edit_undo",
            "Undo",
            "Steps an open project's history back one edit (a batch is one edit).",
            "edit.undo",
            Summary,
        ),
        method(
            "edit_redo",
            "Redo",
            "Steps an open project's history forward one edit.",
            "edit.redo",
            Summary,
        ),
        command(
            "clip_add",
            "Place a clip",
            "Places a clip of a media item (`mediaId`, from the bin) on a lane (`trackId`, from `timeline_read`) starting at `start` seconds. Its length is the media's (5 s for a still). `ripple: true` pushes later clips on that lane right instead of overlapping them. The new clip's id is `createdId`.",
            "addClip",
        ),
        command(
            "clips_add_sequence",
            "Place clips end to end",
            "Lays several media items (`mediaIds`, from the bin, in order) end to end starting at `start` seconds, each its media's length (5 s for a still), in one undoable step. With no `trackId` they go on the lowest lane free for the whole run; on a named lane, `ripple: true` makes room as a drop does. `createdId` is the first clip's id; the others follow it on its lane in order, and `timeline_read` lists them.",
            "addClipsInSequence",
        ),
        command(
            "clip_trim",
            "Trim a clip",
            "Moves one edge of a clip by `delta` seconds of timeline: `edge` \"start\" with a positive delta shortens it from the head (the picture does not slide), \"end\" with a positive delta lengthens it. A clip is never shorter than 1/60 s or longer than its media allows. `ripple: true` closes or opens the gap behind it on that lane, and on the main lane the other lanes follow while the timeline's linkage is on (`timeline_linkage`).",
            "trimClip",
        ),
        command(
            "clips_split",
            "Split clips",
            "Cuts each named clip in two at `time` seconds on the timeline. The first part keeps the id; the second gets a new one. Clips the time does not fall inside are left alone.",
            "splitClips",
        ),
        command(
            "clips_move",
            "Move clips",
            "Moves clips in one undoable step: each to a new `start` (seconds, at least 0) and `trackId`. Unknown ids are skipped.",
            "moveClips",
        ),
        command(
            "clips_remove",
            "Delete clips",
            "Deletes clips from the active timeline. `ripple: true` closes the gaps they leave on their lanes, and on the main lane the other lanes follow while the timeline's linkage is on (`timeline_linkage`); false leaves the gaps.",
            "removeClips",
        )
        .destroying(),
        command(
            "clip_update",
            "Change a clip",
            "Changes only the fields given in `patch`: volume (gain, 1 is unchanged, may exceed 1), fadeIn/fadeOut (seconds), opacity (0-1), muted, flipH/flipV, blend, crop (fractions off each edge, null to remove), videoEffects and filters (the whole chain: a list of {id, params}; ids from `effects_list`), transitionIn ({id, duration} on the cut into the clip, null to remove; the window now places a transition as a clip of its own instead: `edit_apply` {\"op\": \"addTransitionClip\"}, see `edit_schema`), text (a title's style, null to remove), mask (see `clip_mask`), background (the clip's own background, null to follow the timeline's) and audioStream.",
            "updateClip",
        ),
        Tool {
            name: "clip_mask",
            title: "Mask a clip",
            description: "Keeps part of a clip's picture with a shape, or with `mask: null` takes the mask off. `shape` is linear, mirror, circle, rectangle, heart or star; `x`/`y` move its centre as fractions of the picture's width/height (positive right/down); `width`/`height` are fractions of the picture's shorter side; `rotation` in degrees; `roundness` (rectangle corners) and `feather` (edge softness) 0-1; `invert` keeps the outside. Fields left out take the default circle's. Animate it with `keyframe_set` on maskX, maskY, maskWidth, maskHeight, maskRotation, maskRoundness or maskFeather.",
            read_only: false,
            destructive: false,
            idempotent: true,
            action: Action::Mask,
        },
        command(
            "clip_stabilize",
            "Stabilize a clip",
            "Takes the camera's shake out of a video clip, or with `stabilize: null` stops. `smoothness` 0-1 (low keeps pans and removes jitter, high leaves only the slowest moves), `maxZoom` (at least 1) is how far the picture may be enlarged to hide the moving edges, `tripod: true` locks the frame entirely. The shake is measured when the clip is previewed or exported.",
            "setClipStabilize",
        ),
        command(
            "clip_frame",
            "Fit or fill the frame",
            "Sizes a picture to the frame in one step: `framing` \"fit\" shows all of it (bars where the shapes differ), \"fill\" covers the frame and crops the overhang. Where the clip's scale is keyframed, the key goes at `at` (a fraction of the clip, 0-1).",
            "frameClip",
        ),
        command(
            "timeline_background",
            "Set the background",
            "Sets what shows behind pictures that do not cover the frame, on a whole timeline (`timelineId` from `timeline_read`): `{\"kind\": \"none\"}` (black), `{\"kind\": \"blur\", \"amount\": 0-1}` (the clip itself, enlarged and blurred), `{\"kind\": \"color\", \"color\": \"#rrggbb\"}` or `{\"kind\": \"image\", \"mediaId\": ...}`. One clip's own background is `clip_update`'s `background`.",
            "setTimelineBackground",
        ),
        command(
            "timeline_linkage",
            "Link the lanes to the main one",
            "Turns linkage on or off for a timeline (`timelineId` from `timeline_read`, `on`). On - the default - a ripple on the main lane (the lowest one with a picture) moves the other lanes with it: clips after the edit follow, a clip running across it stays, and a title wholly over footage a ripple delete removed goes with it. Off, a ripple moves only its own lane.",
            "setTimelineLinkage",
        ),
        command(
            "clip_transform",
            "Place, scale or rotate a clip",
            "Sets a picture's placement; only the fields given change. scale 0.05-8 (1 fits the frame), offsetX/offsetY as fractions of the frame's width/height from the centre (positive is right/down, within ±3), rotation in degrees, stretchX/stretchY 0.1-10.",
            "setClipTransform",
        ),
        command(
            "clip_speed",
            "Change a clip's speed",
            "Plays a clip faster or slower: `speed` from 0.0625 to 16 (2 is double speed). The same stretch of source is kept, so the clip's length on the timeline changes. `ripple: true` moves the later clips on that lane by however far its end moved, so a clip sped up leaves no gap; without it the gap stays, and later clips move only out of the way of a clip that grew over them. On the main lane the other lanes follow whenever the lane moves, while the timeline's linkage is on (`timeline_linkage`): a clip on another lane wholly over the retimed clip (a caption, a title, a layer, its detached sound) is remapped with the footage it sits on rather than deleted, and what comes after moves with the lane.",
            "setClipSpeed",
        ),
        command(
            "title_add",
            "Add a title",
            "Places a title (text over the picture) at `start` seconds for `duration` seconds (4 s when absent). `style` sets the words and look - `content`, `fontFamily`, `fontSize` (fraction of frame height, 0.09 by default), `fontWeight` (100-900), `color` (\"#rrggbb\"), `align`, `background`, `strokeWidth`... - and needs only the fields that differ from the default. `offsetY` places it vertically as a fraction of frame height from the centre (positive is down). With no `trackId` and `above: true` it lands on a lane above the picture. The new clip's id is `createdId`. To give some of its words a look of their own afterwards, use `title_style_words`.",
            "addTextClip",
        ),
        command(
            "title_style_words",
            "Style some of a title's words",
            "Gives some of a title's words a look of their own, as dragging over them in the window's Text tab does: the characters `start` to `end` (counted in characters of the title's text, not bytes; `end` is one past the last) wear each field of `patch` - `color` (\"#rrggbb\"), `fontWeight` (100-900), `italic`, `underline`, `strikethrough`, `fontScale` (a multiple of the title's size, 0.1-10) and `strokeColor` - over the title's own look. Fields left out stay as they were on those characters; the rest of the title is untouched and keeps following its style. Typed words carry these looks along. `timeline_read` lists them as the clip's `textRuns`.",
            "styleTextRange",
        ),
        command(
            "title_clear_word_styles",
            "Clear words' own looks",
            "Gives a title's words back to its own look: every look of their own between the characters `start` and `end`, or on all of its words when they are left out.",
            "clearTextStyles",
        ),
        Tool {
            name: "captions_add",
            title: "Add captions",
            description: "Places a run of captions in one undoable step: one title per entry, each on a lane above the picture. Time each entry either with `start` and `end` in seconds on the timeline, or with `sourceStart` and `sourceEnd` in seconds of the media item `mediaId` - a transcript's or an SRT's own times - which land where the active timeline plays that footage, after cuts and speed changes: the caption starts where its start plays first on a lane that is not hidden, ends where its end plays in that same clip (at the clip's end, when the clip is cut sooner) and lasts at least 0.2 s. If any entry's source start plays nowhere - cut out - nothing is added, and the error names the entry. `style` applies to all of them (its `content` is ignored); without one they look like the window's captions - Hanken Grotesk, weight 600, 0.04 of the frame high. `offsetY` is where they sit, as a fraction of frame height from the centre: 0.35 (the default) is near the bottom, 0 the middle, -0.35 the top. A clip split and left in place counts as one clip here: a caption runs on across that cut, to where the footage stops being continuous at most.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::Captions,
        },
        command(
            "keyframe_set",
            "Set a keyframe",
            "Animates a clip: puts a key on `property` (scale, offsetX, offsetY, rotation, opacity, volume, or a mask's maskX, maskY, maskWidth, maskHeight, maskRotation, maskRoundness, maskFeather) at `at`, a fraction of the clip's length from 0 (its start) to 1 (its end), holding `value` in the property's own units - the number the inspector shows. A key already within a hair of `at` is replaced. `ease` is how the value is approached: [x1, y1, x2, y2] like a CSS cubic-bezier, linear when absent.",
            "setClipKey",
        ),
        command(
            "keyframe_clear",
            "Remove a keyframe",
            "Removes the key on `property` at `at` (a fraction of the clip's length), if there is one.",
            "clearClipKey",
        )
        .destroying(),
        command(
            "effect_layer_add",
            "Add an effect layer",
            "Places an effect or look as a layer over the timeline: from `start` for `duration` seconds (5 s when absent), it treats everything beneath it. `effectId` is a package id from `effects_list`; the layer's opacity (via `clip_update`) is how strongly it applies. To put an effect on one clip instead, set that clip's `videoEffects` with `clip_update`. With `sound: true` and an \"audio\" package it is a sound layer (kind \"soundLayer\"): its chain, in the clip's `filters`, treats the mix of everything audible for its span, its opacity the wet/dry and its fades the ramps.",
            "addLayerClip",
        ),
        command(
            "effect_key_set",
            "Animate an effect parameter",
            "Puts a key on one parameter (`key`, from `effects_list`) of one effect in a clip's chain (`entry`, its index in the clip's videoEffects, from 0) at `at` (a fraction of the clip's length, 0-1), holding `value` in the parameter's own units. Keep the value within the range `effects_list` gives.",
            "setEffectKey",
        ),
        command(
            "track_add",
            "Add a lane",
            "Adds a lane to the active timeline: on top, or with `bottom: true` under every other. Its id is `createdId`.",
            "addTrack",
        ),
        method(
            "effects_list",
            "List effects",
            "Every effect package this build has - id, name, kind (\"effect\", \"filter\", \"audio\", \"transition\" or \"generator\"), category and each parameter's key, range, default and unit - so an effect chain, a layer or a transition can be built correctly. `kind` narrows the list. `query` searches it by what an effect does, in any language (\"馬賽克\" finds Pixelate): the reply is then `{packages, jev}`, with Jev's picks first and every package whose name or description holds the query after; `jev` is `{state: \"ranked\", model, judgement: {decision, jevConfidence, jevBand}}`, or `{state: \"fallback\", reason}` (no_key, timeout, busy, enough_matches...) with the substring matches alone. An older Concat window ignores `query` and returns the plain list.",
            "catalogue.list",
            Raw,
        )
        .reading(),
        method(
            "template_list",
            "List templates",
            "The template library: each template's folder, name and the slots (placeholder media ids) a project made from it must fill.",
            "template.list",
            Raw,
        )
        .reading(),
        method(
            "template_instantiate",
            "Make a project from a template",
            "Makes a project from a template - `template` (its folder), `location` and `name` as for `project_create` - with every slot filled by a file (`fills`: [{mediaId, file}]). Opens it and returns its summary.",
            "template.instantiate",
            Summary,
        ),
        Tool {
            name: "export_start",
            title: "Start an export",
            description: "Starts rendering one timeline of an open project to `output` (an .mp4 path; a .mov for `prores-4444`, a .webm for `vp9-alpha`), as the window's Export does: the timeline `timelineId` names, else the active one, which stays active. Returns at once with a `job` id; follow it with `export_wait` or `export_status`. By default (`queue` true) a busy exporter queues the job behind the others rather than refusing it, and (`release` true) the project is released once the job is accepted, so the person can open it in the Concat window while it renders; the reply's `released` says whether it was, and `reason` why not (\"unsaved\": save first; \"analysis-cache\": a cutout or stabilized clip). Once released, `project_open` it again before editing or exporting it again; to export several timelines of one project, send them together with `export_queue`. Optional: crf (quality, lower is better, 20 by default), preset (x264 speed, \"medium\"), width/height, rateNum/rateDen, codec (\"h264\", \"hevc\" or \"av1\"; \"prores-4444\" or \"vp9-alpha\" keep transparency), tenBit, colorRange, hdr.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::ExportStart,
        },
        Tool {
            name: "export_queue",
            title: "Queue several exports",
            description: "Queues several exports of one open project at once - a series, one timeline an episode - to run one after another: `jobs` is a list of exports, each with its `output` and, usually, its `timelineId`, plus any option `export_start` takes except `queue` and `release`: every job queues, and `release` is the call's alone. All are checked first; one that fails refuses the lot, its error naming it as jobs[i], and nothing starts. Returns each job's id with its output, and (`release` true by default) whether the project was released once they were queued, as `export_start` does. Follow the jobs with `export_wait` or `export_list`.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::ExportQueue,
        },
        method(
            "export_status",
            "Export status",
            "How an export job stands, at once: `state` (\"queued\" while it waits for the jobs before it, \"running\", \"done\", \"cancelled\" or \"failed\"), `stage` (\"queued\", \"cutout\", \"stabilize\", \"rendering\", \"mixing audio\" or \"muxing\"), frames done of total, `fraction` of the stage (0-1), and once done the file, its picture size and its size in `bytes`, or the error.",
            "export.status",
            Raw,
        )
        .reading(),
        method(
            "export_list",
            "List exports",
            "Every export job this server knows of: the queued and running ones in the order they were sent, then the last few finished, newest first - each as `export_status` reports it.",
            "export.list",
            Raw,
        )
        .reading(),
        Tool {
            name: "export_wait",
            title: "Wait for an export",
            description: "Waits for an export job to end, up to `timeoutSeconds` (60 by default, 600 at most), reporting progress as it goes, and returns its status as `export_status` does. A queued job has not begun: it counts as not ended, with no progress. If it is still queued or running when the time is up, call it again.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::ExportWait,
        },
        method(
            "export_cancel",
            "Cancel an export",
            "Stops one export job: a queued one at once, without it ever running, a running one at its next frame. It then ends as \"cancelled\"; the other jobs, and an export the Concat window started, go on.",
            "export.cancel",
            Raw,
        )
        .destroying(),
        Tool {
            name: "preview_frame",
            title: "Preview a frame",
            description: "Renders the true composited frame at `time` seconds on an open project's timeline and returns it as an image to look at - titles, effects and transforms included. Without `width` and `height` it fits within 1280 pixels; give both for another size (8192 at most). With `output` (a .png path) it is written there instead, replacing any file already at that path.",
            // Not read-only: with `output` it writes a file, over one that
            // is there. A client that trusts the hint to skip asking would
            // let an agent overwrite anything under home.
            read_only: false,
            destructive: true,
            idempotent: true,
            action: Action::PreviewFrame,
        },
        Tool {
            name: "transcription_models",
            title: "List transcription models",
            description: "Speech-to-text models, smallest first: `id`, `label`, `bytes` (download size), `englishOnly`, `installed`; and `default`, which transcription_start uses when given no `model`. A model not installed is downloaded when first used.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::Transcription {
                method: "transcription.models",
            },
        },
        Tool {
            name: "transcription_start",
            title: "Transcribe speech",
            description: "Transcribes the speech of a media item (`mediaId`) of an open project into segments timed in that media's seconds: `sourceStart`, `sourceEnd`, `text`. Waits up to `timeoutSeconds` (60; 600 at most; 0 returns at once) and returns the job's status: \"finished\" with the first page, or \"fetching\" (downloading the model) or \"running\" with a note to call transcription_wait. Optional: `sourceStart` and `duration` (seconds; all of it by default), `audioStream`, `model`, `language` (such as \"zh\"; detected when absent). The text is whisper's own, unconverted. To caption it, pass segments with the same `mediaId` to captions_add. One runs at a time.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::TranscriptionStart,
        },
        Tool {
            name: "transcription_wait",
            title: "Wait for a transcription",
            description: "Waits up to `timeoutSeconds` (60; 600 at most) for a transcription job (`job`; the last started when absent) to end, reporting progress, and returns its status. Finished: one page of segments from `from` (0), with `count` and `next` - pass `next` as `from` for the next page; the last has no `next`. Still running when the time is up: call it again. Stopping the wait leaves the job running.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::TranscriptionWait,
        },
        Tool {
            name: "transcription_cancel",
            title: "Cancel a transcription",
            description: "Stops a transcription job (`job`; the last started when absent). It reports \"cancelled\" once stopped - follow it with transcription_wait - and a new one can start. An ended job is left as it is.",
            read_only: false,
            destructive: true,
            idempotent: false,
            action: Action::Transcription {
                method: "transcription.cancel",
            },
        },
        Tool {
            name: "jev_status",
            title: "Jev status",
            description: "Whether Jev - TypeSafe's classification model, on the person's own API key, which some tools embed - is in use. `state` is \"enabled\", or \"disabled\" with `reason`: `no_key` (none set where this Concat looks), `key_unreadable` (the saved keys file is damaged), `budget_exceeded` (this month's budget is spent) or `budget_unknown` (this month's usage file cannot be read). `keySource` says where it looks: \"saved\" (the key saved in the Concat window) or \"environment\" (`CONCAT_JEV_API_KEY` of the process, the only place headless looks). Also the `model` asked and this month's `usage`: `month`, `inputTokens`, `usd` (an estimate) and `budgetUsd`. Never returns the key, sends nothing to TypeSafe, and does not test the connection. While disabled, a tool that embeds Jev works as it does without it.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::JevStatus,
        },
        command(
            "marker_add",
            "Add a marker",
            "Adds a marker at `time` s: `kind` \"chapter\" (default) or \"note\". Listed in `timeline.markers`; move, rename or remove one with edit_apply's `updateMarker` and `removeMarkers`. Under linkage, markers follow main-lane ripples and speed changes like clips on other lanes.",
            "addMarker",
        ),
        method(
            "timeline_chapters",
            "Get YouTube chapters",
            "YouTube chapter text from the timeline's chapter markers: `text`, one `M:SS title` line each (`H:MM:SS` past an hour), and `chapters`. Refused without a chapter at 0:00. Writes no file.",
            "timeline.chapters",
            Raw,
        )
        .reading(),
        Tool {
            name: "edit_schema",
            title: "Look up an edit command",
            description: "The fields of one edit command for edit_apply's `command`: `op` from edit_apply's list, and its JSON Schema comes back with every field's type, range, default and the API's whole description, its types written out. Look a command up before its first use in a session; a batch's commands refer to edit_apply's list again. Changes nothing.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::EditSchema,
        },
        method(
            "media_frames",
            "Take frames of a media item",
            "Pictures of a bin video at source seconds (the media's own time, not the timeline's), written as files into the project's cache, for OCR or detection: `every` s from `start` to before `end`, or `times`. One page a call, at most 100 (`limit`): pass the reply's `next` as `from` until a reply has none. Each frame has `sourceTime`, `frameTime` (the picture shown then) and `path`. Frames are in media-source px, so a box found on one goes to edit_apply's setClipMaskRect with space \"media-source\", unit \"px\"; with `size` (the longer side) divide x by `scale` and y by frame.height / media.height first. `format` \"jpeg\" (default) or \"png\" (the exact pixels). The same call again reuses the files (`reused`, `decoded`). Changes no project.",
            "media.frames",
            Raw,
        )
        .reading(),
        Tool {
            name: "ocr_redaction",
            title: "Find text to redact",
            description: "On-device OCR over a bin video (`mediaId`) of an open project, finding keywords to redact; nothing leaves the machine. Start: `path`, `mediaId`, `rules` (each `id`, `keywords` - list the Simplified spelling too, the model often reads Traditional as Simplified - `minScore` 0.05, `region` {left, top, right, bottom}: media-source px added to the text box's edges, or \"frame\"; `anchors`: other texts of the same private area, each {keywords, region, minScore, opens: true, or false to only keep a span going}, so a span lasts while any is seen; `regions`: \"intersect\" when each anchor's region bounds the whole area from its text, so anchors seen together cut it to where they agree (a sidebar of any height); `fit` {pad, rowsAt, gap}: cut the region to the anchors' text and the list rows aligned `rowsAt` px in from its left edge (then only top and bottom), at most `gap` px apart, `pad` px out, leaving out a window laid over the list; `inside` {x0, y0, x1, y1}: only text centred in that area matches, so one word in two layouts is two rules; `leadBelow` / `trailBelow` (0 to 1): a span whose first/last edge match scores below it keeps the full one-sample margin, while a clearer edge excludes the sampled picture outside it; `hold` and `persist` (0 s): seconds a span may stay after its last match while text is in its last region, or while rows of that match stand), optional `start`, `end`, `every` (0.5 s), `iou` (0.3), `bridge` (4 s: a match on both sides carries a span over a missed sample). Keep waiting: `job`; stop: `job` and `cancel: true`. Waits up to `timeoutSeconds` (60; 600 at most). Finished: `spans` (`sourceStart`, `sourceEnd`, `rect` in media-source px, `hits`, `minScore`, `bridged`; pass `next` as `from` for more) and `report.review`: where to look (`anchorLost`: a span went on without anchors it had, `missing`; `persisted`: kept as boxes of its last match still stood; `held`; `textRemains`: no anchor, text still in the region from `at` to `to`; `nearMiss`; `bridged`; `lowScore`; `neverMatched`; `decodeFailed`). Write spans with edit_apply's addRedactionLayers, one undo step. First use downloads the models (21.5 MB).",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::Ocr,
        },
        Tool {
            name: "mask_track",
            title: "Track a mask region",
            description: "CPU ROI translation tracking on a bin video. Start: `path`, `mediaId`, `seedRect`, optional `space`, `unit`, `start`, `end`, `every`, `tolerancePx`. Wait: `job`; cancel: `job` + `cancel: true` (`timeoutSeconds` 60 default, 600 max). Apply via `edit_apply` `applyMaskTrack`.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::MaskTrack,
        },
        Tool {
            name: "document_authority",
            title: "Document authority",
            description: "The M0 shared-document authority: with no `operation`, a compact index of its operations; with one, that operation's request fields, reply fields and refusal codes. Identity comes from the authenticated transport and never from arguments - there is no `principal` argument. This build does not yet serve document.* calls over MCP, so the index is the contract, not a working call.",
            read_only: true,
            destructive: false,
            idempotent: true,
            action: Action::AuthorityIndex,
        },
        Tool {
            name: "module_author",
            title: "Module authoring",
            description: "Typed creation modules, not projects. `attach` first: its whole reply is the `handle` most steps take. nodeSchema `operations` lists all arguments. No evaluation, preview or instances.",
            read_only: false,
            destructive: false,
            idempotent: false,
            action: Action::ModuleAuthor,
        },
    ]
}

/// `ocr_redaction`: a job started, kept waiting on or cancelled, then
/// waited for until it ends or `timeoutSeconds` pass.
fn ocr_redaction(
    mut arguments: Value,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let older = |why: &str| {
        ApiError::invalid(format!(
            "the Concat window this server goes through is an older build that cannot find text to redact ({why}): update Concat"
        ))
    };
    if !backend.serves(crate::backend::OCR_REDACTION)? {
        return Err(older(&format!(
            "its version lacks \"{}\"",
            crate::backend::OCR_REDACTION
        )));
    }
    let timeout = timeout_seconds(&mut arguments)?;
    let Some(fields) = arguments.as_object_mut() else {
        return Err(ApiError::invalid("the arguments are an object"));
    };
    let cancel = fields
        .remove("cancel")
        .is_some_and(|cancel| cancel.as_bool() == Some(true));
    let from = fields.remove("from");
    let job = fields.remove("job");
    let call = |backend: &mut dyn Backend, request: Request| {
        backend.call(request).map_err(|error| {
            if error.message.starts_with("unknown variant `ocr.") {
                older("it does not know ocr.start")
            } else {
                error
            }
        })
    };
    let job = if cancel {
        call(backend, request("ocr.cancel", json!({ "job": job }))?)?;
        job
    } else if fields.contains_key("rules") || fields.contains_key("mediaId") {
        let started = call(backend, request("ocr.start", arguments)?)?;
        Some(started["job"].clone())
    } else {
        job
    };
    let status = request("ocr.status", json!({ "job": job, "from": from }))?;
    let until = Instant::now() + Duration::from_secs_f64(timeout);
    let mut reported = -1.0_f64;
    loop {
        let mut current = call(backend, status.clone())?;
        let state = current["state"].as_str().unwrap_or_default().to_owned();
        let running = state == "fetching" || state == "running";
        if let Some(progress) = progress {
            let overall = match state.as_str() {
                "fetching" => {
                    let total = current["total"].as_f64().filter(|total| *total > 0.0);
                    total.map_or(0.0, |total| {
                        current["received"].as_f64().unwrap_or(0.0) / total * 10.0
                    })
                }
                "running" => 10.0 + current["done"].as_f64().unwrap_or(0.0) * 89.9,
                _ => 100.0,
            };
            if overall > reported {
                reported = overall;
                progress((overall * 10.0).round() / 10.0, 100.0, state.clone());
            }
        }
        if !running {
            return Ok(Outcome::json(current));
        }
        if cancelled.load(Ordering::Relaxed) {
            return Err(ApiError::new(
                ErrorCode::Cancelled,
                "stopped waiting; the OCR job goes on",
            ));
        }
        if Instant::now() >= until {
            current["note"] = json!(
                "still going: call ocr_redaction with this `job` to keep waiting, or with `cancel: true` to stop"
            );
            return Ok(Outcome::json(current));
        }
        std::thread::sleep(POLL);
    }
}

/// `mask_track`: a mask-tracking job started, waited on, or cancelled through one tool.
fn mask_track(
    mut arguments: Value,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let older = |why: &str| {
        ApiError::invalid(format!(
            "the Concat window this server goes through is an older build that cannot track masks ({why}): update Concat"
        ))
    };
    if !backend.serves(crate::backend::MASK_TRACKING)? {
        return Err(older(&format!(
            "its version lacks \"{}\"",
            crate::backend::MASK_TRACKING
        )));
    }
    let timeout = timeout_seconds(&mut arguments)?;
    let Some(fields) = arguments.as_object_mut() else {
        return Err(ApiError::invalid("the arguments are an object"));
    };
    let cancel = fields
        .remove("cancel")
        .is_some_and(|cancel| cancel.as_bool() == Some(true));
    let job = fields.remove("job");
    let call = |backend: &mut dyn Backend, request: Request| {
        backend.call(request).map_err(|error| {
            if error.message.starts_with("unknown variant `maskTrack.") {
                older("it does not know maskTrack.start")
            } else {
                error
            }
        })
    };
    let job = if cancel {
        call(backend, request("maskTrack.cancel", json!({ "job": job }))?)?;
        job
    } else if fields.contains_key("seedRect") || fields.contains_key("mediaId") {
        let started = call(backend, request("maskTrack.start", arguments)?)?;
        Some(started["job"].clone())
    } else {
        job
    };
    let status = request("maskTrack.status", json!({ "job": job }))?;
    let until = Instant::now() + Duration::from_secs_f64(timeout);
    let mut reported = -1.0_f64;
    loop {
        let mut current = call(backend, status.clone())?;
        let state = current["state"].as_str().unwrap_or_default().to_owned();
        let running = state == "running";
        if let Some(progress) = progress {
            let overall = if running {
                current["done"].as_f64().unwrap_or(0.0) * 99.9
            } else {
                100.0
            };
            if overall > reported {
                reported = overall;
                progress((overall * 10.0).round() / 10.0, 100.0, state.clone());
            }
        }
        if !running {
            return Ok(Outcome::json(current));
        }
        if cancelled.load(Ordering::Relaxed) {
            return Err(ApiError::new(
                ErrorCode::Cancelled,
                "stopped waiting; the mask-tracking job goes on",
            ));
        }
        if Instant::now() >= until {
            current["note"] = json!(
                "still going: call mask_track with this `job` to keep waiting, or with `cancel: true` to stop"
            );
            return Ok(Outcome::json(current));
        }
        std::thread::sleep(POLL);
    }
}

/// `media.frames`, with what an agent is told when the window behind this
/// server is a build that refuses the method as one it has never heard of.
fn media_frames(backend: &mut dyn Backend, request: Request) -> Result<Outcome, ApiError> {
    if !backend.serves(crate::backend::MEDIA_FRAMES)? {
        return Err(ApiError::invalid(format!(
            "the Concat window this server goes through is an older build that cannot take frames of media (its version lacks \"{}\"): update Concat",
            crate::backend::MEDIA_FRAMES
        )));
    }
    match backend.call(request) {
        Ok(result) => Ok(Outcome::json(result)),
        Err(error) if error.message.starts_with("unknown variant `media.frames`") => {
            Err(ApiError::invalid(
                "the Concat window this server goes through is an older build that cannot take frames of media (it does not know media.frames): update Concat",
            ))
        }
        Err(error) => Err(error),
    }
}

/// What a tool call came to: MCP content, and whether it is an error the
/// agent should read and correct.
pub struct Outcome {
    /// The content blocks.
    pub content: Vec<Value>,
    /// The same result as JSON, for a client that reads it structured.
    pub structured: Option<Value>,
    /// A tool execution error.
    pub is_error: bool,
}

impl Outcome {
    fn json(value: Value) -> Outcome {
        let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
        Outcome {
            content: vec![json!({ "type": "text", "text": text })],
            structured: value.is_object().then_some(value),
            is_error: false,
        }
    }

    fn error(error: &ApiError) -> Outcome {
        let code = serde_json::to_value(error.code)
            .ok()
            .and_then(|code| code.as_str().map(str::to_owned))
            .unwrap_or_default();
        Outcome {
            content: vec![
                json!({ "type": "text", "text": format!("{} (code: {code})", error.message) }),
            ],
            structured: Some(json!({ "error": { "code": code, "message": error.message } })),
            is_error: true,
        }
    }
}

/// What a call may use besides its arguments.
pub struct Context<'a> {
    /// Where requests go.
    pub backend: &'a mut dyn Backend,
    /// Set when the client cancels the call.
    pub cancelled: &'a AtomicBool,
    /// Reports progress, when the client asked for it: done so far, out
    /// of a total, and a sentence.
    pub progress: Option<&'a dyn Fn(f64, f64, String)>,
}

/// The tools with their schemas, made once.
pub struct Toolbox {
    tools: Vec<(Tool, Value)>,
    schemas: Schemas,
}

impl Toolbox {
    /// Every tool in [`catalogue`], with the schema the API gives it.
    /// Panics on a tool whose method or command the API does not have: a
    /// test builds this, so the panic is a failed build, not a user's.
    pub fn new() -> Toolbox {
        let schemas = Schemas::generate();
        let tools = catalogue()
            .into_iter()
            .map(|tool| {
                let schema = input_schema(&schemas, &tool)
                    .unwrap_or_else(|| panic!("the API has nothing for the {} tool", tool.name));
                (tool, schema)
            })
            .collect();
        Toolbox { tools, schemas }
    }

    /// `tools/list`'s list.
    pub fn list(&self) -> Vec<Value> {
        self.tools
            .iter()
            .map(|(tool, schema)| {
                json!({
                    "name": tool.name,
                    "title": tool.title,
                    "description": tool.description,
                    "inputSchema": schema,
                    "annotations": {
                        "title": tool.title,
                        "readOnlyHint": tool.read_only,
                        "destructiveHint": tool.destructive,
                        "idempotentHint": tool.idempotent,
                        "openWorldHint": false,
                    },
                })
            })
            .collect()
    }

    /// The tool called `name`, with its schema.
    pub fn find(&self, name: &str) -> Option<&(Tool, Value)> {
        self.tools.iter().find(|(tool, _)| tool.name == name)
    }

    /// The schemas tools are cut from.
    pub fn schemas(&self) -> &Schemas {
        &self.schemas
    }

    /// Runs the tool `name`; `None` when there is no such tool.
    pub fn call(&self, name: &str, arguments: Value, context: Context<'_>) -> Option<Outcome> {
        let (tool, _) = self.find(name)?;
        let arguments = match arguments {
            Value::Null => Value::Object(Map::new()),
            other => other,
        };
        Some(match run(tool, arguments, context) {
            Ok(outcome) => outcome,
            Err(error) => Outcome::error(&error),
        })
    }
}

impl Default for Toolbox {
    fn default() -> Self {
        Toolbox::new()
    }
}

/// The schema a tool's arguments follow.
fn input_schema(schemas: &Schemas, tool: &Tool) -> Option<Value> {
    match tool.action {
        Action::Method {
            method: "edit.apply",
            ..
        } => schemas.edit_index(),
        Action::Method { method, .. } => schemas.method(method),
        Action::Command { op } => schemas.command(op),
        Action::Version => schemas.method("version"),
        Action::TimelineRead => schemas.method("project.get"),
        Action::ExportWait => {
            let mut schema = schemas.method("export.status")?;
            schema["properties"]["timeoutSeconds"] = json!({
                "type": "number",
                "minimum": 0,
                "maximum": WAIT_LONGEST,
                "default": WAIT_DEFAULT,
                "description": "How long to wait, in seconds.",
            });
            Some(schema)
        }
        Action::PreviewFrame => schemas.method("preview.frame"),
        Action::ExportStart => {
            let mut schema = schemas.method("export.run")?;
            for (key, says) in DEFAULTED {
                schema["properties"][key]["default"] = json!(true);
                schema["properties"][key]["description"] = json!(says);
            }
            Some(schema)
        }
        Action::ExportQueue => {
            let mut schema = schemas.method("export.enqueue")?;
            schema["properties"]["release"]["default"] = json!(true);
            schema["properties"]["release"]["description"] = json!(DEFAULTED[1].1);
            // A job's own `queue` and `release` are not read (the batch
            // always queues, and releases once), so they are not offered.
            let mut job = schemas.def("ExportSpec")?;
            if let Some(properties) = job["properties"].as_object_mut() {
                properties.remove("queue");
                properties.remove("release");
            }
            schema["properties"]["jobs"]["items"] = job;
            Some(schema)
        }
        Action::Mask => {
            let update = schemas.command("updateClip")?;
            let mut mask = schemas.def("ClipMask")?;
            mask["type"] = json!(["object", "null"]);
            mask["description"] = json!("The shape and its numbers, or null to take the mask off.");
            Some(json!({
                "type": "object",
                "properties": {
                    "path": update.pointer("/properties/path")?.clone(),
                    "clipId": update.pointer("/properties/clipId")?.clone(),
                    "mask": mask,
                },
                "required": ["path", "clipId", "mask"],
            }))
        }
        Action::Captions => {
            let path = schemas
                .method("project.get")?
                .pointer("/properties/path")?
                .clone();
            let mut style = schemas.def("TextStyle")?;
            style["description"] = json!(
                "The look every caption shares, as a title's style; only the fields that differ from the default are needed. Its content is replaced by each caption's text."
            );
            Some(json!({
                "type": "object",
                "properties": {
                    "path": path,
                    "captions": {
                        "type": "array",
                        "minItems": 1,
                        "description": "The captions, each shown from start to end in timeline seconds, or from sourceStart to sourceEnd in seconds of the media item `mediaId`: one pair or the other.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "start": { "type": "number", "minimum": 0, "description": "When it appears, in seconds on the timeline. With end, and not with sourceStart." },
                                "end": { "type": "number", "minimum": 0, "description": "When it goes, in seconds on the timeline; after start." },
                                "sourceStart": { "type": "number", "minimum": 0, "description": "When it appears, in seconds into the media item `mediaId` - a transcript's or an SRT's own time. With sourceEnd, and not with start." },
                                "sourceEnd": { "type": "number", "minimum": 0, "description": "When it goes, in seconds into the media item; after sourceStart." },
                                "text": { "type": "string", "description": "The words. A newline breaks the line." },
                            },
                            "required": ["text"],
                            "additionalProperties": false,
                        },
                    },
                    "mediaId": {
                        "type": "string",
                        "description": "The media item (its id in the bin) whose seconds sourceStart and sourceEnd count. Needed when a caption uses them, and only then.",
                    },
                    "style": style,
                    "offsetY": {
                        "type": "number",
                        "default": 0.35,
                        "minimum": -3,
                        "maximum": 3,
                        "description": "Vertical placement as a fraction of frame height from the centre, positive down.",
                    },
                },
                "required": ["path", "captions"],
            }))
        }
        Action::Transcription { method } => schemas.method(method),
        Action::TranscriptionStart => {
            let mut schema = schemas.method("transcription.start")?;
            schema["properties"]["timeoutSeconds"] = json!({
                "type": "number",
                "minimum": 0,
                "maximum": WAIT_LONGEST,
                "default": WAIT_DEFAULT,
                "description": "How long to wait for the transcript before returning, in seconds; 0 returns at once.",
            });
            Some(schema)
        }
        Action::TranscriptionWait => {
            let mut schema = schemas.method("transcription.status")?;
            schema["properties"]["timeoutSeconds"] = json!({
                "type": "number",
                "minimum": 0,
                "maximum": WAIT_LONGEST,
                "default": WAIT_DEFAULT,
                "description": "How long to wait, in seconds.",
            });
            Some(schema)
        }
        Action::JevStatus => schemas.method("jev.status"),
        Action::EditSchema => Some(schemas.edit_schema_input()),
        Action::AuthorityIndex => Some(authority_index_input()),
        Action::ModuleAuthor => Some(module_author_input()),
        Action::Ocr => {
            let mut schema = schemas.method("ocr.start")?;
            if let Some(fields) = schema.as_object_mut() {
                fields.remove("required");
            }
            schema["properties"]["job"] = json!({
                "type": "string",
                "description": "A job to keep waiting on, or to cancel; give it instead of mediaId and rules.",
            });
            schema["properties"]["cancel"] = json!({
                "type": "boolean",
                "description": "With job: stop it.",
            });
            schema["properties"]["from"] = json!({
                "type": "integer",
                "minimum": 0,
                "description": "With job, once finished: the page's first span, the last reply's next.",
            });
            schema["properties"]["timeoutSeconds"] = json!({
                "type": "number",
                "minimum": 0,
                "maximum": WAIT_LONGEST,
                "default": WAIT_DEFAULT,
                "description": "How long to wait, in seconds; 0 returns at once.",
            });
            Some(schema)
        }
        Action::MaskTrack => {
            fn strip_descriptions(v: &mut Value) {
                match v {
                    Value::Object(map) => {
                        map.remove("description");
                        for val in map.values_mut() {
                            strip_descriptions(val);
                        }
                    }
                    Value::Array(arr) => {
                        for val in arr {
                            strip_descriptions(val);
                        }
                    }
                    _ => {}
                }
            }
            let mut schema = schemas.method("maskTrack.start")?;
            if let Some(fields) = schema.as_object_mut() {
                fields.remove("required");
            }
            strip_descriptions(&mut schema);
            schema["properties"]["job"] = json!({ "type": "string" });
            schema["properties"]["cancel"] = json!({ "type": "boolean" });
            schema["properties"]["timeoutSeconds"] = json!({
                "type": "number",
                "minimum": 0,
                "maximum": WAIT_LONGEST,
                "default": WAIT_DEFAULT,
            });
            Some(schema)
        }
    }
}

/// The generic `module_author` operations: argument name, API method.
const MODULE_OPERATIONS: &[(&str, &str)] = &[
    ("attach", "module.attach"),
    ("discover", "module.discover"),
    ("nodeSchema", "module.nodeSchema"),
    ("createDraft", "module.createDraft"),
    ("transformDraft", "module.transformDraft"),
    ("readDraft", "module.readDraft"),
    ("validateDraft", "module.validateDraft"),
    ("shareDraft", "module.shareDraft"),
    ("copyDraft", "module.copyDraft"),
    ("preparePublish", "module.preparePublish"),
    ("commitPublish", "module.commitPublish"),
    ("publish", "module.publish"),
    ("operation", "module.operation"),
    ("cancel", "module.cancel"),
    ("revokeTask", "module.revokeTask"),
    ("readPublished", "module.readPublished"),
    ("ingestResource", "module.ingestResource"),
    ("buildPackage", "module.buildPackage"),
    ("openPackage", "module.openPackage"),
    ("prepareDelivery", "module.prepareDelivery"),
    ("deliver", "module.deliver"),
];

/// The arguments of every operation, for `nodeSchema` of kind `operations`.
fn module_operations() -> &'static Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    let elsewhere = [
        (
            "Definition",
            "A definition; nodeSchema of kind `definition` has its schema.",
        ),
        (
            "EditOp",
            "One edit; nodeSchema of kind `editOps` has its schema.",
        ),
    ];
    ALL.get_or_init(|| Schemas::generate().operations(MODULE_OPERATIONS, &elsewhere))
}

/// Refuse arguments the operation does not take, which may be optional ones
/// spelt wrong, and arguments it lacks, all of them at once.
fn check_module_arguments(operation: &str, given: &Value) -> Result<(), ApiError> {
    let all = module_operations();
    let own = &all["operations"][operation];
    let names = |fields: &Value, most: usize, unless: &Value| {
        let names = fields.as_object().into_iter().flatten();
        let names = names.filter(|(name, _)| unless.get(name.as_str()).is_none());
        // A name that is not known may be of any length.
        let names =
            names.map(|(name, _)| format!("`{}`", name.chars().take(64).collect::<String>()));
        names.take(most).collect::<Vec<_>>().join(", ")
    };
    let mut wrong = Vec::new();
    // Nearly every operation takes the handle, so one too many is let by.
    let mut taken = own["properties"].clone();
    taken["handle"] = json!({});
    let unknown = names(given, 8, &taken);
    if !unknown.is_empty() {
        let mut known = names(&own["properties"], usize::MAX, &Value::Null);
        if known.is_empty() {
            known = "no arguments".to_owned();
        }
        wrong.push(format!(
            "`{operation}` takes no {unknown}; it takes {known}"
        ));
    }
    let mut out = Vec::new();
    lacking(own, &all["$defs"], given, "", &mut out);
    if !out.is_empty() {
        wrong.push(format!("`{operation}` lacks {}", out.join(", ")));
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(ApiError::invalid(format!(
        "invalid arguments: {}; nodeSchema of kind `operations` has the type of each",
        wrong.join("; ")
    )))
}

/// Adds to `out` each name `schema` requires and `given` has not, with what
/// it is; one inside an argument that is given goes by its path.
fn lacking(schema: &Value, defs: &Value, given: &Value, at: &str, out: &mut Vec<String>) {
    let reference = schema["$ref"]
        .as_str()
        .and_then(|name| name.strip_prefix("#/$defs/"));
    let schema = reference.map_or(schema, |name| &defs[name]);
    let Some(given) = given.as_object() else {
        return;
    };
    let required = schema["required"].as_array().into_iter().flatten();
    for name in required.filter_map(Value::as_str) {
        let (field, path) = (&schema["properties"][name], format!("{at}{name}"));
        match given.get(name) {
            Some(value) => lacking(field, defs, value, &format!("{path}."), out),
            None => {
                let what = first_sentence(field["description"].as_str().unwrap_or_default());
                out.push(format!("`{path}` ({})", what.trim_end_matches('.')));
            }
        }
    }
}

/// The JSON types a value of `schema` may have: more than one where it has
/// forms of different types. That it may be left out is not one of them.
fn types_of<'a>(schema: &'a Value, defs: &'a Value) -> Vec<&'a str> {
    let reference = schema["$ref"].as_str();
    if let Some(name) = reference.and_then(|name| name.strip_prefix("#/$defs/")) {
        return types_of(&defs[name], defs);
    }
    let forms = schema["oneOf"].as_array().or(schema["anyOf"].as_array());
    let mut types: Vec<&str> = match forms {
        Some(forms) => forms.iter().flat_map(|form| types_of(form, defs)).collect(),
        None => match &schema["type"] {
            Value::Array(any) => any.iter().filter_map(Value::as_str).collect(),
            one => one.as_str().into_iter().collect(),
        },
    };
    types.retain(|name| *name != "null");
    types.sort_unstable();
    types.dedup();
    types
}

/// Kept to a bare index of every argument any operation takes: which takes
/// what is the API's own, told by `nodeSchema` and checked on every call.
fn module_author_input() -> Value {
    let mut named = json!({
        "operation": {
            "type": "string",
            "enum": MODULE_OPERATIONS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        },
    });
    let all = module_operations();
    let operations = all["operations"].as_object().into_iter().flatten();
    for (name, of) in
        operations.flat_map(|(_, own)| own["properties"].as_object().into_iter().flatten())
    {
        named[name] = match types_of(of, &all["$defs"])[..] {
            [] => json!({}),
            [one] => json!({ "type": one }),
            ref any => json!({ "type": any }),
        };
    }
    named["kind"]["description"] = json!("A kind, `definition`, `editOps` or `operations`.");
    json!({ "type": "object", "properties": named, "required": ["operation"] })
}

/// One generic module operation over the backend. No argument may name
/// a principal: identity comes from the authenticated transport.
fn module_author(arguments: Value, backend: &mut dyn Backend) -> Result<Outcome, ApiError> {
    let Value::Object(mut fields) = arguments else {
        return Err(ApiError::invalid("the arguments are an object"));
    };
    for claimed in ["principal", "actorId", "actor"] {
        if fields.contains_key(claimed) {
            return Err(ApiError::invalid(format!(
                "unknown field `{claimed}`: a caller cannot name its own principal; identity comes from the authenticated transport"
            )));
        }
    }
    let operation = fields
        .remove("operation")
        .and_then(|value| value.as_str().map(str::to_owned))
        .ok_or_else(|| ApiError::invalid("`operation` names the step, as in `attach`"))?;
    let Some((_, method)) = MODULE_OPERATIONS
        .iter()
        .find(|(name, _)| *name == operation.as_str())
    else {
        let names: Vec<String> = MODULE_OPERATIONS
            .iter()
            .map(|(name, _)| format!("`{name}`"))
            .collect();
        return Err(ApiError::invalid(format!(
            "there is no module operation `{operation}`: use one of {}",
            names.join(", ")
        )));
    };
    let given = Value::Object(fields);
    check_module_arguments(&operation, &given)?;
    if *method == "module.nodeSchema" && given["kind"] == "operations" {
        return Ok(Outcome::json(json!(module_operations().to_string())));
    }
    let asked = request(method, given).map_err(|error| {
        // A definition that cannot be decoded leads with its code, wherever
        // it is found.
        let rest = error.message.strip_prefix("invalid arguments: ");
        match rest.filter(|rest| rest.starts_with("invalidDefinition: ")) {
            Some(rest) => ApiError::invalid(rest),
            None => error,
        }
    })?;
    match backend.call(asked) {
        Ok(result) => Ok(Outcome::json(result)),
        Err(error) if error.message.starts_with("unknown variant `module.") => {
            Err(ApiError::invalid(
                "the Concat window this server goes through is an older build that cannot author modules (it does not know module.attach): update Concat",
            ))
        }
        Err(error) => Err(error),
    }
}

/// The M0 authority operations this index names, with one line each.
const AUTHORITY_OPERATIONS: &[(&str, &str)] = &[
    (
        "attach",
        "Bind an authenticated principal to the live document; the transport decides who.",
    ),
    (
        "read",
        "Return only the clips the handle may reach, never a whole editor view.",
    ),
    (
        "prepare",
        "Stage the strict command subset against an immutable snapshot; mint a bound handle.",
    ),
    (
        "submit",
        "Revalidate epoch, base, grant, task and the complete diff; install atomically.",
    ),
    ("operation", "Read one own-operation's minimal receipt."),
    (
        "cancel",
        "Cancel one operation, or reserve a tombstone before admission.",
    ),
    (
        "revoke",
        "Revoke a task authorization; committed operations stay committed.",
    ),
    (
        "undo",
        "Undo one top receipt as its own operation identity.",
    ),
    (
        "grant",
        "Owner-only: give a principal a scope, including delivery entries.",
    ),
    (
        "grant_task",
        "Owner-only: register a bounded task authorization.",
    ),
];

/// The one argument: an optional operation name. No principal.
fn authority_index_input() -> Value {
    json!({
        "type": "object",
        "properties": {
            "operation": {
                "type": "string",
                "enum": AUTHORITY_OPERATIONS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
                "description": "One operation to explain; leave it out for the index.",
            },
        },
        "additionalProperties": false,
    })
}

/// The index, or one operation's fields and refusals.
fn authority_index(arguments: &Value) -> Result<Outcome, ApiError> {
    let fields = arguments
        .as_object()
        .ok_or_else(|| ApiError::invalid("the arguments are an object"))?;
    if let Some(unknown) = fields.keys().find(|key| *key != "operation") {
        return Err(ApiError::invalid(format!(
            "unknown field `{unknown}`: a caller cannot name its own principal; identity comes from the authenticated transport"
        )));
    }
    let Some(operation) = fields.get("operation").filter(|value| !value.is_null()) else {
        let operations: Vec<Value> = AUTHORITY_OPERATIONS
            .iter()
            .map(|(name, summary)| json!({ "name": name, "summary": summary }))
            .collect();
        return Ok(Outcome::json(json!({
            "operations": operations,
            "identity": "the transport authenticates the principal; no argument can set it",
            "availability": "document.* calls are not served over MCP in this build; the engine contract is indexed here",
        })));
    };
    let operation = operation
        .as_str()
        .ok_or_else(|| ApiError::invalid("`operation` is a string"))?;
    let (name, summary) = AUTHORITY_OPERATIONS
        .iter()
        .find(|(name, _)| *name == operation)
        .copied()
        .ok_or_else(|| {
            let names: Vec<String> = AUTHORITY_OPERATIONS
                .iter()
                .map(|(name, _)| format!("`{name}`"))
                .collect();
            ApiError::invalid(format!(
                "there is no authority operation `{operation}`: use one of {}",
                names.join(", ")
            ))
        })?;
    let (request, reply, refusals): (&[&str], &[&str], &[&str]) = match name {
        "attach" => (
            &["principal"],
            &["authority", "epoch", "principal", "scope"],
            &["unauthorized"],
        ),
        "read" => (
            &["documentHandle"],
            &["authority", "epoch", "revision", "clips"],
            &["unauthorized", "wrongEpoch"],
        ),
        "prepare" => (
            &[
                "documentHandle",
                "sessionEpoch",
                "baseRevision",
                "operationId",
                "intent",
                "payloadDigest",
            ],
            &["prepared", "baseRevision", "digest", "diff"],
            &[
                "unauthorized",
                "wrongEpoch",
                "revisionConflict",
                "scopeViolation",
                "payloadMismatch",
                "taskRevoked",
                "cancelled",
                "resourceLimit",
            ],
        ),
        "submit" => (
            &[
                "documentHandle",
                "sessionEpoch",
                "baseRevision",
                "operationId",
                "intent",
                "payloadDigest",
                "preparedHandle",
            ],
            &["operationId", "digest", "status", "revision", "history"],
            &[
                "unauthorized",
                "wrongEpoch",
                "revisionConflict",
                "scopeViolation",
                "payloadMismatch",
                "operationConflict",
                "taskRevoked",
                "cancelled",
                "dependenciesMissing",
                "resourceLimit",
                "unknownPrepared",
            ],
        ),
        "operation" => (
            &["documentHandle", "operationId"],
            &["operationId", "digest", "status", "revision", "history"],
            &["unauthorized", "wrongEpoch"],
        ),
        "cancel" => (
            &["documentHandle", "operationId"],
            &["operationId", "status"],
            &["unauthorized", "alreadyCommitted", "resourceLimit"],
        ),
        "revoke" => (
            &["documentHandle", "taskId"],
            &["committed"],
            &["unauthorized", "taskNotFound"],
        ),
        "undo" => (
            &["documentHandle", "targetReceipt", "operationId"],
            &["operationId", "digest", "status", "revision", "history"],
            &[
                "unauthorized",
                "undoConflict",
                "scopeViolation",
                "resourceLimit",
            ],
        ),
        "grant" => (
            &["documentHandle", "principal", "scope"],
            &[],
            &["unauthorized", "resourceLimit"],
        ),
        "grant_task" => (
            &["documentHandle", "taskId"],
            &[],
            &["unauthorized", "resourceLimit"],
        ),
        _ => (&[], &[], &[]),
    };
    Ok(Outcome::json(json!({
        "operation": name,
        "summary": summary,
        "request": { "fields": request },
        "reply": { "fields": reply },
        "refusals": refusals,
    })))
}
/// `edit_schema`'s answer: the schema of the command its `op` names.
fn edit_schema(arguments: &Value) -> Result<Outcome, ApiError> {
    let op = arguments
        .get("op")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::invalid("`op` names the edit command"))?;
    let schemas = Schemas::generate();
    schemas
        .command_fields(op)
        .map(Outcome::json)
        .ok_or_else(|| {
            let ops: Vec<String> = schemas.ops().iter().map(|op| format!("`{op}`")).collect();
            ApiError::invalid(format!(
                "there is no edit command `{op}`: edit_apply's `command.op` is one of {}",
                ops.join(", ")
            ))
        })
}

/// An `edit_apply` refusal of a command it could not read, with where
/// that command's fields are: `edit_schema` by the command's `op` - the
/// innermost one of a batch that fails - when the API has that command,
/// and in general words when it does not or none is named. A refusal of
/// anything beside the command is left as it is.
fn where_fields_are(mut error: ApiError, arguments: &Value) -> ApiError {
    let command = arguments.get("command").unwrap_or(&Value::Null);
    let Some(op) = unreadable(command) else {
        return error;
    };
    let known = op.filter(|op| Schemas::generate().command_fields(op).is_some());
    let hint = match known {
        Some(op) => format!("call edit_schema {{\"op\":\"{op}\"}} for its fields"),
        None => "call edit_schema {\"op\":\"<op>\"} with an op from edit_apply's `command.op` for its fields".to_owned(),
    };
    error.message = format!("{}; {hint}", error.message);
    error
}

/// `None` when `command` reads as an edit command; otherwise the `op` of
/// the one that does not - inside a batch, the innermost - if it has one.
fn unreadable(command: &Value) -> Option<Option<&str>> {
    if request("edit.apply", json!({ "path": "", "command": command })).is_ok() {
        return None;
    }
    let op = command.get("op").and_then(Value::as_str);
    let inner = command
        .get("commands")
        .and_then(Value::as_array)
        .filter(|_| op == Some("batch"))
        .and_then(|commands| commands.iter().find_map(unreadable));
    Some(inner.unwrap_or(op))
}

/// A request from a method's arguments.
fn request(method: &str, mut arguments: Value) -> Result<Request, ApiError> {
    let Some(fields) = arguments.as_object_mut() else {
        return Err(ApiError::invalid("the arguments are an object"));
    };
    fields.insert("method".to_owned(), json!(method));
    serde_json::from_value(arguments)
        .map_err(|error| ApiError::invalid(format!("invalid arguments: {error}")))
}

/// `edit.apply` of one command, from the command's arguments and the
/// project's `path` beside them.
fn edit(op: &str, mut arguments: Value) -> Result<Request, ApiError> {
    let Some(fields) = arguments.as_object_mut() else {
        return Err(ApiError::invalid("the arguments are an object"));
    };
    let path = fields
        .remove("path")
        .ok_or_else(|| ApiError::invalid("invalid arguments: missing field `path`"))?;
    fields.insert("op".to_owned(), json!(op));
    request("edit.apply", json!({ "path": path, "command": arguments }))
}

/// `project.setVideo` replaces the whole frame settings, so the canvas
/// colour and colour space an agent left out of `project_set_video` would
/// fall back to black and SDR (concat-egy.13). They keep the active
/// timeline's instead.
fn keep_look(backend: &mut dyn Backend, mut arguments: Value) -> Result<Value, ApiError> {
    const KEPT: [&str; 2] = ["canvas", "colorSpace"];
    let Some(video) = arguments["video"].as_object() else {
        return Ok(arguments);
    };
    if KEPT.iter().all(|key| video.contains_key(*key)) {
        return Ok(arguments);
    }
    let view = backend.call(request(
        "project.get",
        json!({ "path": arguments["path"] }),
    )?)?;
    let project = &view["project"];
    let active = project["activeTimelineId"].as_str().unwrap_or_default();
    let Some(current) = project["timelines"]
        .as_array()
        .and_then(|timelines| timelines.iter().find(|timeline| timeline["id"] == active))
        .and_then(|timeline| timeline["video"].as_object())
        .cloned()
    else {
        return Ok(arguments);
    };
    if let Some(video) = arguments["video"].as_object_mut() {
        for key in KEPT {
            if let (false, Some(value)) = (video.contains_key(key), current.get(key)) {
                video.insert(key.to_owned(), value.clone());
            }
        }
    }
    Ok(arguments)
}

fn run(tool: &Tool, arguments: Value, context: Context<'_>) -> Result<Outcome, ApiError> {
    let backend = context.backend;
    match tool.action {
        Action::Method {
            method: "edit.apply",
            reply,
        } => {
            let edit = request("edit.apply", arguments.clone())
                .map_err(|error| where_fields_are(error, &arguments))?;
            let result = backend.call(edit)?;
            Ok(Outcome::json(match reply {
                Reply::Raw => result,
                Reply::Summary => summary::view(&result),
            }))
        }
        Action::Method { method, reply } => {
            if method == "export.list" && !backend.serves(EXPORT_QUEUE)? {
                return Err(too_old("export_list"));
            }
            if method == "timeline.mapSourceTime" && !backend.serves(SOURCE_TIME)? {
                return Err(no_source_time(tool.name));
            }
            if method == "media.frames" {
                return media_frames(backend, request(method, arguments)?);
            }
            let arguments = if method == "project.setVideo" {
                keep_look(backend, arguments)?
            } else {
                arguments
            };
            let result = backend.call(request(method, arguments)?)?;
            Ok(Outcome::json(match reply {
                Reply::Raw => result,
                Reply::Summary => summary::view(&result),
            }))
        }
        Action::Command { op } => {
            let result = backend.call(edit(op, arguments)?)?;
            Ok(Outcome::json(summary::view(&result)))
        }
        Action::Version => {
            let mut result = backend.call(request("version", arguments)?)?;
            result["mcp"] = backend.describe();
            Ok(Outcome::json(result))
        }
        Action::TimelineRead => {
            let result = backend.call(request("project.get", arguments)?)?;
            Ok(Outcome::json(summary::view(&result)))
        }
        Action::Captions => {
            let batch = captions(arguments, backend)?;
            let result = backend.call(batch)?;
            Ok(Outcome::json(summary::view(&result)))
        }
        Action::ExportWait => export_wait(arguments, backend, context.cancelled, context.progress),
        Action::ExportStart => {
            if backend.serves(EXPORT_QUEUE)? {
                return Ok(Outcome::json(backend.call(export_start(arguments)?)?));
            }
            // An older window: what the agent asked for by name it cannot
            // do, and is told so; what was only this server's default is
            // left off, and the export runs as that window runs one.
            if let Some(field) = ["timelineId", "queue", "release"]
                .into_iter()
                .find(|field| arguments.get(*field).is_some_and(|value| !value.is_null()))
            {
                return Err(too_old(field));
            }
            let mut result = backend.call(request("export.run", arguments)?)?;
            result["note"] = json!(
                "this Concat window is an older build: the export was not queued (a busy exporter refuses it) and the project was not released"
            );
            Ok(Outcome::json(result))
        }
        Action::ExportQueue => {
            if !backend.serves(EXPORT_QUEUE)? {
                return Err(too_old("export_queue"));
            }
            Ok(Outcome::json(backend.call(export_queue(arguments)?)?))
        }
        Action::PreviewFrame => preview(arguments, backend),
        Action::Mask => {
            let result = backend.call(mask(arguments)?)?;
            Ok(Outcome::json(summary::view(&result)))
        }
        Action::Transcription { method } => {
            transcribing(backend)?;
            Ok(Outcome::json(backend.call(request(method, arguments)?)?))
        }
        Action::TranscriptionStart => {
            transcribing(backend)?;
            transcription_start(arguments, backend, context.cancelled, context.progress)
        }
        Action::TranscriptionWait => {
            transcribing(backend)?;
            transcription_wait(arguments, backend, context.cancelled, context.progress)
        }
        Action::JevStatus => {
            if !backend.serves(crate::backend::JEV)? {
                return Err(ApiError::invalid(format!(
                    "the Concat window this server goes through is an older build that does not know Jev (its version lacks \"{}\"): update Concat",
                    crate::backend::JEV
                )));
            }
            Ok(Outcome::json(
                backend.call(request("jev.status", arguments)?)?,
            ))
        }
        Action::EditSchema => edit_schema(&arguments),
        Action::AuthorityIndex => authority_index(&arguments),
        Action::ModuleAuthor => module_author(arguments, backend),
        Action::Ocr => ocr_redaction(arguments, backend, context.cancelled, context.progress),
        Action::MaskTrack => mask_track(arguments, backend, context.cancelled, context.progress),
    }
}

/// `clip_mask`: a clip patch with only its mask.
fn mask(mut arguments: Value) -> Result<Request, ApiError> {
    let invalid = |why: &str| ApiError::invalid(format!("invalid arguments: {why}"));
    let fields = arguments
        .as_object_mut()
        .ok_or_else(|| invalid("the arguments are an object"))?;
    let path = fields
        .remove("path")
        .ok_or_else(|| invalid("missing field `path`"))?;
    let clip = fields
        .remove("clipId")
        .ok_or_else(|| invalid("missing field `clipId`"))?;
    let mask = fields
        .remove("mask")
        .ok_or_else(|| invalid("missing field `mask`"))?;
    if let Some(unknown) = fields.keys().next() {
        return Err(invalid(&format!("unknown field `{unknown}`")));
    }
    edit(
        "updateClip",
        json!({ "path": path, "clipId": clip, "patch": { "mask": mask } }),
    )
}

/// `captions_add`: one batch of titles. Captions timed in source seconds
/// are first placed where the active timeline plays them, asked of
/// `backend` in parts of at most [`concat_api::MAX_SOURCE_TIMES`]; one
/// that plays nowhere refuses the lot before anything is applied. A call
/// in timeline seconds only asks the backend nothing here.
fn captions(arguments: Value, backend: &mut dyn Backend) -> Result<Request, ApiError> {
    let asked = crate::captions::read(arguments)?;
    let sources = asked.source_times();
    let mut hits = Vec::with_capacity(sources.len());
    if !sources.is_empty() {
        if !backend.serves(SOURCE_TIME)? {
            return Err(no_source_time("captions_add"));
        }
        for part in sources.chunks(concat_api::MAX_SOURCE_TIMES) {
            let map = request(
                "timeline.mapSourceTime",
                json!({ "path": asked.path, "mediaId": asked.media_id, "sourceTimes": part }),
            )?;
            hits.extend(crate::captions::hits_of(backend.call(map)?)?);
        }
    }
    let spans = asked.place(&hits)?;
    request("edit.apply", asked.batch(&spans))
}

/// `export_wait`: the job's status once it has ended, or when the time is
/// up, with progress reported on the way.
fn export_wait(
    mut arguments: Value,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let timeout = match arguments
        .as_object_mut()
        .and_then(|fields| fields.remove("timeoutSeconds"))
    {
        None | Some(Value::Null) => WAIT_DEFAULT,
        Some(value) => value
            .as_f64()
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .ok_or_else(|| {
                ApiError::invalid("invalid arguments: `timeoutSeconds` is a number of seconds")
            })?
            .min(WAIT_LONGEST),
    };
    let status = request("export.status", arguments)?;
    let until = Instant::now() + Duration::from_secs_f64(timeout);
    let mut reported = -1.0_f64;
    loop {
        let mut current = backend.call(status.clone())?;
        let queued = current["state"] == "queued";
        let running = queued || current["state"] == "running";
        if let Some(progress) = progress {
            let stage = current["stage"].as_str().unwrap_or_default();
            let place = stage_place(stage) as f64;
            let fraction = current["fraction"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
            let overall = if queued {
                0.0
            } else if running {
                ((place + fraction) / STAGES as f64 * 100.0).min(99.9)
            } else {
                100.0
            };
            // A progress value must rise; a stage that starts over at 0
            // says nothing new until it passes where the last one was.
            if overall > reported {
                reported = overall;
                let frames = match (current["frame"].as_i64(), current["total"].as_i64()) {
                    (Some(frame), Some(total)) if total > 0 => format!(" {frame}/{total}"),
                    _ => String::new(),
                };
                let state = current["state"].as_str().unwrap_or_default();
                progress(
                    (overall * 10.0).round() / 10.0,
                    100.0,
                    format!("{state} {stage}{frames}").trim().to_owned(),
                );
            }
        }
        if !running {
            return Ok(Outcome::json(current));
        }
        if cancelled.load(Ordering::Relaxed) {
            return Err(ApiError::new(
                ErrorCode::Cancelled,
                "stopped waiting; the export goes on",
            ));
        }
        if Instant::now() >= until {
            current["note"] = json!(if queued {
                "still queued behind other exports: call export_wait again, or export_status"
            } else {
                "still running: call export_wait again, or export_status"
            });
            return Ok(Outcome::json(current));
        }
        std::thread::sleep(POLL);
    }
}

/// `preview_frame`: the picture as an image, or the file written.
fn preview(mut arguments: Value, backend: &mut dyn Backend) -> Result<Outcome, ApiError> {
    let wants_file = arguments
        .get("output")
        .is_some_and(|output| !output.is_null());
    let sized = ["width", "height"]
        .iter()
        .all(|key| arguments.get(*key).is_some_and(|value| !value.is_null()));
    if !wants_file && !sized {
        // The timeline's own frame, fitted within PREVIEW_SIDE.
        let path = arguments.get("path").cloned().unwrap_or(Value::Null);
        let view = backend.call(request("project.get", json!({ "path": path }))?)?;
        let width = view
            .pointer("/settings/width")
            .and_then(Value::as_f64)
            .unwrap_or(1920.0);
        let height = view
            .pointer("/settings/height")
            .and_then(Value::as_f64)
            .unwrap_or(1080.0);
        let scale = (PREVIEW_SIDE / width.max(height)).min(1.0);
        if let Some(fields) = arguments.as_object_mut() {
            fields.insert(
                "width".to_owned(),
                json!(((width * scale).round() as u32).max(1)),
            );
            fields.insert(
                "height".to_owned(),
                json!(((height * scale).round() as u32).max(1)),
            );
        }
    }
    let time = arguments.get("time").cloned().unwrap_or(Value::Null);
    let result = backend.call(request("preview.frame", arguments)?)?;
    let Some(png) = result.get("png").and_then(Value::as_str) else {
        return Ok(Outcome::json(result));
    };
    Ok(Outcome {
        content: vec![
            json!({ "type": "image", "data": png, "mimeType": "image/png" }),
            json!({
                "type": "text",
                "text": format!("The frame at {time} s, {}×{}.", result["width"], result["height"]),
            }),
        ],
        structured: Some(
            json!({ "width": result["width"], "height": result["height"], "time": time }),
        ),
        is_error: false,
    })
}

/// Refuses a transcription tool, before its request is sent, when the
/// Concat behind this server does not transcribe - an older window, or a
/// server built without a transcriber - and says how to get one that
/// does.
fn transcribing(backend: &mut dyn Backend) -> Result<(), ApiError> {
    if backend.serves(TRANSCRIPTION)? {
        return Ok(());
    }
    let how = if backend.describe()["mode"] == "window" {
        "the Concat window this server goes through is an older build: update Concat"
    } else {
        "this MCP server was built without a transcriber: use the one inside the Concat app, `concat --mcp headless`"
    };
    Err(ApiError::invalid(format!(
        "this Concat cannot transcribe (its version lacks \"{TRANSCRIPTION}\"): {how}"
    )))
}

/// `timeoutSeconds`, taken out of `arguments`: how long a wait lasts,
/// [`WAIT_DEFAULT`] when absent and [`WAIT_LONGEST`] at most.
fn timeout_seconds(arguments: &mut Value) -> Result<f64, ApiError> {
    match arguments
        .as_object_mut()
        .and_then(|fields| fields.remove("timeoutSeconds"))
    {
        None | Some(Value::Null) => Ok(WAIT_DEFAULT),
        Some(value) => value
            .as_f64()
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .map(|seconds| seconds.min(WAIT_LONGEST))
            .ok_or_else(|| {
                ApiError::invalid("invalid arguments: `timeoutSeconds` is a number of seconds")
            }),
    }
}

/// `transcription_start`: the job begun, then waited for as
/// `transcription_wait` waits, so a short recording comes back in one
/// call.
fn transcription_start(
    mut arguments: Value,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let timeout = timeout_seconds(&mut arguments)?;
    let started = backend.call(request("transcription.start", arguments)?)?;
    let status = request("transcription.status", json!({ "job": started["job"] }))?;
    wait_for_transcription(&status, timeout, backend, cancelled, progress)
}

/// `transcription_wait`: the job's status, with the page from `from`.
fn transcription_wait(
    mut arguments: Value,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let timeout = timeout_seconds(&mut arguments)?;
    let status = request("transcription.status", arguments)?;
    wait_for_transcription(&status, timeout, backend, cancelled, progress)
}

/// Asks `status` until the job has ended or `timeout` seconds have
/// passed, reporting progress on the way; the last answer, with a note
/// when the job goes on. Both modes poll: neither hears the API's events.
fn wait_for_transcription(
    status: &Request,
    timeout: f64,
    backend: &mut dyn Backend,
    cancelled: &AtomicBool,
    progress: Option<&dyn Fn(f64, f64, String)>,
) -> Result<Outcome, ApiError> {
    let until = Instant::now() + Duration::from_secs_f64(timeout);
    let mut reported = -1.0_f64;
    loop {
        let mut current = backend.call(status.clone())?;
        let fetching = current["state"] == "fetching";
        let running = fetching || current["state"] == "running";
        if let Some(progress) = progress {
            let (overall, saying) = transcription_progress(&current);
            // A progress value must rise.
            if overall > reported {
                reported = overall;
                progress((overall * 10.0).round() / 10.0, 100.0, saying);
            }
        }
        if !running {
            return Ok(Outcome::json(current));
        }
        if cancelled.load(Ordering::Relaxed) {
            return Err(ApiError::new(
                ErrorCode::Cancelled,
                "stopped waiting; the transcription goes on",
            ));
        }
        if Instant::now() >= until {
            current["note"] = json!(if fetching {
                "still downloading the model: call transcription_wait again to keep waiting, or transcription_cancel to stop"
            } else {
                "still transcribing: call transcription_wait again to keep waiting, or transcription_cancel to stop"
            });
            return Ok(Outcome::json(current));
        }
        std::thread::sleep(POLL);
    }
}

/// How far a transcription is, out of 100, and what it is doing: the
/// model's download is the first half, when there is one, and the
/// transcription the second.
fn transcription_progress(status: &Value) -> (f64, String) {
    let megabytes = |bytes: f64| (bytes / 1_000_000.0).round();
    match status["state"].as_str().unwrap_or_default() {
        "fetching" => {
            let received = status["received"].as_f64().unwrap_or(0.0);
            let total = status["total"].as_f64().filter(|total| *total > 0.0);
            let share = total.map_or(0.0, |total| (received / total).clamp(0.0, 1.0));
            let size = total.map_or(String::new(), |total| format!(" of {}", megabytes(total)));
            (
                share * 50.0,
                format!("downloading the model: {}{size} MB", megabytes(received)),
            )
        }
        "running" => {
            let done = status["done"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
            let stage = status["stage"].as_str().unwrap_or("running");
            (
                (50.0 + done * 50.0).min(99.9),
                format!("{stage} {}%", (done * 100.0).round()),
            )
        }
        state => (100.0, state.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::check;

    /// Lanes are stored bottom first and the summary lists them so: an
    /// agent told "top to bottom" takes `tracks[0]` for the lane on top.
    #[test]
    fn timeline_read_says_the_lanes_go_bottom_to_top() {
        let tools = catalogue();
        let read = tools
            .iter()
            .find(|tool| tool.name == "timeline_read")
            .expect("timeline_read");
        assert!(read.description.contains("index 0 is the bottom lane"));
        assert!(
            tools
                .iter()
                .all(|tool| !tool.description.contains("top to bottom")),
            "no tool says the lanes go top to bottom"
        );
    }

    /// The alpha codecs are offered, each with the container it needs: a
    /// wrong extension is accepted and fails only when the job runs.
    #[test]
    fn export_start_names_the_alpha_codecs_and_their_files() {
        let start = catalogue()
            .into_iter()
            .find(|tool| tool.name == "export_start")
            .expect("export_start");
        for words in [
            "prores-4444",
            "vp9-alpha",
            "a .mov for `prores-4444`",
            "a .webm for `vp9-alpha`",
        ] {
            assert!(start.description.contains(words), "{words}");
        }
    }

    /// `transitionIn` still works, but the window places a transition as a
    /// clip of its own now (#621); `clip_update` says where that is.
    #[test]
    fn clip_update_points_to_the_transition_clip() {
        let update = catalogue()
            .into_iter()
            .find(|tool| tool.name == "clip_update")
            .expect("clip_update");
        assert!(update.description.contains("addTransitionClip"));
    }

    /// An agent reading the summary is told what its `linkage` means.
    #[test]
    fn timeline_read_mentions_linkage() {
        let read = catalogue()
            .into_iter()
            .find(|tool| tool.name == "timeline_read")
            .expect("timeline_read");
        assert!(read.description.contains("`timeline.linkage`"));
    }

    /// `clips_add_sequence` hands back the first clip it placed
    /// (`Command::AddClipsInSequence`), and says so.
    #[test]
    fn clips_add_sequence_says_its_id_is_the_first_clips() {
        let sequence = catalogue()
            .into_iter()
            .find(|tool| tool.name == "clips_add_sequence")
            .expect("clips_add_sequence");
        assert!(
            sequence
                .description
                .contains("`createdId` is the first clip's id")
        );
    }

    /// One call each tool may take, as an agent would write it.
    fn samples() -> Vec<(&'static str, Value)> {
        vec![
            ("concat_version", json!({})),
            ("project_list", json!({})),
            (
                "project_create",
                json!({ "location": "/tmp", "name": "Cut", "video": { "width": 1080, "height": 1920, "rateNum": 30, "rateDen": 1 } }),
            ),
            ("project_open", json!({ "path": "/tmp/Cut" })),
            ("project_save", json!({ "path": "/tmp/Cut" })),
            ("project_close", json!({ "path": "/tmp/Cut", "save": true })),
            ("timeline_read", json!({ "path": "/tmp/Cut" })),
            ("project_get", json!({ "path": "/tmp/Cut" })),
            (
                "timeline_map_source",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "sourceTimes": [12.5, 30.0], "timelineId": "tl1" }),
            ),
            (
                "project_set_video",
                json!({ "path": "/tmp/Cut", "video": { "width": 1920, "height": 1080, "rateNum": 30000, "rateDen": 1001 } }),
            ),
            ("media_probe", json!({ "path": "/tmp/a.mp4" })),
            (
                "media_import",
                json!({ "path": "/tmp/Cut", "file": "/tmp/a.mp4" }),
            ),
            (
                "edit_apply",
                json!({ "path": "/tmp/Cut", "command": { "op": "addTrack" } }),
            ),
            ("edit_undo", json!({ "path": "/tmp/Cut" })),
            ("edit_redo", json!({ "path": "/tmp/Cut" })),
            (
                "clip_add",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "trackId": "t1", "start": 2.5 }),
            ),
            (
                "clip_trim",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "edge": "end", "delta": -1.0, "ripple": true }),
            ),
            (
                "clips_split",
                json!({ "path": "/tmp/Cut", "clipIds": ["c1"], "time": 3.0 }),
            ),
            (
                "clips_move",
                json!({ "path": "/tmp/Cut", "moves": [{ "clipId": "c1", "start": 0.0, "trackId": "t2" }] }),
            ),
            (
                "clips_remove",
                json!({ "path": "/tmp/Cut", "clipIds": ["c1"], "ripple": false }),
            ),
            (
                "clip_update",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "patch": { "volume": 0.5, "crop": null, "transitionIn": { "id": "cross-fade", "duration": 0.5 }, "videoEffects": [{ "id": "concat.warm", "params": { "amount": 0.4 } }] } }),
            ),
            (
                "clip_transform",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "scale": 1.2, "rotation": 15.0 }),
            ),
            (
                "clip_speed",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "speed": 0.5 }),
            ),
            (
                "title_add",
                json!({ "path": "/tmp/Cut", "start": 1.0, "duration": 3.0, "above": true, "style": { "content": "Hello", "fontSize": 0.08, "align": "left" }, "offsetY": -0.3 }),
            ),
            (
                "title_style_words",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "start": 0, "end": 4, "patch": { "color": "#ffd400", "fontWeight": 800 } }),
            ),
            (
                "title_clear_word_styles",
                json!({ "path": "/tmp/Cut", "clipId": "c1" }),
            ),
            (
                "captions_add",
                json!({ "path": "/tmp/Cut", "captions": [{ "start": 0.0, "end": 1.5, "text": "Hi" }], "style": { "color": "#ffff00" }, "offsetY": 0.3 }),
            ),
            (
                "keyframe_set",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "property": "scale", "at": 0.0, "value": 1.0, "ease": [0.42, 0.0, 0.58, 1.0] }),
            ),
            (
                "keyframe_clear",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "property": "opacity", "at": 1.0 }),
            ),
            (
                "effect_layer_add",
                json!({ "path": "/tmp/Cut", "start": 0.0, "duration": 2.0, "effectId": "concat.warm", "name": "Warm", "trackId": null }),
            ),
            (
                "effect_key_set",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "entry": 0, "key": "amount", "at": 0.5, "value": 0.8 }),
            ),
            ("track_add", json!({ "path": "/tmp/Cut", "bottom": false })),
            (
                "clips_add_sequence",
                json!({ "path": "/tmp/Cut", "mediaIds": ["m1", "m2"], "start": 0.0 }),
            ),
            (
                "clip_mask",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "mask": { "shape": "heart", "width": 0.5, "feather": 0.1, "invert": true } }),
            ),
            (
                "clip_stabilize",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "stabilize": { "smoothness": 0.7, "maxZoom": 1.2, "tripod": false } }),
            ),
            (
                "clip_frame",
                json!({ "path": "/tmp/Cut", "clipId": "c1", "framing": "fill" }),
            ),
            (
                "timeline_background",
                json!({ "path": "/tmp/Cut", "timelineId": "tl1", "background": { "kind": "blur", "amount": 0.5 } }),
            ),
            (
                "timeline_linkage",
                json!({ "path": "/tmp/Cut", "timelineId": "tl1", "on": false }),
            ),
            ("effects_list", json!({ "kind": "transition" })),
            ("template_list", json!({})),
            (
                "template_instantiate",
                json!({ "template": "/t", "location": "/tmp", "name": "From", "fills": [{ "mediaId": "m1", "file": "/tmp/a.mp4" }] }),
            ),
            (
                "export_start",
                json!({ "path": "/tmp/Cut", "output": "/tmp/cut.mp4", "crf": 23, "codec": "h264", "timelineId": "tl2" }),
            ),
            (
                "export_queue",
                json!({ "path": "/tmp/Cut", "jobs": [
                    { "output": "/tmp/ep1.mp4", "timelineId": "tl1" },
                    { "output": "/tmp/ep2.mp4", "timelineId": "tl2", "preset": "fast" },
                ] }),
            ),
            ("export_status", json!({ "job": "j1" })),
            ("export_list", json!({})),
            ("export_wait", json!({ "job": "j1", "timeoutSeconds": 5 })),
            ("export_cancel", json!({ "job": "j1" })),
            (
                "preview_frame",
                json!({ "path": "/tmp/Cut", "time": 1.5, "width": 320, "height": 180 }),
            ),
            ("transcription_models", json!({})),
            (
                "transcription_start",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "audioStream": 1, "sourceStart": 600.0, "duration": 300.0, "model": "tiny", "language": "zh", "timeoutSeconds": 30 }),
            ),
            (
                "transcription_wait",
                json!({ "job": "t1", "from": 80, "timeoutSeconds": 5 }),
            ),
            ("transcription_cancel", json!({ "job": "t1" })),
            ("jev_status", json!({})),
            ("edit_schema", json!({ "op": "updateClip" })),
            (
                "marker_add",
                json!({ "path": "/tmp/Cut", "time": 65.4, "label": "法則 01", "kind": "chapter", "timelineId": "tl1" }),
            ),
            (
                "timeline_chapters",
                json!({ "path": "/tmp/Cut", "timelineId": "tl1" }),
            ),
            (
                "media_frames",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "every": 2.0, "start": 60.0, "end": 120.0, "size": 1280, "format": "png", "from": 30, "limit": 50 }),
            ),
            (
                "ocr_redaction",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "rules": [{"id": "pinned", "keywords": ["已釘選", "已钉选"], "minScore": 0.05, "region": {"left": -150, "top": -100, "right": 300, "bottom": "frame"}}], "start": 60.0, "end": 360.0, "every": 0.5, "iou": 0.3, "bridge": 2.0, "timeoutSeconds": 0 }),
            ),
            (
                "mask_track",
                json!({ "path": "/tmp/Cut", "mediaId": "m1", "seedRect": {"x0": 60.0, "y0": 50.0, "x1": 180.0, "y1": 130.0}, "space": "media-source", "unit": "px", "start": 0.0, "end": 1.0, "every": 0.033333, "timeoutSeconds": 0 }),
            ),
            ("document_authority", json!({ "operation": "submit" })),
            ("module_author", json!({ "operation": "attach" })),
        ]
    }

    /// A window whose OCR job runs for two status calls, then finishes;
    /// it remembers the methods it was sent.
    struct Reading {
        sent: Vec<String>,
        statuses: u32,
        serves: bool,
    }

    impl Backend for Reading {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            let written = serde_json::to_value(&request).expect("writes");
            self.sent
                .push(written["method"].as_str().unwrap_or_default().to_owned());
            match written["method"].as_str() {
                Some("ocr.start") => Ok(json!({ "job": "o1" })),
                Some("ocr.cancel") => Ok(json!({ "job": "o1", "state": "cancelled" })),
                _ => {
                    assert_eq!(written["job"], json!("o1"), "{written}");
                    self.statuses += 1;
                    let state = if self.statuses < 3 {
                        "running"
                    } else {
                        "finished"
                    };
                    Ok(json!({ "job": "o1", "state": state, "done": 0.5, "spans": [] }))
                }
            }
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }

        fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
            Ok(self.serves && capability == crate::backend::OCR_REDACTION)
        }
    }

    fn call_reading(backend: &mut Reading, arguments: Value) -> Outcome {
        let toolbox = Toolbox::new();
        let cancelled = AtomicBool::new(false);
        toolbox
            .call(
                "ocr_redaction",
                arguments,
                Context {
                    backend,
                    cancelled: &cancelled,
                    progress: None,
                },
            )
            .expect("a tool")
    }

    #[test]
    fn ocr_redaction_starts_waits_and_cancels_through_one_tool() {
        let mut window = Reading {
            sent: Vec::new(),
            statuses: 0,
            serves: true,
        };
        let done = call_reading(
            &mut window,
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "rules": [{"id": "r", "keywords": ["已釘選"]}], "timeoutSeconds": 30 }),
        );
        assert!(!done.is_error, "{:?}", done.content);
        assert_eq!(
            done.structured.expect("structured")["state"],
            json!("finished")
        );
        assert_eq!(
            window.sent,
            vec!["ocr.start", "ocr.status", "ocr.status", "ocr.status"]
        );

        let mut window = Reading {
            sent: Vec::new(),
            statuses: 0,
            serves: true,
        };
        let waiting = call_reading(&mut window, json!({ "job": "o1", "timeoutSeconds": 0 }));
        let waiting = waiting.structured.expect("structured");
        assert_eq!(waiting["state"], json!("running"));
        assert!(
            waiting["note"]
                .as_str()
                .is_some_and(|note| note.contains("`job`")),
            "{waiting}"
        );
        assert_eq!(window.sent, vec!["ocr.status"]);

        let mut window = Reading {
            sent: Vec::new(),
            statuses: 5,
            serves: true,
        };
        call_reading(&mut window, json!({ "job": "o1", "cancel": true }));
        assert_eq!(window.sent, vec!["ocr.cancel", "ocr.status"]);
    }

    #[test]
    fn ocr_redaction_is_not_asked_of_a_window_without_the_capability() {
        let mut window = Reading {
            sent: Vec::new(),
            statuses: 0,
            serves: false,
        };
        let outcome = call_reading(
            &mut window,
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "rules": [] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(
            message.contains("\"ocr-redaction\"") && message.contains("update Concat"),
            "{message}"
        );
        assert!(window.sent.is_empty(), "{:?}", window.sent);
    }

    /// A window that lists the capability but has never heard of `ocr.start`.
    struct Unheard;

    impl Backend for Unheard {
        fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
            Err(ApiError::invalid(
                "unknown variant `ocr.start`, expected one of `version`, `project.create`",
            ))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }
    }

    #[test]
    fn ocr_redaction_through_a_window_that_does_not_know_it_says_to_update() {
        let outcome = call_tool(
            &mut Unheard,
            "ocr_redaction",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "rules": [{"id": "r", "keywords": ["已釘選"]}] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(message.contains("update Concat"), "{message}");
    }

    struct Tracking {
        sent: Vec<String>,
        statuses: usize,
        serves: bool,
    }

    impl Backend for Tracking {
        fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
            assert_eq!(capability, crate::backend::MASK_TRACKING);
            Ok(self.serves)
        }

        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            match request {
                Request::MaskTrackStart { .. } => {
                    self.sent.push("maskTrack.start".to_owned());
                    Ok(
                        json!({ "job": "mt1", "mediaId": "m1", "start": 0.0, "end": 1.0, "every": 0.033333, "samples": 30 }),
                    )
                }
                Request::MaskTrackStatus { .. } => {
                    self.sent.push("maskTrack.status".to_owned());
                    self.statuses += 1;
                    if self.statuses < 3 {
                        Ok(
                            json!({ "job": "mt1", "mediaId": "m1", "state": "running", "done": 0.5, "read": 15, "samples": 30, "rawSamples": 0, "simplifiedCount": 0, "keyframes": [] }),
                        )
                    } else {
                        Ok(
                            json!({ "job": "mt1", "mediaId": "m1", "state": "finished", "done": 1.0, "read": 30, "samples": 30, "rawSamples": 30, "simplifiedCount": 2, "keyframes": [] }),
                        )
                    }
                }
                Request::MaskTrackCancel { .. } => {
                    self.sent.push("maskTrack.cancel".to_owned());
                    Ok(
                        json!({ "job": "mt1", "mediaId": "m1", "state": "cancelled", "done": 0.5, "read": 15, "samples": 30, "rawSamples": 0, "simplifiedCount": 0, "keyframes": [] }),
                    )
                }
                _ => panic!("unexpected mask_track backend request"),
            }
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }
    }

    #[test]
    fn mask_track_starts_waits_and_cancels_through_one_tool() {
        let mut window = Tracking {
            sent: Vec::new(),
            statuses: 0,
            serves: true,
        };
        let done = call_tool(
            &mut window,
            "mask_track",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "seedRect": {"x0": 10.0, "y0": 10.0, "x1": 100.0, "y1": 80.0}, "timeoutSeconds": 30 }),
        );
        assert!(!done.is_error, "{:?}", done.content);
        assert_eq!(
            done.structured.expect("structured")["state"],
            json!("finished")
        );
        assert_eq!(
            window.sent,
            vec![
                "maskTrack.start",
                "maskTrack.status",
                "maskTrack.status",
                "maskTrack.status"
            ]
        );

        let mut window = Tracking {
            sent: Vec::new(),
            statuses: 0,
            serves: true,
        };
        let waiting = call_tool(
            &mut window,
            "mask_track",
            json!({ "job": "mt1", "timeoutSeconds": 0 }),
        );
        let waiting = waiting.structured.expect("structured");
        assert_eq!(waiting["state"], json!("running"));
        assert!(
            waiting["note"]
                .as_str()
                .is_some_and(|n| n.contains("`job`"))
        );
        assert_eq!(window.sent, vec!["maskTrack.status"]);

        let mut window = Tracking {
            sent: Vec::new(),
            statuses: 5,
            serves: true,
        };
        call_tool(
            &mut window,
            "mask_track",
            json!({ "job": "mt1", "cancel": true }),
        );
        assert_eq!(window.sent, vec!["maskTrack.cancel", "maskTrack.status"]);
    }

    #[test]
    // spectra-scenario: mask-tracking / Older window without mask-tracking capability
    fn mask_track_is_not_asked_of_a_window_without_the_capability() {
        let mut window = Tracking {
            sent: Vec::new(),
            statuses: 0,
            serves: false,
        };
        let outcome = call_tool(
            &mut window,
            "mask_track",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "seedRect": {"x0": 10.0, "y0": 10.0, "x1": 100.0, "y1": 80.0} }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(
            message.contains("\"mask-tracking\"") && message.contains("update Concat"),
            "{message}"
        );
        assert!(window.sent.is_empty(), "{:?}", window.sent);
    }

    struct UnheardMaskTrack;

    impl Backend for UnheardMaskTrack {
        fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
            assert_eq!(capability, crate::backend::MASK_TRACKING);
            Ok(true)
        }

        fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
            Err(ApiError::invalid(
                "unknown variant `maskTrack.start`, expected one of `version`, `project.create`",
            ))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }
    }

    #[test]
    // spectra-scenario: mask-tracking / Older window without mask-tracking capability
    fn mask_track_through_a_window_that_does_not_know_it_says_to_update() {
        let outcome = call_tool(
            &mut UnheardMaskTrack,
            "mask_track",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "seedRect": {"x0": 10.0, "y0": 10.0, "x1": 100.0, "y1": 80.0} }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(message.contains("update Concat"), "{message}");
    }

    #[test]
    // spectra-scenario: mask-tracking / Tool list stays within MCP budget
    fn mask_track_tools_list_stays_under_150000_bytes() {
        let serialized = serde_json::to_vec(&Toolbox::new().list()).expect("serialize tools/list");
        assert!(
            serialized.len() < 150_000,
            "MCP tools/list size {} bytes exceeds 150,000-byte budget",
            serialized.len()
        );
    }

    #[test]
    fn a_queued_job_offers_no_queue_or_release_of_its_own() {
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "export_queue")
            .expect("export_queue");
        let schema = &tool["inputSchema"];
        let job = &schema["properties"]["jobs"]["items"]["properties"];
        assert!(job.get("output").is_some(), "{job}");
        assert!(job.get("timelineId").is_some(), "{job}");
        assert!(
            job.get("queue").is_none() && job.get("release").is_none(),
            "{job}"
        );
        assert_eq!(schema["properties"]["release"]["default"], json!(true));
    }

    #[test]
    fn effects_list_takes_a_query() {
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "effects_list")
            .expect("effects_list");
        let properties = &tool["inputSchema"]["properties"];
        assert_eq!(
            properties["query"]["type"],
            json!(["string", "null"]),
            "{properties}"
        );
        assert!(properties.get("kind").is_some());
    }

    #[test]
    fn every_tool_has_a_schema_and_a_sample_and_names_are_unique() {
        let toolbox = Toolbox::new();
        let listed = toolbox.list();
        let samples = samples();
        assert_eq!(listed.len(), samples.len(), "a sample for every tool");
        let mut names: Vec<&str> = listed
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), listed.len(), "unique names");
        for tool in &listed {
            let name = tool["name"].as_str().expect("named");
            assert!(
                name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "{name}"
            );
            assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
            assert!(
                tool["description"]
                    .as_str()
                    .is_some_and(|text| text.len() > 40),
                "{name}"
            );
        }
    }

    /// The round trip: what each tool's schema accepts is what its Rust
    /// type reads, and what the Rust type writes the schema accepts.
    #[test]
    fn every_sample_fits_its_schema_and_reads_as_its_request() {
        let toolbox = Toolbox::new();
        for (name, sample) in samples() {
            let (tool, schema) = toolbox.find(name).unwrap_or_else(|| panic!("no {name}"));
            check(schema, &sample, schema, name).unwrap_or_else(|why| panic!("{why}"));
            let built = match tool.action {
                Action::Method { method, .. } => request(method, sample.clone()),
                Action::Command { op } => edit(op, sample.clone()),
                Action::Version => request("version", sample.clone()),
                Action::TimelineRead => request("project.get", sample.clone()),
                Action::Captions => captions(sample.clone(), &mut Untouched),
                Action::ExportWait => {
                    let mut sample = sample.clone();
                    sample
                        .as_object_mut()
                        .map(|fields| fields.remove("timeoutSeconds"));
                    request("export.status", sample)
                }
                Action::PreviewFrame => request("preview.frame", sample.clone()),
                Action::Mask => mask(sample.clone()),
                Action::ExportStart => export_start(sample.clone()),
                Action::ExportQueue => export_queue(sample.clone()),
                Action::Transcription { method } => request(method, sample.clone()),
                Action::TranscriptionStart | Action::TranscriptionWait => {
                    let mut sample = sample.clone();
                    timeout_seconds(&mut sample).expect("a timeout");
                    let method = match tool.action {
                        Action::TranscriptionStart => "transcription.start",
                        _ => "transcription.status",
                    };
                    request(method, sample)
                }
                Action::JevStatus => request("jev.status", sample.clone()),
                Action::EditSchema | Action::AuthorityIndex | Action::ModuleAuthor => continue,
                Action::Ocr => {
                    let mut sample = sample.clone();
                    timeout_seconds(&mut sample).expect("a timeout");
                    request("ocr.start", sample)
                }
                Action::MaskTrack => {
                    let mut sample = sample.clone();
                    timeout_seconds(&mut sample).expect("a timeout");
                    request("maskTrack.start", sample)
                }
            };
            let built = built.unwrap_or_else(|error| panic!("{name}: {error}"));
            // Back again: the request as the API writes it fits the API's
            // own schema for requests.
            let written = serde_json::to_value(&built).expect("writes");
            let root = concat_api::request_schema();
            check(&root, &written, &root, name).unwrap_or_else(|why| panic!("{why}"));
        }
    }

    /// A backend whose export reports the statuses it is given, in order,
    /// the last for ever.
    struct Statuses(std::collections::VecDeque<Value>);

    impl Backend for Statuses {
        fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
            let status = if self.0.len() > 1 {
                self.0.pop_front()
            } else {
                self.0.front().cloned()
            };
            Ok(status.expect("a status"))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// An export that mixes sound and muxes it reports the stages the
    /// exporter names - "rendering", "mixing audio", "muxing" - and the
    /// wait's progress climbs through them to the end.
    #[test]
    fn export_wait_progress_follows_the_stages_the_exporter_reports() {
        let running = |stage: &str, frame: i64, total: i64| {
            json!({ "state": "running", "stage": stage, "frame": frame, "total": total,
                    "fraction": if total > 0 { frame as f64 / total as f64 } else { 0.0 } })
        };
        let mut backend = Statuses(
            [
                running("rendering", 50, 100),
                running("mixing audio", 0, 100),
                running("muxing", 100, 100),
                json!({ "state": "done", "stage": "muxing", "frame": 100, "total": 100, "fraction": 1.0 }),
            ]
            .into(),
        );
        let seen = std::cell::RefCell::new(Vec::new());
        let report =
            |progress: f64, total: f64, _: String| seen.borrow_mut().push((progress, total));
        let cancelled = AtomicBool::new(false);
        let outcome = export_wait(
            json!({ "job": "j1" }),
            &mut backend,
            &cancelled,
            Some(&report),
        )
        .expect("waits");
        assert!(!outcome.is_error);
        assert_eq!(
            *seen.borrow(),
            vec![(50.0, 100.0), (60.0, 100.0), (99.9, 100.0), (100.0, 100.0)]
        );
    }

    /// `export_start` queues and releases unless told not to; `export_queue`
    /// releases unless told not to; an explicit false is kept.
    #[test]
    fn the_export_tools_queue_and_release_unless_told_not_to() {
        let wire = |request: Request| serde_json::to_value(request).expect("writes");
        let started =
            wire(export_start(json!({ "path": "/p", "output": "/o.mp4" })).expect("reads"));
        assert_eq!(
            (&started["queue"], &started["release"]),
            (&json!(true), &json!(true))
        );
        let kept = wire(
            export_start(
                json!({ "path": "/p", "output": "/o.mp4", "queue": false, "release": false }),
            )
            .expect("reads"),
        );
        assert_eq!(
            (&kept["queue"], &kept["release"]),
            (&json!(false), &json!(false))
        );
        let queued = wire(
            export_queue(json!({ "path": "/p", "jobs": [{ "output": "/o.mp4" }] })).expect("reads"),
        );
        assert_eq!(queued["release"], true);
        let kept = wire(
            export_queue(
                json!({ "path": "/p", "release": false, "jobs": [{ "output": "/o.mp4" }] }),
            )
            .expect("reads"),
        );
        assert_eq!(kept["release"], false);
        let toolbox = Toolbox::new();
        let (_, schema) = toolbox.find("export_start").expect("a tool");
        for key in ["queue", "release", "timelineId"] {
            assert!(schema["properties"].get(key).is_some(), "{key}: {schema}");
        }
        assert_eq!(schema["properties"]["queue"]["default"], true);
        assert!(
            schema["properties"]["release"]["description"]
                .as_str()
                .is_some_and(|says| says.contains("True by default here")),
            "{schema}"
        );
    }

    /// A queued job is not over, and has made no progress.
    #[test]
    fn export_wait_holds_on_through_a_queued_job() {
        let queued = json!({ "state": "queued", "stage": "queued", "frame": 0, "total": 0, "fraction": 0.0 });
        let mut backend = Statuses([queued].into());
        let seen = std::cell::RefCell::new(Vec::new());
        let report = |progress: f64, _: f64, _: String| seen.borrow_mut().push(progress);
        let cancelled = AtomicBool::new(false);
        let outcome = export_wait(
            json!({ "job": "j2", "timeoutSeconds": 0.3 }),
            &mut backend,
            &cancelled,
            Some(&report),
        )
        .expect("waits");
        let text = outcome.content[0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(text.contains("still queued"), "{text}");
        assert!(seen.borrow().iter().all(|progress| *progress == 0.0));
    }

    /// A window of an older build: it answers, but its `version` lacks
    /// `export-queue`. Remembers what it was sent.
    #[derive(Default)]
    struct OldWindow {
        sent: Vec<Value>,
    }

    impl Backend for OldWindow {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            self.sent
                .push(serde_json::to_value(&request).expect("writes"));
            Ok(json!({ "job": "j1", "path": "/p", "output": "/o.mp4" }))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }

        fn serves(&mut self, _capability: &str) -> Result<bool, ApiError> {
            Ok(false)
        }
    }

    fn call_on(backend: &mut OldWindow, name: &str, arguments: Value) -> Outcome {
        let toolbox = Toolbox::new();
        let cancelled = AtomicBool::new(false);
        toolbox
            .call(
                name,
                arguments,
                Context {
                    backend,
                    cancelled: &cancelled,
                    progress: None,
                },
            )
            .expect("a tool")
    }

    /// What an agent asks for by name an older window cannot do is
    /// refused before anything is sent; what was only the defaults is
    /// left off, and a plain export runs as that window runs one.
    #[test]
    fn an_older_window_refuses_what_it_cannot_do_and_runs_what_it_can() {
        let mut window = OldWindow::default();
        for (name, arguments) in [
            (
                "export_start",
                json!({ "path": "/p", "output": "/o.mp4", "timelineId": "tl2" }),
            ),
            (
                "export_start",
                json!({ "path": "/p", "output": "/o.mp4", "queue": false }),
            ),
            (
                "export_queue",
                json!({ "path": "/p", "jobs": [{ "output": "/o.mp4" }] }),
            ),
            ("export_list", json!({})),
        ] {
            let outcome = call_on(&mut window, name, arguments);
            assert!(outcome.is_error, "{name}");
            let text = outcome.content[0]["text"].as_str().unwrap_or_default();
            assert!(text.contains("older build"), "{name}: {text}");
        }
        assert!(window.sent.is_empty(), "nothing reached the window");

        let outcome = call_on(
            &mut window,
            "export_start",
            json!({ "path": "/p", "output": "/o.mp4" }),
        );
        assert!(!outcome.is_error);
        let sent = &window.sent[0];
        assert_eq!(sent["method"], "export.run");
        assert!(sent.get("queue").is_none_or(Value::is_null), "{sent}");
        assert!(sent.get("release").is_none_or(Value::is_null), "{sent}");
        let text = outcome.content[0]["text"].as_str().unwrap_or_default();
        assert!(text.contains("older build"), "the agent is told: {text}");
    }

    /// A dropped connection is retried for any request but one that
    /// starts an export, which could be queued twice.
    #[test]
    fn an_export_is_not_sent_twice_after_a_reconnect() {
        let run: Request = serde_json::from_value(
            json!({ "method": "export.run", "path": "/p", "output": "/o.mp4" }),
        )
        .expect("reads");
        let batch: Request =
            serde_json::from_value(json!({ "method": "export.enqueue", "path": "/p", "jobs": [] }))
                .expect("reads");
        assert!(!crate::backend::resendable(&run));
        assert!(!crate::backend::resendable(&batch));
        assert!(crate::backend::resendable(&Request::ExportList));
        assert!(crate::backend::resendable(&Request::Version));
    }

    /// An agent finds `ripple` on `clip_speed` from the tool list, as it does
    /// on `clip_trim` and `clips_remove`, rather than moving every later clip
    /// itself after a speed change (concat-egy.3.1).
    #[test]
    fn clip_speed_says_it_can_ripple() {
        let toolbox = Toolbox::new();
        let (tool, schema) = toolbox.find("clip_speed").expect("a tool");
        assert!(
            tool.description.contains("`ripple: true`"),
            "{}",
            tool.description
        );
        assert!(
            schema["properties"].get("ripple").is_some(),
            "the schema carries the flag: {schema}"
        );
    }

    /// An agent learns from the tool list that a speed change on the main
    /// lane moves the other lanes, and that what lies over the clip is
    /// remapped rather than deleted (concat-egy.3.16).
    #[test]
    fn clip_speed_says_what_linkage_does() {
        let toolbox = Toolbox::new();
        let (tool, _) = toolbox.find("clip_speed").expect("a tool");
        for words in [
            "linkage",
            "`timeline_linkage`",
            "remapped",
            "rather than deleted",
        ] {
            assert!(
                tool.description.contains(words),
                "{words}: {}",
                tool.description
            );
        }
    }

    #[test]
    fn a_wrong_argument_is_refused_by_the_schema_and_by_the_type_alike() {
        let toolbox = Toolbox::new();
        let (_, schema) = toolbox.find("clip_speed").expect("a tool");
        let wrong = json!({ "path": "/p", "clipId": "c1", "speed": "fast" });
        assert!(check(schema, &wrong, schema, "clip_speed").is_err());
        let error = edit("setClipSpeed", wrong).expect_err("refused");
        assert_eq!(error.code, ErrorCode::Invalid);
        let missing = request("project.open", json!({}));
        assert!(missing.expect_err("refused").message.contains("path"));
        assert!(
            captions(
                json!({ "path": "/p", "captions": [{ "start": 2, "end": 1, "text": "x" }] }),
                &mut Untouched
            )
            .is_err()
        );
    }

    /// One tool call on any backend.
    fn call_tool(backend: &mut dyn Backend, name: &str, arguments: Value) -> Outcome {
        let cancelled = AtomicBool::new(false);
        Toolbox::new()
            .call(
                name,
                arguments,
                Context {
                    backend,
                    cancelled: &cancelled,
                    progress: None,
                },
            )
            .expect("a tool")
    }

    /// The refusal's code and message, from an outcome that is one.
    fn refusal(outcome: &Outcome) -> (String, String) {
        assert!(outcome.is_error);
        let error = &outcome.structured.as_ref().expect("structured")["error"];
        let text = |key: &str| error[key].as_str().unwrap_or_default().to_owned();
        (text("code"), text("message"))
    }

    /// A window too old to map source times is told so in its own words -
    /// not the export queue's - and is never asked.
    #[test]
    fn an_older_window_is_not_asked_to_map_source_times() {
        let mut window = OldWindow::default();
        let outcome = call_tool(
            &mut window,
            "timeline_map_source",
            json!({ "path": "/p", "mediaId": "m1", "sourceTimes": [1.0] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(message.contains("\"source-time\""), "{message}");
        assert!(message.contains("update Concat"), "{message}");
        assert!(!message.contains("export-queue"), "{message}");
        assert!(!message.contains("timeline seconds"), "{message}");
        assert!(window.sent.is_empty(), "nothing reached the window");

        let (_, captions) = refusal(&Outcome::error(&no_source_time("captions_add")));
        assert!(captions.contains("timeline seconds"), "{captions}");
    }

    /// Headless, the tool answers from this process's own API: a clip of
    /// media at 5 s plays source 3 s at 8 s, and source 40 s nowhere.
    #[test]
    fn source_times_are_mapped_headless() {
        let scratch = tempfile::tempdir().expect("scratch");
        let mut api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        api.restrict_writes_to(vec![scratch.path().to_path_buf()]);
        let mut backend = crate::backend::Headless::with_api(api);
        let mut call = |name: &str, arguments: Value| {
            let outcome = call_tool(&mut backend, name, arguments);
            assert!(!outcome.is_error, "{name}: {:?}", outcome.content);
            outcome.structured.expect("structured")
        };

        let location = scratch.path().to_string_lossy().into_owned();
        call(
            "project_create",
            json!({ "location": location, "name": "Cut" }),
        );
        let path = scratch.path().join("Cut").to_string_lossy().into_owned();
        let media = call(
            "edit_apply",
            json!({ "path": path, "command": { "op": "addMedia", "item": {
                "path": "/nowhere/m.mp4", "name": "m.mp4", "duration": 30.0, "kind": "video",
                "width": 640, "height": 360, "frameRate": 30.0, "frameRateFraction": "30/1",
                "videoCodec": "h264", "audioCodec": null, "hasAudio": false
            } } }),
        )["createdId"]
            .clone();
        let read = call("timeline_read", json!({ "path": path }));
        let lane = read["timeline"]["tracks"][0]["id"].clone();
        let clip = call(
            "clip_add",
            json!({ "path": path, "mediaId": media, "trackId": lane, "start": 5.0 }),
        )["createdId"]
            .clone();

        let mapped = call(
            "timeline_map_source",
            json!({ "path": path, "mediaId": media, "sourceTimes": [3.0, 40.0] }),
        );
        assert_eq!(
            mapped,
            json!({ "times": [
                { "sourceTime": 3.0, "hits": [{
                    "clipId": clip, "trackId": lane, "timelineTime": 8.0,
                    "clipStart": 5.0, "clipEnd": 35.0, "hidden": false
                }] },
                { "sourceTime": 40.0, "hits": [] }
            ] })
        );
    }

    /// A backend a call must not reach: one in timeline seconds asks it
    /// nothing before its batch is built.
    struct Untouched;

    impl Backend for Untouched {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            panic!("asked {request:?}")
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }

        fn serves(&mut self, capability: &str) -> Result<bool, ApiError> {
            panic!("asked whether it serves {capability}")
        }
    }

    /// A window whose timeline plays media M's source second `s` at `s + 1`
    /// in clip A, up to `gone` and nowhere after; it knows no other media.
    /// Remembers what it was sent.
    struct Footage {
        sent: Vec<Value>,
        gone: f64,
    }

    impl Footage {
        fn new(gone: f64) -> Footage {
            Footage {
                sent: Vec::new(),
                gone,
            }
        }

        fn methods(&self) -> Vec<&str> {
            self.sent
                .iter()
                .map(|sent| sent["method"].as_str().unwrap_or_default())
                .collect()
        }
    }

    impl Backend for Footage {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            let sent = serde_json::to_value(&request).expect("writes");
            self.sent.push(sent.clone());
            if sent["method"] != "timeline.mapSourceTime" {
                return Ok(json!({}));
            }
            if sent["mediaId"] != "M" {
                return Err(ApiError::new(
                    ErrorCode::NotFound,
                    format!("no media {} in this project's bin", sent["mediaId"]),
                ));
            }
            let times: Vec<Value> = sent["sourceTimes"]
                .as_array()
                .expect("source times")
                .iter()
                .map(|time| {
                    let source = time.as_f64().expect("seconds");
                    let hits = if source < self.gone {
                        json!([{ "clipId": "A", "trackId": "t1", "timelineTime": source + 1.0,
                                 "clipStart": 1.0, "clipEnd": self.gone + 1.0, "hidden": false }])
                    } else {
                        json!([])
                    };
                    json!({ "sourceTime": source, "hits": hits })
                })
                .collect();
            Ok(json!({ "times": times }))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// More source times than one request takes are asked in parts of at
    /// most 10000, and the captions then go in as one batch: 5001
    /// captions, four source times each (the start, the end, and each a
    /// microsecond inward).
    #[test]
    fn many_source_times_are_asked_in_parts() {
        let mut window = Footage::new(1e6);
        let entries: Vec<Value> = (0..5001)
            .map(|second| json!({ "sourceStart": second, "sourceEnd": f64::from(second) + 0.5, "text": "x" }))
            .collect();
        let outcome = call_tool(
            &mut window,
            "captions_add",
            json!({ "path": "/p", "mediaId": "M", "captions": entries }),
        );
        assert!(!outcome.is_error, "{:?}", outcome.content);
        assert_eq!(
            window.methods(),
            [
                "timeline.mapSourceTime",
                "timeline.mapSourceTime",
                "timeline.mapSourceTime",
                "edit.apply"
            ]
        );
        let asked: Vec<usize> = window.sent[..3]
            .iter()
            .map(|sent| sent["sourceTimes"].as_array().map_or(0, Vec::len))
            .collect();
        assert_eq!(asked, [10_000, 10_000, 4]);
        let commands = window.sent[3]["command"]["commands"]
            .as_array()
            .expect("one batch");
        assert_eq!(commands.len(), 5001);
        assert_eq!(
            (&commands[5000]["start"], &commands[5000]["duration"]),
            (&json!(5001.0), &json!(0.5))
        );
    }

    /// One caption that plays nowhere refuses the lot, as does a media id
    /// the bin lacks: the map is asked, the edit never sent.
    #[test]
    fn a_caption_that_plays_nowhere_sends_no_edit() {
        let mut window = Footage::new(40.0);
        let outcome = call_tool(
            &mut window,
            "captions_add",
            json!({ "path": "/p", "mediaId": "M", "captions": [
                { "sourceStart": 1, "sourceEnd": 2, "text": "kept" },
                { "sourceStart": 50, "sourceEnd": 51, "text": "cut" },
            ] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "notFound");
        assert!(
            message.contains("caption 1") && message.contains("50 s"),
            "{message}"
        );
        assert_eq!(window.methods(), ["timeline.mapSourceTime"], "no edit");

        let mut window = Footage::new(40.0);
        let outcome = call_tool(
            &mut window,
            "captions_add",
            json!({ "path": "/p", "mediaId": "m404", "captions": [
                { "sourceStart": 1, "sourceEnd": 2, "text": "x" },
            ] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "notFound");
        assert!(message.contains("m404"), "{message}");
        assert_eq!(window.methods(), ["timeline.mapSourceTime"], "no edit");
    }

    /// An older window turns away captions in source seconds before
    /// anything is sent, and still takes captions in timeline seconds.
    #[test]
    fn an_older_window_refuses_captions_only_in_source_seconds() {
        let mut window = OldWindow::default();
        let outcome = call_tool(
            &mut window,
            "captions_add",
            json!({ "path": "/p", "mediaId": "M", "captions": [
                { "start": 0, "end": 1, "text": "fine" },
                { "sourceStart": 1, "sourceEnd": 2, "text": "x" },
            ] }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(
            message.contains("\"source-time\"") && message.contains("timeline seconds"),
            "{message}"
        );
        assert!(!message.contains("export-queue"), "{message}");
        assert!(window.sent.is_empty(), "nothing reached the window");

        let outcome = call_tool(
            &mut window,
            "captions_add",
            json!({ "path": "/p", "captions": [{ "start": 0, "end": 1, "text": "fine" }] }),
        );
        assert!(!outcome.is_error, "{:?}", outcome.content);
        assert_eq!(window.sent.len(), 1);
        assert_eq!(window.sent[0]["method"], "edit.apply");
    }

    /// The schema takes captions in source seconds, and turns away a key
    /// no caption has.
    #[test]
    fn the_captions_schema_takes_source_seconds() {
        let toolbox = Toolbox::new();
        let (_, schema) = toolbox.find("captions_add").expect("a tool");
        let sourced = json!({ "path": "/p", "mediaId": "m1", "captions": [
            { "sourceStart": 12.5, "sourceEnd": 14.0, "text": "Hi" },
            { "start": 20, "end": 21, "text": "there" },
        ] });
        check(schema, &sourced, schema, "captions_add").unwrap_or_else(|why| panic!("{why}"));
        let typo = json!({ "path": "/p", "captions": [
            { "start": 1, "end": 2, "sourceTime": 5, "text": "Hi" },
        ] });
        assert!(check(schema, &typo, schema, "captions_add").is_err());
        let item = &schema["properties"]["captions"]["items"];
        assert_eq!(item["required"], json!(["text"]));
        assert_eq!(item["additionalProperties"], false);
    }

    use crate::backend::Headless;
    use crate::backend::tests::{FakeTranscriber, scratch_api};
    use concat_api::TranscriptSegment;
    use std::sync::{Arc, Mutex};

    /// A server lent `fake`, with a project open in `scratch` holding
    /// "m1": thirty seconds of video with sound.
    fn transcribing_studio(
        scratch: &tempfile::TempDir,
        fake: &Arc<FakeTranscriber>,
    ) -> (Headless, String) {
        let mut api = scratch_api(scratch);
        api.provide_transcription(fake.clone());
        let mut backend = Headless::with_api(api);
        let location = scratch.path().to_string_lossy().into_owned();
        let created = call_tool(
            &mut backend,
            "project_create",
            json!({ "location": location, "name": "Cut" }),
        );
        assert!(!created.is_error, "{:?}", created.content);
        let path = scratch.path().join("Cut").to_string_lossy().into_owned();
        let file = scratch.path().join("talk.mp4");
        std::fs::write(&file, b"not really a video").expect("a file");
        let added = call_tool(
            &mut backend,
            "edit_apply",
            json!({ "path": path, "command": { "op": "addMedia", "item": {
                "path": file.to_string_lossy(), "name": "talk.mp4", "duration": 30.0,
                "kind": "video", "hasAudio": true,
            } } }),
        );
        assert!(!added.is_error, "{:?}", added.content);
        (backend, path)
    }

    fn hello() -> Vec<TranscriptSegment> {
        vec![TranscriptSegment {
            start: 1.0,
            end: 2.5,
            text: "Hello there.".to_owned(),
        }]
    }

    /// A short recording comes back from `transcription_start` alone: the
    /// finished status with the first page, in the media's own seconds.
    #[test]
    fn a_short_recording_is_transcribed_in_one_call() {
        let scratch = tempfile::tempdir().expect("scratch");
        let fake = FakeTranscriber::saying(hello());
        let (mut backend, path) = transcribing_studio(&scratch, &fake);
        let outcome = call_tool(
            &mut backend,
            "transcription_start",
            json!({ "path": path, "mediaId": "m1", "sourceStart": 10.0, "language": "en" }),
        );
        assert!(!outcome.is_error, "{:?}", outcome.content);
        let status = outcome.structured.expect("structured");
        assert_eq!(
            (&status["job"], &status["state"]),
            (&json!("t1"), &json!("finished")),
            "{status}"
        );
        assert_eq!(
            status["segments"],
            json!([{ "sourceStart": 11.0, "sourceEnd": 12.5, "text": "Hello there." }])
        );
        assert_eq!(status["count"], 1);
        assert!(status.get("next").is_none(), "the only page: {status}");
        assert!(
            status.get("note").is_none(),
            "nothing left to wait for: {status}"
        );
        backend.finish();
    }

    /// One still running when the wait is up comes back running, with a
    /// note to wait on; waiting again, with progress asked for, sees it
    /// through, the progress rising to the end.
    #[test]
    fn a_long_recording_is_waited_for_in_turns() {
        let scratch = tempfile::tempdir().expect("scratch");
        let fake = FakeTranscriber::saying(hello());
        fake.hold(true);
        let (mut backend, path) = transcribing_studio(&scratch, &fake);
        let outcome = call_tool(
            &mut backend,
            "transcription_start",
            json!({ "path": path, "mediaId": "m1", "timeoutSeconds": 0.3 }),
        );
        let status = outcome.structured.expect("structured");
        assert_eq!(status["state"], "running", "{status}");
        assert!(
            status["note"]
                .as_str()
                .is_some_and(|note| note.contains("transcription_wait")),
            "{status}"
        );

        fake.hold(false);
        let reports = Mutex::new(Vec::new());
        let report = |done: f64, total: f64, saying: String| {
            reports.lock().expect("reports").push((done, total, saying));
        };
        let cancelled = AtomicBool::new(false);
        let outcome = Toolbox::new()
            .call(
                "transcription_wait",
                json!({ "timeoutSeconds": 10 }),
                Context {
                    backend: &mut backend,
                    cancelled: &cancelled,
                    progress: Some(&report),
                },
            )
            .expect("a tool");
        let status = outcome.structured.expect("structured");
        assert_eq!(status["state"], "finished", "{status}");
        let reports = reports.into_inner().expect("reports");
        assert!(
            reports.windows(2).all(|pair| pair[0].0 < pair[1].0),
            "rising: {reports:?}"
        );
        assert_eq!(
            reports.last().map(|last| last.0),
            Some(100.0),
            "{reports:?}"
        );
        backend.finish();
    }

    /// Stopping a wait stops only the wait: the transcription goes on,
    /// to be waited for, or cancelled, after.
    #[test]
    fn a_stopped_wait_leaves_the_transcription_running() {
        let scratch = tempfile::tempdir().expect("scratch");
        let fake = FakeTranscriber::saying(hello());
        fake.hold(true);
        let (mut backend, path) = transcribing_studio(&scratch, &fake);
        let stopped = AtomicBool::new(true);
        let outcome = Toolbox::new()
            .call(
                "transcription_start",
                json!({ "path": path, "mediaId": "m1" }),
                Context {
                    backend: &mut backend,
                    cancelled: &stopped,
                    progress: None,
                },
            )
            .expect("a tool");
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "cancelled");
        assert!(message.contains("goes on"), "{message}");
        let now = call_tool(
            &mut backend,
            "transcription_wait",
            json!({ "timeoutSeconds": 0 }),
        );
        assert_eq!(now.structured.expect("structured")["state"], "running");

        let asked = call_tool(&mut backend, "transcription_cancel", json!({}));
        assert!(!asked.is_error, "{:?}", asked.content);
        let ended = call_tool(
            &mut backend,
            "transcription_wait",
            json!({ "timeoutSeconds": 10 }),
        );
        assert_eq!(ended.structured.expect("structured")["state"], "cancelled");
        backend.finish();
    }

    /// An older window is never asked to transcribe: each tool is turned
    /// away first, naming what the window lacks and saying to update it.
    #[test]
    fn an_older_window_is_not_asked_to_transcribe() {
        let mut window = OldWindow::default();
        for (name, arguments) in [
            ("transcription_models", json!({})),
            (
                "transcription_start",
                json!({ "path": "/p", "mediaId": "m1" }),
            ),
            ("transcription_wait", json!({})),
            ("transcription_cancel", json!({})),
        ] {
            let (code, message) = refusal(&call_tool(&mut window, name, arguments));
            assert_eq!(code, "invalid", "{name}");
            assert!(message.contains("\"transcription\""), "{name}: {message}");
            assert!(message.contains("update Concat"), "{name}: {message}");
        }
        assert!(window.sent.is_empty(), "nothing reached the window");
    }

    /// The bare `concat-mcp` has no transcriber: it says so, and where to
    /// find one, before its API is asked - which would have answered that
    /// it failed.
    #[test]
    fn a_server_without_a_transcriber_says_where_to_find_one() {
        let scratch = tempfile::tempdir().expect("scratch");
        let mut backend = Headless::with_api(scratch_api(&scratch));
        let (code, message) = refusal(&call_tool(&mut backend, "transcription_models", json!({})));
        assert_eq!(code, "invalid");
        assert!(message.contains("concat --mcp headless"), "{message}");
    }

    /// A transcription wait lasts 60 seconds unless told otherwise, 600 at
    /// most; `timeoutSeconds` is taken out of the arguments, so it is
    /// never sent on to the API.
    #[test]
    fn a_transcription_wait_lasts_a_minute_unless_told_and_ten_at_most() {
        for (arguments, seconds) in [
            (json!({ "job": "t1" }), 60.0),
            (json!({ "job": "t1", "timeoutSeconds": null }), 60.0),
            (json!({ "job": "t1", "timeoutSeconds": 900 }), 600.0),
            (json!({ "job": "t1", "timeoutSeconds": 0 }), 0.0),
            (json!({ "job": "t1", "timeoutSeconds": 2.5 }), 2.5),
        ] {
            let mut taken = arguments.clone();
            assert_eq!(
                timeout_seconds(&mut taken).expect("a timeout"),
                seconds,
                "{arguments}"
            );
            assert_eq!(taken, json!({ "job": "t1" }), "{arguments}");
        }
        for wrong in [json!(-1), json!("x"), json!(true)] {
            let mut arguments = json!({ "timeoutSeconds": wrong });
            let error = timeout_seconds(&mut arguments).expect_err("not a timeout");
            assert_eq!(error.code, ErrorCode::Invalid, "{wrong}");
            assert_eq!(
                error.message,
                "invalid arguments: `timeoutSeconds` is a number of seconds"
            );
        }
    }

    /// An older window is not asked how Jev stands: it would refuse the
    /// method as unknown. The agent is told to update Concat instead.
    #[test]
    fn an_older_window_is_not_asked_how_jev_stands() {
        let mut window = OldWindow::default();
        let (code, message) = refusal(&call_tool(&mut window, "jev_status", json!({})));
        assert_eq!(code, "invalid");
        assert!(message.contains("\"jev\""), "{message}");
        assert!(message.contains("update Concat"), "{message}");
        assert!(window.sent.is_empty(), "nothing reached the window");
    }

    /// Headless, with no key in the environment, Jev is off for want of
    /// one, and the reply says where it looked.
    #[test]
    fn headless_jev_is_off_without_a_key_in_the_environment() {
        if std::env::var_os("CONCAT_JEV_API_KEY").is_some() {
            return;
        }
        let scratch = tempfile::tempdir().expect("scratch");
        let mut backend = Headless::with_api(scratch_api(&scratch));
        let outcome = call_tool(&mut backend, "jev_status", json!({}));
        assert!(!outcome.is_error);
        let status = outcome.structured.expect("structured");
        assert_eq!(status["state"], "disabled", "{status}");
        assert_eq!(status["reason"], "no_key", "{status}");
        assert_eq!(status["keySource"], "environment", "{status}");
    }

    #[test]
    fn marker_add_edits_and_timeline_chapters_only_reads() {
        let listed = Toolbox::new().list();
        let hints = |name: &str| {
            let tool = listed
                .iter()
                .find(|tool| tool["name"] == name)
                .unwrap_or_else(|| panic!("{name}"));
            (
                tool["annotations"]["readOnlyHint"].as_bool(),
                tool["annotations"]["destructiveHint"].as_bool(),
            )
        };
        assert_eq!(hints("timeline_chapters"), (Some(true), Some(false)));
        assert_eq!(hints("marker_add"), (Some(false), Some(false)));
    }

    #[test]
    fn media_frames_only_reads() {
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "media_frames")
            .expect("media_frames");
        let hints = &tool["annotations"];
        assert_eq!(hints["readOnlyHint"], json!(true), "{hints}");
        assert_eq!(hints["destructiveHint"], json!(false), "{hints}");
        assert_eq!(hints["idempotentHint"], json!(true), "{hints}");
        let properties = &tool["inputSchema"]["properties"];
        for field in [
            "mediaId", "every", "times", "size", "format", "from", "limit",
        ] {
            assert!(properties.get(field).is_some(), "{field}: {properties}");
        }
    }

    /// A window that has never heard of `media.frames`.
    struct Older;

    impl Backend for Older {
        fn call(&mut self, request: Request) -> Result<Value, ApiError> {
            assert!(
                matches!(request, Request::MediaFrames { .. }),
                "{request:?}"
            );
            Err(ApiError::invalid(
                "unknown variant `media.frames`, expected one of `version`, `project.create`",
            ))
        }

        fn describe(&self) -> Value {
            json!({ "mode": "window" })
        }
    }

    #[test]
    fn media_frames_through_an_older_window_says_to_update() {
        let outcome = call_tool(
            &mut Older,
            "media_frames",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "every": 2.0 }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(message.contains("update Concat"), "{message}");
    }

    /// A window whose `version` lacks `media-frames` is refused by name
    /// and never sent the request.
    #[test]
    fn media_frames_is_not_asked_of_a_window_without_the_capability() {
        let mut window = OldWindow::default();
        let outcome = call_on(
            &mut window,
            "media_frames",
            json!({ "path": "/tmp/Cut", "mediaId": "m1", "every": 2.0 }),
        );
        let (code, message) = refusal(&outcome);
        assert_eq!(code, "invalid");
        assert!(message.contains("\"media-frames\""), "{message}");
        assert!(message.contains("update Concat"), "{message}");
        assert!(window.sent.is_empty(), "{:?}", window.sent);
    }

    /// `edit_schema` answers from the API's schema alone, never asking the
    /// backend, and names where the commands are listed when it cannot.
    #[test]
    fn edit_schema_gives_one_commands_fields_and_refuses_an_unknown_one() {
        let found = call_tool(&mut Untouched, "edit_schema", json!({ "op": "updateClip" }));
        assert!(!found.is_error, "{:?}", found.content);
        let schema = found.structured.expect("structured");
        assert_eq!(
            schema.pointer("/properties/op/const"),
            Some(&json!("updateClip"))
        );
        assert!(
            schema
                .pointer("/$defs/ClipPatch/properties/volume")
                .is_some(),
            "{schema}"
        );
        let (code, message) = refusal(&call_tool(
            &mut Untouched,
            "edit_schema",
            json!({ "op": "doTheThing" }),
        ));
        assert_eq!(code, "invalid");
        assert!(message.contains("edit_apply"), "{message}");
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "edit_schema")
            .expect("listed");
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(true));
        let ops = &tool["inputSchema"]["properties"]["op"]["enum"];
        let index = listed
            .iter()
            .find(|tool| tool["name"] == "edit_apply")
            .expect("listed");
        assert_eq!(
            ops,
            &index["inputSchema"]["properties"]["command"]["properties"]["op"]["enum"]
        );
    }

    /// The calls agents made before `edit_apply` became an index fit what
    /// it lists, and each fits its command's own schema from `edit_schema`.
    #[test]
    fn old_edit_apply_calls_fit_the_index_and_their_commands_schema() {
        let toolbox = Toolbox::new();
        let (_, schema) = toolbox.find("edit_apply").expect("edit_apply");
        for command in [
            json!({ "op": "addMedia", "item": { "path": "/nowhere/m.mp4", "name": "m.mp4", "duration": 30.0, "kind": "video", "hasAudio": false } }),
            json!({ "op": "updateMarker", "markerId": "mk1", "time": 20.0, "label": "Two" }),
            json!({ "op": "setClipMaskRect", "clipId": "c1", "rect": { "x0": 0.0, "y0": 0.0, "x1": 10.0, "y1": 10.0 }, "space": "output-frame", "unit": "px" }),
            json!({ "op": "batch", "commands": [{ "op": "addTrack" }, { "op": "removeMarkers", "markerIds": ["mk1"] }] }),
        ] {
            let call = json!({ "path": "/tmp/Cut", "command": command });
            check(schema, &call, schema, "edit_apply").unwrap_or_else(|why| panic!("{why}"));
            request("edit.apply", call.clone()).unwrap_or_else(|error| panic!("{call}: {error}"));
            let op = command["op"].as_str().expect("op");
            let fields = toolbox.schemas().command_fields(op).expect("a command");
            check(&fields, &command, &fields, op).unwrap_or_else(|why| panic!("{why}"));
        }
    }

    /// An agent reading `edit_apply` learns in its first two sentences
    /// that the commands' fields are looked up with `edit_schema`.
    #[test]
    fn edit_apply_says_first_where_the_commands_fields_are() {
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "edit_apply")
            .expect("listed");
        let description = tool["description"].as_str().expect("described");
        let opening: String = description.split_inclusive(". ").take(2).collect();
        assert!(opening.contains("edit_schema"), "{description}");
    }

    /// A command `edit_apply` cannot read is refused in the reader's words
    /// first, then pointed at `edit_schema` for the command that failed,
    /// the one inside a batch included; an argument outside the command
    /// gets no such pointer. Nothing reaches the backend.
    #[test]
    fn a_command_edit_apply_cannot_read_points_at_edit_schema() {
        let refused = |command: Value| {
            refusal(&call_tool(
                &mut Untouched,
                "edit_apply",
                json!({ "path": "/tmp/Cut", "command": command }),
            ))
        };
        let speed = r#"call edit_schema {"op":"setClipSpeed"} for its fields"#;
        for (command, said, hint) in [
            (
                json!({ "op": "setClipSpeed", "clipId": "c1" }),
                "invalid arguments: missing field `speed`",
                speed,
            ),
            (
                json!({ "op": "setClipSpeed", "clipId": "c1", "sped": 2.0 }),
                "invalid arguments: missing field `speed`",
                speed,
            ),
            (
                json!({ "op": "setClipSpeed", "clipId": "c1", "speed": "fast" }),
                "invalid arguments: invalid type: string \"fast\", expected f64",
                speed,
            ),
            (
                json!({ "op": "batch", "commands": [{ "op": "addTrack" }, { "op": "setClipSpeed", "clipId": "c1" }] }),
                "invalid arguments:",
                speed,
            ),
            (
                json!({ "clipId": "c1" }),
                "invalid arguments: missing field `op`",
                "call edit_schema {\"op\":",
            ),
            (
                json!({ "op": "doTheThing" }),
                "invalid arguments: unknown variant `doTheThing`",
                "call edit_schema {\"op\":",
            ),
        ] {
            let (code, message) = refused(command.clone());
            assert_eq!(code, "invalid", "{command}");
            assert!(message.starts_with(said), "{command}: {message}");
            assert!(message.contains(hint), "{command}: {message}");
        }
        let (_, message) = refused(json!({ "op": "doTheThing" }));
        assert!(!message.contains("doTheThing\"}"), "{message}");
        let (code, message) = refusal(&call_tool(
            &mut Untouched,
            "edit_apply",
            json!({ "command": { "op": "addTrack" } }),
        ));
        assert_eq!(
            (code.as_str(), message.as_str()),
            ("invalid", "invalid arguments: missing field `path`")
        );
    }

    /// An `op` edit_schema does not know is answered with every one it does.
    #[test]
    fn edit_schema_lists_every_command_for_an_unknown_one() {
        let (code, message) = refusal(&call_tool(
            &mut Untouched,
            "edit_schema",
            json!({ "op": "doTheThing" }),
        ));
        assert_eq!(code, "invalid");
        let listed = Toolbox::new().list();
        let ops = listed
            .iter()
            .find(|tool| tool["name"] == "edit_schema")
            .and_then(|tool| {
                tool["inputSchema"]["properties"]["op"]["enum"]
                    .as_array()
                    .cloned()
            })
            .expect("ops");
        let missing: Vec<&str> = ops
            .iter()
            .filter_map(Value::as_str)
            .filter(|op| !message.contains(&format!("`{op}`")))
            .collect();
        assert!(missing.is_empty(), "{missing:?} not in {message}");
    }

    #[test]
    fn document_authority_is_a_compact_local_index() {
        let listed = Toolbox::new().list();
        let tool = listed
            .iter()
            .find(|tool| tool["name"] == "document_authority")
            .expect("listed");
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(true));
        assert_eq!(tool["annotations"]["idempotentHint"], json!(true));
        assert!(
            tool["inputSchema"].get("$defs").is_none(),
            "no whole vocabulary in tools/list"
        );
        let ops = tool["inputSchema"]["properties"]["operation"]["enum"]
            .as_array()
            .expect("ops");
        assert!(ops.len() >= 8, "{ops:?}");
    }

    #[test]
    fn document_authority_gives_the_index_and_one_schema_on_demand() {
        let mut backend = Untouched;
        let index = call_tool(&mut backend, "document_authority", json!({}));
        assert!(!index.is_error, "{:?}", index.content);
        let index = index.structured.expect("structured");
        let ops = index["operations"].as_array().expect("operations");
        assert!(ops.len() >= 8);
        assert!(
            ops.iter()
                .all(|op| op["name"].is_string() && op["summary"].is_string())
        );

        let submit = call_tool(
            &mut backend,
            "document_authority",
            json!({ "operation": "submit" }),
        );
        assert!(!submit.is_error, "{:?}", submit.content);
        let submit = submit.structured.expect("structured");
        assert_eq!(submit["operation"], json!("submit"));
        assert!(
            submit["request"]["fields"]
                .as_array()
                .is_some_and(|fields| fields.iter().any(|field| field == "baseRevision"))
        );
        assert!(
            submit["refusals"]
                .as_array()
                .is_some_and(|refusals| refusals.iter().any(|why| why == "revisionConflict"))
        );
    }

    #[test]
    fn document_authority_refuses_an_unknown_operation_and_a_claimed_principal() {
        let mut backend = Untouched;
        let (code, message) = refusal(&call_tool(
            &mut backend,
            "document_authority",
            json!({ "operation": "doTheThing" }),
        ));
        assert_eq!(code, "invalid");
        assert!(message.contains("attach"), "{message}");

        let (code, message) = refusal(&call_tool(
            &mut backend,
            "document_authority",
            json!({ "operation": "submit", "principal": "owner" }),
        ));
        assert_eq!(code, "invalid");
        assert!(message.contains("principal"), "{message}");
    }
    #[test]
    fn module_author_is_one_compact_tool() {
        let listed = Toolbox::new().list();
        let module_tools: Vec<&Value> = listed
            .iter()
            .filter(|tool| {
                tool["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("module_"))
            })
            .collect();
        assert_eq!(
            module_tools.len(),
            1,
            "one generic module tool, not one per node kind"
        );
        let tool = module_tools[0];
        assert_eq!(tool["name"], json!("module_author"));
        assert!(tool.to_string().len() < 36_000);
        let total: usize = listed.iter().map(|tool| tool.to_string().len()).sum();
        eprintln!("MCP tools/list with module_author: {total} bytes");
        assert!(total < 140_000, "{total}");
        let ops = tool["inputSchema"]["properties"]["operation"]["enum"]
            .as_array()
            .expect("ops");
        for expected in [
            "attach",
            "createDraft",
            "validateDraft",
            "publish",
            "discover",
        ] {
            assert!(ops.iter().any(|op| op == expected), "{expected} in {ops:?}");
        }
    }

    /// A client that sends only what the schema names can still send every
    /// argument, as what it is.
    #[test]
    fn module_author_names_every_argument_of_every_operation() {
        let listed = Toolbox::new().list();
        let tool = listed.iter().find(|tool| tool["name"] == "module_author");
        let named = &tool.expect("the tool")["inputSchema"]["properties"];
        // By hand, from what the API reads each of them into.
        let expected = json!({
            "operation": "string",
            "access": "string",
            "bytesHex": "string",
            "definition": "object",
            "deliveryId": "string",
            "descriptor": "object",
            "digest": "string",
            "draft": "object",
            "evidence": "object",
            "handle": "object",
            "kind": "string",
            "operationId": "string",
            "ops": "array",
            "resolver": "object",
            "stagingId": "string",
            "target": "object",
            "taskId": "string",
            "text": "string",
            // `"owner"`, or `{"delegated": "..."}`.
            "to": ["object", "string"],
        });
        let named = named.as_object().expect("arguments").iter();
        let named = named.map(|(name, of)| (name.clone(), of["type"].clone()));
        assert_eq!(Value::Object(named.collect()), expected);
        let all = module_operations();
        for (operation, method) in all["operations"].as_object().expect("operations") {
            for (name, of) in method["properties"].as_object().expect("arguments") {
                let types = json!(types_of(of, &all["$defs"]));
                let told = &expected[name];
                let told = if told.is_array() {
                    told.clone()
                } else {
                    json!([told])
                };
                assert_eq!(types, told, "{operation}: {name}");
            }
        }
    }

    #[test]
    fn module_author_journey_over_headless_backend() {
        let scratch = tempfile::tempdir().expect("scratch");
        let api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        let mut backend = crate::backend::Headless::with_api(api);
        let discovered = call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "discover" }),
        );
        assert!(!discovered.is_error, "{:?}", discovered.content);
        let text = discovered.content[0]["text"]
            .as_str()
            .and_then(|shown| serde_json::from_str::<String>(shown).ok())
            .expect("discovery text");
        assert!(text.contains("shape.rectangle"), "{text}");
        assert!(text.contains("\"evaluation\":false"), "{text}");
        let mut call = |arguments: Value| {
            let outcome = call_tool(&mut backend, "module_author", arguments);
            assert!(!outcome.is_error, "{:?}", outcome.content);
            outcome.structured.expect("structured")
        };

        let handle = call(json!({ "operation": "attach" }));
        let tile: Value = serde_json::from_str(
            r#"{"schemaVersion":1,"parameters":[],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
        )
        .unwrap();
        let draft =
            call(json!({ "operation": "createDraft", "handle": handle, "definition": tile }));
        assert!(draft["digest"].is_string(), "{draft}");
        let evidence =
            call(json!({ "operation": "validateDraft", "handle": handle, "draft": draft }));
        assert!(evidence["definitionDigest"].is_string(), "{evidence}");
        let receipt = call(json!({
            "operation": "publish",
            "handle": handle,
            "draft": draft,
            "evidence": evidence,
            "target": { "scope": "team", "label": "tile", "audience": ["owner"] },
            "operationId": "mcp-1",
        }));
        let digest = receipt["definitionDigest"]
            .as_str()
            .expect("receipt digest")
            .to_owned();
        let record =
            call(json!({ "operation": "readPublished", "handle": handle, "digest": digest }));
        assert_eq!(record["label"], json!("tile"));
    }

    /// `module_author` as the owner calls it, in a workspace of its own.
    struct Author {
        backend: crate::backend::Headless,
        handle: Value,
        _scratch: tempfile::TempDir,
    }

    impl Author {
        fn new() -> Self {
            let scratch = tempfile::tempdir().expect("scratch");
            let dirs = concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            };
            let api = concat_api::Api::with_dirs(dirs, std::sync::Arc::new(|_| {}));
            let mut author = Author {
                backend: crate::backend::Headless::with_api(api),
                handle: Value::Null,
                _scratch: scratch,
            };
            let attached = call_tool(
                &mut author.backend,
                "module_author",
                json!({ "operation": "attach" }),
            );
            author.handle = attached.structured.expect("a handle");
            author
        }

        /// The reply to one operation, or the code and message of its error.
        fn ask(
            &mut self,
            operation: &str,
            mut arguments: Value,
        ) -> Result<Value, (String, String)> {
            arguments["operation"] = json!(operation);
            arguments["handle"] = self.handle.clone();
            let outcome = call_tool(&mut self.backend, "module_author", arguments);
            if outcome.is_error {
                return Err(refusal(&outcome));
            }
            // A reply that is only text has no structured form.
            let text = || serde_json::from_str(outcome.content[0]["text"].as_str().unwrap());
            Ok(outcome
                .structured
                .clone()
                .unwrap_or_else(|| text().unwrap()))
        }

        /// Drafts, validates and publishes `definition` for `audience`; the
        /// draft and its evidence. `label` is the operation too.
        fn publish(
            &mut self,
            definition: &Value,
            label: &str,
            audience: Value,
        ) -> Result<[Value; 2], (String, String)> {
            let draft = self.ask("createDraft", json!({ "definition": definition }))?;
            let evidence = self.ask("validateDraft", json!({ "draft": draft }))?;
            let target = json!({ "scope": "team", "label": label, "audience": audience });
            self.ask("publish", json!({ "draft": draft, "evidence": evidence, "target": target, "operationId": label }))?;
            Ok([draft, evidence])
        }
    }

    /// A module and one that calls it by each kind of call.
    const MODULE_CALLS: &str = include_str!("../../concat-api/src/fixtures/module_calls.json");

    // spectra-scenario: module-authoring / Own published module is reused
    // spectra-scenario: module-authoring / Wider audience than a dependency allows
    #[test]
    fn module_author_calls_publishes_and_packages_a_published_module() {
        let scenes: Value = serde_json::from_str(MODULE_CALLS).unwrap();
        for kind in ["compound.call", "compound.timedCall", "compound.repeat"] {
            let mut author = Author::new();
            let [child, _] = author
                .publish(&scenes[kind]["child"], "child", json!(["owner"]))
                .unwrap();
            let child = child["digest"].as_str().unwrap();
            let parent = scenes[kind]["parent"].to_string().replace("CHILD", child);
            let parent: Value = serde_json::from_str(&parent).unwrap();
            let wide = json!(["owner", { "delegated": "w1" }]);
            let message = format!(
                "not readable by all of the target audience: {child} (delegated:w1); publish to a narrower audience, or publish a changed copy of each to this audience (publishing the same digest again never widens it)"
            );
            assert_eq!(
                author.publish(&parent, "wide", wide).unwrap_err(),
                ("unauthorized".to_owned(), message),
                "{kind}"
            );
            let [draft, _] = author.publish(&parent, "parent", json!(["owner"])).unwrap();
            let digest = &draft["digest"];
            let record = author
                .ask("readPublished", json!({ "digest": digest }))
                .unwrap();
            assert_eq!(record["label"], "parent", "the refused one left no record");
            assert!(record["closure"][child].is_object(), "{kind}: {record}");
            let staged = author
                .ask("prepareDelivery", json!({ "digest": digest }))
                .unwrap();
            let text = author
                .ask("deliver", json!({ "deliveryId": staged }))
                .unwrap();
            let opened = author.ask("openPackage", json!({ "text": text })).unwrap();
            assert_eq!(opened["definition"], record["definition"]);
            assert_eq!(opened["closure"], record["closure"]);
        }
    }

    /// The longest refusal there is: two groups of modules, and principals of
    /// any length.
    #[test]
    fn module_author_passes_on_a_refusal_of_many_modules_whole() {
        let scenes: Value = serde_json::from_str(MODULE_CALLS).unwrap();
        let children = (0..12).map(|at| {
            let mut child = scenes["compound.call"]["child"].clone();
            child["surfaces"][0]["width"]["value"] = json!(20 + at);
            child
        });
        let children: Vec<Value> = children.collect();
        // Where the owner published all of them, for the evidence alone.
        let mut other = Author::new();
        let mut parent = scenes["compound.call"]["parent"].clone();
        let call = parent["nodes"].as_array_mut().unwrap().remove(1);
        let mut digests = Vec::new();
        for (at, child) in children.iter().enumerate() {
            let [draft, _] = other
                .publish(child, &format!("c{at}"), json!(["owner"]))
                .unwrap();
            let mut call = call.clone();
            call["definitionDigest"] = draft["digest"].clone();
            if at > 0 {
                call["id"] = json!(format!("inner{at}"));
            }
            parent["nodes"].as_array_mut().unwrap().push(call);
            digests.push(draft["digest"].as_str().unwrap().to_owned());
        }
        let [_, evidence] = other.publish(&parent, "all", json!(["owner"])).unwrap();

        let mut author = Author::new();
        for (at, child) in children[6..].iter().enumerate() {
            author
                .publish(child, &format!("c{at}"), json!(["owner"]))
                .unwrap();
        }
        let attached = digests.iter().cloned().zip(children).take(6);
        let attached: serde_json::Map<String, Value> = attached.collect();
        let x = "x".repeat(5000);
        let audience = (0..5).map(|at| json!({ "delegated": format!("{at}{x}{at}") }));
        let audience: Vec<Value> = audience.chain([json!("owner")]).collect();
        let draft = author
            .ask(
                "createDraft",
                json!({ "definition": parent, "resolver": attached }),
            )
            .unwrap();
        let target = json!({ "scope": "team", "label": "all", "audience": audience });
        let (code, message) = author
            .ask(
                "publish",
                json!({ "draft": draft, "evidence": evidence,
            "target": target, "operationId": "all", "resolver": attached }),
            )
            .unwrap_err();
        assert_eq!(code, "unauthorized");

        let x = &x[..61];
        let lacking = format!(" (delegated:0{x}...{x}0, delegated:1{x}...{x}1 and 3 more)");
        let four = |digests: &mut [String], after: &str| {
            digests.sort();
            let named: Vec<String> = digests[..4]
                .iter()
                .map(|digest| format!("{digest}{after}"))
                .collect();
            format!("{} and 2 more", named.join(", "))
        };
        let (unknown, narrow) = digests.split_at_mut(6);
        let (unknown, narrow) = (four(unknown, ""), four(narrow, &lacking));
        assert_eq!(
            message,
            format!(
                "not first published by you, or not readable by you: {unknown}; publish each, or change it so it gets a new digest and publish that (publishing a digest again changes neither its publisher nor its readers); not readable by all of the target audience: {narrow}; publish to a narrower audience, or publish a changed copy of each to this audience (publishing the same digest again never widens it)"
            )
        );
    }

    /// What `nodeSchema` with kind `operations` replies.
    fn module_operations() -> Value {
        let reply = call_tool(
            &mut Untouched,
            "module_author",
            json!({ "operation": "nodeSchema", "kind": "operations" }),
        );
        assert!(!reply.is_error, "{:?}", reply.content);
        let shown = reply.content[0]["text"].as_str().expect("text");
        let text: String =
            serde_json::from_str(shown).expect("a string, as every nodeSchema reply");
        eprintln!("nodeSchema operations: {} bytes", text.len());
        assert!(text.len() < 36_000, "{}", text.len());
        serde_json::from_str(&text).expect("JSON")
    }

    #[test]
    fn module_author_lists_the_arguments_of_every_operation() {
        let listed = module_operations();
        let operations = listed["operations"].as_object().expect("operations");
        let names: std::collections::BTreeSet<&str> =
            operations.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            MODULE_OPERATIONS.iter().map(|(name, _)| *name).collect()
        );
        // A type is given once, under $defs, and none is left out.
        for name in crate::schema::references(&listed) {
            assert!(listed["$defs"][&name].is_object(), "{name}");
        }
        for (name, method) in MODULE_OPERATIONS {
            let operation = &operations[*name];
            assert!(operation["description"].is_string(), "{name}");
            let fields = operation["properties"].as_object().expect("properties");
            for (field, schema) in fields {
                assert!(
                    schema["description"].is_string(),
                    "{name} {field}: {schema}"
                );
            }
            // The request itself has the same fields, as it has the same type.
            let own = Schemas::generate().method(method).expect("a method");
            let own_fields: Vec<_> = own["properties"].as_object().unwrap().keys().collect();
            assert_eq!(fields.keys().collect::<Vec<_>>(), own_fields, "{name}");
            assert_eq!(operation["required"], own["required"], "{name}");
        }
        let said = |at: &str| {
            let text = listed
                .pointer(&format!("{at}/description"))
                .and_then(Value::as_str);
            text.unwrap_or_else(|| panic!("{at}: {listed}")).to_owned()
        };
        for (at, phrases) in [
            ("/operations/attach", &["whole reply", "`handle`"][..]),
            (
                "/operations/publish/properties/handle",
                &["whole reply", "`attach`"],
            ),
            (
                "/operations/publish/properties/draft",
                &["whole reply", "`createDraft`"],
            ),
            (
                "/operations/publish/properties/evidence",
                &["whole reply", "`validateDraft`"],
            ),
            (
                "/operations/publish/properties/target",
                &["`scope`", "`label`", "`audience`"],
            ),
            (
                "/operations/publish/properties/operationId",
                &["one intent"],
            ),
            (
                "/operations/preparePublish/properties/operationId",
                &["one intent"],
            ),
            (
                "/operations/preparePublish/properties/evidence",
                &["whole reply", "`validateDraft`"],
            ),
            (
                "/$defs/PublishTarget/properties/scope",
                &["`label`", "not who can read"],
            ),
            (
                "/$defs/PublishTarget/properties/audience",
                &["\"owner\"", "delegated"],
            ),
            (
                "/operations/ingestResource/properties/bytesHex",
                &["either case"],
            ),
            (
                "/operations/nodeSchema/properties/kind",
                &["`definition`", "`editOps`", "`operations`"],
            ),
            ("/$defs/Definition", &["nodeSchema", "`definition`"]),
            ("/$defs/EditOp", &["nodeSchema", "`editOps`"]),
        ] {
            let text = said(at);
            assert!(
                phrases.iter().all(|phrase| text.contains(phrase)),
                "{at}: {text}"
            );
        }
    }

    #[test]
    fn module_author_names_every_missing_argument_at_once() {
        let refused = |arguments: Value| {
            let (code, message) = refusal(&call_tool(&mut Untouched, "module_author", arguments));
            assert_eq!(code, "invalid", "{message}");
            message
        };
        let listed = module_operations();
        for (name, _) in MODULE_OPERATIONS {
            let required = listed["operations"][name]["required"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if required.is_empty() {
                continue;
            }
            let message = refused(json!({ "operation": name }));
            for field in &required {
                assert!(
                    message.contains(&format!("`{}`", field.as_str().unwrap())),
                    "{name} {field}: {message}"
                );
            }
            assert!(
                message.contains(&format!("`{name}` lacks")) && message.contains("`operations`"),
                "{message}"
            );
        }
        // Only what is missing, also inside of an argument that is there.
        let message = refused(
            json!({ "operation": "publish", "operationId": "one", "target": { "label": "tile" } }),
        );
        for lacking in [
            "`handle`",
            "`draft`",
            "`evidence`",
            "`target.scope`",
            "`target.audience`",
        ] {
            assert!(message.contains(lacking), "{lacking}: {message}");
        }
        for given in [
            "`operationId`",
            "`target.label`",
            "`target`",
            "`taskId`",
            "`resolver`",
        ] {
            assert!(!message.contains(given), "{given}: {message}");
        }
        // With nothing missing, what is wrong is said as before.
        let message = refused(json!({ "operation": "nodeSchema", "kind": 3 }));
        assert!(message.contains("expected a string"), "{message}");
    }

    /// As the API's own test of the same forms, through the tool.
    #[test]
    fn module_author_takes_a_descriptor_and_a_package_in_one_form() {
        let scratch = tempfile::tempdir().expect("scratch");
        let api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        let mut backend = crate::backend::Headless::with_api(api);
        let mut call = |arguments: Value| call_tool(&mut backend, "module_author", arguments);
        let handle = call(json!({ "operation": "attach" })).structured;
        let ingest = |field: &str, value: Value| {
            let mut asked = json!({ "operation": "ingestResource", "handle": handle, "bytesHex": "636C6970",
                "descriptor": { "id": "clip", "blobDigest": "67905ad3cc2dd52b1f5f6a6d2814de0396618b29b4238b9af5207aeb69936e6d", "kind": "blob", "packing": "allowed" } });
            *asked.pointer_mut(field).expect(field) = value;
            asked
        };
        let open = |field: &str, value: Value| {
            let mut package = json!({ "schemaVersion": 1, "requiredFeatures": [], "definition": { "schemaVersion": 1 },
                "closure": [], "resources": [] });
            package[field] = value;
            json!({ "operation": "openPackage", "handle": handle, "text": package.to_string() })
        };
        for good in [
            ingest("/bytesHex", json!("636c6970")),
            open("closure", json!([])),
        ] {
            let reply = call(good);
            assert!(!reply.is_error, "{:?}", reply.content);
        }
        let mut rows = vec![
            (
                ingest("/descriptor/kind", json!({ "blob": null })),
                "descriptor: kind: ",
            ),
            (
                ingest("/descriptor/kind", json!({ "blob": {} })),
                "descriptor: kind: ",
            ),
            (
                ingest("/descriptor/packing", json!({ "allowed": null })),
                "descriptor: packing: ",
            ),
            (
                ingest("/descriptor/packing", json!({ "allowed": {} })),
                "descriptor: packing: ",
            ),
            (
                ingest(
                    "/descriptor",
                    json!([
                        "clip",
                        "67905ad3cc2dd52b1f5f6a6d2814de0396618b29b4238b9af5207aeb69936e6d",
                        "blob",
                        "allowed"
                    ]),
                ),
                "descriptor: ",
            ),
        ];
        for value in [json!(null), json!(true), json!(0), json!(""), json!({})] {
            rows.push((open("closure", value.clone()), "closure: "));
            rows.push((open("resources", value), "resources: "));
        }
        for (asked, named) in rows {
            let reply = call(asked.clone());
            assert!(reply.is_error, "{asked}");
            let (code, message) = refusal(&reply);
            assert_eq!(code, "invalid", "{message}");
            assert!(
                message.starts_with(&format!("invalidDefinition: {named}")),
                "{message}"
            );
        }
    }

    #[test]
    fn module_author_refuses_an_argument_the_operation_does_not_take() {
        let refused = |arguments: &Value| {
            let (code, message) = refusal(&call_tool(
                &mut Untouched,
                "module_author",
                arguments.clone(),
            ));
            assert_eq!(code, "invalid", "{message}");
            message
        };
        let listed = module_operations();
        for (name, _) in MODULE_OPERATIONS {
            let operation = &listed["operations"][name];
            let fields = operation["properties"].as_object().expect("properties");
            let required = operation["required"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let optional = fields
                .keys()
                .find(|field| !required.contains(&json!(field)));
            // An optional one with its last letter doubled, or one of no use.
            let typo = optional.map_or("timeout".to_owned(), |field| {
                format!("{field}{}", &field[field.len() - 1..])
            });
            let mut asked = json!({ "operation": name });
            for field in &required {
                asked[field.as_str().unwrap()] = json!(null);
            }
            let known = asked.clone();
            asked[&typo] = json!(null);
            let message = refused(&asked);
            assert!(
                message.contains(&format!("`{name}` takes no `{typo}`")),
                "{message}"
            );
            assert!(!message.contains("lacks"), "{message}");
            for field in fields.keys() {
                assert!(
                    message.contains(&format!("`{field}`")),
                    "{name} {field}: {message}"
                );
            }
            if !required.is_empty() {
                let message = refused(&known);
                assert!(!message.contains("takes no"), "{message}");
            }
        }
        // The handle goes with nearly every step, so one too many is let by.
        for (name, given) in [
            ("attach", json!({ "handle": {} })),
            ("discover", json!({ "handle": {} })),
            ("nodeSchema", json!({ "handle": {}, "kind": "operations" })),
        ] {
            assert!(listed["operations"][name]["properties"]["handle"].is_null());
            assert!(check_module_arguments(name, &given).is_ok(), "{name}");
        }
        // A required one spelt wrong is told of from both sides, and what is
        // asked for is not repeated at length.
        let message = refused(
            &json!({ "operation": "readDraft", "handle": {}, "drfat": {}, "é".repeat(1 << 20): 1 }),
        );
        for part in ["takes no", "`drfat`", "lacks", "`draft` ("] {
            assert!(message.contains(part), "{part}: {message}");
        }
        assert!(message.len() <= 4096, "{} bytes", message.len());
        for claimed in ["principal", "actorId", "actor"] {
            let message = refused(&json!({ "operation": "attach", claimed: "owner" }));
            assert!(
                message.contains("a caller cannot name its own principal"),
                "{message}"
            );
        }
    }

    #[test]
    fn module_author_refuses_claimed_principal_and_unknown_operation() {
        let mut backend = Untouched;
        let (code, message) = refusal(&call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "attach", "principal": "owner" }),
        ));
        assert_eq!(code, "invalid");
        assert!(message.contains("principal"), "{message}");

        let (code, message) = refusal(&call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "doTheThing" }),
        ));
        assert_eq!(code, "invalid");
        assert!(message.contains("attach"), "{message}");
    }
    #[test]
    fn module_author_node_schema_and_invalid_definition() {
        let scratch = tempfile::tempdir().expect("scratch");
        let api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        let mut backend = crate::backend::Headless::with_api(api);
        let schema = call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "nodeSchema", "kind": "shape.rectangle" }),
        );
        assert!(!schema.is_error, "{:?}", schema.content);
        let shown = schema.content[0]["text"].as_str().expect("schema text");
        let inner: String = serde_json::from_str(shown).expect("schema string");
        let parsed: Value = serde_json::from_str(&inner).expect("schema json");
        assert_eq!(
            parsed["properties"]["kind"]["const"],
            json!("shape.rectangle")
        );

        let unknown = call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "nodeSchema", "kind": "effect.glow" }),
        );
        assert!(unknown.is_error);

        // A definition the kernel refuses surfaces as the tool's error,
        // never as a silently accepted draft.
        let handle = call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "attach" }),
        )
        .structured
        .expect("handle");
        let bad = call_tool(
            &mut backend,
            "module_author",
            json!({ "operation": "createDraft", "handle": handle, "definition": { "schemaVersion": 1, "nodes": [{ "kind": "shape.rectangle", "id": "r", "version": 1, "surfaceId": "nope", "inputs": {} }] } }),
        );
        assert!(
            bad.is_error,
            "invalid definition must refuse, got {:?}",
            bad.content
        );
    }

    // spectra-scenario: composition-evaluation / Old graph is not silently retimed
    #[test]
    fn module_author_names_the_node_whose_version_it_refuses() {
        let scratch = tempfile::tempdir().expect("scratch");
        let api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        let mut backend = crate::backend::Headless::with_api(api);
        let mut call = |arguments: Value| call_tool(&mut backend, "module_author", arguments);
        let handle = call(json!({ "operation": "attach" })).structured;
        let start = json!({ "schemaVersion": 1,
            "resources": [{ "id": "clip", "blobDigest": "a".repeat(64), "kind": "blob", "packing": "allowed" }],
            "nodes": [{ "kind": "literal.color", "id": "c", "version": 1, "rgba": [1, 0, 0, 1] }],
            "outputs": [{ "id": "o", "node": "c", "port": "value", "ty": { "kind": "color" } }] });
        let draft =
            call(json!({ "operation": "createDraft", "handle": handle, "definition": start }));
        let draft = draft.structured.expect("draft");
        let time = |num: &str| json!({ "num": num, "den": "1" });
        let video = json!({ "kind": "source.video", "id": "old", "version": 3, "resourceId": "clip", "streamIndex": 0,
            "sourceSpan": { "start": time("0"), "end": time("8") }, "moduleStart": time("0"),
            "leafTiming": { "tag": "rateRational", "rate": time("2") }, "colorInterpretation": "metadata" });
        let mut add = |node: &Value| {
            let ops = json!([{ "AddNode": node }]);
            call(
                json!({ "operation": "transformDraft", "handle": handle, "draft": draft, "ops": ops }),
            )
        };
        assert!(!add(&video).is_error, "{:?}", add(&video).content);
        for (kind, version, code, why) in [
            ("source.video", 1, "refused", "source.video@1"),
            ("source.video", 2, "refused", "source.video@2"),
            ("source.video", 4, "invalid", "unsupported version 4"),
            ("compound.timedCall", 1, "refused", "compound.timedCall@1"),
            ("compound.timedCall", 3, "invalid", "unsupported version 3"),
        ] {
            let mut node = video.clone();
            (node["kind"], node["version"]) = (json!(kind), json!(version));
            let (got, message) = refusal(&add(&node));
            assert_eq!(got, code, "{message}");
            assert!(
                message.contains("node old") && message.contains(why),
                "{message}"
            );
        }
        // What cannot be decoded is refused by the same words, and briefly.
        let timed = |version: Value| {
            json!({ "kind": "compound.timedCall", "id": "old", "version": 2,
            "definitionDigest": "d".repeat(64), "outputPort": "pic", "callerStart": time("0"),
            "playbackMap": { "formatVersion": version }, "bindings": {} })
        };
        let mut long = video.clone();
        long["colorInterpretation"] = json!("9".repeat(1 << 20));
        for (node, why) in [
            (timed(json!(-1)), "formatVersion"),
            (timed(json!(2.5)), "formatVersion"),
            (timed(json!(2f64.powi(64))), "formatVersion"),
            (long, "expected"),
        ] {
            let (got, message) = refusal(&add(&node));
            assert_eq!(got, "invalid", "{message}");
            assert!(
                message.contains("node old") && message.contains(why),
                "{message}"
            );
            assert!(message.len() < 1024, "{} bytes", message.len());
        }
    }

    // spectra-scenario: composition-evaluation / Structural validity is insufficient
    #[test]
    fn module_author_refusals_lead_with_their_code() {
        let scratch = tempfile::tempdir().expect("scratch");
        let api = concat_api::Api::with_dirs(
            concat_api::AppDirs {
                config: scratch.path().join("config"),
                data: scratch.path().join("data"),
            },
            std::sync::Arc::new(|_| {}),
        );
        let mut backend = crate::backend::Headless::with_api(api);
        let mut call = |arguments: Value| call_tool(&mut backend, "module_author", arguments);
        let handle = call(json!({ "operation": "attach" })).structured;
        let keys: Vec<Value> = (0..257)
            .map(|at| json!({ "at": at as f64 / 256.0, "value": 1, "ease": { "tag": "linear" } }))
            .collect();
        let curve = |unit: &str| json!({ "kind": "scalar.curve", "id": "n", "version": 2, "unit": unit, "keys": keys, "inputs": {} });
        let glow = json!({ "kind": "effect.glow", "id": "n", "version": 1 });
        for (node, led, named) in [
            (curve("px"), "resourceLimit: ", ["curvePoints", "256"]),
            (glow, "unknownNodeKind: ", ["node n", "effect.glow"]),
            (
                json!({ "kind": "literal.scalar", "id": "n", "version": 1, "value": 1, "unit": { "px": null } }),
                "invalidDefinition: ",
                ["node n", "unit"],
            ),
            (
                curve(&"x".repeat(1 << 20)),
                "invalidDefinition: ",
                ["node n", "expected"],
            ),
        ] {
            let definition = json!({ "schemaVersion": 1, "nodes": [node], "outputs": [] });
            let (code, message) = refusal(&call(
                json!({ "operation": "createDraft", "handle": handle, "definition": definition }),
            ));
            assert_eq!(code, "invalid", "{message}");
            assert!(message.starts_with(led), "{message}");
            assert!(named.iter().all(|part| message.contains(part)), "{message}");
            assert!(message.len() <= 4096, "{} bytes", message.len());
        }
        let (code, message) = refusal(&call(
            json!({ "operation": "nodeSchema", "kind": "effect.glow" }),
        ));
        assert_eq!(code, "invalid", "{message}");
        assert!(message.starts_with("unknownNodeKind: "), "{message}");
    }
}
