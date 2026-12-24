// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

use super::Lane;
use super::policy::{
    PhysicalViewport, PreviewPhase, QualityPolicy, ResolvedPreview, resolve_preview,
};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ContextKey {
    pub project: u64,
    pub timeline: String,
    pub revision: u64,
    pub transient: u64,
    pub paint_target: Option<String>,
    pub source: Option<usize>,
    pub quality: QualityPolicy,
    pub viewport: Option<PhysicalViewport>,
    pub output: (u32, u32),
    pub moving: bool,
}

/// GUI identity only: never part of the engine's FrameSpec.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RequestToken {
    pub(super) context_epoch: u64,
    pub(super) sequence: u64,
    pub(super) lane: Lane,
    pub(super) time: f64,
    pub(super) size: ResolvedPreview,
    pub(super) moving: bool,
    pub(super) nearest: bool,
}

#[derive(Default)]
pub(super) struct Scheduler {
    context: Option<ContextKey>,
    epoch: u64,
    sequence: u64,
    shown: u64,
    time: f64,
    stable_since: Duration,
    main: Option<RequestToken>,
    refine: Option<RequestToken>,
    wanted: bool,
    nearest: bool,
    inexact: bool,
    full_sent: bool,
    exact_sent: bool,
}

impl Scheduler {
    pub fn reset(&mut self) {
        let epoch = self.epoch + 1;
        let sequence = self.sequence;
        *self = Self {
            epoch,
            sequence,
            ..Self::default()
        };
    }

    /// Observe before dispatch AND completion. Time advances during playback
    /// without changing the structural epoch. Same-project workers still own
    /// their physical slots after invalidation; host-discarded project work does not.
    pub fn observe(
        &mut self,
        context: ContextKey,
        time: f64,
        nearest: bool,
        now: Duration,
        request: bool,
    ) {
        let changed = self.context.as_ref() != Some(&context);
        let seek = !context.moving && time != self.time;
        if changed || seek {
            if self
                .context
                .as_ref()
                .is_some_and(|old| old.project != context.project)
            {
                self.main = None;
                self.refine = None;
            }
            self.epoch += 1;
            self.stable_since = now;
            self.full_sent = false;
            self.exact_sent = false;
            self.inexact = false;
            self.wanted = true;
            self.nearest = nearest;
        }
        self.context = Some(context);
        self.time = time;
        if request {
            self.wanted = true;
            self.nearest = nearest;
        }
    }

    pub(super) fn awaiting_full(&self) -> bool {
        self.context
            .as_ref()
            .is_some_and(|c| c.quality == QualityPolicy::Auto && !c.moving && c.viewport.is_some())
            && (!self.full_sent || self.refine.is_some())
    }

    fn full_due(&self, now: Duration) -> bool {
        self.context
            .as_ref()
            .is_some_and(|c| !c.moving && c.quality == QualityPolicy::Auto)
            && !self.full_sent
            && now >= self.stable_since + Duration::from_millis(300)
    }
    fn exact_due(&self, now: Duration) -> bool {
        self.context.as_ref().is_some_and(|c| !c.moving)
            && self.inexact
            && !self.exact_sent
            && now >= self.stable_since + Duration::from_millis(120)
    }
    fn resolve(&self, full: bool) -> Option<ResolvedPreview> {
        let c = self.context.as_ref()?;
        resolve_preview(
            c.quality,
            c.output,
            c.viewport,
            if full {
                PreviewPhase::StablePausedFull
            } else {
                PreviewPhase::MovingOrInteracting
            },
        )
    }

    pub fn pump(&mut self, now: Duration) -> Option<RequestToken> {
        let full = self.full_due(now);
        let exact = self.exact_due(now);
        if !(self.wanted || full || exact) || self.main.is_some() {
            return None;
        }
        let c = self.context.as_ref()?;
        let nearest = self.wanted && self.nearest && !c.moving && !full && !self.full_sent;
        if self.refine.is_some() && !nearest {
            return None;
        }
        let stable_full = full || self.full_sent;
        let size = self.resolve(stable_full)?;
        let lane = if full || exact {
            Lane::Refine
        } else {
            Lane::Main
        };
        if lane == Lane::Refine && self.refine.is_some() {
            return None;
        }
        self.sequence += 1;
        let token = RequestToken {
            context_epoch: self.epoch,
            sequence: self.sequence,
            lane,
            time: self.time,
            size,
            moving: c.moving,
            nearest: nearest && lane == Lane::Main && !stable_full,
        };
        *self.slot(lane) = Some(token);
        self.wanted = false;
        if full {
            self.full_sent = true;
        }
        if lane == Lane::Refine {
            self.exact_sent = true;
        }
        Some(token)
    }

    fn slot(&mut self, lane: Lane) -> &mut Option<RequestToken> {
        match lane {
            Lane::Main => &mut self.main,
            Lane::Refine => &mut self.refine,
        }
    }

    /// Release only the matching physical request; reject before composition.
    pub fn complete(&mut self, token: RequestToken, exact: bool, success: bool) -> bool {
        let slot = self.slot(token.lane);
        if *slot != Some(token) {
            return false;
        }
        *slot = None;
        if token.context_epoch != self.epoch
            || token.sequence <= self.shown
            || (!token.moving && token.time != self.time)
        {
            return false;
        }
        if success {
            self.shown = token.sequence;
            self.inexact = !exact;
        }
        true
    }

    /// No overdue timer spinning while blocked or hidden. Completion supplies
    /// the next pump, retaining overdue full intent in full_due().
    pub fn deadline(&self, now: Duration) -> Option<Duration> {
        if self.main.is_some() || self.refine.is_some() || self.resolve(false).is_none() {
            return None;
        }
        let c = self.context.as_ref()?;
        if c.moving {
            return None;
        }
        let full = (c.quality == QualityPolicy::Auto && !self.full_sent)
            .then_some(self.stable_since + Duration::from_millis(300));
        let exact = (self.inexact && !self.exact_sent)
            .then_some(self.stable_since + Duration::from_millis(120));
        full.into_iter()
            .chain(exact)
            .min()
            .map(|at| at.saturating_sub(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn context() -> ContextKey {
        ContextKey {
            project: 1,
            timeline: "a".into(),
            revision: 0,
            transient: 0,
            paint_target: None,
            source: None,
            quality: QualityPolicy::Auto,
            viewport: Some(PhysicalViewport {
                width: 1280.,
                height: 720.,
            }),
            output: (1920, 1080),
            moving: false,
        }
    }
    fn observe(s: &mut Scheduler, now: u64, request: bool) {
        s.observe(context(), 1., false, ms(now), request);
    }
    #[test]
    fn timeline_and_source_stop_schedule_full_at_300() {
        // Timeline pause, source pause, and source natural end all have the
        // same production transition: retain target, set moving=false, request.
        for (source, stopped_time) in [(None, 1.2), (Some(42), 1.2), (Some(42), 10.)] {
            let mut s = Scheduler::default();
            let mut c = context();
            c.source = source;
            c.moving = true;
            s.observe(c.clone(), 1., false, ms(0), true);
            let moving = s.pump(ms(0)).unwrap();
            c.moving = false;
            s.observe(c.clone(), stopped_time, false, ms(100), true);
            assert!(!s.complete(moving, true, true));
            let paused = s.pump(ms(100)).unwrap();
            assert!(!paused.moving && !paused.size.is_full);
            assert!(s.complete(paused, true, true));
            assert_eq!(s.deadline(ms(100)), Some(ms(300)));
            s.observe(c, stopped_time, false, ms(250), false);
            assert!(s.pump(ms(399)).is_none());
            let full = s.pump(ms(400)).unwrap();
            assert!(full.size.is_full && !full.moving && !full.nearest);
            assert!(!full.size.proxy_eligible(true, full.moving));
        }
    }

    #[test]
    fn explicit_seek_while_playing_rejects_preseek_but_progress_does_not() {
        for source in [None, Some(42)] {
            let mut s = Scheduler::default();
            let mut c = context();
            c.source = source;
            c.moving = true;
            s.observe(c.clone(), 1., false, ms(0), true);
            let slow = s.pump(ms(0)).unwrap();
            s.observe(c.clone(), 1.2, false, ms(200), true);
            assert!(s.complete(slow, true, true));
            let before_seek = s.pump(ms(200)).unwrap();
            c.transient += 1; // Studio::seek/source_seek, not timer callbacks
            s.observe(c, 5., false, ms(210), true);
            assert!(!s.complete(before_seek, true, true));
            let after_seek = s.pump(ms(211)).unwrap();
            assert!(!s.complete(before_seek, true, true));
            assert!(s.pump(ms(212)).is_none());
            assert!(s.complete(after_seek, true, true));
        }
    }

    #[test]
    fn same_media_reopened_has_a_distinct_retained_allocation() {
        use std::sync::Arc;
        let old = Arc::new(Vec::<concat_export::ExportClip>::new());
        let retained = Arc::clone(&old);
        drop(old);
        let reopened = Arc::new(Vec::<concat_export::ExportClip>::new());
        let mut s = Scheduler::default();
        let mut c = context();
        c.source = Some(Arc::as_ptr(&retained) as usize);
        s.observe(c.clone(), 0., false, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        c.source = Some(Arc::as_ptr(&reopened) as usize);
        s.observe(c, 0., false, ms(10), true);
        assert!(!s.complete(first, true, true));
        assert!(s.pump(ms(10)).is_some());
    }

    #[test]
    fn paint_target_identity_invalidates_but_ordinary_progress_does_not() {
        let mut s = Scheduler::default();
        let mut c = context();
        c.moving = true;
        c.paint_target = Some("a".into());
        s.observe(c.clone(), 1., false, ms(0), true);
        let a = s.pump(ms(0)).unwrap();
        s.observe(c.clone(), 1.2, false, ms(50), true);
        assert!(s.complete(a, true, true));
        let late_a = s.pump(ms(50)).unwrap();
        c.paint_target = Some("b".into());
        s.observe(c, 1.2, false, ms(60), true);
        assert!(!s.complete(late_a, true, true));
        let b = s.pump(ms(60)).unwrap();
        assert!(!s.complete(late_a, true, true));
        assert!(s.pump(ms(61)).is_none());
        assert!(s.complete(b, true, true));
    }

    #[test]
    // spectra-scenario: preview-rendering / Busy pause deadline is retained
    fn full_deadline_and_busy_retention() {
        let mut s = Scheduler::default();
        observe(&mut s, 0, true);
        let first = s.pump(ms(0)).unwrap();
        observe(&mut s, 200, true);
        assert!(s.pump(ms(299)).is_none());
        assert!(s.pump(ms(300)).is_none());
        assert!(s.complete(first, true, true));
        let full = s.pump(ms(400)).unwrap();
        assert!(full.size.is_full && !full.nearest && !full.moving);
        assert_eq!(full.lane, Lane::Refine);
    }
    #[test]
    // spectra-scenario: preview-rendering / A scrub rests on a near picture
    fn exact_120_then_full_300_not_299() {
        let mut s = Scheduler::default();
        s.observe(context(), 1., true, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        assert!(s.complete(first, false, true));
        assert!(s.pump(ms(119)).is_none());
        let exact = s.pump(ms(120)).unwrap();
        assert!(!exact.nearest && !exact.size.is_full);
        assert!(s.complete(exact, true, true));
        assert!(s.pump(ms(299)).is_none());
        assert!(s.pump(ms(300)).unwrap().size.is_full);
    }
    #[test]
    fn full_satisfies_both_and_redundant_request_does_not_reset() {
        let mut s = Scheduler::default();
        s.observe(context(), 1., true, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        observe(&mut s, 250, true);
        assert!(s.complete(first, false, true));
        let full = s.pump(ms(300)).unwrap();
        assert!(full.size.is_full && !full.nearest);
        s.complete(full, true, true);
        assert!(s.pump(ms(500)).is_none());
    }
    #[test]
    // spectra-scenario: preview-rendering / Request while busy
    // spectra-scenario: preview-rendering / Slow playback still displays frames
    fn playback_clock_is_not_context_and_latest_main_is_retained() {
        let mut s = Scheduler::default();
        let mut c = context();
        c.moving = true;
        s.observe(c.clone(), 1., false, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        s.observe(c, 1.2, false, ms(100), true);
        assert!(s.pump(ms(100)).is_none());
        assert!(s.complete(first, true, true));
        assert_eq!(s.pump(ms(101)).unwrap().time, 1.2);
    }
    #[test]
    fn structural_changes_reject_and_preserve_physical_slots() {
        for change in 0..7 {
            let mut s = Scheduler::default();
            observe(&mut s, 0, true);
            let old = s.pump(ms(0)).unwrap();
            let mut c = context();
            let mut time = 1.;
            match change {
                0 => c.quality = QualityPolicy::Half,
                1 => c.timeline = "b".into(),
                2 => c.revision += 1,
                3 => c.source = Some(42),
                4 => c.viewport.as_mut().unwrap().width = 500.,
                5 => c.transient += 1,
                _ => time = 2.,
            }
            s.observe(c, time, false, ms(200), true);
            assert!(s.pump(ms(200)).is_none());
            assert!(!s.complete(old, true, true));
            let new = s.pump(ms(201)).unwrap();
            assert!(!s.complete(old, true, true));
            assert!(
                s.pump(ms(202)).is_none(),
                "old completion must not free new slot"
            );
            s.complete(new, true, true);
            assert!(s.pump(ms(499)).is_none());
            if change != 0 {
                assert!(s.pump(ms(500)).unwrap().size.is_full);
            }
        }
    }
    #[test]
    fn play_cancels_full_project_resets_and_hidden_defers() {
        let mut s = Scheduler::default();
        observe(&mut s, 0, true);
        let old = s.pump(ms(0)).unwrap();
        let mut c = context();
        c.project = 2;
        c.moving = true;
        s.observe(c.clone(), 1., false, ms(400), true);
        let new = s.pump(ms(400)).unwrap();
        assert!(!new.size.is_full);
        assert!(!s.complete(old, true, true));
        assert!(s.complete(new, true, true));
        assert!(s.deadline(ms(500)).is_none());
        s.reset();
        c.moving = false;
        c.viewport = None;
        s.observe(c, 1., false, ms(600), true);
        assert!(s.pump(ms(1000)).is_none());
        assert!(s.deadline(ms(1000)).is_none());
    }
    #[test]
    fn deadlines_are_absolute_and_full_does_not_regress() {
        let mut s = Scheduler::default();
        observe(&mut s, 0, true);
        let first = s.pump(ms(0)).unwrap();
        observe(&mut s, 80, false);
        s.complete(first, true, true);
        assert_eq!(s.deadline(ms(80)), Some(ms(220)));
        observe(&mut s, 200, true);
        let redundant = s.pump(ms(200)).unwrap();
        s.complete(redundant, true, true);
        assert_eq!(s.deadline(ms(299)), Some(ms(1)));
        assert!(s.pump(ms(299)).is_none());
        let full = s.pump(ms(300)).unwrap();
        assert!(full.size.is_full);
        s.complete(full, true, true);
        observe(&mut s, 500, true);
        let repeat = s.pump(ms(500)).unwrap();
        assert!(repeat.size.is_full && !repeat.nearest);
    }

    #[test]
    // spectra-scenario: preview-rendering / Full frame is not replaced by stale refine
    fn late_low_refine_cannot_replace_full_and_reset_discards_both_slots() {
        let mut s = Scheduler::default();
        s.observe(context(), 1., true, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        s.complete(first, false, true);
        let low = s.pump(ms(120)).unwrap();
        let mut c = context();
        c.quality = QualityPolicy::Full;
        s.observe(c.clone(), 1., true, ms(130), true);
        let full = s.pump(ms(130)).unwrap();
        assert!(full.size.is_full);
        assert!(s.complete(full, true, true));
        assert!(!s.complete(low, true, true));
        s.observe(c, 2., true, ms(140), true);
        let pending = s.pump(ms(140)).unwrap();
        s.reset();
        observe(&mut s, 150, true);
        let new = s.pump(ms(150)).unwrap();
        assert!(!s.complete(pending, true, true));
        assert!(s.pump(ms(160)).is_none());
        assert!(s.complete(new, true, true));
    }

    #[test]
    fn superseded_refine_cannot_replace_newer_main() {
        let mut s = Scheduler::default();
        s.observe(context(), 1., true, ms(0), true);
        let first = s.pump(ms(0)).unwrap();
        s.complete(first, false, true);
        let refine = s.pump(ms(120)).unwrap();
        s.observe(context(), 1., true, ms(130), true);
        let newer = s.pump(ms(130)).unwrap();
        assert!(s.complete(newer, true, true));
        assert!(!s.complete(refine, true, true));
    }
}
