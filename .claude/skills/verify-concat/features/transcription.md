# Transcribing speech into captions

Concat listens to a media item's speech with whisper and returns it as segments, each `{sourceStart, sourceEnd, text}` in seconds of that media file (a transcribed window's start is already added back), which `captions_add` takes as they are and places where the footage plays on the timeline. A model that is not installed is downloaded when first used. One transcription runs at a time, as a job that can be waited on, paged through and cancelled; closing the session cancels the one still running.

## Sub-features

- `models`: `transcription_models` lists the seven models, smallest first, each with `bytes`, `englishOnly` and `installed`, and the `default` a start uses without `model` (`large-v3-turbo-q8_0`).
- `fetch`: a start whose model is not installed begins as `fetching` (the download's `received` and `total`) and goes on to `running` by itself.
- `transcribe`: `transcription_start` and `transcription_wait` end in `finished` with `segments`, `count` and `next`; English and Chinese (`language`) both come back timed in the file's seconds.
- `window`: `sourceStart` and `duration` transcribe one stretch of the file; its segments are still in the file's seconds, not the window's.
- `page`: `transcription_wait` with `from` returns one page; from `count` on, an empty page and the same `count`.
- `captions`: the segments go to `captions_add` with the same `mediaId`; each caption starts where `timeline_map_source` says its `sourceStart` plays.
- `cancel-on-close`: closing the session while a job runs cancels it; the engine still exits 0 and its log holds no assert.

## How to get to it (user POV)

- Window (not driven by this skill): the tray's Captions tool; its "Use Sample Voice" switch transcribes a clip with sound and places the segments as captions (`panes/captions.rs`).
- MCP: `transcription_models`, `transcription_start`, `transcription_wait`, `transcription_cancel`, then `captions_add` (`mediaId`, `sourceStart`, `sourceEnd`), `timeline_map_source`, `timeline_read`.
- JSON-RPC: `transcription.models`, `transcription.start`, `transcription.status`, `transcription.cancel`, served only by a program that has a transcriber (the window and `concat --mcp headless`, not a bare `concat-cli serve`); `version.capabilities` lists `transcription`.

## Driving it with concat-verify

Preconditions:

- `DOCTOR OK`; `fixtures --whisper tiny --speech` has made `speech-zh.mp4`, `speech-en.mp4`, `speech.json` and `models/ggml-tiny.bin`; a build of this checkout whose `concat_version` lists `transcription` (an older build has no transcription tools, so step 01 fails).

Two runs of `journeys/transcription-tiny.json`, the first one without a model so that the engine has to download it:

```bash
H=.claude/skills/verify-concat/scripts/concat-verify.py
J=.claude/skills/verify-concat/features/journeys/transcription-tiny.json
$H run --run-id transcription-fetch --var FIRST=fetching $J
$H cleanup --run-id transcription-fetch
$H run --run-id transcription-tiny --var FIRST=running --place "<root>/fixtures/models/ggml-tiny.bin=Library/Application Support/org.standalones.concat/whisper-models/ggml-tiny.bin" $J
$H cleanup --run-id transcription-tiny
```

- **Lay out.** `01`-`06`: `concat_version` lists `transcription`; `transcription_models` has 7 models and the default; a 320×180 project gets both speech clips, and the Chinese one is placed at 2.0 s on the first lane, so its timeline seconds are its file seconds plus 2.
- **English.** `07` starts with `timeoutSeconds: 0`, which returns at once: `state` is `${FIRST}`. `08` waits up to 300 s with progress: `finished`, the first segment near the first sentence's start, the last segment's end near the last sentence's end. `09`: `tiny` is `installed` now.
- **Chinese.** `10` starts with `timeoutSeconds: 120` and gets `finished` in the one call, `language` `zh`, the first segment near the first sentence's start.
- **Window.** `11` transcribes 4 s from the start of English sentence 2: the first segment is near 5.186 s, not near 0, which is the proof that the window's start is added back, and the last ends before sentence 3 does.
- **Page.** `12` asks the Chinese job for the page from its `count`: `segments` is empty, `count` is the same.
- **Caption.** `13` hands the Chinese `segments` to `captions_add` unchanged. `14` maps the first segment's `sourceStart`: one hit, in the clip placed at 2.0 s, later than the file second. `15` finds the first text clip at that mapped time (0.001) with the segment's text; `16` and `17` save and keep `concat.json`, which holds the text.
- **Close on a running job.** `18` starts the Chinese transcription again with `timeoutSeconds: 0` and gets `running`. The journey ends there, the helper closes the session, and the journey's `engine` block requires exit code 0 and no `GGML_ASSERT`, `Assertion failed` or `panicked` in `engine.log`.
- **Proof.** `07`, `08`, `10`, `11`, `12`, `14-timeline_map_source.json`, `15-timeline_read.json`, `18-transcription_start.json`, `concat.json`, `engine.log`, `summary.json` (`exit` 0, `failures` empty), and `transcript.jsonl` with the progress notices of step `08`.

## Gotchas

- **Every `transcription_start` names `"model": "tiny"`.** Without `model` a start uses the default, `large-v3-turbo-q8_0`, which the engine downloads (874 MB) into the run's home; `tiny` is about 78 MB. A step added to this journey must name it too.
- **`FIRST` is required.** `--var FIRST=fetching` for a home without the model, `--var FIRST=running` for one that has it (`--place`). A start with `timeoutSeconds: 0` reports the job as it begins: `fetching` for a missing model, `running` for an installed one. Without `--var FIRST` the run fails at step `07`, after the job has started: `summary.json` says `unknown placeholder ${FIRST}` and `07-transcription_start.json` is not written. The downloaded model lives in the first run's home: `cleanup --run-id` removes it, so a rerun of that run downloads again.
- **Tolerances.** Start times are compared within 0.5 s: the audible onset is 0.01-0.06 s after a sentence's `start` and the sound stops about 0.2 s before its `end` (measured, see Speech fixtures in `../SKILL.md`), and the rest is slack for whisper's own segment boundaries, which this journey does not measure. The last end gets 1.0 s. The caption's start is compared with the map's result within 0.001: a caption is moved only when its lane is taken (`nearest_free_start`), never to the frame grid, and the timeline summary rounds to 4 decimals. Expected times always come from `${SPEECH...}`, never from literals.
- **Whisper's text is its own.** It is not converted and not compared with the spoken sentence; only the first segment's text is compared with what the caption and `concat.json` hold.
- **Select the caption by `kind`.** A segment's text can hold a `.`, which a path splits on, so `timeline.clips[kind=text]` picks the first text clip, the first caption (the clips come sorted by start).
- **One job at a time.** A start while another job runs is refused as busy, so each job is waited for before the next; only the last one, step `18`, is left running on purpose. Job names (`t1`, `t2`, ...) are never reused and the last four ended jobs are kept, so step `12` can still page the Chinese job after the window's job has run. `transcription_wait` without `job` means the last one started, which is why step `12` names the job.
- **A step's `timeout` must exceed the tool's `timeoutSeconds`**, or the helper gives up before the engine answers: 330 for the 300 s wait, 150 for 120 s.
- **The run's home gets more than the model.** `whisper-models/` also holds `ggml-silero-v6.2.0.bin` (885 KB), the voice-activity model that is built into the binary and written out the first time it is wanted (`concat-speech/src/transcribe.rs:249`, `:300`); it is not a download, and `placed` in `summary.json` does not list it. `engine.log` holds ggml-metal's probe line `error compiling source`, followed by `using embedded metal library`; that is not a failure and `logLacks` does not list `error`. When the model is missing, the engine tries Concat's GitHub mirror first (`concat-host/src/models.rs:44`) and logs a `WARN` if it answers 404, then falls back to the next source (`:92`).
