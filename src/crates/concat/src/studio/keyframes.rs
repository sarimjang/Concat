// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//! Keyframes.

use super::*;

/// All clip and Adjust instants, still in their original f64 identity space.
fn key_instants(clip: &Clip) -> Vec<f64> {
    let mut ats: Vec<_> = clip.keys.iter().map(|key| key.at).collect();
    if let Some(link) = clip.video_effects.iter().find(|link| link.id == ADJUST_ID) {
        ats.extend(link.keys.values().flatten().map(|key| key.at));
    }
    ats
}

fn key_mark_positions(clip: &Clip, tolerance: model::KeyTolerance) -> Vec<f64> {
    let mut ats = key_instants(clip);
    ats.sort_by(f64::total_cmp);
    ats.dedup_by(|a, b| tolerance.matches(*a, *b));
    ats
}

fn key_step_time(clip: &Clip, at: f64, delta: i32, tolerance: model::KeyTolerance) -> Option<f64> {
    key_step_target(clip, at, delta, tolerance).map(|target| clip.start + target * clip.duration)
}

fn key_step_target(
    clip: &Clip,
    at: f64,
    delta: i32,
    tolerance: model::KeyTolerance,
) -> Option<f64> {
    let candidates = key_instants(clip)
        .into_iter()
        .filter(|&key_at| !tolerance.matches(key_at, at));
    if delta < 0 {
        candidates.filter(|&key_at| key_at < at).reduce(f64::max)
    } else {
        candidates.filter(|&key_at| key_at > at).reduce(f64::min)
    }
}

fn key_ease_index(
    keys: &[(f64, f64, model::KeyEase)],
    at: f64,
    tolerance: model::KeyTolerance,
) -> i32 {
    keys.iter()
        .enumerate()
        .position(|(index, (key_at, _, _))| {
            index > 0 && (*key_at >= at || tolerance.matches(*key_at, at))
        })
        .map_or(-1, |index| index as i32)
}

fn toggle_key_command(
    clip: &Clip,
    property: model::KeyProperty,
    at: f64,
    tolerance: model::KeyTolerance,
) -> Command {
    let clip_id = clip.id.clone();
    if clip
        .key_at_with_tolerance(property, at, tolerance)
        .is_some()
    {
        Command::ClearClipKey {
            clip_id,
            property,
            at,
        }
    } else {
        let value = clip.value_at(property, at);
        // Preserve the existing inheritance rule, independent of identity.
        let ease = clip
            .keys_on(property)
            .rfind(|key| key.at < at)
            .map_or(model::KeyEase::LINEAR, |key| key.ease);
        Command::SetClipKey {
            clip_id,
            property,
            at,
            value,
            ease,
        }
    }
}

fn selected_ease_index<'a>(
    handles: impl Iterator<Item = &'a str>,
    selected: Option<&str>,
    fallback: i32,
) -> i32 {
    match selected {
        Some(selected) => handles
            .enumerate()
            .find(|(_, handle)| *handle == selected)
            .filter(|(index, _)| *index > 0)
            .map_or(-1, |(index, _)| index as i32),
        None => fallback,
    }
}

// GUI-only, bounded JSON tokens. Positions are IEEE-754 bits, never display
// decimals. Scope-local indices distinguish even equal stored positions.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyContext {
    epoch: u64,
    revision: u64,
    timeline: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
enum KeyScope {
    Clip(model::KeyProperty),
    Effect {
        entry: usize,
        id: String,
        param: String,
    },
    Ruler,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyHandle {
    version: u8,
    context: KeyContext,
    clip: String,
    scope: KeyScope,
    index: usize,
    at: u64,
}

const KEY_HANDLE_LIMIT: usize = 4096;
const STALE_KEY: &str = "Keyframe edit was not applied: the selected key changed. Select it again.";

fn key_handle(context: &KeyContext, clip: &Clip, scope: KeyScope, index: usize, at: f64) -> String {
    let handle = KeyHandle {
        version: 1,
        context: context.clone(),
        clip: clip.id.clone(),
        scope,
        index,
        at: at.to_bits(),
    };
    serde_json::to_string(&handle)
        .ok()
        .filter(|s| s.len() <= KEY_HANDLE_LIMIT)
        .unwrap_or_default()
}

fn resolve_key_handle(
    token: &str,
    context: &KeyContext,
    clip: &Clip,
    scope: &KeyScope,
    tolerance: model::KeyTolerance,
) -> Result<KeyHandle, String> {
    if token.len() > KEY_HANDLE_LIMIT {
        return Err(STALE_KEY.into());
    }
    let handle: KeyHandle = serde_json::from_str(token).map_err(|_| STALE_KEY.to_owned())?;
    if handle.version != 1
        || handle.context != *context
        || handle.clip != clip.id
        || handle.scope != *scope
    {
        return Err(STALE_KEY.into());
    }
    let at = match scope {
        KeyScope::Clip(property) => clip.keys_on(*property).nth(handle.index).map(|key| key.at),
        KeyScope::Effect { entry, id, param } => clip
            .video_effects
            .get(*entry)
            .filter(|link| link.id == *id)
            .and_then(|link| link.keys_on(param).get(handle.index))
            .map(|key| key.at),
        KeyScope::Ruler => key_mark_positions(clip, tolerance)
            .get(handle.index)
            .copied(),
    };
    if at.is_none_or(|at| !at.is_finite() || at.to_bits() != handle.at) {
        return Err(STALE_KEY.into());
    }
    Ok(handle)
}

fn key_handle_time(
    token: &str,
    context: &KeyContext,
    clip: &Clip,
    scope: &KeyScope,
    tolerance: model::KeyTolerance,
) -> Result<f64, String> {
    let handle = resolve_key_handle(token, context, clip, scope, tolerance)?;
    Ok(clip.start + f64::from_bits(handle.at) * clip.duration)
}

#[derive(Clone, Copy)]
enum KeyChange {
    Move { delta: f64, value: Option<f64> },
    Ease(model::KeyEase),
    Remove,
}

fn intended_key_edit(
    clip: &Clip,
    handle: &KeyHandle,
    change: KeyChange,
    tolerance: model::KeyTolerance,
) -> Result<Clip, String> {
    if let KeyChange::Move { delta, value } = change {
        if !delta.is_finite() || value.is_some_and(|value| !value.is_finite()) {
            return Err("Keyframe edit was not applied: non-finite position or value".into());
        }
    }
    let mut after = clip.clone();
    let anchor = f64::from_bits(handle.at);
    let update =
        |at: &mut f64, value: &mut f64, ease: &mut model::KeyEase, primary: bool| match change {
            KeyChange::Move { delta, value: next } => {
                *at = (*at + delta).clamp(0.0, 1.0);
                if primary && let Some(next) = next {
                    *value = next;
                }
            }
            KeyChange::Ease(next) => *ease = next,
            KeyChange::Remove => {}
        };
    match &handle.scope {
        KeyScope::Clip(property) => {
            let index = after
                .keys
                .iter()
                .enumerate()
                .filter(|(_, key)| key.property == *property)
                .nth(handle.index)
                .map(|(index, _)| index)
                .ok_or_else(|| STALE_KEY.to_owned())?;
            if matches!(change, KeyChange::Remove) {
                after.keys.remove(index);
            } else {
                let key = &mut after.keys[index];
                update(&mut key.at, &mut key.value, &mut key.ease, true);
            }
        }
        KeyScope::Effect { entry, param, .. } => {
            let link = &mut after.video_effects[*entry];
            let names = std::iter::once(param.clone())
                .chain(wheel_partners(param))
                .collect::<Vec<_>>();
            for name in names {
                let index = if name == *param {
                    Some(handle.index)
                } else {
                    link.key_at_with_tolerance(&name, anchor, tolerance)
                };
                if let Some(index) = index
                    && let Some(run) = link.keys.get_mut(&name)
                {
                    if matches!(change, KeyChange::Remove) {
                        run.remove(index);
                    } else {
                        let key = &mut run[index];
                        update(&mut key.at, &mut key.value, &mut key.ease, name == *param);
                    }
                }
            }
            link.sort_keys();
        }
        KeyScope::Ruler => {
            if !matches!(change, KeyChange::Move { value: None, .. }) {
                return Err(STALE_KEY.into());
            }
            let anchors = key_mark_positions(clip, tolerance);
            let belongs = |at| {
                anchors
                    .iter()
                    .position(|anchor| tolerance.matches(at, *anchor))
                    == Some(handle.index)
            };
            for key in &mut after.keys {
                if belongs(key.at) {
                    update(&mut key.at, &mut key.value, &mut key.ease, false);
                }
            }
            for link in after
                .video_effects
                .iter_mut()
                .filter(|link| link.id == ADJUST_ID)
            {
                for key in link.keys.values_mut().flatten() {
                    if belongs(key.at) {
                        update(&mut key.at, &mut key.value, &mut key.ease, false);
                    }
                }
                link.sort_keys();
            }
        }
    }
    after.sort_keys();
    Ok(after)
}

/// Effect runs use the same exact-first diff as clip properties. The temporary
/// projection is only for command generation, never applied to the document.
fn key_edit_commands(before: &Clip, after: &Clip, fps: f64) -> Vec<Command> {
    let mut commands = key_commands(&before.id, before, after, fps);
    for (entry, link) in before.video_effects.iter().enumerate() {
        let next = &after.video_effects[entry];
        let names: std::collections::BTreeSet<_> =
            link.keys.keys().chain(next.keys.keys()).collect();
        for name in names {
            let project_run = |run: &[model::ParamKey]| {
                let mut clip = Clip::default();
                clip.duration = after.duration;
                clip.keys = run
                    .iter()
                    .map(|key| model::ClipKey {
                        property: model::KeyProperty::Rotation,
                        at: key.at,
                        value: key.value,
                        ease: key.ease,
                    })
                    .collect();
                clip
            };
            let old = project_run(link.keys_on(name));
            let new = project_run(next.keys_on(name));
            for command in key_commands(&before.id, &old, &new, fps) {
                commands.push(match command {
                    Command::SetClipKey {
                        clip_id,
                        at,
                        value,
                        ease,
                        ..
                    } => Command::SetEffectKey {
                        clip_id,
                        entry,
                        key: name.clone(),
                        at,
                        value,
                        ease,
                    },
                    Command::ClearClipKey { clip_id, at, .. } => Command::ClearEffectKey {
                        clip_id,
                        entry,
                        key: name.clone(),
                        at,
                    },
                    _ => unreachable!("key diff only emits set/clear"),
                });
            }
        }
    }
    commands
}

fn key_edit_batch(
    project: &model::Project,
    context: &KeyContext,
    clip: &Clip,
    scope: &KeyScope,
    token: &str,
    change: KeyChange,
) -> Result<Vec<Command>, String> {
    let fps = project.active().video.rate();
    let tolerance = model::KeyTolerance::new(clip.duration, fps);
    let handle = resolve_key_handle(token, context, clip, scope, tolerance)?;
    let after = intended_key_edit(clip, &handle, change, tolerance)?;
    let commands = key_edit_commands(clip, &after, fps);
    validate_key_replay(project, &commands, &[after])?;
    Ok(commands)
}

#[cfg(test)]
mod context_tests {
    use super::*;

    #[test]
    fn keyprecision_gui_handles_colliding_row_selects_second_original() {
        let mut clip = Clip::blank("c", "t", model::ClipKind::Video, "c", 0.0, 10000.0);
        let property = model::KeyProperty::Rotation;
        for (at, value) in [(0.5, 1.0), (0.5 + 1e-8, 2.0)] {
            clip.keys.push(model::ClipKey {
                property,
                at,
                value,
                ease: model::KeyEase::LINEAR,
            });
        }
        assert_eq!(clip.keys[0].at as f32, clip.keys[1].at as f32);
        let context = KeyContext {
            epoch: 1,
            revision: 2,
            timeline: "t".into(),
        };
        let scope = KeyScope::Clip(property);
        let token = key_handle(&context, &clip, scope.clone(), 1, clip.keys[1].at);
        let resolved = resolve_key_handle(
            &token,
            &context,
            &clip,
            &scope,
            model::KeyTolerance::new(clip.duration, 30.0),
        )
        .unwrap();
        assert_eq!(
            resolved.index, 1,
            "selected row must resolve the second original, not its rounded neighbour"
        );
    }

    fn handle_fixture(
        effect: bool,
    ) -> (concat_project::Editor, KeyContext, Clip, KeyScope, String) {
        let mut project = model::Project::new();
        let mut clip = Clip::blank(
            "c:\"|[]",
            &project.active().tracks[0].id,
            model::ClipKind::Video,
            "dense",
            0.0,
            10000.0,
        );
        let property = model::KeyProperty::Rotation;
        for (at, value) in [(0.5, 1.0), (0.5 + 1e-8, 2.0)] {
            clip.keys.push(model::ClipKey {
                property,
                at,
                value,
                ease: model::KeyEase::LINEAR,
            });
        }
        let scope = if effect {
            let mut link = AppliedFilter::new(ADJUST_ID);
            let param = "p:\"|[]".to_owned();
            link.keys.insert(
                param.clone(),
                clip.keys
                    .iter()
                    .map(|key| model::ParamKey {
                        at: key.at,
                        value: key.value,
                        ease: key.ease,
                    })
                    .collect(),
            );
            clip.video_effects.push(link);
            KeyScope::Effect {
                entry: 0,
                id: ADJUST_ID.into(),
                param,
            }
        } else {
            KeyScope::Clip(property)
        };
        project
            .active_mut()
            .clips
            .push(std::sync::Arc::new(clip.clone()));
        let context = KeyContext {
            epoch: 7,
            revision: 11,
            timeline: project.active().id.clone(),
        };
        let token = key_handle(&context, &clip, scope.clone(), 1, clip.keys[1].at);
        (
            concat_project::Editor::staged(&project),
            context,
            clip,
            scope,
            token,
        )
    }

    #[test]
    fn keyprecision_gui_handles_selected_value_ease_move_delete_replay() {
        for effect in [false, true] {
            for change in [
                KeyChange::Move {
                    delta: 0.0,
                    value: Some(9.0),
                },
                KeyChange::Ease(model::KeyEase([0.2, 0.3, 0.8, 0.9])),
                KeyChange::Move {
                    delta: 0.1,
                    value: None,
                },
                KeyChange::Remove,
            ] {
                let (mut editor, context, clip, scope, token) = handle_fixture(effect);
                let original = editor.project().clone();
                let tolerance =
                    model::KeyTolerance::new(clip.duration, original.active().video.rate());
                let handle =
                    resolve_key_handle(&token, &context, &clip, &scope, tolerance).unwrap();
                let intended = intended_key_edit(&clip, &handle, change, tolerance).unwrap();
                let commands =
                    key_edit_batch(&original, &context, &clip, &scope, &token, change).unwrap();
                editor.apply(Command::Batch { commands }).unwrap();
                let actual = editor.project().active().clip(&clip.id).unwrap();
                assert_eq!(actual.keys, intended.keys);
                assert_eq!(actual.video_effects, intended.video_effects);
                assert_eq!(
                    actual.keys[0], clip.keys[0],
                    "the colliding first row remains untouched"
                );
                if effect {
                    let KeyScope::Effect { param, .. } = &scope else {
                        unreachable!()
                    };
                    assert_eq!(
                        actual.video_effects[0].keys_on(param)[0],
                        clip.video_effects[0].keys_on(param)[0]
                    );
                }
                assert!(editor.undo());
                assert_eq!(editor.project(), &original);
            }
        }
    }

    #[test]
    fn keyprecision_gui_handles_dense_moves_and_duplicate_positions_reject_atomically() {
        for effect in [false, true] {
            let (mut editor, context, clip, scope, token) = handle_fixture(effect);
            editor.apply(Command::AddTrack { bottom: true }).unwrap();
            let original = editor.project().clone();
            assert!(
                key_edit_batch(
                    &original,
                    &context,
                    &clip,
                    &scope,
                    &token,
                    KeyChange::Move {
                        delta: 1e-8,
                        value: None
                    }
                )
                .is_err()
            );
            assert_eq!(editor.project(), &original);
            assert!(editor.can_undo());
            assert!(!editor.can_redo());
        }
        let (editor, context, mut clip, scope, _) = handle_fixture(false);
        clip.keys[1].at = clip.keys[0].at;
        let token = key_handle(&context, &clip, scope.clone(), 1, clip.keys[1].at);
        let mut project = editor.project().clone();
        *project.active_mut().clip_mut(&clip.id).unwrap() = clip.clone();
        for change in [
            KeyChange::Remove,
            KeyChange::Ease(model::KeyEase([0.2, 0.3, 0.8, 0.9])),
        ] {
            assert!(key_edit_batch(&project, &context, &clip, &scope, &token, change).is_err());
        }
    }

    #[test]
    fn keyprecision_gui_handles_stale_scope_index_and_malformed_fail_closed() {
        let (editor, context, clip, scope, token) = handle_fixture(false);
        let tolerance = model::KeyTolerance::new(clip.duration, 30.0);
        for stale in [
            KeyContext {
                epoch: 8,
                ..context.clone()
            },
            KeyContext {
                revision: 12,
                ..context.clone()
            },
            KeyContext {
                timeline: "other".into(),
                ..context.clone()
            },
        ] {
            assert!(resolve_key_handle(&token, &stale, &clip, &scope, tolerance).is_err());
        }
        let mut other = clip.clone();
        other.id = "other selection".into();
        assert!(resolve_key_handle(&token, &context, &other, &scope, tolerance).is_err());
        other = clip.clone();
        other.keys[1].at += 1e-9;
        assert!(resolve_key_handle(&token, &context, &other, &scope, tolerance).is_err());
        other.keys.truncate(1);
        assert!(resolve_key_handle(&token, &context, &other, &scope, tolerance).is_err());
        assert!(
            resolve_key_handle(
                &token,
                &context,
                &clip,
                &KeyScope::Clip(model::KeyProperty::Scale),
                tolerance
            )
            .is_err()
        );
        for malformed in [
            "".to_owned(),
            "null".into(),
            "{}".into(),
            "[]".into(),
            "x".repeat(KEY_HANDLE_LIMIT + 1),
        ] {
            assert!(
                key_edit_batch(
                    editor.project(),
                    &context,
                    &clip,
                    &scope,
                    &malformed,
                    KeyChange::Remove
                )
                .is_err()
            );
        }
        assert!(!editor.can_undo());
        assert_eq!(editor.project().active().clip(&clip.id).unwrap(), &clip);
    }

    #[test]
    fn keyprecision_gui_handles_ruler_uses_original_absolute_position_and_delta() {
        let (editor, context, mut clip, _, _) = handle_fixture(false);
        clip.start = 123456.789012345;
        clip.keys[1].at = 0.5 + 1.0 / (10000.0 * 30.0);
        let scope = KeyScope::Ruler;
        let token = key_handle(&context, &clip, scope.clone(), 1, clip.keys[1].at);
        let mut project = editor.project().clone();
        *project.active_mut().clip_mut(&clip.id).unwrap() = clip.clone();
        let tolerance = model::KeyTolerance::new(clip.duration, 30.0);
        let absolute = key_handle_time(&token, &context, &clip, &scope, tolerance).unwrap();
        assert_eq!(
            absolute.to_bits(),
            (clip.start + clip.keys[1].at * clip.duration).to_bits()
        );
        assert_ne!(absolute, f64::from(absolute as f32));
        let commands = key_edit_batch(
            &project,
            &context,
            &clip,
            &scope,
            &token,
            KeyChange::Move {
                delta: 0.001,
                value: None,
            },
        )
        .unwrap();
        let mut staged = concat_project::Editor::staged(&project);
        staged.apply(Command::Batch { commands }).unwrap();
        let actual = staged.project().active().clip(&clip.id).unwrap();
        assert_eq!(actual.keys[0], clip.keys[0]);
        assert_eq!(actual.keys[1].at, clip.keys[1].at + 0.001);
    }

    #[test]
    fn keyprecision_gui_handles_preset_uses_selected_token_not_playhead() {
        let (_, context, clip, scope, token) = handle_fixture(false);
        let first = key_handle(&context, &clip, scope, 0, clip.keys[0].at);
        let handles = [first.as_str(), token.as_str()];
        assert_eq!(selected_ease_index(handles.into_iter(), Some(&token), 0), 1);
        let stale = KeyContext {
            revision: context.revision + 1,
            ..context.clone()
        };
        let newer = key_handle(
            &stale,
            &clip,
            KeyScope::Clip(model::KeyProperty::Rotation),
            1,
            clip.keys[1].at,
        );
        assert_eq!(
            selected_ease_index([newer.as_str()].into_iter(), Some(&token), 0),
            -1
        );
    }

    #[test]
    fn keyprecision_gui_handles_ruler_groups_do_not_borrow_neighbours() {
        let (_, context, mut clip, _, _) = handle_fixture(false);
        // Exact binary quarter-frame units: anchors 0 and 0.375, with
        // 0.25 assigned only to the first group despite overlapping bands.
        clip.duration = 2.0;
        clip.keys = [0.0, 0.25, 0.375]
            .into_iter()
            .map(|at| model::ClipKey {
                property: model::KeyProperty::Rotation,
                at,
                value: 1.0,
                ease: model::KeyEase::LINEAR,
            })
            .collect();
        let tolerance = model::KeyTolerance::new(2.0, 1.0);
        assert_eq!(key_mark_positions(&clip, tolerance), vec![0.0, 0.375]);
        let token = key_handle(&context, &clip, KeyScope::Ruler, 1, 0.375);
        let handle =
            resolve_key_handle(&token, &context, &clip, &KeyScope::Ruler, tolerance).unwrap();
        let after = intended_key_edit(
            &clip,
            &handle,
            KeyChange::Move {
                delta: 0.125,
                value: None,
            },
            tolerance,
        )
        .unwrap();
        assert_eq!(
            after.keys.iter().map(|key| key.at).collect::<Vec<_>>(),
            vec![0.0, 0.25, 0.5]
        );
    }

    #[test]
    fn keyprecision_gui_context_toggle_and_effect_rows_match_editor() {
        for (num, den) in [(24, 1), (30, 1), (60, 1), (30000, 1001)] {
            let mut project = model::Project::new();
            project.active_mut().video.rate_num = num;
            project.active_mut().video.rate_den = den;
            let fps = project.active().video.rate();
            let track = project.active().tracks[0].id.clone();
            let mut clip = Clip::blank(
                "context",
                &track,
                model::ClipKind::Video,
                "context",
                0.0,
                10000.0,
            );
            let tolerance = model::KeyTolerance::new(clip.duration, fps);
            let property = model::KeyProperty::Rotation;
            clip.keys.push(model::ClipKey {
                property,
                at: 0.5,
                value: 1.0,
                ease: model::KeyEase::LINEAR,
            });
            let name = adjust_rows(&[], None, tolerance)[0].key.to_string();
            let mut link = AppliedFilter::new(ADJUST_ID);
            link.keys.insert(
                name.clone(),
                vec![model::ParamKey {
                    at: 0.5,
                    value: 1.0,
                    ease: model::KeyEase::LINEAR,
                }],
            );
            clip.video_effects.push(link);
            project
                .active_mut()
                .clips
                .push(std::sync::Arc::new(clip.clone()));
            let at = 0.5 + 1.0 / (fps * clip.duration);
            let command = toggle_key_command(&clip, property, at, tolerance);
            assert!(matches!(command, Command::SetClipKey { .. }));
            let row = adjust_rows(&clip.video_effects, Some(at), tolerance)
                .into_iter()
                .find(|row| row.key == name)
                .unwrap();
            assert!(!row.here);
            assert!(row.prev);
            let mut editor = concat_project::Editor::staged(&project);
            editor
                .apply(Command::Batch {
                    commands: vec![
                        command,
                        Command::SetEffectKey {
                            clip_id: clip.id.clone(),
                            entry: 0,
                            key: name.clone(),
                            at,
                            value: 2.0,
                            ease: model::KeyEase::LINEAR,
                        },
                    ],
                })
                .unwrap();
            let actual = editor.project().active().clip(&clip.id).unwrap();
            assert_eq!(actual.keys.len(), 2);
            assert_eq!(actual.video_effects[0].keys_on(&name).len(), 2);
            let row = adjust_rows(&actual.video_effects, Some(at), tolerance)
                .into_iter()
                .find(|row| row.key == name)
                .unwrap();
            assert!(row.here && row.prev && !row.next);
            assert_eq!(
                actual
                    .keys_around_with_tolerance(property, 0.5, tolerance)
                    .1,
                Some(at)
            );
            let command = toggle_key_command(actual, property, at, tolerance);
            assert!(matches!(command, Command::ClearClipKey { .. }));
            editor
                .apply(Command::Batch {
                    commands: vec![
                        command,
                        Command::ClearEffectKey {
                            clip_id: clip.id.clone(),
                            entry: 0,
                            key: name.clone(),
                            at,
                        },
                    ],
                })
                .unwrap();
            let actual = editor.project().active().clip(&clip.id).unwrap();
            assert_eq!(actual.keys, clip.keys);
            assert_eq!(actual.video_effects, clip.video_effects);
        }
    }

    #[test]
    fn keyprecision_gui_context_ruler_groups_and_steps_one_frame() {
        for fps in [30.0, 30000.0 / 1001.0] {
            let mut clip = Clip::blank(
                "context",
                "t1",
                model::ClipKind::Video,
                "context",
                0.0,
                10000.0,
            );
            let tolerance = model::KeyTolerance::new(clip.duration, fps);
            let next = 0.5 + 1.0 / (fps * clip.duration);
            for at in [0.5, next] {
                clip.keys.push(model::ClipKey {
                    property: model::KeyProperty::Rotation,
                    at,
                    value: 1.0,
                    ease: model::KeyEase::LINEAR,
                });
            }
            let mut link = AppliedFilter::new(ADJUST_ID);
            link.keys.insert(
                "gain.m".into(),
                vec![model::ParamKey {
                    at: 0.5,
                    value: 1.0,
                    ease: model::KeyEase::LINEAR,
                }],
            );
            clip.video_effects.push(link);
            assert_eq!(key_mark_positions(&clip, tolerance), vec![0.5, next]);
            assert_eq!(key_step_target(&clip, 0.5, 1, tolerance), Some(next));
            assert_eq!(key_step_target(&clip, next, -1, tolerance), Some(0.5));
            assert_eq!(key_step_target(&clip, 0.5, -1, tolerance), None);
            assert_eq!(key_step_target(&clip, next, 1, tolerance), None);
        }
    }

    #[test]
    fn keyprecision_navigation_preview_and_timecode_share_f64_time() {
        for fps in [30.0, 30000.0 / 1001.0] {
            let mut clip = Clip::blank("clock", "t1", model::ClipKind::Text, "clock", 0.0, 10000.0);
            let next = 0.5 + 1.0 / (fps * clip.duration);
            let property = model::KeyProperty::Scale;
            clip.keys = vec![
                model::ClipKey {
                    property,
                    at: 0.5,
                    value: 1.0,
                    ease: model::KeyEase::LINEAR,
                },
                model::ClipKey {
                    property,
                    at: next,
                    value: 2.0,
                    ease: model::KeyEase::LINEAR,
                },
            ];
            let tolerance = model::KeyTolerance::new(clip.duration, fps);
            let time = key_step_time(&clip, 0.5, 1, tolerance).unwrap();
            let preview = super::super::monitor::resolve_preview_time(time, None, None);
            assert_eq!(preview.to_bits(), (next * clip.duration).to_bits());
            let at = place_in(&clip, preview);
            assert!((clip.value_at(property, at) - 2.0).abs() < 1e-9);
            assert_eq!(
                crate::format::frames_timecode_f64(time, fps),
                if fps == 30.0 {
                    "01:23:20:01"
                } else {
                    "01:23:15:01"
                }
            );
            let previous = key_step_time(&clip, at, -1, tolerance).unwrap();
            assert_eq!(previous, 5000.0);
            assert_eq!(clip.value_at(property, place_in(&clip, previous)), 1.0);
        }
    }

    #[test]
    fn keyprecision_gui_context_ease_index_does_not_use_f32_marks() {
        let a = 0.5 + 1e-8;
        let b = 0.5 + 2e-8;
        assert_eq!(a as f32, b as f32);
        let keys = [
            (0.0, 1.0, model::KeyEase::LINEAR),
            (a, 2.0, model::KeyEase::LINEAR),
            (b, 3.0, model::KeyEase::LINEAR),
        ];
        assert_eq!(
            key_ease_index(&keys, 0.5 + 1.5e-8, model::KeyTolerance::new(1e9, 60.0)),
            2
        );
    }
}

impl Studio {
    pub(super) fn key_tolerance(&self, clip: &Clip) -> model::KeyTolerance {
        model::KeyTolerance::new(clip.duration, self.timeline().video.rate())
    }

    // ── keyframes ──

    /// The keyable property a field names, or None for a field that is a
    /// constant and stays one.
    pub fn key_property_of(field: ClipField) -> Option<model::KeyProperty> {
        Some(match field {
            ClipField::Scale => model::KeyProperty::Scale,
            ClipField::OffsetX => model::KeyProperty::OffsetX,
            ClipField::OffsetY => model::KeyProperty::OffsetY,
            ClipField::Rotation => model::KeyProperty::Rotation,
            ClipField::Opacity => model::KeyProperty::Opacity,
            ClipField::Volume => model::KeyProperty::Volume,
            ClipField::MaskX => model::KeyProperty::MaskX,
            ClipField::MaskY => model::KeyProperty::MaskY,
            ClipField::MaskWidth => model::KeyProperty::MaskWidth,
            ClipField::MaskHeight => model::KeyProperty::MaskHeight,
            ClipField::MaskRotation => model::KeyProperty::MaskRotation,
            ClipField::MaskRoundness => model::KeyProperty::MaskRoundness,
            ClipField::MaskFeather => model::KeyProperty::MaskFeather,
            _ => return None,
        })
    }

    /// The selected clip and where the playhead is inside it, `0..=1`, or
    /// None when there is no sole selection or the playhead is outside it.
    ///
    /// Outside is not clamped to an end: a key put on from outside the clip
    /// would land on its first or last frame, which is never what the person
    /// pressing the diamond meant.
    /// The Speed tab's curve for the selected clip: its points on the
    /// graph's scale, the line through them, whether it bends, which preset
    /// it still is, where the playhead crosses it, and its two extremes.
    pub(super) fn publish_speed_ramp(&self, app: &App, models: &Models) {
        let ramp = app.global::<SpeedRamp>();
        if models.speed_presets.row_count() == 0 {
            sync(
                &models.speed_presets,
                speed_ramp::preset_names()
                    .into_iter()
                    .map(SharedString::from)
                    .collect(),
            );
        }
        let clip = self.sole_selection().and_then(|id| self.clip(&id));
        let curve = clip.and_then(|clip| clip.speed_curve.as_deref());
        let points = curve.unwrap_or_default();
        sync(
            &models.speed_points,
            points
                .iter()
                .enumerate()
                .map(|(index, point)| CurvePointData {
                    index: index as i32,
                    x: point.at as f32,
                    y: speed_ramp::height_of(point.speed) as f32,
                })
                .collect(),
        );
        ramp.set_curved(curve.is_some());
        ramp.set_smooth(curve.is_none_or(concat_project::speed::is_smooth));
        ramp.set_path(speed_ramp::path(points).into());
        ramp.set_preset(curve.map_or(-1, speed_ramp::preset_index));
        ramp.set_at(self.key_point().map_or(-1.0, |(_, at)| at as f32));
        ramp.set_fastest(speed_ramp::extreme(points, true).map_or(-1.0, |speed| speed as f32));
        ramp.set_slowest(speed_ramp::extreme(points, false).map_or(-1.0, |speed| speed as f32));
    }

    pub fn key_point(&self) -> Option<(&Clip, f64)> {
        let clip = self.sole_selection().and_then(|id| self.clip(&id))?;
        if clip.duration <= 0.0 {
            return None;
        }
        let local = f64::from(self.playhead) - clip.start;
        (0.0..=clip.duration)
            .contains(&local)
            .then(|| (clip, local / clip.duration))
    }

    /// The keyframe cluster's six rows, in the order the `Keyframes` global
    /// indexes them. Empty when nothing can be keyed, which is what greys
    /// every cluster in the inspector at once.
    pub fn key_rows(&self) -> Vec<ClipKeyData> {
        let Some((clip, at)) = self.key_point() else {
            return Vec::new();
        };
        model::KeyProperty::ALL
            .iter()
            .map(|&property| {
                let (prev, next) =
                    clip.keys_around_with_tolerance(property, at, self.key_tolerance(clip));
                ClipKeyData {
                    field: key_field_of(property),
                    keyed: clip.is_keyed(property),
                    here: clip
                        .key_at_with_tolerance(property, at, self.key_tolerance(clip))
                        .is_some(),
                    prev: prev.is_some(),
                    next: next.is_some(),
                }
            })
            .collect()
    }

    /// The Keyframes pane's rows: the six properties of the selected clip,
    /// and every Adjust knob of it that carries keys, each with its keys
    /// along the clip - where, what value as a fraction of the knob's
    /// range, and the ease into it - what the knob is worth at the
    /// playhead, and the ride over the clip as a path for the curve view.
    pub fn key_editor_rows(&self) -> Vec<KeyRowData> {
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)) else {
            return Vec::new();
        };
        let at = place_in(clip, self.playhead);
        let tolerance = self.key_tolerance(clip);
        // A run of keys as marks: each with its value as a fraction of the
        // range and the ease into it, and the ride as a path - a hold to
        // the first key, a cubic per segment (the ease's control points are
        // exactly the curve's, in time and value), a hold after the last.
        let context = self.key_context();
        let selection = self
            .selected_key_handle
            .as_deref()
            .and_then(|token| serde_json::from_str::<KeyHandle>(token).ok())
            .filter(|handle| handle.context == context && handle.clip == clip.id);
        let marks_and_curve = |keys: &[(f64, f64, model::KeyEase)],
                               scope: KeyScope,
                               to_fraction: &dyn Fn(f64) -> f64|
         -> (ModelRc<KeyMarkData>, String, i32, i32) {
            let selected = selection
                .as_ref()
                .filter(|handle| handle.scope == scope)
                .and(self.selected_key_handle.as_deref());
            let marks: Vec<KeyMarkData> = keys
                .iter()
                .enumerate()
                .map(|(index, (key_at, value, ease))| {
                    let [x1, y1, x2, y2] = ease.0;
                    KeyMarkData {
                        handle: key_handle(&context, clip, scope.clone(), index, *key_at).into(),
                        at: *key_at as f32,
                        here: tolerance.matches(*key_at, at),
                        value: to_fraction(*value).clamp(0.0, 1.0) as f32,
                        ease_x1: x1 as f32,
                        ease_y1: y1 as f32,
                        ease_x2: x2 as f32,
                        ease_y2: y2 as f32,
                        eased: index > 0,
                    }
                })
                .collect();
            let mut curve = String::new();
            if let (Some(first), Some(last)) = (marks.first(), marks.last()) {
                let y = |value: f32| 1.0 - value;
                curve.push_str(&format!(
                    "M 0 {} L {} {}",
                    y(first.value),
                    first.at,
                    y(first.value)
                ));
                for pair in marks.windows(2) {
                    let (a, b) = (&pair[0], &pair[1]);
                    let (dx, dy) = (b.at - a.at, b.value - a.value);
                    curve.push_str(&format!(
                        " C {} {} {} {} {} {}",
                        a.at + b.ease_x1 * dx,
                        y(a.value + b.ease_y1 * dy),
                        a.at + b.ease_x2 * dx,
                        y(a.value + b.ease_y2 * dy),
                        b.at,
                        y(b.value)
                    ));
                }
                curve.push_str(&format!(" L 1 {}", y(last.value)));
            }
            // The key the ease menu edits: the one at the playhead, else
            // the next, when it has a key behind it to ease from.
            let ease_index = selected_ease_index(
                marks.iter().map(|mark| mark.handle.as_str()),
                selected,
                key_ease_index(keys, at, tolerance),
            );
            let selected_index = selected
                .and_then(|selected| {
                    marks
                        .iter()
                        .position(|mark| mark.handle.as_str() == selected)
                })
                .map_or(-1, |index| index as i32);
            (
                ModelRc::new(VecModel::from(marks)),
                curve,
                ease_index,
                selected_index,
            )
        };
        let mut rows = Vec::new();
        for property in model::KeyProperty::ALL {
            // The mask's numbers are rows only while there is a mask, or
            // keys left from one: seven rows of nothing otherwise.
            if property.is_mask() && clip.mask.is_none() && !clip.is_keyed(property) {
                continue;
            }
            // The same ranges and units as the inspector's knobs. The level
            // knob speaks decibels, floored where silence is.
            let (label, minimum, maximum, step, default_value, fmt, unit, unit_scale) =
                match property {
                    model::KeyProperty::Scale => (
                        t("common.scale"),
                        0.05,
                        8.0,
                        0.01,
                        1.0,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::OffsetX => (
                        t("common.positionX"),
                        -1.0,
                        1.0,
                        0.005,
                        0.0,
                        ParamFormat::Centred,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::OffsetY => (
                        t("common.positionY"),
                        -1.0,
                        1.0,
                        0.005,
                        0.0,
                        ParamFormat::Centred,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::Rotation => (
                        t("common.rotation"),
                        -180.0,
                        180.0,
                        1.0,
                        0.0,
                        ParamFormat::Degrees,
                        "°",
                        1.0,
                    ),
                    model::KeyProperty::Opacity => (
                        t("common.opacity"),
                        0.0,
                        1.0,
                        0.01,
                        1.0,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::Volume => (
                        t("common.level"),
                        -60.0,
                        24.0,
                        0.5,
                        0.0,
                        ParamFormat::Gain,
                        "",
                        1.0,
                    ),
                    model::KeyProperty::MaskX => (
                        tf("mask.row", &[&t("common.positionX")]),
                        -1.0,
                        1.0,
                        0.005,
                        0.0,
                        ParamFormat::Centred,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::MaskY => (
                        tf("mask.row", &[&t("common.positionY")]),
                        -1.0,
                        1.0,
                        0.005,
                        0.0,
                        ParamFormat::Centred,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::MaskWidth => (
                        tf("mask.row", &[&t("common.width")]),
                        0.01,
                        4.0,
                        0.01,
                        0.66,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::MaskHeight => (
                        tf("mask.row", &[&t("common.height")]),
                        0.01,
                        4.0,
                        0.01,
                        0.66,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::MaskRotation => (
                        tf("mask.row", &[&t("common.rotation")]),
                        -180.0,
                        180.0,
                        1.0,
                        0.0,
                        ParamFormat::Degrees,
                        "°",
                        1.0,
                    ),
                    model::KeyProperty::MaskRoundness => (
                        tf("mask.row", &[&t("mask.roundness")]),
                        0.0,
                        1.0,
                        0.01,
                        0.0,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                    model::KeyProperty::MaskFeather => (
                        tf("mask.row", &[&t("clipInspector.feather")]),
                        0.0,
                        1.0,
                        0.01,
                        0.0,
                        ParamFormat::Fraction,
                        "%",
                        100.0,
                    ),
                };
            let to_knob = |value: f64| knob_value(property, value);
            let keys: Vec<(f64, f64, model::KeyEase)> = clip
                .keys_on(property)
                .map(|key| (key.at, to_knob(key.value), key.ease))
                .collect();
            let (marks, curve, ease_index, selected_index) =
                marks_and_curve(&keys, KeyScope::Clip(property), &|value| {
                    (value - minimum) / (maximum - minimum)
                });
            let (prev, next) = clip.keys_around_with_tolerance(property, at, tolerance);
            rows.push(KeyRowData {
                field: key_field_of(property),
                param: SharedString::default(),
                label: label.into(),
                keys: marks,
                state: ClipKeyData {
                    field: key_field_of(property),
                    keyed: !keys.is_empty(),
                    here: clip
                        .key_at_with_tolerance(property, at, tolerance)
                        .is_some(),
                    prev: prev.is_some(),
                    next: next.is_some(),
                },
                value: to_knob(shown(clip, property, at)) as f32,
                minimum: minimum as f32,
                maximum: maximum as f32,
                step,
                default_value,
                fmt,
                unit: unit.into(),
                unit_scale,
                curve: curve.into(),
                ease_index,
                selected_index,
            });
        }
        if let Some((entry, link)) = clip
            .video_effects
            .iter()
            .enumerate()
            .find(|(_, link)| link.id == ADJUST_ID)
        {
            let inside = self.key_point().map(|(_, at)| at);
            for row in adjust_rows(&clip.video_effects, inside, tolerance) {
                if !row.keyed {
                    continue;
                }
                let keys: Vec<(f64, f64, model::KeyEase)> = link
                    .keys_on(&row.key)
                    .iter()
                    .map(|key| (key.at, key.value, key.ease))
                    .collect();
                let (minimum, maximum) = (f64::from(row.min), f64::from(row.max));
                let scope = KeyScope::Effect {
                    entry,
                    id: link.id.clone(),
                    param: row.key.to_string(),
                };
                let (marks, curve, ease_index, selected_index) =
                    marks_and_curve(&keys, scope, &|value| {
                        if maximum > minimum {
                            (value - minimum) / (maximum - minimum)
                        } else {
                            0.5
                        }
                    });
                rows.push(KeyRowData {
                    field: ClipField::Scale,
                    param: row.key.clone(),
                    label: row.label.clone(),
                    keys: marks,
                    state: ClipKeyData {
                        field: ClipField::Scale,
                        keyed: true,
                        here: row.here,
                        prev: row.prev,
                        next: row.next,
                    },
                    value: row.value,
                    minimum: row.min,
                    maximum: row.max,
                    step: row.step,
                    default_value: row.default_value,
                    fmt: row.fmt,
                    unit: row.unit.clone(),
                    unit_scale: 1.0,
                    curve: curve.into(),
                    ease_index,
                    selected_index,
                });
            }
            // A wheel that rides is one row, drawn from its master's keys;
            // its puck's keys sit at the same instants and move with them.
            if let Some(package) = Catalogue::builtin().get(ADJUST_ID) {
                let (wheels, _) = grading_rows(package, Some(link), -1, Some(inside), tolerance);
                for wheel in wheels.into_iter().filter(|wheel| wheel.keyed) {
                    let [_, _, master] = grading::wheel_keys(&wheel.key);
                    let keys: Vec<(f64, f64, model::KeyEase)> = link
                        .keys_on(&master)
                        .iter()
                        .map(|key| (key.at, key.value, key.ease))
                        .collect();
                    let (minimum, maximum) = (f64::from(wheel.min), f64::from(wheel.max));
                    let scope = KeyScope::Effect {
                        entry,
                        id: link.id.clone(),
                        param: master.clone(),
                    };
                    let (marks, curve, ease_index, selected_index) =
                        marks_and_curve(&keys, scope, &|value| {
                            if maximum > minimum {
                                (value - minimum) / (maximum - minimum)
                            } else {
                                0.5
                            }
                        });
                    rows.push(KeyRowData {
                        field: ClipField::Scale,
                        param: master.as_str().into(),
                        label: wheel.label.clone(),
                        keys: marks,
                        state: ClipKeyData {
                            field: ClipField::Scale,
                            keyed: true,
                            here: wheel.here,
                            prev: wheel.prev,
                            next: wheel.next,
                        },
                        value: wheel.master,
                        minimum: wheel.min,
                        maximum: wheel.max,
                        step: 0.01,
                        default_value: wheel.default_value,
                        fmt: format_of(""),
                        unit: SharedString::default(),
                        unit_scale: 1.0,
                        curve: curve.into(),
                        ease_index,
                        selected_index,
                    });
                }
            }
        }
        rows
    }

    /// Moves the key at `from` to `to` and gives it `fraction` of its
    /// row's range, keeping its ease: a drag of a handle in the curve view.
    pub fn drag_key(
        &mut self,
        field: ClipField,
        param: &str,
        handle: &str,
        delta: f32,
        fraction: f32,
    ) {
        if !fraction.is_finite() {
            self.notify(STALE_KEY, true);
            return;
        }
        let fraction = f64::from(fraction).clamp(0.0, 1.0);
        let value = if param.is_empty() {
            let Some(property) = Self::key_property_of(field) else {
                return;
            };
            let (minimum, maximum) = knob_range(property);
            model_value(property, minimum + fraction * (maximum - minimum))
        } else {
            let Some(package) = Catalogue::builtin().get(ADJUST_ID) else {
                return;
            };
            let Some(owner) = package.manifest.owner(param) else {
                return;
            };
            owner.min + fraction * (owner.max - owner.min)
        };
        self.edit_row_handle(
            field,
            param,
            handle,
            KeyChange::Move {
                delta: f64::from(delta),
                value: Some(value),
            },
        );
    }

    /// The selected clip's keys as instants on the timeline, every property
    /// and Adjust knob together, one diamond per instant: what the ruler
    /// draws while exactly one clip is selected (#188).
    pub fn key_marks(&self) -> Vec<crate::RulerKeyData> {
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)) else {
            return Vec::new();
        };
        let context = self.key_context();
        key_mark_positions(clip, self.key_tolerance(clip))
            .into_iter()
            .enumerate()
            .map(|(index, at)| crate::RulerKeyData {
                time: (clip.start + at * clip.duration) as f32,
                handle: key_handle(&context, clip, KeyScope::Ruler, index, at).into(),
            })
            .collect()
    }

    /// Moves every key of the selected clip that sits at the instant
    /// `from` to the instant `to`, as one undo step: what a dragged ruler
    /// diamond does.
    pub fn move_keys_at(&mut self, handle: &str, delta_seconds: f32) {
        self.flush_commit();
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)).cloned() else {
            return;
        };
        if clip.duration <= 0.0 {
            return;
        }
        self.edit_key_handle(
            &clip,
            &KeyScope::Ruler,
            handle,
            KeyChange::Move {
                delta: f64::from(delta_seconds) / clip.duration,
                value: None,
            },
        );
    }

    /// Moves the playhead to `at` of the selected clip, `0..1`.
    pub fn jump_to_key(&mut self, at: f32) {
        self.selected_key_handle = None;
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)) else {
            return;
        };
        let (start, duration) = (clip.start, clip.duration);
        self.seek_f64(start + f64::from(at).clamp(0.0, 1.0) * duration);
    }

    /// Moves the key at `from` to `to` on a property, or on the Adjust
    /// knob `param` names: the same value and ease at the new place, as
    /// one undo step.
    pub fn move_key(&mut self, field: ClipField, param: &str, handle: &str, delta: f32) {
        self.edit_row_handle(
            field,
            param,
            handle,
            KeyChange::Move {
                delta: f64::from(delta),
                value: None,
            },
        );
    }

    pub fn remove_key(&mut self, field: ClipField, param: &str, handle: &str) {
        self.edit_row_handle(field, param, handle, KeyChange::Remove);
    }

    /// Sets the ease into the key at `at`. A drag of the curve editor is
    /// many of these, folded into one undo step.
    pub fn set_key_ease(&mut self, field: ClipField, param: &str, handle: &str, ease: [f32; 4]) {
        if ease.iter().any(|v| !v.is_finite()) {
            self.notify(STALE_KEY, true);
            return;
        }
        self.edit_row_handle(
            field,
            param,
            handle,
            KeyChange::Ease(model::KeyEase(ease.map(f64::from)).sane()),
        );
    }

    fn key_context(&self) -> KeyContext {
        KeyContext {
            epoch: crate::host::project_epoch(),
            revision: self.revision,
            timeline: self.timeline().id.clone(),
        }
    }

    fn row_scope(clip: &Clip, field: ClipField, param: &str) -> Option<KeyScope> {
        if param.is_empty() {
            Self::key_property_of(field).map(KeyScope::Clip)
        } else if field == ClipField::Scale {
            clip.video_effects
                .iter()
                .position(|link| link.id == ADJUST_ID)
                .map(|entry| KeyScope::Effect {
                    entry,
                    id: clip.video_effects[entry].id.clone(),
                    param: param.to_owned(),
                })
        } else {
            None
        }
    }

    fn edit_row_handle(&mut self, field: ClipField, param: &str, token: &str, change: KeyChange) {
        self.flush_commit();
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)).cloned() else {
            return;
        };
        let Some(scope) = Self::row_scope(&clip, field, param) else {
            self.notify(STALE_KEY, true);
            return;
        };
        self.edit_key_handle(&clip, &scope, token, change);
    }

    fn edit_key_handle(&mut self, clip: &Clip, scope: &KeyScope, token: &str, change: KeyChange) {
        let result = self
            .session
            .as_ref()
            .ok_or_else(|| STALE_KEY.to_owned())
            .and_then(|session| {
                key_edit_batch(
                    session.project(),
                    &self.key_context(),
                    clip,
                    scope,
                    token,
                    change,
                )
            });
        match result {
            Ok(commands) if !commands.is_empty() => {
                if matches!(change, KeyChange::Ease(_)) {
                    self.apply_within("ease", Command::Batch { commands });
                } else {
                    self.apply(Command::Batch { commands });
                }
                // Keep the ease preset attached to the explicitly selected row,
                // even when another key has the same display coordinate.
                self.selected_key_handle = if matches!(change, KeyChange::Remove) {
                    None
                } else {
                    let old: KeyHandle = serde_json::from_str(token).expect("validated token");
                    let at = match change {
                        KeyChange::Move { delta, .. } => {
                            (f64::from_bits(old.at) + delta).clamp(0.0, 1.0)
                        }
                        _ => f64::from_bits(old.at),
                    };
                    self.clip(&clip.id).and_then(|current| {
                        let moved = at.to_bits() != old.at;
                        let index = match scope {
                            KeyScope::Clip(property) if moved => current
                                .keys_on(*property)
                                .position(|key| key.at.to_bits() == at.to_bits()),
                            KeyScope::Effect { entry, param, .. } if moved => {
                                current.video_effects.get(*entry).and_then(|link| {
                                    link.keys_on(param)
                                        .iter()
                                        .position(|key| key.at.to_bits() == at.to_bits())
                                })
                            }
                            KeyScope::Ruler => None,
                            _ => Some(old.index),
                        }?;
                        Some(key_handle(
                            &self.key_context(),
                            current,
                            scope.clone(),
                            index,
                            at,
                        ))
                    })
                };
            }
            Ok(_) => {}
            Err(error) => {
                self.take_preview_echo();
                self.request_preview();
                self.notify(&error, true);
            }
        }
    }

    /// Existing-key navigation resolves the original position before the final
    /// narrowing required by the playhead renderer. Empty-space scrubbing uses
    /// `jump_to_key` and is deliberately a different callback.
    pub fn jump_key_handle(&mut self, token: &str, ruler: bool) {
        let result = (|| {
            let clip = self
                .sole_selection()
                .and_then(|id| self.clip(&id))
                .ok_or_else(|| STALE_KEY.to_owned())?;
            if token.len() > KEY_HANDLE_LIMIT {
                return Err(STALE_KEY.into());
            }
            let decoded: KeyHandle =
                serde_json::from_str(token).map_err(|_| STALE_KEY.to_owned())?;
            if ruler != matches!(decoded.scope, KeyScope::Ruler) {
                return Err(STALE_KEY.into());
            }
            key_handle_time(
                token,
                &self.key_context(),
                clip,
                &decoded.scope,
                self.key_tolerance(clip),
            )
        })();
        match result {
            Ok(time) => {
                self.selected_key_handle = (!ruler).then(|| token.to_owned());
                self.seek_f64(time);
            }
            Err(error) => self.notify(&error, true),
        }
    }

    /// Moves the playhead to the nearest key behind (-1) or ahead (+1) on
    /// any knob of the selected clip.
    pub fn step_any_key(&mut self, delta: i32) {
        self.selected_key_handle = None;
        let Some((clip, at)) = self.key_point() else {
            return;
        };
        if let Some(time) = key_step_time(clip, at, delta, self.key_tolerance(clip)) {
            self.seek_f64(time);
        }
    }

    /// Takes every key off the selected clip: its properties and its
    /// Adjust knobs, as one undo step.
    pub fn clear_all_keys(&mut self) {
        let Some(clip) = self.sole_selection().and_then(|id| self.clip(&id)) else {
            return;
        };
        let clip_id = clip.id.clone();
        let mut commands: Vec<Command> = model::KeyProperty::ALL
            .iter()
            .filter(|&&property| clip.is_keyed(property))
            .map(|&property| Command::ClearClipKeys {
                clip_id: clip_id.clone(),
                property,
            })
            .collect();
        if let Some(entry) = clip
            .video_effects
            .iter()
            .position(|entry| entry.id == ADJUST_ID)
        {
            for key in clip.video_effects[entry].keys.keys() {
                commands.push(Command::ClearEffectKeys {
                    clip_id: clip_id.clone(),
                    entry,
                    key: key.clone(),
                });
            }
        }
        if !commands.is_empty() {
            self.apply(Command::Batch { commands });
        }
    }

    /// Puts a key on the field at the playhead, or takes off the one there.
    ///
    /// The value a new key gets is whatever the property is worth at that
    /// instant - the constant on a clip with no keys, and the ride's own
    /// value on one that has them. That is what makes the diamond safe to
    /// press: it never moves the picture, it only says "hold this here".
    pub fn toggle_key(&mut self, field: ClipField) {
        let Some(property) = Self::key_property_of(field) else {
            return;
        };
        let Some((clip, at)) = self.key_point() else {
            return;
        };
        let command = toggle_key_command(clip, property, at, self.key_tolerance(clip));
        self.apply(command);
    }

    /// Takes every key off a field, leaving it its constant.
    pub fn clear_keys_on(&mut self, field: ClipField) {
        let Some(property) = Self::key_property_of(field) else {
            return;
        };
        let Some(clip_id) = self.sole_selection() else {
            return;
        };
        self.apply(Command::ClearClipKeys { clip_id, property });
    }

    /// Moves the playhead to this field's previous (-1) or next (+1) key.
    pub fn step_key(&mut self, field: ClipField, delta: i32) {
        self.selected_key_handle = None;
        let Some(property) = Self::key_property_of(field) else {
            return;
        };
        let Some((clip, at)) = self.key_point() else {
            return;
        };
        let (start, duration) = (clip.start, clip.duration);
        let (prev, next) = clip.keys_around_with_tolerance(property, at, self.key_tolerance(clip));
        let Some(target) = (if delta < 0 { prev } else { next }) else {
            return;
        };
        self.seek_f64(start + target * duration);
    }

    /// The audio tracks the Audio panel offers for the selection: one label
    /// per track of the selected clip's media when it has more than one,
    /// else nothing - a file with one track has nothing to choose.
    pub(super) fn audio_track_labels(&self) -> Vec<SharedString> {
        let Some(item) = self
            .sole_selection()
            .and_then(|id| self.clip(&id))
            .and_then(|clip| self.project().media_by_id(&clip.media_id))
        else {
            return Vec::new();
        };
        if item.audio_tracks.len() < 2 {
            return Vec::new();
        }
        item.audio_tracks
            .iter()
            .enumerate()
            .map(|(position, track)| audio_track_label(track, position).into())
            .collect()
    }

    /// The selection, flattened for the inspector: exactly one clip or
    /// nothing.
    /// The selected transition, as the inspector's panel for it shows it.
    pub(super) fn selected_transition_data(&self) -> crate::ui::SelectedTransitionData {
        let Some(clip) = self.selected_transition() else {
            return Default::default();
        };
        let transition = clip.transition_in.as_ref().expect("held to one");
        let name = Catalogue::builtin()
            .get(&transition.id)
            .map(|package| package.manifest.effect.name.clone())
            .unwrap_or_else(|| label_of(&transition.id));
        crate::ui::SelectedTransitionData {
            present: true,
            name: name.into(),
            duration: transition.duration as f32,
            into: clip.name.as_str().into(),
        }
    }

    /// The selected transition's own knobs as the panel draws them: the
    /// choices as segments, the numbers as sliders, each at what the cut
    /// holds or the package's default.
    pub(super) fn transition_knobs(
        &self,
    ) -> (Vec<AppliedParamData>, Vec<crate::ui::TransitionChoiceData>) {
        let Some(transition) = self
            .selected_transition()
            .and_then(|clip| clip.transition_in.as_ref())
        else {
            return Default::default();
        };
        let Some(package) = Catalogue::builtin().get(&transition.id) else {
            return Default::default();
        };
        let (mut knobs, mut choices) = (Vec::new(), Vec::new());
        for param in &package.manifest.params {
            let value = transition
                .params
                .get(&param.key)
                .copied()
                .unwrap_or(param.default);
            match param.kind {
                ParamType::Enum if !param.values.is_empty() => {
                    let options: Vec<SharedString> = param
                        .values
                        .iter()
                        .enumerate()
                        .map(|(index, at)| {
                            param
                                .labels
                                .get(index)
                                .cloned()
                                .unwrap_or_else(|| format!("{at}"))
                                .into()
                        })
                        .collect();
                    let current = param
                        .values
                        .iter()
                        .position(|at| (at - value).abs() < 1e-9)
                        .unwrap_or(0);
                    choices.push(crate::ui::TransitionChoiceData {
                        key: param.key.as_str().into(),
                        label: param.label.as_str().into(),
                        options: ModelRc::new(VecModel::from(options)),
                        values: ModelRc::new(VecModel::from(
                            param.values.iter().map(|at| *at as f32).collect::<Vec<_>>(),
                        )),
                        current: current as i32,
                    });
                }
                ParamType::Float | ParamType::Int => {
                    let step = if param.step > 0.0 {
                        param.step
                    } else if param.kind == ParamType::Int {
                        1.0
                    } else {
                        (param.max - param.min) / 200.0
                    };
                    knobs.push(AppliedParamData {
                        entry: 0,
                        key: param.key.as_str().into(),
                        label: param.label.as_str().into(),
                        group: "".into(),
                        unit: param.unit.as_str().into(),
                        min: param.min as f32,
                        max: param.max as f32,
                        step: step as f32,
                        default_value: param.default as f32,
                        value: value as f32,
                        fmt: format_of(&param.unit),
                        keyable: false,
                        keyed: false,
                        here: false,
                        prev: false,
                        next: false,
                    });
                }
                _ => {}
            }
        }
        (knobs, choices)
    }

    pub(super) fn selected(&self) -> SelectedClipData {
        // Titles share their styling controls; a sound batch exposes volume
        // alone, using the first unlocked clip as the displayed reference.
        let mut targets = self.edit_targets();
        let batch_volume = targets.is_empty();
        if batch_volume {
            targets = self.volume_targets();
        }
        let Some(clip) = targets.first().and_then(|id| self.clip(id)) else {
            return SelectedClipData::default();
        };
        // A keyed property shows what it is worth at the playhead, which is
        // what the knob edits.
        let at = place_in(clip, self.playhead);
        let text = clip.text.clone().unwrap_or_default();
        // Where the family sits in the picker's list; none when nothing on
        // this machine has it, which the picker shows in red.
        let family_row = self
            .font_families()
            .iter()
            .position(|family| family.eq_ignore_ascii_case(text.font_family.trim_matches('"')));
        // Some words selected in the text box: the typography controls
        // style those words, so they show what the first of them wears -
        // a run's override where it has one, the title's look elsewhere.
        let words = self.styled_words().filter(|(id, _, _)| *id == clip.id);
        let look = words
            .as_ref()
            .map(|(_, start, _)| text.run_style_at(*start))
            .unwrap_or_default();
        let words_styled = words.as_ref().is_some_and(|(_, start, end)| {
            text.runs
                .iter()
                .any(|run| run.start < *end && *start < run.end)
        });
        let fill = look
            .color
            .as_deref()
            .map_or_else(|| colour_of(&text.color), colour_of);
        let stroke = colour_of(&text.stroke_color);
        let plate = colour_of(&text.background);
        let analysis = clip.cutout.as_ref().and_then(|cutout| {
            self.cutout_jobs
                .get(&Self::analysis_key(&clip.media_id, cutout.subject))
                .copied()
        });
        let mut enhance = self.enhance_readout(clip);
        let shape = clip.shape.clone().unwrap_or_default();
        let steady = self.stabilize_readout(clip);
        let enhance_preview = enhance.preview.is_some();
        let (enhance_before, enhance_after, (estimate_total, estimate_frames, estimate_per_frame)) =
            enhance.preview.take().unwrap_or_default();
        SelectedClipData {
            present: true,
            caption_review: self.selection.len() == 1 && clip.needs_caption_review(),
            batch: targets.len() as i32,
            batch_volume,
            frame_width: self.output_size().0 as i32,
            frame_height: self.output_size().1 as i32,
            id: clip.id.as_str().into(),
            name: clip.name.as_str().into(),
            kind: kind_of(clip),
            duration: clip.duration as f32,
            transition_id: clip
                .transition_in
                .as_ref()
                .map(|transition| transition.id.as_str())
                .unwrap_or_default()
                .into(),
            transition_name: clip
                .transition_in
                .as_ref()
                .and_then(|transition| Catalogue::builtin().get(&transition.id))
                .map(|package| package.manifest.effect.name.clone())
                .unwrap_or_default()
                .into(),
            transition_duration: clip
                .transition_in
                .as_ref()
                .map(|transition| transition.duration as f32)
                .unwrap_or(0.5),
            scale: shown(clip, model::KeyProperty::Scale, at) as f32,
            offset_x: shown(clip, model::KeyProperty::OffsetX, at) as f32,
            offset_y: shown(clip, model::KeyProperty::OffsetY, at) as f32,
            rotation: shown(clip, model::KeyProperty::Rotation, at) as f32,
            stretch_x: clip.stretch_x as f32,
            stretch_y: clip.stretch_y as f32,
            opacity: shown(clip, model::KeyProperty::Opacity, at) as f32,
            volume: shown(clip, model::KeyProperty::Volume, at) as f32,
            audio_track: self
                .project()
                .media_by_id(&clip.media_id)
                .map_or(0, |item| item.audio_track_position(clip.audio_stream))
                as i32,
            speed: clip.speed as f32,
            preserve_pitch: clip.preserve_pitch,
            flip_h: clip.flip_h,
            flip_v: clip.flip_v,
            blend: concat_core::Blend::ALL
                .iter()
                .position(|mode| *mode == concat_core::Blend::parse(&clip.blend))
                .unwrap_or(0) as i32,
            crop_left: clip.crop.map(|crop| crop.left as f32).unwrap_or(0.0),
            crop_top: clip.crop.map(|crop| crop.top as f32).unwrap_or(0.0),
            crop_right: clip.crop.map(|crop| crop.right as f32).unwrap_or(0.0),
            crop_bottom: clip.crop.map(|crop| crop.bottom as f32).unwrap_or(0.0),
            mask: clip
                .mask
                .and_then(|mask| model::MaskShape::ALL.iter().position(|s| *s == mask.shape))
                .map_or(-1, |index| index as i32),
            mask_invert: clip.mask.is_some_and(|mask| mask.invert),
            mask_x: shown(clip, model::KeyProperty::MaskX, at) as f32,
            mask_y: shown(clip, model::KeyProperty::MaskY, at) as f32,
            mask_width: shown(clip, model::KeyProperty::MaskWidth, at) as f32,
            mask_height: shown(clip, model::KeyProperty::MaskHeight, at) as f32,
            mask_rotation: shown(clip, model::KeyProperty::MaskRotation, at) as f32,
            mask_roundness: shown(clip, model::KeyProperty::MaskRoundness, at) as f32,
            mask_feather: shown(clip, model::KeyProperty::MaskFeather, at) as f32,
            fade_in: clip.fade_in as f32,
            fade_out: clip.fade_out as f32,
            content: text.content.as_str().into(),
            font_family: text.font_family.trim_matches('"').into(),
            family_row: family_row.unwrap_or(0) as i32,
            font_missing: family_row.is_none()
                && !text.font_family.trim_matches('"').trim().is_empty(),
            font_size: (text.font_size * look.font_scale.unwrap_or(1.0)) as f32,
            font_weight: look.font_weight.unwrap_or(text.font_weight) as f32,
            italic: look.italic.unwrap_or(text.italic),
            underline: look.underline.unwrap_or(text.underline),
            strikethrough: look.strikethrough.unwrap_or(text.strikethrough),
            styling_words: words.is_some(),
            words_styled,
            text_case: match text.text_case {
                model::TextCase::Original => 0,
                model::TextCase::Upper => 1,
                model::TextCase::Lower => 2,
                model::TextCase::Sentence => 3,
            },
            fill,
            fill_hex: hex_of(fill).into(),
            align: align_of(text.align),
            text_opacity: text.opacity as f32,
            stroke_width: text.stroke_width as f32,
            stroke,
            stroke_hex: hex_of(stroke).into(),
            stroke_opacity: f32::from(stroke.alpha()) / 255.0,
            shadow: text.shadow,
            plate,
            plate_hex: hex_of(plate).into(),
            plated: plate.alpha() > 0,
            plate_opacity: f32::from(plate.alpha()) / 255.0,
            plate_radius: text.background_radius as f32,
            plate_padding_x: text.background_padding_x as f32,
            plate_padding_y: text.background_padding_y as f32,
            line_height: text.line_height as f32,
            tracking: text.tracking as f32,
            text_width: text.max_width as f32,
            text_height: text.max_height as f32,
            cutout: match &clip.cutout {
                None => 0,
                Some(cutout) if cutout.mode == model::CutoutMode::Auto => 1,
                Some(_) => 2,
            },
            cutout_feather: clip
                .cutout
                .as_ref()
                .map(|cutout| cutout.feather as f32)
                .unwrap_or(model::DEFAULT_FEATHER as f32),
            cutout_strokes: clip
                .cutout
                .as_ref()
                .map(|cutout| cutout.strokes.len() as i32)
                .unwrap_or(0),
            cutout_subject: clip
                .cutout
                .as_ref()
                .map(|cutout| match cutout.subject {
                    model::Subject::Auto => 0,
                    model::Subject::Person => 1,
                    model::Subject::Object => 2,
                })
                .unwrap_or(0),
            cutout_progress: analysis.map(|(_, fraction)| fraction).unwrap_or(-1.0),
            cutout_fetching: analysis.is_some_and(|(fetching, _)| fetching),
            cutout_empty: self.cutout_empty(clip),
            stabilize: clip.stabilize.is_some(),
            stabilize_smoothness: clip.stabilize.unwrap_or_default().smoothness as f32,
            stabilize_max_zoom: clip.stabilize.unwrap_or_default().max_zoom as f32,
            stabilize_tripod: clip.stabilize.is_some_and(|stabilize| stabilize.tripod),
            stabilize_progress: self
                .stabilize_jobs
                .get(&clip.media_id)
                .copied()
                .filter(|_| clip.stabilize.is_some())
                .unwrap_or(-1.0),
            stabilize_zoom: steady.map_or(-1.0, |(zoom, _)| zoom as f32),
            stabilize_needed: steady.map_or(-1.0, |(_, needed)| needed as f32),
            enhance_progress: self
                .enhance_jobs
                .get(&clip.id)
                .map(|(_, fraction)| *fraction)
                .unwrap_or(-1.0),
            enhance_fetching: self
                .enhance_jobs
                .get(&clip.id)
                .is_some_and(|(fetching, _)| *fetching),
            reverse_progress: self.reverse_jobs.get(&clip.id).copied().unwrap_or(-1.0),
            enhance_linked: clip.enhanced.is_some(),
            enhance_on: self.enhance_ticked(clip),
            enhance_busy: !self.enhance_jobs.is_empty() || self.enhance_previewing.is_some(),
            enhance_scale: enhance.scale,
            shape_kind: model::ShapeKind::ALL
                .iter()
                .position(|kind| *kind == shape.kind)
                .unwrap_or(0) as i32,
            shape_is_line: shape.kind.is_line(),
            shape_width: shape.width as f32,
            shape_height: shape.figure_box().1 as f32,
            shape_radius: shape.corner_radius as f32,
            shape_sides: shape.sides as i32,
            shape_points: shape.points as i32,
            shape_inner: shape.inner_radius as f32,
            shape_fill_on: !shape.fill.is_empty(),
            shape_fill: if shape.fill.is_empty() {
                slint::Color::from_rgb_u8(255, 255, 255)
            } else {
                crate::format::colour_of(&shape.fill)
            },
            shape_gradient: match &shape.gradient {
                None => 0,
                Some(gradient) if gradient.radial => 2,
                Some(_) => 1,
            },
            shape_gradient_color: crate::format::colour_of(
                &shape.gradient.clone().unwrap_or_default().color,
            ),
            shape_gradient_angle: shape.gradient.as_ref().map_or(90.0, |g| g.angle) as f32,
            shape_stroke_on: !shape.stroke.is_empty() && shape.stroke_width > 0.0,
            // A line is drawn in its outline's colour, or its fill's.
            shape_stroke: match (shape.stroke.is_empty(), shape.fill.is_empty()) {
                (false, _) => crate::format::colour_of(&shape.stroke),
                (true, false) if shape.kind.is_line() => crate::format::colour_of(&shape.fill),
                _ => slint::Color::from_rgb_u8(255, 255, 255),
            },
            shape_stroke_width: shape.stroke_width as f32,
            shape_stroke_align: match shape.stroke_align {
                model::StrokeAlign::Center => 0,
                model::StrokeAlign::Inside => 1,
                model::StrokeAlign::Outside => 2,
            },
            shape_dash: match shape.dash {
                model::StrokeDash::Solid => 0,
                model::StrokeDash::Dashed => 1,
                model::StrokeDash::Dotted => 2,
            },
            shape_start_head: model::LineHead::ALL
                .iter()
                .position(|head| *head == shape.start())
                .unwrap_or(0) as i32,
            shape_end_head: model::LineHead::ALL
                .iter()
                .position(|head| *head == shape.end())
                .unwrap_or(0) as i32,
            shape_trim_start: shape.trim_start as f32,
            shape_trim_end: shape.trim_end as f32,
            shape_shadow_on: shape.shadow.is_some(),
            shape_shadow_color: crate::format::colour_of(
                &shape.shadow.clone().unwrap_or_default().color,
            ),
            shape_shadow_blur: shape.shadow.as_ref().map_or(0.02, |s| s.blur) as f32,
            shape_shadow_distance: shape.shadow.as_ref().map_or(0.012, |s| s.distance) as f32,
            shape_shadow_angle: shape.shadow.as_ref().map_or(90.0, |s| s.angle) as f32,
            enhance_auto: self.enhance_scale <= 0.0,
            enhance_auto_scale: enhance.auto_scale,
            enhance_max_scale: enhance.max_scale,
            enhance_source_size: enhance.source.into(),
            enhance_output_size: enhance.output.into(),
            enhance_size_note: enhance.size_note.into(),
            enhance_strength: self.enhance_strength,
            enhance_previewing: self
                .enhance_previewing
                .as_ref()
                .is_some_and(|(id, _, _)| *id == clip.id),
            enhance_preview_fetch: self
                .enhance_previewing
                .as_ref()
                .filter(|(id, fetching, _)| *id == clip.id && *fetching)
                .map(|(_, _, fraction)| *fraction)
                .unwrap_or(-1.0),
            enhance_preview,
            enhance_before,
            enhance_after,
            enhance_estimate_total: estimate_total.into(),
            enhance_estimate_frames: estimate_frames.into(),
            enhance_estimate_per_frame: estimate_per_frame.into(),
        }
    }

    /// What the Enhance section shows for `clip` beyond its switch: the
    /// sizes its file can take, the preview made for it at the section's
    /// settings, if there is one, and what a whole run would cost.
    pub(super) fn enhance_readout(&self, clip: &Clip) -> EnhanceReadout {
        let mut readout = EnhanceReadout::default();
        let Some(media) = self.enhance_source(clip) else {
            return readout;
        };
        let (width, height) = (media.width.unwrap_or(0), media.height.unwrap_or(0));
        let scale = self.enhance_scale_of(&media);
        // The row shows what will happen: an ask this file cannot take as
        // the scale it is held to.
        readout.scale = scale;
        readout.auto_scale = concat_vision::enhance::auto_scale(width, height);
        readout.max_scale = concat_vision::enhance::max_scale(width, height);
        if width > 0 && height > 0 {
            let (ow, oh) = concat_vision::enhance::size_at(width, height, scale);
            readout.source = format!("{width} × {height}");
            readout.output = format!("{ow} × {oh}");
        }
        readout.size_note = if readout.max_scale <= 1.0 {
            t("studio.enhanceAt2k")
        } else {
            String::new()
        };
        readout.preview = self
            .enhance_preview_for(clip, &media, scale)
            .map(|preview| {
                // The model's work on what a run covers - the span the clip
                // shows and a second either side, as `enhance_clip` cuts it -
                // at the warm tile time the preview measured.
                let frames = if clip.kind == model::ClipKind::Image {
                    1.0
                } else {
                    let span = clip.duration * clip.speed + 2.0 * super::ENHANCE_MARGIN;
                    span.min(media.duration.unwrap_or(f64::MAX)) * media.frame_rate.unwrap_or(30.0)
                };
                let per_frame = preview.tile_seconds * preview.tiles_per_frame as f64;
                let total = concat_host::enhance::estimate_seconds(
                    preview.tile_seconds,
                    preview.tiles_per_frame,
                    frames,
                );
                // The time, and for a video what it is made of: the frames
                // and each one's time. A still is one frame, said once.
                let estimate = if clip.kind == model::ClipKind::Image {
                    (crate::format::span(total), String::new(), String::new())
                } else {
                    (
                        crate::format::span(total),
                        format!("{:.0}", frames.max(1.0)),
                        format!("{per_frame:.1} s"),
                    )
                };
                (preview.before.clone(), preview.after.clone(), estimate)
            });
        readout
    }

    /// The source instant of a picture clip under the playhead for video-frame
    /// consumers (cutout brushes, empty-matte hints, stabilize brush mapping,
    /// Enhance preview and colour picking), evaluated on the active timeline's
    /// video output frame grid and held to the clip.
    pub(super) fn source_at_playhead(&self, clip: &Clip) -> f64 {
        concat_project::source_map::video_source_at(
            clip,
            f64::from(self.playhead),
            self.timeline().video.frame_rate(),
        )
    }

    /// Whether the cutout model found nothing at the playhead's frame of
    /// `clip`, so the picture is showing as shot. Only an automatic cutout
    /// says so: a custom one is whatever was painted.
    fn cutout_empty(&self, clip: &Clip) -> bool {
        let Some(cutout) = clip.cutout.as_ref() else {
            return false;
        };
        if cutout.mode != model::CutoutMode::Auto {
            return false;
        }
        let (Some(session), Some(media)) = (
            self.session.as_ref(),
            self.project().media_by_id(&clip.media_id),
        ) else {
            return false;
        };
        let project = std::path::Path::new(session.path());
        let store = concat_vision::MaskStore::open(&concat_vision::mask_dir(
            project,
            &media.path,
            cutout.subject,
        ));
        store
            .mask_at(self.source_at_playhead(clip))
            .is_some_and(|mask| mask.is_blank())
    }

    /// Starts reading the first smart stroke whose region is not there
    /// yet, unless one is being read. Called after every change, and by
    /// the finished job for whatever is next.
    pub fn ensure_regions(&mut self) {
        if self.region_job.is_some() || self.host.brushes.is_busy() {
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let project = std::path::PathBuf::from(session.path());
        let mut next: Option<(String, RegionRequest)> = None;
        let mut tripped = Vec::new();
        'clips: for clip in &self.timeline().clips {
            let Some(cutout) = clip.cutout.as_ref() else {
                continue;
            };
            if cutout.mode != model::CutoutMode::Custom || !clip.kind.is_visual() {
                continue;
            }
            let Some(media) = self.project().media_by_id(&clip.media_id) else {
                continue;
            };
            // The source the clip shows, as the mask analysis reckons it.
            let range = (
                clip.source_start,
                clip.source_start + clip.duration * clip.speed.max(0.0625),
            );
            for stroke in &cutout.strokes {
                let request = RegionRequest {
                    project: project.clone(),
                    media_path: media.path.clone(),
                    media_size: (media.width.unwrap_or(0), media.height.unwrap_or(0)),
                    still: media.kind == model::MediaKind::Image,
                    subject: cutout.subject,
                    ranges: vec![range],
                    stroke: stroke.clone(),
                };
                if !request.outstanding() {
                    continue;
                }
                // The app died reading this one last time: reading it
                // again by itself closed the app on every open, with the
                // project shut inside. Painting the stroke again reads it.
                if request.tripped() {
                    tripped.push(request.dir());
                    continue;
                }
                next = Some((Self::analysis_key(&media.id, cutout.subject), request));
                break 'clips;
            }
        }
        for dir in tripped {
            if self.tripped_strokes.insert(dir) {
                log::warn!("smart brush: a stroke the app closed while reading is skipped");
                self.notify(&t("studio.smartBrushSkipped"), true);
            }
        }
        let Some((key, request)) = next else {
            return;
        };
        self.region_job = Some(key.clone());
        self.cutout_jobs.entry(key.clone()).or_insert((false, 0.0));
        let brushes = Arc::clone(&self.host.brushes);
        let epoch = crate::host::project_epoch();
        spawn_in_project(
            move || {
                let reporting = key.clone();
                let result = brushes.read(&request, &mut |progress| {
                    let now = match progress {
                        concat_host::cutout::Progress::Fetching { received, total } => {
                            (true, received as f32 / total.max(1) as f32)
                        }
                        concat_host::cutout::Progress::Analysing(fraction) => (false, fraction),
                    };
                    let key = reporting.clone();
                    on_ui_in_project(epoch, move |studio, _, _| {
                        if let Some(held) = studio.cutout_jobs.get_mut(&key) {
                            *held = now;
                        }
                    });
                });
                (key, result)
            },
            |studio, _, _, (key, result)| {
                studio.region_job = None;
                studio.cutout_jobs.remove(&key);
                studio.pending_stroke = None;
                match result {
                    Ok(()) => {
                        studio.request_preview();
                        studio.ensure_regions();
                    }
                    Err(error) if error.contains("cancelled") => {}
                    Err(error) => studio.notify(&tf("studio.smartBrush", &[&error]), true),
                }
            },
        );
    }

    /// The menus, the dialogs, the bin and the engine lists.
    pub fn publish_chrome(&self, app: &App, models: &Models) {
        let editor = app.global::<Editor>();

        // The language, when it changed: one property the whole tree
        // reads, written only when it differs so nothing re-evaluates
        // for nothing.
        let words = app.global::<I18n>();
        let lang = SharedString::from(i18n::current());
        if words.get_lang() != lang {
            words.set_lang(lang);
        }

        // The catalogue's shelves. The groups are built in and never change;
        // the entries are whatever each library's search, shelf and star let
        // through, so they are rebuilt here and `sync` makes an unchanged
        // one a no-op.
        let starred = &self.prefs.favourites;
        let stamp = ShelfStamp {
            catalogue: std::ptr::from_ref(Catalogue::builtin()) as usize,
            cards: self.cards_drawn,
            lang: i18n::current(),
            views: self
                .library
                .iter()
                .map(|view| {
                    (
                        view.query.clone(),
                        view.group,
                        view.favourites,
                        view.category.clone(),
                    )
                })
                .collect(),
            favourites: starred.clone(),
            searches: self.search.version(),
        };
        if self.shelf_stamp.borrow().as_ref() != Some(&stamp) {
            // The looks made from tables are the Adjustments page's, not
            // the Filters page's.
            let (groups, entries) = shelves(
                SHELF_KINDS[0],
                &self.library[0],
                starred,
                &self.look_art,
                &self.card_paths,
                |package| !is_lut(package),
                self.search.ranking(SHELF_KINDS[0], &self.library[0].query),
            );
            sync(&models.filter_groups, groups);
            sync(&models.catalogue_filters, entries);
            // Every one of them, on every shelf: the user's own tables
            // are one short list, browsed whole.
            let every = LibraryView {
                group: -1,
                ..LibraryView::default()
            };
            let (_, entries) = shelves(
                SHELF_KINDS[0],
                &every,
                starred,
                &self.look_art,
                &self.card_paths,
                is_lut,
                None,
            );
            sync(&models.catalogue_luts, entries);
            app.global::<Editor>().set_adjustment_art(
                Catalogue::builtin()
                    .get(ADJUST_ID)
                    .map(|package| package_art(package, &self.look_art, &self.card_paths))
                    .unwrap_or_default(),
            );
            let (groups, entries) = shelves(
                SHELF_KINDS[1],
                &self.library[1],
                starred,
                &self.look_art,
                &self.card_paths,
                |_| true,
                self.search.ranking(SHELF_KINDS[1], &self.library[1].query),
            );
            sync(&models.effect_groups, groups);
            sync(&models.catalogue_effects, entries);
            let (groups, entries) = shelves(
                SHELF_KINDS[2],
                &self.library[2],
                starred,
                &self.look_art,
                &self.card_paths,
                |_| true,
                self.search.ranking(SHELF_KINDS[2], &self.library[2].query),
            );
            sync(&models.audio_groups, groups);
            sync(&models.catalogue_audio, entries);
            let (groups, entries) = shelves(
                SHELF_KINDS[3],
                &self.library[3],
                starred,
                &self.look_art,
                &self.card_paths,
                |_| true,
                self.search.ranking(SHELF_KINDS[3], &self.library[3].query),
            );
            sync(&models.transition_groups, groups);
            sync(&models.catalogue_transitions, entries);
            *self.shelf_stamp.borrow_mut() = Some(stamp);
        }
        sync(
            &models.library_views,
            self.library
                .iter()
                .map(|view| LibraryViewData {
                    query: view.query.as_str().into(),
                    group: view.group,
                    favourites: view.favourites,
                    category: view.category.as_str().into(),
                })
                .collect(),
        );

        app.set_on_start(self.on_start);
        app.set_project_name(self.project_name.as_str().into());
        app.set_project_status(
            if self.dirty {
                "unsaved changes"
            } else {
                "saved"
            }
            .into(),
        );
        app.set_toast(ToastData {
            token: self.toast.token,
            message: self.toast.message.as_str().into(),
            failed: self.toast.failed,
        });
        app.set_start(self.start.data());
        app.set_recents_total(self.recents.len() as i32);
        sync(
            &models.recents,
            crate::panes::start::shown(&self.recents, &self.start.query, self.start.sort)
                .into_iter()
                .map(|recent| {
                    let project = &recent.info;
                    RecentProjectData {
                        path: project.path.as_str().into(),
                        name: project.name.as_str().into(),
                        detail: format!(
                            "{} × {} · {}",
                            project.width,
                            project.height,
                            rate_label(project.rate_num, project.rate_den)
                        )
                        .into(),
                        // When it was last worked on, which is what a
                        // person means by recent; when it was last opened
                        // where the file keeps no time.
                        when: when_phrase(recent.edited_at.unwrap_or(project.opened_at)).into(),
                        length: self
                            .lengths
                            .get(&project.path)
                            .copied()
                            .flatten()
                            .filter(|seconds| *seconds > 0.0)
                            .map(running_time)
                            .unwrap_or_default()
                            .into(),
                        ratio: project.width as f32 / project.height.max(1) as f32,
                        missing: !recent.present,
                        poster: self.posters.get(&project.path).cloned().unwrap_or_default(),
                    }
                })
                .collect(),
        );

        // The Text page's presets: the look each card draws its name in.
        // All of them for the phone's one shelf; on the desktop, Styles
        // has the Latin ones and Languages, under it, the rest.
        let cards: Vec<TextPresetData> = self
            .text_presets
            .iter()
            .map(|preset| {
                let plate = colour_of(&preset.style.background);
                TextPresetData {
                    id: preset.id.as_str().into(),
                    name: preset.name.as_str().into(),
                    language: preset.language.as_str().into(),
                    sample: preset.sample.as_str().into(),
                    family: preset.style.font_family.trim_matches('"').into(),
                    weight: preset.style.font_weight.round() as i32,
                    italic: preset.style.italic,
                    fill: colour_of(&preset.style.color),
                    plate,
                    plated: plate.alpha() > 0,
                    stroke: colour_of(&preset.style.stroke_color),
                    stroke_width: preset.style.stroke_width as f32,
                    align: align_of(preset.style.align),
                }
            })
            .collect();
        let latin = |card: &TextPresetData| card.language.eq_ignore_ascii_case("latin");
        sync(
            &models.style_presets,
            cards.iter().filter(|card| latin(card)).cloned().collect(),
        );
        sync(
            &models.language_presets,
            cards.iter().filter(|card| !latin(card)).cloned().collect(),
        );
        sync(&models.text_presets, cards);

        // The bin.
        // The Media shelves count the imports; what the editor made is
        // counted on its own shelf under Generated. See MediaBin::shows.
        let items = &self.project().media;
        sync(&models.media, self.media.rows(self));
        let imported = |kind: Option<model::MediaKind>| {
            items
                .iter()
                .filter(|item| item.origin.is_none() && kind.is_none_or(|kind| item.kind == kind))
                .count() as i32
        };
        editor.set_media_count_all(imported(None));
        editor.set_media_count_video(imported(Some(model::MediaKind::Video)));
        editor.set_media_count_audio(imported(Some(model::MediaKind::Audio)));
        editor.set_media_count_images(imported(Some(model::MediaKind::Image)));
        editor.set_media_count_speech(
            items
                .iter()
                .filter(|item| item.origin == Some(model::MediaOrigin::Speech))
                .count() as i32,
        );
        editor.set_media_count_processed(
            items
                .iter()
                .filter(|item| item.origin == Some(model::MediaOrigin::Processed))
                .count() as i32,
        );
        editor.set_media_selected_count(self.media.selected.len() as i32);
        editor.set_media_filter(self.media.filter);
        editor.set_media_jump_token(self.media_jump);
        editor.set_captions_jump_token(self.captions_jump);
        editor.set_importing(false);

        let (width, height) = self.output_size();
        editor.set_output_width(width as i32);
        editor.set_output_height(height as i32);
        editor.set_ratio_index(
            OUTPUTS
                .iter()
                .position(|size| *size == (width as i32, height as i32))
                .map_or(-1, |index| index as i32),
        );
        editor.set_quality_index(self.quality_of() as i32);

        // The Details panel, and the sheet its Modify button opens. The
        // frame, rate and duration are the active timeline's, and the panel
        // says so by name; the name and folder are the project's.
        let folder: SharedString = self
            .session
            .as_ref()
            .map(|session| session.path().to_owned())
            .unwrap_or_else(|| "—".to_owned())
            .into();
        let timeline_name: SharedString = self.timeline().name.as_str().into();
        editor.set_project_name(self.project_name.as_str().into());
        editor.set_project_folder(folder.clone());
        editor.set_timeline_name(timeline_name.clone());
        editor.set_project_output(format!("{width} × {height}").into());
        editor.set_project_rate(format!("{:.2} fps", self.frame_rate()).into());
        editor.set_project_duration(
            crate::format::frames_timecode_f64(
                self.timeline().duration(),
                self.timeline().video.rate(),
            )
            .into(),
        );
        editor.set_count_media(self.project().media.len() as i32);
        editor.set_count_tracks(self.timeline().tracks.len() as i32);
        editor.set_count_clips(self.timeline().clips.len() as i32);
        app.set_project_sheet(self.project_sheet.data(self));

        let rows = self.menu();
        editor.set_menu_height(Self::menu_height(&rows));
        sync(&models.menu, rows);
        editor.set_menu_token(self.menu_token);

        app.set_export(self.export.data(self));
        app.set_settings(self.settings.data(self));
        sync(&models.transcribers, self.settings.transcriber_rows());
        sync(&models.voices, self.settings.voice_rows());
        sync(&models.versions, self.settings.version_rows());
        sync(&models.version_details, self.settings.version_details());
        app.set_relink(self.relink.data(self));
        app.set_confirm(self.confirm_data());

        // The speech sheets, and the lists they choose from.
        let transcribers = installed(&self.settings.transcribers);
        sync(
            &models.caption_models,
            transcribers
                .iter()
                .map(|model| SharedString::from(model.name.as_str()))
                .collect(),
        );
        sync(&models.caption_languages, self.captions.language_rows(self));
        let captions = self.captions.data(self);
        app.global::<Editor>().set_captions_sheet(captions.clone());
        app.set_captions(captions);
        let voices = installed(&self.settings.voices);
        sync(
            &models.speech_models,
            voices
                .iter()
                .map(|model| SharedString::from(model.name.as_str()))
                .collect(),
        );
        sync(
            &models.speech_model_details,
            self.speech.model_detail_rows(self),
        );
        sync(&models.speakers, self.speech.speaker_rows());
        sync(&models.speaker_details, self.speech.speaker_detail_rows());
        sync(&models.speaker_avatars, self.speech.speaker_avatar_rows());
        sync(&models.speech_samples, self.speech.sample_rows(self));
        sync(
            &models.speech_sample_waves,
            self.speech.sample_wave_rows(self),
        );
        sync(
            &models.speech_sample_details,
            self.speech.sample_detail_rows(self),
        );
        app.set_speech(self.speech.data(self));
        app.set_new_voice(self.speech.new_voice_data());
        // The Audio page.
        sync(&models.sounds_mine, self.sounds.mine());
        sync(&models.sounds_concat, self.sounds.concat_rows());
        {
            use crate::panes::sounds::ConcatState;
            let page = app.global::<crate::ui::Sounds>();
            page.set_concat_state(match self.sounds.concat {
                ConcatState::Idle => 0,
                ConcatState::Loading => 1,
                ConcatState::Ready => 2,
                ConcatState::Soon => 3,
                ConcatState::Offline => 4,
            });
            page.set_concat_category(self.sounds.category as i32);
        }
        app.global::<crate::ui::Sounds>()
            .set_importing(self.sounds.importing);
        let (saved, builtin, styles, ready) = self.voice_cards();
        sync(&models.voices_saved, saved);
        sync(&models.voices_builtin, builtin);
        sync(&models.voice_styles, styles);
        app.global::<crate::ui::Sounds>().set_voices_ready(ready);
        self.publish_source(app);
        sync(&models.voiceover_devices, self.voiceover.device_rows());
        app.set_voiceover(self.voiceover.data(self));
        editor.set_recording(self.voiceover.recording());
        editor.set_captions_open(self.captions.open || self.captions.shown);
        editor.set_speech_open(self.speech.open);
        editor.set_voiceover_open(self.voiceover.is_open());

        let bar = self.menu_bar();
        app.set_app_menu_height(Self::menu_height(&bar));
        sync(&models.bar, bar);
        app.set_app_menu_token(self.menu_bar_token);
        app.set_open_menu(self.open_menu);
    }

    /// Asks the workers for anything the launch screen or the bin is
    /// missing. Separate from `publish` because it mutates.
    pub fn refresh_art(&mut self) {
        // Called after every callback, the pointer stream included. The
        // scan over every media item - stats for proxies, JPEGs read back,
        // decodes queued - runs when the document, the screen or what is
        // pending changed, and is one comparison otherwise. The lanes'
        // cell strips follow the view, which moves on that stream, so
        // they are asked for every time; that walk is hash lookups
        // (audit 2026-09-23, #11).
        let stamp = (
            self.revision,
            self.on_start,
            self.art_pending.len() + self.posters_pending.len(),
            // Proxies switched on in Settings are seen to at once.
            self.prefs.proxies,
        );
        if self.art_stamp == Some(stamp) {
            if !self.on_start {
                self.request_window_art();
            }
            return;
        }
        self.art_stamp = Some(stamp);
        if self.on_start {
            self.request_posters();
        } else {
            self.assign_media_rows();
            self.request_media_art();
        }
    }

    /// The right-click menu: the bin card's when it was opened on one,
    /// else the clip's.
    pub(super) fn menu(&self) -> Vec<MenuItemData> {
        if let Some(id) = self.menu_media.as_deref() {
            return self.media_menu(id);
        }
        let Some(clip) = self.menu_target.as_ref().and_then(|id| self.clip(id)) else {
            return Vec::new();
        };
        let locked = self.locked(&clip.track_id);
        let playhead = f64::from(self.playhead);
        let straddled = clip.start < playhead && playhead < clip.start + clip.duration;

        let action =
            |id: &str, label: String, glyph: Glyph, shortcut: &str, enabled: bool| MenuItemData {
                id: id.into(),
                label: label.into(),
                kind: MenuRow::Action,
                glyph,
                shortcut: shortcut.into(),
                enabled,
                danger: false,
                checkable: false,
                checked: false,
            };
        let check = |id: &str, label: &str, shortcut: &str, on: bool, enabled: bool| MenuItemData {
            id: id.into(),
            label: label.into(),
            kind: MenuRow::Action,
            glyph: Glyph::None,
            shortcut: shortcut.into(),
            enabled,
            danger: false,
            checkable: true,
            checked: on,
        };
        let rule = || MenuItemData {
            kind: MenuRow::Separator,
            ..Default::default()
        };

        let mut rows = vec![
            action(
                "copy",
                t("common.copy"),
                Glyph::Copy,
                &keymap::label(&self.prefs, "copy"),
                true,
            ),
            action(
                "duplicate",
                t("studio.duplicate"),
                Glyph::Plus,
                &keymap::label(&self.prefs, "duplicate"),
                !locked,
            ),
            action(
                "paste",
                t("studio.paste"),
                Glyph::Plus,
                &keymap::label(&self.prefs, "paste"),
                !self.clipboard.is_empty(),
            ),
            rule(),
            action(
                "split",
                t("studio.splitAtPlayhead"),
                Glyph::Split,
                &keymap::label(&self.prefs, "split"),
                straddled && !locked,
            ),
            // Delete Left and Right, here as on the keys; on a
            // phone, whose More is this menu, the only way to them.
            action(
                "delete-left",
                t("shortcuts.deleteLeft"),
                Glyph::None,
                &keymap::label(&self.prefs, "delete-left"),
                straddled && !locked,
            ),
            action(
                "delete-right",
                t("shortcuts.deleteRight"),
                Glyph::None,
                &keymap::label(&self.prefs, "delete-right"),
                straddled && !locked,
            ),
            action(
                "merge",
                self.merge_label(),
                Glyph::Merge,
                "",
                self.merge_blocked().is_none(),
            ),
            action(
                "freeze",
                t("studio.freezeFrame"),
                Glyph::Frame,
                &keymap::label(&self.prefs, "freeze"),
                straddled
                    && !locked
                    && (clip.kind == model::ClipKind::Video || clip.kind == model::ClipKind::Image),
            ),
            // The picture restored and enlarged by the model: the row opens
            // the clip's Enhance in the inspector, whose switch runs it.
            action(
                "enhance",
                t("common.enhance"),
                Glyph::Sparkle,
                "",
                !locked
                    && (clip.kind == model::ClipKind::Video || clip.kind == model::ClipKind::Image),
            ),
            rule(),
        ];
        // The picture sized to the frame, whole or covering it: beside the
        // inspector's two buttons, where a vertical cut is assembled clip
        // by clip.
        if clip.kind.is_visual() {
            let frameable = !locked
                && self
                    .project()
                    .media_by_id(&clip.media_id)
                    .and_then(|media| {
                        clip.framing_scale(
                            model::Framing::Fit,
                            (media.width, media.height),
                            self.output_size(),
                            0.0,
                        )
                    })
                    .is_some();
            rows.push(action(
                "fit",
                t("studio.fitToFrame"),
                Glyph::Fit,
                "",
                frameable,
            ));
            rows.push(action(
                "fill",
                t("studio.fillFrame"),
                Glyph::Maximize,
                "",
                frameable,
            ));
            rows.push(rule());
        }
        // One slot, two verbs: the sound is either on its picture or off it.
        // Shown on every video clip, so the verb is where a person looks for
        // it, and greyed rather than gone when the file has no sound.
        let (can_detach, can_reattach) = self.sound_placement(clip);
        if can_reattach {
            rows.push(action(
                "reattach",
                t("studio.reattachAudio"),
                Glyph::Merge,
                "",
                !locked,
            ));
            rows.push(rule());
        } else if clip.kind == model::ClipKind::Video {
            rows.push(action(
                "detach",
                t("studio.detachAudio"),
                Glyph::Waveform,
                "",
                !locked && can_detach && self.clip_has_sound(clip),
            ));
            rows.push(rule());
        }
        // The clip's sound, written out as it plays, as a file of its own
        // in the bin. For anything with sound in it; a clip whose track is
        // muted still renders, since the file is the clip's and not the
        // mix's.
        if clip.kind == model::ClipKind::Audio || clip.kind == model::ClipKind::Video {
            rows.push(action(
                "export-audio",
                t("studio.exportAudio"),
                Glyph::Waveform,
                "",
                self.clip_has_sound(clip),
            ));
            // What is said in it, as titles on the timeline: the captions
            // sheet, opened on this clip. Here so the transcriber is found
            // where the sound is, not only on the tray (#302). The captions
            // land on a text lane above, not on this clip's track, so a
            // locked track does not grey it.
            rows.push(action(
                "captions",
                t("captions.generateCaptions"),
                Glyph::TextMark,
                "",
                self.clip_has_sound(clip),
            ));
            rows.push(rule());
        }
        let audible = clip.kind != model::ClipKind::Image;
        rows.push(check(
            "mute",
            &t("studio.mute"),
            &keymap::label(&self.prefs, "mute"),
            clip.volume <= 0.0,
            !locked && audible,
        ));
        rows.push(check("lock", &t("studio.lockTrack"), "", locked, true));
        rows.push(rule());
        rows.push(MenuItemData {
            id: "delete".into(),
            label: t("common.delete").into(),
            kind: MenuRow::Action,
            glyph: Glyph::Trash,
            shortcut: keymap::label(&self.prefs, "delete").into(),
            enabled: !locked,
            danger: true,
            checkable: false,
            checked: false,
        });
        // One Delete, not a Delete and a Ripple Delete: whether a delete
        // closes the gap is the tray's magnetic switch, a setting of the
        // timeline rather than a choice to make at every clip.
        rows
    }

    /// The right-click menu for a card in the bin: the file's verbs, and
    /// the one attribute a file has that every clip cut from it inherits.
    ///
    /// A picture's colour range is the media's rather than any clip's -
    /// the fix for a file that lies about its levels is a fact about the
    /// file - so it is set here, off the card, the way Resolve keeps Clip
    /// Attributes off the media pool, and not in a clip's inspector where
    /// it read as a property of the cut. Auto is the file's tag, and the
    /// codec's convention where there is none; see
    /// `concat_media::ColorRange::implied`.
    /// https://github.com/jub0t/Concat/issues/103
    fn media_menu(&self, id: &str) -> Vec<MenuItemData> {
        let Some(item) = self.project().media_by_id(id) else {
            return Vec::new();
        };
        let action = |id: &str, label: String, glyph: Glyph, danger: bool| MenuItemData {
            id: id.into(),
            label: label.into(),
            kind: MenuRow::Action,
            glyph,
            shortcut: "".into(),
            enabled: true,
            danger,
            checkable: false,
            checked: false,
        };
        // The levels go where a shortcut would: the number is what the
        // word means, and a person who knows one knows the other.
        let check = |id: &str, label: String, levels: &str, on: bool| MenuItemData {
            id: id.into(),
            label: label.into(),
            kind: MenuRow::Action,
            glyph: Glyph::None,
            shortcut: levels.into(),
            enabled: true,
            danger: false,
            checkable: true,
            checked: on,
        };
        let rule = || MenuItemData {
            kind: MenuRow::Separator,
            ..Default::default()
        };
        let mut rows = vec![
            action("add", t("studio.addAtPlayhead"), Glyph::Plus, false),
            rule(),
        ];
        if item.kind != model::MediaKind::Audio {
            let range = item.color_range;
            rows.push(MenuItemData {
                label: t("common.colourRange").to_uppercase().into(),
                kind: MenuRow::Label,
                ..Default::default()
            });
            rows.push(check("range-auto", t("common.auto"), "", range.is_none()));
            rows.push(check(
                "range-limited",
                t("common.limited"),
                "16-235",
                range == Some(model::ColorRange::Limited),
            ));
            rows.push(check(
                "range-full",
                t("common.full"),
                "0-255",
                range == Some(model::ColorRange::Full),
            ));
            rows.push(rule());
        }
        rows.push(action("remove", t("common.remove"), Glyph::Trash, true));
        rows
    }

    /// A row of a bin card's menu, for the media it was opened on.
    pub fn media_action(&mut self, id: &str, action: &str) {
        log::info!("media menu: {action} on {id}");
        let Some(row) = self.media.row_of(id) else {
            return;
        };
        if self.project().media_by_id(id).is_none() {
            return;
        }
        let range = |range| Command::SetMediaColorRange {
            media_id: id.to_owned(),
            range,
        };
        match action {
            "add" => self.place_at_playhead(&format!("media:{row}")),
            "remove" => self.handle(crate::panes::Msg::Media(
                crate::panes::media_bin::MediaMsg::Remove(row),
            )),
            "range-auto" => {
                self.apply(range(None));
            }
            "range-limited" => {
                self.apply(range(Some(model::ColorRange::Limited)));
            }
            "range-full" => {
                self.apply(range(Some(model::ColorRange::Full)));
            }
            _ => {}
        }
    }

    pub fn menu_height(rows: &[MenuItemData]) -> f32 {
        let metrics = |kind: MenuRow| match kind {
            MenuRow::Action => 26.0,
            MenuRow::Label => 24.0,
            MenuRow::Separator => 9.0,
        };
        rows.iter().map(|row| metrics(row.kind)).sum::<f32>() + 12.0
    }

    fn menu_bar(&self) -> Vec<MenuItemData> {
        let row =
            |id: &str, label: String, glyph: Glyph, shortcut: &str, enabled: bool| MenuItemData {
                id: id.into(),
                label: label.into(),
                kind: MenuRow::Action,
                glyph,
                shortcut: shortcut.into(),
                enabled,
                danger: false,
                checkable: false,
                checked: false,
            };
        let rule = || MenuItemData {
            kind: MenuRow::Separator,
            ..Default::default()
        };
        let check = |id: &str, label: &str, on: bool| MenuItemData {
            id: id.into(),
            label: label.into(),
            kind: MenuRow::Action,
            glyph: Glyph::None,
            shortcut: "".into(),
            enabled: true,
            danger: false,
            checkable: true,
            checked: on,
        };
        let selected = self.selection.len();
        let playhead = f64::from(self.playhead);
        let straddled = self.timeline().clips.iter().any(|clip| {
            clip.start + f64::from(MIN_DURATION) < playhead
                && playhead < clip.start + clip.duration - f64::from(MIN_DURATION)
        });
        let (can_undo, can_redo) = self.session.as_ref().map_or((false, false), |session| {
            (session.can_undo(), session.can_redo())
        });
        let has_selection_media = !self.media.selected.is_empty();

        match self.open_menu {
            0 => vec![
                row(
                    "add-selected",
                    t("studio.addSelectedToTimeline"),
                    Glyph::Plus,
                    "",
                    has_selection_media,
                ),
                row(
                    "open",
                    t("studio.openProject"),
                    Glyph::Import,
                    &platform::keys(&["Control", "O"]),
                    true,
                ),
                row(
                    "import",
                    t("studio.importMedia"),
                    Glyph::Import,
                    &keymap::label(&self.prefs, "import"),
                    true,
                ),
                row(
                    "save",
                    t("studio.save"),
                    Glyph::Import,
                    &keymap::label(&self.prefs, "save"),
                    true,
                ),
                row(
                    "export",
                    t("studio.export"),
                    Glyph::Export,
                    &keymap::label(&self.prefs, "export"),
                    !self.timeline().clips.is_empty(),
                ),
                row(
                    "template",
                    t("studio.saveAsTemplate"),
                    Glyph::Slot,
                    "",
                    true,
                ),
                row("speech", t("studio.textToSpeech"), Glyph::Volume, "", true),
                row(
                    "clear-cache",
                    t("studio.clearProjectCache"),
                    Glyph::None,
                    "",
                    true,
                ),
                rule(),
                row(
                    "settings",
                    t("studio.settings"),
                    Glyph::Settings,
                    &keymap::label(&self.prefs, "settings"),
                    true,
                ),
                rule(),
                // The last row is each platform's own word for leaving:
                // Close Window on a Mac, where ⌘W is it; Exit on Windows,
                // where Alt+F4 is; Quit on Linux, with Ctrl+Q. Off the Mac
                // Ctrl+W closes the document instead, which is the project.
                row(
                    "close-project",
                    t("studio.closeProject"),
                    Glyph::Import,
                    &if platform::MACOS {
                        String::new()
                    } else {
                        platform::keys(&["Control", "W"])
                    },
                    true,
                ),
                MenuItemData {
                    id: "close-window".into(),
                    label: if platform::MACOS {
                        t("studio.closeWindow")
                    } else if cfg!(windows) {
                        t("studio.exit")
                    } else {
                        t("studio.quit")
                    }
                    .into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::Close,
                    shortcut: if platform::MACOS {
                        platform::keys(&["Control", "W"])
                    } else if cfg!(windows) {
                        platform::keys(&["Alt", "F4"])
                    } else {
                        platform::keys(&["Control", "Q"])
                    }
                    .into(),
                    enabled: true,
                    danger: true,
                    checkable: false,
                    checked: false,
                },
            ],
            1 => vec![
                row(
                    "undo",
                    t("studio.undo"),
                    Glyph::Undo,
                    &keymap::label(&self.prefs, "undo"),
                    can_undo,
                ),
                row(
                    "redo",
                    t("studio.redo"),
                    Glyph::Redo,
                    &keymap::label(&self.prefs, "redo"),
                    can_redo,
                ),
                rule(),
                row(
                    "split",
                    t("studio.splitAtPlayhead"),
                    Glyph::Razor,
                    &keymap::label(&self.prefs, "split"),
                    straddled,
                ),
                MenuItemData {
                    id: "delete".into(),
                    label: if selected > 1 {
                        tf("studio.deleteClips", &[&selected])
                    } else {
                        t("studio.deleteClip")
                    }
                    .into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::Trash,
                    shortcut: keymap::label(&self.prefs, "delete").into(),
                    enabled: selected > 0,
                    danger: true,
                    checkable: false,
                    checked: false,
                },
                rule(),
                MenuItemData {
                    id: "snap".into(),
                    label: t("common.snapToEdges").into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::None,
                    shortcut: keymap::label(&self.prefs, "snap").into(),
                    enabled: true,
                    danger: false,
                    checkable: true,
                    checked: self.lanes.snap,
                },
                MenuItemData {
                    id: "magnetic".into(),
                    label: t("common.magneticTimeline").into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::None,
                    shortcut: "".into(),
                    enabled: true,
                    danger: false,
                    checkable: true,
                    checked: self.prefs.magnetic(),
                },
                MenuItemData {
                    id: "linkage".into(),
                    label: t("common.linkage").into(),
                    kind: MenuRow::Action,
                    glyph: Glyph::None,
                    shortcut: "".into(),
                    enabled: true,
                    danger: false,
                    checkable: true,
                    checked: self.timeline().linkage,
                },
            ],
            2 => vec![
                row(
                    "zoom-in",
                    t("common.zoomIn"),
                    Glyph::Plus,
                    &keymap::label(&self.prefs, "zoom-in"),
                    true,
                ),
                row(
                    "zoom-out",
                    t("common.zoomOut"),
                    Glyph::Minus,
                    &keymap::label(&self.prefs, "zoom-out"),
                    true,
                ),
                rule(),
                check("sort-added", &t("studio.sortAdded"), self.media.sort == 0),
                check("sort-name", &t("studio.sortName"), self.media.sort == 1),
                check("sort-kind", &t("studio.sortType"), self.media.sort == 2),
                rule(),
                row(
                    "start",
                    t("common.goToStart"),
                    Glyph::SkipBack,
                    &keymap::label(&self.prefs, "start"),
                    true,
                ),
                row(
                    "end",
                    t("common.goToEnd"),
                    Glyph::SkipForward,
                    &keymap::label(&self.prefs, "end"),
                    true,
                ),
                row(
                    "prev-edit",
                    t("shortcuts.prevEdit"),
                    Glyph::None,
                    &keymap::label(&self.prefs, "prev-edit"),
                    true,
                ),
                row(
                    "next-edit",
                    t("shortcuts.nextEdit"),
                    Glyph::None,
                    &keymap::label(&self.prefs, "next-edit"),
                    true,
                ),
            ],
            _ => Vec::new(),
        }
    }

    /// The clip's track flags, as one command per flag that changed, plus
    /// the lock, which is the window's.
    pub fn track_flags(&mut self, row: i32, visible: bool, muted: bool, locked: bool) {
        let Some(track) = self.row_track(row).cloned() else {
            return;
        };
        let mut commands = Vec::new();
        if track.visible != visible {
            commands.push(Command::SetTrackFlag {
                track_id: track.id.clone(),
                flag: TrackFlag::Visible,
                value: visible,
            });
        }
        if track.muted != muted {
            commands.push(Command::SetTrackFlag {
                track_id: track.id.clone(),
                flag: TrackFlag::Muted,
                value: muted,
            });
        }
        let view = self.lanes.lane_view.entry(track.id.clone()).or_default();
        view.locked = locked;
        if locked {
            let doomed: Vec<String> = self
                .timeline()
                .clips
                .iter()
                .filter(|clip| clip.track_id == track.id)
                .map(|clip| clip.id.clone())
                .collect();
            self.selection.retain(|held| !doomed.contains(held));
        }
        match commands.len() {
            0 => {}
            1 => {
                self.apply(commands.remove(0));
            }
            _ => {
                self.apply(Command::Batch { commands });
            }
        }
    }

    pub fn set_lane_size(&mut self, row: i32, size: TrackSize) {
        if let Some(id) = self.row_track(row).map(|track| track.id.clone()) {
            self.lanes.lane_view.entry(id).or_default().size = size;
        }
    }

    /// A quarter turn clockwise on every selected picture, at the playhead:
    /// a keyed rotation gets a key there and a constant one turns whole, as
    /// the stage's own rotate grip writes it. One undo step for the lot.
    pub fn rotate_selected(&mut self) {
        self.flush_commit();
        let playhead = self.playhead;
        let ids: Vec<String> = self
            .selection
            .iter()
            .filter(|id| {
                self.clip(id).is_some_and(|clip| {
                    clip.kind != model::ClipKind::Audio && !self.locked(&clip.track_id)
                })
            })
            .cloned()
            .collect();
        let mut commands = Vec::new();
        let mut targets = Vec::new();
        let fps = self.timeline().video.rate();
        for id in ids {
            let Some(before) = self.clip(&id).cloned() else {
                continue;
            };
            let mut after = before.clone();
            let at = place_in(&after, playhead);
            // Kept in the inspector's range, wrapping rather than stopping,
            // as the grip does.
            let next = (shown(&after, model::KeyProperty::Rotation, at) + 90.0 + 180.0)
                .rem_euclid(360.0)
                - 180.0;
            write_keyable(&mut after, model::KeyProperty::Rotation, next, at, fps);
            if after.rotation != before.rotation {
                commands.push(Command::SetClipTransform {
                    clip_id: id.clone(),
                    scale: Some(after.scale),
                    offset_x: Some(after.offset_x),
                    offset_y: Some(after.offset_y),
                    rotation: Some(after.rotation),
                    stretch_x: Some(after.stretch_x),
                    stretch_y: Some(after.stretch_y),
                });
            }
            commands.extend(key_commands(&id, &before, &after, fps));
            targets.push(after);
        }
        if self.validate_key_commit(&commands, &targets).is_err() {
            return;
        }
        match commands.len() {
            0 => {}
            1 => {
                self.apply(commands.remove(0));
            }
            _ => {
                self.apply(Command::Batch { commands });
            }
        }
    }

    pub fn toggle_flip_h(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let commands: Vec<Command> = self
            .selection
            .iter()
            .filter_map(|id| {
                self.clip(id).map(|clip| Command::UpdateClip {
                    clip_id: id.clone(),
                    patch: ClipPatch {
                        flip_h: Some(!clip.flip_h),
                        ..Default::default()
                    },
                })
            })
            .collect();
        if !commands.is_empty() {
            self.apply(Command::Batch { commands });
        }
    }

    pub fn toggle_lock(&mut self, track_id: &str) {
        let view = self.lanes.lane_view.entry(track_id.to_owned()).or_default();
        view.locked = !view.locked;
        if view.locked {
            let doomed: Vec<String> = self
                .timeline()
                .clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.id.clone())
                .collect();
            self.selection.retain(|held| !doomed.contains(held));
        }
    }

    /// Changes the active timeline's output size from the monitor's picker.
    /// An edit like any other - undoable, and this timeline's alone.
    pub fn set_output(&mut self, index: usize) {
        let (width, height) = OUTPUTS[index.min(OUTPUTS.len() - 1)];
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let video = model::VideoSettings {
            width: width as u32,
            height: height as u32,
            ..session.video()
        };
        let timeline_id = self.project().active_timeline_id.clone();
        self.apply(Command::SetTimelineVideo { timeline_id, video });
        self.request_preview();
    }
}

#[cfg(test)]
mod caption_review_tests {
    #[test]
    fn absent_ui_clip_data_does_not_suggest_caption_review() {
        assert!(!crate::ui::ClipData::default().caption_review);
        let selected = crate::ui::SelectedClipData::default();
        assert!(!selected.present);
        assert!(!selected.caption_review);
    }
}
