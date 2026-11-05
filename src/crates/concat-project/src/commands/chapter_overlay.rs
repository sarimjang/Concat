// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Placing a chapter overlay clip; see [`crate::chapter_overlay`].

use super::clips::{first_free_track_above, fresh_track};
use super::*;

/// How long an overlay runs on a timeline with nothing on it yet.
const DEFAULT_CHAPTER_OVERLAY_DURATION: f64 = 5.0;

pub(super) fn apply(
    project: &mut Project,
    mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    let Command::AddChapterOverlayClip {
        track_id,
        start,
        duration,
        style,
        name,
    } = command
    else {
        return Ok(Outcome::default());
    };
    let timeline = project.active_mut();
    let start = start.unwrap_or(0.0).max(0.0);
    // Across the whole edit unless told otherwise: an overlay is the
    // chapters of the video, not of a moment of it.
    let content_end = timeline
        .clips
        .iter()
        .filter(|clip| clip.kind != ClipKind::ChapterOverlay)
        .map(|clip| clip.start + clip.duration)
        .fold(0.0, f64::max);
    let duration = duration
        .unwrap_or_else(|| {
            let rest = content_end - start;
            if rest >= 1.0 {
                rest
            } else {
                DEFAULT_CHAPTER_OVERLAY_DURATION
            }
        })
        .max(MIN_CLIP_DURATION);
    let track_id = match track_id {
        Some(id) if timeline.track(&id).is_some() => id,
        Some(_) => return Err(CommandError::TrackGone),
        // Over the picture, as a title is: drawn under the footage it
        // would be hidden.
        None => first_free_track_above(timeline, start, duration)
            .unwrap_or_else(|| fresh_track(timeline, mint)),
    };
    let start = timeline.nearest_free_start(&track_id, start, duration, &[]);
    let id = mint.next("c");
    let name = name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Chapters".to_owned());
    let mut clip = Clip::blank(
        id.clone(),
        track_id,
        ClipKind::ChapterOverlay,
        name,
        start,
        duration,
    );
    clip.chapter_overlay = Some(style.unwrap_or_default().tidy());
    timeline.clips.push(Arc::new(clip));
    Ok(Outcome {
        created_id: Some(id),
        applied: true,
    })
}
