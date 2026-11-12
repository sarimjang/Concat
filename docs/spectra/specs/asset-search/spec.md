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

The library tab SHALL NOT call Jev while building its shelves. A query SHALL be sent to Jev only after typing has paused for 400 ms, from a thread other than the event loop's, and at most once per kind and query while an answer is awaited or held. Each ranking SHALL be kept under its kind and query, the shelves SHALL read only what is kept, and the stamp that decides whether the shelves are rebuilt SHALL include a version that changes whenever a ranking arrives. Without a key, offline, past the budget or on any other failure, the tab SHALL show what the substring search shows.

Evidence: concat/src/studio/shelf_search.rs:51, concat/src/studio/shelf_search.rs:59, concat/src/studio/shelf_search.rs:101, concat/src/studio.rs:1592, concat/src/studio/chains.rs:647, concat/src/studio/keyframes.rs:1534

#### Scenario: A ranking arrives

- **WHEN** a ranking for the Effects tab's query arrives while the query is still typed
- **THEN** the stamp differs from the one before, and the rebuilt shelves list Jev's picks first

#### Scenario: Without a ranking

- **WHEN** no ranking is kept for a tab's query
- **THEN** the shelves are exactly those the substring search gives

---
### Requirement: catalogue.list takes a query

`catalogue.list`, and the MCP tool `effects_list` that forwards it, SHALL take an optional `query`. Without `query` the reply SHALL be the package list as before. With `query` the reply SHALL be an object holding `packages`, the results as the requirement above orders them (substring matches alone when Jev is not used), and `jev`, which is either `{"state": "ranked", "model", "judgement"}` or `{"state": "fallback", "reason"}`. `judgement` SHALL be a Jev judgement in the shared shape `{decision, jevConfidence, jevBand}`, whose `decision` is the Choice's winning package id or `no_match` and whose `jevConfidence` is that option's probability, banded with thresholds `rejectAtMost` 0.2 and `autoAtLeast` 0.5 against the substring rule: for a winning package, `yes` when its name or description contains the query, `no` when it does not and the query is ASCII, `unsure` otherwise; for `no_match`, `yes` when no candidate matches and the query is ASCII, `no` when one matches, `unsure` otherwise. `reason` SHALL be the code Jev's client gave (`no_key`, `budget_exceeded`, `budget_unknown`, `busy`, `offline`, `timeout` and the rest), `key_unreadable`, `enough_matches` when Jev was not asked, or `no_candidates` when the kind has no tab. No failure to use Jev SHALL make the call fail.

Evidence: concat-api/src/message.rs:178, concat-api/src/message.rs:579, concat-api/src/message.rs:1258, concat-api/src/message.rs:1270, concat-host/src/jev/search.rs:295, concat-host/src/jev/search.rs:371, concat-host/src/jev/search.rs:396

#### Scenario: No key

- **WHEN** an agent calls `effects_list` with `query` `馬賽克` on a headless Concat without `CONCAT_JEV_API_KEY`
- **THEN** the reply is `{"packages": [], "jev": {"state": "fallback", "reason": "no_key"}}` and is not an error

#### Scenario: A Chinese query with Jev

- **WHEN** `catalogue.list` is called with kind `effect` and query `馬賽克`, and Jev answers Pixelate 0.99
- **THEN** `packages` starts with `concat.pixelate` and `jev.judgement` is `{"decision": "concat.pixelate", "jevConfidence": 0.99, "jevBand": "review"}`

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
