# mcp-tool-surface Specification

## Purpose

`mcp-tool-surface` keeps the MCP tool list small enough to sit in an agent's context for a whole session without losing what the agent can learn. `edit_apply` lists every edit command by name with a one-sentence summary, and `edit_schema` gives one command's full schema when the agent asks for it, so the whole edit vocabulary stays reachable while only its index is always present.

## Requirements

### Requirement: edit_apply lists the edit commands as an index

The `edit_apply` tool's input schema SHALL take `path` (the project folder) and `command`, an object whose `op` is a string restricted to the names of every edit command the API has, and SHALL NOT inline any command's other fields. The description of `op` SHALL hold one line per command, `<op>: <summary>`, where the summary is the first sentence of the API's description of that command. `command` SHALL allow fields beside `op` (`additionalProperties: true`), and its description SHALL be the server's own and SHALL name `edit_schema` in its first sentence as where a command's fields are given. The first two sentences of `edit_apply`'s description SHALL name `edit_schema` likewise. Which calls `edit_apply` accepts and which it refuses SHALL be unchanged: the server reads the arguments as the API's edit request and a wrong field is refused as before. When the refusal is because the `command` does not read as an edit command, its message SHALL begin with the reader's sentence and SHALL then name `edit_schema` with the `op` of the command that failed (inside a batch, the innermost failing command) when the API has that command, or in general words otherwise; its code SHALL stay `invalid`. A refusal of an argument beside `command` SHALL be unchanged.

Evidence: concat-mcp/src/tools.rs:347-353, concat-mcp/src/tools.rs:1162-1173, concat-mcp/src/tools.rs:1102-1134, concat-mcp/src/schema.rs:88-96, concat-mcp/src/schema.rs:154-187

#### Scenario: Every command is in the index

- **WHEN** an agent lists the tools
- **THEN** `edit_apply`'s `command.op` enum holds every `op` of the API's `Command`, and the description of `op` has a line for each of them

#### Scenario: An existing edit_apply call still applies

- **WHEN** an agent calls `edit_apply` with `{"path": <project>, "command": {"op": "addMedia", "item": {...}}}` or `{"op": "batch", "commands": [...]}`, as it did before this change
- **THEN** the call fits the listed schema and the edit is applied as before

#### Scenario: edit_apply says first where the fields are

- **WHEN** an agent lists the tools
- **THEN** the first two sentences of `edit_apply`'s description and the first sentence of `command`'s description name `edit_schema`, and `command`'s description says nothing of how the API's Rust types hold a command

#### Scenario: A command edit_apply cannot read

- **WHEN** an agent calls `edit_apply` with `{"op": "setClipSpeed", "clipId": "c1"}` as `command`, or with `speed` misnamed, or with `"speed": "fast"`, alone or inside a batch
- **THEN** the call is refused with code `invalid`, nothing reaches the project, and the message is the reader's sentence (`invalid arguments: missing field \`speed\``, or `invalid arguments: invalid type: string "fast", expected f64`) followed by `; call edit_schema {"op":"setClipSpeed"} for its fields`

---
### Requirement: edit_schema gives one command's full schema

The MCP server SHALL offer the read-only, idempotent tool `edit_schema` taking `op`, one of the names in `edit_apply`'s index. It SHALL return the JSON Schema of `edit_apply`'s `command` object for that `op`: `op` as a constant, every other field with its type, range, default and the API's full description, and every type it refers to carried once under `$defs` as the API writes it, with the type's own description beside the field's. For `batch`, the nested commands SHALL refer to `$defs.Command`, carried with the same `properties` as the index `edit_apply` lists. Every `$ref` in a result SHALL resolve within that result. An `op` the API does not have SHALL be refused with a message that names `edit_apply`'s index and lists every `op` the API has, and nothing SHALL be changed.

Evidence: concat-mcp/src/tools.rs:1083-1100, concat-mcp/src/schema.rs:98-152

#### Scenario: Looking up a command

- **WHEN** an agent calls `edit_schema` with `{"op": "updateClip"}`
- **THEN** the result is a schema with `properties.op.const` `"updateClip"`, `required` holding `clipId` and `patch`, and `$defs.ClipPatch` holding `patch`'s fields with the API's descriptions

#### Scenario: Unknown command

- **WHEN** an agent calls `edit_schema` with `{"op": "doTheThing"}`
- **THEN** the call is an error with code `invalid`, names `edit_apply`'s list of commands, and lists every `op` of the API's `Command`

---
### Requirement: No field description is lost from the tool surface

For every alternative of `Command` in the full edit vocabulary schema (`edit.apply`'s parameters with every type, as cut before this change), the `edit_schema` result for the same `op` SHALL hold, along each path of property names with references followed on both sides, the same properties, every type the vocabulary allowed there, the same requirement, and each of its descriptions, after whitespace is collapsed, within a description at that path. A field of another command with the same name SHALL NOT count. `edit_apply`'s `path` SHALL be unchanged. The descriptions of `command` and of `Command` themselves are exempt: the server writes them in its own words.

Evidence: concat-mcp/src/schema.rs:812-835, concat-mcp/src/schema.rs:839-866

#### Scenario: Coverage of the vocabulary

- **WHEN** the full vocabulary schema and the results of `edit_schema` for every `op` are compared command by command
- **THEN** no property, type, requirement or description of any command is missing from that command's own result

#### Scenario: A field lost from one command only

- **WHEN** `clipId` is removed from `setClipSpeed`'s result while other commands still have a `clipId`
- **THEN** the comparison reports `setClipSpeed`'s `clipId` as missing

---
### Requirement: The tool list stays within a size budget

The sum of the lengths of every tool's `tools/list` entry, each written as compact JSON, SHALL be under 150,000 bytes, and each entry SHALL be under 36,000 bytes; a test SHALL hold the server to both, and its comment SHALL record the latest measurement.

#### Scenario: Measuring the list

- **WHEN** the test builds the tool list and measures every entry
- **THEN** the total is under 150,000 and no entry reaches 36,000
