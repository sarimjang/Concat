# fine-cut-candidates Specification

## Purpose

Compare local fine cuts without changing a timeline or confusing a silent observation with permission to cut.

## Requirements

### Requirement: Compare guarded wait speeds

The planner SHALL consume the actual profile, observed index and current recipe evaluation. It SHALL compare original speed with 2x, 3x and 5x, report boundaries, estimated savings and vetoes, and select the fastest eligible wait preserving at least two seconds. It SHALL retain the evaluated recipe on selection and SHALL NOT replace a wait with deletion or trimming.

#### Scenario: Duration controls the comparison

- **WHEN** the creator asks to accelerate a confirmed wait with safe edges
- **THEN** the fastest rate keeping at least two seconds is proposed, or original speed with zero savings if none qualifies

##### Example: Equal input clocks are not required

- **GIVEN** version 7, media m, occurrence c, clip start 10, source start 30, duration 20, a complete silent wait on timeline [12,18) and source [32,38)
- **WHEN** requesting faster pacing with native capabilities
- **THEN** 2x saves 3 seconds, 3x saves 4 and 5x would save 4.8 but is too short, so the selected recipe is RetainWait revision 1 at 3x

#### Scenario: Equal silence is not equal advice

- **WHEN** equal windows contain running, silent input, reading, speech, first result, update, consent or a deliberate pause
- **THEN** only the confirmed wait is eligible; a weak transient alone does not change it and missing intent, restrictions or missing speed support preserve the interval with reasons

#### Scenario: Inspect both sides of a cut

- **WHEN** either edge crosses a word, breath, unknown boundary or would leave an unsplittable sliver
- **THEN** keep the window and report the unsafe edge instead of moving a cut


<!-- @trace
source: fine-cut-planning
updated: 2026-12-17
code:
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Preserve the evidence and overlap boundary

The planner SHALL check privacy for the entire batch before reporting any other failure. It SHALL validate every observed window against the specified original video occurrence and the engine mapping. It SHALL NOT adjust endpoints, combine speeds, or change a project.

#### Scenario: Fail closed on untrusted observations

- **WHEN** privacy is unresolved, a later span is sensitive, coverage or audio is incomplete, a binding is invalid, or the clip is not an original-speed video
- **THEN** privacy stops first; otherwise refuse the batch with a reason and no partial plan

#### Scenario: Protect every overlap without merging occurrences

- **WHEN** windows arrive out of order with nested, overlapping, protected or exactly touching ranges
- **THEN** all overlapping windows remain unchanged, touching intervals alone do not conflict, input order survives and the clip endpoint is accepted


<!-- @trace
source: fine-cut-planning
updated: 2026-12-17
code:
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Review retakes without rewriting speech

The planner SHALL compare adjacent, requested retakes using observed transcript identities and both sides of the join. It SHALL preserve speech, distinguish review-only trim, deletion and jump cut options from unavailable audio transitions, and NEVER issue an edit.

#### Scenario: A verbatim repeat permits review only

- **WHEN** two different verified transcript references have identical nonblank wording, safe edges and only speech protection
- **THEN** shortening, first-take removal and jump cut may be reviewed but neither take is removed; J cut, L cut and fade report a missing independent audio track or unverified operation

#### Scenario: A changed word or unique action defeats removal

- **WHEN** words differ or are missing, transcript binding is ambiguous, the retake is missing or not adjacent, an edge is unsafe, or content or creator restrictions conflict
- **THEN** preserve both takes with an explicit reason and no removal proposal

<!-- @trace
source: fine-cut-planning
updated: 2026-12-17
code:
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/lib.rs
-->