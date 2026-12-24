// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A versioned, read-only style profile of one authorised reference.
//!
//! The study takes already-measured aggregates only: no frames are
//! accepted, kept or redistributed. Every feature is marked
//! [`Basis::Measured`] (with its sample count), [`Basis::Inferred`]
//! (with its reason and confidence) or [`Basis::Unknown`] (missing
//! observations are never reported as zero). Measured features
//! assert no confidence number; their sample count is the evidence.
//! Source and rights are the caller's recorded declaration: this
//! module checks they are present, it cannot verify them. The
//! profile reports
//! distributions for the single studied reference only: it carries no
//! per-shot sequence, cut list or timeline, and makes no claim about a
//! general style or an audience.

/// The profile version this build produces; older versions are refused.
pub const PROFILE_VERSION: u32 = 1;

/// What kind of feature a [`Feature`] describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureKind {
    /// Observed shot lengths, in the series unit (seconds).
    ShotLength,
    /// Observed rhythm or tempo samples, in the series unit.
    Rhythm,
    /// Observed transitions between shots.
    Transition,
    /// Observed motion samples, in the series unit.
    Motion,
    /// Observed composition samples, in the series unit.
    Composition,
    /// Observed colour samples, in the series unit.
    Colour,
    /// Observed sound samples, in the series unit.
    Sound,
    /// A caller's guessed style intent or genre, never measured.
    StyleIntent,
}

/// How a [`Feature`] is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// Directly counted from the observed samples.
    Measured,
    /// Guessed by a caller; carries a reason and a confidence.
    Inferred,
    /// Not observed: no samples, or nothing observable. Never zero.
    Unknown,
}

/// The scope a profile speaks for: exactly the one reference studied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceScope {
    /// One reference only; nothing is claimed about other films
    /// or about viewers.
    SingleReference,
}

/// An authorised reference: its source and the rights it was studied
/// under, recorded as labels. Blank values are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferenceAccess<'a> {
    /// Where the reference came from.
    pub source: &'a str,
    /// The rights under which it may be studied.
    pub rights: &'a str,
}

/// One already-measured numeric series supplied by the caller.
///
/// Samples are aggregates the caller measured elsewhere, in `unit`;
/// this module accepts no picture or sound content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasuredSeries<'a> {
    /// Which feature these samples measure.
    pub kind: FeatureKind,
    /// The unit the samples are in; blank is refused when samples
    /// are present.
    pub unit: &'a str,
    /// The measured samples, in any order.
    pub samples: &'a [f64],
}

/// A transition kind a caller could observe at a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionKind {
    /// An instantaneous cut.
    Cut,
    /// A dissolve or cross-fade.
    CrossFade,
    /// A wipe.
    Wipe,
    /// Any other observed transition.
    Other,
}

/// One cut's transition as observed by the caller. `observed` is
/// false (or `kind` is `None`) when the transition type cannot be
/// observed; such a cut is never counted as measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionObservation {
    /// The observed transition kind, when one could be seen.
    pub kind: Option<TransitionKind>,
    /// Whether the transition type could be observed at all.
    pub observed: bool,
}

/// A caller's guess, kept apart from anything measured. A guess
/// about a transition stays a transition feature: its `kind` is
/// the feature it guesses at, and its basis is inferred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inference<'a> {
    /// The feature this guess is about.
    pub kind: FeatureKind,
    /// The guessed label.
    pub label: &'a str,
    /// Why the caller believes it.
    pub reason: &'a str,
    /// The caller's confidence in `0..=1`.
    pub confidence: f64,
}

/// Everything one study is given: authorised access, measured
/// aggregates, observed transitions, guesses, and declared limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceMaterial<'a> {
    /// Source and rights of the reference.
    pub access: ReferenceAccess<'a>,
    /// Measured numeric series, at most one per [`FeatureKind`].
    pub series: &'a [MeasuredSeries<'a>],
    /// One observation per cut.
    pub transitions: &'a [TransitionObservation],
    /// Caller guesses, reported as inferred features.
    pub inferences: &'a [Inference<'a>],
    /// Limits of this study, carried onto the profile.
    pub limitations: &'a [&'a str],
    /// Counterexamples to any reading of the features.
    pub counterexamples: &'a [&'a str],
}

/// One feature of the studied reference, with its basis kept explicit.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// Which feature this is.
    pub kind: FeatureKind,
    /// How it is known: measured, inferred, or unknown.
    pub basis: Basis,
    /// Samples behind a measured feature; guesses carry `0` here and
    /// say so through their basis instead.
    pub sample_count: usize,
    /// Observations that could not be read (for example an
    /// unobservable transition). Never folded into the measurements.
    pub unknown_count: usize,
    /// Smallest measured sample; `None` unless measured.
    pub min: Option<f64>,
    /// Median measured sample; `None` unless measured.
    pub median: Option<f64>,
    /// Largest measured sample; `None` unless measured.
    pub max: Option<f64>,
    /// Unit of the measured samples, when a series supplied one.
    pub unit: Option<String>,
    /// Observed transition counts in [`TransitionKind`] order;
    /// empty for non-transition features.
    pub transition_counts: Vec<(TransitionKind, usize)>,
    /// The guessed label; `Some` only for inferred features.
    pub label: Option<String>,
    /// Why the guess was made; `Some` only for inferred features.
    pub reason: Option<String>,
    /// The guess's confidence; `Some` only for inferred features.
    pub confidence: Option<f64>,
}

/// A versioned profile of the single studied reference: features and
/// their distributions only, never a sequence to replay.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceProfile {
    version: u32,
    source: String,
    rights: String,
    features: Vec<Feature>,
    limitations: Vec<String>,
    counterexamples: Vec<String>,
    reference_count: usize,
}

/// Why a study or a profile request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleError {
    /// The reference has no recorded source.
    MissingSource,
    /// The reference has no recorded rights; nothing is analysed.
    MissingRights,
    /// A measured series holds an unusable sample.
    InvalidSample {
        /// The series the sample came from.
        kind: FeatureKind,
    },
    /// Two series claim the same feature kind.
    DuplicateSeries {
        /// The duplicated kind.
        kind: FeatureKind,
    },
    /// An inference has a blank label or reason, or a confidence
    /// outside `0..=1`.
    InvalidInference,
    /// The requested or stored version is not the current one.
    VersionMismatch {
        /// The version this build produces.
        expected: u32,
        /// The version that was requested or found.
        found: u32,
    },
}

impl ReferenceProfile {
    /// The profile version this profile was built at.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The recorded source of the studied reference.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The recorded rights the reference was studied under.
    pub fn rights(&self) -> &str {
        &self.rights
    }

    /// Every feature, in [`FeatureKind`] order, then inferred ones.
    pub fn features(&self) -> &[Feature] {
        &self.features
    }

    /// The first feature of `kind`, when one is present.
    pub fn feature(&self, kind: FeatureKind) -> Option<&Feature> {
        self.features.iter().find(|feature| feature.kind == kind)
    }

    /// Limits of the study, as declared by the caller.
    pub fn limitations(&self) -> &[String] {
        &self.limitations
    }

    /// Counterexamples to any reading of the features.
    pub fn counterexamples(&self) -> &[String] {
        &self.counterexamples
    }

    /// How many references this profile was built from: one study,
    /// one reference. No hidden threshold turns it into more.
    pub fn reference_count(&self) -> usize {
        self.reference_count
    }

    /// The scope every feature speaks for.
    pub fn scope(&self) -> ReferenceScope {
        ReferenceScope::SingleReference
    }

    /// Whether this profile claims a general style. It never does:
    /// one reference is one reference.
    pub fn claims_general_style(&self) -> bool {
        false
    }

    /// Whether this profile claims an audience preference. It never
    /// does: nothing about viewers was measured.
    pub fn claims_audience_preference(&self) -> bool {
        false
    }
}

/// Studies `material` at [`PROFILE_VERSION`].
///
/// # Errors
///
/// Returns [`StyleError::MissingSource`] or
/// [`StyleError::MissingRights`] when the access is blank,
/// [`StyleError::InvalidSample`] for a non-finite sample (or a
/// non-positive shot length), [`StyleError::DuplicateSeries`] for two
/// series of one kind, and [`StyleError::InvalidInference`] for a
/// blank or out-of-range guess. A refused study produces nothing.
pub fn summarise(material: &ReferenceMaterial<'_>) -> Result<ReferenceProfile, StyleError> {
    summarise_versioned(material, PROFILE_VERSION)
}

/// Studies `material` only when `version` is [`PROFILE_VERSION`];
/// an older (or newer) version is refused rather than reused.
///
/// # Errors
///
/// Returns [`StyleError::VersionMismatch`] for any other version, and
/// the same errors as [`summarise`] otherwise.
pub fn summarise_versioned(
    material: &ReferenceMaterial<'_>,
    version: u32,
) -> Result<ReferenceProfile, StyleError> {
    if version != PROFILE_VERSION {
        return Err(StyleError::VersionMismatch {
            expected: PROFILE_VERSION,
            found: version,
        });
    }
    if material.access.source.trim().is_empty() {
        return Err(StyleError::MissingSource);
    }
    if material.access.rights.trim().is_empty() {
        return Err(StyleError::MissingRights);
    }
    let mut seen: Vec<FeatureKind> = Vec::with_capacity(material.series.len());
    for series in material.series {
        if !matches!(
            series.kind,
            FeatureKind::ShotLength
                | FeatureKind::Rhythm
                | FeatureKind::Motion
                | FeatureKind::Composition
                | FeatureKind::Colour
                | FeatureKind::Sound
        ) || seen.contains(&series.kind)
        {
            return Err(if seen.contains(&series.kind) {
                StyleError::DuplicateSeries { kind: series.kind }
            } else {
                StyleError::InvalidSample { kind: series.kind }
            });
        }
        seen.push(series.kind);
        if !series.samples.is_empty() && series.unit.trim().is_empty() {
            return Err(StyleError::InvalidSample { kind: series.kind });
        }
        for &sample in series.samples {
            let usable =
                sample.is_finite() && (series.kind != FeatureKind::ShotLength || sample > 0.0);
            if !usable {
                return Err(StyleError::InvalidSample { kind: series.kind });
            }
        }
    }
    for inference in material.inferences {
        if inference.label.trim().is_empty()
            || inference.reason.trim().is_empty()
            || !inference.confidence.is_finite()
            || !(0.0..=1.0).contains(&inference.confidence)
        {
            return Err(StyleError::InvalidInference);
        }
    }

    let mut features = Vec::new();
    for kind in [
        FeatureKind::ShotLength,
        FeatureKind::Rhythm,
        FeatureKind::Motion,
        FeatureKind::Composition,
        FeatureKind::Colour,
        FeatureKind::Sound,
    ] {
        features.push(match material.series.iter().find(|s| s.kind == kind) {
            Some(series) if !series.samples.is_empty() => {
                numeric_feature(kind, series.unit, series.samples)
            }
            Some(series) => Feature {
                kind,
                basis: Basis::Unknown,
                sample_count: 0,
                unknown_count: 0,
                min: None,
                median: None,
                max: None,
                unit: unit_of(series.unit),
                transition_counts: Vec::new(),
                label: None,
                reason: None,
                confidence: None,
            },
            None => Feature {
                kind,
                basis: Basis::Unknown,
                sample_count: 0,
                unknown_count: 0,
                min: None,
                median: None,
                max: None,
                unit: None,
                transition_counts: Vec::new(),
                label: None,
                reason: None,
                confidence: None,
            },
        });
    }
    features.push(transition_feature(material.transitions));
    for inference in material.inferences {
        features.push(Feature {
            kind: inference.kind,
            basis: Basis::Inferred,
            sample_count: 0,
            unknown_count: 0,
            min: None,
            median: None,
            max: None,
            unit: None,
            transition_counts: Vec::new(),
            label: Some(inference.label.trim().to_owned()),
            reason: Some(inference.reason.trim().to_owned()),
            confidence: Some(inference.confidence),
        });
    }

    Ok(ReferenceProfile {
        version: PROFILE_VERSION,
        source: material.access.source.trim().to_owned(),
        rights: material.access.rights.trim().to_owned(),
        features,
        limitations: material
            .limitations
            .iter()
            .map(|limit| (*limit).to_owned())
            .collect(),
        counterexamples: material
            .counterexamples
            .iter()
            .map(|example| (*example).to_owned())
            .collect(),
        reference_count: 1,
    })
}

/// A measured numeric feature: the distribution of its samples,
/// never their order.
fn numeric_feature(kind: FeatureKind, unit: &str, samples: &[f64]) -> Feature {
    let mut sorted: Vec<f64> = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let middle = sorted.len() / 2;
    let median = if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        midpoint(sorted[middle - 1], sorted[middle])
    };
    Feature {
        kind,
        basis: Basis::Measured,
        sample_count: sorted.len(),
        unknown_count: 0,
        min: sorted.first().copied(),
        median: Some(median),
        max: sorted.last().copied(),
        unit: unit_of(unit),
        transition_counts: Vec::new(),
        label: None,
        reason: None,
        confidence: None,
    }
}

/// Transition counts from the observable cuts only; unobservable
/// cuts stay in `unknown_count` and never inflate a count.
fn transition_feature(transitions: &[TransitionObservation]) -> Feature {
    let mut counts: Vec<(TransitionKind, usize)> = Vec::new();
    let mut unknown_count = 0;
    for observation in transitions {
        match (observation.observed, observation.kind) {
            (true, Some(kind)) => match counts.iter_mut().find(|(seen, _)| *seen == kind) {
                Some(entry) => entry.1 += 1,
                None => counts.push((kind, 1)),
            },
            _ => unknown_count += 1,
        }
    }
    counts.sort_by_key(|(kind, _)| transition_order(*kind));
    let sample_count: usize = counts.iter().map(|(_, count)| count).sum();
    Feature {
        kind: FeatureKind::Transition,
        basis: if sample_count > 0 {
            Basis::Measured
        } else {
            Basis::Unknown
        },
        sample_count,
        unknown_count,
        min: None,
        median: None,
        max: None,
        unit: None,
        transition_counts: counts,
        label: None,
        reason: None,
        confidence: None,
    }
}

/// Fixed output order for transition counts.
fn transition_order(kind: TransitionKind) -> usize {
    match kind {
        TransitionKind::Cut => 0,
        TransitionKind::CrossFade => 1,
        TransitionKind::Wipe => 2,
        TransitionKind::Other => 3,
    }
}

/// The midpoint of two finite samples without overflowing:
/// same-sign pairs share the larger magnitude, opposed pairs
/// cannot overflow their sum.
fn midpoint(a: f64, b: f64) -> f64 {
    if (a < 0.0) == (b < 0.0) {
        a + (b - a) / 2.0
    } else {
        (a + b) / 2.0
    }
}

/// The series unit, kept only when the caller named one.
fn unit_of(unit: &str) -> Option<String> {
    let unit = unit.trim();
    if unit.is_empty() {
        None
    } else {
        Some(unit.to_owned())
    }
}

/// Refuses a profile that is not at [`PROFILE_VERSION`], so an old
/// profile is never silently reused as current.
///
/// # Errors
///
/// Returns [`StyleError::VersionMismatch`] for any other version.
pub fn ensure_current(profile: &ReferenceProfile) -> Result<(), StyleError> {
    if profile.version == PROFILE_VERSION {
        Ok(())
    } else {
        Err(StyleError::VersionMismatch {
            expected: PROFILE_VERSION,
            found: profile.version,
        })
    }
}

#[cfg(test)]
mod tests;
