// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Named records for everything an import drops or shortens.
//!
//! [`crate::doc`] stays tolerant: a hand-edited or older file still opens.
//! This module sits beside that reader and names, one record at a time,
//! what the tolerant read could not carry over - which kind of record it
//! was, on which timeline, under which original id, why it did not
//! survive (or was shortened), whether its raw text was preserved, and
//! what to do next. The caller receives the losses as a return value;
//! they are never only a log line.
//!
//! Nothing here changes the document format, the version gate, or the
//! set of records `settle` legitimately refuses: this module observes
//! the outcome of [`crate::doc::from_document`] and reports on it. A
//! document from a newer build is refused whole before any settle runs,
//! exactly as the document reader itself refuses it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::doc::{self, DOCUMENT_VERSION};
use crate::model::{ClipKind, Project};

/// What kind of record a loss is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LossKind {
    /// A timeline.
    Timeline,
    /// A track (lane) on a timeline.
    Track,
    /// A clip on a timeline.
    Clip,
    /// An item in the media bin.
    Media,
    /// A custom font.
    Font,
    /// A single kept field merged back into a record.
    Field,
}

impl LossKind {
    /// The stable short name of this kind, used in keys and sorting.
    pub fn name(self) -> &'static str {
        match self {
            LossKind::Timeline => "timeline",
            LossKind::Track => "track",
            LossKind::Clip => "clip",
            LossKind::Media => "media",
            LossKind::Font => "font",
            LossKind::Field => "field",
        }
    }
}

/// Why a record was dropped, or how a surviving record was shortened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LossReason {
    /// The record carried no usable id.
    MissingId,
    /// A record with this id was already kept; this later one was not.
    DuplicateId,
    /// The record is missing a field the reader requires to keep it.
    IncompleteRecord,
    /// The entry is not a record shape this build can read at all.
    UnreadableRecord,
    /// A clip kind this build does not know (kept only as a video, if at
    /// all); the raw kind name is lost in the settled project.
    UnknownClipKind,
    /// The clip's track is not among the surviving tracks.
    TrackMissing,
    /// The clip's media is not among the surviving media items.
    MediaMissing,
    /// The timeline did not survive, taking its records with it.
    TimelineDropped,
    /// The record survived in shortened form: a field that does not
    /// belong to its kind was cleared by settle.
    FieldCleared,
    /// The document's active timeline id named no surviving timeline, so
    /// the first surviving timeline became active instead.
    ActiveTimelineFallback,
    /// A residual record collided with a value already kept; the kept
    /// (older) value stays and the residual is the one recorded here.
    ResidualConflict,
    /// Settle dropped the record for a reason the checks above do not
    /// separate further.
    SettleDropped,
}

impl LossReason {
    /// The stable short name of this reason.
    pub fn name(self) -> &'static str {
        match self {
            LossReason::MissingId => "missing-id",
            LossReason::DuplicateId => "duplicate-id",
            LossReason::IncompleteRecord => "incomplete-record",
            LossReason::UnreadableRecord => "unreadable-record",
            LossReason::UnknownClipKind => "unknown-clip-kind",
            LossReason::TrackMissing => "track-missing",
            LossReason::MediaMissing => "media-missing",
            LossReason::TimelineDropped => "timeline-dropped",
            LossReason::FieldCleared => "field-cleared",
            LossReason::ActiveTimelineFallback => "active-timeline-fallback",
            LossReason::ResidualConflict => "residual-conflict",
            LossReason::SettleDropped => "settle-dropped",
        }
    }

    /// What the caller should do about a loss with this reason.
    pub fn next_step(self) -> &'static str {
        match self {
            LossReason::MissingId => {
                "give the record an id in the source file, or drop it there on purpose"
            }
            LossReason::DuplicateId => {
                "the first record with this id was kept; remove or rename the later one in the source file"
            }
            LossReason::IncompleteRecord => {
                "fill in the missing field in the source file, or remove the record there"
            }
            LossReason::UnreadableRecord => {
                "repair the record's shape in the source file; its raw text was preserved here"
            }
            LossReason::UnknownClipKind => {
                "this build does not know the clip kind; update Concat or convert the clip in the source file - the raw record was preserved here"
            }
            LossReason::TrackMissing => {
                "point the clip at a track that exists, or restore the missing track"
            }
            LossReason::MediaMissing => {
                "restore the media item in the bin, or point the clip at media that exists"
            }
            LossReason::TimelineDropped => {
                "the timeline has no lane that survives; add a track in the source file or remove the timeline there"
            }
            LossReason::FieldCleared => {
                "the field does not belong to this kind of clip and was cleared; move it onto a clip of the right kind if it is still needed"
            }
            LossReason::ActiveTimelineFallback => {
                "set the active timeline to one that exists in the source file"
            }
            LossReason::ResidualConflict => {
                "the value already kept was retained; merge the residual record by hand if both are needed"
            }
            LossReason::SettleDropped => {
                "the record did not survive import; check its track, media and timeline in the source file"
            }
        }
    }
}

/// One dropped or shortened record, named.
#[derive(Clone, Debug, PartialEq)]
pub struct Loss {
    /// What kind of record this was.
    pub kind: LossKind,
    /// The timeline it belonged to, when it belongs to one.
    pub timeline: Option<String>,
    /// Its id in the source document, when it had a usable one.
    pub id: Option<String>,
    /// Why it was dropped, or how it was shortened.
    pub reason: LossReason,
    /// Whether the raw record text is preserved in [`Self::raw`] (and so
    /// is handed back to the caller rather than lost).
    pub kept_text: bool,
    /// The raw source record, verbatim, when preserved.
    pub raw: Option<Value>,
    /// What to do about this loss, in one sentence.
    pub next: &'static str,
    /// A stable key for this loss: same source document, same key, on
    /// every replay. Built from the record's position path in the
    /// source document (timeline position, then position within its
    /// list), then kind, timeline and original id, so keys never
    /// collide between same-id records under different parents. A loss
    /// with no source record position - the active-timeline fallback,
    /// which is about the document's active id rather than an entry in
    /// a list - uses the [`NO_RECORD_POSITION`] marker instead of an
    /// index, so it never collides with a real record either.
    pub stable_key: String,
}

/// A document refused whole before settle could run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportRejected {
    /// The document version is newer than this build writes.
    NewerVersion {
        /// The version the document says it is.
        found: u64,
        /// The newest version this build can import.
        supported: u64,
    },
}

impl std::fmt::Display for ImportRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportRejected::NewerVersion { found, supported } => write!(
                f,
                "document version {found} is newer than this build supports ({supported})"
            ),
        }
    }
}

impl std::error::Error for ImportRejected {}

/// The outcome of an import: the settled project, if the document had
/// anything to open, and one named record per dropped or shortened
/// source record, in a fixed order.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedDocument {
    /// The project [`crate::doc::from_document`] settled, or `None` when
    /// the document had no timeline with a lane to open.
    pub project: Option<Project>,
    /// Every dropped or shortened record, sorted by
    /// (timeline, position, original id). Replaying the same document
    /// yields an equal list.
    pub losses: Vec<Loss>,
}

/// Imports a document, naming every loss.
///
/// A document whose version is newer than [`DOCUMENT_VERSION`] is
/// refused whole, before settle runs, and the input value is left
/// untouched - nothing is read in part and nothing is rewritten.
pub fn import_document(document: &Value) -> Result<ImportedDocument, ImportRejected> {
    let found = doc::document_version(document);
    if found > DOCUMENT_VERSION {
        return Err(ImportRejected::NewerVersion {
            found,
            supported: DOCUMENT_VERSION,
        });
    }
    let project = doc::from_document(document);
    let losses = collect_losses(document, project.as_ref());
    Ok(ImportedDocument { project, losses })
}

/// Names every record `document` lost on its way to `project`.
///
/// `project` is the settled outcome (see [`import_document`]); passing
/// `None` names every record the reader could not open at all. The
/// result is sorted by (timeline, position, original id), so the same
/// inputs always produce an equal list.
pub fn collect_losses(document: &Value, project: Option<&Project>) -> Vec<Loss> {
    let mut losses = Vec::new();
    let known_kinds = known_clip_kinds();
    let settled_media: BTreeSet<String> = project
        .map(|p| p.media.iter().map(|item| item.id.clone()).collect())
        .unwrap_or_default();

    collect_media_losses(document, project, &mut losses);
    collect_font_losses(document, &mut losses);
    collect_timeline_losses(document, project, &known_kinds, &settled_media, &mut losses);
    collect_active_fallback(document, project, &mut losses);

    sort_losses(&mut losses);
    losses
}

fn collect_media_losses(document: &Value, project: Option<&Project>, losses: &mut Vec<Loss>) {
    let mut remaining = id_counts(
        project
            .map(|p| p.media.iter().map(|m| m.id.as_str()).collect())
            .unwrap_or_default(),
    );
    for (index, entry) in list_entries(document, "media").iter().enumerate() {
        if !entry.is_object() {
            losses.push(make_loss(
                LossKind::Media,
                None,
                None,
                LossReason::UnreadableRecord,
                Some(entry.clone()),
                None,
                index,
            ));
        } else if let Some(id) = usable_id(entry) {
            if !take(&mut remaining, id) {
                losses.push(make_loss(
                    LossKind::Media,
                    None,
                    Some(id.to_owned()),
                    LossReason::SettleDropped,
                    Some(entry.clone()),
                    None,
                    index,
                ));
            }
        } else {
            losses.push(make_loss(
                LossKind::Media,
                None,
                None,
                LossReason::MissingId,
                Some(entry.clone()),
                None,
                index,
            ));
        }
    }
}

fn collect_font_losses(document: &Value, losses: &mut Vec<Loss>) {
    for (index, entry) in list_entries(document, "fonts").iter().enumerate() {
        if !entry.is_object() {
            losses.push(make_loss(
                LossKind::Font,
                None,
                None,
                LossReason::UnreadableRecord,
                Some(entry.clone()),
                None,
                index,
            ));
            continue;
        }
        let family = entry.get("family").and_then(Value::as_str).unwrap_or("");
        let path = entry.get("path").and_then(Value::as_str).unwrap_or("");
        if family.is_empty() || path.is_empty() {
            losses.push(make_loss(
                LossKind::Font,
                None,
                (!family.is_empty()).then(|| family.to_owned()),
                LossReason::IncompleteRecord,
                Some(entry.clone()),
                None,
                index,
            ));
        }
    }
}

fn collect_timeline_losses(
    document: &Value,
    project: Option<&Project>,
    known_kinds: &[String],
    settled_media: &BTreeSet<String>,
    losses: &mut Vec<Loss>,
) {
    let raw_timelines = raw_timelines(document, project);
    // Ids already attributed to a settled timeline, in source order.
    // Settle keeps the first raw timeline that survives and drops every
    // later one with the same id, so attribution must follow that order
    // rather than matching every raw entry to the settled id.
    let mut claimed_timelines: BTreeSet<String> = BTreeSet::new();
    for (index, raw_timeline) in raw_timelines.iter().enumerate() {
        if !raw_timeline.is_object() {
            losses.push(make_loss(
                LossKind::Timeline,
                None,
                None,
                LossReason::UnreadableRecord,
                Some(raw_timeline.clone()),
                Some(index),
                index,
            ));
            continue;
        }
        let timeline_id = usable_id(raw_timeline).map(str::to_owned);
        let settled_by_id = timeline_id
            .as_deref()
            .and_then(|id| project.and_then(|p| p.timelines.iter().find(|t| t.id == id)));
        let reason = match timeline_id.as_deref() {
            None => Some(LossReason::MissingId),
            Some(id) if claimed_timelines.contains(id) => Some(LossReason::DuplicateId),
            Some(_) if !raw_timeline_has_a_lane(raw_timeline) => Some(LossReason::TimelineDropped),
            Some(id) => {
                claimed_timelines.insert(id.to_owned());
                settled_by_id
                    .is_none()
                    .then_some(LossReason::TimelineDropped)
            }
        };
        let settled = if reason.is_none() {
            settled_by_id
        } else {
            None
        };
        if let Some(reason) = reason {
            losses.push(make_loss(
                LossKind::Timeline,
                timeline_id.clone(),
                timeline_id.clone(),
                reason,
                Some(raw_timeline.clone()),
                Some(index),
                index,
            ));
        }
        let timeline_gone = settled.is_none();
        // Children of a timeline that did not survive cannot match the
        // surviving timeline's records, even under the same ids.
        let child_settled = if timeline_gone {
            None
        } else {
            settled.map(|v| &**v)
        };
        collect_track_losses(
            raw_timeline,
            timeline_id.as_deref(),
            child_settled,
            timeline_gone,
            index,
            losses,
        );
        collect_clip_losses(
            raw_timeline,
            timeline_id.as_deref(),
            child_settled,
            timeline_gone,
            known_kinds,
            settled_media,
            index,
            losses,
        );
    }
}

fn collect_track_losses(
    raw_timeline: &Value,
    timeline_id: Option<&str>,
    settled: Option<&crate::model::Timeline>,
    timeline_gone: bool,
    timeline_index: usize,
    losses: &mut Vec<Loss>,
) {
    let mut remaining = id_counts(
        settled
            .map(|t| t.tracks.iter().map(|track| track.id.as_str()).collect())
            .unwrap_or_default(),
    );
    let mut occurrences: BTreeMap<String, usize> = BTreeMap::new();
    for (index, entry) in list_entries(raw_timeline, "tracks").iter().enumerate() {
        if !entry.is_object() {
            losses.push(make_loss_on(
                LossKind::Track,
                timeline_id,
                None,
                LossReason::UnreadableRecord,
                Some(entry.clone()),
                Some(timeline_index),
                index,
            ));
            continue;
        }
        let Some(id) = usable_id(entry) else {
            losses.push(make_loss_on(
                LossKind::Track,
                timeline_id,
                None,
                LossReason::MissingId,
                Some(entry.clone()),
                Some(timeline_index),
                index,
            ));
            continue;
        };
        let occurrence = occurrences.entry(id.to_owned()).or_insert(0);
        *occurrence += 1;
        let occurrence = *occurrence;
        if take(&mut remaining, id) {
            continue;
        }
        let reason = if occurrence > 1 && !timeline_gone {
            LossReason::DuplicateId
        } else {
            LossReason::SettleDropped
        };
        let mut loss = make_loss_on(
            LossKind::Track,
            timeline_id,
            Some(id.to_owned()),
            reason,
            Some(entry.clone()),
            Some(timeline_index),
            index,
        );
        if reason == LossReason::DuplicateId {
            loss.next = "the first track with this id was kept, and clips naming it stay on the kept track; remove or rename the later track in the source file";
        }
        losses.push(loss);
    }
}

fn collect_clip_losses(
    raw_timeline: &Value,
    timeline_id: Option<&str>,
    settled: Option<&crate::model::Timeline>,
    timeline_gone: bool,
    known_kinds: &[String],
    settled_media: &BTreeSet<String>,
    timeline_index: usize,
    losses: &mut Vec<Loss>,
) {
    let mut settled_by_id: BTreeMap<String, Vec<&crate::model::Clip>> = BTreeMap::new();
    if let Some(timeline) = settled {
        for clip in &timeline.clips {
            settled_by_id.entry(clip.id.clone()).or_default().push(clip);
        }
    }
    let mut occurrences: BTreeMap<String, usize> = BTreeMap::new();
    let mut remaining = id_counts(
        settled
            .map(|t| t.clips.iter().map(|c| c.id.as_str()).collect())
            .unwrap_or_default(),
    );
    let settled_tracks: BTreeSet<String> = settled
        .map(|t| t.tracks.iter().map(|track| track.id.clone()).collect())
        .unwrap_or_default();
    for (index, entry) in list_entries(raw_timeline, "clips").iter().enumerate() {
        if !entry.is_object() {
            losses.push(make_loss_on(
                LossKind::Clip,
                timeline_id,
                None,
                LossReason::UnreadableRecord,
                Some(entry.clone()),
                Some(timeline_index),
                index,
            ));
            continue;
        }
        let Some(id) = usable_id(entry) else {
            losses.push(make_loss_on(
                LossKind::Clip,
                timeline_id,
                None,
                LossReason::MissingId,
                Some(entry.clone()),
                Some(timeline_index),
                index,
            ));
            continue;
        };
        let raw_kind = entry.get("kind").and_then(Value::as_str).unwrap_or("video");
        let unknown_kind = is_unknown_kind(entry, known_kinds);
        let occurrence = occurrences.entry(id.to_owned()).or_insert(0);
        *occurrence += 1;
        let occurrence = *occurrence;
        if take(&mut remaining, id) {
            // Settle keeps surviving clips in source order, so the
            // n-th raw clip with this id is the n-th settled one.
            let settled_clip = settled_by_id
                .get(id)
                .and_then(|clips| clips.get(occurrence - 1))
                .copied();
            if unknown_kind {
                losses.push(make_loss_on(
                    LossKind::Clip,
                    timeline_id,
                    Some(id.to_owned()),
                    LossReason::UnknownClipKind,
                    Some(entry.clone()),
                    Some(timeline_index),
                    index,
                ));
            } else if field_was_cleared(entry, settled_clip) {
                losses.push(make_loss_on(
                    LossKind::Clip,
                    timeline_id,
                    Some(id.to_owned()),
                    LossReason::FieldCleared,
                    Some(entry.clone()),
                    Some(timeline_index),
                    index,
                ));
            }
            continue;
        }
        let reason = clip_drop_reason(
            entry,
            raw_kind,
            unknown_kind,
            timeline_gone,
            &settled_tracks,
            settled_media,
        );
        losses.push(make_loss_on(
            LossKind::Clip,
            timeline_id,
            Some(id.to_owned()),
            reason,
            Some(entry.clone()),
            Some(timeline_index),
            index,
        ));
    }
}

fn clip_drop_reason(
    entry: &Value,
    raw_kind: &str,
    unknown_kind: bool,
    timeline_gone: bool,
    settled_tracks: &BTreeSet<String>,
    settled_media: &BTreeSet<String>,
) -> LossReason {
    if timeline_gone {
        return LossReason::SettleDropped;
    }
    if unknown_kind {
        return LossReason::UnknownClipKind;
    }
    let track_id = entry.get("trackId").and_then(Value::as_str).unwrap_or("");
    if !settled_tracks.contains(track_id) {
        return LossReason::TrackMissing;
    }
    if matches!(raw_kind, "video" | "audio" | "image") {
        let media_id = entry.get("mediaId").and_then(Value::as_str).unwrap_or("");
        if !settled_media.contains(media_id) {
            return LossReason::MediaMissing;
        }
    }
    LossReason::SettleDropped
}

fn collect_active_fallback(document: &Value, project: Option<&Project>, losses: &mut Vec<Loss>) {
    let (Some(raw_active), Some(project)) = (
        document.get("activeTimelineId").and_then(Value::as_str),
        project,
    ) else {
        return;
    };
    if project.timelines.iter().any(|t| t.id == raw_active) {
        return;
    }
    losses.push(Loss {
        kind: LossKind::Timeline,
        timeline: Some(raw_active.to_owned()),
        id: Some(raw_active.to_owned()),
        reason: LossReason::ActiveTimelineFallback,
        kept_text: false,
        raw: None,
        next: LossReason::ActiveTimelineFallback.next_step(),
        stable_key: format!(
            "000000/{NO_RECORD_POSITION}/{}:{raw_active}:{raw_active}",
            LossKind::Timeline.name()
        ),
    });
}

/// Position-path segment for a loss that has no source record position.
/// Not numeric, so it can never equal a real list index.
const NO_RECORD_POSITION: &str = "fallback";

/// Whether settle can keep any lane from this raw timeline: it drops the
/// timeline when no track with a usable id remains. This mirrors the one
/// condition [`crate::doc::from_document`] uses before it deduplicates
/// timeline ids, so attribution here can tell a dropped timeline from a
/// later duplicate that survived.
fn raw_timeline_has_a_lane(raw_timeline: &Value) -> bool {
    list_entries(raw_timeline, "tracks")
        .iter()
        .any(|track| usable_id(track).is_some())
}

/// The raw timeline entries to assess: the document's own `timelines`,
/// or - for a document from before multiple timelines - the one
/// timeline the flat top-level fields stood for.
fn raw_timelines(document: &Value, project: Option<&Project>) -> Vec<Value> {
    if let Some(timelines) = document
        .get("timelines")
        .and_then(Value::as_array)
        .filter(|entries| !entries.is_empty())
    {
        return timelines.clone();
    }
    let tracks = list_entries(document, "tracks");
    if tracks.is_empty() {
        return Vec::new();
    }
    let id = project
        .map(|p| p.active_timeline_id.as_str())
        .filter(|id| !id.is_empty())
        .unwrap_or("TL1")
        .to_owned();
    vec![serde_json::json!({
        "id": id,
        "tracks": tracks,
        "clips": list_entries(document, "clips"),
    })]
}

fn list_entries<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn usable_id(entry: &Value) -> Option<&str> {
    entry
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
}

fn id_counts(ids: Vec<&str>) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for id in ids {
        *counts.entry(id.to_owned()).or_insert(0) += 1;
    }
    counts
}

fn take(counts: &mut BTreeMap<String, usize>, id: &str) -> bool {
    let Some(count) = counts.get_mut(id) else {
        return false;
    };
    if *count == 0 {
        return false;
    }
    *count -= 1;
    true
}

fn known_clip_kinds() -> Vec<String> {
    [
        ClipKind::Video,
        ClipKind::Audio,
        ClipKind::Image,
        ClipKind::Text,
        ClipKind::Layer,
        ClipKind::SoundLayer,
        ClipKind::Shape,
        ClipKind::Transition,
        ClipKind::ChapterOverlay,
    ]
    .into_iter()
    .filter_map(|kind| {
        serde_json::to_value(kind)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
    })
    .collect()
}

fn is_unknown_kind(entry: &Value, known_kinds: &[String]) -> bool {
    match entry.get("kind") {
        None | Some(Value::Null) => false,
        Some(Value::String(kind)) => !known_kinds.iter().any(|known| known == kind),
        Some(_) => true,
    }
}

/// Whether this surviving clip was shortened: a block or reference the
/// source carried is gone from the settled clip (settle clears blocks
/// a kind does not carry and can drop out-of-range keys), so comparing
/// the source entry against the actual settled clip names the loss.
fn field_was_cleared(entry: &Value, settled: Option<&crate::model::Clip>) -> bool {
    let Some(settled) = settled else {
        return false;
    };
    let has_media_id = entry
        .get("mediaId")
        .and_then(Value::as_str)
        .is_some_and(|id| !id.is_empty());
    let raw_keys = entry
        .get("keys")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    (has_media_id && settled.media_id.is_empty())
        || (has_block(entry, "text") && settled.text.is_none())
        || (has_block(entry, "shape") && settled.shape.is_none())
        || (has_block(entry, "chapterOverlay") && settled.chapter_overlay.is_none())
        || raw_keys > settled.keys.len()
}

fn has_block(entry: &Value, key: &str) -> bool {
    matches!(entry.get(key), Some(value) if !value.is_null())
}

fn make_loss_on(
    kind: LossKind,
    timeline: Option<&str>,
    id: Option<String>,
    reason: LossReason,
    raw: Option<Value>,
    scope: Option<usize>,
    index: usize,
) -> Loss {
    make_loss(
        kind,
        timeline.map(str::to_owned),
        id,
        reason,
        raw,
        scope,
        index,
    )
}

fn make_loss(
    kind: LossKind,
    timeline: Option<String>,
    id: Option<String>,
    reason: LossReason,
    raw: Option<Value>,
    scope: Option<usize>,
    index: usize,
) -> Loss {
    let kept_text = raw.is_some();
    // Position path first, zero-padded, so the key sorts by source
    // position and same-id records under different parents differ.
    let stable_key = format!(
        "{:06}/{index:06}/{}:{}:{}",
        scope.unwrap_or(0),
        kind.name(),
        timeline.as_deref().unwrap_or(""),
        id.as_deref().unwrap_or("")
    );
    Loss {
        kind,
        next: reason.next_step(),
        timeline,
        id,
        reason,
        kept_text,
        raw,
        stable_key,
    }
}

/// The (timeline, position, id) order the design fixes: losses sort by
/// the timeline they belong to, then by their position path in the
/// source document, then by original id.
fn loss_order(loss: &Loss) -> (&str, &str, &str, &str) {
    let mut position = loss.stable_key.splitn(3, '/');
    let scope = position.next().unwrap_or("");
    let index = position.next().unwrap_or("");
    (
        loss.timeline.as_deref().unwrap_or(""),
        scope,
        index,
        loss.id.as_deref().unwrap_or(""),
    )
}

fn sort_losses(losses: &mut [Loss]) {
    losses.sort_by(|a, b| {
        loss_order(a)
            .cmp(&loss_order(b))
            .then_with(|| a.stable_key.cmp(&b.stable_key))
    });
}

/// The outcome of merging residual records into a kept list.
#[derive(Clone, Debug, PartialEq)]
pub struct ResidualMerge {
    /// Residual records whose ids were all new, in source order.
    pub kept: Vec<Value>,
    /// One loss per residual that collided with a kept id, in the same
    /// fixed order as [`collect_losses`].
    pub losses: Vec<Loss>,
}

/// Merges residual records (raw records kept from an earlier import)
/// behind the values already kept.
///
/// A residual whose id is already among `existing_ids` - or was kept
/// from an earlier residual in this same merge - collides: the kept
/// (older) value stays, the residual does not join the list, and the
/// collision is recorded as a [`LossReason::ResidualConflict`] loss
/// with the residual's raw text preserved on the loss. Residuals
/// without an id cannot collide and are kept verbatim.
pub fn merge_residuals(
    existing_ids: &[String],
    residuals: &[Value],
    kind: LossKind,
    timeline: Option<&str>,
) -> ResidualMerge {
    let mut kept_ids: BTreeSet<String> = existing_ids.iter().cloned().collect();
    let mut kept = Vec::new();
    let mut losses = Vec::new();
    for (index, residual) in residuals.iter().enumerate() {
        match usable_id(residual) {
            Some(id) if kept_ids.contains(id) => losses.push(make_loss_on(
                kind,
                timeline,
                Some(id.to_owned()),
                LossReason::ResidualConflict,
                Some(residual.clone()),
                None,
                index,
            )),
            Some(id) => {
                kept_ids.insert(id.to_owned());
                kept.push(residual.clone());
            }
            None => kept.push(residual.clone()),
        }
    }
    sort_losses(&mut losses);
    ResidualMerge { kept, losses }
}

/// The outcome of merging incoming kept fields into fields already kept.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMerge {
    /// The merged fields: on a key conflict the earlier value wins.
    pub fields: serde_json::Map<String, Value>,
    /// One loss per conflicting key, in the same fixed order as
    /// [`collect_losses`].
    pub losses: Vec<Loss>,
}

/// Merges `incoming` fields behind the fields already `kept`.
///
/// Unknown fields are written back, but on a key already present with
/// a different value the earlier (kept) value stays and the conflict
/// is recorded - the new value is never silently preferred. A key
/// repeated with an equal value is not a conflict.
pub fn merge_fields(
    kept: &serde_json::Map<String, Value>,
    incoming: &serde_json::Map<String, Value>,
    timeline: Option<&str>,
) -> FieldMerge {
    let mut fields = kept.clone();
    let mut losses = Vec::new();
    for (index, (key, value)) in incoming.iter().enumerate() {
        match fields.get(key) {
            None => {
                fields.insert(key.clone(), value.clone());
            }
            Some(existing) if existing == value => {}
            Some(_) => losses.push(make_loss_on(
                LossKind::Field,
                timeline,
                Some(key.clone()),
                LossReason::ResidualConflict,
                Some(value.clone()),
                None,
                index,
            )),
        }
    }
    sort_losses(&mut losses);
    FieldMerge { fields, losses }
}

#[cfg(test)]
mod tests;
