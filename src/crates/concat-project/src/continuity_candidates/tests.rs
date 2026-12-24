use super::*;

use crate::mask_rect::MaskRect;
use crate::video_evidence::{SignalFlags, SourceSpan, TickRange, TimeSpan};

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

fn span(start: f64, end: f64, target: &str) -> EvidenceSpan {
    EvidenceSpan {
        version: CURRENT,
        range: TickRange { start: 0, end: 4 },
        retimed: false,
        transcript_refs: Vec::new(),
        ui_refs: vec![(
            target.to_string(),
            MaskRect {
                x0: 2.0,
                y0: 2.0,
                x1: 6.0,
                y1: 6.0,
            },
        )],
        occurrence: "c".to_string(),
        source: Some(SourceSpan {
            media: "m".to_string(),
            start,
            end,
        }),
        timeline: Some(TimeSpan { start, end }),
        visibility: Visibility::Visible,
        signals: signals(),
    }
}

fn window(span: &EvidenceSpan) -> Window<'_> {
    Window {
        span,
        size: (16, 9),
        space: MaskSpace::OutputFrame,
        authorised: true,
        colour: Some(Colour {
            r: 10.0,
            g: 20.0,
            b: 30.0,
        }),
        direction: Some(Direction { dx: 1.0, dy: 0.0 }),
        gaze: None,
    }
}

fn request<'a>(before: &'a EvidenceSpan, after: &'a EvidenceSpan) -> Request<'a> {
    Request {
        before: window(before),
        after: window(after),
        concept: None,
        tolerance: Tolerance::default(),
        bound_ticks: 2,
    }
}

fn run(before: &EvidenceSpan, after: &EvidenceSpan) -> Result<Candidate, Refusal> {
    compare(request(before, after))
}

// spectra-scenario: continuity-candidates / An occluded window is unknown
#[test]
fn an_occluded_window_is_missing_not_zero() {
    let mut covered = span(2.0, 4.0, "box");
    covered.visibility = Visibility::Occluded;
    let candidate = run(&span(0.0, 2.0, "box"), &covered).expect("compares");
    let dimensions = candidate.dimensions;
    assert_eq!(dimensions.shape, Dimension::Missing(Missing::Occluded));
    assert_eq!(dimensions.position, Dimension::Missing(Missing::Occluded));
    assert_eq!(dimensions.direction, Dimension::Missing(Missing::Occluded));
    assert_eq!(dimensions.scale, Dimension::Missing(Missing::Occluded));
    assert_eq!(dimensions.colour, Dimension::Missing(Missing::Occluded));
    assert!(!candidate.continuation);
}

// spectra-scenario: continuity-candidates / Two candidate subjects give no single answer / Same colour, different object
#[test]
fn the_same_colour_on_another_object_is_a_conflict() {
    let candidate = run(&span(0.0, 2.0, "left"), &span(2.0, 4.0, "right")).expect("compares");
    let same = Colour {
        r: 10.0,
        g: 20.0,
        b: 30.0,
    };
    assert_eq!(
        candidate.dimensions.colour,
        Dimension::Conflict {
            before: same,
            after: same
        }
    );
    assert!(!candidate.continuation);
}

// spectra-scenario: continuity-candidates / A hard cut with a shared shape is not a morph
#[test]
fn a_concentric_colour_change_is_not_a_morph() {
    let before = span(0.0, 2.0, "box");
    let mut after = span(2.0, 4.0, "box");
    // Same centre, a different box: a morph would be continuous, while a
    // match cut is the caller's claim and never geometry's.
    after.ui_refs = vec![(
        "box".to_string(),
        MaskRect {
            x0: 1.0,
            y0: 2.0,
            x1: 7.0,
            y1: 6.0,
        },
    )];
    let mut asked = request(&before, &after);
    asked.after.colour = Some(Colour {
        r: 200.0,
        g: 20.0,
        b: 30.0,
    });
    let candidate = compare(asked).expect("compares");
    assert!(candidate.relation.is_none(), "geometry named a relation");
    assert!(!candidate.continuation);
    assert!(matches!(
        candidate.dimensions.shape,
        Dimension::Known { difference, tolerance, .. } if difference > tolerance
    ));
    assert!(matches!(
        candidate.dimensions.colour,
        Dimension::Known { difference, .. } if difference > 8.0
    ));
    let confirmed = Concept {
        key: "match-cut",
        version: 1,
        confirmed: true,
    };
    let mut asked = request(&before, &after);
    asked.concept = Some(confirmed);
    assert_eq!(compare(asked).expect("compares").relation, Some(confirmed));
}

// spectra-scenario: continuity-candidates / Two candidate subjects give no single answer
#[test]
fn two_subjects_give_no_single_answer() {
    let mut after = span(2.0, 4.0, "box");
    after.ui_refs.push((
        "other".to_string(),
        MaskRect {
            x0: 8.0,
            y0: 2.0,
            x1: 12.0,
            y1: 6.0,
        },
    ));
    let candidate = run(&span(0.0, 2.0, "box"), &after).expect("compares");
    assert_eq!(
        candidate.dimensions.position,
        Dimension::Missing(Missing::Ambiguous)
    );
    assert_eq!(candidate.focus, None);
}

// spectra-scenario: continuity-candidates / A box is not a gaze
#[test]
fn a_box_is_not_a_gaze() {
    let candidate = run(&span(0.0, 2.0, "box"), &span(2.0, 4.0, "box")).expect("compares");
    assert_eq!(candidate.gaze, None);
    assert_eq!(candidate.focus, Some("box".to_string()));
}

// spectra-scenario: continuity-candidates / No better alternative keeps the original
#[test]
fn no_better_alternative_keeps_the_original() {
    let candidate = run(&span(0.0, 2.0, "box"), &span(2.0, 4.0, "box")).expect("compares");
    assert_eq!(
        candidate.original,
        CutPoint {
            timeline: 2.0,
            source: 2.0
        }
    );
    assert_eq!(candidate.alternatives.len(), 2);
    assert!(
        candidate
            .alternatives
            .iter()
            .all(|alternative| alternative.veto == AlternativeVeto::NoBetter)
    );
}

// spectra-scenario: continuity-candidates / An alternative that loses a unique operation is refused
#[test]
fn an_alternative_that_loses_an_operation_is_refused() {
    let mut after = span(2.0, 4.0, "box");
    after.signals.action = true;
    let candidate = run(&span(0.0, 2.0, "box"), &after).expect("compares");
    assert!(
        candidate
            .alternatives
            .iter()
            .all(|alternative| alternative.veto == AlternativeVeto::LosesOperation)
    );
}

// spectra-scenario: continuity-candidates / An older answer is not reused
#[test]
fn an_older_version_is_refused() {
    let mut before = span(0.0, 2.0, "box");
    before.version = 0;
    let mut after = span(2.0, 4.0, "box");
    after.version = 0;
    assert_eq!(
        run(&before, &after),
        Err(Refusal::Version {
            before: 0,
            after: 0
        })
    );
}

#[test]
fn the_same_windows_give_the_same_candidates() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    assert_eq!(run(&before, &after), run(&before, &after));
}

#[test]
fn a_different_space_is_refused() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    let mut asked = request(&before, &after);
    asked.after.space = MaskSpace::ClipPicture;
    assert_eq!(compare(asked), Err(Refusal::Space));
}

#[test]
fn an_unconfirmed_concept_is_refused() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    let mut asked = request(&before, &after);
    asked.concept = Some(Concept {
        key: "match-cut",
        version: 1,
        confirmed: false,
    });
    assert_eq!(compare(asked), Err(Refusal::Concept));
    asked.concept = Some(Concept {
        key: "match-cut",
        version: 1,
        confirmed: true,
    });
    assert_eq!(
        compare(asked).expect("compares").relation,
        Some(Concept {
            key: "match-cut",
            version: 1,
            confirmed: true
        })
    );
}

#[test]
fn unauthorised_unlocated_and_non_adjacent_windows_are_refused() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    let mut asked = request(&before, &after);
    asked.before.authorised = false;
    assert_eq!(compare(asked), Err(Refusal::Unauthorised));

    let mut unlocated = span(2.0, 4.0, "box");
    unlocated.timeline = None;
    assert_eq!(run(&before, &unlocated), Err(Refusal::Position));

    let later = span(3.0, 5.0, "box");
    assert_eq!(run(&before, &later), Err(Refusal::Adjacent));

    let mut zero = request(&before, &after);
    zero.bound_ticks = 0;
    assert_eq!(compare(zero), Err(Refusal::Bound));
}

#[test]
fn different_objects_conflict_even_when_their_colours_differ() {
    let before = span(0.0, 2.0, "left");
    let after = span(2.0, 4.0, "right");
    let mut asked = request(&before, &after);
    asked.after.colour = Some(Colour {
        r: 200.0,
        g: 10.0,
        b: 10.0,
    });
    let candidate = compare(asked).expect("compares");
    assert!(matches!(
        candidate.dimensions.colour,
        Dimension::Conflict { .. }
    ));
    assert!(!candidate.continuation);
}

#[test]
fn direction_is_compared_as_normalised_vectors() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    let mut asked = request(&before, &after);
    asked.before.direction = Some(Direction { dx: 0.5, dy: 0.0 });
    asked.after.direction = Some(Direction { dx: 1.0, dy: 0.0 });
    let candidate = compare(asked).expect("compares");
    assert!(matches!(
        candidate.dimensions.direction,
        Dimension::Known { difference, .. } if difference.abs() < 1e-9
    ));
}

#[test]
fn an_alternative_does_not_claim_the_original_dimensions() {
    let before = span(0.0, 2.0, "box");
    let after = span(2.0, 4.0, "box");
    let candidate = run(&before, &after).expect("compares");
    assert!(
        candidate
            .alternatives
            .iter()
            .all(|alternative| alternative.dimensions != candidate.dimensions)
    );
    assert!(candidate.alternatives.iter().all(|alternative| matches!(
        alternative.dimensions.colour,
        Dimension::Missing(Missing::NotObserved)
    )));
}
