## ADDED Requirements

### Requirement: Desktop consumers share an effective policy generation

Desktop GUI search and every API embedded by the same desktop host SHALL share one effective enable flag, monthly budget and generation. A policy save or key replacement or clear SHALL advance the generation, close search admission before background persistence, and invalidate both consumers cached clients and rankings. Policy Save SHALL write only the host-owned non-secret jev-policy.json with enabled and monthlyBudgetUsd, using an error-reporting dedicated writer separate from settings.json. Key Save and Clear SHALL write only secrets storage, preserving the last successfully loaded or saved policy rather than saving policy drafts. These distinct operations SHALL be serialized, without a cross-file atomic commit claim. Successful Policy Save SHALL publish the requested policy and clear a failure-disable latch; successful key mutation SHALL preserve that latch if set. Policy-load failure or failure of an accepted policy/key mutation SHALL latch current-process desktop use disabled with a non-secret error until explicit successful Policy Save. Read-only saved-key presence or status failures SHALL report a non-secret error without changing shared policy or generation. Restart SHALL reload on-disk policy: corrupt policy SHALL remain disabled with budget zero; a last-saved enabled policy can enable again. Failure messages SHALL disclose this restart boundary. Desktop startup SHALL load and inject this shared policy before either consumer is used. Headless clients SHALL NOT read this desktop policy or jev-policy.json and SHALL keep their existing environment-only key source and default configuration. Existing secret storage, model pinning, transport trust, endpoint restrictions and ledger contracts SHALL remain unchanged.

#### Scenario: One policy for both consumers

- **WHEN** the desktop saves enabled with budget USD 0.04
- **THEN** both GUI and window API clients use that effective budget, while an independent headless client retains its existing USD 1 default

#### Scenario: Mutation failure

- **WHEN** a key replacement begins and its private write fails
- **THEN** the generation advances, old clients and rankings cannot be used, desktop searches remain disabled, and the failure does not expose the key

### Requirement: Desktop generations define admission for every HTTP attempt

A desktop attempt SHALL atomically compare its captured generation with the current generation and obtain admission under the same short lock used to advance policy generation. Search admission SHALL also require the effective enable flag. GUI search SHALL additionally require query-edit intent for its captured generation as defined by asset-search; mutation SHALL revoke prior GUI intent and pending debounce callbacks, without automatically replaying existing queries. Explicit settings checks SHALL instead require a user-action permit for their captured generation, including while disabled. Admission SHALL occur after waiting for a client slot and before each HTTP attempt, including retries after backoff. An attempt invalidated before admission SHALL NOT start HTTP. Once admitted, an attempt SHALL count as in flight even if its socket write has not yet occurred; advancing the generation SHALL NOT promise to recall it. No network, DNS, retry sleep or filesystem operation SHALL hold the policy lock or run on the UI event loop. Responses from obsolete generations SHALL NOT be published to UI or search results, but billed responses SHALL retain existing ledger accounting. Later retries SHALL require fresh admission. The existing four search-work slots for each of the GUI and window API consumers SHALL survive generation changes, client replacement and cache invalidation. Old work SHALL retain its own slot until actual termination, even if its waiter already received fallback. Completion SHALL release only that work's slot once and SHALL NOT release a new-generation slot. Settings checks SHALL have a separate host-owned single-work limit retained across sheet closure, reopening and generation changes until actual termination. Headless limits SHALL remain unchanged. An obsolete search SHALL complete once with substring fallback and user_disabled if the current policy is disabled, otherwise busy; it SHALL NOT automatically resubmit itself.

#### Scenario: Update wins the admission race

- **WHEN** an old-generation search is held before admission and a policy update advances the generation before it is released
- **THEN** the loopback server receives no request from that attempt and the waiter receives one fallback

#### Scenario: Admission wins the update race

- **WHEN** an attempt is admitted before the generation advances and returns a billed ranking afterwards
- **THEN** it is allowed to finish and record usage, but its ranking is not published or cached

#### Scenario: Retry loses admission

- **WHEN** a desktop attempt receives 429 and the generation changes during its existing backoff
- **THEN** the old generation sends no subsequent attempt and completes with fallback

#### Scenario: Rotation cannot multiply work slots

- **WHEN** four admitted GUI search workers and four admitted API search workers are held by barriers, and policy or key generations change repeatedly with new query attempts
- **THEN** each consumer has at most four live search workers across all generations, old workers retain their slots until they terminate, and stale completions never free a new worker's slot
- **AND** closing and reopening settings cannot start a second check while its first check worker is still active

#### Scenario: Queue and explicit check

- **WHEN** an explicitly requested connection check waits for a slot while disabled and its generation changes before that slot is available
- **THEN** it sends no HTTP request and cannot publish an old success
