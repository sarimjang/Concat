---
name: concat-narration
description: Narrate a Concat project in one of the user's own Voicebox voices - speak a script with Voicebox (Qwen3-TTS 0.6B or 1.7B), put the WAV files in the project's audio/ folder and lay them on the timeline through Concat's MCP, all in one command. Use whenever the user asks for narration, a voice-over, 旁白, 配音, 唸稿, 用我的聲音唸, or mentions Voicebox together with a Concat project. Always run scripts/narrate.py; never call Voicebox's API or the Concat MCP tools by hand for this.
---

# Concat narration

Decided with the user on 2026-10-27 (option A): speech generation is not built into Concat. Narration comes from the user's Voicebox app, and this script is the only way it reaches a project. It runs the same steps in the same order every time, so nothing depends on anyone remembering them.

```bash
S=.claude/skills/concat-narration/scripts/narrate.py
python3 $S --list-voices                                  # the voices Voicebox has
python3 $S --project "<project folder>" --voice 平穩說明 --text-file script.txt
python3 $S --project "<project folder>" --voice 平穩說明 --text "第一段。\n\n第二段。" --at 12.5
```

A blank line in the text starts a new clip. Lines inside a paragraph are joined, so a Chinese sentence broken over two lines stays one sentence.

## What one run does

It stops at the first step that fails and says which one failed.

1. The project folder holds `concat.json`.
2. Voicebox answers (`GET /health` at `--voicebox`, default `http://127.0.0.1:17493`).
3. `--voice` names one Voicebox voice: its full name (`我的聲音-平穩說明`), the part after `我的聲音-`, or its id. If it names none, the error lists the voices.
4. The model `qwen-tts-<size>` is already downloaded. The script never downloads a model.
5. Each paragraph is spoken with `POST /generate/stream`, which adds nothing to Voicebox's history and plays nothing. Each WAV is written to `<project>/audio/voicebox-<voice>-<YYYYMMDD-HHMMSS>-<nn>.wav`, the folder where Concat's own voices go. It is written to `.part` first, then renamed, so a run cut short never leaves a file that looks whole.
6. Only after every paragraph is spoken, one MCP session to Concat does this:
   - Opens the project.
   - Adds a lane at the bottom, unless `--track` names one.
   - Imports each WAV and places it right after the one before, starting at `--at` and leaving `--gap` seconds between clips.
   - Saves the project. There is no option to skip this step.
7. Concat is left as it was found:
   - A project the run opened is closed once it is saved, so the window can open it again.
   - If a Concat step fails, a project the run opened is closed without saving, so half a narration never reaches a later save.
   - A project that was already open is saved with everything it holds, and stays open.
   - The window's Automation server outlives the run. A project the run left open and unsaved would stay held by that server, and the window could not open it.
8. Whether the run succeeded or not, the model is unloaded from Voicebox, unless it was loaded before the run or `--keep-loaded` is given.

stdout gets one JSON report with these fields: `ok`, `error`, `voice`, `model`, `files` (path, seconds of speech, seconds taken to generate), `track`, `trackCreated`, `clips` (`clipId`, `mediaId`, `start`, `duration`), `concat` (`wasOpen`, `saved`, `closed`), `modelWasLoaded` and `unloaded`. Progress goes to stderr. The exit code is 0 when every step succeeded, 1 when one failed, and 2 for bad arguments. When it fails, the report still lists what was made, so the caller can remove it.

## Options

| Option | Default | Meaning |
| --- | --- | --- |
| `--model 0.6B\|1.7B` | `0.6B` | The user finds 0.6B sounds better with their cloned voices |
| `--language` | `zh` | Language of the text |
| `--seed N` | none | Gives the same take again |
| `--at S`, `--gap S` | `0`, `0` | Where the first clip starts on the timeline, and the gap between clips |
| `--track ID` | new bottom lane | Places the clips on an existing lane |
| `--audio-only` | off | Writes the WAVs and leaves Concat alone |
| `--keep-loaded` | off | Leaves the model loaded in Voicebox, for several runs in a row |
| `--mcp-mode window\|headless` | `window` | `window` goes through the open Concat window's Automation server. `headless` starts an engine of its own, for tests |
| `--concat-bin` | `/Applications/Concat.app/Contents/MacOS/concat` | The concat program to run |

## Before running

- Voicebox must be open.
- Window mode needs Settings > Automation turned on in the Concat window.
- Concat refuses a project that is open on screen, because the window keeps it. Switch the window to another project first. Otherwise the run fails at `project_open` with Concat's reason, and the WAVs it already made stay in `audio/`.
- Speed, measured on the user's M5 Pro on 2026-10-27 with Voicebox 0.5.0 and bf16 models on the GPU:
  - 0.6B takes 2.2–2.4 s per second of speech; 1.7B takes 2.9 s.
  - The first generation after Voicebox starts takes about 70 s longer; that cost is once per Voicebox start.
  - A minute of narration with 0.6B takes about 2.5 minutes, so run long scripts in the background.

## Known problems

- On 2026-10-27, about 40 minutes after several successful runs, Voicebox 0.5.0 started answering every generation with `HTTP 500 Internal Server Error`. This happened with every voice and both model sizes, even for a request that had just worked. Its health, voice list, and model loading and unloading still worked. Quitting and reopening Voicebox fixed it, and two runs right after the restart passed, the second one after the first had unloaded the model. The cause is unknown because Voicebox keeps no log file. If the script reports `Voicebox failed on POST /generate/stream (HTTP 500)`, ask the user to restart Voicebox.
- `timeline_read` and `project_create` describe their `tracks` as listed top to bottom, but Concat lists them bottom first: index 0 is the lowest lane. The script does not depend on this order; it uses the ids Concat returns.

## Tests

```bash
python3 -m unittest discover -s .claude/skills/concat-narration/tests -v
NARRATE_E2E_BIN=src/target/quick/concat python3 -m unittest discover -s .claude/skills/concat-narration/tests -k RealConcat
NARRATE_E2E_BIN=src/target/quick/concat NARRATE_LIVE_VOICEBOX=http://127.0.0.1:17493 \
  python3 -m unittest discover -s .claude/skills/concat-narration/tests -k LiveVoicebox
```

- The unit tests run the script against a fake Voicebox and a fake Concat (`tests/fake_concat.py`).
- `RealConcat` drives a real `concat --mcp headless` in a scratch HOME, with writes held to a scratch folder.
- `LiveVoicebox` speaks one short sentence with the user's real Voicebox into a scratch project. It checks that Voicebox's history did not grow and that Voicebox ends as loaded or unloaded as it started.
- Window mode has no automated test: it would drive the user's open Concat window.
