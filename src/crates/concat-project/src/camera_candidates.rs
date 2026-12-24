// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only virtual-camera planning from C1 targets and an S3 choice.
//!
//! This module plans how a camera could move, or stay still, for a shot
//! whose target identity and half-open visibility already come from
//! [`crate::ui_targets`] and whose strategy was already chosen elsewhere.
//! It relocates no target, re-masks nothing, invents no coordinate or
//! time mapping, writes no timeline and renders nothing. Every rectangle
//! here is in `output-frame` pixels; the caller supplies the picture's
//! fitted rect (see [`crate::mask_rect`]) and the source picture state
//! (crop, flips, retime) as observed, in that one space, so no conversion
//! is redone here.

use crate::mask_rect::MaskRect;
use crate::ui_targets::Target;
use crate::video_evidence::TickRange;

/// A displacement in `output-frame` pixels: `dx` across, `dy` down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Displacement {
    /// Across, in output-frame pixels.
    pub dx: f64,
    /// Down, in output-frame pixels.
    pub dy: f64,
}

/// The shape of added camera motion a candidate proposes. There is no
/// orbit kind: with planar layers an orbit can only ever be reported as
/// a planar displacement ([`MotionKind::Pan`]) or refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// Camera does not move; only the subject moves in the frame.
    Locked,
    /// Camera moves with the subject.
    Follow,
    /// View narrows toward the target.
    PushIn,
    /// View widens away from the target.
    PullOut,
    /// Camera translates sideways; also the honest planar form of an
    /// orbit over flat layers.
    Pan,
    /// Camera stays where it is for this interval.
    Hold,
    /// Camera returns to the full fitted picture.
    Return,
}

/// How a push-in or pull-out magnifies. A flat enlargement is only ever
/// [`ZoomKind::Digital`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomKind {
    /// Planar enlargement of the recorded picture.
    Digital,
    /// Declared optical zoom of the source lens.
    Optical,
    /// Declared true dolly movement through real depth.
    Dolly,
}

/// What the caller wants planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestedMove {
    /// One of the named camera motions.
    Motion(MotionKind),
    /// A (true) orbit, which flat layers can never honestly supply.
    Orbit,
}

/// The C1 answer for the target, consumed as-is. Map
/// `ui_targets::Resolution::Found` to `Identified`, `Ambiguous` to
/// `Ambiguous` and `Missing` to `Missing`; stale identities are never
/// re-derived here.
pub enum TargetInput<'a> {
    /// Exactly one identified C1 target.
    Identified(&'a Target),
    /// Several targets could be meant.
    Ambiguous,
    /// No such target in the C1 index.
    Missing,
}

/// An already-approved safe composition the plan may fall back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeComposition {
    /// Whether the fallback is approved for this shot.
    pub approved: bool,
}

/// Source picture state the caller observed (in `output-frame` terms).
/// Carried onto every candidate so a candidate never pretends the
/// picture was uncropped, unflipped or unretimed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceState {
    /// The picture is cropped.
    pub cropped: bool,
    /// The picture is mirrored left-to-right.
    pub flipped_h: bool,
    /// The picture is mirrored top-to-bottom.
    pub flipped_v: bool,
    /// The picture plays under a speed curve / retime.
    pub retimed: bool,
}

/// One planning request. All rectangles are `output-frame` pixels.
pub struct Request<'a> {
    /// Whether the caller may see this target at all. When false the
    /// answer is [`Plan::Unavailable`], identical to a missing target.
    pub authorised: bool,
    /// The C1 target answer, taken as-is.
    pub target: TargetInput<'a>,
    /// Half-open tick interval to plan for; must lie inside the
    /// target's C1 visibility.
    pub interval: TickRange,
    /// The motion the caller wants planned.
    pub requested: RequestedMove,
    /// Magnification: above 1 pushes in, below 1 pulls out, 1 is none.
    pub zoom: f64,
    /// Zoom kind the caller claims; downgraded to digital when the
    /// material cannot honestly supply it.
    pub declared_zoom: ZoomKind,
    /// Whether the source lens can optically zoom.
    pub optical_capable: bool,
    /// Whether true dolly movement through depth is possible.
    pub dolly_capable: bool,
    /// Available 2D/depth layers in the material.
    pub depth_layers: u32,
    /// Layers an orbit would need; named in a refusal.
    pub required_layers: u32,
    /// Motion already in the source (the subject's own displacement),
    /// reported separately from any added camera motion.
    pub source_displacement: Displacement,
    /// Sideways camera translation for a [`MotionKind::Pan`].
    pub pan: Displacement,
    /// The view window in effect before planning, within `fitted`.
    pub current_viewport: MaskRect,
    /// The media picture fitted into the output frame, pixels.
    pub fitted: MaskRect,
    /// Output frame size in pixels.
    pub output: (u32, u32),
    /// Consent-option rectangles that must stay fully visible.
    pub consent_options: &'a [MaskRect],
    /// Other required-context rectangles (including masked content's
    /// extent) that must stay fully inside the planned view.
    pub required_context: &'a [MaskRect],
    /// Caption band that must stay fully inside the planned view.
    pub captions: Option<MaskRect>,
    /// Observed source picture state (crop/flip/retime).
    pub source_state: SourceState,
    /// Approved safe composition to fall back to, when one exists.
    pub safe: Option<SafeComposition>,
    /// Resolution cap declared by the caller, reported unchanged.
    pub resolution_cap: (u32, u32),
    /// Upper bound on candidates returned; at least 1.
    pub max_candidates: usize,
    /// Cost charged per candidate, declared by the caller.
    pub cost_per_candidate: u32,
}

/// One planned, reviewable camera candidate. Planning only: nothing
/// here writes a timeline or renders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    /// The added camera motion's kind.
    pub kind: MotionKind,
    /// Zoom kind for push-in/pull-out; `None` otherwise. Flat
    /// enlargement is never [`ZoomKind::Dolly`].
    pub zoom: Option<ZoomKind>,
    /// Motion already in the source, reported separately.
    pub source_displacement: Displacement,
    /// Motion this plan would add. Exactly `(0, 0)` for a locked camera.
    pub camera_displacement: Displacement,
    /// C1 target key; 0 when no single target is identified.
    pub target_key: u64,
    /// Planned view window, `output-frame` pixels, inside `fitted`.
    pub viewport: MaskRect,
    /// Region guaranteed safe (inside the fitted picture and keeping
    /// the required context); here, the viewport itself.
    pub safe_zone: MaskRect,
    /// Resolution cap declared for this plan.
    pub resolution_cap: (u32, u32),
    /// Cost of this candidate.
    pub cost: u32,
    /// Static alternative always offered alongside a moving candidate.
    pub static_alternative: MotionKind,
    /// Half-open tick interval planned for.
    pub interval: TickRange,
    /// Observed source picture state, carried honestly.
    pub source_state: SourceState,
}

/// Why a candidate was refused instead of planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A declared bound, rectangle, displacement or zoom is unusable.
    InvalidRequest,
    /// Too few layers for the requested orbit; the missing layers are
    /// named, and no orbit is ever substituted.
    NeedsLayers {
        /// Layers the material has.
        available: u32,
        /// Layers an orbit would need.
        required: u32,
    },
    /// The target is no longer visible over the planned interval and
    /// no approved safe composition exists.
    TargetLost,
    /// The target is ambiguous and no approved safe composition exists.
    AmbiguousTarget,
    /// The planned view would cover a consent option.
    ConsentCovered,
    /// The planned view would lose required context (or leave the
    /// fitted picture).
    ContextLost,
}

/// The answer to one planning request.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Bounded candidates in fixed order: the requested motion first,
    /// then its static alternative when the bound allows.
    Candidates {
        /// Planned candidates, at most the caller's bound.
        candidates: Vec<Candidate>,
        /// Resolution cap declared by the caller.
        resolution_cap: (u32, u32),
        /// Total declared cost of the returned candidates.
        total_cost: u32,
    },
    /// The approved safe (static, full fitted picture) composition,
    /// used when the target is lost or ambiguous.
    SafeComposition {
        /// The static safe candidate.
        candidate: Candidate,
        /// Resolution cap declared by the caller.
        resolution_cap: (u32, u32),
        /// Cost of the safe candidate.
        cost: u32,
    },
    /// Planning refused, with the reason named.
    Refused {
        /// Why no candidate is offered.
        reason: Refusal,
    },
    /// Not authorised, or no such target. Carries nothing, and is
    /// identical either way, so existence is never leaked.
    Unavailable,
}

/// Plans one shot's camera candidates. Pure and deterministic: the same
/// request always gives the same plan.
///
/// An unauthorised or missing target answers [`Plan::Unavailable`]
/// before anything else. A lost or ambiguous target falls back to an
/// approved safe composition, or stops. A push-in that would cover a
/// consent option or lose required context is refused rather than
/// planned. Flat material is never labelled dolly or orbit.
pub fn plan(request: &Request<'_>) -> Plan {
    // Privacy first, before any declaration is even examined: an
    // unauthorised caller and a missing target get the identical
    // answer, so existence is never leaked.
    if !request.authorised || matches!(request.target, TargetInput::Missing) {
        return Plan::Unavailable;
    }
    if !valid_request(request) {
        return refused(Refusal::InvalidRequest);
    }
    let target = match &request.target {
        TargetInput::Identified(target) => Some(*target),
        TargetInput::Ambiguous => None,
        TargetInput::Missing => return Plan::Unavailable,
    };
    let target = match target {
        Some(target) if visible_over(target, request.interval) => target,
        Some(target) => return fallback(request, target.key, Refusal::TargetLost),
        None => return fallback(request, 0, Refusal::AmbiguousTarget),
    };

    let (kind, viewport, camera_displacement, zoom) = match request.requested {
        RequestedMove::Orbit => {
            if request.depth_layers < request.required_layers {
                return refused(Refusal::NeedsLayers {
                    available: request.depth_layers,
                    required: request.required_layers,
                });
            }
            // Enough layers to approximate honestly: planar displacement
            // only, never an orbit kind.
            let viewport = shifted(request.current_viewport, request.pan);
            (MotionKind::Pan, viewport, request.pan, None)
        }
        RequestedMove::Motion(kind) => match kind {
            MotionKind::Locked | MotionKind::Hold => (
                kind,
                request.current_viewport,
                Displacement { dx: 0.0, dy: 0.0 },
                None,
            ),
            MotionKind::Follow => (
                kind,
                shifted(request.current_viewport, request.source_displacement),
                request.source_displacement,
                None,
            ),
            MotionKind::Pan => (
                kind,
                shifted(request.current_viewport, request.pan),
                request.pan,
                None,
            ),
            MotionKind::Return => (kind, request.fitted, returning(request), None),
            MotionKind::PushIn | MotionKind::PullOut => {
                let viewport = zoomed_viewport(request, target);
                let viewport_centre = centre_of(viewport);
                let current_centre = centre_of(request.current_viewport);
                (
                    kind,
                    viewport,
                    Displacement {
                        dx: viewport_centre.0 - current_centre.0,
                        dy: viewport_centre.1 - current_centre.1,
                    },
                    Some(effective_zoom(request)),
                )
            }
        },
    };

    if !inside(viewport, request.fitted) {
        return refused(Refusal::ContextLost);
    }
    if request
        .consent_options
        .iter()
        .any(|rect| !inside(*rect, viewport))
    {
        return refused(Refusal::ConsentCovered);
    }
    let caption_lost = request.captions.is_some_and(|band| !inside(band, viewport));
    if caption_lost
        || request
            .required_context
            .iter()
            .any(|rect| !inside(*rect, viewport))
    {
        return refused(Refusal::ContextLost);
    }

    let make = |kind: MotionKind,
                zoom: Option<ZoomKind>,
                camera_displacement: Displacement,
                view: MaskRect|
     -> Candidate {
        Candidate {
            kind,
            zoom,
            source_displacement: request.source_displacement,
            camera_displacement,
            target_key: target.key,
            viewport: view,
            safe_zone: view,
            resolution_cap: request.resolution_cap,
            cost: request.cost_per_candidate,
            static_alternative: MotionKind::Locked,
            interval: request.interval,
            source_state: request.source_state,
        }
    };
    let mut candidates = vec![make(kind, zoom, camera_displacement, viewport)];
    if kind != MotionKind::Locked && candidates.len() < request.max_candidates {
        candidates.push(make(
            MotionKind::Return,
            None,
            returning(request),
            request.fitted,
        ));
    }
    candidates.truncate(request.max_candidates);
    let Some(total_cost) = request
        .cost_per_candidate
        .checked_mul(candidates.len() as u32)
    else {
        return refused(Refusal::InvalidRequest);
    };
    Plan::Candidates {
        candidates,
        resolution_cap: request.resolution_cap,
        total_cost,
    }
}

fn refused(reason: Refusal) -> Plan {
    Plan::Refused { reason }
}

/// The approved safe composition, or a refusal naming why planning stopped.
fn fallback(request: &Request<'_>, target_key: u64, reason: Refusal) -> Plan {
    match request.safe {
        Some(SafeComposition { approved: true }) => Plan::SafeComposition {
            candidate: Candidate {
                kind: MotionKind::Locked,
                zoom: None,
                source_displacement: request.source_displacement,
                camera_displacement: Displacement { dx: 0.0, dy: 0.0 },
                target_key,
                viewport: request.fitted,
                safe_zone: request.fitted,
                resolution_cap: request.resolution_cap,
                cost: request.cost_per_candidate,
                static_alternative: MotionKind::Locked,
                interval: request.interval,
                source_state: request.source_state,
            },
            resolution_cap: request.resolution_cap,
            cost: request.cost_per_candidate,
        },
        _ => refused(reason),
    }
}

/// The camera displacement from the current viewport back to the fitted
/// picture: zero only when the view already is the whole fitted picture.
fn returning(request: &Request<'_>) -> Displacement {
    let fitted = centre_of(request.fitted);
    let current = centre_of(request.current_viewport);
    Displacement {
        dx: fitted.0 - current.0,
        dy: fitted.1 - current.1,
    }
}

/// Whether the C1 target is visible over the whole half-open interval.
fn visible_over(target: &Target, interval: TickRange) -> bool {
    target
        .intervals
        .iter()
        .any(|visible| visible.start <= interval.start && interval.end <= visible.end)
}

/// Every caller declaration usable, before any geometry is planned.
fn valid_request(request: &Request<'_>) -> bool {
    if request.output.0 == 0
        || request.output.1 == 0
        || request.resolution_cap.0 == 0
        || request.resolution_cap.1 == 0
        || request.max_candidates == 0
        || request.interval.end <= request.interval.start
        || !request.zoom.is_finite()
        || request.zoom <= 0.0
        || !finite(request.source_displacement)
        || !finite(request.pan)
    {
        return false;
    }
    let frame = MaskRect {
        x0: 0.0,
        y0: 0.0,
        x1: f64::from(request.output.0),
        y1: f64::from(request.output.1),
    };
    if !valid_rect(request.fitted)
        || !inside(request.fitted, frame)
        || !valid_rect(request.current_viewport)
        || !inside(request.current_viewport, request.fitted)
    {
        return false;
    }
    let in_frame = |rect: MaskRect| valid_rect(rect) && inside(rect, frame);
    if !request.consent_options.iter().all(|rect| in_frame(*rect))
        || !request.required_context.iter().all(|rect| in_frame(*rect))
        || !request.captions.is_none_or(in_frame)
    {
        return false;
    }
    if let TargetInput::Identified(target) = &request.target
        && (!target.centre.x.is_finite()
            || !target.centre.y.is_finite()
            || !(0.0..=1.0).contains(&target.centre.x)
            || !(0.0..=1.0).contains(&target.centre.y))
    {
        return false;
    }
    match request.requested {
        RequestedMove::Orbit => request.required_layers > 0,
        RequestedMove::Motion(MotionKind::Locked | MotionKind::Hold) => request.zoom == 1.0,
        RequestedMove::Motion(MotionKind::Follow | MotionKind::Pan | MotionKind::Return) => {
            request.zoom == 1.0
        }
        RequestedMove::Motion(MotionKind::PushIn) => request.zoom > 1.0,
        RequestedMove::Motion(MotionKind::PullOut) => request.zoom < 1.0,
    }
}

fn finite(displacement: Displacement) -> bool {
    displacement.dx.is_finite() && displacement.dy.is_finite()
}

fn valid_rect(rect: MaskRect) -> bool {
    rect.x0.is_finite()
        && rect.y0.is_finite()
        && rect.x1.is_finite()
        && rect.y1.is_finite()
        && rect.x1 > rect.x0
        && rect.y1 > rect.y0
}

/// Whether `inner` lies fully inside `outer` (a hair of tolerance for
/// caller-side rounding at a shared edge).
fn inside(inner: MaskRect, outer: MaskRect) -> bool {
    const EPS: f64 = 1e-9;
    inner.x0 >= outer.x0 - EPS
        && inner.y0 >= outer.y0 - EPS
        && inner.x1 <= outer.x1 + EPS
        && inner.y1 <= outer.y1 + EPS
}

fn centre_of(rect: MaskRect) -> (f64, f64) {
    ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0)
}

fn shifted(rect: MaskRect, displacement: Displacement) -> MaskRect {
    MaskRect {
        x0: rect.x0 + displacement.dx,
        y0: rect.y0 + displacement.dy,
        x1: rect.x1 + displacement.dx,
        y1: rect.y1 + displacement.dy,
    }
}

/// The zoom kind the material can honestly carry: a claimed dolly needs
/// declared depth movement through layers, claimed optical needs the
/// lens; everything else is a planar digital enlargement.
fn effective_zoom(request: &Request<'_>) -> ZoomKind {
    match request.declared_zoom {
        ZoomKind::Dolly if request.dolly_capable && request.depth_layers >= 2 => ZoomKind::Dolly,
        ZoomKind::Optical if request.optical_capable => ZoomKind::Optical,
        _ => ZoomKind::Digital,
    }
}

/// The view window for a push-in/pull-out: the fitted picture scaled by
/// `1/zoom` about the C1 target centre (a frame fraction, converted
/// once against the declared output size), clamped inside the fitted
/// picture so it can never invent picture beyond the letterbox.
fn zoomed_viewport(request: &Request<'_>, target: &Target) -> MaskRect {
    let fitted = request.fitted;
    let width = ((fitted.x1 - fitted.x0) / request.zoom).min(fitted.x1 - fitted.x0);
    let height = ((fitted.y1 - fitted.y0) / request.zoom).min(fitted.y1 - fitted.y0);
    let place = |centre_px: f64, low: f64, high: f64, size: f64| -> f64 {
        let half = size / 2.0;
        centre_px.clamp(low + half, high - half) - half
    };
    let centre_x = target.centre.x * f64::from(request.output.0);
    let centre_y = target.centre.y * f64::from(request.output.1);
    let x0 = place(centre_x, fitted.x0, fitted.x1, width);
    let y0 = place(centre_y, fitted.y0, fitted.y1, height);
    MaskRect {
        x0,
        y0,
        x1: x0 + width,
        y1: y0 + height,
    }
}

#[cfg(test)]
mod tests;
