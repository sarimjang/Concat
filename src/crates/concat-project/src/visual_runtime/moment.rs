// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! How far off a moment may be, and what clocks make of that.

use concat_core::Enclosure;

use super::{
    Clock, ClockKind, Time128, VisualError, default_temporal_error, is_active, representability,
};

/// A moment, and how many seconds from it the exact one may be at most. That
/// is what the same clocks, with the durations they have, give in real numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Moment {
    /// What everything goes by.
    pub time: Time128,
    /// 0 if that is exact, and always finite.
    pub error: f64,
}

/// What a clock is at while it is on.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ClockSample {
    /// The moment of its content.
    pub at: Moment,
    /// `clockEnd`: how far that was moved back, if rounding had put it on
    /// the end of the content or past it.
    pub clock_end: Option<Time128>,
}

/// The most `of` makes of an error, which of none is none.
pub(super) fn grown(error: f64, of: impl Fn(Enclosure) -> Enclosure) -> f64 {
    match error {
        0.0 => 0.0,
        _ => of(error.into()).high,
    }
}

/// Rounded up, unless one of them is none.
fn plus(a: f64, b: f64) -> f64 {
    match a == 0.0 || b == 0.0 {
        true => a + b,
        false => (a + b).next_up(),
    }
}

/// How far the decimal of `value`, which is less than one unit in its last
/// place from it, may be from what is `within`.
fn rounding(within: Enclosure, value: f64) -> f64 {
    plus((within - value.into()).reach(), value.next_up() - value)
}

impl Moment {
    /// One that is not off at all.
    pub fn exact(time: Time128) -> Self {
        Moment { time, error: 0.0 }
    }

    /// Refuses an `error` that bounds nothing.
    pub fn new(time: Time128, error: f64) -> Result<Self, VisualError> {
        if (0.0..f64::INFINITY).contains(&error) {
            return Ok(Moment { time, error });
        }
        let why = format!("{time:?} may be off by {error:?}");
        Err(VisualError::NumericPrecisionLimit(why))
    }

    /// Whether the exact one may be at `boundary` or on its other side.
    pub(super) fn is_near(self, boundary: Time128) -> bool {
        let error = self.error;
        error > 0.0
            && match self.time.checked_sub(boundary) {
                Ok(gap) => gap.enclosure().reach() <= error,
                // The gap is no such time: near unless it cannot be.
                Err(_) => {
                    let gap = self.time.enclosure() - boundary.enclosure();
                    gap.low <= error && gap.high >= -error
                }
            }
    }

    /// The same of either end of `clock`, started at `start`.
    pub(super) fn is_near_end(self, start: Time128, clock: &Clock) -> bool {
        let end = || start.checked_add(clock.duration());
        self.error > 0.0 && (self.is_near(start) || end().is_ok_and(|end| self.is_near(end)))
    }
}

impl Clock {
    /// How far into the content `u` is, if need be past its end, and how far
    /// off that may be when `u` may be by `error`.
    pub(super) fn played(
        &self,
        mut u: Time128,
        mut error: f64,
    ) -> Result<(Time128, f64), VisualError> {
        let mut duration = self.duration();
        for prior in self.scales.iter().rev().chain([&self.duration]).skip(1) {
            u = prior.checked_mul_ratio(u.checked_div(duration)?)?;
            error = grown(error, |e| e * prior.enclosure() / duration.enclosure());
            duration = *prior;
        }
        match &self.kind {
            ClockKind::Rate { rate } => {
                error = grown(error, |e| e * rate.enclosure());
                Ok((u.checked_mul_ratio(*rate)?, error))
            }
            ClockKind::Curve { curve, speeds } => {
                error = grown(error, |e| e * *speeds);
                if u.is_zero() {
                    return Ok((u, error));
                }
                let x = u.checked_div(duration)?;
                let raw = duration.to_f64_rn()? * curve.consumed(x.to_f64_rn()?);
                let within = duration.enclosure() * curve.consumed_within(x.enclosure());
                let error = plus(error, rounding(within, raw));
                Ok((Time128::from_f64_dec(raw)?, error))
            }
        }
    }

    /// What this is at, started at `start`, when its caller is at `at`, or
    /// `None` while it is off. The time alone says which: it is on from its
    /// start until its end, itself excluded.
    pub fn sample_from(
        &self,
        start: Time128,
        at: Moment,
    ) -> Result<Option<ClockSample>, VisualError> {
        // Compared before it is subtracted: far from the start there may be
        // no difference to represent.
        if !is_active(start, self.duration(), at.time)? {
            return Ok(None);
        }
        let (mut into, mut error) = self.played(at.time.checked_sub(start)?, at.error)?;
        let mut clock_end = None;
        if matches!(self.kind, ClockKind::Curve { .. }) && into >= self.span.len()? {
            let last = last_before(self.span.len()?)?;
            let back = into.checked_sub(last)?;
            error = plus(error, back.enclosure().high);
            (into, clock_end) = (last, Some(back));
        }
        let time = self.span.start().checked_add(into)?;
        if !self.span.contains(time) {
            return Err(representability(format!("{time:?} is not in the content")));
        }
        let at = Moment::new(time, error)?;
        Ok(Some(ClockSample { at, clock_end }))
    }

    /// [`Clock::inverse`] of a moment that may be off, in the time of the
    /// caller this is started at `start` in. Both ends of the content have
    /// one, so it does not say whether this is on.
    pub fn inverse_from(&self, start: Time128, content: Moment) -> Result<Moment, VisualError> {
        let (Moment { time, error }, span) = (content, self.span);
        if time < span.start() || time > span.end() {
            let why = format!("content {time:?} outside {span:?}");
            return Err(VisualError::Coverage(why));
        }
        let into = time.checked_sub(span.start())?;
        let (mut u, mut error) = match &self.kind {
            ClockKind::Rate { rate } => {
                let error = grown(error, |e| e / rate.enclosure());
                (into.checked_div_ratio(*rate)?, error)
            }
            ClockKind::Curve { curve, speeds } => {
                // What it is off by in the content, over the least speed.
                let over = |short| grown(plus(short, error), |e| e / *speeds);
                let long = self.duration.enclosure();
                if into.is_zero() {
                    (into, over(0.0))
                } else if time == span.end() && error == 0.0 {
                    // The one end is that of the other, whatever that is
                    // in real numbers.
                    (self.duration, 0.0)
                } else if time == span.end() {
                    let short = long * curve.consumed_within(1.0.into()) - into.enclosure();
                    (self.duration, over(short.reach()))
                } else {
                    let asked = into.checked_div(self.duration)?;
                    let x = curve.fraction_at_consumed(asked.to_f64_rn()?);
                    let raw = self.duration.to_f64_rn()? * x;
                    let short = curve.consumed_within(x.into()) - asked.enclosure();
                    let short = grown(short.reach(), |e| e * long);
                    let error = plus(rounding(long * x.into(), raw), over(short));
                    (Time128::from_f64_dec(raw)?, error)
                }
            }
        };
        let mut prior = &self.duration;
        for scale in &self.scales {
            u = scale.checked_mul_ratio(u.checked_div(*prior)?)?;
            error = grown(error, |e| e * scale.enclosure() / prior.enclosure());
            prior = scale;
        }
        Moment::new(start.checked_add(u)?, error)
    }
}

/// The last decimal of a binary64 that is below `length`.
fn last_before(length: Time128) -> Result<Time128, VisualError> {
    let mut last = length.to_f64_rn()?;
    while last > 0.0 {
        let time = Time128::from_f64_dec(last)?;
        if time < length {
            return Ok(time);
        }
        last = last.next_down();
    }
    let why = format!("there is no time before {length:?}");
    Err(VisualError::NumericPrecisionLimit(why))
}

/// [`Clock::inverse_from`] from the innermost of `calls`, each with where it
/// starts in the one before it, out to the caller of the first. What lands
/// outside the content of one, by so little that with its error that is within
/// [`default_temporal_error`], is at its end: a clock that fills its caller may
/// end a rounding past it. In no caller may it be off by more than that.
///
/// That there is one does not say that any of `calls` plays it: as for
/// [`Clock::inverse_from`], an end is a moment like any other.
pub fn inverse_through(
    calls: &[(Time128, &Clock)],
    content: Moment,
) -> Result<Moment, VisualError> {
    let most = default_temporal_error().enclosure().low;
    let mut at = content;
    for (out, (start, clock)) in calls.iter().rev().enumerate() {
        let end = at.time.clamp(clock.span.start(), clock.span.end());
        let over = at.time.checked_sub(end);
        let over = over.map_or(f64::INFINITY, |over| over.enclosure().reach());
        let error = plus(at.error, over);
        if out > 0 && error <= most {
            at = Moment::new(end, error)?;
        }
        at = clock.inverse_from(*start, at)?;
        if at.error > most {
            let why = format!("it may be off by {:e} s {} calls out", at.error, out + 1);
            return Err(VisualError::NumericPrecisionLimit(why));
        }
    }
    Ok(at)
}
