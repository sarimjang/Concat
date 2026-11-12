## MODIFIED Requirements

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
