//! A layer-mask limits where an adjustment layer's effects land: drawn on
//! the GPU (or its software adapter), these skip on a machine with neither.

use super::*;
use concat_core::animate::{Ease, Key, MaskTracks, Track};
use concat_core::mask::{MaskShape, ShapeMask};

const W: u32 = 64;
const H: u32 = 36;

fn gradient() -> Frame {
    let mut frame = Frame::black(W, H);
    for (index, pixel) in frame.pixels_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (index as u32 % W, index as u32 / W);
        pixel.copy_from_slice(&[
            (x * 7 % 256) as u8,
            (y * 13 % 256) as u8,
            ((x + y) * 5 % 256) as u8,
            255,
        ]);
    }
    frame
}

fn plan(time: Rational) -> FramePlan {
    FramePlan {
        time,
        width: W,
        height: H,
        canvas: [0, 0, 0, 255],
        layers: vec![ground_layer(gradient())],
        treatments: Vec::new(),
        output: concat_core::frame::Signal::Sdr,
    }
}

fn pixelate(mask: Option<ShapeMask>) -> Treatment {
    Treatment {
        start: Rational::ZERO,
        end: Rational::from_int(4),
        track: 1,
        effects: vec![AppliedFilter::new("concat.pixelate")],
        strength: 1.0,
        ramp_in: 0.0,
        ramp_out: 0.0,
        mask,
        mask_keys: MaskTracks::default(),
    }
}

/// A box `width` by `height` of the frame's shorter side, centred `x`, `y`
/// fractions of the frame from its centre.
fn rectangle(x: f64, y: f64, width: f64, height: f64) -> ShapeMask {
    ShapeMask {
        shape: MaskShape::Rectangle,
        x,
        y,
        width,
        height,
        ..ShapeMask::default()
    }
}

/// The canonical empty layer-mask: a sliver well off the frame.
fn empty() -> ShapeMask {
    rectangle(2.0, 2.0, 0.01, 0.01)
}

fn draw(treatments: &[Treatment], time: Rational) -> Option<Frame> {
    let mut gpu = WgpuCompositor::new()?;
    Some(composite_treated(&mut gpu, &plan(time), treatments, &[]))
}

fn rgb(frame: &Frame, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, _] = frame.pixel(x, y).expect("inside the frame");
    [r, g, b]
}

/// How far a pixel's centre lies inside a box centred at `(cx, cy)` px
/// with half sides `half` px: positive inside, negative outside.
fn depth(x: u32, y: u32, (cx, cy): (f64, f64), half: f64) -> f64 {
    let dx = half - (f64::from(x) + 0.5 - cx).abs();
    let dy = half - (f64::from(y) + 0.5 - cy).abs();
    dx.min(dy)
}

fn every_pixel() -> impl Iterator<Item = (u32, u32)> {
    (0..H).flat_map(|y| (0..W).map(move |x| (x, y)))
}

/// Inside the box the frame is the fully treated one; past the one-pixel
/// edge band it is the untreated one, byte for byte.
fn expect_box(out: &Frame, plain: &Frame, treated: &Frame, centre: (f64, f64), half: f64) {
    let mut inside = 0;
    for (x, y) in every_pixel() {
        let d = depth(x, y, centre, half);
        if d > 1.0 {
            inside += 1;
            assert_eq!(rgb(out, x, y), rgb(treated, x, y), "inside at ({x}, {y})");
        } else if d < -1.0 {
            assert_eq!(rgb(out, x, y), rgb(plain, x, y), "outside at ({x}, {y})");
        }
    }
    assert!(inside > 50, "the box holds {inside} pixels");
}

#[test]
fn a_masked_layer_treats_only_inside_its_mask() {
    let time = Rational::ONE;
    let Some(plain) = draw(&[], time) else {
        return;
    };
    let treated = draw(&[pixelate(None)], time).expect("drawn");
    let changed = every_pixel()
        .filter(|&(x, y)| rgb(&treated, x, y) != rgb(&plain, x, y))
        .count();
    assert!(
        changed > (W * H) as usize * 3 / 4,
        "no mask treats the whole frame: {changed} pixels changed"
    );

    let masked = draw(&[pixelate(Some(rectangle(0.0, 0.0, 0.4, 0.4)))], time).expect("drawn");
    let half = 0.2 * f64::from(H);
    expect_box(&masked, &plain, &treated, (32.0, 18.0), half);
}

#[test]
fn an_empty_layer_mask_treats_nothing() {
    let time = Rational::ONE;
    let Some(plain) = draw(&[], time) else {
        return;
    };
    let out = draw(&[pixelate(Some(empty()))], time).expect("drawn");
    assert_eq!(
        out.pixels(),
        plain.pixels(),
        "every pixel as without the layer"
    );

    let inverted = ShapeMask {
        invert: true,
        ..empty()
    };
    let treated = draw(&[pixelate(None)], time).expect("drawn");
    let out = draw(&[pixelate(Some(inverted))], time).expect("drawn");
    assert_eq!(
        out.pixels(),
        treated.pixels(),
        "inverted, the empty mask is the whole frame"
    );
}

#[test]
fn an_inverted_layer_mask_treats_the_outside() {
    let time = Rational::ONE;
    let Some(plain) = draw(&[], time) else {
        return;
    };
    let treated = draw(&[pixelate(None)], time).expect("drawn");
    let mask = ShapeMask {
        invert: true,
        ..rectangle(0.0, 0.0, 0.4, 0.4)
    };
    let out = draw(&[pixelate(Some(mask))], time).expect("drawn");
    // The same box with the roles swapped.
    expect_box(&out, &treated, &plain, (32.0, 18.0), 0.2 * f64::from(H));
}

#[test]
fn a_feathered_layer_mask_blends_its_edge() {
    let time = Rational::ONE;
    let Some(plain) = draw(&[], time) else {
        return;
    };
    let treated = draw(&[pixelate(None)], time).expect("drawn");
    let mask = ShapeMask {
        feather: 0.5,
        ..rectangle(0.0, 0.0, 0.6, 0.6)
    };
    let out = draw(&[pixelate(Some(mask))], time).expect("drawn");
    let between = every_pixel()
        .filter(|&(x, y)| {
            let (o, p, t) = (rgb(&out, x, y), rgb(&plain, x, y), rgb(&treated, x, y));
            (0..3).any(|c| {
                let (lo, hi) = (i32::from(p[c].min(t[c])), i32::from(p[c].max(t[c])));
                let o = i32::from(o[c]);
                hi - lo > 8 && o > lo + 2 && o + 2 < hi
            })
        })
        .count();
    assert!(between > 20, "{between} pixels part treated in the feather");
    // Far from the box the frame is untouched; at its centre fully treated.
    assert_eq!(rgb(&out, 0, 0), rgb(&plain, 0, 0));
    assert_eq!(rgb(&out, 32, 18), rgb(&treated, 32, 18));
}

#[test]
fn a_keyed_layer_mask_moves_over_time() {
    let start = Rational::ZERO;
    let Some(plain) = draw(&[], start) else {
        return;
    };
    let treated = draw(&[pixelate(None)], start).expect("drawn");
    let key = |at: f64, value: f64| Key {
        at,
        value,
        ease: Ease::LINEAR,
    };
    let moving = Treatment {
        mask_keys: MaskTracks {
            x: Track::new(vec![key(0.0, -0.25), key(1.0, 0.25)]),
            ..MaskTracks::default()
        },
        ..pixelate(Some(rectangle(0.0, 0.0, 0.4, 0.4)))
    };
    let half = 0.2 * f64::from(H);
    let first = draw(std::slice::from_ref(&moving), start).expect("drawn");
    expect_box(&first, &plain, &treated, (16.0, 18.0), half);
    // Three quarters through, the box is centred an eighth right of centre.
    let later = draw(std::slice::from_ref(&moving), Rational::from_int(3)).expect("drawn");
    expect_box(&later, &plain, &treated, (40.0, 18.0), half);
}

#[test]
fn the_preview_and_the_export_plan_one_mask() {
    let moving = Treatment {
        mask_keys: MaskTracks {
            x: Track::new(vec![
                Key {
                    at: 0.0,
                    value: -0.25,
                    ease: Ease::LINEAR,
                },
                Key {
                    at: 1.0,
                    value: 0.25,
                    ease: Ease::LINEAR,
                },
            ]),
            ..MaskTracks::default()
        },
        ..pixelate(Some(rectangle(0.0, 0.0, 0.4, 0.4)))
    };
    let time = Rational::from_int(2);
    let planned = live_treatments(std::slice::from_ref(&moving), time);
    let mask = planned[0].mask.expect("the mask rides into the plan");
    assert!(
        mask.x.abs() < 1e-9,
        "halfway the keys meet in the middle: {mask:?}"
    );
    assert_eq!(planned[0].mask, moving.planned_at(time).mask);
    assert!(
        live_treatments(&[pixelate(None)], time)[0].mask.is_none(),
        "no mask is no mask"
    );
}
