# Concat for AI agents (MCP)

Concat ships an [MCP](https://modelcontextprotocol.io) server inside the app. An agent - Claude Code, Claude Desktop, or any other MCP client - starts it as `concat --mcp` and can then create projects, import media, cut, add titles and captions, keyframe, apply effects, look at frames and export, with the same edit commands the window uses. Nothing extra to install.

## Set it up

Point your client at the Concat binary with the one argument `--mcp`.

| System | Command |
| --- | --- |
| macOS | `/Applications/Concat.app/Contents/MacOS/concat` |
| Windows (installed for you) | `%LOCALAPPDATA%\Programs\Concat\concat.exe` |
| Windows (installed for everyone, or the .msi) | `C:\Program Files\Concat\concat.exe` |
| Linux (.deb, .rpm, Arch) | `/usr/bin/concat` |
| Linux (AppImage) | the `.AppImage` file itself |

**Claude Code:**

```sh
claude mcp add concat -- /Applications/Concat.app/Contents/MacOS/concat --mcp
```

**Claude Desktop** (Settings > Developer > Edit Config, `claude_desktop_config.json`), and most other clients, which take the same shape:

```json
{
  "mcpServers": {
    "concat": {
      "command": "/Applications/Concat.app/Contents/MacOS/concat",
      "args": ["--mcp"]
    }
  }
}
```

On Windows, write the path with doubled backslashes in JSON: `"C:\\Program Files\\Concat\\concat.exe"`.

## How it reaches Concat

`concat --mcp` works one of two ways, and the `concat_version` tool says which (`mcp.mode`):

- **Through the window** (`window`). When Concat is open with **Settings > Automation > Scripts and apps** on, the window writes where its server is, and its token, to `automation.json` in Concat's config folder (readable only by you). The MCP server finds it and goes through the window's server. This is the safer way while you are editing: the agent cannot open the project you have on screen and save over it, and exports take turns with yours.
- **On its own** (`headless`). Otherwise the MCP server runs Concat's engine itself, with no window. Nothing has to be open. Every Concat process locks the project folders it has open (`concat.lock`, let go on close or when the process dies), so a project open in the window is refused here with a note to turn on Automation and use `--mcp window`, and the window refuses a project an agent has open.

Choose explicitly with `--mcp window` (fail rather than run on its own) or `--mcp headless`; the default is `--mcp auto`. To reach a server elsewhere, set `CONCAT_API_ADDRESS` (e.g. `127.0.0.1:7420`) and `CONCAT_API_TOKEN` in the client's `env` for the server.

Either way the agent writes files - projects, exports, frames - only under your home folder. Set `CONCAT_MCP_ROOTS` (a path list, `:`-separated, `;` on Windows) to allow other folders in headless mode.

The agent edits projects of its own; it does not edit the project open in the window while you watch. That ("live mode") is planned in [#337](https://github.com/jub0t/Concat/issues/337).

## What the agent can do

Tools are named for what they do, and their argument schemas are generated from the Concat API's own types, so they carry the same limits and descriptions the engine does.

| Area | Tools |
| --- | --- |
| Projects | `project_list`, `project_create`, `project_open`, `project_save`, `project_close`, `project_set_video` |
| Reading | `timeline_read` (compact: lanes, clips in time order, media, ids), `project_get` (everything), `timeline_map_source` (where moments of a media file play on the timeline), `concat_version` |
| Media | `media_probe`, `media_import` |
| Editing | `clip_add`, `clips_add_sequence`, `clip_trim`, `clips_split`, `clips_move`, `clips_remove`, `clip_update`, `clip_transform`, `clip_speed`, `clip_frame`, `track_add` |
| Picture | `clip_mask`, `clip_stabilize`, `timeline_background` |
| Titles and captions | `title_add`, `title_style_words` (some words in another colour, weight, size...), `title_clear_word_styles`, `captions_add` |
| Keyframes and effects | `keyframe_set`, `keyframe_clear`, `effects_list`, `effect_layer_add`, `effect_key_set` |
| Anything else | `edit_apply` (any edit command, or a batch of them as one undo step), `edit_schema` (one edit command's fields), `edit_undo`, `edit_redo` |
| Templates | `template_list`, `template_instantiate` |
| Export | `export_start`, `export_queue`, `export_status`, `export_list`, `export_wait` (with progress), `export_cancel` |
| Looking | `preview_frame` (the composited frame as an image) |
| Frames for detection | `media_frames` (pictures of a bin video at its own seconds, written as files in `media-source` pixels, a page at a time) |
| Text to redact | `ocr_redaction` (on-device OCR finds keywords on a bin video and merges them into source-time spans, with a report of where to look); `edit_apply` with `addRedactionLayers` writes the spans as masked pixelate layers, one undo step |
| Transcribing | `transcription_models`, `transcription_start` (the speech of a media item as text, timed in its own seconds), `transcription_wait` (with progress; the transcript a page at a time), `transcription_cancel` |
| Jev | `jev_status` (whether Jev is in use, its model and this month's spend; never the key) |
| Markers and chapters | `marker_add` (a chapter or a note at a time on the timeline), `timeline_chapters` (the YouTube chapter text); `edit_apply` with `updateMarker` and `removeMarkers` moves, renames and removes them |
| Chapter overlay | `edit_apply` with `addChapterOverlayClip` (one clip that draws the chapter bar and badge from the markers); `clip_update` with `patch.chapterOverlay` changes its look |
| Mask from a pixel box | `edit_apply` with `setClipMaskRect` (a box in `output-frame`, `clip-picture` or `media-source` pixels or fractions, converted to the clip's mask; on an effect layer, `output-frame`) |
| Redacting a region | `effect_layer_add` (for example `concat.pixelate`) and `edit_apply` with `setClipMaskRect` (an `output-frame` pixel box) on the layer: the layer treats only the box its mask names |

`edit_apply` lists every edit command by its `op` with a one-sentence summary, and leaves the commands' fields out of the tool list to keep it small in an agent's context. `edit_schema` with `{"op": "<name>"}` returns that command's whole JSON Schema: every field with its type, range and the API's full description, and each type it uses under `$defs`. Look a command up before its first use. A call made the old way still works: `edit_apply` accepts and refuses exactly the calls it did before. When it cannot read a command (a field missing, misnamed or of the wrong type), the refusal keeps the reader's sentence and adds which command to look up, for example `invalid arguments: missing field \`speed\`; call edit_schema {"op":"setClipSpeed"} for its fields`; inside a batch it names the command that failed. `edit_schema` answers an `op` it does not know with the list of every one.

Edits that change how long a clip is (`clip_trim`, `clip_speed`) and `clips_remove` take `ripple: true` to move the rest of the lane with it, as the magnetic timeline does. On the main lane (the lowest lane with video or a still) the other lanes follow while the timeline's linkage is on (`timeline_linkage`); after a speed change, a clip on another lane that lies wholly over the retimed clip, such as a caption on its words, is remapped with that footage rather than deleted. Edits stay in memory until `project_save`, as in the window. Times are seconds; a keyframe's position is a fraction of its clip (0 to 1); sizes and offsets are fractions of the frame.

### Exporting

- **Which timeline.** `export_start` renders the timeline `timelineId` names, or the active one; the active timeline stays as it is.
- **Queueing.** By default (`queue: true`) an export sent while another runs waits its turn instead of being refused as busy, and exports run one at a time in the order sent. `export_queue` sends several exports of one project at once - one timeline an episode, say: all are checked first, one that fails refuses the lot (its error names it as `jobs[i]`), and they run one after another. A failed or cancelled job does not stop the ones after it. `export_list` shows every job, queued and running ones first; `export_wait` treats a queued job as not ended yet.
- **Releasing the project.** By default (`release: true`) the project is released once the export is accepted, so you can open it in the Concat window while it renders; the job renders from its own copy. The reply's `released` says whether it was, and `reason` why not: `unsaved` (save first - nothing is saved for the agent) or `analysis-cache` (a cutout or stabilized clip, whose analysis the window would otherwise write at the same time). Once released, the agent opens the project again before editing it or exporting it again - hence `export_queue` for a series.
- **Cancelling.** `export_cancel` stops the one job it names: a queued one at once, a running one at its next frame. It no longer stops an export you started in the window, and the window's Cancel no longer stops the agent's.
- **Sharing the exporter with the window.** While an agent's exports wait in line, an export or a media consolidation you start in the window is refused as busy, so the order stays fixed; ask the agent to cancel its jobs if yours should go first. Closing the window while exports run or wait asks first how many would stop. On a Mac, quitting with ⌘Q or from the Dock does not ask.
- **Older windows.** `concat_version` lists `export-queue` on a build that does all this. Through an older window, a plain `export_start` still exports the active timeline (not queued, not released, and the reply says so); `timelineId`, `queue`, `release`, `export_queue` and `export_list` are refused with a message to update Concat rather than ignored.

### Source seconds

A transcript or an SRT times what was said in seconds of the media file itself. Once the footage is cut and retimed, that is no longer where it plays on the timeline; these tools find out where it does, through the engine's own time map, speed curves included. They take each clip's timing to the microsecond, while the export puts a clip's start, length and in-point on the frame grid, so for a clip placed off that grid the frame the export shows can differ from the time given.

- **Finding a moment.** `timeline_map_source` takes a media item (`mediaId`, from the bin) and up to 10000 `sourceTimes`, seconds into that file. For each it lists every clip that plays it on the timeline `timelineId` names, or the active one, as `{clipId, trackId, timelineTime, clipStart, clipEnd, hidden}`: earliest first and, at the same time, the lane drawn on top first. `timelineTime`, `clipStart` and `clipEnd` are timeline seconds. Footage used twice has two hits; a moment that was cut out has none. `hidden` means that lane's picture is switched off; its sound still plays. Video and audio clips count, including a clip showing an enhanced copy of the item; titles, images and a reversed copy do not. Nothing changes.
- **Captions by source seconds.** Give `captions_add` a `mediaId` and time each entry with `sourceStart` and `sourceEnd` instead of `start` and `end`; the two kinds of entry can be mixed in one call. A caption starts at the first place its `sourceStart` plays on a lane that is not hidden (or the first place at all, when every one is hidden), ends where its `sourceEnd` plays in that same clip - at the clip's end when the clip is cut sooner, so a sentence running across a split ends at the split - and lasts at least 0.2 s. It goes on the active timeline. If `mediaId` is not in the bin, nothing is added and the error names it; if any entry's `sourceStart` plays nowhere, nothing is added and the error names the entry (`caption i`) and the time.
- **Strict entries.** An entry carries exactly one pair - `start` and `end`, or `sourceStart` and `sourceEnd` - and its `text`, and no other key: an unknown key such as `sourceTime` is refused rather than ignored. A key whose value is `null` counts as left out, `mediaId` included. `mediaId` is needed when an entry uses source seconds, and refused when none does.
- **Older windows.** `concat_version` lists `source-time` on a build that maps source times. Through an older window, `timeline_map_source`, and `captions_add` with any entry in source seconds, are refused with a message to update Concat (for captions, or to give timeline seconds instead); captions in timeline seconds work as before.

### Transcribing

`transcription_start` turns the speech of a media item into text timed in seconds of the media file - the source seconds above - so an agent can read what a recording says, and when. Concat transcribes on your computer with whisper, as the captions panel does.

- **Starting and waiting.** `transcription_start` takes the project (`path`) and a media item (`mediaId`), and optionally `sourceStart` and `duration` (seconds of the file; all of it by default), `audioStream` (which of its audio tracks), `model` and `language`. It waits up to `timeoutSeconds` (60 by default, 600 at most, 0 not at all), so a short recording comes back in one call; a longer one comes back `running` with a note, and `transcription_wait` waits on, with progress when the client asks for it. Stopping a wait leaves the transcription running. One transcription runs at a time: another start is refused as busy until it ends. Without `job`, `transcription_wait` and `transcription_cancel` mean the one started last.
- **Status.** A job is `fetching` (downloading its model: `received` of `total` bytes), `running` (`stage` is `reading`, `loading` or `working`, and `done` goes from 0 to 1), `finished`, `failed` (with `error`) or `cancelled`.
- **Models.** `transcription_models` lists the models, their size and whether each is installed. Without `model`, a start uses `large-v3-turbo-q8_0`, about 874 MB: best on a Mac's GPU, very slow on a CPU alone. A model that is not installed is downloaded first. Through the window it downloads as one started in **Settings** does - the model's row shows the progress, and "Model ready" appears when it is done - and a download of it already under way there is joined. In `headless` mode the job downloads it itself. A model whose id ends in `.en` hears only English.
- **Language.** Without `language`, or with `auto`, whisper works out the language once, from the start of what it hears, and keeps it; give a code such as `zh` or `en` when the recording does not start in the language it mostly speaks. The text is whisper's own, with no conversion between Simplified and Traditional Chinese.
- **Reading the transcript.** A finished job carries a page of segments `{sourceStart, sourceEnd, text}`, in order: at most 100 segments and 4,000 UTF-8 bytes of text, and at least one. `count` is the number of segments in all, and `next` is where the next page begins; call `transcription_wait` with the `job` and `from` set to `next` until a page comes back without `next`. The transcripts of the last four jobs to end are kept.
- **Into captions.** The segments have the shape `captions_add` takes for captions in source seconds: pass them with the same `mediaId`, and each caption lands where its speech plays on the timeline, however the footage was cut and retimed. If the start of any segment was cut out, `captions_add` adds nothing and names it; ask `timeline_map_source` where the segments play first, and leave out those that play nowhere.
- **Cancelling.** `transcription_cancel` stops a download the job started (what was downloaded is kept for next time; a download started in Settings goes on), or a running transcription at whisper's next check. Reading the sound in, loading the model and finding the speech cannot be interrupted, so the job may take a moment to report `cancelled`. Ending a `headless` session cancels a running transcription too.
- **Who can transcribe.** `concat_version` lists `transcription` on a Concat that does: the Concat app, through its window or as `concat --mcp headless`. Through an older window the four tools are refused with a message to update Concat, and no transcription request is sent; the standalone `concat-mcp` program, built without whisper, refuses them with a pointer to `concat --mcp headless`. If the connection to the window drops while a start is on its way, the start is not sent again; `transcription_wait` without `job` shows whether it began.

### Jev

Jev is TypeSafe's classification model, called with the person's own API key. Tools that embed it use it for one step and work as they did without it whenever it is off. `jev_status` says whether it is on:

- **State.** `state` is `enabled`, or `disabled` with a `reason`: `no_key` (no key where this Concat looks), `key_unreadable` (the saved keys file is damaged), `budget_exceeded` (this month's budget is spent) or `budget_unknown` (this month's usage file cannot be read). `enabled` means a request would be sent; the connection is not tested.
- **Where the key comes from.** `keySource` is `saved` through the window, which reads the key saved in Concat, and `environment` in `headless` mode and the standalone `concat-mcp`, which read only the `CONCAT_JEV_API_KEY` of their own process and never the saved one.
- **Model and spend.** `model` is the model a request names (`jev-1.14.0`). `usage` is this month's `inputTokens`, their estimated cost `usd`, and the monthly `budgetUsd`; it is left out when the usage file cannot be read.
- **What it never does.** The reply never carries the key. Asking sends nothing to TypeSafe and writes no file. Through an older window the tool is refused with a message to update Concat, and nothing is sent.
- **Searching effects.** `effects_list` with `query` searches the library by what an effect does, in any language (`馬賽克` finds Pixelate). Jev is asked only when the query is not all ASCII or the plain substring search finds fewer than 3 packages, over the packages of the `kind`'s library tab (every tab without `kind`; never `concat.adjust`). The reply is `{packages, jev}`: Jev's picks first (those it ranks above `no_match`, at most 5), then every package whose name or description holds the query. `jev` is `{state: "ranked", model, judgement: {decision, jevConfidence, jevBand}}`, where `decision` is the winning package id or `no_match`; a Chinese query is always `review`, since the substring rule cannot read it. Otherwise `jev` is `{state: "fallback", reason}` and `packages` holds the substring matches alone: `reason` is `no_key`, `timeout`, `offline`, `busy` (four searches are already asking), `enough_matches` (not asked) and the like, never an error. A search gives up on Jev after about 3 seconds, and holds up no other call meanwhile. An older window ignores `query` and returns the plain list.

### Markers and chapters

A marker is a point on a timeline, in timeline seconds: `kind` `chapter` where a chapter begins, or `note`. Chapters live in the project, so they stay right as the video is cut.

- **Adding and changing.** `marker_add` takes `time`, `label` and optionally `kind` (`chapter` by default) and `timelineId` (the active timeline by default), and returns the marker's id as `createdId`. `edit_apply` with `{"op": "updateMarker", "markerId", "time"?, "label"?, "kind"?}` moves, renames or re-kinds one, and `{"op": "removeMarkers", "markerIds": [...]}` removes some. Each is one undo step. `timeline_read` lists the active timeline's markers in time order under `timeline.markers`, and leaves the key out when there are none.
- **Following the cut.** While the timeline's linkage is on, markers move with ripples on the main lane as clips on the other lanes do: after a ripple delete, a marker after the cut moves back and one inside what was deleted lands on the cut (it is never deleted); after an insertion, a marker at or after it moves along; after a speed change, a marker over the retimed clip moves with its footage. A ripple on another lane, an edit without `ripple`, `clips_move`, or linkage off moves no marker.
- **Chapter text.** `timeline_chapters` returns `text`, one `M:SS title` line per chapter marker in time order (`H:MM:SS` from an hour), each on the whole second at or before its marker, and `chapters`, each `{markerId, time, stamp, label}`. Notes are left out. YouTube reads chapters only when the first starts at 0:00, so a timeline whose first chapter is later, or that has none, is refused with a message saying so; add a chapter at 0 s or move the first one there. YouTube also wants at least three chapters of 10 s or more, which is not checked. It changes nothing and writes no file: save `text` where it is wanted. No export writes chapters.
- **Older windows.** Through a Concat window that predates markers, the tools are refused as unknown.

### Chapter overlay

A chapter overlay is one clip, kind `chapterOverlay`, that draws the timeline's chapter markers as a bar along the bottom of the frame and a `N / total` badge at the top right. It is worked out from the markers each time the timeline is drawn, in the preview and the export alike, so after a cut or a marker edit there is nothing to regenerate.

- **Adding it.** `edit_apply` with `{"op": "addChapterOverlayClip"}` lays one from 0 s to the end of the other clips (5 s on an empty timeline), on the first lane free above the picture, and returns its id as `createdId`. `trackId`, `start`, `duration`, `name` (`"Chapters"` by default) and `style` are optional. It is moved, trimmed, split and removed like any clip.
- **What it draws.** The chapters are the chapter markers in time order (notes are left out); each runs to the next, and the last to the end of the other clips or of the overlay, whichever is first. Each segment's width is its chapter's share of that time and shows the chapter's label. Chapters already played are filled, the current one is lit and fills from the left as it plays, and a frame exactly on a marker is the chapter it starts. Before the first chapter, past the end of the other clips, or with no chapter markers, it draws nothing.
- **Its look.** `clip_update` with `patch.chapterOverlay` replaces the whole style; a field left out takes its default: `barColor` `#00000099`, `currentColor` `#ffffff40`, `fillColor` `#3b82f6`, `textColor` `#ffffff`, `badgeColor` `#000000a6`, `height` 0.05 of the frame (0.02-0.2), `badge` true, `badgePrefix` `""`. The badge reads `badgePrefix` + the chapter's number, padded with zeros to the total's digits, + ` / ` + the total: `"法則 "` gives `法則 01 / 10`, `"Chapter "` gives `Chapter 3 / 8`.
- **After a ripple.** The overlay does not shrink with the cut. Past the end of the other clips it draws nothing and adds no frames to an export, but the timeline still reads as long as the overlay; trim it to the footage to keep the two the same.
- **Older builds.** A Concat that predates the kind (0.2.9 among them) drops the overlay clip when it opens the project and loses it at its next save; the markers and every other clip are kept.

### Mask from a pixel box

A mask's own numbers (`clip_mask`) are fractions of the clip's picture as it is fitted into the frame, before its scale, position and turn, so a box found on the output frame or on the media is somewhere else in those terms whenever the picture has bars, a crop, a flip or a placement. `edit_apply` with `setClipMaskRect` takes the box as it was found and does the conversion.

- **The command.** `{"op": "setClipMaskRect", "clipId", "rect": {"x0", "y0", "x1", "y1"}, "space", "unit", "atTime"?, "shape"?, "invert"?}` replaces the clip's mask with one that keeps the box (`invert: true` keeps the outside). `shape` is `rectangle` by default, or `circle`, `heart` or `star` fitted to the box. Roundness and feather start at 0. It is one undo step, and the document stores an ordinary mask.
- **Spaces and units.** `space` is `output-frame` (the timeline's frame, origin top-left), `clip-picture` (the clip's fitted picture before its placement, origin its centre) or `media-source` (the media file as shot, before crop and flips, origin top-left); y is down in all three. `unit` is `px` (pixels of that space: the timeline's size, the fitted picture's, or the media's probed size) or `fraction` (of the space's width for x and height for y). A box in the mask's own units is the mask itself: use `clip_mask`.
- **Keyed placement.** An `output-frame` box depends on the clip's scale, position and turn. When any of those has keyframes, give `atTime`, the timeline second the box was seen at; the box is converted with the placement at that moment, and the mask then moves with the clip at other times. Without `atTime` such a clip is refused. `clip-picture` and `media-source` boxes do not depend on the placement. An effect layer's placement is never read (see Layer mask).
- **Refused.** A clip that is not a video, a still or an effect layer (titles, shapes, transitions, chapter overlays, sound layers, sound), a `media-source` box on an effect layer, media of unknown size, an empty box, `linear` or `mirror`, keyframes on the mask's position, size or turn, a `media-source` box on a stabilized clip, an `output-frame` box on a clip stretched unequally and turned off a right angle, a box wholly off its space's picture, and a box that lands outside what a mask can hold. The refusal says which, and nothing changes.
- **Off the picture.** A box that does not overlap its space's picture at all would mask the whole clip away, so it is refused, and the refusal gives that picture's size and its x and y range in the box's unit. The picture is the output frame for `output-frame`, the fitted picture for `clip-picture` and the media as shot for `media-source`. A box that only touches an edge counts as off it. A box partly off the picture is kept, so a box against the frame's edge works.
- **Smallest box.** A mask is at least 0.01 of the fitted picture's shorter side across, about 10.8 px for a picture filling a 1080p frame (more in frame pixels when the clip is scaled up). A smaller box is refused with the rest that land outside what a mask can hold; grow a small detection box to that size before sending it.
- **`clip_mask` is unchanged.** Called with only a `shape`, it still fills every other field with the circle's defaults (a rectangle comes out 0.66 by 0.66 of the picture's shorter side, not 0.8 by 0.5).

### Layer mask

An effect layer (`effect_layer_add`) treats everything beneath it, the whole frame. Give it a mask and it treats only the part of the frame the mask keeps, so one pixelate layer with a box redacts one region for as long as the layer lasts, with no copy of the footage.

- **A pixel box.** `edit_apply` with `{"op": "setClipMaskRect", "clipId": <the layer>, "rect": {"x0", "y0", "x1", "y1"}, "space": "output-frame", "unit": "px"}` sets the layer's mask to that box of the output frame, so a box a detector found on a `preview_frame` of the timeline's size goes in as it came out. `unit: "fraction"` takes fractions of the frame's width and height. `clip-picture` is the same frame with its origin at the centre. `media-source` is refused, since a layer has no media. The layer's scale, position and turn are not read, so `atTime` is never needed. Off-frame boxes, keyed mask numbers and boxes a mask cannot hold are refused as on any clip, and it is one undo step.
- **Where the mask is.** A layer has no picture of its own, so its mask is laid on the output frame: `x` and `y` are the centre's offset from the frame's centre as fractions of the frame's width and height, and `width` and `height` are fractions of the frame's shorter side. The layer's scale, position and turn do not move it. `setClipMaskRect` does this conversion; written by hand with `clip_mask` (or `clip_update` with `patch.mask`), an `output-frame` pixel box `(x0, y0)-(x1, y1)` on a W×H timeline is the mask `{"shape": "rectangle", "x": ((x0+x1)/2 - W/2)/W, "y": ((y0+y1)/2 - H/2)/H, "width": (x1-x0)/min(W,H), "height": (y1-y0)/min(W,H)}`. On 1920×1080, the box (860, 440)-(1060, 640) is `x` 0, `y` 0, `width` and `height` 200/1080.
- **Three states.** No mask (`"mask": null`): the whole frame, as before. A mask: only inside it. A mask wholly off the frame, such as `{"shape": "rectangle", "x": 2, "y": 2, "width": 0.01, "height": 0.01}`: no pixel at all, the frame as it is without the layer. Use the last for a stretch with nothing to redact, or key `maskX` to 2 to switch a moving box off for a while.
- **Invert and feather.** `invert: true` treats the outside of the shape and leaves the inside alone. `feather` softens the edge: across it the treated and the untreated frame are blended.
- **Moving the box.** Keys on the mask's numbers (`keyframe_set` with `maskX`, `maskY`, `maskWidth`, `maskHeight`...) move it over the layer's span, as on any clip.
- **A sound layer has no mask.** `setClipMaskRect` refuses it.

### Frames for detection

`preview_frame` gives one composited frame of the timeline. To read a whole episode for text or faces to redact, `media_frames` takes pictures of the footage itself, at the media's own seconds, and writes them as files.

- **The call.** `{"path", "mediaId", "every": 2}` takes a frame every 2 seconds from `start` (0) up to, not including, `end` (the media's end); `{"times": [12.5, 80]}` takes those moments instead, in that order (at most 10,000). Times are source seconds, the same as `timeline_map_source` and transcription use; `timeline_map_source` says where a moment plays on the timeline.
- **The reply.** `frames` lists `{sourceTime, frameTime, path}` per frame: `frameTime` is the timestamp of the picture on screen at `sourceTime` (at or just before it). Also `media` and `frame` (`{width, height}`), `scale`, `total`, `from`, `next`, `nextTime`, `decoded` and `reused`.
- **Pages.** One call returns at most 100 frames (`limit`, 1 to 100). Call again with `from` set to the reply's `next` until a reply has no `next`; the pages never repeat or skip a frame. A whole 2.8-hour episode every 2 seconds is 5,040 frames, 51 calls.
- **Pixels.** Without `size`, a frame is the media's own size and its pixels are `media-source` px: a box found on it goes to `edit_apply` with `{"op": "setClipMaskRect", "clipId": <a clip of that media>, "rect": <the box>, "space": "media-source", "unit": "px"}` as it is. With `size` (the longer side, never more than the media's), divide x by `scale` and y by `frame.height / media.height` first. An effect layer refuses `media-source` boxes; for a pixelate layer give the box in `output-frame` pixels, which are the same as `media-source` pixels only when the clip fills the frame unscaled at the media's size.
- **Format.** `jpeg` (the default, best quality) or `png` (8-bit RGBA, the decoded pixels exactly, about four times the bytes of the JPEG).
- **Where the files go.** Into the project folder's `cache/frames/`, by media file (its path, size and modification time) and by size, format and the item's color range when one is set over the file's tag (`setMediaColorRange`): a changed range decodes again. The same call again finds its files there and decodes nothing (`decoded` 0, `reused` all). Frames of media no longer in the bin, or of a file that has changed, are removed by the next `media_frames` call, except while some bin item's file cannot be read (a drive unplugged), when nothing is removed; the window's Clear cache removes them all. The project itself, its undo history and its unsaved state are not touched.
- **Refused.** A project that is not open, an id not in the bin, audio, a still image, both or neither of `every` and `times`, an `every` of 0 or less, an empty list or one over 10,000, a series over 1,000,000 frames, a time below 0 or at or past the media's end, `start` not before `end`, an `end` past the media's end, a `size` of 0 or above the media's longer side, a `format` other than `jpeg` and `png`, a `limit` of 0 or over 100, a project folder outside where the server writes, and a `cache/frames` (or `cache`) that is a link to another folder, which is never written into or swept; replace the link with a folder. A file that cannot be read is named by its `mediaId` and path. Through an older Concat window, one whose `concat_version` does not list `media-frames`, the call is refused before anything is sent, with a message to update Concat.
- **Waiting.** A page is decoded while the call waits, and other calls to the same Concat wait behind it; the window itself stays responsive.

### Text to redact

`ocr_redaction` reads a bin video on this computer (PaddlePaddle's PP-OCRv5 mobile models through ONNX Runtime on the CPU) and finds where keywords are on screen. No picture, frame or text leaves the machine; the one network use is the first download of the models, 21.5 MB, into the Concat data folder's `ocr-models/`, each file checked against its SHA-256.

- **Rules are data.** `rules` is a list of `{id, keywords, minScore?, region?, anchors?, hold?}`. `keywords` are spellings of one keyword, two characters or more. The model often reads Traditional Chinese as Simplified, so list both: `["已釘選", "已钉选"]`; spellings of one length are merged character by character, so `已钉選` matches too. A box matches when the keyword's score in it reaches `minScore` (0.05; scores are 0 to 1, read from the recognizer's own probabilities rather than its best guess at the text). `region` says what a match covers: `left`, `top`, `right`, `bottom`, each `media-source` px added to the matched text box's edge (negative is left or up), or `"frame"` for the frame's edge; the text box itself when absent. For example `{"left": -140, "top": -80, "right": 330, "bottom": 640}` from a sidebar heading covers the list under it.
- **More anchors.** A heading can scroll off or be covered while what it heads stays. `anchors` lists other texts of the same private area, each `{keywords, minScore?, region?, opens?}` with the region that reaches the same area from that text: a sidebar's top button and its footer as well as its heading. The rule's span goes on while any anchor is seen; matches of one rule on one sample that overlap by `iou` are one area. `opens: false` makes an anchor only keep a span going, never start one: a chat window's search box keeps a shared-screen span while the chat covers the share banner, without blurring the screen whenever the chat is open.
- **Keeping a span without a match.** With no anchor seen, a span is kept while three or more text boxes of its last match still stand where they were (`persisted`: the list under a heading covered by another window), then while some text is inside its last region for up to `hold` seconds after the last match (and back before the first), 0 to 600, 30 when absent (`held`: a moment when every anchor is misread or a window passes over). The default is not 0 because a redaction that ends a little late shows nothing, while one that ends early shows the private text.
- **The call.** `{"path", "mediaId", "rules"}` starts a job over the whole video, or `start` to `end` (source seconds), a sample every `every` seconds (0.5). It waits up to `timeoutSeconds` (60; 600 at most) and returns the job's status; call again with `{"job"}` to keep waiting, `{"job", "cancel": true}` to stop. One job runs at a time. The project is not changed.
- **Spans.** Matches of one rule join a span while their region overlaps the span's last one by `iou` (0.3) and they are at most `bridge` seconds apart (2); a box that moves further starts a new span. Each span runs from the sample before its first match to the sample after its last, so neighbouring spans overlap and no moment between two samples is left uncovered. A finished job lists `spans` (`id`, `rule`, `sourceStart`, `sourceEnd`, `rect` in `media-source` px, `hits`, `samples`, `minScore`, `meanScore`, `bridged`, and `held` and `persisted` when it was kept without a match), 200 a page: pass `next` as `from`.
- **The report.** `report.review` lists, by time, where a person or an agent should look: `anchorLost` (a span went on while anchors it had matched were gone, named in `missing`: a heading scrolled off or covered, one anchor handing over to another), `persisted` and `held` (the stretches above, kept with no match), `textRemains` (before or after a span, no anchor but text still inside its last region, followed from `at` to `to` while it stays, up to 600 s: where a redaction may have ended too soon), `nearMiss` (a box scoring 0.01 to `minScore`), `bridged` (samples a span was joined across without a match), `lowScore`, `neverMatched` and `decodeFailed`. Also `every`, `samples`, `edgeUncertainty` (a span's ends are known to one sample either way, already added to every span), `recognized` and `reused` (text boxes read, and those carried over unchanged from the sample before), and each rule's `hits` and `spans`. At most 1,000 entries; `reviewTruncated` says when there were more.
- **Writing.** `edit_apply` with `{"op": "addRedactionLayers", "mediaId", "spans": <the spans, edited or not>, "effectId"?: "concat.pixelate", "params"?: {"size": 32}, "name"?}` adds, for each span and each clip of the active timeline that plays that media on a visible lane, one effect layer over the time the clip shows the span (found through the same map as `timeline_map_source`, so a cut or a speed change is followed), its mask the span's box carried through that clip's crop, flip and placement onto the output frame. The layers go on new lanes at the top. The whole write is one undo step. Refused, changing nothing: no spans, a media id not in the bin, a bad time or box, an empty `effectId`, and a span reaching a clip whose placement is keyed or that is stabilized (clear those first, or mask by hand with `setClipMaskRect` and `atTime`).
- **Older windows.** Through a Concat window whose `concat_version` does not list `ocr-redaction`, the tool is refused before anything is sent, with a message to update Concat.

## Protocol

MCP over stdio, newline-delimited JSON-RPC 2.0. Both protocol eras are served: the `initialize` handshake (2025-11-25, 2025-06-18, 2025-03-26, 2024-11-05) and the per-request `_meta` of 2026-07-28 with `server/discover`. `ping`, `tools/list`, `tools/call`, progress notifications for `export_wait`, `transcription_start` and `transcription_wait`, and `notifications/cancelled` are supported. Standard output carries only protocol; the server logs to standard error.

For scripts that do not speak MCP, the same API is served as JSON-RPC lines on a socket from Settings > Automation; see [the developer docs](https://concat.standalones.org/docs).
