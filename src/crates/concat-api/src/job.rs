// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What the API remembers about its jobs: which wait their turn, how far
//! each running one has got, how each finished one ended, and the flag
//! that stops it.
//!
//! Events are fire-and-forget: a caller that was not listening when an
//! export ended - a script that reconnected, an agent that asks in turns
//! rather than holding a stream open - would otherwise never learn how
//! it went. The book is fed by the same events every caller is sent, so
//! [`crate::Request::ExportStatus`] and the event stream cannot disagree.
//!
//! It is also how a server that is stopping cancels the API's own jobs
//! without touching anybody else's: the export slot can be shared with a
//! window, so "cancel whatever is in the slot" could stop the window's
//! export; the flags kept here are only the API's.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::message::{ApiError, ErrorCode, Event, JobState, JobStatus};

/// How many finished jobs are remembered, oldest forgotten first.
const FINISHED_KEPT: usize = 32;

/// The live jobs' flags and every job's last known state.
#[derive(Default)]
pub(crate) struct Book {
    inner: Mutex<Inner>,
}

/// A job's place in the book: by its number, so "j10" follows "j9", with
/// the name alongside for one that was not minted as "j" and a number.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Key(u64, String);

impl Key {
    fn of(job: &str) -> Key {
        let number = job
            .strip_prefix('j')
            .and_then(|digits| digits.parse().ok())
            .unwrap_or(u64::MAX);
        Key(number, job.to_owned())
    }
}

/// A queued or running job.
struct Live {
    status: JobStatus,
    cancel: Arc<AtomicBool>,
    /// Its timeline has cutouts or stabilization, whose caches the job
    /// writes in its pre-analysis.
    analysis: bool,
}

#[derive(Default)]
struct Inner {
    /// Queued and running jobs, by number.
    live: BTreeMap<Key, Live>,
    /// Finished jobs, in the order they finished.
    finished: VecDeque<JobStatus>,
}

impl Book {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A job was accepted, queued or running as `status` says, stopped by
    /// `cancel`; `analysis` when its timeline needs cutout or stabilize
    /// analysis.
    pub(crate) fn start(&self, status: JobStatus, cancel: Arc<AtomicBool>, analysis: bool) {
        self.inner().live.insert(
            Key::of(&status.job),
            Live {
                status,
                cancel,
                analysis,
            },
        );
    }

    /// A queued job took the export slot and is running.
    pub(crate) fn began(&self, job: &str) {
        if let Some(live) = self.inner().live.get_mut(&Key::of(job))
            && live.status.state == JobState::Queued
        {
            live.status.state = JobState::Running;
            live.status.stage = None;
        }
    }

    /// Folds one event into its job's state. Only a job's last event -
    /// done, failed or cancelled - moves it to the finished list and lets
    /// its flag go.
    pub(crate) fn record(&self, event: &Event) {
        let mut inner = self.inner();
        let key = Key::of(event.job());
        let Some(live) = inner.live.get_mut(&key) else {
            return;
        };
        let status = &mut live.status;
        match event {
            Event::CutoutProgress { fraction, .. } => {
                status.stage = Some("cutout".to_owned());
                status.fraction = f64::from(*fraction).clamp(0.0, 1.0);
            }
            Event::StabilizeProgress { fraction, .. } => {
                status.stage = Some("stabilize".to_owned());
                status.fraction = f64::from(*fraction).clamp(0.0, 1.0);
            }
            Event::ExportProgress {
                frame,
                total,
                stage,
                ..
            } => {
                status.stage = Some(stage.clone());
                status.frame = *frame;
                status.total = *total;
                status.fraction = if *total > 0 {
                    (*frame as f64 / *total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
            Event::ExportDone {
                output,
                width,
                height,
                bytes,
                ..
            } => {
                status.state = JobState::Done;
                status.output = output.clone();
                status.width = Some(*width);
                status.height = Some(*height);
                status.bytes = *bytes;
                status.fraction = 1.0;
            }
            Event::ExportFailed { error, .. } => {
                status.state = if error.code == ErrorCode::Cancelled {
                    JobState::Cancelled
                } else {
                    JobState::Failed
                };
                status.error = Some(error.clone());
            }
        }
        if status.state.ended()
            && let Some(done) = inner.live.remove(&key)
        {
            inner.finished.push_back(done.status);
            while inner.finished.len() > FINISHED_KEPT {
                inner.finished.pop_front();
            }
        }
    }

    /// A job's thread ended without saying how - a panic in the render.
    /// Recorded as failed so a caller asking is not told "running" forever.
    pub(crate) fn abandon(&self, job: &str) {
        let live = self.inner().live.contains_key(&Key::of(job));
        if live {
            self.record(&Event::ExportFailed {
                job: job.to_owned(),
                path: String::new(),
                error: ApiError::failed("the job ended without a result"),
            });
        }
    }

    /// The state of `job`: queued, running or finished.
    pub(crate) fn status(&self, job: &str) -> Option<JobStatus> {
        let inner = self.inner();
        inner
            .live
            .get(&Key::of(job))
            .map(|live| live.status.clone())
            .or_else(|| {
                inner
                    .finished
                    .iter()
                    .rev()
                    .find(|status| status.job == job)
                    .cloned()
            })
    }

    /// Every job's state: queued and running ones by number, then the
    /// finished ones, newest first.
    pub(crate) fn list(&self) -> Vec<JobStatus> {
        let inner = self.inner();
        inner
            .live
            .values()
            .map(|live| live.status.clone())
            .chain(inner.finished.iter().rev().cloned())
            .collect()
    }

    /// The stop flag of a queued or running `job`.
    pub(crate) fn flag(&self, job: &str) -> Option<Arc<AtomicBool>> {
        self.inner()
            .live
            .get(&Key::of(job))
            .map(|live| Arc::clone(&live.cancel))
    }

    /// Whether a queued or running job on the project at `path` needs
    /// cutout or stabilize analysis.
    pub(crate) fn analysis_on(&self, path: &str) -> bool {
        self.inner()
            .live
            .values()
            .any(|live| live.analysis && live.status.path == path)
    }

    /// Raises every queued and running job's stop flag. How many there were.
    pub(crate) fn cancel_all(&self) -> usize {
        let inner = self.inner();
        for live in inner.live.values() {
            live.cancel.store(true, Ordering::Relaxed);
        }
        inner.live.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begun(book: &Book, job: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        book.start(
            JobStatus::running(job, "/p", "/o.mp4"),
            Arc::clone(&flag),
            false,
        );
        flag
    }

    fn done(job: &str) -> Event {
        Event::ExportDone {
            job: job.to_owned(),
            path: "/p".to_owned(),
            output: "/o.mp4".to_owned(),
            width: 16,
            height: 9,
            bytes: Some(1_234_567),
        }
    }

    #[test]
    fn a_queued_job_stays_live_until_its_last_event() {
        let book = Book::default();
        let flag = Arc::new(AtomicBool::new(false));
        book.start(
            JobStatus::queued("j1", "/p", "/o.mp4"),
            Arc::clone(&flag),
            false,
        );
        let queued = book.status("j1").expect("known");
        assert_eq!(queued.state, JobState::Queued);
        assert_eq!(queued.stage.as_deref(), Some("queued"));
        book.record(&Event::CutoutProgress {
            job: "j1".to_owned(),
            path: "/p".to_owned(),
            media_id: "m".to_owned(),
            fetching: false,
            fraction: 0.5,
        });
        assert!(book.status("j1").expect("known").state == JobState::Queued);
        assert_eq!(book.cancel_all(), 1, "a queued job's flag is raised too");
        book.began("j1");
        assert_eq!(book.status("j1").expect("known").state, JobState::Running);
        book.record(&done("j1"));
        assert_eq!(book.status("j1").expect("known").state, JobState::Done);
        assert!(book.flag("j1").is_none(), "an ended job has no flag");
    }

    #[test]
    fn jobs_list_by_number_then_finished_newest_first() {
        let book = Book::default();
        for index in (1..=12).rev() {
            begun(&book, &format!("j{index}"));
        }
        let names: Vec<_> = book.list().into_iter().map(|status| status.job).collect();
        let expected: Vec<_> = (1..=12).map(|index| format!("j{index}")).collect();
        assert_eq!(names, expected, "j10 follows j9");
        book.record(&done("j2"));
        book.record(&done("j11"));
        let names: Vec<_> = book.list().into_iter().map(|status| status.job).collect();
        assert_eq!(names[..2], ["j1".to_owned(), "j3".to_owned()]);
        assert_eq!(names[10..], ["j11".to_owned(), "j2".to_owned()]);
    }

    #[test]
    fn analysis_is_asked_of_live_jobs_on_the_same_folder() {
        let book = Book::default();
        let flag = Arc::new(AtomicBool::new(false));
        book.start(
            JobStatus::queued("j1", "/a", "/1.mp4"),
            Arc::clone(&flag),
            true,
        );
        book.start(
            JobStatus::queued("j2", "/b", "/2.mp4"),
            Arc::clone(&flag),
            false,
        );
        assert!(book.analysis_on("/a"));
        assert!(!book.analysis_on("/b"));
        book.record(&Event::ExportFailed {
            job: "j1".to_owned(),
            path: "/a".to_owned(),
            error: ApiError::new(ErrorCode::Cancelled, "cancelled"),
        });
        assert!(!book.analysis_on("/a"), "an ended job needs nothing");
    }

    #[test]
    fn a_job_is_followed_from_progress_to_its_end() {
        let book = Book::default();
        begun(&book, "j1");
        book.record(&Event::ExportProgress {
            job: "j1".to_owned(),
            path: "/p".to_owned(),
            frame: 30,
            total: 120,
            stage: "video".to_owned(),
        });
        let running = book.status("j1").expect("known");
        assert_eq!(running.state, JobState::Running);
        assert_eq!((running.frame, running.total), (30, 120));
        assert!((running.fraction - 0.25).abs() < 1e-9);
        book.record(&done("j1"));
        let done = book.status("j1").expect("still known");
        assert_eq!(done.state, JobState::Done);
        assert_eq!((done.width, done.height), (Some(16), Some(9)));
        assert_eq!(book.cancel_all(), 0, "a finished job has no flag to raise");
        assert!(book.status("j2").is_none());
    }

    #[test]
    fn cancel_all_raises_only_the_running_flags_and_a_cancel_is_its_own_state() {
        let book = Book::default();
        let flag = begun(&book, "j1");
        assert_eq!(book.cancel_all(), 1);
        assert!(flag.load(Ordering::Relaxed));
        book.record(&Event::ExportFailed {
            job: "j1".to_owned(),
            path: "/p".to_owned(),
            error: ApiError::new(ErrorCode::Cancelled, "The export was cancelled"),
        });
        assert_eq!(book.status("j1").expect("known").state, JobState::Cancelled);
    }

    #[test]
    fn a_job_that_vanished_is_failed_and_old_ones_are_forgotten() {
        let book = Book::default();
        begun(&book, "j0");
        book.abandon("j0");
        assert_eq!(book.status("j0").expect("known").state, JobState::Failed);
        for index in 1..=FINISHED_KEPT {
            let job = format!("j{index}");
            begun(&book, &job);
            book.abandon(&job);
        }
        assert!(book.status("j0").is_none(), "the oldest is forgotten");
        assert!(book.status(&format!("j{FINISHED_KEPT}")).is_some());
    }
}
