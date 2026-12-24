# creative-intents Specification

## Purpose

Keep a director's bilingual request distinct from a visual observation or edit permission. Identify who moves relative to what without assuming any particular editor, renderer or project format.

## Requirements

### Requirement: Reviewed bilingual vocabulary

The system SHALL resolve only reviewed terms in a local catalog. Each entry SHALL expose its key, version, domain, preferred English and Traditional Chinese terms, locale-labelled aliases, source and rights, required roles, a distinct confusable key and a counterexample. A lookup describes meaning only.

#### Scenario: Named meanings are not approximations

- **WHEN** a caller reads the current catalog and looks up each preferred term and alias
- **THEN** each resolves to its declared key in its locale and vocabulary, with unique keys and complete metadata
- **AND** orbit differs from rotation, digital push-in from both optical zoom and dolly-in, and match cut from morph

##### Example: Three ways to get closer

- **GIVEN** version 1 and English terms
- **WHEN** resolving digital push-in, zoom in and dolly in
- **THEN** the keys are DigitalPushIn, ZoomIn and DollyIn respectively

#### Scenario: Require the vocabulary for an abbreviation

- **WHEN** the caller supplies FS without a vocabulary, an unknown phrase, or a term in the wrong locale
- **THEN** unqualified FS requests clarification and unknown or mismatched terms are rejected without guessing or interpreting code

##### Example: The two meanings of FS

- **GIVEN** the English spelling FS
- **WHEN** the vocabulary is CineScale or MovieShots respectively
- **THEN** the key is ForegroundShot or FullShot respectively

#### Scenario: Separate historical interpretation from reuse

- **WHEN** looking up orbit in the read-only pilot version 0, current version 1, or unknown version 2
- **THEN** version 0 can describe orbit but cannot bind a new intent, version 1 permits binding and version 2 is unknown
- **AND** version 0 cannot resolve terms introduced only in version 1


<!-- @trace
source: creative-intent-vocabulary
updated: 2026-12-17
code:
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/mobile.yml
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - handoff.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mask_track.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->

---
### Requirement: Bind a creativeIntent without execution

The system SHALL bind a single typed direction against the supplied visible instances only, returning its concept, version, actor, required reference, space, motion priority, positive half-open interval in the caller's clock, camera lock and preserved instance keys. It SHALL NOT convert clocks, accept an observation as an intent, grant permissions or edit a project.

#### Scenario: Translate the direction without changing it

- **WHEN** the same orbit direction is given in English and Traditional Chinese
- **THEN** the complete resolved intents are equal, while swapping the camera and object as actor and reference in an unlocked scene produces a different intent
- **AND** primary, secondary and ambient motion remain distinct

##### Example: Locked product composition

- **GIVEN** visible group 7, centre 8 and title 9
- **WHEN** group 7 performs primary orbit or 環繞 around 8 on the composition surface for [0, 8) with the camera locked and 9 preserved
- **THEN** both yield version 1 Orbit with exactly those roles, space, interval, priority, lock and preserved key

#### Scenario: Do not disclose invisible instances

- **WHEN** a supplied actor, reference or preserved key is not visible, even with an unknown version or ambiguous name
- **THEN** return only the same opaque unavailable error for absent and inaccessible selectors before resolving vocabulary or reporting ambiguity
- **AND** hidden matches do not affect visible name resolution

##### Example: Unknown target precedes version diagnostics

- **GIVEN** only keys 7 and 8 are visible
- **WHEN** requesting version 2 with key 9 preserved
- **THEN** the only result is Unavailable

#### Scenario: Refuse incomplete or contradictory roles

- **WHEN** a visible name has multiple matches, a key has conflicting bindings, an actor is missing, a reference is missing, unexpected or identical to the actor, or a role or space is incompatible with the term
- **THEN** return a typed refusal with no partial intent and never choose a first match

##### Example: Two products share a name

- **GIVEN** visible keys 7 and 8 both named bottle
- **WHEN** asking for the actor by the name bottle
- **THEN** both input orders yield AmbiguousTarget

#### Scenario: Keep locks and valid intervals

- **WHEN** the camera would move under lock, the actor is preserved, or the interval is empty or reversed
- **THEN** refuse the entire direction, while a locked camera still allows object motion and a match cut between distinct pictures

##### Example: Camera orbit under lock

- **GIVEN** camera 1 and product 8 in scene space for [0, 8)
- **WHEN** asking camera 1 to orbit product 8 with the camera locked
- **THEN** the only result is Locked

<!-- @trace
source: creative-intent-vocabulary
updated: 2026-12-17
code:
  - .github/workflows/ci.yml
  - docs/research/2026-12-16-editing-contracts/evidence.rs
  - src/crates/concat-project/src/commands/properties.rs
  - src/crates/concat-project/src/chapter_overlay.rs
  - src/crates/concat-core/src/frame.rs
  - src/crates/concat-project/src/editing_profile.rs
  - src/crates/concat-project/src/editing_recipes.rs
  - src/crates/concat-core/src/shader.rs
  - .github/dependabot.yml
  - docs/research/2026-12-16-editing-contracts/contract.rs
  - src/crates/concat-project/src/social_diagnostics/tests.rs
  - src/crates/concat-project/src/source_map.rs
  - .github/workflows/mobile.yml
  - README.md
  - src/rust-toolchain.toml
  - src/crates/concat-project/src/editing_recipes/tests.rs
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/editing_strategies/tests.rs
  - .github/workflows/build-app.yml
  - src/crates/concat-project/src/fine_cut.rs
  - src/crates/concat-project/src/release_identity/tests.rs
  - src/crates/concat-project/src/editing_strategies.rs
  - .github/ci-rust.toml
  - docs/research/2026-12-17-film-language/README.md
  - src/crates/concat-project/src/commands/mod.rs
  - docs/research/2026-12-17-film-language/capability-map.md
  - src/crates/concat-project/src/editing_rules.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/video_evidence.rs
  - src/crates/concat-project/src/editor.rs
  - docs/research/2026-12-16-editing-contracts/README.md
  - handoff.md
  - src/crates/concat-project/src/render_checks/sound.rs
  - src/crates/concat-project/src/model.rs
  - docs/research/2026-12-16-editing-contracts/rules.rs
  - src/crates/concat-project/src/fine_cut/tests.rs
  - src/crates/concat-project/src/social_diagnostics.rs
  - docs/research/2026-12-16-editing-contracts/beat.rs
  - src/crates/concat-project/src/render_checks.rs
  - src/crates/concat-project/src/beat_map.rs
  - src/crates/concat-project/src/render_checks/tests.rs
  - src/crates/concat-project/src/render_checks/guidance.rs
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat-project/src/commands/redaction.rs
  - docs/research/2026-12-16-editing-contracts/profile.rs
  - src/crates/concat-project/src/commands/mask_track.rs
tests:
  - src/crates/concat-project/src/render_checks/tests/display.rs
  - src/crates/concat-project/src/render_checks/tests/audio.rs
-->