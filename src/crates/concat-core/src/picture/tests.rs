//! Plans, where their layers land and how they are drawn, without a GPU.
//! What is expected is worked out here from the definitions, never by the
//! functions under test.

use super::*;

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];
const ALL: Budget = Budget {
    bytes: 1 << 34,
    reads: 1 << 40,
};

fn at(x: f64, y: f64) -> Placement {
    Placement {
        position: [x, y],
        ..Placement::IDENTITY
    }
}

fn fill(size: [f64; 2], placement: Placement) -> Layer {
    Layer {
        source: Source::Fill { size, color: RED },
        placement,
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

fn picture(size: [u32; 2], layers: Vec<Layer>) -> Picture {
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

fn schedule(plan: &PicturePlan, budget: Budget) -> Result<Schedule, Refusal> {
    plan.schedule(budget, 16_384, 1 << 30)
}

/// The same numbers on every run (SplitMix64).
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn from(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }
    fn pair(&mut self, low: f64, high: f64) -> [f64; 2] {
        [self.from(low, high), self.from(low, high)]
    }
    /// Any turn; one in two is a quarter turn or none.
    fn turn(&mut self) -> f64 {
        let quarter = (self.from(-6.0, 7.0)).floor() * 90.0;
        if self.unit() < 0.5 {
            quarter
        } else {
            self.from(-720.0, 720.0)
        }
    }
    fn placement(&mut self, reach: f64) -> Placement {
        let scale = [(); 2].map(|()| {
            let size = 10f64.powf(self.from(-2.0, 1.0));
            if self.unit() < 0.5 { size } else { -size }
        });
        Placement {
            position: self.pair(-reach, reach),
            pivot: self.pair(-reach, reach),
            scale,
            rotation_deg: self.turn(),
        }
    }
}

/// Where a point of the source goes, one factor of the matrix at a time.
fn moved(p: &Placement, [u, v]: [f64; 2]) -> [f64; 2] {
    let (u, v) = (u - p.pivot[0], v - p.pivot[1]);
    let (u, v) = (u * p.scale[0], v * p.scale[1]);
    let (sin, cos) = p.rotation_deg.to_radians().sin_cos();
    let (x, y) = (cos * u - sin * v, sin * u + cos * v);
    [
        x + p.pivot[0] + p.position[0],
        y + p.pivot[1] + p.position[1],
    ]
}

/// How far `point` is inside the left, right, top and bottom edge of a placed
/// source: along the way from each edge to the one across from it.
fn inside(p: &Placement, [w, h]: [f64; 2], point: [f64; 2]) -> [f64; 4] {
    let corner = moved(p, [0.0, 0.0]);
    let far = moved(p, [w, h]);
    // The way of a side is taken before it is moved: of a short one far from
    // the origin little would be left.
    let unmoved = Placement {
        position: [0.0; 2],
        pivot: [0.0; 2],
        ..*p
    };
    let along = |to: [f64; 2]| {
        let way = moved(&unmoved, to);
        let length = way[0].hypot(way[1]);
        way.map(|part| part / length)
    };
    let (across, down) = (along([w, 0.0]), along([0.0, h]));
    let from = |start: [f64; 2], end: [f64; 2], way: [f64; 2]| {
        (end[0] - start[0]) * way[0] + (end[1] - start[1]) * way[1]
    };
    [
        from(corner, point, across),
        from(point, far, across),
        from(corner, point, down),
        from(point, far, down),
    ]
}

fn coverage([l, r, t, b]: [f64; 4]) -> f64 {
    let overlap = |p: f64, q: f64| (p.min(0.5) + q.min(0.5)).clamp(0.0, 1.0);
    overlap(l, r) * overlap(t, b)
}

fn on(line: &Line, [x, y]: [f64; 2]) -> f64 {
    line.constant + x * line.x + y * line.y
}

#[test]
fn quarter_turns_are_exact() {
    for turn in -9..=9 {
        let expected = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
        let expected = expected[usize::try_from(i32::rem_euclid(turn, 4)).unwrap()];
        let degrees = f64::from(turn) * 90.0;
        assert_eq!(sin_cos_deg(degrees), expected, "{degrees}");
    }
    for degrees in [33.3, 217.0, -45.0, 89.999, 1e-300] {
        assert_eq!(sin_cos_deg(degrees), degrees.to_radians().sin_cos());
    }
    // Whole turns are taken off before anything is rounded.
    assert_eq!(sin_cos_deg(360.0 * 1e6 + 30.0), sin_cos_deg(30.0));
    let quarter = Placement {
        pivot: [2.0, 5.0],
        rotation_deg: 90.0,
        ..at(10.0, 20.0)
    };
    // The pivot goes to 12, 25; x turns to y, and y to -x.
    assert_eq!(quarter.matrix(), [0.0, -1.0, 1.0, 0.0, 17.0, 23.0]);
}

/// 4,000 placements from fixed dice: the matrix, how far a point is inside
/// each edge, and which point of the source it shows.
#[test]
fn a_layer_lands_where_its_matrix_puts_it() {
    let (mut dice, mut worst) = (Dice(7), [0.0f64; 3]);
    let sources = [[7u32, 300], [64, 1], [1, 40], [23, 17]];
    for case in 0..4_000 {
        let source = sources[case % sources.len()];
        let size = source.map(f64::from);
        let placement = dice.placement(200.0);
        let point = dice.pair(-300.0, 300.0);
        let near = |a: f64, b: f64| (a - b).abs() / (1.0 + a.abs().max(b.abs()));
        let [a, b, c, d, e, f] = placement.matrix();
        let to = moved(&placement, point);
        worst[0] = worst[0]
            .max(near(a * point[0] + b * point[1] + e, to[0]))
            .max(near(c * point[0] + d * point[1] + f, to[1]));

        let layer = shows(0, placement);
        // A canvas that no layer here can miss: what it is over is not asked.
        let canvas = [4096, 4096];
        let shifted = Layer {
            placement: Placement {
                position: placement.position.map(|x| x + 2048.0),
                ..placement
            },
            ..layer
        };
        let Some(cover) = shifted.cover(canvas, |_| Some(source)).unwrap() else {
            assert!(coverage(inside(&shifted.placement, size, [2048.0; 2])) == 0.0);
            continue;
        };
        let point = point.map(|x| x + 2048.0);
        let expected = inside(&shifted.placement, size, point);
        for (line, expected) in cover.edges.iter().zip(expected) {
            worst[1] = worst[1].max(near(on(line, point), expected));
        }
        let reading = cover.reading.expect("it shows a picture");
        let from = reading.at.map(|line| on(&line, point));
        let back = moved(&shifted.placement, from);
        worst[2] = worst[2]
            .max(near(back[0], point[0]))
            .max(near(back[1], point[1]));
        let width = shifted.placement.scale.map(|s| (1.0 / s.abs()).max(1.0));
        assert_eq!(reading.width, width);
    }
    println!("matrix, edges, source: {worst:?}");
    assert!(worst.iter().all(|worst| *worst < 1e-9), "{worst:?}");
}

/// 3,000 layers from fixed dice, each held against all 700 px of a canvas.
#[test]
fn no_pixel_a_layer_touches_is_left_out() {
    let (mut dice, canvas) = (Dice(11), [28u32, 25]);
    let (mut seen, mut left_out) = (0, 0);
    for _ in 0..3_000 {
        let size = [dice.from(0.2, 40.0), dice.from(0.2, 40.0)];
        let placement = dice.placement(30.0);
        let cover = fill(size, placement).cover(canvas, |_| None).unwrap();
        let [x0, y0, x1, y1] = cover.map_or([0; 4], |cover| cover.pixels);
        assert!(x1 <= canvas[0] && y1 <= canvas[1]);
        for y in 0..canvas[1] {
            for x in 0..canvas[0] {
                let centre = [f64::from(x) + 0.5, f64::from(y) + 0.5];
                let covered = coverage(inside(&placement, size, centre));
                let held = (x0..x1).contains(&x) && (y0..y1).contains(&y);
                assert!(
                    held || covered < 1e-9,
                    "{placement:?} {size:?}: {x},{y} is covered by {covered}"
                );
            }
        }
        if cover.is_some() {
            seen += 1;
        } else {
            left_out += 1;
        }
    }
    assert!(seen > 500 && left_out > 500, "{seen} {left_out}");
}

#[test]
fn a_scale_past_all_bounds_still_lands_on_the_canvas() {
    let huge = |scale: f64, pivot: [f64; 2]| {
        let placement = Placement {
            pivot,
            scale: [scale; 2],
            ..at(5.0, 6.0)
        };
        let cover = shows(0, placement).cover([40, 30], |_| Some([20, 10]));
        cover.unwrap().expect("it is on the canvas")
    };
    // About a point inside it covers all; about a corner only what is on one
    // side of where that goes: 5, 6 and 25, 16.
    for scale in [1e300, -1e300] {
        assert_eq!(huge(scale, [8.0, 4.0]).pixels, [0, 0, 40, 30], "{scale}");
    }
    assert_eq!(huge(1e300, [0.0, 0.0]).pixels, [4, 5, 40, 30]);
    assert_eq!(huge(1e300, [20.0, 10.0]).pixels, [0, 0, 26, 17]);
    assert_eq!(huge(-1e300, [0.0, 0.0]).pixels, [0, 0, 6, 7]);
    let cover = huge(1e300, [20.0, 10.0]);
    // Of the right edge 25 px from the left: 1 px before it is 1 px inside.
    assert_eq!(on(&cover.edges[1], [24.0, 0.0]), 1.0);
    assert_eq!(on(&cover.edges[3], [0.0, 17.0]), -1.0);
    // The constant of an edge is held to 2^20; nothing nearer is changed.
    assert_eq!(cover.edges[0].constant, 1_048_576.0);
    let reading = cover.reading.unwrap();
    assert_eq!(reading.at.map(|line| on(&line, [3.0, 9.0])), [20.0, 10.0]);
}

#[test]
fn a_layer_nobody_would_see_is_left_out() {
    let sizes = |of: usize| (of == 0).then_some([100u32, 100]);
    let lands = |layer: Layer| layer.cover([200, 200], sizes).unwrap().is_some();
    let scaled = |x: f64, y: f64| Placement {
        scale: [x, y],
        ..at(3.0, 4.0)
    };
    assert!(lands(shows(0, at(0.0, 0.0))));
    assert!(!lands(shows(1, at(0.0, 0.0))), "a transparent picture");
    for opacity in [0.0, -0.0] {
        let faded = Layer {
            opacity,
            ..shows(0, at(0.0, 0.0))
        };
        assert!(!lands(faded));
    }
    let clear = Layer {
        source: Source::Fill {
            size: [9.0, 9.0],
            color: [1.0, 1.0, 1.0, 0.0],
        },
        ..fill([9.0, 9.0], at(0.0, 0.0))
    };
    assert!(!lands(clear));
    // 100 px at 2^-22 are 0.00002384 px: 1/65536 is 0.00001526.
    let least = 1.0 / 65_536.0 / 100.0;
    for (scale, seen) in [
        (0.0, false),
        (1e-9, false),
        (least * 0.999, false),
        (-least * 0.999, false),
        (least * 1.001, true),
        (-least * 1.001, true),
        (2f64.powi(-22), true),
    ] {
        assert_eq!(lands(shows(0, scaled(scale, 1.0))), seen, "{scale}");
        assert_eq!(lands(shows(0, scaled(1.0, scale))), seen, "{scale}");
    }
    assert!(!lands(fill([1e-6, 9.0], at(0.0, 0.0))));
    // Half a px past the box may still be tinted, and no more.
    for (x, seen) in [
        (-100.0, true),
        (-100.4, true),
        (-100.5, false),
        (1e39, false),
        (-1e39, false),
        (200.4, true),
        (200.5, false),
    ] {
        assert_eq!(lands(shows(0, at(x, 0.0))), seen, "{x}");
        assert_eq!(lands(shows(0, at(0.0, x))), seen, "{x}");
    }
}

#[test]
fn a_place_past_what_numbers_hold_is_refused() {
    let cover = |placement: Placement| {
        let layer = shows(0, placement);
        layer.cover([9, 9], |_| Some([100, 100])).map(drop)
    };
    let scaled = |scale: f64, pivot: f64| Placement {
        pivot: [pivot, 0.0],
        scale: [scale, 1.0],
        ..Placement::IDENTITY
    };
    assert_eq!(cover(scaled(1e300, 1.0)), Ok(()));
    // Of the matrix, then of the far edge alone.
    assert_eq!(cover(scaled(1e300, 1e10)), Err(Unrepresentable));
    assert_eq!(cover(scaled(1e307, 0.0)), Err(Unrepresentable));
    assert!(!scaled(1e300, 1e10).is_finite());
    assert!(scaled(1e307, 0.0).is_finite());
    for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let base = Placement::IDENTITY;
        let turned = Placement {
            rotation_deg: wrong,
            ..base
        };
        for placement in [at(wrong, 0.0), at(0.0, wrong), scaled(wrong, 0.0), turned] {
            assert!(!placement.is_finite(), "{placement:?}");
            assert_eq!(cover(placement), Err(Unrepresentable));
        }
    }
    // So it is even where nothing of it would be seen.
    let hidden = Layer {
        opacity: 0.0,
        ..shows(0, scaled(1e300, 1e10))
    };
    let sizes = |_: usize| Some([100, 100]);
    assert_eq!(hidden.cover([9, 9], sizes), Err(Unrepresentable));
}

#[test]
fn what_is_not_a_plan_is_refused() {
    let small = || picture([4, 4], vec![fill([2.0, 2.0], at(1.0, 1.0))]);
    let good = plan(vec![
        small(),
        picture([4, 4], vec![shows(0, Placement::IDENTITY)]),
    ]);
    assert_eq!(good.check(), Ok(()));
    let empty = PicturePlan {
        output: None,
        ..good.clone()
    };
    assert_eq!(empty.check(), Ok(()));
    type Fault = (&'static str, fn(&mut PicturePlan));
    fn first(plan: &mut PicturePlan) -> &mut Layer {
        &mut plan.pictures[0].layers[0]
    }
    fn filled(plan: &mut PicturePlan, wide: f64, blue: f64, alpha: f64) {
        first(plan).source = Source::Fill {
            size: [wide, 2.0],
            color: [0.0, 0.0, blue, alpha],
        };
    }
    let faults: [Fault; 21] = [
        ("itself", |p| {
            p.pictures[1].layers[0].source = Source::Picture(1)
        }),
        ("a later one", |p| first(p).source = Source::Picture(1)),
        ("none at all", |p| first(p).source = Source::Picture(7)),
        ("no such output", |p| p.output = Some(2)),
        ("output of another size", |p| p.size = [4, 5]),
        ("no width", |p| p.pictures[0].size = [0, 4]),
        ("no height", |p| p.pictures[0].size = [4, 0]),
        ("no frame", |p| (p.output, p.size) = (None, [0, 4])),
        ("position", |p| first(p).placement.position[1] = f64::NAN),
        ("pivot", |p| first(p).placement.pivot[0] = f64::INFINITY),
        ("scale", |p| first(p).placement.scale[1] = f64::NEG_INFINITY),
        ("turn", |p| first(p).placement.rotation_deg = f64::NAN),
        ("fill of no width", |p| filled(p, 0.0, 1.0, 1.0)),
        ("fill of less", |p| filled(p, -1.0, 1.0, 1.0)),
        ("endless fill", |p| filled(p, f64::INFINITY, 1.0, 1.0)),
        ("colour above 1", |p| filled(p, 1.0, 1.001, 1.0)),
        ("colour below 0", |p| filled(p, 1.0, -0.001, 1.0)),
        ("alpha that is none", |p| filled(p, 1.0, 1.0, f64::NAN)),
        ("opacity above 1", |p| first(p).opacity = 1.001),
        ("opacity below 0", |p| first(p).opacity = -0.001),
        ("opacity that is none", |p| first(p).opacity = f64::NAN),
    ];
    for (what, break_it) in faults {
        // Nor is it where the frame does not use it.
        for output in [good.output, None] {
            let mut wrong = PicturePlan {
                output,
                ..good.clone()
            };
            break_it(&mut wrong);
            if output.is_none() && what == "output of another size" {
                continue;
            }
            let refused = wrong.check();
            assert!(matches!(refused, Err(Refusal::Invalid(_))), "{what}");
            assert_eq!(schedule(&wrong, ALL).map(drop), refused, "{what}");
        }
    }
}

/// `steps` as `canvas<source`, a new or cleared canvas led by `+`, and what
/// is let go of after `|`.
fn told(schedule: &Schedule) -> String {
    let step = |step: &Step| match step {
        Step::Finish(dropped) => format!("|{dropped:?}"),
        Step::Draw(draw) => {
            let opens = if draw.opens.is_some() { "+" } else { "" };
            let source = draw.source.map_or("fill".to_owned(), |of| of.to_string());
            format!("{opens}{}<{source}", draw.canvas)
        }
    };
    let steps: Vec<String> = schedule.steps.iter().map(step).collect();
    steps.join(" ")
}

const HD: [u32; 2] = [1920, 1080];
const HD_BYTES: u64 = 1920 * 1080 * 8;

/// A composite of `count` pictures of its own size, one fill each.
fn tiles(count: usize) -> PicturePlan {
    let tile = |_| picture(HD, vec![fill([10.0, 10.0], at(0.0, 0.0))]);
    let mut pictures: Vec<Picture> = (0..count).map(tile).collect();
    let layers = (0..count).map(|of| shows(of, Placement::IDENTITY));
    pictures.push(picture(HD, layers.collect()));
    plan(pictures)
}

#[test]
fn a_hundred_full_size_pictures_take_two_canvases() {
    let made = schedule(&tiles(100), ALL).unwrap();
    let canvases = made.steps.iter().filter_map(|step| match step {
        Step::Draw(draw) => Some(draw.canvas),
        Step::Finish(_) => None,
    });
    assert_eq!(canvases.max(), Some(1));
    // Each tile, and then at once the layer that takes it.
    assert!(told(&made).starts_with("+0<fill +1<0 +0<fill 1<0 +0<fill 1<0"));
    // A layer of a tile is its 2,073,600 px and 4 reads for each. Of those 25
    // go into the 2^28 that are sent off at once, so a hundred take 4 goes.
    let sent = made
        .steps
        .iter()
        .filter(|step| matches!(step, Step::Finish(_)));
    assert_eq!((sent.count(), made.steps.len()), (3, 203));
    assert_eq!(made.output, Some(1));
    // 1920 px are 15,360 bytes, already 60 times 256. The frame is read back
    // beside its own canvas and the one tile that is kept for another.
    assert_eq!(made.bytes, 3 * HD_BYTES);
}

#[test]
fn sources_are_drawn_when_first_needed_and_let_go_when_last_used() {
    let [a, b, c] = [[8, 8], [8, 4], [8, 8]];
    // 0 is used by 1 twice and by 2; 3 by nobody.
    let shared = plan(vec![
        picture(a, vec![fill([1.0, 1.0], at(0.0, 0.0))]),
        picture(
            b,
            vec![
                fill([1.0, 1.0], at(0.0, 0.0)),
                shows(0, at(0.0, 0.0)),
                shows(0, at(1.0, 0.0)),
            ],
        ),
        picture(c, vec![shows(1, at(0.0, 0.0)), shows(0, at(0.0, 0.0))]),
        picture(a, vec![fill([1.0, 1.0], at(0.0, 0.0))]),
        picture(
            a,
            vec![
                shows(2, at(0.0, 0.0)),
                shows(2, at(99.0, 0.0)),
                fill([1.0, 1.0], at(0.0, 0.0)),
            ],
        ),
    ]);
    let made = schedule(&shared, ALL).unwrap();
    // The layer of 4 off its canvas is neither drawn nor waited for: 2 is
    // done with after one use, and its canvas, not 0's, is still 4's source.
    assert_eq!(told(&made), "+0<fill +1<fill 0<1 0<1 +2<0 2<1 +1<2 1<fill");
    assert_eq!(made.output, Some(1));
}

#[test]
fn a_canvas_that_would_not_fit_waits_for_those_let_go() {
    // Of three sizes, so that no canvas can serve twice.
    let sizes = [[32u32, 8], [32, 16], [32, 24]];
    let mut pictures: Vec<Picture> = sizes
        .iter()
        .map(|size| picture(*size, vec![fill([4.0, 4.0], at(0.0, 0.0))]))
        .collect();
    let layers = (0..3).map(|of| shows(of, Placement::IDENTITY)).collect();
    pictures.push(picture([32, 32], layers));
    let stack = plan(pictures);
    let of = |rows: u64| rows * 32 * 8;
    // All at once: 8 + 16 + 24 + 32 rows, and 32 to read back.
    let roomy = schedule(&stack, ALL).unwrap();
    assert_eq!(told(&roomy), "+0<fill +1<0 +2<fill 1<2 +3<fill 1<3");
    assert_eq!(roomy.bytes, of(8 + 16 + 24 + 32 + 32));
    let tight = |rows: u64| {
        schedule(
            &stack,
            Budget {
                bytes: of(rows),
                ..ALL
            },
        )
    };
    // One row less and the last canvases have to go before the read back.
    let one_less = tight(111).unwrap();
    assert_eq!(
        told(&one_less),
        "+0<fill +1<0 +2<fill 1<2 +3<fill 1<3 |[0, 2, 3]"
    );
    assert_eq!(one_less.bytes, of(80));
    // The least it can be done in is the frame and its read back.
    let least = tight(64).unwrap();
    assert_eq!(
        told(&least),
        "+0<fill +1<0 +2<fill 1<2 |[0, 2] +3<fill 1<3 |[3]"
    );
    assert_eq!(least.bytes, of(64));
    let refused = |rows: u64| match tight(rows) {
        Err(Refusal::Limit(why)) => why,
        other => panic!("{other:?}"),
    };
    for rows in [63, 1, 0] {
        let why = refused(rows);
        let (needed, allowed) = (of(64).to_string(), of(rows).to_string());
        assert!(why.contains(&needed) && why.contains(&allowed), "{why}");
    }
}

#[test]
fn a_row_is_read_back_in_whole_steps_of_256_bytes() {
    let made = |size: [u32; 2]| {
        let only = picture(size, vec![fill([1.0, 1.0], at(0.0, 0.0))]);
        schedule(&plan(vec![only]), ALL).unwrap().bytes
    };
    assert_eq!(made([32, 3]), 32 * 3 * 8 + 256 * 3);
    assert_eq!(made([33, 3]), 33 * 3 * 8 + 512 * 3);
}

#[test]
fn work_is_counted_by_px_and_what_is_read_for_them() {
    let reads = |layer: Layer| {
        let below = picture([100, 60], vec![fill([100.0, 60.0], at(0.0, 0.0))]);
        let over = picture([400, 300], vec![layer]);
        let made = schedule(&plan(vec![below, over]), ALL).unwrap();
        made.reads
    };
    // The box of a fill with the px on its edges: 5 to 16 and 6 to 27.
    assert_eq!(reads(fill([10.0, 20.0], at(5.5, 6.5))), 11 * 21);
    let below = 100 * 60;
    // At its own size 2 x 2 px for each of 102 x 62 px.
    assert_eq!(
        reads(shows(0, at(20.0, 30.0))),
        below + 102 * 62 + 102 * 62 * 4
    );
    let sized = |scale: [f64; 2], rotation_deg: f64| {
        let placement = Placement {
            pivot: [50.0, 30.0],
            scale,
            rotation_deg,
            ..at(150.0, 120.0)
        };
        reads(shows(0, placement))
    };
    // 1/2.5 takes ceil(2.5) + 1 px on an axis, and 1/100 all 100 there are.
    assert_eq!(sized([0.4, 0.4], 0.0), below + 42 * 26 + 42 * 26 * 16);
    assert_eq!(sized([0.01, 1.0], 0.0), below + 2 * 62 + 2 * 62 * 100 * 2);
    // Turned, a line of 300 x 3 px takes far fewer px than its box: from
    // 92.87 to 307.13 across, and from 42.87 to 257.13 down.
    let turned = sized([3.0, 0.05], 45.0);
    assert_eq!(turned, below + 216 * 216 + 303 * 6 * 2 * 21);
    let limit = |reads: u64| {
        let tiles = tiles(2);
        tiles
            .schedule(Budget { reads, ..ALL }, 4096, 1 << 30)
            .map(drop)
    };
    let needed = schedule(&tiles(2), ALL).unwrap().reads;
    assert_eq!(limit(needed), Ok(()));
    let Err(Refusal::Limit(why)) = limit(needed - 1) else {
        panic!("one read more than allowed");
    };
    let told = format!("needs to read {needed} px, and {} are", needed - 1);
    assert!(why.contains(&told), "{why}");
}

#[test]
fn a_canvas_past_all_bounds_is_refused_and_not_counted_wrong() {
    let size = [u32::MAX; 2];
    let shown = |scale: f64| Layer {
        source: Source::Picture(0),
        placement: Placement {
            scale: [scale; 2],
            ..Placement::IDENTITY
        },
        opacity: 1.0,
    };
    let fill = Layer {
        source: Source::Fill {
            size: [1e9; 2],
            color: [1.0; 4],
        },
        placement: Placement::IDENTITY,
        opacity: 1.0,
    };
    for scale in [0.99, 1.0, 100.0] {
        let layers = [vec![fill], vec![shown(scale)]];
        let plan = PicturePlan {
            size,
            pictures: layers.map(|layers| Picture { size, layers }).into(),
            output: Some(1),
        };
        let refused = plan.schedule(ALL, 4096, u64::MAX);
        assert!(matches!(refused, Err(Refusal::Limit(_))), "{refused:?}");
    }
}

/// How many px one px reads at most along each axis, in each step that shows
/// a canvas: as wide a part as it takes in, or all there is.
fn read_by_one(schedule: &Schedule) -> Vec<[f64; 2]> {
    let mut sizes = BTreeMap::new();
    let mut read = Vec::new();
    for step in &schedule.steps {
        let Step::Draw(draw) = step else { continue };
        if let Some(size) = draw.opens {
            sizes.insert(draw.canvas, size);
        }
        if let (Some(reading), Some(from)) = (draw.cover.reading, draw.source) {
            let all = sizes[&from].map(f64::from);
            read.push([0, 1].map(|axis| (reading.width[axis].ceil() + 1.0).min(all[axis])));
        }
    }
    read
}

/// A picture of that size made smaller by `by` on a canvas of 64 x 64 px.
fn shrunk(source: [u32; 2], by: [f64; 2]) -> PicturePlan {
    let small = Placement {
        scale: by.map(|by| 1.0 / by),
        ..at(10.25, 10.25)
    };
    let below = picture(source, vec![fill(source.map(f64::from), at(0.0, 0.0))]);
    plan(vec![below, picture([64, 64], vec![shows(0, small)])])
}

#[test]
fn no_more_is_read_of_a_picture_than_it_has() {
    // A hundred icons that have all but gone are no reason to refuse a frame.
    let mut icons = shrunk([8, 6], [1000.0; 2]);
    icons.pictures[1].layers = vec![icons.pictures[1].layers[0]; 100];
    let few = Budget {
        reads: 8 * 6 + 100 * (4 + 4 * 8 * 6),
        ..ALL
    };
    assert_eq!(schedule(&icons, few).map(|made| made.reads), Ok(few.reads));
}

#[test]
fn a_picture_that_all_but_goes_is_made_smaller_in_two_steps() {
    let sizes = |made: &Schedule| -> Vec<[u32; 2]> {
        let draws = made.steps.iter().filter_map(|step| match step {
            Step::Draw(draw) => draw.opens,
            Step::Finish(_) => None,
        });
        draws.collect()
    };
    let tiny = shrunk([3000, 2000], [1000.0; 2]);
    let made = schedule(&tiny, ALL).unwrap();
    assert_eq!(told(&made), "+0<fill +1<0 +2<1");
    // 128 times 3 px across and 2 down, of 7.8125 px each; then the 128 that
    // one px takes in.
    assert_eq!(sizes(&made), [[3000, 2000], [384, 256], [64, 64]]);
    assert_eq!(read_by_one(&made), [[9.0, 9.0], [129.0, 129.0]]);
    let first = 384 * 256 * (1 + 9 * 9);
    assert_eq!(
        made.reads,
        3000 * 2000 + first + 5 * 4 * (1 + 129 * 129),
        "the first step counts as well"
    );
    let Step::Draw(draw) = &made.steps[1] else {
        panic!("it is a layer")
    };
    assert_eq!((draw.ink, draw.cover.pixels), ([1.0; 4], [0, 0, 384, 256]));
    let reading = draw.cover.reading.unwrap();
    for px in [[0.5, 0.5], [383.5, 255.5], [100.5, 7.5]] {
        assert!(draw.cover.edges.iter().all(|edge| on(edge, px) >= 0.5));
        let middle = reading.at.map(|line| on(&line, px));
        assert_eq!(middle, px.map(|px| px * 7.8125));
    }
    // All three canvases are there at once, and no more has to be.
    let needed = (3000 * 2000 + 384 * 256 + 64 * 64) * 8;
    let with = |bytes: u64| schedule(&tiny, Budget { bytes, ..ALL }).map(drop);
    assert_eq!(with(needed), Ok(()));
    assert!(matches!(with(needed - 1), Err(Refusal::Limit(_))));

    // Every layer has one of its own, and lets go of it at once.
    let mut twice = tiny;
    twice.pictures[1].layers = vec![twice.pictures[1].layers[0]; 2];
    let made = schedule(&twice, ALL).unwrap();
    assert_eq!(told(&made), "+0<fill +1<0 +2<1 +1<0 2<1");

    // Only the axis that needs it, and at 128 none does.
    for (source, by, first, reads) in [
        ([3000, 90], [500.0, 2.0], [768, 90], [129.0, 3.0]),
        ([90, 3000], [500.0, 500.0], [90, 768], [90.0, 129.0]),
        ([3000, 20], [9e6, 9e6], [128, 20], [128.0, 20.0]),
        ([4096, 4096], [129.0, 128.0], [4064, 4096], [129.0, 129.0]),
    ] {
        let mut plan = shrunk(source, by);
        plan.pictures[1].layers[0].placement.position = [1.0, 1.0];
        let made = schedule(&plan, ALL);
        if by == [9e6, 9e6] {
            // Too small to be there at all.
            assert_eq!(made.unwrap().output, None);
            continue;
        }
        let made = made.unwrap();
        assert_eq!(sizes(&made)[1], first, "{source:?} {by:?}");
        assert_eq!(read_by_one(&made)[1], reads, "{source:?} {by:?}");
    }
    let made = schedule(&shrunk([4096, 4096], [128.0; 2]), ALL).unwrap();
    assert_eq!(read_by_one(&made), [[129.0, 129.0]]);
}

/// 4,000 layers from fixed dice: what one px reads nothing does in parallel,
/// and a device that is at one px for some 50 ms is taken for hung.
#[test]
fn no_px_ever_reads_more_than_129_by_129() {
    let mut dice = Dice(77);
    let (mut most, mut drawn, mut in_two) = ([0.0f64; 2], 0, 0);
    for case in 0..4_000 {
        let top = if case % 4 == 0 { 131_072.0f64 } else { 4096.0 };
        let source = [(); 2].map(|()| top.powf(dice.unit()).round() as u32);
        let scale = [(); 2].map(|()| {
            let size = 10f64.powf(dice.from(-6.0, 1.0));
            if dice.unit() < 0.5 { size } else { -size }
        });
        let placement = Placement {
            pivot: source.map(|side| f64::from(side) / 2.0),
            scale,
            rotation_deg: dice.turn(),
            ..at(0.0, 0.0)
        };
        // Its middle is on the canvas, so that it is seen if it is there.
        let position = [0, 1].map(|axis| dice.from(20.0, 300.0) - placement.pivot[axis]);
        let layer = shows(
            0,
            Placement {
                position,
                ..placement
            },
        );
        let below = picture(source, vec![fill([1.0; 2], at(0.0, 0.0))]);
        let shown = plan(vec![below, picture([320, 320], vec![layer])]);
        let every = Budget {
            bytes: u64::MAX,
            reads: u64::MAX,
        };
        let read = read_by_one(&shown.schedule(every, u32::MAX, 1 << 30).unwrap());
        drawn += usize::from(!read.is_empty());
        in_two += usize::from(read.len() >= 2);
        for [across, down] in read {
            most = [most[0].max(across), most[1].max(down)];
        }
    }
    println!("{drawn} of 4000 are seen, {in_two} in two steps: {most:?} px at most");
    assert_eq!(most, [129.0; 2]);
    assert!(drawn > 2000 && in_two > 500);

    // Rounded, these would take in a hair more than 128 px, and so read 130.
    for (side, scale) in [(2614, 0.000818907804131599), (2811, 0.006392298114549982)] {
        let mut plan = shrunk([side, 1], [1.0; 2]);
        plan.pictures[1].layers[0].placement.scale[0] = scale;
        let read = read_by_one(&schedule(&plan, ALL).unwrap());
        assert_eq!(read[1][0], 129.0, "{side} {scale}");
    }

    // Past 128 x 128 px a side one canvas between is not enough.
    let long = shrunk([32_768, 1], [32_768.0, 1.0]);
    let made = long.schedule(ALL, 32_768, 1 << 30).unwrap();
    assert_eq!(told(&made), "+0<fill +1<0 +2<1 +3<2");
    let read = read_by_one(&made).into_iter().map(|[across, _]| across);
    assert_eq!(read.collect::<Vec<_>>(), [129.0, 3.0, 128.0]);
}

#[test]
fn work_is_sent_off_before_it_takes_too_long() {
    // The most one layer of a 4096 px picture on as large a canvas can take.
    let side = [4096, 4096];
    let shrunk = Placement {
        scale: [0.999; 2],
        ..at(1.0, 1.0)
    };
    let mut pictures = vec![picture(side, vec![fill([9.0, 9.0], at(0.0, 0.0))])];
    pictures.push(picture(side, vec![shows(0, shrunk); 4]));
    let made = schedule(&plan(pictures), ALL).unwrap();
    assert_eq!(told(&made), "+0<fill +1<0 |[] 1<0 |[] 1<0 |[] 1<0");
    let one = (made.reads - 10 * 10) / 4;
    assert!((150_000_000..180_000_000).contains(&one), "{one}");
}

#[test]
fn a_canvas_or_buffer_the_device_has_no_room_for_is_refused() {
    let refused =
        |plan: &PicturePlan, side: u32, buffer: u64| match plan.schedule(ALL, side, buffer) {
            Err(Refusal::Limit(why)) => why,
            other => panic!("{other:?}"),
        };
    let wide = plan(vec![
        picture([70, 2], vec![fill([9.0, 9.0], at(0.0, 0.0))]),
        picture([50, 40], vec![shows(0, Placement::IDENTITY)]),
    ]);
    assert!(wide.schedule(ALL, 70, 512 * 40).is_ok());
    let why = refused(&wide, 69, 1 << 30);
    assert!(why.contains("70") && why.contains("69"), "{why}");
    let why = refused(&wide, 70, 512 * 40 - 1);
    assert!(why.contains("20480") && why.contains("20479"), "{why}");
    // A frame with nothing on it is held to the same, or a module would be
    // refused only once something shows.
    let blank = PicturePlan {
        output: None,
        ..wide.clone()
    };
    assert!(blank.schedule(ALL, 50, 512 * 40).is_ok());
    refused(&blank, 49, 1 << 30);
    refused(&blank, 50, 512 * 40 - 1);
    // What the frame does not reach is never made.
    let mut unused = wide;
    unused.pictures[1].layers = vec![fill([9.0, 9.0], at(0.0, 0.0))];
    assert!(unused.schedule(ALL, 50, 1 << 30).is_ok());
}

#[test]
fn a_picture_with_nothing_on_it_is_transparent_all_the_way_up() {
    let hidden = plan(vec![
        picture([9, 9], vec![fill([1.0, 1.0], at(50.0, 0.0))]),
        picture([9, 9], vec![shows(0, Placement::IDENTITY)]),
        picture([9, 9], vec![shows(1, Placement::IDENTITY)]),
    ]);
    for plan in [
        hidden.clone(),
        PicturePlan {
            output: None,
            ..hidden.clone()
        },
        plan(vec![picture([9, 9], Vec::new())]),
    ] {
        let made = schedule(&plan, Budget { bytes: 0, reads: 0 }).unwrap();
        assert_eq!((made.steps, made.output, made.bytes), (Vec::new(), None, 0));
    }
}

#[test]
fn a_fill_is_decoded_and_multiplied_once() {
    let over = |opacity: f64| {
        let layer = Layer {
            source: Source::Fill {
                size: [2.0, 2.0],
                color: [0.5, 0.04, 1.0, 0.5],
            },
            opacity,
            ..fill([2.0, 2.0], at(0.0, 0.0))
        };
        let made = schedule(&plan(vec![picture([4, 4], vec![layer])]), ALL).unwrap();
        let Step::Draw(draw) = &made.steps[0] else {
            panic!("one layer")
        };
        draw.ink
    };
    let half = ((0.5f64 + 0.055) / 1.055).powf(2.4);
    let expected = [half * 0.5, 0.04 / 12.92 * 0.5, 0.5, 0.5];
    assert_eq!(over(1.0), expected);
    assert_eq!(over(0.25), expected.map(|c| c * 0.25));
}

#[test]
fn every_byte_goes_through_linear_light_and_back() {
    let greys: Vec<[f32; 4]> = (0..=255u8)
        .map(|n| srgb_to_linear(f64::from(n) / 255.0) as f32)
        .map(|c| [c, c, c, 1.0])
        .collect();
    let bytes = encode_srgb(&greys);
    for (n, byte) in (0..=255u8).zip(bytes) {
        assert_eq!(byte, [n, n, n, 255]);
    }
    assert_eq!(srgb_to_linear(0.04045), 0.04045 / 12.92);
    assert_eq!(linear_to_srgb(0.0031308), 0.0031308 * 12.92);
    assert!((srgb_to_linear(0.5) - 0.214_041_140_482_232_55).abs() < 1e-15);
    // 1.055 - 0.055 is not quite 1 in f64.
    assert_eq!([-1.0, 2.0].map(linear_to_srgb), [0.0, 1.055 - 0.055]);
}

#[test]
fn alpha_is_divided_out_and_nothing_is_left_of_none() {
    let one = |pixel: [f32; 4]| encode_srgb(&[pixel])[0];
    // Half of linear .5: the light is .5, which is 188 and not 128.
    assert_eq!(one([0.25, 0.25, 0.0, 0.5]), [188, 188, 0, 128]);
    assert_eq!(one([0.5, 0.5, 0.5, 1.0]), [188, 188, 188, 255]);
    // More light than alpha is all there can be of it.
    assert_eq!(one([0.6, 0.0, 0.0, 0.5]), [255, 0, 0, 128]);
    // An alpha of less than half a byte takes the colour with it.
    let least = 0.5 / 255.0;
    assert_eq!(one([0.0019, 0.0019, 0.0019, 0.0019]), [0; 4]);
    assert_eq!(one([0.002, 0.0, 0.002, 0.002]), [255, 0, 255, 1]);
    assert!(0.0019 < least && 0.002 > least);
    assert_eq!(one([0.3, 0.3, 0.3, 0.0]), [0; 4]);
    assert_eq!(one([1.5, 0.0, 0.0, 1.5]), [255, 0, 0, 255]);
}
