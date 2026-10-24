#!/usr/bin/env bash
# Model-checks the concat.lock / OpenProjects::claim protocol against the
# facts read out of the current Rust source. One command, ~20 s, no cargo.
#
#   .claude/skills/formal-verify-project-lock/run.sh            # check
#   .claude/skills/formal-verify-project-lock/run.sh --rehash   # after re-review: accept the covered code
#
# Exit: 0 all rules hold (known finding F1 reported, not failed)
#       1 a rule is broken - counterexample printed
#       2 covered code changed shape; extract_facts.py cannot read it
#       3 rules hold, but the covered code changed since the sync commit
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(git -C "$HERE" rev-parse --show-toplevel)"
TLA_VERSION="1.7.4"
TLA_SHA256="936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
JAR="${TLA2TOOLS_JAR:-$HOME/.local/share/tla/tla2tools-$TLA_VERSION.jar}"

if [[ ! -f "$JAR" ]]; then
  echo "fetching tla2tools $TLA_VERSION -> $JAR"
  mkdir -p "$(dirname "$JAR")"
  curl -fsSL -o "$JAR" "https://github.com/tlaplus/tlaplus/releases/download/v$TLA_VERSION/tla2tools.jar"
fi
if [[ "$(shasum -a 256 "$JAR" | cut -d' ' -f1)" != "$TLA_SHA256" ]]; then
  echo "tla2tools.jar at $JAR is not v$TLA_VERSION (sha256 mismatch)"
  exit 2
fi
command -v java >/dev/null || {
  echo "java not found (any JDK >= 11)"
  exit 2
}

WORK="$(mktemp -d "${TMPDIR:-/tmp}/concat-lock-tlc.XXXXXX")"
cp "$HERE/ProjectLock.tla" "$WORK/"

set +e
FACTS="$(python3 "$HERE/extract_facts.py" "$REPO" 2>"$WORK/facts.err")"
rc=$?
set -e
cat "$WORK/facts.err" | grep -v '^fingerprint ' || true
[[ $rc -eq 0 ]] || exit 2
FINGERPRINT="$(sed -n 's/^fingerprint //p' "$WORK/facts.err")"

if [[ "${1:-}" == "--rehash" ]]; then
  echo "$FINGERPRINT" >"$HERE/fingerprint.txt"
  echo "fingerprint.txt updated; now set the sync commit in SKILL.md to $(git -C "$REPO" rev-parse HEAD)"
  exit 0
fi

echo "facts read from the source:"
echo "$FACTS" | sed 's/^/  /'

# name | processes | opens per process | inode bound | invariants
CHECKS=(
  "two-processes|{p1, p2}|5|10|TypeOK LockExclusion HolderOwnsPath NoOrphanLock FreeWhenAllIdle"
  "three-processes|{p1, p2, p3}|2|6|TypeOK LockExclusion HolderOwnsPath NoOrphanLock FreeWhenAllIdle"
  "F1-claim|{p1, p2}|5|10|ClaimExclusion"
)

failed=0
for check in "${CHECKS[@]}"; do
  IFS='|' read -r name procs sessions inodes invariants <<<"$check"
  cfg="$WORK/$name.cfg"
  {
    echo "SPECIFICATION Spec"
    echo "CONSTANTS"
    echo "  Procs = $procs"
    echo "$FACTS" | sed 's/^/  /'
    echo "  MaxSessions = $sessions"
    echo "  MaxInodes = $inodes"
    echo "CONSTRAINT InodeBound"
    echo "INVARIANTS $invariants"
  } >"$cfg"
  log="$WORK/$name.log"
  (cd "$WORK" && nice -n 19 java -Xmx512m -XX:+UseParallelGC -cp "$JAR" tlc2.TLC \
    -deadlock -workers 1 -config "$cfg" -metadir "$WORK/states-$name" ProjectLock.tla) >"$log" 2>&1 || true
  stats="$(grep -E 'distinct states found' "$log" | tail -1)"
  broken="$(sed -n 's/^Error: Invariant \(.*\) is violated.*/\1/p' "$log" | head -1)"
  if grep -q "Model checking completed. No error has been found." "$log"; then
    if [[ "$name" == F1-* ]]; then
      echo "PASS  $name: ClaimExclusion now holds - finding F1 looks fixed; update SKILL.md ($stats)"
    else
      echo "PASS  $name ($stats)"
    fi
  elif [[ -n "$broken" ]]; then
    # F1 is only the known finding when the second editor got there with no
    # lock (pc "nolock"); two "held" processes is a new, real break.
    if [[ "$name" == F1-* && "$broken" == "ClaimExclusion" ]] &&
      grep -E '^/\\ pc = ' "$log" | tail -1 | grep -q '"nolock"'; then
      echo "KNOWN FINDING F1 still present: ClaimExclusion broken - a claim can succeed with no lock (see SKILL.md). trace: $log"
    else
      echo "FAIL  $name: invariant $broken is violated. Counterexample ($log):"
      sed -n '/^Error: The behavior up to this point is:/,/^[0-9]* states generated/p' "$log" |
        grep -E '^State [0-9]+|^/\\ (pc|path|fd|flock) '
      failed=1
    fi
  else
    echo "ERROR $name: TLC did not finish. Log: $log"
    tail -20 "$log"
    failed=1
  fi
done

[[ $failed -eq 0 ]] || exit 1
if [[ "$FINGERPRINT" != "$(cat "$HERE/fingerprint.txt" 2>/dev/null)" ]]; then
  echo "STALE: the covered code changed since the sync commit in SKILL.md. Re-read ProjectLock.tla"
  echo "       against it (SKILL.md 'When the code changes'), then run: $0 --rehash"
  exit 3
fi
echo "OK: all rules hold within the bounds; model in sync with the covered code."
