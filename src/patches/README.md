# Patched dependencies

Crates copied from crates.io with the changes documented below, applied through the
workspace's `[patch.crates-io]`. Each is the published version the
`Cargo.lock` names, so an upgrade is: copy the new version in, re-apply
the change, and read it again.

## wgpu-hal 30.0.1

Metal can abort a command buffer it takes for hung and wgpu still reports
the submission completed (wgpu#9545, still open in 31.0.1): only the last
buffer of a submission reaches the fence, and its completion says nothing
about the passes before it, so a renderer can hand back a wrong frame as
done. Two changes, both marked `Concat:` in the source:

- `lib.rs`: `FAILED_COMMAND_BUFFERS`, a process-wide count, and
  `failed_command_buffers()` to read it. The count is never moved on other
  backends, and the copy changes no behaviour anywhere else.
- `metal/mod.rs`, `Queue::submit`: in the fence's own completion block
  -- the one that publishes the submission's fence value -- every
  command buffer of the submission is checked and each one that is not
  `Completed` adds one to the count, before the value is published.
  Each buffer is counted once, by the submit that carried it.

On top of this, `concat-render` compares the count around what it draws
(`pictures.rs` refuses the plan; `gpu.rs` marks the compositor lost, so
the export path draws the frame again on a fresh device).

What this guarantees, and what it does not. The count is process-wide
because wgpu exposes no per-device read. For a caller that waits for
its submission's fence and only then reads the count -- which is what
every `concat-render` path that checks does -- every buffer of that
submission, the last one included, has been counted before the fence
released it; a buffer of that submission that Metal aborted is in the
count by then. The count says nothing about submissions nobody waits
for, and a failure on another device in the same process (the window's
renderer, say) moves it too: that can refuse a frame it did not spoil
and retire a renderer that was not hurt, which costs a redraw on a new
device. Checking a buffer that is not `Completed` rather than only
`Error` errs the same way: by fence time the submission's buffers are
terminal on an in-order queue, and any that is not counts as failed.
Readers that never wait on the fence get no such ordering, and none is
claimed. One more exception: a wait that runs out `DEVICE_WAIT`. wgpu
then disregards the timeout result and checks the buffer's `status()`;
if a buffer has reached a terminal state, wgpu can report the wait
done before the fence block above has run and counted a failure.
That path is outside the guarantee.
Across submissions, one frame drawn over several submits (uploads and
effects submit separately in `gpu.rs`; `pictures.rs` waits on every
submit and is unaffected) has its earlier submissions counted in time
only if Metal calls different buffers' completion handlers in
completion order, which the headers do not promise. An upgrade is:
copy the new version in, re-apply the two changes, and read
`Queue::submit` and the fence again.

## i-slint-renderer-skia 1.18.1

Text on a 1x Windows screen read soft and grey (jub0t/concat#278). Three
changes, all marked `Concat:` in the source:

- `itemrenderer.rs`, `draw_glyph_run`: glyphs are positioned on whole
  pixels when the window's scale factor is under 1.5. Slint always asks
  Skia for subpixel positioning, which on a 1x screen lands stems between
  pixels and the text reads blurred. On a high-density screen the subpixel
  positions stay, where they are worth their spacing. The edging is LCD
  where the canvas's top layer names a subpixel order and greyscale
  everywhere else. Not LCD everywhere: on a surface with no order Skia
  derives greyscale from LCD rendering, which on macOS turns on CoreText's
  font smoothing and draws text heavier.
- `wgpu_30_surface/dx12.rs`, `system_text_props`, and its caller
  `make_swapchain_surface`: the Windows window's surface carries the
  desk's ClearType settings (on or off, RGB or BGR), so its text is drawn
  with ClearType as the system's own is. A texture rendered to stays
  greyscale.
- `itemrenderer.rs`, `create_layer_target`: a layer's surface is created with
  default props, so text in a transparent, cached layer is greyscale
  rather than inheriting the window's subpixel order.

And one for Android, marked the same way:

- `lib.rs`, `default_wgpu_30` and `android_wgpu_30_or_opengl_surface_factory`:
  Slint's Android backend asks for the wgpu surface by name once a wgpu
  feature is on, and wgpu on Android is Vulkan alone, so a phone with no
  Vulkan driver wgpu can use got no window and the app closed as it
  opened. On Android the wgpu surface is tried first and OpenGL ES after
  it, the way `create_default_surface` falls back on every other platform.

Nothing else differs from the published crate.

## whisper-rs-sys 0.15.0

whisper.cpp's Rust build. The published build script builds whisper and
ggml as static libraries only, so ggml's CPU kernels are compiled for one
instruction set: AVX2 crashed Sandy and Ivy Bridge machines at launch
(jub0t/concat#193), and AVX alone made transcription some eight times
slower everywhere else (#388). One change, marked `Concat:` in `build.rs`:

- `GGML_BACKEND_DL=ON` in the environment builds whisper, ggml and
  ggml-base as shared libraries and every backend as a module ggml loads
  at run time, links the three libraries rather than the static archives,
  and copies the runtime files into the profile directory for `cargo run`.
  With `GGML_CPU_ALL_VARIANTS=ON` the CPU backend is one module per x86_64
  generation, and ggml loads the best one the CPU can run; concat-speech's
  `cpu_backend` tells it where to look. build-app.yml turns both on for the
  x86_64 Windows and Linux bundles. Unset, the build is the published one.

And the copy is smaller than the published crate: ggml's GPU backends that
no build of Concat compiles (CANN, CUDA, Hexagon, HIP, MUSA, OpenCL, RPC,
SYCL, Vulkan, WebGPU, zDNN, ZenDNN) are left out of
`whisper.cpp/ggml/src`, so the crate's `cuda`, `hipblas`, `vulkan` and
`intel-sycl` features no longer build. CMake only enters a backend's folder
when that backend is turned on. `Cargo.lock` and the crate's registry
metadata files are left out too.

The bundled whisper.cpp 1.8.3 also carries the upstream timestamp fix
[c33c5618b72bb345df029b730b36bc0e369845a3](https://github.com/ggml-org/whisper.cpp/commit/c33c5618b72bb345df029b730b36bc0e369845a3)
(whisper.cpp #2279, MIT licence), backported without changes to
`whisper.cpp/src/whisper.cpp`. The upstream commit linked above contains
the complete original diff.

The old segment parser skipped consecutive timestamp tokens after a
segment and reused its end as the next segment's start. Captions after a
pause could therefore begin at the end of the preceding caption, covering
the silence. The corrected parser uses the last consecutive timestamp as
the next start. The upstream patch also preserves these tokens when
printing special tokens and flushes realtime output consistently.

This changes the common segment parser for every Whisper model and
language; no model download, decoding option or application setting changes.
It does not guarantee exact alignment, remove leading silence from the
first caption, or add word timestamps or word-by-word animation. The
existing shared-library build and CPU backend selection are unchanged.

Apart from the changes documented here, the copy matches the published
crate. When refreshing it, check whether the new whisper.cpp already
includes this fix before reapplying it.
