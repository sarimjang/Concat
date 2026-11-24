#!/bin/bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
export HOME="$ROOT/home" TMPDIR="$ROOT/tmp" CARGO_HOME=/Users/slc_javi/.cargo RUSTUP_HOME=/Users/slc_javi/.rustup
unset CONCAT_JEV_API_KEY
mkdir -p "$HOME" "$TMPDIR"
cd "$ROOT"
nice -n 19 rustc --edition=2024 --test probe.rs -o probe-tests > build.log 2>&1
nice -n 19 ./probe-tests --test-threads=1 --nocapture > test.log 2>&1
printf 'compile=0 tests=0\n'
