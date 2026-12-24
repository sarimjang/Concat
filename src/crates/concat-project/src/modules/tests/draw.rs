//! What there is to draw at a frame: the pictures the nodes become, the ones
//! that are left out, and what cannot be drawn.

use super::dynamic::*;
use super::pictures::*;
use super::repeat::*;
use super::sample::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::{Prepared, SampleContext, VisualError};
use concat_core::picture::{Layer, Picture, PicturePlan, Placement as Place, Source};
use serde_json::{Value, json};

const STAGE: [u32; 2] = [240, 100];
const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

fn ready(root: &Value, below: &[&Value]) -> Prepared {
    prepare(context(&plain(1)), root, below, Vec::new()).unwrap()
}

fn planned(prepared: &Prepared, n: u64) -> PicturePlan {
    let made = prepared.plan(n).unwrap_or_else(|e| panic!("{e}"));
    let (sample, plan) = made.unwrap_or_else(|| panic!("{n} is not a sample"));
    assert_eq!(prepared.sample(n), Ok(Some(sample)));
    assert_eq!(plan.check(), Ok(()));
    plan
}

fn at(x: f64, y: f64) -> Place {
    Place {
        position: [x, y],
        ..Place::IDENTITY
    }
}

fn fill(size: [f64; 2], color: [f64; 4], x: f64, y: f64) -> Layer {
    Layer {
        source: Source::Fill { size, color },
        placement: at(x, y),
        opacity: 1.0,
    }
}

fn shows(picture: usize, placement: Place, opacity: f64) -> Layer {
    Layer {
        source: Source::Picture(picture),
        placement,
        opacity,
    }
}

fn on(size: [u32; 2], layers: Vec<Layer>) -> Picture {
    Picture { size, layers }
}

/// The 50 x 50 rectangle `card` every [`stage`] has.
fn card_alone() -> Picture {
    on(STAGE, vec![fill([50.0, 50.0], RED, 0.0, 0.0)])
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn a_group_is_a_picture_and_what_only_hands_one_on_is_not() {
    let child = with!(stage("card", Vec::new()), {"nodes.card.inputs.x" => px(7.5)});
    let digest = parsed(&child).digest();
    let call = node!("compound.call", "plain", {"definitionDigest": digest, "bindings": {}});
    let turned = json!({"positionX": 3, "positionY": -4, "pivotX": 5, "pivotY": 6, "scale": 1.5, "rotationDeg": 30});
    let mut group = layers("stage", "ssurf", &["show", "card", "again"]);
    group["items"][1]["placement"] = turned;
    let last =
        json!({"picture": port("plain", "pic"), "placement": group["items"][0]["placement"]});
    group["items"].as_array_mut().unwrap().push(last);
    let nodes = vec![
        opacity("dim", out("card"), num(0.25)),
        window("show", out("dim"), frac(0.0), frac(1.0), Value::Null),
        timed("again", &digest, plain(1)),
        call,
        group,
    ];
    let made = ready(&stage("comp", nodes), &[&child]);
    let from_child = || on(STAGE, vec![fill([50.0, 50.0], RED, 7.5, 0.0)]);
    let placed = Place {
        position: [3.0, -4.0],
        pivot: [5.0, 6.0],
        scale: [1.5, 1.5],
        rotation_deg: 30.0,
    };
    let expected = PicturePlan {
        size: STAGE,
        pictures: vec![
            card_alone(),
            on(STAGE, vec![shows(0, Place::IDENTITY, 0.25)]),
            // Two calls of one definition are two pictures.
            from_child(),
            from_child(),
            on(
                STAGE,
                vec![
                    shows(1, Place::IDENTITY, 1.0),
                    shows(0, placed, 1.0),
                    shows(2, Place::IDENTITY, 1.0),
                    shows(3, Place::IDENTITY, 1.0),
                ],
            ),
        ],
        output: Some(4),
    };
    assert_eq!(planned(&made, 0), expected);
    assert_eq!(made.plan(30), Ok(None), "the module is over");
}

// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn a_list_draws_each_item_where_its_place_node_puts_it() {
    let input = |name: &str| format!("nodes.place.inputs.{name}");
    let body = with!(body(), {
        &input("positionY") => px(-2.5), &input("pivotX") => px(10.0), &input("pivotY") => px(20.0),
        &input("scaleX") => num(-0.5), &input("scaleY") => num(2.0), &input("rotationDeg") => deg(90.0)});
    let made = ready(&parent(&body), &[&body]);
    let placed = |x: f64| Place {
        position: [x, -2.5],
        pivot: [10.0, 20.0],
        scale: [-0.5, 2.0],
        rotation_deg: 90.0,
    };
    let tile = || on([100, 100], vec![fill([100.0, 100.0], RED, 0.0, 0.0)]);
    let list = vec![shows(0, placed(0.0), 1.0), shows(1, placed(120.0), 1.0)];
    let expected = PicturePlan {
        size: STAGE,
        pictures: vec![tile(), tile(), on(STAGE, list)],
        output: Some(2),
    };
    assert_eq!(planned(&made, 0), expected);
}

// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn a_picture_used_over_and_over_is_there_once() {
    let ids: Vec<String> = (0..250).map(|at| format!("n{at:03}")).collect();
    let mut nodes = Vec::new();
    let mut below = "card";
    for id in &ids {
        nodes.push(with!(layers("stage", "ssurf", &[below, below]), {"id" => json!(id)}));
        below = id;
    }
    let plan = planned(&ready(&stage(below, nodes), &[]), 0);
    assert_eq!((plan.pictures.len(), plan.output), (251, Some(250)));
    for (at, picture) in plan.pictures.iter().enumerate().skip(1) {
        let twice = vec![shows(at - 1, Place::IDENTITY, 1.0); 2];
        assert_eq!(picture.layers, twice);
    }
}

/// Every way to show nothing: the nodes that make a picture `none`, and the
/// definition they call.
fn nothing() -> Vec<(&'static str, Vec<Value>)> {
    let child = parsed(&stage("card", Vec::new())).digest();
    let rectangle = |edit: &str, value: Value| {
        let path = format!("inputs.{edit}");
        let node = rectangle("none", "stage", "ssurf");
        vec![with!(node, {path.as_str() => value})]
    };
    let late = with!(timed("none", &child, plain(1)), {"callerStart" => wide(1, 2)});
    let clear = json!({"kind": "literalColor", "rgba": [1, 1, 1, 0]});
    vec![
        (
            "a window that is shut",
            vec![window(
                "none",
                out("card"),
                frac(0.5),
                frac(1.0),
                Value::Null,
            )],
        ),
        ("a call that is not on yet", vec![late]),
        ("no opacity", vec![opacity("none", out("card"), num(0.0))]),
        ("a clear colour", rectangle("fill", clear)),
        ("past the right edge", rectangle("x", px(241.0))),
        ("above the top edge", rectangle("y", px(-51.0))),
        ("no width to speak of", rectangle("width", px(1e-6))),
    ]
}

// spectra-scenario: composition-evaluation / Group opacity oracle
#[test]
fn what_shows_nothing_is_left_out_all_the_way_up() {
    let child = stage("card", Vec::new());
    for (what, nodes) in nothing() {
        let beside = |mut nodes: Vec<Value>| {
            nodes.push(layers("stage", "ssurf", &["none", "card"]));
            planned(&ready(&stage("comp", nodes), &[&child]), 0)
        };
        let plan = beside(nodes.clone());
        let output = plan.output.expect("the card is there");
        let [layer] = &plan.pictures[output].layers[..] else {
            panic!("{what}: {:?}", plan.pictures[output].layers);
        };
        let Source::Picture(card) = layer.source else {
            panic!("{what}: {layer:?}");
        };
        assert_eq!(plan.pictures[card], card_alone(), "{what}");

        // Alone it leaves the frame transparent, through whatever takes it.
        let mut alone = nodes;
        alone.push(opacity("dim", out("none"), num(0.5)));
        alone.push(window(
            "show",
            out("dim"),
            frac(0.0),
            frac(1.0),
            Value::Null,
        ));
        alone.push(layers("stage", "ssurf", &["show", "show"]));
        let made = ready(&stage("comp", alone), &[&child]);
        let plan = planned(&made, 0);
        assert_eq!((plan.output, plan.size), (None, STAGE), "{what}");
    }
}

fn refused(prepared: &Prepared, n: u64) -> (&'static str, String) {
    let refusal = prepared.plan(n).expect_err("it cannot be drawn");
    (refusal.code(), refusal.to_string())
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn what_nothing_draws_yet_is_refused_at_every_frame() {
    let drawn_by = |made: &str, nodes: Vec<Value>| {
        let mut root = stage(made, nodes);
        for face in ["serif", "plain"] {
            let digest = sha256_hex(face.as_bytes());
            let face = json!({"id": face, "blobDigest": digest, "kind": "fontFace", "packing": "allowed", "faceIndex": 0});
            root["resources"].as_array_mut().unwrap().push(face);
        }
        root["parameters"] = json!([{"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 1, 1]}}]);
        root
    };
    let with_film = |root: &Value, below: &[&Value]| {
        prepare(context(&plain(1)), root, below, proven(footage(24, 24))).unwrap()
    };
    let clip = || shot("n", wide(1, 1), wide(1, 1));
    for (kind, node) in [
        ("source.image", image("n")),
        ("source.video", clip()),
        ("text.basic", text("n", "stage", "ssurf")),
        ("picture.shapeMask", mask("n", out("card"))),
        ("effect.motionBlur", blur("n", out("card"))),
    ] {
        // Behind a window that never opens, and one call down.
        let hidden = window("show", out("n"), frac(1.0), frac(1.0), Value::Null);
        let group = layers("stage", "ssurf", &["card", "show"]);
        let child = drawn_by("comp", vec![node.clone(), hidden, group]);
        let call = timed("call", &parsed(&child).digest(), plain(1));
        let made = with_film(&stage("call", vec![call]), &[&child]);
        let told = made.check_drawable().expect_err(kind);
        assert_eq!(told.code(), "unsupportedCapability");
        let told = told.to_string();
        assert!(
            told.contains("node call/n") && told.contains(kind),
            "{told}"
        );
        for n in [0, 29, 30, u64::MAX] {
            assert_eq!(refused(&made, n), ("unsupportedCapability", told.clone()));
        }
        assert!(made.sample(0).is_ok(), "it can still be sampled");

        // One the output does not use is no reason to refuse.
        let unused = with_film(&drawn_by("card", vec![node]), &[]);
        assert_eq!(unused.check_drawable(), Ok(()));
        assert_eq!(planned(&unused, 0).pictures, [card_alone()]);
    }
    // Of two the first in the order of the IR, not of the drawing.
    let two = vec![
        blur("a", out("card")),
        mask("b", out("a")),
        opacity("c", out("b"), num(1.0)),
    ];
    let (_, told) = refused(&ready(&stage("c", two), &[]), 0);
    assert!(told.contains("node a: effect.motionBlur"), "{told}");
}

// spectra-scenario: composition-evaluation / Affine or profile unsupported
#[test]
fn a_place_past_what_numbers_hold_is_told_with_its_node() {
    let input = |name: &str| format!("nodes.place.inputs.{name}");
    let refuses = |made: Result<Prepared, VisualError>, named: &str| {
        let (code, told) = refused(&made.unwrap(), 0);
        assert_eq!(code, "numericRepresentability", "{told}");
        assert!(
            told.contains("sample 0: ") && told.contains(named),
            "{told}"
        );
    };
    let made =
        |root: &Value, below: &[&Value]| prepare(context(&plain(1)), root, below, Vec::new());
    // 100 px of tile at that scale are still a number, and the 120 px the pivot
    // of the second item is at are not.
    let far = with!(body(), {&input("pivotX") => out("shift"), &input("scaleX") => num(1.7e306)});
    refuses(made(&parent(&far), &[&far]), "node rep/1/place");
    // And so it is where the picture shows nothing at that frame.
    let hidden = window("show", out("rect"), frac(0.5), frac(1.0), Value::Null);
    let far = with!(far, {"nodes" => hidden, &input("picture") => out("show")});
    refuses(made(&parent(&far), &[&far]), "node rep/1/place");

    let mut group = layers("stage", "ssurf", &["card", "card"]);
    group["items"][1]["placement"]["scale"] = json!(1e307);
    group["items"][1]["placement"]["pivotY"] = json!(-1e10);
    let (code, told) = refused(&ready(&stage("comp", vec![group]), &[]), 0);
    assert_eq!(code, "numericRepresentability");
    assert!(told.contains("node comp: items[1]"), "{told}");

    let wide = with!(stage("card", Vec::new()), {
        "nodes.card.inputs.x" => px(1e308), "nodes.card.inputs.width" => px(1e308)});
    refuses(made(&wide, &[]), "node card");
}

// spectra-scenario: composition-evaluation / Shared explicit sample context
#[test]
fn a_plan_follows_the_sample_and_the_binding() {
    let nodes = vec![
        curve(
            "slide",
            "px",
            vec![key(0.0, 0.0), key(1.0, 60.0)],
            Value::Null,
        ),
        with!(rectangle("moves", "stage", "ssurf"), {"inputs.x" => out("slide")}),
    ];
    let made = ready(&stage("moves", nodes), &[]);
    for (n, x) in [(0, 0.0), (15, 30.0), (29, 58.0)] {
        let plan = planned(&made, n);
        assert_eq!(
            plan.pictures,
            [on(STAGE, vec![fill([50.0, 50.0], RED, x, 0.0)])]
        );
    }
    let card = card();
    let bound = SampleContext {
        bindings: BTreeMap::from([(
            "wide".to_owned(),
            Binding::LiteralScalar {
                value: 120.0,
                unit: Unit::Px,
            },
        )]),
        extent: [120, 100],
        ..context(&plain(1))
    };
    let plan = planned(&prepare(bound, &card, &[], Vec::new()).unwrap(), 0);
    let tile = on([120, 100], vec![fill([120.0, 100.0], RED, 0.0, 0.0)]);
    assert_eq!((plan.size, plan.pictures), ([120, 100], vec![tile]));
}
