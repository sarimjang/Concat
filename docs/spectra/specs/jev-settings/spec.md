# jev-settings Specification

## Purpose

Jev settings give desktop users explicit control over the saved credential and the policy shared by GUI search and the window API. They expose local usage estimates without revealing a stored credential.

## Requirements

### Requirement: Desktop settings start disabled and keep non-secret preferences

The desktop SHALL provide one switch controlling GUI search and window API use of Jev. The host SHALL own AppDirs.config/jev-policy.json with only enabled (boolean) and monthlyBudgetUsd (finite non-negative number). A missing file or missing fields in an otherwise valid object SHALL use false and USD 1 respectively. Invalid JSON, a non-object, invalid types including null, unknown fields, invalid budgets or read errors SHALL produce a non-secret error and an effective disabled policy with budget zero, not default USD 1. Desktop startup SHALL load and inject this shared policy; headless SHALL NOT load the file. The system SHALL persist only those two non-secret fields through a dedicated error-reporting writer, not Preferences::save or settings.json, with a distinct unique staging file and rename, and SHALL display the pinned model jev-1.14.0 without a model selector. It SHALL accept only finite, non-negative budget values; zero SHALL block budgeted requests. Invalid input SHALL leave the previous saved value unchanged. Policy Save SHALL write only jev-policy.json; Key Save and Clear SHALL write only the secrets storage and SHALL NOT commit policy drafts. Each operation SHALL report its own result; no cross-file atomic commit SHALL be claimed. Headless policy SHALL remain unchanged.

#### Scenario: Upgrade with a saved key

- **WHEN** jev-policy.json is missing and a saved key exists
- **THEN** GUI and window API Jev search are disabled, the budget is USD 1, and the key is retained without being shown

#### Scenario: Budget validation and restart

- **WHEN** the user saves enabled with budget 0, restarts, then attempts to save a negative or non-finite budget
- **THEN** enabled and budget 0 survive restart and the invalid edit is refused without changing the saved zero

#### Scenario: Corrupt policy is not a default allowance

- **WHEN** jev-policy.json contains invalid JSON, enabled as a string, monthlyBudgetUsd as null or a negative number, or an unknown field
- **THEN** startup reports a non-secret error and shares disabled with budget zero rather than silently enabling or restoring USD 1

#### Scenario: Distinct saves and restart warning

- **WHEN** a key is saved with an unsaved policy draft and a later Policy Save fails
- **THEN** only the key operation changes secrets storage, the policy draft is not committed by it, use remains disabled in this process, and the error explains that restart reloads the on-disk policy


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
### Requirement: Saved credentials are write-only from the settings UI

The settings UI SHALL show only whether a key is saved and SHALL offer a masked replacement draft, Save, and Clear. Revealing the draft SHALL NOT reveal a stored key. Save SHALL validate with Secret and store only through the existing private secrets operation. Clear SHALL remove only the Jev entry. The system SHALL preserve other secret entries and refuse to overwrite a damaged secrets file. Draft text SHALL NOT enter preferences, RPC replies, logs, notifications or clipboard through an application copy action. A successful save or clear, a failed save, and closing the sheet SHALL clear the draft and reset its reveal state. File operations SHALL run outside the UI event loop; while a mutation is pending, conflicting mutations and connection checks SHALL be disabled. Failure SHALL leave effective desktop Jev use disabled for the current process, show a non-secret error, and SHALL NOT claim persistence succeeded. The error SHALL explain that restart reloads the on-disk Jev policy and the current-process failure disable is not persisted or guaranteed across restart; a still-corrupt file SHALL remain fail-closed. Policy-load failure or failure of an accepted policy/key mutation SHALL latch desktop use disabled until an explicit successful Policy Save; key operations and connection checks SHALL NOT clear that latch. Read-only saved-key presence or status failures SHALL report unknown presence and a non-secret error without changing the shared policy or generation.

#### Scenario: Replace without revealing

- **WHEN** key A is stored and the user enters and saves valid fake key B
- **THEN** only B is stored privately, neither A nor B appears in returned UI data after saving, and the draft is empty and masked

#### Scenario: Damaged storage

- **WHEN** Save or Clear encounters a secrets file that is not a JSON object
- **THEN** the file remains unchanged, a non-secret error is shown, the draft is empty, and desktop Jev use remains disabled

#### Scenario: Clear and close

- **WHEN** a valid secrets file contains Jev and another service entry, the user clears Jev and closes settings with a new unsaved draft
- **THEN** the other entry survives, the Jev entry is absent, and the draft and reveal state are discarded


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
### Requirement: Connection checking is an explicit background action

Only a user pressing Test connection SHALL authorize a settings connection check. The action SHALL use the saved key, call the existing GET /v1/models check, and SHALL NOT send project data, search state or inference questions. It SHALL be available while desktop Jev use is disabled, but SHALL be disabled while an unsaved draft or another check or mutation exists. With no saved key it SHALL report no_key without a connection. It SHALL show checking, success or a localized failure without blocking the event loop or changing the enable switch. Success SHALL mean authentication and model listing only, not inference readiness. It SHALL remain unbudgeted and unrecorded. A policy/key generation change SHALL invalidate the check; closing the sheet SHALL discard its UI completion. No automatic retry beyond existing client retry policy SHALL be added.

#### Scenario: Explicit check while off

- **WHEN** the switch is off, a fake key is saved, and the user presses Test connection against a loopback server returning models
- **THEN** exactly the existing models check is issued, the UI remains responsive, success is shown, the switch stays off, and no usage entry is created

#### Scenario: No automatic transmission

- **WHEN** settings open, a key is saved, or the enable switch changes without pressing Test connection
- **THEN** no connection check or inference is initiated by those settings actions, including through republishing an already typed query

#### Scenario: Late check result

- **WHEN** a check is admitted and then the key changes or the sheet closes before the server responds
- **THEN** its completion cannot replace the current check status or reopen the sheet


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
### Requirement: Usage and disclosure are honest and localized

The UI SHALL display the UTC month, local input-token count, locally estimated USD spend and budget using the existing ledger pricing. Unreadable usage SHALL be shown as unknown rather than zero. It SHALL disclose that estimates are not provider billing and the budget is not a strict cap because in-flight requests can incur more spend. It SHALL describe search transmission as query, tab and public catalogue descriptions, with no project media, and the explicit check as authentication plus model listing. UI strings SHALL use translation keys with English inventory and Traditional Chinese translations; other existing locales SHALL retain their English fallback behavior.

#### Scenario: Unknown usage

- **WHEN** the local ledger cannot be read
- **THEN** usage is unknown, the budget remains displayed, and no network billing lookup is attempted

#### Scenario: Disclosure in both supported test locales

- **WHEN** settings are opened in English and Traditional Chinese
- **THEN** the switch, key controls, check states, budget validation and data/cost disclosures have translated text without raw keys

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