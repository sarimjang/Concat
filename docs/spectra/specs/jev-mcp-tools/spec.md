# jev-mcp-tools Specification

## Purpose

`jev-mcp-tools` lets an agent ask whether Concat's built-in Jev is in use, with which model and at what cost this month, without the key ever leaving Concat and without a network call; and it defines the one shape, `{decision, jevConfidence, jevBand}`, in which tools that embed Jev return a judgement, so that the agent reviews only the judgements the code was not sure of.

## Requirements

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


<!-- @trace
source: jev-settings
updated: 2026-11-24
code:
  - TRANSLATING.md
  - scripts/locales.py
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-host/src/jev/desktop.rs
  - src/crates/concat-host/src/jev/desktop_generation_tests.rs
  - src/crates/concat-host/src/jev/desktop_owned_mutation_tests.rs
  - src/crates/concat-host/src/jev/mod.rs
  - src/crates/concat-host/src/jev/search.rs
  - src/crates/concat-host/src/jev/status.rs
  - src/crates/concat-host/src/jev/usage.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/jev_routing_tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/settings/jev.rs
  - src/crates/concat/src/panes/settings/jev/check.rs
  - src/crates/concat/src/panes/settings/jev/check_tests.rs
  - src/crates/concat/src/panes/settings/jev/tests.rs
  - src/crates/concat/src/panes/settings/jev_ui.rs
  - src/crates/concat/src/panes/settings/jev_ui/usage_tests.rs
  - src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs
  - src/crates/concat/src/platform.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat/src/studio/chains.rs
  - src/crates/concat/src/studio/shelf_search.rs
  - src/crates/concat/src/studio/shelf_search/state.rs
  - src/crates/concat/src/studio/shelf_search/state/tests.rs
  - src/crates/concat/src/studio/shelf_search/state/worker_tests.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/jev-settings.slint
  - src/crates/concat/ui/dialogs/settings.slint
  - src/crates/concat/ui/primitives/modal.slint
tests:
  - scripts/tests/test_locales.py
  - src/crates/concat-host/tests/jev_logs.rs
  - src/crates/concat-mcp/tests/e2e.rs
-->

---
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


<!-- @trace
source: jev-settings
updated: 2026-11-24
code:
  - TRANSLATING.md
  - scripts/locales.py
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-host/src/jev/desktop.rs
  - src/crates/concat-host/src/jev/desktop_generation_tests.rs
  - src/crates/concat-host/src/jev/desktop_owned_mutation_tests.rs
  - src/crates/concat-host/src/jev/mod.rs
  - src/crates/concat-host/src/jev/search.rs
  - src/crates/concat-host/src/jev/status.rs
  - src/crates/concat-host/src/jev/usage.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/jev_routing_tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/settings/jev.rs
  - src/crates/concat/src/panes/settings/jev/check.rs
  - src/crates/concat/src/panes/settings/jev/check_tests.rs
  - src/crates/concat/src/panes/settings/jev/tests.rs
  - src/crates/concat/src/panes/settings/jev_ui.rs
  - src/crates/concat/src/panes/settings/jev_ui/usage_tests.rs
  - src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs
  - src/crates/concat/src/platform.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat/src/studio/chains.rs
  - src/crates/concat/src/studio/shelf_search.rs
  - src/crates/concat/src/studio/shelf_search/state.rs
  - src/crates/concat/src/studio/shelf_search/state/tests.rs
  - src/crates/concat/src/studio/shelf_search/state/worker_tests.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/jev-settings.slint
  - src/crates/concat/ui/dialogs/settings.slint
  - src/crates/concat/ui/primitives/modal.slint
tests:
  - scripts/tests/test_locales.py
  - src/crates/concat-host/tests/jev_logs.rs
  - src/crates/concat-mcp/tests/e2e.rs
-->

---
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


<!-- @trace
source: jev-settings
updated: 2026-11-24
code:
  - TRANSLATING.md
  - scripts/locales.py
  - src/crates/concat-api/src/jev.rs
  - src/crates/concat-api/src/lib.rs
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-host/src/jev/desktop.rs
  - src/crates/concat-host/src/jev/desktop_generation_tests.rs
  - src/crates/concat-host/src/jev/desktop_owned_mutation_tests.rs
  - src/crates/concat-host/src/jev/mod.rs
  - src/crates/concat-host/src/jev/search.rs
  - src/crates/concat-host/src/jev/status.rs
  - src/crates/concat-host/src/jev/usage.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/jev_routing_tests.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/settings/jev.rs
  - src/crates/concat/src/panes/settings/jev/check.rs
  - src/crates/concat/src/panes/settings/jev/check_tests.rs
  - src/crates/concat/src/panes/settings/jev/tests.rs
  - src/crates/concat/src/panes/settings/jev_ui.rs
  - src/crates/concat/src/panes/settings/jev_ui/usage_tests.rs
  - src/crates/concat/src/panes/settings/jev_ui/widget_tests.rs
  - src/crates/concat/src/platform.rs
  - src/crates/concat/src/studio.rs
  - src/crates/concat/src/studio/chains.rs
  - src/crates/concat/src/studio/shelf_search.rs
  - src/crates/concat/src/studio/shelf_search/state.rs
  - src/crates/concat/src/studio/shelf_search/state/tests.rs
  - src/crates/concat/src/studio/shelf_search/state/worker_tests.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/jev-settings.slint
  - src/crates/concat/ui/dialogs/settings.slint
  - src/crates/concat/ui/primitives/modal.slint
tests:
  - scripts/tests/test_locales.py
  - src/crates/concat-host/tests/jev_logs.rs
  - src/crates/concat-mcp/tests/e2e.rs
-->

---
### Requirement: jev.status never returns the key and leaves no trace

`jev.status` SHALL NOT include the key's text, or any text of `secrets.json`, in its reply. It SHALL NOT open a network connection or build a Jev client, and SHALL NOT create, change or remove any file or folder: it reads the key source and this month's usage file and nothing else. It SHALL therefore be answered on the API's own thread, not as a job.

Evidence: concat-host/src/jev/status.rs:92-112 (reads the key only to see whether there is one, and builds no client), concat-mcp/tests/e2e.rs:716-758

#### Scenario: The key is not in the reply

- **WHEN** the key source holds the key `ts_status_secret` and an agent calls `jev_status`
- **THEN** the tool's text and structured content do not contain `ts_status_secret`

#### Scenario: A call leaves no files

- **WHEN** a headless `concat-mcp` with a scratch home and no `CONCAT_JEV_API_KEY` answers `jev_status`
- **THEN** the reply has `state` `disabled` and `reason` `no_key`
- **AND** the scratch home contains no `secrets.json` and no `jev-usage` folder

---
### Requirement: An older window is not asked for jev.status

Before sending `jev.status`, the MCP tool `jev_status` SHALL ask the backend whether it serves `jev`. When the backend is a window whose `version` does not list `jev`, the tool SHALL refuse with `Invalid`, naming `jev` and saying to update Concat, and SHALL send no `jev.status` request.

Evidence: concat-mcp/src/backend.rs:72-74, concat-mcp/src/tools.rs:1251-1261

#### Scenario: An older window

- **WHEN** an MCP client calls `jev_status` through a window whose `version` lists no `jev`
- **THEN** the tool returns an `Invalid` error naming `jev` and saying to update Concat
- **AND** the window received no `jev.status` request

---
### Requirement: A Jev judgement is returned as decision, jevConfidence and jevBand

A tool or feature that embeds Jev SHALL return each judgement as an object with exactly the fields `decision`, `jevConfidence` and `jevBand`, where `decision` is what the feature decided, `jevConfidence` is the probability Jev returned (BOUNDARIES a6), and `jevBand` is `auto`, `review` or `reject`. The band SHALL be computed by code from thresholds the feature supplies: a lower threshold `rejectAtMost` and an upper threshold `autoAtLeast`, both finite, with `0 ≤ rejectAtMost < autoAtLeast ≤ 1`; thresholds outside these bounds SHALL be refused when they are made. Given the feature's own rule verdict (`yes`, `no` or `unsure`) for the same question, the band SHALL be `auto` when the rule says `yes` and `jevConfidence ≥ autoAtLeast`, `reject` when the rule says `no` and `jevConfidence ≤ rejectAtMost`, and `review` otherwise, including when `jevConfidence` is not a finite number in `0..1`. No field named `needs_review`, `band` or `confidence` SHALL be used in its place.

Evidence: concat-host/src/jev/band.rs:19-99

#### Scenario: Bands at and around the thresholds

- **WHEN** thresholds `rejectAtMost` 0.2 and `autoAtLeast` 0.8 judge each case the table shows
- **THEN** the band is as the table shows

##### Example: bands with rejectAtMost 0.2 and autoAtLeast 0.8

| Rule | `jevConfidence` | `jevBand` | Notes |
| ---- | --------------- | --------- | ----- |
| yes | 0.8 | `auto` | exactly the upper threshold |
| yes | 1.0 | `auto` | |
| yes | 0.79 | `review` | just below the upper threshold |
| yes | 0.1 | `review` | the rule and Jev disagree |
| no | 0.2 | `reject` | exactly the lower threshold |
| no | 0.0 | `reject` | |
| no | 0.21 | `review` | just above the lower threshold |
| no | 0.9 | `review` | the rule and Jev disagree |
| unsure | 0.95 | `review` | the rule is not sure |
| unsure | 0.05 | `review` | the rule is not sure |
| yes | 0.5 | `review` | Jev is not sure |
| yes | NaN | `review` | not a probability |
| yes | 1.5 | `review` | not a probability |
| no | -0.1 | `review` | not a probability |

#### Scenario: Thresholds are checked when made

- **WHEN** thresholds are made from each pair the table shows
- **THEN** they are accepted or refused as the table shows

##### Example: threshold pairs

| `rejectAtMost` | `autoAtLeast` | Result |
| -------------- | ------------- | ------ |
| 0.0 | 1.0 | accepted |
| 0.2 | 0.8 | accepted |
| 0.5 | 0.5 | refused |
| 0.8 | 0.2 | refused |
| -0.1 | 0.8 | refused |
| 0.2 | 1.1 | refused |
| NaN | 0.8 | refused |

#### Scenario: The judgement's JSON

- **WHEN** thresholds 0.2 and 0.8 judge the decision `"concat.zoom"` with `jevConfidence` 0.91 and the rule saying yes
- **THEN** the judgement serialises as `{"decision": "concat.zoom", "jevConfidence": 0.91, "jevBand": "auto"}`