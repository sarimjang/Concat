// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! One analysis writer per canonical cache directory, across every registry
//! in this process and every Concat process.

use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

const LOCK_FILE: &str = ".analysis.lock";
const RECHECK: Duration = Duration::from_millis(50);

struct Local {
    held: HashSet<PathBuf>,
}

fn local() -> &'static (Mutex<Local>, Condvar) {
    static LOCAL: OnceLock<(Mutex<Local>, Condvar)> = OnceLock::new();
    LOCAL.get_or_init(|| {
        (
            Mutex::new(Local {
                held: HashSet::new(),
            }),
            Condvar::new(),
        )
    })
}

/// Exclusive permission to write one canonical analysis cache directory.
/// The lock file stays; the operating-system lock and local key are released
/// with this value.
pub struct AnalysisLease {
    key: PathBuf,
    file: File,
}

impl AnalysisLease {
    /// Waits for this process and other processes to leave `directory`.
    /// `Ok(None)` means cancellation won before the lease.
    pub fn acquire(directory: &Path, cancel: &AtomicBool) -> Result<Option<AnalysisLease>, String> {
        Self::acquire_until(directory, cancel, cancel)
    }

    /// As [`AnalysisLease::acquire`], cancelled when either flag is raised.
    pub fn acquire_until(
        directory: &Path,
        cancel: &AtomicBool,
        stop: &AtomicBool,
    ) -> Result<Option<AnalysisLease>, String> {
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
        let key = directory
            .canonicalize()
            .map_err(|error| format!("could not resolve {}: {error}", directory.display()))?;
        let (state, turn) = local();
        let mut state = state
            .lock()
            .map_err(|_| "the analysis lease register is broken".to_owned())?;
        loop {
            if cancel.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            if state.held.insert(key.clone()) {
                break;
            }
            state = turn
                .wait_timeout(state, RECHECK)
                .map_err(|_| "the analysis lease register is broken".to_owned())?
                .0;
        }
        drop(state);

        let result = Self::lock_file(&key, cancel, stop);
        match result {
            Ok(Some(file)) => {
                cleanup_partials(&key);
                Ok(Some(AnalysisLease { key, file }))
            }
            Ok(None) => {
                release_local(&key);
                Ok(None)
            }
            Err(error) => {
                release_local(&key);
                Err(error)
            }
        }
    }

    fn lock_file(
        directory: &Path,
        cancel: &AtomicBool,
        stop: &AtomicBool,
    ) -> Result<Option<File>, String> {
        let path = directory.join(LOCK_FILE);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| format!("could not open {}: {error}", path.display()))?;
        loop {
            if cancel.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            match file.try_lock() {
                Ok(()) => return Ok(Some(file)),
                Err(TryLockError::WouldBlock) => std::thread::sleep(RECHECK),
                Err(TryLockError::Error(error)) => {
                    return Err(format!("could not lock {}: {error}", path.display()));
                }
            }
        }
    }

    /// Canonical cache directory held by this lease.
    pub fn directory(&self) -> &Path {
        &self.key
    }
}

/// Whether a lease on `directory` is held in this process right now.
pub fn held_here(directory: &Path) -> bool {
    let Ok(key) = directory.canonicalize() else {
        return false;
    };
    let (state, _) = local();
    state.lock().is_ok_and(|state| state.held.contains(&key))
}

fn cleanup_partials(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let partial = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.contains(".part-"));
        let file = entry.file_type().is_ok_and(|kind| kind.is_file());
        if partial && file {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn release_local(key: &Path) {
    let (state, turn) = local();
    if let Ok(mut state) = state.lock() {
        state.held.remove(key);
        turn.notify_all();
    }
}

impl Drop for AnalysisLease {
    fn drop(&mut self) {
        let _ = self.file.unlock();
        release_local(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::mpsc;

    fn flag() -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(false))
    }

    #[test]
    fn one_local_writer_per_key_and_different_keys_run_together() {
        let scratch = tempfile::tempdir().expect("scratch");
        let first = scratch.path().join("a");
        let other = scratch.path().join("b");
        let held = AnalysisLease::acquire(&first, &flag()).unwrap().unwrap();
        let parallel = AnalysisLease::acquire(&other, &flag()).unwrap().unwrap();
        assert_eq!(parallel.directory(), other.canonicalize().unwrap());

        let (sent, received) = mpsc::channel();
        let waiting = first.clone();
        let thread = std::thread::spawn(move || {
            let lease = AnalysisLease::acquire(&waiting, &flag()).unwrap();
            sent.send(lease).unwrap();
        });
        assert!(received.recv_timeout(Duration::from_millis(120)).is_err());
        drop(held);
        assert!(
            received
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .is_some()
        );
        thread.join().unwrap();
        drop(parallel);
        assert!(first.join(LOCK_FILE).is_file(), "the lock file persists");
    }

    #[test]
    fn acquiring_cleans_stale_partials_but_not_formal_files_or_links() {
        let scratch = tempfile::tempdir().expect("scratch");
        let directory = scratch.path().join("cache");
        std::fs::create_dir_all(&directory).unwrap();
        let stale = directory.join("motion.part-999999-1");
        let formal = directory.join("motion");
        std::fs::write(&stale, b"partial").unwrap();
        std::fs::write(&formal, b"formal").unwrap();
        #[cfg(unix)]
        let link = {
            let link = directory.join("linked.part-999999-2");
            std::os::unix::fs::symlink(&formal, &link).unwrap();
            Some(link)
        };
        #[cfg(not(unix))]
        let link: Option<PathBuf> = None;

        let _lease = AnalysisLease::acquire(&directory, &flag())
            .unwrap()
            .unwrap();
        assert!(!stale.exists());
        assert_eq!(std::fs::read(&formal).unwrap(), b"formal");
        if let Some(link) = link {
            assert!(link.symlink_metadata().is_ok());
        }
    }

    #[test]
    fn waiting_can_be_cancelled() {
        let scratch = tempfile::tempdir().expect("scratch");
        let key = scratch.path().join("cache");
        let held = AnalysisLease::acquire(&key, &flag()).unwrap().unwrap();
        let cancel = flag();
        let raised = Arc::clone(&cancel);
        let waiting = key.clone();
        let thread = std::thread::spawn(move || AnalysisLease::acquire(&waiting, &raised).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        cancel.store(true, Ordering::Relaxed);
        assert!(thread.join().unwrap().is_none());
        drop(held);
    }

    #[test]
    fn api_and_window_writers_reopen_complete_mask_and_motion_caches() {
        let scratch = tempfile::tempdir().expect("scratch");
        let masks = scratch.path().join("masks");
        let api_mask = AnalysisLease::acquire(&masks, &flag()).unwrap().unwrap();
        let waiting_masks = masks.clone();
        let window_mask = std::thread::spawn(move || {
            let _lease = AnalysisLease::acquire(&waiting_masks, &flag())
                .unwrap()
                .unwrap();
            let mut store = concat_vision::MaskStore::open(&waiting_masks);
            let missing = store.missing(0.0, 0.2);
            assert_eq!(missing, vec![200]);
            store
                .put(200, &concat_vision::Mask::filled(4, 4, 30))
                .unwrap();
        });
        let mut store = concat_vision::MaskStore::open(&masks);
        store
            .put(0, &concat_vision::Mask::filled(4, 4, 10))
            .unwrap();
        store
            .put(100, &concat_vision::Mask::filled(4, 4, 20))
            .unwrap();
        drop(api_mask);
        window_mask.join().unwrap();
        let masks_done = concat_vision::MaskStore::open(&masks);
        assert_eq!(masks_done.len(), 3);
        assert_eq!(masks_done.mask_at(0.2).unwrap().at(0, 0), 30);

        let motion_dir = scratch.path().join("motion");
        let api_motion = AnalysisLease::acquire(&motion_dir, &flag())
            .unwrap()
            .unwrap();
        let waiting_motion = motion_dir.clone();
        let window_motion = std::thread::spawn(move || {
            let _lease = AnalysisLease::acquire(&waiting_motion, &flag())
                .unwrap()
                .unwrap();
            let mut motion = concat_vision::stabilize::Motion::read(&waiting_motion)
                .map(|motion| (*motion).clone())
                .unwrap_or_default();
            motion.merge(&[], (2.0, 3.0));
            motion.write(&waiting_motion).unwrap();
        });
        let mut motion = concat_vision::stabilize::Motion {
            aspect: 16.0 / 9.0,
            ..Default::default()
        };
        motion.merge(&[], (0.0, 1.0));
        motion.write(&motion_dir).unwrap();
        drop(api_motion);
        window_motion.join().unwrap();
        let motion = concat_vision::stabilize::Motion::read(&motion_dir).unwrap();
        assert_eq!(motion.covered, vec![(0.0, 1.0), (2.0, 3.0)]);
    }

    #[test]
    fn another_process_publishes_before_the_waiter_reopens_the_store() {
        if let Ok(directory) = std::env::var("CONCAT_CACHE_WRITER_CHILD") {
            let directory = PathBuf::from(directory);
            let _lease = AnalysisLease::acquire(&directory, &AtomicBool::new(false))
                .unwrap()
                .unwrap();
            let mut store = concat_vision::MaskStore::open(&directory);
            store
                .put(0, &concat_vision::Mask::filled(4, 4, 10))
                .unwrap();
            println!("published");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            return;
        }
        let scratch = tempfile::tempdir().expect("scratch");
        let directory = scratch.path().join("masks");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "analysis_lock::tests::another_process_publishes_before_the_waiter_reopens_the_store",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("CONCAT_CACHE_WRITER_CHILD", &directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("child");
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(std::io::BufRead::read_line(&mut output, &mut line).unwrap() > 0);
            if line.trim_end().ends_with("published") {
                break;
            }
        }
        let (sent, received) = mpsc::channel();
        let waiting = directory.clone();
        let thread = std::thread::spawn(move || {
            let _lease = AnalysisLease::acquire(&waiting, &flag()).unwrap().unwrap();
            let mut store = concat_vision::MaskStore::open(&waiting);
            assert_eq!(store.mask_at(0.0).unwrap().at(0, 0), 10);
            store
                .put(100, &concat_vision::Mask::filled(4, 4, 20))
                .unwrap();
            sent.send(()).unwrap();
        });
        assert!(received.recv_timeout(Duration::from_millis(120)).is_err());
        drop(child.stdin.take());
        child.wait().unwrap();
        received.recv_timeout(Duration::from_secs(2)).unwrap();
        thread.join().unwrap();
        let store = concat_vision::MaskStore::open(&directory);
        assert_eq!(store.len(), 2);
        assert_eq!(store.mask_at(0.1).unwrap().at(0, 0), 20);
    }

    #[test]
    fn another_process_publishes_motion_before_the_waiter_rereads_it() {
        use concat_vision::stabilize::Motion;
        if let Ok(directory) = std::env::var("CONCAT_MOTION_WRITER_CHILD") {
            let directory = PathBuf::from(directory);
            let _lease = AnalysisLease::acquire(&directory, &AtomicBool::new(false))
                .unwrap()
                .unwrap();
            let mut motion = Motion {
                aspect: 16.0 / 9.0,
                ..Default::default()
            };
            motion.merge(&[], (0.0, 1.0));
            motion.write(&directory).unwrap();
            println!("published");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            return;
        }
        let scratch = tempfile::tempdir().expect("scratch");
        let directory = scratch.path().join("motion");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "analysis_lock::tests::another_process_publishes_motion_before_the_waiter_rereads_it",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("CONCAT_MOTION_WRITER_CHILD", &directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("child");
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(std::io::BufRead::read_line(&mut output, &mut line).unwrap() > 0);
            if line.trim_end().ends_with("published") {
                break;
            }
        }
        let (sent, received) = mpsc::channel();
        let waiting = directory.clone();
        let thread = std::thread::spawn(move || {
            let _lease = AnalysisLease::acquire(&waiting, &flag()).unwrap().unwrap();
            let mut motion = Motion::read(&waiting)
                .map(|motion| (*motion).clone())
                .expect("the other process's motion");
            assert_eq!(motion.covered, vec![(0.0, 1.0)]);
            motion.merge(&[], (1.0, 2.0));
            motion.write(&waiting).unwrap();
            sent.send(()).unwrap();
        });
        assert!(received.recv_timeout(Duration::from_millis(120)).is_err());
        drop(child.stdin.take());
        child.wait().unwrap();
        received.recv_timeout(Duration::from_secs(2)).unwrap();
        thread.join().unwrap();
        let motion = Motion::read(&directory).unwrap();
        assert!(
            motion.missing(&[(0.0, 2.0)]).is_empty(),
            "covered: {:?}",
            motion.covered
        );
        assert_eq!(motion.aspect, 16.0 / 9.0, "the first writer's work kept");
    }

    #[test]
    fn another_process_waits_and_a_crash_releases_the_os_lock() {
        if let Ok(directory) = std::env::var("CONCAT_ANALYSIS_LOCK_CHILD") {
            let _lease = AnalysisLease::acquire(Path::new(&directory), &AtomicBool::new(false))
                .unwrap()
                .unwrap();
            println!("held");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            return;
        }
        let scratch = tempfile::tempdir().expect("scratch");
        let directory = scratch.path().join("cache");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "analysis_lock::tests::another_process_waits_and_a_crash_releases_the_os_lock",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("CONCAT_ANALYSIS_LOCK_CHILD", &directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("child");
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(std::io::BufRead::read_line(&mut output, &mut line).unwrap() > 0);
            if line.trim_end().ends_with("held") {
                break;
            }
        }
        let cancel = flag();
        let raised = Arc::clone(&cancel);
        let waiting = directory.clone();
        let thread = std::thread::spawn(move || AnalysisLease::acquire(&waiting, &raised).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        cancel.store(true, Ordering::Relaxed);
        assert!(
            thread.join().unwrap().is_none(),
            "the child holds the OS lock"
        );
        let _ = child.kill();
        let _ = child.wait();
        assert!(
            AnalysisLease::acquire(&directory, &flag())
                .unwrap()
                .is_some()
        );
    }
}
