## Purpose

Let an agent find out what it can do here, with these permissions and this build, without loading the project or being told about capabilities that are not there. What it costs is measured, not promised.

## ADDED Requirements

### Requirement: One contract, only what is allowed

The system SHALL serve one read-only query contract to both the API and MCP, SHALL return only capabilities the current build and permissions allow, each with its support level and the roles it still needs, and SHALL NOT return the whole project.

#### Scenario: An unsupported term is named, not invented

- **GIVEN** a term no reviewed owner defines
- **THEN** the answer is Unsupported with a reason and no made-up capability

#### Scenario: An unauthorised target is unavailable

- **GIVEN** a target the caller is not allowed to see
- **THEN** the answer is Unavailable, the same as for one that does not exist

### Requirement: No second catalogue or apply path

The system SHALL consult the existing owners for meaning and recipes, SHALL NOT keep a duplicate capability catalogue, and SHALL NOT apply anything.

#### Scenario: Only a description comes back

- **GIVEN** a valid request
- **THEN** the answer holds descriptions and no edit is applied

### Requirement: Compact by default, complete when paged

The system SHALL answer briefly by default and in more detail on request, SHALL page with a continuation, and SHALL NOT truncate a blocking reason. An oversized query SHALL be refused or paged, never silently cut.

#### Scenario: A block survives paging

- **GIVEN** a query whose answer is paged and one item is blocked
- **THEN** the block and its reason appear in the page that holds it

### Requirement: Versions and identities are checked

The system SHALL refuse a stale tool version or an identifier from an older version rather than answer from it.

#### Scenario: An old version is refused

- **GIVEN** an old tool version
- **THEN** the query is refused with that reason

### Requirement: Cost is recorded, not claimed

The system SHALL record the cold-start cost as numbers for tokens, round trips and first acceptable result, without requiring another model, and SHALL NOT claim a saving without a paired measurement.

#### Scenario: A cost record has numbers

- **GIVEN** a finished query
- **THEN** the record holds its token and round-trip counts and no percentage saving

#### Scenario: A locked composition still binds an intent

- **GIVEN** visible group 7, centre 8 and title 9
- **WHEN** group 7 orbits 8 on the composition surface with the camera locked and 9 preserved
- **THEN** the answer is the Orbit intent with those roles or a reason, never the project
