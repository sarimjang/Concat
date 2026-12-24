// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only visual continuity between two adjacent, authorised windows.
//!
//! Shape, position, direction, scale and colour are each reported as
//! `Known`, `Missing` or `Conflict` in a declared space. Geometry is a proxy:
//! this module never names a semantic relation on its own, never infers gaze,
//! cause or understanding, and never moves a cut.

use crate::mask_rect::MaskSpace;
use crate::video_evidence::{EvidenceSpan, SourceSpan, TimeSpan, Visibility};

/// The only revision of the continuity semantics this build knows.
pub const CURRENT: u32 = 1;
/// Windows compared by one request.
pub const WINDOWS: u32 = 2;
/// Dimensions compared for one window pair.
pub const DIMENSIONS: u32 = 5;
/// Declared upper bound of samples one request may read.
pub const SAMPLE_LIMIT: u32 = WINDOWS * DIMENSIONS * 8;

/// A point in the declared space, in fractions of the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Across, from the left edge.
    pub x: f64,
    /// Down, from the top edge.
    pub y: f64,
}

/// A colour, one 0..=255 value per channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    /// Red.
    pub r: f64,
    /// Green.
    pub g: f64,
    /// Blue.
    pub b: f64,
}

/// A direction, as unit components in the declared space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction {
    /// Across.
    pub dx: f64,
    /// Down.
    pub dy: f64,
}

/// An independently observed gaze point; never inferred from a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaze {
    /// Across, in frame fractions.
    pub x: f64,
    /// Down, in frame fractions.
    pub y: f64,
}

/// Why a dimension has no reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// An upper layer covers the picture.
    Occluded,
    /// The crop cuts the picture away or it lands off the frame.
    Cropped,
    /// Visibility was not established.
    NotVisible,
    /// No target reference in the span.
    NoTarget,
    /// More than one target could be meant.
    Ambiguous,
    /// The observation was not supplied.
    NotObserved,
}

/// One dimension of the comparison.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dimension<T> {
    /// Both readings exist, with the measured difference and its tolerance.
    Known {
        /// Reading in the first window.
        before: T,
        /// Reading in the second window.
        after: T,
        /// Measured difference, in the dimension's declared unit.
        difference: f64,
        /// Largest difference still read as continuing.
        tolerance: f64,
    },
    /// No usable reading, with the reason.
    Missing(Missing),
    /// Two readings that cannot be attributed to one object.
    Conflict {
        /// Reading in the first window.
        before: T,
        /// Reading in the second window.
        after: T,
    },
}

/// The five dimensions, each in its own unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimensions {
    /// Width over height of the target rectangle.
    pub shape: Dimension<f64>,
    /// Target centre, in frame fractions.
    pub position: Dimension<Point>,
    /// Observed motion, as unit components.
    pub direction: Dimension<Direction>,
    /// Square root of the target's frame area.
    pub scale: Dimension<f64>,
    /// Mean target colour.
    pub colour: Dimension<Colour>,
}

/// One window supplied to the comparison.
#[derive(Clone, Copy)]
pub struct Window<'a> {
    /// The S1 span for this window, from an authorised index.
    pub span: &'a EvidenceSpan,
    /// Output size the span's `output-frame` rectangles are measured in.
    pub size: (u32, u32),
    /// Space the rectangles are expressed in.
    pub space: MaskSpace,
    /// The caller checked that this window may be inspected.
    pub authorised: bool,
    /// Observed mean colour of the target, when measured.
    pub colour: Option<Colour>,
    /// Observed motion of the target, when measured.
    pub direction: Option<Direction>,
    /// Independently observed gaze, when measured.
    pub gaze: Option<Gaze>,
}

/// A semantic relation from the creative-intent vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Concept {
    /// Vocabulary key, such as a match cut.
    pub key: &'static str,
    /// Vocabulary revision.
    pub version: u32,
    /// The caller confirmed the relation; geometry never sets this.
    pub confirmed: bool,
}

/// Per-dimension tolerances for this request, not general thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// Aspect-ratio difference.
    pub shape: f64,
    /// Frame-fraction distance.
    pub position: f64,
    /// Degrees.
    pub direction: f64,
    /// Frame-area fraction.
    pub scale: f64,
    /// Largest channel difference, 0..=255.
    pub colour: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            shape: 0.05,
            position: 0.02,
            direction: 15.0,
            scale: 0.02,
            colour: 8.0,
        }
    }
}

/// One comparison request.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// The window before the cut.
    pub before: Window<'a>,
    /// The window after it, sharing its boundary.
    pub after: Window<'a>,
    /// Optional semantic relation; used only when confirmed.
    pub concept: Option<Concept>,
    /// Tolerances of this brief.
    pub tolerance: Tolerance,
    /// How many ticks an alternative may shift the cut.
    pub bound_ticks: u32,
}

/// The observed cut between the two windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutPoint {
    /// Timeline second of the boundary.
    pub timeline: f64,
    /// Source second of the boundary.
    pub source: f64,
}

/// Why an alternative is not proposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlternativeVeto {
    /// The shift leaves the observed window.
    OutOfBounds,
    /// The shift would discard a one-time operation.
    LosesOperation,
    /// The shift would discard a consent screen.
    Consent,
    /// The evidence cannot show the shift is better.
    NoBetter,
}

/// One bounded alternative cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alternative {
    /// Ticks the cut moves later.
    pub shift: u32,
    /// Frames or ticks the move costs.
    pub cost: u32,
    /// The same five dimensions, re-attributed to the shifted boundary.
    pub dimensions: Dimensions,
    /// Why it is not chosen.
    pub veto: AlternativeVeto,
}

/// What this request cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    /// Windows read.
    pub windows: u32,
    /// Dimensions read.
    pub dimensions: u32,
    /// Samples read in total.
    pub samples: u32,
    /// Declared cap.
    pub limit: u32,
}

/// The comparison result. It is evidence, not permission to edit.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// Evidence revision compared.
    pub version: u32,
    /// The five dimensions.
    pub dimensions: Dimensions,
    /// Whether all five are known and within tolerance with sufficient geometry.
    pub continuation: bool,
    /// The confirmed concept, when one was given; never inferred.
    pub relation: Option<Concept>,
    /// The single target reference, when there was exactly one.
    pub focus: Option<String>,
    /// Observed gaze, only when both windows supplied one.
    pub gaze: Option<Gaze>,
    /// The cut as observed.
    pub original: CutPoint,
    /// Bounded shifts, each with its reason.
    pub alternatives: Vec<Alternative>,
    /// What was read.
    pub cost: Cost,
}

/// Why no candidate was produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A window was not authorised.
    Unauthorised,
    /// The windows use different spaces.
    Space,
    /// A span belongs to another evidence revision.
    Version {
        /// First window's revision.
        before: u32,
        /// Second window's revision.
        after: u32,
    },
    /// A span has no usable timeline or source position.
    Position,
    /// The windows do not share their boundary.
    Adjacent,
    /// A semantic relation was asked for without a confirmed concept.
    Concept,
    /// The search bound is zero.
    Bound,
}

/// Compares two adjacent windows and proposes nothing on its own.
///
/// # Errors
///
/// Returns [`Refusal`] when a window is unauthorised, the spaces or evidence
/// revisions differ, a position is unusable, the windows are not adjacent, an
/// unconfirmed concept is supplied, or the search bound is zero.
pub fn compare(request: Request<'_>) -> Result<Candidate, Refusal> {
    let (before, after) = (request.before, request.after);
    if !before.authorised || !after.authorised {
        return Err(Refusal::Unauthorised);
    }
    if before.space != after.space || before.size != after.size {
        return Err(Refusal::Space);
    }
    let (version_before, version_after) = (before.span.version, after.span.version);
    if version_before != CURRENT || version_after != CURRENT {
        return Err(Refusal::Version {
            before: version_before,
            after: version_after,
        });
    }
    let (before_timeline, _) = located(before)?;
    let (after_timeline, after_source) = located(after)?;
    if before_timeline.end != after_timeline.start {
        return Err(Refusal::Adjacent);
    }
    if let Some(concept) = request.concept
        && !concept.confirmed
    {
        return Err(Refusal::Concept);
    }
    if request.bound_ticks == 0 {
        return Err(Refusal::Bound);
    }

    let tolerance = request.tolerance;
    let read_left = readable(before.span, before.size);
    let read_right = readable(after.span, after.size);
    let ids = match (read_left, read_right) {
        (Ok((left, _)), Ok((right, _))) => Some((left, right)),
        _ => None,
    };
    let dimensions = match (read_left, read_right) {
        (Ok((left_id, left_box)), Ok((right_id, right_box))) => {
            let shape = Dimension::Known {
                before: aspect(left_box),
                after: aspect(right_box),
                difference: (aspect(left_box) - aspect(right_box)).abs(),
                tolerance: tolerance.shape,
            };
            let first = centre(left_box, before.size);
            let second = centre(right_box, after.size);
            let position = Dimension::Known {
                before: first,
                after: second,
                difference: ((first.x - second.x).powi(2) + (first.y - second.y).powi(2)).sqrt(),
                tolerance: tolerance.position,
            };
            let direction = match (before.direction, after.direction) {
                (Some(a), Some(b)) => {
                    // Directions are normalised first: their length is not
                    // the angle between them.
                    let length = |d: Direction| (d.dx * d.dx + d.dy * d.dy).sqrt();
                    let (la, lb) = (length(a), length(b));
                    if la > 0.0 && lb > 0.0 {
                        let dot = ((a.dx * b.dx + a.dy * b.dy) / (la * lb)).clamp(-1.0, 1.0);
                        Dimension::Known {
                            before: a,
                            after: b,
                            difference: dot.acos().to_degrees(),
                            tolerance: tolerance.direction,
                        }
                    } else {
                        Dimension::Missing(Missing::NotObserved)
                    }
                }
                _ => Dimension::Missing(Missing::NotObserved),
            };
            let scale = Dimension::Known {
                before: size(left_box, before.size),
                after: size(right_box, after.size),
                difference: (size(left_box, before.size) - size(right_box, after.size)).abs(),
                tolerance: tolerance.scale,
            };
            let colour = match (before.colour, after.colour) {
                (Some(a), Some(b)) => {
                    let difference = (a.r - b.r)
                        .abs()
                        .max((a.g - b.g).abs())
                        .max((a.b - b.b).abs());
                    // Two target identities are two objects: the readings
                    // cannot be attributed to one, whatever the colour.
                    if left_id != right_id {
                        Dimension::Conflict {
                            before: a,
                            after: b,
                        }
                    } else {
                        Dimension::Known {
                            before: a,
                            after: b,
                            difference,
                            tolerance: tolerance.colour,
                        }
                    }
                }
                _ => Dimension::Missing(Missing::NotObserved),
            };
            Dimensions {
                shape,
                position,
                direction,
                scale,
                colour,
            }
        }
        (Err(missing), _) | (_, Err(missing)) => Dimensions {
            shape: Dimension::Missing(missing),
            position: Dimension::Missing(missing),
            direction: Dimension::Missing(missing),
            scale: Dimension::Missing(missing),
            colour: Dimension::Missing(missing),
        },
    };
    let room = after.span.range.end.saturating_sub(after.span.range.start);
    let mut alternatives = Vec::new();
    for shift in 1..=request.bound_ticks {
        let veto = if shift > room {
            AlternativeVeto::OutOfBounds
        } else if after.span.signals.action
            || after.span.signals.first_result
            || after.span.signals.reading
            || after.span.signals.update
        {
            AlternativeVeto::LosesOperation
        } else if after.span.signals.consent {
            AlternativeVeto::Consent
        } else {
            AlternativeVeto::NoBetter
        };
        // The shifted boundary was never observed: do not pass the
        // original readings off as its own.
        alternatives.push(Alternative {
            shift,
            cost: shift,
            dimensions: Dimensions {
                shape: Dimension::Missing(Missing::NotObserved),
                position: Dimension::Missing(Missing::NotObserved),
                direction: Dimension::Missing(Missing::NotObserved),
                scale: Dimension::Missing(Missing::NotObserved),
                colour: Dimension::Missing(Missing::NotObserved),
            },
            veto,
        });
    }

    Ok(Candidate {
        version: after.span.version,
        dimensions,
        continuation: continues(&dimensions),
        relation: request.concept,
        focus: ids
            .filter(|(left, right)| left == right)
            .map(|(left, _)| left.to_string()),
        gaze: after.gaze.filter(|_| before.gaze.is_some()),
        original: CutPoint {
            timeline: after_timeline.start,
            source: after_source.start,
        },
        alternatives,
        cost: Cost {
            windows: WINDOWS,
            dimensions: DIMENSIONS,
            samples: WINDOWS * DIMENSIONS,
            limit: SAMPLE_LIMIT,
        },
    })
}

/// The span's timeline and source intervals, when both are usable.
fn located(window: Window<'_>) -> Result<(TimeSpan, SourceSpan), Refusal> {
    let span = window.span;
    let timeline = span.timeline.ok_or(Refusal::Position)?;
    let source = span.source.clone().ok_or(Refusal::Position)?;
    let usable =
        |start: f64, end: f64| start.is_finite() && end.is_finite() && start >= 0. && start < end;
    if !usable(timeline.start, timeline.end) || !usable(source.start, source.end) {
        return Err(Refusal::Position);
    }
    Ok((timeline, source))
}

/// The single visible target of a span, or why there is no reading.
fn readable(
    span: &EvidenceSpan,
    size: (u32, u32),
) -> Result<(&str, crate::mask_rect::MaskRect), Missing> {
    match span.visibility {
        Visibility::Visible => (),
        Visibility::Occluded => return Err(Missing::Occluded),
        Visibility::Cropped => return Err(Missing::Cropped),
        Visibility::Unknown => return Err(Missing::NotVisible),
    }
    let (id, rect) = match span.ui_refs.as_slice() {
        [] => return Err(Missing::NoTarget),
        [(id, rect)] => (id.as_str(), *rect),
        _ => return Err(Missing::Ambiguous),
    };
    let finite = [rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite());
    if !finite {
        return Err(Missing::NotVisible);
    }
    let inside = 0.0 <= rect.x0
        && rect.x0 < rect.x1
        && rect.x1 <= f64::from(size.0)
        && 0.0 <= rect.y0
        && rect.y0 < rect.y1
        && rect.y1 <= f64::from(size.1);
    if !inside {
        return Err(Missing::Cropped);
    }
    Ok((id, rect))
}

/// Width over height.
fn aspect(rect: crate::mask_rect::MaskRect) -> f64 {
    (rect.x1 - rect.x0) / (rect.y1 - rect.y0)
}

/// The rectangle's centre, in frame fractions.
fn centre(rect: crate::mask_rect::MaskRect, size: (u32, u32)) -> Point {
    Point {
        x: (rect.x0 + rect.x1) / 2.0 / f64::from(size.0),
        y: (rect.y0 + rect.y1) / 2.0 / f64::from(size.1),
    }
}

/// Square root of the rectangle's frame area.
fn size(rect: crate::mask_rect::MaskRect, size: (u32, u32)) -> f64 {
    (((rect.x1 - rect.x0) / f64::from(size.0)) * ((rect.y1 - rect.y0) / f64::from(size.1))).sqrt()
}

/// Whether every dimension is measured and within tolerance.
fn continues(dimensions: &Dimensions) -> bool {
    let scalar = |dimension: &Dimension<f64>| match dimension {
        Dimension::Known {
            difference,
            tolerance,
            ..
        } => difference <= tolerance,
        _ => false,
    };
    let position = match dimensions.position {
        Dimension::Known {
            difference,
            tolerance,
            ..
        } => difference <= tolerance,
        _ => false,
    };
    let direction = match dimensions.direction {
        Dimension::Known {
            difference,
            tolerance,
            ..
        } => difference <= tolerance,
        _ => false,
    };
    let colour = match dimensions.colour {
        Dimension::Known {
            difference,
            tolerance,
            ..
        } => difference <= tolerance,
        _ => false,
    };
    scalar(&dimensions.shape) && position && direction && scalar(&dimensions.scale) && colour
}

#[cfg(test)]
mod tests;
