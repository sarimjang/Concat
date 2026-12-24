//! One scene of every kind of node, frame by frame, against the rows of
//! `showreel.tsv`, which `showreel.py` beside it works out by itself.

use super::dynamic::*;
use super::pictures::*;
use super::repeat::*;
use super::sample::*;
use super::timed::*;
use crate::visual_runtime::{Prepared, PresentedStream, Ratio128, Sample, SampleContext, Time128};
use serde_json::{Value, json};

/// A bezier whose x is its own parameter.
fn ease(at: f64, value: f64, y1: f64, y2: f64) -> Value {
    eased(at, value, [1.0 / 3.0, y1, 2.0 / 3.0, y2])
}

fn on(id: &str, unit: &str, low: f64, high: f64, phase: &str) -> Value {
    curve(id, unit, vec![key(0.0, low), key(1.0, high)], out(phase))
}

fn tile() -> Value {
    let turned = with!(place("place", out("dim"), out("onto"), out("shift")), {
        "inputs.positionY" => px(8.0), "inputs.pivotX" => px(25.0), "inputs.pivotY" => px(25.0),
        "inputs.scaleX" => out("grow"), "inputs.scaleY" => out("grow"), "inputs.rotationDeg" => out("turn")});
    json!({"schemaVersion": 1, "surfaces": [surface("tile", 50.0, 50.0)],
        "parameters": [surface_param("target"), scalar("index", "unitless", true, [0.0, 9.0], 0.0),
            scalar("lag", "fraction", false, [0.0, 1.0], 0.0)],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "tile"}), rectangle("rect", "tile", "surf"),
            node!("parameter.ref", "onto", {"parameterId": "target"}), node!("phase.module", "now", {}),
            stagger("late", out("now"), par("index"), par("lag"), frac(0.5)),
            on("slide", "px", -40.0, 0.0, "late"),
            curve("grow", "unitless", vec![key(0.0, 0.5), ease(1.0, 1.0, 0.0, 1.0)], out("late")),
            on("turn", "deg", 90.0, 0.0, "late"), on("fade", "unitless", 0.0, 1.0, "late"),
            node!("scalar.mulAdd", "shift", {"inputs": {"x": par("index"), "gain": px(70.0), "offset": out("slide")}}),
            opacity("dim", out("rect"), out("fade")), turned],
        "outputs": [output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))]})
}

fn dot() -> Value {
    let round = with!(rectangle("round", "stage", "ssurf"), {"inputs.width" => out("grow")});
    let show = window("show", out("round"), frac(0.25), frac(0.75), Value::Null);
    stage("show", vec![moving("grow", "px", 5.0, 50.0), round, show])
}

/// `node` with its first item at `x`, `y`, turned about a pivot.
fn first_at(mut node: Value, id: &str, placement: Value) -> Value {
    node["id"] = json!(id);
    node["items"][0]["placement"] = placement;
    node
}

fn reel(dot: &Value) -> Value {
    let half = with!(shot("shot", wide(2, 1), wide(3, 2)), {
        "sourceSpan.start" => wide(1, 2), "moduleStart" => wide(1, 4)});
    let title = with!(text("title", "tile", "surf"), {
        "inputs.fill" => json!({"kind": "literalColor", "rgba": [0, 0, 1, 1]}), "inputs.fontSize" => out("size")});
    let cut = with!(mask("cut", out("mix")), {"inputs.centerX" => out("across"), "inputs.width" => par("room"),
        "inputs.height" => px(30.0), "inputs.rotationDeg" => out("spin"), "inputs.feather" => out("soft")});
    let streak = with!(blur("streak", out("cut")), {"inputs.length" => out("length"), "inputs.angleDeg" => out("angle")});
    let corner = json!({"positionX": 20, "positionY": 0, "pivotX": 0, "pivotY": 0, "scale": 0.25, "rotationDeg": 0});
    let mix = first_at(layers("tile", "surf", &["shot", "title"]), "mix", corner);
    let straight = json!({"positionX": 0, "positionY": 0, "pivotX": 0, "pivotY": 0, "scale": 1, "rotationDeg": 0});
    let all = first_at(layers("tile", "surf", &["streak", "dot"]), "all", straight);
    let speed = Ratio128::new(2, 1).unwrap();
    let dot = with!(timed("dot", &parsed(dot).digest(), plays(t(1, 1), speed)), {"callerStart" => wide(1, 2)});
    json!({"schemaVersion": 1, "surfaces": [surface("tile", 200.0, 100.0)], "resources": poster()["resources"],
        "parameters": [scalar("room", "px", false, [10.0, 80.0], 10.0)],
        "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), half, title, cut, streak, mix, all, dot,
            moving("across", "px", 50.0, 150.0), moving("spin", "deg", 0.0, 360.0), moving("soft", "px", 0.0, 40.0),
            moving("length", "px", 2.0, 30.0), moving("angle", "deg", -45.0, 45.0), moving("size", "px", 12.0, 48.0)],
        "outputs": [picture("pic", "all", "tile")]})
}

/// The whole scene, with every definition it calls.
fn showreel() -> (Value, Vec<Value>) {
    let (tile, dot) = (tile(), dot());
    let reel = reel(&dot);
    let inner = stage(
        "dim",
        vec![
            moving("fade", "unitless", 1.0, 0.0),
            opacity("dim", out("card"), out("fade")),
        ],
    );
    let call = |id: &str, of: &Value| {
        node!("compound.call", id, {
        "definitionDigest": parsed(of).digest(), "bindings": {}})
    };
    let outer =
        with!(stage("inner", vec![call("inner", &inner)]), {"outputs.pic.port" => json!("pic")});
    let half = Ratio128::new(1, 2).unwrap();
    let played = with!(timed("reel", &parsed(&reel).digest(), plays(t(2, 1), half)), {
        "callerStart" => wide(1, 1), "bindings.room" => out("room")});
    let turned = json!({"positionX": 10, "positionY": 5, "pivotX": 100, "pivotY": 50, "scale": 0.5, "rotationDeg": 15});
    let mut comp = layers("stage", "ssurf", &["list", "reel", "outer"]);
    comp["items"][1]["placement"] = turned;
    comp["items"][2]["picture"] = port("outer", "pic");
    let root = stage(
        "top",
        vec![
            curve(
                "lead",
                "unitless",
                vec![key(0.0, 0.2), ease(0.5, 1.0, 0.1, 0.9), key(1.0, 0.4)],
                Value::Null,
            ),
            moving("lag", "fraction", 0.05, 0.15),
            moving("room", "px", 20.0, 60.0),
            node!("compound.repeat", "rep", {"count": num(3.0), "definitionDigest": parsed(&tile).digest(),
            "outputPort": "item", "indexParameterId": "index", "bindings": {"target": out("ssurf"), "lag": out("lag")}}),
            node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")}),
            played,
            call("outer", &outer),
            comp,
            opacity("top", out("comp"), out("lead")),
        ],
    );
    (root, vec![tile, dot, reel, inner, outer])
}

fn prepared() -> Prepared {
    let (root, below) = showreel();
    let context = SampleContext {
        caller_placement: t(1, 2),
        ..at_rate(&envelope(&[bend(), scaled(&bend(), wide(8, 1))]), 2)
    };
    // Every two frames are decoded in the other order.
    let swapped = (0..60_i64).map(|i| i ^ 1);
    let mut footage = PresentedStream {
        time_base: Ratio128::new(1, 90_000).unwrap(),
        frames: swapped
            .map(|i| Some(1000 + 3600 * i + 600 * (i % 3)))
            .collect(),
        ..footage(1, 0)
    };
    footage.terminal[0].ticks = 4000;
    let below: Vec<&Value> = below.iter().collect();
    prepare(context, &root, &below, proven(footage)).unwrap_or_else(|e| panic!("{e}"))
}

fn exact(time: Time128) -> String {
    format!("{}/{}", time.num(), time.den())
}

/// A sample as the rows of the table that are about it.
fn rows(made: &Prepared, sample: &Sample) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = |node: &str, known: Vec<(String, String)>| {
        let known: Vec<String> = known
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        rows.push(format!("{}\t{node}\t{}", sample.n, known.join("\t")));
    };
    let frames: Vec<String> = sample
        .frames
        .iter()
        .map(|frame| frame.ordinal.to_string())
        .collect();
    let frames = if frames.is_empty() {
        "none".to_owned()
    } else {
        frames.join(",")
    };
    row(
        "-",
        vec![
            ("instant".into(), exact(sample.instant)),
            ("time".into(), exact(sample.module_time)),
            ("frames".into(), frames),
        ],
    );
    for node in &sample.evaluated {
        let mut known = vec![("time".to_owned(), exact(node.module_time))];
        known.extend(
            node.transparent
                .map(|why| ("off".to_owned(), format!("{why:?}"))),
        );
        let mut number = |name: String, value: f64| known.push((name, format!("{value:?}")));
        for (input, value) in &node.scalars {
            number((*input).to_owned(), *value);
        }
        for (at, p) in node.placements.iter().enumerate() {
            for (name, value) in [
                ("positionX", p.position_x),
                ("positionY", p.position_y),
                ("pivotX", p.pivot_x),
                ("pivotY", p.pivot_y),
                ("scaleX", p.scale_x),
                ("scaleY", p.scale_y),
                ("rotationDeg", p.rotation_deg),
            ] {
                number(format!("{at}.{name}"), value);
            }
        }
        if let Some((m, pixel)) = &node.mask {
            for (name, value) in [
                ("x", m.x),
                ("y", m.y),
                ("width", m.width),
                ("height", m.height),
                ("rotation", m.rotation),
                ("feather", m.feather),
                ("roundness", m.roundness),
                ("pixel", *pixel),
            ] {
                number(format!("mask.{name}"), value);
            }
        }
        if let Some(v) = &node.video {
            known.extend(
                [
                    ("source", exact(v.source_time)),
                    ("ordinal", v.frame.ordinal.to_string()),
                    ("pts", v.pts.to_string()),
                    ("start", exact(v.start)),
                    ("end", exact(v.end)),
                ]
                .map(|(name, value)| (name.to_owned(), value)),
            );
        }
        row(&made.ir().occurrences[node.occurrence].identity, known);
    }
    rows.sort();
    rows
}

/// A row of the table with its numbers written as Rust writes them.
fn written(row: &str) -> String {
    let field = |field: &str| match field.split_once('=') {
        Some((name, value)) if value.contains(['.', 'e']) && value.parse::<f64>().is_ok() => {
            format!("{name}={:?}", value.parse::<f64>().unwrap())
        }
        _ => field.to_owned(),
    };
    row.split('\t').map(field).collect::<Vec<_>>().join("\t")
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn every_node_is_what_the_formulas_say_at_every_frame() {
    let made = prepared();
    assert_eq!(made.samples(), 1..17);
    let table = include_str!("../../visual_runtime/fixtures/showreel.tsv");
    let mut expected: Vec<String> = table.lines().map(written).collect();
    let mut found: Vec<String> = made
        .samples()
        .flat_map(|n| rows(&made, &sample(&made, n)))
        .collect();
    expected.sort();
    found.sort();
    assert_eq!(expected.len(), 708);
    let missing = |a: &[String], b: &[String]| -> Vec<String> {
        a.iter()
            .filter(|row| b.binary_search(row).is_err())
            .take(5)
            .cloned()
            .collect()
    };
    let (absent, extra) = (missing(&expected, &found), missing(&found, &expected));
    assert!(
        absent.is_empty() && extra.is_empty(),
        "the table has {absent:#?}\nbut the crate {extra:#?}"
    );
    assert_eq!(found.len(), expected.len());
}

// spectra-scenario: composition-evaluation / Same-context parity
#[test]
fn a_sample_does_not_depend_on_the_ones_before_it() {
    let (made, other) = (prepared(), prepared());
    let forward: Vec<Sample> = made.samples().map(|n| sample(&made, n)).collect();
    for from in &forward {
        let at = |node: usize| from.evaluated[node].occurrence;
        assert!(
            (1..from.evaluated.len()).all(|node| at(node - 1) < at(node)),
            "in the order of the IR"
        );
    }
    // Backwards, and by steps of 7, which visit each of the 16 once.
    let backward = (0..16_usize).rev();
    let scattered = (0..16_usize).map(|step| step * 7 % 16);
    for index in backward.chain(scattered) {
        let n = index as u64 + 1;
        assert_eq!(sample(&made, n), forward[index], "{n}");
        assert_eq!(sample(&other, n), forward[index], "{n}, prepared again");
    }
}
