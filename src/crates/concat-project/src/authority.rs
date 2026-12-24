// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! M0 document authority: authenticated handles, a strict command subset,
//! canonical intent digests, full-diff scope, prepared snapshots, receipts,
//! cancellation and conditional receipt undo.
//!
//! The core is headless and transport-free. A [`Principal`] is never read
//! from a request payload: the transport-facing caller authenticates the
//! connection and puts the principal on the [`DocumentHandle`] it hands in.
//! Nothing here claims cross-crash exactly-once execution; an epoch change
//! retires every identity of the old epoch.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::commands::{ClipPatch, Command};
use crate::editor::Editor;
use crate::model::{Clip, Project, Timeline};

/// The deepest legal `Batch` nesting in the M0 command subset.
pub const MAX_BATCH_DEPTH: usize = 4;
/// The most commands one intent may carry, counting nested ones.
pub const MAX_BATCH_COMMANDS: usize = 64;
/// The largest canonical intent, in bytes.
pub const MAX_INTENT_BYTES: usize = 16 * 1024;

/// Who a call is made as. The owner is the process that holds the window;
/// a delegated principal is a worker acting under an explicit grant.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Principal {
    /// The trusted owner of the live document.
    Owner,
    /// A delegated caller, named by the grant's own id.
    Delegated(String),
}

impl Principal {
    /// Whether this is the trusted owner.
    pub fn is_owner(&self) -> bool {
        matches!(self, Principal::Owner)
    }
}

impl fmt::Display for Principal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Principal::Owner => f.write_str("owner"),
            Principal::Delegated(id) => write!(f, "delegated:{id}"),
        }
    }
}

/// A live document's stable identity, independent of any attach handle.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AuthorityId(pub String);

/// One life of an authority. A restart makes a new epoch, and old
/// operation identities never count in it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Epoch(pub u64);

/// One way into the server. Delivery entries are authorized separately
/// from document mutations: a clip grant is not a search or event grant.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryPoint {
    /// A scoped read of the document.
    Read,
    /// Server-side preparation.
    Prepare,
    /// Atomic submission.
    Submit,
    /// Reading an own-operation outcome.
    Operation,
    /// Cancelling an operation.
    Cancel,
    /// Revoking a task authorization.
    RevokeTask,
    /// Undoing a top receipt.
    UndoReceipt,
    /// Issuing a principal grant.
    Grant,
    /// Issuing a task authorization.
    GrantTask,
    /// Catalogue or Jev search, including every asynchronous branch it starts.
    Search,
    /// Event delivery to a subscriber, including deferred replies.
    Event,
    /// Artifact access: exports, previews, thumbnails and media files.
    Artifact,
}

impl EntryPoint {
    /// Every entry, in a fixed order.
    pub const ALL: [EntryPoint; 12] = [
        EntryPoint::Read,
        EntryPoint::Prepare,
        EntryPoint::Submit,
        EntryPoint::Operation,
        EntryPoint::Cancel,
        EntryPoint::RevokeTask,
        EntryPoint::UndoReceipt,
        EntryPoint::Grant,
        EntryPoint::GrantTask,
        EntryPoint::Search,
        EntryPoint::Event,
        EntryPoint::Artifact,
    ];
}

/// What a principal may reach in the document.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopeGrant {
    /// Every clip, timeline and media entry.
    pub all_clips: bool,
    /// The clips named when `all_clips` is false.
    pub clips: BTreeSet<String>,
    /// May delete clips.
    pub may_delete: bool,
    /// May ask a deletion to ripple.
    pub may_ripple: bool,
    /// May change a timeline's own fields (name, frame, markers, tracks).
    pub may_change_timeline: bool,
    /// The non-document entries this principal may use. Document mutations
    /// still have to pass their own scope check.
    pub entries: BTreeSet<EntryPoint>,
}

impl ScopeGrant {
    /// The owner's grant: everything.
    pub fn owner() -> Self {
        ScopeGrant {
            all_clips: true,
            clips: BTreeSet::new(),
            may_delete: true,
            may_ripple: true,
            may_change_timeline: true,
            entries: EntryPoint::ALL.into_iter().collect(),
        }
    }

    /// A read-mostly grant over named clips.
    pub fn over(clips: impl IntoIterator<Item = String>) -> Self {
        ScopeGrant {
            all_clips: false,
            clips: clips.into_iter().collect(),
            may_delete: false,
            may_ripple: false,
            may_change_timeline: false,
            // The document entries a scoped editor needs; search, events and
            // artifacts are not among them.
            entries: [
                EntryPoint::Read,
                EntryPoint::Prepare,
                EntryPoint::Submit,
                EntryPoint::Operation,
                EntryPoint::Cancel,
                EntryPoint::UndoReceipt,
            ]
            .into_iter()
            .collect(),
        }
    }

    /// The same grant, allowed to delete and ripple.
    pub fn deleting(mut self) -> Self {
        self.may_delete = true;
        self
    }

    /// The same grant, allowed to ripple a deletion.
    pub fn rippling(mut self) -> Self {
        self.may_ripple = true;
        self
    }

    /// The same grant with exactly these delivery entries added.
    pub fn with_entries(mut self, entries: impl IntoIterator<Item = EntryPoint>) -> Self {
        self.entries.extend(entries);
        self
    }

    /// The same grant with these entries taken away.
    pub fn without_entries(mut self, entries: impl IntoIterator<Item = EntryPoint>) -> Self {
        for entry in entries {
            self.entries.remove(&entry);
        }
        self
    }

    /// Whether the grant names one entry.
    pub fn allows(&self, entry: EntryPoint) -> bool {
        self.entries.contains(&entry)
    }

    /// Whether one clip is inside the grant.
    pub fn permits_clip(&self, clip_id: &str) -> bool {
        self.all_clips || self.clips.contains(clip_id)
    }

    /// Whether the whole persistent diff is inside the grant.
    pub fn permits(&self, diff: &DocumentDiff) -> bool {
        if self.all_clips {
            return true;
        }
        if diff.media_changed || diff.fonts_changed || diff.active_timeline_changed {
            return false;
        }
        if !diff.added_timelines.is_empty() || !diff.removed_timelines.is_empty() {
            return false;
        }
        if !self.may_change_timeline && !diff.changed_timelines.is_empty() {
            return false;
        }
        diff.added_clips
            .iter()
            .chain(&diff.removed_clips)
            .chain(&diff.changed_clips)
            .all(|clip| self.permits_clip(clip))
    }
}

/// A caller-bound reference to the live document. It is not a ledger key.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentHandle {
    /// The live document's stable identity.
    pub authority: AuthorityId,
    /// The epoch this handle was attached in.
    pub epoch: Epoch,
    /// The authenticated caller.
    pub principal: Principal,
    /// What the caller may reach.
    pub scope: ScopeGrant,
}

/// The M0 shared submission subset: opacity-only clip updates, deletions
/// with an explicit grant, and bounded batches of those.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum AuthorityCommand {
    /// Set one clip's opacity, and nothing else.
    SetOpacity {
        /// The clip.
        clip_id: String,
        /// The new opacity, in `0..=1`.
        opacity: f64,
    },
    /// Remove clips, optionally closing the gap.
    RemoveClips {
        /// The clips.
        clip_ids: Vec<String>,
        /// Whether later clips close the gap.
        ripple: bool,
    },
    /// Nested commands, applied all or nothing.
    Batch {
        /// The members.
        commands: Vec<AuthorityCommand>,
    },
}

impl AuthorityCommand {
    /// How many commands this holds, counting nested ones.
    pub fn count(&self) -> usize {
        match self {
            AuthorityCommand::Batch { commands } => {
                1 + commands.iter().map(AuthorityCommand::count).sum::<usize>()
            }
            _ => 1,
        }
    }

    /// The nesting depth: one for a leaf.
    pub fn depth(&self) -> usize {
        match self {
            AuthorityCommand::Batch { commands } => {
                1 + commands
                    .iter()
                    .map(AuthorityCommand::depth)
                    .max()
                    .unwrap_or(0)
            }
            _ => 1,
        }
    }

    /// Every clip id the command names.
    pub fn clip_ids(&self) -> BTreeSet<&str> {
        let mut ids = BTreeSet::new();
        self.collect_clip_ids(&mut ids);
        ids
    }

    fn collect_clip_ids<'a>(&'a self, ids: &mut BTreeSet<&'a str>) {
        match self {
            AuthorityCommand::SetOpacity { clip_id, .. } => {
                ids.insert(clip_id.as_str());
            }
            AuthorityCommand::RemoveClips { clip_ids, .. } => {
                ids.extend(clip_ids.iter().map(String::as_str));
            }
            AuthorityCommand::Batch { commands } => {
                for command in commands {
                    command.collect_clip_ids(ids);
                }
            }
        }
    }

    /// Whether this command asks for a ripple.
    pub fn ripples(&self) -> bool {
        match self {
            AuthorityCommand::RemoveClips { ripple, .. } => *ripple,
            AuthorityCommand::Batch { commands } => commands.iter().any(AuthorityCommand::ripples),
            _ => false,
        }
    }

    /// Whether this command deletes anything.
    pub fn deletes(&self) -> bool {
        match self {
            AuthorityCommand::RemoveClips { .. } => true,
            AuthorityCommand::Batch { commands } => commands.iter().any(AuthorityCommand::deletes),
            _ => false,
        }
    }

    fn into_command(self) -> Command {
        match self {
            AuthorityCommand::SetOpacity { clip_id, opacity } => Command::UpdateClip {
                clip_id,
                patch: ClipPatch {
                    opacity: Some(opacity),
                    ..ClipPatch::default()
                },
            },
            AuthorityCommand::RemoveClips { clip_ids, ripple } => {
                Command::RemoveClips { clip_ids, ripple }
            }
            AuthorityCommand::Batch { commands } => Command::Batch {
                commands: commands
                    .into_iter()
                    .map(AuthorityCommand::into_command)
                    .collect(),
            },
        }
    }
}

/// What an operation means, canonicalised: the payload digest is over this
/// and never over a rotating credential or a transient prepared handle.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Intent {
    /// Edit or a receipt undo.
    pub kind: IntentKind,
    /// What the operation is about - a document, a clip set, or a receipt.
    pub semantic_target: String,
    /// The task grant it runs under, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// The public revision it was prepared against.
    pub base_revision: u64,
    /// The commands.
    #[serde(default)]
    pub commands: Vec<AuthorityCommand>,
    /// Operations that must have committed first.
    #[serde(default)]
    pub dependencies: Vec<String>,
}

/// What kind of operation an intent describes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IntentKind {
    /// An ordinary shared edit.
    Edit,
    /// Undo of one committed receipt.
    ReceiptUndo,
}

impl Intent {
    /// Checks the strict subset's own limits and field values.
    pub fn validate(&self) -> Result<(), AuthorityError> {
        match self.kind {
            IntentKind::Edit if self.commands.is_empty() => {
                return Err(AuthorityError::InvalidCommand(
                    "an edit needs at least one command".to_owned(),
                ));
            }
            IntentKind::ReceiptUndo if !self.commands.is_empty() => {
                return Err(AuthorityError::InvalidCommand(
                    "a receipt undo carries no commands".to_owned(),
                ));
            }
            _ => {}
        }
        if self.semantic_target.trim().is_empty() {
            return Err(AuthorityError::InvalidCommand(
                "the semantic target is empty".to_owned(),
            ));
        }
        let count: usize = self.commands.iter().map(AuthorityCommand::count).sum();
        if count > MAX_BATCH_COMMANDS {
            return Err(AuthorityError::InvalidCommand(
                "too many commands".to_owned(),
            ));
        }
        for command in &self.commands {
            if command.depth() > MAX_BATCH_DEPTH {
                return Err(AuthorityError::InvalidCommand(
                    "batch nesting is too deep".to_owned(),
                ));
            }
            validate_command(command)?;
        }
        if self.canonical().len() > MAX_INTENT_BYTES {
            return Err(AuthorityError::InvalidCommand(
                "the intent is too large".to_owned(),
            ));
        }
        Ok(())
    }

    /// The deterministic text the digest is taken over.
    pub fn canonical(&self) -> String {
        let mut dependencies = self.dependencies.clone();
        dependencies.sort();
        dependencies.dedup();
        let commands = serde_json::to_string(&self.commands).expect("authority commands serialize");
        format!(
            "document-authority/v1\nkind={}\ntarget={}\ntask={}\nbase={}\ndependencies={}\ncommands={commands}",
            match self.kind {
                IntentKind::Edit => "edit",
                IntentKind::ReceiptUndo => "receiptUndo",
            },
            self.semantic_target,
            self.task_id.as_deref().unwrap_or(""),
            self.base_revision,
            dependencies.join(","),
        )
    }

    /// The payload digest: stable across credentials and prepared handles.
    pub fn digest(&self) -> String {
        fnv1a_hex(self.canonical().as_bytes())
    }
}

fn validate_command(command: &AuthorityCommand) -> Result<(), AuthorityError> {
    match command {
        AuthorityCommand::SetOpacity { clip_id, opacity } => {
            if clip_id.trim().is_empty() {
                return Err(AuthorityError::InvalidCommand(
                    "an opacity update names no clip".to_owned(),
                ));
            }
            if !opacity.is_finite() || !(0.0..=1.0).contains(opacity) {
                return Err(AuthorityError::InvalidCommand(
                    "opacity is outside 0..=1".to_owned(),
                ));
            }
        }
        AuthorityCommand::RemoveClips { clip_ids, .. } => {
            if clip_ids.is_empty() || clip_ids.iter().any(|id| id.trim().is_empty()) {
                return Err(AuthorityError::InvalidCommand(
                    "a deletion names no clip".to_owned(),
                ));
            }
            let unique: BTreeSet<&str> = clip_ids.iter().map(String::as_str).collect();
            if unique.len() != clip_ids.len() {
                return Err(AuthorityError::InvalidCommand(
                    "a deletion names a clip twice".to_owned(),
                ));
            }
        }
        AuthorityCommand::Batch { commands } => {
            if commands.is_empty() {
                return Err(AuthorityError::InvalidCommand("an empty batch".to_owned()));
            }
            for command in commands {
                validate_command(command)?;
            }
        }
    }
    Ok(())
}

/// A 64-bit FNV-1a digest as sixteen lower-case hex digits. Not a
/// cryptographic hash; the intent is a local identity, not a signature.
pub fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Every persistent difference between two documents, by identity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentDiff {
    /// Clips that appeared.
    pub added_clips: BTreeSet<String>,
    /// Clips that vanished.
    pub removed_clips: BTreeSet<String>,
    /// Clips whose content changed, moved or changed keys.
    pub changed_clips: BTreeSet<String>,
    /// Timelines that appeared.
    pub added_timelines: BTreeSet<String>,
    /// Timelines that vanished.
    pub removed_timelines: BTreeSet<String>,
    /// Timelines whose own fields changed (name, frame, markers, tracks).
    pub changed_timelines: BTreeSet<String>,
    /// The media bin changed.
    pub media_changed: bool,
    /// The font list changed.
    pub fonts_changed: bool,
    /// The active timeline changed.
    pub active_timeline_changed: bool,
}

impl DocumentDiff {
    /// Whether nothing persistent changed.
    pub fn is_empty(&self) -> bool {
        self.added_clips.is_empty()
            && self.removed_clips.is_empty()
            && self.changed_clips.is_empty()
            && self.added_timelines.is_empty()
            && self.removed_timelines.is_empty()
            && self.changed_timelines.is_empty()
            && !self.media_changed
            && !self.fonts_changed
            && !self.active_timeline_changed
    }

    /// A short, non-secret description for a refusal.
    pub fn summary(&self) -> String {
        format!(
            "clips +{} -{} ~{}; timelines +{} -{} ~{}; media {}; fonts {}; active {}",
            self.added_clips.len(),
            self.removed_clips.len(),
            self.changed_clips.len(),
            self.added_timelines.len(),
            self.removed_timelines.len(),
            self.changed_timelines.len(),
            self.media_changed,
            self.fonts_changed,
            self.active_timeline_changed,
        )
    }
}

fn clips(timeline: &Timeline) -> BTreeMap<&str, &Clip> {
    timeline
        .clips
        .iter()
        .map(|clip| (clip.id.as_str(), &**clip))
        .collect()
}

fn timeline_own_fields(a: &Timeline, b: &Timeline) -> bool {
    a.name != b.name
        || a.video != b.video
        || a.background != b.background
        || a.tracks != b.tracks
        || a.linkage != b.linkage
        || a.markers != b.markers
        || a.extra != b.extra
}

/// Compares two documents by identity, including indirect effects of a
/// command (ripple moves, linkage, tidy, HDR, markers, keys).
pub fn diff(before: &Project, after: &Project) -> DocumentDiff {
    let mut diff = DocumentDiff {
        media_changed: before.media != after.media,
        fonts_changed: before.fonts != after.fonts,
        active_timeline_changed: before.active_timeline_id != after.active_timeline_id,
        ..DocumentDiff::default()
    };
    let old: BTreeMap<&str, &Timeline> = before
        .timelines
        .iter()
        .map(|t| (t.id.as_str(), &**t))
        .collect();
    let new: BTreeMap<&str, &Timeline> = after
        .timelines
        .iter()
        .map(|t| (t.id.as_str(), &**t))
        .collect();
    for (id, was) in &old {
        match new.get(id) {
            None => {
                diff.removed_timelines.insert((*id).to_owned());
            }
            Some(is) => {
                if timeline_own_fields(was, is) {
                    diff.changed_timelines.insert((*id).to_owned());
                }
                let old_clips = clips(was);
                let new_clips = clips(is);
                for (clip_id, clip) in &old_clips {
                    match new_clips.get(clip_id) {
                        None => {
                            diff.removed_clips.insert((*clip_id).to_owned());
                        }
                        Some(now) if now != clip => {
                            diff.changed_clips.insert((*clip_id).to_owned());
                        }
                        Some(_) => {}
                    }
                }
                for clip_id in new_clips.keys() {
                    if !old_clips.contains_key(clip_id) {
                        diff.added_clips.insert((*clip_id).to_owned());
                    }
                }
            }
        }
    }
    for id in new.keys() {
        if !old.contains_key(id) {
            diff.added_timelines.insert((*id).to_owned());
        }
    }
    diff
}

/// The ledger key: one operation id means one thing per principal, per
/// authority, per epoch.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LedgerKey {
    /// The authority.
    pub authority: AuthorityId,
    /// The epoch.
    pub epoch: Epoch,
    /// Who sent it.
    pub principal: Principal,
    /// The caller's operation id.
    pub operation_id: String,
}

/// One clip as a scoped read shows it: no media path, no unrelated clip,
/// no document-wide settings.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopedClip {
    /// The clip.
    pub id: String,
    /// The timeline it is on.
    pub timeline_id: String,
    /// Its lane.
    pub track_id: String,
    /// Its display name.
    pub name: String,
    /// Timeline seconds.
    pub start: f64,
    /// Timeline seconds.
    pub duration: f64,
    /// Its opacity.
    pub opacity: f64,
}

/// What a scoped read returns: the identity of the document and revision,
/// and only the clips the caller may reach. Deliberately not an
/// `EditorView`, which carries the whole project and media paths.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopedView {
    /// The live document.
    pub authority: AuthorityId,
    /// Its epoch.
    pub epoch: Epoch,
    /// The public revision read.
    pub revision: u64,
    /// The reachable clips.
    pub clips: Vec<ScopedClip>,
}

/// The smallest durable answer to "what happened to my operation".
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    /// The operation it answers.
    pub operation_id: String,
    /// The canonical intent digest it was admitted for.
    pub digest: String,
    /// The outcome.
    pub status: ReceiptStatus,
}

/// What a receipt says.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiptStatus {
    /// The document changed.
    Committed {
        /// The public revision after the commit.
        revision: u64,
        /// The public history state it produced.
        history: u64,
    },
    /// The command was admitted but changed nothing.
    NoEffect,
}

/// Why the authority refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AuthorityError {
    /// The principal has no grant or the handle is not for this authority.
    Unauthorized,
    /// The handle's epoch is not this authority's.
    WrongEpoch {
        /// The epoch the handle names.
        handle: u64,
        /// The live epoch.
        live: u64,
    },
    /// The base revision is not the live one.
    RevisionConflict {
        /// What the caller based on.
        expected: u64,
        /// What the document is.
        actual: u64,
    },
    /// The complete persistent diff is not inside the grant.
    ScopeViolation {
        /// A non-secret summary of the diff.
        diff: String,
    },
    /// The supplied payload digest is not the canonical one.
    PayloadMismatch,
    /// The same operation id was used with a different intent.
    OperationConflict,
    /// A finite quota is full; nothing was evicted.
    ResourceLimit,
    /// The task grant was revoked.
    TaskRevoked,
    /// No such task grant in this epoch.
    TaskNotFound,
    /// The operation was cancelled before it committed.
    Cancelled,
    /// A cancel arrived after a commit.
    AlreadyCommitted(Receipt),
    /// The receipt is not the current top of history, or a later revision
    /// intervened.
    UndoConflict,
    /// The prepared handle is unknown, expired or not the caller's.
    UnknownPrepared,
    /// The command is outside the strict M0 subset.
    InvalidCommand(String),
    /// An operation that must have committed first did not.
    DependencyMissing(String),
}

impl fmt::Display for AuthorityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthorityError::Unauthorized => f.write_str("unauthorized"),
            AuthorityError::WrongEpoch { handle, live } => {
                write!(f, "stale session epoch {handle} (live {live})")
            }
            AuthorityError::RevisionConflict { expected, actual } => {
                write!(
                    f,
                    "revision conflict: based on {expected}, document is {actual}"
                )
            }
            AuthorityError::ScopeViolation { diff } => write!(f, "scope violation: {diff}"),
            AuthorityError::PayloadMismatch => f.write_str("payload digest mismatch"),
            AuthorityError::OperationConflict => {
                f.write_str("operation id reused for another intent")
            }
            AuthorityError::ResourceLimit => f.write_str("resource limit reached"),
            AuthorityError::TaskRevoked => f.write_str("task grant revoked"),
            AuthorityError::TaskNotFound => f.write_str("no such task grant"),
            AuthorityError::Cancelled => f.write_str("operation cancelled"),
            AuthorityError::AlreadyCommitted(receipt) => {
                write!(f, "already committed at revision {:?}", receipt.status)
            }
            AuthorityError::UndoConflict => f.write_str("undo conflict"),
            AuthorityError::UnknownPrepared => f.write_str("unknown or expired prepared handle"),
            AuthorityError::InvalidCommand(why) => write!(f, "invalid command: {why}"),
            AuthorityError::DependencyMissing(id) => write!(f, "dependency {id} has not committed"),
        }
    }
}

impl std::error::Error for AuthorityError {}

/// Finite, advertised quotas. None can be unbounded by configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Prepared snapshots alive at once.
    pub max_prepared: usize,
    /// Receipts retained for the epoch.
    pub max_receipts: usize,
    /// Operation identities (including cancelled tombstones) for the epoch.
    pub max_operations: usize,
    /// Principals with a grant.
    pub max_grants: usize,
    /// Task authorization records.
    pub max_tasks: usize,
    /// Bytes in one canonical intent.
    pub max_intent_bytes: usize,
    /// Bytes of all prepared snapshots together.
    pub max_prepared_bytes: usize,
    /// Seconds a prepared snapshot stays usable.
    pub prepared_ttl: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_prepared: 32,
            max_receipts: 256,
            max_operations: 1024,
            max_grants: 64,
            max_tasks: 256,
            max_intent_bytes: MAX_INTENT_BYTES,
            max_prepared_bytes: 64 * 1024 * 1024,
            prepared_ttl: 300,
        }
    }
}

/// One submission envelope, shared by prepare and submit.
#[derive(Clone, Debug)]
pub struct Submission {
    /// The epoch the caller attached in.
    pub session_epoch: u64,
    /// The public revision the intent was built on.
    pub base_revision: u64,
    /// The caller's operation id.
    pub operation_id: String,
    /// What the operation means.
    pub intent: Intent,
    /// The digest the caller computed, if any. The server recomputes.
    pub payload_digest: Option<String>,
    /// A handle from a previous prepare, if any.
    pub prepared: Option<String>,
}

/// What a prepare returns.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedView {
    /// The opaque server-minted handle.
    pub prepared: String,
    /// The revision it is based on.
    pub base_revision: u64,
    /// The canonical intent digest.
    pub digest: String,
    /// A non-secret summary of the complete diff.
    pub diff: String,
}

/// The state of one operation identity.
#[derive(Clone, PartialEq, Eq, Debug)]
enum OperationState {
    /// A cancel reserved the identity before any submission.
    Cancelled,
    /// Accepted and working.
    Preparing,
    /// Committed, with the receipt and the task it ran under.
    Committed {
        receipt: Receipt,
        task_id: Option<String>,
    },
}

/// A task authorization record. Not an M5 runtime task.
#[derive(Clone, PartialEq, Eq, Debug)]
struct TaskRecord {
    principal: Principal,
    revoked: bool,
}

/// A prepared operation, held server-side and bound to its caller.
struct Prepared {
    principal: Principal,
    epoch: Epoch,
    base_revision: u64,
    digest: String,
    operation_id: String,
    staged: Editor,
    /// Serialized size of the staged project, for the byte quota.
    bytes: usize,
    /// When it was prepared, for the lifetime.
    at: std::time::Instant,
}

/// What a task revoke reports.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeOutcome {
    /// Operations already committed under the task, which stay committed.
    pub committed: Vec<Receipt>,
}

/// The M0 document authority for one live document.
pub struct Authority {
    id: AuthorityId,
    epoch: Epoch,
    grants: BTreeMap<Principal, ScopeGrant>,
    tasks: BTreeMap<String, TaskRecord>,
    prepared: BTreeMap<String, Prepared>,
    ledger: BTreeMap<LedgerKey, Receipt>,
    operations: BTreeMap<(Principal, String), OperationState>,
    cancelled: BTreeSet<(Principal, String)>,
    next_prepared: u64,
    prepared_bytes: usize,
    limits: Limits,
}

impl Authority {
    /// A fresh authority for one live document and epoch. The owner is
    /// always granted everything.
    pub fn new(id: impl Into<String>, epoch: u64) -> Self {
        let mut grants = BTreeMap::new();
        grants.insert(Principal::Owner, ScopeGrant::owner());
        Authority {
            id: AuthorityId(id.into()),
            epoch: Epoch(epoch),
            grants,
            tasks: BTreeMap::new(),
            prepared: BTreeMap::new(),
            ledger: BTreeMap::new(),
            operations: BTreeMap::new(),
            cancelled: BTreeSet::new(),
            next_prepared: 0,
            prepared_bytes: 0,
            limits: Limits::default(),
        }
    }

    /// Replaces the quotas. They stay finite: every field is a `usize`.
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The authority identity.
    pub fn id(&self) -> &AuthorityId {
        &self.id
    }

    /// The epoch.
    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    /// The advertised quotas.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    fn check_handle(&self, handle: &DocumentHandle) -> Result<(), AuthorityError> {
        if handle.authority != self.id {
            return Err(AuthorityError::Unauthorized);
        }
        if handle.epoch != self.epoch {
            return Err(AuthorityError::WrongEpoch {
                handle: handle.epoch.0,
                live: self.epoch.0,
            });
        }
        let grant = self
            .grants
            .get(&handle.principal)
            .ok_or(AuthorityError::Unauthorized)?;
        if grant != &handle.scope {
            return Err(AuthorityError::Unauthorized);
        }
        Ok(())
    }

    /// Whether one entry is open to this handle. The owner is always
    /// allowed; a delegated principal is denied unless its grant names the
    /// entry. Delivery entries are checked again at delivery time.
    pub fn authorize_entry(
        &self,
        handle: &DocumentHandle,
        entry: EntryPoint,
    ) -> Result<(), AuthorityError> {
        self.check_handle(handle)?;
        if handle.principal.is_owner() || handle.scope.allows(entry) {
            Ok(())
        } else {
            Err(AuthorityError::Unauthorized)
        }
    }

    /// Attaches an authenticated principal, using the scope it was granted.
    pub fn attach(&self, principal: Principal) -> Result<DocumentHandle, AuthorityError> {
        let scope = self
            .grants
            .get(&principal)
            .cloned()
            .ok_or(AuthorityError::Unauthorized)?;
        Ok(DocumentHandle {
            authority: self.id.clone(),
            epoch: self.epoch,
            principal,
            scope,
        })
    }

    /// Grants a principal a scope. Owner only.
    pub fn grant(
        &mut self,
        issuer: &DocumentHandle,
        principal: Principal,
        scope: ScopeGrant,
    ) -> Result<(), AuthorityError> {
        self.check_handle(issuer)?;
        self.authorize_entry(issuer, EntryPoint::Grant)?;
        if !issuer.principal.is_owner() || principal.is_owner() {
            return Err(AuthorityError::Unauthorized);
        }
        if !self.grants.contains_key(&principal) && self.grants.len() >= self.limits.max_grants {
            return Err(AuthorityError::ResourceLimit);
        }
        self.grants.insert(principal, scope);
        Ok(())
    }

    /// Registers a task authorization record. Owner only.
    pub fn grant_task(
        &mut self,
        issuer: &DocumentHandle,
        task_id: &str,
    ) -> Result<(), AuthorityError> {
        self.check_handle(issuer)?;
        self.authorize_entry(issuer, EntryPoint::GrantTask)?;
        if !issuer.principal.is_owner() {
            return Err(AuthorityError::Unauthorized);
        }
        if task_id.trim().is_empty() {
            return Err(AuthorityError::TaskNotFound);
        }
        if !self.tasks.contains_key(task_id) && self.tasks.len() >= self.limits.max_tasks {
            return Err(AuthorityError::ResourceLimit);
        }
        self.tasks.insert(
            task_id.to_owned(),
            TaskRecord {
                principal: issuer.principal.clone(),
                revoked: false,
            },
        );
        Ok(())
    }

    /// Revokes a task. Committed operations stay committed; later ones are
    /// refused. An unknown task is `TaskNotFound`.
    pub fn revoke_task(
        &mut self,
        handle: &DocumentHandle,
        task_id: &str,
    ) -> Result<RevokeOutcome, AuthorityError> {
        self.check_handle(handle)?;
        self.authorize_entry(handle, EntryPoint::RevokeTask)?;
        let record = self
            .tasks
            .get_mut(task_id)
            .ok_or(AuthorityError::TaskNotFound)?;
        if !handle.principal.is_owner() && record.principal != handle.principal {
            return Err(AuthorityError::Unauthorized);
        }
        record.revoked = true;
        let committed = self
            .operations
            .values()
            .filter_map(|state| match state {
                OperationState::Committed {
                    receipt,
                    task_id: Some(id),
                } if id == task_id => Some(receipt.clone()),
                _ => None,
            })
            .collect();
        Ok(RevokeOutcome { committed })
    }

    fn operation_state(
        &self,
        principal: &Principal,
        operation_id: &str,
    ) -> Option<&OperationState> {
        self.operations
            .get(&(principal.clone(), operation_id.to_owned()))
    }

    fn reserve_operation(
        &mut self,
        principal: &Principal,
        operation_id: &str,
    ) -> Result<(), AuthorityError> {
        let key = (principal.clone(), operation_id.to_owned());
        if self.operations.contains_key(&key) {
            return Ok(());
        }
        if self.operations.len() >= self.limits.max_operations {
            return Err(AuthorityError::ResourceLimit);
        }
        self.operations.insert(key, OperationState::Preparing);
        Ok(())
    }

    /// Validates the intent and returns its canonical digest. This is a
    /// pure check: it consults no grant, task or prepared handle, so a
    /// matching retry can be recognised even after those have gone.
    fn intent_digest(&self, submission: &Submission) -> Result<String, AuthorityError> {
        submission.intent.validate()?;
        let digest = submission.intent.digest();
        if let Some(given) = &submission.payload_digest
            && given != &digest
        {
            return Err(AuthorityError::PayloadMismatch);
        }
        Ok(digest)
    }

    /// The checks a *new* mutation needs, after any ledger hit is settled.
    fn check_mutation(
        &self,
        handle: &DocumentHandle,
        intent: &Intent,
    ) -> Result<(), AuthorityError> {
        if let Some(task_id) = &intent.task_id {
            match self.tasks.get(task_id) {
                Some(task) if task.revoked => return Err(AuthorityError::TaskRevoked),
                Some(_) => {}
                None => return Err(AuthorityError::TaskNotFound),
            }
        }
        for dependency in &intent.dependencies {
            let committed = self.operations.iter().any(|((p, id), state)| {
                p == &handle.principal
                    && id == dependency
                    && matches!(state, OperationState::Committed { .. })
            });
            if !committed {
                return Err(AuthorityError::DependencyMissing(dependency.clone()));
            }
        }
        Ok(())
    }

    fn check_commands(
        &self,
        handle: &DocumentHandle,
        commands: &[AuthorityCommand],
    ) -> Result<(), AuthorityError> {
        for command in commands {
            if command.deletes() && !handle.scope.may_delete {
                return Err(AuthorityError::ScopeViolation {
                    diff: "deletion is not granted".to_owned(),
                });
            }
            if command.ripples() && !handle.scope.may_ripple {
                return Err(AuthorityError::ScopeViolation {
                    diff: "ripple is not granted".to_owned(),
                });
            }
            for clip in command.clip_ids() {
                if !handle.scope.permits_clip(clip) {
                    return Err(AuthorityError::ScopeViolation {
                        diff: format!("clip {clip} is outside the grant"),
                    });
                }
            }
        }
        Ok(())
    }

    /// Prepares a submission against an immutable snapshot of the live
    /// document. The handle is server-minted and bound to the caller.
    pub fn prepare(
        &mut self,
        editor: &Editor,
        revision: u64,
        handle: &DocumentHandle,
        submission: Submission,
    ) -> Result<PreparedView, AuthorityError> {
        self.check_handle(handle)?;
        self.authorize_entry(handle, EntryPoint::Prepare)?;
        if submission.session_epoch != self.epoch.0 {
            return Err(AuthorityError::WrongEpoch {
                handle: submission.session_epoch,
                live: self.epoch.0,
            });
        }
        if submission.base_revision != revision {
            return Err(AuthorityError::RevisionConflict {
                expected: submission.base_revision,
                actual: revision,
            });
        }
        let digest = self.intent_digest(&submission)?;
        if self
            .cancelled
            .contains(&(handle.principal.clone(), submission.operation_id.clone()))
        {
            return Err(AuthorityError::Cancelled);
        }
        if self.ledger.keys().any(|key| {
            key.principal == handle.principal && key.operation_id == submission.operation_id
        }) {
            return Err(AuthorityError::OperationConflict);
        }
        self.check_mutation(handle, &submission.intent)?;
        self.check_commands(handle, &submission.intent.commands)?;
        if self.prepared.len() >= self.limits.max_prepared {
            return Err(AuthorityError::ResourceLimit);
        }
        let mut staged = Editor::staged(editor.project());
        for command in &submission.intent.commands {
            staged
                .apply(command.clone().into_command())
                .map_err(|error| AuthorityError::InvalidCommand(error.to_string()))?;
        }
        let diff = diff(editor.project(), staged.project());
        if !handle.scope.permits(&diff) {
            return Err(AuthorityError::ScopeViolation {
                diff: diff.summary(),
            });
        }
        let bytes = serde_json::to_vec(staged.project())
            .map(|document| document.len())
            .unwrap_or(usize::MAX);
        if bytes > self.limits.max_prepared_bytes
            || self.prepared_bytes.saturating_add(bytes) > self.limits.max_prepared_bytes
        {
            return Err(AuthorityError::ResourceLimit);
        }
        self.next_prepared += 1;
        let prepared = format!("prep-{}-{}", self.epoch.0, self.next_prepared);
        self.prepared_bytes += bytes;
        self.prepared.insert(
            prepared.clone(),
            Prepared {
                principal: handle.principal.clone(),
                epoch: self.epoch,
                base_revision: revision,
                digest: digest.clone(),
                operation_id: submission.operation_id,
                staged,
                bytes,
                at: std::time::Instant::now(),
            },
        );
        Ok(PreparedView {
            prepared,
            base_revision: revision,
            digest,
            diff: diff.summary(),
        })
    }

    /// Forgets one prepared handle and gives its bytes back.
    fn forget_prepared(&mut self, prepared: &str) -> Option<Prepared> {
        let gone = self.prepared.remove(prepared)?;
        self.prepared_bytes = self.prepared_bytes.saturating_sub(gone.bytes);
        Some(gone)
    }

    /// Forgets a prepared handle whose lifetime has run out.
    fn expire_if_stale(&mut self, prepared: &str) {
        let stale = self.prepared.get(prepared).is_some_and(|held| {
            held.at.elapsed() >= std::time::Duration::from_secs(self.limits.prepared_ttl)
        });
        if stale {
            self.forget_prepared(prepared);
        }
    }

    /// Drops one prepared handle, as its bounded lifetime ending does.
    /// A matching ledger retry is unaffected. Returns whether it existed.
    pub fn expire_prepared(&mut self, prepared: &str) -> bool {
        self.forget_prepared(prepared).is_some()
    }

    /// Submits an operation, atomically installing its complete prepared
    /// diff when every precondition still holds.
    pub fn submit(
        &mut self,
        editor: &mut Editor,
        revision: &mut u64,
        handle: &DocumentHandle,
        submission: Submission,
    ) -> Result<Receipt, AuthorityError> {
        self.check_handle(handle)?;
        self.authorize_entry(handle, EntryPoint::Submit)?;
        let digest = self.intent_digest(&submission)?;
        let key = LedgerKey {
            authority: self.id.clone(),
            epoch: self.epoch,
            principal: handle.principal.clone(),
            operation_id: submission.operation_id.clone(),
        };
        if self
            .cancelled
            .contains(&(handle.principal.clone(), submission.operation_id.clone()))
        {
            return Err(AuthorityError::Cancelled);
        }
        // A ledger hit is decided before the mutation grant, the current
        // base or a prepared handle's lifetime is consulted.
        if let Some(receipt) = self.ledger.get(&key) {
            return if receipt.digest == digest {
                Ok(receipt.clone())
            } else {
                Err(AuthorityError::OperationConflict)
            };
        }
        if submission.session_epoch != self.epoch.0 {
            return Err(AuthorityError::WrongEpoch {
                handle: submission.session_epoch,
                live: self.epoch.0,
            });
        }
        if submission.base_revision != *revision {
            return Err(AuthorityError::RevisionConflict {
                expected: submission.base_revision,
                actual: *revision,
            });
        }
        self.check_mutation(handle, &submission.intent)?;
        self.check_commands(handle, &submission.intent.commands)?;
        if self.ledger.len() >= self.limits.max_receipts {
            return Err(AuthorityError::ResourceLimit);
        }
        self.reserve_operation(&handle.principal, &submission.operation_id)?;
        let staged = match submission.prepared {
            Some(prepared_id) => {
                self.expire_if_stale(&prepared_id);
                let prepared = self
                    .prepared
                    .get(&prepared_id)
                    .ok_or(AuthorityError::UnknownPrepared)?;
                if prepared.principal != handle.principal
                    || prepared.epoch != self.epoch
                    || prepared.base_revision != submission.base_revision
                    || prepared.digest != digest
                    || prepared.operation_id != submission.operation_id
                {
                    return Err(AuthorityError::UnknownPrepared);
                }
                self.forget_prepared(&prepared_id)
                    .expect("checked above")
                    .staged
            }
            None => {
                let mut staged = Editor::staged(editor.project());
                for command in &submission.intent.commands {
                    staged
                        .apply(command.clone().into_command())
                        .map_err(|error| AuthorityError::InvalidCommand(error.to_string()))?;
                }
                staged
            }
        };
        let diff = diff(editor.project(), staged.project());
        if !handle.scope.permits(&diff) {
            return Err(AuthorityError::ScopeViolation {
                diff: diff.summary(),
            });
        }
        let receipt = if diff.is_empty() {
            Receipt {
                operation_id: submission.operation_id.clone(),
                digest,
                status: ReceiptStatus::NoEffect,
            }
        } else {
            let history = editor.install_prepared(&staged);
            *revision += 1;
            Receipt {
                operation_id: submission.operation_id.clone(),
                digest,
                status: ReceiptStatus::Committed {
                    revision: *revision,
                    history,
                },
            }
        };
        self.ledger.insert(key, receipt.clone());
        self.operations.insert(
            (handle.principal.clone(), submission.operation_id),
            OperationState::Committed {
                receipt: receipt.clone(),
                task_id: submission.intent.task_id,
            },
        );
        Ok(receipt)
    }

    /// Reads one operation's minimal outcome. A principal sees only its own.
    pub fn operation(
        &self,
        handle: &DocumentHandle,
        operation_id: &str,
    ) -> Result<Option<Receipt>, AuthorityError> {
        self.check_handle(handle)?;
        Ok(
            match self.operation_state(&handle.principal, operation_id) {
                Some(OperationState::Committed { receipt, .. }) => Some(receipt.clone()),
                _ => None,
            },
        )
    }

    /// Reads only what the handle may reach. Never the whole `EditorView`.
    pub fn scoped_view(
        &self,
        handle: &DocumentHandle,
        editor: &Editor,
        revision: u64,
    ) -> Result<ScopedView, AuthorityError> {
        self.check_handle(handle)?;
        self.authorize_entry(handle, EntryPoint::Read)?;
        let mut clips = Vec::new();
        for timeline in &editor.project().timelines {
            for clip in &timeline.clips {
                if handle.scope.permits_clip(&clip.id) {
                    clips.push(ScopedClip {
                        id: clip.id.clone(),
                        timeline_id: timeline.id.clone(),
                        track_id: clip.track_id.clone(),
                        name: clip.name.clone(),
                        start: clip.start,
                        duration: clip.duration,
                        opacity: clip.opacity,
                    });
                }
            }
        }
        Ok(ScopedView {
            authority: self.id.clone(),
            epoch: self.epoch,
            revision,
            clips,
        })
    }

    /// Cancels one operation. Before admission this reserves a tombstone;
    /// after a commit it reports the receipt and changes nothing.
    pub fn cancel(
        &mut self,
        handle: &DocumentHandle,
        operation_id: &str,
    ) -> Result<Option<Receipt>, AuthorityError> {
        self.check_handle(handle)?;
        match self
            .operation_state(&handle.principal, operation_id)
            .cloned()
        {
            Some(OperationState::Committed { receipt, .. }) => {
                Err(AuthorityError::AlreadyCommitted(receipt))
            }
            Some(_) => {
                self.operations.insert(
                    (handle.principal.clone(), operation_id.to_owned()),
                    OperationState::Cancelled,
                );
                self.cancelled
                    .insert((handle.principal.clone(), operation_id.to_owned()));
                let gone: Vec<String> = self
                    .prepared
                    .iter()
                    .filter(|(_, prepared)| {
                        prepared.principal == handle.principal
                            && prepared.operation_id == operation_id
                    })
                    .map(|(id, _)| id.clone())
                    .collect();
                for id in gone {
                    self.forget_prepared(&id);
                }
                Ok(None)
            }
            None => {
                let key = (handle.principal.clone(), operation_id.to_owned());
                if self.cancelled.contains(&key) {
                    return Ok(None);
                }
                if self.operations.len() >= self.limits.max_operations {
                    return Err(AuthorityError::ResourceLimit);
                }
                self.cancelled.insert(key.clone());
                self.operations.insert(key, OperationState::Cancelled);
                Ok(None)
            }
        }
    }

    /// Undoes one top receipt as its own operation identity. Refuses when a
    /// later public revision exists, when the receipt is not the top of
    /// history, or when the inverse diff is outside the current grant.
    pub fn undo_receipt(
        &mut self,
        editor: &mut Editor,
        revision: &mut u64,
        handle: &DocumentHandle,
        target: &Receipt,
        operation_id: &str,
    ) -> Result<Receipt, AuthorityError> {
        self.check_handle(handle)?;
        self.authorize_entry(handle, EntryPoint::UndoReceipt)?;
        let (target_revision, target_history) = match target.status {
            ReceiptStatus::Committed { revision, history } => (revision, history),
            ReceiptStatus::NoEffect => return Err(AuthorityError::UndoConflict),
        };
        let intent = Intent {
            kind: IntentKind::ReceiptUndo,
            semantic_target: format!("{}@{target_history}", target.operation_id),
            task_id: None,
            // The base is the target's own revision, not "now": a retry must
            // rebuild the same digest after the first attempt advanced it.
            base_revision: target_revision,
            commands: Vec::new(),
            dependencies: vec![target.operation_id.clone()],
        };
        intent.validate()?;
        let digest = intent.digest();
        let key = LedgerKey {
            authority: self.id.clone(),
            epoch: self.epoch,
            principal: handle.principal.clone(),
            operation_id: operation_id.to_owned(),
        };
        if self
            .cancelled
            .contains(&(handle.principal.clone(), operation_id.to_owned()))
        {
            return Err(AuthorityError::Cancelled);
        }
        if let Some(receipt) = self.ledger.get(&key) {
            return if receipt.digest == digest {
                Ok(receipt.clone())
            } else {
                Err(AuthorityError::OperationConflict)
            };
        }
        if *revision != target_revision || editor.history_state() != target_history {
            return Err(AuthorityError::UndoConflict);
        }
        let before = editor
            .project_before_undo(target_history)
            .ok_or(AuthorityError::UndoConflict)?
            .clone();
        let inverse = diff(editor.project(), &before);
        if !handle.scope.permits(&inverse) {
            return Err(AuthorityError::ScopeViolation {
                diff: inverse.summary(),
            });
        }
        if self.ledger.len() >= self.limits.max_receipts {
            return Err(AuthorityError::ResourceLimit);
        }
        self.reserve_operation(&handle.principal, operation_id)?;
        let history = editor
            .undo_to(target_history)
            .ok_or(AuthorityError::UndoConflict)?;
        *revision += 1;
        let receipt = Receipt {
            operation_id: operation_id.to_owned(),
            digest,
            status: ReceiptStatus::Committed {
                revision: *revision,
                history,
            },
        };
        self.ledger.insert(key, receipt.clone());
        self.operations.insert(
            (handle.principal.clone(), operation_id.to_owned()),
            OperationState::Committed {
                receipt: receipt.clone(),
                task_id: None,
            },
        );
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Command;
    use crate::model::KeyProperty;
    use serde_json::json;

    fn add_title(editor: &mut Editor, start: f64) -> String {
        editor
            .apply(Command::AddTextClip {
                above: false,
                track_id: None,
                start,
                style: None,
                duration: Some(1.0),
                offset_y: None,
            })
            .expect("adds a title")
            .created_id
            .expect("mints an id")
    }

    fn owner(authority: &Authority) -> DocumentHandle {
        authority.attach(Principal::Owner).expect("owner attaches")
    }

    fn edit(target: &str, base: u64, commands: Vec<AuthorityCommand>) -> Intent {
        Intent {
            kind: IntentKind::Edit,
            semantic_target: target.to_owned(),
            task_id: None,
            base_revision: base,
            commands,
            dependencies: Vec::new(),
        }
    }

    fn submission(op: &str, base: u64, commands: Vec<AuthorityCommand>) -> Submission {
        Submission {
            session_epoch: 1,
            base_revision: base,
            operation_id: op.to_owned(),
            intent: edit("document", base, commands),
            payload_digest: None,
            prepared: None,
        }
    }

    fn opacity(clip: &str, value: f64) -> AuthorityCommand {
        AuthorityCommand::SetOpacity {
            clip_id: clip.to_owned(),
            opacity: value,
        }
    }

    // spectra-scenario: document-authority / Command subset is recursive
    #[test]
    fn the_strict_subset_rejects_unknown_fields_and_unbounded_batches() {
        let unknown: Result<AuthorityCommand, _> = serde_json::from_value(json!({
            "setOpacity": {"clipId": "c1", "opacity": 0.5, "name": "renamed"}
        }));
        assert!(
            unknown.is_err(),
            "unknown field inside the variant is refused"
        );

        let mut nested = opacity("c1", 0.5);
        for _ in 0..MAX_BATCH_DEPTH {
            nested = AuthorityCommand::Batch {
                commands: vec![nested],
            };
        }
        let too_deep = edit("document", 0, vec![nested]);
        assert!(matches!(
            too_deep.validate(),
            Err(AuthorityError::InvalidCommand(_))
        ));

        let many = edit(
            "document",
            0,
            vec![AuthorityCommand::Batch {
                commands: (0..MAX_BATCH_COMMANDS)
                    .map(|_| opacity("c1", 0.5))
                    .collect(),
            }],
        );
        assert!(matches!(
            many.validate(),
            Err(AuthorityError::InvalidCommand(_))
        ));

        let out_of_range = edit("document", 0, vec![opacity("c1", 1.5)]);
        assert!(matches!(
            out_of_range.validate(),
            Err(AuthorityError::InvalidCommand(_))
        ));
    }

    #[test]
    fn the_digest_ignores_dependency_order_and_credentials() {
        let base = edit("document", 3, vec![opacity("c1", 0.5)]);
        let mut reordered = base.clone();
        reordered.dependencies = vec!["b".to_owned(), "a".to_owned()];
        let mut other = base.clone();
        other.dependencies = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(reordered.digest(), other.digest());

        let mut changed = base.clone();
        changed.base_revision = 4;
        assert_ne!(base.digest(), changed.digest());
        assert_eq!(base.digest(), base.digest(), "stable");
    }

    #[test]
    fn the_diff_sees_ripple_moves_keys_and_timeline_fields() {
        let mut editor = Editor::new();
        let first = add_title(&mut editor, 0.0);
        let second = add_title(&mut editor, 2.0);
        let before = editor.project().clone();
        editor
            .apply(Command::RemoveClips {
                clip_ids: vec![first.clone()],
                ripple: true,
            })
            .expect("removes");
        let moved = diff(&before, editor.project());
        assert!(moved.removed_clips.contains(&first));
        assert!(
            moved.changed_clips.contains(&second),
            "ripple moved the second clip"
        );

        let before = editor.project().clone();
        editor
            .apply(Command::SetClipKey {
                clip_id: second.clone(),
                property: KeyProperty::Opacity,
                at: 0.5,
                value: 0.25,
                ease: Default::default(),
            })
            .expect("keys");
        let keyed = diff(&before, editor.project());
        assert!(keyed.changed_clips.contains(&second));

        let before = editor.project().clone();
        let timeline = editor.project().active_timeline_id.clone();
        editor
            .apply(Command::RenameTimeline {
                timeline_id: timeline,
                name: "Renamed".to_owned(),
            })
            .expect("renames");
        let renamed = diff(&before, editor.project());
        assert!(!renamed.changed_timelines.is_empty());
    }

    #[test]
    fn a_handle_cannot_be_attached_without_a_grant() {
        let mut authority = Authority::new("doc", 1);
        assert_eq!(
            authority.attach(Principal::Delegated("w1".to_owned())),
            Err(AuthorityError::Unauthorized)
        );
        let owner = owner(&authority);
        assert!(
            authority
                .grant(
                    &owner,
                    Principal::Delegated("w1".to_owned()),
                    ScopeGrant::over(["c1".to_owned()])
                )
                .is_ok()
        );
    }

    #[test]
    fn a_delegated_principal_cannot_issue_grants() {
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::owner(),
            )
            .expect("owner grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        assert_eq!(
            authority.grant(
                &delegate,
                Principal::Delegated("w2".to_owned()),
                ScopeGrant::owner()
            ),
            Err(AuthorityError::Unauthorized)
        );
    }

    #[test]
    fn a_prepared_handle_is_bound_to_its_caller() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over([clip.clone()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");

        let prepared = authority
            .prepare(
                &editor,
                0,
                &delegate,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("prepares");
        let mut revision = 0;
        let mut as_owner = submission("1", 0, vec![opacity(&clip, 0.5)]);
        as_owner.prepared = Some(prepared.prepared.clone());
        assert_eq!(
            authority.submit(&mut editor, &mut revision, &owner, as_owner),
            Err(AuthorityError::UnknownPrepared)
        );

        let mut as_delegate = submission("1", 0, vec![opacity(&clip, 0.5)]);
        as_delegate.prepared = Some(prepared.prepared);
        let receipt = authority
            .submit(&mut editor, &mut revision, &delegate, as_delegate)
            .expect("the caller's own handle works");
        assert!(matches!(receipt.status, ReceiptStatus::Committed { .. }));
    }

    #[test]
    fn a_submit_installs_atomically_and_advances_revision_once() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let mut revision = 0;
        let receipt = authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("commits");
        assert_eq!(revision, 1);
        let ReceiptStatus::Committed {
            revision: at,
            history,
        } = receipt.status
        else {
            panic!("committed");
        };
        assert_eq!(at, 1);
        assert_eq!(editor.history_state(), history);
        assert_eq!(editor.project().active().clips[0].opacity, 0.5);
    }

    #[test]
    fn a_stale_prepared_handle_cannot_partially_apply() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let mut revision = 0;
        let first = authority
            .prepare(
                &editor,
                0,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("prepares");
        authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("2", 0, vec![opacity(&clip, 0.25)]),
            )
            .expect("the other commits first");
        let after = editor.project().clone();
        let mut stale = submission("1", 0, vec![opacity(&clip, 0.5)]);
        stale.prepared = Some(first.prepared);
        assert!(matches!(
            authority.submit(&mut editor, &mut revision, &owner, stale),
            Err(AuthorityError::RevisionConflict { .. })
        ));
        assert_eq!(editor.project(), &after, "no partial apply");
        assert_eq!(revision, 1);
    }

    #[test]
    fn operation_ids_are_namespaced_by_principal() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over([clip.clone()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        let mut revision = 0;
        authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("owner commits 1");
        assert!(
            authority
                .operation(&delegate, "1")
                .expect("reads")
                .is_none()
        );
        let delegate_receipt = authority
            .submit(
                &mut editor,
                &mut revision,
                &delegate,
                submission("1", 1, vec![opacity(&clip, 0.75)]),
            )
            .expect("delegate commits its own 1");
        assert_ne!(
            delegate_receipt.digest,
            authority
                .operation(&owner, "1")
                .expect("reads")
                .expect("owner has one")
                .digest
        );
    }

    #[test]
    fn a_matching_retry_outlives_a_revoked_task_grant() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant_task(&owner, "task-1")
            .expect("grants a task");
        let mut first = submission("1", 0, vec![opacity(&clip, 0.5)]);
        first.intent.task_id = Some("task-1".to_owned());
        let mut revision = 0;
        let receipt = authority
            .submit(&mut editor, &mut revision, &owner, first.clone())
            .expect("commits");
        authority.revoke_task(&owner, "task-1").expect("revokes");
        let retry = authority
            .submit(&mut editor, &mut revision, &owner, first)
            .expect("a ledger hit is decided before the grant");
        assert_eq!(retry, receipt);
        assert_eq!(revision, 1, "the retry did not edit again");

        let mut other = submission("2", 1, vec![opacity(&clip, 0.25)]);
        other.intent.task_id = Some("task-1".to_owned());
        assert_eq!(
            authority.submit(&mut editor, &mut revision, &owner, other),
            Err(AuthorityError::TaskRevoked)
        );
    }

    #[test]
    fn a_revoke_keeps_committed_work_and_refuses_pending_work() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority.grant_task(&owner, "task-1").expect("grants");
        let mut first = submission("1", 0, vec![opacity(&clip, 0.5)]);
        first.intent.task_id = Some("task-1".to_owned());
        let mut revision = 0;
        let committed = authority
            .submit(&mut editor, &mut revision, &owner, first)
            .expect("A commits");
        let mut pending = submission("2", 1, vec![opacity(&clip, 0.25)]);
        pending.intent.task_id = Some("task-1".to_owned());
        authority
            .prepare(&editor, 1, &owner, pending.clone())
            .expect("B prepares");
        let outcome = authority.revoke_task(&owner, "task-1").expect("revokes");
        assert_eq!(outcome.committed, vec![committed.clone()]);
        assert_eq!(
            authority.submit(&mut editor, &mut revision, &owner, pending),
            Err(AuthorityError::TaskRevoked)
        );
        assert_eq!(
            authority.operation(&owner, "1").expect("reads"),
            Some(committed)
        );
    }

    #[test]
    fn a_cancel_before_admission_reserves_a_tombstone() {
        let mut authority = Authority::new("doc", 1);
        let owner_handle = owner(&authority);
        assert_eq!(
            authority.cancel(&owner_handle, "9").expect("reserves"),
            None
        );
        assert_eq!(
            authority.cancel(&owner_handle, "9").expect("idempotent"),
            None
        );
        let mut editor = Editor::new();
        let mut revision = 0;
        assert_eq!(
            authority.submit(
                &mut editor,
                &mut revision,
                &owner_handle,
                submission("9", 0, vec![opacity("c1", 0.5)])
            ),
            Err(AuthorityError::Cancelled)
        );

        let mut tiny = Authority::new("doc", 1).with_limits(Limits {
            max_operations: 1,
            ..Limits::default()
        });
        let tiny_owner = owner(&tiny);
        tiny.cancel(&tiny_owner, "9").expect("the one slot");
        assert_eq!(
            tiny.cancel(&tiny_owner, "10"),
            Err(AuthorityError::ResourceLimit)
        );
    }

    #[test]
    fn capacity_exhaustion_leaves_the_document_alone() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1).with_limits(Limits {
            max_receipts: 1,
            ..Limits::default()
        });
        let owner = owner(&authority);
        let mut revision = 0;
        authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("the one receipt");
        let after = editor.project().clone();
        assert_eq!(
            authority.submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("2", 1, vec![opacity(&clip, 0.25)])
            ),
            Err(AuthorityError::ResourceLimit)
        );
        assert_eq!(revision, 1);
        assert_eq!(editor.project(), &after);
    }

    #[test]
    fn a_no_effect_receipt_does_not_advance() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let mut revision = 0;
        let same = editor.project().active().clips[0].opacity;
        let history = editor.history_state();
        let receipt = authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, same)]),
            )
            .expect("admitted");
        assert_eq!(receipt.status, ReceiptStatus::NoEffect);
        assert_eq!(revision, 0);
        assert_eq!(editor.history_state(), history);
    }

    #[test]
    fn a_ripple_outside_the_grant_is_refused_whole() {
        let mut editor = Editor::new();
        let first = add_title(&mut editor, 0.0);
        let second = add_title(&mut editor, 2.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over([first.clone()]).deleting().rippling(),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        let before = editor.project().clone();
        let mut revision = 0;
        assert!(matches!(
            authority.submit(
                &mut editor,
                &mut revision,
                &delegate,
                submission(
                    "1",
                    0,
                    vec![AuthorityCommand::RemoveClips {
                        clip_ids: vec![first],
                        ripple: true
                    }]
                )
            ),
            Err(AuthorityError::ScopeViolation { .. })
        ));
        assert_eq!(editor.project(), &before);
        assert_eq!(revision, 0);
        assert!(
            editor
                .project()
                .active()
                .clips
                .iter()
                .any(|clip| clip.id == second)
        );
    }

    #[test]
    fn a_receipt_undo_is_top_only_and_retries_once() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let mut revision = 0;
        let first = authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("commits");
        let second = authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("2", 1, vec![opacity(&clip, 0.25)]),
            )
            .expect("commits");
        assert_eq!(
            authority.undo_receipt(&mut editor, &mut revision, &owner, &first, "u1"),
            Err(AuthorityError::UndoConflict),
            "not the top"
        );
        let undone = authority
            .undo_receipt(&mut editor, &mut revision, &owner, &second, "u1")
            .expect("undoes the top");
        assert_eq!(revision, 3);
        let after = editor.project().clone();
        let retried = authority
            .undo_receipt(&mut editor, &mut revision, &owner, &second, "u1")
            .expect("a matching retry returns the receipt");
        assert_eq!(retried, undone);
        assert_eq!(revision, 3, "the retry did not undo again");
        assert_eq!(editor.project(), &after);
        assert_eq!(
            authority.undo_receipt(&mut editor, &mut revision, &owner, &first, "u2"),
            Err(AuthorityError::UndoConflict),
            "a later revision protects the older receipt"
        );
    }

    #[test]
    fn a_no_history_receipt_cannot_undo_another_edit() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let mut revision = 0;
        let no_effect = authority
            .submit(
                &mut editor,
                &mut revision,
                &owner,
                submission("1", 0, vec![opacity(&clip, 1.0)]),
            )
            .expect("admitted");
        assert_eq!(
            authority.undo_receipt(&mut editor, &mut revision, &owner, &no_effect, "u1"),
            Err(AuthorityError::UndoConflict)
        );
        assert_eq!(revision, 0);
    }

    #[test]
    fn an_old_epoch_handle_is_refused() {
        let old = Authority::new("doc", 1);
        let handle = owner(&old);
        let mut editor = Editor::new();
        let mut revision = 0;
        let mut live = Authority::new("doc", 2);
        assert_eq!(
            live.submit(
                &mut editor,
                &mut revision,
                &handle,
                submission("1", 0, vec![opacity("c1", 0.5)])
            ),
            Err(AuthorityError::WrongEpoch { handle: 1, live: 2 })
        );
    }

    #[test]
    fn a_cancel_is_namespaced_too() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over([clip.clone()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        let prepared = authority
            .prepare(
                &editor,
                0,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("owner prepares");
        delegate_cancel(&mut authority, &delegate, "1");
        let mut with_prepared = submission("1", 0, vec![opacity(&clip, 0.5)]);
        with_prepared.prepared = Some(prepared.prepared);
        let mut revision = 0;
        authority
            .submit(&mut editor, &mut revision, &owner, with_prepared)
            .expect("the owner's preparation survived the delegate's cancel");
    }

    fn delegate_cancel(authority: &mut Authority, handle: &DocumentHandle, operation: &str) {
        authority
            .cancel(handle, operation)
            .expect("reserves a tombstone");
    }

    #[test]
    fn a_delegate_cannot_revoke_the_owners_task() {
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority.grant_task(&owner, "task-1").expect("grants");
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over(["c1".to_owned()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        assert_eq!(
            authority.revoke_task(&delegate, "task-1"),
            Err(AuthorityError::Unauthorized)
        );
    }

    #[test]
    fn a_scoped_read_returns_only_permitted_clips() {
        let mut editor = Editor::new();
        let first = add_title(&mut editor, 0.0);
        let second = add_title(&mut editor, 2.0);
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over([first.clone()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        let view = authority.scoped_view(&delegate, &editor, 0).expect("reads");
        assert_eq!(view.clips.len(), 1);
        assert_eq!(view.clips[0].id, first);
        assert!(!view.clips.iter().any(|clip| clip.id == second));
        let owner_view = authority.scoped_view(&owner, &editor, 0).expect("reads");
        assert_eq!(owner_view.clips.len(), 2);
    }

    #[test]
    fn delivery_entries_are_default_denied_for_a_delegate() {
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        authority
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over(["c1".to_owned()]),
            )
            .expect("grants");
        let delegate = authority
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        for entry in [EntryPoint::Search, EntryPoint::Event, EntryPoint::Artifact] {
            assert_eq!(
                authority.authorize_entry(&delegate, entry),
                Err(AuthorityError::Unauthorized),
                "{entry:?} is not in the default grant"
            );
        }
        for entry in [
            EntryPoint::Read,
            EntryPoint::Prepare,
            EntryPoint::Submit,
            EntryPoint::Operation,
            EntryPoint::Cancel,
            EntryPoint::UndoReceipt,
        ] {
            assert!(
                authority.authorize_entry(&delegate, entry).is_ok(),
                "{entry:?} is a document entry"
            );
        }
        for entry in EntryPoint::ALL {
            assert!(
                authority.authorize_entry(&owner, entry).is_ok(),
                "the owner has every entry: {entry:?}"
            );
        }
    }

    #[test]
    fn a_delivery_entry_is_open_only_when_named() {
        let mut authority = Authority::new("doc", 1);
        let owner = owner(&authority);
        let principal = Principal::Delegated("w1".to_owned());
        authority
            .grant(
                &owner,
                principal.clone(),
                ScopeGrant::over(["c1".to_owned()]).with_entries([EntryPoint::Search]),
            )
            .expect("grants");
        let delegate = authority.attach(principal.clone()).expect("attaches");
        assert!(
            authority
                .authorize_entry(&delegate, EntryPoint::Search)
                .is_ok()
        );
        assert_eq!(
            authority.authorize_entry(&delegate, EntryPoint::Event),
            Err(AuthorityError::Unauthorized)
        );
        assert_eq!(
            authority.authorize_entry(&delegate, EntryPoint::Artifact),
            Err(AuthorityError::Unauthorized)
        );

        authority
            .grant(
                &owner,
                principal.clone(),
                ScopeGrant::over(["c1".to_owned()]).without_entries([EntryPoint::Read]),
            )
            .expect("narrows");
        assert_eq!(
            authority.authorize_entry(&delegate, EntryPoint::Search),
            Err(AuthorityError::Unauthorized),
            "the old handle's scope is no longer the grant"
        );
        let fresh = authority.attach(principal).expect("attaches");
        assert_eq!(
            authority.authorize_entry(&fresh, EntryPoint::Read),
            Err(AuthorityError::Unauthorized)
        );
    }

    #[test]
    fn a_payload_cannot_claim_a_principal() {
        let spoofed: Result<Intent, _> = serde_json::from_value(json!({
            "kind": "edit",
            "semanticTarget": "document",
            "baseRevision": 0,
            "commands": [],
            "principal": "owner"
        }));
        assert!(
            spoofed.is_err(),
            "the envelope has no principal field to spoof"
        );
    }

    #[test]
    fn a_receipt_carries_only_the_minimal_result() {
        let receipt = Receipt {
            operation_id: "1".to_owned(),
            digest: "abc".to_owned(),
            status: ReceiptStatus::Committed {
                revision: 2,
                history: 3,
            },
        };
        let value = serde_json::to_value(&receipt).expect("serialises");
        let keys: BTreeSet<&str> = value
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
        for private in [
            "snapshot",
            "project",
            "token",
            "credential",
            "prepared",
            "secret",
        ] {
            assert!(!text.contains(private), "{private} in {text}");
        }
    }

    #[test]
    fn prepared_bytes_and_lifetime_are_bounded() {
        let mut editor = Editor::new();
        let clip = add_title(&mut editor, 0.0);
        let mut tiny = Authority::new("doc", 1).with_limits(Limits {
            max_prepared_bytes: 1,
            ..Limits::default()
        });
        let tiny_owner = owner(&tiny);
        assert_eq!(
            tiny.prepare(
                &editor,
                0,
                &tiny_owner,
                submission("1", 0, vec![opacity(&clip, 0.5)])
            ),
            Err(AuthorityError::ResourceLimit),
            "no partial preparation"
        );

        let mut short = Authority::new("doc", 1).with_limits(Limits {
            prepared_ttl: 0,
            ..Limits::default()
        });
        let owner = owner(&short);
        let prepared = short
            .prepare(
                &editor,
                0,
                &owner,
                submission("1", 0, vec![opacity(&clip, 0.5)]),
            )
            .expect("prepares");
        let mut with_prepared = submission("1", 0, vec![opacity(&clip, 0.5)]);
        with_prepared.prepared = Some(prepared.prepared);
        let mut revision = 0;
        assert_eq!(
            short.submit(&mut editor, &mut revision, &owner, with_prepared),
            Err(AuthorityError::UnknownPrepared),
            "an expired preparation is not usable"
        );
        assert_eq!(revision, 0);
    }
}
