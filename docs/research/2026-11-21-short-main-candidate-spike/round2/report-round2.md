# Round 2 — specialized prototype duplicate routing seam

Status: **isolated command seam demonstrated, not policy ready or Studio-integrated**. No generic MatchClip timing change, no ordinary AddTextClip floor change, no actual Module/clock DAG, paste matrix, live export, network, git, or repository writes. Parent retains issue ownership.

Runner: `bash /private/tmp/concat-candidate-spike.2z85kp/run.sh`. Same isolated HOME/TMPDIR/target (final runner uses per-attempt TMPDIR to retain disk fixtures), CARGO_HOME=/Users/slc_javi/.cargo, RUSTUP_HOME=/Users/slc_javi/.rustup, unset CONCAT_JEV_API_KEY. From scratch/src: `nice -n19 cargo test --offline --locked -j4 -p concat-project -- --test-threads=1 --nocapture`, then same for concat-core. Full stdout/exits under logs/round2-attempt.*; prior attempts unchanged. round1-preserved contains pre-round2 top-level artifacts, source and logs, additionally to parent's frozen evidence.

## New seam

Copied commands/mod.rs adds test-only, nonserialized `Command::PrototypeDuplicateShort { source_id }`, dispatched via actual Editor::apply/history and existing Batch staging. It accepts only policy-marked, positive short Text/Layer/Video with no prototypeMain field and an existing lane. It clones authoritative source state before placement, preserves timing/marker/all payload fields, asks existing nearest_free_start using actual short duration, mints a new identity and inserts the clone. Source is not modified. It uses a provisional existing CannotMerge rejection, not a proposed public error API. The test-only command has no caller in Studio; a future explicit routing seam is still required there. Not a generic arbitrary-clip import or relaxed ordinary Add* operation.

## Executed coverage

Three additional tests, beyond unchanged old duplicate characterization:
- Text, Layer and Video after actual main carry 1/60->1/120; three consecutive duplicates of each (9 copies). Assert fresh ID, exact duration, marker/payload equality, immutable original/immediate source, start at predecessor end, and actual placement nonoverlap. Each duplicate is one Editor history step; Undo restores full pre-command document and removes new ID; Redo restores full post-command document.
- Main removed via RemoveClips(ripple=false), linkage=true. Disk write/read and Editor::from_document preserve all nine copies (duplication occurs before removal/reopen; no new duplicate command after reopen), their exact short timings, Video engine source coverage and version3 requirement. Ripple=true deletion not tested.
- Exact 1/120 gap followed by an obstacle: specialized placement fits short clone where an ordinary 1/60 placement would not fit. A Batch with valid then invalid prototype duplicate returns error and preserves project document (mint rollback is not asserted).
- Unmarked ordinary source is rejected by specialized route without project mutation; original AddTextClip+MatchClip still floors requested 1/120 to 1/60 and saves v2.
- Original `candidate_duplicate_characterization` remains unchanged and passes, proving current Studio-style Text AddTextClip+MatchClip STILL expands marked duplicate to 1/60. This is deliberate retained proof, not fixed UI behavior.

## Stronger engine measurement exposed rounding

Calling actual `source_map::engine_clip(c).source_duration()` disproved an initial exact-1/60 assumption. Engine adapter documents microsecond rounding (source_map.rs:24-38), distinct from export's frame-grid conversion.

| Timing / speed | duration*speed | Actual engine source_duration |
|---|---:|---:|
| 1/60, speed1 | 1/60 | 16667/1000000 |
| 1/120, speed2 | 1/60 | 8333/500000 = 16666/1000000 |
| 1/240, speed4 | 1/60 | 4167/250000 = 16668/1000000 |

Thus real engine coverage is NOT invariant across carry (baseline->speed2 loses 1 microsecond; baseline->speed4 gains 1 microsecond). Specialized duplicates preserve source engine coverage exactly, including after reopen. Tests assert these measured rational values and exact duplicate/source agreement; no production rounding code changed. No decoded-media fidelity claim.

## Runs / failures

First round2 attempt JkepAf: project 380 pass / 2 fail, core pass. Both failures were the overly strong engine exact-1/60 assertion, not duplicate placement. Full logs retained. Its summarizer also encountered UnicodeDecodeError because incremental diff read unchanged binary assets as text; fixed by skipping byte-identical files. Tests then assert actual rational rounding values and equality to authoritative source. XzANtA: project 382 tests passed, core 76 tests +2 doctests passed, exits0/0. Final rerun recorded separately in results.json.

## Artifacts / limits

scratch.diff is full copied product-source delta against original baseline; round2-incremental.diff includes source and external harness/runner changes against round1-preserved. baseline-hashes.json / final-hashes.json, preservation.json and results.json record provenance, current round, observations and runs. report.md remains round1 report; use this report for round2 conclusions.

Untested: real Studio route/selection/locked-track handling, original Video/Layer UI duplicate command sequences, cross-timeline paste, trim/split/curves/freeze/redaction, ripple=true deletion, schema migration as final product, module ownership clocks, exporter/render/mux. No full M3 validation. The seam does not remove the legacy duplicate blocker until an authorized product routing design exists; engine rounding remains an explicit policy caveat.
