## Purpose

Connect the reviewed M2-retime evaluator to actual Project timelines without changing its numeric, resource or sampling contract.

## ADDED Requirements

### Requirement: Timeline working-Picture instance bridge
Timeline resolution SHALL branch module occurrences before ordinary independent clip-time quantization and pass the existing effective rational output instant to the M2 evaluator. Its owned/leased native working Picture SHALL retain intrinsic extent, linear-premultiplied representation and explicit placement/clipping. No PNG round trip, synthetic media locator, contain-fit or alternate source selector SHALL replace the bridge. Clock/PTS/input/source accommodation provenance SHALL remain sample/qualified-occurrence addressable under the M2 authorization, quota and lifetime rules.

#### Scenario: Intrinsic Picture and effective instant
- **WHEN** a module has a different intrinsic extent from the timeline and an off-grid placement
- **THEN** the canonical time SHALL remain unchanged, the selected effective instant SHALL use M2 membership and the Picture SHALL be explicitly placed without contain-fit

#### Scenario: Matching Full context
- **WHEN** Full preview and export share the same effective sample, extent, color/backend, bindings/resources and exact layer context
- **THEN** source selections, pre-encoding pixels and provenance SHALL agree under the declared profile bounds

### Requirement: Preview quality and strict exact output
Auto/Half policy and throttling SHALL remain unchanged. Modules SHALL evaluate at native exact surfaces before reduced outer composition, with clear approximate labeling; this SHALL not be advertised as Full rendering followed by downsampling. Unready or failed module evaluation SHALL prevent exact output rather than silently omit the module. Diagnostic/stale-display results SHALL be distinguished from successful exact frames, and resource limits SHALL not force a silent profile change.

#### Scenario: Reduced outer composition
- **WHEN** Auto chooses a reduced render size
- **THEN** the existing policy SHALL remain active and the result SHALL be labeled reduced outer-composition preview, not exact Full parity

#### Scenario: One failed module
- **WHEN** one module's resource or numeric evaluation fails
- **THEN** exact output SHALL fail, while any diagnostic/stale display SHALL be explicitly labeled and retain sanitized source-location information
