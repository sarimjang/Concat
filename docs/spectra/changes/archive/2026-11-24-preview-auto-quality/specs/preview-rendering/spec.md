## RENAMED Requirements

- FROM: `### Requirement: Monitor frame size derives from output size and tier only`
- TO: `### Requirement: Monitor frame size follows manual tier or Auto policy`

## MODIFIED Requirements

### Requirement: Monitor quality tier per timeline

The system SHALL keep the monitor pane's quality tier as an index (0 Full, 1 Half, 2 Quarter, 3 Auto) keyed by timeline id in window memory only, SHALL return Auto (3) for a timeline whose tier has not been chosen, and SHALL clamp a chosen index into 0..=3.

Evidence: concat/src/panes/monitor.rs:122-127, concat/src/panes/monitor.rs:288-295, concat/src/panes/monitor.rs:239-243, concat/src/panes/monitor.rs:455-465

#### Scenario: Unchosen timeline previews at Auto

- **WHEN** the active timeline has no entry in the monitor's quality map
- **THEN** `quality_of` returns 3 (Auto)

#### Scenario: Tier is remembered per timeline and not saved

- **WHEN** the user picks Quarter on timeline "a" and then switches to timeline "b"
- **THEN** timeline "a" keeps tier 2, timeline "b" reports Auto, and the tier is not written to the project document

#### Scenario: Out-of-range index is clamped

- **WHEN** a `QualityChanged` message carries an index below 0 or above 3
- **THEN** the stored tier is clamped to 0 or 3 and a new frame is requested

### Requirement: Quality picker in the preview pane

The system SHALL offer the tier in the preview pane as a Select with options Full, Half, Quarter, Auto and details "1:1", "1:2", "1:4", and an explanation of automatic playback/paused resolution, SHALL route its change to `MonitorMsg::QualityChanged`, and SHALL reflect the active timeline's tier back into the picker.

Evidence: concat/ui/workspace/preview-pane.slint:1338-1347, concat/src/lib.rs:1535-1537, concat/src/studio/keyframes.rs:1752

#### Scenario: Picking a tier

- **WHEN** the user picks "Quarter" in the preview pane's quality Select
- **THEN** the window sends `QualityChanged(2)` to the monitor pane

### Requirement: Monitor frame size derives from output size and tier only

For manual tiers, the system SHALL size the monitor frame as output width and height scaled by 1.0, 0.5 or 0.25, each side rounded, floored at 2 and forced even, independently of viewport geometry. Auto playback and unsettled interaction SHALL use scale min(0.5, physical_viewport_width / output_width, physical_viewport_height / output_height) with the same rounding rules. Physical viewport SHALL mean available preview-well logical dimensions multiplied once by the effective Slint window scale, not the zoomed stage footprint. When multiple Preview panes share the image, the common viewport cap SHALL use the minimum width and height across visible valid wells independently of callback order; hidden or zero-sized panes SHALL NOT suppress another valid pane, and removed pane entries SHALL be discarded. Invalid or zero Auto viewport geometry SHALL defer new rendering until valid geometry arrives. After 300 ms of paused stability, Auto SHALL request Full-sized exact original frames. The 300 ms interval SHALL define the request trigger, not a rendering completion deadline.

Evidence: concat/src/panes/monitor.rs:297-307, concat/src/panes/monitor.rs:345-346, concat/src/studio/edit.rs:34-37

#### Scenario: 1080p timeline at explicit Half

- **WHEN** the active timeline outputs 1920×1080 and Half is explicitly selected
- **THEN** the monitor requests a 960×540 frame

#### Scenario: Frame is stretched to the stage

- **WHEN** a composited frame arrives
- **THEN** the preview pane draws it at the stage's width and height with `image-fit: contain`

Evidence: concat/ui/workspace/preview-pane.slint:1067-1077

#### Scenario: Auto physical viewport sizing

- **WHEN** Auto playback resolves the following valid geometry
- **THEN** the requested size follows the Half cap and viewport fit

##### Example: Auto dimensions

| Output | Logical viewport | Effective scale | Frame |
| --- | --- | --- | --- |
| 1920x1080 | 1280x720 | 1 | 960x540 |
| 1920x1080 | 640x360 | 1 | 640x360 |
| 1920x1080 | 640x360 | 2 | 960x540 |
| 3840x2160 | 960x540 | 2 | 1920x1080 |

#### Scenario: Hidden or invalid viewport

- **WHEN** Auto receives zero or nonfinite viewport geometry
- **THEN** it defers new frames without busy-looping or replacing the image with a minimum-sized placeholder


### Requirement: Monitor FrameSpec request

The system SHALL request each monitor frame with a `FrameSpec` holding `time` (timeline seconds at the preview time), `width`/`height` from the resolved manual or Auto frame size, `moving` (true while the timeline or the source viewer is playing), `proxy`, the active timeline's `color_space`, its `canvas` colour (straight `[r, g, b, a]`, opaque black unless the project sets another), and `nearest`, true while the playhead is scrubbed (moved to a new place within 250 ms of its last move, while not playing), when the engine SHALL be permitted to return the nearest picture at hand instead of the exact one. At most one main request SHALL be outstanding at a time, with a further request deferred until the current frame returns. When the frame shown is not the exact one and the playhead then rests for 120 ms, the system SHALL ask for the exact frame as a separate refine request, at most one at a time, and show it only if the playhead is still at its time; a scrub's request does not wait for an outstanding refine, and any other request does. The engine SHALL clear the frame to the canvas colour, premultiplied by its alpha, under the bottom layer; when the canvas alpha is below 255 it SHALL resolve the frame to straight alpha and return the alpha of what covers each pixel, and otherwise it SHALL return every pixel opaque. Under a frame whose canvas alpha is below 255 the preview pane SHALL draw a tiled checker image while a picture is on the stage.

Evidence: concat-host/src/preview.rs:31-60, concat/src/panes/monitor.rs:105-110, concat/src/panes/monitor.rs:198-237, concat/src/panes/monitor.rs:324-376, concat/src/panes/monitor.rs:211-212, concat/src/panes/monitor.rs:222-223, concat-host/src/preview.rs:277-294, concat-render/src/plan.rs:769-773, concat-render/src/plan.rs:798-803, concat-render/src/gpu.rs:2604-2628, concat-render/src/gpu.rs:3998-4011, concat-render/src/gpu.rs:4030-4043

#### Scenario: Request while busy

- **WHEN** a frame is requested while the previous request has not returned
- **THEN** the request is marked wanted and issued after the outstanding frame arrives

#### Scenario: A scrub rests on a near picture

- **WHEN** the playhead is dragged across a clip and stops, and the last frame shown was the nearest picture at hand
- **THEN** 120 ms later the exact frame is requested on the refine lane and replaces it, unless the playhead has moved again

#### Scenario: Manual paused and playing use the same tier size

- **WHEN** a manual tier is selected, playback stops and the playhead rests
- **THEN** the next request uses the same tier frame size as during playback, with `moving` false

#### Scenario: Clear canvas shows the checker

- **WHEN** the active timeline's canvas is `[0, 0, 0, 0]` and a picture covers only part of the frame
- **THEN** the returned frame is transparent where nothing covers it, and the preview pane shows its tiled checker there through the frame

Evidence: concat/src/studio/publish.rs:295, concat/ui/workspace/preview-pane.slint:1055-1065

Auto SHALL retain a full-exact intent after 300 ms of stable pause even while a worker is busy, dispatching it when the request lane becomes available. A new seek or structural change SHALL restart the stability interval; repeated requests and frame arrivals SHALL NOT. Full exact SHALL satisfy an outstanding temporal refinement without a duplicate lower-resolution request. Timeline and source-viewer pause and natural playback end SHALL trigger this behavior.

GUI request tokens SHALL reject incompatible project, timeline, revision, transient preview, source instance, geometry, policy and transport contexts before GPU composition. Ordinary playback clock advancement SHALL NOT invalidate a same-context advancing-sequence frame. Paused/refine replies SHALL additionally match the current requested time; late lower-resolution work SHALL NOT overwrite a newer full frame. Only matching outstanding tokens SHALL release their lane. Open/close SHALL reset pending lanes and timers.

#### Scenario: Busy pause deadline is retained

- **WHEN** Auto pauses at time 4, the 300 ms stability deadline expires while busy, and the lane becomes available at 400 ms
- **THEN** a Full exact request for time 4 is dispatched afterward rather than lost

#### Scenario: Slow playback still displays frames

- **WHEN** a playback frame requested at time 1.0 returns with a newer sequence while the playhead is at 1.2 in the same context
- **THEN** it remains eligible for display; incompatible-context replies are rejected

#### Scenario: Full frame is not replaced by stale refine

- **WHEN** a lower-resolution refine returns after a Full frame for the current paused target has been displayed
- **THEN** the displayed Full frame is retained


### Requirement: Proxy use is limited to playback below Full

The system SHALL set `FrameSpec.proxy` only when the `proxies` preference is on AND the timeline or source viewer is playing AND the resolved frame is below Full; the `proxies` preference SHALL default to off. When proxies are on, the system SHALL schedule a proxy only for video media (not placeholders) with more pixels than 1920×1080, sized to a quarter of the long side but not under 960 nor over the original, even-sided.

Evidence: concat/src/panes/monitor.rs:356-363, concat/src/prefs.rs:38-40, concat/src/prefs.rs:86-92, concat/src/studio/bin.rs:27-67, concat-host/src/proxy.rs:27-49

#### Scenario: Default preferences never read proxies

- **WHEN** preferences are at their defaults and the timeline plays at Half
- **THEN** `FrameSpec.proxy` is false and original files are decoded

#### Scenario: Full plays originals

- **WHEN** proxies are on and the resolved frame is Full during playback
- **THEN** `FrameSpec.proxy` is false
## ADDED Requirements

### Requirement: Displayed preview quality describes the accepted image

The window SHALL publish actual image dimensions and quality state together only after accepting a successful frame. A pending Full request SHALL NOT label a still-displayed lower-resolution image as Full. Auto SHALL display its mode and actual dimensions, with a waiting/refining state when appropriate. Live-title preview sizing SHALL use the same resolved dimensions. GUI Auto SHALL NOT change snapshot, export or headless preview sizing.

#### Scenario: Waiting for Full

- **WHEN** a 960x540 Auto image is displayed and a 1920x1080 refinement is pending
- **THEN** the status describes 960x540 until the accepted 1920x1080 image is displayed

#### Scenario: Manual and headless independence

- **WHEN** the user explicitly chooses Half or a caller requests a headless preview while GUI Auto is active
- **THEN** the manual tier and headless sizing retain their respective existing rules
