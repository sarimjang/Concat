# Jev status without a key

`jev_status` tells an agent whether Jev, TypeSafe's classification model on the person's own key, is in use: `state` `enabled`, or `disabled` with a `reason`; where the key is looked for (`keySource`); the `model` asked; and this month's `usage`. It never returns the key, sends nothing to TypeSafe and writes no file. Headless, the key comes only from `CONCAT_JEV_API_KEY`, which the helper removes, so a run always sees Jev off.

## Sub-features

- `capability`: `concat_version` lists `jev`.
- `no-key`: `jev_status` returns `disabled`, `no_key`, `keySource` `environment`, `model` `jev-1.14.0`, and `usage` with 0 `inputTokens` and a `budgetUsd` of 1.
- `no-trace`: asking, twice, leaves no `secrets.json` and no `jev-usage` folder in the scratch app folder.

## How to get to it (user POV)

- Window (not driven by this skill): no UI yet; the key is saved by jev-settings (concat-egy.9.3). Through the window, `keySource` is `saved`.
- MCP: `jev_status`, no arguments.
- JSON-RPC: `jev.status`, no params; `version.capabilities` lists `jev`.

## Driving it with concat-verify

Preconditions: `DOCTOR OK`; a build of this checkout whose `concat_version` lists `jev` (an older build has no `jev_status`, so step 02 fails).

```bash
H=.claude/skills/verify-concat/scripts/concat-verify.py
$H run --run-id jev-status .claude/skills/verify-concat/features/journeys/jev-status.json
ls -la "<root>/jev-status/home/Library/Application Support/org.standalones.concat/"
```

Proof: `PASS`; `summary.json`'s `scratchHomeAppSupport` and the `ls` above (before `cleanup`) list neither `secrets.json` nor `jev-usage`.

## Gotchas

- `CONCAT_JEV_API_KEY` is in the helper's `STRIPPED_ENV`; a journey cannot set it, so the `enabled` path is covered by `src/crates/concat-mcp/tests/e2e.rs`, not here.
- `enabled` would not mean Jev is reachable: the tool never tests the connection.
