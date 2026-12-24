# render-diagnostics Specification

## Purpose

Check decoded tutorial frames and sound against versioned observable expectations without editing, authorizing delivery or grading taste.

## Requirements

### Requirement: Distinguish preview and output evidence

The checker SHALL report the artifact, playback size, frame coverage and localized discrepancies separately for preview and decoded output. It SHALL check expected duration, frame timestamps, matrix, brightness, permitted black and preview difference. Missing observations SHALL NOT pass.

#### Scenario: A good preview cannot clear a bad output

- **WHEN** output contains a decode error, missing sample, extra frame, bad timestamp, size mismatch, wrong matrix, unexpected black or brightness drift
- **THEN** identify the affected check and frame or stream without attributing the fault to a good preview; explicitly planned black is allowed

#### Scenario: Refuse an incomplete comparison

- **WHEN** preview or evidence is missing, stale, partial or outside the planned extent
- **THEN** identify unchecked positions and do not certify the full plan even when observed frames agree


<!-- @trace
source: render-quality-checks
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Verify planned regions and protect private intervals

For each declared output-frame reference the checker SHALL compare actual pixels, bounds and caption safety. It SHALL require operation and result witnesses where the evidence calls for them and SHALL block unverified required privacy independently of other faults.

#### Scenario: Detect one-frame content regressions

- **WHEN** a guide covers a keyword, button, caption, action or only result, or a cut, transition, speed label, focus or camera misses its expected frame
- **THEN** report the failing role and frame on either side of the cut or during motion, including retimed boundaries and cropped or unsafe portrait captions

##### Example: Pillarbox placement

- **GIVEN** a 4 by 3 source fitted into a 16 by 9 output
- **WHEN** checking the full source picture as an operation witness
- **THEN** its bounds are [2,0,14,9) and a change in the left bar alone does not remove the operation

#### Scenario: Refuse privacy gaps and leaks

- **WHEN** a required frame is absent, its opaque safe replacement is absent or differs, or separate speech or caption clearance is missing
- **THEN** block privacy even when preview agrees or a different check also fails


<!-- @trace
source: render-quality-checks
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Measure reading and guidance on the final picture

The checker SHALL measure continuous complete display and rectangle geometry on decoded pixels at each requested playback size. It SHALL distinguish contrast from perceived comprehension.

#### Scenario: Entry and exit do not count as reading

- **WHEN** a card is only partly visible or has a gap
- **THEN** count the longest uninterrupted complete run and compare it with the requested minimum

##### Example: Four second card

- **GIVEN** four seconds at 10 fps with a half-second exit and a two-second minimum
- **WHEN** entry lasts half a second or three seconds
- **THEN** full display lasts three seconds or half a second respectively and only the latter is too short

#### Scenario: Measure the moving outline itself

- **WHEN** a fixed box, two pulses, a moving distractor, a clipped box, low contrast or a vanished miniature is decoded
- **THEN** measure position, peak width, stroke, contrast, completed pulses and stable tail from the outline itself; localize mismatches and never count through gaps


<!-- @trace
source: render-quality-checks
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->

---
### Requirement: Verify audio and matching controls

The checker SHALL compare decoded sample coverage and cue alignment against the common plan. It SHALL record integrated loudness and true peak separately from listening review, and SHALL NOT substitute missing or foreign measurements.

#### Scenario: Compare two versions without trusting their edit commands

- **WHEN** two outputs are compared with the same duration, cut, subtitle timing and audio reference
- **THEN** matched controls pass; a displaced subtitle, wrong cut, shifted sound or truncated audio is localized with a frame or sample and a unique cue yields signed lag

#### Scenario: Unknown sound is not silence

- **WHEN** audio, a unique cue or a same-artifact finite meter reading is unavailable, or a level exceeds its limit
- **THEN** distinguish unmeasured from out of policy, preserve measured values and keep listening unreviewed

<!-- @trace
source: render-quality-checks
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/render_checks/tests.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/audio.rs
  - src/crates/concat-project/src/render_checks/tests/display.rs
-->