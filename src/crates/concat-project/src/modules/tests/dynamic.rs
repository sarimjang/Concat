//! The nodes whose value follows the sample: their order of checks, their
//! ranges, and what may not take a value that changes.

use super::repeat::*;
use super::timed::*;
use super::*;
use serde_json::{Value, json};

pub(super) const UNAVAILABLE: &str = "unsupportedCapability";
pub(super) const LIMIT: &str = "resourceLimit";

pub(super) fn frac(value: f64) -> Value {
    json!({"kind": "literalScalar", "value": value, "unit": "fraction"})
}

pub(super) fn key(at: f64, value: f64) -> Value {
    json!({"at": at, "value": value, "ease": {"tag": "linear"}})
}

pub(super) fn eased(at: f64, value: f64, [x1, y1, x2, y2]: [f64; 4]) -> Value {
    json!({"at": at, "value": value, "ease": {"tag": "bezier", "x1": x1, "y1": y1, "x2": x2, "y2": y2}})
}

/// A curve on `phase`, or on the module's own when that is null.
pub(super) fn curve(id: &str, unit: &str, keys: Vec<Value>, phase: Value) -> Value {
    let inputs = match phase {
        Value::Null => json!({}),
        phase => json!({"phase": phase}),
    };
    json!({"kind": "scalar.curve", "id": id, "version": 2, "unit": unit, "keys": keys, "inputs": inputs})
}

pub(super) fn stagger(id: &str, phase: Value, index: Value, delay: Value, span: Value) -> Value {
    node!("phase.stagger", id, {"inputs": {"phase": phase, "index": index, "delay": delay, "span": span}})
}

pub(super) fn window(id: &str, picture: Value, start: Value, end: Value, phase: Value) -> Value {
    let mut node = json!({"kind": "visibility.window", "id": id, "version": 2,
        "inputs": {"picture": picture, "start": start, "end": end}});
    if !phase.is_null() {
        node["inputs"]["phase"] = phase;
    }
    node
}

pub(super) fn opacity(id: &str, picture: Value, amount: Value) -> Value {
    node!("picture.opacity", id, {"inputs": {"picture": picture, "amount": amount}})
}

/// A Tile that fades in with a delay of `index * 0.1` and stays.
pub(super) fn glow() -> Value {
    json!({"schemaVersion": 1,
        "parameters": [scalar("index", "unitless", true, [0.0, 9.0], 0.0),
            scalar("from", "fraction", false, [0.0, 1.0], 0.0), surface_param("target")],
        "surfaces": [surface("tile", 100.0, 100.0)], "resources": [clip()],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "tile"}),
            node!("shape.rectangle", "rect", {"surfaceId": "tile", "inputs": {
                "surface": out("surf"), "x": px(0.0), "y": px(0.0), "width": px(100.0), "height": px(100.0),
                "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}}),
            node!("literal.scalar", "tenth", {"value": 0.1, "unit": "fraction"}),
            node!("phase.module", "now", {}),
            stagger("late", out("now"), par("index"), out("tenth"), frac(0.7)),
            curve("fade", "unitless", vec![key(0.0, 0.0), eased(1.0, 1.0, [0.65, 0.0, 0.35, 1.0])], out("late")),
            curve("slide", "px", vec![key(0.0, -40.0), key(1.0, 0.0)], out("late")),
            curve("free", "fraction", vec![key(0.0, 0.0), key(1.0, 1.0)], Value::Null),
            opacity("dim", out("rect"), out("fade")),
            window("show", out("dim"), par("from"), frac(2.0), out("late"))],
        "outputs": [output("pic", "show", json!({"kind": "picture", "surfaceId": "tile"}))]})
}

fn keys(count: usize) -> Value {
    (0..count).map(|at| key(at as f64 / 256.0, 0.5)).collect()
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn each_step_of_the_checks_refuses_in_its_own_way() {
    let input = |node: &str, input: &str| format!("nodes.{node}.inputs.{input}");
    let gone = |node: &str, name: &str| format!("-nodes.{node}.inputs.{name}");
    let ease = |ease: Value| json!([{"at": 0, "value": 0, "ease": ease}]);
    let (phase, delay, span) = (
        input("late", "phase"),
        input("late", "delay"),
        input("late", "span"),
    );
    let (index, amount, dimmed) = (
        input("late", "index"),
        input("dim", "amount"),
        input("dim", "picture"),
    );
    let (start, end, shown) = (
        input("show", "start"),
        input("show", "end"),
        input("show", "picture"),
    );
    let fade_phase = input("fade", "phase");
    let bezier = |x1: f64, y2: f64| json!([key(0.0, 0.0), eased(1.0, 1.0, [x1, 0.0, 0.5, y2])]);
    let line =
        |points: &[(f64, f64)]| -> Value { points.iter().map(|(at, v)| key(*at, *v)).collect() };
    let open =
        |id: &str| with!(scalar(id, "fraction", false, [0.0, 1.0], 0.5), {"ty.max" => Value::Null});
    let whole = |low: f64| scalar("low", "unitless", true, [low, 4.0], 0.0);
    refuses(
        &glow(),
        &[],
        cases! {
            // 1: the version, before anything else in the node is read.
            "nodes.fade.version" => json!(1); UNAVAILABLE "node fade" "scalar.curve@1";
            "nodes.show.version" => json!(1); UNAVAILABLE "node show" "visibility.window@1";
            "nodes.fade.version" => json!(3); UNSUPPORTED "node fade" "3";
            "nodes.now.version" => json!(2); UNSUPPORTED "node now" "2";
            "nodes.late.version" => json!(2); UNSUPPORTED "node late" "2";
            "nodes.dim.version" => json!(2); UNSUPPORTED "node dim" "2";
            "nodes.show.version" => json!(0); UNSUPPORTED "node show" "0";
            // 2: the fields, at every depth, and the closed enums.
            "nodes.now.inputs" => json!({}); SHAPE "node now" "inputs";
            "-nodes.fade.keys" => Value::Null; SHAPE "node fade" "keys";
            "-nodes.fade.unit" => Value::Null; SHAPE "node fade" "unit";
            "-nodes.fade.inputs" => Value::Null; SHAPE "node fade" "inputs";
            "nodes.fade.unit" => json!("percent"); SHAPE "node fade" "percent";
            "nodes.fade.keys" => json!({"at": 1}); SHAPE "node fade" "keys[2]" "value";
            "nodes.fade.keys" => with!(key(1.0, 0.0), {"extra" => json!(1)}); SHAPE "node fade" "keys[2]" "extra";
            "nodes.fade.keys" => with!(key(1.0, 0.0), {"ease.x1" => json!(0)}); SHAPE "node fade" "keys[2]" "x1";
            "nodes.fade.keys" => with!(key(1.0, 0.0), {"ease.tag" => json!("cubic")}); SHAPE "node fade" "keys[2]" "cubic";
            "nodes.fade.keys" => json!({"at": 1, "value": 1, "ease": {"tag": "bezier", "x1": 0, "y1": 0, "x2": 1}}); SHAPE "node fade" "keys[2]" "y2";
            &input("fade", "pace") => frac(1.0); SHAPE "node fade" "pace";
            &gone("late", "delay") => Value::Null; SHAPE "node late" "delay";
            &gone("show", "end") => Value::Null; SHAPE "node show" "end";
            &gone("dim", "amount") => Value::Null; SHAPE "node dim" "amount";
            &input("dim", "phase") => frac(1.0); SHAPE "node dim" "phase";
            &amount => json!({"kind": "literalScalar", "value": 1}); SHAPE "node dim" "input amount" "unit";
            // 4: what is referred to exists.
            &phase => out("nope"); DANGLING "node late" "input phase" "nope";
            &phase => port("now", "phase"); DANGLING "node late" "input phase" "phase";
            &delay => par("nope"); DANGLING "node late" "input delay" "nope";
            &fade_phase => out("nope"); DANGLING "node fade" "input phase" "nope";
            &start => par("nope"); DANGLING "node show" "input start" "nope";
            // 5: types and units.
            &phase => num(0.5); TYPE "node late" "input phase" "fraction";
            &index => frac(1.0); TYPE "node late" "input index" "unitless";
            &delay => out("rect"); TYPE "node late" "input delay";
            &span => json!({"kind": "literalColor", "rgba": [0, 0, 0, 1]}); TYPE "node late" "input span";
            &fade_phase => out("slide"); TYPE "node fade" "input phase" "fraction";
            &dimmed => out("surf"); TYPE "node dim" "input picture";
            &dimmed => out("late"); TYPE "node dim" "input picture";
            &amount => out("late"); TYPE "node dim" "input amount" "unitless";
            &start => px(0.0); TYPE "node show" "input start" "fraction";
            &start => out("tenth"); TYPE "node show" "input start" "parameter reference";
            &end => out("tenth"); TYPE "node show" "input end" "parameter reference";
            &shown => frac(1.0); TYPE "node show" "input picture";
            // 6: a bound that changes with the sample.
            &start => out("free"); UNAVAILABLE "node show" "input start";
            &end => out("free"); UNAVAILABLE "node show" "input end";
            // 7: whole numbers, bounds and ranges.
            &index => num(1.5); VALUE "node late" "input index";
            &index => num(-1.0); VALUE "node late" "input index";
            "parameters" => whole(-1.0), &index => par("low"); VALUE "node late" "input index";
            &delay => frac(-0.1); VALUE "node late" "input delay";
            &span => frac(0.0); VALUE "node late" "input span";
            "parameters" => open("open"), &phase => par("open"); VALUE "node late" "input phase" "bound";
            "parameters" => open("open"), &span => par("open"); VALUE "node late" "input span";
            &span => frac(1e-39); VALUE "node late";
            &amount => num(1.5); VALUE "node dim" "input amount";
            &amount => num(-0.5); VALUE "node dim" "input amount";
            &end => frac(-0.5); VALUE "node show" "start";
        },
    );
    let refused = |keys: Value| {
        let mut def = glow();
        def["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|n| n["id"] == "fade")
            .unwrap()["keys"] = keys;
        let (code, message) = drafted(&def, &BTreeMap::new());
        assert!(
            code == "accepted" || code == LIMIT || message.contains("node fade"),
            "{message}"
        );
        code
    };
    let found = [
        json!([]),
        line(&[(0.0, 0.0), (0.0, 1.0)]),
        line(&[(0.5, 0.0), (0.25, 1.0)]),
        line(&[(-0.1, 0.0), (1.0, 1.0)]),
        line(&[(0.0, 0.0), (1.1, 1.0)]),
        bezier(1.1, 1.0),
        bezier(0.5, -0.1),
        ease(json!({"tag": "bezier", "x1": 2, "y1": 0, "x2": 1, "y2": 1})),
        keys(257),
        // And their nearest neighbours that are fine.
        line(&[(0.5, 1.0)]),
        line(&[(0.0, 0.0), (1.0, 1.0)]),
        bezier(1.0, 0.0),
        json!([key(0.0, 0.0), eased(1.0, 1.0, [0.65, 0.0, 0.35, 1.0])]),
        keys(256),
    ]
    .map(refused);
    let ok = "accepted";
    assert_eq!(
        found,
        [
            VALUE, VALUE, VALUE, VALUE, VALUE, VALUE, VALUE, VALUE, LIMIT, ok, ok, ok, ok, ok
        ]
    );
    // The values may be any two finite numbers whose difference is one too.
    let steep = |low: f64| {
        let steep = curve(
            "steep",
            "px",
            vec![key(0.0, low), key(1.0, f64::MAX)],
            Value::Null,
        );
        drafted(&with!(glow(), {"nodes" => steep}), &BTreeMap::new())
    };
    assert_eq!([steep(0.0).0, steep(-1e300).0], [ok, VALUE]);
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn the_earlier_of_two_faults_is_the_one_reported() {
    let input = |node: &str, input: &str| format!("nodes.{node}.inputs.{input}");
    let (delay, phase, span) = (
        input("late", "delay"),
        input("late", "phase"),
        input("late", "span"),
    );
    let (start, end, window_phase) = (
        input("show", "start"),
        input("show", "end"),
        input("show", "phase"),
    );
    let (amount, picture) = (input("dim", "amount"), input("dim", "picture"));
    let many = |phase: Value| curve("many", "px", keys(257).as_array().unwrap().clone(), phase);
    refuses(
        &glow(),
        &[],
        cases! {
            // 1 and 2, 2 and 3, 3 and 4, and so on, then further apart.
            "nodes.late.version" => json!(9), "nodes.late.extra" => json!(1); UNSUPPORTED "node late";
            "nodes.fade.version" => json!(1), "nodes.fade.keys" => json!(1); UNAVAILABLE "node fade";
            "nodes" => with!(many(Value::Null), {"inputs.pace" => frac(1.0)}); SHAPE "node many" "pace";
            "nodes" => many(out("nope")); LIMIT "curvePoints";
            &delay => px(1.0), &phase => out("nope"); DANGLING "input phase";
            &start => out("free"), &window_phase => px(1.0); TYPE "input phase";
            &start => out("free"), &end => frac(-1.0); UNAVAILABLE "input start";
            &amount => num(2.0), &picture => out("nope"); DANGLING "input picture";
            &delay => frac(-1.0), &span => px(1.0); TYPE "input span";
            "nodes.slide.keys" => key(0.5, 1.0), "nodes.slide.inputs.phase" => px(1.0); TYPE "node slide";
            "nodes.slide.keys" => key(0.5, 1.0), "nodes.slide.unit" => json!("em"); SHAPE "node slide";
            "nodes" => many(px(1.0)); LIMIT "curvePoints";
        },
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn what_a_curve_can_reach_decides_where_it_fits() {
    let accepts = |edits: &[(&str, Value)]| {
        let mut def = glow();
        for (path, value) in edits {
            set(&mut def, path, value.clone());
        }
        drafted(&def, &BTreeMap::new()).0
    };
    let to = |low: f64, high: f64, unit: &str| {
        curve(
            "c",
            unit,
            vec![key(0.0, low), key(0.4, high), key(1.0, low)],
            Value::Null,
        )
    };
    let width = "nodes.rect.inputs.width";
    let at = |path: &str, node: Value| accepts(&[("nodes", node), (path, out("c"))]);
    assert_eq!(
        [at(width, to(1.0, 9.0, "px")), at(width, to(0.0, 9.0, "px"))],
        ["accepted", VALUE]
    );
    let amount = "nodes.dim.inputs.amount";
    assert_eq!(
        [(0.0, 1.0), (0.0, 1.1), (-0.1, 1.0)]
            .map(|(low, high)| at(amount, to(low, high, "unitless"))),
        ["accepted", VALUE, VALUE]
    );
    // Whole keys do not make a whole curve.
    let index = "nodes.late.inputs.index";
    assert_eq!(
        [
            at(index, to(1.0, 1.0, "unitless")),
            accepts(&[(index, num(1.0))])
        ],
        [VALUE, "accepted"]
    );
    // The stagger's own range, from its 16 corners: (0..1 - 9 * 0.1) / 0.7.
    let span = |low: f64, high: f64| {
        let child = json!({"schemaVersion": 1, "parameters": [scalar("in", "fraction", false, [low, high], 0.0)],
            "surfaces": [surface("tile", 9.0, 9.0)],
            "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}),
                with!(glow()["nodes"][1].clone(), {"inputs.surface" => out("surf")})],
            "outputs": [output("pic", "rect", json!({"kind": "picture", "surfaceId": "tile"}))]});
        let call = with!(timed("call", &parsed(&child).digest(), envelope(&[ramp()])), {"bindings.in" => out("late")});
        drafted(&with!(glow(), {"nodes" => call}), &closure(&[&child])).0
    };
    let (low, high) = (-9.0 / 7.0, 10.0 / 7.0);
    assert_eq!(
        [
            span(low, high),
            span(low + 1e-9, high),
            span(low, high - 1e-9)
        ],
        ["accepted", TYPE, TYPE]
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_native_picture_is_treated_like_any_other() {
    let video = with!(glow(), {"nodes" => video("shot"), "nodes.dim.inputs.picture" => out("shot"),
        "outputs.pic.node" => json!("rect")});
    let placed = |def: Value| {
        with!(def, {"nodes" => node!("parameter.ref", "onto", {"parameterId": "target"}),
        "nodes" => place("place", out("show"), out("onto"), out("slide")),
        "outputs" => output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))})
    };
    assert_eq!(
        drafted(&placed(video.clone()), &BTreeMap::new()),
        ("accepted", String::new())
    );
    // It is still on no declared surface, so it cannot be handed out.
    refuses(
        &video,
        &[],
        cases! { "outputs.pic.node" => json!("show"); TYPE "pic" "node show" "shot"; },
    );
}

/// The four places that take one value for the whole of a definition, each
/// as a definition whose parameter `p` reaches it.
fn fixed_places() -> [(&'static str, Value, [f64; 2]); 4] {
    let picture = json!({"kind": "picture", "surfaceId": "tile"});
    let base = |param: Value| {
        json!({"schemaVersion": 1, "parameters": [param], "surfaces": [surface("tile", 100.0, 100.0)],
            "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), glow()["nodes"][1]],
            "outputs": [output("pic", "rect", picture.clone())]})
    };
    let fraction = || base(scalar("p", "fraction", false, [0.0, 1.0], 0.5));
    let repeat = node!("compound.repeat", "rep", {"count": par("p"), "definitionDigest": parsed(&echo()).digest(),
        "outputPort": "v", "indexParameterId": "i", "bindings": {}});
    [
        (
            "a repeat count",
            with!(base(scalar("p", "unitless", true, [1.0, 4.0], 1.0)), {"nodes" => repeat}),
            [1.0, 4.0],
        ),
        (
            "a surface side",
            with!(base(scalar("p", "px", true, [1.0, 400.0], 100.0)),
            {"surfaces.tile.width" => json!({"kind": "parameter", "parameterId": "p"})}),
            [1.0, 400.0],
        ),
        (
            "a visibility bound",
            with!(fraction(), {"nodes" => window("show", out("rect"), par("p"), frac(1.0), Value::Null)}),
            [0.0, 1.0],
        ),
        (
            "a visibility bound",
            with!(fraction(), {"nodes" => window("show", out("rect"), frac(0.0), par("p"), Value::Null)}),
            [0.0, 1.0],
        ),
    ]
}

/// A body to repeat that hands out one number.
fn echo() -> Value {
    json!({"schemaVersion": 1, "parameters": [scalar("i", "unitless", true, [0.0, 9.0], 0.0)],
        "nodes": [node!("literal.scalar", "lit", {"value": 1.0, "unit": "px"})],
        "outputs": [output("v", "lit", json!({"kind": "scalar", "unit": "px"}))]})
}

/// `leaf` behind one more definition: its own `q` goes to `p` by `binding`,
/// through `extra` nodes.
fn behind(leaf: &Value, kind: &str, binding: Value, extra: Vec<Value>) -> Value {
    let digest = parsed(leaf).digest();
    let call = match kind {
        "timed" => with!(timed("inner", &digest, envelope(&[ramp()])), {"bindings.p" => binding}),
        _ => {
            node!("compound.call", "inner", {"definitionDigest": digest, "bindings": {"p": binding}})
        }
    };
    let port = if kind == "timed" { "value" } else { "pic" };
    let mut nodes = extra;
    nodes.push(call);
    json!({"schemaVersion": 1, "parameters": [with!(leaf["parameters"][0].clone(), {"id" => json!("q")})],
        "surfaces": [surface("tile", 100.0, 100.0)], "nodes": nodes,
        "outputs": [with!(output("pic", "inner", json!({"kind": "picture", "surfaceId": "tile"})), {"port" => json!(port)})]})
}

/// A root that plays `child` once for each of `sources`, a node output
/// bound to its only parameter.
fn playing(child: &Value, sources: &[(&str, Value)]) -> Value {
    let param = child["parameters"][0]["id"].as_str().unwrap();
    let mut root =
        with!(film(), {"nodes" => node!("literal.color", "loose", {"rgba": [0, 0, 0, 1]})});
    root["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|n| n["id"] != "call" && n["id"] != "comp");
    for (id, source) in sources {
        let from = source["id"].as_str().unwrap().to_owned();
        let call = timed(id, &parsed(child).digest(), envelope(&[ramp()]));
        set(&mut root, "nodes", source.clone());
        set(
            &mut root,
            "nodes",
            with!(call, {&format!("bindings.{param}") => out(&from)}),
        );
    }
    let shown: Vec<&str> = sources.iter().map(|(id, _)| *id).collect();
    set(&mut root, "nodes", layers("stage", "ssurf", &shown));
    root
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn nothing_that_changes_reaches_a_side_a_count_or_a_bound() {
    let mut wrong = Vec::new();
    for (role, leaf, [low, high]) in fixed_places() {
        let ty = leaf["parameters"][0]["ty"].clone();
        let (unit, whole) = (ty["unit"].as_str().unwrap(), ty["integerOnly"] == true);
        let through = |id: &str, x: Value| {
            node!("scalar.mulAdd", id, {"inputs": {"x": x, "gain": {"kind": "literalScalar", "value": 1, "unit": unit},
                "offset": {"kind": "literalScalar", "value": 0, "unit": unit}}})
        };
        let moving =
            |phase: Value| curve("moving", unit, vec![key(0.0, low), key(1.0, high)], phase);
        let still = node!("literal.scalar", "still", {"value": high, "unit": unit});
        let passed = behind(&leaf, "call", par("q"), vec![]);
        // `q` reaches `p` only through a node, or through another call.
        let mut added = behind(&leaf, "timed", out("sum"), vec![through("sum", par("q"))]);
        added["parameters"][0]["ty"]["unit"] = json!("unitless");
        added["parameters"][0]["default"]["unit"] = json!("unitless");
        let echo_of = json!({"schemaVersion": 1, "parameters": [added["parameters"][0]], "nodes": [through("sum", par("q"))],
            "outputs": [output("v", "sum", json!({"kind": "scalar", "unit": unit}))]});
        let asked = node!("compound.call", "ask", {"definitionDigest": parsed(&echo_of).digest(), "bindings": {"q": par("q")}});
        let mut echoed = behind(&leaf, "timed", port("ask", "v"), vec![asked]);
        echoed["parameters"] = added["parameters"].clone();
        let below = closure(&[&leaf, &passed, &added, &echo_of, &echoed, &echo()]);
        let twice = |node: Value| with!(node, {"unit" => json!("unitless")});
        for (how, child, moving, still) in [
            ("directly", &leaf, moving(Value::Null), still.clone()),
            ("two calls", &passed, moving(Value::Null), still.clone()),
            (
                "mulAdd below",
                &added,
                twice(moving(Value::Null)),
                twice(still.clone()),
            ),
            (
                "a call's output",
                &echoed,
                twice(moving(Value::Null)),
                twice(still.clone()),
            ),
        ] {
            let param = child["parameters"][0]["id"].as_str().unwrap();
            let met = |root: &Value| drafted(root, &below);
            let root = playing(child, &[("a", still.clone())]);
            if met(&root).0 != "accepted" {
                wrong.push(format!(
                    "{role} {how}: a fixed value is refused: {}",
                    met(&root).1
                ));
            }
            // The same definition, once with a fixed value and once not.
            let (code, message) = met(&playing(
                child,
                &[("a", still.clone()), ("b", moving.clone())],
            ));
            let named = [
                "node b",
                &format!("input {param}"),
                &format!("parameter {param}"),
                role,
            ]
            .iter()
            .all(|part| message.contains(part));
            if code != UNAVAILABLE || !named {
                wrong.push(format!("{role} {how}: {code}: {message}"));
            }
        }
        // Through a node of the root itself.
        let mut root = playing(&leaf, &[("b", through("sum", out("moving")))]);
        set(
            &mut root,
            "nodes",
            with!(moving(Value::Null), {"unit" => json!("unitless")}),
        );
        let (code, message) = drafted(&root, &below);
        if code != UNAVAILABLE || !message.contains("input p") {
            wrong.push(format!("{role} mulAdd above: {code}: {message}"));
        }
        // On a fixed phase a curve is fixed; it is still no whole number.
        let (code, message) = drafted(&playing(&leaf, &[("b", moving(frac(0.5)))]), &below);
        if code != if whole { TYPE } else { "accepted" } {
            wrong.push(format!("{role} on a fixed phase: {code}: {message}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_count_bound_to_a_curve_is_refused_for_changing() {
    let steady = |phase: Value| {
        curve(
            "beat",
            "unitless",
            vec![key(0.0, 1.0), key(1.0, 2.0)],
            phase,
        )
    };
    let base = with!(parent(&body()), {"nodes" => steady(Value::Null),
        "nodes" => with!(steady(frac(1.0)), {"id" => json!("held")})});
    let sum = |x: &str| node!("scalar.mulAdd", "sum", {"inputs": {"x": out(x), "gain": num(1.0), "offset": num(1.0)}});
    let ask = json!({"schemaVersion": 1, "nodes": [steady(Value::Null)],
        "outputs": [output("v", "beat", json!({"kind": "scalar", "unit": "unitless"}))]});
    let call =
        node!("compound.call", "ask", {"definitionDigest": parsed(&ask).digest(), "bindings": {}});
    let count = "nodes.rep.count";
    refuses(
        &base,
        &[&body(), &ask],
        cases! {
            count => out("beat"); UNAVAILABLE "node rep" "input count";
            "nodes" => sum("beat"), count => out("sum"); UNAVAILABLE "node rep" "input count";
            "nodes" => call, count => port("ask", "v"); UNAVAILABLE "node rep" "input count";
            // One that does not change is still not a count.
            count => out("held"); TYPE "node rep" "input count";
            "nodes" => sum("held"), count => out("sum"); TYPE "node rep" "input count";
        },
    );
    // A plain call takes no node output at all, but says what is worse.
    let [_, (_, side, _), ..] = fixed_places();
    let plain = node!("compound.call", "plain", {"definitionDigest": parsed(&side).digest(), "bindings": {"p": px(9.0)}});
    let wide = curve(
        "grow",
        "px",
        vec![key(0.0, 1.0), key(1.0, 9.0)],
        Value::Null,
    );
    refuses(
        &with!(base, {"nodes" => plain, "nodes" => wide, "nodes" => node!("literal.scalar", "nine", {"value": 9.0, "unit": "px"})}),
        &[&body(), &side],
        cases! {
            "nodes.plain.bindings.p" => out("grow"); UNAVAILABLE "node plain" "input p";
            "nodes.plain.bindings.p" => out("nine"); TYPE "node plain" "p";
            "nodes.plain.bindings.p" => out("nope"); TYPE "node plain" "p";
        },
    );
}

// spectra-scenario: creation-modules / Existing digests are unchanged
#[test]
fn canonical_digest_goldens_cover_the_dynamic_nodes() {
    let golden = |text: &str| {
        let def = parse_definition(text, &Limits::default()).unwrap();
        assert_eq!(
            drafted(&serde_json::from_str(text).unwrap(), &BTreeMap::new()).1,
            ""
        );
        (def.canonical_bytes().len(), def.digest())
    };
    // Not taken from this encoder: a second one, written in Python from the
    // byte layout in node-wire-v1, gave them, and gives every older golden.
    let linked = r#"{"schemaVersion":1,"parameters":[{"id":"nth","ty":{"kind":"scalar","unit":"unitless","integerOnly":true,"min":0,"max":4},"default":{"kind":"scalar","value":2,"unit":"unitless"}},{"id":"from","ty":{"kind":"scalar","unit":"fraction","integerOnly":false,"min":0,"max":0.5},"default":{"kind":"scalar","value":0.25,"unit":"fraction"}}],"surfaces":[{"id":"dot","width":{"kind":"literal","value":12},"height":{"kind":"literal","value":8}}],"nodes":[{"kind":"surface.input","id":"own","version":1,"surfaceId":"dot"},{"kind":"shape.rectangle","id":"box","version":1,"surfaceId":"dot","inputs":{"surface":{"kind":"nodeOutput","node":"own","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":12,"unit":"px"},"height":{"kind":"literalScalar","value":8,"unit":"px"},"fill":{"kind":"literalColor","rgba":[0.25,0.5,0.75,1]}}},{"kind":"phase.module","id":"now","version":1},{"kind":"phase.stagger","id":"late","version":1,"inputs":{"span":{"kind":"literalScalar","value":0.7,"unit":"fraction"},"phase":{"kind":"nodeOutput","node":"now","port":"value"},"index":{"kind":"parameterRef","parameterId":"nth"},"delay":{"kind":"literalScalar","value":0.1,"unit":"fraction"}}},{"kind":"scalar.curve","id":"fade","version":2,"unit":"unitless","keys":[{"at":0,"value":-0.0,"ease":{"tag":"linear"}},{"at":0.4,"value":0.75,"ease":{"tag":"linear"}},{"at":1,"value":1,"ease":{"tag":"bezier","x1":0.65,"y1":0,"x2":0.35,"y2":1}}],"inputs":{"phase":{"kind":"nodeOutput","node":"late","port":"value"}}},{"kind":"picture.opacity","id":"dim","version":1,"inputs":{"picture":{"kind":"nodeOutput","node":"box","port":"value"},"amount":{"kind":"nodeOutput","node":"fade","port":"value"}}},{"kind":"visibility.window","id":"show","version":2,"inputs":{"picture":{"kind":"nodeOutput","node":"dim","port":"value"},"start":{"kind":"parameterRef","parameterId":"from"},"end":{"kind":"literalScalar","value":1.5,"unit":"fraction"},"phase":{"kind":"nodeOutput","node":"late","port":"value"}}}],"outputs":[{"id":"pic","node":"show","port":"value","ty":{"kind":"picture","surfaceId":"dot"}}]}"#;
    let bare = r#"{"schemaVersion":1,"surfaces":[{"id":"dot","width":{"kind":"literal","value":12},"height":{"kind":"literal","value":8}}],"nodes":[{"kind":"surface.input","id":"own","version":1,"surfaceId":"dot"},{"kind":"composite.ordered","id":"none","version":1,"surfaceId":"dot","surface":{"kind":"nodeOutput","node":"own","port":"value"},"items":[{"picture":{"kind":"nodeOutput","node":"box","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}}]},{"kind":"shape.rectangle","id":"box","version":1,"surfaceId":"dot","inputs":{"surface":{"kind":"nodeOutput","node":"own","port":"value"},"x":{"kind":"nodeOutput","node":"slide","port":"value"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":12,"unit":"px"},"height":{"kind":"literalScalar","value":8,"unit":"px"},"fill":{"kind":"literalColor","rgba":[0,0,0,1]}}},{"kind":"scalar.curve","id":"slide","version":2,"unit":"px","keys":[{"at":0,"value":-12,"ease":{"tag":"bezier","x1":1,"y1":0,"x2":0,"y2":1}},{"at":1,"value":0,"ease":{"tag":"linear"}}],"inputs":{}},{"kind":"visibility.window","id":"show","version":2,"inputs":{"picture":{"kind":"nodeOutput","node":"none","port":"value"},"start":{"kind":"literalScalar","value":0,"unit":"fraction"},"end":{"kind":"literalScalar","value":1,"unit":"fraction"}}}],"outputs":[{"id":"pic","node":"show","port":"value","ty":{"kind":"picture","surfaceId":"dot"}}]}"#;
    assert_eq!(
        [golden(linked), golden(bare)],
        [
            (
                1210,
                "f6e5daf5606bec91f1ee8504827c943fe59068be16e965ae452eeea82432bc92".to_owned()
            ),
            (
                877,
                "abe38ab8ec0bfe70c689192f501ef890e99f72e59e3bae1e61e37ff724d9fdc4".to_owned()
            )
        ]
    );
}
