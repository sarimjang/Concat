use super::*;
use crate::mask_rect::MaskRect;
use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
};

const SAVE: MaskRect = MaskRect {
    x0: 10.0,
    y0: 20.0,
    x1: 110.0,
    y1: 60.0,
};
const EXPORT: MaskRect = MaskRect {
    x0: 200.0,
    y0: 20.0,
    x1: 300.0,
    y1: 60.0,
};
const REQUEST: MaskRect = MaskRect {
    x0: 40.0,
    y0: 80.0,
    x1: 400.0,
    y1: 140.0,
};
const ACCEPT: MaskRect = MaskRect {
    x0: 50.0,
    y0: 180.0,
    x1: 150.0,
    y1: 220.0,
};
const DECLINE: MaskRect = MaskRect {
    x0: 300.0,
    y0: 180.0,
    x1: 400.0,
    y1: 220.0,
};

fn flags() -> SignalFlags {
    SignalFlags {
        channel_speech: vec![Some(false)],
        weak_transient: false,
        update: true,
        deliberate_pause: false,
        running: false,
        action: true,
        reading: false,
        consent: false,
        first_result: false,
        sensitive: false,
    }
}

fn span() -> EvidenceSpan {
    EvidenceSpan {
        version: 7,
        range: TickRange { start: 10, end: 20 },
        retimed: false,
        transcript_refs: Vec::new(),
        ui_refs: vec![
            ("save".to_string(), SAVE),
            ("export".to_string(), EXPORT),
            ("request-text".to_string(), REQUEST),
            ("accept".to_string(), ACCEPT),
            ("decline".to_string(), DECLINE),
        ],
        occurrence: "clip-1".to_string(),
        source: Some(SourceSpan {
            media: "tutorial.mp4".to_string(),
            start: 2.0,
            end: 5.0,
        }),
        timeline: Some(TimeSpan {
            start: 2.0,
            end: 5.0,
        }),
        visibility: Visibility::Visible,
        signals: flags(),
    }
}

fn candidate<'a>(target: &'a str, rect: MaskRect, related: bool) -> FocusCandidate<'a> {
    FocusCandidate {
        target,
        rect,
        related_to_operation: related,
    }
}

fn request<'a>(span: &'a EvidenceSpan, candidates: &'a [FocusCandidate<'a>]) -> CueRequest<'a> {
    CueRequest {
        span,
        operation: OperationKind::Action,
        expected_version: 7,
        expected_occurrence: "clip-1",
        clip_timeline: TimeSpan {
            start: 0.0,
            end: 10.0,
        },
        focus_candidates: candidates,
        declared_readable_seconds: 2.0,
        available_seconds: 5.0,
        present_steps: &[RequiredStep::OperationObserved],
        request_focus: None,
        consent_options: &[],
    }
}

// spectra-scenario: operation-cues / A silent operation gets no motion cue
#[test]
fn silent_operation_gets_no_motion_cue() {
    let mut observed = span();
    observed.signals.update = false;
    observed.signals.channel_speech = vec![Some(false)];
    let candidates = [candidate("save", SAVE, true)];
    let result = cues_for(&request(&observed, &candidates));
    assert_eq!(result, Err(Refusal::SilentOperation));
}

// spectra-scenario: operation-cues / One focus at a time
#[test]
fn two_focus_targets_produce_one_primary() {
    let observed = span();
    let candidates = [
        candidate("export", EXPORT, false),
        candidate("save", SAVE, true),
    ];
    let set = cues_for(&request(&observed, &candidates)).expect("one primary cue");
    assert_eq!(set.cues.len(), 1);
    assert_eq!(set.cues[0].focus_target, "save");
    assert_eq!(set.cues[0].occurrence, "clip-1");
    assert_eq!(set.cues[0].operation, OperationKind::Action);
    assert_eq!(
        set.cues[0].interval,
        TimeSpan {
            start: 2.0,
            end: 5.0
        }
    );
    assert_eq!(set.cues[0].strength, Strength::Emphasis);
    assert_eq!(
        set.cues[0].stop_condition,
        StopCondition::AfterDeclaredDwell { seconds: 2.0 }
    );
    assert_eq!(set.cues[0].static_alternative.focus_target, "save");
    assert_eq!(
        set.cues[0].static_alternative.kind,
        StaticKind::StaticOutline
    );
    assert!(set.cues[0].returns_to_original);
    assert_eq!(set.dropped_focus.len(), 1);
    assert_eq!(set.dropped_focus[0].target, "export");
    assert!(!set.dropped_focus[0].reason.trim().is_empty());
    assert!(!set.urges_consent);
}

// spectra-scenario: operation-cues / A crossed occurrence is refused
#[test]
fn crossed_occurrence_is_refused() {
    let observed = span();
    let candidates = [candidate("save", SAVE, true)];
    let mut req = request(&observed, &candidates);
    req.expected_occurrence = "clip-2";
    assert_eq!(
        cues_for(&req),
        Err(Refusal::CrossesOccurrence {
            expected: "clip-2".to_string(),
            found: "clip-1".to_string(),
        })
    );
}

fn consent_request<'a>(
    span: &'a EvidenceSpan,
    request_focus: FocusCandidate<'a>,
    options: &'a [FocusCandidate<'a>],
) -> CueRequest<'a> {
    CueRequest {
        span,
        operation: OperationKind::Consent,
        expected_version: 7,
        expected_occurrence: "clip-1",
        clip_timeline: TimeSpan {
            start: 0.0,
            end: 10.0,
        },
        focus_candidates: &[],
        declared_readable_seconds: 2.0,
        available_seconds: 10.0,
        present_steps: &[
            RequiredStep::OperationObserved,
            RequiredStep::RequestText,
            RequiredStep::OptionsShown,
        ],
        request_focus: Some(request_focus),
        consent_options: options,
    }
}

fn consent_span() -> EvidenceSpan {
    let mut observed = span();
    observed.signals.action = false;
    observed.signals.consent = true;
    observed.signals.reading = true;
    observed
}

// spectra-scenario: operation-cues / The request comes first
#[test]
fn consent_request_is_read_before_options_are_pointed_at() {
    let observed = consent_span();
    let options = [
        candidate("decline", DECLINE, false),
        candidate("accept", ACCEPT, true),
    ];
    let req = consent_request(
        &observed,
        candidate("request-text", REQUEST, false),
        &options,
    );
    let set = cues_for(&req).expect("consent cues");
    assert_eq!(set.cues.len(), 3);
    assert_eq!(set.cues[0].phase, CuePhase::ReadRequest);
    assert_eq!(set.cues[0].focus_target, "request-text");
    assert_eq!(set.cues[0].start_offset_seconds, 0.0);
    assert_eq!(set.cues[1].phase, CuePhase::PointAtOptions);
    assert_eq!(
        set.cues[1].focus_target, "consent-options",
        "the outline covers every option, so no single option is steered to"
    );
    assert_eq!(
        set.cues[1].focus_rect,
        MaskRect {
            x0: 50.0,
            y0: 180.0,
            x1: 400.0,
            y1: 220.0,
        }
    );
    assert_eq!(set.cues[2].focus_rect, set.cues[1].focus_rect);
    assert!(
        set.cues[1].start_offset_seconds >= 2.0,
        "pointing starts only after declared reading time"
    );
    assert_eq!(set.cues[2].phase, CuePhase::EmphasiseOutline);
    assert_eq!(set.cues[2].strength, Strength::Emphasis);
    assert!(
        set.cues[2].start_offset_seconds >= set.cues[1].start_offset_seconds,
        "emphasis after pointing"
    );
    assert_eq!(set.kept_options, ["decline", "accept"]);
    assert!(set.dropped_focus.is_empty(), "no consent option is dropped");
    assert!(!set.urges_consent);
    assert!(set.cues.iter().all(|cue| cue.returns_to_original));
}

// spectra-scenario: operation-cues / Short time drops the effect
#[test]
fn short_time_uses_static_alternative_without_speeding_up() {
    let observed = span();
    let candidates = [candidate("save", SAVE, true)];
    let mut req = request(&observed, &candidates);
    req.available_seconds = 0.5;
    let set = cues_for(&req).expect("static cue");
    assert_eq!(set.cues.len(), 1);
    assert_eq!(set.cues[0].motion, MotionKind::StaticOnly);
    assert_eq!(set.cues[0].dwell_seconds, 2.0, "dwell is not shortened");
    assert_eq!(set.cues[0].static_alternative.focus_target, "save");
}

// spectra-scenario: operation-cues / Short time drops the effect
#[test]
fn consent_short_time_uses_static_alternative() {
    let observed = consent_span();
    let options = [
        candidate("accept", ACCEPT, true),
        candidate("decline", DECLINE, false),
    ];
    let mut req = consent_request(
        &observed,
        candidate("request-text", REQUEST, false),
        &options,
    );
    req.available_seconds = 1.0;
    let set = cues_for(&req).expect("static consent cues");
    assert_eq!(set.cues.len(), 3);
    assert!(
        set.cues
            .iter()
            .all(|cue| cue.motion == MotionKind::StaticOnly),
        "no faster animation anywhere"
    );
    assert!(set.cues.iter().all(|cue| cue.dwell_seconds == 2.0));
    assert_eq!(set.kept_options, ["accept", "decline"]);
}

// spectra-scenario: operation-cues / Incomplete evidence is refused
#[test]
fn occluded_outside_and_unobserved_are_refused() {
    let candidates = [candidate("save", SAVE, true)];

    let mut occluded = span();
    occluded.visibility = Visibility::Occluded;
    assert_eq!(
        cues_for(&request(&occluded, &candidates)),
        Err(Refusal::NotVisible(Visibility::Occluded))
    );

    let mut outside = span();
    outside.timeline = Some(TimeSpan {
        start: 9.0,
        end: 11.0,
    });
    assert_eq!(
        cues_for(&request(&outside, &candidates)),
        Err(Refusal::OutsideClip {
            span: TimeSpan {
                start: 9.0,
                end: 11.0
            },
            clip: TimeSpan {
                start: 0.0,
                end: 10.0
            },
        })
    );

    let mut unobserved = span();
    unobserved.timeline = None;
    assert_eq!(
        cues_for(&request(&unobserved, &candidates)),
        Err(Refusal::NoObservation)
    );
}

// spectra-scenario: operation-cues / Incomplete evidence is refused
#[test]
fn missing_critical_step_is_refused() {
    let observed = span();
    let candidates = [candidate("save", SAVE, true)];
    let mut req = request(&observed, &candidates);
    req.present_steps = &[];
    assert_eq!(
        cues_for(&req),
        Err(Refusal::MissingStep(RequiredStep::OperationObserved))
    );

    let consent = consent_span();
    let options = [candidate("accept", ACCEPT, true)];
    let mut consent_req = consent_request(
        &consent,
        candidate("request-text", REQUEST, false),
        &options,
    );
    consent_req.present_steps = &[RequiredStep::OperationObserved, RequiredStep::OptionsShown];
    assert_eq!(
        cues_for(&consent_req),
        Err(Refusal::MissingStep(RequiredStep::RequestText))
    );
}

// spectra-scenario: operation-cues / A replay is the same
#[test]
fn replay_is_the_same() {
    let observed = span();
    let candidates = [
        candidate("export", EXPORT, false),
        candidate("save", SAVE, true),
    ];
    let req = request(&observed, &candidates);
    let first = cues_for(&req).expect("first");
    let second = cues_for(&req).expect("second");
    assert_eq!(first, second);
    assert_eq!(first.revision, REVISION);
}

// spectra-scenario: operation-cues / Short time drops the effect
#[test]
fn consent_total_dwell_shortfall_uses_static_even_when_one_dwell_fits() {
    let observed = consent_span();
    let options = [
        candidate("accept", ACCEPT, true),
        candidate("decline", DECLINE, false),
    ];
    let mut req = consent_request(
        &observed,
        candidate("request-text", REQUEST, false),
        &options,
    );
    // One declared dwell fits, the three-phase sequence does not.
    req.available_seconds = 4.0;
    let set = cues_for(&req).expect("static consent cues");
    assert!(
        set.cues
            .iter()
            .all(|cue| cue.motion == MotionKind::StaticOnly),
        "no animated phase when the whole sequence does not fit"
    );
}

// spectra-scenario: operation-cues / Short time drops the effect
#[test]
fn inflated_available_beyond_the_clip_uses_static() {
    let observed = consent_span();
    let options = [
        candidate("accept", ACCEPT, true),
        candidate("decline", DECLINE, false),
    ];
    let mut req = consent_request(
        &observed,
        candidate("request-text", REQUEST, false),
        &options,
    );
    // Caller claims 10s, but only 5s of this occurrence remain from the
    // operation start (2s) to the clip end (7s); the sequence needs 6s.
    req.available_seconds = 10.0;
    req.clip_timeline = TimeSpan {
        start: 0.0,
        end: 7.0,
    };
    let set = cues_for(&req).expect("static consent cues");
    assert!(
        set.cues
            .iter()
            .all(|cue| cue.motion == MotionKind::StaticOnly),
        "inflated available time does not animate past the occurrence"
    );
}

// spectra-scenario: operation-cues / A silent operation gets no motion cue
#[test]
fn unknown_speech_is_not_silence() {
    let mut observed = span();
    observed.signals.update = false;
    observed.signals.channel_speech = vec![None];
    let candidates = [candidate("save", SAVE, true)];
    assert_eq!(
        cues_for(&request(&observed, &candidates)),
        Err(Refusal::NoObservation),
        "unmeasured speech is unknown, not observed silence"
    );
}

// spectra-scenario: operation-cues / Incomplete evidence is refused
#[test]
fn overflowing_consent_dwell_is_refused() {
    let observed = consent_span();
    let options = [candidate("accept", ACCEPT, true)];
    let mut req = consent_request(
        &observed,
        candidate("request-text", REQUEST, false),
        &options,
    );
    req.declared_readable_seconds = 1.0e308;
    req.available_seconds = 1.0e308;
    assert_eq!(cues_for(&req), Err(Refusal::InvalidReadingTime));
}

// spectra-scenario: operation-cues / Every cue cites an observed operation
#[test]
fn unobserved_operation_is_refused() {
    let observed = span();
    let candidates = [candidate("save", SAVE, true)];
    let mut req = request(&observed, &candidates);
    req.operation = OperationKind::FirstResult;
    assert_eq!(
        cues_for(&req),
        Err(Refusal::OperationNotObserved {
            operation: OperationKind::FirstResult,
        })
    );
}
