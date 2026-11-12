# preview-rendering Specification

## Purpose

Describes how Concat composites preview frames as-is: the desktop monitor pane's per-timeline quality tier and frame size, the `FrameSpec` request handed to the host monitor, proxy use during playback, and the headless `preview.frame` RPC / `preview_frame` MCP tool, which bypasses the monitor's tier.

## Requirements

### Requirement: Monitor quality tier per timeline

The system SHALL keep the monitor pane's quality tier as an index (0 Full, 1 Half, 2 Quarter) keyed by timeline id in window memory only, SHALL return Half (1) for a timeline whose tier has not been chosen, and SHALL clamp a chosen index into 0..=2.

Evidence: concat/src/panes/monitor.rs:122-127, concat/src/panes/monitor.rs:288-295, concat/src/panes/monitor.rs:239-243, concat/src/panes/monitor.rs:455-465

#### Scenario: Unchosen timeline previews at Half

- **WHEN** the active timeline has no entry in the monitor's quality map
- **THEN** `quality_of` returns 1 (Half)

#### Scenario: Tier is remembered per timeline and not saved

- **WHEN** the user picks Quarter on timeline "a" and then switches to timeline "b"
- **THEN** timeline "a" keeps tier 2, timeline "b" reports Half, and the tier is not written to the project document

#### Scenario: Out-of-range index is clamped

- **WHEN** a `QualityChanged` message carries an index below 0 or above 2
- **THEN** the stored tier is clamped to 0 or 2 and a new frame is requested

### Requirement: Quality picker in the preview pane

The system SHALL offer the tier in the preview pane as a Select with options Full, Half, Quarter and details "1:1", "1:2", "1:4", SHALL route its change to `MonitorMsg::QualityChanged`, and SHALL reflect the active timeline's tier back into the picker.

Evidence: concat/ui/workspace/preview-pane.slint:1338-1347, concat/src/lib.rs:1535-1537, concat/src/studio/keyframes.rs:1752

#### Scenario: Picking a tier

- **WHEN** the user picks "Quarter" in the preview pane's quality Select
- **THEN** the window sends `QualityChanged(2)` to the monitor pane

### Requirement: Monitor frame size derives from output size and tier only

The system SHALL size the monitor's composited frame as the active timeline's output size (`video.width` × `video.height`) scaled by 1.0 (Full), 0.5 (Half) or 0.25 (any other tier), each side rounded, floored at 2 and forced even; the pane's on-screen size and display scale factor SHALL NOT take part in this size.

Evidence: concat/src/panes/monitor.rs:297-307, concat/src/panes/monitor.rs:345-346, concat/src/studio/edit.rs:34-37

#### Scenario: 1080p timeline at default tier

- **WHEN** the active timeline outputs 1920×1080 and its tier is unchosen
- **THEN** the monitor requests a 960×540 frame

#### Scenario: Frame is stretched to the stage

- **WHEN** a composited frame arrives
- **THEN** the preview pane draws it at the stage's width and height with `image-fit: contain`

Evidence: concat/ui/workspace/preview-pane.slint:1067-1077

### Requirement: Monitor FrameSpec request

The system SHALL request each monitor frame with a `FrameSpec` holding `time` (timeline seconds at the preview time), `width`/`height` from the tier frame size, `moving` (true while the timeline or the source viewer is playing), `proxy`, the active timeline's `color_space`, its `canvas` colour (straight `[r, g, b, a]`, opaque black unless the project sets another), and `nearest`, true while the playhead is scrubbed (moved to a new place within 250 ms of its last move, while not playing), when the engine MAY return the nearest picture at hand instead of the exact one. At most one main request SHALL be outstanding at a time, with a further request deferred until the current frame returns. When the frame shown is not the exact one and the playhead then rests for 120 ms, the system SHALL ask for the exact frame as a separate refine request, at most one at a time, and show it only if the playhead is still at its time; a scrub's request does not wait for an outstanding refine, and any other request does. The engine SHALL clear the frame to the canvas colour, premultiplied by its alpha, under the bottom layer; when the canvas alpha is below 255 it SHALL resolve the frame to straight alpha and return the alpha of what covers each pixel, and otherwise it SHALL return every pixel opaque. Under a frame whose canvas alpha is below 255 the preview pane SHALL draw a tiled checker image while a picture is on the stage.

Evidence: concat-host/src/preview.rs:31-60, concat/src/panes/monitor.rs:105-110, concat/src/panes/monitor.rs:198-237, concat/src/panes/monitor.rs:324-376, concat/src/panes/monitor.rs:211-212, concat/src/panes/monitor.rs:222-223, concat-host/src/preview.rs:277-294, concat-render/src/plan.rs:769-773, concat-render/src/plan.rs:798-803, concat-render/src/gpu.rs:2604-2628, concat-render/src/gpu.rs:3998-4011, concat-render/src/gpu.rs:4030-4043

#### Scenario: Request while busy

- **WHEN** a frame is requested while the previous request has not returned
- **THEN** the request is marked wanted and issued after the outstanding frame arrives

#### Scenario: A scrub rests on a near picture

- **WHEN** the playhead is dragged across a clip and stops, and the last frame shown was the nearest picture at hand
- **THEN** 120 ms later the exact frame is requested on the refine lane and replaces it, unless the playhead has moved again

#### Scenario: Paused and playing use the same tier size

- **WHEN** playback stops and the playhead rests
- **THEN** the next request uses the same tier frame size as during playback, with `moving` false

#### Scenario: Clear canvas shows the checker

- **WHEN** the active timeline's canvas is `[0, 0, 0, 0]` and a picture covers only part of the frame
- **THEN** the returned frame is transparent where nothing covers it, and the preview pane shows its tiled checker there through the frame

Evidence: concat/src/studio/publish.rs:295, concat/ui/workspace/preview-pane.slint:1055-1065

### Requirement: Proxy use is limited to playback below Full

The system SHALL set `FrameSpec.proxy` only when the `proxies` preference is on AND the timeline or source viewer is playing AND the tier is not Full; the `proxies` preference SHALL default to off. When proxies are on, the system SHALL schedule a proxy only for video media (not placeholders) with more pixels than 1920×1080, sized to a quarter of the long side but not under 960 nor over the original, even-sided.

Evidence: concat/src/panes/monitor.rs:356-363, concat/src/prefs.rs:38-40, concat/src/prefs.rs:86-92, concat/src/studio/bin.rs:27-67, concat-host/src/proxy.rs:27-49

#### Scenario: Default preferences never read proxies

- **WHEN** preferences are at their defaults and the timeline plays at Half
- **THEN** `FrameSpec.proxy` is false and original files are decoded

#### Scenario: Full plays originals

- **WHEN** proxies are on and the tier is Full during playback
- **THEN** `FrameSpec.proxy` is false

### Requirement: Live title echo scales with the monitor tier

The system SHALL, while a title change is in flight, paint titles in memory at the tier frame size computed from the output size, and SHALL scale the reported title blocks and offsets back up to output-size terms by the ratio of tier width to output width.

Evidence: concat/src/studio/monitor.rs:58-89

#### Scenario: Editing a title at Half

- **WHEN** a title is being dragged on a 1920×1080 timeline at Half
- **THEN** the title is painted at 960×540 and its block is reported at 2× those pixel values

### Requirement: Headless preview frame bypasses the monitor tier

The system SHALL composite `preview.frame` (RPC) at the requested `width`×`height`, or at the timeline's output size when either is absent, with `moving: false`, `proxy: false` and `nearest: false` (always the exact frame), titles included, refusing a zero side or any side over 8192 (`MAX_SIDE`); it SHALL write a PNG to `output` when given and otherwise return the PNG inline as base64. The PNG SHALL be eight-bit RGBA: when the active timeline's canvas alpha is below 255 it carries the frame's alpha (the canvas's where nothing covers it), and otherwise every pixel is opaque.

Evidence: concat-api/src/message.rs:262-279, concat-api/src/lib.rs:570-580, concat-api/src/lib.rs:1140-1208, concat-api/src/lib.rs:1646-1656, concat-api/src/lib.rs:1716-1745, concat-core/src/frame.rs:32

#### Scenario: Explicit size

- **WHEN** `preview.frame` is called with width 1920 and height 1080
- **THEN** a 1920×1080 frame is composited from the original files with no tier scaling

#### Scenario: Oversized request

- **WHEN** `preview.frame` asks for width 9000
- **THEN** the request is refused as invalid with "9000×… is over 8192 a side"

### Requirement: MCP preview_frame default size

The system SHALL, when the MCP `preview_frame` tool is called without both `width` and `height` and without `output`, read the project's settings and fit the frame within 1280 pixels on the long side (never scaling up), defaulting to 1920×1080 when settings lack a size, then forward to `preview.frame`; with `output` or with both sizes it SHALL forward them unchanged.

Evidence: concat-mcp/src/tools.rs:29-31, concat-mcp/src/tools.rs:588-599, concat-mcp/src/tools.rs:1393-1442

#### Scenario: 4K timeline via MCP

- **WHEN** an agent calls `preview_frame` with only `path` and `time` on a 3840×2160 timeline
- **THEN** it receives a 1280×720 PNG image

#### Scenario: 720p timeline via MCP

- **WHEN** an agent calls `preview_frame` with only `path` and `time` on a 1280×720 timeline
- **THEN** it receives a 1280×720 PNG (scale capped at 1.0)

## Known Gaps

- The monitor defaults to Half and neither the pane's physical pixel size nor the HiDPI scale factor influences the frame size, so the stretched preview looks soft on large/Retina panes; whether to change the default is an open decision (concat-egy.4.1).
- There is no Auto tier, no automatic refine to full resolution when paused (the refine request added upstream in #472 fetches the exact frame at the same tier size, not a sharper one), and no on-picture badge stating the composited resolution (concat-egy.4.2).
- MCP `preview_frame` cannot reproduce what the window's monitor shows at its tier, so an agent cannot observe the window's preview quality (concat-egy.4.2).
