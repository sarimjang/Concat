## MODIFIED Requirements

### Requirement: GUI transcription places captions through the source-to-timeline map

The GUI SHALL transcribe a clip's sound over the source window starting at `source_start` and lasting the clip's source duration as the engine computes it, receive segments timed in seconds from the window start, and add one batch of caption text clips, skipping empty segments, where a segment from `a` to `b` is placed with the engine's source-to-timeline map of the transcribed clip: it starts at the map of `source_start + a`, and ends at the map of `source_start + b`, or at the clip's end when that instant is at or past the end of the clip's source span; its duration is floored at 0.2 s. A segment whose start is outside the clip's source span SHALL be skipped. The segments arrive already drawn in to the speech the Silero VAD detects, falling back to whisper's own times when the VAD model is unavailable. API and MCP callers SHALL transcribe a media item through the transcription capability, which returns segments in `sourceTime` seconds and adds no captions; they place the segments with MCP `captions_add` (captions in source seconds) or `timeline.mapSourceTime`, and no API, MCP or server method both transcribes and adds captions in one step.

Evidence: concat/src/panes/captions.rs:208-219, concat/src/panes/captions.rs:493-503, concat/src/panes/captions.rs:753-762, concat-api/src/transcription.rs:573-590, concat-mcp/src/tools.rs:593-632

#### Scenario: Transcribing a speed-2 clip

- **WHEN** a clip at timeline 10 s with `source_start` 0, duration 5 and speed 2 yields a segment from 4 s to 6 s of its source window
- **THEN** the caption is placed at timeline 12 s for 1 s

#### Scenario: Transcribing a curved clip

- **WHEN** a clip at timeline 10 s with `source_start` 0, duration 2 and a straight curve from speed 1 to speed 3 yields a segment starting 1.5 s into its source window
- **THEN** the caption starts at timeline 11.0 s, within one frame, where dividing by the curve mean 2 would have put it at 10.75 s
