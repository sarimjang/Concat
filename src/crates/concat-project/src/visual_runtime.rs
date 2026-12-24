// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! M2 `composition-visual-runtime`: the pure, bounded evaluation layer.
//!
//! This module is the `concat-project` slice of M2: module clocks over the
//! core's checked wide time ([`Time128`]) and the shared core
//! [`concat_core::SpeedCurve`], native-PTS selection, the contained
//! module-main envelope, a closed linked-transport handoff, resolved-IR
//! construction over the M1 graph, and the isolated-picture geometry /
//! colour / group-opacity oracles plus cache and admission identities.
//!
//! It deliberately does **not** claim the parts that live elsewhere:
//! there is no GPU/host renderer, font shaping, decoder, Project
//! instance writer (M3), or executor (M5) here. Discovery says so.
//! Ordinary `timelineTime`/`sourceTime`/`clipFraction` mapping and the
//! ordinary frame grid are untouched: every conversion below is
//! module-only, versioned (`sdr-rgba-module-time-v3` /
//! `module-wide-map-v1`), and refuses rather than approximating.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use concat_core::animate::bezier_y_at_x;
use concat_core::{Enclosure, SpeedCurve, WideTimeError, picture};
use serde::{Deserialize, Serialize};

/// The name module code uses for [`Time128`].
pub use concat_core::Time128 as WideTime;
pub use concat_core::picture::srgb_to_linear;
pub use concat_core::{Interval, Ratio128, Time128};

use crate::modules::{
    Binding, ColorInterpretation, Definition, DimSource, ImageColor, Limits, MaskNumbers,
    ModuleError, Node, OutputDecl, OutputType, ParameterType, PictureMask, Placement, Scope,
    SurfaceDecl, TextAlign, TextBasic, Unit, Values, brief, default_values,
};

mod draw;
mod evaluate;
mod evidence;
mod mask;
mod moment;
mod prepare;
mod records;
mod wire;

pub use evaluate::{Evaluated, FrameRef, Sample, Transparent, VideoSample};
pub use evidence::{
    Decoder, DecoderBackend, EditSegment, PresentationEvidence, PresentedStream, StreamKey,
    TerminalDuration, TerminalSource,
};
pub use mask::ResolvedMask;
pub(crate) use mask::{Known, check_mask};
pub use moment::{ClockSample, Moment, inverse_through};
pub use prepare::{Prepared, SampleContext, default_temporal_error};
pub(crate) use records::read_envelope;
pub use records::{
    ClockMap, ClockRecord, CurvePoint, Envelope2, Interpolation, LeafTiming, RecordRef,
    WireInterval,
};
pub use wire::{WireRatio, WireTime};

/// The v3 runtime profile these pure-time pieces are being built for. It
/// is not executable yet; see [`visual_capabilities`].
pub const PROFILE_V3: &str = "sdr-rgba-module-time-v3";
/// The v3 numeric version (`module-wide-map-v1`).
pub const NUMERIC_VERSION: &str = "module-wide-map-v1";

/// Why a visual-runtime operation was refused. `code` is the stable
/// diagnostic family; messages carry the located detail.
#[derive(Debug, Clone, PartialEq)]
pub enum VisualError {
    /// A time value is not in canonical form, or an interval is empty.
    NonCanonical(String),
    /// A checked operation left the supported `Time128` domain.
    NumericRepresentability(String),
    /// A numeric bound (precision/work) was exceeded; never approximated.
    NumericPrecisionLimit(String),
    /// A value is outside its declared domain.
    InvalidValue(String),
    /// Presentation evidence is missing, ambiguous or contradictory.
    PresentationEvidence(String),
    /// A sample lies outside declared coverage.
    Coverage(String),
    /// An M1 definition refused during IR resolution.
    Module(ModuleError),
    /// A capability this layer does not provide (located, never silent).
    UnsupportedCapability(String),
    /// A configured finite limit was exceeded.
    ResourceLimit(&'static str),
    /// Text layout overflowed its box in wrap/error mode.
    LayoutOverflow(String),
}

impl VisualError {
    /// The stable diagnostic family name.
    pub fn code(&self) -> &'static str {
        match self {
            VisualError::NonCanonical(_) => "nonCanonicalTime",
            VisualError::NumericRepresentability(_) => "numericRepresentability",
            VisualError::NumericPrecisionLimit(_) => "numericPrecisionLimit",
            VisualError::InvalidValue(_) => "invalidValue",
            VisualError::PresentationEvidence(_) => "presentationEvidence",
            VisualError::Coverage(_) => "coverage",
            VisualError::Module(e) => e.code(),
            VisualError::UnsupportedCapability(_) => "unsupportedCapability",
            VisualError::ResourceLimit(_) => "resourceLimit",
            VisualError::LayoutOverflow(_) => "layoutOverflow",
        }
    }

    /// The same refusal led by where it was found. A limit stays bare.
    pub(crate) fn at(self, place: &str) -> Self {
        let led = |message: String| format!("{place}: {message}");
        match self {
            VisualError::NonCanonical(m) => VisualError::NonCanonical(led(m)),
            VisualError::NumericRepresentability(m) => representability(led(m)),
            VisualError::NumericPrecisionLimit(m) => VisualError::NumericPrecisionLimit(led(m)),
            VisualError::InvalidValue(m) => invalid(led(m)),
            VisualError::PresentationEvidence(m) => VisualError::PresentationEvidence(led(m)),
            VisualError::Coverage(m) => VisualError::Coverage(led(m)),
            VisualError::Module(e) => VisualError::Module(e.at(place)),
            VisualError::UnsupportedCapability(m) => VisualError::UnsupportedCapability(led(m)),
            VisualError::LayoutOverflow(m) => VisualError::LayoutOverflow(led(m)),
            limit @ VisualError::ResourceLimit(_) => limit,
        }
    }
}

impl std::fmt::Display for VisualError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VisualError::NonCanonical(m)
            | VisualError::NumericRepresentability(m)
            | VisualError::NumericPrecisionLimit(m)
            | VisualError::InvalidValue(m)
            | VisualError::PresentationEvidence(m)
            | VisualError::Coverage(m)
            | VisualError::UnsupportedCapability(m)
            | VisualError::LayoutOverflow(m) => f.write_str(m),
            VisualError::Module(e) => write!(f, "{e}"),
            VisualError::ResourceLimit(what) => write!(f, "resource limit exceeded: {what}"),
        }
    }
}

impl std::error::Error for VisualError {}

impl From<WideTimeError> for VisualError {
    fn from(error: WideTimeError) -> Self {
        match error {
            WideTimeError::NonCanonical(m) => VisualError::NonCanonical(m),
            WideTimeError::NumericRepresentability(m) => VisualError::NumericRepresentability(m),
            WideTimeError::InvalidValue(m) => VisualError::InvalidValue(m),
        }
    }
}

fn invalid(message: impl Into<String>) -> VisualError {
    VisualError::InvalidValue(message.into())
}
fn representability(message: impl Into<String>) -> VisualError {
    VisualError::NumericRepresentability(message.into())
}

// ---------------------------------------------------------------------
// Module clocks.

#[derive(Debug, Clone, PartialEq)]
enum ClockKind {
    Rate {
        rate: Ratio128,
    },
    Curve {
        curve: SpeedCurve,
        /// [`SpeedCurve::speeds`], which every error goes by.
        speeds: Enclosure,
    },
}

/// A bounded, forward module clock: caller-local `[0, duration]` (closed
/// for editing) maps into a content span. Sampling uses the half-open
/// interior. Edits never rewrite authored keys or the span.
#[derive(Debug, Clone, PartialEq)]
pub struct Clock {
    span: Interval,
    /// How long `kind` itself takes to play the span.
    duration: WideTime,
    kind: ClockKind,
    /// The duration of each scale over that, innermost first. A flat list,
    /// so that a long chain of them is never a deep recursion.
    scales: Vec<WideTime>,
}

impl Clock {
    /// Constant rational rate in `[1/16, 16]`; duration is the exact
    /// quotient `span_len / rate`.
    pub fn rate(span: Interval, rate: Ratio128) -> Result<Self, VisualError> {
        let bound = |num, den| Ratio128::new(num, den).expect("ratio literals are canonical");
        if rate < bound(1, 16) || rate > bound(16, 1) {
            return Err(invalid("constant rate outside [1/16, 16]"));
        }
        let duration = span.len()?.checked_div_ratio(rate)?;
        if duration <= WideTime::ZERO {
            return Err(invalid("non-positive derived duration"));
        }
        Ok(Clock {
            span,
            duration,
            kind: ClockKind::Rate { rate },
            scales: Vec::new(),
        })
    }

    /// Curve clock over `span`, for [`Clock::curve_strict`] only: a built
    /// `SpeedCurve` no longer shows whether the engine tidied it, so the
    /// authored points must have been checked before this is reached.
    /// Duration is `Dec128(RN(len) / mean)` per the pinned rule.
    fn curve(span: Interval, curve: SpeedCurve) -> Result<Self, VisualError> {
        validate_strict_curve(&curve)?;
        let mean = curve.mean();
        if !mean.is_finite() || mean <= 0.0 {
            return Err(VisualError::NumericPrecisionLimit(
                "curve mean is not positive finite".into(),
            ));
        }
        let len_f64 = span.len()?.to_f64_rn()?;
        let duration_f64 = len_f64 / mean;
        if !duration_f64.is_finite() || duration_f64 <= 0.0 {
            return Err(VisualError::NumericPrecisionLimit(
                "curve duration is not positive finite".into(),
            ));
        }
        let duration = WideTime::from_f64_dec(duration_f64)?;
        let speeds = curve.speeds();
        Ok(Clock {
            span,
            duration,
            kind: ClockKind::Curve { curve, speeds },
            scales: Vec::new(),
        })
    }

    /// Curve clock from *raw* authoring points. Strictness lives here:
    /// endpoints exactly 0/1, strictly increasing x, speeds in
    /// `[1/16, 16]`, slopes finite and unchanged by the engine's
    /// monotone holding — anything else refuses instead of being
    /// silently sorted/clamped/anchored into a different curve.
    ///
    /// ```
    /// use concat_project::visual_runtime::{Clock, Interval, WideTime};
    /// let span = Interval::new(WideTime::ZERO, WideTime::from_int(8)).unwrap();
    /// assert!(Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 3.0)], None).is_ok());
    /// ```
    ///
    /// A curve the engine already built cannot skip those checks:
    ///
    /// ```compile_fail,E0624
    /// use concat_project::visual_runtime::{Clock, Interval, WideTime};
    /// let span = Interval::new(WideTime::ZERO, WideTime::from_int(8)).unwrap();
    /// let built = concat_core::SpeedCurve::new(&[(0.0, 1.0), (1.0, 3.0)]).unwrap();
    /// let _ = Clock::curve(span, built);
    /// ```
    pub fn curve_strict(
        span: Interval,
        points: &[(f64, f64)],
        slopes: Option<&[f64]>,
    ) -> Result<Self, VisualError> {
        if points.len() < 2 {
            return Err(invalid("curve needs at least two authoring points"));
        }
        if points[0].0 != 0.0 || points[points.len() - 1].0 != 1.0 {
            return Err(invalid("curve endpoints must be exactly 0 and 1"));
        }
        for pair in points.windows(2) {
            if pair[1].0.partial_cmp(&pair[0].0) != Some(Ordering::Greater) {
                return Err(invalid("curve x must be strictly increasing"));
            }
        }
        for &(x, speed) in points {
            if !x.is_finite()
                || !speed.is_finite()
                || !(SpeedCurve::MIN_SPEED..=SpeedCurve::MAX_SPEED).contains(&speed)
            {
                return Err(invalid("curve point outside finite [1/16, 16] domain"));
            }
        }
        let slopes_bad =
            slopes.is_some_and(|s| s.len() != points.len() || s.iter().any(|v| !v.is_finite()));
        if slopes_bad {
            return Err(invalid("curve slopes must be finite, one per point"));
        }
        let curve = SpeedCurve::with_slopes(points, slopes)
            .ok_or_else(|| invalid("curve construction failed"))?;
        if curve.points() != points
            || curve.slopes().map(|s| s.to_vec()) != slopes.map(|s| s.to_vec())
        {
            return Err(invalid(
                "engine normalization would alter the authored curve",
            ));
        }
        Clock::curve(span, curve)
    }

    /// Duration-scale map over the prior clock's span: forward evaluates
    /// `prior((u / target) * prior_duration)`, inverse reverses it. The
    /// content span is unchanged.
    pub fn scale(mut prior: Clock, target_duration: WideTime) -> Result<Self, VisualError> {
        if target_duration <= WideTime::ZERO {
            return Err(invalid("scale target duration must be positive"));
        }
        prior.scales.push(target_duration);
        Ok(prior)
    }

    /// The content span this clock maps into.
    pub fn span(&self) -> Interval {
        self.span
    }
    /// The caller-local playback duration.
    pub fn duration(&self) -> WideTime {
        self.scales.last().copied().unwrap_or(self.duration)
    }

    /// Closed forward map: caller-local `u in [0, duration]` to content
    /// time. Both ends are exact: `0` maps to the span start and
    /// `duration` to the closed span end (editing).
    pub fn forward(&self, u: WideTime) -> Result<WideTime, VisualError> {
        let duration = self.duration();
        if u < WideTime::ZERO || u > duration {
            return Err(VisualError::Coverage(format!(
                "caller-local {u:?} outside [0, {duration:?}]"
            )));
        }
        if u == duration {
            return Ok(self.span.end());
        }
        let (offset, _) = self.played(u, 0.0)?;
        Ok(self.span.start().checked_add(offset)?)
    }

    /// Closed inverse map: content time in `[span.start, span.end]` to
    /// caller-local time.
    pub fn inverse(&self, content: WideTime) -> Result<WideTime, VisualError> {
        let at = self.inverse_from(WideTime::ZERO, Moment::exact(content))?;
        Ok(at.time)
    }

    /// What a message says of it, asked for `time`.
    fn asked(&self, time: WideTime) -> String {
        let speed = match &self.kind {
            ClockKind::Rate { rate } => format!("rate {rate:?}"),
            ClockKind::Curve { .. } => "a speed curve".to_owned(),
        };
        let (content, long) = (self.span, self.duration());
        format!("at moduleTime {time:?}, {speed}, {long:?} long, content {content:?}")
    }
}

fn wt_ratio(num: i128, den: i128) -> WideTime {
    WideTime::new(num, den).expect("ratio literals are canonical")
}

fn validate_strict_curve(curve: &SpeedCurve) -> Result<(), VisualError> {
    let points = curve.points();
    if points.len() < 2 {
        return Err(invalid("curve needs at least two points"));
    }
    if points[0].0 != 0.0 || points[points.len() - 1].0 != 1.0 {
        return Err(invalid(
            "curve endpoints must be exactly 0 and 1 (strict normalization)",
        ));
    }
    for pair in points.windows(2) {
        if pair[1].0.partial_cmp(&pair[0].0) != Some(Ordering::Greater) {
            return Err(invalid("curve x must be strictly increasing"));
        }
    }
    for &(x, speed) in points {
        if !x.is_finite()
            || !speed.is_finite()
            || !(SpeedCurve::MIN_SPEED..=SpeedCurve::MAX_SPEED).contains(&speed)
        {
            return Err(invalid("curve point outside finite [1/16, 16] domain"));
        }
    }
    if let Some(slopes) = curve.slopes() {
        if slopes.len() != points.len() || slopes.iter().any(|s| !s.is_finite()) {
            return Err(invalid("curve slopes must be finite, one per point"));
        }
        // Rebuilding must reproduce the curve exactly; if the engine's
        // monotone holding would change any slope, this curve is not in
        // strict normalized form and refuses.
        let rebuilt = SpeedCurve::with_slopes(points, Some(slopes))
            .ok_or_else(|| invalid("curve rebuild failed"))?;
        if rebuilt.points() != points || rebuilt.slopes() != curve.slopes() {
            return Err(invalid("curve is not in strict normalized form"));
        }
    } else {
        let rebuilt = SpeedCurve::new(points).ok_or_else(|| invalid("curve rebuild failed"))?;
        if rebuilt.points() != points {
            return Err(invalid("curve is not in strict normalized form"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Output instants and membership.

/// The exact output instant `origin + n / rate` (checked). Canonical
/// placement is never snapped to an output grid.
pub fn output_instant(origin: WideTime, rate: Ratio128, n: u64) -> Result<WideTime, VisualError> {
    if rate.num() <= 0 {
        return Err(invalid("output rate must be positive"));
    }
    let step = WideTime::new(i128::from(n), 1)?.checked_div_ratio(rate)?;
    Ok(origin.checked_add(step)?)
}

/// Half-open caller membership at an exact sample instant. A window that
/// has no positive duration, or whose end is not representable, refuses:
/// it is not an inactive one.
pub fn is_active(
    placement_start: WideTime,
    duration: WideTime,
    t: WideTime,
) -> Result<bool, VisualError> {
    if duration <= WideTime::ZERO {
        return Err(invalid("window duration must be positive"));
    }
    let end = placement_start.checked_add(duration)?;
    Ok(t >= placement_start && t < end)
}

// ---------------------------------------------------------------------
// Contained module-main envelope (v3 policy) and reconstruction.

/// The reconstructed canonical envelope `[start, start+duration)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope {
    /// Canonical start.
    pub start: WideTime,
    /// Canonical duration.
    pub duration: WideTime,
    /// The exact `1/60` floor (capped by parent) widened the request.
    pub floor_applied: bool,
    /// The request exceeded the parent and was capped.
    pub parent_cap_applied: bool,
    /// The canonical start differs from the requested start.
    pub start_shifted: bool,
}

/// Reconstruct the `module-main-contained-v1` envelope: exact rational
/// floor `1/60` capped by a positive parent, zero-width requests may
/// floor-expand, reversed requests refuse. The result is always
/// canonically contained in `parent` — no epsilon, no clamp folklore.
pub fn contained_envelope(
    parent: Interval,
    x: WideTime,
    y: WideTime,
) -> Result<Envelope, VisualError> {
    if y < x {
        return Err(invalid("envelope request end before start"));
    }
    let parent_len = parent.len()?;
    if parent_len <= WideTime::ZERO {
        return Err(invalid("parent duration must be positive"));
    }
    let floor_ref = wt_ratio(1, 60);
    let floor = floor_ref.min(parent_len);
    let request = y.checked_sub(x)?;
    let widened = request.max(floor);
    let parent_cap_applied = widened > parent_len;
    let duration = widened.min(parent_len);
    let latest_start = parent.end().checked_sub(duration)?;
    let start = x.min(latest_start).max(parent.start());
    Ok(Envelope {
        start,
        duration,
        floor_applied: request < floor,
        parent_cap_applied,
        start_shifted: start != x,
    })
}

/// A claimed envelope record. Validation recomputes every field from
/// `(parent, x, y)`; a forged claim refuses, however self-consistent
/// its flags look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvelopeRecord {
    /// Parent canonical window.
    pub parent: Interval,
    /// Requested start.
    pub x: WideTime,
    /// Requested end.
    pub y: WideTime,
    /// Claimed canonical duration.
    pub claimed_duration: WideTime,
    /// Claimed canonical start.
    pub claimed_start: WideTime,
    /// Claimed floor flag.
    pub claimed_floor_applied: bool,
    /// Claimed parent-cap flag.
    pub claimed_parent_cap_applied: bool,
    /// Claimed start-shift flag.
    pub claimed_start_shifted: bool,
}

impl EnvelopeRecord {
    /// Build a record carrying the reconstructed claims.
    pub fn new(parent: Interval, x: WideTime, y: WideTime) -> Result<Self, VisualError> {
        let env = contained_envelope(parent, x, y)?;
        Ok(EnvelopeRecord {
            parent,
            x,
            y,
            claimed_duration: env.duration,
            claimed_start: env.start,
            claimed_floor_applied: env.floor_applied,
            claimed_parent_cap_applied: env.parent_cap_applied,
            claimed_start_shifted: env.start_shifted,
        })
    }

    /// Recompute and compare every claimed field.
    pub fn validate(&self) -> Result<Envelope, VisualError> {
        let env = contained_envelope(self.parent, self.x, self.y)?;
        if env.duration != self.claimed_duration
            || env.start != self.claimed_start
            || env.floor_applied != self.claimed_floor_applied
            || env.parent_cap_applied != self.claimed_parent_cap_applied
            || env.start_shifted != self.claimed_start_shifted
        {
            return Err(invalid("envelope record does not reconstruct"));
        }
        Ok(env)
    }
}

// ---------------------------------------------------------------------
// Closed linked-transport handoff (affine operands over wide time).

/// One immutable affine main-timing operand: caller domain mapped to
/// content by `origin + rate * (t - domain.start)`.
///
/// ```
/// use concat_project::visual_runtime::{AffineOperand, Interval, Ratio128, WideTime};
/// let origin = WideTime::ZERO;
/// let domain = Interval::new(origin, WideTime::from_int(8)).unwrap();
/// let rate = Ratio128::new(2, 1).unwrap();
/// assert!(AffineOperand::new(domain, origin, rate).is_ok());
/// ```
///
/// Naming the fields instead would skip the check on the rate:
///
/// ```compile_fail,E0451
/// use concat_project::visual_runtime::{AffineOperand, Interval, Ratio128, WideTime};
/// let origin = WideTime::ZERO;
/// let domain = Interval::new(origin, WideTime::from_int(8)).unwrap();
/// let rate = Ratio128::new(2, 1).unwrap();
/// let _ = AffineOperand { domain, origin, rate };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AffineOperand {
    /// Caller domain window.
    domain: Interval,
    /// Content time at `domain.start`.
    origin: WideTime,
    /// Content-seconds per caller-second (positive).
    rate: Ratio128,
}

impl AffineOperand {
    /// Build an operand with a positive rate.
    pub fn new(domain: Interval, origin: WideTime, rate: Ratio128) -> Result<Self, VisualError> {
        if rate.num() <= 0 {
            return Err(invalid("operand rate must be positive"));
        }
        Ok(AffineOperand {
            domain,
            origin,
            rate,
        })
    }
    /// Forward map (closed domain).
    pub fn forward(&self, t: WideTime) -> Result<WideTime, VisualError> {
        if t < self.domain.start() || t > self.domain.end() {
            return Err(VisualError::Coverage(
                "operand forward outside domain".into(),
            ));
        }
        let offset = t
            .checked_sub(self.domain.start())?
            .checked_mul_ratio(self.rate)?;
        Ok(self.origin.checked_add(offset)?)
    }
    /// Inverse map (closed content range).
    pub fn inverse(&self, content: WideTime) -> Result<WideTime, VisualError> {
        let lo = self.forward(self.domain.start())?;
        let hi = self.forward(self.domain.end())?;
        if content < lo || content > hi {
            return Err(VisualError::Coverage(
                "operand inverse outside content range".into(),
            ));
        }
        let local = content
            .checked_sub(self.origin)?
            .checked_div_ratio(self.rate)?;
        Ok(self.domain.start().checked_add(local)?)
    }
}

/// The coverage-before-inverse continuous transport core:
/// `H0(t) = A^-1(A0 + ((B(t)-B0)/(B1-B0)) * (A1-A0))`, ratio-first,
/// every step checked wide arithmetic — never an average-rate warp.
pub fn transport_h0(
    before: &AffineOperand,
    after: &AffineOperand,
    t: WideTime,
) -> Result<WideTime, VisualError> {
    let b0 = before.forward(before.domain.start())?;
    let b1 = before.forward(before.domain.end())?;
    let a0 = after.forward(after.domain.start())?;
    let a1 = after.forward(after.domain.end())?;
    let bt = before.forward(t)?;
    let ratio = bt.checked_sub(b0)?.checked_div(b1.checked_sub(b0)?)?;
    let scaled = a0.checked_add(a1.checked_sub(a0)?.checked_mul_ratio(ratio)?)?;
    after.inverse(scaled)
}

/// Inverse of [`transport_h0`]:
/// `H0^-1(y) = B^-1(B0 + ((A(y)-A0)/(A1-A0)) * (B1-B0))`.
pub fn transport_h0_inverse(
    before: &AffineOperand,
    after: &AffineOperand,
    y: WideTime,
) -> Result<WideTime, VisualError> {
    let b0 = before.forward(before.domain.start())?;
    let b1 = before.forward(before.domain.end())?;
    let a0 = after.forward(after.domain.start())?;
    let a1 = after.forward(after.domain.end())?;
    let ay = after.forward(y)?;
    let ratio = ay.checked_sub(a0)?.checked_div(a1.checked_sub(a0)?)?;
    let scaled = b0.checked_add(b1.checked_sub(b0)?.checked_mul_ratio(ratio)?)?;
    before.inverse(scaled)
}

/// A closed transport aligning `H0` over an old module window into the
/// reconstructed contained envelope in the new parent window:
/// `H(t) = s + ((H0e(t)-q0)/(q1-q0)) * d`. Requires `q1 > q0` so the
/// underlying transport stays invertible; a collapsed request refuses
/// instead of being floored into fake reversibility.
#[derive(Debug, Clone, Copy)]
pub struct Transport {
    before: AffineOperand,
    after: AffineOperand,
    old_window: Interval,
    q0: WideTime,
    q1: WideTime,
    envelope: Envelope,
}

impl Transport {
    /// Build and reconstruct the transport, refusing collapsed spans.
    pub fn new(
        before: AffineOperand,
        after: AffineOperand,
        old_window: Interval,
        parent: Interval,
    ) -> Result<Self, VisualError> {
        let q0 = transport_h0(&before, &after, old_window.start())?;
        let q1 = transport_h0(&before, &after, old_window.end())?;
        if q1 <= q0 {
            return Err(VisualError::NumericPrecisionLimit(
                "transport span collapsed; not invertible".into(),
            ));
        }
        let envelope = contained_envelope(parent, q0, q1)?;
        Ok(Transport {
            before,
            after,
            old_window,
            q0,
            q1,
            envelope,
        })
    }

    /// The reconstructed canonical envelope.
    pub fn envelope(&self) -> Envelope {
        self.envelope
    }

    /// Final transport forward map over the old window (closed).
    pub fn forward(&self, t: WideTime) -> Result<WideTime, VisualError> {
        if t < self.old_window.start() || t > self.old_window.end() {
            return Err(VisualError::Coverage(
                "transport forward outside old window".into(),
            ));
        }
        let h0 = transport_h0(&self.before, &self.after, t)?;
        let ratio = h0
            .checked_sub(self.q0)?
            .checked_div(self.q1.checked_sub(self.q0)?)?;
        Ok(self
            .envelope
            .start
            .checked_add(self.envelope.duration.checked_mul_ratio(ratio)?)?)
    }

    /// Final transport inverse map over the new envelope (closed).
    pub fn inverse(&self, y: WideTime) -> Result<WideTime, VisualError> {
        let end = self.envelope.start.checked_add(self.envelope.duration)?;
        if y < self.envelope.start || y > end {
            return Err(VisualError::Coverage(
                "transport inverse outside new envelope".into(),
            ));
        }
        let ratio = y
            .checked_sub(self.envelope.start)?
            .checked_div(self.envelope.duration)?;
        let h0_value = self
            .q0
            .checked_add(self.q1.checked_sub(self.q0)?.checked_mul_ratio(ratio)?)?;
        transport_h0_inverse(&self.before, &self.after, h0_value)
    }
}

// ---------------------------------------------------------------------
// Scalar Curve / Repeat / Visibility pure semantics (runtime-profile).

/// How a segment moves from the key before it to its own.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tag", deny_unknown_fields, rename_all = "camelCase")]
pub enum Ease {
    /// Linear interpolation.
    #[serde(deserialize_with = "no_fields")]
    Linear,
    /// Cubic bezier with control points `(x1, y1)`, `(x2, y2)` between
    /// the fixed endpoints `(0,0)` and `(1,1)`. All four lie in `0..=1`,
    /// so x never turns back and the ease cannot overshoot its keys.
    Bezier {
        /// First control point x.
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
        x1: f64,
        /// First control point y.
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
        y1: f64,
        /// Second control point x. It may be less than `x1`.
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
        x2: f64,
        /// Second control point y.
        #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
        y2: f64,
    },
}

/// Serde lets an internally tagged unit variant carry any other field.
fn no_fields<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Nothing {}
    Nothing::deserialize(d).map(|Nothing {}| ())
}

/// One scalar-curve key.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurveKey {
    /// The phase it is at, above that of the key before: a fraction of the
    /// way, not seconds.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 1.0)))]
    pub at: f64,
    /// The value there, in the unit of the curve.
    pub value: f64,
    /// How the curve comes into this key from the one before. The ease of
    /// the first key has no effect.
    pub ease: Ease,
}

/// Check a whole key table, so whether it is accepted never depends on
/// which phase is asked for.
pub(crate) fn check_curve_keys(keys: &[CurveKey]) -> Result<(), VisualError> {
    if keys.is_empty() {
        return Err(invalid("curve needs at least one key"));
    }
    let unit = 0.0..=1.0;
    let refused = |at: usize, why: &str| Err(invalid(format!("curve key {at} {why}")));
    for (at, key) in keys.iter().enumerate() {
        if !unit.contains(&key.at) || !key.value.is_finite() {
            return refused(at, "needs at in [0, 1] and a finite value");
        }
        if let Ease::Bezier { x1, y1, x2, y2 } = key.ease
            && ![x1, y1, x2, y2].iter().all(|c| unit.contains(c))
        {
            return refused(at, "needs every bezier control in [0, 1]");
        }
    }
    for (before, pair) in keys.windows(2).enumerate() {
        if pair[1].at <= pair[0].at {
            return refused(before + 1, "is not after the key before it");
        }
        if !(pair[1].value - pair[0].value).is_finite() {
            return refused(before + 1, "is too far in value from the key before it");
        }
    }
    Ok(())
}

/// Pointwise scalar-curve value at `phase`: exact at a key, held outside
/// the key range and never outside the values of the keys around it. The
/// whole table is checked first; non-finite results refuse. Output is a
/// plain scalar — no implicit Signal cast.
pub fn curve_value(keys: &[CurveKey], phase: f64) -> Result<f64, VisualError> {
    check_curve_keys(keys)?;
    if !phase.is_finite() {
        return Err(invalid("curve phase is not finite"));
    }
    if phase <= keys[0].at {
        return Ok(keys[0].value);
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if phase == b.at {
            return Ok(b.value);
        }
        if phase < b.at {
            let local = (phase - a.at) / (b.at - a.at);
            let eased = match b.ease {
                Ease::Linear => local,
                Ease::Bezier { x1, y1, x2, y2 } => bezier_y_at_x(x1, y1, x2, y2, local),
            };
            let value = a.value + (b.value - a.value) * eased;
            if !value.is_finite() {
                return Err(VisualError::NumericPrecisionLimit(
                    "curve value is not finite".into(),
                ));
            }
            // The keys bound the range; an ease that rounds to 1 before the
            // key may otherwise land an ulp past it.
            return Ok(value.clamp(a.value.min(b.value), a.value.max(b.value)));
        }
    }
    Ok(keys[keys.len() - 1].value)
}

/// `value` rounded once. What is below 1 stays below it: rounded up, the
/// last sample of a module would fall outside a window that ends at 1.
fn phase_rn(value: Ratio128) -> Result<f64, VisualError> {
    let rounded = value.to_f64_rn()?;
    let up = rounded == 1.0 && value.num() < value.den();
    Ok(if up { rounded.next_down() } else { rounded })
}

/// `phase.module`: how far `module_time` is through the closed `content`.
pub fn module_phase(module_time: WideTime, content: Interval) -> Result<f64, VisualError> {
    if !content.contains(module_time) && module_time != content.end() {
        return Err(VisualError::Coverage(format!(
            "module time {module_time:?} is outside the content it is a phase of"
        )));
    }
    let elapsed = module_time.checked_sub(content.start())?;
    phase_rn(elapsed.checked_div(content.len()?)?)
}

/// `phase.stagger`: `(phase - index * delay) / span` over the shortest
/// decimals of all four, rounded only at the end. In binary64 an edge meant
/// for one frame lands on the next.
pub fn stagger_phase(phase: f64, index: f64, delay: f64, span: f64) -> Result<f64, VisualError> {
    let [phase, index, delay, span] = [phase, index, delay, span].map(Ratio128::from_f64_dec);
    let started = phase?.checked_sub(index?.checked_mul(delay?)?)?;
    phase_rn(started.checked_div(span?)?)
}

/// The least and greatest [`stagger_phase`] over the inclusive bounds of
/// each input. Every corner must be a number: the value is monotone in each
/// input, so its extremes are among them.
pub(crate) fn stagger_range(inputs: [[f64; 2]; 4]) -> Result<[f64; 2], VisualError> {
    let [mut least, mut most] = [f64::INFINITY, f64::NEG_INFINITY];
    for corner in 0..16 {
        let end = |input: usize| inputs[input][corner >> input & 1];
        let value = stagger_phase(end(0), end(1), end(2), end(3))?;
        (least, most) = (least.min(value), most.max(value));
    }
    Ok([least, most])
}

/// The value of a `scalar.mulAdd`: rounded twice, and never fused.
pub(crate) fn mul_add([x, gain, offset]: [f64; 3]) -> f64 {
    x * gain + offset
}

/// Half-open visibility window membership.
pub fn visible_in_window<T: PartialOrd>(t: T, start: T, end: T) -> bool {
    t >= start && t < end
}

// ---------------------------------------------------------------------
// Resolved IR over the M1 graph (tasks 1.2).

/// One resolved node occurrence: definition, qualfied call path and
/// kind preserved — never flattened away.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    /// Stable occurrence identity: call path + node id, each id escaped
    /// so that one containing `/` cannot read as another path.
    pub identity: String,
    /// Call path segments, outermost first: the id of each calling node,
    /// followed by the index when it is a repeat.
    pub path: Vec<String>,
    /// Owning definition digest.
    pub definition_digest: String,
    /// Node identity inside its definition.
    pub node_id: String,
    /// Registry kind name.
    pub kind: String,
    /// Declared surface for surface-bearing nodes, if any.
    pub surface_id: Option<String>,
    /// Whose clock it is on.
    pub clock: ClockOwner,
}

/// One source-map entry: where a resolved occurrence came from.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLoc {
    /// Call path of the occurrence.
    pub path: Vec<String>,
    /// Definition digest.
    pub definition_digest: String,
    /// Node identity.
    pub node_id: String,
    /// Registry kind.
    pub kind: String,
}

/// The strict resolved IR for one root invocation: occurrences with
/// effective bindings, qualified surfaces and a source map. Different
/// root invocations and different calls never share provenance.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResolvedIr {
    /// Root definition digest.
    pub root_digest: String,
    /// Every node occurrence, connected or not. Each definition is walked
    /// in node-id order, a call's child directly after the call and a
    /// repeat's by index, so equal digests resolve to equal IR.
    pub occurrences: Vec<Occurrence>,
    /// Qualified surface identity -> (width, height) logical px.
    pub surfaces: BTreeMap<String, (f64, f64)>,
    /// Source map, one entry per occurrence in the same order.
    pub source_map: Vec<SourceLoc>,
    /// Each picture output of the root -> where the picture comes from.
    pub outputs: BTreeMap<String, InputSource>,
    /// Each `composite.list` occurrence -> its items in drawing order.
    pub lists: BTreeMap<String, Vec<PlacedItem>>,
    /// Each `composite.ordered` occurrence -> where its items go, in order.
    pub ordered: BTreeMap<String, Vec<ItemPlacement>>,
    /// Each `compound.timedCall` occurrence -> when it plays its definition.
    pub timed_calls: BTreeMap<String, ResolvedCall>,
    /// Each `source.video` occurrence -> what it plays and when.
    pub videos: BTreeMap<String, ResolvedVideo>,
    /// Each `scalar.curve` occurrence -> what it reads its phase on.
    pub curves: BTreeMap<String, Arc<ResolvedCurve>>,
    /// Each `picture.shapeMask` occurrence -> what its inputs do not say.
    pub masks: BTreeMap<String, ResolvedMask>,
    /// Each `source.image` occurrence -> what it shows.
    pub images: BTreeMap<String, ResolvedImage>,
    /// Each `text.basic` occurrence -> what it says, and how it is set.
    pub texts: BTreeMap<String, Arc<ResolvedText>>,
    /// The inputs of every occurrence, by its identity and their name.
    inputs: BTreeMap<(String, String), InputSource>,
    /// What every call binds, by its identity and the child's parameter.
    bindings: BTreeMap<(String, String), InputSource>,
}

/// One output of one occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputRef {
    /// Occurrence identity of the node.
    pub occurrence: String,
    /// Its output port.
    pub port: String,
}

/// Whose content a module phase measures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockOwner {
    /// The root invocation's.
    Root,
    /// That of the `compound.timedCall` with this occurrence identity.
    Call(String),
}

/// Where a scalar gets its value. A value that is not known before a sample
/// is never mistaken for a fixed one, nor for none.
#[derive(Debug, Clone, PartialEq)]
pub enum ScalarSource {
    /// The same value at every sample.
    Fixed(f64),
    /// What this output is at the sample.
    Sampled(OutputRef),
    /// How far the module is through its content at the sample.
    ModulePhase(ClockOwner),
}

impl ScalarSource {
    /// The value, if it is the same at every sample.
    pub fn fixed(&self) -> Option<f64> {
        match self {
            ScalarSource::Fixed(value) => Some(*value),
            ScalarSource::Sampled(_) | ScalarSource::ModulePhase(_) => None,
        }
    }
}

/// Where one input gets its value.
#[derive(Debug, Clone, PartialEq)]
pub enum InputSource {
    /// A number.
    Scalar(ScalarSource),
    /// A colour, the same at every sample.
    Color([f64; 4]),
    /// The qualified identity of a surface.
    Surface(String),
    /// A picture. Two of one surface are still different pictures when
    /// different nodes made them.
    Picture {
        /// The node that made it, through any call that only hands it on.
        made_by: OutputRef,
        /// The surface or video it is a picture of.
        shows: PictureSource,
    },
}

impl From<f64> for InputSource {
    fn from(value: f64) -> Self {
        InputSource::Scalar(ScalarSource::Fixed(value))
    }
}

/// The keys of one `scalar.curve`, shared by every occurrence of its node.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCurve {
    /// The unit of its values.
    pub unit: Unit,
    /// Its keys, in order.
    pub keys: Vec<CurveKey>,
}

/// When one timed call plays its definition, in its parent's content time.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCall {
    /// Where it starts; may be negative or outside what the parent plays.
    pub caller_start: WideTime,
    /// Time since that start to the definition's content time. Every
    /// occurrence of the same node holds the same one.
    pub clock: Arc<Clock>,
}

/// What one video plays, in its module's content time.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedVideo {
    /// Where it starts.
    pub module_start: WideTime,
    /// Time since that start to source time, shared as a call's is.
    pub clock: Arc<Clock>,
    /// The resource of the owning definition it reads.
    pub resource_id: String,
    /// The `blobDigest` of that resource.
    pub blob_digest: Arc<str>,
    /// The stream, counted over all streams of the container.
    pub stream_index: u32,
    /// How its colour tags are read.
    pub color_interpretation: ColorInterpretation,
}

/// What one image shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedImage {
    /// The resource of the owning definition it reads.
    pub resource_id: String,
    /// How its colour tags are read.
    pub color_interpretation: ImageColor,
}

/// What one `text.basic` says, shared by every occurrence of its node.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedText {
    /// The text as it was written.
    pub content: String,
    /// The font resources of the owning definition, first choice first.
    pub font_ids: Vec<String>,
    /// Where each line is in the box.
    pub align: TextAlign,
    /// What happens to text the box has no room for.
    pub overflow: OverflowMode,
}

/// Where a picture comes from. A video or an image has no declared surface,
/// and they are kept apart because their names may be equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureSource {
    /// The qualified surface it was drawn on.
    Surface(String),
    /// The `source.video` occurrence whose native picture it is.
    Video(String),
    /// The `source.image` occurrence whose native picture it is.
    Image(String),
}

/// One item a `composite.list` draws.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedItem {
    /// Occurrence identity of the `picture.place` that made it.
    pub place: String,
    /// Where its picture comes from.
    pub source: PictureSource,
    /// The node that made that picture.
    pub made_by: OutputRef,
    /// Qualified surface it is drawn onto.
    pub target: String,
    /// Where on that surface.
    pub placement: ItemPlacement<ScalarSource>,
}

impl ResolvedIr {
    /// Where one input of one occurrence gets its value. A `phase` that was
    /// left out is here as the module phase it stands for; the pictures of a
    /// `composite.ordered` go by `items[0]`, `items[1]` and so on.
    pub fn input(&self, occurrence_identity: &str, input: &str) -> Option<&InputSource> {
        let key = (occurrence_identity.to_owned(), input.to_owned());
        self.inputs.get(&key)
    }

    /// [`ResolvedIr::input`] of an input that is a scalar.
    pub fn effective_scalar(
        &self,
        occurrence_identity: &str,
        input: &str,
    ) -> Option<&ScalarSource> {
        match self.input(occurrence_identity, input)? {
            InputSource::Scalar(source) => Some(source),
            _ => None,
        }
    }

    /// What one call binds to a parameter of the definition it calls. The
    /// `count` of a repeat is an input, whatever its body calls a parameter.
    pub fn call_binding(&self, occurrence_identity: &str, parameter: &str) -> Option<&InputSource> {
        let key = (occurrence_identity.to_owned(), parameter.to_owned());
        self.bindings.get(&key)
    }

    /// The width and height of a picture, if it is on a declared surface.
    fn size_of(&self, picture: Option<&InputSource>) -> Option<(f64, f64)> {
        match picture? {
            InputSource::Picture {
                shows: PictureSource::Surface(surface),
                ..
            } => self.surfaces.get(surface).copied(),
            _ => None,
        }
    }
}

fn unresolved(where_: &str, why: impl std::fmt::Display) -> VisualError {
    VisualError::UnsupportedCapability(format!("{where_}: {why}"))
}

/// The width and height of one declared surface. A side with no value is
/// an error: the surface never goes missing from the IR.
fn surface_dims(
    values: &Values,
    decl: &SurfaceDecl,
    where_: &str,
) -> Result<(f64, f64), VisualError> {
    let resolve = |dim: &DimSource| match dim {
        DimSource::Literal { value } => Ok(*value),
        DimSource::Parameter { parameter_id } => match values.get(parameter_id) {
            Some(InputSource::Scalar(ScalarSource::Fixed(value))) => Ok(*value),
            _ => {
                let why = format!("parameter {} has no fixed value", brief(parameter_id));
                Err(unresolved(where_, why))
            }
        },
    };
    Ok((resolve(&decl.width)?, resolve(&decl.height)?))
}

/// Resolve `root` (with its pinned closure in `resolver`) into strict
/// IR. M1 structural validation runs first; every reachable node —
/// connected or not — appears once per qualified occurrence, with the
/// source of each input followed through calls, every `composite.list`
/// with its items, and every timed call and video with its rebuilt clock.
/// What follows only from fixed values is itself fixed. A missing pinned
/// definition, a binding with no value, a visibility window whose actual
/// start is after its end or a mask that does not fit the actual size of its
/// picture refuses whole with a located error, and so does a root that needs
/// a caller's surface.
pub fn resolve_ir(
    root: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
) -> Result<ResolvedIr, VisualError> {
    let validated = crate::modules::validate_definition(root, resolver, limits);
    let masks = validated.map_err(VisualError::Module)?.masks;
    expand(root, resolver, masks, default_values(root))
}

/// [`resolve_ir`] of a root that is validated, whose parameters hold `values`.
fn expand(
    root: &Definition,
    resolver: &BTreeMap<String, Definition>,
    masks: MaskNumbers,
    values: Values,
) -> Result<ResolvedIr, VisualError> {
    let needs_surface = |ty: &ParameterType| matches!(ty, ParameterType::SurfaceRef {});
    if let Some(param) = root.parameters.iter().find(|p| needs_surface(&p.ty)) {
        return Err(unresolved(
            &format!("parameter {}", param.id),
            "a root has no caller to bind this surface",
        ));
    }
    let mut ir = ResolvedIr {
        root_digest: root.digest(),
        ..Default::default()
    };
    let scope = Scope::new(root, resolver, Vec::new(), values, ClockOwner::Root)?;
    let mut walk = Walk {
        masks,
        ..Default::default()
    };
    resolve_into(&scope, &mut ir, &mut walk)?;
    for OutputDecl { id, node, port, ty } in &root.outputs {
        if let OutputType::Picture { .. } = ty {
            let (node, port) = (node.clone(), port.clone());
            let made = scope.source(&Binding::NodeOutput { node, port }, id, "output")?;
            ir.outputs
                .insert(id.clone(), qualified(&ir.root_digest, made));
        }
    }
    Ok(ir)
}

/// What one walk over the occurrences has met.
#[derive(Default)]
struct Walk<'a> {
    masks: MaskNumbers,
    seen: BTreeSet<String>,
    /// By address: a closure holds each definition once, and to look one up
    /// by content would mean hashing it again for every occurrence.
    shared: BTreeMap<*const Definition, Rc<Shared<'a>>>,
}

/// What does not differ between the occurrences of one definition.
struct Shared<'a> {
    digest: String,
    /// The clock of each node that carries one.
    clocks: BTreeMap<&'a str, Arc<Clock>>,
    curves: BTreeMap<&'a str, Arc<ResolvedCurve>>,
    texts: BTreeMap<&'a str, Arc<ResolvedText>>,
}

impl<'a> Shared<'a> {
    fn of(def: &'a Definition) -> Result<Self, VisualError> {
        let (mut clocks, mut curves) = (BTreeMap::new(), BTreeMap::new());
        let mut texts = BTreeMap::new();
        for node in &def.nodes {
            let clock = match node {
                Node::CompoundTimedCall(call) => {
                    call.playback_map.clock().map_err(VisualError::Module)?
                }
                Node::SourceVideo(video) => video.leaf_timing.clock(&video.source_span)?,
                Node::ScalarCurve { id, unit, keys, .. } => {
                    let (unit, keys) = (*unit, keys.clone());
                    curves.insert(id.as_str(), Arc::new(ResolvedCurve { unit, keys }));
                    continue;
                }
                Node::TextBasic(text) => {
                    let said = ResolvedText {
                        content: text.content.clone(),
                        font_ids: text.font_ids.clone(),
                        align: text.align,
                        overflow: text.overflow,
                    };
                    texts.insert(text.id.as_str(), Arc::new(said));
                    continue;
                }
                _ => continue,
            };
            clocks.insert(node.id(), Arc::new(clock));
        }
        let digest = def.digest();
        Ok(Shared {
            digest,
            clocks,
            curves,
            texts,
        })
    }
}

fn resolve_into<'a>(
    scope: &Scope<'a>,
    ir: &mut ResolvedIr,
    walk: &mut Walk<'a>,
) -> Result<(), VisualError> {
    let def = scope.def;
    let shared = match walk.shared.get(&std::ptr::from_ref(def)) {
        Some(known) => known.clone(),
        None => {
            let made = Rc::new(Shared::of(def)?);
            walk.shared.insert(def, made.clone());
            made
        }
    };
    let digest = &shared.digest;
    for surface in &def.surfaces {
        let identity = format!("{}/{}", ir.root_digest, scope.identity(&surface.id));
        let dims = surface_dims(&scope.values, surface, &identity)?;
        ir.surfaces.insert(identity, dims);
    }
    // The digest ignores the order of the node array; so must the walk.
    let mut nodes: Vec<&Node> = def.nodes.iter().collect();
    nodes.sort_by(|a, b| a.id().cmp(b.id()));
    for node in &nodes {
        let identity = scope.identity(node.id());
        if !walk.seen.insert(identity.clone()) {
            return Err(invalid(format!("duplicate occurrence {identity}")));
        }
        record_inputs(scope, node, &identity, ir)?;
        let surface_id = match node {
            Node::ShapeRectangle { surface_id, .. }
            | Node::CompositeOrdered { surface_id, .. }
            | Node::CompositeList { surface_id, .. }
            | Node::TextBasic(TextBasic { surface_id, .. })
            | Node::SurfaceInput { surface_id, .. } => Some(surface_id.clone()),
            _ => None,
        };
        ir.occurrences.push(Occurrence {
            identity: identity.clone(),
            path: scope.path.clone(),
            definition_digest: digest.clone(),
            node_id: node.id().to_owned(),
            kind: node.kind_name().to_owned(),
            surface_id,
            clock: scope.clock.clone(),
        });
        ir.source_map.push(SourceLoc {
            path: scope.path.clone(),
            definition_digest: digest.clone(),
            node_id: node.id().to_owned(),
            kind: node.kind_name().to_owned(),
        });
        match node {
            Node::CompoundTimedCall(call) => {
                let call = ResolvedCall {
                    caller_start: call.caller_start.0,
                    clock: shared.clocks[node.id()].clone(),
                };
                ir.timed_calls.insert(identity, call);
            }
            Node::CompositeOrdered { items, .. } => {
                let placed = items.iter().map(|item| (&item.placement).into());
                ir.ordered.insert(identity, placed.collect());
            }
            Node::SourceVideo(video) => {
                let resource = def.resources.iter().find(|r| r.id == video.resource_id);
                let resource = resource.ok_or_else(|| unresolved(&identity, "no such resource"))?;
                let video = ResolvedVideo {
                    module_start: video.module_start.0,
                    clock: shared.clocks[node.id()].clone(),
                    resource_id: video.resource_id.clone(),
                    blob_digest: resource.blob_digest.as_str().into(),
                    stream_index: video.stream_index,
                    color_interpretation: video.color_interpretation,
                };
                ir.videos.insert(identity, video);
            }
            Node::ScalarCurve { id, .. } => {
                ir.curves
                    .insert(identity, shared.curves[id.as_str()].clone());
            }
            Node::SourceImage(image) => {
                let image = ResolvedImage {
                    resource_id: image.resource_id.clone(),
                    color_interpretation: image.color_interpretation,
                };
                ir.images.insert(identity, image);
            }
            Node::TextBasic(text) => {
                ir.texts
                    .insert(identity, shared.texts[text.id.as_str()].clone());
            }
            _ => {}
        }
        for child in scope.called(node.id()) {
            resolve_into(child, ir, walk)?;
        }
    }
    // Only now are the surfaces and values of every item in the IR.
    for node in nodes {
        let identity = scope.identity(node.id());
        if let Node::PictureShapeMask(mask) = node {
            let proven = &walk.masks[digest][&mask.id];
            let made = resolved_mask(mask, proven, &identity, ir);
            let made = made.map_err(|e| invalid(e).at(&scope.place(&mask.id)))?;
            ir.masks.insert(identity, made);
        } else if let Node::CompositeList {
            surface_id, items, ..
        } = node
        {
            let target = format!("{}/{}", ir.root_digest, scope.identity(surface_id));
            let items = placed_items(scope, items, &target, ir)
                .ok_or_else(|| unresolved(&identity, "an item has no place on this surface"))?;
            ir.lists.insert(identity, items);
        }
    }
    Ok(())
}

/// One mask, held against the size its picture has here. Of a number that
/// changes only what validation has proven of the input is known.
fn resolved_mask(
    mask: &PictureMask,
    proven: &BTreeMap<&'static str, Known>,
    identity: &str,
    ir: &ResolvedIr,
) -> Result<ResolvedMask, String> {
    let size = ir.size_of(ir.input(identity, "picture"));
    let known = |(input, proven): (&&'static str, &Known)| {
        let source = ir.effective_scalar(identity, input);
        let here = source.and_then(ScalarSource::fixed);
        let bounds = here.map_or(proven.bounds, |value| [Some(value); 2]);
        let changes = here.is_none();
        (*input, Known { bounds, changes })
    };
    let numbers: BTreeMap<&str, Known> = proven.iter().map(known).collect();
    check_mask(numbers.clone(), size)?;
    let [_, feather_most] = numbers["feather"].bounds;
    Ok(ResolvedMask {
        shape: mask.shape.into(),
        invert: mask.invert,
        feather_most: feather_most.expect("just checked"),
    })
}

/// `source` with its surface named as the IR names it.
fn qualified(root_digest: &str, mut source: InputSource) -> InputSource {
    if let InputSource::Surface(surface)
    | InputSource::Picture {
        shows: PictureSource::Surface(surface),
        ..
    } = &mut source
    {
        *surface = format!("{root_digest}/{surface}");
    }
    source
}

/// Records where each input and call binding of one node gets its value. The
/// items of a `composite.list` are recorded whole, once they are all known.
fn record_inputs(
    scope: &Scope,
    node: &Node,
    identity: &str,
    ir: &mut ResolvedIr,
) -> Result<(), VisualError> {
    let root = ir.root_digest.clone();
    let source = |name: &str, binding: &Binding| -> Result<_, VisualError> {
        Ok(qualified(&root, scope.source(binding, node.id(), name)?))
    };
    let key = |name: &str| (identity.to_owned(), name.to_owned());
    if let Some(call) = node.definition_call() {
        // A child may call a parameter `count` too, hence the two tables.
        if let Some((count, _)) = call.repeat {
            ir.inputs.insert(key("count"), source("count", count)?);
        }
        for (name, binding) in call.bindings {
            ir.bindings.insert(key(name), source(name, binding)?);
        }
        return Ok(());
    }
    let mut pictures = 0..;
    for (name, binding) in node.named_bindings() {
        let name = match (name, node) {
            ("items", Node::CompositeList { .. }) => continue,
            ("items", _) => format!("items[{}]", pictures.next().unwrap_or(0)),
            _ => name.to_owned(),
        };
        ir.inputs.insert(key(&name), source(&name, binding)?);
    }
    if let Node::ScalarCurve { .. } | Node::VisibilityWindow { .. } = node {
        let phase = scope.input(node, "phase")?;
        ir.inputs.entry(key("phase")).or_insert(phase);
    }
    if let Node::VisibilityWindow { .. } = node {
        let place = scope.place(node.id());
        let bounds = ["start", "end"].map(|input| ir.effective_scalar(identity, input)?.fixed());
        let [Some(start), Some(end)] = bounds else {
            return Err(unresolved(&place, "start and end need a fixed value each"));
        };
        if start > end {
            let why = format!("input start is {start}, after input end, {end}");
            return Err(invalid(why).at(&place));
        }
    }
    Ok(())
}

/// The items of one list in order. `None` when an item's source is not part
/// of this expansion or it was placed on another target.
fn placed_items(
    scope: &Scope,
    items: &Binding,
    list_target: &str,
    ir: &ResolvedIr,
) -> Option<Vec<PlacedItem>> {
    let Binding::NodeOutput { node, .. } = items else {
        return None;
    };
    let Node::CompoundRepeat { output_port, .. } = scope.def.node(node)? else {
        return None;
    };
    let item = |child: &Scope| {
        let output = child.def.outputs.iter().find(|o| o.id == *output_port)?;
        let place = child.identity(&output.node);
        let InputSource::Picture {
            made_by,
            shows: source,
        } = ir.input(&place, "picture")?.clone()
        else {
            return None;
        };
        let InputSource::Surface(target) = ir.input(&place, "target")?.clone() else {
            return None;
        };
        let present = match &source {
            PictureSource::Surface(surface) => ir.surfaces.contains_key(surface),
            PictureSource::Video(video) => ir.videos.contains_key(video),
            PictureSource::Image(image) => ir.images.contains_key(image),
        };
        if !present || target != list_target {
            return None;
        }
        let value = |input: &str| ir.effective_scalar(&place, input).cloned();
        let placement = ItemPlacement::of_inputs(value)?;
        Some(PlacedItem {
            place,
            source,
            made_by,
            target,
            placement,
        })
    };
    scope.called(node).iter().map(item).collect()
}

// ---------------------------------------------------------------------
// Isolated picture geometry, colour and alpha oracles.

/// A 2D affine matrix in column-vector form:
/// `x' = a*x + b*y + e`, `y' = c*x + d*y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine2 {
    /// Row 0, column 0.
    pub a: f64,
    /// Row 0, column 1.
    pub b: f64,
    /// Row 1, column 0.
    pub c: f64,
    /// Row 1, column 1.
    pub d: f64,
    /// Translation x.
    pub e: f64,
    /// Translation y.
    pub f: f64,
}

/// A placement with its own scale on each axis, as `picture.place` has: of
/// numbers, or in the IR of where each number comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemPlacement<T = f64> {
    /// X position in target logical px.
    pub position_x: T,
    /// Y position in target logical px.
    pub position_y: T,
    /// Pivot x in source logical px.
    pub pivot_x: T,
    /// Pivot y in source logical px.
    pub pivot_y: T,
    /// Unitless x scale; negative mirrors.
    pub scale_x: T,
    /// Unitless y scale; negative mirrors.
    pub scale_y: T,
    /// Rotation in degrees, y-down clockwise.
    pub rotation_deg: T,
}

impl<T> ItemPlacement<T> {
    /// From the inputs of a `picture.place`, by their names.
    fn of_inputs(input: impl Fn(&str) -> Option<T>) -> Option<Self> {
        Some(ItemPlacement {
            position_x: input("positionX")?,
            position_y: input("positionY")?,
            pivot_x: input("pivotX")?,
            pivot_y: input("pivotY")?,
            scale_x: input("scaleX")?,
            scale_y: input("scaleY")?,
            rotation_deg: input("rotationDeg")?,
        })
    }
}

impl From<&Placement> for ItemPlacement {
    fn from(p: &Placement) -> Self {
        ItemPlacement {
            position_x: p.position_x,
            position_y: p.position_y,
            pivot_x: p.pivot_x,
            pivot_y: p.pivot_y,
            scale_x: p.scale,
            scale_y: p.scale,
            rotation_deg: p.rotation_deg,
        }
    }
}

impl From<ItemPlacement> for picture::Placement {
    fn from(p: ItemPlacement) -> Self {
        picture::Placement {
            position: [p.position_x, p.position_y],
            pivot: [p.pivot_x, p.pivot_y],
            scale: [p.scale_x, p.scale_y],
            rotation_deg: p.rotation_deg,
        }
    }
}

/// The contract placement matrix `T(pos)·T(pivot)·R(deg)·S(scale)·T(-pivot)`,
/// degrees, y-down clockwise (so +90deg maps +x onto +y). Non-finite
/// inputs refuse; shear/reflection are preserved as a matrix, never
/// decomposed away.
pub fn affine_from_placement(p: impl Into<ItemPlacement>) -> Result<Affine2, VisualError> {
    let p = p.into();
    for v in [
        p.position_x,
        p.position_y,
        p.pivot_x,
        p.pivot_y,
        p.scale_x,
        p.scale_y,
        p.rotation_deg,
    ] {
        if !v.is_finite() {
            return Err(invalid("placement contains a non-finite value"));
        }
    }
    let [a, b, c, d, e, f] = picture::Placement::from(p).matrix();
    Ok(Affine2 { a, b, c, d, e, f })
}

impl Affine2 {
    /// Apply to a point.
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.b * y + self.e,
            self.c * x + self.d * y + self.f,
        )
    }
    /// Matrix composition `self ∘ other` (other applies first).
    pub fn compose(&self, other: &Affine2) -> Affine2 {
        Affine2 {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
            e: self.a * other.e + self.b * other.f + self.e,
            f: self.c * other.e + self.d * other.f + self.f,
        }
    }
    /// Determinant; zero means empty coverage (e.g. zero scale).
    pub fn determinant(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
}

/// An axis-aligned logical-pixel rectangle (may be empty).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
    /// Minimum x.
    pub min_x: f64,
    /// Minimum y.
    pub min_y: f64,
    /// Maximum x.
    pub max_x: f64,
    /// Maximum y.
    pub max_y: f64,
}

impl BBox {
    /// Whether this bbox covers nothing.
    pub fn is_empty(&self) -> bool {
        self.max_x <= self.min_x || self.max_y <= self.min_y
    }
}

/// The placed extent of a `child_w x child_h` picture: transformed
/// corners, no contain-fit, no recentering. Zero scale collapses to
/// an empty bbox instead of dividing by zero.
pub fn placed_bbox(
    child_w: f64,
    child_h: f64,
    p: impl Into<ItemPlacement>,
) -> Result<BBox, VisualError> {
    let p = p.into();
    if !(child_w.is_finite() && child_h.is_finite()) || child_w < 0.0 || child_h < 0.0 {
        return Err(invalid("child extent must be finite and non-negative"));
    }
    let m = affine_from_placement(p)?;
    if m.determinant() == 0.0 {
        return Ok(BBox {
            min_x: p.position_x,
            min_y: p.position_y,
            max_x: p.position_x,
            max_y: p.position_y,
        });
    }
    let corners = [
        (0.0, 0.0),
        (child_w, 0.0),
        (0.0, child_h),
        (child_w, child_h),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let (tx, ty) = m.apply(x, y);
        min_x = min_x.min(tx);
        min_y = min_y.min(ty);
        max_x = max_x.max(tx);
        max_y = max_y.max(ty);
    }
    Ok(BBox {
        min_x,
        min_y,
        max_x,
        max_y,
    })
}

/// Child-then-parent clipping against `[0, w) x [0, h)`.
pub fn clip_bbox(bb: BBox, parent_w: f64, parent_h: f64) -> Result<BBox, VisualError> {
    if !parent_w.is_finite() || !parent_h.is_finite() || parent_w < 0.0 || parent_h < 0.0 {
        return Err(invalid("parent extent must be finite and non-negative"));
    }
    Ok(BBox {
        min_x: bb.min_x.max(0.0),
        min_y: bb.min_y.max(0.0),
        max_x: bb.max_x.min(parent_w),
        max_y: bb.max_y.min(parent_h),
    })
}

/// A minimal linear-premultiplied working surface: the CPU reference
/// for isolated group semantics. Group opacity is applied once to the
/// composited result; leaves enter in working space exactly once.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingImage {
    width: usize,
    height: usize,
    /// Premultiplied `[r, g, b, a]` in linear working space, row-major.
    pixels: Vec<[f32; 4]>,
}

impl WorkingImage {
    /// A transparent working surface.
    pub fn new(width: usize, height: usize) -> Self {
        WorkingImage {
            width,
            height,
            pixels: vec![[0.0; 4]; width.saturating_mul(height)],
        }
    }
    /// The working pixels.
    pub fn working(&self) -> &[[f32; 4]] {
        &self.pixels
    }
    /// Set one working pixel directly (leaf adapters convert once).
    pub fn set_working(&mut self, x: usize, y: usize, px: [f32; 4]) {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = px;
        }
    }
    /// Source-over an opaque-in-working-space rect of premultiplied
    /// colour: `out = src + dst * (1 - src_a)` per channel.
    pub fn fill_rect_premultiplied(
        &mut self,
        x0: usize,
        y0: usize,
        x1: usize,
        y1: usize,
        src: [f32; 4],
    ) {
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let idx = y * self.width + x;
                let dst = self.pixels[idx];
                let inv = 1.0 - src[3];
                self.pixels[idx] = [
                    src[0] + dst[0] * inv,
                    src[1] + dst[1] * inv,
                    src[2] + dst[2] * inv,
                    src[3] + dst[3] * inv,
                ];
            }
        }
    }
    /// Group opacity: multiply premultiplied RGB and alpha of the
    /// already-isolated result exactly once.
    pub fn apply_group_opacity(&mut self, opacity: f32) {
        let o = opacity.clamp(0.0, 1.0);
        for px in &mut self.pixels {
            for channel in px.iter_mut() {
                *channel *= o;
            }
        }
    }
    /// Final resolve: unpremultiply, then encode sRGB straight-alpha
    /// bytes. This is the only resolve; it never runs twice.
    pub fn resolve_srgb(&self) -> Vec<[u8; 4]> {
        picture::encode_srgb(&self.pixels)
    }
}

/// Exact output extent must equal the resolved root surface at 1:1;
/// a mismatch refuses instead of fitting/stretching.
pub fn check_exact_extent(
    root_w: u32,
    root_h: u32,
    out_w: u32,
    out_h: u32,
) -> Result<(), VisualError> {
    if root_w == 0 || root_h == 0 {
        return Err(invalid("root surface extent must be positive"));
    }
    if (root_w, root_h) != (out_w, out_h) {
        return Err(invalid(format!(
            "exact output extent {out_w}x{out_h} does not equal root surface {root_w}x{root_h}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Text box overflow decisions over pre-measured lines.

/// One pre-measured text line from the leaf adapter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMeasure {
    /// Measured line width in logical px.
    pub width: f64,
    /// Measured line height in logical px.
    pub height: f64,
}

/// How text overflow is treated.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverflowMode {
    /// Wrap soft-lines; anything still past the box is a layout error.
    Wrap,
    /// Keep hard breaks, clip to the box.
    Clip,
    /// Any horizontal or vertical overflow refuses.
    Error,
}

/// Decide layout for measured lines in a positive box. Wrap reports
/// `layoutOverflow` when the wrapped lines still exceed the box either
/// way (a word too long to wrap, or too many lines); clip accepts and
/// clips; error refuses any overflow.
pub fn layout_text(
    lines: &[LineMeasure],
    box_w: f64,
    box_h: f64,
    mode: OverflowMode,
) -> Result<(), VisualError> {
    if !box_w.is_finite() || !box_h.is_finite() || box_w <= 0.0 || box_h <= 0.0 {
        return Err(invalid("text box must be positive and finite"));
    }
    let mut total_h = 0.0f64;
    for line in lines {
        if !line.width.is_finite()
            || !line.height.is_finite()
            || line.width < 0.0
            || line.height < 0.0
        {
            return Err(invalid("line measure must be finite and non-negative"));
        }
        total_h += line.height;
        let horizontal_overflow = line.width > box_w;
        let vertical_overflow = total_h > box_h;
        match mode {
            OverflowMode::Wrap if horizontal_overflow || vertical_overflow => {
                return Err(VisualError::LayoutOverflow(
                    "wrapped lines exceed the box".into(),
                ));
            }
            OverflowMode::Error if horizontal_overflow || vertical_overflow => {
                return Err(VisualError::LayoutOverflow(
                    "text exceeds box in error mode".into(),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Cache identity and admission (pure accounting).

/// Cache identity covering the full semantic context — never the
/// definition digest alone, and never the selected video frame alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey {
    /// Key family: `composition` pixels vs `decodedFrame`.
    pub family: String,
    /// Definition (composition) or blob (decoded frame) identity.
    pub identity: String,
    /// Qualified occurrence path.
    pub occurrence: Vec<String>,
    /// Effective bindings, canonical order.
    pub bindings: BTreeMap<String, String>,
    /// Composed clock/map digest.
    pub clock: String,
    /// Rational sample instant.
    pub sample: String,
    /// Seed.
    pub seed: u64,
    /// Extent width.
    pub width: u32,
    /// Extent height.
    pub height: u32,
    /// Runtime profile.
    pub profile: String,
}

impl CacheKey {
    /// A composition-pixel cache key.
    pub fn composition(
        definition_digest: &str,
        occurrence: &[&str],
        bindings: &BTreeMap<String, String>,
        clock: &str,
        sample: &str,
        seed: u64,
        width: u32,
        height: u32,
        profile: &str,
    ) -> Self {
        CacheKey {
            family: "composition".into(),
            identity: definition_digest.into(),
            occurrence: occurrence.iter().map(|s| s.to_string()).collect(),
            bindings: bindings.clone(),
            clock: clock.into(),
            sample: sample.into(),
            seed,
            width,
            height,
            profile: profile.into(),
        }
    }
    /// A decoded-frame key (video frame only): a different family, so
    /// it can never alias composition pixels.
    pub fn decoded_frame(blob_digest: &str, frame_index: u64, pts: &str) -> Self {
        CacheKey {
            family: "decodedFrame".into(),
            identity: blob_digest.into(),
            occurrence: Vec::new(),
            bindings: BTreeMap::new(),
            clock: format!("frame:{frame_index}"),
            sample: pts.into(),
            seed: 0,
            width: 0,
            height: 0,
            profile: String::new(),
        }
    }
    /// Canonical fingerprint over every field. The fields are hashed as one
    /// JSON array, so no text inside one can read as another's boundary.
    pub fn fingerprint(&self) -> String {
        let text = serde_json::json!([
            self.family,
            self.identity,
            self.occurrence,
            self.bindings,
            self.clock,
            self.sample,
            self.seed,
            self.width,
            self.height,
            self.profile,
        ])
        .to_string();
        crate::modules::sha256_hex(text.as_bytes())
    }
}

/// Bounded in-flight permits. Cancellation only marks draining: the
/// permit is held until `release` reports actual worker completion,
/// so cancelled work cannot oversell capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermitPool {
    capacity: usize,
    in_flight: usize,
}

/// One held permit slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permit {
    slot: usize,
    generation: u64,
}

impl PermitPool {
    /// A pool admitting at most `capacity` concurrent units of work.
    pub fn new(capacity: usize) -> Self {
        PermitPool {
            capacity,
            in_flight: 0,
        }
    }
    /// Acquire a permit, if capacity remains.
    pub fn acquire(&mut self) -> Option<Permit> {
        if self.in_flight >= self.capacity {
            return None;
        }
        self.in_flight += 1;
        Some(Permit {
            slot: self.in_flight,
            generation: self.in_flight as u64,
        })
    }
    /// Mark a permit cancelled. It stays held (draining) until release.
    pub fn cancel(&mut self, _permit: Permit) {}
    /// Release a permit after actual completion.
    pub fn release(&mut self, _permit: Permit) {
        self.in_flight = self.in_flight.saturating_sub(1);
    }
    /// Outstanding (including draining) units.
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }
}

/// Disk accounting: staging, committed and expired-but-not-deleted
/// bytes all stay charged until cleanup actually releases them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskQuota {
    capacity: u64,
    charged: u64,
}

impl DiskQuota {
    /// A quota of `capacity` bytes.
    pub fn new(capacity: u64) -> Self {
        DiskQuota {
            capacity,
            charged: 0,
        }
    }
    /// Charge bytes, refusing past capacity.
    pub fn charge(&mut self, bytes: u64) -> Result<(), VisualError> {
        self.charged = self
            .charged
            .checked_add(bytes)
            .ok_or_else(|| representability("quota accounting overflow"))?;
        if self.charged > self.capacity {
            self.charged -= bytes;
            return Err(VisualError::ResourceLimit("diskQuota"));
        }
        Ok(())
    }
    /// Release bytes after successful cleanup.
    pub fn release(&mut self, bytes: u64) {
        self.charged = self.charged.saturating_sub(bytes);
    }
    /// Currently charged bytes.
    pub fn charged(&self) -> u64 {
        self.charged
    }
}

// ---------------------------------------------------------------------
// Discovery: profiles and capabilities stated plainly.

/// What this layer can and cannot do, stated plainly for discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualCapabilities {
    /// The v3 pure-time evaluator is available. It is not: a sample can be
    /// worked out, but not yet with a curve as leaf timing.
    pub pure_time_v3_evaluator: bool,
    /// A full GPU/host renderer is available (it is not, in this slice).
    pub full_renderer: bool,
    /// Project instances are available (M3; not here).
    pub project_instances: bool,
    /// An executor is available (M5; not here).
    pub executor: bool,
}

/// The capability report for the pure-time slice.
pub fn visual_capabilities() -> VisualCapabilities {
    VisualCapabilities {
        pure_time_v3_evaluator: false,
        full_renderer: false,
        project_instances: false,
        executor: false,
    }
}

/// Compact discovery document stating each profile's availability: the
/// historical v1/v2 are not executable here, and v3 stays unavailable
/// until its evaluator is complete.
pub fn discovery_json() -> String {
    let caps = visual_capabilities();
    let value = serde_json::json!({
        "profile": PROFILE_V3,
        "numericVersion": NUMERIC_VERSION,
        "profiles": [
            {"id": "sdr-rgba-v1", "status": "historical-unavailable"},
            {"id": "sdr-rgba-module-time-v2", "status": "historical-unavailable"},
            {"id": PROFILE_V3, "status": "unavailable"},
        ],
        "capabilities": {
            // What wire1 records would take: design.md, Apply decision 1.
            "pureTimeV1Evaluator": false,
            "pureTimeV3Evaluator": caps.pure_time_v3_evaluator,
            "fullRenderer": caps.full_renderer,
            "projectInstances": caps.project_instances,
            "executor": caps.executor,
        },
    });
    serde_json::to_string(&value).expect("discovery serializes")
}

#[cfg(test)]
mod tests;
