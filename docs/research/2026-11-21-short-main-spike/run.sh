#!/bin/bash
set -u
ROOT="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$ROOT/home" "$ROOT/tmp" "$ROOT/logs"
export HOME="$ROOT/home" TMPDIR="$ROOT/tmp" CARGO_HOME=/Users/slc_javi/.cargo RUSTUP_HOME=/Users/slc_javi/.rustup CARGO_TARGET_DIR="$ROOT/target"
unset CONCAT_JEV_API_KEY
cd "$ROOT/src"
set +e
nice -n19 cargo test --offline --locked -j4 -p concat-project spike_ -- --test-threads=1 --nocapture > "$ROOT/logs/project.stdout" 2>&1
P=$?
printf '%s\n' "$P" > "$ROOT/logs/project.exit"
nice -n19 cargo test --offline --locked -j4 -p concat-core spike_ -- --test-threads=1 --nocapture > "$ROOT/logs/core.stdout" 2>&1
C=$?
printf '%s\n' "$C" > "$ROOT/logs/core.exit"
printf 'project exit=%s core exit=%s\n' "$P" "$C"
exit $((P || C))
