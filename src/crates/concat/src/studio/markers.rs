//! Transient marker interaction. No document mutation occurs until release.
use concat_project::{
    Command,
    model::{Marker, MarkerKind, Project},
};

/// Build the same command for keyboard creation and editor-level tests.
fn chapter_command(project: Option<&Project>, playhead: f64, label: String) -> Option<Command> {
    project?;
    if !playhead.is_finite() {
        return None;
    }
    Some(Command::AddMarker {
        timeline_id: None,
        time: playhead.max(0.0),
        label,
        kind: Some(MarkerKind::Chapter),
    })
}

impl super::Studio {
    pub fn add_marker(&mut self) {
        self.cancel_marker_drag();
        let Some(command) = chapter_command(
            self.session.as_ref().map(|session| session.project()),
            f64::from(self.playhead),
            crate::i18n::t("markers.chapter"),
        ) else {
            return;
        };
        self.flush_commit();
        self.end_audition();
        let Some(id) = self.apply(command) else {
            return;
        };
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let timeline = session.project().active();
        let context = MarkerContext {
            session_epoch: crate::host::project_epoch(),
            timeline_id: timeline.id.clone(),
            revision: self.revision,
        };
        self.selection.clear();
        self.transition_selected = None;
        self.markers.select(&context, &timeline.markers, &id);
    }
}

impl super::Studio {
    pub fn clear_marker_focus(&mut self) {
        self.cancel_marker_drag();
        relinquish_focus(&mut self.markers, &mut self.marker_echo, &mut self.echo);
    }

    pub fn marker_rename_state(&self) -> (String, String) {
        self.markers.rename.clone().unwrap_or_default()
    }

    pub fn marker_rename(&mut self, id: &str) {
        self.cancel_marker_drag();
        self.flush_commit();
        self.end_audition();
        let Some(context) = self.marker_context() else {
            return;
        };
        self.markers.begin_rename(
            &context,
            &self.session.as_ref().unwrap().project().active().markers,
            id,
        );
    }

    pub fn marker_renamed(&mut self, id: &str, label: &str, cancel: bool) {
        let Some(context) = self.marker_context() else {
            return;
        };
        if self
            .markers
            .rename
            .as_ref()
            .is_none_or(|(held, _)| held != id)
        {
            return;
        }
        let result = self.markers.finish_rename(
            &context,
            &self.session.as_ref().unwrap().project().active().markers,
            label,
            cancel,
        );
        match result {
            Ok(Some(command)) => {
                self.apply(command);
                if let Some(context) = self.marker_context() {
                    self.markers.select(
                        &context,
                        &self.session.as_ref().unwrap().project().active().markers,
                        id,
                    );
                }
            }
            Err(()) => self.notify(&crate::i18n::t("markers.emptyLabel"), true),
            _ => {}
        }
    }

    pub fn marker_delete(&mut self, id: &str) {
        // Explicit callbacks never route through clip deletion, even stale IDs.
        self.delete_marker_owned(Some(id), false);
    }

    pub fn delete_marker_owned(&mut self, id: Option<&str>, ripple: bool) -> bool {
        let owned = self.markers.owns_marker_focus();
        if !owned {
            return false;
        }
        self.cancel_marker_drag();
        let Some(context) = self.marker_context() else {
            return true;
        };
        let command = self.markers.delete_command(
            &context,
            &self.session.as_ref().unwrap().project().active().markers,
            id,
        );
        if !ripple && let Some(command) = command {
            self.apply(command);
        }
        true
    }

    fn marker_context(&self) -> Option<MarkerContext> {
        Some(MarkerContext {
            session_epoch: crate::host::project_epoch(),
            timeline_id: self.session.as_ref()?.project().active().id.clone(),
            revision: self.revision,
        })
    }

    /// Called at mutable event seams, never from the read-only publisher.
    pub fn reconcile_markers(&mut self) {
        if let Some(context) = self.marker_context() {
            let markers = &self.session.as_ref().unwrap().project().active().markers;
            self.markers.reconcile(&context, markers);
        } else {
            self.markers.clear();
        }
        if self.markers.drag.is_none() {
            self.cancel_marker_drag();
        }
    }

    /// Ownership is relinquished before a foreign begin_echo can acquire it.
    pub fn cancel_marker_drag(&mut self) -> bool {
        if self.marker_echo {
            self.take_preview_echo();
        }
        relinquish_echo(&mut self.markers, &mut self.marker_echo, &mut self.echo)
    }

    pub fn select_marker(&mut self, id: &str) {
        self.cancel_marker_drag();
        self.flush_commit();
        self.end_audition();
        let Some(context) = self.marker_context() else {
            return;
        };
        let markers = &self.session.as_ref().unwrap().project().active().markers;
        if !self.markers.select(&context, markers, id) {
            return;
        }
        let time = markers.iter().find(|m| m.id == id).unwrap().time;
        if !time.is_finite() {
            return;
        }
        self.selection.clear();
        self.transition_selected = None;
        self.pause();
        self.seek_f64(time.max(0.0));
    }

    pub fn marker_drag_start(&mut self, id: &str) {
        self.select_marker(id);
        let Some(context) = self.marker_context() else {
            return;
        };
        // Never acquire a preview another gesture is still using.
        if self.echo.is_some() {
            return;
        }
        self.begin_echo(); // acquisition must precede ownership/controller drag
        let markers = &self.session.as_ref().unwrap().project().active().markers;
        if self.markers.begin_drag(&context, markers, id) {
            self.marker_echo = true;
        } else {
            self.take_preview_echo();
        }
    }

    pub fn marker_drag(&mut self, delta: f32) {
        self.reconcile_markers();
        if !self.marker_echo {
            return;
        }
        let Some(context) = self.marker_context() else {
            return;
        };
        let markers = &self.session.as_ref().unwrap().project().active().markers;
        let time = self
            .markers
            .preview_delta(&context, markers, f64::from(delta));
        let Some(time) = time else {
            self.cancel_marker_drag();
            return;
        };
        let id = self.markers.selected().unwrap();
        if let Some(marker) = self
            .echo
            .as_mut()
            .and_then(|p| p.active_mut().markers.iter_mut().find(|m| m.id == id))
        {
            if marker.time != time {
                marker.time = time;
                self.defer_preview_change();
            }
        } else {
            self.cancel_marker_drag();
        }
    }

    pub fn marker_drag_end(&mut self, cancelled: bool) {
        self.reconcile_markers();
        if !self.marker_echo {
            return;
        }
        let Some(context) = self.marker_context() else {
            return;
        };
        let command = self.markers.finish(
            &context,
            &self.session.as_ref().unwrap().project().active().markers,
            cancelled,
        );
        let selected = self.markers.selected().map(str::to_owned);
        self.cancel_marker_drag();
        if let Some(command) = command {
            self.apply(command);
            if let (Some(context), Some(id)) = (self.marker_context(), selected) {
                self.markers.select(
                    &context,
                    &self.session.as_ref().unwrap().project().active().markers,
                    &id,
                );
            }
        }
    }

    pub fn marker_choices(&mut self, first: i32, count: i32) -> Vec<crate::ui::MenuItemData> {
        self.reconcile_markers();
        let Some(session) = self.session.as_ref() else {
            return vec![];
        };
        let rows = marker_rows(session.project(), self.markers.selected());
        rows.into_iter()
            .skip(first.max(0) as usize)
            .take(count.max(0) as usize)
            .map(|m| crate::ui::MenuItemData {
                id: m.id,
                label: format!(
                    "{} · {} · {:.3}s",
                    m.label,
                    crate::i18n::t(if m.kind == 0 {
                        "markers.chapter"
                    } else {
                        "markers.note"
                    }),
                    m.time
                )
                .into(),
                kind: crate::ui::MenuRow::Action,
                enabled: true,
                ..Default::default()
            })
            .collect()
    }
}

fn relinquish_focus(state: &mut MarkerInteraction, owned: &mut bool, echo: &mut Option<Project>) {
    relinquish_echo(state, owned, echo);
    state.clear();
}

fn relinquish_echo(
    state: &mut MarkerInteraction,
    owned: &mut bool,
    echo: &mut Option<Project>,
) -> bool {
    let was_owned = std::mem::take(owned);
    state.drag = None;
    if was_owned {
        *echo = None;
    }
    was_owned
}

/// Production shaping: stable sort preserves document insertion order at ties.
pub(super) fn marker_rows(project: &Project, selected: Option<&str>) -> Vec<crate::ui::MarkerData> {
    let mut markers: Vec<_> = project.active().markers.iter().collect();
    markers.sort_by(|a, b| a.time.total_cmp(&b.time));
    markers
        .into_iter()
        .map(|m| crate::ui::MarkerData {
            id: m.id.clone().into(),
            label: m.label.clone().into(),
            kind: if m.kind == MarkerKind::Chapter { 0 } else { 1 },
            time: m.time as f32,
            selected: selected == Some(m.id.as_str()),
        })
        .collect()
}

/// A 28px hit target, grouped transitively when target intervals intersect.
/// Scroll is a common translation and cannot change these groups.
pub(super) fn marker_groups(
    rows: &[crate::ui::MarkerData],
    seconds_per_pixel: f32,
) -> Vec<crate::ui::MarkerGroupData> {
    let mut groups = Vec::new();
    let threshold = 28.0 * seconds_per_pixel.max(0.000001);
    let mut first = 0;
    while first < rows.len() {
        let mut end = first + 1;
        while end < rows.len() && rows[end].time - rows[end - 1].time < threshold {
            end += 1;
        }
        let chosen = rows[first..end]
            .iter()
            .find(|m| m.selected)
            .unwrap_or(&rows[first]);
        groups.push(crate::ui::MarkerGroupData {
            id: chosen.id.clone(),
            label: chosen.label.clone(),
            time: chosen.time,
            anchor_time: rows[first].time,
            kind: chosen.kind,
            selected: chosen.selected,
            first: first as i32,
            count: (end - first) as i32,
        });
        first = end;
    }
    groups
}

/// Apply preview positions to freshly grouped authoritative rows, keeping instances stable.
pub(super) fn preview_marker_groups(
    groups: &mut [crate::ui::MarkerGroupData],
    rows: &[crate::ui::MarkerData],
) {
    for group in groups {
        if group.selected {
            if let Some(row) = rows.iter().find(|row| row.id == group.id) {
                // Translate by the selected marker's clamped preview displacement,
                // preserving its offset from the group's positional anchor.
                group.anchor_time += row.time - group.time;
                group.time = row.time;
            }
        }
    }
}

/// Must come from the authoritative session, never Studio's gesture echo.
/// Bump `session_epoch` on every new/open/close (even reopening the same file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MarkerContext {
    pub session_epoch: u64,
    pub timeline_id: String,
    pub revision: u64,
}

#[derive(Default)]
pub(super) struct MarkerInteraction {
    context: Option<MarkerContext>,
    selected: Option<String>,
    owns_marker_focus: bool,
    drag: Option<MarkerDrag>,
    rename: Option<(String, String)>,
}

struct MarkerDrag {
    marker_id: String,
    context: MarkerContext,
    original_time: f64,
    preview_time: f64,
}

impl MarkerInteraction {
    fn begin_rename(&mut self, context: &MarkerContext, markers: &[Marker], id: &str) -> bool {
        // A delayed callback may not adopt a newer revision's selection.
        self.reconcile(context, markers);
        if self.selected() != Some(id) {
            return false;
        }
        let Some(marker) = markers.iter().find(|m| m.id == id) else {
            return false;
        };
        self.rename = Some((id.to_owned(), marker.label.clone()));
        true
    }
    fn finish_rename(
        &mut self,
        context: &MarkerContext,
        markers: &[Marker],
        label: &str,
        cancel: bool,
    ) -> Result<Option<Command>, ()> {
        self.reconcile(context, markers);
        let Some((id, original)) = self.rename.take() else {
            return Ok(None);
        };
        if cancel {
            return Ok(None);
        }
        let label = label.trim();
        if label.is_empty() {
            return Err(());
        }
        if label == original {
            return Ok(None);
        }
        Ok(Some(Command::UpdateMarker {
            marker_id: id,
            time: None,
            label: Some(label.into()),
            kind: None,
        }))
    }
    fn delete_command(
        &mut self,
        context: &MarkerContext,
        markers: &[Marker],
        id: Option<&str>,
    ) -> Option<Command> {
        self.reconcile(context, markers);
        self.rename = None;
        let selected = self.selected.as_ref()?;
        if id.is_some_and(|id| id != selected) {
            return None;
        }
        Some(Command::RemoveMarkers {
            marker_ids: vec![selected.clone()],
        })
    }
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }
    pub fn owns_marker_focus(&self) -> bool {
        self.owns_marker_focus
    }
    /// Explicit clip/empty selection relinquishes marker delete ownership.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// Supply the current session context and its active timeline's markers.
    /// Invalidation keeps delete ownership until an explicit `clear`/selection,
    /// so a stale marker Delete cannot accidentally remove selected clips.
    pub fn reconcile(&mut self, context: &MarkerContext, markers: &[Marker]) {
        if self.context.as_ref() != Some(context)
            || self
                .selected
                .as_ref()
                .is_some_and(|id| !markers.iter().any(|m| &m.id == id))
        {
            self.selected = None;
            self.drag = None;
            self.rename = None;
        }
        if self.drag.as_ref().is_some_and(|drag| {
            &drag.context != context
                || !markers.iter().any(|m| {
                    m.id == drag.marker_id && m.time.is_finite() && m.time == drag.original_time
                })
        }) {
            self.drag = None;
        }
        self.context = Some(context.clone());
    }

    pub fn select(&mut self, context: &MarkerContext, markers: &[Marker], id: &str) -> bool {
        self.reconcile(context, markers);
        self.drag = None;
        self.rename = None;
        self.owns_marker_focus = true;
        self.selected = markers.iter().find(|m| m.id == id).map(|m| m.id.clone());
        self.selected.is_some()
    }

    pub fn begin_drag(&mut self, context: &MarkerContext, markers: &[Marker], id: &str) -> bool {
        if !self.select(context, markers, id) {
            return false;
        }
        let marker = markers.iter().find(|m| m.id == id).unwrap();
        if !marker.time.is_finite() || marker.time < 0.0 {
            return false;
        }
        self.drag = Some(MarkerDrag {
            marker_id: id.to_owned(),
            context: context.clone(),
            original_time: marker.time,
            preview_time: marker.time,
        });
        true
    }

    /// Total displacement in timeline seconds from pointer-down, not an
    /// absolute pointer position or an incremental delta. Keeps grab offset.
    /// Non-finite input/sums cancel rather than releasing a previous preview.
    pub fn preview_delta(
        &mut self,
        context: &MarkerContext,
        markers: &[Marker],
        delta: f64,
    ) -> Option<f64> {
        self.reconcile(context, markers);
        let drag = self.drag.as_mut()?;
        let time = drag.original_time + delta;
        if !delta.is_finite() || !time.is_finite() {
            self.drag = None;
            return None;
        }
        drag.preview_time = time.max(0.0);
        Some(drag.preview_time)
    }

    /// Consumes release (or Escape via `cancel`). Apply the returned command
    /// synchronously through Studio::apply; previews never enter history.
    pub fn finish(
        &mut self,
        context: &MarkerContext,
        markers: &[Marker],
        cancel: bool,
    ) -> Option<Command> {
        self.reconcile(context, markers);
        let drag = self.drag.take()?;
        if cancel || drag.preview_time == drag.original_time {
            return None;
        }
        Some(Command::UpdateMarker {
            marker_id: drag.marker_id,
            time: Some(drag.preview_time),
            label: None,
            kind: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::Editor;

    #[test]
    // spectra-scenario: timeline-markers / Two markers at the same time
    // spectra-scenario: timeline-markers / Document and timeline updates
    fn publication_active_stable_kinds_selection_and_empty() {
        let mut project = Project::new();
        assert!(marker_rows(&project, None).is_empty());
        for (id, time, kind) in [
            ("late", 10.0, MarkerKind::Chapter),
            ("a", 3.0, MarkerKind::Note),
            ("b", 3.0, MarkerKind::Chapter),
        ] {
            project.active_mut().markers.push(Marker {
                id: id.into(),
                time,
                label: format!("label {id}"),
                kind,
                extra: Default::default(),
            });
        }
        let before = project.clone();
        let rows = marker_rows(&project, Some("b"));
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "late"]
        );
        assert_eq!((rows[0].kind, rows[1].kind), (1, 0));
        assert_eq!(rows[0].label.as_str(), "label a");
        assert_eq!(rows[0].time, 3.0);
        assert!(!rows[0].selected && rows[1].selected);
        assert!(
            marker_rows(&project, Some("missing"))
                .iter()
                .all(|m| !m.selected)
        );
        assert_eq!(project, before);
        let mut other = project.active().clone();
        other.id = "other".into();
        other.markers.clear();
        project.timelines.push(std::sync::Arc::new(other));
        project.active_timeline_id = "other".into();
        assert!(marker_rows(&project, Some("b")).is_empty());
    }

    #[test]
    // spectra-scenario: timeline-markers / Two markers at the same time
    fn chooser_groups_pixel_collisions_and_keeps_every_id() {
        let rows: Vec<_> = [("a", 3.0), ("b", 3.0), ("c", 3.1), ("d", 10.0)]
            .into_iter()
            .map(|(id, time)| crate::ui::MarkerData {
                id: id.into(),
                time,
                selected: id == "b",
                ..Default::default()
            })
            .collect();
        let groups = marker_groups(&rows, 0.05);
        assert_eq!(groups.len(), 2);
        assert_eq!(
            (groups[0].first, groups[0].count, groups[0].id.as_str()),
            (0, 3, "b")
        );
        assert_eq!((groups[1].first, groups[1].count), (3, 1));
        assert_eq!(marker_groups(&rows, 0.001).len(), 3);
        assert!(marker_groups(&[], 0.05).is_empty());
    }

    #[test]
    fn chooser_selected_nearby_marker_keeps_its_own_time() {
        let mut rows: Vec<_> = [("chapter", 3.0, 0), ("note", 3.1, 1), ("later", 10.0, 0)]
            .into_iter()
            .map(|(id, time, kind)| crate::ui::MarkerData {
                id: id.into(),
                label: format!("label {id}").into(),
                time,
                kind,
                selected: false,
            })
            .collect();
        let initial = marker_groups(&rows, 0.05);
        rows[1].selected = true;
        let selected = marker_groups(&rows, 0.05);
        assert_eq!(selected[0].time, 3.1);
        assert_eq!(initial[0].anchor_time, 3.0);
        assert_eq!(selected[0].anchor_time, initial[0].anchor_time);
        assert_eq!(selected[0].id.as_str(), "note");
        assert_eq!(selected[0].label.as_str(), "label note");
        assert_eq!(selected[0].kind, 1);
        assert!(selected[0].selected);
        assert_eq!(selected.len(), initial.len());
        assert_eq!((selected[0].first, selected[0].count), (0, 2));
        assert_eq!(selected[1], initial[1]);
        rows[1].time = 3.0;
        let exact = marker_groups(&rows, 0.05);
        assert_eq!(exact[0].time, 3.0);
        assert_eq!(exact[0].anchor_time, 3.0);
        assert_eq!(selected[1].time, 10.0);
        assert_eq!(selected[1].anchor_time, 10.0);
        assert_eq!(exact[0].id.as_str(), "note");
    }

    #[test]
    fn chooser_preview_translates_anchor_without_drift_or_reordering() {
        let original: Vec<_> = [("chapter", 3.0), ("note", 3.1), ("later", 10.0)]
            .into_iter()
            .map(|(id, time)| crate::ui::MarkerData {
                id: id.into(),
                time,
                selected: id == "note",
                ..Default::default()
            })
            .collect();
        let baseline = marker_groups(&original, 0.05);
        // Each publication starts from authoritative groups, not the previous preview.
        for time in [4.1, 4.1, 0.0, 4.1] {
            let mut preview = original.clone();
            preview[1].time = time;
            let mut groups = marker_groups(&original, 0.05);
            preview_marker_groups(&mut groups, &preview);
            assert!((groups[0].anchor_time - (3.0 + time - 3.1)).abs() < 0.00001);
            assert_eq!(groups[0].time, time);
            assert_eq!(groups[0].id, baseline[0].id);
            assert_eq!((groups[0].first, groups[0].count), (0, 2));
            assert_eq!(groups.len(), baseline.len());
            assert_eq!(groups[1], baseline[1]);
            let mut single = marker_groups(&original[1..2], 0.05);
            preview_marker_groups(&mut single, &preview);
            assert!((single[0].anchor_time - time).abs() < 0.00001);
            assert_eq!(single[0].time, time);
        }
    }

    #[test]
    fn handoff_cancels_marker_but_late_cancel_preserves_foreign_echo() {
        let (editor, ctx, id, mut state) = setup();
        assert!(state.begin_drag(&ctx, &editor.project().active().markers, &id));
        let mut echo = Some(editor.project().clone());
        let mut owned = true;
        assert!(relinquish_echo(&mut state, &mut owned, &mut echo));
        assert!(echo.is_none() && !owned && state.drag.is_none());
        // The foreign begin_echo now obtains its own preview.
        echo = Some(editor.project().clone());
        echo.as_mut().unwrap().active_mut().markers[0].label = "foreign".into();
        assert!(!relinquish_echo(&mut state, &mut owned, &mut echo));
        assert_eq!(echo.unwrap().active().markers[0].label, "foreign");
        assert!(
            state
                .finish(&ctx, &editor.project().active().markers, false)
                .is_none()
        );
    }

    #[test]
    fn chapter_command_requires_project_and_finite_playhead() {
        assert!(chapter_command(None, 12.5, "Chapter".into()).is_none());
        let editor = Editor::new();
        for time in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(chapter_command(Some(editor.project()), time, "Chapter".into()).is_none());
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Typing is not marker editing
    fn typing_and_modal_sheet_gate_global_marker_mute_and_delete_shortcuts() {
        let lib_rs = include_str!("../lib.rs");
        assert!(lib_rs.contains("if on_start {"));
        assert!(lib_rs.contains(
            "if action != \"save\" && (typing(&app) || shell.studio.borrow().sheet_open()) {"
        ));
        let prefs = crate::prefs::Preferences::default();
        assert_eq!(
            crate::keymap::resolve(&prefs, "shift+m"),
            Some("add-marker")
        );
        assert_eq!(crate::keymap::resolve(&prefs, "m"), Some("mute"));
        assert!(chapter_command(None, 12.5, "Chapter".into()).is_none());
    }

    #[test]
    // spectra-scenario: timeline-markers / Chapter at the playhead
    fn chapter_command_uses_playhead_and_one_undo() {
        for (time, expected) in [(12.5, 12.5), (-2.0, 0.0)] {
            let mut editor = Editor::new();
            let command = chapter_command(Some(editor.project()), time, "Chapter".into()).unwrap();
            let result = editor.apply(command).unwrap();
            assert!(result.applied);
            let marker = &editor.project().active().markers[0];
            assert_eq!(Some(&marker.id), result.created_id.as_ref());
            assert_eq!(marker.time, expected);
            assert_eq!(marker.label, "Chapter");
            assert_eq!(marker.kind, concat_project::model::MarkerKind::Chapter);
            assert!(editor.undo());
            assert!(editor.project().active().markers.is_empty());
            assert!(!editor.undo());
        }
    }

    fn setup() -> (Editor, MarkerContext, String, MarkerInteraction) {
        let mut editor = Editor::new();
        let id = editor
            .apply(Command::AddMarker {
                timeline_id: None,
                time: 3.0,
                label: "Intro".into(),
                kind: None,
            })
            .unwrap()
            .created_id
            .unwrap();
        let context = MarkerContext {
            session_epoch: 1,
            timeline_id: editor.project().active().id.clone(),
            revision: 1,
        };
        (editor, context, id, MarkerInteraction::default())
    }

    #[test]
    // spectra-scenario: timeline-markers / Rename once and cancel
    fn rename_consumes_draft_before_blur_and_rejects_stale_context() {
        let (mut editor, ctx, id, mut state) = setup();
        state.select(&ctx, &editor.project().active().markers, &id);
        assert!(state.begin_rename(&ctx, &editor.project().active().markers, &id));
        let command = state
            .finish_rename(
                &ctx,
                &editor.project().active().markers,
                "  New Intro  ",
                false,
            )
            .unwrap()
            .unwrap();
        assert!(editor.apply(command).unwrap().applied);
        assert!(
            state
                .finish_rename(
                    &ctx,
                    &editor.project().active().markers,
                    "  New Intro  ",
                    false
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(editor.project().active().markers[0].label, "New Intro");
        assert!(editor.undo());
        assert_eq!(editor.project().active().markers[0].label, "Intro");
        for (label, cancel) in [("Intro", false), ("changed", true), ("   ", false)] {
            state.begin_rename(&ctx, &editor.project().active().markers, &id);
            let result =
                state.finish_rename(&ctx, &editor.project().active().markers, label, cancel);
            assert!(result.is_err() || result.unwrap().is_none());
            assert!(
                state
                    .finish_rename(&ctx, &editor.project().active().markers, "late blur", false)
                    .unwrap()
                    .is_none()
            );
        }
        for dimension in 0..3 {
            state.select(&ctx, &editor.project().active().markers, &id);
            state.begin_rename(&ctx, &editor.project().active().markers, &id);
            let mut next = ctx.clone();
            match dimension {
                0 => next.session_epoch += 1,
                1 => next.timeline_id.push('x'),
                _ => next.revision += 1,
            }
            assert!(
                state
                    .finish_rename(&next, &editor.project().active().markers, "stale", false)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Rename once and cancel
    fn trimmed_intro_one_command_and_lifecycle_preserves_foreign_echo() {
        let (mut editor, ctx, id, mut state) = setup();
        editor
            .apply(Command::UpdateMarker {
                marker_id: id.clone(),
                time: None,
                label: Some("Chapter".into()),
                kind: None,
            })
            .unwrap();
        state.select(&ctx, &editor.project().active().markers, &id);
        assert!(state.begin_rename(&ctx, &editor.project().active().markers, &id));
        editor
            .apply(
                state
                    .finish_rename(&ctx, &editor.project().active().markers, " Intro ", false)
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
        assert!(
            state
                .finish_rename(&ctx, &editor.project().active().markers, " Intro ", false)
                .unwrap()
                .is_none()
        );
        assert_eq!(editor.project().active().markers[0].label, "Intro");
        editor.undo();
        assert_eq!(editor.project().active().markers[0].label, "Chapter");
        for owned in [false, true] {
            state.select(&ctx, &editor.project().active().markers, &id);
            state.begin_rename(&ctx, &editor.project().active().markers, &id);
            let mut echo = Some(editor.project().clone());
            let mut marker_owned = owned;
            relinquish_focus(&mut state, &mut marker_owned, &mut echo);
            assert_eq!(echo.is_none(), owned);
            assert!(!state.owns_marker_focus());
            assert!(
                state
                    .finish_rename(&ctx, &editor.project().active().markers, "late", false)
                    .unwrap()
                    .is_none()
            );
        }
        state.select(&ctx, &editor.project().active().markers, &id);
        let mut stale = ctx.clone();
        stale.revision += 1;
        assert!(
            state
                .delete_command(&stale, &editor.project().active().markers, Some(&id))
                .is_none()
        );
        assert!(state.owns_marker_focus());
        assert!(!state.begin_rename(&stale, &editor.project().active().markers, "unknown"));
    }

    #[test]
    // spectra-scenario: timeline-markers / Delete only the selected marker
    fn delete_owned_stale_attempts_never_fall_through() {
        let (mut editor, ctx, id, mut state) = setup();
        editor
            .apply(Command::AddMarker {
                timeline_id: None,
                time: 4.0,
                label: "Other".into(),
                kind: None,
            })
            .unwrap();
        editor
            .apply(Command::AddTextClip {
                track_id: None,
                start: 0.0,
                style: None,
                duration: Some(10.0),
                offset_y: None,
                above: true,
            })
            .unwrap();
        let clips = editor.project().active().clips.clone();
        assert!(!clips.is_empty());
        state.select(&ctx, &editor.project().active().markers, &id);
        let command = state
            .delete_command(&ctx, &editor.project().active().markers, Some(&id))
            .unwrap();
        editor.apply(command).unwrap();
        assert_eq!(editor.project().active().clips, clips);
        assert_eq!(editor.project().active().markers.len(), 1);
        assert_eq!(editor.project().active().markers[0].label, "Other");
        assert!(
            state
                .delete_command(&ctx, &editor.project().active().markers, Some(&id))
                .is_none()
        );
        assert!(state.owns_marker_focus());
        state.clear();
        assert!(!state.owns_marker_focus());
    }

    #[test]
    // spectra-scenario: timeline-markers / Drag and undo
    // spectra-scenario: timeline-markers / Drag and undo / Gesture outcomes
    fn release_is_exactly_one_editor_edit_with_undo_redo() {
        for (delta, expected) in [(2.25, 5.25), (-5.0, 0.0)] {
            let (mut editor, ctx, id, mut state) = setup();
            assert!(state.begin_drag(&ctx, &editor.project().active().markers, &id));
            for d in [1.0, delta] {
                assert_eq!(
                    state.preview_delta(&ctx, &editor.project().active().markers, d),
                    Some((3.0 + d).max(0.0))
                );
                assert_eq!(editor.project().active().markers[0].time, 3.0);
            }
            let command = state
                .finish(&ctx, &editor.project().active().markers, false)
                .expect("changed release");
            assert!(
                state
                    .finish(&ctx, &editor.project().active().markers, false)
                    .is_none()
            );
            assert!(editor.apply(command).unwrap().applied);
            assert_eq!(editor.project().active().markers[0].time, expected);
            assert!(editor.undo());
            assert_eq!(editor.project().active().markers[0].time, 3.0);
            assert!(editor.undo()); // Only the original addition remains.
            assert!(editor.project().active().markers.is_empty());
            assert!(!editor.undo());
            assert!(editor.redo());
            assert_eq!(editor.project().active().markers[0].time, 3.0);
            assert!(editor.redo());
            assert_eq!(editor.project().active().markers[0].time, expected);
            assert!(!editor.redo());
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Drag and undo / Gesture outcomes
    fn click_zero_return_to_origin_and_escape_do_not_add_history() {
        for (delta, cancel) in [(None, false), (Some(0.0), false), (Some(2.25), true)] {
            let (mut editor, ctx, id, mut state) = setup();
            assert!(state.begin_drag(&ctx, &editor.project().active().markers, &id));
            if let Some(delta) = delta {
                state.preview_delta(&ctx, &editor.project().active().markers, 2.25);
                state.preview_delta(&ctx, &editor.project().active().markers, delta);
            }
            assert!(
                state
                    .finish(&ctx, &editor.project().active().markers, cancel)
                    .is_none()
            );
            assert_eq!(editor.project().active().markers[0].time, 3.0);
            assert!(editor.undo());
            assert!(editor.project().active().markers.is_empty());
            assert!(!editor.undo());
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Revision changes during preview
    fn authoritative_context_changes_fail_closed_even_when_echo_survives() {
        for change in 0..3 {
            let (editor, ctx, id, mut state) = setup();
            let echo = editor.project().clone();
            assert!(state.begin_drag(&ctx, &echo.active().markers, &id));
            state.preview_delta(&ctx, &echo.active().markers, 2.25);
            let mut current = ctx.clone();
            match change {
                0 => current.session_epoch += 1,
                1 => current.timeline_id.push('x'),
                _ => current.revision += 1,
            }
            assert!(
                state
                    .finish(&current, &editor.project().active().markers, false)
                    .is_none()
            );
            assert!(state.selected().is_none());
            assert!(
                state.owns_marker_focus(),
                "stale Delete must not fall through to clips"
            );
            assert!(state.finish(&ctx, &echo.active().markers, false).is_none());
        }
    }

    #[test]
    // spectra-scenario: timeline-markers / Document and timeline updates
    fn missing_marker_invalid_selection_and_explicit_clear() {
        let (editor, ctx, id, mut state) = setup();
        assert!(state.begin_drag(&ctx, &editor.project().active().markers, &id));
        state.preview_delta(&ctx, &editor.project().active().markers, 2.25);
        state.reconcile(&ctx, &[]);
        assert!(state.finish(&ctx, &[], false).is_none());
        assert!(state.selected().is_none());
        assert!(state.owns_marker_focus());
        assert!(!state.select(&ctx, &[], "stale"));
        assert!(state.owns_marker_focus());
        state.clear();
        assert!(!state.owns_marker_focus());
        assert!(state.selected().is_none());
        assert!(!state.begin_drag(&ctx, &[], &id));
    }

    #[test]
    fn invalid_numbers_cancel_instead_of_committing_last_preview() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let (editor, ctx, id, mut state) = setup();
            assert!(state.begin_drag(&ctx, &editor.project().active().markers, &id));
            state.preview_delta(&ctx, &editor.project().active().markers, 2.25);
            assert!(
                state
                    .preview_delta(&ctx, &editor.project().active().markers, value)
                    .is_none()
            );
            assert!(
                state
                    .finish(&ctx, &editor.project().active().markers, false)
                    .is_none()
            );
            let mut markers = editor.project().active().markers.clone();
            markers[0].time = value;
            assert!(!state.begin_drag(&ctx, &markers, &id));
        }
    }
}
