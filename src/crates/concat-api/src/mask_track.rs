// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! `maskTrack.start`, `maskTrack.status` and `maskTrack.cancel`: background
//! ROI Lucas-Kanade translation tracking over a bin video's decoded pictures.
//!
//! Runs on a dedicated worker thread without writing frame files, mutating
//! the project document/undo history, or making any network requests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use concat_core::frame::Frame;
use concat_host::frames::{self, Source};
use concat_project::commands::MaskTrackPoint;
use concat_project::mask_rect::{MaskRect, MaskSpace, MaskUnit};
use concat_project::model::{ColorRange, MediaKind};
use concat_vision::track_region::{
    RegionRect, RegionTracker, StepOutcome, TrackConfig, default_tolerance_px, simplify_trajectory,
};
use serde::Serialize;

use crate::Api;
use crate::message::{ApiError, ErrorCode};

/// Minimum allowed seconds between sampled frames.
pub const MIN_EVERY: f64 = 0.004;
/// Maximum samples one tracking job will process.
pub const MAX_SAMPLES: usize = 100_000;

/// Caller options for `maskTrack.start`.
#[derive(Clone, Debug)]
pub(crate) struct Ask {
    pub seed_rect: MaskRect,
    pub space: MaskSpace,
    pub unit: MaskUnit,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub every: Option<f64>,
    pub tolerance_px: Option<f64>,
}

/// Reply to `maskTrack.start`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskTrackStarted {
    /// Job identifier for `maskTrack.status` and `maskTrack.cancel`.
    pub job: String,
    /// Media item being tracked.
    pub media_id: String,
    /// First sample time in `sourceTime` seconds.
    pub start: f64,
    /// Exclusive end time in `sourceTime` seconds.
    pub end: f64,
    /// Seconds between samples.
    pub every: f64,
    /// Total samples scheduled.
    pub samples: u32,
}

/// Lifecycle state of a mask-tracking job.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MaskTrackState {
    /// Decoding and tracking frames.
    Running,
    /// Tracking completed (check `lostAt` for explicit loss).
    Finished,
    /// Stopped by a decode or internal error (`error` says why).
    Failed,
    /// Stopped by `maskTrack.cancel`.
    Cancelled,
}

/// Reply to `maskTrack.status` and `maskTrack.cancel`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskTrackStatus {
    /// Job identifier.
    pub job: String,
    /// Media item being tracked.
    pub media_id: String,
    /// Current lifecycle state.
    pub state: MaskTrackState,
    /// Progress fraction in `0.0..=1.0`.
    pub done: f64,
    /// Samples processed so far.
    pub read: u32,
    /// Total scheduled samples.
    pub samples: u32,
    /// Raw tracked samples recorded before simplification.
    pub raw_samples: usize,
    /// Number of simplified keyframes emitted.
    pub simplified_count: usize,
    /// Simplified trajectory keyframes in `media-source` px.
    pub keyframes: Vec<MaskTrackPoint>,
    /// Present when tracking was explicitly lost, in `sourceTime` seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost_at: Option<f64>,
    /// Human-readable reason when tracking was lost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost_reason: Option<String>,
    /// Error message when `state` is `failed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Decoded frame source for mask tracking; production uses `concat_host::frames::each`,
/// while tests can inject synthetic frames without invoking ffmpeg.
pub(crate) trait FrameFeeder: Send + Sync {
    fn probe_video(
        &self,
        path: &str,
        item_duration: Option<f64>,
        item_size: Option<(u32, u32)>,
    ) -> Result<ProbedVideo, String>;
    fn each_frame(
        &self,
        path: &str,
        native: (u32, u32),
        size: (u32, u32),
        range: Option<concat_media::ColorRange>,
        times: &[i64],
        see: &mut dyn FnMut(i64, Result<(i64, &Frame), String>) -> bool,
    ) -> Result<(), String>;
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProbedVideo {
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    pub fps: f64,
}

struct HostFrameFeeder;

impl FrameFeeder for HostFrameFeeder {
    fn probe_video(
        &self,
        path: &str,
        item_duration: Option<f64>,
        _item_size: Option<(u32, u32)>,
    ) -> Result<ProbedVideo, String> {
        let info = concat_media::probe(path).map_err(concat_host::media::describe)?;
        let video = info.require_video().map_err(concat_host::media::describe)?;
        let duration = info
            .duration
            .map(|d| d.as_f64())
            .or(item_duration)
            .ok_or_else(|| format!("the length of {path} is unknown"))?;
        let fps = video.frame_rate.fps().as_f64();
        let fps = if fps.is_finite() && fps > 0.0 {
            fps
        } else {
            30.0
        };
        Ok(ProbedVideo {
            width: video.width,
            height: video.height,
            duration,
            fps,
        })
    }

    fn each_frame(
        &self,
        path: &str,
        native: (u32, u32),
        size: (u32, u32),
        range: Option<concat_media::ColorRange>,
        times: &[i64],
        see: &mut dyn FnMut(i64, Result<(i64, &Frame), String>) -> bool,
    ) -> Result<(), String> {
        let source = Source {
            path,
            native,
            size,
            range,
        };
        frames::each(&source, times, see)
    }
}

struct Job {
    started: MaskTrackStarted,
    state: MaskTrackState,
    read: u32,
    raw_samples: usize,
    keyframes: Vec<MaskTrackPoint>,
    lost_at: Option<f64>,
    lost_reason: Option<String>,
    error: Option<String>,
    cancel: Arc<AtomicBool>,
}

/// Single-slot background job registry for mask tracking on [`Api`].
pub(crate) struct MaskTracks {
    job: Arc<Mutex<Option<Job>>>,
    thread: Option<JoinHandle<()>>,
    started: u64,
    feeder: Arc<dyn FrameFeeder>,
}

impl Default for MaskTracks {
    fn default() -> Self {
        Self {
            job: Arc::new(Mutex::new(None)),
            thread: None,
            started: 0,
            feeder: Arc::new(HostFrameFeeder),
        }
    }
}

impl MaskTracks {
    #[cfg(test)]
    pub(crate) fn with_feeder(feeder: Arc<dyn FrameFeeder>) -> Self {
        Self {
            feeder,
            ..Self::default()
        }
    }

    fn running(&self) -> Option<String> {
        let guard = self.job.lock().ok()?;
        let job = guard.as_ref()?;
        (job.state == MaskTrackState::Running).then(|| job.started.job.clone())
    }

    pub(crate) fn finish(&mut self) {
        if let Ok(guard) = self.job.lock()
            && let Some(job) = guard.as_ref()
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Api {
    /// [`crate::Request::MaskTrackStart`].
    pub(crate) fn mask_track_start(
        &mut self,
        path: &str,
        media_id: &str,
        ask: Ask,
    ) -> Result<MaskTrackStarted, ApiError> {
        let project = self.session(path)?.project();
        let item = project.media_by_id(media_id).ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("mediaId {media_id:?} was not found in this project's bin"),
            )
        })?;
        if item.kind != MediaKind::Video {
            return Err(ApiError::invalid(format!(
                "media {media_id:?} is not a video: mask tracking reads a video's pictures"
            )));
        }
        if !matches!(ask.space, MaskSpace::MediaSource | MaskSpace::OutputFrame) {
            return Err(ApiError::invalid(
                "space must be \"media-source\" or \"output-frame\"",
            ));
        }
        let MaskRect { x0, y0, x1, y1 } = ask.seed_rect;
        if !(x0.is_finite()
            && y0.is_finite()
            && x1.is_finite()
            && y1.is_finite()
            && x0 < x1
            && y0 < y1)
        {
            return Err(ApiError::invalid(
                "seedRect must have finite coordinates with x0 < x1 and y0 < y1",
            ));
        }
        if let Some(tol) = ask.tolerance_px
            && !(tol.is_finite() && tol > 0.0)
        {
            return Err(ApiError::invalid(format!(
                "tolerancePx is {tol}: must be a finite number greater than 0"
            )));
        }

        let item_size = item.width.zip(item.height);
        let output_size = (project.active().video.width, project.active().video.height);
        let probed = self
            .mask_tracks
            .feeder
            .probe_video(&item.path, item.duration, item_size)
            .map_err(|why| ApiError::failed(format!("media {media_id:?}: {why}")))?;

        let every = ask.every.unwrap_or(1.0 / probed.fps);
        if !(every.is_finite() && every >= MIN_EVERY) {
            return Err(ApiError::invalid(format!(
                "every is {every}: seconds between samples must be {MIN_EVERY} or more"
            )));
        }
        let start = ask.start.unwrap_or(0.0);
        let end = ask.end.unwrap_or(probed.duration);
        if !(start.is_finite() && start >= 0.0) {
            return Err(ApiError::invalid(format!(
                "start is {start}: a source time must be finite and 0 or more"
            )));
        }
        if !(end.is_finite() && end <= probed.duration + 1e-6) {
            return Err(ApiError::invalid(format!(
                "end is {end}: past the media's end at {} s",
                probed.duration
            )));
        }
        if start >= end {
            return Err(ApiError::invalid(format!(
                "start {start} is not before end {end}: samples are taken from start up to end"
            )));
        }

        let times: Vec<i64> = (0..)
            .map(|k: u64| frames::micros(start + k as f64 * every))
            .take_while(|&time| (time as f64) < end * 1e6 - 0.5)
            .take(MAX_SAMPLES + 1)
            .collect();
        if times.is_empty() {
            return Err(ApiError::invalid(
                "start/end/every produced zero samples to track",
            ));
        }
        if times.len() > MAX_SAMPLES {
            return Err(ApiError::invalid(format!(
                "every {every} s from {start} to {end} s exceeds the {MAX_SAMPLES} sample limit"
            )));
        }

        let native = (probed.width, probed.height);
        let size = (
            item.width.unwrap_or(native.0),
            item.height.unwrap_or(native.1),
        );
        let seed_px = match ask.space {
            MaskSpace::MediaSource => match ask.unit {
                MaskUnit::Px => RegionRect { x0, y0, x1, y1 },
                MaskUnit::Fraction => RegionRect {
                    x0: x0 * f64::from(size.0),
                    y0: y0 * f64::from(size.1),
                    x1: x1 * f64::from(size.0),
                    y1: y1 * f64::from(size.1),
                },
            },
            MaskSpace::OutputFrame => {
                output_frame_to_media_source(ask.seed_rect, ask.unit, size, output_size)?
            }
            MaskSpace::ClipPicture => unreachable!("validated above"),
        };

        let range = item.color_range.map(|range| match range {
            ColorRange::Limited => concat_media::ColorRange::Limited,
            ColorRange::Full => concat_media::ColorRange::Full,
        });
        let media_path = item.path.clone();

        if let Some(running) = self.mask_tracks.running() {
            return Err(ApiError::new(
                ErrorCode::Busy,
                format!(
                    "mask-tracking job {running} is still running: wait for it to finish or cancel it first"
                ),
            ));
        }
        if let Some(thread) = self.mask_tracks.thread.take() {
            let _ = thread.join();
        }

        self.mask_tracks.started += 1;
        let job_id = format!("mt{}", self.mask_tracks.started);
        let started = MaskTrackStarted {
            job: job_id,
            media_id: media_id.to_owned(),
            start,
            end,
            every,
            samples: times.len() as u32,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let slot = Arc::clone(&self.mask_tracks.job);
        *slot
            .lock()
            .map_err(|_| ApiError::failed("mask-tracking job state poisoned"))? = Some(Job {
            started: started.clone(),
            state: MaskTrackState::Running,
            read: 0,
            raw_samples: 0,
            keyframes: Vec::new(),
            lost_at: None,
            lost_reason: None,
            error: None,
            cancel: Arc::clone(&cancel),
        });

        let feeder = Arc::clone(&self.mask_tracks.feeder);
        let tolerance_px = ask
            .tolerance_px
            .unwrap_or_else(|| default_tolerance_px(seed_px));

        self.mask_tracks.thread = Some(std::thread::spawn(move || {
            run_worker(
                slot,
                feeder,
                media_path,
                native,
                size,
                range,
                times,
                seed_px,
                tolerance_px,
                cancel,
            );
        }));

        Ok(started)
    }

    /// [`crate::Request::MaskTrackStatus`].
    pub(crate) fn mask_track_status(
        &self,
        job_id: Option<&str>,
    ) -> Result<MaskTrackStatus, ApiError> {
        let guard = self
            .mask_tracks
            .job
            .lock()
            .map_err(|_| ApiError::failed("mask-tracking job state poisoned"))?;
        let Some(job) = guard.as_ref() else {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                "no mask-tracking job has been started",
            ));
        };
        if let Some(asked) = job_id
            && job.started.job != asked
        {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                format!("no mask-tracking job {asked:?}"),
            ));
        }
        Ok(snapshot(job))
    }

    /// [`crate::Request::MaskTrackCancel`].
    pub(crate) fn mask_track_cancel(
        &mut self,
        job_id: Option<&str>,
    ) -> Result<MaskTrackStatus, ApiError> {
        let mut guard = self
            .mask_tracks
            .job
            .lock()
            .map_err(|_| ApiError::failed("mask-tracking job state poisoned"))?;
        let Some(job) = guard.as_mut() else {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                "no mask-tracking job has been started",
            ));
        };
        if let Some(asked) = job_id
            && job.started.job != asked
        {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                format!("no mask-tracking job {asked:?}"),
            ));
        }
        if job.state == MaskTrackState::Running {
            job.cancel.store(true, Ordering::Relaxed);
            job.state = MaskTrackState::Cancelled;
        }
        Ok(snapshot(job))
    }
}

fn output_frame_to_media_source(
    rect: MaskRect,
    unit: MaskUnit,
    media_size: (u32, u32),
    output_size: (u32, u32),
) -> Result<RegionRect, ApiError> {
    if media_size.0 == 0 || media_size.1 == 0 || output_size.0 == 0 || output_size.1 == 0 {
        return Err(ApiError::invalid(
            "seedRect in output-frame requires positive media and output dimensions",
        ));
    }
    let px = match unit {
        MaskUnit::Px => rect,
        MaskUnit::Fraction => MaskRect {
            x0: rect.x0 * f64::from(output_size.0),
            y0: rect.y0 * f64::from(output_size.1),
            x1: rect.x1 * f64::from(output_size.0),
            y1: rect.y1 * f64::from(output_size.1),
        },
    };
    let picture = concat_core::mask::fitted_picture(media_size, [0.0; 4], output_size);
    let (fw, fh) = (f64::from(picture.fitted.0), f64::from(picture.fitted.1));
    let (cx, cy) = (picture.corner.0 as f64, picture.corner.1 as f64);
    let u0 = (px.x0 - cx) / fw;
    let v0 = (px.y0 - cy) / fh;
    let u1 = (px.x1 - cx) / fw;
    let v1 = (px.y1 - cy) / fh;
    let overlap_u = u1.min(1.0) - u0.max(0.0);
    let overlap_v = v1.min(1.0) - v0.max(0.0);
    if overlap_u <= 0.0 || overlap_v <= 0.0 {
        return Err(ApiError::invalid(
            "seedRect in output-frame does not overlap the fitted media picture",
        ));
    }
    Ok(RegionRect {
        x0: u0 * f64::from(media_size.0),
        y0: v0 * f64::from(media_size.1),
        x1: u1 * f64::from(media_size.0),
        y1: v1 * f64::from(media_size.1),
    })
}

fn snapshot(job: &Job) -> MaskTrackStatus {
    let done = if job.started.samples == 0 {
        1.0
    } else {
        (f64::from(job.read) / f64::from(job.started.samples)).clamp(0.0, 1.0)
    };
    MaskTrackStatus {
        job: job.started.job.clone(),
        media_id: job.started.media_id.clone(),
        state: job.state,
        done,
        read: job.read,
        samples: job.started.samples,
        raw_samples: job.raw_samples,
        simplified_count: job.keyframes.len(),
        keyframes: job.keyframes.clone(),
        lost_at: job.lost_at,
        lost_reason: job.lost_reason.clone(),
        error: job.error.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    slot: Arc<Mutex<Option<Job>>>,
    feeder: Arc<dyn FrameFeeder>,
    media_path: String,
    native: (u32, u32),
    size: (u32, u32),
    range: Option<concat_media::ColorRange>,
    times: Vec<i64>,
    seed_px: RegionRect,
    tolerance_px: f64,
    cancel: Arc<AtomicBool>,
) {
    let mut tracker = match RegionTracker::new(seed_px, TrackConfig::default()) {
        Ok(tracker) => tracker,
        Err(err) => {
            if let Ok(mut guard) = slot.lock()
                && let Some(job) = guard.as_mut()
            {
                job.state = MaskTrackState::Failed;
                job.error = Some(err);
            }
            return;
        }
    };

    let mut read = 0u32;
    let mut decode_err: Option<String> = None;
    let open_res = feeder.each_frame(
        &media_path,
        native,
        size,
        range,
        &times,
        &mut |time_us, item| {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            read += 1;
            if let Ok(mut guard) = slot.lock()
                && let Some(job) = guard.as_mut()
            {
                job.read = read;
            }
            match item {
                Ok((_pts_us, frame)) => {
                    let source_time = frames::seconds(time_us);
                    matches!(
                        tracker.push_frame(source_time, frame),
                        StepOutcome::Tracked(_)
                    )
                }
                Err(err) => {
                    decode_err = Some(err);
                    false
                }
            }
        },
    );

    if let Ok(mut guard) = slot.lock()
        && let Some(job) = guard.as_mut()
    {
        if cancel.load(Ordering::Relaxed) || job.state == MaskTrackState::Cancelled {
            job.state = MaskTrackState::Cancelled;
            return;
        }
        if let Err(err) = open_res {
            job.state = MaskTrackState::Failed;
            job.error = Some(err);
            return;
        }
        if let Some(err) = decode_err {
            job.state = MaskTrackState::Failed;
            job.error = Some(err);
            return;
        }

        let raw = tracker.samples();
        let simplified = simplify_trajectory(raw, tolerance_px);
        job.raw_samples = raw.len();
        job.keyframes = simplified
            .into_iter()
            .map(|s| MaskTrackPoint {
                source_time: s.source_time,
                rect: MaskRect {
                    x0: s.rect.x0,
                    y0: s.rect.y0,
                    x1: s.rect.x1,
                    y1: s.rect.y1,
                },
            })
            .collect();
        if let Some(loss) = tracker.loss() {
            job.lost_at = Some(loss.at_source_time);
            job.lost_reason = Some(loss.reason.clone());
        }
        job.state = MaskTrackState::Finished;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::time::{Duration, Instant};

    use concat_project::commands::{Command, NewMedia};
    use concat_project::model::MediaKind;

    use super::*;
    use crate::{Reply, Request, Response};

    struct SyntheticFeeder {
        width: u32,
        height: u32,
        duration: f64,
        fps: f64,
        occlude_from: Option<usize>,
        barrier: Option<Arc<Barrier>>,
    }

    impl SyntheticFeeder {
        fn frame_at(&self, index: usize) -> Frame {
            let (w, h) = (self.width as usize, self.height as usize);
            let mut pixels = vec![0u8; w * h * 4];
            let wx = 60.0 + index as f64 * 4.0;
            let wy = 50.0 + index as f64 * 2.0;
            let (ww, wh) = (120.0, 80.0);
            let occlude = self.occlude_from.is_some_and(|from| index >= from);
            for y in 0..h {
                for x in 0..w {
                    let inside = (x as f64) >= wx
                        && (x as f64) < wx + ww
                        && (y as f64) >= wy
                        && (y as f64) < wy + wh;
                    let v = if inside {
                        if occlude {
                            128u8
                        } else {
                            let lx = x - wx as usize;
                            let ly = y - wy as usize;
                            let cell = ((lx / 10) + (ly / 10)) % 2;
                            let stripe = if lx % 10 < 3 || ly % 10 < 3 { 45 } else { 0 };
                            (if cell == 0 { 180 } else { 85 } + stripe).min(255) as u8
                        }
                    } else {
                        30u8
                    };
                    let idx = (y * w + x) * 4;
                    pixels[idx] = v;
                    pixels[idx + 1] = v;
                    pixels[idx + 2] = v;
                    pixels[idx + 3] = 255;
                }
            }
            Frame::from_rgba(self.width, self.height, pixels).expect("valid rgba frame")
        }
    }

    impl FrameFeeder for SyntheticFeeder {
        fn probe_video(
            &self,
            _path: &str,
            _item_duration: Option<f64>,
            _item_size: Option<(u32, u32)>,
        ) -> Result<ProbedVideo, String> {
            Ok(ProbedVideo {
                width: self.width,
                height: self.height,
                duration: self.duration,
                fps: self.fps,
            })
        }

        fn each_frame(
            &self,
            _path: &str,
            _native: (u32, u32),
            _size: (u32, u32),
            _range: Option<concat_media::ColorRange>,
            times: &[i64],
            see: &mut dyn FnMut(i64, Result<(i64, &Frame), String>) -> bool,
        ) -> Result<(), String> {
            for (idx, &t) in times.iter().enumerate() {
                if idx == 0
                    && let Some(barrier) = &self.barrier
                {
                    barrier.wait();
                }
                let frame = self.frame_at(idx);
                if !see(t, Ok((t, &frame))) {
                    break;
                }
            }
            Ok(())
        }
    }

    fn api_with_project(feeder: SyntheticFeeder) -> (Api, String, String, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let dirs = crate::AppDirs {
            config: dir.path().join("config"),
            data: dir.path().join("data"),
        };
        let mut api = Api::with_dirs(dirs, Arc::new(|_| {}));
        api.mask_tracks = MaskTracks::with_feeder(Arc::new(feeder));
        let _ = api.dispatch(Request::ProjectCreate {
            location: dir.path().to_string_lossy().into_owned(),
            name: "Test".to_owned(),
            video: None,
        });
        let path = dir.path().join("Test").to_string_lossy().into_owned();
        let media_id = match api.dispatch(Request::EditApply {
            path: path.clone(),
            command: Box::new(Command::AddMedia {
                item: NewMedia {
                    path: "fake.mp4".to_owned(),
                    name: "fake.mp4".to_owned(),
                    duration: Some(1.0),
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
                },
            }),
        }) {
            Response::Result(Reply::View(view)) => view.project.media[0].id.clone(),
            Response::Error(err) => panic!("unexpected edit error: {err}"),
            Response::Result(_) => panic!("unexpected edit reply variant"),
        };
        (api, path, media_id, dir)
    }

    fn wait_done(api: &mut Api, job: &str) -> MaskTrackStatus {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match api.dispatch(Request::MaskTrackStatus {
                job: Some(job.to_owned()),
            }) {
                Response::Result(Reply::MaskTrack(status)) => {
                    if status.state != MaskTrackState::Running {
                        return status;
                    }
                }
                Response::Error(err) => panic!("unexpected status error: {err}"),
                Response::Result(_) => panic!("unexpected status reply variant"),
            }
            assert!(Instant::now() < deadline, "mask-track job timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    // spectra-scenario: mask-tracking / Job runs to completion without mutating project
    fn job_completes_without_mutating_project_and_advertises_capability() {
        let (mut api, path, media_id, _dir) = api_with_project(SyntheticFeeder {
            width: 640,
            height: 360,
            duration: 1.0,
            fps: 30.0,
            occlude_from: None,
            barrier: None,
        });
        assert!(
            api.version()
                .capabilities
                .iter()
                .any(|c| c == "mask-tracking")
        );

        let doc_before = api.session(&path).expect("session").project().clone();
        let started = match api.dispatch(Request::MaskTrackStart {
            path: path.clone(),
            media_id,
            seed_rect: MaskRect {
                x0: 60.0,
                y0: 50.0,
                x1: 180.0,
                y1: 130.0,
            },
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            start: Some(0.0),
            end: Some(0.5),
            every: Some(1.0 / 30.0),
            tolerance_px: None,
        }) {
            Response::Result(Reply::MaskTrackStarted(s)) => s,
            Response::Error(err) => panic!("unexpected start error: {err}"),
            Response::Result(_) => panic!("unexpected start reply variant"),
        };
        let status = wait_done(&mut api, &started.job);
        assert_eq!(status.state, MaskTrackState::Finished);
        assert!(status.lost_at.is_none());
        assert_eq!(status.raw_samples, 15);
        assert!(status.simplified_count >= 2 && status.simplified_count <= 4);
        assert_eq!(api.session(&path).expect("session").project(), &doc_before);
    }

    #[test]
    // spectra-scenario: mask-tracking / Concurrent mask-tracking job is refused as busy
    fn concurrent_start_refused_as_busy_and_cancel_stops_job() {
        let barrier = Arc::new(Barrier::new(2));
        let (mut api, path, media_id, _dir) = api_with_project(SyntheticFeeder {
            width: 640,
            height: 360,
            duration: 1.0,
            fps: 30.0,
            occlude_from: None,
            barrier: Some(Arc::clone(&barrier)),
        });
        let started = match api.dispatch(Request::MaskTrackStart {
            path: path.clone(),
            media_id: media_id.clone(),
            seed_rect: MaskRect {
                x0: 60.0,
                y0: 50.0,
                x1: 180.0,
                y1: 130.0,
            },
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            start: Some(0.0),
            end: Some(0.5),
            every: Some(1.0 / 30.0),
            tolerance_px: None,
        }) {
            Response::Result(Reply::MaskTrackStarted(s)) => s,
            Response::Error(err) => panic!("unexpected start error: {err}"),
            Response::Result(_) => panic!("unexpected start reply variant"),
        };

        // Second start while running -> busy
        match api.dispatch(Request::MaskTrackStart {
            path: path.clone(),
            media_id,
            seed_rect: MaskRect {
                x0: 60.0,
                y0: 50.0,
                x1: 180.0,
                y1: 130.0,
            },
            space: MaskSpace::MediaSource,
            unit: MaskUnit::Px,
            start: Some(0.0),
            end: Some(0.5),
            every: Some(1.0 / 30.0),
            tolerance_px: None,
        }) {
            Response::Error(err) => assert_eq!(err.code, ErrorCode::Busy),
            Response::Result(_) => panic!("expected busy error, got ok result"),
        }

        // Cancel and release barrier
        let cancelled = match api.dispatch(Request::MaskTrackCancel {
            job: Some(started.job.clone()),
        }) {
            Response::Result(Reply::MaskTrack(s)) => s,
            Response::Error(err) => panic!("unexpected cancel error: {err}"),
            Response::Result(_) => panic!("unexpected cancel reply variant"),
        };
        assert_eq!(cancelled.state, MaskTrackState::Cancelled);
        barrier.wait();
        api.mask_tracks.finish();
    }

    #[test]
    // spectra-scenario: mask-tracking / Invalid start arguments are refused before creating a job
    fn invalid_start_arguments_refused_naming_field() {
        let (mut api, path, media_id, _dir) = api_with_project(SyntheticFeeder {
            width: 640,
            height: 360,
            duration: 1.0,
            fps: 30.0,
            occlude_from: None,
            barrier: None,
        });
        let valid_rect = MaskRect {
            x0: 60.0,
            y0: 50.0,
            x1: 180.0,
            y1: 130.0,
        };
        let mut check_refusal = |req: Request, expected_field: &str| {
            match api.dispatch(req) {
                Response::Error(err) => assert!(
                    err.message.contains(expected_field),
                    "expected error naming {expected_field:?}, got {:?}",
                    err.message
                ),
                Response::Result(_) => panic!("expected invalid {expected_field} error, got ok"),
            }
            assert!(
                matches!(
                    api.dispatch(Request::MaskTrackStatus { job: None }),
                    Response::Error(err) if err.code == ErrorCode::NotFound
                ),
                "no job should be created after invalid start"
            );
        };

        // 1. Unknown mediaId
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: "missing-media".to_owned(),
                seed_rect: valid_rect,
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: None,
                end: None,
                every: None,
                tolerance_px: None,
            },
            "mediaId",
        );

        // 2. Non-positive box (x0 >= x1)
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: media_id.clone(),
                seed_rect: MaskRect {
                    x0: 100.0,
                    y0: 50.0,
                    x1: 100.0,
                    y1: 130.0,
                },
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: None,
                end: None,
                every: None,
                tolerance_px: None,
            },
            "seedRect",
        );

        // 3. Non-finite coordinates
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: media_id.clone(),
                seed_rect: MaskRect {
                    x0: f64::NAN,
                    y0: 50.0,
                    x1: 180.0,
                    y1: 130.0,
                },
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: None,
                end: None,
                every: None,
                tolerance_px: None,
            },
            "seedRect",
        );

        // 4. start >= end
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: media_id.clone(),
                seed_rect: valid_rect,
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: Some(0.5),
                end: Some(0.5),
                every: None,
                tolerance_px: None,
            },
            "start",
        );

        // 5. end past media duration
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: media_id.clone(),
                seed_rect: valid_rect,
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: Some(0.0),
                end: Some(2.0),
                every: None,
                tolerance_px: None,
            },
            "end",
        );

        // 6. every <= 0
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id: media_id.clone(),
                seed_rect: valid_rect,
                space: MaskSpace::MediaSource,
                unit: MaskUnit::Px,
                start: None,
                end: None,
                every: Some(0.0),
                tolerance_px: None,
            },
            "every",
        );

        // 7. Unsupported space (clip-picture)
        check_refusal(
            Request::MaskTrackStart {
                path: path.clone(),
                media_id,
                seed_rect: valid_rect,
                space: MaskSpace::ClipPicture,
                unit: MaskUnit::Px,
                start: None,
                end: None,
                every: None,
                tolerance_px: None,
            },
            "space",
        );
    }

    #[test]
    fn output_frame_seed_converts_through_contain_fit_on_pillarboxed_media() {
        // 1440x1080 (4:3) media contain-fitted inside 1920x1080 (16:9) output:
        // 240 px letterbox bars on left/right, fitted picture sits at x in [240, 1680).
        let converted_px = output_frame_to_media_source(
            MaskRect {
                x0: 240.0,
                y0: 0.0,
                x1: 600.0,
                y1: 270.0,
            },
            MaskUnit::Px,
            (1440, 1080),
            (1920, 1080),
        )
        .expect("in-picture output-frame px converts");
        assert!((converted_px.x0 - 0.0).abs() < 1e-6);
        assert!((converted_px.y0 - 0.0).abs() < 1e-6);
        assert!((converted_px.x1 - 360.0).abs() < 1e-6);
        assert!((converted_px.y1 - 270.0).abs() < 1e-6);

        let converted_frac = output_frame_to_media_source(
            MaskRect {
                x0: 240.0 / 1920.0,
                y0: 0.0,
                x1: 600.0 / 1920.0,
                y1: 270.0 / 1080.0,
            },
            MaskUnit::Fraction,
            (1440, 1080),
            (1920, 1080),
        )
        .expect("in-picture output-frame fraction converts");
        assert!((converted_frac.x0 - 0.0).abs() < 1e-6);
        assert!((converted_frac.y0 - 0.0).abs() < 1e-6);
        assert!((converted_frac.x1 - 360.0).abs() < 1e-6);
        assert!((converted_frac.y1 - 270.0).abs() < 1e-6);

        // Box wholly inside the left pillarbox bar (0..200) must be refused.
        assert!(
            output_frame_to_media_source(
                MaskRect {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 200.0,
                    y1: 200.0,
                },
                MaskUnit::Px,
                (1440, 1080),
                (1920, 1080),
            )
            .is_err()
        );
    }
}
