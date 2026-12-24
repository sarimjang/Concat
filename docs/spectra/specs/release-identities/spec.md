# release-identities Specification

## Purpose

Keep local edit history and confirmed publications distinct so a new render or corrected transcript cannot silently inherit evidence from another release.

## Requirements

### Requirement: Retain immutable local release lineage

A local registry SHALL distinguish the stable release key, parent, edit stage, project revision, edit snapshot, media, referenced transcripts, optional goal and strategy revisions, export settings and artifact digest. It SHALL refuse incomplete identities and conflicting reuse without changing history.

#### Scenario: Recheck evidence rather than filenames

- **WHEN** a manual edit is registered, repeated, then a recut changes inputs or output under the same filename
- **THEN** the first entry remains queryable, exact repeats are idempotent and every changed identity field invalidates the old match

##### Example: Same artifact after transcript correction

- **GIVEN** manual release 10 with no goal or strategy revision and child 11 with a different transcript digest but the same artifact digest
- **WHEN** the child is registered and compared with release 10
- **THEN** keep both, preserve parent 10 and reject the child as proof of the old identity

#### Scenario: Invalid lineage is atomic

- **WHEN** a parent is absent or self-referential, a key or revision is zero, a digest is empty or an existing key is repurposed
- **THEN** reject the registration before mutation


<!-- @trace
source: edit-release-identity
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_identity/tests.rs
-->

---
### Requirement: Bind only verified publications

The registry SHALL separate local artifacts from confirmed posts, key a post by platform, account scope and post ID, and preserve its publication timestamp. It SHALL NOT match by filename, time or digest alone.

#### Scenario: One release can have several publications

- **WHEN** confirmed posts are attached after local registration across platforms or accounts
- **THEN** expose only bound posts as distinct observations and do not count an exact replay twice

#### Scenario: Ambiguity cannot overwrite a link

- **WHEN** confirmation is missing, the release or artifact does not match, a post key or timestamp is invalid, or a post already has a different link or time
- **THEN** report the reason and preserve every prior binding without adding a sample

<!-- @trace
source: edit-release-identity
updated: 2026-12-17
code:
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat-project/src/release_identity.rs
  - src/crates/concat-project/src/release_identity/tests.rs
-->