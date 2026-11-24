<!-- SPECTRA:START v1.3.0 -->

# Spectra Instructions

This project uses Spectra for Spec-Driven Development(SDD). Specs live in `docs/spectra/specs/`, change proposals in `docs/spectra/changes/`.

## Use `$spectra-*` skills when:

- An explicitly requested Spectra decision needs structure → `$spectra-discuss`
- User explicitly requests a Spectra change proposal → `$spectra-propose`
- Continue tasks for an identified change → `$spectra-apply`
- Update requirements or plans for an identified change → `$spectra-ingest`
- Check implementation matches artifacts → `$spectra-verify`
- Review implementation quality and logic issues → `$spectra-review`
- Analyze artifact consistency before coding → `$spectra-analyze`
- Audit security sharp edges → `$spectra-audit`
- Check stale changes before resuming → `$spectra-drift`
- Debug a concrete bug systematically → `$spectra-debug`
- Implementation is done → `$spectra-archive`
- Commit only files related to a specific change → `$spectra-commit`

Explicit skill invocation takes precedence. Apply existing authorization within its unchanged scope.

## Workflow

discuss? → propose → apply ⇄ ingest → verify / review → archive

- `discuss` is optional — skip if requirements are clear
- Requirements change mid-work? Plan mode (`/plan`) → `ingest` → resume `apply`

## Parked Changes

Changes can be parked（暫存）— temporarily moved out of `docs/spectra/changes/`. Parked changes won't appear in `spectra list` but can be found with `spectra list --parked`. To restore: `spectra unpark <name>`. The `$spectra-apply` and `$spectra-ingest` skills disclose parking and restore when the named operation is already explicitly requested; respect a known refusal, otherwise ask for missing authorization.

<!-- SPECTRA:END -->

# Agent Instructions

This project uses **bd** (beads) for issue tracking. Run `bd prime` for full workflow context.

> **Architecture in one line:** Issues live in a local Dolt database
> (`.beads/dolt/`); cross-machine sync uses `bd dolt push/pull` (a
> git-compatible protocol), stored under `refs/dolt/data` on your git
> remote — separate from `refs/heads/*` where your code lives.
> `.beads/issues.jsonl` is a passive export, not the wire protocol.
>
> See [sync-concepts](https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md)
> for the one-screen overview and anti-patterns (don't treat JSONL as the
> source of truth; don't `bd import` during normal operation; don't
> reach for third-party Dolt hosting before trying the default).

## Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work atomically
bd close <id>         # Complete work
bd dolt push          # Push beads data to remote
```

## Non-Interactive Shell Commands

**ALWAYS use non-interactive flags** with file operations to avoid hanging on confirmation prompts.

Shell commands like `cp`, `mv`, and `rm` may be aliased to include `-i` (interactive) mode on some systems, causing the agent to hang indefinitely waiting for y/n input.

**Use these forms instead:**
```bash
# Force overwrite without prompting
cp -f source dest           # NOT: cp source dest
mv -f source dest           # NOT: mv source dest
rm -f file                  # NOT: rm file

# For recursive operations
rm -rf directory            # NOT: rm -r directory
cp -rf source dest          # NOT: cp -r source dest
```

**Other commands that may prompt:**
- `scp` - use `-o BatchMode=yes` for non-interactive
- `ssh` - use `-o BatchMode=yes` to fail instead of prompting
- `apt-get` - use `-y` flag
- `brew` - use `HOMEBREW_NO_AUTO_UPDATE=1` env var

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:46cd31e7 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep persistent project memory in Beads via `bd remember`; do not create ad hoc memory files.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->

## Engineering Guardrails (Review & Verification Harness)

Rules distilled from `$spectra-verify` / `$spectra-review` post-mortems to prevent recurring cross-layer, geometry, and verification regressions across future changes:

1. **Never paper over cross-layer contract mismatches in E2E tests**
   - E2E tests must pass upstream job/API outputs (e.g., `maskTrack.status.keyframes`, `ocr.status.spans`) directly into downstream `Command`s without manual endpoint patching or test-only workarounds.
   - When a producer uses half-open frame sampling `[start, end)` whose final sample is `end - 1/fps`, or emits trajectories wider than a target subclip, align the consumer boundary contract (end-frame tolerance and span-boundary linear interpolation) directly in production code.

2. **Never hand-roll coordinate or time conversion math**
   - All conversions between `output-frame`, `clip-picture`, and `media-source` MUST delegate to `concat_core::mask::fitted_picture` and `concat_project::mask_rect` (covering pillarbox/letterbox offsets, crop, and flips), and MUST be tested with mismatched aspect ratios (e.g., 4:3 media in a 16:9 frame).
   - All `timelineTime <-> sourceTime` mappings MUST go through `concat_project::source_map::engine_clip` / `Clip::timeline_time_of` / `Clip::source_time_at`. Never alter `concat-egy.3.15` frame-grid policy without an approved decision.

3. **Validate all interacting keyed properties atomically & preserve `Outcome::applied` accuracy**
   - Any edit `Command` writing or pinning a subset of clip properties (e.g., translation-only mask tracking setting `Clip.mask` + `MaskX`/`MaskY`) MUST pre-validate and reject conflicting keyframes on interacting properties (such as `PLACEMENT` and `MaskWidth`/`MaskHeight`/`MaskRotation`) before any state mutation.
   - Determine `Outcome::applied` by comparing substantive state before and after mutation so idempotent re-application never records a phantom undo step.

4. **Bound ROI vision kernels & sample spatially uniformly**
   - ROI-scoped vision routines MUST compute image derivatives, tensors, and corner selection strictly within the padded ROI pixel subwindow rather than scanning full high-resolution frames, apply hysteresis before refilling active points, and select points uniformly across grid cells (round-robin or score-balanced) instead of row-major `.truncate()`.

5. **Enforce Spectra scenario traceability and spec-exact tests before marking tasks done**
   - Before marking a Spectra implementation task complete, annotate covering tests with `// spectra-scenario: <capability> / <Scenario>` (and `... / <Example>` for `##### Example:` blocks) and verify `spectra coverage <change> --json` reports `0 missing`.
   - Every `##### Example:` block MUST have a test using the exact dimensions/coordinates/values from the spec, and every error/refusal list and older-window fallback branch (`unknown variant ...`) MUST be exercised explicitly.

6. **Preserve enum/tool append-only discipline and MCP schema size budget**
   - Only append variants, tools, or fields in `concat-project/src/commands/mod.rs`, `concat-api/src/message.rs`, and `concat-mcp/src/tools.rs` (BOUNDARIES §e5); keep `tools.rs` sample arguments and `version_names_what_the_build_serves` synchronized, and verify serialized MCP `tools/list` stays strictly under 150,000 bytes.
