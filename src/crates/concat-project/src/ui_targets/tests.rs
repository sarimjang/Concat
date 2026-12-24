use super::*;

use crate::mask_rect::MaskRect;
use crate::video_evidence::{SignalFlags, TickRange, Visibility};

const V: u32 = 7;
const FRAME: (u32, u32) = (100, 100);

fn thresholds() -> Thresholds {
    Thresholds {
        aspect: 0.1,
        position: 0.05,
        text_similarity: 0.5,
    }
}

fn signals() -> SignalFlags {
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

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> MaskRect {
    MaskRect { x0, y0, x1, y1 }
}

/// The usual button: aspect 2.0, centre at (0.20, 0.15) of a 100x100 frame.
fn save_rect() -> MaskRect {
    rect(10.0, 10.0, 30.0, 20.0)
}

/// A second, far-away button with the same outline: centre (0.70, 0.65).
fn far_save_rect() -> MaskRect {
    rect(60.0, 60.0, 80.0, 70.0)
}

fn span(
    version: u32,
    start: u32,
    end: u32,
    refs: Vec<(&str, MaskRect)>,
    visibility: Visibility,
) -> EvidenceSpan {
    EvidenceSpan {
        version,
        range: TickRange { start, end },
        retimed: false,
        transcript_refs: Vec::new(),
        ui_refs: refs
            .into_iter()
            .map(|(text, rect)| (text.to_string(), rect))
            .collect(),
        occurrence: format!("clip-at-{start}"),
        source: None,
        timeline: None,
        visibility,
        signals: signals(),
    }
}

fn visible(version: u32, start: u32, end: u32, refs: Vec<(&str, MaskRect)>) -> EvidenceSpan {
    span(version, start, end, refs, Visibility::Visible)
}

fn texts(readings: &[Reading]) -> Vec<&str> {
    readings
        .iter()
        .map(|reading| reading.text.as_str())
        .collect()
}

// spectra-scenario: ui-targets / Same shape, changed text is a conflict
#[test]
fn same_shape_changed_text_is_conflict() {
    let spans = vec![
        visible(V, 0, 2, vec![("Save", save_rect())]),
        visible(V, 2, 4, vec![("Delete", save_rect())]),
    ];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");

    // Not a silent new target, and not silently the same target: exactly
    // one target (Save) exists, and Delete appears only as a conflict.
    assert_eq!(index.targets(true).len(), 1);
    assert_eq!(index.targets(true)[0].text, "Save");
    let conflict = &index.conflicts(true)[0];
    assert_eq!(conflict.readings.len(), 2);
    assert_eq!(texts(&conflict.readings), ["Delete", "Save"]);

    let by_old_name = index.resolve("Save", true, V).expect("resolve");
    assert_eq!(
        by_old_name,
        Resolution::Conflict {
            readings: conflict.readings.clone(),
        }
    );
    let by_new_name = index.resolve("Delete", true, V).expect("resolve");
    assert_eq!(by_new_name, by_old_name);
}

// spectra-scenario: ui-targets / Leaving and returning is two intervals
#[test]
fn leaving_and_returning_is_two_intervals() {
    let spans = vec![
        visible(V, 2, 4, vec![("Save", save_rect())]),
        // Occluded in between: the interval must end, never bridge the gap.
        span(V, 4, 8, vec![("Save", save_rect())], Visibility::Occluded),
        visible(V, 8, 10, vec![("Save", save_rect())]),
    ];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");

    let resolution = index.resolve("Save", true, V).expect("resolve");
    let Resolution::Found(target) = resolution else {
        panic!("expected Found, got {resolution:?}");
    };
    assert_eq!(
        target.intervals,
        [
            TickRange { start: 2, end: 4 },
            TickRange { start: 8, end: 10 },
        ]
    );
}

// spectra-scenario: ui-targets / Leaving and returning is two intervals / Two visits
#[test]
fn example_two_visits() {
    // GIVEN visible [2, 4) and [8, 10), with nothing observed in between.
    let spans = vec![
        visible(V, 0, 2, vec![]),
        visible(V, 2, 4, vec![("Save", save_rect())]),
        visible(V, 4, 8, vec![]),
        visible(V, 8, 10, vec![("Save", save_rect())]),
    ];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");
    let Resolution::Found(target) = index.resolve("Save", true, V).expect("resolve") else {
        panic!("expected Found");
    };
    assert_eq!(
        target.intervals,
        [
            TickRange { start: 2, end: 4 },
            TickRange { start: 8, end: 10 },
        ]
    );
}

// spectra-scenario: ui-targets / Two buttons with one name
#[test]
fn two_buttons_with_one_name_are_ambiguous_in_either_order() {
    let forward = vec![visible(
        V,
        0,
        2,
        vec![("Save", save_rect()), ("Save", far_save_rect())],
    )];
    let reversed = vec![visible(
        V,
        0,
        2,
        vec![("Save", far_save_rect()), ("Save", save_rect())],
    )];
    let forward_index = UiTargetIndex::build(V, FRAME, thresholds(), &forward).expect("forward");
    let reversed_index = UiTargetIndex::build(V, FRAME, thresholds(), &reversed).expect("reversed");
    assert_eq!(forward_index, reversed_index);

    let forward_resolution = forward_index.resolve("Save", true, V).expect("resolve");
    let reversed_resolution = reversed_index.resolve("Save", true, V).expect("resolve");
    assert_eq!(forward_resolution, reversed_resolution);
    let Resolution::Ambiguous { candidates } = &forward_resolution else {
        panic!("expected Ambiguous, got {forward_resolution:?}");
    };
    assert_eq!(candidates.len(), 2, "both buttons, never the first alone");
    assert!(candidates[0] < candidates[1]);
    assert_eq!(forward_index.targets(true).len(), 2);
    // The single OCR string "Save" did not merge two positions into one.
    assert_ne!(
        forward_index.targets(true)[0].key,
        forward_index.targets(true)[1].key
    );
}

// spectra-scenario: ui-targets / Identity rests on more than one observation
#[test]
fn identity_rests_on_more_than_one_observation() {
    // Same text and same centre, but a clearly different outline ratio:
    // position and text alone must not merge these into one target.
    let squat = rect(10.0, 12.5, 30.0, 17.5); // aspect 4.0, same centre
    let spans = vec![
        visible(V, 0, 2, vec![("Save", save_rect())]),
        visible(V, 2, 4, vec![("Save", squat)]),
    ];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");
    assert_eq!(index.targets(true).len(), 2);
    assert!(matches!(
        index.resolve("Save", true, V).expect("resolve"),
        Resolution::Ambiguous { .. }
    ));

    // Adjacent frames agreeing on text, shape and position merge into one
    // half-open interval and corroborate the identity.
    let spans = vec![
        visible(V, 0, 2, vec![("Save", save_rect())]),
        visible(V, 2, 4, vec![("Save", save_rect())]),
    ];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");
    let Resolution::Found(target) = index.resolve("Save", true, V).expect("resolve") else {
        panic!("expected Found");
    };
    assert_eq!(target.intervals, [TickRange { start: 0, end: 4 }]);
    assert_eq!(target.evidence.len(), 2);
    assert_eq!(target.adjacent_agreements, 1);
    assert!(target.confidence > 0.0 && target.confidence <= 1.0);
}

// spectra-scenario: ui-targets / A hidden target says nothing
#[test]
fn unauthorised_target_says_nothing() {
    let spans = vec![visible(V, 0, 2, vec![("Save", save_rect())])];
    let index = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("build");

    assert_eq!(
        index.resolve("Save", false, V).expect("resolve"),
        Resolution::Unavailable
    );
    // Identically whether or not the name exists elsewhere, and without
    // leaking that the evidence version is also wrong.
    assert_eq!(
        index.resolve("NoSuchTarget", false, V).expect("resolve"),
        Resolution::Unavailable
    );
    assert_eq!(
        index.resolve("Save", false, V + 1).expect("resolve"),
        Resolution::Unavailable
    );
    assert!(index.targets(false).is_empty());
    assert!(index.conflicts(false).is_empty());

    // Authorised, a genuinely absent name is Missing instead.
    assert_eq!(
        index.resolve("NoSuchTarget", true, V).expect("resolve"),
        Resolution::Missing
    );
}

// spectra-scenario: ui-targets / An old answer is not reused
#[test]
fn same_observations_same_targets_and_old_version_refused() {
    let spans = vec![
        visible(
            V,
            0,
            2,
            vec![("Save", save_rect()), ("Cancel", far_save_rect())],
        ),
        visible(V, 2, 4, vec![("Save", save_rect())]),
    ];
    let first = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("first");
    let second = UiTargetIndex::build(V, FRAME, thresholds(), &spans).expect("second");
    assert_eq!(first, second);

    // The same observations in the opposite input order give the same index.
    let mut reversed = spans.clone();
    reversed.reverse();
    let reordered = UiTargetIndex::build(V, FRAME, thresholds(), &reversed).expect("reordered");
    assert_eq!(first, reordered);

    // An answer made from an older evidence version is refused, not reused.
    assert_eq!(
        first.resolve("Save", true, V + 1),
        Err(Error::VersionMismatch {
            expected: V,
            found: V + 1,
        })
    );
    // Building against the current version refuses older observations.
    let mut old_spans = spans.clone();
    for observed in &mut old_spans {
        observed.version = V - 1;
    }
    assert_eq!(
        UiTargetIndex::build(V, FRAME, thresholds(), &old_spans),
        Err(Error::VersionMismatch {
            expected: V,
            found: V - 1,
        })
    );
    // Changed evidence is recomputed under its own version.
    let mut new_spans = spans.clone();
    for observed in &mut new_spans {
        observed.version = V + 1;
    }
    let rebuilt = UiTargetIndex::build(V + 1, FRAME, thresholds(), &new_spans).expect("rebuilt");
    assert_eq!(rebuilt.version(), V + 1);
    assert_ne!(rebuilt, first);
}

#[test]
fn invalid_thresholds_frame_and_observation_are_refused() {
    let spans = vec![visible(V, 0, 2, vec![("Save", save_rect())])];
    assert_eq!(
        UiTargetIndex::build(
            V,
            FRAME,
            Thresholds {
                aspect: f64::NAN,
                position: 0.05,
                text_similarity: 0.5,
            },
            &spans,
        ),
        Err(Error::InvalidThresholds)
    );
    assert_eq!(
        UiTargetIndex::build(
            V,
            FRAME,
            Thresholds {
                aspect: 0.1,
                position: 0.05,
                text_similarity: 1.5,
            },
            &spans,
        ),
        Err(Error::InvalidThresholds)
    );
    assert_eq!(
        UiTargetIndex::build(V, (0, 100), thresholds(), &spans),
        Err(Error::InvalidFrame)
    );

    let blank = vec![visible(V, 0, 2, vec![("  ", save_rect())])];
    assert_eq!(
        UiTargetIndex::build(V, FRAME, thresholds(), &blank),
        Err(Error::InvalidObservation)
    );
    let inverted_rect = vec![visible(
        V,
        0,
        2,
        vec![("Save", rect(30.0, 10.0, 10.0, 20.0))],
    )];
    assert_eq!(
        UiTargetIndex::build(V, FRAME, thresholds(), &inverted_rect),
        Err(Error::InvalidObservation)
    );
    let empty_range = vec![visible(V, 2, 2, vec![("Save", save_rect())])];
    assert_eq!(
        UiTargetIndex::build(V, FRAME, thresholds(), &empty_range),
        Err(Error::InvalidObservation)
    );
}
