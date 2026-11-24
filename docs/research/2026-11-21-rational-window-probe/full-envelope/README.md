# Bounded full-envelope arithmetic follow-up

Scratch only; no repo edits, app, network, Cargo, dependency download, policy changes, or issue changes. Prior scratch/evidence unchanged. concat-2yg.9 remains parent-owned/open.

Run: `sh /private/tmp/concat-envelope.U2MvpN/run.sh`

Runner isolates HOME/TMPDIR/RUSTUP_HOME/CARGO_HOME; compiler and Python/Rust execution use nice 19. Rust std only, explicit checked i128 arithmetic, overflow checks enabled. Source is verbatim prior scratch time.rs. SHA256 c72dc754e4e0996272ed3ee3157a3ea05ec4bd94002a1ee5db6627ba6c6755c4 matches that prior copy (parent established repository provenance). A direct hash attempt at repository-root concat-core/src/time.rs found no file; no source exploration was performed and no new direct repo-hash assertion is made. Reproducibility hashes in hashes.sha256.

## Actual outcome

2332 envelopes and 139920 half-open membership comparisons independently verified with Python Fraction. No checked i128 failures in this matrix. Categories: 2001 all fit, 129 end-only (final s/d fit but source or final end does not), 202 final persisted s/d failures. Of cases whose FIVE inputs all fit i64 rational storage: 1721 all fit, 18 end-only, 8 persistent failures. The larger matrix deliberately allows derived wide x/y; do not mistake all 202 failures for narrow-input counterexamples.

Exact frame inputs and literal shortest decimals are independent values, never reconstructed by guessing a frame rate. Origins 0, .1, 10, 60, 3600; duration sources exact 1/60, 1/120, 1/240, 8/3 and their literal decimal spellings. Each has no-adjust, floor, cap, left/right clamp, and 24 sequential carries in a 10-second source envelope. Carries feed prior canonical s+d into the next request. Mathematical 1/60 and decimal legacy floors run separately: 630 paired outputs differ. Neither is adopted.

Critical narrow-input counterexample: S=10, D=1/60, x=y=1801/180, legacy floor=8333333333333333/500000000000000000. Final d fits, final end=601/60 fits, but final s=15000000000000000001/1500000000000000000 fails actual core Rational::checked_new. Widening ONLY transient ends is therefore not sufficient for every candidate input/semantic combination. All eight narrow-input counterexamples are in narrow-input-persistent-failures.json.

End-only example: S=10, D=Dec(1/120), x=S, y=S+D: final s=10 and d=8333333333333333/1000000000000000000 fit, but end=10008333333333333333/1000000000000000000 does not. This case's y is a derived wide input, explicitly tagged input_fit=false.

Boundary contrast: Dec(1/240)=4166666666666667/1000000000000000000 is larger than exact 1/240 by 1/3000000000000000000. Thus the rational frame boundary 1/240 is INCLUDED in [0,Dec(1/240)) but EXCLUDED in [0,1/240). Both full Rust envelope and Python oracle check this boundary (plus immediate endpoint neighbors and neighboring frame boundaries). Preserve-source versus shortest-decimal versus exact-binary-f64 deltas are recorded in conversions.json. Actual core Rational::approximate is also executed and differs from source D in 402 matrix rows; this is characterization, not rounding approval.

## Evidence

- inputs.txt / inputs.json: raw inputs and point queries.
- rust.tsv / rust.stderr / compile.stderr / test.log: actual execution output.
- oracle.json: arbitrary-precision envelope and per-point expected bits, input representability flags.
- summary.json, counterexamples.json, narrow-input-persistent-failures.json.
- floor-differences.json: differing candidate floor outputs.
- conversions.json, core-approximate.json: loss/change evidence; no guessed rational recovery.
- probe.rs, oracle.py, time.rs, run.sh, toolchain.txt, hashes.sha256.

## Limits / unresolved choices

This is one bounded arithmetic experiment, not full M2/codec/engine validation. Source D, floor and interval validity are controlled positive fixture inputs. i128 operations return explicit failure on checked overflow; finite success does not prove arbitrary i128 safety/coverage. Core checked_new is only passed normalized positive-denominator values excluding i128::MIN, avoiding its unchecked sign/abs edge. End narrowing is diagnostic AFTER the full envelope; only final s/d persistence affects the persistent-failure category. Wider intermediates remove some unnecessary failures but do not choose wire width, source-conversion rules, floor semantics, or acceptable rounding/membership changes. Those remain product decisions.
