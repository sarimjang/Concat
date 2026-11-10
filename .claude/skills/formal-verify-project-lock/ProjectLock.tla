---------------------------- MODULE ProjectLock ----------------------------
(***************************************************************************)
(* Who may edit a project folder: the `concat.lock` protocol between      *)
(* processes (src/crates/concat-host/src/lock.rs) and the claim that sits  *)
(* on top of it (OpenProjects::claim, src/crates/concat-api/src/lib.rs).   *)
(*                                                                         *)
(* One element of Procs is one OS process: a window, `concat --mcp`, the   *)
(* CLI. Each action is one system call the code makes, so TLC tries every  *)
(* order in which two processes' calls can interleave. Unix only (flock,   *)
(* inode compare in same_file); the Windows branches are not modeled.      *)
(*                                                                         *)
(* The six BOOLEAN/number constants below are not chosen by hand: run.sh   *)
(* reads them out of the Rust source on every run (extract_facts.py).      *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Procs,               \* the processes that may open the folder
    Attempts,            \* lock.rs:40   const ATTEMPTS
    RemoveBeforeUnlock,  \* lock.rs:171  Drop: remove_file before unlock?
    CheckSameFile,       \* lock.rs:117  `if !same_file(&file, &path) { continue; }` present?
    IoClaimsWithoutLock, \* lib.rs:189   `Err(lock::LockError::Io(_)) => None` present?
    ExhaustionRefuses,   \* attempts used up -> Held, not Io?
    OwnerWriteFailureRefuses, \* owner write failure unlocks and Refusal::Unsafe?
    MaxSessions,         \* bound: how many times each process opens the project
    MaxInodes            \* bound: how many concat.lock files may ever be created

NoFile == 0          \* no concat.lock at the path
Free   == "free"     \* nobody holds the flock on an inode

VARIABLES
    path,       \* inode named <folder>/concat.lock, or NoFile
    nextInode,  \* the inode the next O_CREAT open will create
    flock,      \* inode -> process holding its exclusive flock, or Free
    pc,         \* where each process is (see the actions)
    fd,         \* inode of the `file` the process has open in acquire/Drop
    attempt,    \* lock.rs:89 `for attempt in 1..=ATTEMPTS`
    sessions    \* how many opens each process has started (bound only)

vars == <<path, nextInode, flock, pc, fd, attempt, sessions>>

\* pc values
\*  "idle"   not trying to open the folder (also: refused, closed, crashed)
\*  "open"   about to OpenOptions..create(true).open(&path)      lock.rs:90-95
\*  "lock"   has `file`, about to try_lock(&file, true)          lock.rs:109
\*  "same"   holds the flock, about to same_file(&file, &path)   lock.rs:117
\*  "held"   acquire returned Ok; claim inserted with Some(lock)  lib.rs:183,191
\*  "nolock" acquire returned Io; claim inserted with None        lib.rs:189,191
\*  "rel2"   inside Drop, between its two calls                   lock.rs:171-175
PCs == {"idle", "open", "lock", "same", "held", "nolock", "rel2"}

TypeOK ==
    /\ nextInode \in Nat \ {0}
    /\ path \in 0..(nextInode - 1)
    /\ DOMAIN flock = 1..(nextInode - 1)
    /\ \A i \in DOMAIN flock : flock[i] \in Procs \cup {Free}
    /\ pc \in [Procs -> PCs]
    /\ fd \in [Procs -> 0..(nextInode - 1)]
    /\ attempt \in [Procs -> 0..Attempts]
    /\ sessions \in [Procs -> 0..MaxSessions]

Init ==
    /\ path = NoFile
    /\ nextInode = 1
    /\ flock = <<>>
    /\ pc = [p \in Procs |-> "idle"]
    /\ fd = [p \in Procs |-> 0]
    /\ attempt = [p \in Procs |-> 0]
    /\ sessions = [p \in Procs |-> 0]

\* The `file` handle is dropped: closing it lets go of any flock on it.
CloseFd(p) == [i \in DOMAIN flock |-> IF flock[i] = p /\ i = fd[p] THEN Free ELSE flock[i]]

(* ---- OpenProjects::claim -> ProjectLock::acquire --------------------- *)

\* studio.rs:8374 (window) or lib.rs:549 (API) calls claim; no claim in
\* this process yet (lib.rs:178), so it calls acquire.
StartClaim(p) ==
    /\ pc[p] = "idle"
    /\ sessions[p] < MaxSessions
    /\ pc' = [pc EXCEPT ![p] = "open"]
    /\ attempt' = [attempt EXCEPT ![p] = 1]
    /\ sessions' = [sessions EXCEPT ![p] = @ + 1]
    /\ UNCHANGED <<path, nextInode, flock, fd>>

\* lock.rs:90-95  open(read, write, create, truncate(false)): one atomic
\* syscall; creates a fresh inode when nothing is at the path.
Open(p) ==
    /\ pc[p] = "open"
    /\ IF path = NoFile
         THEN /\ path' = nextInode
              /\ fd' = [fd EXCEPT ![p] = nextInode]
              /\ nextInode' = nextInode + 1
              /\ flock' = [i \in 1..nextInode |-> IF i = nextInode THEN Free ELSE flock[i]]
         ELSE /\ fd' = [fd EXCEPT ![p] = path]
              /\ UNCHANGED <<path, nextInode, flock>>
    /\ pc' = [pc EXCEPT ![p] = "lock"]
    /\ UNCHANGED <<attempt, sessions>>

\* lock.rs:109-111  try_lock(&file, true): flock(LOCK_EX|LOCK_NB).
TryLock(p) ==
    /\ pc[p] = "lock"
    /\ IF flock[fd[p]] = Free
         THEN /\ flock' = [flock EXCEPT ![fd[p]] = p]
              \* lock.rs:117 - with the check gone, Ok is returned right away
              /\ pc' = [pc EXCEPT ![p] = IF CheckSameFile THEN "same" ELSE "held"]
              /\ UNCHANGED fd
         ELSE \* lock.rs:111 WouldBlock -> Held -> lib.rs:185 Refusal::Elsewhere
              /\ pc' = [pc EXCEPT ![p] = "idle"]
              /\ fd' = [fd EXCEPT ![p] = 0]
              /\ UNCHANGED flock
    /\ UNCHANGED <<path, nextInode, attempt, sessions>>

\* same_file compares the fd's inode with stat(path). Owner-record writing
\* either succeeds and returns a held ProjectLock, or fails and releases the
\* flock before claim refuses; the model explores both outcomes.
SameFile(p) ==
    /\ pc[p] = "same"
    /\ IF path = fd[p]
         THEN \/ /\ pc' = [pc EXCEPT ![p] = "held"]    \* owner write succeeds
                   /\ UNCHANGED <<flock, fd, attempt>>
              \/ /\ flock' = CloseFd(p)                 \* owner write fails
                   /\ fd' = [fd EXCEPT ![p] = 0]
                   /\ pc' = [pc EXCEPT ![p] =
                                IF OwnerWriteFailureRefuses
                                  THEN "idle"
                                  ELSE IF IoClaimsWithoutLock THEN "nolock" ELSE "idle"]
                   /\ UNCHANGED attempt
         ELSE \* lock.rs:118 continue: `file` dropped, its flock goes with it
              /\ flock' = CloseFd(p)
              /\ fd' = [fd EXCEPT ![p] = 0]
              /\ IF attempt[p] < Attempts
                   THEN /\ attempt' = [attempt EXCEPT ![p] = @ + 1]
                        /\ pc' = [pc EXCEPT ![p] = "open"]
                   ELSE \* lock.rs:140 loop exhausted: LockError::Held ->
                        \* lib.rs:185 Refusal::Elsewhere ("idle"); before the
                        \* fix LockError::Io -> lib.rs:189 claim with None
                        /\ attempt' = [attempt EXCEPT ![p] = 0]
                        /\ pc' = [pc EXCEPT ![p] =
                                    IF ~ExhaustionRefuses /\ IoClaimsWithoutLock
                                      THEN "nolock" ELSE "idle"]
    /\ UNCHANGED <<path, nextInode, sessions>>

(* ---- OpenProjects::release -> drop(ProjectLock) ---------------------- *)

\* lib.rs:204-209 release removes the Claim; lock.rs:171 Drop runs.
\* First call of Drop: lock.rs:172 remove_file(path), or, with the two lines
\* swapped, lock.rs:174 unlock(&file).
ReleaseFirst(p) ==
    /\ pc[p] = "held"
    /\ IF RemoveBeforeUnlock
         THEN /\ path' = NoFile        \* removes whatever the path names
              /\ UNCHANGED flock
         ELSE /\ flock' = CloseFd(p)
              /\ UNCHANGED path
    /\ pc' = [pc EXCEPT ![p] = "rel2"]
    /\ UNCHANGED <<nextInode, fd, attempt, sessions>>

\* Second call of Drop.
ReleaseSecond(p) ==
    /\ pc[p] = "rel2"
    /\ IF RemoveBeforeUnlock
         THEN /\ flock' = CloseFd(p)
              /\ UNCHANGED path
         ELSE /\ path' = NoFile
              /\ UNCHANGED flock
    /\ pc' = [pc EXCEPT ![p] = "idle"]
    /\ fd' = [fd EXCEPT ![p] = 0]
    /\ UNCHANGED <<nextInode, attempt, sessions>>

\* A claim made with no lock (lib.rs:189 None) is released with no file work.
ReleaseNoLock(p) ==
    /\ pc[p] = "nolock"
    /\ pc' = [pc EXCEPT ![p] = "idle"]
    /\ UNCHANGED <<path, nextInode, flock, fd, attempt, sessions>>

\* The process dies anywhere: the OS closes its handles, so its flock goes;
\* the concat.lock file stays at the path (lock.rs:18-23).
Crash(p) ==
    /\ pc[p] # "idle"
    /\ flock' = [i \in DOMAIN flock |-> IF flock[i] = p THEN Free ELSE flock[i]]
    /\ pc' = [pc EXCEPT ![p] = "idle"]
    /\ fd' = [fd EXCEPT ![p] = 0]
    /\ attempt' = [attempt EXCEPT ![p] = 0]
    /\ UNCHANGED <<path, nextInode, sessions>>

Next ==
    \E p \in Procs :
        \/ StartClaim(p) \/ Open(p) \/ TryLock(p) \/ SameFile(p)
        \/ ReleaseFirst(p) \/ ReleaseSecond(p) \/ ReleaseNoLock(p) \/ Crash(p)

Spec == Init /\ [][Next]_vars

\* Bound on created inodes (a state constraint, so no behavior is cut short
\* by a disabled action - TLC just stops exploring past it).
InodeBound == nextInode <= MaxInodes + 1

(* ---- Rules --------------------------------------------------------- *)

Editing(p) == pc[p] \in {"held", "nolock"}

\* LockExclusion: at most one process holds a ProjectLock on the folder
\* (acquire returned Ok and Drop has not started).
LockExclusion == Cardinality({p \in Procs : pc[p] = "held"}) <= 1

\* ClaimExclusion: at most one process has the folder claimed, with or
\* without a lock - i.e. at most one process can save over the project.
ClaimExclusion == Cardinality({p \in Procs : Editing(p)}) <= 1

\* HolderOwnsPath: while a process holds the lock, the concat.lock at the
\* path is the very file it locked, so every later opener is refused.
HolderOwnsPath == \A p \in Procs : pc[p] = "held" => path = fd[p]

\* NoOrphanLock: a flock is only ever held by a live process that is in the
\* middle of acquire, holding, or in the middle of Drop - never left behind.
NoOrphanLock ==
    \A i \in DOMAIN flock :
        flock[i] # Free =>
            /\ pc[flock[i]] \in {"same", "held", "rel2"}
            /\ fd[flock[i]] = i

\* FreeWhenAllIdle: once nobody is opening or holding the folder, the next
\* opener can take it (no permanent occupation).
FreeWhenAllIdle ==
    (\A p \in Procs : pc[p] = "idle") =>
        (path = NoFile \/ flock[path] = Free)
=============================================================================
