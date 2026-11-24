## Purpose

Expose specialized, source-mapped Project instance operations through the existing document authority while preserving canonical validity, repairability and complete retime semantics.

## ADDED Requirements

### Requirement: Transactional source-mapped instance controls
The typed operations in design.md SHALL use the actual M0 Session, pending-interaction busy gate, immutable preparation and full-diff authorization. The staged diff SHALL include indirect linkage, lane, marker and postprocessing/color changes. Commit SHALL atomically install canonical state, history, revision and preallocated receipt after revalidation. M0's original generic command whitelist SHALL not be expanded. Anchors SHALL include instance, definition/local revision, qualified call/repeat/node/port and base revision; stale or ambiguous edits SHALL refuse.

#### Scenario: Pending echo and stale anchor
- **WHEN** external prepare/commit/receipt Undo meets a pending GUI echo or an outdated source anchor
- **THEN** it SHALL return busy/conflict without flushing the echo or modifying unrelated work

### Requirement: Canonical validity and runtime readiness are distinct
The operation matrix in design.md SHALL apply final-state canonical validation to every affected instance, not only the selected one. Non-rendering edits and structurally valid repair/upgrade/graph batches MAY remain diagnostically runtime-unready; exact rendering and module-template Project creation SHALL require full final-context readiness. Numeric timing edits SHALL still satisfy the pinned clock validator. Content-span edits SHALL fail when coverage cannot be verified. Root unbound-input readiness SHALL not excuse invalid definition graphs or nested call bindings.

#### Scenario: Two-resource repair
- **WHEN** two missing resources are supplied in one bindBatch
- **THEN** intermediate staging SHALL not need to be ready, and the complete final batch SHALL install atomically or leave all canonical/history state unchanged

#### Scenario: Partial structural repair is not exact success
- **WHEN** a valid repair fixes one resource but another remains unavailable
- **THEN** the mutation MAY succeed with remaining readiness diagnostics, but exact output SHALL still refuse

### Requirement: Complete module retime and safe postprocessing
Module speed/curve edits SHALL preserve content span; playback-duration SHALL use durationScale and content-span SHALL be separate. M3 SHALL consume the frozen M2 temporal wire, including record reconstruction, exact-witness membership and provenance. Existing f64 carry eligibility, TOUCH, trigger/push/ripple ordering and ordinary carried-kind rate/fade/key/fallback formulas SHALL remain unchanged except for their explicitly versioned final envelope; the new module-main contained policy SHALL replace only its authorized floor/cap calculation. Module main SHALL use its actual clock endpoint provider; carried modules SHALL receive one complete linkedTransport without average-rate fallback, internal key warping or second ripple. Module postprocessing SHALL validate canonical state and regenerate projections, not apply the ordinary minimum-duration clamp. Ordinary HDR-following MAY change final readiness but SHALL not rewrite module colors or clocks.

#### Scenario: Already transported module as main
- **WHEN** a previously transported nonlinear module is retimed as main
- **THEN** its immutable clock SHALL drive the endpoint strategy, and another eligible module SHALL preserve its full internal trajectory through the M2 transport

#### Scenario: Short direct duration and intentional carried floor
- **WHEN** a direct module duration is 1/120
- **THEN** edit/Undo/save/reopen SHALL preserve it
- **AND WHEN** legacy carry applies its minimum envelope
- **THEN** the module SHALL use its selected recorded M2 policy rather than an unrelated tidy mutation

#### Scenario: No new trigger
- **WHEN** same-duration curve reshaping causes no push, or linkage is off
- **THEN** no new carry SHALL be introduced merely because a module exists

### Requirement: Complete feature mutation routing
Every command and indirect writer SHALL be classified by the exhaustive feature-integration-v1.md matrix. Feature updates SHALL modify canonical state before regenerating projections; ordinary trim/add/delete/ripple shifts SHALL not be lost or applied twice. Duplication/paste/timeline clone SHALL copy canonical payload before placement, mint fresh identities and preserve rights/required features. Unclassified or explicitly unsupported derivations SHALL refuse atomically. Legacy AddTextClip plus MatchClip SHALL not serve as the feature-duplicate route.

#### Scenario: Indirect ordinary edit moves a feature clip
- **WHEN** an ordinary trim, addition or deletion shifts feature clips on the same or linked lane
- **THEN** each survivor's canonical placement SHALL update once under the existing linkage scope, preserving duration and feature except for the named chapter-overlay cap/remove postprocessor, whose canonical duration/key/removal changes SHALL join the same history outcome

#### Scenario: Timeline clone
- **WHEN** a timeline containing module instances and retained ordinary clips is duplicated
- **THEN** new owner identities SHALL be minted without duplicated instance references, and Undo/Redo SHALL restore the complete corresponding state

#### Scenario: Retained chapter overlay after picture removal
- **WHEN** a retained ChapterOverlay is present during a qualifying ripple deletion of Video/Image from the pre-edit main lane
- **THEN** the named cap adapter SHALL update canonical duration and keys or remove it under the existing threshold, with Undo/save/reopen preserving the result
- **AND** deletion of Module alone SHALL not newly trigger this Video/Image-only cap; remaining Module clips SHALL not count as its remaining-picture endpoints

### Requirement: Deterministic content-span replacement
setContentSpan SHALL use the closed preservePrimitive/replaceRoot request in feature-integration-v1.md. Preservation SHALL apply only to supported Ref2 primitives and recompute a new record. Composed or historical roots SHALL require explicit replacement primitive and acknowledgement of discarded mapping; existing records SHALL not be mutated. Complete coverage validation and base-root conflict checks SHALL precede commit.

#### Scenario: Content span on transported root
- **WHEN** setContentSpan targets linkedTransportV2 without an explicit replacement and discard acknowledgement
- **THEN** it SHALL refuse without modifying the clock; an accepted replacement SHALL expose the semantic diff and retain prior records for history

### Requirement: Explicit module operation availability
Module trim/split/reverse/freeze and generic property operations without a defined module adapter SHALL refuse the whole attempted mutation rather than write ignored fields or approximate timing. Dedicated controls SHALL distinguish playback speed, playback duration and content span. Ordinary FillSlot SHALL not float pinned module resources; differing FPS/off-grid timing SHALL not automatically imply unready under the new profile.

#### Scenario: Unsupported mixed mutation
- **WHEN** a batch requires an undefined module trim or split
- **THEN** no partial batch SHALL install and the caller SHALL receive a located unsupported-operation result
