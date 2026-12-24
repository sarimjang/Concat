// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stable identity and half-open visibility for interface targets observed
//! by S1 ([`crate::video_evidence`]).
//!
//! This module only reorganises observations the caller already collected:
//! it runs no OCR or model, tracks no pixels, composes nothing and writes
//! no timeline. A target's identity rests on several kinds of evidence at
//! once - observed text, outline proportion (`width / height` of its
//! `output-frame` rectangle), relative centre position in the frame, and
//! agreement across adjacent observations. No single OCR string, file
//! name or position alone is an identity: a string is never even read as a
//! file name here, and the same text at a different position or with a
//! different outline is a different target.
//!
//! The similarity thresholds are not built in. The caller declares them in
//! [`Thresholds`] for each build, so there is no hidden constant deciding
//! what counts as "the same".
//!
//! Visibility is reported as half-open tick intervals `[start, end)` taken
//! from the S1 spans (time mapping belongs to [`crate::source_map`] and is
//! not redone here). Only `Visible` spans contribute an observation, so
//! occlusion, cropping or a plain gap ends an interval; intervals are
//! merged only when they touch or overlap, never across a gap.
//!
//! Two cases are refused rather than guessed. The same outline and
//! position carrying entirely different text is a [`Resolution::Conflict`]
//! listing both readings - neither silently the same target nor silently a
//! new one. Several visible targets sharing one name resolve to
//! [`Resolution::Ambiguous`] with every candidate key, in an order that
//! does not depend on input order.
//!
//! Privacy is structural: [`UiTargetIndex::resolve`] with
//! `authorised = false` answers [`Resolution::Unavailable`] before it
//! looks at the name or the version, and [`UiTargetIndex::targets`] /
//! [`UiTargetIndex::conflicts`] return nothing, so an unauthorised answer
//! is identical whether or not the target exists. The index is bound to
//! the evidence version it was built from: querying it against another
//! version is refused with [`Error::VersionMismatch`] rather than reusing
//! the older answer, and changed evidence must be rebuilt. The same
//! observations, in any input order, give the same index.

use crate::mask_rect::MaskRect;
use crate::video_evidence::{EvidenceSpan, TickRange, Visibility};

/// A centre position in frame fractions: `x` across, `y` down, each
/// relative to the `output-frame` size declared at build time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Across, as a fraction of the frame width.
    pub x: f64,
    /// Down, as a fraction of the frame height.
    pub y: f64,
}

/// Per-build similarity limits, declared by the caller. Two observations
/// can only be the same target when every limit holds at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    /// Largest allowed difference in outline proportion (`width / height`).
    pub aspect: f64,
    /// Largest allowed distance between relative centres, in frame
    /// fractions.
    pub position: f64,
    /// Smallest allowed text similarity (see the module docs for the
    /// metric) for two readings to count as the same text.
    pub text_similarity: f64,
}

/// One observed reading of a target: the evidence a decision was made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The observed text (the S1 `ui_refs` label). Not a file name.
    pub text: String,
    /// Outline proportion, rectangle width over height.
    pub aspect: f64,
    /// Relative centre of the rectangle in the frame.
    pub centre: Point,
    /// Half-open tick range this reading covers.
    pub range: TickRange,
}

/// A target with a stable key, its half-open visibility intervals, and the
/// evidence that established it.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// Stable key, assigned canonically at build time. Never inferred
    /// from the text alone.
    pub key: u64,
    /// Representative observed text (the cluster's first reading).
    pub text: String,
    /// Representative outline proportion.
    pub aspect: f64,
    /// Representative relative centre.
    pub centre: Point,
    /// Half-open `[start, end)` tick intervals, ascending, never bridging
    /// a gap.
    pub intervals: Vec<TickRange>,
    /// Every observation assigned to this target, in canonical order.
    pub evidence: Vec<Reading>,
    /// Transitions between consecutive evidence readings that touch or
    /// overlap in ticks: agreement across adjacent frames.
    pub adjacent_agreements: usize,
    /// Assigned evidence over assigned plus conflicting evidence for this
    /// target, in `0.0..=1.0`. A clean target is `1.0`.
    pub confidence: f64,
}

/// Two or more readings that cannot be attributed to one target, kept
/// side by side instead of resolved silently.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    /// Both (or every) competing readings, in canonical order.
    pub readings: Vec<Reading>,
}

/// The answer to a name lookup.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolution {
    /// Exactly one visible target carries this name.
    Found(Target),
    /// Several visible targets share this name. Every candidate key is
    /// listed, ascending; the first input is never chosen silently.
    Ambiguous {
        /// All matching target keys, ascending.
        candidates: Vec<u64>,
    },
    /// The name belongs to readings that conflict with each other.
    Conflict {
        /// Both competing readings.
        readings: Vec<Reading>,
    },
    /// No target carries this name.
    Missing,
    /// The caller is not authorised to see targets. Carries no key, text
    /// or position, and is identical whether or not the name exists.
    Unavailable,
}

/// Why an index could not be built, or an answer was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A declared threshold is not finite, is negative, or (for text
    /// similarity) outside `0.0..=1.0`.
    InvalidThresholds,
    /// The declared frame size has a zero side.
    InvalidFrame,
    /// An observation is malformed: a blank text, a non-finite or
    /// inverted rectangle, or an empty tick range.
    InvalidObservation,
    /// The observations (or the requested answer) belong to another
    /// evidence version than the index's.
    VersionMismatch {
        /// The index's version.
        expected: u32,
        /// The version that was found instead.
        found: u32,
    },
}

/// Targets built from one version of the S1 observations.
#[derive(Clone, Debug, PartialEq)]
pub struct UiTargetIndex {
    version: u32,
    targets: Vec<Target>,
    conflicts: Vec<Conflict>,
}

/// One cluster of observations believed to be one target, before keys are
/// assigned.
struct Cluster {
    prototype: Reading,
    evidence: Vec<Reading>,
    conflicts_against: usize,
}

impl UiTargetIndex {
    /// Builds the index from S1 observations for evidence `version`.
    ///
    /// `frame` is the `output-frame` size the rectangles are measured in;
    /// relative centres are fractions of it. `thresholds` are the caller's
    /// own similarity limits. Only `Visible` spans contribute readings.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidThresholds`] or [`Error::InvalidFrame`] for
    /// unusable declarations, [`Error::VersionMismatch`] when any
    /// observation belongs to another version (the smallest such version
    /// is reported, so the error does not depend on input order), and
    /// [`Error::InvalidObservation`] for a blank text, a bad rectangle or
    /// an empty tick range. A refused build produces no index.
    pub fn build(
        version: u32,
        frame: (u32, u32),
        thresholds: Thresholds,
        spans: &[EvidenceSpan],
    ) -> Result<Self, Error> {
        if !thresholds.aspect.is_finite()
            || thresholds.aspect < 0.0
            || !thresholds.position.is_finite()
            || thresholds.position < 0.0
            || !thresholds.text_similarity.is_finite()
            || !(0.0..=1.0).contains(&thresholds.text_similarity)
        {
            return Err(Error::InvalidThresholds);
        }
        if frame.0 == 0 || frame.1 == 0 {
            return Err(Error::InvalidFrame);
        }
        // The smallest mismatched version is reported so the refusal is
        // stable under input reordering.
        if let Some(found) = spans
            .iter()
            .map(|span| span.version)
            .filter(|span_version| *span_version != version)
            .min()
        {
            return Err(Error::VersionMismatch {
                expected: version,
                found,
            });
        }

        let mut readings: Vec<Reading> = Vec::new();
        for span in spans {
            if span.range.end <= span.range.start {
                return Err(Error::InvalidObservation);
            }
            for (text, rect) in &span.ui_refs {
                let reading = reading_of(text, *rect, frame, span.range)?;
                if span.visibility == Visibility::Visible {
                    readings.push(reading);
                }
            }
        }
        readings.sort_by(compare_readings);
        readings.dedup();

        let mut clusters: Vec<Cluster> = Vec::new();
        let mut conflicts: Vec<Conflict> = Vec::new();
        for reading in readings {
            let mut same: Vec<usize> = Vec::new();
            let mut conflicting: Vec<usize> = Vec::new();
            for (index, cluster) in clusters.iter().enumerate() {
                let shape_and_position = shape_agrees(&reading, &cluster.prototype, thresholds)
                    && position_agrees(&reading, &cluster.prototype, thresholds);
                if !shape_and_position {
                    continue;
                }
                if text_similarity(&reading.text, &cluster.prototype.text)
                    >= thresholds.text_similarity
                {
                    same.push(index);
                } else {
                    conflicting.push(index);
                }
            }
            match (same.len(), conflicting.len()) {
                (1, _) => {
                    let cluster = &mut clusters[same[0]];
                    cluster.evidence.push(reading);
                }
                (0, 0) => clusters.push(Cluster {
                    prototype: reading.clone(),
                    evidence: vec![reading],
                    conflicts_against: 0,
                }),
                // Same outline and position under entirely different text:
                // a conflict with both readings, never a silent merge or
                // a silent new target.
                (0, _) => {
                    let mut involved: Vec<Reading> = conflicting
                        .iter()
                        .map(|&index| clusters[index].prototype.clone())
                        .collect();
                    for &index in &conflicting {
                        clusters[index].conflicts_against += 1;
                    }
                    involved.push(reading);
                    add_conflict(&mut conflicts, involved);
                }
                // Several clusters match on every dimension: refuse to
                // attribute the reading to any of them.
                _ => {
                    let mut involved: Vec<Reading> = same
                        .iter()
                        .chain(&conflicting)
                        .map(|&index| clusters[index].prototype.clone())
                        .collect();
                    for &index in same.iter().chain(&conflicting) {
                        clusters[index].conflicts_against += 1;
                    }
                    involved.push(reading);
                    add_conflict(&mut conflicts, involved);
                }
            }
        }
        for conflict in &mut conflicts {
            conflict.readings.sort_by(compare_conflict_readings);
            let mut seen: Vec<Reading> = Vec::new();
            conflict.readings.retain(|reading| {
                if seen.iter().any(|have| same_identity(have, reading)) {
                    false
                } else {
                    seen.push(reading.clone());
                    true
                }
            });
        }

        let mut targets: Vec<Target> = clusters
            .into_iter()
            .map(|cluster| {
                let intervals = merge_intervals(&cluster.evidence);
                let adjacent_agreements = cluster
                    .evidence
                    .windows(2)
                    .filter(|pair| pair[1].range.start <= pair[0].range.end)
                    .count();
                let assigned = cluster.evidence.len();
                let confidence = assigned as f64 / (assigned + cluster.conflicts_against) as f64;
                Target {
                    key: 0,
                    text: cluster.prototype.text.clone(),
                    aspect: cluster.prototype.aspect,
                    centre: cluster.prototype.centre,
                    intervals,
                    evidence: cluster.evidence,
                    adjacent_agreements,
                    confidence,
                }
            })
            .collect();
        // Keys follow a canonical order (first visibility, then text, then
        // centre, then outline), never the input order.
        targets.sort_by(compare_targets);
        for (position, target) in targets.iter_mut().enumerate() {
            target.key = position as u64 + 1;
        }
        conflicts.sort_by(|a, b| {
            compare_conflict_readings(
                a.readings.first().expect("conflict has readings"),
                b.readings.first().expect("conflict has readings"),
            )
        });

        Ok(Self {
            version,
            targets,
            conflicts,
        })
    }

    /// The evidence version this index was built from.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Every target, in key order. Empty when `authorised` is false.
    pub fn targets(&self, authorised: bool) -> &[Target] {
        if authorised { &self.targets } else { &[] }
    }

    /// Every conflict, in canonical order. Empty when not authorised.
    pub fn conflicts(&self, authorised: bool) -> &[Conflict] {
        if authorised { &self.conflicts } else { &[] }
    }

    /// Resolves one observed name against this index.
    ///
    /// An unauthorised caller always receives
    /// [`Resolution::Unavailable`] - before the name or version is even
    /// examined - so the answer leaks nothing about existence. An
    /// authorised caller asking against another evidence version is
    /// refused rather than handed the older answer.
    ///
    /// # Errors
    ///
    /// Returns [`Error::VersionMismatch`] when `version` differs from the
    /// index's version.
    pub fn resolve(&self, name: &str, authorised: bool, version: u32) -> Result<Resolution, Error> {
        if !authorised {
            return Ok(Resolution::Unavailable);
        }
        if version != self.version {
            return Err(Error::VersionMismatch {
                expected: self.version,
                found: version,
            });
        }
        // A conflicting name is reported before any single target: the
        // readings it could mean cannot both be true of one target.
        if let Some(conflict) = self
            .conflicts
            .iter()
            .find(|conflict| conflict.readings.iter().any(|reading| reading.text == name))
        {
            return Ok(Resolution::Conflict {
                readings: conflict.readings.clone(),
            });
        }
        let mut matches = self.targets.iter().filter(|target| target.text == name);
        match (matches.next(), matches.next()) {
            (None, _) => Ok(Resolution::Missing),
            (Some(target), None) => Ok(Resolution::Found(target.clone())),
            (Some(first), Some(_)) => {
                let mut candidates = vec![first.key];
                candidates.extend(
                    self.targets
                        .iter()
                        .filter(|target| target.text == name && target.key != first.key)
                        .map(|target| target.key),
                );
                candidates.sort_unstable();
                Ok(Resolution::Ambiguous { candidates })
            }
        }
    }
}

/// Builds one reading from an S1 observation, validating the rectangle
/// and text. The rectangle is in `output-frame` coordinates; the centre
/// is converted to a frame fraction here, once.
fn reading_of(
    text: &str,
    rect: MaskRect,
    frame: (u32, u32),
    range: TickRange,
) -> Result<Reading, Error> {
    if text.trim().is_empty()
        || !rect.x0.is_finite()
        || !rect.y0.is_finite()
        || !rect.x1.is_finite()
        || !rect.y1.is_finite()
        || rect.x1 <= rect.x0
        || rect.y1 <= rect.y0
    {
        return Err(Error::InvalidObservation);
    }
    Ok(Reading {
        text: text.to_string(),
        aspect: (rect.x1 - rect.x0) / (rect.y1 - rect.y0),
        centre: Point {
            x: (rect.x0 + rect.x1) / 2.0 / f64::from(frame.0),
            y: (rect.y0 + rect.y1) / 2.0 / f64::from(frame.1),
        },
        range,
    })
}

/// Whether two readings have the same outline proportion within the
/// caller's limit.
fn shape_agrees(a: &Reading, b: &Reading, thresholds: Thresholds) -> bool {
    (a.aspect - b.aspect).abs() <= thresholds.aspect
}

/// Whether two relative centres are within the caller's distance limit.
fn position_agrees(a: &Reading, b: &Reading, thresholds: Thresholds) -> bool {
    let dx = a.centre.x - b.centre.x;
    let dy = a.centre.y - b.centre.y;
    (dx * dx + dy * dy).sqrt() <= thresholds.position
}

/// Text similarity in `0.0..=1.0`: one minus the Levenshtein distance over
/// characters, normalised by the longer string. Identical strings score
/// `1.0`; strings sharing nothing score near `0.0`.
fn text_similarity(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, a_char) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, b_char) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(a_char != b_char);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    1.0 - previous[b.len()] as f64 / longest as f64
}

/// Canonical reading order: by tick range, then text, then centre, then
/// outline. Total orders only, so sorting never depends on input order.
fn compare_readings(a: &Reading, b: &Reading) -> std::cmp::Ordering {
    a.range
        .start
        .cmp(&b.range.start)
        .then(a.range.end.cmp(&b.range.end))
        .then(a.text.cmp(&b.text))
        .then(a.centre.y.total_cmp(&b.centre.y))
        .then(a.centre.x.total_cmp(&b.centre.x))
        .then(a.aspect.total_cmp(&b.aspect))
}

/// Canonical order inside one conflict: by text first, so both competing
/// readings are listed in a stable, input-order-independent spelling.
fn compare_conflict_readings(a: &Reading, b: &Reading) -> std::cmp::Ordering {
    a.text
        .cmp(&b.text)
        .then(a.aspect.total_cmp(&b.aspect))
        .then(a.centre.y.total_cmp(&b.centre.y))
        .then(a.centre.x.total_cmp(&b.centre.x))
        .then(a.range.start.cmp(&b.range.start))
        .then(a.range.end.cmp(&b.range.end))
}

/// Whether two readings share text, outline and centre (the tick range
/// may differ).
fn same_identity(a: &Reading, b: &Reading) -> bool {
    a.text == b.text && a.aspect == b.aspect && a.centre == b.centre
}

/// Adds a set of competing readings to the conflict list, merging into an
/// existing conflict that already shares one of them.
fn add_conflict(conflicts: &mut Vec<Conflict>, involved: Vec<Reading>) {
    if let Some(existing) = conflicts.iter_mut().find(|conflict| {
        conflict
            .readings
            .iter()
            .any(|reading| involved.iter().any(|other| same_identity(reading, other)))
    }) {
        for reading in involved {
            if !existing
                .readings
                .iter()
                .any(|have| same_identity(have, &reading))
            {
                existing.readings.push(reading);
            }
        }
    } else {
        conflicts.push(Conflict { readings: involved });
    }
}

/// Merges half-open ranges that touch or overlap. A gap of even one tick
/// keeps the ranges separate.
fn merge_intervals(evidence: &[Reading]) -> Vec<TickRange> {
    let mut intervals: Vec<TickRange> = Vec::new();
    for reading in evidence {
        // `evidence` is in canonical (range-first) order.
        if let Some(last) = intervals.last_mut()
            && reading.range.start <= last.end
        {
            last.end = last.end.max(reading.range.end);
        } else {
            intervals.push(reading.range);
        }
    }
    intervals
}

/// Canonical target order for key assignment: first interval, then text,
/// then centre, then outline.
fn compare_targets(a: &Target, b: &Target) -> std::cmp::Ordering {
    let first = |target: &Target| {
        (
            target.intervals.first().map_or(0, |range| range.start),
            target.intervals.first().map_or(0, |range| range.end),
        )
    };
    first(a)
        .cmp(&first(b))
        .then(a.text.cmp(&b.text))
        .then(a.centre.y.total_cmp(&b.centre.y))
        .then(a.centre.x.total_cmp(&b.centre.x))
        .then(a.aspect.total_cmp(&b.aspect))
}

#[cfg(test)]
mod tests;
