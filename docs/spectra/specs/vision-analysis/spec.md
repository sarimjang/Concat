# vision-analysis Specification

## Purpose

As-is baseline of `concat-vision` and its host drivers: cutout segmentation masks (models, ONNX runtime, mask cache, blank-mask semantics, how a mask cuts a frame), smart-brush regions, and camera stabilization tracking. Describes current code behaviour only; evidence paths are relative to `src/crates/`.

## Requirements

### Requirement: Mask representation

The system SHALL represent a mask as an 8-bit single-channel picture of probabilities, 0 background and 255 subject, covering the whole source picture as shot, addressed in source fractions with `(0, 0)` the top-left and `(1, 1)` the bottom-right; sampling SHALL be bilinear, return 0..1, and clamp outside positions to the edge. A mask SHALL be blank when every value is below 10.

Evidence: concat-vision/src/lib.rs:39-45, concat-vision/src/mask.rs:10-19, concat-vision/src/mask.rs:64-66, concat-vision/src/mask.rs:106-120

#### Scenario: Faint mask is blank

- **WHEN** a mask's largest value is 9
- **THEN** `is_blank()` returns true

---
### Requirement: Mask cache layout

The system SHALL store masks under `<project>/cache/masks/<media-key>-<subject>/`, one complete grayscale PNG per instant named `<millis:09>.png`, plus `model`; smart regions SHALL remain under `strokes/<stroke-key>/`. The directory SHALL also contain a persistent `.analysis.lock`; writer-unique `.part-<pid>-<counter>` files SHALL exist only during or after interrupted publication, and readers and missing-time scans SHALL ignore them. Model changes and clearing SHALL occur only while holding the store's analysis lease. Recording another model SHALL clear formal masks before publishing the new model marker.

#### Scenario: Partial files are not masks

- **WHEN** the directory contains `000001000.png.part-42-7` but no `000001000.png`
- **THEN** 1000 ms is missing and mask lookup returns none

#### Scenario: Model changes under contention

- **WHEN** two writers want different models for one store
- **THEN** model selection, clear and new publications are serialized under one lease, so formal masks belong to one recorded model

---
### Requirement: Mask lookup by source time

The system SHALL answer a request for source time `s` with the analysed instant nearest `s` only when it is within 250 ms (`REACH_MS = 2500 / MASK_RATE`); otherwise there is no mask for that instant. A store holding exactly one mask SHALL answer with it for every instant.

Evidence: concat-vision/src/store.rs:26-29, concat-vision/src/store.rs:153-171

#### Scenario: Gap in cache

- **WHEN** the store has masks at 1000 ms and 2000 ms and source second 1.5 is asked for
- **THEN** no mask is returned

#### Scenario: Still image

- **WHEN** the store holds a single mask at 0 ms and source second 42 is asked for
- **THEN** that mask is returned

---
### Requirement: Blank mask semantics

The system SHALL resolve the mask to cut with at a source time as: none when no mask is within reach; none when the cutout is not corrected (not `Custom` with strokes) and the model's mask is blank; otherwise the model's mask with the cutout's strokes painted on in order (custom mode), softened by box blurs of radius `feather × mask width`. A resolved `None` SHALL leave the frame whole (shown as shot), in export and preview alike.

Evidence: concat-vision/src/store.rs:180-241, concat-export/src/resolve.rs:63-74, concat-export/src/lib.rs:1833-1841, concat-export/src/lib.rs:2829-2838

#### Scenario: Model found nothing

- **WHEN** an automatic cutout's mask at the instant is blank
- **THEN** the clip's frame at that instant is drawn whole, not transparent

#### Scenario: Not analysed yet

- **WHEN** the instant has no mask within reach
- **THEN** the clip's frame is drawn whole

---
### Requirement: Cutting a frame with a mask

The system SHALL apply a mask by multiplying each pixel's straight alpha by the mask sampled at that pixel's source fraction, mapping frame fractions back through flips then crop (`Mapping::source_of`); colour is left unchanged. Work SHALL be split across up to 8 threads for frames of at least 400,000 pixels. A cutout job SHALL exist only for a clip with a cutout and a non-empty mask directory, and its mapping SHALL include the clip's crop and flips only when the decoder already applied them. In export and preview the cut SHALL be applied to the decoded frame, keyed by the layer's source time, before the layer is planned and before its effects run.

Evidence: concat-vision/src/apply.rs:15-43, concat-vision/src/apply.rs:70-110, concat-export/src/resolve.rs:31-74, concat-export/src/resolve.rs:453-455, concat-export/src/lib.rs:1901-1910

#### Scenario: Flipped clip

- **WHEN** a clip is flipped horizontally in the decoder and the mask keeps the source's left half
- **THEN** the right half of the decoded frame keeps its alpha and the left half becomes transparent

---
### Requirement: Analysis grid

The system SHALL analyse footage at `MASK_RATE = 10` masks per second of source, on a 100 ms grid; the missing instants for a source range SHALL be every grid instant from `floor(from)` to `ceil(to)` that has no mask file. A still image SHALL be analysed as one mask at 0 ms.

Evidence: concat-vision/src/lib.rs:77-80, concat-vision/src/store.rs:243-260, concat-host/src/cutout.rs:274-310

#### Scenario: One second of footage

- **WHEN** a clip shows source 0.0–1.0 s and nothing is cached
- **THEN** 11 instants (0, 100, …, 1000 ms) are reported missing

---
### Requirement: Analysis requests and source ranges

The system SHALL derive one analysis request per (media, subject) pair from the active timeline's visual clips that have a cutout, each covering the source ranges `source_start .. source_start + duration × max(speed, 0.0625)` of its clips. A request whose store was made by a model the subject would not pick now SHALL be treated as needing everything again.

Evidence: concat-host/src/cutout.rs:155-200, concat-host/src/cutout.rs:212-234

#### Scenario: Two clips of one media

- **WHEN** two clips of the same media with subject `auto` show source 0–5 s and 20–25 s
- **THEN** one request with two ranges is produced

---
### Requirement: Segmentation models and subject choice

The system SHALL segment with one of three models: the compiled-in MediaPipe selfie model (`selfie-256`, 256×256), the downloaded RVM MobileNetV3 person matting model (long edge up to 512, recurrent state across a run), or the downloaded IS-Net object model (1024×1024, stored at half size). Subject `person` SHALL use the person model, falling back to the compiled-in model when the download fails for a reason other than cancellation; subject `object` SHALL use the object model; subject `auto` SHALL use whatever model the store records, or else try the person model on the first frame of the run and switch to the object model for the whole run when that mask is blank, recording the choice in the store.

Evidence: concat-vision/src/segment.rs:1-21, concat-vision/src/segment.rs:31-55, concat-vision/src/lib.rs:82-87, concat-host/src/cutout.rs:143-155, concat-host/src/cutout.rs:283-295, concat-host/src/cutout.rs:378-394, concat-project/src/model.rs:485-500

#### Scenario: Auto with no person

- **WHEN** an `auto` cutout's media is analysed for the first time and the person model's first-frame mask is blank
- **THEN** the object model analyses the run from that frame and `isnet-1024` is written to the store's `model` file

#### Scenario: Offline person cutout

- **WHEN** subject is `person` and the person model cannot be downloaded (not cancelled)
- **THEN** the compiled-in selfie model is used

---
### Requirement: Downloadable model table

The system SHALL list five downloadable models (Person `rvm-mobilenetv3.onnx` GPL-3.0, Object `isnet-general-use.onnx` Apache-2.0, BrushEncoder and BrushDecoder SlimSAM-77 Apache-2.0, Enhance `realesr-general-x4v3.onnx` BSD-3-Clause), each with an upstream URL, size and sha256, stored in `<app data>/cutout-models/`; a model SHALL count as installed when its file exists and is non-empty.

Evidence: concat-vision/src/models.rs:22-105, concat-vision/src/models.rs:127-140

#### Scenario: Installed check

- **WHEN** `<app data>/cutout-models/isnet-general-use.onnx` exists with non-zero length
- **THEN** `installed(data, ModelId::Object)` is true

---
### Requirement: ONNX runtime and execution providers

The system SHALL run models through ONNX Runtime (`ort`) only when the `infer` feature is enabled (the renderer reads masks without it), registering CoreML ahead of CPU on Apple targets, NNAPI ahead of CPU on Android, and the CPU provider only on every other target (including Windows), with intra-op threads set to available parallelism clamped to 1..8. On an Intel Mac the runtime SHALL be loaded dynamically at first use and refused when this macOS cannot run it. Enhance SHALL run on whichever of two engines answers a window faster in the running app, each warmed on one window and timed as the better of the next two: the network read from the model file and run by Concat's own wgpu compute shaders (`concat_vision::compact`, `concat_render::upscale`), or ONNX Runtime. ONNX Runtime SHALL be raced only on Apple targets or when no GPU opens, and SHALL load Enhance with its height and width fixed to the window side (`Model::from_file_fixed`), on Apple asking CoreML for an ML Program with static input shapes and fast-prediction specialization on the CPU and GPU, then the CPU; when neither engine loads, Enhance fails.

Evidence: concat-vision/Cargo.toml:10-14, concat-vision/Cargo.toml:29-63, concat-vision/src/lib.rs:47-73, concat-vision/src/runtime.rs:56-139, concat-vision/src/runtime.rs:201-248, concat-host/src/enhance.rs:581-626, concat-host/src/enhance.rs:628-698, concat-vision/src/enhance.rs:485-494, concat-vision/src/runtime.rs:99-109, concat-vision/src/runtime.rs:213-235, concat-render/src/upscale.rs:227-265

#### Scenario: Windows session

- **WHEN** a model session is created on Windows
- **THEN** only the CPU execution provider is registered

---
### Requirement: Smart brush regions

The system SHALL implement the smart brush and smart eraser with SlimSAM (encoder + decoder, 1024 square input), reading the region under a stroke as a mask over the source picture and following it frame to frame; a custom cutout's resolved mask SHALL read each smart stroke's region at the same source time from that stroke's region store.

Evidence: concat-vision/src/brush.rs:4-25, concat-vision/src/store.rs:192-232, concat-vision/src/strokes.rs:57-65

#### Scenario: Custom cutout with smart stroke

- **WHEN** a custom cutout has one smart-brush stroke and its region store has a mask near the instant
- **THEN** the resolved mask is the model's mask with that region kept, then feathered

---
### Requirement: Export pre-analysis

The system SHALL, before an API/MCP export renders, run every outstanding cutout analysis (job stage `cutout`) and then every outstanding stabilize measurement (stage `stabilize`), in that order, and only then render; a failure or cancellation in either SHALL end the job without rendering.

Evidence: concat-api/src/lib.rs:1514-1538, concat-api/src/lib.rs:1592-1605, concat-api/src/lib.rs:1632-1686, concat-api/src/job.rs:108-115

#### Scenario: Export with an un-analysed cutout

- **WHEN** `export_start` is called on a project with a cutout clip whose masks are missing
- **THEN** the job reports stage `cutout` until the masks are written, then renders

---
### Requirement: Cutout and stabilize commands

The system SHALL set or clear a clip's cutout with `Command::SetClipCutout` (tidied on the way in; unknown clip id is a no-op), and SHALL accept `Command::SetClipStabilize` with settings only on `Video` clips (a no-op for any other kind).

Evidence: concat-project/src/commands/mod.rs:576-593, concat-project/src/commands/properties.rs:183-209

#### Scenario: Stabilize on an image

- **WHEN** `SetClipStabilize` with settings targets an `Image` clip
- **THEN** nothing changes and the outcome is not applied

---
### Requirement: Camera stabilization tracking

The system SHALL measure and cache motion under `<project>/cache/stabilize/<media-key>-v<version>/motion` as before. Measurement publication SHALL hold that store's analysis lease, reopen the latest formal motion after acquiring it, merge the newly measured span, write a writer-unique partial and atomically replace `motion`. Missing-range decisions SHALL be recomputed under the lease. The final formal file SHALL never lose a covered range published by an earlier writer.

#### Scenario: Concurrent disjoint measurements

- **WHEN** two registries request disjoint source ranges of the same media concurrently
- **THEN** the second writer reloads the first writer's formal motion under the lease and the final motion covers both ranges

#### Scenario: Shared partial name is impossible

- **WHEN** two writers prepare motion output for one store
- **THEN** they use different partial paths and neither rename can move the other's in-progress bytes

---
### Requirement: Analysis cache writer lease

The system SHALL coordinate every cutout mask store and stabilization store by its canonical cache directory. Before choosing/clearing a model, computing missing work, or publishing cache output, a writer SHALL hold both a process-global lease for that directory and an exclusive OS lock on `<cache-dir>/.analysis.lock`. A waiter SHALL be cancellable and, after acquiring the lease, SHALL reopen the store and recompute missing work so completed output is not repeated. Different cache directories SHALL remain able to analyse concurrently. The lock file SHALL remain after release; correctness SHALL depend on the OS lock, not deletion or pid liveness.

#### Scenario: Two registries request one mask store

- **WHEN** two `Cutouts` registries concurrently request the same media-and-subject store
- **THEN** one analyses while the other waits, and the waiter recomputes missing instants after acquiring the lease

#### Scenario: Two processes request one motion store

- **WHEN** two processes concurrently measure the same stabilization store
- **THEN** their OS leases serialize publication and the final store contains every completed covered range without lost updates

#### Scenario: Waiting is cancelled

- **WHEN** a writer waits for an analysis lease and its cancellation flag is raised
- **THEN** it stops waiting without publishing or deleting the holder's files

---
### Requirement: Analysis cache publication is atomic

A mask or motion result SHALL become visible only after its complete bytes have been written to a writer-unique temporary file in the same directory and atomically renamed to the formal path. Temporary names SHALL distinguish concurrent writers by pid and a process-unique counter. On write or rename failure, the writer SHALL remove only its own temporary file and SHALL NOT update the in-memory completion index. Readers SHALL ignore temporary files. A later writer SHALL be able to complete work after an earlier writer crashes and leaves temporary files.

#### Scenario: Reader during mask write

- **WHEN** a mask writer has written only part of its unique temporary PNG
- **THEN** a reader sees no formal mask for that instant and never attempts to decode the partial file

#### Scenario: Writer crashes before motion publish

- **WHEN** a motion writer terminates after writing its unique partial but before rename
- **THEN** the formal motion file remains the previous complete version and the next writer can merge and publish the missing range

## Known Gaps

- Blank mask means "show the whole frame"; a region/redaction use would need blank to mean "fully transparent". Tracked by concat-egy.6.4.
- No OCR, text detection, face detection or object/region detection exists in the crate. Tracked by concat-egy.6.5.
- No region/object tracking: the only tracker measures whole-camera motion for stabilization. Tracked by concat-egy.6.6.
- No API to extract source frames at an interval for external detection. Tracked by concat-egy.6.1.
- Export pre-analysis and the window may both write the same mask cache directory; concurrency not verified. Tracked by concat-egy.2.3.
