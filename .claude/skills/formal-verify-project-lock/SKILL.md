---
name: formal-verify-project-lock
description: Model-check (TLA+/TLC) the rule that only one Concat process at a time can edit a project folder - the concat.lock protocol in concat-host/src/lock.rs (ProjectLock::acquire, Drop, same_file, ATTEMPTS) and OpenProjects::claim/release in concat-api/src/lib.rs. Use whenever a change touches those files or functions, the window/API callers of claim (studio.rs, concat-api adopt/close), or anything about opening, locking, releasing or taking over a project folder - and before claiming such a change is safe. One command, ~15 s, no cargo build.
---

# Formal verification: one editor per project folder

**Property.** At any moment at most one process - a window, `concat --mcp`, `concat-cli`, a second window - holds a project folder, and once everybody has let go (closed, refused, or crashed) the next opener can take it.

**Harm if broken.** Two processes edit the same project and each saves its own `concat.json` over the other's; the last save wins and the other user's or agent's work is silently lost.

Tests cannot reach this: the break needs two processes' system calls (`open`, `flock`, `stat`, `unlink`) to interleave in one particular order inside microseconds. The model checker tries every order.

## Run it

From the repo root:

```bash
.claude/skills/formal-verify-project-lock/run.sh
```

Needs `java` (any JDK >= 11), `python3`, `curl` the first time. It downloads `tla2tools.jar` **v1.7.4** (TLC 2.19, sha256 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`) to `~/.local/share/tla/` if missing (override with `TLA2TOOLS_JAR=...`). Runs under `nice -n 19`, 1 TLC worker, 512 MB heap, about 15 s. No cargo, no Concat process, writes only to a `mktemp` dir.

| Exit | Meaning |
| --- | --- |
| 0 | `OK`: every rule holds in the bounds; known finding F1 printed as `KNOWN FINDING`, not a failure |
| 1 | `FAIL <check>: invariant X is violated` + counterexample. A rule broke |
| 2 | `UNRECOGNIZED`: the covered code no longer has a shape `extract_facts.py` can read |
| 3 | `STALE`: rules hold, but the covered code changed since the sync commit |

## How the model is tied to the code

- `ProjectLock.tla` - the model. Each action is one system call in the code and carries the `file:line` it stands for.
- `extract_facts.py` - reads four facts out of the current source on every run and feeds them to TLC as constants, so editing the code changes what is checked:
  - `Attempts` <- `const ATTEMPTS` (lock.rs:40)
  - `RemoveBeforeUnlock` <- whether `Drop for ProjectLock` calls `remove_file(&self.path)` before `unlock(&file)` (lock.rs:164-168)
  - `CheckSameFile` <- whether `if !same_file(&file, &path) { continue; }` follows `try_lock(&file, true)` in `acquire` (lock.rs:108-118)
  - `IoClaimsWithoutLock` <- whether `OpenProjects::claim` maps `Err(lock::LockError::Io(_)) => None` (lib.rs:188)
- `fingerprint.txt` - sha256 of the covered code with comments and whitespace removed. Any other edit to the covered functions gives exit 3 until someone re-reads the model against the code.

The four facts are all the script sees. Everything else the model says depends on a human or agent having checked it against the code at the sync commit.

## Coverage record

**Sync commit:** `e47a1051be3c8df0618eeb557b22ee5355620044` (the model was last confirmed to describe the code at this commit; `fingerprint.txt` matches it).

| File | Covered |
| --- | --- |
| `src/crates/concat-host/src/lock.rs` | `ATTEMPTS`, `ProjectLock::acquire` (open / try_lock / same_file / write / retry loop / Io on exhaustion), `impl Drop for ProjectLock`, unix `same_file`, unix `try_lock` / `unlock` (assumed to be `flock(LOCK_EX/LOCK_NB)`) |
| `src/crates/concat-api/src/lib.rs` | `OpenProjects::claim` (lines ~169-198), `OpenProjects::release` (~203-209), `Refusal` |
| Callers, not modeled step by step | `studio.rs` ~8371-8390 (window claim + refusal), `concat-api/src/lib.rs` `adopt` ~548 and `close` ~589, studio.rs ~8523 / ~8655 releases |

### Does my change touch this?

```bash
git diff --name-only e47a1051be3c8df0618eeb557b22ee5355620044 -- \
  src/crates/concat-host/src/lock.rs src/crates/concat-api/src/lib.rs src/crates/concat/src/studio.rs
```

If `lock.rs` or the `OpenProjects` part of `lib.rs` changed, run the check. `run.sh` exit 3 also tells you. A studio.rs or `adopt`/`close` change matters if it claims without going through `OpenProjects::claim`, keeps editing after a refusal, or forgets to `release`.

## What is checked

Model: N processes, one folder, the file `<folder>/concat.lock` as an inode that can be created, unlinked and re-created, an exclusive non-blocking `flock` per inode, and a crash at any point (the OS drops the process's locks; the file stays).

| Check | Bounds | Rules |
| --- | --- | --- |
| `two-processes` | 2 processes, each opens the project up to 5 times, <= 10 lock files ever created | `TypeOK`, `LockExclusion`, `HolderOwnsPath`, `NoOrphanLock`, `FreeWhenAllIdle` |
| `three-processes` | 3 processes, 2 opens each, <= 6 lock files | same |
| `F1-claim` | as `two-processes` | `ClaimExclusion` (known finding, see below) |

- `LockExclusion`: at most one process has a `ProjectLock` (acquire returned Ok, Drop not started).
- `HolderOwnsPath`: while a process holds the lock, `concat.lock` at the path is the very file it locked - why every later opener is refused. It usually breaks first, a few steps before `LockExclusion`.
- `NoOrphanLock`: a flock is only held by a live process in the middle of acquire, holding, or in the middle of Drop.
- `FreeWhenAllIdle`: when nobody is opening or holding, the folder can be taken (no permanent occupation, no deadlock).
- `ClaimExclusion`: at most one process has the folder claimed in `OpenProjects`, with or without a lock.

## Known finding F1 (open, not fixed)

`ClaimExclusion` fails. Counterexample, in the code's words (two processes, 42 states in the TLC trace):

1. Process A opens the project: `acquire` creates `concat.lock` (file #1), locks it, `same_file` ok -> holds it.
2. Process B calls `claim` -> `acquire`, opens `concat.lock` (file #1) - not yet locked by B.
3. A closes the project: `Drop` removes `concat.lock`, unlocks file #1. A opens it again: creates file #2, locks it, holds it.
4. B's `try_lock` on file #1 succeeds (nobody holds #1 any more); `same_file` sees the path is now file #2 -> `continue`.
5. Steps 2-4 repeat until B has used all `ATTEMPTS` (4).
6. `acquire` returns `LockError::Io("another process kept taking and letting go of it")` (lock.rs:134).
7. `claim` maps `LockError::Io(_)` to `None` (lib.rs:188 - commented as "a read-only folder") and returns `Ok(())`. B now edits the project with no lock while A holds file #2. Two editors.

Likelihood: low - A must close and reopen the project four times inside one `acquire` call of B's (microseconds per attempt), e.g. a scripted agent looping open/close. The model shows it is reachable, not that it is common. A fix would distinguish "kept taking and letting go" from a genuine I/O failure in `claim` (refuse instead of claiming with `None`). Do not weaken `ClaimExclusion` to make this pass. When the code is fixed, `run.sh` prints `PASS F1-claim ... finding F1 looks fixed`; then delete this section and move F1-claim into the must-pass list in `run.sh`.

`run.sh` only treats F1 as known when the broken state has the second editor in `pc = "nolock"`. Two processes both in `"held"` is reported as `FAIL`.

## Reading a failure: real bug or modeling error?

Read every TLC result with the pstack `/pstack:statechart` skill (give it `ProjectLock.tla` and the `<check>.cfg` that sits next to the `<check>.log` the run printed): it tells each violation as its shortest path in plain words, and when the check passes it draws how the folder moves between states. Then:

1. Translate each `State n: <Action ...>` to the code line in that action's comment in `ProjectLock.tla`.
2. Ask, for each step: can the real code do this, at this point, in this order? Two processes really can interleave between any two system calls. One process cannot - its steps are in program order.
3. It is a **real bug** if every step maps to code and to an interleaving the OS allows. Report it with the steps in the code's words (like F1 above). Do not change the rule or the bounds to make it go away, and do not change product code unless the user asks.
4. It is a **modeling error** if a step does something the code cannot (e.g. two system calls merged that the code makes separately, a lock kept after `file` is dropped, a crash that removes the file). Fix `ProjectLock.tla` and say what you fixed.

Exit 2 (`UNRECOGNIZED`) is never a bug report - it means the code moved out from under the extractor. Read the code, then update `ProjectLock.tla` and `extract_facts.py` together.

## When the code changes on purpose

1. Read the diff of the covered functions against the sync commit.
2. Update `ProjectLock.tla` so each action is still one system call with the right `file:line`; add a variable if the change adds state (e.g. a new lock, a second file). Keep every existing rule.
3. If the change is one of the four facts, `extract_facts.py` already follows it. If it adds a new decision (a new branch in `claim`, a new retry condition), add a fact for it.
4. Run `run.sh`. On `STALE` (exit 3) with all rules holding, and only after you confirmed the model describes the new code: run `run.sh --rehash`, then change the sync commit above to the new `git rev-parse HEAD`. Never move the sync commit without that re-read.

If several changes landed without rechecking, `/pstack:maintain-formal-verification-skill` brings this verification back in line.

## Scope and assumptions

- Verified only inside the bounds above (2 processes x 5 opens, 3 processes x 2 opens). A pass is not a proof for more processes or opens.
- `run.sh` passes `-deadlock` to TLC: every process has a bounded number of opens, so states where all have stopped are expected, not deadlocks. "No permanent occupation" is checked by `FreeWhenAllIdle` and `NoOrphanLock` instead; there is no liveness (fairness) property.
- Unix only: `flock` semantics and the inode compare in unix `same_file`. The Windows branches (`LockFileEx` on one byte, `same_file` = `path.exists()`, `PermissionDenied` retry) are not modeled.
- Assumes the file system honours `flock` and that `open`/`flock`/`stat`/`unlink` succeed. Every other `LockError::Io` (read-only folder, `ENOLCK`, a failed write) is out of scope; note that each of them also ends in a claim with no lock (lib.rs:188).
- The write of pid/role into the file (lock.rs:119-128) is folded into the Ok step: it changes bytes, never the path or a lock.
- One folder, one canonical path. `key_of` canonicalization, symlinks or two spellings of one folder are not modeled.
- The in-process layer (window and API sharing one `Mutex<BTreeMap>` in `OpenProjects`) is assumed serialized and is not modeled; `Refusal::Here` is not checked.
- Not covered: what a refused caller does next (studio.rs / `adopt` error paths), autosave, export jobs, the `Session` itself.
