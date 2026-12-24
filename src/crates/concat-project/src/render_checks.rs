// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only checks on decoded, opaque SDR frames. A match is evidence
//! only for the declared controls, never approval to publish.

use crate::video_evidence::VideoEvidenceIndex;
use concat_core::{Frame, FrameRate, Rational};
mod guidance;
mod sound;
pub use guidance::{Display, Measurement, Motion, Outline};
pub use sound::{AudioPlan, AudioReport, Meter, Sound};

/// Half-open output-frame pixels: left, top, right, bottom.
pub type Rect = [u32; 4];
/// What an independently approved patch represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Subtitle glyphs or their expected absence.
    Caption,
    /// Word that must remain readable.
    Keyword,
    /// UI control including alternate choices.
    Button,
    /// Essential operation.
    Action,
    /// First or only result.
    Result,
    /// Last picture before a cut.
    BeforeCut,
    /// First picture after a cut.
    AfterCut,
    /// Intermediate transition state.
    Transition,
    /// Visible multiplier, including the return to normal speed.
    Speed,
    /// Focus target.
    Focus,
    /// Framing landmark.
    Camera,
    /// Exact opaque safe replacement, independent of display tolerance.
    Mask,
    /// Fully displayed reading card.
    Card,
}
/// Reference pixels, not an observation copied from the output under test.
#[derive(Clone, Copy)]
pub struct Patch<'a> {
    /// Meaning of the witness.
    pub role: Role,
    /// Required output-frame bounds, without clipping.
    pub rect: Rect,
    /// Opaque reference cropped to the rectangle, at playback resolution.
    pub image: &'a Frame,
}
/// Controls for one output tick.
#[derive(Clone, Default)]
pub struct Expected<'a> {
    /// Intentional fade or black. Does not disable any other checks.
    pub allow_black: bool,
    /// Inclusive interval for mean SDR brightness on the 0–255 scale.
    pub brightness: Option<(u8, u8)>,
    /// Required even when S1 does not independently flag this tick.
    pub private: bool,
    /// Optional outline control for this tick.
    pub outline: Option<Outline>,
    /// All designated regions must survive simultaneously.
    pub patches: Vec<Patch<'a>>,
}
/// One version and one playback size. Ticks in S1 must be output frames.
pub struct Plan<'a> {
    /// Revision shared with the evidence index.
    pub version: u32,
    /// Actual comparison resolution, not source resolution.
    pub size: (u32, u32),
    /// Output timeline clock.
    pub fps: FrameRate,
    /// Caption-safe rectangle in this output.
    pub safe: Rect,
    /// Maximum absolute RGB channel error for preview and ordinary witnesses.
    pub tolerance: u8,
    /// Expected output matrix tag, using the decoder's naming convention.
    pub matrix: &'a str,
    /// Ordered controls including all normally uninteresting frames.
    pub frames: &'a [Expected<'a>],
    /// Minimum uninterrupted display time of one designated card in seconds.
    pub reading: Option<Rational>,
    /// Required motion and settling of one outline burst.
    pub motion: Option<Motion>,
    /// Shared audio controls. None requests a picture-only comparison.
    pub audio: Option<AudioPlan<'a>>,
}
/// One slot in the output clock. Do not compress unsampled slots away.
pub enum Picture {
    /// No attempt was made.
    Missing,
    /// Decoder failed.
    Error,
    /// Actual decoded picture and its measured presentation time.
    Decoded(Frame, Option<Rational>),
}
/// Two independently obtained pictures at the same planned tick.
pub struct Pair {
    /// Composite preview.
    pub preview: Picture,
    /// Decoded artifact.
    pub output: Picture,
    /// Separate voice and subtitle privacy review for this output tick.
    pub clearance: Option<(bool, bool)>,
}
/// Measurements from one output artifact.
pub struct Output<'a> {
    /// Stable identifier for this artifact, not just a file name.
    pub id: &'a str,
    /// Observed video matrix; absent when unknown.
    pub matrix: Option<&'a str>,
    /// Measured output duration, not a copy of the plan.
    pub duration: Option<Rational>,
    /// Independently decoded sound and measurements.
    pub sound: Option<Sound<'a>>,
}
/// Check scope, so a broken export does not implicate a good preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// Expected controls or S1 observation.
    Plan,
    /// Composite preview only.
    Preview,
    /// Decoded artifact only.
    Output,
    /// Preview versus output.
    Difference,
}
/// A technical observation, ordered by precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Status {
    /// All requested technical checks matched.
    #[default]
    Matched,
    /// Evidence was not sufficient.
    Unchecked,
    /// At least one known mismatch.
    Failed,
    /// Required privacy could not be demonstrated.
    Blocked,
}
/// Localized reason for a non-match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Malformed or empty plan.
    Contract,
    /// S1 extent, version, visibility or coverage.
    Evidence,
    /// Missing or failed decode.
    Decode,
    /// Wrong playback size or unsupported pixels.
    Format,
    /// Presentation time.
    Timestamp,
    /// Wrong stream length.
    Duration,
    /// Unplanned near-black picture.
    Black,
    /// Mean brightness out of limits.
    Brightness,
    /// Color matrix.
    Matrix,
    /// Difference between the two pictures.
    PreviewDelta,
    /// Region missing or pixels differ.
    Region(Role),
    /// Out of frame or wrong template dimensions.
    Bounds(Role),
    /// Caption leaves the safe rectangle.
    SafeArea,
    /// Required privacy proof absent or failed.
    Privacy,
    /// Insufficient continuous complete card time.
    Reading,
    /// Missing, misplaced or malformed outline.
    Outline,
    /// Insufficient local outline contrast.
    Contrast,
    /// Wrong number of completed pulses or insufficient settling.
    Motion,
    /// PCM coverage, sample rate or origin.
    Soundtrack,
    /// First sample that does not match the reference.
    Samples(usize),
    /// Unique cue missing, ambiguous or displaced.
    Sync,
    /// Integrated LUFS.
    Loudness,
    /// True peak in dBTP.
    TruePeak,
}
/// One finding. Frame indices are zero based; stream findings have no index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finding {
    /// Which observation was checked.
    pub lane: Lane,
    /// Output frame index, if local.
    pub frame: Option<usize>,
    /// What did not match.
    pub check: Check,
    /// Whether evidence is absent or a known failure occurred.
    pub status: Status,
}
/// Technical evidence only, retaining neither raw pictures nor sound.
#[derive(Debug)]
pub struct Report {
    /// Output identity.
    pub id: String,
    /// Revision of the checked plan.
    pub version: u32,
    /// Output clock for all frame findings.
    pub fps: FrameRate,
    /// Measured file duration, absent if unverified.
    pub duration: Option<Rational>,
    /// Observed file matrix tag.
    pub matrix: Option<String>,
    /// Compared size.
    pub size: (u32, u32),
    /// Requested ticks.
    pub expected: usize,
    /// Time-verified pictures for preview and output respectively.
    pub covered: [usize; 2],
    /// Localized reasons. Empty only on a complete match.
    pub findings: Vec<Finding>,
    /// Temporal evidence from the decoded artifact.
    pub display: Display,
    /// Audio evidence; absent for a picture-only check.
    pub audio: Option<AudioReport>,
}
impl Report {
    /// Most severe finding, never authorization to publish.
    pub fn status(&self) -> Status {
        self.findings
            .iter()
            .map(|f| f.status)
            .max()
            .unwrap_or_default()
    }
}
impl Report {
    fn note(&mut self, lane: Lane, frame: Option<usize>, check: Check, status: Status) {
        self.findings.push(Finding {
            lane,
            frame,
            check,
            status,
        });
    }
    fn measure<T: PartialEq>(&mut self, reading: Option<T>, expected: T, check: Check) {
        if reading.as_ref() != Some(&expected) {
            self.note(
                Lane::Output,
                None,
                check,
                if reading.is_none() {
                    Status::Unchecked
                } else {
                    Status::Failed
                },
            );
        }
    }
}
fn inside([l, t, r, b]: Rect, [x, y, w, h]: Rect) -> bool {
    l < r && t < b && l >= x && t >= y && r <= w && b <= h
}
fn opaque(f: &Frame) -> bool {
    f.depth() == concat_core::frame::Depth::Eight
        && f.pixels().as_chunks::<4>().0.iter().all(|p| p[3] == 255)
}
fn different(a: &[u8], b: &[u8], limit: u8) -> bool {
    a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > limit)
}
fn check_patch(frame: &Frame, p: &Patch<'_>, plan: &Plan<'_>) -> Result<(), Check> {
    let [l, t, r, b] = p.rect;
    if !inside(p.rect, [0, 0, frame.width(), frame.height()])
        || (r - l, b - t) != (p.image.width(), p.image.height())
        || !opaque(p.image)
    {
        return Err(Check::Bounds(p.role));
    }
    if p.role == Role::Caption && !inside(p.rect, plan.safe) {
        return Err(Check::SafeArea);
    }
    let limit = if p.role == Role::Mask {
        0
    } else {
        plan.tolerance
    };
    let start = l as usize * 4;
    let end = r as usize * 4;
    for (row, reference) in frame.rows().skip(t as usize).zip(p.image.rows()) {
        if different(&row[start..end], reference, limit) {
            return Err(Check::Region(p.role));
        }
    }
    Ok(())
}

fn picture(
    report: &mut Report,
    plan: &Plan<'_>,
    i: usize,
    lane: Lane,
    picture: Picture,
) -> Option<Frame> {
    let mut issue = |check, status| report.note(lane, Some(i), check, status);
    let (frame, time) = match picture {
        Picture::Missing => {
            issue(Check::Decode, Status::Unchecked);
            return None;
        }
        Picture::Error => {
            issue(Check::Decode, Status::Failed);
            return None;
        }
        Picture::Decoded(f, t) => (f, t),
    };
    if (frame.width(), frame.height()) != plan.size || !opaque(&frame) {
        issue(Check::Format, Status::Failed);
        return None;
    }
    if time != Some(plan.fps.time_of_frame(i as i64)) {
        issue(
            Check::Timestamp,
            if time.is_some() {
                Status::Failed
            } else {
                Status::Unchecked
            },
        );
        return None;
    }
    let expected = &plan.frames[i];
    let mut black = true;
    let mut sum = 0_u64;
    for p in frame.pixels().as_chunks::<4>().0 {
        black &= p[0] <= 4 && p[1] <= 4 && p[2] <= 4;
        sum += 54 * u64::from(p[0]) + 183 * u64::from(p[1]) + 19 * u64::from(p[2]);
    }
    if black && !expected.allow_black {
        issue(Check::Black, Status::Failed)
    }
    let brightness = sum as f64 / (64. * frame.pixels().len() as f64);
    if let Some((lo, hi)) = expected.brightness
        && !(f64::from(lo)..=f64::from(hi)).contains(&brightness)
    {
        issue(Check::Brightness, Status::Failed)
    }
    for patch in &expected.patches {
        if let Err(check) = check_patch(&frame, patch, plan) {
            issue(check, Status::Failed)
        }
    }
    report.covered[usize::from(lane == Lane::Output)] += 1;
    Some(frame)
}

/// Compare decoded slots with the supplied timeline without modifying it.
/// A slot is consumed per output tick. Supply explicit missing slots for
/// sampling gaps and report actual decoder timestamps, never synthesized ones.
pub fn inspect(
    plan: &Plan<'_>,
    index: &VideoEvidenceIndex,
    output: &Output<'_>,
    stream: impl IntoIterator<Item = Pair>,
) -> Report {
    let n = plan.frames.len();
    let mut report = Report {
        id: output.id.into(),
        version: plan.version,
        fps: plan.fps,
        duration: output.duration,
        matrix: output.matrix.map(str::to_owned),
        size: plan.size,
        expected: n,
        covered: [0; 2],
        findings: Vec::new(),
        display: Display::default(),
        audio: None,
    };
    let evidence = index.summary();
    let protected = evidence.sensitive
        || plan
            .frames
            .iter()
            .any(|e| e.private || e.patches.iter().any(|p| p.role == Role::Mask));
    let fps = plan.fps.fps();
    if n == 0
        || n > u32::MAX as usize
        || output.id.trim().is_empty()
        || plan.matrix.trim().is_empty()
        || plan.tolerance == 255
        || !inside(plan.safe, [0, 0, plan.size.0, plan.size.1])
        || FrameRate::checked(fps.numerator(), fps.denominator()).is_none()
    {
        report.note(
            Lane::Plan,
            None,
            Check::Contract,
            if protected {
                Status::Blocked
            } else {
                Status::Unchecked
            },
        );
        return report;
    }
    let risk = if protected {
        Status::Blocked
    } else {
        Status::Unchecked
    };
    if !evidence.complete || !index.spans_at(n as u32).is_empty() {
        report.note(Lane::Plan, None, Check::Evidence, risk);
    }
    let duration = plan.fps.time_of_frame(n as i64);
    report.measure(output.duration, duration, Check::Duration);
    if protected && output.duration != Some(duration) {
        report.note(Lane::Output, None, Check::Privacy, Status::Blocked);
    }
    report.measure(output.matrix, plan.matrix, Check::Matrix);
    let mut slots = stream.into_iter().fuse();
    let mut sequence = guidance::Sequence::default();
    for (i, expected) in plan.frames.iter().enumerate() {
        let spans = index.spans_at(i as u32);
        let obs = spans.first();
        let valid = obs.is_some_and(|s| {
            s.version == plan.version
                && s.visibility == crate::video_evidence::Visibility::Visible
                && !s.signals.channel_speech.is_empty()
                && s.signals.channel_speech.iter().all(Option::is_some)
        });
        if !valid {
            report.note(Lane::Plan, Some(i), Check::Evidence, risk);
        }
        let has = |role| expected.patches.iter().any(|p| p.role == role);
        if let Some(span) = obs {
            for (required, role) in [
                (span.signals.action, Role::Action),
                (
                    span.signals.first_result || span.signals.update,
                    Role::Result,
                ),
                (span.signals.consent, Role::Button),
            ] {
                if required && !has(role) {
                    report.note(
                        Lane::Output,
                        Some(i),
                        Check::Region(role),
                        Status::Unchecked,
                    );
                }
            }
        }
        let pair = slots.next().unwrap_or(Pair {
            preview: Picture::Missing,
            output: Picture::Missing,
            clearance: None,
        });
        let preview = picture(&mut report, plan, i, Lane::Preview, pair.preview);
        let decoded = picture(&mut report, plan, i, Lane::Output, pair.output);
        sequence.observe(&mut report, plan, i, decoded.as_ref());
        if let (Some(a), Some(b)) = (&preview, &decoded)
            && different(a.pixels(), b.pixels(), plan.tolerance)
        {
            report.note(
                Lane::Difference,
                Some(i),
                Check::PreviewDelta,
                Status::Failed,
            );
        }
        if expected.private || has(Role::Mask) || obs.is_some_and(|s| s.signals.sensitive) {
            for (lane, frame) in [(Lane::Preview, preview), (Lane::Output, decoded)] {
                let safe = valid
                    && has(Role::Mask)
                    && frame.is_some_and(|f| {
                        expected
                            .patches
                            .iter()
                            .filter(|p| p.role == Role::Mask)
                            .all(|p| check_patch(&f, p, plan).is_ok())
                    });
                if !safe || (lane == Lane::Output && pair.clearance != Some((true, true))) {
                    report.note(lane, Some(i), Check::Privacy, Status::Blocked);
                }
            }
        }
    }
    sequence.finish(&mut report, plan);
    if let Some(audio) = &plan.audio {
        report.audio = Some(sound::compare(&mut report, audio, plan.fps, output));
    }
    // Stop at the first out-of-plan slot, even on an unbounded producer.
    if let Some(extra) = slots.next() {
        let mut any = false;
        for (lane, picture) in [(Lane::Preview, extra.preview), (Lane::Output, extra.output)] {
            if !matches!(picture, Picture::Missing) {
                any = true;
                report.note(lane, Some(n), Check::Duration, Status::Failed);
                if protected {
                    report.note(lane, Some(n), Check::Privacy, Status::Blocked);
                }
            }
        }
        if !any {
            report.note(Lane::Plan, Some(n), Check::Evidence, risk);
        }
    }
    report
}
#[cfg(test)]
mod tests;
