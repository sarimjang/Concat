#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p isolated/home isolated/tmp isolated/rustup isolated/cargo
export HOME="$PWD/isolated/home" TMPDIR="$PWD/isolated/tmp" RUSTUP_HOME="$PWD/isolated/rustup" CARGO_HOME="$PWD/isolated/cargo"
export RUST_BACKTRACE=0
shasum -a 256 time.rs probe.rs oracle.py run.sh > hashes.sha256
/opt/homebrew/bin/rustc --version > toolchain.txt
/opt/homebrew/bin/python3 --version >> toolchain.txt
nice -n 19 /opt/homebrew/bin/rustc --edition=2021 -C overflow-checks=yes -A dead_code probe.rs -o probe 2>compile.stderr
nice -n 19 /opt/homebrew/bin/python3 oracle.py > test.log 2>&1
