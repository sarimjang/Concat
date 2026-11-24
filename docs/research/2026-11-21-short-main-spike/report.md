# Time-floor executable spike

Rerun: `bash /private/tmp/concat-time-spike.zPaWUS/run.sh`.
Initial preparation: `python3 prepare.py` (one-time; refuses existing src). The final copied sources already include final tests. No repository product files edited. Repo AGENTS instructions reviewed from supplied context; `bd prime` executed and beads skill read; parent owns concat-2yg.7, no issue mutation.

Commands (cwd scratch/src): `nice -n19 cargo test --offline --locked -j4 -p concat-project spike_ -- --test-threads=1 --nocapture` and same with `-p concat-core`. HOME/TMPDIR/target isolated, CARGO_HOME=/Users/slc_javi/.cargo, RUSTUP_HOME=/Users/slc_javi/.rustup; CONCAT_JEV_API_KEY unset. Final exits 0/0; project 2 passed (375 filtered), core 1 passed (75 filtered). No native build, network, provider, real app, or render operation.

## Actual observations
- Private actual Retime::new/at/carried and carry execute in copied linked_retime module. Injected main 1/60 -> 1/120: Text/Layer/Video remain at start 0, duration/end 0.01666666666666667, past injected new end 0.00833333333333333. Video speed remains 1 (rate-valid). This is a synthetic future premise, not a demonstrated reachable existing editor state; no Module kind exists.
- Controls 1/30 -> 1/60 and 1 -> 0.5: all three types contained, end equals new end; Video speed 2.
- Direct serde roundtrip of injected short ordinary Text/Layer/Video preserves 0.00833333333333333. Actual tidy and document serialization + scratch disk write/read + Editor::from_document restore 0.01666666666666667 for all three.
- Reachable AddTextClip requesting 1/120 produces 1/60; undo removes it, redo restores 1/60, document reopen retains 1/60. History tested for Text only.
- Reachable SetClipSpeed(2,ripple=true) on reopened ordinary Video returns applied=true and retains duration 1/60. Video fixture has synthetic metadata-only media; no actual media decoding.

## Extracted export function harness
Exact timeline_extent plus quantise/quantise_at source text executes in actual concat-core test module using actual Rational and FrameRate. ExportClip stub has only start/duration; no arithmetic rewritten. Source text and extraction SHA256 saved separately. This is NOT a full export-module/integration/end-to-end/render test.

| case | fps | origin | spans (start,duration) | actual end | frames |
|---|---:|---:|---|---|---:|
| sole short |30|0|(0,1/120)|0/1|0|
| sole short |120|0|(0,1/120)|1/120|1|
| mixed terminal off-grid |30|0|(0,1),(1.01,1/120)|1/1|30|
| mixed terminal off-grid |120|0|(0,1),(1.01,1/120)|61/60|122|
| exact end |30|0|(0,1)|1/1|30|
| nonzero origin |30|.02|(.02,1/30)|1/30|1|
| nonzero origin |120|.02|(.02,1/120)|1/30|4|

Frame counts do not establish rendering/visibility. Document disk roundtrip is not real application save workflow. No new carry policy implemented.

## Evidence
`logs/*.stdout`, `logs/*.exit`: final outcomes. `logs/attempt1/`: initial project exit101 (1 pass/1 fail), core exit0. Initial Video fixture had no media identity and document reader dropped it; corrected fixture supplies metadata-only media. No product change was made to correct that fixture. `project_tests.rs` / `extent_tests.rs`: tests. `provenance.json`: pre-injection hashes of current dirty source copy (excludes target/.git); `extraction.json` and `*.source.rs`: exact extracted functions. `final-hashes.json`: final test/source/runner hashes. `results.json`: machine-readable summary. Advisor reviewed handoff claims; requested explicit scope/evidence qualifications incorporated.
