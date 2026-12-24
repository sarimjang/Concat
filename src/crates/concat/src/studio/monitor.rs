// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
//! The monitor, playback, the phone's throw and the preview axis.

use super::*;

/// Content generation and a coalesced, deferred refresh for echo removal.
/// Kept on Studio: a monitor request may temporarily take MonitorPane out.
#[derive(Default)]
pub(super) struct PreviewTransient {
    generation: u64,
    refresh_queued: bool,
}

impl PreviewTransient {
    fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub(super) fn take_echo<T>(&mut self, echo: &mut Option<T>) -> (Option<T>, bool) {
        let Some(echo) = echo.take() else {
            return (None, false);
        };
        (Some(echo), self.changed())
    }

    fn changed(&mut self) -> bool {
        self.invalidate();
        !std::mem::replace(&mut self.refresh_queued, true)
    }

    fn drain_refresh(&mut self) -> bool {
        std::mem::take(&mut self.refresh_queued)
    }
}

/// The GUI's live-title boundary shares the request's resolved dimensions.
fn live_preview_titles(
    titles: &concat_host::titles::Titles,
    project: &Project,
    (width, height): (u32, u32),
) -> Vec<concat_host::titles::TitleClip> {
    titles.clips_live(project, width, height)
}

/// Resolve the transport that owns the monitor without narrowing either clock.
pub(super) fn resolve_preview_time(playhead: f64, source: Option<f64>, hover: Option<f32>) -> f64 {
    source.or_else(|| hover.map(f64::from)).unwrap_or(playhead)
}

fn timecode_frame_delta(origin: f64, frames: f32, incremental: bool) -> f64 {
    if incremental && frames.abs() > 0.0 && frames.abs() < 1.0 {
        // Match the field's one-decimal fine mode without throwing away the
        // fraction after each nudge, or accumulating f32 delta representation.
        ((origin + f64::from(frames)) * 10.0).round() / 10.0
    } else {
        origin.round() + f64::from(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fine_timecode_nudges_accumulate_in_both_directions() {
        for delta in [0.1_f32, -0.1_f32] {
            let mut time = 100.0 / 30.0;
            for _ in 0..10 {
                time = timecode_frame_delta(time * 30.0, delta, true) / 30.0;
            }
            let expected = if delta > 0.0 { 101.0 } else { 99.0 };
            assert!((time * 30.0 - expected).abs() < 1e-10);
        }
        assert_eq!(timecode_frame_delta(100.2, 1.0, true), 101.0);
        assert!((timecode_frame_delta(100.2, 0.2, false) - 100.2).abs() < 1e-7);
    }

    #[test]
    fn preview_clocks_stay_precise_and_pointer_hover_remains_a_drawing_input() {
        let time = 5000.0 + 1.0 / 30.0;
        assert_eq!(
            resolve_preview_time(time, None, None).to_bits(),
            time.to_bits()
        );
        assert_eq!(
            resolve_preview_time(0.0, Some(time), Some(1.0)).to_bits(),
            time.to_bits()
        );
        assert_eq!(resolve_preview_time(time, None, Some(1.25)), 1.25);
    }

    #[test]
    fn dropping_echo_without_document_change_queues_authoritative_refresh() {
        let mut state = PreviewTransient::default();
        let mut echo = Some("preview");
        assert_eq!(state.take_echo(&mut echo), (Some("preview"), true));
        assert!(echo.is_none());
        assert_eq!(state.generation, 1);
        assert_eq!(state.take_echo(&mut echo), (None, false));
        // Another removal before the event loop runs coalesces, not loses work.
        echo = Some("another preview");
        assert_eq!(state.take_echo(&mut echo), (Some("another preview"), false));
        assert!(state.drain_refresh());
        assert!(!state.drain_refresh());
        assert_eq!(state.generation, 2);
        // Ordinary requests/readback do not mutate the generation.
        assert!(!state.drain_refresh());
        assert_eq!(state.generation, 2);
    }

    #[test]
    fn live_titles_use_exact_request_dimensions_including_full_snapshot() {
        let root = std::env::temp_dir().join(format!("concat-auto-title-{}", std::process::id()));
        let dirs = concat_host::dirs::AppDirs {
            config: root.join("config"),
            data: root.join("data"),
        };
        let titles = concat_host::titles::Titles::new(&dirs);
        let mut editor = concat_project::Editor::new();
        editor
            .apply(Command::AddTextClip {
                above: false,
                track_id: None,
                start: 0.0,
                style: Some(model::TextStyle {
                    content: "Hi".into(),
                    ..Default::default()
                }),
                duration: Some(3.0),
                offset_y: None,
            })
            .unwrap();
        for dimensions in [(640, 360), (960, 540), (1920, 1080)] {
            let live = live_preview_titles(&titles, editor.project(), dimensions);
            let frame = live[0].frame.as_ref().unwrap();
            assert_eq!((frame.width(), frame.height()), dimensions);
        }
    }
}

impl Studio {
    // ── the monitor ──

    /// Committed document identity for GUI preview acceptance. Transient
    /// preview edits have a separate MonitorPane generation interface.
    pub(crate) fn preview_revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn preview_transient(&self) -> u64 {
        self.preview_transient.generation
    }

    pub(crate) fn preview_paint_target(&self) -> Option<String> {
        let target = self.paint_target()?;
        self.project().media_by_id(&target.media_id)?;
        Some(target.id)
    }

    pub(super) fn defer_preview_change(&mut self) {
        if self.preview_transient.changed() {
            self.queue_preview_refresh();
        }
    }

    /// Queue only after PreviewTransient records pending work. This cannot
    /// re-enter MonitorPane while it is taken out, even on failed/no-op edits.
    pub(super) fn queue_preview_refresh(&mut self) {
        if slint::invoke_from_event_loop(|| {
            crate::host::Shell::with(|shell, app| {
                let mut studio = shell.studio.borrow_mut();
                if studio.preview_transient.drain_refresh() {
                    studio.request_preview();
                    studio.publish_frame(&app);
                }
            });
        })
        .is_err()
        {
            // A stopped event loop cannot display a frame; permit later retry.
            self.preview_transient.drain_refresh();
        }
    }

    /// Safe even while MonitorPane is temporarily taken out of Studio.
    pub(crate) fn invalidate_preview(&mut self) {
        self.preview_transient.invalidate();
    }

    /// Asks the monitor for the frame at the playhead; see
    /// `MonitorPane`.
    pub fn request_preview(&mut self) {
        self.handle(crate::panes::Msg::Monitor(
            crate::panes::monitor::MonitorMsg::Request,
        ));
    }

    /// What the monitor draws at the playhead: the document flattened with
    /// its titles, plus the frame's own additions - a look being shown, a
    /// cutout being painted - and the session's settings. None without a
    /// project.
    pub fn preview_clips(
        &mut self,
        resolved_dimensions: (u32, u32),
    ) -> Option<(
        std::sync::Arc<Vec<concat_export::ExportClip>>,
        concat_project::DocumentSettings,
    )> {
        let session = self.session.as_ref()?;
        // A library file on the monitor: its clip alone, flattened once.
        if let Some(source) = self.source.as_ref() {
            return Some((std::sync::Arc::clone(&source.clips), session.settings()));
        }
        // The echo when there is one: a picture being dragged on the stage
        // is drawn where the pointer has it, not where the document last
        // had it. Same flattening the session does for itself, project
        // folder included: that is what names a cutout's masks, and
        // without it the monitor would show every cutout as shot.
        let project_dir = std::path::PathBuf::from(session.path());
        let (width, height) = self.output_size();
        // The flattening is the document's, not the frame's: kept between
        // frames of an unchanged document and handed over by pointer, so
        // playback and scrubbing neither flatten nor plan again. A gesture
        // in flight - the echo - is not the document, and flattens fresh.
        let cached = self.echo.is_none()
            && self
                .flat
                .as_ref()
                .is_some_and(|(at, w, h, _)| *at == self.revision && *w == width && *h == height);
        let clips = if cached {
            std::sync::Arc::clone(&self.flat.as_ref().expect("checked").3)
        } else {
            let mut clips = concat_export::flatten::flatten_timeline_in(
                self.project(),
                None,
                Some(&project_dir),
            );
            // Titles, painted to pictures and rejoined; see concat-host's titles.
            if self.echo.is_some() {
                // A change in flight: the titles are painted in memory at
                // the monitor's size and handed to it as pixels - no file
                // per pointer step - and the blocks they report are scaled
                // back up to the output's terms, which the stage measures
                // in. Nothing is written until the change is committed.
                let (shown_w, _) = resolved_dimensions;
                let scale = f64::from(shown_w) / f64::from(width);
                let up = |px: u32| (f64::from(px) / scale).round() as u32;
                let up_off = |px: i32| (f64::from(px) / scale).round() as i32;
                for title in
                    live_preview_titles(&self.host.titles, self.project(), resolved_dimensions)
                {
                    self.title_blocks.insert(
                        title.clip_id,
                        (
                            (up(title.block.0), up(title.block.1)),
                            (up_off(title.offset.0), up_off(title.offset.1)),
                        ),
                    );
                    if let Some(frame) = title.frame {
                        self.host
                            .monitor
                            .hold_still(std::path::Path::new(&title.clip.path), frame);
                    }
                    clips.push(title.clip);
                }
            } else {
                for title in self.host.titles.clips(self.project(), width, height) {
                    self.title_blocks
                        .insert(title.clip_id, (title.block, title.offset));
                    clips.push(title.clip);
                }
            }
            let clips = std::sync::Arc::new(clips);
            if self.echo.is_none() {
                self.flat = Some((self.revision, width, height, std::sync::Arc::clone(&clips)));
            }
            clips
        };
        // The frame's own additions - a look being shown, a cutout being
        // painted - go on a copy, so the kept list stays the document's.
        let mut own: Option<Vec<concat_export::ExportClip>> = None;
        // The look being shown before it is laid down goes into this
        // frame only, as the layer it would be: over every track, the
        // whole way along, at full strength. The timeline is as it was.
        if let Some(filter_id) = self.audition.clone() {
            let effects = vec![AppliedFilter::new(filter_id)];
            let track = clips
                .iter()
                .map(|flat| flat.track)
                .max()
                .map_or(0, |top| top + 1);
            own.get_or_insert_with(|| (*clips).clone())
                .push(concat_export::ExportClip {
                    muted: true,
                    volume: 0.0,
                    effects,
                    has_audio: Some(false),
                    ..concat_export::ExportClip::blank(
                        concat_export::ClipKind::Layer,
                        0.0,
                        f64::from(self.duration()).max(1.0),
                        track,
                    )
                });
        }
        // While the brushes are out, the clip being painted is drawn with
        // its cutout tinted over the whole picture rather than cut, so a
        // stroke shows what it grabbed against what it left.
        if self.painting
            && let Some(target) = self.paint_target()
            && let Some(media) = self.project().media_by_id(&target.media_id)
        {
            let (path, start) = (media.path.clone(), target.start);
            if let Some(flat) = own
                .get_or_insert_with(|| (*clips).clone())
                .iter_mut()
                .find(|flat| flat.path == path && (flat.start - start).abs() < 1e-6)
            {
                flat.highlighted = true;
            }
        }
        let clips = own.map(std::sync::Arc::new).unwrap_or(clips);
        Some((clips, session.settings()))
    }

    // ── playback ──

    pub fn play_toggle(&mut self) {
        self.stop_glide();
        // A voiceover take owns the transport while it runs: Space, the
        // monitor's button and the keymap's play pause or resume the take
        // and the picture together, never the picture alone.
        if let Some(msg) = self.voiceover.on_play() {
            self.handle(crate::panes::Msg::Voiceover(msg));
            return;
        }
        // The monitor's play button and Space play what it shows.
        if self.source.is_some() {
            self.source_toggle();
            return;
        }
        if self.playing {
            self.pause();
            return;
        }
        if self.session.is_none() {
            return;
        }
        // Playing from the tail would sit there doing nothing, so the
        // button rewinds first - what every editor does.
        if self.playhead >= self.timeline().duration() {
            self.playhead = 0.0;
        }
        // The transport owns the monitor from here; a frame from under a
        // pointer that happens to be over the lanes must not stay on it.
        self.end_hover();
        self.playing = true;
        self.request_preview();
        log::debug!("playback: playing from {:.3}s", self.playhead);
        self.host.playback.play(f64::from(self.playhead));
        self.wake_meters();
        // The clock is the audio device's. This looks at it far more often
        // than any timeline's frame rate and acts only when the frame under
        // it changes, so each frame is asked for within a few milliseconds of
        // its time instead of whenever a fixed 30 Hz beat next comes round -
        // which at 24, 25 or 60 fps is unevenly late, and reads as judder.
        let mut shown: Option<i64> = None;
        self.transport.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(8),
            move || {
                crate::host::Shell::with(|shell, app| {
                    {
                        let mut studio = shell.studio.borrow_mut();
                        let end = studio.timeline().duration();
                        let position = studio.host.playback.position_now();
                        let fps = studio.project().active().video.rate();
                        let frame = (f64::from(position) * fps + 1e-6).floor() as i64;
                        if position < end && shown == Some(frame) {
                            return;
                        }
                        shown = Some(frame);
                        studio.playhead = position.min(end);
                        // The view follows: a playhead that runs off the
                        // right edge, or sits off the left, pages the lanes
                        // to it, the way every editor keeps the cut in view.
                        // A phone's lanes glide instead, the playhead held
                        // at their middle.
                        if studio.lanes.centred {
                            let playhead = studio.playhead as f32;
                            studio.lanes.recentre(playhead);
                        } else if let Some((low, high)) = studio.lanes.published_span() {
                            let screen = (high - low) / 3.0;
                            let left = studio.lanes.scroll_left;
                            if screen > 0.0
                                && (studio.playhead > f64::from(left + screen * 0.95)
                                    || studio.playhead < f64::from(left))
                            {
                                studio.lanes.scroll_left =
                                    (studio.playhead - f64::from(screen * 0.05)).max(0.0) as f32;
                            }
                        }
                        if position >= end {
                            studio.pause();
                        } else {
                            studio.request_preview();
                        }
                    }
                    shell.studio.borrow().publish_lanes(&app, &shell.models);
                });
            },
        );
    }

    pub fn pause(&mut self) {
        // The picture stopped from anywhere - a seek, a step, an edit -
        // stops the take with it. The panel's own pause comes through here
        // with the pane taken out of the studio, so it is not sent back.
        let at_end = self.playhead >= self.timeline().duration();
        if let Some(msg) = self.voiceover.on_pause(at_end) {
            self.handle(crate::panes::Msg::Voiceover(msg));
            return;
        }
        if self.playing {
            log::debug!("playback: paused at {:.3}s", self.playhead);
        }
        let was_playing = self.playing;
        self.playing = false;
        self.transport.stop();
        self.host.playback.pause();
        // The textures playback streamed through are let go once it stops.
        if was_playing {
            self.host.monitor.shrink();
            self.request_preview();
        }
    }

    /// Moves the playhead, the transport with it, and asks for the frame.
    /// Never before zero; past the end of the content only when Settings
    /// lets it, which is the default, so the ruler can be clicked beyond the
    /// last clip and something placed at the playhead there.
    pub fn seek(&mut self, seconds: f32) {
        self.seek_f64(f64::from(seconds));
    }

    /// Preserve exact command/key times; only drawing consumers narrow them.
    pub fn seek_f64(&mut self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        // The playhead belongs to a voiceover take until it stops: moved
        // under it, the words would land away from the frames they were
        // spoken to.
        if let Some(first) = self.voiceover.on_seek() {
            if first {
                self.notify(&t("voiceover.playheadHeld"), false);
            }
            return;
        }
        // The timeline was clicked: it has the monitor back.
        self.close_source();
        self.playhead = seconds.max(0.0);
        if self.prefs.playhead_stops_at_end {
            self.playhead = self.playhead.min(self.timeline().duration().max(0.0));
        }
        // A phone's lanes move under a playhead held at their middle.
        self.lanes.recentre(self.playhead as f32);
        self.host.playback.seek(f64::from(self.playhead));
        self.invalidate_preview();
        self.request_preview();
    }

    // ── the phone's throw ──

    /// A finger landed on the phone's lanes, or two began a pinch: a glide
    /// still running stops where it is, the way a list does under a
    /// thumb, and the scrubs from here are the new gesture's samples.
    pub fn finger_held(&mut self) {
        self.stop_glide();
        self.coast.tracker.clear();
        self.coast.tracking = true;
    }

    /// A scrub: the playhead goes to `seconds`, and while a finger is on
    /// the phone's lanes, where it went is a sample of how fast they move.
    pub fn scrub(&mut self, seconds: f32) {
        self.seek(seconds.max(0.0));
        if self.coast.tracking {
            let at = self.coast.clock();
            self.coast.tracker.push(at, f64::from(self.playhead));
        }
    }

    /// The finger that dragged the phone's lanes along the cut has let go:
    /// they carry on at its speed and run down, scrubbing as they go.
    /// Nothing while playing - the transport owns the playhead then - and
    /// nothing for a finger that stopped before it lifted.
    pub fn finger_lifted(&mut self) {
        let tracking = std::mem::replace(&mut self.coast.tracking, false);
        if !tracking || self.playing || !self.lanes.centred {
            return;
        }
        // Thrown in pixels, so the friction and the thresholds mean the
        // same at every zoom; each step goes back to seconds at the zoom
        // of the moment.
        let per_pixel = f64::from(self.lanes.seconds_per_pixel.max(1e-6));
        let speed = self.coast.tracker.velocity(self.coast.clock()) / per_pixel;
        let Some(glide) = crate::panes::glide::Glide::thrown(speed) else {
            return;
        };
        let limit = self.timeline().duration().max(self.playhead);
        self.coast.glide = Some((glide, std::time::Instant::now(), limit));
        // A beat a frame, only while it moves: nothing is drawn for a glide
        // that is not running.
        self.glide_beat.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(16),
            || {
                crate::host::Shell::with(|shell, app| {
                    shell.studio.borrow_mut().glide_step();
                    shell.studio.borrow_mut().refresh_art();
                    shell.studio.borrow().publish_lanes(&app, &shell.models);
                });
            },
        );
    }

    /// One beat of a glide: as far as it has run since the last, never
    /// before the start of the cut or past `limit`, and the end of it
    /// when it has slowed to nothing or reached either.
    fn glide_step(&mut self) {
        let Some((mut glide, since, limit)) = self.coast.glide else {
            self.glide_beat.stop();
            return;
        };
        let (moved, going) = glide.step(since.elapsed().as_secs_f64());
        let per_pixel = f64::from(self.lanes.seconds_per_pixel);
        let wanted = f64::from(self.playhead) + moved * per_pixel;
        let limit = f64::from(limit);
        let reached = wanted <= 0.0 || wanted >= limit;
        self.seek_f64(wanted.clamp(0.0, limit));
        if going && !reached {
            self.coast.glide = Some((glide, since, limit));
        } else {
            self.stop_glide();
        }
    }

    /// Ends a glide, if one is running.
    pub fn stop_glide(&mut self) {
        self.coast.glide = None;
        self.glide_beat.stop();
    }

    // ── the preview axis ──

    /// The instant the monitor shows: the pointer's while it crosses the
    /// lanes with the preview axis on, else the playhead's.
    pub(crate) fn preview_cursor_time(&self) -> f64 {
        self.source
            .as_ref()
            .map_or(self.playhead, |source| source.time)
    }

    pub(crate) fn preview_cursor_duration(&self) -> f64 {
        self.source
            .as_ref()
            .map_or_else(|| self.timeline().duration(), |source| source.duration)
    }

    pub(crate) fn timecode_context(&self) -> String {
        serde_json::to_string(&(
            crate::host::project_epoch(),
            &self.project().active_timeline_id,
            self.timeline().video.rate_num,
            self.timeline().video.rate_den,
            self.source.as_ref().map(|source| {
                (
                    &source.media_id,
                    &source.card,
                    Arc::as_ptr(&source.clips) as usize,
                )
            }),
        ))
        .expect("timecode context serializes")
    }

    fn seek_preview_f64(&mut self, time: f64) {
        if !time.is_finite() || self.session.is_none() {
            return;
        }
        self.stop_glide();
        if self.source.is_some() {
            self.source_seek(time);
        } else {
            self.pause();
            self.seek_f64(time);
        }
    }

    fn timecode_frame_limit(&self, rate: f64) -> f64 {
        // Preserve the NumberField's range policy, now computed precisely.
        if self.source.is_some() || self.prefs.playhead_stops_at_end {
            (self.preview_cursor_duration() * rate).round().max(0.0)
        } else {
            1_000_000_000.0
        }
    }

    pub fn enter_preview_timecode(&mut self, text: &str) {
        let rate = self.timeline().video.rate();
        if let Some(time) = crate::format::parse_frames_timecode_f64(text, rate) {
            self.seek_preview_f64(time.min(self.timecode_frame_limit(rate) / rate));
        } else {
            self.notify("Invalid timecode. Use hours:minutes:seconds:frames.", true);
        }
    }

    pub fn scrub_preview_timecode(&mut self, origin: &str, context: &str, frames: f32) {
        if context != self.timecode_context() || !frames.is_finite() {
            return;
        }
        let Ok(origin) = origin.parse::<f64>() else {
            return;
        };
        let rate = self.timeline().video.rate();
        if !origin.is_finite() || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let target = timecode_frame_delta(origin * rate, frames, false);
        self.seek_preview_f64(target.clamp(0.0, self.timecode_frame_limit(rate)) / rate);
    }

    pub fn nudge_preview_timecode(&mut self, frames: f32) {
        let rate = self.timeline().video.rate();
        if !frames.is_finite() || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let target = timecode_frame_delta(self.preview_cursor_time() * rate, frames, true);
        self.seek_preview_f64(target.clamp(0.0, self.timecode_frame_limit(rate)) / rate);
    }

    pub fn step_preview_frames(&mut self, frames: f32) {
        if !frames.is_finite() {
            return;
        }
        let rate = self.timeline().video.rate();
        if !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let time = self.preview_cursor_time();
        // Preserve source transport's relative step; the editable timecode
        // field separately uses the existing rounded-frame scrub semantics.
        let target = if self.source.is_some() {
            time + f64::from(frames) / rate
        } else {
            ((time * rate).round() + f64::from(frames)) / rate
        };
        self.seek_preview_f64(target.max(0.0));
    }

    pub fn preview_boundary(&mut self, start: bool) {
        self.seek_preview_f64(if start {
            0.0
        } else {
            self.preview_cursor_duration()
        });
    }

    /// The authoritative preview time, before any Slint drawing conversion.
    pub fn preview_time_f64(&self) -> f64 {
        resolve_preview_time(
            self.playhead,
            self.source.as_ref().map(|source| source.time),
            self.hover,
        )
    }

    /// The pointer is over the lanes at `seconds`. Nothing while playing -
    /// the transport owns the monitor then - and nothing with the axis off.
    pub fn hover(&mut self, seconds: f32) {
        if !self.prefs.preview_axis || self.playing {
            return;
        }
        let seconds = seconds.max(0.0);
        if self.hover == Some(seconds) {
            return;
        }
        self.hover = Some(seconds);
        if self.prefs.preview_axis_audio {
            // A burst of the sound under the pointer: the engine plays from
            // there and is stopped a beat later, then put back where the
            // playhead is, so the next Play starts where the cut says.
            self.host.playback.play(f64::from(seconds));
            let playhead = f64::from(self.playhead);
            self.hover_hush.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(120),
                move || {
                    crate::host::Shell::with(|shell, _| {
                        let studio = shell.studio.borrow();
                        if !studio.playing {
                            studio.host.playback.pause();
                            studio.host.playback.seek(playhead);
                        }
                    });
                },
            );
        }
        self.request_preview();
    }

    /// The pointer left the lanes, or the axis went off: the monitor is the
    /// playhead's again.
    pub fn end_hover(&mut self) {
        if self.hover.take().is_some() {
            self.request_preview();
        }
    }
}
