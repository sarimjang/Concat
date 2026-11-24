// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Transcription: the speech of a media item as text, timed in seconds of
//! that media, for a caller that cannot use the window's captions panel.
//!
//! The API has no transcriber of its own. Whisper, its models and their
//! downloads belong to `concat-speech`, which would bring whisper.cpp and
//! the speech synthesiser into every program serving the API - the
//! command line, the bare MCP server - and into this crate's tests. The
//! program that has them lends the API a [`Transcription`] through
//! [`Api::provide_transcription`]; an API without one lists no
//! `transcription` in its version and refuses every `transcription.*`
//! method.
//!
//! A transcription is a job. `transcription.start` checks the request,
//! answers with the job's name and runs it on a thread of its own, so the
//! thread serving the API - and a cancel sent to it - never waits on
//! whisper. The jobs are kept in a record shared with that thread and with
//! the API's [`Stopper`](crate::Stopper): the one running, if any, and the
//! last four to end. Not the export jobs' book, whose jobs write a file
//! and report through events; a transcription reports only when asked.
//!
//! How a job ended is read from its own stop flag, never from the words
//! of an error: with the flag up the job was cancelled, whatever the
//! transcriber said; otherwise an error is a failure.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use concat_host::AppDirs;
use concat_project::model::MediaItem;
use serde::{Deserialize, Serialize};

use crate::Api;
use crate::message::{
    ApiError, ErrorCode, SourceSegment, TranscriptionModels, TranscriptionStarted,
    TranscriptionState, TranscriptionStatus,
};

/// The model a start uses when it names none: whisper large-v3-turbo,
/// quantised to eight bits.
pub const DEFAULT_MODEL: &str = "large-v3-turbo-q8_0";

/// The most text one page of a transcript holds, in UTF-8 bytes; a page
/// holds one segment at least, however long. With [`PAGE_SEGMENTS`] it
/// keeps a page whole when it reaches an agent: an hour of Chinese
/// speech, measured, came in segments of 17 bytes of text on average in
/// places, whose times and field names outweighed their words, and a
/// page of 8,000 bytes of text ran to 465 segments and 33 KB of JSON.
pub const PAGE_BYTES: usize = 4_000;

/// The most segments one page of a transcript holds.
pub const PAGE_SEGMENTS: usize = 100;

/// How many ended jobs are remembered, the oldest forgotten first.
const ENDED_KEPT: usize = 4;

/// What an API without a transcriber answers every `transcription.*`
/// with.
const CANNOT: &str = "this Concat cannot transcribe: the program serving its API has no transcriber (the Concat app's window and `concat --mcp headless` have one)";

/// A transcriber lent to the API by the program that embeds it: whisper
/// and its models, in the `concat` program.
///
/// Its methods are called from a job's thread, from the thread serving
/// the API, and from a thread stopping a server, so a transcriber is
/// shared, never owned by one of them. Its errors are sentences for a
/// person; how a job ended is not read from them.
pub trait Transcription: Send + Sync {
    /// Admit before reading model status or queuing work. The opaque guard lives
    /// through fetch and inference, including queueing and error paths.
    fn admit(&self, _dirs: &AppDirs) -> Result<Box<dyn Send>, String> {
        Ok(Box::new(()))
    }

    /// Every model of the transcription table, in its order, each with
    /// whether its complete file is on disk.
    fn models(&self, dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String>;

    /// Whether `code` is one of whisper's language codes ("en", "zh",
    /// ...).
    fn knows_language(&self, code: &str) -> bool;

    /// Downloads `model` and checks it, blocking until it is installed or
    /// the download has failed. `progress` is told the bytes received so
    /// far and the size in bytes, when known.
    fn fetch(
        &self,
        dirs: &AppDirs,
        model: &str,
        progress: Box<dyn FnMut(u64, Option<u64>) + Send>,
    ) -> Result<(), String>;

    /// Asks the download [`Transcription::fetch`] started to stop. With
    /// none under way, it does nothing.
    fn cancel_fetch(&self);

    /// Transcribes what `order` names, blocking for the whole run.
    /// `progress` is told each stage as it begins, and while working how
    /// far along it is. The segments are timed from the window's start.
    fn transcribe(
        &self,
        dirs: &AppDirs,
        order: &TranscriptionOrder,
        progress: Box<dyn FnMut(TranscriptionStage) + Send>,
    ) -> Result<Vec<TranscriptSegment>, String>;

    /// Asks the running transcription to stop at its next check. With none
    /// running, it does nothing.
    fn cancel(&self);
}

/// One model of the transcription table.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionModel {
    /// The id a start names it by, such as "base.en".
    pub id: String,
    /// What a person is shown.
    pub label: String,
    /// Its download's size in bytes.
    pub bytes: u64,
    /// Whether it understands English only.
    pub english_only: bool,
    /// Whether its complete file is on disk; a download cut short is not.
    pub installed: bool,
}

/// What one job transcribes: a start's request, checked, with every
/// default filled in.
#[derive(Clone, PartialEq, Debug)]
pub struct TranscriptionOrder {
    /// The media's file.
    pub file: String,
    /// Which of the file's audio streams, by its index in the file; the
    /// file's first when `None`.
    pub audio_stream: Option<u32>,
    /// Where the window begins, in seconds into the file.
    pub source_start: f64,
    /// How long the window is, in seconds; above 0.
    pub duration: f64,
    /// The model's id, one of the table's.
    pub model: String,
    /// "auto" to let whisper detect the language over the speech in the
    /// window, otherwise whisper's code for it; "en" for a model that
    /// hears English only.
    pub language: String,
}

/// What a running transcription is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TranscriptionStage {
    /// Reading the window's sound in.
    Reading,
    /// Loading the model.
    Loading,
    /// Transcribing.
    Working {
        /// How much of the window is behind it, `0..=1`.
        done: f64,
    },
}

/// One segment as the transcriber times it: seconds from the window's
/// start.
#[derive(Clone, PartialEq, Debug)]
pub struct TranscriptSegment {
    /// When it begins.
    pub start: f64,
    /// When it ends.
    pub end: f64,
    /// What was said.
    pub text: String,
}

impl Api {
    /// Lends this API a transcriber. From then on it serves the
    /// `transcription.*` methods and lists `transcription` in its
    /// version; without one it refuses them, as a program built without
    /// whisper must.
    pub fn provide_transcription(&mut self, service: Arc<dyn Transcription>) {
        self.transcriptions.service = Some(service);
        self.add_capability("transcription");
    }

    /// [`crate::Request::TranscriptionModels`].
    pub(crate) fn transcription_models(&mut self) -> Result<TranscriptionModels, ApiError> {
        let service = self.transcriptions.service()?;
        Ok(TranscriptionModels {
            models: service.models(&self.dirs).map_err(ApiError::failed)?,
            default_model: DEFAULT_MODEL.to_owned(),
        })
    }

    /// [`crate::Request::TranscriptionStart`]. Checked in the order a
    /// caller would put things right - the project, the media, what is
    /// asked of it - and busy last, so a start refused as busy is one that
    /// would run once the job before it has ended.
    pub(crate) fn transcription_start(
        &mut self,
        path: &str,
        media_id: &str,
        ask: Ask,
    ) -> Result<TranscriptionStarted, ApiError> {
        let service = self.transcriptions.service()?;
        self.transcriptions.reap();
        let media = self
            .session(path)?
            .project()
            .media
            .iter()
            .find(|media| media.id == media_id)
            .cloned()
            .ok_or_else(|| {
                ApiError::new(
                    ErrorCode::NotFound,
                    format!("no media {media_id:?} in this project's bin"),
                )
            })?;
        if !Path::new(&media.path).is_file() {
            return Err(ApiError::new(
                ErrorCode::NotFound,
                format!("media {media_id}'s file is missing: {}", media.path),
            ));
        }
        let admission = service.admit(&self.dirs).map_err(ApiError::failed)?;
        let models = service.models(&self.dirs).map_err(ApiError::failed)?;
        let (order, installed) = order(&media, ask, &models, |code| service.knows_language(code))?;
        self.transcriptions
            .begin(service, &self.dirs, media_id, order, installed, admission)
    }

    /// [`crate::Request::TranscriptionStatus`].
    pub(crate) fn transcription_status(
        &mut self,
        job: Option<&str>,
        from: Option<u32>,
    ) -> Result<TranscriptionStatus, ApiError> {
        self.transcriptions.service()?;
        self.transcriptions.reap();
        self.transcriptions.record.status(job, from.unwrap_or(0))
    }

    /// [`crate::Request::TranscriptionCancel`].
    pub(crate) fn transcription_cancel(
        &mut self,
        job: Option<&str>,
    ) -> Result<TranscriptionStatus, ApiError> {
        self.transcriptions.service()?;
        self.transcriptions.reap();
        self.transcriptions.record.cancel(job)
    }
}

/// What a start asked for, before it is checked.
pub(crate) struct Ask {
    pub(crate) audio_stream: Option<u32>,
    pub(crate) source_start: Option<f64>,
    pub(crate) duration: Option<f64>,
    pub(crate) model: Option<String>,
    pub(crate) language: Option<String>,
}

/// The order `ask` makes of `media`, every default filled in, and whether
/// its model is installed; or the first thing wrong with it, as the
/// start's refusal: the sound, the stream, the window, the model, then the
/// language.
fn order(
    media: &MediaItem,
    ask: Ask,
    models: &[TranscriptionModel],
    knows: impl Fn(&str) -> bool,
) -> Result<(TranscriptionOrder, bool), ApiError> {
    if !media.has_audio {
        return Err(ApiError::invalid(format!(
            "media {} has no sound to transcribe",
            media.id
        )));
    }
    if let Some(stream) = ask.audio_stream
        && !media.audio_tracks.iter().any(|track| track.index == stream)
    {
        let streams: Vec<String> = media
            .audio_tracks
            .iter()
            .map(|track| track.index.to_string())
            .collect();
        return Err(ApiError::invalid(if streams.is_empty() {
            format!(
                "media {} lists no audio tracks to choose from: leave audioStream out to hear its first",
                media.id
            )
        } else {
            format!(
                "audioStream {stream} is not one of media {}'s audio tracks, whose streams are {}",
                media.id,
                streams.join(", ")
            )
        }));
    }
    let source_start = ask.source_start.unwrap_or(0.0);
    if !source_start.is_finite() || source_start < 0.0 {
        return Err(ApiError::invalid(format!(
            "sourceStart {source_start} is not a time in the media: give seconds from 0"
        )));
    }
    if let Some(length) = media.duration
        && source_start >= length
    {
        return Err(ApiError::invalid(format!(
            "sourceStart {source_start} is not before the media's end at {length} s"
        )));
    }
    let duration = match (ask.duration, media.duration) {
        (Some(duration), _) if !duration.is_finite() || duration <= 0.0 => {
            return Err(ApiError::invalid(format!(
                "duration {duration} is not a length of time: give seconds above 0"
            )));
        }
        (Some(duration), Some(length)) => duration.min(length - source_start),
        (Some(duration), None) => duration,
        (None, Some(length)) => length - source_start,
        (None, None) => {
            return Err(ApiError::invalid(format!(
                "media {}'s length is unknown: give a duration",
                media.id
            )));
        }
    };
    let id = ask.model.unwrap_or_else(|| DEFAULT_MODEL.to_owned());
    let Some(model) = models.iter().find(|model| model.id == id) else {
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        return Err(ApiError::invalid(format!(
            "there is no transcription model {id:?}; the models are {}",
            ids.join(", ")
        )));
    };
    let language = match ask.language.as_deref() {
        None | Some("auto") if model.english_only => "en",
        None | Some("auto") => "auto",
        Some(code) if !knows(code) => {
            return Err(ApiError::invalid(format!(
                "{code:?} is not a language whisper knows: give its code, such as \"en\" or \"zh\", or \"auto\""
            )));
        }
        Some(code) if model.english_only && code != "en" => {
            return Err(ApiError::invalid(format!(
                "{} hears English only: ask for \"en\", or use a model whose id has no \".en\"",
                model.id
            )));
        }
        Some(code) => code,
    };
    Ok((
        TranscriptionOrder {
            file: media.path.clone(),
            audio_stream: ask.audio_stream,
            source_start,
            duration,
            model: model.id.clone(),
            language: language.to_owned(),
        },
        model.installed,
    ))
}

/// The API's side of transcription: the transcriber lent to it, the
/// jobs, and the thread of the one that ran last.
#[derive(Default)]
pub(crate) struct Transcriptions {
    service: Option<Arc<dyn Transcription>>,
    record: Arc<Record>,
    /// How many jobs have been started, for the next one's name.
    started: u64,
    thread: Option<JoinHandle<()>>,
}

impl Transcriptions {
    /// What a [`Stopper`](crate::Stopper) stops the running job through.
    pub(crate) fn record(&self) -> Arc<Record> {
        Arc::clone(&self.record)
    }

    /// The transcriber, or why there is none.
    fn service(&self) -> Result<Arc<dyn Transcription>, ApiError> {
        self.service.clone().ok_or_else(|| ApiError::failed(CANNOT))
    }

    /// Lets go of the last job's thread once it has ended.
    fn reap(&mut self) {
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            self.finish();
        }
    }

    /// Waits for the last job's thread to end; a job whose thread ended
    /// without writing how - a panic, where panics unwind - has failed. A
    /// server calls this as it stops, after cancelling the job, so the
    /// transcriber, and the model it loaded, are let go before the process
    /// ends.
    pub(crate) fn finish(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.record.abandon();
    }

    /// Starts the job `order` describes, on a thread of its own, unless
    /// one is running.
    fn begin(
        &mut self,
        service: Arc<dyn Transcription>,
        dirs: &AppDirs,
        media_id: &str,
        order: TranscriptionOrder,
        installed: bool,
        admission: Box<dyn Send>,
    ) -> Result<TranscriptionStarted, ApiError> {
        if let Some(running) = self.record.running() {
            return Err(ApiError::new(
                ErrorCode::Busy,
                format!(
                    "transcription {running} is still running: wait for it to end, or cancel it, then start again"
                ),
            ));
        }
        // The last job has written how it ended; its thread is all but
        // gone, and with it the last hold on the transcriber but ours.
        self.finish();
        let job = format!("t{}", self.started + 1);
        let started = TranscriptionStarted {
            job: job.clone(),
            media_id: media_id.to_owned(),
            source_start: order.source_start,
            duration: order.duration,
            model: order.model.clone(),
            language: order.language.clone(),
        };
        let flag = Arc::new(AtomicBool::new(false));
        // Recorded before the thread runs, so a status asked the moment
        // the reply arrives finds the job.
        self.record.open(Job {
            started: started.clone(),
            state: if installed {
                State::Running(TranscriptionStage::Reading)
            } else {
                State::Fetching {
                    received: 0,
                    total: None,
                }
            },
            stop: Some(Stop {
                flag: Arc::clone(&flag),
                service: Arc::clone(&service),
            }),
        });
        let work = Work {
            _admission: admission,
            service,
            dirs: dirs.clone(),
            job: job.clone(),
            order,
            fetch: !installed,
            flag,
            record: Arc::clone(&self.record),
        };
        let spawned = std::thread::Builder::new()
            .name(format!("concat transcription {job}"))
            .spawn(move || work.run());
        match spawned {
            Ok(thread) => {
                self.started += 1;
                self.thread = Some(thread);
                Ok(started)
            }
            Err(error) => {
                self.record.forget(&job);
                Err(ApiError::failed(format!(
                    "could not start the transcription's thread: {error}"
                )))
            }
        }
    }
}

/// One job's thread: the model fetched when it is missing, then the
/// transcription, then how the job ended, written last.
struct Work {
    _admission: Box<dyn Send>,
    service: Arc<dyn Transcription>,
    dirs: AppDirs,
    job: String,
    order: TranscriptionOrder,
    fetch: bool,
    flag: Arc<AtomicBool>,
    record: Arc<Record>,
}

impl Work {
    fn run(self) {
        let outcome = self.transcribe();
        // The flag decides, not the words of an error: whisper stopped
        // mid-run says it failed. Up, the job was cancelled, even when the
        // transcriber got to the end before it looked.
        let state = if self.flag.load(Ordering::SeqCst) {
            State::Cancelled
        } else {
            match outcome {
                Ok(segments) => State::Finished(in_source_time(segments, self.order.source_start)),
                Err(error) => State::Failed(error),
            }
        };
        self.record.end(&self.job, state);
    }

    fn transcribe(&self) -> Result<Vec<TranscriptSegment>, String> {
        // The callbacks hold the transcriber and the record weakly; this
        // job holds both for as long as they can be called. whisper-rs
        // 0.16 never frees the progress callback a run hands it, so a
        // strong hold there kept the transcriber, and the model it loaded,
        // after the API was gone - and on a Mac whisper aborts the exit of
        // a process with a model still loaded.
        if self.fetch {
            let progress = {
                let record = Arc::downgrade(&self.record);
                let job = self.job.clone();
                let flag = Arc::clone(&self.flag);
                let service = Arc::downgrade(&self.service);
                Box::new(move |received: u64, total: Option<u64>| {
                    // A cancel sent before the download took its slot
                    // found nothing to stop; now there is something.
                    if flag.load(Ordering::SeqCst)
                        && let Some(service) = service.upgrade()
                    {
                        service.cancel_fetch();
                    }
                    if let Some(record) = record.upgrade() {
                        record.update(&job, State::Fetching { received, total });
                    }
                })
            };
            self.service
                .fetch(&self.dirs, &self.order.model, progress)?;
            self.record
                .update(&self.job, State::Running(TranscriptionStage::Reading));
        }
        if self.flag.load(Ordering::SeqCst) {
            // Read as cancelled by `run`, which looks at the flag first.
            return Err("cancelled before it began".to_owned());
        }
        let progress = {
            let record = Arc::downgrade(&self.record);
            let job = self.job.clone();
            let flag = Arc::clone(&self.flag);
            let service = Arc::downgrade(&self.service);
            Box::new(move |stage: TranscriptionStage| {
                // A transcriber takes a fresh stop flag as it begins, so a
                // cancel sent between the check above and that moment was
                // lost; its first word comes after, and is answered here.
                if flag.load(Ordering::SeqCst)
                    && let Some(service) = service.upgrade()
                {
                    service.cancel();
                }
                if let Some(record) = record.upgrade() {
                    record.update(&job, State::Running(stage));
                }
            })
        };
        self.service.transcribe(&self.dirs, &self.order, progress)
    }
}

/// Segments timed from a window that begins `start` seconds into the
/// media, in the media's own seconds to the millisecond. One with no
/// words, one that is a bracketed stage direction such as
/// "[BLANK_AUDIO]", and one that rounding leaves no longer than nothing
/// are left out, as the captions panel leaves them out.
fn in_source_time(segments: Vec<TranscriptSegment>, start: f64) -> Vec<SourceSegment> {
    segments
        .into_iter()
        .filter_map(|segment| {
            let text = segment.text.trim();
            let direction = text.starts_with('[') && text.ends_with(']');
            let source_start = thousandths(start + segment.start);
            let source_end = thousandths(start + segment.end);
            let timed =
                source_start.is_finite() && source_end.is_finite() && source_end > source_start;
            (!text.is_empty() && !direction && timed).then(|| SourceSegment {
                source_start,
                source_end,
                text: text.to_owned(),
            })
        })
        .collect()
}

/// `value` to three decimals: seconds to the millisecond.
fn thousandths(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// The page of `segments` that begins at `from`: as many as keep it within
/// [`PAGE_SEGMENTS`] segments and [`PAGE_BYTES`] of text, one at least,
/// and where the next page begins when any are left. From past the end,
/// an empty page.
fn page(segments: &[SourceSegment], from: u32) -> (Vec<SourceSegment>, Option<usize>) {
    let from = usize::try_from(from)
        .unwrap_or(usize::MAX)
        .min(segments.len());
    let mut end = from;
    let mut bytes = 0;
    for segment in &segments[from..] {
        bytes += segment.text.len();
        if end > from && (bytes > PAGE_BYTES || end - from == PAGE_SEGMENTS) {
            break;
        }
        end += 1;
    }
    let next = (end < segments.len()).then_some(end);
    (segments[from..end].to_vec(), next)
}

/// An index or a count, as the wire carries it.
fn wire(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The jobs one API remembers, in the order they started: the one that
/// runs, if any, always the last, and the last few to end. Shared with the
/// running job's thread, which writes its progress and its end here, and
/// with the API's stopper.
///
/// Its lock is never held across a call into the transcriber: a job's
/// progress comes from inside one, and takes this lock.
#[derive(Default)]
pub(crate) struct Record {
    jobs: Mutex<VecDeque<Job>>,
}

/// One job, as the record keeps it.
struct Job {
    started: TranscriptionStarted,
    state: State,
    /// What stops it, while it runs: its flag, and the transcriber it runs
    /// on. Let go as it ends, so a record that outlives the API - in a
    /// stopper a server keeps - holds no transcriber, and no model, on.
    stop: Option<Stop>,
}

struct Stop {
    flag: Arc<AtomicBool>,
    service: Arc<dyn Transcription>,
}

/// Where a job is, as the record keeps it.
enum State {
    Fetching { received: u64, total: Option<u64> },
    Running(TranscriptionStage),
    Finished(Vec<SourceSegment>),
    Failed(String),
    Cancelled,
}

/// A stop to pull on a job's transcriber, outside the record's lock.
struct Halt {
    service: Arc<dyn Transcription>,
    fetching: bool,
}

impl Halt {
    fn pull(self) {
        if self.fetching {
            self.service.cancel_fetch();
        } else {
            self.service.cancel();
        }
    }
}

impl Job {
    fn running(&self) -> bool {
        self.stop.is_some()
    }

    /// Raises the job's flag, while it runs, and says which of its
    /// transcriber's stops to pull: the download's while it fetches, the
    /// run's otherwise.
    fn halt(&self) -> Option<Halt> {
        let stop = self.stop.as_ref()?;
        stop.flag.store(true, Ordering::SeqCst);
        Some(Halt {
            service: Arc::clone(&stop.service),
            fetching: matches!(self.state, State::Fetching { .. }),
        })
    }

    /// The job as status reports it, with the page of segments from
    /// `from` once it has finished.
    fn status(&self, from: u32) -> TranscriptionStatus {
        let started = &self.started;
        let mut status = TranscriptionStatus {
            job: started.job.clone(),
            state: TranscriptionState::Running,
            media_id: started.media_id.clone(),
            source_start: started.source_start,
            duration: started.duration,
            model: started.model.clone(),
            language: started.language.clone(),
            received: None,
            total: None,
            stage: None,
            done: None,
            segments: None,
            count: None,
            next: None,
            error: None,
        };
        match &self.state {
            State::Fetching { received, total } => {
                status.state = TranscriptionState::Fetching;
                status.received = Some(*received);
                status.total = *total;
            }
            State::Running(stage) => {
                let (name, done) = match *stage {
                    TranscriptionStage::Reading => ("reading", 0.0),
                    TranscriptionStage::Loading => ("loading", 0.0),
                    TranscriptionStage::Working { done } => ("working", done),
                };
                let done = if done.is_finite() {
                    done.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                status.stage = Some(name.to_owned());
                status.done = Some(thousandths(done));
            }
            State::Finished(segments) => {
                let (page, next) = page(segments, from);
                status.state = TranscriptionState::Finished;
                status.segments = Some(page);
                status.count = Some(wire(segments.len()));
                status.next = next.map(wire);
            }
            State::Failed(error) => {
                status.state = TranscriptionState::Failed;
                status.error = Some(ApiError::failed(error.clone()));
            }
            State::Cancelled => status.state = TranscriptionState::Cancelled,
        }
        status
    }
}

/// The job `name` names, or the one started last when it names none.
fn find<'a>(jobs: &'a VecDeque<Job>, name: Option<&str>) -> Result<&'a Job, ApiError> {
    match name {
        Some(name) => jobs
            .iter()
            .find(|job| job.started.job == name)
            .ok_or_else(|| {
                ApiError::new(
                    ErrorCode::NotFound,
                    format!("no transcription {name}: it never ran here, or ended long ago"),
                )
            }),
        None => jobs
            .back()
            .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "no transcription has been started")),
    }
}

impl Record {
    fn jobs(&self) -> MutexGuard<'_, VecDeque<Job>> {
        self.jobs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The running job's name, if one runs.
    fn running(&self) -> Option<String> {
        self.jobs()
            .iter()
            .find(|job| job.running())
            .map(|job| job.started.job.clone())
    }

    fn open(&self, job: Job) {
        self.jobs().push_back(job);
    }

    fn forget(&self, name: &str) {
        self.jobs().retain(|job| job.started.job != name);
    }

    /// A running job's progress; nothing once it has ended.
    fn update(&self, name: &str, state: State) {
        if let Some(job) = self
            .jobs()
            .iter_mut()
            .find(|job| job.started.job == name && job.running())
        {
            job.state = state;
        }
    }

    /// How a job ended, written once, under the lock a cancel takes to see
    /// whether it has ended.
    fn end(&self, name: &str, state: State) {
        let mut jobs = self.jobs();
        if let Some(job) = jobs
            .iter_mut()
            .find(|job| job.started.job == name && job.running())
        {
            job.state = state;
            job.stop = None;
        }
        forget_the_oldest(&mut jobs);
    }

    /// Fails a job whose thread is gone without writing how it ended.
    fn abandon(&self) {
        let mut jobs = self.jobs();
        for job in jobs.iter_mut().filter(|job| job.running()) {
            job.state = State::Failed("the transcription stopped without saying how".to_owned());
            job.stop = None;
        }
        forget_the_oldest(&mut jobs);
    }

    fn status(&self, name: Option<&str>, from: u32) -> Result<TranscriptionStatus, ApiError> {
        Ok(find(&self.jobs(), name)?.status(from))
    }

    /// Stops a job as [`crate::Request::TranscriptionCancel`] does, and
    /// says how it stands; an ended one is left as it was.
    fn cancel(&self, name: Option<&str>) -> Result<TranscriptionStatus, ApiError> {
        let (status, halt) = {
            let jobs = self.jobs();
            let job = find(&jobs, name)?;
            (job.status(0), job.halt())
        };
        if let Some(halt) = halt {
            halt.pull();
        }
        Ok(status)
    }

    /// Stops the running job, as a cancel does; how many ran, 0 or 1.
    pub(crate) fn cancel_running(&self) -> usize {
        let halt = self.jobs().iter().find_map(Job::halt);
        match halt {
            Some(halt) => {
                halt.pull();
                1
            }
            None => 0,
        }
    }
}

/// Forgets the oldest ended jobs past the [`ENDED_KEPT`] most recent.
fn forget_the_oldest(jobs: &mut VecDeque<Job>) {
    while jobs.iter().filter(|job| !job.running()).count() > ENDED_KEPT {
        match jobs.iter().position(|job| !job.running()) {
            Some(oldest) => {
                jobs.remove(oldest);
            }
            None => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Request, Response};
    use serde_json::{Value, json};
    use std::sync::Condvar;
    use std::time::{Duration, Instant};

    /// How long a test waits for a job to get somewhere before it fails.
    const PATIENCE: Duration = Duration::from_secs(5);
    /// How long the fake holds a download or a run before it gives up on
    /// the test that held it.
    const HOLD_AT_MOST: Duration = Duration::from_secs(30);

    /// The transcription table as `concat-speech` has it: each id, and
    /// whether it hears English only.
    const TABLE: [(&str, bool); 8] = [
        ("tiny.en", true),
        ("tiny", false),
        ("base.en", true),
        ("base", false),
        ("small.en", true),
        ("small", false),
        ("large-v3", false),
        ("large-v3-turbo-q8_0", false),
    ];

    /// A transcriber that does what its test says: it holds a download or
    /// a run until let go or cancelled, answers as scripted, and keeps a
    /// log of what it was asked.
    struct Fake {
        script: Mutex<Script>,
        turn: Condvar,
    }

    struct Script {
        /// Whether every model is on disk.
        installed: bool,
        /// A download waits while this is up, unless cancelled.
        hold_fetch: bool,
        /// A run waits while this is up, unless cancelled.
        hold: bool,
        /// A run waits while this is up before it takes its slot: the
        /// moment between a job calling the transcriber and the
        /// transcriber making its own stop flag.
        before_slot: bool,
        /// How many runs have been asked for, counted as they come in.
        entered: usize,
        /// The transcriber's own stop flag, lowered as a download or a run
        /// takes its slot.
        cancelled: bool,
        /// Whether a download or a run that ends well keeps the progress
        /// callback it was handed, never dropping it, as whisper-rs 0.16
        /// keeps a run's.
        keeps_progress: bool,
        fetch_fails: Option<String>,
        fails: Option<String>,
        segments: Vec<TranscriptSegment>,
        orders: Vec<TranscriptionOrder>,
        log: Vec<String>,
    }

    impl Fake {
        fn new(installed: bool) -> Arc<Fake> {
            Arc::new(Fake {
                script: Mutex::new(Script {
                    installed,
                    hold_fetch: false,
                    hold: false,
                    before_slot: false,
                    entered: 0,
                    cancelled: false,
                    keeps_progress: false,
                    fetch_fails: None,
                    fails: None,
                    segments: vec![segment(1.0, 2.5, "Hello there.")],
                    orders: Vec::new(),
                    log: Vec::new(),
                }),
                turn: Condvar::new(),
            })
        }

        fn script(&self) -> MutexGuard<'_, Script> {
            self.script.lock().expect("the script")
        }

        /// Changes the script, and wakes whatever waits on it.
        fn set(&self, change: impl FnOnce(&mut Script)) {
            change(&mut self.script());
            self.turn.notify_all();
        }

        fn log(&self) -> Vec<String> {
            self.script().log.clone()
        }

        /// Takes the slot as a transcriber does, with a stop flag of its
        /// own, lowered.
        fn take_slot(&self, what: String) {
            let mut script = self.script();
            script.cancelled = false;
            script.log.push(what);
        }

        /// Waits while `held` says so; with `cancelled`, a cancel ends the
        /// wait with that error.
        fn wait(
            &self,
            held: impl Fn(&Script) -> bool,
            cancelled: Option<&str>,
        ) -> Result<(), String> {
            let deadline = Instant::now() + HOLD_AT_MOST;
            let mut script = self.script();
            loop {
                if let Some(why) = cancelled
                    && script.cancelled
                {
                    return Err(why.to_owned());
                }
                if !held(&script) {
                    return Ok(());
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err("the test held the fake too long".to_owned());
                }
                script = self.turn.wait_timeout(script, left).expect("the script").0;
            }
        }

        fn stop(&self, what: &str) {
            self.set(|script| {
                script.cancelled = true;
                script.log.push(what.to_owned());
            });
        }
    }

    impl Transcription for Fake {
        fn models(&self, _dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
            let installed = self.script().installed;
            Ok(TABLE
                .iter()
                .map(|(id, english_only)| TranscriptionModel {
                    id: (*id).to_owned(),
                    label: format!("Whisper {id}"),
                    bytes: 1024,
                    english_only: *english_only,
                    installed,
                })
                .collect())
        }

        fn knows_language(&self, code: &str) -> bool {
            matches!(code, "en" | "zh" | "ja")
        }

        fn fetch(
            &self,
            _dirs: &AppDirs,
            model: &str,
            mut progress: Box<dyn FnMut(u64, Option<u64>) + Send>,
        ) -> Result<(), String> {
            self.take_slot(format!("fetch {model}"));
            progress(512, Some(1024));
            self.wait(|script| script.hold_fetch, Some("download cancelled"))?;
            if let Some(why) = self.script().fetch_fails.clone() {
                return Err(why);
            }
            progress(1024, Some(1024));
            self.script().installed = true;
            if self.script().keeps_progress {
                std::mem::forget(progress);
            }
            Ok(())
        }

        fn cancel_fetch(&self) {
            self.stop("cancel fetch");
        }

        fn transcribe(
            &self,
            _dirs: &AppDirs,
            order: &TranscriptionOrder,
            mut progress: Box<dyn FnMut(TranscriptionStage) + Send>,
        ) -> Result<Vec<TranscriptSegment>, String> {
            self.set(|script| script.entered += 1);
            self.wait(|script| script.before_slot, None)?;
            self.take_slot(format!("transcribe {}", order.model));
            self.script().orders.push(order.clone());
            progress(TranscriptionStage::Reading);
            progress(TranscriptionStage::Working { done: 0.25 });
            self.wait(|script| script.hold, Some("transcription cancelled"))?;
            progress(TranscriptionStage::Working { done: 1.0 });
            if self.script().keeps_progress {
                std::mem::forget(progress);
            }
            let script = self.script();
            match &script.fails {
                Some(why) => Err(why.clone()),
                None => Ok(script.segments.clone()),
            }
        }

        fn cancel(&self) {
            self.stop("cancel");
        }
    }

    #[test]
    fn admission_guard_covers_queue_and_worker_failure_paths() {
        struct Guard(Arc<AtomicBool>);
        impl Drop for Guard {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        struct Probe(Arc<AtomicBool>, bool);
        impl Transcription for Probe {
            fn models(&self, _: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
                Ok(vec![])
            }
            fn knows_language(&self, _: &str) -> bool {
                true
            }
            fn fetch(
                &self,
                _: &AppDirs,
                _: &str,
                _: Box<dyn FnMut(u64, Option<u64>) + Send>,
            ) -> Result<(), String> {
                assert!(self.0.load(Ordering::SeqCst));
                if self.1 {
                    Err("fetch failed".into())
                } else {
                    Ok(())
                }
            }
            fn cancel_fetch(&self) {}
            fn transcribe(
                &self,
                _: &AppDirs,
                _: &TranscriptionOrder,
                _: Box<dyn FnMut(TranscriptionStage) + Send>,
            ) -> Result<Vec<TranscriptSegment>, String> {
                assert!(self.0.load(Ordering::SeqCst));
                Err("run failed".into())
            }
            fn cancel(&self) {}
        }
        for fetch_fails in [false, true] {
            let live = Arc::new(AtomicBool::new(true));
            let scratch = tempfile::tempdir().unwrap();
            let dirs = AppDirs::under(scratch.path());
            let service = Arc::new(Probe(live.clone(), fetch_fails));
            // Implementers which do not override admission retain compatibility.
            drop(service.admit(&dirs).unwrap());
            let work = Work {
                _admission: Box::new(Guard(live.clone())),
                service,
                dirs,
                job: "test".into(),
                order: TranscriptionOrder {
                    file: "test".into(),
                    audio_stream: None,
                    source_start: 0.0,
                    duration: 1.0,
                    model: "tiny".into(),
                    language: "en".into(),
                },
                fetch: true,
                flag: Arc::new(AtomicBool::new(false)),
                record: Arc::default(),
            };
            let (start, wait) = std::sync::mpsc::channel();
            let worker = std::thread::spawn(move || {
                wait.recv().unwrap();
                work.run();
            });
            assert!(
                live.load(Ordering::SeqCst),
                "queued work must retain admission"
            );
            start.send(()).unwrap();
            worker.join().unwrap();
            assert!(
                !live.load(Ordering::SeqCst),
                "failure must release admission"
            );
        }
    }

    fn segment(start: f64, end: f64, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            start,
            end,
            text: text.to_owned(),
        }
    }

    /// An API over a scratch folder that goes away with the test.
    fn bare() -> (Api, tempfile::TempDir) {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        (Api::with_dirs(dirs, Arc::new(|_| {})), scratch)
    }

    /// An API lent `fake`, with a project open holding these media:
    /// "m1", thirty seconds of video whose sound is in streams 1 and 2;
    /// "m2", a still; "m3", a video without sound; "m4", a recording of
    /// unknown length that lists no tracks; and "m5", whose file is gone.
    fn studio(fake: &Arc<Fake>) -> (Api, String, tempfile::TempDir) {
        let (mut api, scratch) = bare();
        api.provide_transcription(fake.clone());
        let location = scratch.path().to_string_lossy().into_owned();
        call(
            &mut api,
            json!({ "method": "project.create", "location": location, "name": "Cut" }),
        )
        .expect("a project");
        let path = scratch.path().join("Cut").to_string_lossy().into_owned();
        let media = [
            (
                "talk.mp4",
                "video",
                Some(30.0),
                true,
                json!([{ "index": 1 }, { "index": 2 }]),
            ),
            ("still.png", "image", None, false, json!([])),
            ("silent.mp4", "video", Some(10.0), false, json!([])),
            ("stream.mp4", "video", None, true, json!([])),
            ("gone.mp4", "video", Some(5.0), true, json!([])),
        ];
        for (name, kind, duration, sound, tracks) in media {
            let file = scratch.path().join(name);
            if name != "gone.mp4" {
                std::fs::write(&file, b"not really a video").expect("a file");
            }
            call(
                &mut api,
                json!({ "method": "edit.apply", "path": path, "command": { "op": "addMedia", "item": {
                    "path": file.to_string_lossy(), "name": name, "duration": duration, "kind": kind,
                    "hasAudio": sound, "audioTracks": tracks,
                } } }),
            )
            .expect("media");
        }
        (api, path, scratch)
    }

    /// One request, as a caller on the wire sends it; the reply as the
    /// caller reads it.
    fn call(api: &mut Api, request: Value) -> Result<Value, ApiError> {
        let request: Request = serde_json::from_value(request).expect("a request");
        match api.dispatch(request) {
            Response::Result(reply) => Ok(serde_json::to_value(reply).expect("JSON")),
            Response::Error(error) => Err(error),
        }
    }

    /// `transcription.start` of "m1" in `path`, with `asked` besides.
    fn start(api: &mut Api, path: &str, asked: Value) -> Result<TranscriptionStarted, ApiError> {
        let mut request = json!({ "method": "transcription.start", "path": path, "mediaId": "m1" });
        if let (Some(request), Some(asked)) = (request.as_object_mut(), asked.as_object()) {
            request.extend(asked.clone());
        }
        call(api, request).map(|reply| serde_json::from_value(reply).expect("a start"))
    }

    fn status(
        api: &mut Api,
        job: Option<&str>,
        from: u32,
    ) -> Result<TranscriptionStatus, ApiError> {
        call(
            api,
            json!({ "method": "transcription.status", "job": job, "from": from }),
        )
        .map(|reply| serde_json::from_value(reply).expect("a status"))
    }

    fn cancel(api: &mut Api, job: Option<&str>) -> Result<TranscriptionStatus, ApiError> {
        call(api, json!({ "method": "transcription.cancel", "job": job }))
            .map(|reply| serde_json::from_value(reply).expect("a status"))
    }

    /// The job's status once `ready` holds of it; a failed test if it
    /// does not within [`PATIENCE`].
    fn until(
        api: &mut Api,
        job: &str,
        ready: impl Fn(&TranscriptionStatus) -> bool,
    ) -> TranscriptionStatus {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let now = status(api, Some(job), 0).expect("a status");
            if ready(&now) {
                return now;
            }
            assert!(Instant::now() < deadline, "the job is still {now:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn ended(status: &TranscriptionStatus) -> bool {
        status.state.ended()
    }

    #[test]
    fn without_a_transcriber_it_cannot_transcribe() {
        let (mut api, _scratch) = bare();
        assert!(
            !api.version()
                .capabilities
                .iter()
                .any(|name| name == "transcription"),
            "nothing to serve it with"
        );
        for request in [
            json!({ "method": "transcription.models" }),
            json!({ "method": "transcription.start", "path": "/nowhere", "mediaId": "m1" }),
            json!({ "method": "transcription.status" }),
            json!({ "method": "transcription.cancel", "job": "t1" }),
        ] {
            let error = call(&mut api, request.clone()).expect_err("refused");
            assert_eq!(error.code, ErrorCode::Failed, "{request}");
            assert!(error.message.contains("cannot transcribe"), "{error}");
        }
    }

    #[test]
    fn a_lent_transcriber_is_named_in_the_version() {
        let (mut api, _scratch) = bare();
        let fake = Fake::new(true);
        api.provide_transcription(fake.clone());
        api.provide_transcription(fake);
        let served = serde_json::to_value(api.version()).expect("JSON");
        let named = served["capabilities"]
            .as_array()
            .expect("a list")
            .iter()
            .filter(|name| *name == "transcription")
            .count();
        assert_eq!(named, 1, "listed once: {served}");
    }

    #[test]
    fn the_models_are_listed_in_table_order_with_the_default() {
        let fake = Fake::new(false);
        let (mut api, _path, _scratch) = studio(&fake);
        let listed = call(&mut api, json!({ "method": "transcription.models" })).expect("models");
        let models = listed["models"].as_array().expect("a list");
        let ids: Vec<&str> = models
            .iter()
            .map(|model| model["id"].as_str().expect("an id"))
            .collect();
        assert_eq!(ids, TABLE.map(|(id, _)| id));
        assert!(models.iter().all(|model| model["installed"] == false));
        assert_eq!(
            models[0],
            json!({ "id": "tiny.en", "label": "Whisper tiny.en", "bytes": 1024, "englishOnly": true, "installed": false })
        );
        assert_eq!(listed["default"], DEFAULT_MODEL);
    }

    #[test]
    fn a_start_answers_at_once_and_a_second_one_is_busy() {
        let fake = Fake::new(true);
        fake.set(|script| script.hold = true);
        let (mut api, path, _scratch) = studio(&fake);
        let started = start(&mut api, &path, json!({})).expect("started");
        assert_eq!(started.job, "t1");
        let now = status(&mut api, Some("t1"), 0).expect("a status");
        assert_eq!(now.state, TranscriptionState::Running, "{now:?}");

        let busy = start(&mut api, &path, json!({})).expect_err("one at a time");
        assert_eq!(busy.code, ErrorCode::Busy, "{busy}");
        assert!(busy.message.contains("t1"), "{busy}");
        let still = status(&mut api, Some("t1"), 0).expect("t1");
        assert_eq!(still.state, TranscriptionState::Running, "t1 goes on");

        fake.set(|script| script.hold = false);
        assert_eq!(
            until(&mut api, "t1", ended).state,
            TranscriptionState::Finished
        );
        let next = start(&mut api, &path, json!({})).expect("the slot is free again");
        assert_eq!(next.job, "t2");
        until(&mut api, "t2", ended);
        api.finish();
    }

    #[test]
    fn a_start_is_refused_for_what_cannot_be_transcribed() {
        let fake = Fake::new(true);
        let (mut api, path, _scratch) = studio(&fake);
        let refusals = [
            (
                json!({ "path": "/nowhere/Cut" }),
                ErrorCode::NotOpen,
                "not open",
            ),
            (json!({ "mediaId": "m9" }), ErrorCode::NotFound, "m9"),
            (
                json!({ "mediaId": "m5" }),
                ErrorCode::NotFound,
                "file is missing",
            ),
            (json!({ "mediaId": "m2" }), ErrorCode::Invalid, "no sound"),
            (json!({ "mediaId": "m3" }), ErrorCode::Invalid, "no sound"),
            (
                json!({ "audioStream": 0 }),
                ErrorCode::Invalid,
                "streams are 1, 2",
            ),
            (
                json!({ "mediaId": "m4", "audioStream": 1 }),
                ErrorCode::Invalid,
                "lists no audio tracks",
            ),
            (
                json!({ "sourceStart": -1 }),
                ErrorCode::Invalid,
                "sourceStart",
            ),
            (
                json!({ "sourceStart": 30 }),
                ErrorCode::Invalid,
                "before the media's end",
            ),
            (json!({ "duration": 0 }), ErrorCode::Invalid, "duration"),
            (json!({ "duration": -5 }), ErrorCode::Invalid, "duration"),
            (
                json!({ "mediaId": "m4" }),
                ErrorCode::Invalid,
                "length is unknown",
            ),
            (
                json!({ "model": "large-v2" }),
                ErrorCode::Invalid,
                "tiny.en, tiny, base.en, base, small.en, small, large-v3, large-v3-turbo-q8_0",
            ),
            (
                json!({ "language": "klingon" }),
                ErrorCode::Invalid,
                "not a language",
            ),
            (
                json!({ "language": "" }),
                ErrorCode::Invalid,
                "not a language",
            ),
            (
                json!({ "model": "base.en", "language": "zh" }),
                ErrorCode::Invalid,
                "English only",
            ),
        ];
        for (asked, code, says) in refusals {
            let error = start(&mut api, &path, asked.clone()).expect_err("refused");
            assert_eq!(error.code, code, "{asked}: {error}");
            assert!(error.message.contains(says), "{asked}: {error}");
        }
        let none = status(&mut api, None, 0).expect_err("nothing started");
        assert_eq!(none.code, ErrorCode::NotFound);
        assert!(fake.log().is_empty(), "never asked: {:?}", fake.log());
    }

    #[test]
    fn defaults_fill_in_the_model_the_language_and_the_window() {
        let fake = Fake::new(true);
        let (mut api, path, scratch) = studio(&fake);
        let plain = start(&mut api, &path, json!({})).expect("started");
        assert_eq!(
            (plain.model.as_str(), plain.language.as_str()),
            (DEFAULT_MODEL, "auto")
        );
        assert_eq!(
            (plain.media_id.as_str(), plain.source_start, plain.duration),
            ("m1", 0.0, 30.0),
            "the whole media"
        );
        until(&mut api, "t1", ended);

        let english = start(&mut api, &path, json!({ "model": "small.en" })).expect("started");
        assert_eq!(
            english.language, "en",
            "an English-only model hears English"
        );
        until(&mut api, "t2", ended);
        let asked_auto = start(
            &mut api,
            &path,
            json!({ "model": "tiny.en", "language": "auto" }),
        )
        .expect("started");
        assert_eq!(asked_auto.language, "en");
        until(&mut api, "t3", ended);

        let cut = start(
            &mut api,
            &path,
            json!({ "model": "small", "language": "zh", "sourceStart": 20, "duration": 100, "audioStream": 2 }),
        )
        .expect("started");
        assert_eq!(
            (cut.source_start, cut.duration, cut.language.as_str()),
            (20.0, 10.0, "zh"),
            "cut at the media's end"
        );
        until(&mut api, "t4", ended);

        let file = scratch
            .path()
            .join("talk.mp4")
            .to_string_lossy()
            .into_owned();
        let order = |model: &str, language: &str| TranscriptionOrder {
            file: file.clone(),
            audio_stream: None,
            source_start: 0.0,
            duration: 30.0,
            model: model.to_owned(),
            language: language.to_owned(),
        };
        assert_eq!(
            fake.script().orders,
            vec![
                order(DEFAULT_MODEL, "auto"),
                order("small.en", "en"),
                order("tiny.en", "en"),
                TranscriptionOrder {
                    audio_stream: Some(2),
                    source_start: 20.0,
                    duration: 10.0,
                    ..order("small", "zh")
                },
            ],
            "what the transcriber was asked"
        );
        api.finish();
    }

    #[test]
    fn large_v3_is_explicitly_selectable_without_changing_the_default() {
        assert_eq!(DEFAULT_MODEL, "large-v3-turbo-q8_0");
        let fake = Fake::new(true);
        let (mut api, path, _scratch) = studio(&fake);
        let started = start(
            &mut api,
            &path,
            json!({"model": "large-v3", "language": "en"}),
        )
        .unwrap();
        assert_eq!(started.model, "large-v3");
        until(&mut api, "t1", ended);
        assert_eq!(fake.script().orders[0].model, "large-v3");
        api.finish();
    }

    #[test]
    fn a_missing_model_is_fetched_then_transcribed() {
        let fake = Fake::new(false);
        fake.set(|script| {
            script.hold_fetch = true;
            script.hold = true;
        });
        let (mut api, path, _scratch) = studio(&fake);
        let started = start(&mut api, &path, json!({ "model": "tiny" })).expect("started");
        assert_eq!(
            status(&mut api, Some(&started.job), 0).expect("t1").state,
            TranscriptionState::Fetching,
            "fetching from the moment it starts"
        );
        let fetching = until(&mut api, "t1", |now| now.received == Some(512));
        assert_eq!(
            (fetching.state, fetching.total, fetching.stage.as_deref()),
            (TranscriptionState::Fetching, Some(1024), None)
        );

        fake.set(|script| script.hold_fetch = false);
        let running = until(&mut api, "t1", |now| {
            now.stage.as_deref() == Some("working")
        });
        assert_eq!(
            (running.state, running.received),
            (TranscriptionState::Running, None)
        );

        fake.set(|script| script.hold = false);
        let done = until(&mut api, "t1", ended);
        assert_eq!(done.state, TranscriptionState::Finished, "{done:?}");
        assert_eq!(done.segments.as_ref().map(Vec::len), Some(1));
        assert_eq!(fake.log(), ["fetch tiny", "transcribe tiny"]);
        let models = call(&mut api, json!({ "method": "transcription.models" })).expect("models");
        assert_eq!(
            models["models"][1]["installed"], true,
            "installed afterwards"
        );
        api.finish();
    }

    #[test]
    fn a_download_that_fails_fails_the_job_and_transcribes_nothing() {
        let fake = Fake::new(false);
        fake.set(|script| script.fetch_fails = Some("no source had the model".to_owned()));
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        let failed = until(&mut api, "t1", ended);
        assert_eq!(failed.state, TranscriptionState::Failed);
        assert_eq!(
            failed.error,
            Some(ApiError::failed("no source had the model")),
            "the download's reason"
        );
        assert_eq!(failed.segments, None);
        assert_eq!(
            fake.log(),
            [format!("fetch {DEFAULT_MODEL}")],
            "nothing transcribed"
        );
        api.finish();
    }

    #[test]
    fn a_transcription_that_fails_says_why() {
        let fake = Fake::new(true);
        fake.set(|script| script.fails = Some("transcription failed: whisper gave up".to_owned()));
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        let failed = until(&mut api, "t1", ended);
        assert_eq!(failed.state, TranscriptionState::Failed);
        assert_eq!(
            failed.error,
            Some(ApiError::failed("transcription failed: whisper gave up"))
        );
        api.finish();
    }

    #[test]
    fn a_running_job_says_how_far_it_has_got() {
        let fake = Fake::new(true);
        fake.set(|script| script.hold = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        let working = until(&mut api, "t1", |now| {
            now.stage.as_deref() == Some("working")
        });
        assert_eq!(
            (working.state, working.done),
            (TranscriptionState::Running, Some(0.25))
        );
        assert_eq!(
            (working.segments, working.count, working.next),
            (None, None, None),
            "no segments before it has finished"
        );
        fake.set(|script| script.hold = false);
        until(&mut api, "t1", ended);
        api.finish();
    }

    #[test]
    fn status_without_a_job_is_the_one_started_last() {
        let fake = Fake::new(true);
        let (mut api, path, _scratch) = studio(&fake);
        let none = status(&mut api, None, 0).expect_err("none started");
        assert_eq!(none.code, ErrorCode::NotFound);
        start(&mut api, &path, json!({})).expect("t1");
        until(&mut api, "t1", ended);
        start(&mut api, &path, json!({})).expect("t2");
        until(&mut api, "t2", ended);
        assert_eq!(status(&mut api, None, 0).expect("the last").job, "t2");
        for unknown in ["t9", "j1"] {
            let error = status(&mut api, Some(unknown), 0).expect_err("never ran");
            assert_eq!(error.code, ErrorCode::NotFound, "{error}");
            assert!(error.message.contains(unknown), "{error}");
        }
        api.finish();
    }

    /// `count` segments of `text` each, one a second.
    fn texts(count: u32, text: &str) -> Vec<SourceSegment> {
        (0..count)
            .map(|index| SourceSegment {
                source_start: f64::from(index),
                source_end: f64::from(index) + 0.5,
                text: text.to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_page_holds_at_most_a_hundred_segments_and_four_thousand_bytes_of_text() {
        for (count, text, sizes) in [
            (250, "x".repeat(10), vec![100, 100, 50]),
            (200, "x".repeat(100), vec![40, 40, 40, 40, 40]),
            // Bytes, not characters: a Chinese character is three.
            (50, "字".repeat(40), vec![33, 17]),
            (3, "x".repeat(9_000), vec![1, 1, 1]),
            (0, String::new(), vec![0]),
        ] {
            let bytes = text.len();
            let segments = texts(count, &text);
            let (mut pages, mut seen, mut from) = (Vec::new(), Vec::new(), 0);
            loop {
                let (page, next) = page(&segments, from);
                pages.push(page.len());
                seen.extend(page);
                match next {
                    Some(next) => from = wire(next),
                    None => break,
                }
            }
            assert_eq!(pages, sizes, "{count} segments of {bytes} bytes");
            assert_eq!(seen, segments, "every segment once, in order");
        }
        let (past, next) = page(&texts(3, "x"), 7);
        assert!(
            past.is_empty() && next.is_none(),
            "from past the end, an empty page"
        );
    }

    #[test]
    fn a_long_transcript_comes_back_in_pages() {
        let fake = Fake::new(true);
        let said: Vec<String> = (0..250).map(|index| format!("{index:0>10}")).collect();
        fake.set(|script| {
            script.segments = (0..250_u32)
                .zip(&said)
                .map(|(index, text)| {
                    segment(
                        f64::from(index) / 10.0,
                        f64::from(index) / 10.0 + 0.05,
                        text,
                    )
                })
                .collect();
        });
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        until(&mut api, "t1", ended);
        let (mut pages, mut seen, mut from) = (Vec::new(), Vec::new(), 0);
        loop {
            let page = status(&mut api, Some("t1"), from).expect("a page");
            assert_eq!(page.count, Some(250));
            let segments = page.segments.expect("segments");
            pages.push(segments.len());
            seen.extend(segments.into_iter().map(|segment| segment.text));
            match page.next {
                Some(next) => from = next,
                None => break,
            }
        }
        assert_eq!(pages, [100, 100, 50]);
        assert_eq!(seen, said, "every segment once, in order");
        let past = status(&mut api, Some("t1"), 500).expect("past the end");
        assert_eq!(
            (past.segments, past.count, past.next),
            (Some(Vec::new()), Some(250), None)
        );
        api.finish();
    }

    #[test]
    fn a_job_that_heard_nothing_ends_with_one_empty_page() {
        let fake = Fake::new(true);
        fake.set(|script| script.segments = Vec::new());
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        let done = until(&mut api, "t1", ended);
        assert_eq!(done.state, TranscriptionState::Finished, "{done:?}");
        let page = status(&mut api, Some("t1"), 0).expect("the page");
        assert_eq!(
            (page.segments, page.count, page.next),
            (Some(Vec::new()), Some(0), None)
        );
        api.finish();
    }

    #[test]
    fn segments_are_timed_in_the_media_s_own_seconds() {
        let fake = Fake::new(true);
        fake.set(|script| {
            script.segments = vec![
                segment(12.5, 15.0, "Twelve and a half."),
                segment(15.0, 16.0, ""),
                segment(16.0, 17.0, "[BLANK_AUDIO]"),
                segment(17.0, 18.0, "   "),
                segment(18.0001, 18.0004, "Gone once rounded."),
                segment(19.0, 18.5, "Backwards."),
                segment(20.12345, 21.98765, "  Rounded.  "),
                segment(22.0, 23.0, "(laughs)"),
            ];
        });
        let (mut api, path, _scratch) = studio(&fake);
        let started = start(
            &mut api,
            &path,
            json!({ "mediaId": "m4", "sourceStart": 600, "duration": 60 }),
        )
        .expect("started");
        assert_eq!((started.source_start, started.duration), (600.0, 60.0));
        let done = until(&mut api, "t1", ended);
        let timed: Vec<(f64, f64, String)> = done
            .segments
            .expect("segments")
            .into_iter()
            .map(|segment| (segment.source_start, segment.source_end, segment.text))
            .collect();
        assert_eq!(
            timed,
            [
                (612.5, 615.0, "Twelve and a half.".to_owned()),
                (620.123, 621.988, "Rounded.".to_owned()),
                (622.0, 623.0, "(laughs)".to_owned()),
            ]
        );
        assert_eq!(done.count, Some(3));
        api.finish();
    }

    #[test]
    fn the_four_jobs_that_ended_last_are_remembered() {
        let fake = Fake::new(true);
        let (mut api, path, _scratch) = studio(&fake);
        for job in ["t1", "t2", "t3", "t4", "t5"] {
            assert_eq!(start(&mut api, &path, json!({})).expect("started").job, job);
            until(&mut api, job, ended);
        }
        let forgotten = status(&mut api, Some("t1"), 0).expect_err("forgotten");
        assert_eq!(forgotten.code, ErrorCode::NotFound);
        let kept = |api: &mut Api| {
            ["t2", "t3", "t4", "t5"].map(|job| {
                status(api, Some(job), 0)
                    .ok()
                    .and_then(|kept| kept.segments)
                    .map(|page| page.len())
            })
        };
        assert_eq!(kept(&mut api), [Some(1); 4]);

        // A running job is not one that ended: the four stay beside it.
        fake.set(|script| script.hold = true);
        start(&mut api, &path, json!({})).expect("t6");
        assert_eq!(kept(&mut api), [Some(1); 4]);
        fake.set(|script| script.hold = false);
        until(&mut api, "t6", ended);
        assert_eq!(
            status(&mut api, Some("t2"), 0).expect_err("t2 goes").code,
            ErrorCode::NotFound
        );
        api.finish();
        assert_eq!(
            Arc::strong_count(&fake),
            2,
            "the test and the API hold the transcriber; no ended job does"
        );
    }

    #[test]
    fn cancelling_a_running_job_stops_it_and_frees_the_slot() {
        let fake = Fake::new(true);
        fake.set(|script| script.hold = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        until(&mut api, "t1", |now| {
            now.stage.as_deref() == Some("working")
        });
        let reply = cancel(&mut api, None).expect("the last one started");
        assert_eq!(reply.job, "t1");
        assert_eq!(
            reply.state,
            TranscriptionState::Running,
            "the reply says how the job stood before it stopped"
        );
        let cancelled = until(&mut api, "t1", ended);
        assert_eq!(cancelled.state, TranscriptionState::Cancelled);
        assert_eq!(
            (cancelled.segments, cancelled.error),
            (None, None),
            "nothing more"
        );
        assert!(
            fake.log().contains(&"cancel".to_owned()),
            "{:?}",
            fake.log()
        );

        fake.set(|script| script.hold = false);
        let next = start(&mut api, &path, json!({})).expect("a new start is accepted");
        until(&mut api, &next.job, ended);

        let asked = fake.log().len();
        let again = cancel(&mut api, Some("t1")).expect("an ended job");
        assert_eq!(again.state, TranscriptionState::Cancelled, "left as it was");
        let finished = cancel(&mut api, Some("t2")).expect("an ended job");
        assert_eq!(
            finished.state,
            TranscriptionState::Finished,
            "left as it was"
        );
        assert_eq!(
            finished.segments.map(|page| page.len()),
            Some(1),
            "segments and all"
        );
        assert_eq!(
            fake.log().len(),
            asked,
            "the transcriber was not asked to stop"
        );
        let unknown = cancel(&mut api, Some("t7")).expect_err("never ran");
        assert_eq!(unknown.code, ErrorCode::NotFound);
        api.finish();
    }

    #[test]
    fn cancelling_a_download_stops_it_and_transcribes_nothing() {
        let fake = Fake::new(false);
        fake.set(|script| script.hold_fetch = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({ "model": "base" })).expect("started");
        until(&mut api, "t1", |now| now.received == Some(512));
        let reply = cancel(&mut api, Some("t1")).expect("asked");
        assert_eq!(reply.job, "t1");
        assert_eq!(
            reply.state,
            TranscriptionState::Fetching,
            "the reply says how the job stood before it stopped"
        );
        let cancelled = until(&mut api, "t1", ended);
        assert_eq!(cancelled.state, TranscriptionState::Cancelled);
        assert_eq!(
            fake.log(),
            ["fetch base", "cancel fetch"],
            "the download stopped, and nothing was transcribed"
        );
        api.finish();
    }

    /// A job still fetching its model holds the one slot, as a running job
    /// does.
    #[test]
    fn a_start_while_one_fetches_is_busy() {
        let fake = Fake::new(false);
        fake.set(|script| script.hold_fetch = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({ "model": "base" })).expect("started");
        until(&mut api, "t1", |now| now.received == Some(512));

        let busy = start(&mut api, &path, json!({ "model": "base" })).expect_err("one at a time");
        assert_eq!(busy.code, ErrorCode::Busy, "{busy}");
        assert!(busy.message.contains("t1"), "{busy}");
        let still = status(&mut api, Some("t1"), 0).expect("t1");
        assert_eq!(still.state, TranscriptionState::Fetching, "t1 goes on");

        fake.set(|script| script.hold_fetch = false);
        assert_eq!(
            until(&mut api, "t1", ended).state,
            TranscriptionState::Finished
        );
        assert_eq!(
            fake.log(),
            ["fetch base", "transcribe base"],
            "the refused start asked the transcriber for nothing"
        );
        api.finish();
    }

    #[test]
    fn a_cancel_before_the_transcriber_takes_its_slot_still_stops_it() {
        let fake = Fake::new(true);
        fake.set(|script| {
            script.before_slot = true;
            script.hold = true;
        });
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        let deadline = Instant::now() + PATIENCE;
        while fake.script().entered == 0 {
            assert!(
                Instant::now() < deadline,
                "the job never called the transcriber"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        cancel(&mut api, Some("t1")).expect("asked");
        // The transcriber takes its slot after the cancel, with a stop
        // flag of its own, lowered, as `concat-speech`'s does.
        fake.set(|script| script.before_slot = false);
        let cancelled = until(&mut api, "t1", ended);
        assert_eq!(cancelled.state, TranscriptionState::Cancelled);
        let log = fake.log();
        assert_eq!(
            log[..2],
            ["cancel".to_owned(), format!("transcribe {DEFAULT_MODEL}")]
        );
        assert!(
            log[2..].contains(&"cancel".to_owned()),
            "asked again once it began: {log:?}"
        );
        api.finish();
    }

    #[test]
    fn stopping_the_api_cancels_the_transcription_and_waits_for_it() {
        let fake = Fake::new(true);
        fake.set(|script| script.hold = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({})).expect("started");
        until(&mut api, "t1", |now| {
            now.stage.as_deref() == Some("working")
        });
        let stopper = api.stopper();
        assert_eq!(stopper.cancel_all(), 1, "the transcription");
        api.finish();
        let stopped = status(&mut api, Some("t1"), 0).expect("t1");
        assert_eq!(
            stopped.state,
            TranscriptionState::Cancelled,
            "ended by the time finish returned"
        );
        assert_eq!(stopper.cancel_all(), 0, "nothing left to stop");
        assert_eq!(
            Arc::strong_count(&fake),
            2,
            "the job let its transcriber go as it ended"
        );
    }

    /// whisper-rs 0.16 never frees the progress callback a run hands it.
    /// Had the callbacks held the transcriber, it - and on a Mac the model
    /// it loaded, which whisper aborts the process's exit over - would
    /// outlive the API.
    #[test]
    fn callbacks_a_transcriber_keeps_do_not_keep_it() {
        let fake = Fake::new(false);
        fake.set(|script| script.keeps_progress = true);
        let (mut api, path, _scratch) = studio(&fake);
        start(&mut api, &path, json!({ "model": "tiny" })).expect("started");
        let done = until(&mut api, "t1", ended);
        assert_eq!(done.state, TranscriptionState::Finished, "{done:?}");
        assert_eq!(fake.log(), ["fetch tiny", "transcribe tiny"]);
        api.finish();
        assert_eq!(
            Arc::strong_count(&fake),
            2,
            "the test and the API hold the transcriber; the callbacks it kept do not"
        );
        drop(api);
        assert_eq!(Arc::strong_count(&fake), 1, "let go with the API");
    }
}
