## MODIFIED Requirements

### Requirement: The reason a status is disabled

The status SHALL be decided in this order, and the first that applies SHALL be the result: the key source cannot be read → `disabled` with `key_unreadable`; it holds no key → `disabled` with `no_key`; TypeSafe refused that key (HTTP 401) in this process and no request with it has succeeded since → `disabled` with `key_rejected`; this month's usage file exists but cannot be read → `disabled` with `budget_unknown`; this month's spend is at least the monthly budget, compared as jev-client compares it before sending → `disabled` with `budget_exceeded`; otherwise `enabled`. A key source that cannot be read SHALL NOT make the call fail, and the reply SHALL NOT carry the error's text. `usage` SHALL be reported whatever the state, and SHALL be left out only when the usage file cannot be read. When TypeSafe refuses a key, the process SHALL log one warning that names no key; it SHALL remember the refusal only in memory, by a fingerprint of the key, so a different key, or a restart, is not affected.

Evidence: concat-host/src/jev/status.rs:95-116, concat-host/src/jev/mod.rs:446-468, concat-host/src/jev/mod.rs:304, concat-host/src/jev/mod.rs:316-324, concat-host/src/jev/mod.rs:512-540

#### Scenario: Each reason

- **WHEN** `jev.status` is called with the key source and usage file in each state the table shows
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

- **WHEN** a Jev request with key A is answered 401, then `jev.status` is called with key A, then with key B, and then a request with key A succeeds and `jev.status` is called with key A again
- **THEN** the first status is `disabled` with `key_rejected`, the second is `enabled`, and the third is `enabled`; the log has one warning for the refusal and it does not contain key A
