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
| 0 | `OK`: every rule holds in the bounds |
| 1 | `FAIL <check>: invariant X is violated` + counterexample. A rule broke |
| 2 | `UNRECOGNIZED`: the covered code no longer has a shape `extract_facts.py` can read |
| 3 | `STALE`: rules hold, but the covered code changed since the sync commit |

## How the model is tied to the code

- `ProjectLock.tla` - the model. Each action is one system call in the code and carries the `file:line` it stands for.
- `extract_facts.py` - reads six facts out of the current source on every run and feeds them to TLC as constants, so editing the code changes what is checked:
  - `Attempts` <- `const ATTEMPTS` (lock.rs:40)
  - `RemoveBeforeUnlock` <- whether `Drop for ProjectLock` calls `remove_file(&self.path)` before `unlock(&file)` (lock.rs:171-175)
  - `CheckSameFile` <- whether `if !same_file(&file, &path) { continue; }` follows `try_lock(&file, true)` in `acquire` (lock.rs:109-119)
  - `IoClaimsWithoutLock` <- whether `OpenProjects::claim` maps `Err(lock::LockError::Io(_)) => None` (lib.rs:189)
  - `ExhaustionRefuses` <- whether `acquire`, once `ATTEMPTS` are used up, returns `Err(LockError::Held(..))` (refused by `claim` as `Refusal::Elsewhere`) rather than `Err(could_not(..))` = `Io`
  - `OwnerWriteFailureRefuses` <- whether owner-record failure explicitly unlocks and returns `LockError::Unsafe`, and `claim` maps that to `Refusal::Unsafe` rather than a no-lock claim
- `fingerprint.txt` - sha256 of the covered code with comments and whitespace removed. Any other edit to the covered functions gives exit 3 until someone re-reads the model against the code.

The five facts are all the script sees. Everything else the model says depends on a human or agent having checked it against the code at the sync commit.

## Coverage record

**Sync commit:** `b293ce22fdd7c8a897b6b687e92e558e1ec1058a` (the model was last confirmed to describe the code at this commit; `fingerprint.txt` matches it).

| File | Covered |
| --- | --- |
| `src/crates/concat-host/src/lock.rs` | `ATTEMPTS`, `ProjectLock::acquire` (open / try_lock / same_file / write / retry loop / Held on exhaustion), `impl Drop for ProjectLock`, unix `same_file`, unix `try_lock` / `unlock` (assumed to be `flock(LOCK_EX/LOCK_NB)`) |
| `src/crates/concat-api/src/lib.rs` | `OpenProjects::claim` (lines ~169-201), `OpenProjects::release` (~204-210), `Refusal` |
| Callers, not modeled step by step | `studio.rs` ~8371-8390 (window claim + refusal), `concat-api/src/lib.rs` `adopt` ~548 and `close` ~589, studio.rs ~8523 / ~8655 releases |

### Does my change touch this?

```bash
git diff --name-only 1d201e5f082f250b7f186b62b2f4f0f387e71499 -- \
  src/crates/concat-host/src/lock.rs src/crates/concat-api/src/lib.rs src/crates/concat/src/studio.rs
```

If `lock.rs` or the `OpenProjects` part of `lib.rs` changed, run the check. `run.sh` exit 3 also tells you. A studio.rs or `adopt`/`close` change matters if it claims without going through `OpenProjects::claim`, keeps editing after a refusal, or forgets to `release`.

## What is checked

Model: N processes, one folder, the file `<folder>/concat.lock` as an inode that can be created, unlinked and re-created, an exclusive non-blocking `flock` per inode, and a crash at any point (the OS drops the process's locks; the file stays).

| Check | Bounds | Rules |
| --- | --- | --- |
| `two-processes` | 2 processes, each opens the project up to 5 times, <= 10 lock files ever created | `TypeOK`, `LockExclusion`, `HolderOwnsPath`, `NoOrphanLock`, `FreeWhenAllIdle`, `ClaimExclusion` |
| `three-processes` | 3 processes, 2 opens each, <= 6 lock files | same |

- `LockExclusion`: at most one process has a `ProjectLock` (acquire returned Ok, Drop not started).
- `HolderOwnsPath`: while a process holds the lock, `concat.lock` at the path is the very file it locked - why every later opener is refused. It usually breaks first, a few steps before `LockExclusion`.
- `NoOrphanLock`: a flock is only held by a live process in the middle of acquire, holding, or in the middle of Drop.
- `FreeWhenAllIdle`: when nobody is opening or holding, the folder can be taken (no permanent occupation, no deadlock).
- `ClaimExclusion`: at most one process has the folder claimed in `OpenProjects`, with or without a lock.

## Fixed finding F1 (concat-egy.2.5)

`ClaimExclusion` used to fail: a second process B whose `acquire` lost the file `ATTEMPTS` (4) times in a row to A closing and reopening the project got `LockError::Io("another process kept taking and letting go of it")`, and `claim` mapped every `Io` to `None` (the read-only path) and returned `Ok` - two editors, B with no lock. `acquire` now ends an exhausted loop with `LockError::Held` with an unknown owner, so `claim` refuses with `Refusal::Elsewhere`; only a genuine `Io` (the file cannot be made or locked) still claims with no lock. `ClaimExclusion` is in the must-pass list of both checks; `ExhaustionRefuses = FALSE` (the old code) brings the 42-state counterexample back as a plain `FAIL`. Do not weaken `ClaimExclusion` to make a change pass.

## Fixed finding F2 (concat-egy.2.10)

Owner-record writing used to return `LockError::Io` after the OS lock had already been taken. `OpenProjects::claim` treated every `Io` as a read-only folder and registered a no-lock claim, so a metadata write failure could create an editor without cross-process exclusion. The code now unlocks and returns `LockError::Unsafe`; claim refuses it. `OwnerWriteFailureRefuses = FALSE` lets TLC explore the former no-lock branch and violates `ClaimExclusion`.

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
- Assumes the file system honours `flock` and that `open`/`flock`/`stat`/`unlink` succeed. Every other `LockError::Io` (read-only folder, `ENOLCK`, a failed write) is out of scope; note that each of them still ends in a claim with no lock (lib.rs:189).
- Owner-record writing is modeled as nondeterministic success or failure. Success enters `held`; failure releases the fd/flock and, when `OwnerWriteFailureRefuses` is true, returns idle/refused rather than `nolock`.
- One folder, one canonical path. `key_of` canonicalization, symlinks or two spellings of one folder are not modeled.
- The in-process layer (window and API sharing one `Mutex<BTreeMap>` in `OpenProjects`) is assumed serialized and is not modeled; `Refusal::Here` is not checked.
- Not covered: what a refused caller does next (studio.rs / `adopt` error paths), autosave, export jobs, the `Session` itself.
