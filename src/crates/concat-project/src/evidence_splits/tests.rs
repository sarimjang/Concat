use super::*;

use crate::mask_rect::MaskRect;
use crate::video_evidence::{EvidenceSpan, SignalFlags, TickRange, Visibility};

fn span(occurrence: &str, channel_speech: Vec<Option<bool>>, ui_ref: &str) -> EvidenceSpan {
    EvidenceSpan {
        version: 7,
        range: TickRange { start: 0, end: 1 },
        retimed: false,
        transcript_refs: vec!["seg-1".to_string()],
        ui_refs: if ui_ref.is_empty() {
            Vec::new()
        } else {
            vec![(
                ui_ref.to_string(),
                MaskRect {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 10.0,
                    y1: 10.0,
                },
            )]
        },
        occurrence: occurrence.to_string(),
        source: None,
        timeline: None,
        visibility: Visibility::Visible,
        signals: SignalFlags {
            channel_speech,
            weak_transient: false,
            update: false,
            deliberate_pause: false,
            running: false,
            action: false,
            reading: false,
            consent: false,
            first_result: false,
            sensitive: false,
        },
    }
}

fn claim<'a>(post_id: &'a str, text: &'a str) -> ClaimInput<'a> {
    ClaimInput {
        post_id,
        text,
        version: SPLIT_VERSION,
        linked_occurrence: None,
    }
}

// spectra-scenario: evidence-splits / A sentence stays a claim
#[test]
fn sentence_stays_a_claim_and_span_stays_an_observation() {
    let claims = [claim("post-1", "the save button is blue")];
    let spans = [span("occ-1", vec![Some(true)], "save-button")];
    let split = split(&claims, &spans, &[]).expect("split");

    assert_eq!(split.claims().len(), 1);
    assert_eq!(split.claims()[0].kind, SourceKind::Claim);
    assert_eq!(split.claims()[0].post_id, "post-1");
    assert_eq!(split.claims()[0].text, "the save button is blue");
    assert_eq!(split.claims()[0].version, SPLIT_VERSION);
    assert_eq!(
        split.claims()[0].support,
        ClaimSupport::TopicAndNarrative,
        "text supports topic and narrative only"
    );

    assert_eq!(split.observations().len(), 1);
    assert_eq!(split.observations()[0].kind, SourceKind::Observation);
    assert_eq!(split.observations()[0].occurrence, "occ-1");
    assert_eq!(split.observations()[0].version, 7, "span version is cited");
    assert_eq!(split.observations()[0].transcript_refs, ["seg-1"]);
    assert_eq!(split.observations()[0].ui_refs, ["save-button"]);

    // The same content is never both: the sentence is only a Claim and
    // no Observation carries it as occurrence, transcript or UI ref.
    let sentence = "the save button is blue";
    assert!(split.observations().iter().all(|obs| {
        obs.occurrence != sentence
            && !obs.transcript_refs.iter().any(|r| r == sentence)
            && !obs.ui_refs.iter().any(|r| r == sentence)
    }));
    assert!(split.claims().iter().all(|c| c.kind == SourceKind::Claim));
    assert!(
        split
            .observations()
            .iter()
            .all(|o| o.kind == SourceKind::Observation)
    );
    assert!(split.stats().is_empty());
}

// spectra-scenario: evidence-splits / Likes are not retention
#[test]
fn likes_are_not_retention() {
    let stats = [StatInput {
        field: "likes",
        value: 1200,
        version: SPLIT_VERSION,
    }];
    let split = split(&[], &[], &stats).expect("split");

    assert_eq!(split.stats().len(), 1);
    assert_eq!(split.stats()[0].kind, SourceKind::Stat);
    assert_eq!(split.stats()[0].field, "likes");
    assert_eq!(split.stats()[0].value, 1200);
    assert_eq!(split.stats()[0].version, SPLIT_VERSION);
    assert!(split.claims().is_empty());
    assert!(split.observations().is_empty());
    assert!(split.missing().is_empty());
    assert!(
        !split.claims_retention(),
        "1200 likes must not become retention"
    );
    assert!(!split.claims_pacing());
    assert!(!split.claims_understanding());
    assert!(!split.claims_audience_preference());
}

// spectra-scenario: evidence-splits / Likes are not retention / A claimed fix
#[test]
fn claimed_fix_without_a_span_is_a_missing_shot() {
    let claims = [claim("post-9", "the bug is fixed")];
    let split = split(&claims, &[], &[]).expect("split");

    assert_eq!(split.claims().len(), 1);
    assert_eq!(split.claims()[0].text, "the bug is fixed");
    assert!(split.observations().is_empty(), "no span is invented");
    assert_eq!(split.missing().len(), 1);
    assert_eq!(split.missing()[0].post_id, "post-9");
    assert_eq!(split.missing()[0].text, "the bug is fixed");
    assert!(!split.coverage_complete());
}

// spectra-scenario: evidence-splits / Unknown speech keeps the picture evidence
#[test]
fn unknown_speech_keeps_the_picture_evidence() {
    let spans = [span("occ-ui", vec![None], "save-button")];
    let split = split(&[], &spans, &[]).expect("split");

    assert!(!split.coverage_complete());
    assert!(split.coverage_incomplete());
    assert_eq!(split.observations().len(), 1, "positive evidence is kept");
    assert_eq!(split.observations()[0].kind, SourceKind::Observation);
    assert_eq!(split.observations()[0].occurrence, "occ-ui");
    assert_eq!(split.observations()[0].ui_refs, ["save-button"]);
}

// spectra-scenario: evidence-splits / An old split is not reused
#[test]
fn an_old_split_is_not_reused() {
    let claims = [claim("post-1", "hello")];
    assert_eq!(
        split_versioned(&claims, &[], &[], 0),
        Err(SplitError::VersionMismatch {
            expected: SPLIT_VERSION,
            found: 0,
        })
    );

    let mut stale_claim = claim("post-1", "hello");
    stale_claim.version = 0;
    assert_eq!(
        split(&[stale_claim], &[], &[]),
        Err(SplitError::VersionMismatch {
            expected: SPLIT_VERSION,
            found: 0,
        })
    );

    let split = split(&claims, &[], &[]).expect("split");
    assert_eq!(split.version(), SPLIT_VERSION);
    assert_eq!(ensure_current(&split), Ok(()));
    let mut stale = split.clone();
    stale.version = 0;
    assert_eq!(
        ensure_current(&stale),
        Err(SplitError::VersionMismatch {
            expected: SPLIT_VERSION,
            found: 0,
        })
    );
}

#[test]
fn same_input_is_the_same_split_in_fixed_order() {
    let claims = [claim("post-2", "second"), claim("post-1", "first")];
    let stats = [
        StatInput {
            field: "shares",
            value: 3,
            version: SPLIT_VERSION,
        },
        StatInput {
            field: "likes",
            value: 1200,
            version: SPLIT_VERSION,
        },
    ];
    let spans = [
        span("occ-b", vec![Some(true)], ""),
        span("occ-a", vec![Some(false)], ""),
    ];
    let first = split(&claims, &spans, &stats).expect("split");
    let second = split(&claims, &spans, &stats).expect("split");
    assert_eq!(first, second);

    let reversed_claims = [claim("post-1", "first"), claim("post-2", "second")];
    let reversed_stats = [
        StatInput {
            field: "likes",
            value: 1200,
            version: SPLIT_VERSION,
        },
        StatInput {
            field: "shares",
            value: 3,
            version: SPLIT_VERSION,
        },
    ];
    let reversed_spans = [
        span("occ-a", vec![Some(false)], ""),
        span("occ-b", vec![Some(true)], ""),
    ];
    let shuffled = split(&reversed_claims, &reversed_spans, &reversed_stats).expect("split");
    assert_eq!(first, shuffled, "fixed order regardless of input order");
    assert_eq!(first.claims()[0].post_id, "post-1");
    assert_eq!(first.observations()[0].occurrence, "occ-a");
    assert_eq!(first.stats()[0].field, "likes");
}

#[test]
fn linked_claim_is_not_missing_but_stays_a_claim() {
    let claims = [ClaimInput {
        post_id: "post-3",
        text: "sync finished",
        version: SPLIT_VERSION,
        linked_occurrence: Some("occ-1"),
    }];
    let spans = [span("occ-1", vec![Some(true)], "")];
    let routed = split(&claims, &spans, &[]).expect("split");
    assert!(routed.missing().is_empty());
    assert_eq!(routed.claims().len(), 1);
    assert_eq!(routed.claims()[0].kind, SourceKind::Claim);
    assert_eq!(routed.observations().len(), 1);
    assert_eq!(routed.observations()[0].kind, SourceKind::Observation);
    assert!(routed.coverage_complete());

    // A link to an occurrence that was not supplied invents nothing.
    let dangling = [ClaimInput {
        linked_occurrence: Some("occ-missing"),
        ..claim("post-4", "sync finished")
    }];
    let routed = split(&dangling, &spans, &[]).expect("split");
    assert_eq!(routed.missing().len(), 1);
    assert_eq!(routed.observations().len(), 1);
}

#[test]
fn duplicate_occurrences_order_by_payload_not_input_order() {
    let a = span("occ-dup", vec![Some(true)], "a-button");
    let b = span("occ-dup", vec![Some(true)], "b-button");
    let forward = split(&[], &[a.clone(), b.clone()], &[]).expect("split");
    let reversed = split(&[], &[b, a], &[]).expect("split");
    assert_eq!(forward, reversed);
    assert_eq!(forward.observations()[0].ui_refs, ["a-button"]);
    assert_eq!(forward.observations()[1].ui_refs, ["b-button"]);
}

#[test]
fn speech_coverage_can_be_complete_while_a_shot_is_missing() {
    // Coverage measures supplied speech channels only; a missing
    // shot is a separate fact and does not make coverage incomplete.
    let claims = [claim("post-5", "the bug is fixed")];
    let spans = [span("occ-1", vec![Some(true)], "")];
    let routed = split(&claims, &spans, &[]).expect("split");
    assert!(routed.coverage_complete());
    assert_eq!(routed.missing().len(), 1);
    assert_eq!(routed.missing()[0].text, "the bug is fixed");
    assert_eq!(routed.observations().len(), 1);
}

#[test]
fn blank_sources_are_refused() {
    assert_eq!(
        split(&[claim("  ", "text")], &[], &[]),
        Err(SplitError::MissingPostId)
    );
    assert_eq!(
        split(&[claim("post-1", "  ")], &[], &[]),
        Err(SplitError::MissingText)
    );
    let blank_field = [StatInput {
        field: " ",
        value: 1,
        version: SPLIT_VERSION,
    }];
    assert_eq!(
        split(&[], &[], &blank_field),
        Err(SplitError::MissingStatField)
    );
    let blank_span = [span("  ", vec![Some(true)], "")];
    assert_eq!(
        split(&[], &blank_span, &[]),
        Err(SplitError::MissingOccurrence)
    );
    let blank_link = [ClaimInput {
        linked_occurrence: Some(" "),
        ..claim("post-1", "text")
    }];
    assert_eq!(
        split(&blank_link, &[], &[]),
        Err(SplitError::MissingOccurrence)
    );
}
