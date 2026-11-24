## Critical

**None remaining from the two original critical findings.** The metric formulas now determine geometry, and the modifier injection contract preserves M1 domain checks and frozen Curve semantics. These are specification conclusions, not implementation verification.

## Warnings

### W1 — Candidate enumeration must explicitly stop at forced line breaks

**Location:** `typography-profile-v1.md`, “Layout, paint and motion.”

U+2028 correctly preserves paragraph bidi context, but wrapping still enumerates candidates “for each hard paragraph, longest to shortest.” A paragraph can contain multiple U+2028 separators. Taken literally, this permits measuring a candidate beyond a mandatory break, although the Unicode section requires that break to terminate the line.

**Minimal fix:** At each line start, bound candidate endpoints by the **next mandatory line-break boundary**, including U+2028. Enumerate soft-break candidates only within that segment. Retain the enclosing paragraph’s bidi context. Apply the same forced-break segmentation in `clip` and `error` modes.

This is an algorithm clarification; no change to the repaired paragraph policy is needed.

### W2 — Script resolution must not change merely because a candidate line is shorter

**Location:** `typography-profile-v1.md`, pipeline/Common–Inherited rules and per-candidate fallback paragraph.

The Common/Inherited rule resolves scripts using neighboring strong scripts within the paragraph/bidi run. The repair then says each candidate final line first resolves its script/language/bidi runs. That leaves two interpretations: preserve paragraph itemization, or redo neighboring-script resolution using only candidate text.

For punctuation or inherited characters near a break, those interpretations can select different scripts, fonts and widths. Likewise, “resolve bidi runs” must not mean rerunning paragraph base-direction resolution on each candidate.

**Minimal fix:** State explicitly:

- Paragraph base direction, resolved bidi information and Common/Inherited script assignments are established once.
- Candidates slice those assignments, apply the required line-level bidi adjustments, then resolve fallback and shape with final-line context.
- Any intentionally line-dependent script reassignment must instead have a named deterministic rule.

The fallback repair itself—no premature paragraph coverage failure, bounded per-candidate face selection—is otherwise coherent.

### W3 — Control ownership and whitespace-unit wording still conflict with the new table

**Location:** `typography-profile-v1.md`, `text.units` paragraphs versus “Whitespace/control policy.”

Earlier text says pure format controls are attached to their source range and every unit must be a contiguous visual glyph group. The new table correctly permits `sourceOnlyRanges` without inventing a neighboring unit. Positive-advance whitespace is also allowed a motion ordinal, but a backend can represent such spacing without a visible glyph group.

The intended distinction is understandable, but the ownership invariant remains phrased exclusively in terms of glyphs.

**Minimal fix:** Define three explicit cases:

1. Paint-bearing units own contiguous visual glyph intervals.
2. Advance-only units own positioned visual advance spans, with no paint.
3. Source-only controls own mapping records, not units or ordinals.

Replace the earlier attachment wording with a reference to this rule. Specify a deterministic visual tie-break for advance-only spans. This avoids manufacturing glyphs or attaching controls differently across backends.

### W4 — Counterfactual emoji probes need a separate validation path

**Location:** `typography-profile-v1.md`, emoji component proof.

Removing a semantic base, RI, modifier or ZWJ can intentionally produce an unqualified or otherwise unsupported sequence. The profile now rejects such sequences as normal content, while also requiring these altered strings to be shaped as proof probes.

Without an explicit distinction, an implementation could either reject every proof at the normal presentation gate or count that rejection as evidence that the component mattered—without actually comparing shaping results.

**Minimal fix:** Specify that counterfactual probes:

- Bypass the normal **sequence-class admission gate only**.
- Retain the same pinned face, axes, features, shaping context and resource limits.
- Compare a precisely defined ordered glyph-selection result.
- Treat an unavailable/failed probe as missing proof and refuse, rather than interpreting admission failure as a changed glyph.

The conservative single-outline-glyph rule, explicit VS mapping requirement and tag/keycap refusal can remain unchanged.

## Recheck summary

The repairs otherwise resolve the previous concerns:

- hhea/UPEM metrics, baseline pitch, fallback aggregation, empty lines, alignment hulls and pivots are now explicit.
- Reserved injection IDs, complete domains, zero-unit validation, transitive static checks and explicit Curve phase wiring are consistent.
- `resolvedLayoutDigest` now prevents algorithm/font-resolution changes from retaining stale unit identities.
- Glyph-local stroke/fill ordering, stroke geometry and identity tolerances are coherent.
- Changed specs/tasks reflect these contracts without claiming execution.
- No repair requires altering M1’s seven nodes, M2 `text.basic`, M3 `requiredFeatures`, or existing authority/package boundaries.

Read-only recheck; no implementation or test results claimed.
