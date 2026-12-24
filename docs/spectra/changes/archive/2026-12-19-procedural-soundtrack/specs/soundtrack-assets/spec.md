## Purpose

Make music locally, reproducibly and with rights that are known: the same description always gives the same sound, and every asset says where it came from. It produces assets only; it never places them on a timeline.

## ADDED Requirements

### Requirement: The same description gives the same sound

The system SHALL produce identical PCM bytes for the same seed, parameters and version, and SHALL record the seed, version, a summary of the parameters and a digest of the bytes. A different seed SHALL give a different sound.

#### Scenario: A replay is byte for byte the same

- **GIVEN** seed 19, 120 beats per minute and a declared length
- **WHEN** the asset is made twice
- **THEN** both PCM buffers and their digests are equal

#### Scenario: Another seed is another sound

- **GIVEN** the same parameters with seed 20
- **THEN** the digest differs from seed 19

### Requirement: Only owned synthesis, with recorded rights

The system SHALL synthesise from its own oscillators and envelopes and SHALL NOT fetch, embed or read an external sample or connect to the network. Every asset SHALL carry an origin, a version and a rights statement.

#### Scenario: No external sample is used

- **GIVEN** a request naming an outside sample
- **THEN** it is refused, and nothing is downloaded

### Requirement: Bounded and without clipping

The system SHALL refuse a length or note count beyond its declared limit, and SHALL scale the mix to leave headroom instead of clipping. It SHALL report the peak it reached.

#### Scenario: Too long is refused

- **GIVEN** a length beyond the declared maximum
- **THEN** it is refused with that reason

#### Scenario: A loud mix does not clip

- **GIVEN** many notes at full level
- **WHEN** they are mixed
- **THEN** the absolute peak stays within the headroom and is reported

### Requirement: Assets are returned, never placed

The system SHALL return assets and their descriptions only. It SHALL NOT create a timeline item, a sound layer or an applied edit.

#### Scenario: Nothing is placed

- **GIVEN** a generated asset
- **THEN** no timeline or sound layer is changed
