use self::evidence::stream;
use super::*;
use crate::modules::{
    Binding, CompositeItem, Definition, DimSource, Limits, Node, OutputDecl, OutputType, Placement,
    SurfaceDecl, Unit, default_values,
};

mod decimal;
mod envelope;
mod evidence;
mod exact;
mod graph;
mod moment;
mod phase;
mod sampling;
mod values;
mod wire;

fn wt(num: i128, den: i128) -> WideTime {
    WideTime::new(num, den).unwrap()
}

fn ratio(num: i128, den: i128) -> Ratio128 {
    Ratio128::new(num, den).unwrap()
}

// spectra-scenario: composition-evaluation / Decimal addition and repeated transport
// spectra-scenario: composition-evaluation / Constant and curve semantics are distinct
#[test]
fn wide_time_canonical_codec_and_checked_ops() {
    // Canonical reduction, zero fixed form, sign on numerator.
    assert_eq!(wt(2, 4), wt(1, 2));
    assert_eq!(wt(0, 7), wt(0, 1));
    assert_eq!(wt(-1, -2), wt(1, 2));
    assert_eq!(
        serde_json::to_string(&WireTime(wt(100000000000000000000i128, 1))).unwrap(),
        r#"{"num":"100000000000000000000","den":"1"}"#
    );
    // Non-canonical input strings refuse, never repaired.
    for (num, den) in [
        ("01", "2"),
        ("1", "02"),
        ("+1", "2"),
        ("-0", "1"),
        ("1", "0"),
        ("1", "-2"),
        (" 1", "2"),
        ("1", "2 "),
        ("1.5", "2"),
        ("1e3", "2"),
    ] {
        assert!(
            WideTime::from_canonical(num, den).is_err(),
            "{num}/{den} must refuse"
        );
    }
    assert_eq!(WideTime::from_canonical("3", "10").unwrap(), wt(3, 10));
    assert_eq!(WideTime::from_canonical("-7", "3").unwrap(), wt(-7, 3));
    // 0.1 + 0.2 in exact rationals is 3/10, not the binary64 sum.
    let sum = wt(1, 10).checked_add(wt(2, 10)).unwrap();
    assert_eq!(sum, wt(3, 10));
    assert_eq!(format!("{:?}", 0.1f64 + 0.2f64), "0.30000000000000004");
    // Compare beyond i64, and checked overflow is a diagnostic, not a wrap.
    let big = WideTime::from_canonical("170141183460469231731687303715884105727", "1").unwrap();
    assert!(big > wt(i64::MAX as i128, 1));
    assert!(
        big.checked_add(wt(1, 1)).is_err(),
        "overflow past 2^127-1 must refuse"
    );
    assert!(wt(1, 2).checked_div(wt(0, 1)).is_err());
    assert_eq!(wt(2, 3).checked_mul_ratio(ratio(3, 4)).unwrap(), wt(1, 2));
    // Rational rate 1 at span 1/240 keeps exact duration 1/240 (no decimal trip).
    let clock = Clock::rate(Interval::new(wt(0, 1), wt(1, 240)).unwrap(), ratio(1, 1)).unwrap();
    assert_eq!(clock.duration(), wt(1, 240));
    // Dec128 comes only from the shortest decimal of a finite f64.
    assert_eq!(WideTime::from_f64_dec(0.1).unwrap(), wt(1, 10));
    assert_eq!(WideTime::from_f64_dec(-0.0).unwrap(), wt(0, 1));
    assert!(WideTime::from_f64_dec(f64::NAN).is_err());
    assert!(WideTime::from_f64_dec(f64::INFINITY).is_err());
    // RN conversion: 1/10 rounds to the canonical binary64 nearest 0.1.
    assert_eq!(wt(1, 10).to_f64_rn().unwrap().to_bits(), 0.1f64.to_bits());
    assert_eq!(
        wt(1, 3).to_f64_rn().unwrap().to_bits(),
        (1.0f64 / 3.0).to_bits()
    );
    assert_eq!(wt(3, 10).to_f64_rn().unwrap().to_bits(), 0.3f64.to_bits());
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn constant_and_curve_clocks() {
    // Content [0,8) at constant 2x: duration 4, content 2 at output 1, end excluded.
    let span = Interval::new(wt(0, 1), wt(8, 1)).unwrap();
    let c2 = Clock::rate(span, ratio(2, 1)).unwrap();
    assert_eq!(c2.duration(), wt(4, 1));
    assert_eq!(c2.forward(wt(1, 1)).unwrap(), wt(2, 1));
    assert_eq!(c2.inverse(wt(2, 1)).unwrap(), wt(1, 1));
    assert_eq!(
        c2.sample(wt(4, 1)),
        Ok(None),
        "exclusive end is not a sample"
    );
    assert!(
        Clock::rate(span, ratio(1, 32)).is_err(),
        "rate below 1/16 refuses"
    );
    assert!(
        Clock::rate(span, ratio(17, 1)).is_err(),
        "rate above 16 refuses"
    );

    // v(x)=1+6x^2-4x^3: endpoint speeds 1 and 3, zero slopes, mean 2.
    let cc = Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 3.0)], Some(&[0.0, 0.0])).unwrap();
    assert_eq!(cc.duration(), wt(4, 1), "duration via Dec128(RN(8)/mean=4)");
    let at2 = cc.forward(wt(2, 1)).unwrap();
    // output-second-2 maps to content-second-2.75 exactly under the pinned ops:
    // consumed(0.5)=0.6875, offset = 4*0.6875 = 2.75, Dec128(2.75)=11/4.
    assert_eq!(at2, wt(11, 4));
    let back = cc.inverse(at2).unwrap();
    assert!(
        (back.to_f64_rn().unwrap() - 2.0).abs() < 1e-9,
        "inverse recovers 2, got {back:?}"
    );

    // Strict normalization at the authoring boundary: curves the engine
    // would tidy (anchored endpoints, clamped speeds, monotone-held
    // slopes) refuse, never silently repaired.
    assert!(
        Clock::curve_strict(span, &[(0.5, 1.0)], None).is_err(),
        "single interior point refuses"
    );
    assert!(
        Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 99.0)], None).is_err(),
        "speed past 16 refuses"
    );
    assert!(
        Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 3.0)], Some(&[40.0, 40.0])).is_err(),
        "slopes the engine would hold back refuse"
    );
    assert!(
        Clock::curve_strict(span, &[(0.0, 1.0), (0.0, 2.0), (1.0, 3.0)], None).is_err(),
        "duplicate x refuses"
    );
    assert!(Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 3.0)], Some(&[0.0, 0.0])).is_ok());
}

impl Clock {
    /// The time alone, `u` after its start.
    fn sample(&self, u: WideTime) -> Result<Option<WideTime>, VisualError> {
        let made = self.sample_from(WideTime::ZERO, Moment::exact(u))?;
        Ok(made.map(|made| made.at.time))
    }
}

/// What `child` is at in its content, started at `start` in that of `parent`.
fn nested(
    parent: &Clock,
    start: WideTime,
    child: &Clock,
    at: WideTime,
) -> Result<Option<WideTime>, VisualError> {
    let Some(content) = parent.sample_from(WideTime::ZERO, Moment::exact(at))? else {
        return Ok(None);
    };
    let found = child.sample_from(start, content.at)?;
    Ok(found.map(|found| found.at.time))
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn nested_clock_order_and_inverse() {
    // Parent 2x over [0,16); child starts at parent content 2, speed 0.5 over [0,8?) content offset.
    let parent = Clock::rate(Interval::new(wt(0, 1), wt(16, 1)).unwrap(), ratio(2, 1)).unwrap();
    let child = Clock::rate(Interval::new(wt(0, 1), wt(8, 1)).unwrap(), ratio(1, 2)).unwrap();
    let sampled = |at| nested(&parent, wt(2, 1), &child, at);
    // Root output 3 -> parent content 6 -> child local 4 -> child content 2.
    assert_eq!(sampled(wt(3, 1)), Ok(Some(wt(2, 1))));
    let calls = [(wt(0, 1), &parent), (wt(2, 1), &child)];
    let back = inverse_through(&calls, Moment::exact(wt(2, 1))).unwrap();
    assert_eq!(back.time, wt(3, 1));
    // Just before child start (parent content 1.5 via output 3/4) is inactive for child.
    assert_eq!(sampled(wt(3, 4)), Ok(None));
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn duration_scale_preserves_span_and_wide_compare() {
    // Prior: rate 2 over [0,8], duration 4. Scale target duration 2:
    // forward(u) = prior((u/2)*4) = prior(2u); u=1 -> content 2*2=4.
    let prior = Clock::rate(Interval::new(wt(0, 1), wt(8, 1)).unwrap(), ratio(2, 1)).unwrap();
    let scaled = Clock::scale(prior, wt(2, 1)).unwrap();
    assert_eq!(scaled.span(), Interval::new(wt(0, 1), wt(8, 1)).unwrap());
    assert_eq!(scaled.duration(), wt(2, 1));
    assert_eq!(scaled.forward(wt(1, 1)).unwrap(), wt(4, 1));
    assert_eq!(scaled.inverse(wt(4, 1)).unwrap(), wt(1, 1));
    assert!(
        Clock::scale(
            Clock::rate(Interval::new(wt(0, 1), wt(1, 1)).unwrap(), ratio(1, 1)).unwrap(),
            wt(0, 1)
        )
        .is_err()
    );
    // Overflow-safe wide compare near the 2^127 boundary (no cross products).
    let hi = WideTime::from_canonical(
        "170141183460469231731687303715884105727",
        "170141183460469231731687303715884105726",
    )
    .unwrap();
    assert!(hi > wt(1, 1) && hi < wt(2, 1));
    let lo = WideTime::from_canonical(
        "170141183460469231731687303715884105726",
        "170141183460469231731687303715884105727",
    )
    .unwrap();
    assert!(lo < wt(1, 1));
    assert_eq!(hi.cmp(&hi), std::cmp::Ordering::Equal);
}

// spectra-scenario: composition-evaluation / Shared explicit sample context
#[test]
fn native_pts_and_slow_motion_sampling() {
    // 0, 0.04, 0.1 and 0.15 s; the last one lasts until 0.2.
    let evidence = |ticks: &[i64], last| PresentationEvidence::new(stream(100, ticks, &[last]));
    let shown = evidence(&[0, 4, 10, 15], 5).unwrap();
    for (q, want) in [
        (wt(39, 1000), 0usize),
        (wt(1, 25), 1),
        (wt(99, 1000), 1),
        (wt(1, 10), 2),
    ] {
        assert_eq!(shown.select(q).unwrap(), want);
    }
    assert!(
        shown.select(wt(1, 5)).is_err(),
        "terminal end is outside coverage"
    );
    assert!(shown.select(wt(-1, 100)).is_err());
    // Duplicate PTS is ambiguous and refuses.
    assert!(evidence(&[0, 4, 4], 16).is_err());

    // 24fps content at 0.5x into 30fps output: repeated source ids, no interpolation.
    // Content span [0,1) at rate 1/2 -> duration 2; output sample n = n/30.
    let clock = Clock::rate(Interval::new(wt(0, 1), wt(1, 1)).unwrap(), ratio(1, 2)).unwrap();
    let ticks: Vec<i64> = (0..24).collect();
    let source = PresentationEvidence::new(stream(24, &ticks, &[1])).unwrap();
    let mut last: Option<usize> = None;
    let mut repeats = 0usize;
    for n in 0..12u64 {
        let out = output_instant(wt(0, 1), ratio(30, 1), n).unwrap();
        let content = clock.forward(out).unwrap();
        let id = source.select(content).unwrap();
        if Some(id) == last {
            repeats += 1;
        }
        last = Some(id);
    }
    assert!(repeats > 0, "0.5x into 30fps must repeat frames");
    assert_eq!(
        last,
        Some(4),
        "sample 11 -> content 11/60 -> frame floor(11/60*24)=4"
    );
}

// spectra-scenario: composition-evaluation / Contained module-main envelope policy
#[test]
fn contained_envelope_floors_short_requests_and_refuses_bad_ones() {
    // A 1/120 request in a 1/16 parent: floored to 1/60, inside the parent.
    let parent = Interval::new(wt(0, 1), wt(1, 16)).unwrap();
    let env = contained_envelope(parent, wt(0, 1), wt(1, 120)).unwrap();
    assert_eq!(env.duration, wt(1, 60));
    assert!((env.start >= wt(0, 1)) && (env.start.checked_add(env.duration).unwrap() <= wt(1, 16)));
    // Zero-width request expands by floor; reversed request and zero parent refuse.
    let z = contained_envelope(parent, wt(1, 32), wt(1, 32)).unwrap();
    assert_eq!(z.duration, wt(1, 60));
    assert!(z.floor_applied);
    assert!(contained_envelope(parent, wt(1, 2), wt(1, 4)).is_err());
    assert!(
        Interval::new(wt(1, 1), wt(1, 1)).is_err(),
        "zero parent interval refuses at construction"
    );
}

// spectra-scenario: module-authoring / Bounded visual work and draining cancellation
#[test]
fn admission_charges_until_release_and_cancel_drains() {
    let mut pool = PermitPool::new(1);
    let permit = pool.acquire().unwrap();
    assert!(pool.acquire().is_none());
    pool.cancel(permit);
    assert!(
        pool.acquire().is_none(),
        "cancelled work still holds its permit while draining"
    );
    pool.release(permit);
    assert!(
        pool.acquire().is_some(),
        "permit frees only on actual completion"
    );

    let mut disk = DiskQuota::new(100);
    disk.charge(60).unwrap();
    assert!(disk.charge(41).is_err(), "over quota refuses new work");
    disk.charge(40).unwrap();
    // Expired-but-not-deleted bytes stay charged until cleanup succeeds.
    assert_eq!(disk.charged(), 100);
    disk.release(60);
    assert_eq!(disk.charged(), 40);
}

// spectra-scenario: composition-evaluation / Immutable resources and non-aliasing caches
#[test]
fn cache_identity_covers_context_not_definition_only() {
    let mut b1 = std::collections::BTreeMap::new();
    b1.insert("w".to_owned(), "100".to_owned());
    b1.insert("c".to_owned(), "red".to_owned());
    let mut b2 = std::collections::BTreeMap::new();
    b2.insert("c".to_owned(), "red".to_owned());
    b2.insert("w".to_owned(), "100".to_owned());
    let base = || {
        CacheKey::composition(
            "digestA",
            &["call1"],
            &b1,
            "clockA",
            "1/30",
            7,
            100,
            100,
            PROFILE_V3,
        )
    };
    let k1 = base();
    let mut k2 = CacheKey::composition(
        "digestA",
        &["call1"],
        &b2,
        "clockA",
        "1/30",
        7,
        100,
        100,
        PROFILE_V3,
    );
    assert_eq!(
        k1.fingerprint(),
        k2.fingerprint(),
        "binding insertion order must not matter"
    );
    k2.seed = 8;
    assert_ne!(
        k1.fingerprint(),
        k2.fingerprint(),
        "seed is part of identity"
    );
    let mut k3 = base();
    k3.sample = "2/30".to_owned();
    assert_ne!(
        k1.fingerprint(),
        k3.fingerprint(),
        "sample is part of identity"
    );
    let video = CacheKey::decoded_frame("blobA", 3, "1/25");
    assert_ne!(
        k1.fingerprint(),
        video.fingerprint(),
        "composition pixels are not keyed by video frame alone"
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn curve_incoming_ease_and_repeat_qualification() {
    // Spec example: destination key's bezier(0,0,1,0) governs the segment;
    // phase .5 -> 1, not 4 (preceding key's linear ease).
    let keys = vec![
        CurveKey {
            at: 0.0,
            value: 0.0,
            ease: Ease::Linear,
        },
        CurveKey {
            at: 1.0,
            value: 8.0,
            ease: Ease::Bezier {
                x1: 0.0,
                y1: 0.0,
                x2: 1.0,
                y2: 0.0,
            },
        },
    ];
    let v = curve_value(&keys, 0.5).unwrap();
    assert!(
        (v - 1.0).abs() < 1e-9,
        "incoming-key easing gives 1, got {v}"
    );
    // Outside the key range the endpoint holds (no extrapolation).
    assert_eq!(curve_value(&keys, -0.5).unwrap(), 0.0);
    assert_eq!(curve_value(&keys, 1.5).unwrap(), 8.0);
    // Duplicate keys refuse.
    let dup = vec![
        CurveKey {
            at: 0.5,
            value: 0.0,
            ease: Ease::Linear,
        },
        CurveKey {
            at: 0.5,
            value: 1.0,
            ease: Ease::Linear,
        },
    ];
    assert!(curve_value(&dup, 0.5).is_err());
    // Repeat occurrences are index-qualified in declared order, bounded.
    assert_eq!(
        graph::repeated("body", 3).unwrap(),
        vec!["body/0", "body/1", "body/2"]
    );
    assert!(graph::repeated("body", 100_000).is_err());
    // Visibility is half-open.
    assert!(visible_in_window(wt(1, 10), wt(1, 10), wt(1, 5)));
    assert!(!visible_in_window(wt(1, 5), wt(1, 10), wt(1, 5)));
}

// spectra-scenario: composition-evaluation / Group opacity oracle
// spectra-scenario: composition-evaluation / Root extent and Color interpretation
#[test]
fn group_opacity_oracle_and_color_oracle_and_no_fit() {
    let mut img = WorkingImage::new(4, 2);
    img.fill_rect_premultiplied(0, 0, 3, 2, [1.0, 0.0, 0.0, 1.0]);
    img.fill_rect_premultiplied(1, 0, 3, 2, [0.0, 0.0, 1.0, 1.0]);
    img.apply_group_opacity(0.5);
    let w = img.working();
    assert!((w[0][3] - 0.5).abs() < 1e-6, "non-overlap alpha .5");
    assert!(
        (w[1][3] - 0.5).abs() < 1e-6,
        "overlap alpha .5 not .75, got {}",
        w[1][3]
    );
    assert!((w[2][3] - 0.5).abs() < 1e-6);
    // sRGB Color(.5) leaf enters working once as linear, resolves back near 128.
    let lin = srgb_to_linear(0.5) as f32;
    let mut one = WorkingImage::new(1, 1);
    one.set_working(0, 0, [lin, lin, lin, 1.0f32]);
    assert_eq!(one.resolve_srgb()[0], [128, 128, 128, 255]);
    // A working-linear 0.5 encodes as 188 (not treated as sRGB .5).
    one.set_working(0, 0, [0.5f32, 0.5, 0.5, 1.0]);
    assert_eq!(one.resolve_srgb()[0][0], 188);
    // No implicit fit: 100x100 child at x=80 in 200x200 parent keeps extent 100.
    let p = Placement {
        position_x: 80.0,
        position_y: 0.0,
        pivot_x: 0.0,
        pivot_y: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
    };
    let bb = placed_bbox(100.0, 100.0, &p).unwrap();
    assert!((bb.max_x - bb.min_x - 100.0).abs() < 1e-9);
    assert!((bb.min_x - 80.0).abs() < 1e-9);
    let clipped = clip_bbox(bb, 200.0, 200.0).unwrap();
    assert!(
        (clipped.max_x - clipped.min_x - 100.0).abs() < 1e-9,
        "still fully inside, unscaled"
    );
    // Zero scale is empty coverage, not a division by zero; non-finite refuses.
    let zp = Placement { scale: 0.0, ..p };
    assert!(placed_bbox(100.0, 100.0, &zp).unwrap().is_empty());
    let np = Placement {
        position_x: f64::NAN,
        ..p
    };
    assert!(placed_bbox(100.0, 100.0, &np).is_err());
    // Rotation 90deg y-down clockwise: (1,0) -> (0,1).
    let m = affine_from_placement(&Placement {
        position_x: 0.0,
        position_y: 0.0,
        pivot_x: 0.0,
        pivot_y: 0.0,
        scale: 1.0,
        rotation_deg: 90.0,
    })
    .unwrap();
    let (x, y) = m.apply(1.0, 0.0);
    assert!(x.abs() < 1e-9 && (y - 1.0).abs() < 1e-9, "got ({x},{y})");
}

// spectra-scenario: composition-evaluation / Affine or profile unsupported
#[test]
fn a_quarter_turn_has_no_rounding_left_in_it() {
    let turned = |rotation_deg: f64| {
        let placement = Placement {
            position_x: 30.0,
            position_y: 7.0,
            pivot_x: 4.0,
            pivot_y: 9.0,
            scale: 2.0,
            rotation_deg,
        };
        affine_from_placement(&placement).unwrap().apply(5.0, 6.0)
    };
    // 1 right of the pivot and 3 above it, doubled, about 34, 16.
    for (degrees, x, y) in [
        (0.0, 36.0, 10.0),
        (90.0, 40.0, 18.0),
        (180.0, 32.0, 22.0),
        (270.0, 28.0, 14.0),
    ] {
        for whole in [-720.0, -360.0, 0.0, 360.0] {
            assert_eq!(turned(degrees + whole), (x, y), "{degrees} {whole}");
        }
    }
}

// spectra-scenario: composition-evaluation / Root extent and Color interpretation
#[test]
fn a_pixel_whose_alpha_rounds_to_nothing_keeps_no_colour() {
    let mut image = WorkingImage::new(2, 1);
    image.set_working(0, 0, [0.0019, 0.0, 0.0019, 0.0019]);
    image.set_working(1, 0, [0.002, 0.0, 0.002, 0.002]);
    assert_eq!(image.resolve_srgb(), [[0; 4], [255, 0, 255, 1]]);
}

// Helper builders for IR resolution tests (Tile -> Pair -> third layer).
fn tile_def() -> Definition {
    Definition {
        schema_version: 1,
        parameters: vec![crate::modules::Parameter {
            id: "w".into(),
            ty: crate::modules::ParameterType::SurfaceDimension {
                min: 1.0,
                max: 4096.0,
            },
            default: crate::modules::ParamValue::Scalar {
                value: 100.0,
                unit: Unit::Px,
            },
        }],
        surfaces: vec![SurfaceDecl {
            id: "tile".into(),
            width: DimSource::Parameter {
                parameter_id: "w".into(),
            },
            height: DimSource::Literal { value: 100.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "surf".into(),
                version: 1,
                surface_id: "tile".into(),
            },
            Node::ShapeRectangle {
                id: "rect".into(),
                version: 1,
                surface_id: "tile".into(),
                inputs: [
                    (
                        "surface".into(),
                        Binding::NodeOutput {
                            node: "surf".into(),
                            port: "value".into(),
                        },
                    ),
                    (
                        "x".into(),
                        Binding::LiteralScalar {
                            value: 0.0,
                            unit: Unit::Px,
                        },
                    ),
                    (
                        "y".into(),
                        Binding::LiteralScalar {
                            value: 0.0,
                            unit: Unit::Px,
                        },
                    ),
                    (
                        "width".into(),
                        Binding::ParameterRef {
                            parameter_id: "w".into(),
                        },
                    ),
                    (
                        "height".into(),
                        Binding::LiteralScalar {
                            value: 100.0,
                            unit: Unit::Px,
                        },
                    ),
                    (
                        "fill".into(),
                        Binding::LiteralColor {
                            rgba: [1.0, 0.0, 0.0, 1.0],
                        },
                    ),
                ]
                .into_iter()
                .collect(),
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "rect".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "tile".into(),
            },
        }],
        resources: vec![],
    }
}

fn call_node(id: &str, digest: &str, w: f64) -> Node {
    Node::CompoundCall {
        id: id.into(),
        version: 1,
        definition_digest: digest.into(),
        bindings: [(
            "w".to_owned(),
            Binding::LiteralScalar {
                value: w,
                unit: Unit::Px,
            },
        )]
        .into_iter()
        .collect(),
    }
}

/// Calls Tile twice with different widths and lays both on "stage"; one
/// more node is connected to nothing.
fn pair_def(tile_digest: &str) -> Definition {
    Definition {
        schema_version: 1,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: "stage".into(),
            width: DimSource::Literal { value: 400.0 },
            height: DimSource::Literal { value: 100.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "ssurf".into(),
                version: 1,
                surface_id: "stage".into(),
            },
            call_node("callA", tile_digest, 120.0),
            call_node("callB", tile_digest, 60.0),
            Node::CompositeOrdered {
                id: "comp".into(),
                version: 1,
                surface_id: "stage".into(),
                surface: Binding::NodeOutput {
                    node: "ssurf".into(),
                    port: "value".into(),
                },
                items: vec![
                    CompositeItem {
                        picture: Binding::NodeOutput {
                            node: "callA".into(),
                            port: "pic".into(),
                        },
                        placement: Placement {
                            position_x: 0.0,
                            position_y: 0.0,
                            pivot_x: 0.0,
                            pivot_y: 0.0,
                            scale: 1.0,
                            rotation_deg: 0.0,
                        },
                    },
                    CompositeItem {
                        picture: Binding::NodeOutput {
                            node: "callB".into(),
                            port: "pic".into(),
                        },
                        placement: Placement {
                            position_x: 120.0,
                            position_y: 0.0,
                            pivot_x: 0.0,
                            pivot_y: 0.0,
                            scale: 1.0,
                            rotation_deg: 0.0,
                        },
                    },
                ],
            },
            // Disconnected node: still validated and still in the IR source map.
            Node::LiteralScalar {
                id: "orphan".into(),
                version: 1,
                value: 3.0,
                unit: Unit::Unitless,
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "comp".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "stage".into(),
            },
        }],
        resources: vec![],
    }
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn runtime_nested_ir_distinct_bindings_and_source_map() {
    let tile = tile_def();
    let tile_digest = tile.digest();
    // Pair calls Tile twice with different widths, composites each onto "stage".
    let pair = pair_def(&tile_digest);
    let mut resolver = std::collections::BTreeMap::new();
    resolver.insert(tile_digest.clone(), tile.clone());
    let limits = Limits::default();
    assert!(crate::modules::validate_definition(&pair, &resolver, &limits).is_ok());
    // Third layer: root calls Pair once.
    let pair_digest = pair.digest();
    let root = Definition {
        schema_version: 1,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: "stage".into(),
            width: DimSource::Literal { value: 400.0 },
            height: DimSource::Literal { value: 100.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "rsurf".into(),
                version: 1,
                surface_id: "stage".into(),
            },
            call_node("callPair", &pair_digest, 0.0),
            Node::CompositeOrdered {
                id: "rcomp".into(),
                version: 1,
                surface_id: "stage".into(),
                surface: Binding::NodeOutput {
                    node: "rsurf".into(),
                    port: "value".into(),
                },
                items: vec![CompositeItem {
                    picture: Binding::NodeOutput {
                        node: "callPair".into(),
                        port: "pic".into(),
                    },
                    placement: Placement {
                        position_x: 0.0,
                        position_y: 0.0,
                        pivot_x: 0.0,
                        pivot_y: 0.0,
                        scale: 1.0,
                        rotation_deg: 0.0,
                    },
                }],
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "rcomp".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "stage".into(),
            },
        }],
        resources: vec![],
    };
    // Pair has no parameters, so call_node's "w" binding is invalid there; fix by empty bindings.
    let mut root = root;
    if let Node::CompoundCall { bindings, .. } = &mut root.nodes[1] {
        bindings.clear();
    }
    let mut resolver2 = resolver.clone();
    resolver2.insert(pair_digest.clone(), pair.clone());
    let ir = resolve_ir(&root, &resolver2, &limits).unwrap();
    // Two Tile occurrences with distinct effective widths and qualified paths.
    let widths: Vec<f64> = ir
        .occurrences
        .iter()
        .filter(|o| o.kind == "shape.rectangle")
        .map(|o| fixed(&ir, &o.identity, "width").unwrap())
        .collect();
    assert_eq!(widths.len(), 2);
    assert!(
        widths.contains(&120.0) && widths.contains(&60.0),
        "distinct bindings stay distinct: {widths:?}"
    );
    let paths: Vec<String> = ir
        .occurrences
        .iter()
        .filter(|o| o.kind == "shape.rectangle")
        .map(|o| o.path.join("/"))
        .collect();
    assert!(paths[0] != paths[1]);
    assert!(
        paths
            .iter()
            .all(|p| p.contains("callPair") && (p.contains("callA") || p.contains("callB"))),
        "{paths:?}"
    );
    // Qualified surfaces from the two calls differ by path, hence no aliasing.
    assert!(ir.surfaces.keys().filter(|k| k.ends_with("/tile")).count() >= 2);
    // Disconnected node is present in the source map.
    assert!(ir.source_map.iter().any(|s| s.node_id == "orphan"));
    // Unsupported: a call whose digest is absent from the resolver refuses whole.
    let mut broken = std::collections::BTreeMap::new();
    broken.insert(pair_digest.clone(), pair.clone());
    assert!(
        resolve_ir(&root, &broken, &limits).is_err(),
        "missing Tile definition must refuse"
    );
}

// spectra-scenario: composition-evaluation / Complete linked transport handoff
#[test]
fn linked_transport_h0_and_record_reconstruction() {
    // Before main: identity over content [0,8]. After main: rate 2 over [0,4] (same content).
    let before = AffineOperand::new(
        Interval::new(wt(0, 1), wt(8, 1)).unwrap(),
        wt(0, 1),
        ratio(1, 1),
    )
    .unwrap();
    let after = AffineOperand::new(
        Interval::new(wt(0, 1), wt(4, 1)).unwrap(),
        wt(0, 1),
        ratio(2, 1),
    )
    .unwrap();
    // H0(2) = A^-1(0 + ((2-0)/8)*(8-0)) = A^-1(2) = 1.
    assert_eq!(transport_h0(&before, &after, wt(2, 1)).unwrap(), wt(1, 1));
    let tr = Transport::new(
        before,
        after,
        Interval::new(wt(2, 1), wt(6, 1)).unwrap(),
        Interval::new(wt(0, 1), wt(4, 1)).unwrap(),
    )
    .unwrap();
    assert_eq!(tr.forward(wt(2, 1)).unwrap(), wt(1, 1));
    assert_eq!(tr.forward(wt(6, 1)).unwrap(), wt(3, 1));
    assert_eq!(tr.inverse(wt(1, 1)).unwrap(), wt(2, 1));
    assert_eq!(tr.inverse(wt(3, 1)).unwrap(), wt(6, 1));
    // Reconstructible record: a forged claimed duration refuses validation.
    let parent = Interval::new(wt(0, 1), wt(1, 16)).unwrap();
    let good = EnvelopeRecord::new(parent, wt(0, 1), wt(1, 120)).unwrap();
    assert!(good.validate().is_ok());
    let mut forged = good;
    forged.claimed_duration = wt(1, 120);
    assert!(
        forged.validate().is_err(),
        "caller-supplied flags/duration never legitimize a forged window"
    );
}

// spectra-scenario: composition-evaluation / Text box overflow modes
#[test]
fn text_box_overflow_modes() {
    // Pre-measured lines (leaf adapter output): two 10px lines in a 15px box overflow vertically for wrap.
    let lines = vec![
        LineMeasure {
            width: 90.0,
            height: 10.0,
        },
        LineMeasure {
            width: 90.0,
            height: 10.0,
        },
    ];
    assert_eq!(
        layout_text(&lines, 100.0, 15.0, OverflowMode::Wrap)
            .unwrap_err()
            .code(),
        "layoutOverflow"
    );
    assert!(layout_text(&lines, 100.0, 15.0, OverflowMode::Clip).is_ok());
    assert!(layout_text(&lines, 100.0, 25.0, OverflowMode::Error).is_ok());
    assert!(layout_text(&lines, 100.0, 15.0, OverflowMode::Error).is_err());
    let long = vec![LineMeasure {
        width: 150.0,
        height: 10.0,
    }];
    assert!(
        layout_text(&long, 100.0, 50.0, OverflowMode::Error).is_err(),
        "horizontal overflow refuses in error mode"
    );
    assert!(
        layout_text(&long, 100.0, 50.0, OverflowMode::Clip).is_ok(),
        "clip keeps hard breaks, clips to box"
    );
    assert!(
        layout_text(&lines, 0.0, 15.0, OverflowMode::Clip).is_err(),
        "non-positive box refuses"
    );
}

// spectra-scenario: module-authoring / Thin runtime discovery and sanitized diagnostics
#[test]
fn discovery_distinguishes_profiles_without_claiming_renderer() {
    let caps = visual_capabilities();
    assert!(
        !caps.pure_time_v3_evaluator,
        "the evaluator has no records or core media trace yet"
    );
    assert!(
        !caps.full_renderer,
        "no GPU/host renderer in concat-project slice"
    );
    assert!(!caps.project_instances);
    assert!(!caps.executor);
    let doc = discovery_json();
    assert!(doc.contains("sdr-rgba-module-time-v3"));
    assert!(doc.len() < 36_000);
    // Exact output extent must equal root surface: mismatched extent refuses.
    assert!(check_exact_extent(100, 100, 200, 100).is_err());
    assert!(check_exact_extent(200, 100, 200, 100).is_ok());
}

fn px(value: f64) -> Binding {
    Binding::LiteralScalar {
        value,
        unit: Unit::Px,
    }
}

fn output_of(node: &str, port: &str) -> Binding {
    Binding::NodeOutput {
        node: node.into(),
        port: port.into(),
    }
}

/// A definition that forwards its one positive px parameter `parameter`
/// (default 100) through `node` as the scalar output `output`.
fn forwarding_def(parameter: &str, node: Node, port: &str, output: &str) -> Definition {
    Definition {
        schema_version: 1,
        parameters: vec![crate::modules::Parameter {
            id: parameter.into(),
            ty: crate::modules::ParameterType::Scalar {
                unit: Unit::Px,
                integer_only: false,
                min: Some(1.0),
                max: Some(4096.0),
            },
            default: crate::modules::ParamValue::Scalar {
                value: 100.0,
                unit: Unit::Px,
            },
        }],
        surfaces: vec![],
        outputs: vec![OutputDecl {
            id: output.into(),
            node: node.id().into(),
            port: port.into(),
            ty: OutputType::Scalar { unit: Unit::Px },
        }],
        nodes: vec![node],
        resources: vec![],
    }
}

fn call_with(id: &str, digest: &str, bindings: &[(&str, Binding)]) -> Node {
    Node::CompoundCall {
        id: id.into(),
        version: 1,
        definition_digest: digest.into(),
        bindings: bindings
            .iter()
            .map(|(key, binding)| ((*key).to_owned(), binding.clone()))
            .collect(),
    }
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn scalar_through_compound_outputs_keeps_its_value() {
    let limits = Limits::default();
    // Outer binds q; Mid forwards q into Inner's p; Inner outputs p. The
    // output id is free text, so one spelled like a node's own `value`
    // port must resolve exactly like any other.
    let resolved = ["v", "value"].map(|output| {
        let inner = forwarding_def(
            "p",
            Node::ParameterRef {
                id: "pref".into(),
                version: 1,
                parameter_id: "p".into(),
            },
            "value",
            output,
        );
        let forward_q = [(
            "p",
            Binding::ParameterRef {
                parameter_id: "q".into(),
            },
        )];
        let call_inner = call_with("call", &inner.digest(), &forward_q);
        let mid = forwarding_def("q", call_inner, output, output);
        let mut outer = tile_def();
        outer
            .nodes
            .push(call_with("wide", &mid.digest(), &[("q", px(50.0))]));
        outer
            .nodes
            .push(call_with("shift", &mid.digest(), &[("q", px(7.0))]));
        outer.nodes.push(call_with("plain", &mid.digest(), &[]));
        if let Node::ShapeRectangle { inputs, .. } = &mut outer.nodes[1] {
            inputs.insert("width".into(), output_of("wide", output));
            inputs.insert("x".into(), output_of("shift", output));
            inputs.insert("y".into(), output_of("plain", output));
        }
        let resolver: BTreeMap<String, Definition> = [inner, mid]
            .into_iter()
            .map(|def| (def.digest(), def))
            .collect();
        resolve_ir(&outer, &resolver, &limits)
            .map(|ir| ["width", "x", "y"].map(|input| fixed(&ir, "rect", input)))
    });
    let expected = [Some(50.0), Some(7.0), Some(100.0)];
    assert_eq!(resolved, [Ok(expected), Ok(expected)]);
}

/// One scalar input of one occurrence, if it is the same at every sample.
fn fixed(ir: &ResolvedIr, occurrence: &str, input: &str) -> Option<f64> {
    ir.effective_scalar(occurrence, input)?.fixed()
}

/// `def` as a root whose parameters hold `values`.
fn scope_of<'a>(
    def: &'a Definition,
    closure: &'a BTreeMap<String, Definition>,
    values: Values,
) -> Scope<'a> {
    Scope::new(def, closure, Vec::new(), values, ClockOwner::Root).unwrap()
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn unresolvable_scalar_is_an_error_never_omitted() {
    let tile = tile_def();
    let closure = BTreeMap::new();
    let scope = scope_of(&tile, &closure, default_values(&tile));
    let colour = Binding::LiteralColor {
        rgba: [1.0, 0.0, 0.0, 1.0],
    };
    let unknown = Binding::ParameterRef {
        parameter_id: "missing".into(),
    };
    for binding in [colour, unknown, output_of("rect", "value")] {
        assert_eq!(
            scope.scalar(&binding, "rect", "x").map_err(|e| e.code()),
            Err("unsupportedCapability"),
            "{binding:?}"
        );
    }
}

/// A definition with one `side` x `side` surface, named by one node.
fn surface_def(surface_id: &str, node_id: &str, side: f64) -> Definition {
    Definition {
        schema_version: 1,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: surface_id.into(),
            width: DimSource::Literal { value: side },
            height: DimSource::Literal { value: side },
        }],
        nodes: vec![Node::SurfaceInput {
            id: node_id.into(),
            version: 1,
            surface_id: surface_id.into(),
        }],
        outputs: vec![OutputDecl {
            id: "out".into(),
            node: node_id.into(),
            port: "value".into(),
            ty: OutputType::SurfaceRef {
                surface_id: surface_id.into(),
            },
        }],
        resources: vec![],
    }
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn surface_identities_stay_distinct_when_ids_contain_slashes() {
    // Call `a` owns surface `b/s`, call `a/b` owns surface `s`: joined
    // carelessly both read `a/b/s` and one overwrites the other.
    let near = surface_def("b/s", "surf", 10.0);
    let far = surface_def("s", "surf", 20.0);
    let mut root = surface_def("stage", "surf", 400.0);
    root.nodes.push(call_with("a", &near.digest(), &[]));
    root.nodes.push(call_with("a/b", &far.digest(), &[]));
    let resolver: BTreeMap<String, Definition> = [near, far]
        .into_iter()
        .map(|def| (def.digest(), def))
        .collect();
    let ir = resolve_ir(&root, &resolver, &Limits::default()).unwrap();
    let mut widths: Vec<f64> = ir.surfaces.values().map(|size| size.0).collect();
    widths.sort_by(f64::total_cmp);
    assert_eq!(widths, [10.0, 20.0, 400.0]);
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn occurrence_identities_stay_distinct_when_ids_contain_slashes() {
    // Root node `a/b` beside node `b` inside call `a`; then two calls
    // whose ids differ only by how a `/` could be escaped.
    let child = surface_def("s", "b", 10.0);
    let mut root = surface_def("stage", "a/b", 400.0);
    for id in ["a", "p/q", "p~1q", "p~01q"] {
        root.nodes.push(call_with(id, &child.digest(), &[]));
    }
    let resolver: BTreeMap<String, Definition> = [(child.digest(), child)].into_iter().collect();
    let distinct = resolve_ir(&root, &resolver, &Limits::default()).map(|ir| {
        let unique: BTreeSet<&str> = ir.occurrences.iter().map(|o| o.identity.as_str()).collect();
        (ir.occurrences.len(), unique.len(), ir.surfaces.len())
    });
    assert_eq!(
        distinct,
        Ok((9, 9, 5)),
        "5 root nodes, 4 child nodes; one surface per definition occurrence"
    );
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn resolved_ir_does_not_depend_on_node_array_order() {
    let resolve = |reversed: bool| {
        let mut tile = tile_def();
        let mut root = surface_def("stage", "surf", 400.0);
        root.nodes.push(call_node("callB", &tile.digest(), 60.0));
        root.nodes.push(call_node("callA", &tile.digest(), 120.0));
        if reversed {
            tile.nodes.reverse();
            root.nodes.reverse();
        }
        let resolver = [(tile.digest(), tile)].into_iter().collect();
        resolve_ir(&root, &resolver, &Limits::default()).unwrap()
    };
    let (forward, reversed) = (resolve(false), resolve(true));
    assert_eq!(
        forward.root_digest, reversed.root_digest,
        "node order is not part of the digest"
    );
    let order = |ir: &ResolvedIr| -> Vec<String> {
        ir.occurrences.iter().map(|o| o.identity.clone()).collect()
    };
    assert_eq!(order(&forward), order(&reversed));
    assert_eq!(forward, reversed);
}

fn linear_key(at: f64, value: f64) -> CurveKey {
    CurveKey {
        at,
        value,
        ease: Ease::Linear,
    }
}

fn bezier_key(at: f64, value: f64, [x1, y1, x2, y2]: [f64; 4]) -> CurveKey {
    CurveKey {
        at,
        value,
        ease: Ease::Bezier { x1, y1, x2, y2 },
    }
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn curve_with_one_key_holds_its_value() {
    let keys = [linear_key(0.3, 5.0)];
    assert_eq!(
        [0.0, 0.3, 1.0].map(|phase| curve_value(&keys, phase)),
        [Ok(5.0), Ok(5.0), Ok(5.0)]
    );
    assert!(curve_value(&[], 0.5).is_err(), "a curve needs a key");
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn curve_refuses_every_bad_key_whatever_the_phase() {
    let start = linear_key(0.0, 0.0);
    let bad: [(&str, Vec<CurveKey>); 8] = [
        (
            "y control past 1",
            vec![start, bezier_key(1.0, 8.0, [0.25, 2.0, 0.75, 2.0])],
        ),
        (
            "y control below 0",
            vec![start, bezier_key(1.0, 8.0, [0.25, -0.1, 0.75, 1.0])],
        ),
        (
            "x1 below 0",
            vec![start, bezier_key(1.0, 8.0, [-0.1, 0.0, 0.5, 1.0])],
        ),
        (
            "values no number can span",
            vec![linear_key(0.0, f64::MIN), linear_key(1.0, f64::MAX)],
        ),
        ("at past 1", vec![start, linear_key(1.5, 8.0)]),
        (
            "at below 0",
            vec![linear_key(-0.1, 0.0), linear_key(1.0, 8.0)],
        ),
        (
            "bad ease on the inert first key",
            vec![
                bezier_key(0.0, 0.0, [2.0, 0.0, 1.0, 1.0]),
                linear_key(1.0, 8.0),
            ],
        ),
        (
            "bad ease in a later segment",
            vec![
                start,
                linear_key(0.5, 1.0),
                bezier_key(1.0, 2.0, [0.0, 0.0, 2.0, 1.0]),
            ],
        ),
    ];
    // Held, first-segment and last-segment phases all see the same table.
    let accepted: Vec<(&str, f64)> = bad
        .iter()
        .flat_map(|(why, keys)| [-1.0, 0.25, 0.75, 2.0].map(|phase| (*why, keys, phase)))
        .filter(|(_, keys, phase)| curve_value(keys, *phase).is_ok())
        .map(|(why, _, phase)| (why, phase))
        .collect();
    assert!(accepted.is_empty(), "wrongly accepted: {accepted:?}");
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn curve_hits_keys_exactly_and_stays_inside_their_range() {
    let eased = [
        linear_key(0.0, 0.0),
        bezier_key(0.5, 8.0, [0.0, 0.0, 1.0, 0.0]),
        linear_key(1.0, 0.0),
    ];
    let tenth = [
        linear_key(0.0, 1.0),
        linear_key(0.5, 0.1),
        linear_key(1.0, 1.0),
    ];
    // Just before the middle key this ease already rounds to 1, and
    // 1 + (0.1 - 1) * 1 is 0.09999999999999998, below the smallest key.
    let flat = [
        linear_key(0.0, 1.0),
        bezier_key(0.5, 0.1, [0.0, 1.0, 0.0, 1.0]),
        linear_key(1.0, 1.0),
    ];
    assert_eq!(
        [
            curve_value(&eased, 0.5),
            curve_value(&tenth, 0.5),
            curve_value(&flat, 0.4999999),
        ],
        [Ok(8.0), Ok(0.1), Ok(0.1)]
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_bezier_may_have_its_first_control_after_its_second() {
    // x rises all the way in each, so every phase has one value.
    for controls in [[0.65, 0.0, 0.35, 1.0], [1.0, 0.0, 0.0, 1.0]] {
        let keys = [linear_key(0.0, 0.0), bezier_key(1.0, 1.0, controls)];
        let at = |phase: f64| curve_value(&keys, phase).unwrap();
        assert!((at(0.5) - 0.5).abs() < 1e-9, "{controls:?}: {}", at(0.5));
        let steps: Vec<f64> = (0..=100).map(|step| at(f64::from(step) / 100.0)).collect();
        assert!(
            steps.is_sorted() && steps[25] < 0.25 && steps[75] > 0.75,
            "{controls:?}: {steps:?}"
        );
    }
}

/// `v(x) = 1 + 6x^2 - 4x^3`: mean 2, so a span plays in half its length.
fn easing_clock(span: Interval) -> Clock {
    Clock::curve_strict(span, &[(0.0, 1.0), (1.0, 3.0)], Some(&[0.0, 0.0])).unwrap()
}

// spectra-scenario: composition-evaluation / Shared explicit sample context
#[test]
fn membership_overflow_is_an_error_not_inactive() {
    let edge = wt(WideTime::MAX, 1);
    assert_eq!(
        is_active(edge, wt(1, 1), edge).map_err(|e| e.code()),
        Err("numericRepresentability"),
        "an instant at the placement start must not read as inactive"
    );
    // [1/3, 4/3) stays half-open and off-grid; its outside is no error.
    let just_before = wt(1, 3).checked_sub(wt(1, 1000)).unwrap();
    assert_eq!(
        [just_before, wt(1, 3), wt(4, 3)].map(|t| is_active(wt(1, 3), wt(1, 1), t)),
        [Ok(false), Ok(true), Ok(false)]
    );
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn inactive_samples_are_not_errors() {
    let clock = Clock::rate(Interval::new(wt(0, 1), wt(8, 1)).unwrap(), ratio(2, 1)).unwrap();
    assert_eq!(
        [wt(-1, 100), wt(0, 1), wt(4, 1)].map(|u| clock.sample(u)),
        [Ok(None), Ok(Some(wt(0, 1))), Ok(None)],
        "an inactive clock must not look like missing coverage"
    );
    // Parent [0,16) at 2x; the child starts at parent content 2 and plays
    // [0,4) at half speed, so its exclusive end is root time 5.
    let parent = Clock::rate(Interval::new(wt(0, 1), wt(16, 1)).unwrap(), ratio(2, 1)).unwrap();
    let child = Clock::rate(Interval::new(wt(0, 1), wt(4, 1)).unwrap(), ratio(1, 2)).unwrap();
    assert_eq!(
        [wt(4999, 1000), wt(5, 1), wt(8, 1)].map(|t| nested(&parent, wt(2, 1), &child, t)),
        [Ok(Some(wt(3999, 1000))), Ok(None), Ok(None)]
    );
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn interior_samples_never_leave_the_content_span() {
    // u is inside the duration, but RN(u/D) rounds to 1.
    let whole = easing_clock(Interval::new(wt(0, 1), wt(8, 1)).unwrap());
    let u = wt(39_999_999_999_999_999, 10_000_000_000_000_000);
    assert!(u < whole.duration());
    // The binary64 duration of a 7/3 span overshoots it when mapped back.
    let thirds = easing_clock(Interval::new(wt(0, 1), wt(7, 3)).unwrap());
    let v = thirds
        .duration()
        .checked_sub(wt(1, 1_000_000_000_000_000_000))
        .unwrap();
    // Each is moved to the last decimal of a binary64 before its end.
    let last = [
        wt(7_999_999_999_999_999, 1_000_000_000_000_000),
        wt(2_333_333_333_333_333, 1_000_000_000_000_000),
    ];
    assert_eq!(
        [whole.sample(u), thirds.sample(v)],
        last.map(|last| Ok(Some(last)))
    );
    // What the parent was moved to is what the child is on at.
    let child = Clock::rate(Interval::new(wt(0, 1), wt(9, 1)).unwrap(), ratio(1, 1)).unwrap();
    assert_eq!(nested(&whole, wt(0, 1), &child, u), Ok(Some(last[0])));
    // Zero is always inside: it is the span start itself, also scaled.
    let start = wt(1, 3);
    let offset = || easing_clock(Interval::new(start, wt(8, 3)).unwrap());
    let scaled = Clock::scale(offset(), wt(5, 7)).unwrap();
    assert_eq!(
        [offset().sample(wt(0, 1)), scaled.sample(wt(0, 1))],
        [Ok(Some(start)), Ok(Some(start))]
    );
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn near_end_samples_are_inside_or_refused() {
    let step = wt(1, 10_000_000_000_000_000_000_000_000);
    let (mut inside, mut escaped) = (0usize, 0usize);
    for k in 1..2000 {
        let span = Interval::new(wt(0, 1), wt(k, 240)).unwrap();
        let clock = easing_clock(span);
        let u = clock.duration().checked_sub(step).unwrap();
        match clock.sample(u) {
            Ok(Some(content)) if span.contains(content) => inside += 1,
            Ok(_) => escaped += 1,
            Err(e) => assert_eq!(e.code(), "numericPrecisionLimit", "k={k}"),
        }
    }
    assert_eq!(
        escaped, 0,
        "of 1999 interior samples, {inside} stayed inside"
    );
    assert!(
        inside > 0,
        "a representable interior sample is still served"
    );
}

// spectra-scenario: composition-evaluation / Coverage-preserving visual module clocks
#[test]
fn a_tidied_curve_cannot_reach_a_clock() {
    let span = Interval::new(wt(0, 1), wt(8, 1)).unwrap();
    // The engine would anchor both ends and clamp 99 to 16. The authored
    // points are the only public way in, so the repair is always seen.
    let raw = [(0.25, 1.0), (0.75, 99.0)];
    assert_ne!(concat_core::SpeedCurve::new(&raw).unwrap().points(), raw);
    assert_eq!(
        Clock::curve_strict(span, &raw, None)
            .map(|clock| clock.duration())
            .map_err(|e| e.code()),
        Err("invalidValue")
    );
}

// spectra-scenario: composition-evaluation / Text box overflow modes
#[test]
fn wrap_refuses_a_line_wider_than_its_box() {
    let line = LineMeasure {
        width: 150.0,
        height: 10.0,
    };
    assert_eq!(
        layout_text(&[line], 100.0, 50.0, OverflowMode::Wrap).map_err(|e| e.code()),
        Err("layoutOverflow"),
        "a word too long to wrap still overflows"
    );
    assert_eq!(
        layout_text(&[line], 150.0, 10.0, OverflowMode::Wrap),
        Ok(())
    );
}

// spectra-scenario: composition-evaluation / Versioned temporal compatibility
#[test]
fn discovery_reports_unfinished_profiles_as_unavailable() {
    let doc: serde_json::Value = serde_json::from_str(&discovery_json()).unwrap();
    let statuses: Vec<(&str, &str)> = doc["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["status"].as_str().unwrap()))
        .collect();
    assert_eq!(
        statuses,
        [
            ("sdr-rgba-v1", "historical-unavailable"),
            ("sdr-rgba-module-time-v2", "historical-unavailable"),
            (PROFILE_V3, "unavailable"),
        ]
    );
    // Each evaluator on its own: finishing one says nothing of the other.
    for evaluator in ["pureTimeV1Evaluator", "pureTimeV3Evaluator"] {
        assert_eq!(doc["capabilities"][evaluator], false, "{evaluator}");
    }
}
