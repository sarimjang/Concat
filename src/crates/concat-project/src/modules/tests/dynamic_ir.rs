//! What the nodes whose value follows the sample resolve to: where each
//! input gets its value, and that nothing is lost on the way to a package.

use super::dynamic::*;
use super::repeat::*;
use super::repeat_ir::still;
use super::timed::*;
use super::*;
use crate::visual_runtime::{
    ClockOwner, InputSource, OutputRef, PictureSource, ResolvedIr, ScalarSource, VisualError,
    curve_value, resolve_ir, stagger_phase,
};
use serde_json::{Value, json};

pub(super) fn resolved(def: &Value, below: &[&Value]) -> Result<ResolvedIr, VisualError> {
    resolve_ir(&parsed(def), &closure(below), &Limits::default())
}

pub(super) fn resolve(def: &Value, below: &[&Value]) -> ResolvedIr {
    resolved(def, below).unwrap_or_else(|e| panic!("{e}: {def}"))
}

pub(super) fn made_by(occurrence: &str, port: &str) -> OutputRef {
    OutputRef {
        occurrence: occurrence.to_owned(),
        port: port.to_owned(),
    }
}

pub(super) fn sampled(occurrence: &str) -> ScalarSource {
    ScalarSource::Sampled(made_by(occurrence, "value"))
}

pub(super) fn fixed(value: f64) -> ScalarSource {
    ScalarSource::Fixed(value)
}

const ROOT_PHASE: ScalarSource = ScalarSource::ModulePhase(ClockOwner::Root);

fn clock_of(call: &str) -> ScalarSource {
    ScalarSource::ModulePhase(ClockOwner::Call(call.to_owned()))
}

/// The number `source` is when the root is at `phase`, by nothing but what
/// the IR says of each occurrence.
fn value_at(ir: &ResolvedIr, source: &ScalarSource, phase: f64) -> f64 {
    let from = match source {
        ScalarSource::Fixed(value) => return *value,
        ScalarSource::ModulePhase(ClockOwner::Root) => return phase,
        ScalarSource::ModulePhase(owner) => panic!("on the clock of {owner:?}"),
        ScalarSource::Sampled(from) => &from.occurrence,
    };
    let input = |name: &str| value_at(ir, ir.effective_scalar(from, name).expect(name), phase);
    let made = ir.occurrences.iter().find(|o| o.identity == *from);
    match made.expect("an occurrence").kind.as_str() {
        "scalar.mulAdd" => input("x") * input("gain") + input("offset"),
        "phase.stagger" => {
            let [index, delay, span] = ["index", "delay", "span"].map(input);
            stagger_phase(input("phase"), index, delay, span).unwrap()
        }
        "scalar.curve" => curve_value(&ir.curves[from].keys, input("phase")).unwrap(),
        other => panic!("{other} makes no number"),
    }
}

/// What a draft hands out before it has a picture: it has to have an output.
fn canvas(node: &str, surface: &str) -> Value {
    output(
        "canvas",
        node,
        json!({"kind": "surfaceRef", "surfaceId": surface}),
    )
}

/// One element of an entrance: it slides 40 px in and fades in, each one
/// 0.1 after the one before, and is not there until it begins.
fn element() -> (Value, Vec<Vec<Value>>) {
    let glow = glow();
    let node = |id: &str| {
        glow["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == id)
            .unwrap()
            .clone()
    };
    let item = output(
        "item",
        "place",
        json!({"kind": "compositionItem", "parameterId": "target"}),
    );
    let nodes = [
        node("surf"),
        node("rect"),
        node("now"),
        stagger("late", out("now"), par("index"), frac(0.1), frac(0.7)),
        node("fade"),
        node("slide"),
        node("dim"),
        window("show", out("dim"), frac(0.0), frac(2.0), out("late")),
        node!("parameter.ref", "onto", {"parameterId": "target"}),
        node!("scalar.mulAdd", "across", {"inputs": {"x": par("index"), "gain": px(120.0), "offset": out("slide")}}),
        place("place", out("show"), out("onto"), out("across")),
    ];
    let params = [glow["parameters"][0].clone(), glow["parameters"][2].clone()];
    let mut steps = vec![vec![
        json!({"AddSurface": surface("tile", 100.0, 100.0)}),
        json!({"AddParameter": params[0]}),
        json!({"AddParameter": params[1]}),
        json!({"AddNode": nodes[0]}),
        json!({"AddOutput": canvas("surf", "tile")}),
    ]];
    // Each one is a draft of its own, so it is valid when it is added.
    for node in &nodes[1..] {
        let mut first = node.clone();
        let mut then = Vec::new();
        match node["id"].as_str().unwrap() {
            "late" => {
                first["inputs"]["index"] = num(0.0);
                then = vec![
                    json!({"BindInput": {"node": "late", "input": "index", "binding": par("index")}}),
                ];
            }
            "fade" => {
                first["inputs"] = json!({});
                then = vec![
                    json!({"BindInput": {"node": "fade", "input": "phase", "binding": out("late")}}),
                ];
            }
            "show" => {
                first["inputs"]["phase"] = frac(0.5);
                steps.push(vec![json!({"AddNode": first.clone()})]);
                steps.push(vec![
                    json!({"UnbindInput": {"node": "show", "input": "phase"}}),
                ]);
                then = vec![
                    json!({"BindInput": {"node": "show", "input": "phase", "binding": out("late")}}),
                ];
                first = Value::Null;
            }
            _ => {}
        }
        if !first.is_null() {
            steps.push(vec![json!({"AddNode": first})]);
        }
        if !then.is_empty() {
            steps.push(then);
        }
    }
    steps.push(vec![
        json!({"RemoveOutput": "canvas"}),
        json!({"AddOutput": item}),
    ]);
    let def = json!({"schemaVersion": 1, "parameters": params, "surfaces": [surface("tile", 100.0, 100.0)],
        "nodes": nodes, "outputs": [item]});
    (def, steps)
}

/// Three elements side by side.
fn entrance(element: &Value) -> (Value, Vec<Vec<Value>>) {
    let nodes = [
        node!("surface.input", "ssurf", {"surfaceId": "stage"}),
        node!("compound.repeat", "rep", {"count": num(3.0), "definitionDigest": parsed(element).digest(),
            "outputPort": "item", "indexParameterId": "index", "bindings": {"target": out("ssurf")}}),
        node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")}),
    ];
    let pic = output(
        "pic",
        "list",
        json!({"kind": "picture", "surfaceId": "stage"}),
    );
    let mut steps = vec![vec![
        json!({"AddSurface": surface("stage", 340.0, 100.0)}),
        json!({"AddNode": nodes[0]}),
        json!({"AddOutput": canvas("ssurf", "stage")}),
    ]];
    steps.extend(nodes[1..].iter().map(|node| vec![json!({"AddNode": node})]));
    steps.push(vec![
        json!({"RemoveOutput": "canvas"}),
        json!({"AddOutput": pic}),
    ]);
    let def = json!({"schemaVersion": 1, "surfaces": [surface("stage", 340.0, 100.0)], "nodes": nodes, "outputs": [pic]});
    (def, steps)
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn an_entrance_survives_editing_publication_and_the_package() {
    let (element, element_steps) = element();
    let (root, root_steps) = entrance(&element);
    let below = closure(&[&element]);
    let limits = Limits::default();
    let mut ws = Workspace::new("ws-entrance", 1, limits.clone());
    ws.set_dependency_rights(owner(), parsed(&element).digest(), team_rights());
    for (label, def, steps) in [
        ("element", &element, element_steps),
        ("root", &root, root_steps),
    ] {
        let mut draft = ws
            .create_draft(&owner(), &Definition::empty(), &below)
            .unwrap();
        for step in steps {
            let ops = step
                .iter()
                .map(|op| serde_json::from_value(op.clone()).unwrap())
                .collect();
            let next = ws.transform(&owner(), &draft, ops, &below);
            draft = next.unwrap_or_else(|e| panic!("{step:?}: {}: {e}", e.code()));
        }
        assert_eq!(draft.digest, parsed(def).digest(), "{label}");
        let evidence = ws.validate_draft(&owner(), &draft, &below).unwrap();
        let to = target("team", label, vec![owner()]);
        ws.publish(&owner(), &draft, &evidence, &to, label, None, &below)
            .unwrap();
    }
    let digest = parsed(&root).digest();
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
    assert_eq!(ir, resolve(&root, &[&element]));

    // A curve moves each picture; the rest of its place stands still.
    let items = &ir.lists["list"];
    assert_eq!(items.len(), 3);
    for (at, item) in items.iter().enumerate() {
        let in_item = |id: &str| format!("rep/{at}/{id}");
        assert_eq!(item.made_by, made_by(&in_item("show"), "value"));
        assert_eq!(
            item.source,
            PictureSource::Surface(format!("{digest}/{}", in_item("tile")))
        );
        assert_eq!(item.placement.position_x, sampled(&in_item("across")));
        assert_eq!(still(&item.placement), None);
        assert_eq!(
            [&item.placement.position_y, &item.placement.scale_x],
            [&fixed(0.0), &fixed(1.0)]
        );
        let input =
            |id: &str, input: &str| ir.effective_scalar(&in_item(id), input).unwrap().clone();
        assert_eq!(
            ["phase", "index", "delay", "span"].map(|name| input("late", name)),
            [ROOT_PHASE, fixed(at as f64), fixed(0.1), fixed(0.7)]
        );
        assert_eq!(input("fade", "phase"), sampled(&in_item("late")));
        assert_eq!(input("dim", "amount"), sampled(&in_item("fade")));
        assert_eq!(
            ["start", "end", "phase"].map(|name| input("show", name)),
            [fixed(0.0), fixed(2.0), sampled(&in_item("late"))]
        );
        assert_eq!(input("across", "offset"), sampled(&in_item("slide")));
    }
    // 300 frames: the third begins on frame 60 and is there on frame 270.
    let third = |frame: u32| {
        let phase = f64::from(frame) / 300.0;
        let at = |source: &ScalarSource| value_at(&ir, source, phase);
        let shown = ir.effective_scalar("rep/2/show", "phase").unwrap();
        let amount = ir.effective_scalar("rep/2/dim", "amount").unwrap();
        (
            at(shown) >= 0.0,
            at(&items[2].placement.position_x),
            at(amount),
        )
    };
    assert_eq!(third(59), (false, 200.0, 0.0));
    assert_eq!(third(60), (true, 200.0, 0.0));
    assert_eq!(third(270), (true, 240.0, 1.0));
    let (shown, x, amount) = third(165);
    assert!(
        shown && (x - 220.0).abs() < 1e-9 && (amount - 0.5).abs() < 1e-9,
        "{x} {amount}"
    );
    // The keys are shared, not copied for each element.
    let curve = |at: usize| &ir.curves[&format!("rep/{at}/fade")];
    assert!(std::sync::Arc::ptr_eq(curve(0), curve(2)));
    assert_eq!((curve(0).unit, curve(0).keys.len()), (Unit::Unitless, 2));
    let surfaces = qualified_surfaces(&reopened.definition, &reopened.closure, &limits).unwrap();
    assert_eq!(surfaces.len(), 4);
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn a_phase_belongs_to_the_nearest_clock_above_it() {
    let picture = json!({"kind": "picture", "surfaceId": "tile"});
    let leaf = json!({"schemaVersion": 1, "surfaces": [surface("tile", 9.0, 9.0)],
        "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), glow()["nodes"][1],
            node!("phase.module", "now", {}),
            curve("told", "unitless", vec![key(0.0, 0.0), key(1.0, 1.0)], out("now")),
            curve("free", "unitless", vec![key(0.0, 0.0), key(1.0, 1.0)], Value::Null),
            window("show", out("rect"), frac(0.0), frac(1.0), Value::Null)],
        "outputs": [output("pic", "show", picture.clone()),
            output("fade", "free", json!({"kind": "scalar", "unit": "unitless"}))]});
    let call = |id: &str| node!("compound.call", id, {"definitionDigest": parsed(&leaf).digest(), "bindings": {}});
    let middle = json!({"schemaVersion": 1, "surfaces": [surface("tile", 9.0, 9.0)], "nodes": [call("a/b")],
        "outputs": [with!(output("pic", "a/b", picture), {"port" => json!("pic")})]});
    let root = with!(film(), {
        "nodes.call.definitionDigest" => json!(parsed(&middle).digest()), "nodes" => call("plain"),
        "nodes" => opacity("dim", port("plain", "pic"), port("plain", "fade"))});
    let ir = resolve(&root, &[&leaf, &middle]);
    let phases = |at: &str| {
        ["told", "free", "show"].map(|id| ir.effective_scalar(&format!("{at}/{id}"), "phase"))
    };
    // A phase left out is the same one that a phase.module gives.
    assert_eq!(phases("plain"), [Some(&ROOT_PHASE); 3]);
    assert_eq!(phases("call/a~1b"), [Some(&clock_of("call")); 3]);
    // What a call hands on is what the node inside it made.
    assert_eq!(
        ir.effective_scalar("dim", "amount"),
        Some(&sampled("plain/free"))
    );
    let Some(InputSource::Picture { made_by: maker, .. }) = ir.input("comp", "items[0]") else {
        panic!("no picture");
    };
    assert_eq!(maker, &made_by("call/a~1b/show", "value"));
    // The two ways to write it are still two definitions.
    let digest = |phase: Value| {
        let mut def = leaf.clone();
        set(&mut def, "nodes.free.inputs", phase);
        parsed(&def).digest()
    };
    assert_ne!(digest(json!({})), digest(json!({"phase": out("now")})));
}

// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn pictures_of_one_surface_are_told_apart_by_what_made_them() {
    let root = with!(glow(), {
        "surfaces" => surface("stage", 100.0, 100.0), "nodes" => node!("surface.input", "ssurf", {"surfaceId": "stage"}),
        "nodes" => video("shot"), "nodes" => opacity("faint", out("shot"), num(0.5)),
        "nodes" => layers("stage", "ssurf", &["rect", "dim", "show", "faint", "shot"]),
        "-parameters" => Value::Null});
    let root =
        with!(root, {"parameters" => json!([glow()["parameters"][0], glow()["parameters"][1]])});
    let ir = resolve(&root, &[]);
    let tile = PictureSource::Surface(format!("{}/tile", ir.root_digest));
    let clip = PictureSource::Video("shot".to_owned());
    let expected = [
        ("rect", &tile),
        ("dim", &tile),
        ("show", &tile),
        ("faint", &clip),
        ("shot", &clip),
    ];
    for (at, (maker, shows)) in expected.into_iter().enumerate() {
        let picture = InputSource::Picture {
            made_by: made_by(maker, "value"),
            shows: shows.clone(),
        };
        assert_eq!(
            ir.input("comp", &format!("items[{at}]")),
            Some(&picture),
            "{maker}"
        );
    }
    let stage = InputSource::Surface(format!("{}/stage", ir.root_digest));
    assert_eq!(ir.input("comp", "surface"), Some(&stage));
    // A colour is there as well, whichever way it comes.
    let red = InputSource::Color([1.0, 0.0, 0.0, 1.0]);
    assert_eq!(ir.input("rect", "fill"), Some(&red));
    let paint = node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]});
    let green = resolve(
        &with!(root, {"nodes" => paint, "nodes.rect.inputs.fill" => out("paint")}),
        &[],
    );
    assert_eq!(
        green.input("rect", "fill"),
        Some(&InputSource::Color([0.0, 1.0, 0.0, 1.0]))
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_value_is_fixed_changing_or_not_there_and_never_another() {
    let line = |id: &str, unit: &str, phase: Value| {
        curve(id, unit, vec![key(0.0, 0.0), key(1.0, 100.0)], phase)
    };
    let sum = |id: &str, x: &str| node!("scalar.mulAdd", id, {"inputs": {"x": out(x), "gain": px(2.0), "offset": px(1.0)}});
    let root = with!(film(), {
        "nodes" => line("moves", "unitless", Value::Null), "nodes" => line("held", "unitless", frac(0.25)),
        "nodes" => sum("moved", "moves"), "nodes" => sum("stood", "held"),
        "nodes" => stagger("then", frac(0.5), num(2.0), frac(0.1), frac(0.6)),
        "nodes" => line("after", "unitless", out("then")), "nodes" => sum("last", "after")});
    let ir = resolve(&root, &[&card()]);
    let input = |id: &str, name: &str| ir.effective_scalar(id, name).cloned();
    assert_eq!(input("moved", "x"), Some(sampled("moves")));
    assert_eq!(input("stood", "x"), Some(fixed(25.0)));
    assert_eq!(input("after", "phase"), Some(fixed(0.5)));
    assert_eq!(input("last", "x"), Some(fixed(50.0)));
    // Neither an input nor an occurrence it does not have, nor another kind.
    assert_eq!(
        [
            input("moved", "y"),
            input("gone", "x"),
            input("comp", "surface")
        ],
        [None, None, None]
    );

    // A value that changes goes through a call, and keeps its own name.
    let card = with!(card(), {"-nodes.rect.inputs.x" => Value::Null, "nodes.rect.inputs.x" => par("left"),
        "parameters" => scalar("left", "px", false, [-500.0, 500.0], 0.0),
        "nodes" => node!("compound.repeat", "count", {"count": num(2.0), "definitionDigest": parsed(&inner()).digest(),
            "outputPort": "v", "indexParameterId": "i", "bindings": {"count": par("left")}})});
    let root = with!(film(), {"nodes.call.definitionDigest" => json!(parsed(&card).digest()),
        "nodes" => line("moves", "px", Value::Null), "nodes.call.bindings.left" => out("moves")});
    let below = [&card, &inner()];
    let ir = resolve(&root, &below);
    let moves = InputSource::Scalar(sampled("moves"));
    assert_eq!(ir.call_binding("call", "left"), Some(&moves));
    assert_eq!(
        [ir.input("call", "left"), ir.call_binding("call", "wide")],
        [None, None]
    );
    assert_eq!(ir.input("call/rect", "x"), Some(&moves));
    assert_eq!(
        ir.effective_scalar("call/rect", "width"),
        Some(&fixed(100.0))
    );
    // A child may call a parameter `count` too.
    assert_eq!(
        ir.input("call/count", "count"),
        Some(&InputSource::Scalar(fixed(2.0)))
    );
    assert_eq!(ir.call_binding("call/count", "count"), Some(&moves));
    assert_eq!(
        ir.input("call/count/1/sum", "x"),
        Some(&InputSource::Scalar(fixed(1.0)))
    );
    assert_eq!(ir.input("call/count/1/sum", "offset"), Some(&moves));
    let surfaces =
        qualified_surfaces(&parsed(&root), &closure(&below), &Limits::default()).unwrap();
    assert_eq!(
        surfaces.len(),
        2,
        "a value that changes elsewhere hides no surface"
    );
}

/// A body with a parameter named like the count of the repeat over it.
fn inner() -> Value {
    json!({"schemaVersion": 1,
        "parameters": [scalar("i", "unitless", true, [0.0, 9.0], 0.0), scalar("count", "px", false, [-500.0, 500.0], 0.0)],
        "nodes": [node!("scalar.mulAdd", "sum", {"inputs": {"x": par("i"), "gain": px(1.0), "offset": par("count")}})],
        "outputs": [output("v", "sum", json!({"kind": "scalar", "unit": "px"}))]})
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn a_window_that_ends_before_it_starts_is_refused_by_its_actual_values() {
    let share = |id: &str| scalar(id, "fraction", false, [0.0, 1.0], 0.5);
    let child = json!({"schemaVersion": 1, "parameters": [share("from"), share("to")],
        "surfaces": [surface("tile", 9.0, 9.0)],
        "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), glow()["nodes"][1],
            window("show", out("rect"), par("from"), par("to"), Value::Null)],
        "outputs": [output("pic", "show", json!({"kind": "picture", "surfaceId": "tile"}))]});
    let met = |from: f64, to: f64| {
        let root = with!(film(), {"nodes.call.definitionDigest" => json!(parsed(&child).digest()),
            "nodes.call.bindings" => json!({"from": frac(from), "to": frac(to)})});
        // The ranges overlap, so the definition itself is fine.
        assert_eq!(
            drafted(&root, &closure(&[&child])),
            ("accepted", String::new())
        );
        resolved(&root, &[&child])
            .map(|_| ())
            .map_err(|e| (e.code(), e.to_string()))
    };
    assert_eq!([met(0.2, 0.8), met(0.5, 0.5)], [Ok(()), Ok(())]);
    let (code, message) = met(0.8, 0.2).unwrap_err();
    assert_eq!(code, VALUE);
    for part in ["node call/show", "start", "0.8", "end", "0.2"] {
        assert!(message.contains(part), "{part}: {message}");
    }
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn each_definition_is_checked_once_however_often_it_is_called() {
    let mut def = card();
    let mut below = BTreeMap::new();
    for level in 0..10 {
        let made = parsed(&def);
        let call = |id: &str| with!(timed(id, &made.digest(), envelope(&[ramp()])), {"bindings.wide" => par("wide")});
        def = json!({"schemaVersion": 1, "parameters": card()["parameters"], "surfaces": [surface("tile", 9.0, 9.0)],
            "nodes": [node!("surface.input", "surf", {"surfaceId": "tile"}), call("a"), call("b"),
                layers("tile", "surf", &["a", "b"])],
            "outputs": [output("pic", "comp", json!({"kind": "picture", "surfaceId": "tile"}))]});
        assert_eq!(level, below.len(), "each level is a definition of its own");
        below.insert(made.digest(), made);
    }
    let limits = Limits {
        max_expanded_occurrences: 1 << 20,
        ..Limits::default()
    };
    let checked = |def: &Value, below: &BTreeMap<String, Definition>| {
        DEFINITIONS_CHECKED.set(0);
        let valid = validate_definition(&parsed(def), below, &limits).unwrap();
        (DEFINITIONS_CHECKED.get(), valid.expanded_occurrences)
    };
    let (times, occurrences) = checked(&def, &below);
    assert_eq!((times, occurrences), (11, (1 << 11) - 1));
    // The width of the innermost surface is still known at the outermost.
    let grow = curve(
        "grow",
        "px",
        vec![key(0.0, 1.0), key(1.0, 9.0)],
        Value::Null,
    );
    let bent = with!(def, {"nodes" => grow, "nodes.b.bindings.wide" => out("grow")});
    let refused = validate_definition(&parsed(&bent), &below, &limits).unwrap_err();
    let (code, message) = (refused.code(), refused.to_string());
    assert_eq!(code, UNAVAILABLE);
    assert!(
        message.contains("node b") && message.contains("a surface side"),
        "{message}"
    );
    // Nor does a count make it more.
    let repeated = |count: f64| {
        let parent = with!(parent(&body()), {"nodes.rep.count" => num(count)});
        let body = with!(body(), {"parameters.index.ty.max" => json!(1e6)});
        let parent = with!(parent, {"nodes.rep.definitionDigest" => json!(parsed(&body).digest())});
        checked(&parent, &closure(&[&body]))
    };
    assert_eq!([repeated(1.0), repeated(100_000.0)], [(2, 2), (2, 100_001)]);
}
