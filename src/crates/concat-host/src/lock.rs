// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! One process at a time on a project folder: the window, `concat --mcp`,
//! `concat-cli`, a second window.
//!
//! Two processes editing one folder each save their own document over the
//! other's, and the last save wins whatever it lost. So a process that
//! opens a project takes `concat.lock` in its folder: a file it holds an
//! exclusive operating-system lock on (`flock` on Unix, through
//! [`std::fs::File::try_lock`]; `LockFileEx` on Windows), with its process
//! id, its role and when it started written inside for whoever is refused.
//!
//! Windows enforces a lock on the bytes it covers - nobody else can read
//! them - so there the lock is one byte far past the words, not the whole
//! file, and the words stay readable to the process that is refused.
//!
//! The lock is the operating system's, not the file's: it lives exactly
//! as long as the process's handle, so a process that crashes or is killed
//! lets go with it, and the file it leaves behind is taken over by the
//! next opener without anybody deciding whether its pid is still running -
//! a question a reused pid answers wrongly. The words in the file are only
//! what a refusal says.
//!
//! Within one process the window and the API it serves share
//! `concat_api::OpenProjects`, which holds one of these per folder; this
//! is the line between processes.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The lock file's name in a project folder.
pub const FILE: &str = "concat.lock";

/// How many times an open races a holder that is letting go - the file
/// removed between this process opening it and locking it - before it
/// gives up.
const ATTEMPTS: usize = 4;

/// A project folder held by this process; let go when dropped.
#[derive(Debug)]
pub struct ProjectLock {
    file: Option<File>,
    path: PathBuf,
    owner: Owner,
}

/// Who holds a folder, as the lock file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    /// The holding process, when the file names one.
    pub pid: Option<u32>,
    /// What it is: "window", "api", or empty when the file does not say.
    pub role: String,
    /// Epoch milliseconds when the holder began, when the file says.
    pub started_ms: Option<u64>,
}

impl Owner {
    /// Whether the record names nobody: the lock file changed hands each
    /// time it was read, so the folder is busy being opened or closed
    /// right now rather than held by a process that can be named.
    pub fn is_unknown(&self) -> bool {
        self.pid.is_none() && self.role.is_empty()
    }

    /// This process taking a role now.
    pub fn now(role: &str) -> Owner {
        Owner {
            pid: Some(std::process::id()),
            role: role.to_owned(),
            started_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .and_then(|since| u64::try_from(since.as_millis()).ok()),
        }
    }
}

/// Why a folder could not be taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockError {
    /// Another process holds it, or kept taking and letting go of it for
    /// as long as this one tried.
    Held(Owner),
    /// The lock file could not be made or locked: a folder that cannot be
    /// written, a file system without locks.
    Io(String),
    /// The operating-system lock was taken, but its owner record could not
    /// be written. The folder must be refused rather than opened unlocked.
    Unsafe(String),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Held(owner) => match owner.pid {
                Some(pid) => write!(f, "open in another Concat (process {pid})"),
                None => f.write_str("open in another Concat"),
            },
            LockError::Io(why) | LockError::Unsafe(why) => f.write_str(why),
        }
    }
}

impl ProjectLock {
    /// Takes `folder` for this process, as `role`. Refused with the owner
    /// when another live process holds it; a lock file left by a process
    /// that is gone is taken over.
    pub fn acquire(folder: &Path, role: &str) -> Result<ProjectLock, LockError> {
        let path = folder.join(FILE);
        let could_not =
            |error: &dyn std::fmt::Display| LockError::Io(format!("{}: {error}", path.display()));
        for attempt in 1..=ATTEMPTS {
            let opened = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path);
            let mut file = match opened {
                Ok(file) => file,
                // On Windows a file being removed cannot be opened until
                // its last handle closes, which is a moment away.
                Err(error)
                    if error.kind() == std::io::ErrorKind::PermissionDenied
                        && attempt < ATTEMPTS =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                Err(error) => return Err(could_not(&error)),
            };
            match try_lock(&file, true) {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => return Err(LockError::Held(owner_in(&mut file))),
                Err(TryLockError::Error(error)) => return Err(could_not(&error)),
            }
            // A holder letting go removes the file after its last write; a
            // lock taken on the file it removed guards nothing. Locked, the
            // path must still be this file, or the open starts over.
            if !same_file(&file, &path) {
                unlock(&file);
                continue;
            }
            let owner = Owner::now(role);
            let text = format!(
                "{}\n{}\n{}\n",
                owner.pid.unwrap_or_default(),
                owner.role,
                owner.started_ms.unwrap_or_default()
            );
            if let Err(error) = record_owner(&mut file, &path, text.as_bytes()) {
                unlock(&file);
                return Err(error);
            }
            return Ok(ProjectLock {
                file: Some(file),
                path,
                owner,
            });
        }
        // Every attempt lost the file to another process letting go and
        // taking it again: the folder is someone else's, not a folder that
        // cannot be written, so a refusal - never `Io`, which a claim may
        // take as read-only and go on with no lock (concat-egy.2.5). Which
        // process it was is not known: the file changed hands each time.
        Err(LockError::Held(Owner {
            pid: None,
            role: String::new(),
            started_ms: None,
        }))
    }

    /// The lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The owner record this lock wrote.
    pub fn owner(&self) -> &Owner {
        &self.owner
    }

    /// Who holds `folder`, if a live process does: the owner its lock file
    /// names. `None` when nobody does, or when this process does.
    pub fn holder(folder: &Path) -> Option<Owner> {
        let path = folder.join(FILE);
        let mut file = File::open(&path).ok()?;
        match try_lock(&file, false) {
            // Let go at once, not as the handle closes: a process spawned
            // meanwhile holds a copy of the handle until it execs, and the
            // lock with it, which a claim then takes for a holder
            // (concat-egy.2.12).
            Ok(()) => {
                unlock(&file);
                None
            }
            Err(TryLockError::WouldBlock) => {
                let owner = owner_in(&mut file);
                (owner.pid != Some(std::process::id())).then_some(owner)
            }
            Err(TryLockError::Error(_)) => None,
        }
    }
}

fn record_owner(file: &mut File, path: &Path, text: &[u8]) -> Result<(), LockError> {
    #[cfg(test)]
    if FAIL_OWNER_WRITE.with(std::cell::Cell::get) {
        return Err(LockError::Unsafe(format!(
            "{} was locked but its owner could not be recorded: injected failure",
            path.display()
        )));
    }
    file.set_len(0)
        .and_then(|()| file.seek(SeekFrom::Start(0)).map(|_| ()))
        .and_then(|()| file.write_all(text))
        .and_then(|()| file.flush())
        .map_err(|error| {
            LockError::Unsafe(format!(
                "{} was locked but its owner could not be recorded: {error}",
                path.display()
            ))
        })
}

#[cfg(test)]
thread_local! {
    static FAIL_OWNER_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Drop for ProjectLock {
    /// The file goes first, then the lock with the handle: a process that
    /// opened the file in between finds it gone once it has the lock, and
    /// starts over on a new one.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        if let Some(file) = self.file.take() {
            unlock(&file);
        }
    }
}

/// Locks `file` without waiting: exclusively, or shared with other readers.
#[cfg(not(windows))]
fn try_lock(file: &File, exclusive: bool) -> Result<(), TryLockError> {
    if exclusive {
        file.try_lock()
    } else {
        file.try_lock_shared()
    }
}

#[cfg(not(windows))]
fn unlock(file: &File) {
    let _ = file.unlock();
}

/// The byte a Windows lock covers: past anything the file will ever hold,
/// so the words before it stay readable.
#[cfg(windows)]
const LOCKED_BYTE: u32 = u32::MAX;

/// Locks `file` without waiting: exclusively, or shared with other readers.
#[cfg(windows)]
fn try_lock(file: &File, exclusive: bool) -> Result<(), TryLockError> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, ERROR_LOCK_VIOLATION};
    use windows_sys::Win32::Storage::FileSystem::{
        LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx,
    };
    let mut flags = LOCKFILE_FAIL_IMMEDIATELY;
    if exclusive {
        flags |= LOCKFILE_EXCLUSIVE_LOCK;
    }
    // SAFETY: the handle is `file`'s and open for as long as the call; the
    // OVERLAPPED is zeroed apart from the offset, as LockFileEx wants.
    let locked = unsafe {
        let mut at: windows_sys::Win32::System::IO::OVERLAPPED = std::mem::zeroed();
        at.Anonymous.Anonymous.Offset = LOCKED_BYTE;
        LockFileEx(file.as_raw_handle(), flags, 0, 1, 0, &mut at)
    };
    if locked != 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(code) if code == ERROR_LOCK_VIOLATION as i32 || code == ERROR_IO_PENDING as i32 => {
            Err(TryLockError::WouldBlock)
        }
        _ => Err(TryLockError::Error(error)),
    }
}

#[cfg(windows)]
fn unlock(file: &File) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::UnlockFileEx;
    // SAFETY: as for the lock.
    unsafe {
        let mut at: windows_sys::Win32::System::IO::OVERLAPPED = std::mem::zeroed();
        at.Anonymous.Anonymous.Offset = LOCKED_BYTE;
        UnlockFileEx(file.as_raw_handle(), 0, 1, 0, &mut at);
    }
}

/// The owner a lock file names.
fn owner_in(file: &mut File) -> Owner {
    let mut text = String::new();
    let _ = file.seek(SeekFrom::Start(0));
    let _ = file.read_to_string(&mut text);
    let mut lines = text.lines();
    Owner {
        pid: lines.next().and_then(|line| line.trim().parse().ok()),
        role: lines.next().unwrap_or_default().trim().to_owned(),
        started_ms: lines.next().and_then(|line| line.trim().parse().ok()),
    }
}

/// Whether `path` is still the file `file` has open.
#[cfg(unix)]
fn same_file(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(held), Ok(named)) => held.dev() == named.dev() && held.ino() == named.ino(),
        _ => false,
    }
}

/// Whether `path` is still the file `file` has open. On Windows a file
/// another process is removing cannot be opened at all until it is gone,
/// so a file that opened and locked is the one at the path.
#[cfg(not(unix))]
fn same_file(_file: &File, path: &Path) -> bool {
    path.exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn a_lock_is_taken_named_and_given_back() {
        let scratch = tempfile::tempdir().expect("scratch");
        let lock = ProjectLock::acquire(scratch.path(), "window").expect("taken");
        let text = std::fs::read_to_string(lock.path()).expect("written");
        assert!(text.starts_with(&format!("{}\nwindow\n", std::process::id())));
        assert_eq!(lock.owner().pid, Some(std::process::id()));
        assert_eq!(lock.owner().role, "window");
        assert!(lock.owner().started_ms.is_some());
        assert_eq!(
            ProjectLock::holder(scratch.path()),
            None,
            "ours is not another's"
        );
        drop(lock);
        assert!(!scratch.path().join(FILE).exists(), "the file goes with it");
        let again = ProjectLock::acquire(scratch.path(), "api").expect("free again");
        drop(again);
    }

    #[test]
    fn a_lock_whose_owner_cannot_be_written_is_refused_as_unsafe() {
        let scratch = tempfile::tempdir().expect("scratch");
        FAIL_OWNER_WRITE.with(|fail| fail.set(true));
        let error = ProjectLock::acquire(scratch.path(), "api").expect_err("refused");
        FAIL_OWNER_WRITE.with(|fail| fail.set(false));
        assert!(matches!(error, LockError::Unsafe(_)), "{error:?}");
        assert_eq!(
            ProjectLock::holder(scratch.path()),
            None,
            "the lock was released"
        );
    }

    #[test]
    fn malformed_owner_numbers_are_absent() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = scratch.path().join(FILE);
        std::fs::write(&path, "not-a-pid\napi\nnot-a-time\n").expect("owner");
        let mut file = File::open(path).expect("opens");
        assert_eq!(
            owner_in(&mut file),
            Owner {
                pid: None,
                role: "api".to_owned(),
                started_ms: None,
            }
        );
    }

    /// The flake behind concat-egy.2.12: a look at who holds a folder,
    /// taken while another thread spawns a process, left its shared lock
    /// in the child's copy of the handle until it exec'd, and the next
    /// claim was refused by a holder that had died long ago. Thousands of
    /// spawns, so by hand: `cargo test -p concat-host --lib -- --ignored
    /// a_look_at_the_holder_never_outlives_itself`.
    #[test]
    #[ignore = "spawns thousands of processes; run by hand"]
    fn a_look_at_the_holder_never_outlives_itself() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = Arc::new(AtomicBool::new(false));
        let spawners: Vec<_> = (0..4)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let _ = Command::new("/usr/bin/true").status();
                    }
                })
            })
            .collect();
        let mut refused = 0;
        for _ in 0..3000 {
            let scratch = tempfile::tempdir().expect("scratch");
            std::fs::write(scratch.path().join(FILE), "999999\nwindow\n0\n").expect("written");
            assert_eq!(ProjectLock::holder(scratch.path()), None);
            if ProjectLock::acquire(scratch.path(), "api").is_err() {
                refused += 1;
            }
        }
        stop.store(true, Ordering::Relaxed);
        for spawner in spawners {
            let _ = spawner.join();
        }
        assert_eq!(refused, 0, "claims refused by a lock nobody holds");
    }

    #[test]
    fn a_file_left_by_a_process_that_died_is_taken_over() {
        let scratch = tempfile::tempdir().expect("scratch");
        // A crash leaves the file and its words, and no lock.
        std::fs::write(scratch.path().join(FILE), "999999\nwindow\n0\n").expect("written");
        assert_eq!(ProjectLock::holder(scratch.path()), None);
        let lock = ProjectLock::acquire(scratch.path(), "api").expect("taken over");
        let text = std::fs::read_to_string(lock.path()).expect("rewritten");
        assert!(text.contains("\napi\n"), "{text}");
    }

    /// Another process holds the folder: this test's own binary, run as a
    /// child that takes the lock and waits for its input to close.
    #[test]
    fn a_second_process_is_refused_and_told_who_holds_it() {
        if let Ok(folder) = std::env::var("CONCAT_LOCK_CHILD") {
            let _lock = ProjectLock::acquire(Path::new(&folder), "window").expect("child takes it");
            println!("held");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            return;
        }
        let scratch = tempfile::tempdir().expect("scratch");
        let mut child = Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "lock::tests::a_second_process_is_refused_and_told_who_holds_it",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("CONCAT_LOCK_CHILD", scratch.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a child");
        let mut out = std::io::BufReader::new(child.stdout.take().expect("stdout"));
        let mut line = String::new();
        loop {
            line.clear();
            let read = std::io::BufRead::read_line(&mut out, &mut line).expect("reads");
            assert!(read > 0, "the child never held it");
            // The harness prints the test's name on the same line first.
            if line.trim_end().ends_with("held") {
                break;
            }
        }
        let refused = ProjectLock::acquire(scratch.path(), "api").expect_err("held elsewhere");
        let LockError::Held(owner) = refused else {
            panic!("not held: {refused:?}");
        };
        assert_eq!(
            (owner.pid, owner.role.as_str()),
            (Some(child.id()), "window")
        );
        assert!(owner.started_ms.is_some());
        assert_eq!(ProjectLock::holder(scratch.path()), Some(owner));
        // The child goes - as a crash would - and the folder is free.
        let _ = child.kill();
        let _ = child.wait();
        let lock = ProjectLock::acquire(scratch.path(), "api").expect("free once it is gone");
        drop(lock);
    }
}
