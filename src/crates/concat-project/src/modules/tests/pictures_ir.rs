//! What the mask, the blur, the image and the text resolve to, and how a
//! mask is held against the size its picture turns out to have.

use super::dynamic::*;
use super::dynamic_ir::*;
use super::pictures::*;
use super::repeat::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::{
    InputSource, OverflowMode, PictureSource, ResolvedImage, ResolvedMask, ResolvedText,
    ScalarSource, resolve_ir,
};
use concat_core::mask::MaskShape;
use serde_json::{Value, json};

/// The [`poster`] with all of it on one stage.
fn hung() -> Value {
    with!(poster(), {"surfaces" => surface("stage", 300.0, 200.0),
        "nodes" => node!("surface.input", "ssurf", {"surfaceId": "stage"}),
        "nodes" => layers("stage", "ssurf", &["streak", "photo", "title"])})
}

#[test]
fn each_of_them_brings_all_it_needs() {
    let ir = resolve(&hung(), &[]);
    let numbers = |id: &str, names: &[&str]| -> Vec<Option<ScalarSource>> {
        let names = names.iter();
        names
            .map(|name| ir.effective_scalar(id, name).cloned())
            .collect()
    };
    let fixed = |values: &[f64]| -> Vec<Option<ScalarSource>> {
        values.iter().map(|value| Some(fixed(*value))).collect()
    };
    let box_ = [
        "centerX",
        "centerY",
        "width",
        "height",
        "rotationDeg",
        "feather",
        "roundness",
    ];
    assert_eq!(
        numbers("cut", &box_),
        fixed(&[50.0, 40.0, 60.0, 20.0, 30.0, 10.0, 0.5])
    );
    assert_eq!(
        numbers("streak", &["length", "angleDeg"]),
        fixed(&[18.0, -30.0])
    );
    let line = ["x", "y", "width", "height", "fontSize", "lineHeight"];
    assert_eq!(
        numbers("title", &line),
        fixed(&[4.0, 6.0, 180.0, 80.0, 24.0, 1.25])
    );
    // The colour is that of the parameter.
    assert_eq!(
        ir.input("title", "fill"),
        Some(&InputSource::Color([0.0, 0.0, 1.0, 1.0]))
    );
    let on = |id: &str| format!("{}/{id}", ir.root_digest);
    assert_eq!(
        ir.input("title", "surface"),
        Some(&InputSource::Surface(on("tile")))
    );

    let mask = ResolvedMask {
        shape: MaskShape::Rectangle,
        invert: false,
        feather_most: 10.0,
    };
    assert_eq!(ir.masks, BTreeMap::from([("cut".to_owned(), mask)]));
    let photo = ResolvedImage {
        resource_id: "clip".to_owned(),
        color_interpretation: ImageColor::Metadata,
    };
    assert_eq!(ir.images, BTreeMap::from([("photo".to_owned(), photo)]));
    let title = ResolvedText {
        content: "One\nTwo".to_owned(),
        font_ids: vec!["serif".to_owned(), "plain".to_owned()],
        align: TextAlign::Left,
        overflow: OverflowMode::Wrap,
    };
    assert_eq!(ir.texts.keys().collect::<Vec<_>>(), ["title"]);
    assert_eq!(*ir.texts["title"], title);

    // Whose picture each one is, and which node made it.
    let picture = |maker: &str, shows: PictureSource| InputSource::Picture {
        made_by: made_by(maker, "value"),
        shows,
    };
    let tile = || PictureSource::Surface(on("tile"));
    for (at, picture) in [
        (("cut", "picture"), picture("rect", tile())),
        (("streak", "picture"), picture("cut", tile())),
        (("comp", "items[0]"), picture("streak", tile())),
        (
            ("comp", "items[1]"),
            picture("photo", PictureSource::Image("photo".to_owned())),
        ),
        (("comp", "items[2]"), picture("title", tile())),
    ] {
        assert_eq!(ir.input(at.0, at.1), Some(&picture), "{at:?}");
    }
    let surface_of = |id: &str| {
        ir.occurrences
            .iter()
            .find(|o| o.identity == id)
            .unwrap()
            .surface_id
            .clone()
    };
    assert_eq!(
        ["title", "photo"].map(surface_of),
        [Some("tile".to_owned()), None]
    );

    // Every other name, each its own.
    let shapes = ["linear", "mirror", "circle", "rectangle", "heart", "star"].map(|name| {
        let def =
            with!(poster(), {"nodes.cut.shape" => json!(name), "nodes.cut.invert" => json!(true)});
        let mask = resolve(&def, &[]).masks["cut"];
        assert!(mask.invert);
        (mask.shape, mask.shape.name() == name)
    });
    assert_eq!(shapes, MaskShape::ALL.map(|shape| (shape, true)));
    let named = |field: &str, name: &str| resolve(&with!(poster(), {field => json!(name)}), &[]);
    let aligns = ["left", "center", "right"];
    assert_eq!(
        aligns.map(|name| named("nodes.title.align", name).texts["title"].align),
        [TextAlign::Left, TextAlign::Center, TextAlign::Right]
    );
    let overflows = ["wrap", "clip", "error"];
    assert_eq!(
        overflows.map(|name| named("nodes.title.overflow", name).texts["title"].overflow),
        [OverflowMode::Wrap, OverflowMode::Clip, OverflowMode::Error]
    );
    let colors = ["metadata", "srgb"].map(|name| {
        let ir = named("nodes.photo.colorInterpretation", name);
        ir.images["photo"].color_interpretation
    });
    assert_eq!(colors, [ImageColor::Metadata, ImageColor::Srgb]);
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_curve_drives_every_number_of_them() {
    let mut driven = 0;
    for (id, input, unit, low, high) in [
        ("cut", "centerX", "px", -50.0, 250.0),
        ("cut", "centerY", "px", -50.0, 250.0),
        ("cut", "width", "px", 1.0, 400.0),
        ("cut", "height", "px", 1.0, 400.0),
        ("cut", "rotationDeg", "deg", 0.0, 720.0),
        ("cut", "feather", "px", 0.0, 100.0),
        ("cut", "roundness", "unitless", 0.0, 1.0),
        ("streak", "length", "px", 2.0, 60.0),
        ("streak", "angleDeg", "deg", -90.0, 90.0),
        ("title", "x", "px", -200.0, 0.0),
        ("title", "y", "px", 0.0, 100.0),
        ("title", "width", "px", 1.0, 200.0),
        ("title", "height", "px", 1.0, 200.0),
        ("title", "fontSize", "px", 1.0, 40.0),
        ("title", "lineHeight", "unitless", 0.5, 2.0),
    ] {
        let path = format!("nodes.{id}.inputs.{input}");
        let def =
            with!(hung(), {"nodes" => moving("moves", unit, low, high), &path => out("moves")});
        let ir = resolve(&def, &[]);
        assert_eq!(
            ir.effective_scalar(id, input),
            Some(&sampled("moves")),
            "{id} {input}"
        );
        let most = if input == "feather" { 100.0 } else { 10.0 };
        assert_eq!(ir.masks["cut"].feather_most, most);
        driven += 1;
    }
    assert_eq!(driven, 7 + 2 + 6);
}

/// A mask whose side, feather and place its caller decides.
fn leaf() -> Value {
    let open = |id: &str, min: Value, default: f64| {
        with!(scalar(id, "px", false, [0.0, 0.0], 0.0), {"ty.min" => min, "ty.max" => json!(null),
            "default.value" => json!(default)})
    };
    json!({"schemaVersion": 1,
        "parameters": [scalar("side", "px", true, [10.0, 400.0], 100.0), open("soft", json!(0), 5.0),
            open("left", json!(null), 0.0)],
        "surfaces": [with!(surface("tile", 100.0, 100.0), {"width" => json!({"kind": "parameter", "parameterId": "side"})})],
        "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), glow()["nodes"][1],
            with!(mask("cut", out("rect")), {"inputs.feather" => par("soft"), "inputs.centerX" => par("left")})],
        "outputs": [output("pic", "cut", json!({"kind": "picture", "surfaceId": "tile"}))]})
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_feather_is_held_against_the_size_the_picture_has() {
    let moves = |high: f64| moving("moves", "px", 0.0, high);
    let capped = with!(leaf(), {"parameters.soft.ty.max" => json!(60)});
    // What it is, the called definition, the side and the feather it is given,
    // a node of the caller, and what the refusal says if there is one.
    type Row<'a> = (&'a str, &'a Value, f64, Value, Option<Value>, &'a str);
    let rows: [Row; 15] = [
        ("fixed, the width", &leaf(), 40.0, px(40.0), None, ""),
        (
            "fixed, over it",
            &leaf(),
            40.0,
            px(40.0_f64.next_up()),
            None,
            "40",
        ),
        ("fixed, the height", &leaf(), 300.0, px(100.0), None, ""),
        (
            "fixed, over the height",
            &leaf(),
            300.0,
            px(100.5),
            None,
            "100",
        ),
        // What only the caller knows is no fault of an open parameter.
        ("fixed, no bound", &leaf(), 400.0, px(5.0), None, ""),
        (
            "changes, no bound",
            &leaf(),
            400.0,
            out("moves"),
            Some(moves(5.0)),
            "upper bound",
        ),
        (
            "changes, as declared",
            &capped,
            60.0,
            out("moves"),
            Some(moves(5.0)),
            "",
        ),
        (
            "changes, over it",
            &capped,
            59.0,
            out("moves"),
            Some(moves(5.0)),
            "60",
        ),
        // A curve that stands still is one number.
        (
            "held",
            &leaf(),
            40.0,
            out("moves"),
            Some(curve(
                "moves",
                "px",
                vec![key(0.0, 0.0), key(1.0, 80.0)],
                frac(0.5),
            )),
            "",
        ),
        (
            "held, over it",
            &leaf(),
            39.0,
            out("moves"),
            Some(curve(
                "moves",
                "px",
                vec![key(0.0, 0.0), key(1.0, 80.0)],
                frac(0.5),
            )),
            "39",
        ),
        (
            "own curve",
            &with!(leaf(), {"nodes" => moves(40.0), "nodes.cut.inputs.feather" => out("moves")}),
            40.0,
            px(0.0),
            None,
            "",
        ),
        (
            "own curve, over it",
            &with!(leaf(), {"nodes" => moves(40.5), "nodes.cut.inputs.feather" => out("moves")}),
            40.0,
            px(0.0),
            None,
            "40.5",
        ),
        ("nothing", &leaf(), 10.0, px(0.0), None, ""),
        ("the least side", &leaf(), 10.0, px(10.0), None, ""),
        ("over the least side", &leaf(), 10.0, px(11.0), None, "10"),
    ];
    let mut wrong = Vec::new();
    let mut met = |what: &str, root: &Value, below: &[&Value], place: &str, says: &str| {
        // The definition is fine: only what it is called with is not.
        assert_eq!(
            drafted(root, &closure(below)),
            ("accepted", String::new()),
            "{what}"
        );
        let made = resolved(root, below)
            .map(|_| ())
            .map_err(|e| (e.code(), e.to_string()));
        let expected = match &made {
            Ok(()) => says.is_empty(),
            Err((code, message)) => {
                !says.is_empty()
                    && *code == VALUE
                    && [place, says].iter().all(|part| message.contains(part))
            }
        };
        if !expected {
            wrong.push(format!("{what}: {made:?}"));
        }
    };
    for (what, leaf, side, soft, source, says) in &rows {
        let mut root = with!(film(), {"nodes.call.definitionDigest" => json!(parsed(leaf).digest()),
            "nodes.call.bindings" => json!({"side": px(*side), "soft": soft})});
        source
            .iter()
            .for_each(|node| set(&mut root, "nodes", node.clone()));
        met(what, &root, &[leaf], "node call/cut: input feather", says);
    }
    // A picture that a call hands out, by a node that is walked later.
    let digest = parsed(&card()).digest();
    let plain = node!("compound.call", "plain", {"definitionDigest": digest, "bindings": {}});
    let timed = timed("plain", &digest, envelope(&[ramp()]));
    for (call, handed) in [(plain, port("plain", "pic")), (timed, out("plain"))] {
        for (feather, says) in [(40.0, ""), (40.5, "40")] {
            let root = with!(poster(), {"nodes" => call.clone(), "nodes.plain.bindings" => json!({"wide": px(40.0)}),
                "nodes.cut.inputs.picture" => handed.clone(), "nodes.cut.inputs.feather" => px(feather)});
            met(
                "a call's",
                &root,
                &[&card()],
                "node cut: input feather",
                says,
            );
        }
    }
    // Any number has to be one a mask can hold.
    for (left, says) in [
        (1e36, ""),
        (1e41, "input centerX"),
        (-1e41, "input centerX"),
    ] {
        let root = with!(film(), {"nodes.call.definitionDigest" => json!(parsed(&leaf()).digest()),
            "nodes.call.bindings" => json!({"left": px(left)})});
        met("far off", &root, &[&leaf()], "node call/cut", says);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_mask_below_a_call_or_a_repeat_meets_the_size_it_has_there() {
    let called = |soft: f64| {
        with!(poster(), {"nodes" => node!("compound.call", "call", {"definitionDigest": parsed(&leaf()).digest(),
            "bindings": {"side": px(40.0), "soft": px(soft)}})})
    };
    // The index times the gain: another feather each time.
    let body = with!(body(), {"nodes" => with!(mask("cut", out("rect")), {"inputs.feather" => out("shift")}),
        "nodes.place.inputs.picture" => out("cut")});
    let repeated = |gain: f64| with!(parent(&body), {"nodes.rep.bindings.gain" => px(gain)});
    for (root, below, masks) in [
        (called(40.0), leaf(), [("call/cut", 40.0), ("cut", 10.0)]),
        (
            repeated(100.0),
            body.clone(),
            [("rep/0/cut", 0.0), ("rep/1/cut", 100.0)],
        ),
    ] {
        let ir = resolve(&root, &[&below]);
        let found = ir.masks.iter();
        let found: Vec<_> = found
            .map(|(at, mask)| (at.as_str(), mask.feather_most))
            .collect();
        assert_eq!(found, masks);
    }
    for (root, below, says) in [
        (
            called(40.5),
            leaf(),
            "node call/cut: input feather can be 40.5 px, more than the shorter side of its picture, 40.0 px",
        ),
        (
            repeated(100.5),
            body.clone(),
            "node rep/1/cut: input feather can be 100.5 px, more than the shorter side of its picture, 100.0 px",
        ),
    ] {
        // Neither definition is at fault, only the two together.
        assert_eq!(
            drafted(&root, &closure(&[&below])),
            ("accepted", String::new())
        );
        let refused = resolved(&root, &[&below]).unwrap_err();
        assert_eq!(
            (refused.code(), refused.to_string().as_str()),
            (VALUE, says)
        );
    }
}

#[test]
fn a_native_picture_keeps_what_its_feather_can_be() {
    let open = |feather: Value| {
        with!(poster(), {"nodes.cut.inputs.picture" => out("photo"), "nodes.cut.inputs.feather" => feather,
            "outputs.pic.node" => json!("rect")})
    };
    // How large the image is only its bytes say, so this waits until then.
    for (feather, most) in [(px(1e6), 1e6), (par("soft"), 10.0), (out("m"), 300.0)] {
        let ir = resolve(
            &with!(open(feather), {"nodes" => moving("m", "px", 0.0, 300.0)}),
            &[],
        );
        assert_eq!(ir.masks["cut"].feather_most, most);
        let InputSource::Picture { shows, .. } = ir.input("cut", "picture").unwrap() else {
            panic!("no picture");
        };
        assert_eq!(*shows, PictureSource::Image("photo".to_owned()));
    }
    // No size could make up for a feather that has no upper bound.
    let shot = with!(leaf(), {"resources" => json!([clip()]), "nodes" => video("shot"), "nodes.cut.inputs.picture" => out("shot"),
        "outputs.pic.node" => json!("rect")});
    let root = |soft: Value| {
        with!(film(), {"nodes.call.definitionDigest" => json!(parsed(&shot).digest()), "nodes" => moving("m", "px", 0.0, 5.0),
            "nodes.call.bindings" => json!({"soft": soft})})
    };
    assert_eq!(
        resolve(&root(px(5.0)), &[&shot]).masks["call/cut"].feather_most,
        5.0
    );
    let refused = resolved(&root(out("m")), &[&shot]).unwrap_err();
    assert_eq!(refused.code(), VALUE);
    assert!(
        refused.to_string().contains("node call/cut: input feather"),
        "{refused}"
    );
}

/// The engine's mask against plain geometry, at every pixel of a picture
/// that is not square.
#[test]
fn a_mask_covers_the_pixels_it_names() {
    let (wide, high) = (160.0, 90.0);
    let mask = |shape: MaskShape, invert: bool| ResolvedMask {
        shape,
        invert,
        feather_most: 0.0,
    };
    let numbers = |[x, y, w, h, turn, feather]: [f64; 6]| {
        move |input: &str| match input {
            "centerX" => x,
            "centerY" => y,
            "width" => w,
            "height" => h,
            "rotationDeg" => turn,
            "feather" => feather,
            "roundness" => 0.75,
            other => panic!("{other}"),
        }
    };
    let cover = |mask: &ResolvedMask, of: [f64; 6], x: f64, y: f64| {
        let (made, pixel) = mask.over(numbers(of), (wide, high)).unwrap();
        let [u, v, w, h, pixel] = [x / wide, y / high, wide, high, pixel].map(|v| v as f32);
        f64::from(made.coverage(u, v, w, h, pixel))
    };
    let mut wrong = Vec::new();
    for turn in [0.0, 30.0, 90.0, -135.0] {
        let of = [100.0, 40.0, 50.0, 24.0, turn, 0.0];
        // Clockwise as it is seen: y runs down.
        let (sin, cos) = f64::to_radians(turn).sin_cos();
        for (shape, inner) in [
            (MaskShape::Linear, (|_, y| -y) as fn(f64, f64) -> f64),
            (MaskShape::Mirror, |_, y: f64| 12.0 - y.abs()),
            // Its corners are turned by 0.75 of half the height, 9 px.
            (MaskShape::Rectangle, |x: f64, y: f64| {
                let (x, y) = (x.abs() - 16.0, y.abs() - 3.0);
                9.0 - if x.min(y) > 0.0 { x.hypot(y) } else { x.max(y) }
            }),
            (MaskShape::Circle, |x: f64, y: f64| {
                12.0 * (1.0 - (x / 25.0).hypot(y / 12.0))
            }),
        ] {
            for at in 0..(160 * 90) {
                let (x, y) = (f64::from(at % 160) + 0.5, f64::from(at / 160) + 0.5);
                let (dx, dy) = (x - 100.0, y - 40.0);
                // How far inside the edge; near it neither answer is wrong.
                let depth = inner(dx * cos + dy * sin, dy * cos - dx * sin);
                if depth.abs() < 1.0 {
                    continue;
                }
                let kept = f64::from(u8::from(depth > 0.0));
                for invert in [false, true] {
                    let kept = if invert { 1.0 - kept } else { kept };
                    if (cover(&mask(shape, invert), of, x, y) - kept).abs() > 0.01 {
                        wrong.push(format!("{shape:?} {turn} {invert} at {x}, {y}"));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{}: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(9)]
    );
    // One px of the picture, whichever of its sides is the shorter.
    let middle = numbers([45.0, 45.0, 9.0, 9.0, 0.0, 0.0]);
    let pixels = [(160.0, 90.0), (90.0, 160.0)].map(|size| {
        let made = mask(MaskShape::Heart, false).over(middle, size);
        made.unwrap().1
    });
    assert_eq!(pixels, [1.0 / 90.0; 2]);
    // The soft edge is half as wide as the feather: 20 px for 40, half of
    // them on either side. One under 2 px changes nothing.
    let edge = |feather: f64, off: f64| {
        cover(
            &mask(MaskShape::Rectangle, false),
            [80.0, 45.0, 60.0, 80.0, 0.0, feather],
            110.0 + off,
            45.0,
        )
    };
    assert_eq!([edge(40.0, -10.0), edge(40.0, 10.0)], [1.0, 0.0]);
    assert!(
        (edge(40.0, 0.0) - 0.5).abs() < 1e-4 && edge(40.0, -9.0) < 1.0 && edge(40.0, 9.0) > 0.0
    );
    assert_eq!(
        [-0.25, 0.0, 0.25].map(|off| edge(0.0, off)),
        [-0.25, 0.0, 0.25].map(|off| edge(2.0, off))
    );
    let refused = |of: [f64; 6]| {
        mask(MaskShape::Star, false)
            .over(numbers(of), (wide, high))
            .unwrap_err()
            .code()
    };
    assert_eq!(refused([0.0, 0.0, 1.0, 1.0, 0.0, 90.5]), VALUE);
    assert_eq!(refused([0.0, 0.0, 1.0, 1.0, 1e39, 0.0]), VALUE);
}

#[test]
fn the_picture_nodes_survive_publication_and_the_package() {
    let limits = Limits::default();
    let below = BTreeMap::new();
    let def = with!(hung(), {"nodes.title.content" => json!("e\u{301} \u{1f600}\n"), "outputs.pic.node" => json!("comp"),
        "outputs.pic.ty.surfaceId" => json!("stage"), "nodes" => moving("grow", "px", 0.0, 90.0),
        "nodes.cut.inputs.feather" => out("grow")});
    let mut ws = Workspace::new("ws", 1, limits.clone());
    for resource in &parsed(&def).resources {
        ws.resources_mut()
            .ingest(resource.clone(), resource.id.as_bytes(), &limits)
            .unwrap();
    }
    let draft = ws.create_draft(&owner(), &parsed(&def), &below).unwrap();
    let evidence = ws.validate_draft(&owner(), &draft, &below).unwrap();
    let to = target("team", "poster", vec![owner()]);
    ws.publish(&owner(), &draft, &evidence, &to, "op", None, &below)
        .unwrap();
    let digest = parsed(&def).digest();
    let record = ws.read_published(&owner(), &digest).unwrap();
    let text = build_package(
        &record.definition,
        &record.closure,
        &record.resources,
        &limits,
    )
    .unwrap()
    .text;
    let reopened = parse_package(&text, &limits).unwrap();
    assert_eq!(reopened.definition.digest(), digest);
    let ir = resolve_ir(&reopened.definition, &reopened.closure, &limits).unwrap();
    assert_eq!(ir, resolve(&def, &[]));
    assert_eq!(ir.texts["title"].content, "e\u{301} \u{1f600}\n");
    assert_eq!(ir.masks["cut"].feather_most, 90.0);
}
