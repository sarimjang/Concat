//! Pictures against what they must be: worked out by hand, or by a reference
//! below that goes by the definitions in f64, never by an earlier output.
//! Every test skips on a machine without an adapter, and says so.

use std::collections::BTreeMap;
use std::time::Instant;

use concat_core::picture::{Layer, Picture, Placement, Source, Step, encode_srgb};
use concat_project::modules::{Definition, Limits, parse_definition};
use concat_project::visual_runtime::{
    ClockMap, ClockRecord, Envelope2, NUMERIC_VERSION, PROFILE_V3, Prepared, Ratio128, RecordRef,
    SampleContext, Time128, WireInterval, WireRatio, WireTime, default_temporal_error,
};

use super::*;

const AMPLE: Budget = Budget {
    bytes: 1 << 30,
    reads: 1 << 32,
};

fn gpu() -> Option<PictureRenderer> {
    match PictureRenderer::new() {
        Ok(renderer) => Some(renderer),
        Err(why) => {
            assert!(
                std::env::var_os("CONCAT_REQUIRE_GPU").is_none(),
                "CONCAT_REQUIRE_GPU is set and there is no renderer: {why:?}"
            );
            eprintln!("no usable GPU adapter; skipping");
            None
        }
    }
}

/// How many px one px reads at most in any step of `plan`.
fn read_by_one(gpu: &PictureRenderer, plan: &PicturePlan) -> f64 {
    let limits = gpu.device.limits();
    let (side, buffer) = (limits.max_texture_dimension_2d, limits.max_buffer_size);
    let Ok(schedule) = plan.schedule(AMPLE, side, buffer) else {
        return 0.0;
    };
    let mut sizes = BTreeMap::new();
    let mut most = 0.0f64;
    for step in &schedule.steps {
        let Step::Draw(draw) = step else { continue };
        if let Some(size) = draw.opens {
            sizes.insert(draw.canvas, size.map(f64::from));
        }
        if let (Some(reading), Some(from)) = (draw.cover.reading, draw.source) {
            let read = |axis: usize| (reading.width[axis].ceil() + 1.0).min(sizes[&from][axis]);
            most = most.max(read(0) * read(1));
        }
    }
    most
}

fn drawn(gpu: &mut PictureRenderer, plan: &PicturePlan) -> Vec<[f32; 4]> {
    // Far more would hang the device, and with it all others that draw.
    let reads = read_by_one(gpu, plan);
    assert!(reads <= 129.0 * 129.0, "one px would read {reads}");
    let made = gpu
        .render(plan, AMPLE)
        .unwrap_or_else(|why| panic!("{why:?}"));
    assert_eq!(made.size, plan.size);
    assert_eq!(made.pixels.len(), (plan.size[0] * plan.size[1]) as usize);
    made.pixels
}

fn at(x: f64, y: f64) -> Placement {
    Placement {
        position: [x, y],
        ..Placement::IDENTITY
    }
}

fn fill(size: [f64; 2], color: [f64; 4], x: f64, y: f64) -> Layer {
    Layer {
        source: Source::Fill { size, color },
        placement: at(x, y),
        opacity: 1.0,
    }
}

fn shows(picture: usize, placement: Placement) -> Layer {
    Layer {
        source: Source::Picture(picture),
        placement,
        opacity: 1.0,
    }
}

fn on(size: [u32; 2], layers: Vec<Layer>) -> Picture {
    Picture { size, layers }
}

/// The last picture is the frame.
fn plan(pictures: Vec<Picture>) -> PicturePlan {
    PicturePlan {
        size: pictures.last().expect("a picture").size,
        output: Some(pictures.len() - 1),
        pictures,
    }
}

/// The same numbers on every run (SplitMix64).
struct Dice(u64);

impl Dice {
    fn from(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let unit = ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64;
        low + (high - low) * unit
    }

    /// A picture that is another colour at every px, none of them dark.
    fn noise(&mut self, size: [u32; 2], alpha: [f64; 2]) -> Picture {
        let mut layers = Vec::new();
        for y in 0..size[1] {
            for x in 0..size[0] {
                let [r, g, b] = [(); 3].map(|()| self.from(0.3, 1.0));
                let color = [r, g, b, self.from(alpha[0], alpha[1])];
                layers.push(fill([1.0; 2], color, x.into(), y.into()));
            }
        }
        on(size, layers)
    }
}

// The reference. It takes nothing from the crate but the plan.

type Image = Vec<[f64; 4]>;

/// A mistake made on purpose, to see that a test would notice it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// Every px of a canvas half a px off.
    Canvas,
    /// Every px of a picture half a px off as it is read.
    Source,
    /// The colour of every layer multiplied by its alpha once more.
    Twice,
    /// Left for right.
    Across,
    /// Top for bottom.
    Down,
}

const FAULTS: [Fault; 5] = [
    Fault::Canvas,
    Fault::Source,
    Fault::Twice,
    Fault::Across,
    Fault::Down,
];
/// For a plan of fills at whole px, that are read by nothing.
const FILLS: [Fault; 4] = [Fault::Canvas, Fault::Twice, Fault::Across, Fault::Down];

fn light(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn straight_to_light([r, g, b, a]: [f64; 4]) -> [f64; 4] {
    [light(r) * a, light(g) * a, light(b) * a, a]
}

/// Its way back: the bytes of a px of premultiplied light.
fn light_to_bytes([r, g, b, a]: [f64; 4]) -> [u8; 4] {
    let alpha = (a * 255.0).round() as u8;
    if alpha == 0 {
        return [0; 4];
    }
    let byte = |premultiplied: f64| {
        let c = (premultiplied / a).clamp(0.0, 1.0);
        let c = if c <= 0.0031308 {
            c * 12.92
        } else {
            c.powf(1.0 / 2.4) * 1.055 - 0.055
        };
        (c * 255.0).round() as u8
    };
    [byte(r), byte(g), byte(b), alpha]
}

/// How much of the px at `p` and `q` px inside two opposite edges is covered.
fn overlap(p: f64, q: f64) -> f64 {
    (p.min(0.5) + q.min(0.5)).clamp(0.0, 1.0)
}

/// The weight of each px of an axis of `n` px, for a px whose middle is at
/// `s` and which takes in `width` px of it.
fn weights(s: f64, width: f64, n: u32) -> Vec<(usize, f64)> {
    let end = f64::from(n);
    let (low, high) = ((s - width / 2.0).max(0.0), (s + width / 2.0).min(end));
    let nearest = |s: f64| s.floor().clamp(0.0, end - 1.0) as usize;
    if high <= low {
        return vec![(nearest(s), 1.0)];
    }
    let part = |px: u32| f64::from(px + 1).min(high) - f64::from(px).max(low);
    let taken = (0..n).filter(|px| part(*px) > 0.0);
    taken
        .map(|px| (px as usize, part(px) / (high - low)))
        .collect()
}

fn over(below: &mut [f64; 4], above: [f64; 4]) {
    for (below, c) in below.iter_mut().zip(above) {
        *below = c + *below * (1.0 - above[3]);
    }
}

/// How much of the px `at` a source of those sides covers, and which point of
/// it is at the middle of that px.
fn lands(placement: &Placement, sides: [f64; 2], at: [u32; 2], fault: Fault) -> (f64, [f64; 2]) {
    let degrees = placement.rotation_deg.rem_euclid(360.0);
    let (sin, cos) = match degrees {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        _ => degrees.to_radians().sin_cos(),
    };
    let half = if fault == Fault::Canvas { 0.0 } else { 0.5 };
    let [dx, dy] = [0, 1]
        .map(|axis| f64::from(at[axis]) + half - placement.position[axis] - placement.pivot[axis]);
    // Turned back, from the pivot along the sides of the source.
    let along = [dx * cos + dy * sin, dy * cos - dx * sin];
    let (mut covered, mut from) = (1.0, [0.0; 2]);
    for axis in 0..2 {
        let (scale, pivot) = (placement.scale[axis], placement.pivot[axis]);
        let along = along[axis] * scale.signum();
        let near = pivot * scale.abs() + along;
        let far = (sides[axis] - pivot) * scale.abs() - along;
        covered *= overlap(near, far);
        from[axis] = near / scale.abs();
    }
    (covered, from)
}

/// The colour of a px that is covered that much, with the mistake in it.
fn inked(shown: [f64; 4], covered: f64, fault: Fault) -> [f64; 4] {
    let mut shown = shown.map(|c| c * covered);
    if fault == Fault::Twice {
        let alpha = shown[3];
        shown[..3].iter_mut().for_each(|c| *c *= alpha);
    }
    shown
}

fn laid(
    canvas: &mut Image,
    size: [u32; 2],
    layer: &Layer,
    made: &[(Image, [u32; 2])],
    fault: Fault,
) {
    let placement = &layer.placement;
    let sides = match layer.source {
        Source::Fill { size, .. } => size,
        Source::Picture(of) => made[of].1.map(f64::from),
    };
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (covered, from) = lands(placement, sides, [x, y], fault);
            if covered <= 0.0 {
                continue;
            }
            let shown = match layer.source {
                Source::Fill { color, .. } => straight_to_light(color),
                Source::Picture(of) => {
                    let (image, [w, h]) = &made[of];
                    let off = if fault == Fault::Source { 0.5 } else { 0.0 };
                    let width = placement.scale.map(|s| (1.0 / s.abs()).max(1.0));
                    let across = weights(from[0] + off, width[0], *w);
                    let mut sum = [0.0; 4];
                    for (row, down) in weights(from[1] + off, width[1], *h) {
                        for (column, across) in &across {
                            let px = image[row * *w as usize + column];
                            for (sum, c) in sum.iter_mut().zip(px) {
                                *sum += c * across * down;
                            }
                        }
                    }
                    sum
                }
            };
            let shown = inked(shown, covered * layer.opacity, fault);
            over(&mut canvas[(y * size[0] + x) as usize], shown);
        }
    }
}

fn mirrored(image: &Image, [w, h]: [u32; 2], fault: Fault) -> Image {
    let px = |x: u32, y: u32| match fault {
        Fault::Across => image[(y * w + w - 1 - x) as usize],
        Fault::Down => image[((h - 1 - y) * w + x) as usize],
        _ => image[(y * w + x) as usize],
    };
    let rows = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    rows.map(|(x, y)| px(x, y)).collect()
}

/// `plan` by the definitions of where a layer goes, how much of a px it
/// covers and what it shows there.
fn reference(plan: &PicturePlan, fault: Fault) -> Image {
    let mut made: Vec<(Image, [u32; 2])> = Vec::new();
    for picture in &plan.pictures {
        let mut canvas = vec![[0.0; 4]; (picture.size[0] * picture.size[1]) as usize];
        for layer in &picture.layers {
            laid(&mut canvas, picture.size, layer, &made, fault);
        }
        made.push((canvas, picture.size));
    }
    let output = plan.output.expect("a picture");
    mirrored(&made[output].0, plan.size, fault)
}

fn wide(image: &[[f32; 4]]) -> Image {
    image.iter().map(|px| px.map(f64::from)).collect()
}

/// The greatest difference in any channel of any px.
fn apart(a: &[[f64; 4]], b: &[[f64; 4]]) -> f64 {
    assert_eq!(a.len(), b.len());
    let channels = a.iter().flatten().zip(b.iter().flatten());
    channels.fold(0.0, |worst: f64, (a, b)| {
        // Not a number is no match for anything.
        let off = (a - b).abs();
        if off <= worst { worst } else { off }
    })
}

/// The frame of `plan` is what the reference says to within `most`, which
/// each of `faults` in the reference would be at least .05 away from.
fn holds(gpu: &mut PictureRenderer, plan: &PicturePlan, most: f64, faults: &[Fault]) -> f64 {
    let expected = reference(plan, Fault::None);
    for fault in faults {
        let apart = apart(&expected, &reference(plan, *fault));
        assert!(apart >= 0.05, "{fault:?} would change {apart:.3} at most");
    }
    let off = apart(&wide(&drawn(gpu, plan)), &expected);
    assert!(off <= most, "off by {off:e}, and by {most:e} at most");
    off
}

/// [`holds`], with the reference itself held to what `expected` works out for
/// each px.
fn comes_to(
    gpu: &mut PictureRenderer,
    plan: &PicturePlan,
    most: f64,
    faults: &[Fault],
    expected: impl Fn(u32, u32) -> [f64; 4],
) -> f64 {
    let rows = (0..plan.size[1]).flat_map(|y| (0..plan.size[0]).map(move |x| (x, y)));
    let expected: Image = rows.map(|(x, y)| expected(x, y)).collect();
    let by_reference = apart(&expected, &reference(plan, Fault::None));
    assert!(
        by_reference < 1e-9,
        "the reference is off by {by_reference}"
    );
    holds(gpu, plan, most, faults)
}

fn bits(image: &[[f32; 4]]) -> Vec<[u32; 4]> {
    // The two zeros are one value.
    let bits = |c: f32| if c == 0.0 { 0 } else { c.to_bits() };
    image.iter().map(|px| px.map(bits)).collect()
}

/// How much of the px from `px` to `px + 1` lies between `from` and `to`.
fn within(px: u32, from: f64, to: f64) -> f64 {
    (to.min(f64::from(px) + 1.0) - from.max(px.into())).max(0.0)
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn group_opacity_is_the_same_where_shapes_overlap() {
    let Some(mut gpu) = gpu() else { return };
    let (red, blue) = ([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]);
    let size = [12, 9];
    let faded = Layer {
        opacity: 0.5,
        ..shows(2, Placement::IDENTITY)
    };
    let group = plan(vec![
        on(size, vec![fill([5.0, 4.0], red, 1.0, 1.0)]),
        on(size, vec![fill([5.0, 4.0], blue, 4.0, 2.0)]),
        on(
            size,
            vec![shows(0, Placement::IDENTITY), shows(1, Placement::IDENTITY)],
        ),
        on(size, vec![faded]),
    ]);
    let off = comes_to(&mut gpu, &group, 1e-6, &FAULTS, |x, y| {
        let inside =
            |left: u32, top: u32| (left..left + 5).contains(&x) && (top..top + 4).contains(&y);
        match (inside(4, 2), inside(1, 1)) {
            (true, _) => [0.0, 0.0, 0.5, 0.5],
            (false, true) => [0.5, 0.0, 0.0, 0.5],
            (false, false) => [0.0; 4],
        }
    });
    println!("row 1: off by {off:.2e}");
}

// spectra-scenario: composition-evaluation / Root extent and Color interpretation
#[test]
fn a_grey_of_one_half_is_128() {
    let Some(mut gpu) = gpu() else { return };
    let grey = [0.5, 0.5, 0.5, 1.0];
    let half = plan(vec![on([9, 8], vec![fill([4.5, 3.0], grey, 1.0, 2.0)])]);
    let off = comes_to(&mut gpu, &half, 1e-3, &FILLS, |x, y| {
        let covered = within(x, 1.0, 5.5) * within(y, 2.0, 5.0);
        let c = 0.214_041_140_482_232_55 * covered;
        [c, c, c, covered]
    });
    let bytes = encode_srgb(&drawn(&mut gpu, &half));
    let mut most = 0;
    for (at, [r, g, b, a]) in bytes.into_iter().enumerate() {
        let covered = within(at as u32 % 9, 1.0, 5.5) * within(at as u32 / 9, 2.0, 5.0);
        assert_eq!(a, (covered * 255.0f64).round() as u8);
        let expected = if a == 0 { 0 } else { 128 };
        for c in [r, g, b] {
            most = most.max(c.abs_diff(expected));
        }
    }
    println!("row 2: off by {off:.2e}, {most} of 255");
    assert!(most <= 1);
}

// spectra-scenario: composition-evaluation / Root extent and Color interpretation
#[test]
fn every_grey_comes_out_as_it_went_in() {
    let Some(mut gpu) = gpu() else { return };
    let grey = |n: u8| {
        let c = f64::from(n) / 255.0;
        fill([1.0; 2], [c, c, c, 1.0], (n % 16).into(), (n / 16).into())
    };
    let greys = plan(vec![on([16, 16], (0..=255).map(grey).collect())]);
    let expected: Vec<[u8; 4]> = (0..=255).map(|n| [n, n, n, 255]).collect();
    assert_eq!(encode_srgb(&drawn(&mut gpu, &greys)), expected);
    println!("row 3: off by 0 of 255");
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn a_second_composite_changes_nothing() {
    let Some(mut gpu) = gpu() else { return };
    let size = [20, 14];
    let whole = || on(size, vec![shows(0, Placement::IDENTITY)]);
    let shapes = vec![
        fill([9.3, 6.0], [0.9, 0.4, 0.7, 0.6], 2.25, 1.5),
        fill([9.0, 7.7], [0.3, 0.8, 1.0, 0.35], 7.0, 4.1),
    ];
    let mut nested = plan(vec![on(size, shapes), whole(), whole()]);
    nested.pictures[2].layers = vec![shows(1, Placement::IDENTITY)];
    let [none, once, twice] = [0, 1, 2].map(|output| {
        let plan = PicturePlan {
            output: Some(output),
            ..nested.clone()
        };
        bits(&drawn(&mut gpu, &plan))
    });
    assert!(none.iter().any(|px| px[3] != 0));
    assert!(none == once && once == twice);
    println!("row 4: off by 0");
}

#[test]
fn an_edge_between_px_covers_them_by_area() {
    let Some(mut gpu) = gpu() else { return };
    // Left, top, right, bottom: at four fractions, then thinner than a px
    // inside one and across two.
    let boxes = [
        ([1.25, 1.6, 7.6, 5.85], [0.9, 0.5, 0.75, 1.0]),
        ([9.3, 2.0, 9.7, 6.4], [1.0, 0.8, 0.4, 0.8]),
        ([11.8, 1.1, 12.3, 6.0], [0.5, 1.0, 0.7, 1.0]),
        ([2.1, 7.35, 12.75, 7.8], [0.6, 0.7, 1.0, 1.0]),
    ];
    let layers = boxes
        .iter()
        .map(|([l, t, r, b], color)| fill([r - l, b - t], *color, *l, *t));
    let edges = plan(vec![on([14, 11], layers.collect())]);
    let color_at = |x: u32, y: u32| {
        let covered = |[l, t, r, b]: [f64; 4]| within(x, l, r) * within(y, t, b);
        let mut hit = boxes.iter().filter(|(sides, _)| covered(*sides) > 0.0);
        let found = hit.next().map(|(sides, color)| (*color, covered(*sides)));
        assert!(hit.next().is_none(), "no two of them share a px");
        found
    };
    let off = comes_to(&mut gpu, &edges, 1e-3, &FILLS, |x, y| {
        color_at(x, y).map_or([0.0; 4], |(color, covered)| {
            straight_to_light(color).map(|c| c * covered)
        })
    });
    // Unmultiplied, a px on an edge has the full colour and no dark in it.
    let mut most = 0;
    let bytes = encode_srgb(&drawn(&mut gpu, &edges));
    for (at, px) in (0u32..).zip(bytes) {
        let expected = color_at(at % 14, at / 14).map_or([0; 4], |(color, covered)| {
            let [r, g, b] = [0, 1, 2].map(|c| (color[c] * 255.0).round() as u8);
            [r, g, b, (color[3] * covered * 255.0).round() as u8]
        });
        for (c, expected) in px.into_iter().zip(expected) {
            most = most.max(c.abs_diff(expected));
        }
    }
    println!("row 5: off by {off:.2e}, {most} of 255");
    assert!(most <= 1);
}

/// Of 100 columns and 100 rows, no two alike.
fn weave() -> Picture {
    let mut layers = Vec::new();
    for n in 0..100u32 {
        let part = f64::from(n) / 99.0;
        let column = [0.3 + 0.7 * part, 0.9, 1.0 - 0.6 * part, 0.8];
        layers.push(fill([1.0, 100.0], column, n.into(), 0.0));
    }
    for n in 0..100u32 {
        let part = f64::from(n) / 99.0;
        let row = [1.0, 0.3 + 0.7 * part, 0.5, 0.1 + 0.5 * part];
        layers.push(fill([100.0, 1.0], row, 0.0, n.into()));
    }
    on([100, 100], layers)
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn a_picture_past_the_edge_is_cut_and_not_fitted() {
    let Some(mut gpu) = gpu() else { return };
    let source = bits(&drawn(&mut gpu, &plan(vec![weave()])));
    let mut told = source.clone();
    told.sort_unstable();
    told.dedup();
    assert!(told.len() > 5_000, "only {} colours", told.len());
    for left in [80u32, 150] {
        let placed = on([200, 200], vec![shows(0, at(left.into(), 0.0))]);
        let frame = bits(&drawn(&mut gpu, &plan(vec![weave(), placed])));
        for (at, px) in (0u32..).zip(frame) {
            let (x, y) = (at % 200, at / 200);
            let inside = x >= left && x < left + 100 && y < 100;
            let expected = if inside {
                source[(y * 100 + x - left) as usize]
            } else {
                [0; 4]
            };
            assert_eq!(px, expected, "{left}: {x},{y}");
        }
    }
    println!("row 6: off by 0");
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn a_child_is_cut_to_its_own_surface_before_it_is_placed() {
    let Some(mut gpu) = gpu() else { return };
    let (left, right) = ([0.9, 0.6, 0.3, 0.85], [0.3, 0.8, 1.0, 0.85]);
    let placement = Placement {
        scale: [0.5, 0.5],
        ..at(6.25, 4.4)
    };
    let halves = vec![
        fill([100.0, 90.0], left, -90.0, -7.0),
        fill([100.0, 90.0], right, 10.0, -7.0),
    ];
    let cut = plan(vec![
        on([20, 16], halves),
        on([40, 30], vec![shows(0, placement)]),
    ]);
    // 20 x 16 at one half is 10 x 8, whatever the rectangles are, with the
    // edge between them in the middle.
    let off = comes_to(&mut gpu, &cut, 1e-3, &FAULTS, |x, y| {
        let parts = [within(x, 6.25, 11.25), within(x, 11.25, 16.25)];
        let mut sum = [0.0; 4];
        for (color, part) in [left, right].into_iter().zip(parts) {
            for (sum, c) in sum.iter_mut().zip(straight_to_light(color)) {
                *sum += c * part * within(y, 4.4, 12.4);
            }
        }
        sum
    });
    println!("row 7: off by {off:.2e}");
}

#[test]
fn whole_moves_turns_and_mirrors_keep_every_px() {
    let Some(mut gpu) = gpu() else { return };
    let size = [17u32, 13];
    let noise = Dice(3).noise(size, [0.3, 1.0]);
    let source = bits(&drawn(&mut gpu, &plan(vec![noise.clone()])));
    let mut cases = 0;
    for (turn, (sin, cos)) in [(0, (0, 1)), (90, (1, 0)), (180, (0, -1)), (270, (-1, 0))] {
        for mirror in [[1, 1], [-1, 1], [1, -1], [-1, -1]] {
            for pivot in [[0.0, 0.0], [10.3, 20.9], [-7.77, 6.125], [8.5, 6.5]] {
                // Where px 0, 0 of the source goes, so that all is in sight.
                let [a, b] = [cos * mirror[0], -sin * mirror[1]];
                let [c, d] = [sin * mirror[0], cos * mirror[1]];
                let [e, f] = [23, 25];
                let turned = |[x, y]: [f64; 2]| {
                    let part = |a: i32, b: i32| f64::from(a) * x + f64::from(b) * y;
                    [part(a, b), part(c, d)]
                };
                let kept = turned(pivot);
                let placement = Placement {
                    position: [
                        f64::from(e) - pivot[0] + kept[0],
                        f64::from(f) - pivot[1] + kept[1],
                    ],
                    pivot,
                    scale: mirror.map(f64::from),
                    rotation_deg: f64::from(turn) - 360.0 * f64::from(cases % 3),
                };
                let placed = on([44, 46], vec![shows(0, placement)]);
                let frame = drawn(&mut gpu, &plan(vec![noise.clone(), placed]));
                let mut expected = vec![[0u32; 4]; 44 * 46];
                for (at, px) in (0i32..).zip(&source) {
                    // In half px: the middles are the odd ones.
                    let [u, v] = [at % 17 * 2 + 1, at / 17 * 2 + 1];
                    let [x, y] = [a * u + b * v + 2 * e, c * u + d * v + 2 * f];
                    let [x, y] = [(x - 1) / 2, (y - 1) / 2];
                    expected[(y * 44 + x) as usize] = *px;
                }
                assert!(bits(&frame) == expected, "{placement:?}");
                cases += 1;
            }
        }
    }
    println!("row 8: off by 0 in {cases} cases");
}

#[test]
fn a_whole_part_of_the_size_is_the_mean_of_its_px() {
    let Some(mut gpu) = gpu() else { return };
    let size = [24u32, 16];
    let mut noise = Dice(5).noise(size, [0.4, 1.0]);
    let mut colors = Vec::new();
    for (at, layer) in (0u32..).zip(&mut noise.layers) {
        let Source::Fill { color, .. } = &mut layer.source else {
            unreachable!("noise is of fills");
        };
        // Blocks of 4 px, light and dark by turns: of even noise a mean of 16
        // px would hardly change with half a px.
        if (at % size[0] / 4 + at / size[0] / 4) % 2 == 1 {
            *color = color.map(|c| c * 0.4);
        }
        colors.push(straight_to_light(*color));
    }
    let mut worst = 0.0f64;
    for part in [2u32, 4] {
        let placement = Placement {
            scale: [1.0 / f64::from(part); 2],
            ..at(2.0, 1.0)
        };
        let placed = on([16, 10], vec![shows(0, placement)]);
        let shrunk = plan(vec![noise.clone(), placed]);
        let off = comes_to(&mut gpu, &shrunk, 1e-3, &FAULTS, |x, y| {
            let mut sum = [0.0; 4];
            let (left, top) = (x.wrapping_sub(2), y.wrapping_sub(1));
            if left >= size[0] / part || top >= size[1] / part {
                return sum;
            }
            for v in 0..part {
                for u in 0..part {
                    let from = (top * part + v) * size[0] + left * part + u;
                    for (sum, c) in sum.iter_mut().zip(colors[from as usize]) {
                        *sum += c / f64::from(part * part);
                    }
                }
            }
            sum
        });
        worst = worst.max(off);
    }
    println!("row 9: off by {worst:.2e}");
}

/// A picture of 20 x 16 px blocks of 4, each another colour.
fn blocks(dice: &mut Dice) -> Picture {
    let block = |at: u32| {
        let [r, g, b] = [(); 3].map(|()| dice.from(0.2, 1.0));
        let (x, y) = (f64::from(at % 5) * 4.0, f64::from(at / 5) * 4.0);
        fill([4.0; 2], [r, g, b, dice.from(0.4, 1.0)], x, y)
    };
    on([20, 16], (0..20).map(block).collect())
}

// spectra-scenario: composition-evaluation / Affine or profile unsupported
#[test]
fn turned_sheared_grown_and_shrunk_pictures_match_the_reference() {
    let Some(mut gpu) = gpu() else { return };
    let mut dice = Dice(9);
    let placed = |x: f64, y: f64, scale: [f64; 2], rotation_deg: f64| Placement {
        pivot: [9.25, 7.5],
        scale,
        rotation_deg,
        ..at(x, y)
    };
    let mut worst = [0.0f64; 2];
    // Scaled unevenly and then turned, which no single placement can do.
    for ground in [None, Some([0.7, 0.3, 0.9, 1.0])] {
        let middle = shows(0, placed(8.4, 9.75, [1.4, 0.6], 20.0));
        let sheared = Placement {
            pivot: [18.0, 16.0],
            ..placed(12.3, 11.6, [1.3, -0.8], 30.0)
        };
        let ground = ground.map(|color| fill([64.0, 60.0], color, 0.0, 0.0));
        let layers = ground.into_iter().chain([shows(1, sheared)]);
        let nested = plan(vec![
            blocks(&mut dice),
            on([36, 34], vec![middle]),
            on([64, 60], layers.collect()),
        ]);
        worst[0] = worst[0].max(holds(&mut gpu, &nested, 2e-3, &FAULTS));
    }
    let ways = [
        placed(20.3, 15.2, [1.0, 1.0], 17.0),
        placed(20.0, 15.0, [1.0, -1.0], -133.7),
        placed(20.5, 15.5, [1.0, 1.0], 261.25),
        placed(20.3, 14.7, [3.7, 2.2], 0.0),
        placed(18.6, 16.2, [-2.6, 3.1], 41.0),
        placed(20.2, 15.4, [0.3, 0.3], 0.0),
        placed(20.7, 15.1, [0.3, -0.45], 72.0),
        placed(19.4, 16.9, [0.3, 2.5], -25.0),
        placed(10.4, 10.3, [1.0, 1.0], 0.0),
    ];
    for way in ways {
        let shown = plan(vec![blocks(&mut dice), on([48, 44], vec![shows(0, way)])]);
        worst[1] = worst[1].max(holds(&mut gpu, &shown, 2e-3, &FAULTS));
    }
    // Where the numbers are least exact: the far corner of a large canvas.
    let far = placed(1880.3, 1050.8, [2.3, 1.7], 33.0);
    let large = plan(vec![
        blocks(&mut dice),
        on([1920, 1080], vec![shows(0, far)]),
    ]);
    let off = holds(&mut gpu, &large, 2e-3, &FAULTS);
    println!(
        "row 10: off by {:.2e}, far out {off:.2e}",
        worst[0].max(worst[1])
    );
}

#[test]
fn a_scale_or_place_past_all_bounds_does_no_harm() {
    let Some(mut gpu) = gpu() else { return };
    let size = [24, 18];
    let mut dice = Dice(21);
    let base = blocks(&mut dice);
    let with = |layers: Vec<Layer>| {
        let mut all = vec![shows(0, at(2.0, 1.0))];
        all.extend(layers);
        plan(vec![base.clone(), on(size, all)])
    };
    let alone = bits(&drawn(&mut gpu, &with(Vec::new())));
    let scaled = |x: f64, y: f64| Placement {
        pivot: [8.0, 6.0],
        scale: [x, y],
        ..at(4.0, 4.0)
    };
    for unseen in [
        scaled(0.0, 1.0),
        scaled(1.0, 0.0),
        scaled(1e-9, 1e-9),
        scaled(-1e-9, 1.0),
        at(1e39, 0.0),
        at(-1e39, 0.0),
        at(0.0, 1e39),
        at(0.0, -1e39),
    ] {
        let frame = drawn(&mut gpu, &with(vec![shows(0, unseen)]));
        assert!(bits(&frame) == alone, "{unseen:?}");
    }
    let mut worst = 0.0f64;
    for scale in [1e300, -1e300] {
        // One point of the picture over everything, then, about a corner, the
        // px there over a quarter of the canvas.
        let inside = Placement {
            pivot: [7.75, 6.5],
            ..scaled(scale, scale)
        };
        let corner = Placement {
            pivot: [0.0, 16.0],
            ..scaled(scale, scale)
        };
        let whole = with(vec![shows(0, inside)]);
        // The same all over, it is so wherever and whichever way it is; the
        // corner shows that, and is of one px, whatever part of it is read.
        let faults = [Fault::Source, Fault::Twice];
        worst = worst.max(holds(&mut gpu, &whole, 1e-3, &faults));
        let quarter = with(vec![shows(0, corner)]);
        worst = worst.max(holds(&mut gpu, &quarter, 1e-3, &FILLS));
    }
    println!("row 11: off by {worst:.2e}");
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn a_group_knows_nothing_of_what_is_below_it() {
    let Some(mut gpu) = gpu() else { return };
    let size = [40, 30];
    let mut dice = Dice(33);
    let turned = Placement {
        pivot: [10.0, 8.0],
        scale: [1.2, 0.9],
        rotation_deg: 24.0,
        ..at(8.3, 5.2)
    };
    let shapes = vec![
        shows(0, turned),
        fill([12.5, 9.0], [0.4, 0.9, 0.8, 0.7], 18.2, 11.4),
    ];
    let group = Layer {
        opacity: 0.6,
        ..shows(1, at(1.0, 2.0))
    };
    let pictures = vec![blocks(&mut dice), on(size, shapes)];
    let on_ground = |ground: Option<[f64; 4]>| {
        let ground = ground.map(|color| fill([40.0, 30.0], color, 0.0, 0.0));
        let mut pictures = pictures.clone();
        pictures.push(on(size, ground.into_iter().chain([group]).collect()));
        plan(pictures)
    };
    let alone = wide(&drawn(&mut gpu, &on_ground(None)));
    let mut worst = 0.0f64;
    for ground in [
        [1.0, 0.35, 0.2, 1.0],
        [0.1, 0.7, 1.0, 1.0],
        [0.9, 0.9, 0.3, 0.5],
    ] {
        let both = on_ground(Some(ground));
        worst = worst.max(holds(&mut gpu, &both, 2e-3, &FAULTS));
        // What the group is alone, laid over the ground by hand.
        let laid = alone.iter().map(|group| {
            let mut px = straight_to_light(ground);
            over(&mut px, *group);
            px
        });
        let laid: Image = laid.collect();
        let off = apart(&wide(&drawn(&mut gpu, &both)), &laid);
        assert!(off <= 2e-3, "{ground:?}: {off}");
        worst = worst.max(off);
    }
    println!("row 12: off by {worst:.2e}");
}

// Modules, from their JSON to the pixels.

fn seconds(num: i128, den: i128) -> Time128 {
    Time128::new(num, den).unwrap()
}

/// A clock that plays `length` seconds at normal speed.
fn normal(length: i128) -> Envelope2 {
    let record = ClockRecord {
        record_version: 2,
        numeric_version: NUMERIC_VERSION.to_owned(),
        content_span: WireInterval {
            start: WireTime(seconds(0, 1)),
            end: WireTime(seconds(length, 1)),
        },
        duration: WireTime(seconds(length, 1)),
        map: ClockMap::RateRational {
            rate: WireRatio(Ratio128::new(1, 1).unwrap()),
        },
    };
    let digest = record.digest();
    Envelope2 {
        format_version: 2,
        root_ref: RecordRef {
            record_version: 2,
            digest: digest.clone(),
        },
        legacy_records: Default::default(),
        records128: BTreeMap::from([(digest, record)]),
    }
}

fn read(text: &str) -> Definition {
    parse_definition(text, &Limits::default()).unwrap_or_else(|why| panic!("{why}: {text}"))
}

/// The output `picture` of `root` at 60 fps, `length` seconds of it.
fn ready(root: &Definition, below: &[&Definition], length: i128, extent: [u32; 2]) -> Prepared {
    let context = SampleContext {
        profile: PROFILE_V3.to_owned(),
        output: "picture".to_owned(),
        bindings: BTreeMap::new(),
        seed: 0,
        caller_placement: seconds(0, 1),
        playback_map: normal(length),
        output_rate: Ratio128::new(60, 1).unwrap(),
        max_temporal_error: default_temporal_error(),
        extent,
    };
    let below = below.iter().map(|def| (def.digest(), (*def).clone()));
    let below: BTreeMap<String, Definition> = below.collect();
    Prepared::new(context, root, &below, Vec::new(), &Limits::default())
        .unwrap_or_else(|why| panic!("{why}"))
}

fn planned(prepared: &Prepared, n: u64) -> PicturePlan {
    let made = prepared.plan(n).unwrap_or_else(|why| panic!("{why}"));
    made.expect("the module is on").1
}

const HD: [u32; 2] = [1920, 1080];

/// Three cards that come in from the left one after the other, 6 s long, and
/// a module that plays them at 3/4 speed from its first second to its ninth.
fn cards() -> [Prepared; 2] {
    let cards = read(include_str!("fixtures/cards.json"));
    let replay = read(include_str!("fixtures/replay.json"));
    [ready(&cards, &[], 6, HD), ready(&replay, &[&cards], 10, HD)]
}

/// A definition of `nodes` on one surface, whose output is what the node
/// `picture` makes.
fn module(parameters: &[&str], surface: (&str, [u32; 2]), nodes: &[String]) -> Definition {
    let colors = parameters.iter().map(|id| {
        format!(
            r#"{{"id":"{id}","ty":{{"kind":"color"}},"default":{{"kind":"color","rgba":[0,0,0,1]}}}}"#
        )
    });
    let colors: Vec<String> = colors.collect();
    let (id, [w, h]) = surface;
    let side = |side: u32| format!(r#"{{"kind":"literal","value":{side}}}"#);
    let input = format!(r#"{{"kind":"surface.input","id":"on","version":1,"surfaceId":"{id}"}}"#);
    read(&format!(
        r#"{{"schemaVersion":1,"parameters":[{}],"surfaces":[{{"id":"{id}","width":{},"height":{}}}],"nodes":[{input},{}],"outputs":[{{"id":"picture","node":"picture","port":"value","ty":{{"kind":"picture","surfaceId":"{id}"}}}}]}}"#,
        colors.join(","),
        side(w),
        side(h),
        nodes.join(",")
    ))
}

const ON: &str = r#"{"kind":"nodeOutput","node":"on","port":"value"}"#;

fn rectangle(surface: &str, sides: [f64; 4], fill: &str) -> String {
    let [x, y, w, h] =
        sides.map(|px| format!(r#"{{"kind":"literalScalar","value":{px},"unit":"px"}}"#));
    format!(
        r#"{{"kind":"shape.rectangle","id":"picture","version":1,"surfaceId":"{surface}","inputs":{{"surface":{ON},"x":{x},"y":{y},"width":{w},"height":{h},"fill":{fill}}}}}"#
    )
}

fn call(id: &str, of: &Definition, bindings: &[(&str, String)]) -> String {
    let bindings: Vec<String> = bindings
        .iter()
        .map(|(name, value)| format!(r#""{name}":{value}"#))
        .collect();
    format!(
        r#"{{"kind":"compound.call","id":"{id}","version":1,"definitionDigest":"{}","bindings":{{{}}}}}"#,
        of.digest(),
        bindings.join(",")
    )
}

/// Each item is a node, its port and where it goes.
fn composite(surface: &str, items: &[(&str, &str, [f64; 2])]) -> String {
    let items: Vec<String> = items
        .iter()
        .map(|(node, port, [x, y])| {
            format!(
                r#"{{"picture":{{"kind":"nodeOutput","node":"{node}","port":"{port}"}},"placement":{{"positionX":{x},"positionY":{y},"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"kind":"composite.ordered","id":"picture","version":1,"surfaceId":"{surface}","surface":{ON},"items":[{}]}}"#,
        items.join(",")
    )
}

// spectra-scenario: composition-evaluation / Nested recomposition
// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn every_call_of_one_definition_keeps_its_own_colour() {
    let Some(mut gpu) = gpu() else { return };
    let parameter = |id: &str| format!(r#"{{"kind":"parameterRef","parameterId":"{id}"}}"#);
    let whole = [0.0, 0.0, 20.0, 14.0];
    let tile = module(
        &["tint"],
        ("tile", [20, 14]),
        &[rectangle("tile", whole, &parameter("tint"))],
    );
    let pair = module(
        &["left", "right"],
        ("pair", [44, 14]),
        &[
            call("a", &tile, &[("tint", parameter("left"))]),
            call("b", &tile, &[("tint", parameter("right"))]),
            composite(
                "pair",
                &[("a", "picture", [0.0; 2]), ("b", "picture", [24.0, 0.0])],
            ),
        ],
    );
    let colors = [
        [1.0, 0.4, 0.3, 1.0],
        [0.3, 1.0, 0.5, 0.8],
        [0.4, 0.5, 1.0, 0.6],
        [1.0, 0.9, 0.2, 0.9],
    ];
    let literal =
        |[r, g, b, a]: [f64; 4]| format!(r#"{{"kind":"literalColor","rgba":[{r},{g},{b},{a}]}}"#);
    let two = |id: &str, left: usize, right: usize| {
        let [left, right] = [left, right].map(|at| literal(colors[at]));
        call(id, &pair, &[("left", left), ("right", right)])
    };
    let third = module(
        &[],
        ("stage", [54, 40]),
        &[
            two("top", 0, 1),
            two("bottom", 2, 3),
            composite(
                "stage",
                &[
                    ("top", "picture", [2.0, 3.0]),
                    ("bottom", "picture", [6.0, 22.0]),
                ],
            ),
        ],
    );
    let made = ready(&third, &[&tile, &pair], 1, [54, 40]);
    let nested = planned(&made, 0);
    let corners = [[2, 3], [26, 3], [6, 22], [30, 22]];
    let off = comes_to(&mut gpu, &nested, 1e-3, &FAULTS, |x, y| {
        let inside = |[left, top]: &[u32; 2]| {
            (*left..left + 20).contains(&x) && (*top..top + 14).contains(&y)
        };
        let at = corners.iter().position(inside);
        at.map_or([0.0; 4], |at| straight_to_light(colors[at]))
    });
    println!("row 13: off by {off:.2e}");
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn what_is_off_shut_or_clear_leaves_nothing() {
    let Some(mut gpu) = gpu() else { return };
    let [cards, replay] = cards();
    let clear = PicturePlan {
        output: None,
        ..plan(vec![on([30, 20], vec![fill([9.0; 2], [1.0; 4], 0.0, 0.0)])])
    };
    let faded = Layer {
        opacity: 0.0,
        ..shows(0, Placement::IDENTITY)
    };
    let hidden = plan(vec![
        on([30, 20], vec![fill([9.0; 2], [1.0; 4], 0.0, 0.0)]),
        on([30, 20], vec![faded, shows(0, at(40.0, 0.0))]),
        on([30, 20], vec![shows(1, Placement::IDENTITY)]),
    ]);
    // The call is on from sample 60 to 540; at sample 0 of the cards the
    // first is clear, and the windows of the others are shut.
    for (what, plan) in [
        ("before the call", planned(&replay, 59)),
        ("after the call", planned(&replay, 540)),
        ("no card yet", planned(&cards, 0)),
        ("no output", clear),
        ("nothing in sight", hidden),
    ] {
        let frame = drawn(&mut gpu, &plan);
        assert!(frame.iter().all(|px| *px == [0.0; 4]), "{what}");
    }
    println!("row 14: off by 0");
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn neither_order_nor_reuse_is_seen_in_a_frame() {
    let Some(mut gpu) = gpu() else { return };
    let [cards, replay] = cards();
    let alone = |plan: &PicturePlan| {
        let mut fresh = PictureRenderer::new().expect("there was one a moment ago");
        bits(&drawn(&mut fresh, plan))
    };
    let frames = [(&cards, 40), (&replay, 130), (&cards, 95), (&replay, 75)];
    let plans = frames.map(|(module, n)| planned(module, n));
    let expected = plans.each_ref().map(alone);
    for at in [2, 0, 3, 3, 1, 2, 0, 1] {
        let frame = bits(&drawn(&mut gpu, &plans[at]));
        assert!(frame == expected[at], "frame {at}");
    }
    // Four pictures of one size that share a canvas: what the one before left
    // on it must not show through.
    let size = [64, 48];
    let tile = |n: u32| {
        let color = [0.3 + 0.2 * f64::from(n), 0.9, 0.4, 0.7];
        on(
            size,
            vec![fill([11.5, 30.0], color, 2.0 + 15.0 * f64::from(n), 4.0)],
        )
    };
    let mut pictures: Vec<Picture> = (0..4).map(tile).collect();
    let all = (0..4).map(|of| shows(of, Placement::IDENTITY)).collect();
    pictures.push(on(size, all));
    let before = gpu.made;
    let together = bits(&drawn(&mut gpu, &plan(pictures.clone())));
    // The layers, two canvases and the buffer to read back.
    assert_eq!(gpu.made - before, 4);
    let mut apart = vec![[0u32; 4]; together.len()];
    for of in 0..4 {
        let mut one = pictures.clone();
        one[4].layers = vec![shows(of, Placement::IDENTITY)];
        for (all, px) in apart.iter_mut().zip(alone(&plan(one))) {
            if px != [0; 4] {
                *all = px;
            }
        }
    }
    assert!(together == apart);
    println!("row 15: off by 0");
}

#[test]
fn what_is_refused_makes_nothing_and_spoils_nothing() {
    let Some(mut gpu) = gpu() else { return };
    let good = plan(vec![
        on([64, 48], vec![fill([20.0; 2], [1.0; 4], 3.0, 4.0)]),
        on([64, 48], vec![shows(0, Placement::IDENTITY)]),
    ]);
    let expected = drawn(&mut gpu, &good);
    let made = gpu.made;
    let needed = 2 * 64 * 48 * 8;
    let side = gpu.device.limits().max_texture_dimension_2d + 1;
    let wide = plan(vec![on(
        [side, 1],
        vec![fill([1.0; 2], [1.0; 4], 0.0, 0.0)],
    )]);
    let mut wrong = good.clone();
    wrong.pictures[1].layers[0].source = Source::Picture(1);
    let less = |bytes: u64, reads: u64| Budget { bytes, reads };
    let refused = [
        (
            &good,
            less(needed - 1, AMPLE.reads),
            Some([needed - 1, needed]),
        ),
        (&good, less(AMPLE.bytes, 99), None),
        (&wide, AMPLE, Some([u64::from(side) - 1, side.into()])),
        (&wrong, AMPLE, None),
    ];
    for (plan, budget, numbers) in refused {
        let why = gpu.render(plan, budget).expect_err("it is refused");
        let told = match (&why, plan == &wrong) {
            (PictureError::InvalidPlan(told), true) | (PictureError::Limit(told), false) => told,
            other => panic!("{other:?}"),
        };
        for number in numbers.into_iter().flatten() {
            assert!(told.contains(&number.to_string()), "{told}");
        }
        assert!(why.to_string().contains(told.as_str()));
    }
    assert_eq!(gpu.made, made, "nothing was made");
    let least = gpu.render(&good, less(needed, AMPLE.reads)).unwrap();
    assert!(least.pixels == expected);
    println!("row 16: 4 refused");
}

#[test]
fn a_thin_line_does_not_jump_as_it_shrinks() {
    let Some(mut gpu) = gpu() else { return };
    let line = on([33, 9], vec![fill([1.0, 9.0], [1.0; 4], 16.0, 0.0)]);
    let mut worst = [0.0f64; 2];
    // From 3.2 one px takes in all of the line, and half a px off still does;
    // from 3.75 it would not.
    for (left, faults) in [(3.2, &FILLS[..]), (3.75, &FAULTS[..])] {
        for part in [1.0, 2.0, 3.0] {
            let [before, after] = [-1e-6, 1e-6].map(|off| {
                let placement = Placement {
                    scale: [1.0 / part + off, 1.0],
                    ..at(left, 1.4)
                };
                let shown = plan(vec![line.clone(), on([40, 14], vec![shows(0, placement)])]);
                worst[0] = worst[0].max(holds(&mut gpu, &shown, 1e-3, faults));
                wide(&drawn(&mut gpu, &shown))
            });
            let jump = apart(&before, &after);
            assert!(jump <= 1e-3, "at 1/{part} by {jump}");
            worst[1] = worst[1].max(jump);
        }
    }
    println!("row 17: off by {:.2e}, jumps by {:.2e}", worst[0], worst[1]);
}

/// A picture of boxes in whole px that do not overlap: left, top, right and
/// bottom of each, and its colour. What a px takes in of it follows from the
/// boxes, however many px that is.
struct Boxes {
    sides: [u32; 2],
    boxes: Vec<([f64; 4], [f64; 4])>,
}

impl Boxes {
    fn picture(&self) -> Picture {
        let boxes = self.boxes.iter();
        let fills = boxes.map(|([l, t, r, b], color)| fill([r - l, b - t], *color, *l, *t));
        on(self.sides, fills.collect())
    }

    /// It alone on a clear canvas, by the exact area of all that is taken in.
    fn placed(&self, placement: &Placement, canvas: [u32; 2], fault: Fault) -> Image {
        let sides = self.sides.map(f64::from);
        let px = |x: u32, y: u32| {
            let (covered, from) = lands(placement, sides, [x, y], fault);
            if covered <= 0.0 {
                return [0.0; 4];
            }
            let [across, down] = [0, 1].map(|axis| {
                let off = if fault == Fault::Source { 0.5 } else { 0.0 };
                let middle = from[axis] + off;
                let half = (1.0 / placement.scale[axis].abs()).max(1.0) / 2.0;
                let (low, high) = ((middle - half).max(0.0), (middle + half).min(sides[axis]));
                if low < high {
                    return (low, high);
                }
                let px = middle.floor().clamp(0.0, sides[axis] - 1.0);
                (px, px + 1.0)
            });
            let part = |(low, high): (f64, f64), from: f64, to: f64| {
                (high.min(to) - low.max(from)).max(0.0) / (high - low)
            };
            let mut sum = [0.0; 4];
            for ([l, t, r, b], color) in &self.boxes {
                let part = part(across, *l, *r) * part(down, *t, *b);
                if part > 0.0 {
                    for (sum, c) in sum.iter_mut().zip(straight_to_light(*color)) {
                        *sum += c * part;
                    }
                }
            }
            inked(sum, covered, fault)
        };
        let rows = (0..canvas[1]).flat_map(|y| (0..canvas[0]).map(move |x| (x, y)));
        let image = rows.map(|(x, y)| px(x, y)).collect();
        mirrored(&image, canvas, fault)
    }

    /// Draws it, and returns the frame and how far that is from the area.
    fn holds(
        &self,
        gpu: &mut PictureRenderer,
        placement: Placement,
        canvas: [u32; 2],
        faults: &[Fault],
    ) -> (Image, f64) {
        let expected = self.placed(&placement, canvas, Fault::None);
        for fault in faults {
            let apart = apart(&expected, &self.placed(&placement, canvas, *fault));
            assert!(apart >= 0.05, "{fault:?} would change {apart:.3} at most");
        }
        let shown = plan(vec![self.picture(), on(canvas, vec![shows(0, placement)])]);
        let frame = wide(&drawn(gpu, &shown));
        let off = apart(&frame, &expected);
        (frame, off)
    }
}

#[test]
fn a_picture_of_a_px_or_two_gives_the_same_light_wherever_it_is() {
    let Some(mut gpu) = gpu() else { return };
    let color = [1.0, 0.8, 0.6, 1.0];
    let widest = gpu.device.limits().max_texture_dimension_2d;
    for (sides, most) in [
        ([100u32, 100], 1e-3),
        ([3000, 16], 1e-2),
        ([3000, 4096], 1e-2),
        ([widest, 16], 1e-2),
    ] {
        let mut worst = [0.0f64; 2];
        for (margin, px) in [(0.1, 1.0), (0.1, 2.0), (0.4, 1.0), (0.4, 2.0)] {
            let [w, h] = sides.map(f64::from);
            let [l, t] = [w, h].map(|side| (side * margin).floor());
            let margins = Boxes {
                sides,
                boxes: vec![([l, t, w - l, h - t], color)],
            };
            let part = (1.0 - 2.0 * l / w) * (1.0 - 2.0 * t / h);
            let light = straight_to_light(color).map(|c| c * part * px * px);
            // Inside a margin of .4 there is too little light to see one by,
            // and half a px of the picture is too little anywhere.
            let faults = if margin == 0.1 { &FILLS[..] } else { &[] };
            for step in 0..=16 {
                let moved = f64::from(step) / 16.0;
                let placement = Placement {
                    scale: [px / w, px / h],
                    ..at(1.0 + moved, 2.0 + moved)
                };
                let (frame, off) = margins.holds(&mut gpu, placement, [7, 9], faults);
                worst[0] = worst[0].max(off);
                for (c, light) in light.into_iter().enumerate() {
                    let sum: f64 = frame.iter().map(|px| px[c]).sum();
                    worst[1] = worst[1].max((sum / light - 1.0).abs());
                }
            }
        }
        println!(
            "row 18, {sides:?}: light by {:.2e} of it, a px by {:.2e}",
            worst[1], worst[0]
        );
        assert!(worst[0] <= most && worst[1] <= 0.01, "{worst:?}");
    }
}

#[test]
fn a_picture_made_smaller_in_two_steps_is_what_it_is_in_one() {
    let Some(mut gpu) = gpu() else { return };
    let mut dice = Dice(52);
    let mut boxes = Vec::new();
    // Stripes of 1 px, then of 37, and below them blocks, none like another.
    for n in 0..300 {
        let left = f64::from(2 * n);
        boxes.push(([left, 0.0, left + 1.0, 1900.0], [1.0, 1.0, 0.9, 1.0]));
    }
    for n in 0..92 {
        let (left, light) = (f64::from(600 + 37 * n), n % 2 == 0);
        let color = if light {
            [1.0, 0.9, 0.3, 0.9]
        } else {
            [0.2, 0.3, 1.0, 0.7]
        };
        boxes.push(([left, 0.0, left + 37.0, 1900.0], color));
    }
    for n in 0..15 {
        let [r, g, b] = [(); 3].map(|()| dice.from(0.2, 1.0));
        let (left, top) = (f64::from(n % 5) * 800.0, 1900.0 + f64::from(n / 5) * 700.0);
        let color = [r, g, b, dice.from(0.5, 1.0)];
        boxes.push(([left, top, left + 800.0, top + 700.0], color));
    }
    let large = Boxes {
        sides: [4096, 4096],
        boxes,
    };
    let mut worst = 0.0f64;
    for (by, turned) in [
        ([127.3, 127.3], 0.0),
        ([128.0, 128.0], 0.0),
        ([128.9, 128.9], 0.0),
        ([1000.0, 1000.0], 0.0),
        ([128.9, 127.3], 0.0),
        ([1000.0, 3.1], 0.0),
        ([3.1, 1000.0], 0.0),
        ([127.3, 127.3], 30.0),
        ([128.9, -131.7], 30.0),
        ([-300.0, 40.0], 115.0),
    ] {
        let by: [f64; 2] = by;
        let [w, h] = by.map(|by| 4096.0 / by.abs());
        let (canvas, middle) = if turned == 0.0 {
            let canvas = [w, h].map(|side| side.ceil() as u32 + 7);
            (canvas, [w / 2.0 + 3.3, h / 2.0 + 2.6])
        } else {
            ([130, 120], [61.3, 57.6])
        };
        let placement = Placement {
            pivot: [2048.0; 2],
            scale: by.map(|by| 1.0 / by),
            rotation_deg: turned,
            ..at(middle[0] - 2048.0, middle[1] - 2048.0)
        };
        // Half a px of hundreds is not seen; of three it is.
        let faults = if by.contains(&3.1) {
            &FAULTS[..]
        } else {
            &FILLS[..]
        };
        let (_, off) = large.holds(&mut gpu, placement, canvas, faults);
        println!("row 20, {by:?} turned {turned}: off by {off:.2e}");
        worst = worst.max(off);
    }
    assert!(worst <= 1e-2, "{worst}");
}

#[test]
fn a_frame_sent_off_in_parts_is_the_same() {
    let Some(mut gpu) = gpu() else { return };
    let mut dice = Dice(40);
    // Sources of different sizes, so that none can take the canvas of one
    // before it, one that is used again at the end, and one so much smaller
    // on the frame that it takes two steps.
    let mut pictures: Vec<Picture> = (0..5)
        .map(|n| dice.noise([12 + n, 9 + n], [0.4, 1.0]))
        .collect();
    pictures.push(dice.noise([300, 8], [0.4, 1.0]));
    let turned = |of: usize| Placement {
        pivot: [6.0, 5.0],
        scale: [1.7, 1.3],
        rotation_deg: 20.0 * of as f64,
        ..at(-2.0 + 3.0 * of as f64, 4.0)
    };
    let mut layers: Vec<Layer> = (0..5).map(|of| shows(of, turned(of))).collect();
    layers.push(shows(0, at(2.0, 9.0)));
    let thin = Placement {
        scale: [1.0 / 200.0, 1.0],
        ..at(20.25, 3.5)
    };
    layers.insert(2, shows(5, thin));
    pictures.push(on([24, 20], layers));
    let whole = plan(pictures);
    let expected = drawn(&mut gpu, &whole);
    // The least it can be drawn in.
    let within = |bytes: u64| whole.schedule(Budget { bytes, ..AMPLE }, 4096, 1 << 28);
    let (mut less, mut least) = (0, within(AMPLE.bytes).unwrap().bytes);
    while least - less > 1 {
        let half = less.midpoint(least);
        if within(half).is_ok() {
            least = half
        } else {
            less = half
        }
    }
    let budget = Budget {
        bytes: least,
        ..AMPLE
    };
    let parts = within(least).unwrap();
    let sent = parts
        .steps
        .iter()
        .filter(|step| matches!(step, Step::Finish(_)));
    assert!(sent.count() >= 2, "{:?}", parts.steps);
    let thin = |step: &Step| matches!(step, Step::Draw(draw) if draw.opens == Some([192, 8]));
    assert!(
        parts.steps.iter().any(thin),
        "300 px at 1/200 take 192 first"
    );
    let frame = gpu.render(&whole, budget).unwrap();
    assert!(bits(&frame.pixels) == bits(&expected));
    println!("row 19: off by 0");
}

// spectra-scenario: composition-evaluation / One source fails
#[test]
fn a_device_that_failed_draws_nothing_more() {
    let Some(mut gpu) = gpu() else { return };
    let good = plan(vec![on([8, 8], vec![fill([4.0; 2], [1.0; 4], 1.0, 1.0)])]);
    drawn(&mut gpu, &good);
    gpu.device.destroy();
    let clear = PicturePlan {
        output: None,
        ..good.clone()
    };
    for plan in [&good, &good, &clear] {
        let why = gpu.render(plan, AMPLE).expect_err("the device is gone");
        assert!(matches!(why, PictureError::Device(_)), "{why:?}");
    }
}

// spectra-scenario: composition-evaluation / One source fails
#[test]
fn work_the_device_never_did_is_a_failure() {
    let Some(mut gpu) = gpu() else { return };
    let good = plan(vec![on([8, 8], vec![fill([4.0; 2], [1.0; 4], 1.0, 1.0)])]);
    drawn(&mut gpu, &good);
    assert_eq!(gpu.arrived(), Ok(()));
    // As if one more had been sent, and dropped without a word.
    gpu.sent += 1;
    assert!(gpu.arrived().is_err());
}

// The patched wgpu-hal counts failed command buffers here before the
// fence is published (patches/README.md); adding one inside the work
// stands in for Metal aborting a buffer, without hanging the GPU.
// The count is process-wide, so this must not run beside other GPU
// tests in one process: `cargo test -- --test-threads=1` (nextest is
// one test per process and needs no such care).
#[test]
fn a_failed_command_buffer_is_refused() {
    let Some(gpu) = gpu() else { return };
    let refused = caught(&gpu.device, &gpu.uncaught, || {
        wgpu_hal::FAILED_COMMAND_BUFFERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok::<(), String>(())
    });
    assert_eq!(
        refused,
        Err("a command buffer failed while drawing".to_owned())
    );
}

/// How far a card has come and how strong it is `t` seconds after its start,
/// both from 0 to 1: a cubic bezier through (.65, 0) and (.35, 1), and a line.
fn come_in(t: f64) -> [f64; 2] {
    let t = t.clamp(0.0, 1.0);
    let (mut low, mut high) = (0.0f64, 1.0f64);
    for _ in 0..60 {
        let s = (low + high) / 2.0;
        let x = 3.0 * s * (1.0 - s).powi(2) * 0.65 + 3.0 * s * s * (1.0 - s) * 0.35 + s.powi(3);
        if x < t { low = s } else { high = s }
    }
    let s = (low + high) / 2.0;
    [3.0 * s * s * (1.0 - s) + s.powi(3), t]
}

/// The cards `t` seconds in: 400 x 240 px each, half a second apart, moving
/// from x = -400 to their places at y = 420, over each other in that order.
fn three_cards(t: f64, fault: Fault) -> Image {
    let half = if fault == Fault::Canvas { 0.5 } else { 0.0 };
    let mut frame = vec![[0.0; 4]; (HD[0] * HD[1]) as usize];
    for (card, place) in [260.0, 760.0, 1260.0].into_iter().enumerate() {
        let start = card as f64 * 0.5;
        if t < start {
            continue;
        }
        let [way, strength] = come_in(t - start);
        let left = -400.0 + (place + 400.0) * way + half;
        for y in 420..660u32 {
            for x in 0..HD[0] {
                let alpha = within(x, left, left + 400.0) * strength;
                if alpha > 0.0 {
                    let mut px = [0.0, 0.0, 0.0, alpha];
                    px[card] = if fault == Fault::Twice {
                        alpha * alpha
                    } else {
                        alpha
                    };
                    over(&mut frame[(y * HD[0] + x) as usize], px);
                }
            }
        }
    }
    mirrored(&frame, HD, fault)
}

/// A module, the samples to look at, and how far in the cards are then.
type Way<'a> = (&'a Prepared, &'a [u64], &'a dyn Fn(u64) -> Option<f64>);

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn two_modules_made_by_others_come_out_as_their_numbers_say() {
    let Some(mut gpu) = gpu() else { return };
    let [cards, replay] = cards();
    assert_eq!((cards.samples(), replay.samples()), (0..360, 0..600));
    let now = |n: u64| Some(n as f64 / 60.0);
    let slowed = |n: u64| {
        let t = n as f64 / 60.0;
        (1.0..9.0).contains(&t).then_some((t - 1.0) * 0.75)
    };
    let ways: [Way; 2] = [
        (&cards, &[0, 7, 29, 30, 44, 61, 83, 119, 120, 359], &now),
        (
            &replay,
            &[59, 60, 71, 100, 139, 170, 219, 539, 540],
            &slowed,
        ),
    ];
    let (mut worst, mut most, mut frames) = (0.0f64, 0, 0);
    for (module, samples, time) in ways {
        for n in samples {
            let expected = match time(*n) {
                Some(t) => three_cards(t, Fault::None),
                None => vec![[0.0; 4]; (HD[0] * HD[1]) as usize],
            };
            let frame = drawn(&mut gpu, &planned(module, *n));
            let off = apart(&wide(&frame), &expected);
            assert!(off <= 2e-3, "sample {n}: {off}");
            worst = worst.max(off);
            let bytes = expected.iter().map(|px| light_to_bytes(*px));
            let bytes = encode_srgb(&frame).into_iter().zip(bytes);
            for (at, (px, expected)) in (0u32..).zip(bytes) {
                let off = px.into_iter().zip(expected).map(|(a, b)| a.abs_diff(b));
                let off = off.max().unwrap_or(0);
                assert!(off <= 1, "sample {n}, px {at}: {px:?}, not {expected:?}");
                most = most.max(off);
            }
            frames += 1;
        }
    }
    let seen = three_cards(61.0 / 60.0, Fault::None);
    // Upside down would not show: there is as much above the cards as below.
    for fault in [Fault::Canvas, Fault::Twice, Fault::Across] {
        assert!(apart(&seen, &three_cards(61.0 / 60.0, fault)) >= 0.05);
    }
    println!("two modules: off by {worst:.2e}, {most} of 255, in {frames} frames");
}

/// Nothing here fails for being slow: it is for the numbers it prints.
#[test]
fn what_a_frame_takes() {
    let Some(mut gpu) = gpu() else { return };
    let name = gpu.device.adapter_info().name;
    let least = |run: &mut dyn FnMut()| {
        let took = (0..10).map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1e3
        });
        took.fold(f64::INFINITY, f64::min)
    };
    let [cards, _] = cards();
    let (mut n, mut frame) = (61, Vec::new());
    let of_plan = least(&mut || drop(planned(&cards, 61)));
    let of_gpu = least(&mut || {
        frame = drawn(&mut gpu, &planned(&cards, n));
        n += 1;
    });
    let of_encoding = least(&mut || assert_eq!(encode_srgb(&frame).len(), frame.len()));
    println!(
        "a 1920 x 1080 frame of the cards on {name}: plan {of_plan:.3} ms, plan, draw and read back {of_gpu:.2} ms, encode {of_encoding:.2} ms"
    );
    for side in [[128, 128], HD, [4096, 4096]] {
        let inner = side.map(f64::from);
        let took = [side.map(|side| 1.0 / f64::from(side)), [1.0; 2]].map(|scale| {
            let placement = Placement {
                scale,
                ..at(4.0, 5.0)
            };
            let shown = plan(vec![
                on(side, vec![fill(inner, [1.0; 4], 0.0, 0.0)]),
                on([9, 9], vec![shows(0, placement)]),
            ]);
            least(&mut || {
                let frame = drawn(&mut gpu, &shown);
                // What takes no time may not have been done.
                assert!((frame[5 * 9 + 4][3] - 1.0).abs() < 1e-3);
            })
        });
        println!(
            "{side:?} px made one px on {name}: {:.2} ms; at its own size: {:.2} ms",
            took[0], took[1]
        );
    }
}
