use super::*;

use crate::ui_targets::{Point, Target};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> MaskRect {
    MaskRect { x0, y0, x1, y1 }
}

fn full() -> MaskRect {
    rect(0.0, 0.0, 1920.0, 1080.0)
}

fn make_target(centre: Point) -> Target {
    Target {
        key: 1,
        text: "Save".to_string(),
        aspect: 2.0,
        centre,
        intervals: vec![TickRange { start: 0, end: 100 }],
        evidence: Vec::new(),
        adjacent_agreements: 0,
        confidence: 1.0,
    }
}

/// A request over a 1920x1080 fitted picture, target dead centre,
/// subject already moving 10px across the frame in the source.
fn base<'a>(target: &'a Target, consent: &'a [MaskRect], context: &'a [MaskRect]) -> Request<'a> {
    Request {
        authorised: true,
        target: TargetInput::Identified(target),
        interval: TickRange { start: 10, end: 20 },
        requested: RequestedMove::Motion(MotionKind::Locked),
        zoom: 1.0,
        declared_zoom: ZoomKind::Digital,
        optical_capable: false,
        dolly_capable: false,
        depth_layers: 1,
        required_layers: 3,
        source_displacement: Displacement { dx: 10.0, dy: 0.0 },
        pan: Displacement { dx: 0.0, dy: 0.0 },
        current_viewport: full(),
        fitted: full(),
        output: (1920, 1080),
        consent_options: consent,
        required_context: context,
        captions: None,
        source_state: SourceState {
            cropped: false,
            flipped_h: false,
            flipped_v: false,
            retimed: false,
        },
        safe: None,
        resolution_cap: (3840, 2160),
        max_candidates: 4,
        cost_per_candidate: 1,
    }
}

fn candidates(plan: &Plan) -> &[Candidate] {
    match plan {
        Plan::Candidates { candidates, .. } => candidates,
        other => panic!("expected candidates, got {other:?}"),
    }
}

// spectra-scenario: camera-candidates / A locked camera with a moving subject
// spectra-scenario: camera-candidates / A locked camera with a moving subject / Locked, not orbiting
#[test]
fn locked_subject_orbiting_camera_displacement_is_zero() {
    // A subject circling another one under a locked camera moves 10px
    // in the source; the camera itself must report exactly zero.
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let request = base(&target, &[], &[]);
    let plan = plan(&request);
    let first = &candidates(&plan)[0];
    assert_eq!(first.kind, MotionKind::Locked);
    assert_eq!(first.camera_displacement, Displacement { dx: 0.0, dy: 0.0 });
    assert_eq!(
        first.source_displacement,
        Displacement { dx: 10.0, dy: 0.0 }
    );
    assert_eq!(first.zoom, None);
    assert_eq!(first.target_key, 1);
}

// spectra-scenario: camera-candidates / A digital push-in is not a dolly
#[test]
fn flat_push_in_is_digital_never_dolly() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    request.zoom = 2.0;
    // Caller claims dolly, but the material is a single flat picture.
    request.declared_zoom = ZoomKind::Dolly;
    request.dolly_capable = false;
    request.depth_layers = 1;
    let plan = plan(&request);
    let first = &candidates(&plan)[0];
    assert_eq!(first.kind, MotionKind::PushIn);
    assert_eq!(first.zoom, Some(ZoomKind::Digital));
    assert_ne!(first.zoom, Some(ZoomKind::Dolly));
}

// spectra-scenario: camera-candidates / A consent option would be covered
#[test]
fn consent_option_covered_by_push_in_is_refused() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    // A consent option in the top-left corner: a 2x push-in centred on
    // the frame (viewport 480..1440 x 270..810) would cover it.
    let consent = [rect(10.0, 10.0, 110.0, 60.0)];
    let mut request = base(&target, &consent, &[]);
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    request.zoom = 2.0;
    assert_eq!(
        plan(&request),
        Plan::Refused {
            reason: Refusal::ConsentCovered
        }
    );
}

// spectra-scenario: camera-candidates / Too few layers is refused
#[test]
fn single_flat_picture_orbit_is_refused_for_missing_layers() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.requested = RequestedMove::Orbit;
    request.depth_layers = 1;
    request.required_layers = 3;
    // Never an orbit candidate: a refusal naming the missing layers.
    assert_eq!(
        plan(&request),
        Plan::Refused {
            reason: Refusal::NeedsLayers {
                available: 1,
                required: 3,
            }
        }
    );
}

// spectra-scenario: camera-candidates / A lost target falls back
#[test]
fn lost_target_falls_back_to_approved_safe_composition() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    // At tick 200 the C1 target (visible 0..100) is no longer visible.
    request.interval = TickRange {
        start: 200,
        end: 210,
    };
    request.safe = Some(SafeComposition { approved: true });
    match plan(&request) {
        Plan::SafeComposition { candidate, .. } => {
            assert_eq!(candidate.kind, MotionKind::Locked);
            assert_eq!(
                candidate.camera_displacement,
                Displacement { dx: 0.0, dy: 0.0 }
            );
            assert_eq!(candidate.viewport, full());
        }
        other => panic!("expected safe composition, got {other:?}"),
    }
    // Without an approved safe composition, planning stops.
    request.safe = None;
    assert_eq!(
        plan(&request),
        Plan::Refused {
            reason: Refusal::TargetLost
        }
    );
}

// spectra-scenario: camera-candidates / An unauthorised target is not returned
#[test]
fn unauthorised_and_missing_are_the_same_unavailable() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut unauthorised = base(&target, &[], &[]);
    unauthorised.authorised = false;
    let mut missing = base(&target, &[], &[]);
    missing.target = TargetInput::Missing;
    assert_eq!(plan(&unauthorised), Plan::Unavailable);
    assert_eq!(plan(&missing), Plan::Unavailable);
    assert_eq!(plan(&unauthorised), plan(&missing));
}

// spectra-scenario: camera-candidates / Only identified, visible and authorised targets are used
#[test]
fn ambiguous_target_falls_back_or_stops() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.target = TargetInput::Ambiguous;
    request.safe = Some(SafeComposition { approved: true });
    match plan(&request) {
        Plan::SafeComposition { candidate, .. } => {
            assert_eq!(candidate.kind, MotionKind::Locked);
            assert_eq!(candidate.target_key, 0);
        }
        other => panic!("expected safe composition, got {other:?}"),
    }
    request.safe = None;
    assert_eq!(
        plan(&request),
        Plan::Refused {
            reason: Refusal::AmbiguousTarget
        }
    );
}

// spectra-scenario: camera-candidates / A consent option would be covered / 4:3 in a 16:9 frame
#[test]
fn push_in_that_crops_context_in_letterboxed_4_3_is_refused() {
    // 4:3 media (1080x1080) contain-fitted into a 1920x1080 frame:
    // fitted picture x 420..1500. The target sits near its right edge
    // and its context reaches the fitted picture's left edge, so a 2x
    // push-in (viewport 540 wide, clamped to x 960..1500) crops it.
    let target = make_target(Point {
        x: 1400.0 / 1920.0,
        y: 0.5,
    });
    let context = [rect(430.0, 400.0, 600.0, 680.0)];
    let mut request = base(&target, &[], &context);
    request.fitted = rect(420.0, 0.0, 1500.0, 1080.0);
    request.current_viewport = request.fitted;
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    request.zoom = 2.0;
    assert_eq!(
        plan(&request),
        Plan::Refused {
            reason: Refusal::ContextLost
        }
    );
}

// spectra-scenario: camera-candidates / Required context is kept or the candidate is refused
#[test]
fn portrait_flipped_retimed_with_captions_kept_is_planned() {
    // Portrait 1080x1920, cropped + flipped + retimed, with captions.
    // A gentle 1.5x push-in keeps the caption band and the context, so
    // it is planned and carries the source state honestly.
    let target = make_target(Point { x: 0.5, y: 0.4 });
    let caption = rect(90.0, 1700.0, 990.0, 1800.0);
    let context = [rect(200.0, 600.0, 880.0, 700.0)];
    let mut request = base(&target, &[], &context);
    request.output = (1080, 1920);
    request.fitted = rect(0.0, 0.0, 1080.0, 1920.0);
    request.current_viewport = request.fitted;
    request.source_state = SourceState {
        cropped: true,
        flipped_h: true,
        flipped_v: true,
        retimed: true,
    };
    request.captions = Some(caption);
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    // Target centre (540, 768); a 1.1x viewport clamped inside the fitted
    // picture cannot contain the caption band at y 1700..1800.
    request.zoom = 1.1;
    let kept = plan(&request);

    // The caption band is outside any mild push-in viewport centred on
    // the target, so this must refuse rather than cover the captions.
    assert_eq!(
        kept,
        Plan::Refused {
            reason: Refusal::ContextLost
        }
    );

    // Move the target and captions so the context genuinely fits:
    // caption band near the middle-bottom of a 1.25x viewport.
    let target = make_target(Point { x: 0.5, y: 0.55 });
    let caption = rect(200.0, 1500.0, 880.0, 1600.0);
    let context = [rect(200.0, 900.0, 880.0, 1000.0)];
    let mut request = base(&target, &[], &context);
    request.output = (1080, 1920);
    request.fitted = rect(0.0, 0.0, 1080.0, 1920.0);
    request.current_viewport = request.fitted;
    request.source_state = SourceState {
        cropped: true,
        flipped_h: true,
        flipped_v: true,
        retimed: true,
    };
    request.captions = Some(caption);
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    request.zoom = 1.25;
    // Viewport 864x1536 centred on (540, 1056), clamped to
    // y 288..1824, x 108..972: contains both rects.
    let planned = plan(&request);
    let first = &candidates(&planned)[0];
    assert_eq!(first.kind, MotionKind::PushIn);
    assert_eq!(first.zoom, Some(ZoomKind::Digital));
    assert!(first.source_state.retimed && first.source_state.flipped_h);
}

// spectra-scenario: camera-candidates / Source motion and added camera motion are separate
#[test]
fn follow_reports_source_and_camera_motion_separately() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.current_viewport = rect(400.0, 300.0, 1200.0, 750.0);
    request.source_displacement = Displacement {
        dx: 30.0,
        dy: -10.0,
    };
    request.requested = RequestedMove::Motion(MotionKind::Follow);
    let planned = plan(&request);
    let first = &candidates(&planned)[0];
    assert_eq!(first.kind, MotionKind::Follow);
    assert_eq!(
        first.source_displacement,
        Displacement {
            dx: 30.0,
            dy: -10.0
        }
    );
    // Follow adds exactly the subject's displacement as camera motion.
    assert_eq!(
        first.camera_displacement,
        Displacement {
            dx: 30.0,
            dy: -10.0
        }
    );
    assert_eq!(first.viewport, rect(430.0, 290.0, 1230.0, 740.0));
}

// spectra-scenario: camera-candidates / A replay is the same
#[test]
fn replay_is_equal_and_candidates_are_bounded() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.requested = RequestedMove::Motion(MotionKind::PushIn);
    request.zoom = 2.0;
    request.cost_per_candidate = 3;
    let first = plan(&request);
    let second = plan(&request);
    assert_eq!(first, second);
    match &first {
        Plan::Candidates {
            candidates,
            resolution_cap,
            total_cost,
        } => {
            // Requested motion plus its static alternative, in order.
            assert_eq!(candidates.len(), 2);
            assert_eq!(candidates[0].kind, MotionKind::PushIn);
            assert_eq!(candidates[1].kind, MotionKind::Return);
            assert_eq!(candidates[0].static_alternative, MotionKind::Locked);
            assert_eq!(*resolution_cap, (3840, 2160));
            assert_eq!(*total_cost, 6);
        }
        other => panic!("expected candidates, got {other:?}"),
    }
    // The caller's bound caps the list: 1 allows no static alternative.
    request.max_candidates = 1;
    match plan(&request) {
        Plan::Candidates {
            candidates,
            total_cost,
            ..
        } => {
            assert_eq!(candidates.len(), 1);
            assert_eq!(total_cost, 3);
        }
        other => panic!("expected candidates, got {other:?}"),
    }
}

// spectra-scenario: camera-candidates / A digital push-in is not a dolly
#[test]
fn dolly_and_optical_only_when_declared_capable() {
    let target = make_target(Point { x: 0.5, y: 0.5 });

    let mut dolly = base(&target, &[], &[]);
    dolly.requested = RequestedMove::Motion(MotionKind::PushIn);
    dolly.zoom = 2.0;
    dolly.declared_zoom = ZoomKind::Dolly;
    dolly.dolly_capable = true;
    dolly.depth_layers = 3;
    assert_eq!(candidates(&plan(&dolly))[0].zoom, Some(ZoomKind::Dolly));

    let mut optical = base(&target, &[], &[]);
    optical.requested = RequestedMove::Motion(MotionKind::PushIn);
    optical.zoom = 2.0;
    optical.declared_zoom = ZoomKind::Optical;
    optical.optical_capable = true;
    assert_eq!(candidates(&plan(&optical))[0].zoom, Some(ZoomKind::Optical));

    // Claimed optical without the capability downgrades to digital.
    optical.optical_capable = false;
    assert_eq!(candidates(&plan(&optical))[0].zoom, Some(ZoomKind::Digital));
}

// spectra-scenario: camera-candidates / Source motion and added camera motion are separate
#[test]
fn pull_out_never_exceeds_the_fitted_picture() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.requested = RequestedMove::Motion(MotionKind::PullOut);
    request.zoom = 0.5;
    request.current_viewport = rect(480.0, 270.0, 1440.0, 810.0);
    let planned = plan(&request);
    let first = &candidates(&planned)[0];
    assert_eq!(first.kind, MotionKind::PullOut);
    assert_eq!(first.viewport, full());
    assert_eq!(first.zoom, Some(ZoomKind::Digital));
}

#[test]
fn two_depth_layers_are_enough_for_a_dolly() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    for (layers, expected) in [(2, ZoomKind::Dolly), (1, ZoomKind::Digital)] {
        let mut request = base(&target, &[], &[]);
        request.requested = RequestedMove::Motion(MotionKind::PushIn);
        request.declared_zoom = ZoomKind::Dolly;
        request.dolly_capable = true;
        request.depth_layers = layers;
        request.zoom = 1.5;
        assert_eq!(
            candidates(&plan(&request))[0].zoom,
            Some(expected),
            "layers {layers}"
        );
    }
}

#[test]
fn an_orbit_with_enough_layers_is_reported_as_a_pan() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.current_viewport = rect(400.0, 300.0, 1200.0, 750.0);
    request.requested = RequestedMove::Orbit;
    request.depth_layers = 3;
    request.required_layers = 2;
    request.pan = Displacement { dx: 12.0, dy: -4.0 };
    let first = candidates(&plan(&request))[0];
    assert_eq!(first.kind, MotionKind::Pan);
    assert_eq!(first.zoom, None);
    assert_eq!(first.camera_displacement, request.pan);
    assert_eq!(first.viewport, rect(412.0, 296.0, 1212.0, 746.0));
}

#[test]
fn a_static_alternative_returns_from_the_current_viewport() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.current_viewport = rect(400.0, 300.0, 1200.0, 750.0);
    request.requested = RequestedMove::Motion(MotionKind::Pan);
    request.pan = Displacement { dx: 10.0, dy: 0.0 };
    let planned = plan(&request);
    let list = candidates(&planned);
    let fixed = list[1];
    assert_eq!(fixed.kind, MotionKind::Return);
    assert_eq!(fixed.viewport, request.fitted);
    assert_eq!(
        fixed.camera_displacement,
        Displacement {
            dx: 160.0,
            dy: 15.0
        },
        "returning to the fitted picture is a displacement, not zero"
    );
}

#[test]
fn a_safe_fallback_stays_locked_at_the_fitted_viewport() {
    let target = make_target(Point { x: 0.5, y: 0.5 });
    let mut request = base(&target, &[], &[]);
    request.current_viewport = rect(400.0, 300.0, 1200.0, 750.0);
    request.target = TargetInput::Ambiguous;
    request.safe = Some(SafeComposition { approved: true });
    match plan(&request) {
        Plan::SafeComposition { candidate, .. } => {
            assert_eq!(candidate.viewport, request.fitted);
            assert_eq!(
                candidate.camera_displacement,
                Displacement { dx: 0.0, dy: 0.0 },
                "a locked safe composition does not move the camera"
            );
        }
        other => panic!("expected safe composition, got {other:?}"),
    }
}
