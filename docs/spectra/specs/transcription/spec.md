# transcription Specification

## Purpose

Transcription turns the speech of a media item in an open project into text segments timed in `sourceTime` seconds, for API and MCP callers that cannot use the window's captions panel, so that an agent can read what a recording says and when. It runs as a background job on the whisper transcriber that the program embedding the API provides; a program without one does not offer it.

## Requirements

### Requirement: Transcription is offered by the embedding program

The API SHALL serve the `transcription.*` methods only when the program that builds it provides a transcriber, and SHALL then list `transcription` among the `capabilities` of its `version` reply; without one it SHALL answer every `transcription.*` request with `Failed` and a message saying that this Concat cannot transcribe. The `concat` program SHALL provide one to the API its window serves and to the API of `concat --mcp headless`; `concat-cli` and the standalone `concat-mcp` binary provide none. Before sending any transcription request, the MCP transcription tools SHALL ask the backend whether it serves `transcription` — a window through its `version` reply, a headless backend through the `version` of its own API — and when it does not, SHALL refuse with `Invalid`, naming `transcription` and how to get it: a newer Concat for a window, `concat --mcp headless` for a server built without a transcriber. A refused call SHALL send no transcription request.

Evidence: concat-api/src/transcription.rs:180-183, concat-api/src/transcription.rs:383-385, concat/src/panes/settings.rs:861-865, concat/src/main.rs:62, concat-mcp/src/lib.rs:33-35, concat-mcp/src/bin/concat-mcp.rs:20, concat-mcp/src/tools.rs:1239-1250, concat-mcp/src/tools.rs:1448-1460, concat-mcp/src/backend.rs:251-270, concat-mcp/src/backend.rs:341-349

#### Scenario: A program without a transcriber

- **WHEN** a client of `concat-cli serve` sends `transcription.models`
- **THEN** the reply is a `Failed` error saying that this Concat cannot transcribe, and its `version` lists no `transcription`

#### Scenario: An older window

- **WHEN** an MCP client calls `transcription_start` through a window whose `version` does not list `transcription`
- **THEN** the tool returns an `Invalid` error naming `transcription` and saying to update Concat, and no transcription request is sent to the window

---
### Requirement: Listing transcription models

`transcription.models` SHALL return every model of the transcription model table in table order, each with `id`, `label`, `bytes`, `englishOnly` and `installed`, together with `default`, the id a start uses when it names no model (`large-v3-turbo-q8_0`). A model SHALL count as installed when its model file is on disk; a download writes that file only once the whole file has arrived and passed its digest check, so a partial download SHALL NOT count. Listing SHALL change no model; it creates the models folder when that is missing. MCP `transcription_models` SHALL forward it.

#### Scenario: Nothing installed

- **WHEN** `transcription.models` is called on a fresh data folder
- **THEN** eight models are listed in order: `tiny.en`, `tiny`, `base.en`, `base`, `small.en`, `small`, `large-v3`, `large-v3-turbo-q8_0`; none is installed and `default` is `large-v3-turbo-q8_0`


<!-- @trace
source: whisper-large-v3
updated: 2026-11-15
code:
  - handoff.md
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/transcription.rs
-->

---
### Requirement: Turbo in the transcription model table

The transcription model table SHALL offer `large-v3-turbo-q8_0` after `small`: whisper.cpp's q8_0 conversion of OpenAI's whisper large-v3-turbo, file `ggml-large-v3-turbo-q8_0.bin`, 874,188,075 bytes, SHA-256 `317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1`, multilingual. It SHALL be downloaded, checked and loaded like the other models, so a file whose digest differs is refused. The settings sheet SHALL list it among the transcriber models with the highest accuracy rating of the list, and the captions panel SHALL offer it once it is installed.

Evidence: concat-speech/src/transcribe.rs:230-237, concat-speech/src/transcribe.rs:750-783, concat-speech/src/transcribe.rs:919-941, concat-host/src/models.rs:306-310, concat-host/src/models.rs:593-608, concat/src/panes/settings.rs:920-941, concat/src/panes/settings.rs:231-241, concat/src/studio/keyframes.rs:1790-1797

#### Scenario: The settings sheet lists turbo

- **WHEN** the settings sheet shows its transcriber models
- **THEN** the last row is the large-v3-turbo model at about 874 MB, rated above `small`

#### Scenario: A download with the wrong digest

- **WHEN** a download of `large-v3-turbo-q8_0` completes with a different SHA-256
- **THEN** the download fails and the model stays not installed

---
### Requirement: Starting a transcription

`transcription.start` SHALL take `path` (an open project), `mediaId`, and optionally `audioStream` (the stream index, within the file, of one of the media's audio tracks, as a clip's `audioStream` holds it; default: the file's first audio stream), `sourceStart` (default 0), `duration` (default: to the end of the media), `model` and `language`. It SHALL validate them, then answer at once with the job's name and what it will transcribe, `{job, mediaId, sourceStart, duration, model, language}`, and run the transcription on a thread of its own, never on the thread that serves the API. Job names SHALL be `t1`, `t2` and so on, in the order this API starts them. The window transcribed SHALL run from `sourceStart` for `duration` seconds, cut at the media's end when its length is known. The request SHALL fail and start nothing with:

- `NotOpen` when the project is not open;
- `NotFound` when `mediaId` names no media of the project, or the media's file is missing;
- `Invalid` when the media has no sound; when `audioStream` is not the stream index of an audio track the media lists; when `sourceStart` is negative, not finite, or not before the media's end; when `duration` is not finite or not above 0, or is omitted for a media whose length is unknown; when `model` is not an id of the table, with a message that lists the ids; when `language` is neither `auto` nor a whisper language code; or when an English-only model is asked for a language other than `en`;
- `Busy` when a transcription of this API is fetching a model or running.

Evidence: concat-api/src/message.rs:310-335, concat-api/src/transcription.rs:198-229, concat-api/src/transcription.rs:266-363, concat-api/src/transcription.rs:408-435, concat-api/src/transcription.rs:463-468, concat-api/src/message.rs:1142-1158, concat/src/transcription.rs:435-442, concat-speech/src/transcribe.rs:864-876

#### Scenario: A start answers at once

- **WHEN** `transcription.start` is called for a 30-minute recording
- **THEN** the reply names job `t1` before any sound has been read, and `transcription.status` reports it fetching or running

#### Scenario: A second start while one runs

- **WHEN** `transcription.start` is called while job `t1` is running
- **THEN** it fails with `Busy` and `t1` goes on

#### Scenario: An English-only model asked for Chinese

- **WHEN** `transcription.start` names model `base.en` and language `zh`
- **THEN** it fails with `Invalid` and no job starts

#### Scenario: Media without sound

- **WHEN** `transcription.start` names a still image, or a video with no audio track
- **THEN** it fails with `Invalid`, saying that the media has no sound

#### Scenario: An audio stream the media does not have

- **WHEN** a media lists audio tracks with stream indexes 1 and 2, and `transcription.start` names `audioStream` 0
- **THEN** it fails with `Invalid` and no job starts

---
### Requirement: Default model and language

A start that names no model SHALL use `large-v3-turbo-q8_0`. A start that names no language, or `auto`, SHALL leave the language to whisper, which detects it over the speech the Silero VAD finds in the window (the whole window when the VAD cannot run), from up to three thirty-second stretches of that speech with their verdicts added, and keeps it for the whole window; its reply SHALL give the language as `auto`. With a language code, whisper SHALL transcribe in that language. An English-only model SHALL always transcribe English, and its reply SHALL give `en`. The text SHALL be whisper's own, with no conversion between Simplified and Traditional Chinese.

Evidence: concat-api/src/transcription.rs:46, concat-api/src/transcription.rs:328, concat-api/src/transcription.rs:336-351, concat-api/src/transcription.rs:428-435, concat/src/transcription.rs:435-442, concat-speech/src/transcribe.rs:627-635, concat-speech/src/transcribe.rs:962-986, concat-speech/src/transcribe.rs:1119-1160, concat-api/src/transcription.rs:574-591

#### Scenario: Neither model nor language named

- **WHEN** `transcription.start` names neither a model nor a language
- **THEN** the reply's `model` is `large-v3-turbo-q8_0` and its `language` is `auto`

#### Scenario: An English-only model with no language

- **WHEN** `transcription.start` names model `small.en` and no language
- **THEN** the reply's `language` is `en`

---
### Requirement: Fetching a missing model

When the model a job uses is not installed, the job SHALL first download it, reporting state `fetching` with `received`, the bytes received so far, and `total`, the size in bytes when known; in a window both SHALL be read from the settings sheet's progress for that download, which it keeps in megabytes, so they are rounded to within a few dozen bytes. It SHALL transcribe once the download has completed and passed its digest check; a failed download SHALL end the job `failed` with the reason. In a window, the download SHALL go through the settings sheet's own download flow: the sheet's transcriber list shows the model's row downloading with its progress, a completed download shows the "Model ready" message, and a failed one shows its reason as the sheet does for its own downloads. The API SHALL NOT open the settings sheet: the row's progress shows while the sheet is open, and the "Model ready" message appears whether or not it is. A download of the same model already under way in the sheet SHALL be joined rather than started again, and a download stopped from the sheet SHALL end the job `failed` with the sheet's reason. As for any download the sheet completes while no transcriber model is chosen, the downloaded model SHALL become the window's chosen transcriber model. Without a window (`concat --mcp headless`) the job SHALL download the model itself. Cancelling a fetching job SHALL stop a download that the job started, keeping the partial file, which a later download of that model resumes; a download the settings sheet had started before the job SHALL go on.

In a window, a job cancelled while it waits on a download SHALL stop waiting at once and report `cancelled`, as "Cancelling a transcription" says of a job that has stopped, even when the download goes on for a while: a download stops at its next check between reads, which a stalled connection delays until it times out. A cancel SHALL stop only a download that the job started, and SHALL stop none while the settings sheet shows a download of another transcription model as well, so that it never stops a download of another model. A cancel that reaches the settings sheet after it has started the download, but before the transcriber has begun it, finds nothing to stop; the settings sheet SHALL then stop that download once it reports progress, unless the sheet shows a download of another transcription model as well at that moment, so that the download does not run to completion. Once a cancel has told a download to stop, and until that download has ended, the settings sheet SHALL hold the request of any later job for a model that is not installed, whichever model it names, and SHALL then start a download of the model or join one under way, as for any request; a request for an installed model SHALL be answered at once. A later job SHALL therefore neither end with the stopped download's error nor fail because the stopped download is still running. Only a download that a cancel stopped holds requests: while the settings sheet downloads one model, a job that needs another model that is not installed SHALL end `failed` with the reason "a model download is already running - wait for it or cancel it first", since the transcriber downloads one model at a time.

Evidence: concat-api/src/transcription.rs:518-541, concat/src/transcription.rs:58-71, concat/src/transcription.rs:132-161, concat/src/transcription.rs:305-401, concat/src/panes/settings.rs:297-334, concat/src/panes/settings.rs:566-629, concat-host/src/models.rs:492-510, concat-host/src/models.rs:551-554, concat-host/src/jobs.rs:75-90, concat-speech/src/transcribe.rs:750-783

#### Scenario: Headless with no model installed

- **WHEN** `concat --mcp headless` on a fresh data folder starts a transcription that names `tiny`
- **THEN** the job reports `fetching` with the bytes received, then `running`, then `finished` with segments, and `tiny` is installed afterwards

#### Scenario: A window shows the download

- **WHEN** an MCP transcription through a window needs a model that is not installed
- **THEN** the settings sheet's row for that model shows it downloading with its progress, and the "Model ready" message appears when it completes

#### Scenario: The download fails

- **WHEN** the model cannot be downloaded from any source
- **THEN** the job ends `failed` with the download's reason, and no transcription runs

#### Scenario: Cancelling while the sheet downloads

- **WHEN** a job is waiting on a download that the person started from the settings sheet, and `transcription.cancel` is called
- **THEN** the job reports `cancelled` and the sheet's download goes on

#### Scenario: The same model right after a cancelled download in a window

- **WHEN** a job through a window is cancelled while it downloads `tiny`, a download it started, and a new job that needs `tiny` starts before that download has stopped
- **THEN** the cancelled job reports `cancelled`, the new job reports `fetching` while the download stops, a new download of `tiny` starts only once it has stopped, and the new job does not end with the stopped download's error

#### Scenario: Another model right after a cancelled download in a window

- **WHEN** a job through a window is cancelled while it downloads `large-v3-turbo-q8_0`, a download it started, and a new job that needs `tiny`, which is not installed, starts before that download has stopped
- **THEN** the download of `tiny` starts only once the stopped download has ended, and the new job does not fail with "a model download is already running"

#### Scenario: A cancel while another model downloads in a window

- **WHEN** a job through a window is cancelled while it waits on a download it started, and the settings sheet also shows a download of another transcription model
- **THEN** the job reports `cancelled` and no download is stopped

#### Scenario: A cancel that reaches the window before its download has begun

- **WHEN** a job through a window that needs `tiny`, which is not installed, is cancelled after the settings sheet has started its download but before the transcriber has begun it, and the sheet shows no download of another transcription model
- **THEN** the job reports `cancelled`, and the download stops once it reports progress instead of downloading the whole model

---
### Requirement: Reading transcription status

`transcription.status` SHALL report a job of this API, the one `job` names or, when `job` is omitted, the one started last, as `{job, state, mediaId, sourceStart, duration, model, language}` plus what its state carries:

- `fetching`: `received` and, when known, `total`, in bytes;
- `running`: `stage`, one of `reading`, `loading` and `working`, and `done`, the share of the window transcribed, from 0 to 1;
- `finished`: a page of segments;
- `failed`: `error`;
- `cancelled`: nothing more.

Segments SHALL exist only once a job has finished. A job that this API never started, or has forgotten, SHALL be `NotFound`, and so SHALL an omitted `job` when this API has started none.

Evidence: concat-api/src/message.rs:340-348, concat-api/src/message.rs:1194-1238, concat-api/src/transcription.rs:232-240, concat-api/src/transcription.rs:695-748, concat-api/src/transcription.rs:752-767, concat/src/transcription.rs:458-466, concat-speech/src/transcribe.rs:948-952, concat-speech/src/transcribe.rs:1024-1030

#### Scenario: Progress while running

- **WHEN** `transcription.status` is called while whisper works through the window
- **THEN** the state is `running`, the stage is `working` and `done` lies between 0 and 1

#### Scenario: Status without a job name

- **WHEN** `transcription.status` is called with no `job` after `t1` and `t2` were started
- **THEN** it reports `t2`

---
### Requirement: Transcript pages and retention

A finished job's segments SHALL be `{sourceStart, sourceEnd, text}` in the order whisper produced them, the shape MCP `captions_add` takes for captions in source seconds. `sourceStart` and `sourceEnd` SHALL be `sourceTime` seconds of the media: the window's start plus whisper's time, drawn in to the speech the Silero VAD detects as the GUI's segments are, and rounded to the millisecond. Whisper SHALL hear only that speech, its stretches laid end to end, with its times mapped back to the window; when the VAD cannot run it hears the whole window. Segments with no text, segments with no letter or digit, segments wholly in square brackets or parentheses such as `[BLANK_AUDIO]` or `(music)`, segments whisper made up of silence (better than even odds of no speech, read with an average token log probability under -1), and segments that end at or before their start SHALL be left out, as they are for the GUI. A phrase looped within a segment SHALL be kept once, and the same words in three or more segments in a row SHALL be kept once, at the first. A window in which the VAD hears no speech SHALL finish with no segments. `transcription.status` SHALL return the segments a page at a time: from the index `from` (default 0), as many segments as keep the page within 100 segments and its text within 4,000 UTF-8 bytes, and at least one, with `count`, the number of segments in all, and `next`, the index of the first segment not returned, present only when segments remain. A `from` at or past `count` SHALL return an empty page. The API SHALL keep the segments of the four jobs that ended most recently and forget older ones.

Evidence: concat-api/src/message.rs:1243-1252, concat-api/src/transcription.rs:54-60, concat-api/src/transcription.rs:574-596, concat-api/src/transcription.rs:602-617, concat-api/src/transcription.rs:734-740, concat-api/src/transcription.rs:859-868, concat-speech/src/transcribe.rs:516-527, concat-speech/src/transcribe.rs:897-907, concat-speech/src/transcribe.rs:1047-1071, concat-speech/src/transcribe.rs:1084-1095, concat-speech/src/transcribe.rs:1184-1213, concat-speech/src/transcribe.rs:1269-1288

#### Scenario: Paging through a long transcript

- **WHEN** a finished job holds 250 segments of 10 bytes of text each, and `transcription.status` is called with `from` 0 and then with each reply's `next`
- **THEN** the pages hold 100, 100 and 50 segments, together every segment once and in order, and the last page has no `next`

##### Example: Page sizes

| Segments in the job | Text per segment | Segments per page |
| --- | --- | --- |
| 250 | 10 bytes | 100, 100, 50 |
| 200 | 100 bytes | 40, 40, 40, 40, 40 |
| 50 | 120 bytes (40 Chinese characters) | 33, 17 |
| 3 | 9,000 bytes | 1, 1, 1 |
| 0 | none | one empty page with `count` 0 and no `next` |

#### Scenario: Times are source times

- **WHEN** a job transcribes from `sourceStart` 600, and whisper times a segment from 12.5 s to 15 s into the window, inside one stretch of detected speech from 12 s to 16 s
- **THEN** the segment's `sourceStart` is 612.5 and its `sourceEnd` is 615

#### Scenario: A fifth job forgets the first

- **WHEN** five transcription jobs have ended one after another
- **THEN** `transcription.status` for `t1` is `NotFound`, and `t2` to `t5` still return their segments

---
### Requirement: Cancelling a transcription

`transcription.cancel` SHALL stop the job it names, or the one started last when `job` is omitted: a fetching job as the requirement "Fetching a missing model" says, and a running job at whisper's next check. Once the job has stopped it SHALL report `cancelled`, with no segments; until then it reports the state it is stopping from, and a new start is refused as busy, as while any job runs. Reading the sound in, voice detection, loading the model and detecting the language SHALL each run to their end before a cancel takes effect, because none of them can be interrupted. Cancelling a job that has already ended SHALL change nothing and return its status.

Evidence: concat-api/src/transcription.rs:833-843, concat-api/src/transcription.rs:416-423, concat-api/src/transcription.rs:661-691, concat-speech/src/transcribe.rs:1074-1076, concat-speech/src/transcribe.rs:1020-1023, concat-speech/src/transcribe.rs:268-272, concat-api/src/transcription.rs:495-509, concat-speech/src/transcribe.rs:863-941, concat-speech/src/transcribe.rs:897, concat-speech/src/transcribe.rs:1032-1045

#### Scenario: Cancelling a running job

- **WHEN** `transcription.cancel` is called for a running job
- **THEN** once the job has stopped, its status is `cancelled` with no segments, and a new `transcription.start` is accepted

---
### Requirement: Shutting down with a transcription running

When the API is stopped, by a server's `Stopper::cancel_all` or at the end of an MCP session, a running transcription SHALL be cancelled as `transcription.cancel` does, and `Api::finish` SHALL wait for its thread. The transcriber, and the model it loaded, SHALL be released before the process ends, so that `concat --mcp headless` exits with status 0 after transcribing on a Mac, where a model still loaded at exit makes whisper's GPU teardown abort the process.

Evidence: concat-api/src/lib.rs:316-325, concat-api/src/transcription.rs:846-855, concat-mcp/src/backend.rs:333-336, concat-mcp/src/protocol.rs:139-142, concat-api/src/lib.rs:495-499, concat-api/src/transcription.rs:399-404, concat-api/src/transcription.rs:511-566, concat-api/src/transcription.rs:805-815

#### Scenario: Headless exits after a transcription

- **WHEN** an MCP client transcribes a short recording through `concat --mcp headless` and then closes its input
- **THEN** the process exits with status 0, and its log records no abort

---
### Requirement: MCP transcription tools

MCP SHALL offer `transcription_models`, which forwards `transcription.models`; `transcription_start`; `transcription_wait`; and `transcription_cancel`, which forwards `transcription.cancel`. `transcription_wait` SHALL poll `transcription.status` for `job`, or for the job started last, until the job has ended or `timeoutSeconds` (default 60, at most 600) have passed, sending progress notifications when the client gave a progress token, and SHALL return the status with the page that starts at `from`. When time runs out it SHALL return the job's current status, `fetching` or `running`, with a note to call `transcription_wait` again or `transcription_cancel` to stop, and a cancel from the client SHALL stop the wait only, leaving the job running. `transcription_start` SHALL start a job and then wait for it as `transcription_wait` does, for `timeoutSeconds` (default 60, at most 600, and 0 to return at once). The tools SHALL return the API's status objects.

Evidence: concat-mcp/src/tools.rs:35-36, concat-mcp/src/tools.rs:600-639, concat-mcp/src/tools.rs:1239-1250, concat-mcp/src/tools.rs:1464-1478, concat-mcp/src/tools.rs:1483-1505, concat-mcp/src/tools.rs:1510-1550, concat-mcp/src/protocol.rs:229-248, concat-mcp/src/protocol.rs:424-447

#### Scenario: A short recording in one call

- **WHEN** `transcription_start` is called for a 20-second recording with an installed model
- **THEN** the reply is the finished status with the first page of segments

#### Scenario: A long recording

- **WHEN** the job that `transcription_start` began is still running after 60 seconds
- **THEN** the tool returns the running status with a note to call `transcription_wait`, and the job goes on

---
### Requirement: Transcription over a window connection

Through a window, a transcription SHALL run in the window's process on a transcriber of the API's own, separate from the one the captions panel uses, so a captions run in the window and an MCP transcription can go on at the same time. A `transcription.start` whose connection drops before its reply SHALL NOT be sent again on the new connection; MCP SHALL report that whether the job started is unknown, and that `transcription_wait` with no job reports the last one started. The other transcription requests SHALL be sent again.

Evidence: concat/src/transcription.rs:92-100, concat/src/panes/settings.rs:855-870, concat/src/panes/captions.rs:571-572, concat-speech/src/transcribe.rs:717-723, concat-mcp/src/backend.rs:89-97, concat-mcp/src/backend.rs:102-114, concat-mcp/src/backend.rs:224-249

#### Scenario: A dropped connection during a start

- **WHEN** the connection to the window drops while `transcription.start` waits for its reply
- **THEN** MCP does not send it again, and its error points to `transcription_wait` with no job

---
### Requirement: In a window the API and the captions panel share one transcriber

In the Concat window, the API the window serves SHALL transcribe with the same whisper transcriber as the captions panel, so at most one transcription runs at a time and one model is loaded. A transcription that starts while the other side's runs SHALL fail at once with the transcriber's message "a transcription is already running - wait for it or cancel it first": an API job SHALL end `failed` with it, and the captions panel SHALL show it and stay open. Each run SHALL carry a stop flag of its own, which the transcriber takes as the run's when the run begins, and a side's cancel SHALL raise only the flags of that side's runs: a cancel while its run goes stops that run at its next check, a cancel asked before the run begins stops it at its first check, and a cancel from a side whose run has ended or was refused SHALL leave the other side's run going. After the person cancels a captions panel run, the panel SHALL drop whatever that run ends with, adding no captions and showing no notice. The panels SHALL take an error as a cancellation only when it ends with " cancelled".

Evidence: concat/src/transcription.rs:88-103, concat/src/transcription.rs:128-201, concat/src/panes/captions.rs:237-244, concat/src/panes/captions.rs:246-256, concat/src/panes/captions.rs:619-629, concat-host/src/jobs.rs:79-103, concat-speech/src/transcribe.rs:846-859, concat-speech/src/lib.rs:118-123, concat/src/panes/settings.rs:858-866

#### Scenario: An agent transcribes while the panel does

- **WHEN** the captions panel is transcribing a clip and an agent starts `transcription.start` through the window's API
- **THEN** the agent's job ends `failed` with "a transcription is already running - wait for it or cancel it first", and the panel's run goes on

#### Scenario: The panel transcribes while an agent does

- **WHEN** an agent's transcription is running in the window and the person starts one in the captions panel
- **THEN** the panel shows "a transcription is already running - wait for it or cancel it first" and stays open, and the agent's job goes on

#### Scenario: A cancel stops only its own run

- **WHEN** the captions panel's run has just ended and an agent's run has taken the transcriber, and the person then presses Cancel in the panel
- **THEN** the agent's run goes on; and when a side asks to cancel before its own run begins, its run stops at its first check

#### Scenario: A cancel just before the end adds nothing

- **WHEN** the person cancels a captions panel run and the run finishes with captions anyway
- **THEN** the panel adds none of them and shows no notice

#### Scenario: What counts as cancelled

- **WHEN** a panel's run ends with "transcription cancelled", or with "a transcription is already running - wait for it or cancel it first"
- **THEN** the first is taken as a cancellation and the second is not

---
### Requirement: Large v3 in the transcription model table

The transcription model table SHALL offer multilingual `large-v3` between `small` and `large-v3-turbo-q8_0`, with label `Large v3 (Multilingual)`, file `ggml-large-v3.bin`, size 3,095,033,483 bytes, and SHA-256 `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2`. It SHALL use the existing model supply, digest validation and loading paths. The settings sheet SHALL rate it five stars and describe its greater memory use and slower inference than Turbo without claiming measured comparative accuracy. The captions panel SHALL offer it when installed. Registering it SHALL NOT change the API default or silently select it over an existing chosen model. Unknown model ids SHALL remain refused.

#### Scenario: A local Large v3 is installed

- **WHEN** the existing supply flow receives a complete `ggml-large-v3.bin` with the specified digest
- **THEN** installation succeeds under the configured model directory, the model is listed as installed, and the original supplied file is unchanged

#### Scenario: A wrong supplied file

- **WHEN** `large-v3` is not installed and the supply flow receives a file for it with a different digest
- **THEN** installation fails with the existing digest mismatch error and the model remains uninstalled

#### Scenario: Transcribing with installed Large v3

- **WHEN** a transcription explicitly requests installed `large-v3` with language `en` and a supported audio file containing speech
- **THEN** the normal Transcriber path loads that model and returns nonempty sourceTime segments with nonempty text; the internal segment confidence values are finite and within 0 through 1, and the public segment shape stays unchanged

#### Scenario: The existing default remains Turbo

- **WHEN** a caller starts transcription without specifying a model after Large v3 is registered
- **THEN** the selected model remains `large-v3-turbo-q8_0`

<!-- @trace
source: whisper-large-v3
updated: 2026-11-15
code:
  - handoff.md
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/transcription.rs
-->

---
### Requirement: GUI captions retain recognition confidence for review

A text clip created by GUI speech transcription SHALL retain optional captionConfidence metadata containing the trimmed original text, minTokenP and noSpeechP. Both probabilities SHALL be finite and within 0 through 1. Invalid confidence metadata SHALL be discarded without discarding an otherwise valid clip. Metadata SHALL survive document round trips and undo. Existing captions without metadata, SRT imports, scripts and ordinary titles SHALL remain without metadata. Public TranscriptSegment and AddTextClip JSON contracts SHALL remain unchanged; the new window-only creation command SHALL NOT be deserializable from JSON or exposed in the public command schema.

#### Scenario: Creating and reopening a speech caption

- **WHEN** the GUI places a speech segment with text " Hello ", minTokenP 0.2 and noSpeechP 0.1 and saves and reopens the project
- **THEN** the caption retains text "Hello" and both confidence values with its existing placement and style

#### Scenario: Existing and invalid data

- **WHEN** a valid clip has no metadata or metadata with an out-of-range or nonfinite probability
- **THEN** it remains a valid clip without a recognition review warning; invalid metadata is removed

#### Scenario: Internal creation is not a public API

- **WHEN** an API caller submits the window-only caption creation command as JSON
- **THEN** it is rejected as an unknown command and public command schema excludes it


<!-- @trace
source: caption-confidence-warning
updated: 2026-11-15
code:
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/he.json
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/src/studio/keyframes.rs
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/ui/timeline/model.slint
  - PRODUCT.md
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat-project/src/model.rs
  - src/crates/concat/ui/timeline/lanes.slint
  - src/crates/concat/locales/az.json
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/locales/de.json
  - src/crates/concat/ui/inspector/text-panel.slint
  - src/crates/concat/locales/pt-BR.json
  - handoff.md
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/th.json
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/locales/uk.json
  - src/crates/concat/src/studio/publish.rs
  - src/crates/concat/locales/ru.json
-->

---
### Requirement: Caption review hints are consistent and nonblocking

The timeline and text inspector SHALL derive the same review state from one predicate: the clip is Text, its metadata is valid, its current text exactly matches the stored original text, and minTokenP is strictly below 0.4. The threshold SHALL be described as provisional, not calibrated accuracy. noSpeechP SHALL NOT alter this predicate. Eligible captions SHALL show a subdued warning icon with a manual-review explanation in the timeline and inspector; the inspector SHALL also provide readable explanatory text. The hint SHALL NOT change exported pictures, subtitles, selection, dragging or trimming. A narrow timeline clip SHALL keep its editing handles usable even when its icon cannot fit. Missing metadata SHALL NOT be described as confirmed accuracy.

#### Scenario: Threshold boundary

- **WHEN** unchanged speech captions have valid confidence metadata
- **THEN** both surfaces use the same strict threshold

##### Example: Provisional cutoff

| minTokenP | noSpeechP | Review |
| --- | --- | --- |
| 0 | 0.1 | true |
| 0.3999 | 0.1 | true |
| 0.4 | 0.1 | false |
| 1 | 0.1 | false |

#### Scenario: Text edit and undo

- **WHEN** a low-confidence caption's text is edited and then undone back to its original text
- **THEN** its warning disappears after the edit and returns after undo; style-only or placement edits do not change the predicate

#### Scenario: Copying clips versus pasting appearance

- **WHEN** a speech caption is duplicated through MatchClip or split
- **THEN** its original recognition metadata is retained and each resulting clip evaluates its current text independently

- **WHEN** only appearance is applied without copying the whole clip
- **THEN** the target retains its own recognition metadata rather than adopting the source clip's metadata

#### Scenario: Narrow clips and export

- **WHEN** a warned caption is selected, dragged, trimmed to a narrow display width or exported
- **THEN** editing handles remain usable, its inspector explanation remains available, and the warning is absent from rendered output

<!-- @trace
source: caption-confidence-warning
updated: 2026-11-15
code:
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/he.json
  - src/crates/concat-project/src/commands/mod.rs
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/src/studio/keyframes.rs
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/ui/timeline/model.slint
  - PRODUCT.md
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat-project/src/model.rs
  - src/crates/concat/ui/timeline/lanes.slint
  - src/crates/concat/locales/az.json
  - src/crates/concat-project/src/doc.rs
  - src/crates/concat-project/src/lib.rs
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat-project/src/commands/clips.rs
  - src/crates/concat/locales/de.json
  - src/crates/concat/ui/inspector/text-panel.slint
  - src/crates/concat/locales/pt-BR.json
  - handoff.md
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/th.json
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/locales/uk.json
  - src/crates/concat/src/studio/publish.rs
  - src/crates/concat/locales/ru.json
-->