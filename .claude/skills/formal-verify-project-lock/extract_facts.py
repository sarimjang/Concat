#!/usr/bin/env python3
"""Read the facts ProjectLock.tla depends on out of the Rust source.

Usage: extract_facts.py <repo-root>
Prints TLC constant lines on stdout, one fact per line:
    Attempts = 4
    RemoveBeforeUnlock = TRUE
    CheckSameFile = TRUE
    IoClaimsWithoutLock = TRUE
    ExhaustionRefuses = TRUE
    OwnerWriteFailureRefuses = TRUE
then, on stderr, `fingerprint <sha256>` of the covered code with comments
and whitespace stripped.

Exit 2 when the code no longer has a shape this script recognizes: the
model must be re-read against the code before it says anything.
"""

import hashlib
import re
import sys
from pathlib import Path

LOCK = "src/crates/concat-host/src/lock.rs"
API = "src/crates/concat-api/src/lib.rs"


def fail(why):
    print(
        f"UNRECOGNIZED: {why} - covered code changed shape; re-review ProjectLock.tla "
        f"against the code (see SKILL.md 'When the code changes').",
        file=sys.stderr,
    )
    sys.exit(2)


def block(text, start_pattern, what):
    """The brace-balanced block whose header matches start_pattern."""
    m = re.search(start_pattern, text)
    if not m:
        fail(f"{what} not found")
    i = text.index("{", m.end() - 1)
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return text[m.start() : j + 1]
    fail(f"{what} has unbalanced braces")


def tla(flag):
    return "TRUE" if flag else "FALSE"


def strip(code):
    code = re.sub(r"//[^\n]*", "", code)
    return re.sub(r"\s+", "", code)


def main():
    root = Path(sys.argv[1])
    lock = (root / LOCK).read_text()
    api = (root / API).read_text()

    m = re.search(r"const ATTEMPTS: usize = (\d+);", lock)
    if not m:
        fail("const ATTEMPTS in lock.rs")
    attempts = int(m.group(1))

    acquire = block(
        lock,
        r"pub fn acquire\(folder: &Path, role: &str\)[^{]*\{",
        "ProjectLock::acquire",
    )
    drop = block(lock, r"impl Drop for ProjectLock \{", "impl Drop for ProjectLock")
    same_unix = block(
        lock, r"#\[cfg\(unix\)\]\s*fn same_file\([^)]*\) -> bool \{", "unix same_file"
    )
    claim = block(
        api,
        r"pub fn claim\(&self, path: &str, holder: Holder\)[^{]*\{",
        "OpenProjects::claim",
    )
    release = block(
        api, r"pub fn release\(&self, path: &str\) \{", "OpenProjects::release"
    )

    s_drop = strip(drop)
    rm = s_drop.find("std::fs::remove_file(&self.path)")
    un = s_drop.find("unlock(&file)")
    if rm < 0 or un < 0:
        fail("Drop must call remove_file(&self.path) and unlock(&file)")
    remove_first = rm < un

    s_acq = strip(acquire)
    locked = s_acq.find("try_lock(&file,true)")
    if locked < 0:
        fail("acquire must call try_lock(&file, true)")
    check = s_acq.find("if!same_file(&file,&path){continue;}")
    check_same = check > locked
    if "returnOk(ProjectLock" not in s_acq:
        fail("acquire's Ok return")
    # What acquire returns once the retry loop is used up: the code after
    # the closing brace of the `for attempt` loop that holds the Ok return.
    tail = s_acq[s_acq.rfind("returnOk(ProjectLock") :]
    tail = tail[tail.find("});") + 3 :]
    tail = tail[tail.find("}") + 1 :]
    if "Err(LockError::Held(" in tail:
        exhaustion_refuses = True
    elif "Err(could_not(" in tail:
        exhaustion_refuses = False
    else:
        fail("acquire's return once ATTEMPTS are used up")

    s_claim = strip(claim)
    if "Err(lock::LockError::Io(_))=>None" in s_claim:
        io_claims = True
    elif re.search(r"Err\(lock::LockError::Io\([^)]*\)\)=>(return|Err)", s_claim):
        io_claims = False
    else:
        fail("claim's handling of LockError::Io")
    if (
        "Err(lock::LockError::Held(owner))=>returnErr(Refusal::Elsewhere(owner))"
        not in s_claim
    ):
        fail("claim's handling of LockError::Held")
    owner_write_refuses = (
        "ifletErr(error)=record_owner(&mutfile,&path,text.as_bytes())"
        in s_acq
        and "unlock(&file);returnErr(error);" in s_acq
        and "Err(lock::LockError::Unsafe(why))=>returnErr(Refusal::Unsafe(why))"
        in s_claim
    )
    if ".remove(&key)" not in strip(release):
        fail("release must remove the claim (dropping its ProjectLock)")

    print(f"Attempts = {attempts}")
    print(f"RemoveBeforeUnlock = {tla(remove_first)}")
    print(f"CheckSameFile = {tla(check_same)}")
    print(f"IoClaimsWithoutLock = {tla(io_claims)}")
    print(f"ExhaustionRefuses = {tla(exhaustion_refuses)}")
    print(f"OwnerWriteFailureRefuses = {tla(owner_write_refuses)}")

    covered = "\n".join(
        strip(x)
        for x in (f"ATTEMPTS={attempts}", acquire, drop, same_unix, claim, release)
    )
    print(
        f"fingerprint {hashlib.sha256(covered.encode()).hexdigest()}", file=sys.stderr
    )


if __name__ == "__main__":
    main()
