# editing-rules Specification

## Purpose

Explain which editing suggestions are eligible for a tutorial without granting permission to edit it. Preserve the difference between hard constraints, evidence and creative hypotheses across revisions.

## Requirements

### Requirement: Traceable offline rule selection

The library SHALL expose a read-only catalog of typed editingRule entries with rule revision, source identifier and revision, date, rights basis, evidence level, applicability, veto conditions, counterexample, optional withdrawal revision and optional versioned editingRecipe reference. L0 explicit restrictions and L1 content integrity SHALL be non-overridable. L2 independent validation, L3 external experience and L4 preference or hypothesis SHALL remain distinct. The library SHALL NOT accept caller-defined evidence grades, unlicensed sources or executable commands.

#### Scenario: Audit the built-in advice

- **WHEN** a caller enumerates the catalog
- **THEN** attention, camera and speed each have traceable metadata and a counterexample, and the local creative hypotheses remain L4 rather than verified facts


<!-- @trace
source: editing-knowledge-rules
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Explain every requested candidate

For the current catalog the evaluator SHALL return the version, the controlling protection or absence of one, and one reasoned outcome per request in input order. Unresolved privacy SHALL stop the decision even if retention is required. Explicit locks, missing evidence, consent, important actions or updates, speech, reading and unclassified pauses SHALL preserve the content. Neither stop nor preservation SHALL yield usable recipe references.

#### Scenario: Silence and rhythm cannot remove the only result

- **WHEN** silent deletion and beat alignment are requested on the only result
- **THEN** both are rejected for the important update, with no edit or recipe issued

#### Scenario: Protection beats creative advice

- **WHEN** a protected interval or incomplete observation is submitted for advice
- **THEN** privacy takes precedence over retention and incomplete coverage, and each remaining protection individually prevents all actionable suggestions

#### Scenario: Advice requires positive context

- **WHEN** no protection applies
- **THEN** RetainWait requires a confirmed continuous wait and an explicit faster request, HighlightOperation requires a verified visible target, and neither silence nor a beat alone authorizes an edit

##### Example: Mixed requests on a wait

- **GIVEN** catalog 2, complete evidence of a continuous wait, explicit faster intent, no restriction and no verified target
- **WHEN** speed, attention and speed are requested in that order
- **THEN** the results in order are RetainWait revision 1, target missing and RetainWait revision 1


<!-- @trace
source: editing-knowledge-rules
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
-->

---
### Requirement: Withdrawal and replay

The evaluator SHALL accept only the current catalog for new decisions. Offline replay SHALL reproduce historical reasons without usable recipe references. Unknown revisions SHALL fail explicitly in both modes. A withdrawal SHALL disable the affected suggestion without disabling independent rules.

#### Scenario: Withdrawn camera advice cannot re-enter a new plan

- **WHEN** the same verified visible target is evaluated in revision 2 and replayed in revision 1
- **THEN** camera advice is withdrawn in revision 2, attention remains eligible, and revision 1 explains its former camera eligibility unless reduced motion forbids it
- **AND** a new decision at revision 1 fails as stale and an unknown revision fails as unknown

<!-- @trace
source: editing-knowledge-rules
updated: 2026-12-17
code:
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
-->