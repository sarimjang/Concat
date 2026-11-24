# jev-client Specification

## Purpose

`jev-client` is Concat's single connection to Jev, TypeSafe's classification model: where the user's API key is kept and read from, how a request reaches the API, and how a request is limited, refused or reported when Jev cannot answer. Features that embed Jev (`jevEmbedded`) build on it and fall back to their own behavior whenever it reports a reason.

## Requirements

### Requirement: Jev key is stored in one private file

The system SHALL store the Jev API key as the `jevApiKey` entry of a JSON object in `secrets.json` inside the app's config directory (`AppDirs.config`). On Unix the file SHALL have mode 0600 after every write, including when a file with wider permissions existed before; the write SHALL go to a staging file in the same directory that is then renamed over `secrets.json`. Saving or forgetting the key SHALL leave every other entry of the object unchanged. Forgetting the key SHALL remove only the `jevApiKey` entry, and SHALL remove the file when no entry is left. A missing file SHALL read as no key. A file that cannot be read, that is not a JSON object, or whose `jevApiKey` is not a valid key SHALL be reported as an error that names the file and does not contain its contents. When `secrets.json` exists but cannot be read as a JSON object, saving and forgetting the key SHALL return that error and SHALL leave the file unchanged, since entries that cannot be read cannot be kept.

Evidence: the same private-write pattern as concat-server/src/discovery.rs:76-111 (mode 0600 at creation, narrowed when the file existed, staged then renamed).

#### Scenario: A saved key reads back from a private file

- **WHEN** a key is saved and then loaded from the same config directory
- **THEN** the loaded key equals the saved key
- **AND** on Unix `secrets.json` has mode 0600

#### Scenario: Wider permissions are narrowed

- **WHEN** `secrets.json` exists with mode 0644 and a key is saved
- **THEN** `secrets.json` has mode 0600

#### Scenario: Other entries survive saving and forgetting

- **WHEN** `secrets.json` holds `{"other": 1}`, a key is saved, and the key is then forgotten
- **THEN** `secrets.json` holds `{"other": 1}`

#### Scenario: Forgetting the only entry removes the file

- **WHEN** `secrets.json` holds only `jevApiKey` and the key is forgotten
- **THEN** `secrets.json` no longer exists

#### Scenario: No file reads as no key

- **WHEN** the config directory has no `secrets.json`
- **THEN** loading returns no key and no error

#### Scenario: An unreadable file is an error without its contents

- **WHEN** `secrets.json` holds the text `not json ts_secret_value`
- **THEN** loading returns an error that names `secrets.json`
- **AND** the error text does not contain `ts_secret_value`

#### Scenario: A damaged file is left alone

- **WHEN** `secrets.json` holds the text `not json`, and a key is saved and then forgotten
- **THEN** both calls return an error that names `secrets.json`
- **AND** the file still holds exactly `not json`

---
### Requirement: A key is visible ASCII and is never printed

A key SHALL be accepted only when, after trimming surrounding whitespace, it is non-empty, at most 512 characters long, and every character is visible ASCII (U+0021 to U+007E). The key type's `Debug` and `Display` output SHALL be `***`; it SHALL NOT implement `Serialize` or `Clone`; and its text SHALL be readable only inside `concat-host`.

#### Scenario: Key validation

- **WHEN** a key is made from a string
- **THEN** it is accepted or refused as the table shows

##### Example: accepted and refused keys

| Input | Result | Notes |
| ----- | ------ | ----- |
| `"  ts_abc123  "` | accepted as `ts_abc123` | surrounding whitespace trimmed |
| `""` | refused | empty |
| `"   "` | refused | empty after trimming |
| `"ts_abc\r\nX-Evil: 1"` | refused | a line break would forge a header |
| `"ts abc"` | refused | inner space |
| `"ключ"` | refused | not ASCII |
| 513 × `"a"` | refused | longer than 512 |

#### Scenario: A key prints as stars

- **WHEN** a key made from `ts_abc123` is formatted with `{}` and with `{:?}`
- **THEN** both outputs are `***`

---
### Requirement: The environment source reads only CONCAT_JEV_API_KEY

The system SHALL offer a key source that reads only the environment variable `CONCAT_JEV_API_KEY`, applies the same validation as a stored key, and SHALL NOT read `secrets.json`. An unset, empty or invalid value SHALL read as no key, and an invalid value SHALL be logged without its text.

#### Scenario: The environment wins and the file is not read

- **WHEN** `secrets.json` holds key `ts_file` and `CONCAT_JEV_API_KEY` is `ts_env`
- **THEN** the environment source returns `ts_env`

#### Scenario: No variable means no key even with a stored key

- **WHEN** `secrets.json` holds key `ts_file` and `CONCAT_JEV_API_KEY` is unset
- **THEN** the environment source returns no key

---
### Requirement: No request is made without a key

A client built without a key SHALL answer every request and every connection check with the reason `no_key`, and SHALL NOT open a network connection.

#### Scenario: A keyless client stays off the network

- **WHEN** a client without a key, pointed at a loopback test server, is asked a question and then a connection check
- **THEN** both return `no_key`
- **AND** the test server accepted no connection

---
### Requirement: Requests go only to TypeSafe through the shipped roots

The client SHALL send requests to `https://api.typesafe.ai` (`POST /v1/systemone` for questions, `GET /v1/models` for the connection check) with the header `Authorization: Bearer <key>`. It SHALL build one agent per client that trusts only the root certificates Concat ships, with the TLS configuration that `net::Trust::Shipped` uses (BOUNDARIES D-9), through no proxy and with redirects turned off, and SHALL reuse that agent for every call. The endpoint SHALL be replaceable only by a loopback address — a host of `localhost`, `::1` or an IPv4 address in `127.0.0.0/8`, over `http` or `https` — for tests; any other endpoint SHALL be refused when it is set. No environment variable SHALL change the endpoint. The client SHALL NOT follow a redirect: a response with a 3xx status SHALL yield the reason `malformed` without its body being read, and nothing SHALL be sent to the address it names. A server whose certificate does not chain to a shipped root SHALL yield the reason `untrusted_certificate`, and the request SHALL NOT be retried.

Evidence: concat-host/src/net.rs:280-287 (`strict_agent_without_redirects`), concat-host/src/net.rs:291-305 (the shipped-roots-only TLS configuration it shares with `Trust::Shipped`, concat-host/src/net.rs:28-42); ureq 2.12.1 follows a 3xx to the address the server names and logs that address at debug level (src/unit.rs:212), unless the agent's redirects are 0, when it returns the 3xx response as it is (src/unit.rs:165).

#### Scenario: Only loopback endpoints replace the default

- **WHEN** the endpoint is set to a URL
- **THEN** it is accepted or refused as the table shows

##### Example: endpoints

| Endpoint | Result |
| -------- | ------ |
| (not set) | `https://api.typesafe.ai` |
| `http://127.0.0.1:8123` | accepted |
| `http://localhost:8123` | accepted |
| `https://[::1]:8123` | accepted |
| `https://example.com` | refused |
| `http://10.0.0.5:8123` | refused |
| `http://127.0.0.1.example.com` | refused |

#### Scenario: An untrusted certificate is reported, not retried

- **WHEN** the endpoint is a loopback TLS server presenting a self-signed certificate
- **THEN** the request returns `untrusted_certificate`
- **AND** the server saw one connection attempt

#### Scenario: A redirect is not followed

- **WHEN** a loopback test server answers a question and a connection check with a 302 whose `Location` is a second loopback test server
- **THEN** both return `malformed`
- **AND** the second server accepted no connection

---
### Requirement: Requests pin a model and keep the caller's order

Each request SHALL name a versioned model — `jev-1.14.0` unless the caller sets another — and the reply SHALL carry the `model` that the response names. The request body SHALL list the top-level `state` fields, the questions, and each Choice question's options in the order the caller gave them. Values nested inside a `state` field SHALL be sent as `serde_json` writes them.

#### Scenario: The caller's order reaches the wire

- **WHEN** a request has state fields `context`, `search`, `catalogue` and one Choice whose options are `zoom`, `blur`, `fade`, in that order
- **THEN** the body the server receives lists the state fields and the options in that same order
- **AND** the body's `model` is `jev-1.14.0`

#### Scenario: The answering model is reported

- **WHEN** a request names `jev-1.14.0` and the response's `model` is `jev-1.14.1`
- **THEN** the reply's model is `jev-1.14.1`

---
### Requirement: Answers are read as Noul and Choice

The client SHALL send Noul questions, with instructions and optional criteria for `true` and `false`, and Choice questions, with instructions and options that each carry an optional description. It SHALL read each answer under its question's id: for a Noul, the probability of yes; for a Choice, the chosen option, the API's `confidence` (how concentrated the probabilities are) and the probability of every option. Each answer SHALL report its `jevConfidence`: the probability of yes for a Noul, and the chosen option's probability for a Choice, which is not the API's `confidence`. The reply SHALL report the response's `usage.input_tokens`. A reply that lacks an answer for a question asked, gives an answer of another type, or gives a value that is not a number SHALL yield the reason `malformed`.

#### Scenario: Reading a Choice and a Noul

- **WHEN** the response answers `best` as a Choice and `exists` as a Noul
- **THEN** each answer is read as the table shows

##### Example: answers and their jevConfidence

| Response answer | Read as | `jevConfidence` |
| --------------- | ------- | --------------- |
| `best`: choice `warm`, confidence 0.4, probabilities `warm` 0.7, `cool` 0.3 | Choice `warm`, API confidence 0.4 | 0.7 |
| `exists`: noul 0.22 | Noul, yes 0.22 | 0.22 |

#### Scenario: A missing answer is malformed

- **WHEN** a request asks `best` and `exists` and the response answers only `best`
- **THEN** the request returns `malformed`

---
### Requirement: Rate limits are retried within a deadline

On status 429 or 529 the client SHALL retry, making at most 3 attempts in all. Before a retry it SHALL wait the whole number of seconds in the `Retry-After` header, capped at 10 seconds; when the header is absent or is not a whole number of seconds, it SHALL wait 0.5 seconds before the second attempt and 1 second before the third. It SHALL NOT begin a wait that would end after the call's deadline — 20 seconds after the call began unless the caller sets another — and SHALL then return `rate_limited` after a 429 or `overloaded` after a 529. No other status and no transport error SHALL be retried.

#### Scenario: A rate limit followed by success

- **WHEN** the server answers 429 with `Retry-After: 0` and then 200
- **THEN** the request returns the answers
- **AND** the server received 2 requests
- **AND** this month's usage file gained 1 line

#### Scenario: Attempts and waits

- **WHEN** the server answers as the table shows
- **THEN** the client returns what the table shows

##### Example: retry outcomes

| Server answers | Deadline | Result | Requests received |
| -------------- | -------- | ------ | ----------------- |
| 429, 429, 429 (`Retry-After: 0`) | 20 s | `rate_limited` | 3 |
| 529, 529, 529 (`Retry-After: 0`) | 20 s | `overloaded` | 3 |
| 429 with `Retry-After: 30` | 5 s | `rate_limited` without waiting | 1 |
| 401 | 20 s | `unauthorized` | 1 |
| 500 | 20 s | `server_error` 500 | 1 |

---
### Requirement: Failures are reasons that never carry the key

Every failure SHALL be returned as exactly one reason from this set, never as a panic: `no_key`, `budget_exceeded`, `budget_unknown`, `busy`, `offline`, `untrusted_certificate`, `timeout`, `unauthorized`, `rate_limited`, `overloaded`, `rejected`, `server_error`, `malformed`. `rejected` covers a 4xx status other than 401 and 429; it SHALL carry the status and at most 300 characters of the response body, with every occurrence of the key replaced by `***`. `server_error` covers a 5xx status other than 529 and SHALL carry the status only. A connection that cannot be made SHALL be `offline`; a response not received within the read timeout — 10 seconds unless the caller sets another, with 5 seconds to connect — SHALL be `timeout`. No reason's text SHALL contain the key.

#### Scenario: An echoed key is redacted

- **WHEN** the server answers 422 with a body that repeats the request's `Authorization` header
- **THEN** the request returns `rejected` with status 422
- **AND** its detail contains `***` and not the key

#### Scenario: A silent server times out

- **WHEN** the server accepts the connection and never answers, and the read timeout is 0.2 seconds
- **THEN** the request returns `timeout` within 1 second

#### Scenario: Nothing listening is offline

- **WHEN** the endpoint is a loopback port with nothing listening
- **THEN** the request returns `offline`

---
### Requirement: A monthly budget refuses requests before they are sent

Each reply that reports `usage.input_tokens` SHALL append one line to the usage file for the current UTC month, `jev-usage/<YYYY-MM>.tsv` in the app's data directory (`AppDirs.data`). The line SHALL hold the time in Unix seconds, the model and the input tokens, separated by tabs, and nothing else. This month's spend SHALL be the sum of those tokens priced at US$0.042 per million input tokens, TypeSafe's published price on 2026-10-26; output tokens are free. Before sending a request, the client SHALL return `budget_exceeded`, carrying the spend and the budget, when this month's spend is at least the monthly budget — US$1 unless the caller sets another — and SHALL return `budget_unknown` when this month's usage file exists but cannot be read, or when it cannot be opened for appending (creating the `jev-usage` folder and the file when they are missing); in each of these cases it SHALL NOT open a connection. The reply's line SHALL be written through the file opened before sending; a write that fails after that file was opened SHALL NOT turn an answered request into a failure. Lines that do not parse SHALL be skipped. A new month SHALL start from zero spend. The spend SHALL be readable without a network call. Connection checks SHALL NOT be budgeted or recorded.

#### Scenario: The budget is checked before sending

- **WHEN** this month's usage file holds 1,000,000 input tokens (US$0.042) and a request is made
- **THEN** the client behaves as the table shows

##### Example: budgets against a spend of US$0.042

| Monthly budget | Result | Connections opened |
| -------------- | ------ | ------------------ |
| US$0.04 | `budget_exceeded` with spend 0.042 and budget 0.04 | 0 |
| US$0.042 | `budget_exceeded` | 0 |
| US$0.05 | the request is sent | 1 |

#### Scenario: A new month starts from zero

- **WHEN** the previous month's usage file holds 30,000,000 input tokens and the current month has no usage file
- **THEN** this month's spend is 0 and a request is sent

#### Scenario: A reply appends one content-free line

- **WHEN** a request completes and its response reports 2,563 input tokens from `jev-1.14.0`
- **THEN** this month's usage file gains the line `<unix seconds>\tjev-1.14.0\t2563`

#### Scenario: A usage folder that cannot be written refuses the request

- **WHEN** the `jev-usage` folder exists but the current user cannot create or append to this month's usage file, and a request is made with a key and a spend under the budget
- **THEN** the client returns `budget_unknown`
- **AND** no connection is opened

---
### Requirement: At most a set number of calls are in flight

A client SHALL have at most 4 requests and connection checks in flight together unless the caller sets another limit of at least 1. A call beyond the limit SHALL wait for a free place for at most 10 seconds unless the caller sets another wait, and then SHALL return `busy` without opening a connection.

#### Scenario: A full client answers busy

- **WHEN** the limit is 1, one request is waiting on a server that answers after 1 second, and a second request is made with a wait of 0.1 seconds
- **THEN** the second request returns `busy` and the server saw one connection

---
### Requirement: The key is written and logged nowhere else

Apart from `secrets.json`, nothing the client writes SHALL contain the key: not the usage files, not a reason or a reply, and not a log line at any level, including the HTTP library's own. A string the server returns that leaves the client — the model that answered and the model names a connection check lists — SHALL have every occurrence of the key replaced by `***` and SHALL then be cut to at most 100 characters before it is written, logged or returned. The client SHALL log, at debug level, only a call's method and path, status or reason code, attempt, duration, input tokens and model, and never its state, questions, options or response body.

#### Scenario: The key lives in one file

- **WHEN** a key is saved and a request completes with a usage line, all under one temporary app directory
- **THEN** the key's text appears in exactly one file under that directory, `secrets.json`

#### Scenario: Logs carry neither the key nor the content

- **WHEN** log lines are captured at trace level while a request is retried once after a 429 and then answered
- **THEN** no captured line contains the key or any text of the request's state

#### Scenario: A key echoed by the server is hidden

- **WHEN** the server answers a question with the key as its `model`, and a connection check with the key as a model's name
- **THEN** the usage file, the reply, the check's names and every log line captured at trace level contain no key

---
### Requirement: The connection check lists models

The client SHALL offer a connection check that calls `GET /v1/models` and returns the model names the response lists, with the same reasons as a request for a failure. It SHALL NOT be budgeted or recorded in the usage file.

#### Scenario: Listing models

- **WHEN** the server answers `{"models": [{"name": "jev-latest", "description": "…", "release_date": "2026-10-14"}]}`
- **THEN** the check returns `["jev-latest"]`
- **AND** no usage file was created

---
### Requirement: Nothing uses the client until a feature asks

Reading `secrets.json`, reading `CONCAT_JEV_API_KEY` and opening a Jev connection SHALL each happen only when an embedding feature asks for a key or a client. Loading the module and starting a Concat process SHALL do none of them.

#### Scenario: A process that uses no Jev feature leaves no trace

- **WHEN** a headless Concat process starts with a scratch home and runs a journey that uses no Jev feature
- **THEN** the scratch home contains no `secrets.json` and no `jev-usage` folder

---
### Requirement: Desktop consumers share an effective policy generation

Desktop GUI search and every API embedded by the same desktop host SHALL share one effective enable flag, monthly budget and generation. A policy save or key replacement or clear SHALL advance the generation, close search admission before background persistence, and invalidate both consumers cached clients and rankings. Policy Save SHALL write only the host-owned non-secret jev-policy.json with enabled and monthlyBudgetUsd, using an error-reporting dedicated writer separate from settings.json. Key Save and Clear SHALL write only secrets storage, preserving the last successfully loaded or saved policy rather than saving policy drafts. These distinct operations SHALL be serialized, without a cross-file atomic commit claim. Successful Policy Save SHALL publish the requested policy and clear a failure-disable latch; successful key mutation SHALL preserve that latch if set. Policy-load failure or failure of an accepted policy/key mutation SHALL latch current-process desktop use disabled with a non-secret error until explicit successful Policy Save. Read-only saved-key presence or status failures SHALL report a non-secret error without changing shared policy or generation. Restart SHALL reload on-disk policy: corrupt policy SHALL remain disabled with budget zero; a last-saved enabled policy can enable again. Failure messages SHALL disclose this restart boundary. Desktop startup SHALL load and inject this shared policy before either consumer is used. Headless clients SHALL NOT read this desktop policy or jev-policy.json and SHALL keep their existing environment-only key source and default configuration. Existing secret storage, model pinning, transport trust, endpoint restrictions and ledger contracts SHALL remain unchanged.

#### Scenario: One policy for both consumers

- **WHEN** the desktop saves enabled with budget USD 0.04
- **THEN** both GUI and window API clients use that effective budget, while an independent headless client retains its existing USD 1 default

#### Scenario: Mutation failure

- **WHEN** a key replacement begins and its private write fails
- **THEN** the generation advances, old clients and rankings cannot be used, desktop searches remain disabled, and the failure does not expose the key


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