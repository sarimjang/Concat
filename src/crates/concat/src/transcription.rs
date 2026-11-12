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
    transcriber: Arc<Transcriber>,
    tell: impl Fn(FetchRequest) + Send + Sync + 'static,
) -> Arc<dyn Transcription> {
    Arc::new(Window {
        transcriber,
        holder: Arc::default(),
        tell: Box::new(tell),
        waiting: Mutex::new(None),
    })
}

/// One run's hold on a transcriber another side shares, so a cancel stops
/// that run and never the other side's. The run holds it from its first
/// progress report - a run the transcriber refuses never makes one - until
/// [`Turn::done`], called as the run returns.
#[derive(Debug, Default)]
pub(crate) struct Turn(Mutex<TurnState>);

#[derive(Debug, Default)]
struct TurnState {
    holding: bool,
    asked: bool,
    done: bool,
}

impl Turn {
    fn state(&self) -> MutexGuard<'_, TurnState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The run's first progress report: it holds the transcriber now, and
    /// is stopped at once when a cancel came first.
    pub(crate) fn held(&self, stop: impl FnOnce()) {
        let mut state = self.state();
        if state.holding || state.done {
            return;
        }
        state.holding = true;
        if state.asked {
            stop();
        }
    }

    /// Stops the run while it holds the transcriber; before that, the
    /// run stops as it takes hold.
    pub(crate) fn cancel(&self, stop: impl FnOnce()) {
        let mut state = self.state();
        state.asked = true;
        if state.holding {
            stop();
        }
    }

    /// The run returned: the transcriber may be another side's now.
    pub(crate) fn done(&self) {
        let mut state = self.state();
        state.holding = false;
        state.done = true;
    }
}

/// The API's run that holds the shared transcriber, while one does.
type Holder = Arc<Mutex<Option<Arc<Turn>>>>;

fn lock_holder(holder: &Holder) -> MutexGuard<'_, Option<Arc<Turn>>> {
    holder.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whisper for the window's API; see [`window_transcriber`].
struct Window {
    /// The captions panel's own, so one transcription runs at a time.
    transcriber: Arc<Transcriber>,
    /// The API's run that holds `transcriber`, while one does.
    holder: Holder,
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
    /// download too when the job started it, no one else waits on it, and
    /// no other transcription model shows a download under way.
    fn cancel_fetch(&self) {
        let waiting = self.slot().clone();
        if let Some((id, waiter)) = waiting {
            waiter.finish(Err("the model's download was cancelled".to_owned()));
            (self.tell)(FetchRequest::StopWaiting { id, waiter });
        }
    }

    /// Runs on the panel's transcriber. The run holds it from its first
    /// progress report: a cancel before that is the API's to answer (it
    /// cancels again at that report), and one while the panel's run holds
    /// the transcriber stops nothing.
    fn transcribe(
        &self,
        dirs: &AppDirs,
        order: &TranscriptionOrder,
        mut progress: Box<dyn FnMut(TranscriptionStage) + Send>,
    ) -> Result<Vec<TranscriptSegment>, String> {
        let turn = Arc::new(Turn::default());
        let outcome = {
            let turn = Arc::clone(&turn);
            let holder = Arc::clone(&self.holder);
            let mut first = true;
            run(
                &self.transcriber,
                dirs,
                order,
                Box::new(move |stage| {
                    if std::mem::take(&mut first) {
                        turn.held(|| {});
                        *lock_holder(&holder) = Some(Arc::clone(&turn));
                    }
                    progress(stage);
                }),
            )
        };
        turn.done();
        let mut holder = lock_holder(&self.holder);
        if holder.as_ref().is_some_and(|held| Arc::ptr_eq(held, &turn)) {
            *holder = None;
        }
        outcome
    }

    fn cancel(&self) {
        let held = lock_holder(&self.holder).clone();
        if let Some(turn) = held {
            turn.cancel(|| self.transcriber.cancel());
        }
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
    /// The transcription models whose rows show a download under way.
    fn downloading(&self) -> Vec<String>;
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
///
/// A stopped download goes on until its next check between reads, and its
/// row shows it downloading until the sheet hears it end. A request that
/// came meanwhile would join it, or start a second download that the
/// transcriber, with one download at a time, refuses; so it is held until
/// that end.
#[derive(Debug, Default)]
pub(crate) struct Fetches {
    waiting: HashMap<String, Vec<Waiter>>,
    started: HashSet<String>,
    /// The download a job's cancel stopped, until the sheet hears it end.
    stopping: Option<String>,
    /// The requests held while it ends, in the order they came.
    held: Vec<(String, Waiter)>,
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
                    Some(_) if self.stopping.is_some() => self.held.push((id, waiter)),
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
                if let Some(at) = self.held.iter().position(|(_, held)| held.is(&waiter)) {
                    self.held.remove(at);
                    return;
                }
                let Some(waiters) = self.waiting.get_mut(&id) else {
                    return;
                };
                waiters.retain(|other| !other.is(&waiter));
                if waiters.is_empty() {
                    self.waiting.remove(&id);
                    // The transcriber's stop is for whatever it downloads,
                    // not for a model: with a second row downloading, the
                    // download it holds may be the person's.
                    if self.started.contains(&id) && sheet.downloading() == [id.as_str()] {
                        sheet.cancel_download();
                        self.stopping = Some(id);
                    }
                }
            }
        }
    }

    /// The sheet has heard `id`'s download end and cleared its row. When a
    /// job's cancel had stopped that download, the requests held while it
    /// ended are answered now, as any request is. Called after the row is
    /// cleared, not when [`Fetches::finished`] is: a request for the same
    /// model would otherwise join the download that has just ended.
    pub(crate) fn cleared(&mut self, sheet: &mut impl Sheet, id: &str) {
        if self.stopping.as_deref() != Some(id) {
            return;
        }
        self.stopping = None;
        for (id, waiter) in std::mem::take(&mut self.held) {
            self.handle(sheet, FetchRequest::Wait { id, waiter });
        }
    }

    /// The sheet's download of `id` has got this far, in its megabytes.
    ///
    /// The download a job's cancel stopped is told to stop again: the sheet
    /// shows a download as soon as it hands it to a worker, and a cancel
    /// that came before the worker began it had nothing to stop. Progress
    /// means it has begun and holds the transcriber's one download. Sent on
    /// the first stop's terms - no other transcription row downloading -
    /// and with each report; a second stop changes nothing.
    pub(crate) fn progress(
        &self,
        sheet: &mut impl Sheet,
        id: &str,
        fetched: f32,
        total: Option<f32>,
    ) {
        let total = total.map(bytes);
        // Megabytes in an f32 are a few dozen bytes out at a model's size.
        let received = total.map_or(bytes(fetched), |total| bytes(fetched).min(total));
        for waiter in self.waiting.get(id).into_iter().flatten() {
            waiter.progress(received, total);
        }
        if self.stopping.as_deref() == Some(id) && sheet.downloading() == [id] {
            sheet.cancel_download();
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

    /// The window's API runs on the transcriber it is handed - the
    /// captions panel's - rather than one of its own.
    #[test]
    fn the_window_lends_the_panels_transcriber() {
        let panels = Arc::new(Transcriber::new());
        let window = window_transcriber(Arc::clone(&panels), |_| {});
        assert_eq!(Arc::strong_count(&panels), 2);
        drop(window);
        assert_eq!(Arc::strong_count(&panels), 1);
    }

    /// A side's cancel stops its run only while that run holds the
    /// transcriber; asked before, it stops the run as it takes hold; asked
    /// after the run returned, it stops nothing.
    #[test]
    fn a_turn_cancels_only_its_own_run() {
        use std::cell::Cell;
        let stops = Cell::new(0);
        let stop = || stops.set(stops.get() + 1);

        let waiting = Turn::default();
        waiting.cancel(stop);
        assert_eq!(stops.get(), 0, "not holding yet: nothing to stop");
        waiting.held(stop);
        assert_eq!(stops.get(), 1, "asked before: stopped as it takes hold");

        let holding = Turn::default();
        holding.held(stop);
        assert_eq!(stops.get(), 1);
        holding.cancel(stop);
        assert_eq!(stops.get(), 2, "holding: stopped at once");

        let finished = Turn::default();
        finished.held(stop);
        finished.done();
        finished.cancel(stop);
        assert_eq!(stops.get(), 2, "returned: another side's run may hold now");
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
    /// under way at once, as the sheet's own row does. It logs what it is
    /// asked to do.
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

        /// Sets `id`'s row on disk, and in the list once it is listed, as
        /// the start or the end of a download does.
        fn show(&mut self, id: &str, row: Row) {
            for rows in [&mut self.disk, &mut self.rows] {
                if let Some(shown) = rows.get_mut(id) {
                    *shown = row;
                }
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
            self.show(
                id,
                Row {
                    installed: false,
                    downloading: true,
                },
            );
        }

        fn cancel_download(&mut self) {
            self.log.push("cancel download".to_owned());
        }

        fn downloading(&self) -> Vec<String> {
            let mut ids: Vec<String> = self
                .rows
                .iter()
                .filter(|(_, row)| row.downloading)
                .map(|(id, _)| id.clone())
                .collect();
            ids.sort();
            ids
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

    /// `id`'s download ends with `result`, heard as the settings sheet
    /// hears it: the jobs waiting are told, the row is cleared - installed
    /// when it ended well - and then the requests held for that end go on.
    fn end(fetches: &mut Fetches, sheet: &mut FakeSheet, id: &str, result: Result<(), String>) {
        fetches.finished(id, &result);
        sheet.show(
            id,
            Row {
                installed: result.is_ok(),
                downloading: false,
            },
        );
        fetches.cleared(sheet, id);
    }

    /// How many times the sheet was asked to stop its download.
    fn stops(sheet: &FakeSheet) -> usize {
        sheet
            .log
            .iter()
            .filter(|line| *line == "cancel download")
            .count()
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
        fetches.progress(&mut sheet, "tiny", 1.5, Some(3.0));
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

    /// A job that stops waiting leaves a download the person started -
    /// which it only joined - running, and stops one it started itself.
    /// The transcriber downloads one model at a time, so the two come one
    /// after the other.
    #[test]
    fn a_cancel_stops_only_a_download_the_job_started() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, true)]);
        let mut fetches = Fetches::default();
        let (joined, started) = (Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "base", &joined);
        give_up(&mut fetches, &mut sheet, "base", &joined);
        assert_eq!(stops(&sheet), 0, "{:?}", sheet.log);
        end(&mut fetches, &mut sheet, "base", Ok(()));

        ask(&mut fetches, &mut sheet, "tiny", &started);
        give_up(&mut fetches, &mut sheet, "tiny", &started);
        assert_eq!(
            sheet.log.last().map(String::as_str),
            Some("cancel download")
        );
        // The cancelled download's end then reaches no one.
        end(
            &mut fetches,
            &mut sheet,
            "tiny",
            Err("cancelled".to_owned()),
        );
        assert!(fetches.waiting.is_empty() && fetches.started.is_empty());
        assert!(fetches.stopping.is_none() && fetches.held.is_empty());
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

    /// A request for the same model while a download a job's cancel
    /// stopped is still ending neither joins that download nor gets its
    /// error: it waits for that end, then has a download of its own.
    #[test]
    fn a_request_while_a_stopped_download_ends_waits_for_its_end() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false)]);
        let mut fetches = Fetches::default();
        let (first, second) = (Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "tiny", &first);
        give_up(&mut fetches, &mut sheet, "tiny", &first);
        assert_eq!(sheet.log, ["refresh", "download tiny", "cancel download"]);

        ask(&mut fetches, &mut sheet, "tiny", &second);
        assert_eq!(
            sheet.log,
            ["refresh", "download tiny", "cancel download", "refresh"],
            "neither joined nor started again"
        );
        end(
            &mut fetches,
            &mut sheet,
            "tiny",
            Err("download cancelled".to_owned()),
        );
        assert_eq!(answer(&second), None, "not the stopped download's end");
        assert_eq!(
            sheet.log.last().map(String::as_str),
            Some("download tiny"),
            "a download of its own"
        );
        fetches.progress(&mut sheet, "tiny", 0.5, Some(1.0));
        assert_eq!(second.state().news, Some((500_000, Some(1_000_000))));
        end(&mut fetches, &mut sheet, "tiny", Ok(()));
        assert_eq!(answer(&second), Some(Ok(())));
        assert_eq!(stops(&sheet), 1);
    }

    /// A request for another model while a stopped download ends waits
    /// too: the transcriber would refuse a second download until then. One
    /// for an installed model needs no download, and is answered at once.
    #[test]
    fn a_request_for_another_model_waits_for_the_stopped_download_too() {
        let turbo = "large-v3-turbo-q8_0";
        let mut sheet = FakeSheet::listing(&[
            (turbo, false, false),
            ("tiny", false, false),
            ("base", true, false),
        ]);
        let mut fetches = Fetches::default();
        let (first, second, ready) = (Waiter::default(), Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, turbo, &first);
        give_up(&mut fetches, &mut sheet, turbo, &first);
        ask(&mut fetches, &mut sheet, "base", &ready);
        assert_eq!(
            answer(&ready),
            Some(Ok(())),
            "installed: nothing to wait for"
        );

        ask(&mut fetches, &mut sheet, "tiny", &second);
        assert!(
            !sheet.log.iter().any(|line| line == "download tiny"),
            "{:?}",
            sheet.log
        );
        end(
            &mut fetches,
            &mut sheet,
            turbo,
            Err("download cancelled".to_owned()),
        );
        assert_eq!(sheet.log.last().map(String::as_str), Some("download tiny"));
        assert_eq!(answer(&second), None);
        end(&mut fetches, &mut sheet, "tiny", Ok(()));
        assert_eq!(answer(&second), Some(Ok(())));
    }

    /// While the sheet shows a download of another transcription model as
    /// well, a job that gives up stops nothing: the transcriber's stop is
    /// not a model's, and its one download may be the person's.
    #[test]
    fn a_cancel_stops_nothing_while_another_model_shows_a_download() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, false)]);
        let mut fetches = Fetches::default();
        let job = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &job);
        // The person starts base from the sheet.
        sheet.show(
            "base",
            Row {
                installed: false,
                downloading: true,
            },
        );
        give_up(&mut fetches, &mut sheet, "tiny", &job);
        assert_eq!(stops(&sheet), 0, "{:?}", sheet.log);
        assert!(
            fetches.stopping.is_none(),
            "nothing stopped, so nothing is held"
        );
    }

    /// A job that gives up while its request is held stops nothing more,
    /// and nothing starts for it once the stopped download ends.
    #[test]
    fn a_held_request_given_up_starts_nothing() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false)]);
        let mut fetches = Fetches::default();
        let (first, second) = (Waiter::default(), Waiter::default());
        ask(&mut fetches, &mut sheet, "tiny", &first);
        give_up(&mut fetches, &mut sheet, "tiny", &first);
        ask(&mut fetches, &mut sheet, "tiny", &second);
        give_up(&mut fetches, &mut sheet, "tiny", &second);
        let asked = sheet.log.clone();
        end(
            &mut fetches,
            &mut sheet,
            "tiny",
            Err("download cancelled".to_owned()),
        );
        assert_eq!(sheet.log, asked, "no download started for it");
        assert_eq!(stops(&sheet), 1);
        assert!(fetches.held.is_empty() && fetches.stopping.is_none());
    }

    /// A cancel that came before the transcriber began the download had
    /// nothing to stop; the download's progress says it has begun, and
    /// stops it again. A download nobody stopped, another model's
    /// progress, and progress after the stopped download has ended stop
    /// nothing.
    #[test]
    fn a_stopped_download_is_stopped_again_by_its_progress() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, false)]);
        let mut fetches = Fetches::default();
        let job = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &job);
        fetches.progress(&mut sheet, "tiny", 0.1, Some(77.7));
        assert_eq!(stops(&sheet), 0, "a download nobody stopped goes on");
        give_up(&mut fetches, &mut sheet, "tiny", &job);
        assert_eq!(stops(&sheet), 1);
        fetches.progress(&mut sheet, "tiny", 0.2, Some(77.7));
        assert_eq!(stops(&sheet), 2, "its progress stops it again");
        fetches.progress(&mut sheet, "base", 0.2, Some(147.9));
        assert_eq!(stops(&sheet), 2, "not another model's progress");
        end(
            &mut fetches,
            &mut sheet,
            "tiny",
            Err("download cancelled".to_owned()),
        );
        assert!(fetches.stopping.is_none());
        fetches.progress(&mut sheet, "tiny", 0.3, Some(77.7));
        assert_eq!(stops(&sheet), 2, "nothing once it has ended");
    }

    /// The stop is sent again on the first stop's terms: while another
    /// transcription row shows a download, the transcriber's one download
    /// may be the person's, so a progress stops nothing until that row is
    /// clear.
    #[test]
    fn a_progress_stops_nothing_while_another_model_shows_a_download() {
        let mut sheet = FakeSheet::listing(&[("tiny", false, false), ("base", false, false)]);
        let mut fetches = Fetches::default();
        let job = Waiter::default();
        ask(&mut fetches, &mut sheet, "tiny", &job);
        give_up(&mut fetches, &mut sheet, "tiny", &job);
        assert_eq!(stops(&sheet), 1);
        // The person starts base from the sheet.
        sheet.show(
            "base",
            Row {
                installed: false,
                downloading: true,
            },
        );
        fetches.progress(&mut sheet, "tiny", 0.2, Some(77.7));
        assert_eq!(stops(&sheet), 1, "{:?}", sheet.log);
        // The transcriber refused it, one download at a time, and its row
        // is clear.
        sheet.show(
            "base",
            Row {
                installed: false,
                downloading: false,
            },
        );
        fetches.progress(&mut sheet, "tiny", 0.3, Some(77.7));
        assert_eq!(stops(&sheet), 2);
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
        let window = window_transcriber(Arc::new(Transcriber::new()), move |request| {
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
