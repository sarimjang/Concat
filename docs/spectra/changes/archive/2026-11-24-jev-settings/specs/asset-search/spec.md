## MODIFIED Requirements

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


### Requirement: catalogue.list takes a query

`catalogue.list`, and the MCP tool `effects_list` that forwards it, SHALL take an optional `query`. Without `query` the reply SHALL be the package list as before. With `query` the reply SHALL be an object holding `packages`, the results as the requirement above orders them (substring matches alone when Jev is not used), and `jev`, which is either `{"state": "ranked", "model", "judgement"}` or `{"state": "fallback", "reason"}`. `judgement` SHALL be a Jev judgement in the shared shape `{decision, jevConfidence, jevBand}`, whose `decision` is the Choice's winning package id or `no_match` and whose `jevConfidence` is that option's probability, banded with thresholds `rejectAtMost` 0.2 and `autoAtLeast` 0.5 against the substring rule: for a winning package, `yes` when its name or description contains the query, `no` when it does not and the query is ASCII, `unsure` otherwise; for `no_match`, `yes` when no candidate matches and the query is ASCII, `no` when one matches, `unsure` otherwise. For APIs embedded by the desktop host, a disabled or mutating policy SHALL return substring matches and fallback/user_disabled before cache lookup, including queries otherwise eligible for enough_matches or no_candidates; invalid kinds SHALL retain their existing validation error. An obsolete-generation completion SHALL return substring matches with user_disabled when currently disabled, otherwise busy. Requests without query SHALL retain their existing package-list reply. In other cases `reason` SHALL be the code Jev's client gave (`no_key`, `budget_exceeded`, `budget_unknown`, `busy`, `offline`, `timeout` and the rest), `key_unreadable`, `enough_matches` when Jev was not asked, or `no_candidates` when the kind has no tab. No failure to use Jev SHALL make the call fail.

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


## ADDED Requirements

### Requirement: Desktop search invalidation separates old and new waiters

Desktop GUI and window API SHALL bind each client, cache entry and waiting search to the shared policy generation. A mutation SHALL invalidate both consumers even when no new query is typed. An obsolete result SHALL NOT populate a cache, remove a current-generation entry or satisfy current-generation waiters for the same kind and query. Every obsolete API waiter SHALL complete exactly once with substring fallback using user_disabled when the current policy is disabled, otherwise busy. A subsequent GUI query edit after mutation completion or a new explicit window API query call SHALL be allowed to create a new-generation client with the saved replacement key and effective budget. Headless search SHALL retain its existing key, cache and policy behavior. Client slot limits, UI debounce, failure fallback, selection and jevBand behavior SHALL remain unchanged.

#### Scenario: Replacement with the same query in flight

- **WHEN** query Q with key A is in flight, key B is saved, and a new search Q starts before A completes
- **THEN** the new search uses B, A cannot overwrite or remove its entry, and each API waiter receives exactly one completion for its own generation

#### Scenario: Budget and clear invalidate both consumers

- **WHEN** GUI and window API each hold rankings and clients, and the budget changes or the key is cleared
- **THEN** neither consumer uses its old client or ranking, GUI publishes substring results, and new requests use the updated budget or return no_key when enabled with no saved key
