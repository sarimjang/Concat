## Purpose

`mcp-tool-surface` keeps the MCP tool list small enough to sit in an agent's context for a whole session without losing what the agent can learn. `edit_apply` lists every edit command by name with a one-sentence summary, and `edit_schema` gives one command's full schema when the agent asks for it, so the whole edit vocabulary stays reachable while only its index is always present.

## ADDED Requirements

### Requirement: edit_apply lists the edit commands as an index

The `edit_apply` tool's input schema SHALL take `path` (the project folder) and `command`, an object whose `op` is a string restricted to the names of every edit command the API has, and SHALL NOT inline any command's other fields. The description of `op` SHALL hold one line per command, `<op>: <summary>`, where the summary is the first sentence of the API's description of that command. `command` SHALL allow fields beside `op` (`additionalProperties: true`), and its description SHALL name `edit_schema` as where a command's fields are given. What `edit_apply` accepts and refuses SHALL be unchanged: the server reads the arguments as the API's edit request and the API refuses a wrong field as before.

#### Scenario: Every command is in the index

- **WHEN** an agent lists the tools
- **THEN** `edit_apply`'s `command.op` enum holds every `op` of the API's `Command`, and the description of `op` has a line for each of them

#### Scenario: An existing edit_apply call still applies

- **WHEN** an agent calls `edit_apply` with `{"path": <project>, "command": {"op": "addMedia", "item": {...}}}` or `{"op": "batch", "commands": [...]}`, as it did before this change
- **THEN** the call fits the listed schema and the edit is applied as before

### Requirement: edit_schema gives one command's full schema

The MCP server SHALL offer the read-only, idempotent tool `edit_schema` taking `op`, one of the names in `edit_apply`'s index. It SHALL return the JSON Schema of `edit_apply`'s `command` object for that `op`: `op` as a constant, every other field with its type, range, default and the API's full description, and every type it refers to carried once under `$defs` as the API writes it, with the type's own description beside the field's. For `batch`, the nested commands SHALL refer to `$defs.Command`, carried with the same `properties` as the index `edit_apply` lists. Every `$ref` in a result SHALL resolve within that result. An `op` the API does not have SHALL be refused with a message that names `edit_apply`'s index, and nothing SHALL be changed.

#### Scenario: Looking up a command

- **WHEN** an agent calls `edit_schema` with `{"op": "updateClip"}`
- **THEN** the result is a schema with `properties.op.const` `"updateClip"`, `required` holding `clipId` and `patch`, and `$defs.ClipPatch` holding `patch`'s fields with the API's descriptions

#### Scenario: Unknown command

- **WHEN** an agent calls `edit_schema` with `{"op": "doTheThing"}`
- **THEN** the call is an error and names `edit_apply`'s list of commands

### Requirement: No field description is lost from the tool surface

Every property name and every description string that the full edit vocabulary schema (`edit.apply`'s parameters with every type, as cut before this change) holds SHALL be found, after whitespace is collapsed, as a property name or within a description in `edit_apply`'s listed schema or in an `edit_schema` result for some `op`.

#### Scenario: Coverage of the vocabulary

- **WHEN** the full vocabulary schema and the results of `edit_schema` for every `op` are compared
- **THEN** no property name or description of the full vocabulary is missing from them

### Requirement: The tool list stays within a size budget

The sum of the lengths of every tool's `tools/list` entry, each written as compact JSON, SHALL be under 150,000 bytes, and each entry SHALL be under 36,000 bytes; a test SHALL hold the server to both, and its comment SHALL record the latest measurement.

#### Scenario: Measuring the list

- **WHEN** the test builds the tool list and measures every entry
- **THEN** the total is under 150,000 and no entry reaches 36,000
