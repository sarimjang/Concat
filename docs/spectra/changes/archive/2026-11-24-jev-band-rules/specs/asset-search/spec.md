## MODIFIED Requirements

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
