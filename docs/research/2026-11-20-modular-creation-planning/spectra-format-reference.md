Official spec-driven templates retrieved read-only from the existing change; that change is NOT a target of this planning exercise.

# proposal
## Why

<!-- Explain the motivation for this change. What problem does this solve? Why now? -->

## What Changes

<!-- Describe what will change. Be specific about new capabilities, modifications, or removals. -->

## Non-Goals (optional)

<!-- Scope exclusions and rejected approaches. Required when design.md is skipped; optional otherwise. -->

## Capabilities

### New Capabilities

<!-- Capabilities being introduced. Replace <name> with kebab-case identifier (e.g., user-auth, data-export, api-rate-limiting). Each creates specs/<name>/spec.md -->

- `<name>`: <brief description of what this capability covers>

### Modified Capabilities

<!-- Existing capabilities whose REQUIREMENTS are changing (not just implementation).
     Only list here if spec-level behavior changes. Each needs a delta spec file.
     Use existing spec names from docs/spectra/specs/. Leave empty if no requirement changes. -->

- `<existing-name>`: <what requirement is changing>

## Impact

<!-- Affected code, APIs, dependencies, systems -->

## Instructions
Create the proposal document that establishes WHY this change is needed.

Sections:
- **Why**: 1-2 sentences on the problem or opportunity. What problem does this solve? Why now?
- **What Changes**: Bullet list of changes. Be specific about new capabilities, modifications, or removals. Mark breaking changes with **BREAKING**.
- **Non-Goals** (optional): Scope exclusions and rejected approaches. If design.md will be created, Non-Goals belong there (in Goals/Non-Goals section) — leave this section empty or omit it. If design.md will be skipped, write Non-Goals here so rejected approaches and scope exclusions are recorded in a persistent artifact.
- **Capabilities**: Identify which specs will be created or modified:
  - **New Capabilities**: List capabilities being introduced. Each becomes a new `specs/<name>/spec.md`. Use kebab-case names (e.g., `user-auth`, `data-export`).
  - **Modified Capabilities**: List existing capabilities whose REQUIREMENTS are changing. Only include if spec-level behavior changes (not just implementation details). Each needs a delta spec file. Check `docs/spectra/specs/` for existing spec names. Leave empty if no requirement changes.
- **Impact**: Affected code, APIs, dependencies, or systems.

IMPORTANT: The Capabilities section is critical. It creates the contract between
proposal and specs phases. Research existing specs before filling this in.
Each capability listed here will need a corresponding spec file.
The exact capability name becomes the `specs/<name>/` directory name —
the analyzer flags any capability without a matching spec file as Critical.

Keep it concise (1-2 pages). Focus on the "why" not the "how" -
implementation details belong in design.md.

This is the foundation - specs, design, and tasks all build on this.


# design
## Context

<!-- Background and current state -->

## Design Source

<!--
Include this section ONLY when the change originates from a visual design source
(a Claude Design handoff, .dc.html, bundle, or design screenshot). Omit it
entirely for changes with no visual design source — same conditional rule as the
Implementation Contract section below.

Record:
- Source: which .dc.html / handoff, and when it was obtained
- Cache: the local path under .spectra/design-cache/<change-name>/ that holds
  the original .dc.html (gitignored, never committed)
- Key values: a table of the exact px / hex / radius / spacing / icon names read
  from the .dc.html, so apply can reproduce the design pixel-by-pixel
-->

## Goals / Non-Goals

**Goals:**

<!-- What this design aims to achieve -->

**Non-Goals:**

<!-- What is explicitly out of scope -->

## Decisions

<!-- Key design decisions and rationale.

Each decision is a `###` heading; `spectra decisions` lists them across changes,
so the heading text is what a reader sees when scanning for a past decision.

When a decision replaces an earlier entry, declare it directly under the heading:

    **Supersedes**: <change> / <heading>

Copy both values verbatim from that entry's `change` and `heading` fields in
`spectra decisions --json`; the entry can be a decision or a Non-Goals item.
The field is optional, and supersession is never inferred — two decisions on
the same subject stay unrelated unless one of them says otherwise.
-->

## Implementation Contract

<!--
Required for changes that create or modify behavior. Skip only for pure
artifact / documentation cleanup with no runtime or tooling effect.

Cover the durable handoff to apply:
- Behavior: what an end user, caller, or operator observes once this change ships
- Interface / data shape: command names, function signatures, JSON shapes,
  IPC contracts, file formats — name them, do not reference line numbers
- Failure modes: error shapes, fallback behavior, what is intentionally
  silent vs. surfaced
- Acceptance criteria: how an implementer or reviewer can confirm the
  contract is satisfied (tests, CLI invocations, analyzer checks, manual
  verification)
- Scope boundaries: what is explicitly in scope and what is out — keeps
  apply from drifting into adjacent work

File paths are supporting context for locating the work; they are never
the contract itself.
-->

## Risks / Trade-offs

<!-- Known risks and trade-offs -->

## Migration Plan

<!--
Include this section ONLY when the change needs deployment steps or a rollback
strategy (a data migration, a stored-format change, a staged rollout). Omit it
entirely otherwise — same conditional rule as the Design Source section above.
-->

## Open Questions

<!--
Include this section ONLY when a decision or unknown is still unresolved when
the design is written. Omit it entirely when nothing is open — same conditional
rule as the Design Source section above.
-->

## Instructions
Create the design document that explains HOW to implement the change.

When to include design.md (create only if any apply):
- Cross-cutting change (multiple services/modules) or new architectural pattern
- New external dependency or significant data model changes
- Security, performance, or migration complexity
- Ambiguity that benefits from technical decisions before coding

Sections:
- **Context**: Background, current state, constraints, stakeholders
- **Design Source**: Include ONLY when the change originates from a visual design source (a Claude Design handoff, `.dc.html`, bundle, or design screenshot). Record the source (which `.dc.html` and when obtained), the local cache path under `.spectra/design-cache/` holding the original `.dc.html`, and a table of key visual values (exact px / hex / radius / spacing / icon names) read from it so apply can reproduce pixel-by-pixel. Omit entirely for changes with no visual design source.
- **Goals / Non-Goals**: What this design achieves and explicitly excludes. When the change is driven by a visual design, a Non-Goal MUST NOT be used to keep an element absent from the design; an element the design does not contain is to be removed, and any dependency this triggers is handled in this change or explicitly deferred to a documented follow-up change — never preserved by listing it as a Non-Goal.
- **Decisions**: Key technical choices with rationale (why X over Y?). Include alternatives considered for each decision.
- **Implementation Contract**: For any change that creates or modifies behavior beyond a trivial artifact-only edit, this section is REQUIRED. The contract describes the durable handoff to apply: name the observable behavior, interface or data shape, command output, error or failure mode, acceptance criteria, and explicit scope boundaries (what is in scope, what is out). The contract MUST NOT rely on source line numbers, and MUST NOT use file-path-only references as the sole way to identify required work — file paths are supporting context for behavior, never a substitute for it. Skip this section only when the change is purely artifact / documentation cleanup with no runtime, build, or tooling effect.
- **Risks / Trade-offs**: Known limitations, things that could go wrong. Format: [Risk] → Mitigation
- **Migration Plan**: Steps to deploy, rollback strategy (if applicable)
- **Open Questions**: Outstanding decisions or unknowns to resolve

Focus on architecture and approach, not line-by-line implementation.
Reference the proposal for motivation and specs for requirements.

Good design docs explain the "why" behind technical decisions.

Note: The analyzer cross-checks `###` decision headings against tasks.md.
Use descriptive heading text that will naturally appear in task descriptions.


# specs
## ADDED Requirements

### Requirement: <!-- requirement name -->

<!-- requirement text -->

#### Scenario: <!-- scenario name -->

- **WHEN** <!-- condition -->
- **THEN** <!-- expected outcome -->

<!-- Optional: add concrete examples when the scenario involves data transformation,
     ordering, filtering, scoring, or state transitions. Skip for simple UI flows. -->

##### Example: <!-- example name (optional) -->

- **GIVEN** <!-- concrete test data with real values -->
- **WHEN** <!-- specific input -->
- **THEN** <!-- specific expected output -->

<!-- For multiple test cases, use a table instead:

##### Example: <!-- example name -->

| Input | Expected Output | Notes |
| ----- | --------------- | ----- |
| ...   | ...             | ...   |

-->

## Instructions
Create specification files that define WHAT the system should do.

Create one spec file per capability listed in the proposal's Capabilities section.
- New capabilities: use the exact kebab-case name from the proposal (specs/<capability>/spec.md).
- Modified capabilities: use the existing spec folder name from docs/spectra/specs/<capability>/ when creating the delta spec at specs/<capability>/spec.md.

Delta operations (use ## headers):
- **ADDED Requirements**: New capabilities
- **MODIFIED Requirements**: Changed behavior - MUST include full updated content
- **REMOVED Requirements**: Deprecated features - MUST include **Reason** and **Migration**
- **RENAMED Requirements**: Name changes only - use FROM:/TO: format

Purpose section (new capabilities only):
- A NEW capability's delta spec MUST begin with a top-level `## Purpose` section:
  1-3 English sentences describing what the capability is and why it exists.
  The text must not contain placeholder words such as TBD or TODO. Archive
  copies it into the newly created spec.
- Delta specs targeting EXISTING capabilities do not include a Purpose section.

Format requirements:
- Each requirement: `### Requirement: <name>` followed by description
- Use SHALL/MUST for normative requirements. Forbidden words (analyzer flags these): should, may, might, consider, possibly, TBD, TODO, ???, TKTK — replace with SHALL/SHALL NOT/MUST/MUST NOT.
- Each scenario: `#### Scenario: <name>` with WHEN/THEN format
- **CRITICAL**: Scenarios MUST use exactly 4 hashtags (`####`). Using 3 hashtags or bullets will fail silently.
- Every requirement MUST have at least one scenario.

MODIFIED requirements workflow:
1. Locate the existing requirement in docs/spectra/specs/<capability>/spec.md
2. Copy the ENTIRE requirement block (from `### Requirement:` through all scenarios)
3. Paste under `## MODIFIED Requirements` and edit to reflect new behavior
4. Ensure header text matches exactly (whitespace-insensitive)

Common pitfall: Using MODIFIED with partial content loses detail at archive time.
If adding new concerns without changing existing behavior, use ADDED instead.

Example:
```
## ADDED Requirements

### Requirement: User can export data
The system SHALL allow users to export their data in CSV format.

#### Scenario: Successful export
- **WHEN** user clicks "Export" button
- **THEN** system downloads a CSV file with all user data

## REMOVED Requirements

### Requirement: Legacy export
**Reason**: Replaced by new export system
**Migration**: Use new export endpoint at /api/v2/export
```

Specs should be testable - each scenario is a potential test case.

Scenario subject rule:
A scenario describes an observable behavior contract. It does not describe a
visual property confined to the single surface being specified — corner radius,
padding, centering, dimensions, and spacing that affect only that surface belong
in the implementation rather than in a scenario.
The classes and layout a reused component renders identically for every input
also belong in the implementation; reuse alone is no ground for a scenario about
them. The output a reused component's inputs select, and the callbacks it
invokes, remain valid scenario subjects.

Concrete examples (SBE — Specification by Example):

Scenarios can include `##### Example: <name>` blocks (5 hashtags) with concrete
GIVEN/WHEN/THEN data that illustrates the scenario with real values:

    #### Scenario: sort by relevance
    - **WHEN** user searches
    - **THEN** results appear sorted by score

    ##### Example: three items sorted
    - **GIVEN** items: A(score=0.9), B(score=0.3), C(score=0.7)
    - **WHEN** user searches for "test"
    - **THEN** results appear in order: A, C, B

For multiple test cases, use a table inside the example block:

    ##### Example: boundary cases
    | Input | Expected | Notes |
    |-------|----------|-------|
    | "" | error: empty query | empty string |
    | "a" | minimum 2 chars warning | too short |
    | "valid query" | results returned | normal case |

When to add examples:
- The scenario involves computed output (sorting, filtering, scoring, ranking)
- The scenario involves state transitions or data transformation
- The boundary behavior is non-obvious
- A table can replace 3+ separate scenarios

When to skip examples:
- Simple UI navigation flows (click button, see page)
- Straightforward CRUD with no computed logic
- The WHEN/THEN already contains concrete values

Examples are optional — the analyzer will suggest adding them for abstract scenarios
but will not block specs without examples.

Spec files MUST always be written in English regardless of project locale settings,
because they use normative language (SHALL/MUST/WHEN/THEN).


# tasks
<!--
Each task description MUST state:
- the behavior or contract being delivered (what is observably true when the
  task is complete), and
- the verification target that proves completion (test, CLI invocation,
  analyzer check, manual assertion, or content review).

File paths are supporting context for locating the work, never the task
itself. "Edit file X" is not a valid task — it is missing both behavior and
verification.

Keep one deliverable per checkbox. Keep implementation and owner acceptance
in separate checkboxes, each with its own completion evidence:
- An implementation task delivers the implementation and necessary test files;
  its verification names the agent's content review or authorized relevant checks.
- Track owner-only test execution, app observation, or other owner acceptance
  in a separate task with an observable result. Declare only actual prerequisites
  with `[after: ...]` immediately after the task number.
- The implementation task can be complete while owner acceptance is pending;
  a reference to the acceptance task only locates that later work.

For fixed content with owner-only viewing, name the agent's content review in the
implementation task and reference a separate owner visual-acceptance task.

Example pair (replace with change-specific tasks; use the instructions JSON locale
for human-readable headings and descriptions, preserving checkbox and after syntax):

```
## 1. Implementation

- [ ] 1.1 Implement display-name trim behavior and add its regression test file; verification: agent content review of code and test cases plus any authorized relevant checks. Owner app acceptance is tracked in 2.1.

## 2. Owner acceptance

- [ ] 2.1 [after: 1.1] Owner enters `  Ada  ` in the app and saves; verification: the saved display name is `Ada`.
```
-->

## 1. <!-- Task Group Name -->

- [ ] 1.1 <!-- Behavior/contract delivered + verification target -->
- [ ] 1.2 <!-- Behavior/contract delivered + verification target -->

## 2. <!-- Task Group Name -->

- [ ] 2.1 <!-- Behavior/contract delivered + verification target -->
- [ ] 2.2 <!-- Behavior/contract delivered + verification target -->

## Instructions
Create the task list that breaks down the implementation work.

**IMPORTANT: Follow the template below exactly.** The apply phase parses
checkbox format to track progress. Tasks not using `- [ ]` won't be tracked.

Guidelines:
- Group related tasks under ## numbered headings
- Each task MUST be a checkbox: `- [ ] X.Y Task description`
- Use the instructions JSON `locale` for human-readable task group headings
  and task descriptions.
- Preserve machine-readable syntax and technical tokens exactly: markdown
  headings, checkbox markers, task numbers, `[P]` and `[after: ...]` markers, file paths,
  symbol names, commands, API names, and code identifiers MUST NOT be
  translated or localized.
- Tasks should be small enough to complete in one session
- **Behavior + verification (REQUIRED for every task):**
  - Each task MUST state the behavior or contract being delivered — what is
    observably true when the task is complete (user-visible behavior, generated
    artifact contract, CLI/IPC output, or tool behavior). "Edit file X" is
    NOT a behavior; it is supporting context for locating the work.
  - Each task MUST also state how completion is verified — a test name, a
    CLI invocation, an analyzer check, a manual assertion, or a content
    review on a generated artifact. A task without a verification target
    is not a valid task.
  - A task whose deliverable is fixed content — text, a translation string,
    an icon, a class, an element, or a layout written as a literal and shown
    unchanged to the person viewing it — names a content review or a visual
    check as its verification target rather than a test. A branch choosing
    that content, input data filled into it, and a literal another file must
    match are verified by a test.
    If the visual check belongs to the owner, the implementation task names
    the agent's content review and references a separate owner visual-acceptance task;
    its completion evidence is that content review, while the owner records app observation separately.
  - File paths MAY appear in a task description, but only as locator
    context. The task SHALL still state the behavior or contract on top
    of any file path it mentions.
  - File-edit-only tasks (e.g. "Update file X to handle Y") are invalid
    unless they also describe the resulting behavior and how it is
    verified.
- **Completion ownership:** Keep one deliverable per checkbox. Keep
  implementation and owner acceptance in separate checkboxes, each with its own completion evidence:
  - An implementation task delivers the implementation and necessary test files;
    its verification names the agent's content review or authorized relevant checks.
  - Track owner-only test execution, app observation, or other owner acceptance
    in a separate task with an observable result. Declare only actual prerequisites
    with `[after: ...]` immediately after the task number.
  - The implementation task can be complete while owner acceptance is pending;
    a reference to the acceptance task only locates that later work.
- Cross-referencing (analyzer checks these):
  - Every `### Requirement:` name from specs MUST appear as a case-insensitive substring in at least one task description
  - If design.md exists, every `###` heading from design.md should be referenced in at least one task description

Example:
```
## 1. Implementation

- [ ] 1.1 Implement display-name trim behavior and add its regression test file; verification: agent content review of code and test cases plus any authorized relevant checks. Owner app acceptance is tracked in 2.1.

## 2. Owner acceptance

- [ ] 2.1 [after: 1.1] Owner enters `  Ada  ` in the app and saves; verification: the saved display name is `Ada`.
```

Reference specs for what needs to be built. If design.md exists, reference it for how to build it.
Each task should be verifiable - you know when it's done.
