// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `ocr.start`, `ocr.status` and `ocr.cancel`: keyword spans to redact,
//! found by on-device OCR over a media item's pictures, as a background
//! job.
//!
//! A whole episode is tens of thousands of samples, minutes of work, so it
//! runs on a thread of its own and is asked after, as a transcription is.
//! The pictures are decoded in memory and read on the CPU here; nothing is
//! written into the project and nothing leaves the machine but the one
//! download of the models.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use concat_core::frame::Frame;
use concat_host::AppDirs;
use concat_host::frames::{self, Source};
use concat_project::model::{ColorRange, MediaKind};
use concat_vision::redact::{Found, Merger, Report, Rule, Seen, Settings, Span};
use serde::Serialize;

use crate::Api;
use crate::message::{ApiError, ErrorCode};

/// The fewest seconds between samples: a little more than a frame at 25 fps.
pub const MIN_EVERY: f64 = 0.04;
/// The most samples one job takes.
pub const MAX_SAMPLES: usize = 1_000_000;
/// Spans in one page of a status.
pub const SPANS_PER_PAGE: usize = 200;

/// What `ocr.start` was asked, beyond the project and the media.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ask {
    pub rules: Vec<Rule>,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub every: Option<f64>,
    pub iou: Option<f64>,
    pub bridge: Option<f64>,
}

/// The job `ocr.start` began.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStarted {
    /// The job's name, for `ocr.status` and `ocr.cancel`.
    pub job: String,
    /// The media item read.
    pub media_id: String,
    /// The first sample's source time.
    pub start: f64,
    /// Where the samples stop.
    pub end: f64,
    /// Seconds between samples.
    pub every: f64,
    /// Samples the job will read.
    pub samples: u32,
}

/// Where a job is.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OcrState {
    /// Downloading the models.
    Fetching,
    /// Reading the samples.
    Running,
    /// Done: `spans` and `report` are there.
    Finished,
    /// Stopped by an error: `error` says what.
    Failed,
    /// Stopped by `ocr.cancel`.
    Cancelled,
}

/// A job's status.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    /// The job.
    pub job: String,
    /// The media item read.
    pub media_id: String,
    /// Where it is.
    pub state: OcrState,
    /// The share of samples read, 0..=1.
    pub done: f64,
    /// Samples read so far.
    pub read: u32,
    /// Samples in all.
    pub samples: u32,
    /// Model bytes received, while fetching.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received: Option<u64>,
    /// Model bytes in all, while fetching.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// Why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Finished: spans in all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// Finished: this page's first span.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<usize>,
    /// Finished: the next page's `from`, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
    /// Finished: one page of spans to redact, by `sourceStart`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spans: Option<Vec<Span>>,
    /// Finished: where a redaction could have been missed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Report>,
}

/// How the recognizer is reached: its models fetched, loaded for rules.
/// The API's own is PP-OCRv5 on the CPU; a test lends a fake one.
pub trait OcrEngine: Send + Sync {
    /// Whether the models are on disk and match their pinned digests.
    /// A corrupt installed file is deleted and refused.
    fn installed(&self, dirs: &AppDirs) -> Result<bool, String>;
    /// Fetches the models that are missing, reporting (received, total).
    fn fetch(
        &self,
        dirs: &AppDirs,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String>;
    /// A reader for `rules`, its scores one per rule in their order.
    fn reader(&self, dirs: &AppDirs, rules: &[Rule]) -> Result<Box<dyn OcrReader>, String>;
}

/// Reads one picture at a time.
pub trait OcrReader {
    /// The text boxes on `frame` with their scores.
    fn read(&mut self, frame: &Frame) -> Result<Vec<Seen>, String>;
    /// Boxes recognized, and boxes carried over from the picture before.
    fn counts(&self) -> (u64, u64);
}

/// PP-OCRv5 mobile, from `<data>/ocr-models`.
pub struct Paddle;

impl Paddle {
    fn dir(dirs: &AppDirs) -> PathBuf {
        concat_vision::ocr::models_dir(&dirs.data)
    }
}

impl OcrEngine for Paddle {
    fn installed(&self, dirs: &AppDirs) -> Result<bool, String> {
        let dir = Paddle::dir(dirs);
        for file in &concat_vision::ocr::OCR_FILES {
            let target = dir.join(file.file);
            if !std::fs::metadata(&target).is_ok_and(|meta| meta.len() == file.bytes) {
                return Ok(false);
            }
            if let Err(error) = concat_host::models::verify(&target, file.sha256) {
                let _ = std::fs::remove_file(&target);
                return Err(format!("{}: {error}", file.file));
            }
        }
        Ok(true)
    }

    fn fetch(
        &self,
        dirs: &AppDirs,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String> {
        fetch_into(&Paddle::dir(dirs), cancel, progress)
    }

    fn reader(&self, dirs: &AppDirs, rules: &[Rule]) -> Result<Box<dyn OcrReader>, String> {
        Ok(Box::new(concat_vision::ocr::Reader::open(
            &Paddle::dir(dirs),
            rules,
        )?))
    }
}

impl OcrReader for concat_vision::ocr::Reader {
    fn read(&mut self, frame: &Frame) -> Result<Vec<Seen>, String> {
        concat_vision::ocr::Reader::read(self, frame)
    }

    fn counts(&self) -> (u64, u64) {
        concat_vision::ocr::Reader::counts(self)
    }
}

/// Fetches every missing file of [`concat_vision::ocr::OCR_FILES`] into
/// `dir`, each checked against its digest before it is renamed into
/// place; a file that fails its check is deleted.
fn fetch_into(
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), String> {
    concat_vision::runtime::ready()?;
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    let files = &concat_vision::ocr::OCR_FILES;
    let total: u64 = files.iter().map(|file| file.bytes).sum();
    let mut before = 0;
    for file in files {
        let target = dir.join(file.file);
        if std::fs::metadata(&target).is_ok_and(|meta| meta.len() == file.bytes) {
            if let Err(error) = concat_host::models::verify(&target, file.sha256) {
                let _ = std::fs::remove_file(&target);
                return Err(format!("{}: {error}", file.file));
            }
            before += file.bytes;
            progress(before, total);
            continue;
        }
        let partial = dir.join(format!("{}.part", file.file));
        let fetched = concat_host::models::fetch(
            file.file,
            file.upstream,
            &partial,
            file.bytes,
            file.sha256,
            cancel,
            "the OCR model download was cancelled",
            &mut |received, _| progress(before + received, total),
        );
        if let Err(error) = fetched {
            if !cancel.load(Ordering::SeqCst) {
                let _ = std::fs::remove_file(&partial);
            }
            return Err(format!("{}: {error}", file.file));
        }
        std::fs::rename(&partial, &target)
            .map_err(|error| format!("could not finish {}: {error}", target.display()))?;
        before += file.bytes;
    }
    Ok(())
}

struct Job {
    started: OcrStarted,
    state: OcrState,
    read: u32,
    received: Option<(u64, u64)>,
    error: Option<String>,
    found: Option<Found>,
    cancel: Arc<AtomicBool>,
}

/// The API's OCR: the engine and the last job.
pub(crate) struct Ocrs {
    engine: Arc<dyn OcrEngine>,
    job: Arc<Mutex<Option<Job>>>,
    started: u64,
    thread: Option<JoinHandle<()>>,
}

impl Default for Ocrs {
    fn default() -> Ocrs {
        Ocrs {
            engine: Arc::new(Paddle),
            job: Arc::new(Mutex::new(None)),
            started: 0,
            thread: None,
        }
    }
}

impl Ocrs {
    fn running(&self) -> Option<String> {
        let job = self.job.lock().ok()?;
        job.as_ref()
            .filter(|job| matches!(job.state, OcrState::Fetching | OcrState::Running))
            .map(|job| job.started.job.clone())
    }

    /// Waits for the last job's thread to end; the server's way out.
    pub(crate) fn finish(&mut self) {
        if let Some(job) = self.job.lock().ok().as_ref().and_then(|job| job.as_ref()) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn update(job: &Mutex<Option<Job>>, change: impl FnOnce(&mut Job)) {
    if let Ok(mut held) = job.lock()
        && let Some(job) = held.as_mut()
    {
        change(job);
    }
}

impl Api {
    /// Lends the API another recognizer: how a test runs a job without the
    /// models.
    #[cfg(test)]
    pub(crate) fn provide_ocr_engine(&mut self, engine: Arc<dyn OcrEngine>) {
        self.ocrs.engine = engine;
    }

    /// [`crate::Request::OcrStart`]. Checked in the order a caller would
    /// put things right, busy last.
    pub(crate) fn ocr_start(
        &mut self,
        path: &str,
        media_id: &str,
        ask: Ask,
    ) -> Result<OcrStarted, ApiError> {
        let project = self.session(path)?.project();
        let item = project.media_by_id(media_id).ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("no media {media_id:?} in this project's bin"),
            )
        })?;
        if item.kind != MediaKind::Video {
            return Err(ApiError::invalid(format!(
                "media {media_id:?} is not a video: OCR reads a video's pictures"
            )));
        }
        if ask.rules.is_empty() {
            return Err(ApiError::invalid(
                "rules is empty: give one or more rules, each with an id and keywords",
            ));
        }
        for rule in &ask.rules {
            rule.check().map_err(ApiError::invalid)?;
        }
        if let Some(twice) = ask
            .rules
            .iter()
            .enumerate()
            .find(|(index, rule)| ask.rules[..*index].iter().any(|other| other.id == rule.id))
        {
            return Err(ApiError::invalid(format!(
                "two rules are named {:?}: give each its own id",
                twice.1.id
            )));
        }
        let every = ask.every.unwrap_or(0.5);
        if !(every.is_finite() && every >= MIN_EVERY) {
            return Err(ApiError::invalid(format!(
                "every is {every}: the seconds between samples, {MIN_EVERY} or more"
            )));
        }
        let iou = ask.iou.unwrap_or(0.3);
        if !(iou > 0.0 && iou <= 1.0) {
            return Err(ApiError::invalid(format!(
                "iou is {iou}: the overlap a match needs to join a span, above 0 and at most 1"
            )));
        }
        let bridge = ask.bridge.unwrap_or(concat_vision::redact::DEFAULT_BRIDGE);
        if !(bridge.is_finite() && bridge >= 0.0) {
            return Err(ApiError::invalid(format!(
                "bridge is {bridge}: the most seconds between two matches of one span, 0 or more"
            )));
        }
        let failed = |why: String| ApiError::failed(format!("media {media_id:?}: {why}"));
        let info = concat_media::probe(&item.path)
            .map_err(|error| failed(concat_host::media::describe(error)))?;
        let video = info
            .require_video()
            .map_err(|error| failed(concat_host::media::describe(error)))?;
        let length = info
            .duration
            .map(|duration| duration.as_f64())
            .or(item.duration)
            .ok_or_else(|| ApiError::invalid(format!("the length of {} is unknown", item.path)))?;
        let start = ask.start.unwrap_or(0.0);
        let end = ask.end.unwrap_or(length);
        if !(start.is_finite() && start >= 0.0) {
            return Err(ApiError::invalid(format!(
                "start is {start}: a source time is a number of seconds, 0 or more"
            )));
        }
        if !(end.is_finite() && end <= length + 1e-6) {
            return Err(ApiError::invalid(format!(
                "end is {end}: past the media's end at {length} s"
            )));
        }
        if start >= end {
            return Err(ApiError::invalid(format!(
                "start {start} is not before end {end}: the samples are taken from start up to end"
            )));
        }
        let times: Vec<i64> = (0..)
            .map(|k: u64| frames::micros(start + k as f64 * every))
            .take_while(|&time| (time as f64) < end * 1e6 - 0.5)
            .take(MAX_SAMPLES + 1)
            .collect();
        if times.len() > MAX_SAMPLES {
            return Err(ApiError::invalid(format!(
                "every {every} s from {start} to {end} s is over the {MAX_SAMPLES} samples one job takes: take a longer every or a shorter span"
            )));
        }
        let native = (video.width, video.height);
        let size = (
            item.width.unwrap_or(native.0),
            item.height.unwrap_or(native.1),
        );
        let range = item.color_range.map(|range| match range {
            ColorRange::Limited => concat_media::ColorRange::Limited,
            ColorRange::Full => concat_media::ColorRange::Full,
        });
        let media_path = item.path.clone();
        if let Some(running) = self.ocrs.running() {
            return Err(ApiError::new(
                ErrorCode::Busy,
                format!(
                    "OCR job {running} is still running: wait for it to end, or cancel it, then start again"
                ),
            ));
        }
        if let Some(thread) = self.ocrs.thread.take() {
            let _ = thread.join();
        }
        let job = format!("o{}", self.ocrs.started + 1);
        let started = OcrStarted {
            job: job.clone(),
            media_id: media_id.to_owned(),
            start,
            end,
            every,
            samples: times.len() as u32,
        };
        let engine = Arc::clone(&self.ocrs.engine);
        let installed = engine.installed(&self.dirs);
        let cancel = Arc::new(AtomicBool::new(false));
        let (state, error, installed) = match installed {
            Ok(installed) => (
                if installed {
                    OcrState::Running
                } else {
                    OcrState::Fetching
                },
                None,
                installed,
            ),
            Err(error) => (OcrState::Failed, Some(error), false),
        };
        let failed = error.is_some();
        *self
            .ocrs
            .job
            .lock()
            .map_err(|_| ApiError::failed("the OCR record is broken"))? = Some(Job {
            started: started.clone(),
            state,
            read: 0,
            received: None,
            error,
            found: None,
            cancel: Arc::clone(&cancel),
        });
        if failed {
            self.ocrs.started += 1;
            return Ok(started);
        }
        let work = Work {
            engine,
            dirs: self.dirs.clone(),
            record: Arc::clone(&self.ocrs.job),
            cancel,
            fetch: !installed,
            path: media_path,
            native,
            size,
            range,
            times,
            rules: ask.rules,
            settings: Settings {
                every,
                start,
                end,
                iou,
                bridge,
                frame: size,
            },
        };
        let spawned = std::thread::Builder::new()
            .name(format!("concat ocr {job}"))
            .spawn(move || work.run());
        match spawned {
            Ok(thread) => {
                self.ocrs.started += 1;
                self.ocrs.thread = Some(thread);
                Ok(started)
            }
            Err(error) => {
                if let Ok(mut held) = self.ocrs.job.lock() {
                    *held = None;
                }
                Err(ApiError::failed(format!(
                    "could not start the OCR job's thread: {error}"
                )))
            }
        }
    }

    /// [`crate::Request::OcrStatus`].
    pub(crate) fn ocr_status(
        &mut self,
        job: Option<&str>,
        from: Option<usize>,
    ) -> Result<OcrStatus, ApiError> {
        let held = self
            .ocrs
            .job
            .lock()
            .map_err(|_| ApiError::failed("the OCR record is broken"))?;
        let current = held
            .as_ref()
            .filter(|current| job.is_none_or(|job| current.started.job == job))
            .ok_or_else(|| {
                ApiError::new(
                    ErrorCode::NotFound,
                    match job {
                        Some(job) => {
                            format!("no OCR job {job:?}: only the last one started is kept")
                        }
                        None => "no OCR job has been started".to_owned(),
                    },
                )
            })?;
        let samples = current.started.samples;
        let mut status = OcrStatus {
            job: current.started.job.clone(),
            media_id: current.started.media_id.clone(),
            state: current.state,
            done: if samples == 0 {
                1.0
            } else {
                f64::from(current.read) / f64::from(samples)
            },
            read: current.read,
            samples,
            received: None,
            total: None,
            error: current.error.clone(),
            count: None,
            from: None,
            next: None,
            spans: None,
            report: None,
        };
        if current.state == OcrState::Fetching
            && let Some((received, total)) = current.received
        {
            status.received = Some(received);
            status.total = Some(total);
        }
        if let Some(found) = &current.found {
            let from = from.unwrap_or(0);
            let count = found.spans.len();
            let end = (from + SPANS_PER_PAGE).min(count);
            status.count = Some(count);
            status.from = Some(from);
            status.next = (end < count).then_some(end);
            status.spans = Some(found.spans.get(from..end).unwrap_or_default().to_vec());
            status.report = Some(found.report.clone());
        }
        Ok(status)
    }

    /// [`crate::Request::OcrCancel`].
    pub(crate) fn ocr_cancel(&mut self, job: Option<&str>) -> Result<OcrStatus, ApiError> {
        {
            let held = self
                .ocrs
                .job
                .lock()
                .map_err(|_| ApiError::failed("the OCR record is broken"))?;
            if let Some(current) = held
                .as_ref()
                .filter(|current| job.is_none_or(|job| current.started.job == job))
            {
                current.cancel.store(true, Ordering::SeqCst);
            }
        }
        self.ocr_status(job, None)
    }
}

/// One job's thread.
struct Work {
    engine: Arc<dyn OcrEngine>,
    dirs: AppDirs,
    record: Arc<Mutex<Option<Job>>>,
    cancel: Arc<AtomicBool>,
    fetch: bool,
    path: String,
    native: (u32, u32),
    size: (u32, u32),
    range: Option<concat_media::ColorRange>,
    times: Vec<i64>,
    rules: Vec<Rule>,
    settings: Settings,
}

impl Work {
    fn run(self) {
        let outcome = self.read();
        let cancelled = self.cancel.load(Ordering::SeqCst);
        update(&self.record, |job| match outcome {
            _ if cancelled => job.state = OcrState::Cancelled,
            Ok(found) => {
                job.state = OcrState::Finished;
                job.found = Some(found);
            }
            Err(error) => {
                job.state = OcrState::Failed;
                job.error = Some(error);
            }
        });
    }

    fn read(&self) -> Result<Found, String> {
        if self.fetch {
            let record = Arc::clone(&self.record);
            self.engine
                .fetch(&self.dirs, &self.cancel, &mut |received, total| {
                    update(&record, |job| job.received = Some((received, total)));
                })?;
            update(&self.record, |job| job.state = OcrState::Running);
        }
        if self.cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_owned());
        }
        let mut reader = self.engine.reader(&self.dirs, &self.rules)?;
        let mut merger = Merger::new(self.rules.clone(), self.settings);
        let source = Source {
            path: &self.path,
            native: self.native,
            size: self.size,
            range: self.range,
        };
        let mut read = 0u32;
        let mut failure = None;
        frames::each(&source, &self.times, &mut |time, picture| {
            if self.cancel.load(Ordering::SeqCst) {
                return false;
            }
            let seen = match picture {
                Ok((_, frame)) => match reader.read(frame) {
                    Ok(seen) => Some(seen),
                    Err(error) => {
                        failure = Some(error);
                        return false;
                    }
                },
                Err(_) => None,
            };
            merger.push(frames::seconds(time), seen);
            read += 1;
            if read % 16 == 0 || read as usize == self.times.len() {
                update(&self.record, |job| job.read = read);
            }
            true
        })?;
        if let Some(error) = failure {
            return Err(error);
        }
        update(&self.record, |job| job.read = read);
        let (recognized, reused) = reader.counts();
        Ok(merger.finish(recognized, reused))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Reply, Request, Response};
    use concat_vision::redact::MaskRect;
    use std::time::{Duration, Instant};

    /// Sees one box at a fixed place on every picture whose top-left
    /// pixel is bright, scoring it 0.9 for the first rule.
    struct Bright {
        fetched: Arc<AtomicBool>,
        installed: bool,
        slow: bool,
    }

    struct BrightReader {
        rules: usize,
        slow: bool,
        read: u64,
    }

    impl OcrEngine for Bright {
        fn installed(&self, _: &AppDirs) -> Result<bool, String> {
            Ok(self.installed)
        }
        fn fetch(
            &self,
            _: &AppDirs,
            _: &AtomicBool,
            progress: &mut dyn FnMut(u64, u64),
        ) -> Result<(), String> {
            progress(10, 20);
            self.fetched.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn reader(&self, _: &AppDirs, rules: &[Rule]) -> Result<Box<dyn OcrReader>, String> {
            Ok(Box::new(BrightReader {
                rules: concat_vision::redact::anchors(rules).len(),
                slow: self.slow,
                read: 0,
            }))
        }
    }

    impl OcrReader for BrightReader {
        fn read(&mut self, frame: &Frame) -> Result<Vec<Seen>, String> {
            if self.slow {
                std::thread::sleep(Duration::from_millis(30));
            }
            self.read += 1;
            let bright = frame.pixel(0, 0).is_some_and(|p| p[0] > 128);
            let mut scores = vec![0.0; self.rules];
            if bright {
                scores[0] = 0.9;
            }
            Ok(vec![Seen {
                rect: MaskRect {
                    x0: 4.0,
                    y0: 4.0,
                    x1: 20.0,
                    y1: 10.0,
                },
                scores,
            }])
        }
        fn counts(&self) -> (u64, u64) {
            (self.read, 0)
        }
    }

    fn rules() -> serde_json::Value {
        serde_json::json!([{"id": "r", "keywords": ["已釘選"]}])
    }

    struct Bench {
        api: Api,
        _scratch: tempfile::TempDir,
        path: String,
        media_id: String,
    }

    /// An API with one project open whose bin holds three seconds of 64 by
    /// 32 video at 30 a second, bright for its first half.
    fn bench() -> Bench {
        use concat_core::time::FrameRate;
        use concat_media::{EncodeOptions, Encoder, FrameSink};
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = crate::AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        let mut api = Api::with_dirs(dirs, Arc::new(|_| {}));
        let footage = scratch.path().join("footage.mp4");
        let mut encoder = Encoder::create(
            &footage,
            64,
            32,
            FrameRate::THIRTY,
            &EncodeOptions::default(),
        )
        .expect("encodes");
        for index in 0..90u32 {
            let mut frame = Frame::black(64, 32);
            frame.fill(if index < 45 {
                [240, 240, 240, 255]
            } else {
                [10, 10, 10, 255]
            });
            encoder.write_frame(&frame).expect("writes");
        }
        encoder.finish().expect("finishes");
        let ok = |response: Response| match response {
            Response::Result(reply) => reply,
            Response::Error(error) => panic!("refused: {error}"),
        };
        ok(api.dispatch(Request::ProjectCreate {
            location: scratch.path().to_string_lossy().into_owned(),
            name: "Cut".to_owned(),
            video: None,
        }));
        let path = scratch.path().join("Cut").to_string_lossy().into_owned();
        let Reply::View(view) = ok(api.dispatch(Request::MediaImport {
            path: path.clone(),
            file: footage.to_string_lossy().into_owned(),
        })) else {
            panic!("not a view");
        };
        let media_id = view.project.media[0].id.clone();
        Bench {
            api,
            _scratch: scratch,
            path,
            media_id,
        }
    }

    fn document(bench: &mut Bench) -> serde_json::Value {
        match bench.api.dispatch(Request::ProjectDocument {
            path: bench.path.clone(),
        }) {
            Response::Result(reply) => serde_json::to_value(reply).expect("json"),
            Response::Error(error) => panic!("{error}"),
        }
    }

    fn wait(api: &mut Api, job: &str) -> OcrStatus {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            let status = api.ocr_status(Some(job), None).expect("a status");
            if !matches!(status.state, OcrState::Fetching | OcrState::Running)
                || Instant::now() > until
            {
                return status;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn start(
        bench: &mut Bench,
        media: Option<&str>,
        extra: serde_json::Value,
    ) -> Result<OcrStarted, ApiError> {
        let media = media.unwrap_or(&bench.media_id).to_owned();
        let mut params = serde_json::json!({"method": "ocr.start", "path": bench.path, "mediaId": media, "rules": rules()});
        if let serde_json::Value::Object(extra) = extra {
            for (key, value) in extra {
                params[key] = value;
            }
        }
        let request: Request =
            serde_json::from_value(params).map_err(|error| ApiError::invalid(error.to_string()))?;
        match bench.api.dispatch(request) {
            Response::Result(Reply::OcrStarted(started)) => Ok(started),
            Response::Result(_) => panic!("not a start"),
            Response::Error(error) => Err(error),
        }
    }

    #[test]
    fn a_job_runs_to_the_end_and_changes_no_project() {
        let mut bench = bench();
        let fetched = Arc::new(AtomicBool::new(false));
        bench.api.provide_ocr_engine(Arc::new(Bright {
            fetched: Arc::clone(&fetched),
            installed: false,
            slow: false,
        }));
        let before = document(&mut bench);
        let could_undo = bench.api.session(&bench.path).unwrap().can_undo();
        let could_redo = bench.api.session(&bench.path).unwrap().can_redo();
        let started = start(&mut bench, None, serde_json::json!({"every": 0.5})).expect("starts");
        assert_eq!(started.samples, 6);
        let status = wait(&mut bench.api, &started.job);
        assert_eq!(status.state, OcrState::Finished, "{status:?}");
        assert!(
            fetched.load(Ordering::SeqCst),
            "missing models are fetched first"
        );
        assert_eq!(status.read, started.samples);
        assert_eq!(status.done, 1.0);
        let report = status.report.clone().expect("a report");
        assert_eq!(report.samples, started.samples);
        let spans = status.spans.expect("spans");
        assert_eq!(
            spans.len(),
            1,
            "the bright first half is one span: {spans:?}"
        );
        assert_eq!(
            (spans[0].source_start, spans[0].source_end),
            (0.0, 1.5),
            "with no hold by default it ends a sample after the last match, though the box stays on the dark half"
        );
        assert_eq!(spans[0].hits, 3);
        assert!(spans[0].held.is_empty(), "{spans:?}");
        assert_eq!(document(&mut bench), before, "the document is unchanged");
        let session = bench.api.session(&bench.path).unwrap();
        assert_eq!(
            (session.can_undo(), session.can_redo()),
            (could_undo, could_redo),
            "the undo history is unchanged"
        );
    }

    #[test]
    fn only_one_job_runs_and_a_cancel_stops_it() {
        let mut bench = bench();
        bench.api.provide_ocr_engine(Arc::new(Bright {
            fetched: Arc::new(AtomicBool::new(false)),
            installed: true,
            slow: true,
        }));
        let first = start(&mut bench, None, serde_json::json!({"every": 0.04})).expect("starts");
        let busy = start(&mut bench, None, serde_json::json!({})).expect_err("busy");
        assert_eq!(busy.code, ErrorCode::Busy, "{busy:?}");
        bench.api.ocr_cancel(Some(&first.job)).expect("cancels");
        assert_eq!(wait(&mut bench.api, &first.job).state, OcrState::Cancelled);
        let second = start(&mut bench, None, serde_json::json!({})).expect("a new one starts");
        assert_ne!(second.job, first.job);
        let unknown = bench
            .api
            .ocr_status(Some("o99"), None)
            .expect_err("unknown");
        assert_eq!(unknown.code, ErrorCode::NotFound);
        bench.api.ocrs.finish();
    }

    #[test]
    fn spans_come_in_pages() {
        let found = Found {
            spans: (0..450)
                .map(|n| Span {
                    id: format!("s{}", n + 1),
                    rule: "r".into(),
                    source_start: f64::from(n),
                    source_end: f64::from(n) + 0.5,
                    rect: MaskRect {
                        x0: 0.0,
                        y0: 0.0,
                        x1: 1.0,
                        y1: 1.0,
                    },
                    hits: 1,
                    samples: 1,
                    min_score: 0.9,
                    mean_score: 0.9,
                    bridged: Vec::new(),
                    held: Vec::new(),
                    persisted: Vec::new(),
                })
                .collect(),
            report: Merger::new(
                Vec::new(),
                Settings {
                    every: 0.5,
                    start: 0.0,
                    end: 1.0,
                    iou: 0.3,
                    bridge: 2.0,
                    frame: (2, 2),
                },
            )
            .finish(0, 0)
            .report,
        };
        let mut bench = bench();
        let api = &mut bench.api;
        *api.ocrs.job.lock().unwrap() = Some(Job {
            started: OcrStarted {
                job: "o1".into(),
                media_id: "m".into(),
                start: 0.0,
                end: 1.0,
                every: 0.5,
                samples: 2,
            },
            state: OcrState::Finished,
            read: 2,
            received: None,
            error: None,
            found: Some(found),
            cancel: Arc::new(AtomicBool::new(false)),
        });
        let pages: Vec<(usize, Option<usize>)> = [None, Some(200), Some(400)]
            .into_iter()
            .map(|from| {
                let status = api.ocr_status(None, from).unwrap();
                (status.spans.unwrap().len(), status.next)
            })
            .collect();
        assert_eq!(pages, vec![(200, Some(200)), (200, Some(400)), (50, None)]);
    }

    #[test]
    fn ocr_refusals() {
        let mut bench = bench();
        bench.api.provide_ocr_engine(Arc::new(Bright {
            fetched: Arc::new(AtomicBool::new(false)),
            installed: true,
            slow: false,
        }));
        let refused = |bench: &mut Bench, media: Option<&str>, extra: serde_json::Value| {
            start(bench, media, extra).expect_err("refused")
        };
        let cases = [
            (serde_json::json!({"rules": []}), "rules is empty"),
            (
                serde_json::json!({"rules": [{"id": "r", "keywords": []}]}),
                "no keywords",
            ),
            (
                serde_json::json!({"rules": [{"id": "r", "keywords": ["已"]}]}),
                "shorter than two",
            ),
            (
                serde_json::json!({"rules": [{"id": "r", "keywords": ["已釘選"]}, {"id": "r", "keywords": ["搜尋"]}]}),
                "two rules are named",
            ),
            (serde_json::json!({"every": 0.01}), "every is 0.01"),
            (
                serde_json::json!({"start": 2.0, "end": 2.0}),
                "is not before end",
            ),
            (serde_json::json!({"end": 1.0e6}), "past the media's end"),
            (serde_json::json!({"iou": 0.0}), "iou is 0"),
            (serde_json::json!({"bridge": -1.0}), "bridge is -1"),
        ];
        for (extra, words) in cases {
            let error = refused(&mut bench, None, extra.clone());
            assert!(error.message.contains(words), "{extra}: {}", error.message);
        }
        let missing = refused(&mut bench, Some("m404"), serde_json::json!({}));
        assert_eq!(missing.code, ErrorCode::NotFound);
        assert!(
            bench.api.ocr_status(None, None).is_err(),
            "no job was created"
        );
    }

    #[test]
    fn an_installed_model_that_fails_its_digest_is_deleted() {
        let mut bench = bench();
        let first = &concat_vision::ocr::OCR_FILES[0];
        let dir = Paddle::dir(&bench.api.dirs);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join(first.file);
        let file = std::fs::File::create(&target).unwrap();
        file.set_len(first.bytes).unwrap();

        let error = Paddle.installed(&bench.api.dirs).expect_err("refused");
        assert!(
            error.contains(first.file) && error.contains("sha256"),
            "{error}"
        );
        assert!(!target.exists());

        let file = std::fs::File::create(&target).unwrap();
        file.set_len(first.bytes).unwrap();
        let started = start(&mut bench, None, serde_json::json!({})).expect("a failed job starts");
        let status = bench.api.ocr_status(Some(&started.job), None).unwrap();
        assert_eq!(status.state, OcrState::Failed);
        assert!(
            status
                .error
                .is_some_and(|error| error.contains(first.file) && error.contains("sha256"))
        );
        assert!(!target.exists());
    }

    #[test]
    fn a_download_that_fails_its_digest_is_deleted() {
        let scratch = tempfile::tempdir().expect("scratch");
        let wrong = scratch.path().join("wrong.onnx");
        std::fs::write(&wrong, b"not the detector").unwrap();
        let first = &concat_vision::ocr::OCR_FILES[0];
        concat_host::models::supply(first.file, wrong);
        let dir = scratch.path().join("ocr-models");
        let error = fetch_into(&dir, &AtomicBool::new(false), &mut |_, _| {}).expect_err("refused");
        assert!(error.contains(first.file), "{error}");
        assert!(
            !dir.join(first.file).exists() && !dir.join(format!("{}.part", first.file)).exists()
        );
    }
}
