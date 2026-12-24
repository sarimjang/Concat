# editing-recipes Specification

## Purpose

Turn eligible editing advice and observations into reproducible, reviewable candidates without editing a project.

## Requirements

### Requirement: Bind one wait to current evidence

The library SHALL derive current advice directly from the profile and evidence index, not a supplied report or replay. It SHALL bind an eligible recipe to the evidence version, occurrence, media, sourceTime and timelineTime ranges, rule provenance and requested parameters. It SHALL NOT issue commands or accept executable strings.

#### Scenario: Repeat a wait on different sources

- **WHEN** the same wait recipe is requested on two different complete continuous waits
- **THEN** both retain the process and propose the requested speed with distinct original anchors, identical reruns, explicit prerequisites, prohibitions, original-speed alternative and review checks

##### Example: Two sources one recipe

- **GIVEN** catalog 2, RetainWait revision 1, video version 7, a faster profile and silent running evidence for media A occurrence a on [2,8) or media B occurrence b on [10,14) in both time domains
- **WHEN** requesting 3x with native split and speed available
- **THEN** each plan keeps its own interval and proposes 3x without deletion

#### Scenario: Reject unsafe evidence and protected content

- **WHEN** privacy is unresolved or sensitive, evidence is missing, or a lock, consent, silent action, first result, update, speech, reading, deliberate pause, unknown pause or absent faster intent applies
- **THEN** privacy stops even with other restrictions, and every other case reports the controlling reason without a plan

#### Scenario: Do not join unrelated observations

- **WHEN** a version, scope, occurrence, media, positive contiguous time span, visible unretimed picture or source binding is missing or inconsistent
- **THEN** the candidate is refused without repairing endpoints or guessing an identity


<!-- @trace
source: executable-editing-recipes
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Check the requested capability set

The library SHALL expose only relevant built-in native command capabilities, permit restrictions but not invented commands, and distinguish an optional focus module description from actual build support. Only current catalog advice and the exact referenced recipe revision SHALL be accepted. Missing or incompatible capabilities SHALL produce an explicit refusal, not deletion or partial steps.

#### Scenario: Same recipe with a restricted set

- **WHEN** split or speed is removed from the native set for the same eligible wait, or the requested integer multiplier is outside (1, native maximum]
- **THEN** the unavailable operation or invalid speed is reported, with no clamping or edit

#### Scenario: Old advice cannot authorize a plan

- **WHEN** catalog versions are stale or unknown, a camera rule is withdrawn, or the recipe identity or revision disagrees with current advice
- **THEN** each returns its distinct failure and historical replay cannot supply a recipe

#### Scenario: Describe focus without enabling a renderer

- **WHEN** a verified visible target is unique and valid throughout a demonstration and a focus revision 1 description is supplied
- **THEN** a description-only candidate preserves options, uses one static focus even with reduced motion, allows reading and returns to the stable picture
- **AND** missing or incompatible modules, unverified, absent, ambiguous, hidden or invalid targets never produce a focus candidate


<!-- @trace
source: executable-editing-recipes
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Bound declarative expansion

Expansion SHALL reuse a shared preservation fragment and reject cycles, depth above 4 including the root, more than 8 emitted steps or cost above 16 units. Static focus costs 4 and each other step costs 1. Failure SHALL NOT expose partial output.

#### Scenario: Refuse invalid declarations atomically

- **WHEN** a declaration cycles or exceeds any one limit
- **THEN** the expansion returns the corresponding typed failure and exact inclusive boundaries remain valid

<!-- @trace
source: executable-editing-recipes
updated: 2026-12-17
code:
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/lib.rs
-->