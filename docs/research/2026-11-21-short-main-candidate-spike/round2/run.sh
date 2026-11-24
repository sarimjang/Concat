#!/bin/bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$ROOT/home" "$ROOT/tmp" "$ROOT/logs"
export HOME="$ROOT/home" TMPDIR="$ROOT/tmp" CARGO_HOME=/Users/slc_javi/.cargo RUSTUP_HOME=/Users/slc_javi/.rustup CARGO_TARGET_DIR="$ROOT/target"
unset CONCAT_JEV_API_KEY
python3 "$ROOT/extract.py"
RUN=$(mktemp -d "$ROOT/logs/round2-attempt.XXXXXX")
export TMPDIR="$RUN/tmp"
mkdir -p "$TMPDIR"
cd "$ROOT/src"
set +e
nice -n19 cargo test --offline --locked -j4 -p concat-project -- --test-threads=1 --nocapture > "$RUN/project.stdout" 2>&1
P=$?
printf '%s\n' "$P" > "$RUN/project.exit"
nice -n19 cargo test --offline --locked -j4 -p concat-core -- --test-threads=1 --nocapture > "$RUN/core.stdout" 2>&1
C=$?
printf '%s\n' "$C" > "$RUN/core.exit"
printf 'logs=%s project exit=%s core exit=%s\n' "$RUN" "$P" "$C"
python3 "$ROOT/summarize.py" > "$RUN/summary.stdout" 2>&1
S=$?
printf '%s\n' "$S" > "$RUN/summary.exit"
if [ "$S" -ne 0 ]; then printf 'summarizer failed: %s\n' "$RUN/summary.stdout"; fi
exit $((P || C || S))
