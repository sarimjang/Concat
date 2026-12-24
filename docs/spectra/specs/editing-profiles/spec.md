# editing-profiles Specification

## Purpose

`editing-profiles` is the smallest data contract for one creative session: the intents the creator stated now, the locks they set, and the engagement values the source can actually prove. It exists so later planning and review steps never have to guess whether a number is a real zero or simply missing, and never turn one session's choices into a long-term preference.

## Requirements

### Requirement: A profile keeps only this session's explicit intents and verified measurements

The profile constructor SHALL return the pace, timing lock and motion flags exactly as given, SHALL NOT arbitrate between intents that conflict, and SHALL NOT read or write any state shared with another call.

#### Scenario: Explicit intents and locks are preserved

- **WHEN** the caller requests `pace_up = true`, `lock_timing = true`, `reduce_motion = false`, no shares and an unverified source
- **THEN** the returned profile has `pace_up = true`, `lock_timing = true`, `reduce_motion = false` and `measured_shares = None`

#### Scenario: Independent pace and motion intents are both kept

- **WHEN** the caller requests both `pace_up = true` and `reduce_motion = true`
- **THEN** both flags are `true` in the result and neither is silently dropped or rewritten

#### Scenario: Switching episodes does not inherit the previous profile

- **WHEN** one call returns a profile with `pace_up = true` and `measured_shares = Some(12)`, and a later call requests `pace_up = false`, `reduce_motion = true`, no shares and an unverified source
- **THEN** the later profile has `pace_up = false`, `reduce_motion = true` and `measured_shares = None`, and the earlier profile is unchanged


<!-- @trace
source: social-editing-profile
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Unknown shares stay unknown and a verified zero stays zero

For a Threads single-video post using metric definition revision 1, `measured_shares` SHALL be `Some` only when the caller supplies a value and marks the source verified; it SHALL be `None` otherwise, and a verified value of zero SHALL be preserved as `Some(0)`.

#### Scenario: Unverified shares are dropped

- **WHEN** the caller supplies `shares = Some(7)` with `verified = false`
- **THEN** `measured_shares` is `None`

#### Scenario: Missing shares stay unknown

- **WHEN** the caller supplies `shares = None` with `verified = true`
- **THEN** `measured_shares` is `None`

#### Scenario: A verified zero is an observation

- **WHEN** the caller supplies `shares = Some(0)` with `verified = true`
- **THEN** `measured_shares` is `Some(0)`

##### Example: shares normalization

| shares | verified | measured_shares | Notes |
| ------ | -------- | --------------- | ----- |
| `Some(0)` | true | `Some(0)` | platform-reported zero |
| `Some(7)` | true | `Some(7)` | nonzero observation |
| `Some(0)` | false | `None` | pre-filled zero is not an observation |
| `Some(7)` | false | `None` | unverified value |
| `None` | true | `None` | missing value |


<!-- @trace
source: social-editing-profile
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Preserve the creative brief and evaluate metric eligibility

The read-only editingProfile SHALL keep the platform, surface, audience, goal, metric and definition revision. It SHALL keep episode scope, optional playback size, device, style, required content, prohibitions, professional guidance and personal preferences separate without inferring a preference. Missing audience or empty named scope SHALL require confirmation. Replies and reposts SHALL be supported on Threads single-video posts with definition 1; shares additionally require a verified value. Other platforms, surfaces or revisions SHALL yield no eligible metric or measured shares.

#### Scenario: Scoped faster tutorial

- **WHEN** a creator asks for a fashionable faster style on one named segment for novice phone viewers with reduced motion, a protected identity and a required result
- **THEN** all constraints and the scope survive independently of preferences, professional advice and share goals, and an unspecified style on another episode remains absent

#### Scenario: Unsupported metrics are not viewing evidence

- **WHEN** the caller varies replies, reposts, shares with and without verified observations, impressions as effective views, unsupported completion rate, platform, surface, definition, missing audience or empty named scope
- **THEN** only supported goals with sufficient context qualify, a verified zero qualifies for shares and unsupported contexts do not transfer measurements


<!-- @trace
source: social-editing-profile
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Check public guidance without inferring platform policy

An official rule SHALL require a nonblank source, a nonzero rule revision, matching platform and surface, and an evaluation day inside the inclusive validity range. Missing, mismatched or expired guidance, assumptions and account observations SHALL require confirmation and SHALL NOT override creator restrictions.

#### Scenario: A popular tip is not a platform rule

- **WHEN** a caller compares applicable official guidance at both date boundaries with missing source, missing revision, reversed dates, future, expired, mismatched platform or surface, hypothesis and account observation cases
- **THEN** only the applicable official guidance is treated as applicable and every prohibition is retained

<!-- @trace
source: social-editing-profile
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/lib.rs
-->