## MODIFIED Requirements

### Requirement: MCP timeline summary exposes clip timing and speed curve

The MCP `timeline_read` summary SHALL report per clip `start`, `duration`, `end`, `sourceStart` (media clips only), `speed` when it differs from 1, and `speedCurve` (the clip's curve points as the document holds them) when the clip has a curve (alongside non-timing fields such as volume, opacity, transform and mask). At the timeline level it SHALL report `linkage`: the active timeline's linkage, `true` when the document leaves it out (its default) and `false` once `setTimelineLinkage` turned it off, so a caller can tell before an edit to the main lane whether the other lanes will follow it.

Evidence: concat-mcp/src/summary.rs:62, concat-mcp/src/summary.rs:110, concat-mcp/src/summary.rs:117, concat-mcp/src/summary.rs:126, concat-mcp/src/summary.rs:145, concat-mcp/src/summary.rs:191

#### Scenario: Curved clip in the summary

- **WHEN** an agent reads the timeline summary of a clip with a speed curve
- **THEN** it sees `speedCurve` with every point, `speed` as the curve mean, plus `start`, `duration`, `end` and `sourceStart`

#### Scenario: Constant-rate clip in the summary

- **WHEN** an agent reads the timeline summary of a clip without a speed curve
- **THEN** the clip has no `speedCurve` field

#### Scenario: Linkage in the summary

- **WHEN** an agent reads the timeline summary of a timeline whose document has no `linkage` field, then sends `setTimelineLinkage` with `on: false` and reads it again
- **THEN** the first summary has `timeline.linkage` `true` and the second has `timeline.linkage` `false`
