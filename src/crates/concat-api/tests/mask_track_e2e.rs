// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! End-to-end integration tests for `mask-tracking`:
//! real MP4 encode -> `concat-host::frames::each` decode -> `maskTrack.start`/`status`
//! -> `applyMaskTrack` on 1x frame-aligned `Video` and `Layer` clips -> per-frame >= 98%
//! coverage, non-oversizing, single-step undo, and lost-track atomic refusal.

use std::sync::Arc;
use std::time::{Duration, Instant};

use concat_api::{Api, AppDirs, MaskTrackState, MaskTrackStatus, Reply, Request, Response};
use concat_core::frame::Frame;
use concat_core::time::FrameRate;
use concat_media::{EncodeOptions, Encoder, FrameSink};
use concat_project::commands::Command;
use concat_project::mask_rect::{MaskRect, MaskSpace, MaskUnit};
use concat_project::model::{KeyProperty, VideoSettings};
use concat_vision::track_region::RegionRect;

fn encode_drag_video(
    path: &std::path::Path,
    width: u32,
    height: u32,
    frames: usize,
    ww: f64,
    wh: f64,
    occlude_from: Option<usize>,
) -> Vec<RegionRect> {
    let mut encoder = Encoder::create(
        path,
        width,
        height,
        FrameRate::THIRTY,
        &EncodeOptions::default(),
    )
    .expect("create encoder");
    let mut truths = Vec::with_capacity(frames);
    for i in 0..frames {
        let tx = 80.0 + i as f64 * 6.0;
        let ty = 60.0 + i as f64 * 3.0;
        truths.push(RegionRect {
            x0: tx,
            y0: ty,
            x1: tx + ww,
            y1: ty + wh,
        });
        let occlude = occlude_from.is_some_and(|from| i >= from);
        let (w, h) = (width as usize, height as usize);
        let mut pixels = vec![0u8; w * h * 4];
        let x0 = tx.round() as isize;
        let y0 = ty.round() as isize;
        let x1 = (tx + ww).round() as isize;
        let y1 = (ty + wh).round() as isize;
        for y in 0..h {
            for x in 0..w {
                let inside = (x as isize) >= x0
                    && (x as isize) < x1
                    && (y as isize) >= y0
                    && (y as isize) < y1;
                let v = if inside {
                    if occlude {
                        128u8
                    } else {
                        let lx = (x as isize - x0) as usize;
                        let ly = (y as isize - y0) as usize;
                        let cell = ((lx / 12) + (ly / 12)) % 2;
                        let stripe = if lx % 12 < 3 || ly % 12 < 3 { 45 } else { 0 };
                        (if cell == 0 { 185 } else { 80 } + stripe).min(255) as u8
                    }
                } else {
                    32u8
                };
                let idx = (y * w + x) * 4;
                pixels[idx] = v;
                pixels[idx + 1] = v;
                pixels[idx + 2] = v;
                pixels[idx + 3] = 255;
            }
        }
        let frame = Frame::from_rgba(width, height, pixels).expect("rgba frame");
        encoder.write_frame(&frame).expect("write frame");
    }
    encoder.finish().expect("finish encode");
    truths
}

fn wait_track(api: &mut Api, job: &str) -> MaskTrackStatus {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match api.dispatch(Request::MaskTrackStatus {
            job: Some(job.to_owned()),
        }) {
            Response::Result(Reply::MaskTrack(status)) => {
                if status.state != MaskTrackState::Running {
                    return status;
                }
            }
            Response::Error(err) => panic!("status error: {err}"),
            Response::Result(_) => panic!("unexpected status reply"),
        }
        assert!(Instant::now() < deadline, "mask-track job timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn end_to_end_real_video_tracks_applies_to_video_and_layer_with_98_percent_coverage_and_undo() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let dirs = AppDirs {
        config: scratch.path().join("config"),
        data: scratch.path().join("data"),
    };
    let mut api = Api::with_dirs(dirs, Arc::new(|_| {}));

    let (w, h) = (640u32, 360u32);
    let (ww, wh) = (160.0, 100.0);
    let footage = scratch.path().join("drag.mp4");
    let truths = encode_drag_video(&footage, w, h, 30, ww, wh, None);

    match api.dispatch(Request::ProjectCreate {
        location: scratch.path().to_string_lossy().into_owned(),
        name: "MaskTrackE2E".to_owned(),
        video: Some(VideoSettings {
            width: w,
            height: h,
            rate_num: 30,
            rate_den: 1,
            ..Default::default()
        }),
    }) {
        Response::Result(_) => {}
        Response::Error(err) => panic!("create project failed: {err}"),
    }
    let proj_path = scratch
        .path()
        .join("MaskTrackE2E")
        .to_string_lossy()
        .into_owned();

    let (media_id, track_id) = match api.dispatch(Request::MediaImport {
        path: proj_path.clone(),
        file: footage.to_string_lossy().into_owned(),
    }) {
        Response::Result(Reply::View(view)) => (
            view.project.media[0].id.clone(),
            view.project.active().tracks[0].id.clone(),
        ),
        Response::Error(err) => panic!("import failed: {err}"),
        Response::Result(_) => panic!("unexpected import reply"),
    };

    // Place a 1x frame-aligned Video clip (0.0..1.0 s) and a 1x frame-aligned Layer clip (0.0..1.0 s).
    let video_clip_id = match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::AddClip {
            track_id: track_id.clone(),
            media_id: media_id.clone(),
            start: 0.0,
            ripple: false,
        }),
    }) {
        Response::Result(Reply::View(view)) => view.project.active().clips[0].id.clone(),
        Response::Error(err) => panic!("add clip failed: {err}"),
        Response::Result(_) => panic!("unexpected add clip reply"),
    };

    let layer_clip_id = match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::AddLayerClip {
            track_id: None,
            start: 0.0,
            duration: Some(1.0),
            name: "Redact".to_owned(),
            effect_id: "concat.pixelate".to_owned(),
            sound: false,
        }),
    }) {
        Response::Result(Reply::View(view)) => view
            .project
            .active()
            .clips
            .iter()
            .find(|c| c.id != video_clip_id)
            .expect("layer clip")
            .id
            .clone(),
        Response::Error(err) => panic!("add layer failed: {err}"),
        Response::Result(_) => panic!("unexpected add layer reply"),
    };

    // 1. Track via real HostFrameFeeder (frames::each + ffmpeg decode).
    let started = match api.dispatch(Request::MaskTrackStart {
        path: proj_path.clone(),
        media_id,
        seed_rect: MaskRect {
            x0: 80.0,
            y0: 60.0,
            x1: 80.0 + ww,
            y1: 60.0 + wh,
        },
        space: MaskSpace::MediaSource,
        unit: MaskUnit::Px,
        start: Some(0.0),
        end: Some(1.0),
        every: Some(1.0 / 30.0),
        tolerance_px: None,
    }) {
        Response::Result(Reply::MaskTrackStarted(s)) => s,
        Response::Error(err) => panic!("maskTrack.start failed: {err}"),
        Response::Result(_) => panic!("unexpected start reply"),
    };
    let status = wait_track(&mut api, &started.job);
    assert_eq!(status.state, MaskTrackState::Finished);
    assert!(status.lost_at.is_none(), "unexpected loss: {:?}", status.lost_reason);
    assert_eq!(status.raw_samples, 30);
    assert!(
        status.simplified_count < 10,
        "expected simplified keyframes < 10, got {}",
        status.simplified_count
    );

    // Pass raw `status.keyframes` directly (final frame at 29/30 s) without manual endpoint patching.
    let points = status.keyframes.clone();

    // 2. Apply to Video clip & verify per-frame >= 98% spatial coverage and zero oversizing.
    let before_video_apply = match api.dispatch(Request::ProjectDocument {
        path: proj_path.clone(),
    }) {
        Response::Result(reply) => serde_json::to_value(reply).expect("json"),
        Response::Error(err) => panic!("document failed: {err}"),
    };

    let view = match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::ApplyMaskTrack {
            clip_id: video_clip_id.clone(),
            points: points.clone(),
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            shape: None,
            invert: None,
            lost_at: status.lost_at,
        }),
    }) {
        Response::Result(Reply::View(view)) => view,
        Response::Error(err) => panic!("applyMaskTrack on video failed: {err}"),
        Response::Result(_) => panic!("unexpected apply reply"),
    };

    let clip = view
        .project
        .active()
        .clip(&video_clip_id)
        .expect("video clip");
    let mask = clip.mask.expect("mask set");
    let short = f64::from(w.min(h));
    let mask_w = mask.width * short;
    let mask_h = mask.height * short;
    assert!((mask_w - ww).abs() < 1e-6, "mask width oversized: {mask_w} vs {ww}");
    assert!((mask_h - wh).abs() < 1e-6, "mask height oversized: {mask_h} vs {wh}");

    for (i, truth) in truths.iter().enumerate() {
        let at = (i as f64 / 30.0) / clip.duration;
        let mx = clip.value_at(KeyProperty::MaskX, at);
        let my = clip.value_at(KeyProperty::MaskY, at);
        let cx = (0.5 + mx) * f64::from(w);
        let cy = (0.5 + my) * f64::from(h);
        let actual = RegionRect {
            x0: cx - mask_w * 0.5,
            y0: cy - mask_h * 0.5,
            x1: cx + mask_w * 0.5,
            y1: cy + mask_h * 0.5,
        };
        let cov = actual.coverage_of(*truth);
        assert!(
            cov >= 0.98,
            "frame {i} coverage {cov:.4} < 0.98 (actual={actual:?}, truth={truth:?})"
        );
    }

    // 3. Single undo restores project document field-for-field.
    match api.dispatch(Request::EditUndo {
        path: proj_path.clone(),
    }) {
        Response::Result(_) => {}
        Response::Error(err) => panic!("undo failed: {err}"),
    }
    let after_undo = match api.dispatch(Request::ProjectDocument {
        path: proj_path.clone(),
    }) {
        Response::Result(reply) => serde_json::to_value(reply).expect("json"),
        Response::Error(err) => panic!("document failed: {err}"),
    };
    assert_eq!(after_undo, before_video_apply);

    // 4. Apply to Layer clip using output-frame px.
    match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::ApplyMaskTrack {
            clip_id: layer_clip_id.clone(),
            points,
            space: MaskSpace::OutputFrame,
            unit: MaskUnit::Px,
            shape: None,
            invert: None,
            lost_at: None,
        }),
    }) {
        Response::Result(Reply::View(view)) => {
            let layer = view.project.active().clip(&layer_clip_id).expect("layer");
            assert!(layer.mask.is_some());
            assert!(
                layer
                    .keys
                    .iter()
                    .any(|k| k.property == KeyProperty::MaskX)
            );
        }
        Response::Error(err) => panic!("applyMaskTrack on layer failed: {err}"),
        Response::Result(_) => panic!("unexpected layer apply reply"),
    }
}

#[test]
fn end_to_end_occluded_video_reports_loss_and_refuses_apply_atomically() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let dirs = AppDirs {
        config: scratch.path().join("config"),
        data: scratch.path().join("data"),
    };
    let mut api = Api::with_dirs(dirs, Arc::new(|_| {}));

    let (w, h) = (640u32, 360u32);
    let (ww, wh) = (160.0, 100.0);
    let footage = scratch.path().join("occluded.mp4");
    let _ = encode_drag_video(&footage, w, h, 20, ww, wh, Some(8));

    let _ = api.dispatch(Request::ProjectCreate {
        location: scratch.path().to_string_lossy().into_owned(),
        name: "LossE2E".to_owned(),
        video: Some(VideoSettings {
            width: w,
            height: h,
            rate_num: 30,
            rate_den: 1,
            ..Default::default()
        }),
    });
    let proj_path = scratch
        .path()
        .join("LossE2E")
        .to_string_lossy()
        .into_owned();
    let (media_id, track_id) = match api.dispatch(Request::MediaImport {
        path: proj_path.clone(),
        file: footage.to_string_lossy().into_owned(),
    }) {
        Response::Result(Reply::View(view)) => (
            view.project.media[0].id.clone(),
            view.project.active().tracks[0].id.clone(),
        ),
        _ => panic!("import failed"),
    };
    let clip_id = match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::AddClip {
            track_id,
            media_id: media_id.clone(),
            start: 0.0,
            ripple: false,
        }),
    }) {
        Response::Result(Reply::View(view)) => view.project.active().clips[0].id.clone(),
        _ => panic!("add clip failed"),
    };

    let started = match api.dispatch(Request::MaskTrackStart {
        path: proj_path.clone(),
        media_id,
        seed_rect: MaskRect {
            x0: 80.0,
            y0: 60.0,
            x1: 80.0 + ww,
            y1: 60.0 + wh,
        },
        space: MaskSpace::MediaSource,
        unit: MaskUnit::Px,
        start: Some(0.0),
        end: Some(20.0 / 30.0),
        every: Some(1.0 / 30.0),
        tolerance_px: None,
    }) {
        Response::Result(Reply::MaskTrackStarted(s)) => s,
        _ => panic!("start failed"),
    };
    let status = wait_track(&mut api, &started.job);
    assert_eq!(status.state, MaskTrackState::Finished);
    assert!(status.lost_at.is_some(), "expected explicit tracking loss");
    assert!(status.lost_reason.as_deref().is_some_and(|r| !r.is_empty()));

    let before = match api.dispatch(Request::ProjectDocument {
        path: proj_path.clone(),
    }) {
        Response::Result(reply) => serde_json::to_value(reply).expect("json"),
        _ => panic!("document failed"),
    };
    match api.dispatch(Request::EditApply {
        path: proj_path.clone(),
        command: Box::new(Command::ApplyMaskTrack {
            clip_id,
            points: status.keyframes,
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            shape: None,
            invert: None,
            lost_at: status.lost_at,
        }),
    }) {
        Response::Error(err) => assert!(err.message.contains("lost")),
        Response::Result(_) => panic!("expected atomic refusal for lost track"),
    }
    let after = match api.dispatch(Request::ProjectDocument {
        path: proj_path.clone(),
    }) {
        Response::Result(reply) => serde_json::to_value(reply).expect("json"),
        _ => panic!("document failed"),
    };
    assert_eq!(after, before);
}
