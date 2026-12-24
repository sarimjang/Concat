// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only editorial review: technical, professional and preference kept apart.
//! It advises; it never approves itself or moves a gate.

use crate::editing_profile::Profile;
use crate::editing_strategies::{Comparison, Guide};
use crate::mask_rect::MaskRect;
use crate::render_checks::{Report, Status};
use crate::social_diagnostics::{Abstain, Diagnostic, Finding};
use crate::video_evidence::VideoEvidenceIndex;

/// The six reviewed dimensions, in report order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dimension {
    /// Rhythm and use of time.
    Pacing,
    /// Whether content can be read.
    Readability,
    /// Whether pictures and time stay continuous.
    Continuity,
    /// Whether the important thing is the one seen.
    Emphasis,
    /// What is heard.
    Sound,
    /// Whether it can be used by everyone.
    Accessibility,
}

/// Which layer a judgement belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Only the render report.
    Technical,
    /// Observation, diagnosis, comparison or rule.
    Professional,
    /// A personal choice, never a rule.
    Preference,
}

/// What one judgement says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Supported and without a known problem.
    Pass,
    /// Supported with a problem worth review.
    Concern,
    /// No evidence: never a zero or a default.
    Unknown,
    /// Evidence disagrees with itself or with the claim.
    Conflict,
}

/// Where a citation comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CitationSource {
    /// The decoded render report.
    Render,
    /// An S1 observation.
    Observation,
    /// An S2 diagnosis.
    Diagnosis,
    /// An S3 comparison.
    Comparison,
    /// An E0 rule.
    Rule,
    /// An interface box, cited as focus only.
    Focus,
    /// The reviewer's own stated preference.
    Preference,
}

/// One piece of evidence a judgement rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Citation<'a> {
    /// What kind of evidence it is.
    pub source: CitationSource,
    /// Stable label, never inferred content.
    pub detail: &'a str,
}

/// One judgement on one dimension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judgement<'a> {
    /// The dimension judged.
    pub dimension: Dimension,
    /// The layer of the judgement.
    pub kind: Kind,
    /// The four-state verdict; a preference has none.
    pub verdict: Option<Verdict>,
    /// Evidence, in input order.
    pub evidence: Vec<Citation<'a>>,
    /// A plausible different explanation to check.
    pub counterexample: Option<&'static str>,
}

/// A personal choice with its reason. It is not a rule or a threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preference<'a> {
    /// The dimension it is about.
    pub dimension: Dimension,
    /// What the reviewer prefers.
    pub choice: &'a str,
    /// Why they prefer it.
    pub reason: &'a str,
}

/// An interface box observed at one occurrence. A box is not a gaze.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusBox<'a> {
    /// Clip occurrence.
    pub occurrence: &'a str,
    /// Opaque target reference.
    pub target: &'a str,
    /// Output-frame rectangle.
    pub rect: MaskRect,
}

/// One object seen in a window, with the identity a reviewer verified.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectView<'a> {
    /// Verified object identity, not a colour.
    pub identity: &'a str,
    /// Average colour, which can coincide.
    pub average: [u8; 3],
    /// Output-frame rectangle.
    pub rect: MaskRect,
}

/// Two adjacent views of what is supposed to be the same continuing picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContinuitySample<'a> {
    /// Last view before the join.
    pub before: ObjectView<'a>,
    /// First view after it.
    pub after: ObjectView<'a>,
}

/// Everything one review reads, borrowed and unmodified.
pub struct Source<'a> {
    /// Evidence version the review is made against.
    pub version: u32,
    /// This session's intent.
    pub profile: &'a Profile<'a>,
    /// Observed evidence.
    pub index: &'a VideoEvidenceIndex,
    /// Decoded technical report, from Q1.
    pub render: Option<&'a Report>,
    /// Professional observations from S2.
    pub diagnostics: &'a [Result<Diagnostic<'a>, Abstain>],
    /// Strategy comparison from S3.
    pub comparison: Option<&'a Comparison<'a>>,
    /// Personal choices stated by the reviewer.
    pub preferences: &'a [Preference<'a>],
    /// Interface boxes seen, cited as focus only.
    pub focus: &'a [FocusBox<'a>],
    /// Adjacent views supplied for continuity checks.
    pub continuity: &'a [ContinuitySample<'a>],
}

/// One review, with no release identity and no approval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review<'a> {
    /// Evidence version reviewed.
    pub version: u32,
    /// Identity of the render report, when one was read.
    pub render: Option<&'a str>,
    /// Strategy semantics revision, when a comparison was read.
    pub comparison: Option<u32>,
    /// Judgements in fixed dimension order.
    pub judgements: Vec<Judgement<'a>>,
}

/// What the review can say about shipping. It never says publishable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A technical check is blocked.
    Blocked,
    /// Nothing is blocked, but a review is still not an approval.
    NotPublishable,
}

/// Why a review cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewRefusal {
    /// Evidence is another version than the one requested.
    Version {
        /// Version the index holds.
        expected: u32,
        /// Version the review was asked for.
        found: u32,
    },
    /// Nothing was observed to review.
    Empty,
    /// The evidence has gaps or unknown channels, so it cannot be read in full.
    Incomplete,
}

impl Review<'_> {
    /// Whether a technical block stands. Always not an approval.
    pub fn outcome(&self) -> Outcome {
        if self
            .judgements
            .iter()
            .any(|j| j.kind == Kind::Technical && j.verdict == Some(Verdict::Conflict))
        {
            Outcome::Blocked
        } else {
            Outcome::NotPublishable
        }
    }

    /// A review never marks a version publishable.
    pub fn publishable(&self) -> bool {
        false
    }
}

/// Reviews one version from the supplied technical, professional and
/// preference evidence.
///
/// # Errors
///
/// Refuses when the evidence index is another version than `version`.
pub fn review(source: Source<'_>) -> Result<Review<'_>, ReviewRefusal> {
    let Source {
        version,
        profile,
        index,
        render,
        diagnostics,
        comparison,
        preferences,
        focus,
        continuity,
    } = source;
    // Every observed span must be the requested version, across gaps too.
    let mut tick = 0;
    let mut seen = false;
    loop {
        if let Some(span) = index.spans_at(tick).first().copied() {
            if span.version != version {
                return Err(ReviewRefusal::Version {
                    expected: span.version,
                    found: version,
                });
            }
            tick = span.range.end;
            seen = true;
            continue;
        }
        match index
            .coverage_gaps()
            .into_iter()
            .find(|gap| gap.start <= tick && tick < gap.end)
        {
            Some(gap) => tick = gap.end,
            None => break,
        }
    }
    if !seen {
        return Err(ReviewRefusal::Empty);
    }
    if !index.is_complete() {
        return Err(ReviewRefusal::Incomplete);
    }

    let render_id = render.map(|report| report.id.as_str());

    // One entry per professional observation, in input order.
    struct Hit<'a> {
        dimension: Dimension,
        finding: Finding,
        citation: Citation<'a>,
        counterexample: &'static str,
    }
    let mut hits: Vec<Hit<'_>> = Vec::new();
    for diagnosis in diagnostics.iter().flatten() {
        {
            let dimension = match diagnosis.finding {
                Finding::ExcessWait | Finding::MissingContext => Dimension::Pacing,
                Finding::Readability => Dimension::Readability,
                Finding::MissedCue | Finding::Competition | Finding::FirstResult => {
                    Dimension::Emphasis
                }
            };
            hits.push(Hit {
                dimension,
                finding: diagnosis.finding,
                citation: Citation {
                    source: CitationSource::Diagnosis,
                    detail: diagnosis.reason,
                },
                counterexample: diagnosis.counterexample,
            });
        }
    }

    let mut judgements = Vec::new();
    for dimension in [
        Dimension::Pacing,
        Dimension::Readability,
        Dimension::Continuity,
        Dimension::Emphasis,
        Dimension::Sound,
        Dimension::Accessibility,
    ] {
        let technical_evidence = render_id
            .map(|id| {
                vec![Citation {
                    source: CitationSource::Render,
                    detail: id,
                }]
            })
            .unwrap_or_default();
        judgements.push(Judgement {
            dimension,
            kind: Kind::Technical,
            verdict: Some(technical_verdict(dimension, render)),
            evidence: technical_evidence,
            counterexample: None,
        });

        let (verdict, evidence, counterexample) = match dimension {
            Dimension::Continuity => continuity_verdict(continuity, focus),
            Dimension::Accessibility => accessibility_verdict(profile, comparison),
            // No listening happened, so there is no professional sound
            // judgement to make.
            Dimension::Sound => (Verdict::Unknown, Vec::new(), None),
            _ => {
                let matching: Vec<&Hit<'_>> = hits
                    .iter()
                    .filter(|hit| hit.dimension == dimension)
                    .collect();
                if matching.is_empty() {
                    (Verdict::Unknown, Vec::new(), None)
                } else {
                    let concern = matching
                        .iter()
                        .find(|hit| !matches!(hit.finding, Finding::FirstResult));
                    let confirmed = matching
                        .iter()
                        .find(|hit| hit.finding == Finding::FirstResult);
                    let verdict = match (concern.is_some(), confirmed.is_some()) {
                        (true, true) => Verdict::Conflict,
                        (true, false) => Verdict::Concern,
                        (false, true) => Verdict::Pass,
                        (false, false) => Verdict::Unknown,
                    };
                    let counterexample = concern
                        .map(|hit| hit.counterexample)
                        .or_else(|| confirmed.map(|hit| hit.counterexample));
                    (
                        verdict,
                        matching.iter().map(|hit| hit.citation).collect(),
                        counterexample,
                    )
                }
            }
        };
        judgements.push(Judgement {
            dimension,
            kind: Kind::Professional,
            verdict: Some(verdict),
            evidence,
            counterexample,
        });

        // Recorded after the verdicts, never folded into them.
        for preference in preferences
            .iter()
            .filter(|preference| preference.dimension == dimension)
        {
            judgements.push(Judgement {
                dimension,
                kind: Kind::Preference,
                verdict: None,
                evidence: vec![Citation {
                    source: CitationSource::Preference,
                    detail: preference.reason,
                }],
                counterexample: None,
            });
        }
    }

    Ok(Review {
        version,
        render: render_id,
        comparison: comparison.map(|comparison| comparison.revision),
        judgements,
    })
}

/// Whether a render check is evidence for one dimension.
fn belongs_to(check: crate::render_checks::Check, dimension: Dimension) -> bool {
    use crate::render_checks::{Check, Role};
    if check == Check::Privacy {
        return true;
    }
    match dimension {
        Dimension::Pacing => matches!(check, Check::Duration),
        Dimension::Readability => {
            matches!(check, Check::Reading | Check::SafeArea | Check::Brightness)
                || matches!(check, Check::Region(Role::Caption))
        }
        Dimension::Continuity => matches!(
            check,
            Check::Decode
                | Check::Timestamp
                | Check::Format
                | Check::Duration
                | Check::Matrix
                | Check::Evidence
                | Check::Black
                | Check::PreviewDelta
        ),
        Dimension::Emphasis => {
            matches!(check, Check::Outline | Check::Contrast | Check::Motion)
                || matches!(
                    check,
                    Check::Region(
                        Role::Button | Role::Action | Role::Result | Role::Keyword | Role::Focus
                    )
                )
        }
        Dimension::Sound => matches!(
            check,
            Check::Soundtrack | Check::Samples(_) | Check::Sync | Check::Loudness | Check::TruePeak
        ),
        Dimension::Accessibility => {
            matches!(
                check,
                Check::SafeArea | Check::Reading | Check::Motion | Check::Contrast
            )
        }
    }
}

/// The technical verdict for one dimension, read from its own part of the
/// render report. A dimension the report did not check is unknown.
fn technical_verdict(dimension: Dimension, render: Option<&Report>) -> Verdict {
    let Some(report) = render else {
        return Verdict::Unknown;
    };
    let relevant: Vec<Status> = report
        .findings
        .iter()
        .filter(|finding| belongs_to(finding.check, dimension))
        .map(|finding| finding.status)
        .collect();
    if dimension == Dimension::Sound {
        if report.audio.is_none() {
            return Verdict::Unknown;
        }
    } else if relevant.is_empty() {
        return Verdict::Unknown;
    }
    match relevant.into_iter().max() {
        None => Verdict::Pass,
        Some(Status::Matched) => Verdict::Pass,
        Some(Status::Unchecked) => Verdict::Unknown,
        Some(Status::Failed) => Verdict::Concern,
        Some(Status::Blocked) => Verdict::Conflict,
    }
}

/// Continuity from adjacent verified object views; a box alone is only focus.
fn continuity_verdict<'a>(
    continuity: &'a [ContinuitySample<'a>],
    focus: &'a [FocusBox<'a>],
) -> (Verdict, Vec<Citation<'a>>, Option<&'static str>) {
    if continuity.is_empty() {
        if focus.is_empty() {
            return (Verdict::Unknown, Vec::new(), None);
        }
        return (
            Verdict::Unknown,
            focus
                .iter()
                .map(|box_| Citation {
                    source: CitationSource::Focus,
                    detail: box_.target,
                })
                .collect(),
            Some("A box is not a gaze"),
        );
    }
    let mut verdict = Verdict::Pass;
    let mut evidence = Vec::new();
    let mut counterexample = None;
    for sample in continuity {
        evidence.push(Citation {
            source: CitationSource::Observation,
            detail: sample.before.identity,
        });
        evidence.push(Citation {
            source: CitationSource::Observation,
            detail: sample.after.identity,
        });
        if sample.before.identity != sample.after.identity {
            if sample.before.average == sample.after.average {
                verdict = Verdict::Conflict;
                counterexample = Some("The same average colour can be a different object");
            } else if verdict != Verdict::Conflict {
                verdict = Verdict::Concern;
                counterexample = Some("A changed identity can also be a cut");
            }
        } else if sample.before.average != sample.after.average && verdict == Verdict::Pass {
            verdict = Verdict::Concern;
            counterexample = Some("Lighting can change without a cut");
        }
    }
    (verdict, evidence, counterexample)
}

/// Accessibility from the selected motion guide under a reduced-motion brief.
fn accessibility_verdict<'a>(
    profile: &Profile<'_>,
    comparison: Option<&'a Comparison<'a>>,
) -> (Verdict, Vec<Citation<'a>>, Option<&'static str>) {
    let Some(comparison) = comparison else {
        return (Verdict::Unknown, Vec::new(), None);
    };
    let citation = vec![Citation {
        source: CitationSource::Comparison,
        detail: "motion",
    }];
    if !profile.reduce_motion() {
        return (Verdict::Unknown, citation, None);
    }
    let motions: Vec<Guide> = comparison
        .body
        .iter()
        .map(|treatment| treatment.selected.motion)
        .collect();
    if motions
        .iter()
        .any(|motion| *motion != Guide::Static && *motion != Guide::None)
    {
        (
            Verdict::Concern,
            citation,
            Some("Reduced motion was requested"),
        )
    } else if motions.contains(&Guide::Static) {
        (Verdict::Pass, citation, None)
    } else {
        (Verdict::Unknown, citation, None)
    }
}

#[cfg(test)]
mod tests;
