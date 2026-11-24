#!/bin/bash
set -euo pipefail
ROOT=/private/tmp/concat-jev-final.UZ7EMB
REPO='/Users/slc_javi/My Projects/app_develop/repo-study/Concat'
mkdir -p "$ROOT/home" "$ROOT/tmp" "$ROOT/logs"
export HOME="$ROOT/home" TMPDIR="$ROOT/tmp" CARGO_HOME=/Users/slc_javi/.cargo RUSTUP_HOME=/Users/slc_javi/.rustup
export SKIA_BINARIES_URL=file:///private/tmp/concat-jev-settings.Bz6L9r/skia-cache.tar.gz
export ORT_CACHE_DIR=/private/tmp/concat-jev-settings.Bz6L9r/native-deps/ort-cache
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset CONCAT_JEV_API_KEY CONCAT_API_ADDRESS CONCAT_API_TOKEN CONCAT_MCP_ROOTS CONCAT_MCP_MODE
cd "$REPO/src"
POLICY='(version 1)(allow default)(deny network*)(allow network-bind)(allow network-inbound (local ip "*:*"))(allow network-outbound (remote ip "localhost:*"))(allow network* (local unix-socket))'
run() {
 local name="$1"; shift
 set +e
 /usr/bin/sandbox-exec -p "$POLICY" nice -n 19 "$@" > "$ROOT/logs/$name.log" 2>&1
 local code=$?
 set -e
 printf '%s\n' "$code" > "$ROOT/logs/$name.exit"
 printf '%s exit=%s\n' "$name" "$code"
 return "$code"
}
run mcp-jev cargo test --offline --locked -j 4 -p concat-mcp --test e2e jev_status_reads_the_agents_key_and_leaves_no_trace -- --test-threads=1 --nocapture
run related-tests cargo test --offline --locked -j 4 -p concat-host -p concat-api -p concat --features concat-api/schema -- --test-threads=1
run mcp-unit cargo test --offline --locked -j 4 -p concat-mcp --lib -- --test-threads=1
run app-check cargo check --offline --locked -j 4 -p concat
run app-build cargo build --offline --locked -j 4 -p concat
