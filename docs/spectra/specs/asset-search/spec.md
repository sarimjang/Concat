# asset-search Specification

## Purpose

`asset-search` lets a person or an agent find an effect by describing it in their own words, Traditional Chinese included, in a library whose names and descriptions are English: the existing substring search is kept, and Jev ranks the tab's packages on top of it wherever Jev is in use, without ever being called on the UI's sync path or the Api's hub thread.

## Requirements

### Requirement: Jev is asked about one tab's packages with a fixed model

A search SHALL ask Jev one request whose question `best` is a Choice. Its options SHALL be the candidates in catalogue order, each identified by its package id without the `concat.` prefix and described as `Name (category): description` (`Name (kind, category): description` when the search has no kind), followed by `no_match`. The candidates of a kind SHALL be the packages of that kind the library tab shows: never `concat.adjust`, never a filter made from a table; with no kind they SHALL be the packages of the four tab kinds (filter, effect, audio, transition). The request SHALL name the model `jev-1.14.0`, never an alias. The request's state SHALL hold, in order, `context`, `library_tab`, `search` and `catalogue`, and the request SHALL also ask the Noul `exists`, whose answer decides nothing.

Evidence: concat-host/src/jev/search.rs:182, concat-host/src/jev/search.rs:190, concat-host/src/jev/search.rs:216, concat-host/src/jev/search.rs:281

#### Scenario: A search on the Filters tab

- **WHEN** the query `暖色` is searched with kind `filter`
- **THEN** the request's model is `jev-1.14.0`, the Choice's last option is `no_match`, and no option is `adjust` or a package of another kind

---
### Requirement: Jev is asked only when the substring search cannot answer

A search SHALL ask Jev only when its query, trimmed, contains a character outside ASCII or the substring search matches fewer than 3 packages. The substring search SHALL be the case-insensitive containment of the trimmed query in a package's name or description, as before this change. Otherwise the search SHALL send nothing and return the substring matches. The substring search SHALL give its matches in two runs: first those whose name contains the query, then those whose description alone contains it, each run in catalogue order.

Evidence: concat-host/src/jev/search.rs:200, concat-host/src/jev/search.rs:209-211, concat-host/src/jev/search.rs:216, concat-api/src/search.rs:234-238

#### Scenario: Deciding whether to ask

- **WHEN** a query is searched with no kind
- **THEN** Jev is asked as the table shows

##### Example: whether Jev is asked, with no kind

| Query | Substring matches | Jev asked |
| ----- | ----------------- | --------- |
| `馬賽克` | 0 | yes |
| `blur` | 7 | no |
| `echo` | 2 | yes |

#### Scenario: Name matches come first

- **WHEN** `blur` is searched with no kind and Jev is not asked
- **THEN** every package whose name contains `blur` comes before every package matched only by its description (Corona comes after Gaussian Blur), and each group keeps catalogue order

---
### Requirement: Jev's picks come first and substring matches stay

When Jev answers, the effects it picks SHALL be those whose probability is higher than that of `no_match`, highest first, at most 5. The results SHALL be Jev's picks followed by every substring match not among them, in the order the substring search gives them. When `no_match` has the highest probability, Jev SHALL add no result.

Evidence: concat-host/src/jev/search.rs:359, concat-api/src/search.rs:227, concat/src/studio.rs:1419

#### Scenario: A Chinese search finds Pixelate

- **WHEN** `馬賽克` is searched on the Effects tab and Jev answers Pixelate 0.99, Zoom Blur 0.004 and `no_match` 0.006
- **THEN** the results are Pixelate alone

#### Scenario: Nothing fits

- **WHEN** `畫面晃動` is searched on the Effects tab and Jev answers `no_match` 0.54 and Motion Blur 0.42
- **THEN** the results are empty

---
### Requirement: The library tab never waits for Jev

The library tab SHALL NOT call Jev while building its shelves. A query SHALL be sent to Jev only after typing has paused for 400 ms, from a thread other than the event loop's, and at most once per kind, query and current desktop policy generation while an answer is awaited or held. Each ranking SHALL be kept under its kind and query, the shelves SHALL read only what is kept, and the stamp that decides whether the shelves are rebuilt SHALL include a version that changes whenever a current-generation ranking arrives. Without a key, offline, past the budget or on any other failure, the tab SHALL show what the substring search shows.

Evidence: concat/src/studio/shelf_search.rs:51, concat/src/studio/shelf_search.rs:59, concat/src/studio/shelf_search.rs:101, concat/src/studio.rs:1592, concat/src/studio/chains.rs:647, concat/src/studio/keyframes.rs:1534

#### Scenario: A ranking arrives

- **WHEN** a current-generation ranking for the Effects tab's query arrives while the query is still typed and desktop policy remains enabled
- **THEN** the stamp differs from the one before, and the rebuilt shelves list Jev's picks first

#### Scenario: Without a ranking

- **WHEN** no ranking is kept for a tab's query
- **THEN** the shelves are exactly those the substring search gives

For desktop searches, the shared effective policy SHALL be checked before reading a ranking or starting a request. Every policy/key mutation SHALL revoke GUI intent for every tab and cancel pending debounce callbacks. GUI intent SHALL be granted only by an actual user edit of that tab search query after the mutation completes, bound to the new generation and subject to the existing debounce. Edits during mutation, republishing, cache invalidation, tab switching, closing settings and Enter without a text edit SHALL NOT grant new GUI intent. Existing query text SHALL immediately show substring results and SHALL NOT be automatically replayed. Each new explicit window API query call SHALL remain eligible under effective policy, independent of GUI intent. When disabled or during a policy mutation, shelves SHALL show substring results only. Changing policy or key SHALL invalidate cached clients and rankings for both GUI and window API, change the shelf version, and discard obsolete completions according to the desktop generation contract in jev-client. The existing question shape, pinned model, picks, rule and thresholds SHALL remain unchanged.

#### Scenario: Existing non-ASCII query waits for fresh intent

- **WHEN** the Effects tab already contains 馬賽克 and the user toggles policy, replaces or clears a key, or saves a budget, then the UI republishes, switches tabs or receives Enter without editing text
- **THEN** the old query shows substring results and no new GUI Jev attempt is sent
- **AND** only an actual query text edit after mutation completion grants intent for that tab in the new generation and permits a request after the existing debounce when enabled with a key

#### Scenario: Disabling removes a held ranking

- **WHEN** a GUI query has a Jev ranking and the desktop switch is turned off
- **THEN** the shelf version changes, the next publish shows only substring matches, and the held ranking cannot reappear from a late completion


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
### Requirement: catalogue.list takes a query

`catalogue.list`, and the MCP tool `effects_list` that forwards it, SHALL take an optional `query`. Without `query` the reply SHALL be the package list as before. With `query` the reply SHALL be an object holding `packages`, the results as the requirement above orders them (substring matches alone when Jev is not used), and `jev`, which is either `{"state": "ranked", "model", "judgement"}` or `{"state": "fallback", "reason"}`. `judgement` SHALL be a Jev judgement in the shared shape `{decision, jevConfidence, jevBand}`, whose `decision` is the Choice's winning package id or `no_match` and whose `jevConfidence` is that option's probability, banded with thresholds `rejectAtMost` 0.2 and `autoAtLeast` 0.5 against separated lexical rules evaluated on trimmed `query` across the search's candidates: when trimmed `query` is empty, the rule verdict SHALL be `unsure`; otherwise, for a winning package, `yes` when that winning package's name or description contains trimmed `query`, `no` when it does not match and at least one other candidate in the search matches trimmed `query`, and `unsure` when zero candidates in the search match trimmed `query`; for `no_match`, `no` when any candidate in the search matches trimmed `query`, `yes` when zero candidates match and trimmed `query` is ASCII, and `unsure` when zero candidates match and trimmed `query` contains non-ASCII characters. The Noul `exists` answer in the same Jev reply SHALL NOT act as an independent rule signal for either winning candidates or `no_match`, and shared `BandThresholds`, `JevBand` calculation, and model `jev-1.14.0` SHALL remain unchanged. For APIs embedded by the desktop host, a disabled or mutating policy SHALL return substring matches and fallback/user_disabled before cache lookup, including queries otherwise eligible for enough_matches or no_candidates; invalid kinds SHALL retain their existing validation error. An obsolete-generation completion SHALL return substring matches with user_disabled when currently disabled, otherwise busy. Requests without query SHALL retain their existing package-list reply. In other cases `reason` SHALL be the code Jev's client gave (`no_key`, `budget_exceeded`, `budget_unknown`, `busy`, `offline`, `timeout` and the rest), `key_unreadable`, `enough_matches` when Jev was not asked, or `no_candidates` when the kind has no tab. No failure to use Jev SHALL make the call fail.

Evidence: concat-api/src/message.rs:178, concat-api/src/message.rs:579, concat-api/src/message.rs:1258, concat-api/src/message.rs:1270, concat-host/src/jev/search.rs:295, concat-host/src/jev/search.rs:371, concat-host/src/jev/search.rs:396

#### Scenario: No key

- **WHEN** an agent calls `effects_list` with `query` `馬賽克` on a headless Concat without `CONCAT_JEV_API_KEY`
- **THEN** the reply is `{"packages": [], "jev": {"state": "fallback", "reason": "no_key"}}` and is not an error

#### Scenario: A Chinese query with Jev

- **WHEN** `catalogue.list` is called with kind `effect` and query `馬賽克` on an enabled desktop policy or a headless API, and Jev answers Pixelate 0.99
- **THEN** `packages` starts with `concat.pixelate` and `jev.judgement` is `{"decision": "concat.pixelate", "jevConfidence": 0.99, "jevBand": "review"}`

#### Scenario: Window API cannot bypass desktop opt-in

- **WHEN** a saved key and cached ranking exist but the desktop switch is off, and effects_list is called with query 馬賽克
- **THEN** the response contains substring matches and fallback/user_disabled, not ranked or no_key, without HTTP

#### Scenario: Zero substring hits yield unsure rather than rejecting low-confidence candidates

- **WHEN** an ASCII query has zero substring matches across the search candidates, such as `crossfaid` on Transition, and Jev picks `concat.dissolve` with probability 0.15 above `no_match` 0.05
- **THEN** the candidate rule verdict is `unsure` and `jev.judgement.jevBand` is `review` rather than `reject`

#### Scenario: Another candidate matching substring counter-evidences a different winner

- **WHEN** a query matches at least one other candidate's name or description in the search, such as `reverb` matching `concat.stadium` on Audio, and Jev picks a non-matching candidate such as `concat.hall`
- **THEN** the candidate rule verdict is `no`, yielding `jevBand` `reject` when `jevConfidence` is at most 0.2 and `review` above 0.2

#### Scenario: Separated candidate and no_match rules match the decision matrix

- **WHEN** separated lexical rules evaluate each case in the table with thresholds `rejectAtMost` 0.2 and `autoAtLeast` 0.5
- **THEN** each verdict and resulting `jevBand` matches the table

##### Example: Separated lexical rule outcomes

| Query (kind) | Substring hits in candidates | Jev decision (`p`) | Rule verdict | `jevBand` |
| --- | --- | --- | --- | --- |
| `vintage` (`Filter`) | `concat.vintage` | `concat.vintage` (`1.0`) | `yes` | `auto` |
| `crossfade` (`Transition`) | none | `concat.dissolve` (`0.99`) | `unsure` | `review` |
| `crossfaid` (`Transition`) | none | `concat.dissolve` (`0.15`) | `unsure` | `review` |
| `reverb` (`Audio`) | `concat.stadium` | `concat.hall` (`0.52`) | `no` | `review` |
| `reverb` (`Audio`) | `concat.stadium` | `concat.hall` (`0.15`) | `no` | `reject` |
| `pixel` (`Effect`) | `concat.pixelate` | `concat.vignette` (`0.15`) | `no` | `reject` |
| `camera shake` (`Effect`) | none (ASCII) | `no_match` (`0.89`) | `yes` | `auto` |
| `blur` (`Effect`) | `concat.gaussian-blur` et al. | `no_match` (`0.15`) | `no` | `reject` |
| `blur` (`Effect`) | `concat.gaussian-blur` et al. | `no_match` (`0.90`) | `no` | `review` |
| `馬賽克` (`Effect`) | none (non-ASCII) | `concat.pixelate` (`0.99`) | `unsure` | `review` |
| `畫面晃動` (`Effect`) | none (non-ASCII) | `no_match` (`0.54`) | `unsure` | `review` |
| `   ` (`Effect`) | trimmed empty | `concat.pixelate` (`0.99`) or `no_match` (`0.89`) | `unsure` | `review` |

#### Scenario: Noul exists does not alter candidate or no_match bands

- **WHEN** identical Choice probabilities are returned with `exists` set to `0.99`, `0.01`, or omitted for non-ASCII candidate `馬賽克` (`pixelate` 0.99) and non-ASCII `no_match` `畫面晃動` (`no_match` 0.90)
- **THEN** `jev.judgement` produces the exact same `jevBand` (`review`) in all three cases without using `exists` as an independent rule signal


<!-- @trace
source: jev-band-rules
updated: 2026-11-24
code:
  - src/crates/concat-api/src/search.rs
  - src/crates/concat-host/src/jev/search.rs
-->

---
### Requirement: A search waiting on Jev holds up no other request

A `catalogue.list` that asks Jev SHALL be answered from a thread of its own, so the Api's hub goes on to the requests behind it. Its Jev call SHALL give up after about 3 seconds and answer with the substring matches and the reason. Searches for the same kind and query that arrive while one is asked SHALL wait for that answer rather than ask again. At most 4 searches SHALL be asking Jev at once, in the Api and in the library tabs each; a search past that SHALL start no thread and SHALL answer at once with the substring matches and `reason` `busy`, and a search SHALL give its place back when its thread ends, a panic included. A search whose Jev call panics SHALL answer everyone waiting on it with the substring matches and `reason` `busy`, and a later search for the same kind and query SHALL ask Jev again.

#### Scenario: Too many searches at once

- **WHEN** six different queries are searched while Jev accepts every connection and never answers
- **THEN** two answer at once with `jev.state` `fallback` and `reason` `busy`, four answer with `reason` `timeout`, and a search made after them asks Jev again

Evidence: concat-api/src/search.rs:60, concat-api/src/search.rs:157, concat-server/src/hub.rs:86, concat-host/src/jev/search.rs:46, concat-host/src/jev/search.rs:441, concat/src/studio/shelf_search.rs:81

#### Scenario: A search's Jev call panics

- **WHEN** `馬賽克` is searched in the effects tab and the call that asks Jev panics, and then `馬賽克` is searched again
- **THEN** both answer at once with `jev.state` `fallback` and `reason` `busy`, and the second search asks Jev again

Evidence: concat-host/src/jev/search.rs:313, concat-api/src/search.rs:166, concat/src/studio/shelf_search.rs:88

#### Scenario: Jev does not answer

- **WHEN** one client searches `馬賽克` while Jev accepts the connection and never answers, and another client calls `version` meanwhile
- **THEN** `version` is answered before the search, and the search answers within about 3 seconds with `jev.state` `fallback` and `reason` `timeout`

---
### Requirement: Desktop search invalidation separates old and new waiters

Desktop GUI and window API SHALL bind each client, cache entry and waiting search to the shared policy generation. A mutation SHALL invalidate both consumers even when no new query is typed. An obsolete result SHALL NOT populate a cache, remove a current-generation entry or satisfy current-generation waiters for the same kind and query. Every obsolete API waiter SHALL complete exactly once with substring fallback using user_disabled when the current policy is disabled, otherwise busy. A subsequent GUI query edit after mutation completion or a new explicit window API query call SHALL be allowed to create a new-generation client with the saved replacement key and effective budget. Headless search SHALL retain its existing key, cache and policy behavior. Client slot limits, UI debounce, failure fallback, selection and jevBand behavior SHALL remain unchanged.

#### Scenario: Replacement with the same query in flight

- **WHEN** query Q with key A is in flight, key B is saved, and a new search Q starts before A completes
- **THEN** the new search uses B, A cannot overwrite or remove its entry, and each API waiter receives exactly one completion for its own generation

#### Scenario: Budget and clear invalidate both consumers

- **WHEN** GUI and window API each hold rankings and clients, and the budget changes or the key is cleared
- **THEN** neither consumer uses its old client or ranking, GUI publishes substring results, and new requests use the updated budget or return no_key when enabled with no saved key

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