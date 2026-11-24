## MODIFIED Requirements

### Requirement: jev.status reports whether Jev is in use

The API SHALL answer the method `jev.status`, which takes no parameters, with an object holding `state`, `keySource`, `model`, and, when this month's usage file can be read, `usage`. `state` SHALL be `enabled` or `disabled`; a `disabled` status SHALL carry `reason`, and an `enabled` one SHALL NOT. `keySource` SHALL be `saved` when the key is read from `secrets.json` and `environment` when it is read from `CONCAT_JEV_API_KEY`. `model` SHALL be the model a Jev request names by default (`jev-1.14.0`). For an API embedded by the desktop host, state and budget SHALL be read from the shared effective desktop policy; the model SHALL remain pinned. APIs without desktop policy injection SHALL retain the existing defaults. `usage` SHALL hold `month` (the UTC month as `YYYY-MM`), `inputTokens`, `usd` and `budgetUsd`, as jev-client prices them. The API SHALL list `jev` among the `capabilities` of its `version` reply. The MCP tool `jev_status` SHALL forward `jev.status` and return its reply.

Evidence: concat-host/src/jev/status.rs:45-58, concat-host/src/jev/mod.rs:395-407, concat-api/src/message.rs:359-365, concat-api/src/message.rs:576-577, concat-api/src/lib.rs:90-97, concat-api/src/lib.rs:622, concat-api/src/jev.rs:23-25, concat-mcp/src/tools.rs:640-648, concat-mcp/src/tools.rs:1251-1261

#### Scenario: Nothing set up

- **WHEN** `jev.status` is called on an API without desktop policy injection whose environment key source holds no key, over a data folder with no usage file
- **THEN** the reply is `{"state": "disabled", "reason": "no_key", "keySource": "environment", "model": "jev-1.14.0", "usage": {"month": <this month>, "inputTokens": 0, "usd": 0, "budgetUsd": 1}}`

#### Scenario: A key and spend below the budget

- **WHEN** an API without desktop policy injection uses the default budget, its key source holds a valid key, and this month's usage file records 1,000,000 input tokens
- **THEN** `state` is `enabled`, there is no `reason`, and `usage` has `inputTokens` 1000000 and `usd` 0.042

#### Scenario: The capability is listed

- **WHEN** `version` is called
- **THEN** its `capabilities` include `jev`

#### Scenario: Desktop effective budget

- **WHEN** the desktop policy is enabled with budget USD 0.04 and readable usage reports USD 0.042
- **THEN** window jev.status reports disabled/budget_exceeded with budgetUsd 0.04 and model jev-1.14.0


### Requirement: The reason a status is disabled

For an API with injected desktop policy that is disabled or being mutated, status SHALL first be disabled with user_disabled. For an enabled desktop API, or an API without desktop policy injection, the status SHALL be decided in this order, and the first that applies SHALL be the result: the key source cannot be read → `disabled` with `key_unreadable`; it holds no key → `disabled` with `no_key`; TypeSafe refused that key (HTTP 401) in this process and no request with it has succeeded since → `disabled` with `key_rejected`; this month's usage file exists but cannot be read → `disabled` with `budget_unknown`; this month's spend is at least the monthly budget, compared as jev-client compares it before sending → `disabled` with `budget_exceeded`; otherwise `enabled`. A key source that cannot be read SHALL NOT make the call fail, and the reply SHALL NOT carry the error's text. `usage` SHALL be reported whatever the state, and SHALL be left out only when the usage file cannot be read. When TypeSafe refuses a key, the process SHALL log one warning that names no key; it SHALL remember the refusal only in memory, by a fingerprint of the key, so a different key, or a restart, is not affected.

Evidence: concat-host/src/jev/status.rs:95-116, concat-host/src/jev/mod.rs:446-468, concat-host/src/jev/mod.rs:304, concat-host/src/jev/mod.rs:316-324, concat-host/src/jev/mod.rs:512-540

#### Scenario: Each reason

- **WHEN** an API without desktop policy injection uses the default budget and `jev.status` is called with the key source and usage file in each state the table shows
- **THEN** the reply is as the table shows

##### Example: states and reasons

| Key source | This month's usage file | `state` | `reason` | `usage` |
| ---------- | ----------------------- | ------- | -------- | ------- |
| `secrets.json` holds `not json ts_secret_value` | absent | `disabled` | `key_unreadable` | present, 0 tokens |
| no key | absent | `disabled` | `no_key` | present, 0 tokens |
| no key | a folder, so it cannot be read | `disabled` | `no_key` | absent |
| a valid key | a folder, so it cannot be read | `disabled` | `budget_unknown` | absent |
| a valid key | 30,000,000 input tokens (US$1.26) | `disabled` | `budget_exceeded` | present, `usd` 1.26 |
| a valid key | absent | `enabled` | none | present, 0 tokens |

#### Scenario: A refused key

- **WHEN** an API without desktop policy injection is below budget, a Jev request with key A is answered 401, then `jev.status` is called with key A, then with key B, and then a request with key A succeeds and `jev.status` is called with key A again
- **THEN** the first status is `disabled` with `key_rejected`, the second is `enabled`, and the third is `enabled`; the log has one warning for the refusal and it does not contain key A

#### Scenario: Desktop disabled reason precedes key reasons

- **WHEN** the desktop switch is off or a policy mutation is pending, including when no key exists
- **THEN** window jev.status reports disabled/user_disabled and keySource saved, retains readable usage, and makes no network call

#### Scenario: Explicit check does not enable desktop use

- **WHEN** a user-requested connection check succeeds while the desktop switch is off
- **THEN** the window status remains disabled/user_disabled


### Requirement: The key source depends on the program that embeds the API

An API SHALL read the key only from `CONCAT_JEV_API_KEY` unless the program that builds it says otherwise, and SHALL then ignore `secrets.json`. The API that the Concat window serves SHALL read the key from `secrets.json` in the app's config folder and SHALL receive the shared effective desktop policy from its embedder. Merely selecting the saved key source SHALL NOT implicitly inject desktop policy. `concat --mcp headless`, the standalone `concat-mcp` binary and `concat-cli` SHALL read it only from `CONCAT_JEV_API_KEY`.

Evidence: concat-host/src/jev/status.rs:21-41, concat-api/src/lib.rs:287-289, concat-api/src/lib.rs:367, concat-api/src/jev.rs:18-20, concat/src/panes/settings.rs:866-868

#### Scenario: A headless API ignores a saved key

- **WHEN** `secrets.json` holds a valid key, `CONCAT_JEV_API_KEY` is unset, and `jev.status` is called on an API built with no key source set
- **THEN** `state` is `disabled`, `reason` is `no_key` and `keySource` is `environment`

#### Scenario: The window's API reads the saved key

- **WHEN** `secrets.json` holds a valid key and `jev.status` is called on an API set to read the saved key with its desktop policy enabled
- **THEN** `state` is `enabled` and `keySource` is `saved`

#### Scenario: The standalone server takes the agent's key from the environment

- **WHEN** the standalone `concat-mcp` runs headless with `CONCAT_JEV_API_KEY` set to a valid key and an agent calls `jev_status`
- **THEN** `state` is `enabled` and `keySource` is `environment`

#### Scenario: Headless ignores desktop switch

- **WHEN** desktop preferences disable Jev but a headless API has a valid CONCAT_JEV_API_KEY and zero spend
- **THEN** its status is enabled with keySource environment and the existing default budget, without reading desktop preferences or the saved key
