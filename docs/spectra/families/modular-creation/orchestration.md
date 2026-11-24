# M0–M5 planning execution

Authorization: planning only, BOUNDARIES registration and planning sync waiver approved; early later proposals allowed only as parked plans. No implementation/Cargo/app/network/provider/fetch/rebase/merge/commit/push. Jev stays10/12.

For each stage in workflow-state.json:
1. Read contract-v1.md, stage boundary row, relevant predecessors' reviewed artifacts, current source and CLI artifact templates.
2. Launch exactly3 independent Plan agents in one parallel tool call. They inspect the same contract but not each other's outputs; vary engineering lens, not glossary/semantics.
3. Parent reads full outputs, writes comparison/adoption record, produces one proposal/design/spec/tasks plus causal-chain evidence. Never delegate parent synthesis.
4. Launch a fresh adversarial reviewer that sees current integrated artifacts/contract/predecessors, not candidate scorecards. Fix within-scope findings and re-review. Up to2 repair rounds; unresolved decision/critical/conflicting-contract stops the sequence for user input rather than spinning.
5. Verify glossary/invariants/predecessor promises; run spectra analyze and validate with bounded evidence-driven corrections. Update artifact statuses through CLI. Park only after honest reporting of readiness; do not proceed next stage with unresolved Critical/Warning unless explicitly classified as governance gates not artifact defects.
6. Close stage PLANNING issue only, record paths/hash/reviewer/verdict/CLI results. Implementation tasks stayunchecked. Begin next stage automatically; do not ask user to repeat Continue.

Canonical project task tracking is Beads; workflow-state.json is execution/handoff evidence, not a replacement implementation task list.

Contract amendment protocol: proposals may not silently rename fields/meaning. Parent records amendment and affected stages, gets user decision when it alters approved semantics, updates sharedcontractversion and allaffectedreviewedplans, thenrerunsaffectedreview/validation. References to predecessor planned requirements must be labeled planned until archive.

Candidates/review rawresults live under planning/<stage>/. Active/parked Spectra artifactpaths are recorded byCLI. NoGitworktrees/commits used for planning isolation; Plan agentsare read-only and parentalone writes officialartifacts.
