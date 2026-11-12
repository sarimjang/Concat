## MODIFIED Requirements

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
