// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The transcriber this program lends its API: whisper, from
//! `concat-speech`, behind the [`Transcription`] seam `concat-api`
//! declares. The API serves `transcription.*` without linking whisper
//! itself, so `concat-cli` and the bare `concat-mcp` stay without it.
//!
//! The API's transcriber is its own, not the captions panel's: a
//! transcription an agent runs and one the person runs in the window go on
//! side by side, each with its model loaded (concat-jfk).
//!
//! Two lend it, and they differ in how a missing model arrives. Without a
//! window ([`lend_transcriber`]) the job downloads it itself. In the window
//! ([`window_transcriber`]) the job asks the settings sheet, which
//! downloads it as it downloads one the person asked for - the row shows
//! the progress and "Model ready" says when it is done - and tells the job
//! through a [`Waiter`]; [`Fetches`] is the sheet's side of that.
//!
//! A window's process ends by `_exit` (see `leave` in lib.rs), so a model
//! the API's transcriber still holds then cannot trip whisper's Metal
//! teardown; `concat --mcp headless` returns from `main` instead, and lets
//! the API, and its transcriber, go before it does.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use concat_api::{
    Api, AppDirs, TranscriptSegment, Transcription, TranscriptionModel, TranscriptionOrder,
    TranscriptionStage,
};
use concat_speech::transcribe::TranscribeRequest;
use concat_speech::{JobStage, Transcriber};

/// Lends `api` a transcriber of its own that downloads a missing model
/// itself: how `concat --mcp headless` serves `transcription.*`.
pub fn lend_transcriber(api: &mut Api) {
    api.provide_transcription(Arc::new(Headless::default()));
}

/// Whisper for an API with no window to show a download in: a missing
/// model is fetched straight into the models folder, its progress told in
/// the job's status alone.
#[derive(Default)]
struct Headless {
    transcriber: Transcriber,
}

impl Transcription for Headless {
    fn models(&self, dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
        models(dirs)
    }

    fn knows_language(&self, code: &str) -> bool {
        concat_speech::transcribe::knows_language(code)
    }

    fn fetch(
        &self,
        dirs: &AppDirs,
        model: &str,
        mut progress: Box<dyn FnMut(u64, Option<u64>) + Send>,
    ) -> Result<(), String> {
        self.transcriber.download_model(dirs, model, |report| {
            progress(report.received, (report.total > 0).then_some(report.total));
        })
    }

    fn cancel_fetch(&self) {
        self.transcriber.cancel_download();
    }

    fn transcribe(
        &self,
        dirs: &AppDirs,
        order: &TranscriptionOrder,
        progress: Box<dyn FnMut(TranscriptionStage) + Send>,
    ) -> Result<Vec<TranscriptSegment>, String> {
        run(&self.transcriber, dirs, order, progress)
    }

    fn cancel(&self) {
        self.transcriber.cancel();
    }
}

/// The transcriber the window lends its API server's API: whisper of the
/// API's own, which gets a missing model through the settings sheet.
/// `tell` hands the sheet a request. It must only post it to the window's
/// event loop and never wait for the window: [`Window::fetch`] calls it
/// with its slot locked.
pub(crate) fn window_transcriber(
    tell: impl Fn(FetchRequest) + Send + Sync + 'static,
) -> Arc<dyn Transcription> {
    Arc::new(Window {
        transcriber: Transcriber::new(),
        tell: Box::new(tell),
        waiting: Mutex::new(None),
    })
}

/// Whisper for the window's API; see [`window_transcriber`].
struct Window {
    transcriber: Transcriber,
    /// Posts a request to the settings sheet.
    tell: Box<dyn Fn(FetchRequest) + Send + Sync>,
    /// The model the job waits for, and the waiter the sheet answers.
    waiting: Mutex<Option<(String, Waiter)>>,
}

impl Window {
    fn slot(&self) -> MutexGuard<'_, Option<(String, Waiter)>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Transcription for Window {
    fn models(&self, dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
        models(dirs)
    }

    fn knows_language(&self, code: &str) -> bool {
        concat_speech::transcribe::knows_language(code)
    }

    /// Asks the sheet for `model` and waits for its answer, telling
    /// `progress` how the sheet's download goes. The slot is filled and the
    /// request posted under one lock, so a cancel, which reads the slot,
    /// is posted after the request and never overtakes it. The lock is let
    /// go before the wait: a cancel takes it too - on the API's thread, and
    /// on this one, from inside `progress`.
    fn fetch(
        &self,
        _dirs: &AppDirs,
        model: &str,
        mut progress: Box<dyn FnMut(u64, Option<u64>) + Send>,
    ) -> Result<(), String> {
        let waiter = Waiter::default();
        {
            let mut slot = self.slot();
            *slot = Some((model.to_owned(), waiter.clone()));
            (self.tell)(FetchRequest::Wait {
                id: model.to_owned(),
                waiter: waiter.clone(),
            });
        }
        let outcome = waiter.wait(&mut *progress);
        *self.slot() = None;
        outcome
    }

    /// Ends the job's wait at once and tells the sheet, which stops the
    /// download too when the job started it and no one else waits on it.
    fn cancel_fetch(&self) {
        let waiting = self.slot().clone();
        if let Some((id, waiter)) = waiting {
            waiter.finish(Err("the model's download was cancelled".to_owned()));
            (self.tell)(FetchRequest::StopWaiting { id, waiter });
        }
    }

    fn transcribe(
        &self,
        dirs: &AppDirs,
        order: &TranscriptionOrder,
        progress: Box<dyn FnMut(TranscriptionStage) + Send>,
    ) -> Result<Vec<TranscriptSegment>, String> {
        run(&self.transcriber, dirs, order, progress)
    }

    fn cancel(&self) {
        self.transcriber.cancel();
    }
}

/// What the window's API asks of the settings sheet.
#[derive(Clone, Debug)]
pub(crate) enum FetchRequest {
    /// A job needs transcription model `id`: answer at once when it is
    /// installed, otherwise when the sheet's download of it ends - joining
    /// one under way, or starting one.
    Wait { id: String, waiter: Waiter },
    /// The job waits for `id` no longer.
    StopWaiting { id: String, waiter: Waiter },
}

/// A job's wait for the settings sheet: the download's progress as it
/// comes, then how it ended. The sheet writes, on the window's thread; the
/// job reads, on its own.
#[derive(Clone, Debug, Default)]
pub(crate) struct Waiter(Arc<Wait>);

#[derive(Debug, Default)]
struct Wait {
    state: Mutex<Waiting>,
    turn: Condvar,
}

#[derive(Debug, Default)]
struct Waiting {
    /// The latest report not yet told: bytes received, and in all.
    news: Option<(u64, Option<u64>)>,
    /// How the wait ended. The first answer stands.
    outcome: Option<Result<(), String>>,
}

impl Waiter {
    /// The download has got this far. Dropped once the wait has ended.
    pub(crate) fn progress(&self, received: u64, total: Option<u64>) {
        let mut state = self.state();
        if state.outcome.is_none() {
            state.news = Some((received, total));
            self.0.turn.notify_all();
        }
    }

    /// Ends the wait. The first answer stands; later ones are dropped.
    pub(crate) fn finish(&self, outcome: Result<(), String>) {
        let mut state = self.state();
        if state.outcome.is_none() {
            state.outcome = Some(outcome);
            self.0.turn.notify_all();
        }
    }

    /// Whether `other` is this very waiter, not merely one like it.
    fn is(&self, other: &Waiter) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Blocks until the wait ends, telling `progress` each report on the
    /// way: on this thread and with nothing locked, since a job's
    /// `progress` locks its record and may cancel. An answer given before
    /// the wait began is found at once.
    fn wait(&self, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), String> {
        let mut state = self.state();
        loop {
            if let Some(outcome) = &state.outcome {
                return outcome.clone();
            }
            if let Some((received, total)) = state.news.take() {
                drop(state);
                progress(received, total);
                state = self.state();
                continue;
            }
            state = self
                .0
                .turn
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn state(&self) -> MutexGuard<'_, Waiting> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The settings sheet's model downloads, as a job's request goes through
/// them.
pub(crate) trait Sheet {
    /// Rebuilds the model lists from what is on disk; a download under way
    /// keeps its progress.
    fn refresh(&mut self);
    /// Transcription model `id`'s row, if the sheet lists it.
    fn row(&self, id: &str) -> Option<Row>;
    /// Starts the sheet's own download of `id`, which reports, and ends,
    /// as one the person started does.
    fn download(&mut self, id: &str);
    /// Stops the sheet's transcription model download.
    fn cancel_download(&mut self);
}

/// A transcription model's row on the settings sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) installed: bool,
    /// A download of it is under way.
    pub(crate) downloading: bool,
}

/// The jobs waiting on the settings sheet's downloads, by model, and the
/// downloads a job started rather than joined: the only ones a job's
/// cancel stops.
#[derive(Debug, Default)]
pub(crate) struct Fetches {
    waiting: HashMap<String, Vec<Waiter>>,
    started: HashSet<String>,
}

impl Fetches {
    /// Answers a job's request through `sheet`.
    pub(crate) fn handle(&mut self, sheet: &mut impl Sheet, request: FetchRequest) {
        match request {
            FetchRequest::Wait { id, waiter } => {
                // A sheet that has never been shown may have no rows yet,
                // and a model may have been put on disk since the last look.
                sheet.refresh();
                match sheet.row(&id) {
                    None => waiter.finish(Err(format!(
                        "the settings sheet lists no transcription model {id}"
                    ))),
                    Some(Row {
                        installed: true, ..
                    }) => waiter.finish(Ok(())),
                    Some(Row { downloading, .. }) => {
                        self.waiting.entry(id.clone()).or_default().push(waiter);
                        if !downloading {
                            self.started.insert(id.clone());
                            sheet.download(&id);
                        }
                    }
                }
            }
            FetchRequest::StopWaiting { id, waiter } => {
                let Some(waiters) = self.waiting.get_mut(&id) else {
                    return;
                };
                waiters.retain(|other| !other.is(&waiter));
                if waiters.is_empty() {
                    self.waiting.remove(&id);
                    if self.started.contains(&id) {
                        sheet.cancel_download();
                    }
                }
            }
        }
    }

    /// The sheet's download of `id` has got this far, in its megabytes.
    pub(crate) fn progress(&self, id: &str, fetched: f32, total: Option<f32>) {
        let total = total.map(bytes);
        // Megabytes in an f32 are a few dozen bytes out at a model's size.
        let received = total.map_or(bytes(fetched), |total| bytes(fetched).min(total));
        for waiter in self.waiting.get(id).into_iter().flatten() {
            waiter.progress(received, total);
        }
    }

    /// The sheet's download of `id` has ended, and every job waiting on it
    /// is told how. One no job waits on - a voice's - changes nothing.
    pub(crate) fn finished(&mut self, id: &str, result: &Result<(), String>) {
        self.started.remove(id);
        for waiter in self.waiting.remove(id).into_iter().flatten() {
            waiter.finish(result.clone());
        }
    }
}

/// The sheet's megabytes, a million bytes each, as bytes.
fn bytes(megabytes: f32) -> u64 {
    (f64::from(megabytes.max(0.0)) * 1_000_000.0).round() as u64
}

/// The model table as the API lists it: every model in table order, with
/// its download size and whether its complete file is on disk.
fn models(dirs: &AppDirs) -> Result<Vec<TranscriptionModel>, String> {
    Ok(Transcriber::status(dirs)?
        .models
        .into_iter()
        .map(|model| TranscriptionModel {
            id: model.id,
            label: model.label,
            bytes: model.size_bytes,
            english_only: model.english_only,
            installed: model.downloaded,
        })
        .collect())
}

/// `order` transcribed on `transcriber`, its stages and segments told in
/// the API's terms. The language goes as the API settled it - "auto", a
/// code, or "en" for an English-only model - so whisper hears what the
/// job's status says it does.
fn run(
    transcriber: &Transcriber,
    dirs: &AppDirs,
    order: &TranscriptionOrder,
    mut progress: Box<dyn FnMut(TranscriptionStage) + Send>,
) -> Result<Vec<TranscriptSegment>, String> {
    let request = TranscribeRequest {
        path: order.file.clone(),
        audio_stream: order.audio_stream,
        source_start: order.source_start,
        window: order.duration,
        model_id: order.model.clone(),
        language: Some(order.language.clone()),
    };
    let segments =
        transcriber.transcribe(dirs, &request, move |stage| progress(stage_of(stage)))?;
    Ok(segments
        .into_iter()
        .map(|segment| TranscriptSegment {
            start: segment.start,
            end: segment.end,
            text: segment.text,
        })
        .collect())
}

/// A stage of whisper's as the API reports it. `next`, where the step
/// under way will leave the work, moves the captions panel's bar; a job's
/// status has `done` alone.
fn stage_of(stage: JobStage) -> TranscriptionStage {
    match stage {
        JobStage::Reading => TranscriptionStage::Reading,
        JobStage::Loading => TranscriptionStage::Loading,
        JobStage::Working { done, .. } => TranscriptionStage::Working {
            done: f64::from(done),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    /// How long a test waits for another thread before failing: far more
    /// than any of them needs, and a bound on a deadlock.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// A scratch folder for one test, named for it and this process.
    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "concat-transcription-{name}-{}",
            std::process::id()
        ))
    }

    /// A fresh data folder lists the whole table, the turbo last, with
    /// nothing installed - and nothing is downloaded to find that out.
    #[test]
    fn a_fresh_folder_lists_the_table_with_nothing_installed() {
        let root = scratch("table");
        let models = Headless::default()
            .models(&AppDirs::under(&root))
            .expect("listed");
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "tiny.en",
                "tiny",
                "base.en",
                "base",
                "small.en",
                "small",
                "large-v3-turbo-q8_0"
            ]
        );
        assert!(models.iter().all(|model| !model.installed), "{models:?}");
        assert!(models.iter().all(|model| model.bytes > 0), "{models:?}");
        let english_only: Vec<&str> = models
            .iter()
            .filter(|model| model.english_only)
            .map(|model| model.id.as_str())
            .collect();
        assert_eq!(english_only, ["tiny.en", "base.en", "small.en"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Whisper's own short codes are languages; "auto" and a language's
    /// name are not.
    #[test]
    fn whisper_s_own_codes_are_languages() {
        let headless = Headless::default();
        assert!(headless.knows_language("zh"));
        assert!(headless.knows_language("en"));
        assert!(!headless.knows_language("auto"));
        assert!(!headless.knows_language("Chinese"));
    }

    /// The API `concat --mcp headless` is lent this transcriber says it
    /// transcribes; before, it did not.
    #[test]
    fn a_lent_api_says_it_transcribes() {
        let root = scratch("lent");
        let mut api = Api::with_dirs(AppDirs::under(&root), Arc::new(|_| {}));
        let transcribes = |api: &Api| {
            api.version()
                .capabilities
                .iter()
                .any(|name| name == "transcription")
        };
        assert!(!transcribes(&api));
        lend_transcriber(&mut api);
        assert!(transcribes(&api));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Whisper's stages are the API's, `done` carried over.
    #[test]
    fn whisper_s_stages_are_the_api_s() {
        assert_eq!(stage_of(JobStage::Reading), TranscriptionStage::Reading);
        assert_eq!(stage_of(JobStage::Loading), TranscriptionStage::Loading);
        assert_eq!(
            stage_of(JobStage::Working {
                done: 0.25,
                next: 0.5
            }),
            TranscriptionStage::Working { done: 0.25 }
        );
    }

    /// An order reaches whisper as it was settled: its model is looked for
    /// by its id, and refused, with no stage begun, when it is missing.
    #[test]
    fn an_order_whose_model_is_missing_is_refused_before_any_sound_is_read() {
        let root = scratch("missing");
        let order = TranscriptionOrder {
            file: root.join("talk.wav").to_string_lossy().into_owned(),
            audio_stream: None,
            source_start: 0.0,
            duration: 5.0,
            model: "tiny".to_owned(),
            language: "zh".to_owned(),
        };
        let stages = Arc::new(Mutex::new(Vec::new()));
        let heard = stages.clone();
        let refused = Headless::default()
            .transcribe(
                &AppDirs::under(&root),
                &order,
                Box::new(move |stage| heard.lock().expect("stages").push(stage)),
            )
            .expect_err("no model");
        assert!(refused.contains("model tiny"), "{refused}");
        assert!(stages.lock().expect("stages").is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A settings sheet for tests. Its list is empty until a refresh reads
    /// `disk`, as a sheet never shown is; a download it starts shows as
    /// under way at the next refresh. It logs what it is asked to do.
    #[derive(Default)]
    struct FakeSheet {
        disk: HashMap<String, Row>,
        rows: HashMap<String, Row>,
        log: Vec<String>,
    }

    impl FakeSheet {
        /// A sheet whose models are `(id, installed, downloading)`.
        fn listing(models: &[(&str, bool, bool)]) -> FakeSheet {
            FakeSheet {
                disk: models
                    .iter()
                    .map(|&(id, installed, downloading)| {
                        (
                            id.to_owned(),
                            Row {
                                installed,
                                downloading,
                            },
                        )
                    })
                    .collect(),
                ..FakeSheet::default()
            }
        }
    }

    impl Sheet for FakeSheet {
        fn refresh(&mut self) {
            self.log.push("refresh".to_owned());
            self.rows = self.disk.clone();
        }

        fn row(&self, id: &str) -> Option<Row> {
            self.rows.get(id).copied()
        }

        fn download(&mut self, id: &str) {
            self.log.push(format!("download {id}"));
            if let Some(row) = self.disk.get_mut(id) {
                row.downloading = true;
            }
        }

        fn cancel_download(&mut self) {
            self.log.push("cancel download".to_owned());
        }
    }

    /// A job's request for `id`, through `fetches` and `sheet`.
    fn ask(fetches: &mut Fetches, sheet: &mut FakeSheet, id: &str, waiter: &Waiter) {
        let waiter = waiter.clone();
        let id = id.to_owned();
        fetches.handle(sheet, FetchRequest::Wait { id, waiter });
    }

    /// The job gives up waiting for `id`.
    fn give_up(fetches: &mut Fetches, sheet: &mut FakeSheet, id: &str, waiter: &Waiter) {
        let waiter = waiter.clone();
        let id = id.to_owned();
        fetches.handle(sheet, FetchRequest::StopWaiting { id, waiter });
    }

    /// What `waiter` has been answered so far, without waiting.
    fn answer(waiter: &Waiter) -> Option<Result<(), String>> {
        waiter.state().outcome.clone()
    }

    /// An installed model is answered at once, and nothing downloads.
    #[test]
    fn an_installed_model_is_ready_at_once_and_nothing_downloads() {
        let mut sheet = FakeSheet::listing(&[("tiny", true, false)]);
        let mut fetches = Fetches::default();
        let waiter = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &waiter);
        assert_eq!(answer(&waiter), Some(Ok(())));
        assert_eq!(sheet.log, ["refresh"]);
    }

    /// The list is read again before the model is looked for, so a sheet
    /// that was never shown still finds it - and downloads it.
    #[test]
    fn the_list_is_refreshed_before_the_model_is_looked_for() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false)]);
        assert_eq!(sheet.row("tiny"), None, "never shown: no rows yet");
        let mut fetches = Fetches::default();
        let waiter = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &waiter);
        assert_eq!(sheet.log, ["refresh", "download tiny"]);
        assert_eq!(answer(&waiter), None, "waits for the download");
    }

    /// A download already under way is joined, not started again; its
    /// progress reaches the job in bytes, and so does its end.
    #[test]
    fn a_download_under_way_is_joined_not_started_again() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, true)]);
        let mut fetches = Fetches::default();
        let waiter = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &waiter);
        assert_eq!(sheet.log, ["refresh"]);
        fetches.progress("tiny", 1.5, Some(3.0));
        assert_eq!(waiter.state().news, Some((1_500_000, Some(3_000_000))));
        fetches.finished("tiny", &Ok(()));
        assert_eq!(answer(&waiter), Some(Ok(())));
    }

    /// The end of a download, done or failed, reaches every job waiting on
    /// it, the failure with the sheet's own reason; the end of one no job
    /// waits on - a voice's - is nothing here.
    #[test]
    fn the_end_of_a_download_reaches_every_job_waiting_on_it() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, false)]);
        let mut fetches = Fetches::default();
        let (first, second, other) = (Waiter::default(), Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "tiny", &first);
        ask(&mut fetches, &mut sheet, "tiny", &second);
        ask(&mut fetches, &mut sheet, "base", &other);
        assert_eq!(
            sheet.log,
            [
                "refresh",
                "download tiny",
                "refresh",
                "refresh",
                "download base"
            ]
        );
        fetches.finished("kokoro-en-v0_19", &Ok(()));
        fetches.finished("tiny", &Ok(()));
        fetches.finished("base", &Err("no source answered".to_owned()));
        assert_eq!(answer(&first), Some(Ok(())));
        assert_eq!(answer(&second), Some(Ok(())));
        assert_eq!(answer(&other), Some(Err("no source answered".to_owned())));
        assert!(fetches.waiting.is_empty() && fetches.started.is_empty());
    }

    /// A job that stops waiting stops a download it started, and leaves
    /// one the person started - which it only joined - running.
    #[test]
    fn a_cancel_stops_only_a_download_the_job_started() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, true)]);
        let mut fetches = Fetches::default();
        let (started, joined) = (Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "tiny", &started);
        ask(&mut fetches, &mut sheet, "base", &joined);
        give_up(&mut fetches, &mut sheet, "base", &joined);
        assert!(
            !sheet.log.iter().any(|line| line == "cancel download"),
            "{:?}",
            sheet.log
        );
        give_up(&mut fetches, &mut sheet, "tiny", &started);
        assert_eq!(
            sheet.log.last().map(String::as_str),
            Some("cancel download")
        );
        // The cancelled download's end then reaches no one.
        fetches.finished("tiny", &Err("cancelled".to_owned()));
        assert!(fetches.waiting.is_empty() && fetches.started.is_empty());
    }

    /// A download a job started goes on while another job still waits on
    /// it, and stops once the last one gives up.
    #[test]
    fn a_download_goes_on_while_another_job_waits_on_it() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false)]);
        let mut fetches = Fetches::default();
        let (first, second) = (Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "tiny", &first);
        ask(&mut fetches, &mut sheet, "tiny", &second);
        give_up(&mut fetches, &mut sheet, "tiny", &first);
        assert!(!sheet.log.iter().any(|line| line == "cancel download"));
        assert_eq!(answer(&second), None);
        give_up(&mut fetches, &mut sheet, "tiny", &second);
        assert_eq!(
            sheet.log.last().map(String::as_str),
            Some("cancel download")
        );
    }

    /// The sheet's megabytes are a million bytes each.
    #[test]
    fn megabytes_are_millions_of_bytes() {
        assert_eq!(bytes(1.5), 1_500_000);
        assert_eq!(bytes(0.0), 0);
        assert_eq!(bytes(-1.0), 0);
    }

    /// An answer given before the job waits is found at once; the first
    /// answer stands, and progress after it is dropped.
    #[test]
    fn a_waiter_keeps_the_first_answer() {
        let waiter = Waiter::default();
        waiter.finish(Err("first".to_owned()));
        waiter.finish(Ok(()));
        waiter.progress(5, None);
        let mut heard = Vec::new();
        let outcome = waiter.wait(&mut |received, total| heard.push((received, total)));
        assert_eq!(outcome, Err("first".to_owned()));
        assert!(heard.is_empty());
    }

    /// A window's transcriber whose sheet is the other end of a channel.
    fn window_and_sheet() -> (Arc<dyn Transcription>, mpsc::Receiver<FetchRequest>) {
        let (send, requests) = mpsc::channel();
        let window = window_transcriber(move |request| {
            let _ = send.send(request);
        });
        (window, requests)
    }

    /// The next request the sheet is posted.
    fn posted(requests: &mpsc::Receiver<FetchRequest>) -> FetchRequest {
        requests
            .recv_timeout(PATIENCE)
            .expect("the sheet is posted a request")
    }

    /// A fetch through a window asks the sheet for the model and waits for
    /// its answer, hearing the download's progress on the way.
    #[test]
    fn a_window_s_fetch_waits_for_the_sheet_and_hears_its_progress() {
        let (window, requests) = window_and_sheet();
        let (heard, hearing) = mpsc::channel();
        let sheet = std::thread::spawn(move || {
            let FetchRequest::Wait { id, waiter } = posted(&requests) else {
                panic!("not a wait");
            };
            waiter.progress(2_000, Some(4_000));
            let told = hearing.recv_timeout(PATIENCE).expect("the job hears it");
            waiter.finish(Ok(()));
            (id, told)
        });
        let fetched = window.fetch(
            &AppDirs::under(&scratch("unused")),
            "tiny",
            Box::new(move |received, total| {
                let _ = heard.send((received, total));
            }),
        );
        assert_eq!(fetched, Ok(()));
        let (id, told) = sheet.join().expect("the sheet");
        assert_eq!(id, "tiny");
        assert_eq!(told, (2_000, Some(4_000)));
    }

    /// A cancel from another thread ends a fetch the sheet never answers,
    /// at once, and tells the sheet with the very waiter it was asked with.
    /// The fetch holds no lock while it waits, or the cancel would hang.
    #[test]
    fn a_cancel_ends_an_unanswered_fetch_and_tells_the_sheet() {
        let (window, requests) = window_and_sheet();
        let (results, result) = mpsc::channel();
        let fetching = window.clone();
        std::thread::spawn(move || {
            let dirs = AppDirs::under(&scratch("unused"));
            let _ = results.send(fetching.fetch(&dirs, "tiny", Box::new(|_, _| {})));
        });
        let FetchRequest::Wait { id, waiter: asked } = posted(&requests) else {
            panic!("not a wait");
        };
        let cancelling = window.clone();
        std::thread::spawn(move || cancelling.cancel_fetch());
        let ended = result
            .recv_timeout(PATIENCE)
            .expect("the fetch ends on a cancel");
        assert!(ended.is_err(), "{ended:?}");
        let FetchRequest::StopWaiting {
            id: stopped,
            waiter,
        } = posted(&requests)
        else {
            panic!("not a stop");
        };
        assert_eq!(stopped, id);
        assert!(waiter.is(&asked));
    }

    /// The API cancels again from inside a fetch's progress once its job's
    /// flag is up; the fetch then ends rather than deadlocks.
    #[test]
    fn a_cancel_from_inside_the_progress_ends_the_fetch() {
        let (window, requests) = window_and_sheet();
        let (results, result) = mpsc::channel();
        let fetching = window.clone();
        std::thread::spawn(move || {
            let dirs = AppDirs::under(&scratch("unused"));
            let canceller = fetching.clone();
            let _ = results.send(fetching.fetch(
                &dirs,
                "tiny",
                Box::new(move |_, _| canceller.cancel_fetch()),
            ));
        });
        let FetchRequest::Wait { waiter, .. } = posted(&requests) else {
            panic!("not a wait");
        };
        waiter.progress(1, Some(2));
        let ended = result
            .recv_timeout(PATIENCE)
            .expect("the fetch ends on its own cancel");
        assert!(ended.is_err(), "{ended:?}");
        assert!(matches!(
            posted(&requests),
            FetchRequest::StopWaiting { .. }
        ));
    }
}
