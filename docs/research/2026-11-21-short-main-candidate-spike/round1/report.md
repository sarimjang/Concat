# Second isolated timing candidate experiment

**Candidate carry behavior demonstrated in tested fixtures; not policy-ready because short Text duplication expands duration.** This is not full M3 validation, a genuine Module implementation, or a final wire schema.

Run: `bash /private/tmp/concat-candidate-spike.2z85kp/run.sh`

The runner invokes, from scratch `src`, `nice -n19 cargo test --offline --locked -j4 -p concat-project -- --test-threads=1 --nocapture` and the same for concat-core. HOME, TMPDIR and target are isolated under this scratch; CARGO_HOME=/Users/slc_javi/.cargo, RUSTUP_HOME=/Users/slc_javi/.rustup; CONCAT_JEV_API_KEY unset. No network/download/provider/app/git operation or native export build. Parent owns concat-2yg.8; no issue changes.

## Source changes and evidence

Current repository src copied to src and unchanged baseline snapshot before edits. Modified copied product files: concat-project/src/model.rs, commands/linked_retime.rs, commands/properties.rs, doc.rs; concat-core/src/lib.rs test inclusion. All under scratch/src/crates. Exact unified changes: scratch.diff (generated without git). External test/harness sources: project_tests.rs, extent_tests.rs, core_harness.rs, legacy_harness.rs. Generated function excerpts and extraction.json retain hashes. baseline-hashes.json and final-hashes.json record source/artifacts. preservation.json compares repository src against the captured baseline and prior spike's saved final-hash paths. It does not claim a full before/after hash of every previous spike file. Prior spike /private/tmp/concat-time-spike.zPaWUS only read.

Every run retains separate logs/attempt.*/{project,core}.{stdout,exit}; results.json records exits, counts, observations. Initial glvuUW run: project 1 pass/1 fail; core passed. The fixture accidentally reused the main lane for Text, so no linked carry occurred. Replaced fixture lane construction with actual AddTrack and asserted distinct IDs; no carry policy workaround. Subsequent runs passed. Latest full suite: project 379 unit tests; core 76 unit tests and 2 doctests. A green characterization test records duplication failure; green suites do not mean the policy meets every requirement.

## Tested behavior

- Marked main uses Clip.extra `prototypeMain=true` plus `prototypeTimingPolicy=short-carry-v1`; carried children retain only timing policy. These are temporary experiment tags, not module membership, ownership, or a clock DAG.
- Real SetClipSpeed + make_room + Retime/carry: 1/60 -> 1/120 -> 1/240. Text, Layer, Video positive intervals start at zero and end at the new main end; next-main start equals that end. Video speed 2 then 4, duration*speed remains 1/60. Synthetic media metadata only; no decoded source fidelity claim.
- Carried minimum is min(ordinary minimum,new main duration), duration capped to window and start bounded within window. Ordinary carry path unchanged. Rate overflow still returns None (existing ripple fallback); it is not silently clamped or promoted to a new top-level command error. Marked SetClipSpeed explicitly rejects invalid/out-of-range rates using a provisional existing CannotMerge error variant, not a proposed API.
- Actual tidy, Undo/Redo, document serialization, disk write/read and Editor::from_document preserve marked short children. Main deletion tested specifically with RemoveClips(ripple=false), linkage=true; retained short Text/Layer/Video reopen without main and require version 3. Ripple=true main deletion is NOT validated and can intentionally delete linked Text.
- Marker presence anywhere in serialized content conservatively requires version 3 and prototypeRequires=short-carry-v1, including after main deletion. Unmarked legacy remains v2. Reader rejects unknown marker, v4, marked v2, zero/negative marked durations. Unsupported prototypeRequires rejected in code; not separately tested. Direct arbitrary in-memory invalid marked states can still be normalized by tidy; no global state-validation gate was implemented.
- Original source-extracted migrate function runs unchanged in a nested test and rejects v3 before migrations. This is the retained reader gate, not the old application's full load workflow.
- Ordinary fixture stays at 1/60 and writes v2; full existing project/core suites pass.

## Concrete blocker: duplication

Executed Text sequence from studio/menus.rs::place_copy: AddTextClip then MatchClip. Marker survives but duplicate becomes **1/60**, not source 1/120, because placement floors before matching and matching retains destination timing. Undo/Redo and document reopen preserve that inflated duration. This is a discovered indirect path, not fixed by expanding scope. Full Studio duplication was not executed; project command sequence only. Video/Layer duplication, paste, trim, split, speed curves, freeze, redaction, transition/chapter overlay, nested modules, marker clocks and interaction workflows remain untested. This minimal candidate cannot be called persistence-closed or policy-ready.

## Extent and origin evidence

Actual copied export sources:
- lib.rs:1149 obtains common timeline_end/total_frames from timeline_extent; its unchanged source is extracted and executes in core harness.
- resolve.rs:340 quantises ordinary start via quantise_at(start,rate,effect_time_offset); 341 quantises duration, 342-343 drops zero duration.
- resolve.rs quantise_at = quantise(seconds+origin)-quantise(origin).
- lib.rs:1658 quantises effect_time_offset; 1790 computes local sample rate.time_of_frame(index), 1791 plans at that local sample; 1947 passes effect_offset into Device; 2375 combines shader time + offset.

Candidate explicitly accepts **global interval endpoints**. Effective sample is n/fps + quantise(origin), n>=0. Thus a future local interval [s,e) would be supplied as [s+origin,e+origin); this adapter is a tested proposed convention, not a new engine clock. Candidate first eligible index = max(0,ceil((start-qorigin)*fps)); last = ceil((end-qorigin)*fps)-1. If last<first it contributes zero, never inventing visibility between samples. Endpoint is max(unchanged legacy count,module contribution)/fps. Oracle independently enumerates rational sample membership: 3360 dense cases plus ten named cases.

| Case | 30fps contribution/combined | 120fps contribution/combined |
|---|---:|---:|
| sole [0,1/120) | 1/1 | 1/1 |
| between [1/1000,2/1000) | 0/0 | 0/0 |
| terminal [1.03,1.04), ordinary [0,1) | 32/32 (eligible n=31) | 125/125 (eligible n=124) |
| exact end [0,1/30) | 1/1 | 4/4 |
| global [.02,.05), origin=.02 | 1/1 (eligible n=0) | 4/4 (eligible n=1,2,3) |

Counts are endpoints, not number of visible module samples: terminal ordinary case includes intervening blank samples. Common rational endpoint could feed video/audio planning, but no exporter integration, render, audio planning, mux, media decoding, or visibility output executed. Existing resolver would still quantise/drop short ordinary-shaped clips; extent extension alone cannot make prototype clips render.
