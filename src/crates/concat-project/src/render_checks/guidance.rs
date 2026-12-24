use super::*;

/// A single rectangular cue at the requested playback size.
#[derive(Clone, Copy, Debug)]
pub struct Outline {
    /// Protected target interior, in output pixels.
    pub target: Rect,
    /// Expected outer rectangle on this tick.
    pub bounds: Rect,
    /// Expected line width in pixels.
    pub stroke: u32,
    /// Reference RGB.
    pub rgb: [u8; 3],
    /// Minimum channel separation from the adjacent background.
    pub contrast: u8,
}
/// Requirements for a single burst of emphasis.
#[derive(Clone, Copy)]
pub struct Motion {
    /// Initial and return width.
    pub base: u32,
    /// Count complete departures above the base followed by returns.
    pub pulses: usize,
    /// Required consecutive unchanged observations at the end of the burst.
    pub stable: usize,
}
/// Measured position, thickness and weakest local contrast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measurement {
    /// Zero-based output tick.
    pub frame: usize,
    /// Detected outer edges.
    pub bounds: Rect,
    /// Measured line width.
    pub stroke: u32,
    /// Minimum measured separation from the outside at side centres.
    pub contrast: u8,
}
/// Statistics computed only from decoded frames, not animation keys.
#[derive(Default, Debug)]
pub struct Display {
    /// Longest continuous run of complete card frames.
    pub complete: usize,
    /// Detected outlines in input order. Missing ones have a finding instead.
    pub outlines: Vec<Measurement>,
    /// Largest detected width, if any.
    pub peak: Option<u32>,
    /// Number of completed pulses without a break in coverage.
    pub pulses: usize,
    /// Stable consecutive frames at the end of the measured cue.
    pub stable: usize,
}

fn separation(a: [u8; 4], b: [u8; 3]) -> u8 {
    a[0].abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]))
}

// Find the first stripe on each ray from the target, not the bounding box
// of all same-colour pixels (which might include a moving arrow).
fn measure(frame: usize, f: &Frame, o: Outline, limit: u8) -> Option<Measurement> {
    let [x, y, r, b] = o.target;
    if !inside(o.target, [0, 0, f.width(), f.height()]) {
        return None;
    }
    let centre = (x + (r - x) / 2, y + (b - y) / 2);
    let ray = |dx: i64, dy: i64| {
        // The target itself (e.g. a white button inside a white outline)
        // is not part of the stroke. Start just outside its half-open bounds.
        let mut x = match dx {
            -1 => i64::from(x) - 1,
            1 => i64::from(r),
            _ => i64::from(centre.0),
        };
        let mut y = match dy {
            -1 => i64::from(y) - 1,
            1 => i64::from(b),
            _ => i64::from(centre.1),
        };
        let mut stroke = 0;
        let mut ink = None;
        loop {
            let pixel = f.pixel(u32::try_from(x).ok()?, u32::try_from(y).ok()?)?;
            if separation(pixel, o.rgb) <= limit {
                stroke += 1;
                ink = Some(pixel);
            } else if let Some(last) = ink {
                let bg = [pixel[0], pixel[1], pixel[2]];
                let edge = if dx != 0 { x } else { y };
                return Some((edge as u32, stroke, separation(last, bg)));
            }
            x += dx;
            y += dy;
        }
    };
    let sides = [ray(-1, 0)?, ray(0, -1)?, ray(1, 0)?, ray(0, 1)?];
    let stroke = sides[0].1;
    if sides.iter().any(|s| s.1 != stroke) {
        return None;
    }
    let bounds = [sides[0].0 + 1, sides[1].0 + 1, sides[2].0, sides[3].0];
    let [l, t, r, b] = bounds;
    if !inside(
        o.target,
        [
            l.checked_add(stroke)?,
            t.checked_add(stroke)?,
            r.checked_sub(stroke)?,
            b.checked_sub(stroke)?,
        ],
    ) {
        return None;
    }
    for y in t..b {
        let side = if y < t + stroke || y >= b - stroke {
            r - l
        } else {
            stroke
        };
        for x in (l..l + side).chain((r - side).max(l + side)..r) {
            if separation(f.pixel(x, y)?, o.rgb) > limit {
                return None;
            }
        }
    }
    Some(Measurement {
        frame,
        bounds,
        stroke,
        contrast: sides.iter().map(|s| s.2).min()?,
    })
}

#[derive(Default)]
pub(super) struct Sequence {
    run: usize,
    card_gap: bool,
    cue_gap: bool,
    previous: Option<Measurement>,
    rising: bool,
}
impl Sequence {
    pub(super) fn observe(
        &mut self,
        report: &mut Report,
        plan: &Plan<'_>,
        i: usize,
        decoded: Option<&Frame>,
    ) {
        let e = &plan.frames[i];
        let card = e.patches.iter().any(|p| p.role == Role::Card);
        self.card_gap |= card && decoded.is_none();
        if card
            && decoded.is_some_and(|f| {
                e.patches
                    .iter()
                    .filter(|p| p.role == Role::Card)
                    .all(|p| check_patch(f, p, plan).is_ok())
            })
        {
            self.run += 1;
            report.display.complete = report.display.complete.max(self.run);
        } else {
            self.run = 0;
        }
        let Some(o) = e.outline else {
            self.previous = None;
            self.rising = false;
            return;
        };
        let Some(m) = decoded.and_then(|f| measure(i, f, o, plan.tolerance)) else {
            if decoded.is_some() {
                report.note(Lane::Output, Some(i), Check::Outline, Status::Failed)
            } else {
                self.cue_gap = true;
            }
            self.previous = None;
            self.rising = false;
            report.display.stable = 0;
            return;
        };
        if m.bounds != o.bounds || m.stroke != o.stroke {
            report.note(Lane::Output, Some(i), Check::Outline, Status::Failed)
        }
        if m.contrast < o.contrast {
            report.note(Lane::Output, Some(i), Check::Contrast, Status::Failed)
        }
        let d = &mut report.display;
        let width = m.bounds[2] - m.bounds[0];
        d.peak = Some(d.peak.unwrap_or(0).max(width));
        d.stable = if self
            .previous
            .is_some_and(|p| p.bounds == m.bounds && p.stroke == m.stroke)
        {
            d.stable + 1
        } else {
            1
        };
        if let Some(motion) = plan.motion {
            if width > motion.base
                && self
                    .previous
                    .is_some_and(|p| p.bounds[2] - p.bounds[0] == motion.base)
            {
                self.rising = true;
            }
            if width <= motion.base {
                if width == motion.base && self.rising {
                    d.pulses += 1;
                }
                self.rising = false;
            }
        }
        self.previous = Some(m);
        d.outlines.push(m);
    }
    pub(super) fn finish(self, r: &mut Report, p: &Plan<'_>) {
        if let Some(min) = p.reading
            && (min <= Rational::ZERO || p.fps.time_of_frame(r.display.complete as i64) < min)
        {
            r.note(
                Lane::Output,
                None,
                Check::Reading,
                if self.card_gap {
                    Status::Unchecked
                } else {
                    Status::Failed
                },
            );
        }
        if let Some(m) = p.motion
            && (self.cue_gap
                || m.base == 0
                || r.display.pulses != m.pulses
                || r.display.stable < m.stable
                || r.display
                    .outlines
                    .last()
                    .is_none_or(|p| p.bounds[2] - p.bounds[0] != m.base))
        {
            r.note(
                Lane::Output,
                None,
                Check::Motion,
                if self.cue_gap {
                    Status::Unchecked
                } else {
                    Status::Failed
                },
            );
        }
    }
}
