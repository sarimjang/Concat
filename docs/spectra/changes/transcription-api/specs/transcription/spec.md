## Purpose

Transcription turns the speech of a media item in an open project into text segments timed in `sourceTime` seconds, for API and MCP callers that cannot use the window's captions panel, so that an agent can read what a recording says and when. It runs as a background job on the whisper transcriber that the program embedding the API provides; a program without one does not offer it.

## ADDED Requirements

### Requirement: Transcription is offered by the embedding program

The API SHALL serve the `transcription.*` methods only when the program that builds it provides a transcriber, and SHALL then list `transcription` among the `capabilities` of its `version` reply; without one it SHALL answer every `transcription.*` request with `Failed` and a message saying that this Concat cannot transcribe. The `concat` program SHALL provide one to the API its window serves and to the API of `concat --mcp headless`; `concat-cli` and the standalone `concat-mcp` binary provide none. Before sending anything, the MCP transcription tools SHALL ask the backend whether it serves `transcription` — a window through its `version` reply, a headless backend through the `version` of its own API — and when it does not, SHALL refuse with `Invalid`, naming `transcription` and how to get it: a newer Concat for a window, `concat --mcp headless` for a server built without a transcriber. A refused call SHALL send nothing.

#### Scenario: A program without a transcriber

- **WHEN** a client of `concat-cli serve` sends `transcription.models`
- **THEN** the reply is a `Failed` error saying that this Concat cannot transcribe, and its `version` lists no `transcription`

#### Scenario: An older window

- **WHEN** an MCP client calls `transcription_start` through a window whose `version` does not list `transcription`
- **THEN** the tool returns an `Invalid` error naming `transcription` and saying to update Concat, and nothing is sent to the window

### Requirement: Listing transcription models

`transcription.models` SHALL return every model of the transcription model table in table order, each with `id`, `label`, `bytes`, `englishOnly` and `installed`, together with `default`, the id a start uses when it names no model (`large-v3-turbo-q8_0`). A model SHALL count as installed when its complete file is on disk; a partial download SHALL NOT count. Listing SHALL change no model; it creates the models folder when that is missing. MCP `transcription_models` SHALL forward it.

#### Scenario: Nothing installed

- **WHEN** `transcription.models` is called on a fresh data folder
- **THEN** seven models are listed from `tiny.en` to `large-v3-turbo-q8_0`, none of them installed, and `default` is `large-v3-turbo-q8_0`

### Requirement: Turbo in the transcription model table

The transcription model table SHALL offer `large-v3-turbo-q8_0` after `small`: whisper.cpp's q8_0 conversion of OpenAI's whisper large-v3-turbo, file `ggml-large-v3-turbo-q8_0.bin`, 874,188,075 bytes, SHA-256 `317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1`, multilingual. It SHALL be downloaded, checked and loaded like the other models, so a file whose digest differs is refused. The settings sheet SHALL list it among the transcriber models with the highest accuracy rating of the list, and the captions panel SHALL offer it once it is installed.

#### Scenario: The settings sheet lists turbo

- **WHEN** the settings sheet shows its transcriber models
- **THEN** the last row is the large-v3-turbo model at about 874 MB, rated above `small`

#### Scenario: A download with the wrong digest

- **WHEN** a download of `large-v3-turbo-q8_0` completes with a different SHA-256
- **THEN** the download fails and the model stays not installed

### Requirement: Starting a transcription

`transcription.start` SHALL take `path` (an open project), `mediaId`, and optionally `audioStream` (the stream index, within the file, of one of the media's audio tracks, as a clip's `audioStream` holds it; default: the file's first audio stream), `sourceStart` (default 0), `duration` (default: to the end of the media), `model` and `language`. It SHALL validate them, then answer at once with the job's name and what it will transcribe, `{job, mediaId, sourceStart, duration, model, language}`, and run the transcription on a thread of its own, never on the thread that serves the API. Job names SHALL be `t1`, `t2` and so on, in the order this API starts them. The window transcribed SHALL run from `sourceStart` for `duration` seconds, cut at the media's end when its length is known. The request SHALL fail and start nothing with:

- `NotOpen` when the project is not open;
- `NotFound` when `mediaId` names no media of the project, or the media's file is missing;
- `Invalid` when the media has no sound; when `audioStream` is not the stream index of an audio track the media lists; when `sourceStart` is negative, not finite, or not before the media's end; when `duration` is not finite or not above 0, or is omitted for a media whose length is unknown; when `model` is not an id of the table, with a message that lists the ids; when `language` is neither `auto` nor a whisper language code; or when an English-only model is asked for a language other than `en`;
- `Busy` when a transcription of this API is fetching a model or running.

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

### Requirement: Default model and language

A start that names no model SHALL use `large-v3-turbo-q8_0`. A start that names no language, or `auto`, SHALL leave the language to whisper, which detects it once, from the start of the window, and keeps it for the whole window; its reply SHALL give the language as `auto`. With a language code, whisper SHALL transcribe in that language. An English-only model SHALL always transcribe English, and its reply SHALL give `en`. The text SHALL be whisper's own, with no conversion between Simplified and Traditional Chinese.

#### Scenario: Neither model nor language named

- **WHEN** `transcription.start` names neither a model nor a language
- **THEN** the reply's `model` is `large-v3-turbo-q8_0` and its `language` is `auto`

#### Scenario: An English-only model with no language

- **WHEN** `transcription.start` names model `small.en` and no language
- **THEN** the reply's `language` is `en`

### Requirement: Fetching a missing model

When the model a job uses is not installed, the job SHALL first download it, reporting state `fetching` with `received`, the bytes received so far, and `total`, the size in bytes when known. It SHALL transcribe once the download has completed and passed its digest check; a failed download SHALL end the job `failed` with the reason. In a window, the download SHALL go through the settings sheet's own download flow: the sheet's transcriber list shows the model's row downloading with its progress, a completed download shows the "Model ready" message, and a failed one shows its reason as the sheet does for its own downloads. The API SHALL NOT open the settings sheet: the row's progress shows while the sheet is open, and the "Model ready" message appears whether or not it is. A download of the same model already under way in the sheet SHALL be joined rather than started again, and a download stopped from the sheet SHALL end the job `failed` with the sheet's reason. As for any download the sheet completes while no transcriber model is chosen, the downloaded model SHALL become the window's chosen transcriber model. Without a window (`concat --mcp headless`) the job SHALL download the model itself. Cancelling a fetching job SHALL stop a download that the job started, keeping the partial file, which a later download of that model resumes; a download the settings sheet had started before the job SHALL go on.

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

### Requirement: Reading transcription status

`transcription.status` SHALL report a job of this API, the one `job` names or, when `job` is omitted, the one started last, as `{job, state, mediaId, sourceStart, duration, model, language}` plus what its state carries:

- `fetching`: `received` and, when known, `total`, in bytes;
- `running`: `stage`, one of `reading`, `loading` and `working`, and `done`, the share of the window transcribed, from 0 to 1;
- `finished`: a page of segments;
- `failed`: `error`;
- `cancelled`: nothing more.

Segments SHALL exist only once a job has finished. A job that this API never started, or has forgotten, SHALL be `NotFound`, and so SHALL an omitted `job` when this API has started none.

#### Scenario: Progress while running

- **WHEN** `transcription.status` is called while whisper works through the window
- **THEN** the state is `running`, the stage is `working` and `done` lies between 0 and 1

#### Scenario: Status without a job name

- **WHEN** `transcription.status` is called with no `job` after `t1` and `t2` were started
- **THEN** it reports `t2`

### Requirement: Transcript pages and retention

A finished job's segments SHALL be `{sourceStart, sourceEnd, text}` in the order whisper produced them, the shape MCP `captions_add` takes for captions in source seconds. `sourceStart` and `sourceEnd` SHALL be `sourceTime` seconds of the media: the window's start plus whisper's time, drawn in to the speech the Silero VAD detects as the GUI's segments are, and rounded to the millisecond. Segments with no text, segments wholly in square brackets such as `[BLANK_AUDIO]`, and segments that end at or before their start SHALL be left out, as they are for the GUI. `transcription.status` SHALL return the segments a page at a time: from the index `from` (default 0), as many segments as keep the page's text within 8,000 UTF-8 bytes, and at least one, with `count`, the number of segments in all, and `next`, the index of the first segment not returned, present only when segments remain. A `from` at or past the last segment SHALL return an empty page. The API SHALL keep the segments of the four jobs that ended most recently and forget older ones.

#### Scenario: Paging through a long transcript

- **WHEN** a finished job holds 200 segments of 100 bytes of text each, and `transcription.status` is called with `from` 0 and then with each reply's `next`
- **THEN** the pages hold 80, 80 and 40 segments, together every segment once and in order, and the last page has no `next`

##### Example: Page sizes

| Segments in the job | Text per segment | Segments per page |
| --- | --- | --- |
| 200 | 100 bytes | 80, 80, 40 |
| 3 | 9,000 bytes | 1, 1, 1 |
| 0 | none | one empty page with `count` 0 and no `next` |

#### Scenario: Times are source times

- **WHEN** a job transcribes from `sourceStart` 600, and whisper times a segment from 12.5 s to 15 s into the window, inside one stretch of detected speech from 12 s to 16 s
- **THEN** the segment's `sourceStart` is 612.5 and its `sourceEnd` is 615

#### Scenario: A fifth job forgets the first

- **WHEN** five transcription jobs have ended one after another
- **THEN** `transcription.status` for `t1` is `NotFound`, and `t2` to `t5` still return their segments

### Requirement: Cancelling a transcription

`transcription.cancel` SHALL stop the job it names, or the one started last when `job` is omitted: a fetching job as the requirement "Fetching a missing model" says, and a running job at whisper's next check. The job SHALL then report `cancelled`, with no segments. Reading the sound in, loading the model and voice detection SHALL each run to their end before a cancel takes effect, because none of them can be interrupted. Cancelling a job that has already ended SHALL change nothing and return its status.

#### Scenario: Cancelling a running job

- **WHEN** `transcription.cancel` is called for a running job
- **THEN** its status becomes `cancelled` with no segments, and a new `transcription.start` is accepted

### Requirement: Shutting down with a transcription running

When the API is stopped, by a server's `Stopper::cancel_all` or at the end of an MCP session, a running transcription SHALL be cancelled as `transcription.cancel` does, and `Api::finish` SHALL wait for its thread. The transcriber, and the model it loaded, SHALL be released before the process ends, so that `concat --mcp headless` exits with status 0 after transcribing on a Mac, where a model still loaded at exit makes whisper's GPU teardown abort the process.

#### Scenario: Headless exits after a transcription

- **WHEN** an MCP client transcribes a short recording through `concat --mcp headless` and then closes its input
- **THEN** the process exits with status 0, and its log records no abort

### Requirement: MCP transcription tools

MCP SHALL offer `transcription_models`, which forwards `transcription.models`; `transcription_start`; `transcription_wait`; and `transcription_cancel`, which forwards `transcription.cancel`. `transcription_wait` SHALL poll `transcription.status` for `job`, or for the job started last, until the job has ended or `timeoutSeconds` (default 60, at most 600) have passed, sending progress notifications when the client gave a progress token, and SHALL return the status with the page that starts at `from`. When time runs out it SHALL return the running status with a note to call `transcription_wait` again, and a cancel from the client SHALL stop the wait only, leaving the job running. `transcription_start` SHALL start a job and then wait for it as `transcription_wait` does, for `timeoutSeconds` (default 60, at most 600, and 0 to return at once). The tools SHALL return the API's status objects.

#### Scenario: A short recording in one call

- **WHEN** `transcription_start` is called for a 20-second recording with an installed model
- **THEN** the reply is the finished status with the first page of segments

#### Scenario: A long recording

- **WHEN** the job that `transcription_start` began is still running after 60 seconds
- **THEN** the tool returns the running status with a note to call `transcription_wait`, and the job goes on

### Requirement: Transcription over a window connection

Through a window, a transcription SHALL run in the window's process on a transcriber of the API's own, separate from the one the captions panel uses, so a captions run in the window and an MCP transcription can go on at the same time. A `transcription.start` whose connection drops before its reply SHALL NOT be sent again on the new connection; MCP SHALL report that whether the job started is unknown, and that `transcription_wait` with no job reports the last one started. The other transcription requests SHALL be sent again.

#### Scenario: A dropped connection during a start

- **WHEN** the connection to the window drops while `transcription.start` waits for its reply
- **THEN** MCP does not send it again, and its error points to `transcription_wait` with no job
