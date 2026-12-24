// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where a viewer's evidence was sampled in one version of a video.
//!
//! The index stores half-open tick ranges in ascending order. A tick that
//! was never sampled stays outside every span, so a gap is never reported as
//! static, waiting, or invalid content. Time and geometry conversions belong
//! to [`crate::source_map`] and [`crate::mask_rect`]; this module does none of
//! its own.

use concat_core::Rational;

use crate::mask_rect::MaskRect;

/// A half-open tick range `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickRange {
    /// The first tick in the range.
    pub start: u32,
    /// One past the last tick in the range.
    pub end: u32,
}

/// A half-open span of `timelineTime` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeSpan {
    /// The first second in the span.
    pub start: f64,
    /// One past the last second in the span.
    pub end: f64,
}

/// A half-open span of `sourceTime` seconds in one media item.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceSpan {
    /// The media item the span belongs to.
    pub media: String,
    /// The first second in the span.
    pub start: f64,
    /// One past the last second in the span.
    pub end: f64,
}

/// How a span's picture reaches the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// The picture is on the output and not covered.
    Visible,
    /// An upper layer covers the picture.
    Occluded,
    /// The crop cuts the picture away or it lands wholly off the frame.
    Cropped,
    /// No mapping or sampling answers where the picture is.
    Unknown,
}

/// The independent signals one observation window carries.
///
/// Simultaneous events are separate flags plus reference arrays, never a
/// single "kind".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalFlags {
    /// One cell per expected channel: `Some(true)` speech, `Some(false)`
    /// known silence, `None` not measured.
    pub channel_speech: Vec<Option<bool>>,
    /// A weak transient was measured in the window.
    pub weak_transient: bool,
    /// The picture updated in the window.
    pub update: bool,
    /// The window is a deliberate pause.
    pub deliberate_pause: bool,
    /// The source is running in the window.
    pub running: bool,
    /// An input action happened in the window.
    pub action: bool,
    /// The window is reading time.
    pub reading: bool,
    /// Consent is shown or requested in the window.
    pub consent: bool,
    /// The first result appears in the window.
    pub first_result: bool,
    /// The window shows sensitive content.
    pub sensitive: bool,
}

/// One observation window of one version.
#[derive(Clone, Debug, PartialEq)]
pub struct EvidenceSpan {
    /// The document version the observation belongs to.
    pub version: u32,
    /// The ticks the window covers, half-open.
    pub range: TickRange,
    /// The window's timing comes from a speed curve.
    pub retimed: bool,
    /// Transcript segment identifiers inside the same version.
    pub transcript_refs: Vec<String>,
    /// Opaque target references with their `output-frame` rectangle; the
    /// rectangle shares this span's tick range.
    pub ui_refs: Vec<(String, MaskRect)>,
    /// Identifies this clip occurrence inside the version.
    pub occurrence: String,
    /// The media the picture comes from, when known.
    pub source: Option<SourceSpan>,
    /// Where the span plays on the timeline, when known.
    pub timeline: Option<TimeSpan>,
    /// How the picture reaches the output.
    pub visibility: Visibility,
    /// The independent signals of the window.
    pub signals: SignalFlags,
}

/// What the whole index establishes, with risk flags kept as a union.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    /// A weak transient was measured somewhere.
    pub weak_transient: bool,
    /// The picture updated somewhere.
    pub update: bool,
    /// A deliberate pause was measured somewhere.
    pub deliberate_pause: bool,
    /// Every expected tick is covered and every channel is known.
    pub complete: bool,
    /// At least one channel reports speech.
    pub speech_activity: bool,
    /// Complete coverage and every span running.
    pub running: bool,
    /// An input action happened somewhere.
    pub action: bool,
    /// Some window is reading time.
    pub reading: bool,
    /// Consent is shown or requested somewhere.
    pub consent: bool,
    /// The first result appears somewhere.
    pub first_result: bool,
    /// Sensitive content is shown somewhere.
    pub sensitive: bool,
}

/// Why an observation was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexError {
    /// The observation is malformed: a blank occurrence, non-finite or
    /// inverted seconds, or a channel count that differs from the index.
    InvalidObservation,
    /// The tick range is empty or inverted.
    EmptyRange {
        /// The first tick of the refused range.
        start: u32,
    },
    /// The tick range reaches past the index's expected ticks.
    OutOfRange {
        /// The first tick of the refused range.
        start: u32,
        /// One past the last tick of the refused range.
        end: u32,
        /// The ticks the index expects.
        expected: u32,
    },
    /// The tick range starts before the previous span ends.
    Overlap {
        /// The first tick of the refused range.
        start: u32,
        /// One past the last tick of the accepted span.
        previous_end: u32,
    },
    /// The observation belongs to another version.
    VersionMismatch {
        /// The index's version.
        expected: u32,
        /// The observation's version.
        found: u32,
    },
}

/// Evidence for one version, in ascending non-overlapping tick order.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoEvidenceIndex {
    version: u32,
    expected: u32,
    spans: Vec<EvidenceSpan>,
    channels: Option<usize>,
}

impl VideoEvidenceIndex {
    /// An empty index for `version` that expects the ticks `0..expected`.
    pub fn new(version: u32, expected: u32) -> Self {
        Self {
            version,
            expected,
            spans: Vec::new(),
            channels: None,
        }
    }

    /// Adds one observation window.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::VersionMismatch`] for another version,
    /// [`IndexError::InvalidObservation`] for a blank occurrence, unusable
    /// seconds, or a channel count that differs from earlier spans,
    /// [`IndexError::EmptyRange`] for an empty or inverted range,
    /// [`IndexError::OutOfRange`] past the expected ticks, and
    /// [`IndexError::Overlap`] before the previous span ends. A refused span
    /// leaves the index unchanged.
    pub fn push(&mut self, span: EvidenceSpan) -> Result<(), IndexError> {
        if span.version != self.version {
            return Err(IndexError::VersionMismatch {
                expected: self.version,
                found: span.version,
            });
        }
        if span.occurrence.trim().is_empty()
            || !valid_seconds(
                span.source
                    .as_ref()
                    .map(|source| (source.start, source.end)),
            )
            || !valid_seconds(span.timeline.map(|timeline| (timeline.start, timeline.end)))
        {
            return Err(IndexError::InvalidObservation);
        }
        if self
            .channels
            .is_some_and(|channels| span.signals.channel_speech.len() != channels)
        {
            return Err(IndexError::InvalidObservation);
        }
        if span.range.end <= span.range.start {
            return Err(IndexError::EmptyRange {
                start: span.range.start,
            });
        }
        if span.range.end > self.expected {
            return Err(IndexError::OutOfRange {
                start: span.range.start,
                end: span.range.end,
                expected: self.expected,
            });
        }
        if let Some(previous) = self.spans.last()
            && span.range.start < previous.range.end
        {
            return Err(IndexError::Overlap {
                start: span.range.start,
                previous_end: previous.range.end,
            });
        }
        self.channels = Some(span.signals.channel_speech.len());
        self.spans.push(span);
        Ok(())
    }

    /// The ticks in `0..expected` that no span covers, in ascending order.
    pub fn coverage_gaps(&self) -> Vec<TickRange> {
        let mut gaps = Vec::new();
        let mut next = 0;
        for span in &self.spans {
            if span.range.start > next {
                gaps.push(TickRange {
                    start: next,
                    end: span.range.start,
                });
            }
            next = span.range.end;
        }
        if next < self.expected {
            gaps.push(TickRange {
                start: next,
                end: self.expected,
            });
        }
        gaps
    }

    /// Whether every expected tick is covered and every channel is known.
    pub fn is_complete(&self) -> bool {
        self.covers_every_tick()
            && self.spans.iter().all(|span| {
                !span.signals.channel_speech.is_empty()
                    && span
                        .signals
                        .channel_speech
                        .iter()
                        .all(|cell| cell.is_some())
            })
    }

    /// The union of every span's signals, with coverage and running folded in.
    pub fn summary(&self) -> EvidenceSummary {
        let any = |hit: fn(&EvidenceSpan) -> bool| self.spans.iter().any(hit);
        let complete = self.is_complete();
        EvidenceSummary {
            weak_transient: any(|span| span.signals.weak_transient),
            update: any(|span| span.signals.update),
            deliberate_pause: any(|span| span.signals.deliberate_pause),
            complete,
            speech_activity: any(|span| span.signals.channel_speech.contains(&Some(true))),
            running: complete && self.spans.iter().all(|span| span.signals.running),
            action: any(|span| span.signals.action),
            reading: any(|span| span.signals.reading),
            consent: any(|span| span.signals.consent),
            first_result: any(|span| span.signals.first_result),
            sensitive: any(|span| span.signals.sensitive),
        }
    }

    /// The spans covering `tick`, in index order; empty outside coverage.
    pub fn spans_at(&self, tick: u32) -> Vec<&EvidenceSpan> {
        let first = self.spans.partition_point(|span| span.range.end <= tick);
        self.spans[first..]
            .iter()
            .take_while(|span| span.range.start <= tick)
            .collect()
    }

    /// Every timeline position where `media` plays, in ascending order.
    ///
    /// Spans without a timeline position are skipped; identical positions are
    /// reported once per span, never merged or deduplicated.
    pub fn positions_of(&self, media: &str) -> Vec<TimeSpan> {
        let mut positions: Vec<TimeSpan> = self
            .spans
            .iter()
            .filter(|span| {
                span.source
                    .as_ref()
                    .is_some_and(|source| source.media == media)
            })
            .filter_map(|span| span.timeline)
            .collect();
        // One entry per span: the same range twice stays twice, and a span
        // without a timeline position is simply not a position.
        positions.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
        positions
    }

    /// Folds another index of the same version and extent into this one.
    ///
    /// # Errors
    ///
    /// Returns [`IndexError::VersionMismatch`] for another version,
    /// [`IndexError::InvalidObservation`] for another expected extent or channel
    /// count, and [`IndexError::Overlap`] when the spans cannot share one
    /// ascending, non-overlapping order. A refused merge leaves both indexes
    /// unchanged.
    pub fn merge(&mut self, other: &VideoEvidenceIndex) -> Result<(), IndexError> {
        if other.version != self.version {
            return Err(IndexError::VersionMismatch {
                expected: self.version,
                found: other.version,
            });
        }
        if other.expected != self.expected {
            return Err(IndexError::InvalidObservation);
        }
        if let (Some(mine), Some(theirs)) = (self.channels, other.channels)
            && mine != theirs
        {
            return Err(IndexError::InvalidObservation);
        }
        // One ascending pass over both sorted lists: every span is cloned once,
        // and nothing is written back until the whole merge is known to fit.
        let mut merged = Vec::with_capacity(self.spans.len() + other.spans.len());
        let mut previous_end = None;
        let (mut mine, mut theirs) = (0, 0);
        while mine < self.spans.len() || theirs < other.spans.len() {
            let take_mine = match (self.spans.get(mine), other.spans.get(theirs)) {
                (Some(own), Some(their)) => own.range.start <= their.range.start,
                (Some(_), None) => true,
                _ => false,
            };
            let span = if take_mine {
                let span = &self.spans[mine];
                mine += 1;
                span
            } else {
                let span = &other.spans[theirs];
                theirs += 1;
                span
            };
            if let Some(end) = previous_end
                && span.range.start < end
            {
                return Err(IndexError::Overlap {
                    start: span.range.start,
                    previous_end: end,
                });
            }
            previous_end = Some(span.range.end);
            merged.push(span.clone());
        }
        self.channels = self.channels.or(other.channels);
        self.spans = merged;
        Ok(())
    }

    /// Whether the spans cover `0..expected` exactly once, without a gap.
    fn covers_every_tick(&self) -> bool {
        if self.expected == 0 {
            return false;
        }
        let mut next = 0;
        for span in &self.spans {
            if span.range.start != next {
                return false;
            }
            next = span.range.end;
        }
        next == self.expected
    }
}

/// Classifies where a span's picture reaches the output.
///
/// `timeline_time` is the source-to-timeline answer, `frame_rect` the
/// `output-frame` rectangle the mask conversion produced, and
/// `occluded_by_upper_layer` whether an upper layer covers it. Retiming is
/// recorded on the span and is not judged here.
pub fn classify_visibility(
    timeline_time: Option<Rational>,
    frame_rect: Option<MaskRect>,
    occluded_by_upper_layer: bool,
) -> Visibility {
    if timeline_time.is_none() {
        return Visibility::Unknown;
    }
    if frame_rect.is_none() {
        return Visibility::Cropped;
    }
    if occluded_by_upper_layer {
        return Visibility::Occluded;
    }
    Visibility::Visible
}

/// Whether a supplied seconds span is usable: finite and not inverted.
fn valid_seconds(span: Option<(f64, f64)>) -> bool {
    span.is_none_or(|(start, end)| start.is_finite() && end.is_finite() && start <= end)
}

#[cfg(test)]
mod tests {
    use super::*;

    use concat_core::Rational;

    use crate::mask_rect;
    use crate::model::{Clip, SpeedPoint};
    use crate::source_map;

    const V: u32 = 7;

    fn flags() -> SignalFlags {
        SignalFlags {
            channel_speech: vec![Some(false)],
            weak_transient: false,
            update: false,
            deliberate_pause: false,
            running: false,
            action: false,
            reading: false,
            consent: false,
            first_result: false,
            sensitive: false,
        }
    }

    fn span(start: u32, end: u32) -> EvidenceSpan {
        EvidenceSpan {
            version: V,
            range: TickRange { start, end },
            retimed: false,
            transcript_refs: Vec::new(),
            ui_refs: Vec::new(),
            occurrence: format!("clip-at-{start}"),
            source: None,
            timeline: None,
            visibility: Visibility::Visible,
            signals: flags(),
        }
    }

    fn ranges(pairs: &[(u32, u32)]) -> Vec<TickRange> {
        pairs
            .iter()
            .map(|&(start, end)| TickRange { start, end })
            .collect()
    }

    // spectra-scenario: video-evidence / Consecutive sampled spans complete the index
    #[test]
    fn coverage_completes_only_without_gaps() {
        let mut index = VideoEvidenceIndex::new(V, 5);
        index.push(span(0, 3)).expect("first span");
        index.push(span(3, 5)).expect("second span");
        assert!(index.is_complete());
        assert_eq!(index.coverage_gaps(), Vec::new());
    }

    // spectra-scenario: video-evidence / A gap stays unknown
    #[test]
    fn gap_stays_unknown() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        index.push(span(0, 2)).expect("first span");
        index.push(span(4, 6)).expect("second span");
        assert!(!index.is_complete());
        assert_eq!(index.coverage_gaps(), ranges(&[(2, 4)]));
        assert!(index.spans_at(2).is_empty());
        assert!(index.spans_at(3).is_empty());
    }

    // spectra-scenario: video-evidence / A gap stays unknown / gap boundaries
    #[test]
    fn example_gap_boundaries_gap_between_spans() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        index.push(span(0, 2)).expect("first span");
        index.push(span(4, 6)).expect("second span");
        assert_eq!(index.coverage_gaps(), ranges(&[(2, 4)]));
        assert!(!index.is_complete());
    }

    // spectra-scenario: video-evidence / A gap stays unknown / gap boundaries
    #[test]
    fn example_gap_boundaries_fully_covered() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        index.push(span(0, 4)).expect("span");
        assert_eq!(index.coverage_gaps(), Vec::new());
        assert!(index.is_complete());
    }

    // spectra-scenario: video-evidence / A gap stays unknown / gap boundaries
    #[test]
    fn example_gap_boundaries_unknown_speech() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        let mut observed = span(0, 4);
        observed.signals.channel_speech = vec![None];
        index.push(observed).expect("span");
        assert_eq!(index.coverage_gaps(), Vec::new());
        assert!(!index.is_complete());
    }

    // spectra-scenario: video-evidence / Overlapping or out-of-range spans are refused
    #[test]
    fn overlapping_or_out_of_range_refused() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        index.push(span(0, 4)).expect("first span");
        assert_eq!(
            index.push(span(3, 6)),
            Err(IndexError::Overlap {
                start: 3,
                previous_end: 4
            })
        );
        assert_eq!(index.coverage_gaps(), ranges(&[(4, 6)]));

        let mut narrow = VideoEvidenceIndex::new(V, 4);
        assert_eq!(
            narrow.push(span(2, 5)),
            Err(IndexError::OutOfRange {
                start: 2,
                end: 5,
                expected: 4
            })
        );
        assert_eq!(narrow.coverage_gaps(), ranges(&[(0, 4)]));
    }

    #[test]
    fn version_mismatch_is_refused() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        let mut other = span(0, 2);
        other.version = V + 1;
        assert_eq!(
            index.push(other),
            Err(IndexError::VersionMismatch {
                expected: V,
                found: V + 1
            })
        );
        assert_eq!(index.coverage_gaps(), ranges(&[(0, 4)]));
    }

    #[test]
    fn invalid_observations_are_refused() {
        let mut index = VideoEvidenceIndex::new(V, 4);

        let mut blank = span(0, 2);
        blank.occurrence = "  ".to_string();
        assert_eq!(index.push(blank), Err(IndexError::InvalidObservation));

        let mut not_finite = span(0, 2);
        not_finite.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: f64::NAN,
            end: 1.0,
        });
        assert_eq!(index.push(not_finite), Err(IndexError::InvalidObservation));

        let mut inverted = span(0, 2);
        inverted.timeline = Some(TimeSpan {
            start: 2.0,
            end: 1.0,
        });
        assert_eq!(index.push(inverted), Err(IndexError::InvalidObservation));

        index.push(span(0, 2)).expect("accepted span");
        let mut other_channels = span(2, 4);
        other_channels.signals.channel_speech = vec![Some(false), Some(false)];
        assert_eq!(
            index.push(other_channels),
            Err(IndexError::InvalidObservation)
        );
        assert_eq!(index.spans_at(0).len(), 1);
    }

    #[test]
    fn empty_ranges_are_refused() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        assert_eq!(
            index.push(span(2, 2)),
            Err(IndexError::EmptyRange { start: 2 })
        );
        assert_eq!(
            index.push(span(3, 1)),
            Err(IndexError::EmptyRange { start: 3 })
        );
        assert_eq!(index.coverage_gaps(), ranges(&[(0, 4)]));
    }

    #[test]
    fn zero_expected_is_never_complete() {
        let index = VideoEvidenceIndex::new(V, 0);
        assert!(!index.is_complete());
        assert_eq!(index.coverage_gaps(), Vec::new());
    }

    #[test]
    fn spans_at_reports_the_covering_span() {
        let mut index = VideoEvidenceIndex::new(V, 5);
        index.push(span(0, 2)).expect("first span");
        index.push(span(2, 5)).expect("second span");
        assert_eq!(index.spans_at(1)[0].range, TickRange { start: 0, end: 2 });
        assert_eq!(index.spans_at(2)[0].range, TickRange { start: 2, end: 5 });
        assert!(index.spans_at(9).is_empty());
    }

    #[test]
    fn empty_channel_speech_is_incomplete() {
        let mut index = VideoEvidenceIndex::new(V, 2);
        let mut observed = span(0, 2);
        observed.signals.channel_speech = Vec::new();
        index.push(observed).expect("span");
        assert!(!index.is_complete());
    }

    // spectra-scenario: video-evidence / A different version is never merged
    #[test]
    fn merge_refuses_a_different_version_atomically() {
        let mut mine = VideoEvidenceIndex::new(V, 4);
        mine.push(span(0, 2)).expect("own span");
        let mut other = VideoEvidenceIndex::new(V + 1, 4);
        let mut other_span = span(2, 4);
        other_span.version = V + 1;
        other.push(other_span).expect("other span");
        let (mine_before, other_before) = (mine.clone(), other.clone());
        assert_eq!(
            mine.merge(&other),
            Err(IndexError::VersionMismatch {
                expected: V,
                found: V + 1
            })
        );
        assert_eq!(mine, mine_before);
        assert_eq!(other, other_before);
        assert_eq!(mine.coverage_gaps(), ranges(&[(2, 4)]));
        assert_eq!(
            other.merge(&mine),
            Err(IndexError::VersionMismatch {
                expected: 8,
                found: 7
            })
        );
        assert_eq!(mine, mine_before);
        assert_eq!(other, other_before);
    }

    // spectra-scenario: video-evidence / Overlapping or out-of-range spans are refused
    #[test]
    fn refused_push_leaves_index_unchanged() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        index.push(span(0, 4)).expect("span");
        let before = index.clone();
        for refused in [span(3, 6), span(6, 6), span(5, 8)] {
            assert!(index.push(refused).is_err());
            assert_eq!(index, before);
        }
        let mut foreign = span(5, 6);
        foreign.version = V + 1;
        assert_eq!(
            index.push(foreign),
            Err(IndexError::VersionMismatch {
                expected: V,
                found: V + 1
            })
        );
        assert_eq!(index, before);
        assert_eq!(index.coverage_gaps(), ranges(&[(4, 6)]));
    }

    // spectra-scenario: video-evidence / Invalid observation does not poison coverage
    #[test]
    fn invalid_observation_does_not_poison_coverage() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        index.push(span(0, 2)).expect("own span");
        let before = index.clone();

        let mut foreign = span(2, 4);
        foreign.version = V + 1;
        assert_eq!(
            index.push(foreign),
            Err(IndexError::VersionMismatch {
                expected: V,
                found: V + 1
            })
        );
        assert_eq!(index, before);

        let mut blank = span(2, 4);
        blank.occurrence = " ".to_string();
        assert_eq!(index.push(blank), Err(IndexError::InvalidObservation));
        assert_eq!(index, before);

        let mut not_finite = span(2, 4);
        not_finite.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: f64::INFINITY,
            end: 3.0,
        });
        assert_eq!(index.push(not_finite), Err(IndexError::InvalidObservation));
        assert_eq!(index, before);

        let mut reversed = span(2, 4);
        reversed.timeline = Some(TimeSpan {
            start: 3.0,
            end: 2.0,
        });
        assert_eq!(index.push(reversed), Err(IndexError::InvalidObservation));
        assert_eq!(index, before);

        let mut wide = span(2, 4);
        wide.signals.channel_speech = vec![Some(false), Some(false)];
        assert_eq!(index.push(wide), Err(IndexError::InvalidObservation));
        assert_eq!(index, before);

        assert_eq!(
            index.merge(&VideoEvidenceIndex::new(V, 8)),
            Err(IndexError::InvalidObservation)
        );
        assert_eq!(index, before);

        let mut wide_other = VideoEvidenceIndex::new(V, 4);
        let mut wide_span = span(2, 4);
        wide_span.signals.channel_speech = vec![Some(false), Some(false)];
        wide_other.push(wide_span).expect("wide span");
        assert_eq!(
            index.merge(&wide_other),
            Err(IndexError::InvalidObservation)
        );
        assert_eq!(index, before);
        assert_eq!(index.coverage_gaps(), ranges(&[(2, 4)]));
    }

    #[test]
    fn merge_interleaves_spans_and_fills_gaps() {
        let mut mine = VideoEvidenceIndex::new(V, 6);
        mine.push(span(0, 2)).expect("first");
        mine.push(span(4, 6)).expect("third");
        let mut other = VideoEvidenceIndex::new(V, 6);
        other.push(span(2, 4)).expect("middle");
        let (mine_before, other_before) = (mine.clone(), other.clone());
        assert_eq!(mine.merge(&other), Ok(()));
        assert!(mine.is_complete());
        assert_eq!(mine.coverage_gaps(), Vec::new());
        assert_eq!(mine.spans_at(2)[0].range, TickRange { start: 2, end: 4 });
        assert_eq!(mine_before.coverage_gaps(), ranges(&[(2, 4)]));
        assert_eq!(other, other_before);
    }

    #[test]
    fn merge_conflict_rejects_the_whole_merge() {
        let mut mine = VideoEvidenceIndex::new(V, 8);
        mine.push(span(0, 2)).expect("first");
        mine.push(span(6, 8)).expect("last");
        let mut other = VideoEvidenceIndex::new(V, 8);
        other.push(span(2, 4)).expect("fill");
        other.push(span(6, 7)).expect("conflict");
        let before = mine.clone();
        assert_eq!(
            mine.merge(&other),
            Err(IndexError::Overlap {
                start: 6,
                previous_end: 8
            })
        );
        assert_eq!(mine, before);
        assert_eq!(mine.coverage_gaps(), ranges(&[(2, 6)]));
    }

    #[test]
    fn merge_with_an_empty_index_keeps_both_inputs() {
        let mut empty = VideoEvidenceIndex::new(V, 4);
        let mut full = VideoEvidenceIndex::new(V, 4);
        full.push(span(0, 4)).expect("span");
        assert_eq!(empty.merge(&full), Ok(()));
        assert!(empty.is_complete());
        assert_eq!(empty, full);
        let before = full.clone();
        assert_eq!(full.merge(&VideoEvidenceIndex::new(V, 4)), Ok(()));
        assert_eq!(full, before);
        let mut both = VideoEvidenceIndex::new(V, 0);
        assert_eq!(both.merge(&VideoEvidenceIndex::new(V, 0)), Ok(()));
        assert!(!both.is_complete());
    }

    // spectra-scenario: video-evidence / A late result coexists with a channel gap
    #[test]
    fn late_result_coexists_with_a_channel_gap() {
        let rect = MaskRect {
            x0: 10.0,
            y0: 20.0,
            x1: 30.0,
            y1: 40.0,
        };
        let mut index = VideoEvidenceIndex::new(V, 4);
        let mut first = span(0, 2);
        first.signals.channel_speech = vec![Some(true), None];
        first.signals.weak_transient = true;
        first.signals.update = true;
        first.signals.deliberate_pause = true;
        first.transcript_refs = vec!["seg-1".to_string()];
        first.ui_refs = vec![("button".to_string(), rect)];
        index.push(first).expect("first span");
        let mut second = span(2, 4);
        second.signals.channel_speech = vec![Some(false), Some(false)];
        second.transcript_refs = vec!["seg-1".to_string()];
        second.ui_refs = vec![("button".to_string(), rect)];
        index.push(second).expect("second span");

        let summary = index.summary();
        assert!(summary.speech_activity);
        assert!(!summary.complete);
        assert!(summary.update);
        assert!(summary.deliberate_pause);
        assert!(summary.weak_transient);
        assert_eq!(index.spans_at(1)[0].transcript_refs, ["seg-1"]);
        assert_eq!(index.spans_at(1)[0].ui_refs, [("button".to_string(), rect)]);
        assert_eq!(index.spans_at(3)[0].ui_refs, index.spans_at(1)[0].ui_refs);

        let mut weak = VideoEvidenceIndex::new(V, 1);
        let mut only_weak = span(0, 1);
        only_weak.signals.weak_transient = true;
        only_weak.signals.channel_speech = vec![Some(false)];
        weak.push(only_weak).expect("weak span");
        assert!(!weak.summary().speech_activity);
    }

    // spectra-scenario: video-evidence / A temporary consent survives withdrawal
    #[test]
    fn temporary_consent_survives_withdrawal() {
        let mut index = VideoEvidenceIndex::new(V, 3);
        let mut first = span(0, 2);
        first.signals.consent = true;
        index.push(first).expect("consent");
        index.push(span(2, 3)).expect("withdrawn");
        assert!(index.summary().consent);
    }

    // spectra-scenario: video-evidence / A first result survives a later normal screen
    #[test]
    fn first_result_survives_later_screen() {
        let mut index = VideoEvidenceIndex::new(V, 3);
        let mut first = span(0, 2);
        first.signals.first_result = true;
        index.push(first).expect("result");
        index.push(span(2, 3)).expect("normal");
        assert!(index.summary().first_result);
    }

    // spectra-scenario: video-evidence / A silent action is kept without speech
    #[test]
    fn silent_action_is_kept_without_speech() {
        let mut index = VideoEvidenceIndex::new(V, 2);
        let mut click = span(0, 2);
        click.signals.channel_speech = vec![Some(false)];
        click.signals.action = true;
        index.push(click).expect("click");
        let summary = index.summary();
        assert!(summary.action);
        assert!(!summary.speech_activity);
    }

    // spectra-scenario: video-evidence / Running needs complete coverage
    #[test]
    fn stereo_is_complete_only_after_the_leading_gap_is_filled() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        assert!(!index.summary().complete);
        assert!(!index.summary().running);
        let mut late = span(2, 4);
        late.signals.channel_speech = vec![Some(false), Some(true)];
        late.signals.running = true;
        index.push(late).unwrap();
        assert_eq!(index.coverage_gaps(), ranges(&[(0, 2)]));
        assert!(!index.summary().complete);
        assert!(!index.summary().running);
        assert!(index.summary().speech_activity);

        let mut early = span(0, 2);
        early.signals.channel_speech = vec![Some(false); 2];
        early.signals.running = true;
        let mut prefix = VideoEvidenceIndex::new(V, 4);
        prefix.push(early).unwrap();
        index.merge(&prefix).unwrap();
        let summary = index.summary();
        assert!(summary.complete && summary.running && summary.speech_activity);
        assert!(index.coverage_gaps().is_empty());
    }

    #[test]
    fn running_needs_complete_coverage() {
        let mut gapped = VideoEvidenceIndex::new(V, 4);
        let mut a = span(0, 2);
        a.signals.running = true;
        let mut b = span(3, 4);
        b.signals.running = true;
        gapped.push(a).expect("first");
        gapped.push(b).expect("second");
        assert!(!gapped.is_complete());
        assert!(!gapped.summary().running);
        assert!(!gapped.summary().complete);

        let mut full = VideoEvidenceIndex::new(V, 4);
        for (start, end) in [(0, 2), (2, 4)] {
            let mut running = span(start, end);
            running.signals.running = true;
            full.push(running).expect("running span");
        }
        assert!(full.summary().running);

        let mut partial = VideoEvidenceIndex::new(V, 4);
        let mut first = span(0, 2);
        first.signals.running = true;
        partial.push(first).expect("running");
        partial.push(span(2, 4)).expect("idle");
        assert!(partial.summary().complete);
        assert!(!partial.summary().running);
    }

    // spectra-scenario: video-evidence / Missing speech is unknown, not silence
    #[test]
    fn missing_speech_is_unknown_not_silence() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        let mut unknown = span(0, 2);
        unknown.signals.channel_speech = vec![None];
        index.push(unknown).expect("unknown");
        let mut silent = span(2, 4);
        silent.signals.channel_speech = vec![Some(false)];
        index.push(silent).expect("silent");
        assert!(!index.is_complete());
        assert!(!index.summary().speech_activity);
    }

    // spectra-scenario: video-evidence / A sensitive position is marked and kept
    #[test]
    fn sensitive_position_is_marked() {
        let mut index = VideoEvidenceIndex::new(V, 3);
        let mut first = span(0, 2);
        first.signals.sensitive = true;
        index.push(first).expect("sensitive");
        index.push(span(2, 3)).expect("normal");
        assert!(index.summary().sensitive);
    }

    // spectra-scenario: video-evidence / Flags are not inferred from each other
    #[test]
    fn flags_are_not_inferred_from_each_other() {
        let mut index = VideoEvidenceIndex::new(V, 1);
        let mut acted = span(0, 1);
        acted.signals.action = true;
        index.push(acted).expect("action");
        let summary = index.summary();
        assert!(summary.action);
        assert!(!summary.reading);
        assert!(!summary.consent);
        assert!(!summary.first_result);
        assert!(!summary.sensitive);
    }

    // spectra-scenario: video-evidence / Reused source reports each position
    #[test]
    fn reused_source_reports_each_position() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        // Pushed in the opposite order to the reported positions.
        let mut late = span(0, 2);
        late.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: 0.0,
            end: 2.0,
        });
        late.timeline = Some(TimeSpan {
            start: 10.0,
            end: 11.5,
        });
        let mut early = span(2, 4);
        early.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: 2.0,
            end: 4.0,
        });
        early.timeline = Some(TimeSpan {
            start: 2.0,
            end: 4.0,
        });
        // The same timeline range again: kept twice, not deduplicated.
        let mut repeat = span(4, 6);
        repeat.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: 4.0,
            end: 6.0,
        });
        repeat.timeline = Some(TimeSpan {
            start: 2.0,
            end: 4.0,
        });
        index.push(late).expect("late");
        index.push(early).expect("early");
        assert_eq!(
            index.positions_of("a.mp4"),
            [
                TimeSpan {
                    start: 2.0,
                    end: 4.0
                },
                TimeSpan {
                    start: 10.0,
                    end: 11.5
                },
            ]
        );
        index.push(repeat).expect("repeat");
        assert_eq!(
            index.positions_of("a.mp4"),
            [
                TimeSpan {
                    start: 2.0,
                    end: 4.0
                },
                TimeSpan {
                    start: 2.0,
                    end: 4.0
                },
                TimeSpan {
                    start: 10.0,
                    end: 11.5
                }
            ]
        );
        assert_eq!(index.positions_of("b.mp4"), Vec::new());
    }

    #[test]
    fn position_query_skips_spans_without_a_timeline() {
        let mut index = VideoEvidenceIndex::new(V, 4);
        let mut located = span(0, 2);
        located.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: 0.0,
            end: 1.0,
        });
        located.timeline = Some(TimeSpan {
            start: 1.0,
            end: 2.0,
        });
        let mut unplaced = span(2, 4);
        unplaced.source = Some(SourceSpan {
            media: "a.mp4".to_string(),
            start: 1.0,
            end: 2.0,
        });
        index.push(located).expect("located");
        index.push(unplaced).expect("unplaced");
        assert_eq!(
            index.positions_of("a.mp4"),
            [TimeSpan {
                start: 1.0,
                end: 2.0
            }]
        );
    }

    #[test]
    fn spans_at_is_empty_outside_coverage() {
        let mut index = VideoEvidenceIndex::new(V, 6);
        index.push(span(1, 3)).expect("span");
        assert!(index.spans_at(0).is_empty());
        assert_eq!(index.spans_at(1).len(), 1);
        assert_eq!(index.spans_at(2).len(), 1);
        assert!(index.spans_at(3).is_empty());
        assert!(index.spans_at(6).is_empty());
    }

    // spectra-scenario: video-evidence / Occlusion keeps the flags
    #[test]
    fn occlusion_keeps_flags() {
        let rect = MaskRect {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: 100.0,
        };
        let mapped = mask_rect::media_to_frame(
            rect,
            (1440, 1080),
            [0.0; 4],
            (false, false),
            (1920, 1080),
            mask_rect::Placement::IDENTITY,
        );
        assert!(mapped.is_some(), "the target is inside the picture");
        let visibility = classify_visibility(Some(Rational::ONE), mapped, true);
        assert_eq!(visibility, Visibility::Occluded);

        let mut index = VideoEvidenceIndex::new(V, 1);
        let mut covered = span(0, 1);
        covered.signals.action = true;
        covered.visibility = visibility;
        index.push(covered).expect("covered span");
        assert!(index.summary().action);
    }

    // spectra-scenario: video-evidence / Explicit crop removes a target on 4:3 media
    #[test]
    fn explicit_crop_removes_target() {
        let target = MaskRect {
            x0: 0.0,
            y0: 0.0,
            x1: 100.0,
            y1: 100.0,
        };
        let clip = Clip {
            duration: 2.0,
            speed: 2.0,
            ..Clip::default()
        };
        let time = source_map::engine_clip(&clip).timeline_time_of(Rational::ONE);
        assert!(time.is_some());
        let uncropped = mask_rect::media_to_frame(
            target,
            (1440, 1080),
            [0.0; 4],
            (false, false),
            (1920, 1080),
            mask_rect::Placement::IDENTITY,
        );
        assert!(uncropped.is_some(), "no crop keeps the target");
        assert_eq!(
            classify_visibility(time, uncropped, false),
            Visibility::Visible
        );

        // The left quarter of 1440 px is 360 px; the target ends at 100 px.
        let cropped = mask_rect::media_to_frame(
            target,
            (1440, 1080),
            [0.25, 0.0, 0.0, 0.0],
            (false, false),
            (1920, 1080),
            mask_rect::Placement::IDENTITY,
        );
        assert_eq!(cropped, None, "the crop cuts the whole target away");
        assert_eq!(
            classify_visibility(time, cropped, false),
            Visibility::Cropped
        );

        // Retiming is recorded independently and does not change visibility.
        let mut index = VideoEvidenceIndex::new(V, 2);
        let mut retimed = span(0, 1);
        retimed.retimed = clip.speed != 1.0;
        retimed.visibility = classify_visibility(time, uncropped, false);
        index.push(retimed).expect("retimed span");
        assert!(index.spans_at(0)[0].retimed);
        assert_eq!(index.spans_at(0)[0].visibility, Visibility::Visible);
        let mut hidden = span(1, 2);
        hidden.visibility = classify_visibility(time, cropped, true);
        hidden.signals.sensitive = true;
        index.push(hidden).expect("cropped span");
        assert_eq!(index.spans_at(1)[0].visibility, Visibility::Cropped);
        assert!(index.summary().sensitive);
    }

    // spectra-scenario: video-evidence / A curved speed change maps both ways
    #[test]
    fn curved_speed_round_trip() {
        let clip = Clip {
            duration: 2.0,
            speed: 1.0,
            speed_curve: Some(vec![
                SpeedPoint {
                    at: 0.0,
                    speed: 0.5,
                    slope: None,
                },
                SpeedPoint {
                    at: 0.5,
                    speed: 1.0,
                    slope: None,
                },
                SpeedPoint {
                    at: 1.0,
                    speed: 2.0,
                    slope: None,
                },
            ]),
            ..Clip::default()
        };
        let engine = source_map::engine_clip(&clip);
        assert!(engine.retime.is_some(), "the curve reached the engine");
        let source = Rational::approximate(0.37).expect("source instant");
        let timeline = engine
            .timeline_time_of(source)
            .expect("maps onto the timeline");
        let round_trip = engine.source_time_at(timeline).expect("maps back");
        let error = (round_trip - source).as_f64().abs();
        assert!(error <= 1e-6, "round trip error {error}");
    }

    // spectra-scenario: video-evidence / A held clip has no source-to-timeline answer
    #[test]
    fn held_clip_is_unknown() {
        // Hold belongs to the engine clip, not the project clip.
        let engine = concat_core::Clip {
            hold: true,
            ..concat_core::Clip::new(
                concat_core::timeline::MediaRef::new("still"),
                Rational::ZERO,
                Rational::new(2, 1),
            )
        };
        let source = Rational::approximate(0.5).expect("source instant");
        let timeline = engine.timeline_time_of(source);
        assert_eq!(timeline, None, "a held clip shows one frame everywhere");
        assert_eq!(
            classify_visibility(timeline, None, true),
            Visibility::Unknown
        );
        let rect = MaskRect {
            x0: 0.0,
            y0: 0.0,
            x1: 10.0,
            y1: 10.0,
        };
        assert_eq!(
            classify_visibility(timeline, Some(rect), false),
            Visibility::Unknown
        );
    }
}
