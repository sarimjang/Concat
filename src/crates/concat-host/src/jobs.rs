// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! One-at-a-time job slots for long-running work.
//!
//! Export, transcription and model downloads are all "one at a time", and
//! a doc comment cannot enforce that: two exports would race each other's
//! temp files, and a cancel flag shared between runs would let a second
//! start clear it out from under the first. [`SingleFlight`] makes the
//! invariant code: `begin` refuses a second
//! concurrent job, and every run gets its own cancel flag, so a cancel can
//! only ever stop the job that is actually running and a new job can never be
//! un-cancelled by a stale start or stopped by a stale cancel.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// The slot: at most one running job, identified by its own cancel flag,
/// and the tickets of the jobs waiting for it, in the order they came.
///
/// Lock order: the slot's mutex is never held while another lock is taken,
/// and no caller takes it while holding one of its own (an export's job
/// registry included): every method here takes and drops it on its own.
pub struct SingleFlight {
    state: Mutex<State>,
    turn: Condvar,
}

#[derive(Default)]
struct State {
    holder: Option<Arc<AtomicBool>>,
    next_ticket: u64,
    waiting: BTreeSet<u64>,
}

/// How long a waiting ticket sleeps before it looks again, though every
/// road that can change its turn wakes it: a belt for the braces.
const RECHECK: Duration = Duration::from_millis(500);

impl Default for SingleFlight {
    fn default() -> Self {
        Self::new()
    }
}

/// What [`SingleFlight::enqueue`] gives back: the slot itself, when it was
/// free and nobody was waiting, or a place in the line.
pub enum Claim {
    /// The slot was free and nobody waited: the job holds it already.
    Now(Job),
    /// The job waits its turn: [`Ticket::wait`] blocks until it comes.
    Queued(Ticket),
}

impl SingleFlight {
    /// An empty slot.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
            turn: Condvar::new(),
        }
    }

    fn lock(&self) -> Option<MutexGuard<'_, State>> {
        self.state.lock().ok()
    }

    /// Claims the slot for a new job, or reports the one already running.
    /// A job waiting in line counts as running: a claim that does not wait
    /// never goes ahead of one that does.
    ///
    /// `what` is the user-facing job name ("export", "transcription", ...).
    pub fn begin(self: &Arc<Self>, what: &str) -> Result<Job, String> {
        self.begin_with(what, Arc::new(AtomicBool::new(false)))
    }

    /// [`SingleFlight::begin`] with the caller's own stop flag, so the
    /// caller can stop its job and only its job - before it begins, while
    /// it runs, or harmlessly after - where [`SingleFlight::cancel`] stops
    /// whichever job holds the slot.
    pub fn begin_with(
        self: &Arc<Self>,
        what: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Job, String> {
        let mut state = self
            .lock()
            .ok_or_else(|| format!("{what} state poisoned"))?;
        if state.holder.is_some() || !state.waiting.is_empty() {
            return Err(format!(
                "a {what} is already running - wait for it or cancel it first"
            ));
        }
        state.holder = Some(Arc::clone(&cancel));
        Ok(Job {
            owner: Arc::clone(self),
            cancel,
        })
    }

    /// Joins the line for the slot with the job's own stop flag. With the
    /// slot free and nobody waiting the job holds it at once; otherwise it
    /// gets a ticket whose turn comes after every ticket handed out before.
    pub fn enqueue(self: &Arc<Self>, what: &str, cancel: Arc<AtomicBool>) -> Result<Claim, String> {
        let mut state = self
            .lock()
            .ok_or_else(|| format!("{what} state poisoned"))?;
        if state.holder.is_none() && state.waiting.is_empty() {
            state.holder = Some(Arc::clone(&cancel));
            return Ok(Claim::Now(Job {
                owner: Arc::clone(self),
                cancel,
            }));
        }
        let number = state.next_ticket;
        state.next_ticket += 1;
        state.waiting.insert(number);
        Ok(Claim::Queued(Ticket {
            owner: Arc::clone(self),
            number,
            cancel,
        }))
    }

    /// Whether a job currently holds the slot.
    pub fn is_busy(&self) -> bool {
        self.lock().is_some_and(|state| state.holder.is_some())
    }

    /// How many jobs wait for the slot.
    pub fn queued(&self) -> usize {
        self.lock().map_or(0, |state| state.waiting.len())
    }

    /// The jobs a quit would stop: the one holding the slot and those
    /// waiting for it.
    pub fn load(&self) -> usize {
        self.lock().map_or(0, |state| {
            usize::from(state.holder.is_some()) + state.waiting.len()
        })
    }

    /// Whether the job whose stop flag is `cancel` holds the slot now.
    pub fn holds(&self, cancel: &Arc<AtomicBool>) -> bool {
        self.lock().is_some_and(|state| {
            state
                .holder
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, cancel))
        })
    }

    /// Wakes every waiting ticket to look at its flag and its turn again,
    /// for a cancel that raised a waiting job's flag.
    pub fn wake(&self) {
        // Taking the lock orders the wake after the flag the caller raised.
        drop(self.lock());
        self.turn.notify_all();
    }

    /// Cancels the running job. Idle is a harmless no-op.
    pub fn cancel(&self) {
        if let Some(state) = self.lock()
            && let Some(cancel) = state.holder.as_ref()
        {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// A place in the line for the slot, made by [`SingleFlight::enqueue`].
/// Dropped without having taken the slot - the job cancelled, its thread
/// never started - it leaves the line and the next ticket's turn comes.
pub struct Ticket {
    owner: Arc<SingleFlight>,
    number: u64,
    cancel: Arc<AtomicBool>,
}

impl Ticket {
    /// The job's stop flag, which the slot will carry once it holds it.
    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    /// Blocks until it is this ticket's turn and the slot is free, then
    /// holds the slot; `None` when the job's flag was raised first.
    pub fn wait(self) -> Option<Job> {
        let owner = Arc::clone(&self.owner);
        let mut state = owner.lock()?;
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return None;
            }
            if state.holder.is_none() && state.waiting.first() == Some(&self.number) {
                state.waiting.remove(&self.number);
                state.holder = Some(Arc::clone(&self.cancel));
                return Some(Job {
                    owner: Arc::clone(&self.owner),
                    cancel: Arc::clone(&self.cancel),
                });
            }
            state = owner.turn.wait_timeout(state, RECHECK).ok()?.0;
        }
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        if let Some(mut state) = self.owner.lock()
            && state.waiting.remove(&self.number)
        {
            drop(state);
            self.owner.turn.notify_all();
        }
    }
}

/// A claim on the slot, released on drop - however the job ended, panic
/// included, the slot frees, the next waiting ticket is woken, and the
/// next `begin` succeeds.
pub struct Job {
    owner: Arc<SingleFlight>,
    cancel: Arc<AtomicBool>,
}

impl Job {
    /// This run's stop flag, for the worker to poll.
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }

    /// An owned handle on the same flag, for callbacks that outlive borrows
    /// of the job (an FFI progress callback must be `'static`).
    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    /// Whether this run has been asked to stop.
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(mut state) = self.owner.lock() {
            // Release only our own claim. Guards are one-per-begin so the
            // check is belt and braces, but it makes a stale drop harmless.
            if state
                .holder
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
            {
                state.holder = None;
            }
        }
        self.owner.turn.notify_all();
    }
}

/// A file that says a job is running on the folder it names, removed
/// when the job ends by any road the process survives: done, failed,
/// cancelled. Left behind, it says the process died inside the job.
///
/// A job the window starts by itself whenever its work is outstanding -
/// a smart stroke's regions - would otherwise start again on the next
/// open and take the app down with it again: a project that closed the
/// app every time it was opened, with the person's edits shut inside it.
/// The window skips a tripped job and says so; the work is redone only
/// when the person asks for it anew.
pub struct Tripwire {
    path: std::path::PathBuf,
}

impl Tripwire {
    const FILE: &'static str = "running";

    /// Marks `dir` as having a job running on it. A folder that cannot
    /// be written to gets no mark, and the job runs unguarded.
    pub fn arm(dir: &std::path::Path) -> Tripwire {
        let path = dir.join(Self::FILE);
        let _ = std::fs::create_dir_all(dir);
        if let Err(error) = std::fs::write(&path, std::process::id().to_string()) {
            log::warn!("could not mark {} as running: {error}", dir.display());
        }
        Tripwire { path }
    }

    /// The mark's own file.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Takes the mark off `dir`, for a job the person has asked to be
    /// tried again.
    pub fn clear(dir: &std::path::Path) {
        let _ = std::fs::remove_file(dir.join(Self::FILE));
    }

    /// Whether a job on `dir` was running when its process died: the mark
    /// is there and the process that left it is not running any more. A
    /// second Concat open beside the first sees the first's mark as a job
    /// running, not as a death. A mark of this process's own is a job
    /// running here when that job holds the directory's analysis lease -
    /// an embedded API's analysis the window took the project over from -
    /// and a death otherwise.
    pub fn tripped(dir: &std::path::Path) -> bool {
        let Ok(text) = std::fs::read_to_string(dir.join(Self::FILE)) else {
            return false;
        };
        match text.trim().parse::<u32>() {
            Ok(pid) if pid == std::process::id() => !crate::analysis_lock::held_here(dir),
            Ok(pid) => !alive(pid),
            // A mark with no process in it was left by a death.
            Err(_) => true,
        }
    }
}

impl Drop for Tripwire {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Whether process `pid` is running.
#[cfg(unix)]
fn alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 sends nothing; it only asks whether `pid` could be
    // signalled, and touches no memory of ours.
    let answer = unsafe { libc::kill(pid, 0) };
    answer == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Whether process `pid` is running.
#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: a handle opened here, read once and closed once; a null one
    // (no such process, or one we may not open) is never used.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut code = 0u32;
        let read = GetExitCodeProcess(process, &mut code);
        CloseHandle(process);
        read != 0 && code == STILL_ACTIVE as u32
    }
}

#[cfg(not(any(unix, windows)))]
fn alive(_pid: u32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job begun with its caller's own flag is stopped by that flag and
    /// no other: a refused claim's flag, raised, leaves the holder running,
    /// and a flag raised before the claim stops the job as it begins.
    #[test]
    fn a_job_begun_with_its_own_flag_answers_only_to_it() {
        let slot = Arc::new(SingleFlight::new());
        let mine = Arc::new(AtomicBool::new(false));
        let job = slot
            .begin_with("transcription", Arc::clone(&mine))
            .expect("free");
        let theirs = Arc::new(AtomicBool::new(false));
        let refused = slot.begin_with("transcription", Arc::clone(&theirs));
        assert!(refused.is_err_and(|error| error.contains("already running")));
        theirs.store(true, Ordering::SeqCst);
        assert!(
            !job.cancel_handle().load(Ordering::SeqCst),
            "the holder runs on"
        );
        mine.store(true, Ordering::SeqCst);
        assert!(job.cancel_handle().load(Ordering::SeqCst));
        drop(job);
        let early = Arc::new(AtomicBool::new(true));
        let late = slot.begin_with("transcription", early).expect("free again");
        assert!(
            late.cancel_handle().load(Ordering::SeqCst),
            "asked before it began"
        );
    }

    #[test]
    fn a_mark_left_by_a_running_process_is_not_a_death() {
        let dir =
            std::env::temp_dir().join(format!("concat-tripwire-alive-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // pid 1 is always running on a unix.
        if cfg!(unix) {
            std::fs::write(dir.join("running"), "1").expect("writes");
            assert!(!Tripwire::tripped(&dir), "a live process's mark");
        }
        std::fs::write(dir.join("running"), "not a pid").expect("writes");
        assert!(Tripwire::tripped(&dir), "a mark with no process in it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tripwire_is_left_only_by_a_job_that_never_ended() {
        let dir = std::env::temp_dir().join(format!("concat-tripwire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        {
            let _wire = Tripwire::arm(&dir);
            assert!(Tripwire::tripped(&dir), "marked while it runs");
        }
        assert!(!Tripwire::tripped(&dir), "cleared when it ends");
        // A process that dies inside the job runs no destructor.
        std::mem::forget(Tripwire::arm(&dir));
        assert!(Tripwire::tripped(&dir), "left by a job that never ended");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_a_second_concurrent_job() {
        let flight = Arc::new(SingleFlight::new());
        let job = flight.begin("export").expect("first begin");
        assert!(flight.is_busy());
        match flight.begin("export") {
            Err(error) => assert!(error.contains("already running")),
            Ok(_) => panic!("second begin must be refused"),
        }
        drop(job);
        assert!(!flight.is_busy());
        assert!(flight.begin("export").is_ok(), "slot frees on drop");
    }

    #[test]
    fn cancel_reaches_only_the_running_job() {
        let flight = Arc::new(SingleFlight::new());
        let first = flight.begin("export").expect("begin");
        flight.cancel();
        assert!(first.cancelled());

        drop(first);
        // A new job starts with a fresh, uncancelled flag: the earlier cancel
        // cannot leak forward, and starting fresh cannot un-cancel anyone.
        let second = flight.begin("export").expect("begin again");
        assert!(!second.cancelled());
    }

    fn flag() -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(false))
    }

    fn queued(claim: Claim) -> Ticket {
        match claim {
            Claim::Queued(ticket) => ticket,
            Claim::Now(_) => panic!("expected a place in line"),
        }
    }

    #[test]
    fn a_free_slot_is_held_before_enqueue_returns() {
        let flight = Arc::new(SingleFlight::new());
        let mine = flag();
        let Ok(Claim::Now(job)) = flight.enqueue("export", Arc::clone(&mine)) else {
            panic!("a free slot is taken at once");
        };
        assert!(flight.holds(&mine));
        assert_eq!(flight.load(), 1);
        drop(job);
        assert!(!flight.is_busy());
    }

    #[test]
    fn tickets_take_the_slot_in_the_order_they_were_handed_out() {
        let flight = Arc::new(SingleFlight::new());
        let first = flight.begin("export").expect("begin");
        let flags: Vec<_> = (0..3).map(|_| flag()).collect();
        let tickets: Vec<_> = flags
            .iter()
            .map(|f| queued(flight.enqueue("export", Arc::clone(f)).expect("enqueue")))
            .collect();
        assert_eq!(flight.queued(), 3);
        assert_eq!(flight.load(), 4);

        let order = Arc::new(Mutex::new(Vec::new()));
        // Started last-to-first, so only the tickets' numbers can order them.
        let threads: Vec<_> = tickets
            .into_iter()
            .enumerate()
            .rev()
            .map(|(i, ticket)| {
                let order = Arc::clone(&order);
                std::thread::spawn(move || {
                    let job = ticket.wait().expect("its turn comes");
                    order.lock().unwrap().push(i);
                    std::thread::sleep(Duration::from_millis(20));
                    drop(job);
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(50));
        assert!(order.lock().unwrap().is_empty(), "nobody passes the holder");
        drop(first);
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2]);
        assert_eq!(flight.load(), 0);
    }

    #[test]
    fn begin_does_not_go_ahead_of_a_waiting_ticket() {
        let flight = Arc::new(SingleFlight::new());
        let first = flight.begin("export").expect("begin");
        let ticket = queued(flight.enqueue("export", flag()).expect("enqueue"));
        drop(first);
        match flight.begin("export") {
            Err(error) => assert!(error.contains("already running")),
            Ok(_) => panic!("a ticket is waiting"),
        }
        assert!(ticket.wait().is_some(), "the waiting ticket goes next");
    }

    #[test]
    fn a_cancelled_ticket_wakes_at_once_and_gives_up_its_turn() {
        let flight = Arc::new(SingleFlight::new());
        let _holder = flight.begin("export").expect("begin");
        let mine = flag();
        let ticket = queued(
            flight
                .enqueue("export", Arc::clone(&mine))
                .expect("enqueue"),
        );
        let waiter = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            (ticket.wait().is_none(), started.elapsed())
        });
        std::thread::sleep(Duration::from_millis(30));
        mine.store(true, Ordering::Relaxed);
        flight.wake();
        let (gave_up, took) = waiter.join().unwrap();
        assert!(gave_up, "a raised flag ends the wait");
        assert!(
            took < RECHECK,
            "woken by the cancel, not by the recheck ({took:?})"
        );
        assert_eq!(flight.queued(), 0, "it left the line");
    }

    #[test]
    fn a_dropped_ticket_leaves_the_line_and_the_next_one_goes() {
        let flight = Arc::new(SingleFlight::new());
        let holder = flight.begin("export").expect("begin");
        let dropped = queued(flight.enqueue("export", flag()).expect("enqueue"));
        let next = queued(flight.enqueue("export", flag()).expect("enqueue"));
        drop(dropped);
        assert_eq!(flight.queued(), 1);
        drop(holder);
        assert!(next.wait().is_some());
    }

    #[test]
    fn holds_names_only_the_holder() {
        let flight = Arc::new(SingleFlight::new());
        let first = flag();
        let Ok(Claim::Now(_job)) = flight.enqueue("export", Arc::clone(&first)) else {
            panic!("free");
        };
        let second = flag();
        let _ticket = queued(
            flight
                .enqueue("export", Arc::clone(&second))
                .expect("enqueue"),
        );
        assert!(flight.holds(&first));
        assert!(!flight.holds(&second), "waiting is not holding");
    }

    #[test]
    fn cancel_when_idle_is_a_no_op() {
        let flight = Arc::new(SingleFlight::new());
        flight.cancel();
        assert!(flight.begin("export").is_ok());
    }
}
