// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The monitor: the frame at the playhead, one request at a time.
//!
//! The pane owns the picture, the busy and wanted flags that serialise
//! requests, the quality tier per timeline, and the worker that draws a
//! frame. What goes into the frame - the flattened clips with their
//! titles, a look being auditioned, a cutout being painted - is the
//! controller's to say, and the pane asks it for that list. A request
//! while one is out waits for it, and the newest wins; a frame that
//! could not be drawn says so once per project and then stops repeating
//! itself.
//!
//! The stage's gestures - pressing, dragging and releasing a picture on
//! the monitor - are not here: one [`crate::studio::Gesture`] spans the
//! stage and the lanes, so they live with the timeline's.

mod policy;
mod scheduler;

use policy::{PhysicalViewport, QualityPolicy};
pub use scheduler::RequestToken;
use scheduler::{ContextKey, Scheduler};

use std::collections::HashMap;
use std::sync::Arc;

use concat_host::preview::FrameSpec;
use concat_project::model::Project;

use crate::host::{spawn_detached, spawn_frame};
use crate::i18n::{t, tf};
use crate::panes::Msg;
use crate::studio::Studio;

fn frame_spec(
    token: &RequestToken,
    video: &concat_project::model::VideoSettings,
    proxies: bool,
) -> FrameSpec {
    FrameSpec {
        time: token.time,
        width: token.size.width,
        height: token.size.height,
        moving: token.moving,
        // Full reads the files themselves; other policies may use proxies.
        proxy: token.size.proxy_eligible(proxies, token.moving),
        color_space: video.color_space,
        canvas: video.canvas,
        nearest: token.nearest,
    }
}

/// Everything that can happen to the monitor.
pub enum MonitorMsg {
    /// The frame at the playhead is wanted.
    Request,
    /// The worker is done: a frame, or why not, and whether it was the
    /// exact frame asked for once a scrub rested.
    Frame(Result<Picture, String>, FrameSpec, RequestToken),
    /// The latest visible well, normalized using the effective window scale.
    GeometryChanged(Option<(f64, f64)>),
    /// Deferred dispatch after the pane is restored to Studio.
    Pump,
    /// A scrub has rested on a picture that was only the nearest one at
    /// hand: the exact frame is wanted now.
    Refine,
    /// Quality indices: 0 full, 1 half, 2 quarter, 3 auto.
    QualityChanged(i32),
    /// A project opened: the monitor starts clean and may complain again.
    Opened,
    /// The project closed: nothing to show.
    Closed,
}

impl std::fmt::Debug for MonitorMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Request => write!(f, "Request"),
            Self::Pump => write!(f, "Pump"),
            Self::GeometryChanged(size) => write!(f, "GeometryChanged({size:?})"),
            Self::Refine => write!(f, "Refine"),
            Self::Frame(result, spec, lane) => write!(
                f,
                "Frame({}, {spec:?}, {lane:?})",
                match result {
                    Ok(Picture::Sources(_)) => "sources".to_owned(),
                    Ok(Picture::Pixels(_, w, h, _)) => format!("{w}x{h} pixels"),
                    Err(error) => format!("error {error:?}"),
                }
            ),
            Self::QualityChanged(index) => write!(f, "QualityChanged({index})"),
            Self::Opened => write!(f, "Opened"),
            Self::Closed => write!(f, "Closed"),
        }
    }
}

/// A monitor frame on its way to the window.
pub enum Picture {
    /// Decoded and placed, waiting to be drawn on the window's own device -
    /// which happens back on this thread, never on the worker that decoded
    /// it. See `Monitor::texture_of`.
    Sources(concat_export::PreviewSources),
    /// Raw RGBA, to be uploaded, and whether every picture in it is the
    /// exact one.
    Pixels(Vec<u8>, u32, u32, bool),
}

impl Picture {
    /// Whether every picture in the frame is the one at its instant, not
    /// the nearest at hand a scrub was shown; see `FrameSpec::nearest`.
    fn exact(&self) -> bool {
        match self {
            Picture::Sources(sources) => sources.exact(),
            Picture::Pixels(_, _, _, exact) => *exact,
        }
    }
}

/// Which of the monitor's two requests a frame answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// The frame at the playhead: one at a time, the newest wins.
    Main,
    /// The exact frame where a scrub rested, after the nearest one was
    /// shown. Out beside the main lane, so a scrub that starts again does
    /// not wait for a walk that may take most of a second.
    Refine,
}

/// How soon after its last move the playhead counts as still moving, so
/// the next frame asked for is a scrub's: a pointer reports every 16 ms
/// while it drags, a held arrow key every 30 to 50.
const SCRUB_GAP: std::time::Duration = std::time::Duration::from_millis(250);

/// Normalize the unzoomed logical well exactly once. Invalid/hidden wells
/// defer Auto, rather than rendering a placeholder.
fn normalize_geometry(width: f64, height: f64, scale: f64) -> Option<PhysicalViewport> {
    let width = width * scale;
    let height = height * scale;
    (scale.is_finite()
        && scale > 0.
        && width.is_finite()
        && height.is_finite()
        && width > 0.
        && height > 0.)
        .then_some(PhysicalViewport { width, height })
}

fn viewport_for_quality(
    quality: usize,
    viewport: Option<PhysicalViewport>,
) -> Option<PhysicalViewport> {
    (quality == 3).then_some(viewport).flatten()
}

#[derive(Default)]
struct Geometry {
    active: std::collections::HashSet<i32>,
    logical: HashMap<i32, PhysicalViewport>,
    queued: bool,
}
impl Geometry {
    // SeatBox indices are flattened dock slots, not persistent pane objects.
    // Drop removed/kind-changed slots before Slint updates the seat model.
    fn retain(&mut self, ids: impl IntoIterator<Item = i32>) -> bool {
        let active = ids.into_iter().collect();
        if self.active == active {
            return false;
        }
        self.active = active;
        self.logical.retain(|id, _| self.active.contains(id));
        self.queue()
    }
    fn offer(&mut self, id: i32, width: f64, height: f64) -> bool {
        if !self.active.contains(&id) {
            return false;
        }
        let logical = normalize_geometry(width, height, 1.);
        if self.logical.get(&id).copied() == logical {
            return false;
        }
        match logical {
            Some(well) => {
                self.logical.insert(id, well);
            }
            None => {
                self.logical.remove(&id);
            }
        }
        self.queue()
    }
    fn queue(&mut self) -> bool {
        !std::mem::replace(&mut self.queued, true)
    }
    fn take(&mut self, scale: f64) -> Option<PhysicalViewport> {
        self.queued = false;
        // Shared-image smoothness: fit ALL visible valid wells, independent
        // of callback order. Hidden/invalid wells do not constrain others.
        self.logical
            .values()
            .copied()
            .reduce(|a, b| PhysicalViewport {
                width: a.width.min(b.width),
                height: a.height.min(b.height),
            })
            .and_then(|v| normalize_geometry(v.width, v.height, scale))
    }
}
thread_local! {
    static GEOMETRY: std::cell::RefCell<Geometry> = Default::default();
}

/// None explicitly resamples after a native/user scale event, even if the
/// logical well did not change. A single deferred notification reads latest
/// geometry and effective scale, never the native DPI a second time.
pub(crate) fn queue_geometry(logical: Option<(i32, f64, f64)>) {
    let queue = GEOMETRY.with(|state| {
        let mut state = state.borrow_mut();
        match logical {
            Some((id, w, h)) => state.offer(id, w, h),
            None => state.queue(),
        }
    });
    dispatch_geometry(queue);
}

/// Called before seat model synchronization, so removed slots cannot report
/// back into the shared preview. Phone uses only its reserved identity -1.
pub(crate) fn retain_geometry(ids: impl IntoIterator<Item = i32>) {
    let queue = GEOMETRY.with(|state| state.borrow_mut().retain(ids));
    dispatch_geometry(queue);
}

fn dispatch_geometry(queue: bool) {
    if !queue {
        return;
    }
    let _ = slint::invoke_from_event_loop(|| {
        use slint::ComponentHandle;
        crate::host::Shell::with(|shell, app| {
            let physical = GEOMETRY.with(|state| {
                state
                    .borrow_mut()
                    .take(f64::from(app.window().scale_factor()))
            });
            shell
                .studio
                .borrow_mut()
                .handle(Msg::Monitor(MonitorMsg::GeometryChanged(
                    physical.map(|v| (v.width, v.height)),
                )));
            shell.studio.borrow().publish_frame(&app);
        });
    });
}

/// Image metadata changes only at the same successful acceptance boundary as
/// the image itself; request dimensions are never presented as displayed pixels.
#[derive(Default)]
struct Displayed {
    size: Option<(u32, u32)>,
    policy: Option<QualityPolicy>,
    full: bool,
}
impl Displayed {
    fn accept(&mut self, size: Option<(u32, u32)>, policy: QualityPolicy, full: bool) {
        if let Some(size) = size {
            self.size = Some(size);
            self.policy = Some(policy);
            self.full = full;
        }
    }
    fn refining(&self, pending: bool) -> bool {
        pending && self.size.is_some() && !self.full
    }
    fn status(&self, pending: bool) -> String {
        let Some((w, h)) = self.size else {
            return t("previewPane.waiting");
        };
        let prefix = if self.policy == Some(QualityPolicy::Auto) {
            format!("{} · ", t("previewPane.auto"))
        } else {
            String::new()
        };
        let suffix = if self.refining(pending) {
            format!(" · {}", t("previewPane.refining"))
        } else {
            String::new()
        };
        format!("{prefix}{w} × {h}{suffix}")
    }
}

/// The monitor's state.
#[derive(Default)]
pub struct MonitorPane {
    /// The last frame drawn.
    pub image: slint::Image,
    displayed: Displayed,
    scheduler: Scheduler,
    clock: Option<std::time::Instant>,
    /// Retain the source allocation so its pointer cannot be recycled while
    /// the current context still names it. Task 4 adds lifecycle notifications.
    source_identity: Option<Arc<Vec<concat_export::ExportClip>>>,
    /// Said once per project: a monitor that cannot decode says so, and
    /// then stops repeating itself.
    failed: bool,
    /// 0 Full, 1 Half, 2 Quarter, 3 Auto, by timeline id. Kept
    /// per timeline because the cost it trades against is the timeline's
    /// frame - a 4K cut wants the quarter setting that a 1080p cut beside
    /// it does not - and the trade is the window's, not the document's,
    /// so it is remembered here and not saved.
    quality: HashMap<String, usize>,
    /// Physical preview well; absent while hidden or before layout reports it.
    /// Auto defers rather than inventing dimensions while this is unknown.
    physical_viewport: Option<PhysicalViewport>,
    /// When the request out now was sent.
    asked: Option<std::time::Instant>,
    /// How the frames of the current playback arrived.
    cadence: Cadence,
    /// The instant last asked for, and when the playhead last moved: a
    /// move within [`SCRUB_GAP`] of the one before is a scrub.
    moved: Option<(f64, std::time::Instant)>,
    /// One timer for the next scheduler deadline (never repeats while busy).
    rest: slint::Timer,
    pump_queued: bool,
}

/// How smoothly a playback's frames reached the monitor: one line in the
/// log when it stops, so a stutter is a number and not an impression.
#[derive(Default, Debug, PartialEq)]
struct Cadence {
    shown: u32,
    /// Frames showing the same timeline frame as the one before.
    repeated: u32,
    /// Timeline frames that passed without ever being shown.
    skipped: u32,
    /// The longest a request waited for its frame.
    worst: std::time::Duration,
    last: Option<i64>,
}

impl Cadence {
    /// Counts a frame of the timeline frame `index` that took `wait`.
    fn count(&mut self, index: i64, wait: std::time::Duration) {
        self.shown += 1;
        self.worst = self.worst.max(wait);
        match self.last {
            Some(last) if index == last => self.repeated += 1,
            Some(last) if index > last + 1 => {
                self.skipped += u32::try_from(index - last - 1).unwrap_or(u32::MAX);
            }
            _ => {}
        }
        self.last = Some(index);
    }

    /// Logs what was counted and starts over.
    fn report(&mut self, fps: f64) {
        if self.shown > 0 {
            log::info!(
                "playback: {} frames shown at {fps:.3} fps, {} repeated, {} skipped, \
                 worst wait {} ms",
                self.shown,
                self.repeated,
                self.skipped,
                self.worst.as_millis(),
            );
        }
        *self = Self::default();
    }
}

impl MonitorPane {
    /// Applies one message. The studio is the rest of the window; while
    /// this runs the studio's copy of the pane is a blank it must not read.
    pub fn update(&mut self, msg: MonitorMsg, studio: &mut Studio) {
        match msg {
            MonitorMsg::GeometryChanged(size) => {
                let viewport = size.and_then(|(w, h)| normalize_geometry(w, h, 1.));
                if self.physical_viewport == viewport {
                    return;
                }
                self.physical_viewport = viewport;
                // Manual modes are independent of geometry, including epochs.
                if self.quality_of(studio.project()) == 3 {
                    self.observe(studio, false);
                    self.request(studio);
                }
            }
            MonitorMsg::Request => {
                self.observe(studio, true);
                self.request(studio);
            }
            MonitorMsg::Refine | MonitorMsg::Pump => {
                self.pump_queued = false;
                self.observe(studio, false);
                self.request(studio);
            }
            MonitorMsg::Frame(result, spec, token) => {
                self.observe(studio, false);
                let accepted = self.scheduler.complete(
                    token,
                    result.as_ref().map_or(true, Picture::exact),
                    result.is_ok(),
                );
                if accepted {
                    let fps = studio.project().active().video.rate();
                    if token.lane == Lane::Main {
                        let wait = self.asked.take().map(|at| at.elapsed()).unwrap_or_default();
                        if spec.moving && result.is_ok() {
                            self.cadence
                                .count((spec.time * fps + 1e-6).floor() as i64, wait);
                        } else if !spec.moving {
                            self.cadence.report(fps);
                        }
                    }
                    // Identity is checked before GPU composition or upload.
                    self.show(result, spec, token, studio);
                }
                self.defer_pump();
            }
            MonitorMsg::QualityChanged(index) => {
                let id = studio.project().active_timeline_id.clone();
                self.quality.insert(id, QualityPolicy::clamp_index(index));
                self.observe(studio, true);
                self.request(studio);
            }
            MonitorMsg::Opened => {
                self.reset_requests();
                self.failed = false;
                self.image = slint::Image::default();
                self.displayed = Displayed::default();
            }
            MonitorMsg::Closed => {
                retain_geometry([]);
                self.reset_requests();
                self.image = slint::Image::default();
                self.displayed = Displayed::default();
            }
        }
    }

    fn now(&mut self) -> std::time::Duration {
        self.clock
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
    }

    fn reset_requests(&mut self) {
        self.scheduler.reset();
        self.rest.stop();
        self.pump_queued = false;
        self.moved = None;
        self.asked = None;
        self.source_identity = None;
    }

    fn observe(&mut self, studio: &Studio, request: bool) {
        if studio.on_start || studio.session.is_none() {
            self.reset_requests();
            return;
        }
        let now = self.now();
        let time = studio.preview_time_f64();
        let moving = studio.playing || studio.source.as_ref().is_some_and(|s| s.playing);
        let nearest = !moving && self.scrubbing(studio);
        self.source_identity = studio.source.as_ref().map(|s| Arc::clone(&s.clips));
        let context = ContextKey {
            project: crate::host::project_epoch(),
            timeline: studio.project().active_timeline_id.clone(),
            revision: studio.preview_revision(),
            transient: studio.preview_transient(),
            paint_target: studio.preview_paint_target(),
            source: self
                .source_identity
                .as_ref()
                .map(|clips| Arc::as_ptr(clips) as usize),
            quality: QualityPolicy::from_index(self.quality_of(studio.project())),
            viewport: viewport_for_quality(
                self.quality_of(studio.project()),
                self.physical_viewport,
            ),
            output: studio.output_size(),
            moving,
        };
        self.scheduler
            .observe(context, f64::from(time), nearest, now, request);
        if request && self.moved.is_none_or(|(at, _)| at != time) {
            self.moved = Some((time, std::time::Instant::now()));
        }
    }

    fn defer_pump(&mut self) {
        if self.pump_queued {
            return;
        }
        self.pump_queued = true;
        // No Studio re-entry while project_files::handle has taken this pane.
        let _ = slint::invoke_from_event_loop(|| {
            crate::host::Shell::with(|shell, app| {
                shell
                    .studio
                    .borrow_mut()
                    .handle(Msg::Monitor(MonitorMsg::Pump));
                shell.studio.borrow().publish_frame(&app);
            });
        });
    }

    fn arm_deadline(&mut self) {
        self.rest.stop();
        let now = self.now();
        if let Some(delay) = self.scheduler.deadline(now) {
            self.rest.start(slint::TimerMode::SingleShot, delay, || {
                crate::host::Shell::with(|shell, app| {
                    shell
                        .studio
                        .borrow_mut()
                        .handle(Msg::Monitor(MonitorMsg::Pump));
                    shell.studio.borrow().publish_frame(&app);
                });
            });
        }
    }

    /// Puts a worker's frame on the monitor, or says once why it could not.
    fn show(
        &mut self,
        result: Result<Picture, String>,
        spec: FrameSpec,
        token: RequestToken,
        studio: &mut Studio,
    ) {
        let picture = match result {
            // Drawn here and not on the worker: this is the event loop,
            // the one thread the window's renderer submits from, and a
            // second thread submitting beside it hangs the GPU - see
            // `Monitor::texture_of`.
            Ok(Picture::Sources(sources)) => studio
                .host
                .monitor
                .texture_of(&sources, spec)
                .and_then(|texture| {
                    slint::Image::try_from(texture)
                        .map_err(|error| format!("preview texture: {error}"))
                }),
            Ok(Picture::Pixels(bytes, width, height, _)) => {
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &bytes, width, height,
                );
                Ok(slint::Image::from_rgba8(buffer))
            }
            Err(error) => Err(error),
        };
        match picture {
            Ok(image) => {
                let size = image.size();
                self.displayed.accept(
                    Some((size.width, size.height)),
                    QualityPolicy::from_index(self.quality_of(studio.project())),
                    token.size.is_full && !token.nearest,
                );
                self.image = image;
            }
            Err(error) => {
                log::warn!("preview: {error}");
                if !self.failed {
                    self.failed = true;
                    studio.notify(&tf("monitor.previewFailed", &[&error]), true);
                }
            }
        }
    }

    /// Status belongs to the accepted image, not the selected/requested size.
    pub(crate) fn status(&self) -> String {
        self.displayed.status(self.scheduler.awaiting_full())
    }

    /// The quality tier for the project's active timeline: 0 full, 1
    /// half, 2 quarter, 3 auto. Auto until explicitly chosen.
    pub fn quality_of(&self, project: &Project) -> usize {
        self.quality
            .get(&project.active_timeline_id)
            .copied()
            .unwrap_or(3)
    }

    /// The frame's size at a quality tier: the output scaled, rounded to
    /// even dimensions, never smaller than two pixels a side.
    ///
    /// Manual sizing reference for regression tests only.
    #[cfg(test)]
    fn frame_size(quality: usize, (width, height): (u32, u32)) -> (u32, u32) {
        let scale = match quality {
            0 => 1.0,
            1 => 0.5,
            _ => 0.25,
        };
        let side = |px: u32| ((f64::from(px) * scale).round() as u32).max(2) & !1;
        (side(width), side(height))
    }

    /// Whether the playhead moved within [`SCRUB_GAP`] of its last move and
    /// is somewhere new: a scrub, not a step.
    fn scrubbing(&self, studio: &Studio) -> bool {
        self.moved
            .is_some_and(|(at, when)| at != studio.preview_time_f64() && when.elapsed() < SCRUB_GAP)
    }

    /// Asks the engine for the frame at the playhead - or under the pointer,
    /// while the preview axis has it - one at a time.
    ///
    /// While the playhead keeps moving - a drag, a throw, a held key, the
    /// pointer along the preview axis - a frame is a scrub's: the nearest
    /// picture at hand where the exact one would keep the hand waiting,
    /// and the exact one on [`Lane::Refine`] once it rests. A single move
    /// is asked for exactly, so one step back never flashes another frame.
    fn request(&mut self, studio: &mut Studio) {
        if studio.on_start || studio.session.is_none() {
            return;
        }
        let now = self.now();
        let Some(token) = self.scheduler.pump(now) else {
            self.arm_deadline();
            return;
        };
        self.rest.stop();
        let resolved = token.size;
        let (width, height) = (resolved.width, resolved.height);
        let Some((clips, settings)) = studio.preview_clips((width, height)) else {
            self.scheduler.complete(token, true, false);
            self.arm_deadline();
            return;
        };
        let spec = frame_spec(
            &token,
            &studio.project().active().video,
            studio.prefs.proxies,
        );
        if !studio.playing {
            self.cadence.report(studio.project().active().video.rate());
        }
        let monitor = studio.host.monitor.clone();
        if token.lane == Lane::Main {
            self.asked = Some(std::time::Instant::now());
        }
        spawn_frame(
            move || {
                // On the window's device the frame stays a texture; without
                // one it comes back as pixels and is uploaded here.
                let frame = if monitor.has_gpu() {
                    monitor
                        .frame_sources(Arc::clone(&clips), &settings, spec)
                        .map(Picture::Sources)
                } else {
                    monitor
                        .frame_pixels(Arc::clone(&clips), &settings, spec)
                        .map(|(bytes, exact)| Picture::Pixels(bytes, width, height, exact))
                };
                // Decode-ahead for whatever comes next, on a worker of its
                // own, so the frame goes to the window without waiting for
                // it and the next frame can start meanwhile. Playing, the
                // full window ahead: the scheduler adds only the frames it
                // has not queued yet, so asking for all of them each frame
                // costs nothing and keeps a slow decode from catching up
                // with the playhead. Not for a scrub: the frames after one
                // it is passing through are walks from a keyframe, each one
                // the cost the scrub went to the nearest picture to avoid,
                // and in the way of the next.
                if !spec.nearest {
                    let monitor = monitor.clone();
                    let settings = settings.clone();
                    let ahead = if spec.moving {
                        concat_media::prefetch::AHEAD
                    } else {
                        2
                    };
                    spawn_detached(move || monitor.prefetch(clips, &settings, spec, ahead));
                }
                frame
            },
            move |studio, _, _, result| {
                studio.handle(Msg::Monitor(MonitorMsg::Frame(result, spec, token)));
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precise_key_time_reaches_the_actual_frame_spec_unchanged() {
        let project = Project::new();
        let size = policy::resolve_preview(
            QualityPolicy::Full,
            (320, 180),
            None,
            policy::PreviewPhase::MovingOrInteracting,
        )
        .unwrap();
        for fps in [30.0, 30000.0 / 1001.0] {
            let time = (0.5 + 1.0 / (fps * 10000.0)) * 10000.0;
            for moving in [false, true] {
                let token = RequestToken {
                    context_epoch: 1,
                    sequence: 1,
                    lane: Lane::Main,
                    time,
                    size,
                    moving,
                    nearest: false,
                };
                let spec = frame_spec(&token, &project.active().video, false);
                assert_eq!(spec.time.to_bits(), time.to_bits());
                assert_ne!(spec.time, f64::from(time as f32));
            }
        }
    }

    #[test]
    // spectra-scenario: preview-rendering / Auto physical viewport sizing
    fn multiple_preview_wells_fit_all_regardless_of_callback_order() {
        for wells in [[(1280., 720.), (640., 360.)], [(640., 360.), (1280., 720.)]] {
            let mut geometry = Geometry::default();
            geometry.retain([0, 1]);
            for (id, (width, height)) in wells.into_iter().enumerate() {
                geometry.offer(id as i32, width, height);
            }
            let size = policy::resolve_preview(
                QualityPolicy::Auto,
                (1920, 1080),
                geometry.take(1.),
                policy::PreviewPhase::MovingOrInteracting,
            )
            .unwrap();
            assert_eq!((size.width, size.height), (640, 360));
        }
    }

    #[test]
    // spectra-scenario: preview-rendering / Hidden or invalid viewport
    fn invalid_wells_do_not_suppress_visible_previews() {
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            for reverse in [false, true] {
                let mut geometry = Geometry::default();
                geometry.retain([0, 1]);
                let mut reports = [(0, 1280., 720.), (1, invalid, invalid)];
                if reverse {
                    reports.reverse();
                }
                for (id, w, h) in reports {
                    geometry.offer(id, w, h);
                }
                let size = policy::resolve_preview(
                    QualityPolicy::Auto,
                    (1920, 1080),
                    geometry.take(1.),
                    policy::PreviewPhase::MovingOrInteracting,
                )
                .unwrap();
                assert_eq!((size.width, size.height), (960, 540));
            }
        }
    }

    #[test]
    fn pane_removal_readdition_reordering_and_close_discard_stale_slots() {
        let mut geometry = Geometry::default();
        geometry.retain([0, 2]);
        geometry.offer(0, 1280., 720.);
        geometry.offer(2, 640., 360.);
        assert_eq!(geometry.take(1.), normalize_geometry(640., 360., 1.));
        assert!(
            !geometry.retain([2, 0]),
            "ordering alone does not invalidate geometry"
        );
        assert!(geometry.retain([0]));
        assert!(
            !geometry.offer(2, 100., 100.),
            "removed/kind-changed slot is inactive"
        );
        assert_eq!(geometry.take(1.), normalize_geometry(1280., 720., 1.));
        geometry.retain([0, 2]);
        assert_eq!(
            geometry.take(1.),
            normalize_geometry(1280., 720., 1.),
            "readded slot has no stale well"
        );
        geometry.offer(2, 800., 450.);
        assert_eq!(geometry.take(1.), normalize_geometry(800., 450., 1.));
        geometry.retain([]);
        assert!(!geometry.offer(0, 1280., 720.));
        assert!(!geometry.offer(2, 640., 360.));
        assert_eq!(geometry.take(2.), None);
        geometry.retain([2]);
        assert_eq!(
            geometry.take(1.),
            None,
            "closed project wells cannot revive"
        );
        geometry.offer(2, 900., 500.);
        assert_eq!(geometry.take(1.), normalize_geometry(900., 500., 1.));
    }

    #[test]
    fn phone_identity_is_exclusive_and_scale_resamples_latest_shared_well_once() {
        let mut geometry = Geometry::default();
        assert!(geometry.retain([0, 1]));
        assert!(!geometry.offer(0, 1280., 360.));
        assert!(!geometry.offer(1, 640., 720.));
        assert!(
            !geometry.queue(),
            "resize and scale events share one pending dispatch"
        );
        assert_eq!(geometry.take(2.), normalize_geometry(640., 360., 2.));
        assert!(geometry.queue());
        assert!(!geometry.queue());
        assert_eq!(
            geometry.take(2.),
            normalize_geometry(640., 360., 2.),
            "resampling does not compound DPR"
        );
        assert!(geometry.retain([-1]));
        assert!(!geometry.offer(0, 1., 1.));
        assert!(!geometry.offer(-1, 400., 300.));
        assert_eq!(geometry.take(2.), normalize_geometry(400., 300., 2.));
        geometry.retain([0]);
        assert!(!geometry.offer(-1, 400., 300.));
        assert_eq!(geometry.take(1.), None);
    }

    #[test]
    fn geometry_is_normalized_once_and_coalesced() {
        let mut geometry = Geometry::default();
        geometry.retain([0]);
        geometry.take(1.);
        assert!(geometry.offer(0, 640., 360.));
        assert!(!geometry.offer(0, 800., 450.));
        assert_eq!(
            geometry.take(2.),
            Some(PhysicalViewport {
                width: 1600.,
                height: 900.
            })
        );
        assert!(!geometry.offer(0, 800., 450.));
        assert!(
            geometry.queue(),
            "scale changes resample unchanged logical geometry"
        );
        assert_eq!(
            geometry.take(1.),
            Some(PhysicalViewport {
                width: 800.,
                height: 450.
            })
        );
        assert!(geometry.offer(0, 0., 0.));
        assert_eq!(geometry.take(2.), None, "hidden wells defer Auto");
        assert!(
            !geometry.offer(0, -1., f64::NAN),
            "invalid notifications deduplicate"
        );
        assert_eq!(
            normalize_geometry(640., 360., 2.),
            Some(PhysicalViewport {
                width: 1280.,
                height: 720.
            })
        );
        for value in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(normalize_geometry(value, 360., 2.), None);
            assert_eq!(normalize_geometry(640., value, 2.), None);
            assert_eq!(normalize_geometry(640., 360., value), None);
        }
    }

    #[test]
    // spectra-scenario: preview-rendering / Manual and headless independence
    // spectra-scenario: preview-rendering / 1080p timeline at explicit Half
    fn manual_geometry_is_absent_from_request_identity_and_sizing() {
        for quality in 0..3 {
            for geometry in [
                None,
                normalize_geometry(640., 360., 2.),
                normalize_geometry(800., 600., 1.),
            ] {
                let viewport = viewport_for_quality(quality, geometry);
                assert_eq!(viewport, None);
                let size = policy::resolve_preview(
                    QualityPolicy::from_index(quality),
                    (1920, 1080),
                    viewport,
                    policy::PreviewPhase::MovingOrInteracting,
                )
                .unwrap();
                assert_eq!(
                    (size.width, size.height),
                    MonitorPane::frame_size(quality, (1920, 1080))
                );
            }
        }
    }

    #[test]
    // spectra-scenario: preview-rendering / Waiting for Full
    fn displayed_status_tracks_only_successfully_accepted_images() {
        let mut shown = Displayed::default();
        assert_eq!(shown.status(true), t("previewPane.waiting"));
        shown.accept(Some((960, 540)), QualityPolicy::Auto, false);
        assert_eq!(shown.size, Some((960, 540)));
        assert!(shown.refining(true));
        assert!(shown.status(true).contains("960 × 540"));
        assert!(!shown.status(true).contains("1920"));
        // Pending full, failed conversion and rejected tokens never replace pixels.
        shown.accept(None, QualityPolicy::Auto, true);
        assert_eq!(shown.size, Some((960, 540)));
        assert!(shown.refining(true));
        shown.accept(Some((1920, 1080)), QualityPolicy::Auto, true);
        assert_eq!(shown.size, Some((1920, 1080)));
        assert!(!shown.refining(true));
    }

    #[test]
    // spectra-scenario: preview-rendering / Waiting for Full
    fn stale_and_failed_frames_leave_displayed_pixels_unchanged() {
        use std::time::Duration;
        let mut scheduler = Scheduler::default();
        let mut context = ContextKey {
            project: 1,
            timeline: "test".into(),
            revision: 0,
            transient: 0,
            paint_target: None,
            source: None,
            quality: QualityPolicy::Auto,
            viewport: normalize_geometry(640., 360., 2.),
            output: (1920, 1080),
            moving: false,
        };
        let mut displayed = Displayed::default();
        scheduler.observe(context.clone(), 0., false, Duration::ZERO, true);
        let low = scheduler.pump(Duration::ZERO).unwrap();
        assert!(scheduler.complete(low, true, true));
        displayed.accept(Some((960, 540)), QualityPolicy::Auto, low.size.is_full);
        let full = scheduler.pump(Duration::from_millis(300)).unwrap();
        assert!(displayed.refining(scheduler.awaiting_full()));
        assert_eq!(displayed.size, Some((960, 540)));
        context.revision += 1;
        scheduler.observe(context, 0., false, Duration::from_millis(301), true);
        if scheduler.complete(full, true, true) {
            displayed.accept(Some((1920, 1080)), QualityPolicy::Auto, true);
        }
        assert_eq!(
            displayed.size,
            Some((960, 540)),
            "stale full cannot relabel the picture"
        );
        let failed = scheduler.pump(Duration::from_millis(302)).unwrap();
        assert!(scheduler.complete(failed, true, false));
        displayed.accept(None, QualityPolicy::Auto, true);
        assert_eq!(
            displayed.size,
            Some((960, 540)),
            "failed conversion leaves the badge intact"
        );
    }

    #[test]
    // spectra-scenario: preview-rendering / 1080p timeline at explicit Half
    fn a_frame_is_even_sided_and_never_vanishes() {
        assert_eq!(MonitorPane::frame_size(0, (1920, 1080)), (1920, 1080));
        assert_eq!(MonitorPane::frame_size(1, (1920, 1080)), (960, 540));
        assert_eq!(MonitorPane::frame_size(2, (1920, 1080)), (480, 270));
        // An odd output at half is rounded to even, as the encoder and the
        // chroma planes need.
        assert_eq!(MonitorPane::frame_size(1, (1001, 1001)), (500, 500));
        // Nothing gets smaller than two pixels a side, whatever the tier.
        assert_eq!(MonitorPane::frame_size(2, (1, 1)), (2, 2));
        assert_eq!(MonitorPane::frame_size(2, (0, 0)), (2, 2));
        // Other legacy out-of-range tiers remain the smallest one.
        assert_eq!(MonitorPane::frame_size(9, (400, 400)), (100, 100));
    }

    #[test]
    fn a_cadence_counts_repeats_and_gaps() {
        let ms = std::time::Duration::from_millis;
        let mut cadence = Cadence::default();
        for (index, wait) in [(0, 10), (1, 12), (1, 40), (4, 8)] {
            cadence.count(index, ms(wait));
        }
        assert_eq!(cadence.shown, 4);
        assert_eq!(cadence.repeated, 1);
        assert_eq!(cadence.skipped, 2, "frames 2 and 3 never came");
        assert_eq!(cadence.worst, ms(40));
        cadence.report(30.0);
        assert_eq!(cadence, Cadence::default(), "a report starts over");
    }

    #[test]
    // spectra-scenario: preview-rendering / Unchosen timeline previews at Auto
    // spectra-scenario: preview-rendering / Tier is remembered per timeline and not saved
    fn quality_is_auto_until_chosen_and_kept_per_timeline() {
        let mut pane = MonitorPane::default();
        let mut project = Project {
            active_timeline_id: "a".to_owned(),
            ..Project::default()
        };
        assert_eq!(pane.quality_of(&project), 3);
        pane.quality.insert("a".to_owned(), 1);
        assert_eq!(pane.quality_of(&project), 1);
        project.active_timeline_id = "b".to_owned();
        assert_eq!(pane.quality_of(&project), 3, "another timeline has its own");
    }

    #[test]
    // spectra-scenario: preview-rendering / Picking a tier
    // spectra-scenario: preview-rendering / Frame is stretched to the stage
    // spectra-scenario: preview-rendering / Clear canvas shows the checker
    // spectra-scenario: preview-rendering / Default preferences never read proxies
    fn preview_pane_quality_picker_stage_and_checker_bindings() {
        let slint = include_str!("../../ui/workspace/preview-pane.slint");
        assert!(slint.contains(
            r#"options: [I18n.t("common.full"), I18n.t("previewPane.half"), I18n.t("previewPane.quarter"), I18n.t("previewPane.auto")];"#
        ));
        assert!(slint.contains("changed(index) => { root.quality-changed(index); }"));
        assert!(slint.contains("image-fit: contain;"));
        assert!(slint.contains("if root.see-through && root.has-picture: Image {"));
        let lib_rs = include_str!("../lib.rs");
        assert!(lib_rs.contains("MonitorMsg::QualityChanged(index)"));
        assert_eq!(QualityPolicy::clamp_index(2), 2);
        assert!(!crate::prefs::Preferences::default().proxies);
    }
}
