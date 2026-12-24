// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The engine-owned editing session.
//!
//! Open a project folder and the engine holds the edit: every mutation is a
//! `concat_project` [`Command`], applied with undo recorded, and the new
//! state is what the window draws. The window never keeps a model of its
//! own; it renders the [`Project`] this session hands back.
//!
//! Saving reuses `projects::save`'s temp-file-and-rename, so the document on
//! disk is written by exactly one code path.

use std::sync::atomic::{AtomicU64, Ordering};

use concat_project::authority::{
    Authority, AuthorityError, AuthorityId, DocumentHandle, EntryPoint, Epoch, PreparedView,
    Principal, Receipt, RevokeOutcome, ScopeGrant, ScopedView, Submission,
};
use concat_project::model::VideoSettings;
use concat_project::{Command, DocumentSettings, Editor, Project};
use serde::Serialize;

use crate::projects;

/// Distinguishes live documents in one process. It is not a secret.
static NEXT_AUTHORITY: AtomicU64 = AtomicU64::new(1);

fn fresh_authority_id() -> String {
    format!(
        "document-{}-{}",
        std::process::id(),
        NEXT_AUTHORITY.fetch_add(1, Ordering::Relaxed)
    )
}

/// A value a restarted process is very unlikely to repeat: wall-clock
/// nanoseconds mixed with the process id. Epoch identity is not a secret;
/// it only has to keep two lives of a document apart.
fn fresh_epoch() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ (u64::from(std::process::id()) << 32)
}

/// One open project: its folder, its settings and its undo history.
pub struct Session {
    /// The project folder, for saving.
    path: String,
    settings: DocumentSettings,
    editor: Editor,
    /// The links to retired effects the open rewrote, old id and new, each
    /// pair once: what the window names as the project opens.
    upgraded: Vec<(String, String)>,
    /// The clips whose retired fields the open took off.
    retired: concat_project::RetiredFields,
    /// Counts the changes to what a save would write: every applied
    /// command - a tab selected or moved too, kept out of the undo history
    /// but saved with the document - and every undo or redo that did
    /// something.
    revision: u64,
    /// `revision` when the session was opened or last saved.
    saved: u64,
    /// The M0 document authority: stable identity, epoch, prepared work,
    /// receipts and grants.
    authority: Authority,
    /// The public revision every persistent change advances. Separate from
    /// `revision`, which only decides whether the document is unsaved.
    document_revision: u64,
}

/// What every mutating call returns: the authoritative state plus history
/// availability, so undo/redo affordances are never guessing.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EditorView {
    /// The whole project, as the engine holds it.
    pub project: Project,
    /// Whether there is something to undo.
    pub can_undo: bool,
    /// Whether there is something to redo.
    pub can_redo: bool,
    /// The settings as the session holds them - the document's own output
    /// size wins over the manifest's on open.
    pub settings: SettingsView,
    /// The id a creating command minted, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_id: Option<String>,
    /// What the edit has to tell its caller beside its result - a mask box
    /// widened to the smallest a mask holds, say. Left out when nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// The session's settings, as the window shows them.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// Project name.
    pub name: String,
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Frame rate numerator.
    pub rate_num: i64,
    /// Frame rate denominator.
    pub rate_den: i64,
}

impl Session {
    /// Opens a project folder as the editing session.
    ///
    /// A folder with no document yet opens as an empty project rather than
    /// failing, but a document that is there and cannot be read or parsed
    /// is an error, because silently replacing an edit with emptiness is
    /// how projects get lost. `settings` come from the manifest and seed the first timeline
    /// of a project that has no document yet; a document that loads brings
    /// every timeline's own frame with it, and those win, because that is
    /// where an edited frame was saved.
    pub fn open(path: &str, settings: DocumentSettings) -> Result<Session, String> {
        Session::open_with_epoch(path, settings, fresh_epoch())
    }

    /// [`Session::open`] with an epoch the caller persisted: a restart must
    /// take a new one, never reuse an old prepared operation's.
    pub fn open_with_epoch(
        path: &str,
        settings: DocumentSettings,
        epoch: u64,
    ) -> Result<Session, String> {
        let editor = match projects::read_document(path) {
            Ok(Some(document)) => match Editor::from_document(&document) {
                Some(editor) => editor,
                // The settings-only manifest `create` writes: a project
                // closed before its first edit reopens empty, it is not
                // corrupt.
                None if projects::is_settings_only(&document) => {
                    Editor::with_video(settings.video())
                }
                None if concat_project::document_version(&document)
                    > concat_project::DOCUMENT_VERSION =>
                {
                    return Err(format!(
                        "{path} was saved by a newer Concat than this one: update to open it"
                    ));
                }
                None => {
                    return Err(format!("{path} holds a document this build cannot read"));
                }
            },
            // No document yet - a project created moments ago.
            Ok(None) => Editor::with_video(settings.video()),
            // Unreadable or not JSON: a save cut short, a disk in trouble.
            // The one thing open must not do is answer with an empty
            // project, since the next save would replace what was edited.
            Err(error) => return Err(error),
        };
        // A link to a retired effect opens as a link to the one that stands
        // in for it, its knobs carried over (`[[replaces]]`).
        let mut editor = editor;
        let catalogue = concat_effects::Catalogue::builtin();
        let mut upgraded: Vec<(String, String)> = Vec::new();
        editor.upgrade_links(|link| {
            let old = link.id.clone();
            let changed = catalogue.upgrade(link);
            let pair = (old, link.id.clone());
            // A link carried over to its own package's newer version opens
            // as it looked, near enough, and says nothing.
            if changed && pair.0 != pair.1 && !upgraded.contains(&pair) {
                upgraded.push(pair);
            }
            changed
        });
        // 0.2.4's mask effects, retired with no stand-in on the chain,
        // open as the clip's own mask (#239).
        for old in editor.upgrade_mask_effects() {
            upgraded.push((old, "mask".to_owned()));
        }
        // Fields an earlier version wrote and this one does not read, off
        // the clips, with the clips named for the window to say so.
        let retired = editor.drop_retired_fields();
        Ok(Session {
            path: path.to_owned(),
            settings,
            editor,
            upgraded,
            retired,
            revision: 0,
            saved: 0,
            authority: Authority::new(fresh_authority_id(), epoch),
            document_revision: 0,
        })
    }

    /// Opens the project a [`projects::ProjectInfo`] describes.
    pub fn open_info(info: &projects::ProjectInfo) -> Result<Session, String> {
        Session::open(
            &info.path,
            DocumentSettings {
                name: info.name.clone(),
                width: info.width,
                height: info.height,
                rate_num: info.rate_num,
                rate_den: info.rate_den,
                canvas: info.canvas,
            },
        )
    }

    /// [`Session::open_info`] with a persisted epoch.
    pub fn open_info_with_epoch(
        info: &projects::ProjectInfo,
        epoch: u64,
    ) -> Result<Session, String> {
        Session::open_with_epoch(
            &info.path,
            DocumentSettings {
                name: info.name.clone(),
                width: info.width,
                height: info.height,
                rate_num: info.rate_num,
                rate_den: info.rate_den,
                canvas: info.canvas,
            },
            epoch,
        )
    }

    /// The links to retired effects this open read as links to the
    /// effects that stand in for them, old id and new. Empty when the
    /// document named none; the change is the document's once it is saved.
    pub fn upgraded(&self) -> &[(String, String)] {
        &self.upgraded
    }

    /// The clips this open found with fields an earlier version wrote and
    /// this one no longer reads, now taken off: reversed ones that play
    /// forwards, animated ones that hold still. Empty for most documents.
    pub fn retired(&self) -> &concat_project::RetiredFields {
        &self.retired
    }

    /// The project folder.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The session's settings: the project's name, and the frame and rate of
    /// the timeline being edited.
    ///
    /// Built rather than stored, because the frame is the active timeline's
    /// and the active timeline changes under a tab click. Everything that
    /// renders - the monitor, the export - asks here and gets the frame of
    /// whatever it is about to draw.
    pub fn settings(&self) -> DocumentSettings {
        let video = self.editor.project().active().video;
        DocumentSettings {
            name: self.settings.name.clone(),
            width: video.width,
            height: video.height,
            rate_num: video.rate_num,
            rate_den: video.rate_den,
            canvas: video.canvas,
        }
    }

    /// The active timeline's frame and rate.
    pub fn video(&self) -> VideoSettings {
        self.editor.project().active().video
    }

    /// Sets the active timeline's frame and rate, as an edit - undoable,
    /// and this timeline's alone. Anything a frame could not be is ignored
    /// by the command, for the reason a zero dimension is in
    /// [`Session::prepare_save`].
    pub fn set_video(&mut self, video: VideoSettings) -> Result<EditorView, String> {
        let timeline_id = self.editor.project().active_timeline_id.clone();
        self.apply(Command::SetTimelineVideo { timeline_id, video })
    }

    /// The edit as it stands.
    pub fn project(&self) -> &Project {
        self.editor.project()
    }

    /// Whether there is something to undo.
    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }

    /// Whether there is something to redo.
    pub fn can_redo(&self) -> bool {
        self.editor.can_redo()
    }

    /// The current state without changing anything.
    pub fn view(&self) -> EditorView {
        self.view_with(None)
    }

    fn view_with(&self, created_id: Option<String>) -> EditorView {
        let settings = self.settings();
        EditorView {
            project: self.editor.project().clone(),
            can_undo: self.editor.can_undo(),
            can_redo: self.editor.can_redo(),
            settings: SettingsView {
                name: settings.name,
                width: settings.width,
                height: settings.height,
                rate_num: settings.rate_num,
                rate_den: settings.rate_den,
            },
            created_id,
            notes: Vec::new(),
        }
    }

    /// Applies one edit command and returns the new state.
    pub fn apply(&mut self, command: Command) -> Result<EditorView, String> {
        self.apply_within(None, command)
    }

    /// Applies one edit command as a move of `gesture`, so that a knob
    /// dragged through many values is one undo step; see
    /// `concat_project::Editor::apply_within`. `None` is a step of its own.
    pub fn apply_within(
        &mut self,
        gesture: Option<&str>,
        command: Command,
    ) -> Result<EditorView, String> {
        let outcome = self
            .editor
            .apply_within(gesture, command)
            .map_err(|error| error.to_string())?;
        if outcome.applied {
            self.revision += 1;
            self.document_revision += 1;
        }
        let mut view = self.view_with(outcome.created_id);
        view.notes = concat_project::notes::take();
        Ok(view)
    }

    /// Ends the gesture in progress: the next command naming it starts a
    /// new undo step.
    pub fn end_gesture(&mut self) {
        self.editor.end_gesture();
    }

    /// Steps the history back one edit.
    pub fn undo(&mut self) -> EditorView {
        if self.editor.undo() {
            self.revision += 1;
            self.document_revision += 1;
        }
        self.view()
    }

    /// Steps the history forward one edit.
    pub fn redo(&mut self) -> EditorView {
        if self.editor.redo() {
            self.revision += 1;
            self.document_revision += 1;
        }
        self.view()
    }

    /// Takes a new name, if there is one, and hands back what a save must
    /// write: the folder and the document. The frame is not a parameter any
    /// more - it is the active timeline's, set through [`Session::set_video`]
    /// as an edit. The disk write is the caller's, so it can happen off the
    /// thread that owns the session; [`Session::save`] does both.
    pub fn prepare_save(&mut self, name: Option<&str>) -> (String, serde_json::Value) {
        if let Some(name) = name {
            let trimmed = name.trim();
            if !trimmed.is_empty() && self.settings.name != trimmed {
                self.settings.name = trimmed.to_owned();
                self.revision += 1;
                self.document_revision += 1;
            }
        }
        (self.path.clone(), self.editor.to_document(&self.settings))
    }

    /// Writes the session's document to its project folder.
    pub fn save(&mut self, name: Option<&str>) -> Result<(), String> {
        let (path, document) = self.prepare_save(name);
        projects::save(&path, &document)?;
        self.saved = self.revision;
        Ok(())
    }

    /// Whether something changed since the session was opened or last
    /// saved through [`Session::save`]. An undo back to the saved state
    /// still counts: the history moved, and asking the document whether
    /// it is the same again is not worth what it would cost to be sure.
    pub fn unsaved(&self) -> bool {
        self.revision != self.saved
    }

    /// The document as it would be saved.
    pub fn document(&self) -> serde_json::Value {
        self.editor.to_document(&self.settings)
    }

    /// The public revision: every persistent change, and nothing transient.
    pub fn document_revision(&self) -> u64 {
        self.document_revision
    }

    /// The live document authority.
    pub fn authority(&self) -> &Authority {
        &self.authority
    }

    /// The stable identity of this live document.
    pub fn authority_id(&self) -> &AuthorityId {
        self.authority.id()
    }

    /// The epoch of this life of the document.
    pub fn epoch(&self) -> Epoch {
        self.authority.epoch()
    }

    /// Attaches an authenticated principal. The transport is responsible for
    /// deciding which principal a connection is; this never reads one from a
    /// request payload.
    pub fn attach(
        &self,
        principal: concat_project::authority::Principal,
    ) -> Result<DocumentHandle, AuthorityError> {
        self.authority.attach(principal)
    }

    /// Issues a principal grant. Owner only.
    pub fn grant(
        &mut self,
        issuer: &DocumentHandle,
        principal: Principal,
        scope: ScopeGrant,
    ) -> Result<(), AuthorityError> {
        self.authority.grant(issuer, principal, scope)
    }

    /// Registers a task authorization. Owner only.
    pub fn grant_task(
        &mut self,
        issuer: &DocumentHandle,
        task_id: &str,
    ) -> Result<(), AuthorityError> {
        self.authority.grant_task(issuer, task_id)
    }

    /// Whether one entry - a document call, a search, an event or an
    /// artifact - is open to this handle.
    pub fn authorize_entry(
        &self,
        handle: &DocumentHandle,
        entry: EntryPoint,
    ) -> Result<(), AuthorityError> {
        self.authority.authorize_entry(handle, entry)
    }

    /// Reads only what a handle may reach, never the whole `EditorView`.
    pub fn scoped_view(&self, handle: &DocumentHandle) -> Result<ScopedView, AuthorityError> {
        self.authority
            .scoped_view(handle, &self.editor, self.document_revision)
    }

    /// Prepares a submission against the live document.
    pub fn prepare(
        &mut self,
        handle: &DocumentHandle,
        submission: Submission,
    ) -> Result<PreparedView, AuthorityError> {
        self.authority
            .prepare(&self.editor, self.document_revision, handle, submission)
    }

    /// Submits an operation, keeping the private unsaved counter in step
    /// with the public revision.
    pub fn submit(
        &mut self,
        handle: &DocumentHandle,
        submission: Submission,
    ) -> Result<Receipt, AuthorityError> {
        let before = self.document_revision;
        let receipt = self.authority.submit(
            &mut self.editor,
            &mut self.document_revision,
            handle,
            submission,
        )?;
        self.revision += self.document_revision - before;
        Ok(receipt)
    }

    /// Reads one own-operation outcome.
    pub fn operation(
        &self,
        handle: &DocumentHandle,
        operation_id: &str,
    ) -> Result<Option<Receipt>, AuthorityError> {
        self.authority.operation(handle, operation_id)
    }

    /// Cancels one operation.
    pub fn cancel(
        &mut self,
        handle: &DocumentHandle,
        operation_id: &str,
    ) -> Result<Option<Receipt>, AuthorityError> {
        self.authority.cancel(handle, operation_id)
    }

    /// Revokes a task authorization.
    pub fn revoke_task(
        &mut self,
        handle: &DocumentHandle,
        task_id: &str,
    ) -> Result<RevokeOutcome, AuthorityError> {
        self.authority.revoke_task(handle, task_id)
    }

    /// Undoes one top receipt as its own operation.
    pub fn undo_receipt(
        &mut self,
        handle: &DocumentHandle,
        target: &Receipt,
        operation_id: &str,
    ) -> Result<Receipt, AuthorityError> {
        let before = self.document_revision;
        let receipt = self.authority.undo_receipt(
            &mut self.editor,
            &mut self.document_revision,
            handle,
            target,
            operation_id,
        )?;
        self.revision += self.document_revision - before;
        Ok(receipt)
    }

    /// The active timeline flattened for rendering. This is what export and
    /// preview consume: the engine flattens its own session, so the pixels
    /// rendered are the model's, never a copy of it.
    pub fn flattened_clips(&self) -> Vec<concat_export::ExportClip> {
        concat_export::flatten::flatten_timeline_in(
            self.editor.project(),
            None,
            Some(std::path::Path::new(&self.path)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved project in a scratch folder.
    fn saved_session() -> (Session, tempfile::TempDir) {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = scratch.path().join("Revision");
        std::fs::create_dir_all(&path).expect("folder");
        let session = Session::open(&path.to_string_lossy(), settings()).expect("opens");
        (session, scratch)
    }

    fn title() -> Command {
        Command::AddTextClip {
            above: false,
            track_id: None,
            start: 0.0,
            style: None,
            duration: Some(1.0),
            offset_y: None,
        }
    }

    #[test]
    fn unsaved_follows_what_a_save_would_write() {
        let (mut session, _scratch) = saved_session();
        assert!(!session.unsaved(), "just opened");
        session.undo();
        assert!(!session.unsaved(), "an undo with nothing to undo");
        let refused = session.apply(Command::AddClipAtFirstFree {
            media_id: "m999".to_owned(),
            start: 0.0,
        });
        assert!(refused.is_err(), "no such media");
        assert!(!session.unsaved(), "a refused command changes nothing");
        let (mut session, _scratch) = saved_session();
        session.apply(title()).expect("applies");
        assert!(session.unsaved(), "an edit");
        session.save(None).expect("saves");
        assert!(!session.unsaved(), "saved");
        session.apply(title()).expect("applies");
        session.undo();
        assert!(
            session.unsaved(),
            "undone back to the saved state still counts"
        );
        session.save(None).expect("saves");
        let first = session.project().active_timeline_id.clone();
        session.apply(Command::AddTimeline).expect("applies");
        session.save(None).expect("saves");
        session
            .apply(Command::MoveTimeline {
                timeline_id: first,
                index: 1,
            })
            .expect("applies");
        assert!(session.unsaved(), "a moved tab is saved with the document");
    }

    fn settings() -> DocumentSettings {
        DocumentSettings {
            canvas: [0, 0, 0, 255],
            name: "Test".to_owned(),
            width: 1920,
            height: 1080,
            rate_num: 30,
            rate_den: 1,
        }
    }

    #[test]
    fn a_fresh_project_opens_empty_and_round_trips_a_save() {
        let scratch =
            std::env::temp_dir().join(format!("concat-session-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).expect("scratch dir");
        let info = projects::create(
            &scratch.to_string_lossy(),
            "Fresh",
            1920,
            1080,
            30,
            1,
            [0, 0, 0, 255],
        )
        .expect("creates");

        let mut session = Session::open_info(&info).expect("opens the settings-only manifest");
        assert!(!session.can_undo());
        assert_eq!(
            (session.settings().width, session.settings().height),
            (1920, 1080),
            "the manifest's frame seeds the first timeline"
        );
        let view = session
            .apply(Command::AddTrack { bottom: false })
            .expect("adds a track");
        assert!(view.can_undo);
        session
            .set_video(VideoSettings {
                canvas: [0, 0, 0, 255],
                width: 1280,
                height: 720,
                rate_num: 25,
                rate_den: 1,
                color_space: Default::default(),
            })
            .expect("sets the frame");
        session.save(Some("Renamed")).expect("saves");

        let reopened = Session::open(&info.path, settings()).expect("reopens");
        assert_eq!(
            reopened.settings().name,
            "Test",
            "the manifest's name is what open gets"
        );
        assert_eq!(
            (reopened.settings().width, reopened.settings().height),
            (1280, 720),
            "the document's frame wins over the manifest's"
        );
        assert_eq!(reopened.settings().rate_num, 25, "and so does its rate");
        assert_eq!(
            reopened.project().active().tracks.len(),
            session.project().active().tracks.len()
        );

        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn a_corrupt_document_is_refused() {
        let scratch =
            std::env::temp_dir().join(format!("concat-corrupt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).expect("scratch dir");
        std::fs::write(scratch.join("concat.json"), br#"{"timelines": "garbage"}"#)
            .expect("writes");
        assert!(Session::open(&scratch.to_string_lossy(), settings()).is_err());
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn a_truncated_document_is_refused_rather_than_replaced() {
        let scratch =
            std::env::temp_dir().join(format!("concat-truncated-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).expect("scratch dir");
        // A save cut short by a power cut or an outside tool: the file is
        // there, and it is not JSON. Opening it as an empty project would
        // let the next save replace whatever was edited.
        std::fs::write(
            scratch.join("concat.json"),
            br#"{"version": 1, "timelines": ["#,
        )
        .expect("writes");
        let opened = Session::open(&scratch.to_string_lossy(), settings());
        assert!(opened.is_err(), "a half document is not an empty project");
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn public_revision_covers_every_persistent_change_and_nothing_transient() {
        use concat_project::model::VideoSettings;

        let (mut session, _scratch) = saved_session();
        assert_eq!(session.document_revision(), 0, "just opened");
        session.apply(title()).expect("applies");
        assert_eq!(session.document_revision(), 1);
        session
            .apply(Command::AddTimeline)
            .expect("adds a timeline");
        assert_eq!(session.document_revision(), 2);
        let first = session.project().timelines[0].id.clone();
        session
            .apply(Command::SelectTimeline { timeline_id: first })
            .expect("selects");
        assert_eq!(
            session.document_revision(),
            3,
            "active timeline counts once"
        );
        session
            .set_video(VideoSettings {
                width: 1280,
                height: 720,
                ..session.video()
            })
            .expect("sets the frame");
        assert_eq!(session.document_revision(), 4);
        session.undo();
        assert_eq!(session.document_revision(), 5);
        session.redo();
        assert_eq!(session.document_revision(), 6);
        let before = session.document_revision();
        session.save(None).expect("saves");
        assert_eq!(session.document_revision(), before, "saving is not an edit");
        session.save(Some("Test")).expect("the same name");
        assert_eq!(
            session.document_revision(),
            before,
            "the same name is no rename"
        );
        session.save(Some("Renamed")).expect("renames and saves");
        assert_eq!(
            session.document_revision(),
            before + 1,
            "a rename is an edit"
        );
        assert!(!session.unsaved(), "the rename was saved");
        session.end_gesture();
        assert_eq!(
            session.document_revision(),
            before + 1,
            "a gesture end is not an edit"
        );
        session
            .apply(Command::UpdateClip {
                clip_id: "missing".into(),
                patch: Default::default(),
            })
            .expect("tolerated no-op");
        assert_eq!(
            session.document_revision(),
            before + 1,
            "a tolerated no-op is not an edit"
        );
    }

    #[test]
    fn a_handle_is_bound_to_its_own_live_document() {
        use concat_project::authority::{
            AuthorityCommand, Intent, IntentKind, Principal, Submission,
        };

        let (mut session, _scratch) = saved_session();
        let owner = session.attach(Principal::Owner).expect("owner attaches");
        let clip = session
            .apply(title())
            .expect("applies")
            .created_id
            .expect("an id");
        let base = session.document_revision();
        let submission = Submission {
            session_epoch: session.epoch().0,
            base_revision: base,
            operation_id: "1".into(),
            intent: Intent {
                kind: IntentKind::Edit,
                semantic_target: "document".into(),
                task_id: None,
                base_revision: base,
                commands: vec![AuthorityCommand::SetOpacity {
                    clip_id: clip,
                    opacity: 0.5,
                }],
                dependencies: Vec::new(),
            },
            payload_digest: None,
            prepared: None,
        };
        let receipt = session.submit(&owner, submission.clone()).expect("commits");
        assert_eq!(session.document_revision(), base + 1);
        assert_eq!(
            session.operation(&owner, "1").expect("reads"),
            Some(receipt.clone())
        );
        assert_eq!(
            session.submit(&owner, submission).expect("retry"),
            receipt,
            "a retry returns the original receipt"
        );
        assert_eq!(
            session.document_revision(),
            base + 1,
            "and does not edit again"
        );

        let (other, _scratch) = saved_session();
        let foreign = other.attach(Principal::Owner).expect("attaches");
        assert!(
            session.operation(&foreign, "1").is_err(),
            "another live document's handle"
        );
    }

    #[test]
    fn delivery_entries_are_denied_at_the_session_too() {
        let (mut session, _scratch) = saved_session();
        let owner = session.attach(Principal::Owner).expect("owner attaches");
        session
            .grant(
                &owner,
                Principal::Delegated("w1".to_owned()),
                ScopeGrant::over(["c1".to_owned()]),
            )
            .expect("grants");
        let delegate = session
            .attach(Principal::Delegated("w1".to_owned()))
            .expect("attaches");
        for entry in [EntryPoint::Search, EntryPoint::Event, EntryPoint::Artifact] {
            assert_eq!(
                session.authorize_entry(&delegate, entry),
                Err(AuthorityError::Unauthorized),
                "{entry:?}"
            );
        }
        assert!(session.authorize_entry(&delegate, EntryPoint::Read).is_ok());
        assert!(session.authorize_entry(&owner, EntryPoint::Search).is_ok());
    }
}
