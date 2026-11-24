# Parent review rubric (fixed before reading candidate outputs)

This is a design review rubric, not implementation task tracking. All candidates are unregistered drafts.

## Hard gates

1. User goal: reusable primitives and re-composable compound modules; templates/recipes are products, not a hardcoded effect menu. Both motion and typography use one coherent foundation. Single-agent mode retains all authoring operations.
2. Canonical state: definition/version/instance/source graph survives save/reopen, substitution, overrides and detach. Generated clips/render artifacts are not the only surviving truth. Version upgrades do not silently alter existing instances/exports.
3. Rendering: typed ports, explicit coordinate/time units, ordering/compositing semantics, deterministic evaluation and shared preview/export path. No silent changes to time-mapping/clipFraction or an invented claim that current preview/export time grids already agree.
4. Legacy compatibility: old readers must not silently reinterpret unknown clip kinds as Video and destroy module data. Missing definitions/assets/unsupported primitives need explicit refusal or declared non-destructive fallback.
5. Agent authoring: discover, inspect schema, compose, validate, preview, publish, instantiate and update through a bounded interface. MCP discovery/schema budget remains addressed; no new tool for every node type.
6. Real optional parallelism: coordinator/worker responsibilities and a real execution protocol, not just colored labels. Dependencies and CPU/GPU/memory/IO resource admission define which tasks can overlap; speedup is measured at equal quality/cost constraints, not assumed.
7. Authority: distinguish existing window transport from GUI Session mutation. Preserve ownership protections. Version check and apply must be atomic in the authoritative session; off-thread work cannot hold UI locks or mutate a stale snapshot directly.
8. Retry/cancel/recovery: operation identity and payload-digest checks, committed-vs-cancelled ordering, reconnect behavior, session restart policy and receipt lifetime are explicit. No claim of durable exactly-once semantics without a real atomic durability mechanism.
9. Permissions: actor labels are not credentials. Bind task/actor scope to authorized caller/session or real delegated grants; do not simply trust caller-supplied actorId. No implicit external spending/uploads/arbitrary scripts.
10. Undo/presence: shared undo is not per-agent undo. Explain conditional compensation or a deliberately restricted undo contract. Presence is ephemeral semantic anchors, distinct from document and user's playhead/selection, and does not imply committed edits.
11. Governance: BOUNDARIES owner/ref/glossary and g1 approval gates are visible. No claims of apply readiness, no silent mutation of authoritative specs, no reuse of the prior nine-task synchronization waiver.
12. Deliverability: coherent staged change family and bounded first vertical slice. No giant task pretending weeks of platform development fits one uncompacted implementation step.

## Review method

For each candidate, record grounded strengths, concrete weaknesses, causal-chain gaps, and choices to adopt/reject/defer. Avoid a made-up weighted numerical score. When ideas conflict, select one coherent contract rather than concatenate incompatible designs.

Each adopted causal chain must state: observation/problem -> limiting mechanism -> design intervention -> expected observable outcome -> falsifying test. Distinguish source fact, assumption, and proposed behavior.

## Integration checks

- Trace every integrated decision to candidate(s) or an explicit parent correction.
- Preserve disputed alternatives and reasons, not just the selected outcome.
- Give the fresh reviewer only the integrated packet, source brief, governing docs and relevant source access; do not feed them parent endorsements or candidate scorecards.
- Fresh review findings require disposition. Critical unresolved issues mean not ready, not a cosmetic approval.
