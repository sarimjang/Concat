## Purpose

Turn a chosen set of roles and a real playback size into conditions that keep essential information readable and protected, and say plainly when no arrangement can. It advises other owners; it never becomes a second style, text or camera service.

## ADDED Requirements

### Requirement: Each declared size gets its own conditions

The system SHALL take the actual playback size, the selected roles and the caller's declared minimum readable height and safe area, and SHALL return one constraint set per size. It SHALL NOT scale one size's result into another and SHALL NOT use a hidden constant in place of a declared value.

#### Scenario: A landscape design on a tall frame

- **GIVEN** a 16:9 composition and a 1080×1920 playback size
- **THEN** the conditions are computed for the tall frame, not scaled from 1920×1080

##### Example: Four sizes, four answers

- **GIVEN** sizes 1920×1080, 1080×1920, 720×1280 and 1080×1080 and a minimum readable height of 48
- **WHEN** constraints are made for one title role
- **THEN** each size has its own placement and every text height is at least 48

### Requirement: Essential information is never shrunk or cropped

The system SHALL keep consent options, required text and privacy masking at or above the declared minimum and inside the safe area. When no arrangement fits, it SHALL refuse and name which essential item has no room, rather than shrinking it or moving it off frame.

#### Scenario: No room for a consent option

- **GIVEN** a size where the consent options cannot all be readable
- **THEN** the result is a refusal naming the options, and no option is dropped or shrunk

### Requirement: Conflicts are explicit and only affected conditions change

The system SHALL list every conflict between roles, margins and protected areas instead of silently applying a priority. Changing one role SHALL change only the conditions that depend on it, and SHALL NOT change cut points, caption text or timing.

#### Scenario: Warmer colour leaves the cut alone

- **GIVEN** constraints for a shot
- **WHEN** the colour role changes from cool to warm
- **THEN** colour conditions change and the cut point, caption text and interval do not

### Requirement: Only existing owners are bound

The system SHALL express every requirement as a binding to an existing capability key (typography, lighting, camera, group or intent) and SHALL return a needs-capability result when one is not available. It SHALL NOT implement a second style store, font, layout, camera or light service.

#### Scenario: A missing capability is reported

- **GIVEN** a design that needs a typography capability not yet handed over
- **THEN** the result names that capability and does not lay the text out itself

### Requirement: The same input gives the same constraints

The system SHALL be deterministic for the same roles, sizes and declared values. Any changed input SHALL give recomputed conditions or a refusal, never the earlier result unchanged.

#### Scenario: A changed size is recomputed

- **GIVEN** constraints made for 1080×1920
- **WHEN** they are requested for 1080×1080
- **THEN** the result is recomputed or refused, not the earlier one returned
