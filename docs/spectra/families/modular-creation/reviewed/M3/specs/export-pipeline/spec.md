## MODIFIED Requirements

### Requirement: Output length is the timeline's own frame count
For legacy-only timelines without module or retained timing features, the system SHALL render total_frames=rate.frames_in(end), where end is the maximum over all flattened clips (audio and hidden ones included) of frame-grid-quantised start plus quantised duration, not the f64 seconds' sum rounded. Nonpositive count SHALL fail with "the timeline is empty". The ordinary audio mix SHALL continue using that same end.

For feature-bearing timelines, unfeatured entries SHALL retain their legacy contribution. Module and retained canonical owners, including hidden/audio entries, SHALL contribute the last eligible sample index plus one under the common effective-origin and canonical half-open interval rule in feature-integration-v1.md; no eligible index contributes zero. Generated render parts SHALL preserve feature lineage and SHALL be excluded from the legacy extent input; each feature owner contributes once, even if its producer emits no visible pieces. Combined count SHALL be the maximum, with checked arithmetic and work limits. Video scheduling and audio planning SHALL share the output-local target N/rate, not the absolute timeline endpoint. No canonical duration SHALL be rounded merely to obtain extent. The resolver SHALL also honor feature timing so an eligible sample is not subsequently dropped by legacy duration quantization. If any required retained audio contribution—including Audio and unmuted audio-bearing Video—has native audio samples beyond that common target, preparation SHALL report AudioExtentUnsupported rather than silently truncate or alter the frozen sample rule.

#### Scenario: Last ordinary frame drawn
- **WHEN** a legacy-only timeline ends between frame-grid points
- **THEN** its existing frame-count calculation SHALL remain unchanged

#### Scenario: Sole short module
- **WHEN** a sole module [0,1/120) is evaluated at 30fps with zero origin
- **THEN** sample zero SHALL be included in scheduling and resolution, rather than a zero-duration quantized entry scheduling no frames

#### Scenario: No invented visibility
- **WHEN** a feature interval lies entirely between output sample instants
- **THEN** it SHALL contribute no invented visual sample; if no other contribution exists, empty-output handling SHALL remain explicit

#### Scenario: Nonzero selection origin
- **WHEN** a selection uses a raw origin different from its output-grid origin
- **THEN** the shared adapter SHALL translate canonical/local intervals once, and audio SHALL receive local N/rate rather than origin+N/rate

## ADDED Requirements

### Requirement: Checked feature evaluation and native output adapters
Feature-bearing ordinary clips SHALL retain their kind/style but bypass independent legacy timing quantization through a declared checked source/evaluation adapter. Logical coverage, engine-converted time and decoded samples SHALL be distinguished. Frame counters, audio sample counts, native seek anchors and mux timestamp conversions SHALL enforce explicit representability and resource limits; no unchecked F64 cast or generic fallback SHALL claim exact output. Required numeric/source failure SHALL prevent successful artifact/export publication.

#### Scenario: Audio and codec endpoints
- **WHEN** a supported feature export prepares video target N/rate and audio sample rate R
- **THEN** checked audio target count SHALL be ceil((N/rate)*R), with less-than-one-sample target rounding explicitly accounted for
- **AND** supported codecs SHALL be verified through real encode/mux/decode fixtures accounting for priming/padding, not merely equal requested floating-point durations

#### Scenario: Short interval survives resolve
- **WHEN** feature extent schedules an eligible sample from a sub-minimum clip
- **THEN** the feature-aware resolver SHALL evaluate it rather than discard it as a zero-frame ordinary clip

#### Scenario: Unsupported audio tail across source kinds
- **GIVEN** a common target of 1/30 at zero origin
- **WHEN** retained Audio or an unmuted audio-bearing retained Video spans [0.04,0.05)
- **THEN** preparation SHALL fail with AudioExtentUnsupported rather than truncate its required audio, even though Video has no eligible visual sample
- **AND** the paired muted or confirmed no-audio Video SHALL not falsely trigger an audio-contribution error

### Requirement: Generated feature timing lineage and audio placement
The producer/consumer table in feature-integration-v1.md SHALL govern direct media, Text/Shape rasters, ChapterOverlay pieces, Layer/SoundLayer treatments and Transition entries. Canonical owner/part windows, source identity and feature classification SHALL survive temporary render expansion and cache reuse. Expansion SHALL not become a persistent derivation or an unfeatured entry. Required part failure SHALL not be silently omitted.

Retained source-field and audio-sample conversion SHALL use the named versioned adapters in feature-integration-v1.md. Exact output target length alone SHALL not establish placement or source correspondence. Integer-ms delay and fixed-decimal trim formatting SHALL not stand in for verified sample-index boundaries; unsupported conversions SHALL fail explicitly.

#### Scenario: Generated short visual entries
- **WHEN** a retained short Text/Shape raster or ChapterOverlay piece is converted into a temporary Image entry
- **THEN** its canonical timing/source lineage SHALL reach feature evaluation and SHALL not be discarded by ordinary timing quantization or counted twice in extent

#### Scenario: Sub-millisecond audible placement
- **WHEN** nonzero-origin, sub-millisecond retained audio fixtures are rendered through carry, speed, trim or split
- **THEN** acceptance SHALL measure first/last audible samples and source landmarks separately from total count, engine values and codec padding; embedded Video audio and mute/no-audio controls SHALL be included
