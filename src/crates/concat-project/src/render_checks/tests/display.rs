use super::*;
// spectra-scenario: render-diagnostics / Entry and exit do not count as reading
// spectra-scenario: render-diagnostics / Entry and exit do not count as reading / Four second card
#[test]
fn longest_complete_display_is_measured_not_inferred() {
    let image = solid(4, 2, 80);
    for (start, gap, full) in [(5, None, 30), (30, None, 5), (5, Some(20), 15)] {
        let mut frames = vec![Expected::default(); 40];
        for frame in &mut frames[start..35] {
            frame.patches.push(Patch {
                role: Role::Card,
                rect: [2, 2, 6, 4],
                image: &image,
            });
        }
        let p = Plan {
            reading: Some(Rational::from_int(2)),
            ..plan(&frames)
        };
        let r = run(
            &p,
            (0..40).map(|i| {
                if Some(i) == gap {
                    Pair {
                        output: Picture::Missing,
                        ..good(i)
                    }
                } else {
                    good(i)
                }
            }),
        );
        assert_eq!(p.fps.time_of_frame(40), Rational::from_int(4));
        assert_eq!(r.display.complete, full);
        assert_eq!(
            p.fps.time_of_frame(full as i64),
            Rational::new(full as i64, 10)
        );
        if gap.is_some() {
            assert_eq!(r.status(), Unchecked)
        } else if full < 20 {
            has(&r, Lane::Output, None, Reading, Failed)
        } else {
            assert_eq!(r.status(), Matched)
        }
    }
}
fn cue(w: u32) -> super::super::Outline {
    super::super::Outline {
        target: [14, 7, 18, 11],
        bounds: [16 - w / 2, 3, 16 + w / 2, 15],
        stroke: 2,
        rgb: [250, 200, 30],
        contrast: 50,
    }
}
fn draw(o: super::super::Outline, bg: u8) -> Frame {
    let mut f = solid(32, 18, bg);
    let [l, t, r, b] = o.bounds;
    for y in t..b {
        for x in l..r {
            if x < l + o.stroke || x >= r - o.stroke || y < t + o.stroke || y >= b - o.stroke {
                f.set_pixel(x, y, [o.rgb[0], o.rgb[1], o.rgb[2], 255]);
            }
        }
    }
    f
}
fn series(widths: &[u32], pulses: usize, missing: Option<usize>) -> Report {
    let frames: Vec<_> = widths
        .iter()
        .map(|&w| Expected {
            outline: Some(cue(w)),
            ..Default::default()
        })
        .collect();
    let p = Plan {
        size: (32, 18),
        motion: Some(super::super::Motion {
            base: 12,
            pulses,
            stable: 3,
        }),
        ..plan(&frames)
    };
    run(
        &p,
        widths.iter().enumerate().map(|(i, &w)| {
            let mut f = draw(cue(w), if i % 2 == 0 { 20 } else { 230 });
            f.set_pixel(i as u32, 0, [250, 200, 30, 255]);
            if missing == Some(i) {
                Pair {
                    output: Picture::Missing,
                    ..pair(i, f)
                }
            } else {
                pair(i, f)
            }
        }),
    )
}
// spectra-scenario: render-diagnostics / Measure the moving outline itself
#[test]
fn same_colored_action_inside_the_outline_is_not_the_stroke() {
    let o = cue(12);
    let mut f = draw(o, 80);
    for y in 7..11 {
        for x in 14..18 {
            f.set_pixel(x, y, [250, 200, 30, 255]);
        }
    }
    let frames = [Expected {
        outline: Some(o),
        ..Default::default()
    }];
    let p = Plan {
        size: (32, 18),
        ..plan(&frames)
    };
    let r = run(&p, [pair(0, f)]);
    assert_eq!(r.status(), Matched, "{r:?}");
    assert_eq!(r.display.peak, Some(12));
}
// spectra-scenario: render-diagnostics / Measure the moving outline itself
#[test]
fn pulse_count_and_stable_tail_ignore_distractors() {
    let widths = [12, 20, 12, 20, 12, 12, 12];
    let r = series(&widths, 2, None);
    assert_eq!(r.status(), Matched, "{r:?}");
    let m = &r.display;
    assert_eq!((m.peak, m.pulses, m.stable), (Some(20), 2, 3));
    assert_eq!(m.outlines.len(), 7);
    for (i, o) in m.outlines.iter().enumerate() {
        assert_eq!(o.frame, i);
        assert_eq!(o.bounds, cue(widths[i]).bounds);
        assert_eq!(o.stroke, 2);
        assert!(o.contrast >= 50);
    }
    let fixed = series(&[12; 7], 2, None);
    assert_eq!(fixed.display.pulses, 0);
    has(&fixed, Lane::Output, None, Check::Motion, Failed);
    let gap = series(&widths, 2, Some(2));
    assert_eq!(gap.display.pulses, 0);
    assert_eq!(gap.status(), Unchecked);
    let unsettled = series(&widths[..5], 2, None);
    has(&unsettled, Lane::Output, None, Check::Motion, Failed);
}
// spectra-scenario: render-diagnostics / Measure the moving outline itself
#[test]
fn misplaced_thin_clipped_invisible_and_low_contrast() {
    let o = cue(12);
    let mut low = o;
    low.rgb = [81, 81, 81];
    let mut clipped = o;
    clipped.bounds[2] = 35;
    let mut thin = o;
    thin.stroke = 1;
    for (expected, frame, check) in [
        (o, draw(cue(20), 80), Check::Outline),
        (o, draw(thin, 80), Check::Outline),
        (clipped, draw(o, 80), Check::Outline),
        (low, draw(low, 80), Contrast),
    ] {
        let frames = [Expected {
            outline: Some(expected),
            ..Default::default()
        }];
        let p = Plan {
            size: (32, 18),
            tolerance: 0,
            ..plan(&frames)
        };
        has(
            &run(&p, [pair(0, frame)]),
            Lane::Output,
            Some(0),
            check,
            Failed,
        );
    }
    let frames = [Expected {
        outline: Some(super::super::Outline {
            target: [7, 4, 9, 5],
            bounds: [4, 1, 12, 8],
            stroke: 1,
            ..o
        }),
        ..Default::default()
    }];
    let r = run(&plan(&frames), [good(0)]);
    has(&r, Lane::Output, Some(0), Check::Outline, Failed);
    assert!(r.display.peak.is_none());
}
