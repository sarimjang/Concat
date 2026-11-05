## REMOVED Requirements

### Requirement: Timeline data model carries no markers

**Reason**: Timelines now carry markers (`timeline-markers` "Timeline carries markers"), with edit commands, MCP tools and the read-only chapter text, so the statement that a timeline has no marker field and no marker RPC or MCP tool no longer holds.

**Migration**: See `timeline-markers` "Timeline carries markers" for the timeline's fields; its scenario "Unknown timeline field round-trips" carries over this requirement's scenario, with a field this build does not model in place of `markers`. Documents without markers read and write as before.
