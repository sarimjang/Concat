//! Surface parameters and the four composition-item nodes: structure,
//! expansion, rights, packaging and editing.

use super::*;
use serde_json::{Value, json};

pub(super) fn px(value: f64) -> Value {
    json!({"kind": "literalScalar", "value": value, "unit": "px"})
}

pub(super) fn num(value: f64) -> Value {
    json!({"kind": "literalScalar", "value": value, "unit": "unitless"})
}

pub(super) fn deg(value: f64) -> Value {
    json!({"kind": "literalScalar", "value": value, "unit": "deg"})
}

pub(super) fn port(node: &str, port: &str) -> Value {
    json!({"kind": "nodeOutput", "node": node, "port": port})
}

pub(super) fn out(node: &str) -> Value {
    port(node, "value")
}

pub(super) fn par(id: &str) -> Value {
    json!({"kind": "parameterRef", "parameterId": id})
}

pub(super) fn surface(id: &str, width: f64, height: f64) -> Value {
    let side = |value: f64| json!({"kind": "literal", "value": value});
    json!({"id": id, "width": side(width), "height": side(height)})
}

/// A scalar parameter over `min..=max`, defaulting to `default`.
pub(super) fn scalar(id: &str, unit: &str, integer: bool, domain: [f64; 2], default: f64) -> Value {
    json!({"id": id,
        "ty": {"kind": "scalar", "unit": unit, "integerOnly": integer, "min": domain[0], "max": domain[1]},
        "default": {"kind": "scalar", "value": default, "unit": unit}})
}

pub(super) fn surface_param(id: &str) -> Value {
    json!({"id": id, "ty": {"kind": "surfaceRef"}, "default": {"kind": "unbound"}})
}

/// `node!("kind", "id", { .. })`: a version 1 node with those fields.
macro_rules! node {
    ($kind:literal, $id:expr, { $($fields:tt)* }) => {
        json!({"kind": $kind, "id": $id, "version": 1, $($fields)*})
    };
}
pub(super) use node;

/// `with!(def, { "path" => value, .. })`: `def` after each [`set`].
macro_rules! with {
    ($def:expr, { $($path:expr => $value:expr),+ $(,)? }) => {{
        let mut def: Value = $def;
        $(set(&mut def, $path, $value);)+
        def
    }};
}
pub(super) use with;

pub(super) fn output(id: &str, node: &str, ty: Value) -> Value {
    json!({"id": id, "node": node, "port": "value", "ty": ty})
}

/// A `picture.place` of `picture` on `target` at `x`, untransformed.
pub(super) fn place(id: &str, picture: Value, target: Value, x: Value) -> Value {
    node!("picture.place", id, {"inputs": {"picture": picture, "target": target, "positionX": x,
        "positionY": px(0.0), "pivotX": px(0.0), "pivotY": px(0.0), "scaleX": num(1.0), "scaleY": num(1.0),
        "rotationDeg": deg(0.0)}})
}

/// A 100 x 100 Tile placed on the caller's `target` at `index * gain`.
pub(super) fn body() -> Value {
    json!({"schemaVersion": 1,
        "parameters": [surface_param("target"),
            scalar("index", "unitless", true, [0.0, 9.0], 0.0),
            scalar("gain", "px", false, [0.0, 400.0], 50.0)],
        "surfaces": [surface("tile", 100.0, 100.0)],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "tile"}),
            node!("shape.rectangle", "rect", {"surfaceId": "tile", "inputs": {
                "surface": out("surf"), "x": px(0.0), "y": px(0.0), "width": px(100.0), "height": px(100.0),
                "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}}),
            node!("parameter.ref", "onto", {"parameterId": "target"}),
            node!("scalar.mulAdd", "shift", {"inputs": {"x": par("index"), "gain": par("gain"), "offset": px(0.0)}}),
            place("place", out("rect"), out("onto"), out("shift"))],
        "outputs": [output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))]})
}

/// Repeats `body` twice on its own 240 x 100 stage and composites the list.
pub(super) fn parent(body: &Value) -> Value {
    json!({"schemaVersion": 1,
        "parameters": [scalar("many", "unitless", true, [0.0, 4.0], 3.0)],
        "surfaces": [surface("stage", 240.0, 100.0)],
        "nodes": [
            node!("surface.input", "ssurf", {"surfaceId": "stage"}),
            node!("compound.repeat", "rep", {"count": num(2.0),
                "definitionDigest": parsed(body).digest(), "outputPort": "item", "indexParameterId": "index",
                "bindings": {"target": out("ssurf"), "gain": px(120.0)}}),
            node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")})],
        "outputs": [output("pic", "list", json!({"kind": "picture", "surfaceId": "stage"}))]})
}

/// Sets one field, or removes it when `path` starts with `-`. Array members
/// go by their `id`; a path that ends at an array appends to it.
pub(super) fn set(def: &mut Value, path: &str, value: Value) {
    fn step<'a>(here: &'a mut Value, part: &str) -> &'a mut Value {
        match here {
            Value::Array(items) => items
                .iter_mut()
                .find(|item| item["id"] == part)
                .unwrap_or_else(|| panic!("no member {part}")),
            other => &mut other[part],
        }
    }
    let (remove, path) = match path.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, path),
    };
    let (parents, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut here = def;
    for part in parents.split('.').filter(|part| !part.is_empty()) {
        here = step(here, part);
    }
    if remove {
        here.as_object_mut().expect("object").remove(last);
    } else if let Value::Array(items) = &mut here[last] {
        items.push(value);
    } else {
        here[last] = value;
    }
}

pub(super) fn parsed(def: &Value) -> Definition {
    parse_definition(&def.to_string(), &Limits::default()).unwrap_or_else(|e| panic!("{e}: {def}"))
}

pub(super) fn closure(defs: &[&Value]) -> BTreeMap<String, Definition> {
    defs.iter()
        .map(|def| parsed(def))
        .map(|def| (def.digest(), def))
        .collect()
}

/// How a draft of `def` ends: `accepted`, or the code and message of its
/// refusal. A refused one must leave no snapshot.
pub(super) fn drafted(
    def: &Value,
    resolver: &BTreeMap<String, Definition>,
) -> (&'static str, String) {
    let mut ws = Workspace::new("ws-repeat", 1, Limits::default());
    let made = parse_definition(&def.to_string(), &Limits::default())
        .and_then(|def| ws.create_draft(&owner(), &def, resolver));
    assert_eq!(ws.draft_count(), usize::from(made.is_ok()));
    match made {
        Ok(_) => ("accepted", String::new()),
        Err(e) => (e.code(), e.to_string()),
    }
}

/// `base` is accepted, and each case's edits to it are refused with that
/// code and a message naming every listed part.
pub(super) type Case<'a> = (&'a [(&'a str, Value)], &'a str, &'a [&'a str]);

pub(super) fn refuses(base: &Value, defs: &[&Value], cases: &[Case]) {
    let resolver = closure(defs);
    assert_eq!(drafted(base, &resolver), ("accepted", String::new()));
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(edits, code, named)| {
            let mut def = base.clone();
            for (path, value) in *edits {
                set(&mut def, path, value.clone());
            }
            let (got, message) = drafted(&def, &resolver);
            let located = named.iter().all(|part| message.contains(part));
            (got != *code || !located).then(|| format!("{edits:?} wants {code}: {got}: {message}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

pub(super) const VALUE: &str = "invalidValue";
pub(super) const TYPE: &str = "typeMismatch";
pub(super) const DANGLING: &str = "danglingBinding";
pub(super) const SHAPE: &str = "invalidDefinition";
const NON_FINITE: &str = "nonFinite";
pub(super) const UNSUPPORTED: &str = "unsupportedVersion";

/// Rows of `path => value, ..; CODE "named" ..;` as [`Case`]s.
macro_rules! cases {
    ($($($path:expr => $value:expr),+; $code:ident $($part:literal)+;)*) => {
        &[$((&[$(($path, $value)),+], $code, &[$($part),+])),*]
    };
}
pub(super) use cases;

// spectra-scenario: creation-modules / Unbound is not a general default
// spectra-scenario: creation-modules / Missing or misused surface binding
// spectra-scenario: creation-modules / Two surface parameters stay distinct
#[test]
fn a_surface_parameter_only_targets_a_placement() {
    let unbound = json!({"kind": "unbound"});
    let tint = json!({"id": "tint", "ty": {"kind": "color"}, "default": unbound});
    let side = json!({"id": "side", "ty": {"kind": "surfaceDimension", "min": 1, "max": 9}, "default": unbound});
    let zero = json!({"kind": "scalar", "value": 0, "unit": "px"});
    let item = |target: &str| json!({"kind": "compositionItem", "parameterId": target});
    let side_of = |id: &str| json!({"kind": "parameter", "parameterId": id});
    let ordered = ordered("tile", "onto", "rect");
    let list = node!("composite.list", "list", {"surfaceId": "tile", "surface": out("onto"), "items": out("rect")});
    let canvas = json!({"id": "canvas", "node": "onto", "port": "value", "ty": {"kind": "surfaceRef", "surfaceId": "target"}});
    refuses(
        &body(),
        &[],
        cases! {
            "parameters.target.default" => zero; VALUE "target";
            "parameters.gain.default" => unbound.clone(); VALUE "gain";
            "parameters" => tint; VALUE "tint";
            "parameters" => side; VALUE "side";
            "nodes.rect.inputs.surface" => out("onto"); TYPE "node rect" "\"target\"";
            "nodes.rect.inputs.surface" => par("target"); TYPE "node rect" "\"target\"";
            "nodes.rect.inputs.x" => par("target"); TYPE "node rect" "\"target\"";
            "nodes.rect.inputs.height" => par("target"); TYPE "node rect" "\"target\"";
            "nodes.rect.inputs.fill" => par("target"); TYPE "node rect" "\"target\"";
            "nodes" => ordered; TYPE "node comp" "\"target\"";
            "nodes" => list; TYPE "node list" "\"target\"";
            "surfaces.tile.width" => side_of("target"); VALUE "surface tile" "target";
            "surfaces.tile.height" => side_of("target"); VALUE "surface tile" "target";
            "nodes.place.inputs.target" => par("target"); TYPE "node place" "input target";
            // The placement and the output must agree on one of two parameters.
            "parameters" => surface_param("other"), "outputs.item.ty" => item("other"); TYPE "other" "node place";
            // An item on the body's own surface has no caller-visible target.
            "nodes.place.inputs.target" => out("surf"); TYPE "node place";
            "nodes.place.inputs.target" => out("surf"), "outputs.item.ty" => item("tile"); TYPE "node place";
            "outputs" => canvas; TYPE "node onto";
            "parameters.target.ty.extra" => json!(1); SHAPE "extra";
            "parameters.target.default.extra" => json!(1); SHAPE "extra";
        },
    );
    let agreeing = with!(body(), {"parameters" => surface_param("other"),
        "nodes.onto.parameterId" => json!("other"), "outputs.item.ty" => item("other")});
    assert_eq!(drafted(&agreeing, &BTreeMap::new()).0, "accepted");
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn mul_add_and_place_inputs_are_checked() {
    let free = |id: &str, bound: &str| {
        let mut param = scalar(id, "px", false, [0.0, 1.0], 0.5);
        param["ty"][bound] = Value::Null;
        param
    };
    let shift = |input: &str| format!("nodes.shift.inputs.{input}");
    let at = |input: &str| format!("nodes.place.inputs.{input}");
    let (x, gain, offset, bias) = (shift("x"), shift("gain"), shift("offset"), shift("bias"));
    let missing = format!("-{offset}");
    let relay = node!("parameter.ref", "relay", {"parameterId": "free"});
    refuses(
        &body(),
        &[],
        cases! {
            &offset => deg(0.0); TYPE "node shift" "input offset";
            &x => px(1.0); TYPE "node shift" "input x";
            &gain => out("rect"); TYPE "node shift" "input gain";
            "parameters" => free("free", "max"), &gain => par("free"); VALUE "node shift" "input gain";
            "parameters" => free("free", "min"), "nodes" => relay, &offset => out("relay"); VALUE "node shift" "input offset";
            &gain => px(1e308); NON_FINITE "node shift";
            &missing => Value::Null; VALUE "node shift" "offset";
            &bias => px(0.0); VALUE "node shift" "bias";
            &at("positionX") => deg(0.0); TYPE "node place" "input positionX";
            &at("scaleY") => px(1.0); TYPE "node place" "input scaleY";
            &at("rotationDeg") => num(1.0); TYPE "node place" "input rotationDeg";
            &at("picture") => out("surf"); TYPE "node place" "input picture";
            &at("target") => px(0.0); TYPE "node place" "input target";
            &at("scale") => num(1.0); VALUE "node place" "scale";
            &at("picture") => port("shift", "sum"); DANGLING "node shift" "sum";
            "nodes.shift.extra" => json!(1); SHAPE "extra";
            // The width needs a lower bound above zero; index * gain reaches 0.
            "nodes.rect.inputs.width" => out("shift"); VALUE "rectangle width";
        },
    );
    // The derived range is what proves it positive.
    let raised = with!(body(), {&offset => px(1.0), "nodes.rect.inputs.width" => out("shift")});
    assert_eq!(drafted(&raised, &BTreeMap::new()).0, "accepted");
    let nan = |id: &str, input: &str| {
        let mut def = parsed(&body());
        let node = def.nodes.iter_mut().find(|n| n.id() == id);
        if let Some(Node::ScalarMulAdd { inputs, .. } | Node::PicturePlace { inputs, .. }) = node {
            inputs.insert(input.into(), scalar_binding(f64::NAN, Unit::Px));
        }
        let refused = validate_definition(&def, &BTreeMap::new(), &Limits::default()).unwrap_err();
        (refused.code(), refused.to_string().contains(input))
    };
    assert_eq!(
        [nan("shift", "gain"), nan("place", "pivotY")],
        [("nonFinite", true); 2]
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_mul_add_range_spans_every_corner_and_is_whole_only_when_its_inputs_are() {
    // Binding the sum to a parameter over `domain` proves its range is inside.
    let fits = |inputs: [([f64; 2], bool); 3], domain: [f64; 2], integer: bool| {
        let body = json!({"schemaVersion": 1,
            "parameters": [scalar("i", "unitless", true, [0.0, 9.0], 0.0), scalar("into", "px", integer, domain, domain[0])],
            "nodes": [node!("parameter.ref", "n", {"parameterId": "into"})],
            "outputs": [output("v", "n", json!({"kind": "scalar", "unit": "px"}))]});
        let [x, gain, offset] = inputs;
        let param = |id: &str, unit: &str, (domain, whole): ([f64; 2], bool)| {
            scalar(id, unit, whole, domain, domain[0])
        };
        let root = json!({"schemaVersion": 1,
            "parameters": [param("x", "unitless", x), param("gain", "px", gain), param("offset", "px", offset)],
            "nodes": [
                node!("scalar.mulAdd", "sum", {"inputs": {"x": par("x"), "gain": par("gain"), "offset": par("offset")}}),
                node!("compound.repeat", "rep", {"count": num(2.0), "definitionDigest": parsed(&body).digest(),
                    "outputPort": "v", "indexParameterId": "i", "bindings": {"into": out("sum")}})],
            "outputs": [output("o", "sum", json!({"kind": "scalar", "unit": "px"}))]});
        let (code, message) = drafted(&root, &closure(&[&body]));
        assert!(
            code == "accepted" || (code == TYPE && message.contains("input into")),
            "{message}"
        );
        code == "accepted"
    };
    for (x, gain, offset, range) in [
        ([0.0, 3.0], [-2.0, -1.0], [0.0, 0.0], [-6.0, 0.0]),
        ([-3.0, -1.0], [2.0, 5.0], [0.0, 0.0], [-15.0, -2.0]),
        ([-3.0, -1.0], [-4.0, -2.0], [-1.0, 1.0], [1.0, 13.0]),
        ([-2.0, 3.0], [-5.0, 1.0], [10.0, 20.0], [-5.0, 30.0]),
    ] {
        // Pairing lower with lower and upper with upper, either way round,
        // is a different range.
        let [low, high] = [0, 1].map(|end| x[end] * gain[end] + offset[end]);
        assert!(![[low, high], [high, low]].contains(&range), "{range:?}");
        let within = |domain| {
            fits(
                [x, gain, offset].map(|domain| (domain, false)),
                domain,
                false,
            )
        };
        let [lower, upper] = range;
        assert_eq!(
            [
                within(range),
                within([lower + 1.0, upper]),
                within([lower, upper - 1.0])
            ],
            [true, false, false],
            "{x:?} * {gain:?} + {offset:?}"
        );
    }
    // Whole bounds do not make an input whole.
    let whole = [[0.0, 3.0], [0.0, 2.0], [0.0, 5.0]].map(|domain| (domain, true));
    assert!(fits(whole, [0.0, 11.0], true));
    for input in 0..3 {
        let mut inputs = whole;
        inputs[input].1 = false;
        assert_eq!(
            [true, false].map(|integer| fits(inputs, [0.0, 11.0], integer)),
            [false, true],
            "input {input}"
        );
    }
}

/// An M1 composite of `picture` alone.
fn ordered(surface_id: &str, surface: &str, picture: &str) -> Value {
    json!({"kind": "composite.ordered", "id": "comp", "version": 1, "surfaceId": surface_id, "surface": out(surface),
        "items": [{"picture": out(picture), "placement":
            {"positionX": 0, "positionY": 0, "pivotX": 0, "pivotY": 0, "scale": 1, "rotationDeg": 0}}]})
}

/// A definition whose one surface is handed out by reference.
fn canvas() -> Value {
    json!({"schemaVersion": 1, "surfaces": [surface("far", 240.0, 100.0)],
        "nodes": [node!("surface.input", "fsurf", {"surfaceId": "far"})],
        "outputs": [output("out", "fsurf", json!({"kind": "surfaceRef", "surfaceId": "far"}))]})
}

/// [`body`] with further outputs and parameters for a repeat to reach.
fn wide_body() -> Value {
    with!(body(), {
        "parameters" => json!({"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 0, 1]}}),
        "parameters" => json!({"id": "side", "ty": {"kind": "surfaceDimension", "min": 1, "max": 90},
            "default": {"kind": "scalar", "value": 9, "unit": "px"}}),
        "parameters" => scalar("steps", "unitless", true, [0.0, 9.0], 0.0),
        "outputs" => output("pic", "rect", json!({"kind": "picture", "surfaceId": "tile"})),
        "outputs" => output("canvas", "surf", json!({"kind": "surfaceRef", "surfaceId": "tile"})),
        "outputs" => output("shifted", "shift", json!({"kind": "scalar", "unit": "px"})),
    })
}

// spectra-scenario: creation-modules / Missing or misused surface binding
// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_repeat_binds_only_what_its_body_can_take() {
    let body = wide_body();
    let digest = json!(parsed(&body).digest());
    let far = node!("compound.call", "far", {"definitionDigest": parsed(&canvas()).digest(), "bindings": {}});
    let call = node!("compound.call", "call", {"definitionDigest": digest, "bindings": {"target": out("ssurf")}});
    let bare = node!("compound.call", "call", {"definitionDigest": digest, "bindings": {}});
    let relay = node!("parameter.ref", "relay", {"parameterId": "outer"});
    let literal =
        |value: f64, unit: &str| node!("literal.scalar", "lit", {"value": value, "unit": unit});
    let paint = node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]});
    let bind = |name: &str| format!("nodes.rep.bindings.{name}");
    let (target, gain, index) = (bind("target"), bind("gain"), bind("index"));
    let (side, steps, tint) = (bind("side"), bind("steps"), bind("tint"));
    let missing = format!("-{target}");
    let (count, exit) = ("nodes.rep.count", "nodes.rep.outputPort");
    let picked = "nodes.rep.indexParameterId";
    let mut open = scalar("open", "unitless", true, [0.0, 4.0], 0.0);
    open["ty"]["max"] = Value::Null;
    let base = parent(&body);
    refuses(
        &base,
        &[&body, &canvas()],
        cases! {
            &missing => Value::Null; VALUE "node rep" "input target";
            &target => px(0.0); TYPE "node rep" "input target";
            "nodes" => far, &target => port("far", "out"); TYPE "node rep" "input target";
            "parameters" => surface_param("outer"), "nodes" => relay, &target => out("relay"); TYPE "node rep" "input target";
            "parameters" => surface_param("outer"), &target => par("outer"); TYPE "node rep" "input target";
            "nodes" => call; TYPE "call" "target";
            "nodes" => bare; TYPE "call" "target";
            count => num(1.5); VALUE "node rep" "input count";
            count => num(-1.0); VALUE "node rep" "input count";
            count => px(2.0); TYPE "node rep" "input count";
            "parameters" => open, count => par("open"); VALUE "node rep" "input count";
            "parameters" => scalar("part", "unitless", false, [0.0, 4.0], 0.0), count => par("part"); VALUE "node rep" "input count";
            "parameters" => scalar("below", "unitless", true, [-1.0, 4.0], 0.0), count => par("below"); VALUE "node rep" "input count";
            "nodes" => literal(2.0, "unitless"), count => out("lit"); TYPE "node rep" "input count";
            count => num(11.0); VALUE "node rep" "index parameter index";
            picked => json!("gain"); TYPE "node rep" "index parameter gain";
            picked => json!("nope"); DANGLING "node rep" "nope";
            &index => num(0.0); VALUE "node rep" "index parameter index";
            exit => json!("pic"); TYPE "node rep" "pic";
            exit => json!("canvas"); TYPE "node rep" "canvas";
            exit => json!("nope"); DANGLING "node rep" "nope";
            "nodes" => literal(50.0, "px"), &side => out("lit"); TYPE "node rep" "side";
            "nodes" => literal(500.0, "px"), &gain => out("lit"); TYPE "node rep" "gain";
            "nodes" => literal(5.0, "deg"), &gain => out("lit"); TYPE "node rep" "gain";
            "nodes" => literal(1.5, "unitless"), &steps => out("lit"); TYPE "node rep" "steps";
            "nodes" => literal(1.0, "unitless"), &tint => out("lit"); TYPE "node rep" "tint";
            "nodes" => paint.clone(), &gain => out("paint"); TYPE "node rep" "gain";
            &bind("nope") => px(0.0); DANGLING "node rep" "nope";
            "nodes.rep.extra" => json!(1); SHAPE "extra";
            "-nodes.rep.outputPort" => Value::Null; SHAPE "outputPort";
            "nodes.rep.version" => json!(2); UNSUPPORTED "2";
        },
    );
    let sum = node!("scalar.mulAdd", "sum", {"inputs": {"x": out("lit"), "gain": px(100.0), "offset": px(100.0)}});
    let fits = with!(base, {"nodes" => literal(3.0, "unitless"), "nodes" => paint, "nodes" => sum,
        &gain => out("sum"), &steps => out("lit"), &tint => out("paint"), &side => px(50.0), count => par("many")});
    assert_eq!(drafted(&fits, &closure(&[&body])).0, "accepted");
    // An index that starts at 1 cannot take the first occurrence's 0.
    let from_one = with!(self::body(), {"parameters.index.ty.min" => json!(1), "parameters.index.default.value" => json!(1)});
    refuses(
        &with!(parent(&from_one), {count => num(0.0)}),
        &[&from_one],
        cases! {
            count => num(1.0); VALUE "node rep" "index parameter index";
            count => num(2.0); VALUE "node rep" "index parameter index";
        },
    );
}

/// [`body`] with a `second` surface parameter, its item placed on and its
/// output naming the one called `named`; and a [`parent`] with an `other`
/// surface that binds the two.
pub(super) fn twin(named: &str, target: &str, second: &str) -> (Value, Value) {
    let twin = with!(body(), {"parameters" => surface_param("second"), "nodes.onto.parameterId" => json!(named),
        "outputs.item.ty.parameterId" => json!(named)});
    let def = with!(parent(&twin), {"surfaces" => surface("other", 240.0, 100.0),
        "nodes" => node!("surface.input", "osurf", {"surfaceId": "other"}),
        "nodes.rep.bindings.target" => out(target), "nodes.rep.bindings.second" => out(second)});
    (def, twin)
}

// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn only_a_composite_list_takes_a_list_and_only_on_its_own_surface() {
    let body = wide_body();
    let ordered = ordered("stage", "ssurf", "rep");
    let other = surface("other", 240.0, 100.0);
    let osurf = node!("surface.input", "osurf", {"surfaceId": "other"});
    let as_item = json!({"id": "all", "node": "rep", "port": "value", "ty": {"kind": "compositionItem", "parameterId": "many"}});
    let items = "nodes.list.items";
    refuses(
        &parent(&body),
        &[&body],
        cases! {
            "surfaces" => other.clone(), "nodes" => osurf.clone(), "nodes.rep.bindings.target" => out("osurf"); TYPE "node list" "input items";
            "surfaces" => other, "nodes" => osurf, "nodes.list.surface" => out("osurf"); TYPE "node list" "input surface";
            "nodes.rep.outputPort" => json!("shifted"); TYPE "node list" "input items";
            items => out("ssurf"); TYPE "node list" "input items";
            items => par("many"); TYPE "node list" "input items";
            items => port("rep", "items"); DANGLING "node rep" "items";
            "nodes.list.surfaceId" => json!("nope"); DANGLING "node list" "nope";
            "nodes" => ordered; TYPE "comp";
            "outputs" => as_item; TYPE "all" "node rep";
        },
    );
    // Of two bound surfaces, only the one the output names is the target.
    let bound = |named: &str, target: &str, second: &str| {
        let (def, twin) = twin(named, target, second);
        drafted(&def, &closure(&[&twin])).0
    };
    assert_eq!(
        [
            bound("target", "ssurf", "osurf"),
            bound("target", "osurf", "ssurf")
        ],
        ["accepted", TYPE]
    );
    assert_eq!(
        [
            bound("second", "osurf", "ssurf"),
            bound("second", "ssurf", "osurf")
        ],
        ["accepted", TYPE]
    );
    // A number list is legal by itself; it only has no consumer yet.
    let mut unread = with!(parent(&body), {"nodes.rep.outputPort" => json!("shifted"), "outputs.pic.node" => json!("ssurf"),
        "outputs.pic.ty" => json!({"kind": "surfaceRef", "surfaceId": "stage"})});
    unread["nodes"].as_array_mut().unwrap().pop();
    assert_eq!(drafted(&unread, &closure(&[&body])).0, "accepted");
    // One output of one definition: called once it is that value and can be
    // declared, repeated it is a list and cannot.
    let plain = json!({"schemaVersion": 1, "parameters": [scalar("i", "unitless", true, [0.0, 9.0], 0.0)],
        "nodes": [node!("literal.scalar", "size", {"value": 3.0, "unit": "px"}), node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]})],
        "outputs": [output("shifted", "size", json!({"kind": "scalar", "unit": "px"})), output("tint", "paint", json!({"kind": "color"}))]});
    let digest = parsed(&plain).digest();
    for made in plain["outputs"].as_array().unwrap() {
        let exit = made["id"].as_str().unwrap();
        let once = json!({"schemaVersion": 1,
            "nodes": [node!("compound.call", "once", {"definitionDigest": digest, "bindings": {}}),
                node!("compound.repeat", "rep", {"count": num(1.0), "definitionDigest": digest, "outputPort": exit,
                    "indexParameterId": "i", "bindings": {}})],
            "outputs": [{"id": "all", "node": "once", "port": exit, "ty": made["ty"]}]});
        refuses(
            &once,
            &[&plain],
            cases! {"outputs.all.node" => json!("rep"), "outputs.all.port" => json!("value"); TYPE "all" "node rep";},
        );
    }
}

/// Forwards one number, and in nodes `r0`, `r1`, .. calls each digest once
/// or repeats it that many times.
fn calling(calls: &[(&str, Option<f64>)]) -> Definition {
    let mut def = json!({"schemaVersion": 1, "parameters": [scalar("i", "unitless", true, [0.0, 1e9], 0.0)],
        "nodes": [node!("parameter.ref", "n", {"parameterId": "i"})],
        "outputs": [output("v", "n", json!({"kind": "scalar", "unit": "unitless"}))]});
    for (at, (digest, count)) in calls.iter().enumerate() {
        let id = format!("r{at}");
        let node = match count {
            None => node!("compound.call", id, {"definitionDigest": digest, "bindings": {}}),
            Some(count) => {
                node!("compound.repeat", id, {"count": num(*count), "definitionDigest": digest,
                "outputPort": "v", "indexParameterId": "i", "bindings": {}})
            }
        };
        set(&mut def, "nodes", node);
    }
    parsed(&def)
}

// spectra-scenario: creation-modules / Missing or misused surface binding
#[test]
fn a_plain_call_names_itself_when_a_binding_does_not_fit() {
    // Two parameters that a caller's surface parameter cannot be bound to.
    let tinted = json!({"schemaVersion": 1,
        "parameters": [scalar("gain", "px", false, [0.0, 400.0], 50.0),
            json!({"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 0, 1]}})],
        "nodes": [node!("parameter.ref", "n", {"parameterId": "gain"})],
        "outputs": [output("v", "n", json!({"kind": "scalar", "unit": "px"}))]});
    let digest = parsed(&tinted).digest();
    let base = with!(body(), {"nodes" => node!("compound.call", "plain", {"definitionDigest": digest, "bindings": {}})});
    refuses(
        &base,
        &[&tinted],
        cases! {
            "nodes.plain.bindings.gain" => par("target"); TYPE "node plain" "target";
            "nodes.plain.bindings.tint" => par("target"); TYPE "node plain" "tint";
        },
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn checking_a_composite_copies_no_picture_type() {
    let copied = |items: usize| {
        let mut def = with!(wide_body(), {"nodes" => ordered("tile", "surf", "rect")});
        let comp = def["nodes"].as_array_mut().unwrap().last_mut().unwrap();
        let item = comp["items"][0].clone();
        comp["items"] = vec![item; items].into();
        SIGNATURES_COPIED.set(0);
        assert_eq!(drafted(&def, &BTreeMap::new()).0, "accepted");
        SIGNATURES_COPIED.get()
    };
    assert_eq!(copied(1), copied(500));
}

/// Repeats `digest` in `width` separate nodes.
fn repeating(digest: Option<&str>, width: usize, count: f64) -> Definition {
    let calls: Vec<_> = digest
        .map(|digest| (digest, Some(count)))
        .into_iter()
        .collect();
    calling(&calls.repeat(width))
}

/// `levels` of [`repeating`] over a leaf: the outermost and its closure.
fn tower(levels: usize, width: usize, count: f64) -> (Definition, BTreeMap<String, Definition>) {
    let mut top = repeating(None, 0, 0.0);
    let mut below = BTreeMap::new();
    for _ in 0..levels {
        let next = repeating(Some(&top.digest()), width, count);
        below.insert(top.digest(), std::mem::replace(&mut top, next));
    }
    (top, below)
}

// spectra-scenario: creation-modules / Expansion is not uniqueness
#[test]
fn repeat_counts_multiply_into_every_expansion_limit() {
    let expand = |levels, width, count: f64, max_depth, max_expanded_occurrences| {
        let (top, below) = tower(levels, width, count);
        let limits = Limits {
            max_depth,
            max_expanded_occurrences,
            ..Default::default()
        };
        validate_definition(&top, &below, &limits)
            .map(|v| (v.expanded_occurrences, v.max_depth, v.closure_digests.len()))
            .map_err(|e| e.to_string())
    };
    let refused = |what: &str| Err(format!("resource limit exceeded: {what}"));
    let (default, any) = (Limits::default().max_expanded_occurrences, usize::MAX);
    assert_eq!(expand(2, 1, 3.0, 16, 13), Ok((13, 2, 3)));
    let too_many = refused("expandedOccurrences");
    assert_eq!(expand(2, 1, 3.0, 16, 12), too_many);
    assert_eq!(expand(3, 1, 100.0, 16, default), too_many);
    // 1 + 1e6 + 1e12 + 1e18: no walk per occurrence could finish.
    let counted = Ok((1_000_001_000_001_000_001, 3, 4));
    assert_eq!(expand(3, 1, 1e6, 16, any), counted);
    assert_eq!(expand(4, 1, 1e6, 16, any), too_many, "past usize");
    assert_eq!(expand(3, 1, 1.0, 2, any), refused("depth"));
    // Nothing is counted at zero, yet 8^16 paths still lead to the leaf.
    assert_eq!(expand(16, 8, 0.0, 16, default), Ok((1, 16, 17)));
    assert_eq!(expand(3, 1, 0.0, 2, default), refused("depth"));

    let stand_in = "b".repeat(64);
    for count in [0.0, 2.0] {
        let first = repeating(Some(&stand_in), 1, count);
        let second = repeating(Some(&first.digest()), 1, count);
        let below = [(first.digest(), first.clone()), (stand_in.clone(), second)];
        let refused = validate_definition(&first, &below.into(), &Limits::default()).unwrap_err();
        assert_eq!(refused.code(), "cycle");
        assert!(refused.to_string().contains("node r0"), "{refused}");
    }
}

// spectra-scenario: creation-modules / Expansion is not uniqueness
#[test]
fn the_first_limit_or_fault_in_node_order_is_the_one_reported() {
    let mut below = BTreeMap::new();
    let mut add = |calls: &[(&str, Option<f64>)]| {
        let def = calling(calls);
        let digest = def.digest();
        below.insert(digest.clone(), def);
        digest
    };
    let (absent, malformed, looping) = ("c".repeat(64), "C".repeat(64), "b".repeat(64));
    let faults = [
        (&absent, "missingDependency"),
        (&malformed, VALUE),
        (&looping, "cycle"),
    ];
    let leaf = add(&[]);
    let thirty = add(&[(leaf.as_str(), None); 30]);
    // The same faults one level down, each behind six leaves.
    let inner = faults.map(|(fault, code)| (add(&[(&leaf, Some(6.0)), (fault, None)]), code));
    let pair = add(&[(&leaf, None)]);
    let deep = add(&[(&leaf, None), (&leaf, None), (&leaf, None), (&pair, None)]);
    let via = add(&[(&deep, None)]);
    below.insert(looping.clone(), calling(&[(&looping, None)]));

    let refused = |calls: &[(&str, Option<f64>)], max_depth, max_expanded_occurrences| {
        let limits = Limits {
            max_depth,
            max_expanded_occurrences,
            ..Default::default()
        };
        match validate_definition(&calling(calls), &below, &limits).unwrap_err() {
            ModuleError::ResourceLimit(what) => what,
            other => other.code(),
        }
    };
    let mut found = Vec::new();
    // 1 + 20 * 31 of M1's own calls, or 1 + 512 repeats, pass 512.
    for over in [
        vec![(thirty.as_str(), None); 20],
        vec![(leaf.as_str(), Some(512.0))],
    ] {
        for (fault, code) in faults {
            let fault = vec![(fault.as_str(), None)];
            let after = refused(&[over.clone(), fault.clone()].concat(), 16, 512);
            let before = refused(&[fault, over.clone()].concat(), 16, 512);
            found.push((code, after, before));
        }
    }
    // 1 + 100 * (1 + 6) pass it ahead of the fault; 1 + 2 * (1 + 6) do not.
    for (inner, code) in &inner {
        let [after, before] = [100.0, 2.0].map(|count| refused(&[(inner, Some(count))], 16, 512));
        found.push((*code, after, before));
    }
    let wanted: Vec<_> = found
        .iter()
        .map(|(code, ..)| (*code, "expandedOccurrences", *code))
        .collect();
    // `deep` is known from the first call when `via` takes it one level
    // further down: its pair is then the 13th occurrence, and only below
    // that is anything deeper than 3.
    let twice = |limit| refused(&[(&deep, None), (&via, None)], 3, limit);
    assert_eq!(
        (found, [twice(12), twice(13)]),
        (wanted, ["expandedOccurrences", "depth"]),
        "(fault, met after the limit, met before it), and the shared call"
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn validation_copies_only_the_outputs_that_are_read() {
    // 15 levels under a count of 0, each calling the next 250 times and
    // handing on its 60 outputs from the first of those calls.
    let picture = json!({"kind": "picture", "surfaceId": "tile"});
    let number = json!({"kind": "scalar", "unit": "unitless"});
    let index = || scalar("i", "unitless", true, [0.0, 9.0], 0.0);
    let mut level = body();
    level["parameters"] = json!([index()]);
    level["nodes"].as_array_mut().unwrap().truncate(2);
    set(
        &mut level,
        "nodes",
        node!("parameter.ref", "n", {"parameterId": "i"}),
    );
    let exits = |from: &dyn Fn(usize) -> (&'static str, String)| -> Vec<Value> {
        (0..60)
            .map(|at| {
                let (node, port) = from(at);
                let ty = if at == 0 { &number } else { &picture };
                json!({"id": format!("o{at}"), "node": node, "port": port, "ty": ty})
            })
            .collect()
    };
    level["outputs"] = exits(&|at| (if at == 0 { "n" } else { "rect" }, "value".to_owned())).into();
    let mut below = BTreeMap::new();
    for _ in 0..15 {
        let next = parsed(&level);
        let calls = (0..250).map(|at| {
            node!("compound.call", format!("c{at}"), {"definitionDigest": next.digest(), "bindings": {}})
        });
        level = json!({"schemaVersion": 1, "parameters": [index()], "nodes": calls.collect::<Vec<_>>(),
            "outputs": exits(&|at| ("c0", format!("o{at}")))});
        below.insert(next.digest(), next);
    }
    let top = parsed(&level);
    let root = json!({"schemaVersion": 1, "nodes": [node!("literal.scalar", "one", {"value": 1.0, "unit": "unitless"}),
        node!("compound.repeat", "none", {"count": num(0.0), "definitionDigest": top.digest(), "outputPort": "o0",
            "indexParameterId": "i", "bindings": {}})],
        "outputs": [output("v", "one", number.clone())]});
    below.insert(top.digest(), top);
    OUTPUTS_COPIED.set(0);
    let valid = validate_definition(&parsed(&root), &below, &Limits::default()).unwrap();
    assert_eq!((valid.expanded_occurrences, valid.max_depth), (1, 16));
    assert_eq!(
        OUTPUTS_COPIED.get(),
        15 * 60 + 1,
        "once per output read, whatever the number of calls"
    );
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_body_repeated_zero_times_is_still_checked() {
    let none = |body: &Value| with!(parent(body), {"nodes.rep.count" => num(0.0)});
    let valid = validate_definition(
        &parsed(&none(&body())),
        &closure(&[&body()]),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        (valid.closure_digests.len(), valid.expanded_occurrences),
        (2, 1)
    );
    let broken = with!(body(), {"nodes.rect.inputs.width" => px(0.0)});
    assert_eq!(drafted(&none(&broken), &closure(&[&broken])).0, VALUE);
    assert_eq!(
        drafted(&none(&body()), &BTreeMap::new()).0,
        "missingDependency"
    );
}

/// Publishes `def` to `team`, holding `rights` over its whole closure.
pub(super) fn publish(
    def: &Definition,
    below: &BTreeMap<String, Definition>,
    rights: &DependencyRights,
) -> Result<PublishedRecord, ModuleError> {
    let mut ws = Workspace::new("ws-publish", 1, Limits::default());
    for digest in below.keys() {
        ws.set_dependency_rights(owner(), digest.clone(), rights.clone());
    }
    let draft = ws.create_draft(&owner(), def, below)?;
    let evidence = ws.validate_draft(&owner(), &draft, below)?;
    let to = target("team", "repeat", vec![owner()]);
    ws.publish(&owner(), &draft, &evidence, &to, "op", None, below)?;
    ws.read_published(&owner(), &def.digest()).cloned()
}

pub(super) fn team_rights() -> DependencyRights {
    DependencyRights {
        can_read_use: true,
        redistribute_to: ["team".to_owned()].into(),
    }
}

// spectra-scenario: module-authoring / Private dependency cannot be redistributed by a reader
// spectra-scenario: creation-modules / Fixed resource identities and non-executable packages
#[test]
fn a_repeated_dependency_needs_rights_and_travels_in_the_package() {
    let below = closure(&[&body()]);
    let body_digest = parsed(&body()).digest();
    for count in [2.0, 0.0] {
        let def = parsed(&with!(parent(&body()), {"nodes.rep.count" => num(count)}));
        let publish_with = |can_read_use: bool, scope: &str| {
            let rights = DependencyRights {
                can_read_use,
                redistribute_to: [scope.to_owned()].into(),
            };
            publish(&def, &below, &rights)
                .map(|record| record.closure.contains_key(&body_digest))
                .map_err(|e| e.code())
        };
        assert_eq!(publish_with(false, "team"), Err("scopeViolation"));
        assert_eq!(publish_with(true, "elsewhere"), Err("scopeViolation"));
        assert_eq!(publish_with(true, "team"), Ok(true));

        let limits = Limits::default();
        let text = build_package(&def, &below, &BTreeMap::new(), &limits)
            .unwrap()
            .text;
        let reopened = parse_package(&text, &limits).unwrap();
        assert_eq!(
            (reopened.definition.digest(), reopened.closure),
            (def.digest(), below.clone())
        );
        let mut stripped: Value = serde_json::from_str(&text).unwrap();
        stripped["closure"] = json!([]);
        let refused = parse_package(&stripped.to_string(), &limits).unwrap_err();
        assert_eq!(refused, ModuleError::MissingDependency(body_digest.clone()));
        assert!(build_package(&def, &BTreeMap::new(), &BTreeMap::new(), &limits).is_err());
    }
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
#[test]
fn edits_rebind_new_nodes_but_never_unbind_a_required_input() {
    let below = closure(&[&body()]);
    let mut ws = Workspace::new("ws-edit", 1, Limits::default());
    let tile = ws.create_draft(&owner(), &parsed(&body()), &below).unwrap();
    // A second surface.input and a second repeat for the list to move to.
    let stage_def = with!(parent(&body()), {"nodes" => node!("surface.input", "again", {"surfaceId": "stage"}),
        "nodes" => with!(parent(&body())["nodes"][1].clone(), {"id" => json!("more"), "count" => num(1.0)})});
    let stage = ws
        .create_draft(&owner(), &parsed(&stage_def), &below)
        .unwrap();
    let mut apply = |draft: &DraftHandle, node: &str, input: &str, binding: Option<Value>| {
        let (node, input) = (node.to_owned(), input.to_owned());
        let op = match binding {
            Some(value) => EditOp::BindInput {
                node,
                input,
                binding: serde_json::from_value(value).unwrap(),
            },
            None => EditOp::UnbindInput { node, input },
        };
        let kept = ws.draft_count();
        let made = ws.transform(&owner(), draft, vec![op], &below);
        assert_eq!(ws.draft_count(), kept + usize::from(made.is_ok()));
        made.map(|made| ws.read_draft(&made, &owner()).unwrap())
    };
    for (draft, base, path, value) in [
        (&tile, body(), "shift.inputs.offset", px(7.0)),
        (&tile, body(), "place.inputs.positionY", px(7.0)),
        (&stage, stage_def.clone(), "rep.count", num(3.0)),
        (&stage, stage_def.clone(), "rep.bindings.gain", px(30.0)),
        (&stage, stage_def.clone(), "list.surface", out("again")),
        (&stage, stage_def.clone(), "list.items", out("more")),
    ] {
        let (node, input) = (
            path.split('.').next().unwrap(),
            path.rsplit('.').next().unwrap(),
        );
        let before = parsed(&base);
        let wanted = parsed(&with!(base, {&format!("nodes.{path}") => value.clone()}));
        assert_ne!(wanted.digest(), before.digest(), "{path} is a change");
        assert_eq!(apply(draft, node, input, Some(value)), Ok(wanted), "{path}");
    }
    let bare = parsed(&with!(stage_def, {"-nodes.rep.bindings.gain" => Value::Null}));
    assert_eq!(apply(&stage, "rep", "gain", None), Ok(bare));
    for (draft, node, input) in [
        (&tile, "shift", "x"),
        (&tile, "place", "picture"),
        (&stage, "rep", "count"),
        (&stage, "rep", "target"),
        (&stage, "list", "surface"),
        (&stage, "list", "items"),
    ] {
        let refused = apply(draft, node, input, None).unwrap_err();
        assert_eq!(refused.code(), VALUE, "{node} {input}");
        assert!(
            refused.to_string().contains(&format!("node {node}")),
            "{refused}"
        );
    }
    let refused = apply(&stage, "list", "extra", Some(px(0.0))).unwrap_err();
    assert_eq!(refused.code(), VALUE);
}

// spectra-scenario: creation-modules / Existing digests are unchanged
#[test]
fn canonical_digest_goldens_cover_the_surface_parameter_and_its_nodes() {
    let limits = Limits::default();
    let golden = |text: &str| {
        let def = parse_definition(text, &limits).unwrap();
        (def.canonical_bytes().len(), def.digest())
    };
    // Computed by a separate encoder written from node-wire-v1.md, which
    // also reproduces the four goldens older than these kinds.
    let item = r#"{"schemaVersion":1,"parameters":[{"id":"stage","ty":{"kind":"surfaceRef"},"default":{"kind":"unbound"}},{"id":"at","ty":{"kind":"scalar","unit":"unitless","integerOnly":true,"min":0,"max":7},"default":{"kind":"scalar","value":0,"unit":"unitless"}}],"surfaces":[{"id":"dot","width":{"kind":"literal","value":12},"height":{"kind":"literal","value":8}}],"nodes":[{"kind":"surface.input","id":"own","version":1,"surfaceId":"dot"},{"kind":"shape.rectangle","id":"box","version":1,"surfaceId":"dot","inputs":{"surface":{"kind":"nodeOutput","node":"own","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":12,"unit":"px"},"height":{"kind":"literalScalar","value":8,"unit":"px"},"fill":{"kind":"literalColor","rgba":[0.25,0.5,0.75,1]}}},{"kind":"parameter.ref","id":"onto","version":1,"parameterId":"stage"},{"kind":"scalar.mulAdd","id":"slide","version":1,"inputs":{"x":{"kind":"parameterRef","parameterId":"at"},"gain":{"kind":"literalScalar","value":12.5,"unit":"px"},"offset":{"kind":"literalScalar","value":-3,"unit":"px"}}},{"kind":"picture.place","id":"put","version":1,"inputs":{"picture":{"kind":"nodeOutput","node":"box","port":"value"},"target":{"kind":"nodeOutput","node":"onto","port":"value"},"positionX":{"kind":"nodeOutput","node":"slide","port":"value"},"positionY":{"kind":"literalScalar","value":1,"unit":"px"},"pivotX":{"kind":"literalScalar","value":6,"unit":"px"},"pivotY":{"kind":"literalScalar","value":4,"unit":"px"},"scaleX":{"kind":"literalScalar","value":-1,"unit":"unitless"},"scaleY":{"kind":"literalScalar","value":0.5,"unit":"unitless"},"rotationDeg":{"kind":"literalScalar","value":30,"unit":"deg"}}}],"outputs":[{"id":"dotAt","node":"put","port":"value","ty":{"kind":"compositionItem","parameterId":"stage"}}]}"#;
    let item_digest = "a827947a163b2b3363ece6cf43241833c637d7fe5d0ccfdf3f3f8b01b5aa2c8a";
    assert_eq!(golden(item), (963, item_digest.to_owned()));

    let strip = r#"{"schemaVersion":1,"parameters":[{"id":"many","ty":{"kind":"scalar","unit":"unitless","integerOnly":true,"min":0,"max":8},"default":{"kind":"scalar","value":5,"unit":"unitless"}}],"surfaces":[{"id":"strip","width":{"kind":"literal","value":96},"height":{"kind":"literal","value":16}}],"nodes":[{"kind":"surface.input","id":"base","version":1,"surfaceId":"strip"},{"kind":"compound.repeat","id":"dots","version":1,"count":{"kind":"parameterRef","parameterId":"many"},"definitionDigest":"ITEM","outputPort":"dotAt","indexParameterId":"at","bindings":{"stage":{"kind":"nodeOutput","node":"base","port":"value"}}},{"kind":"composite.list","id":"all","version":1,"surfaceId":"strip","surface":{"kind":"nodeOutput","node":"base","port":"value"},"items":{"kind":"nodeOutput","node":"dots","port":"value"}}],"outputs":[{"id":"pic","node":"all","port":"value","ty":{"kind":"picture","surfaceId":"strip"}}]}"#
        .replace("ITEM", item_digest);
    assert_eq!(
        golden(&strip),
        (
            540,
            "768276a445f763dee5b652c261b26004fd40e7d7fcc1b93585a87e81672dcdf4".to_owned()
        )
    );
    assert_eq!(
        drafted(
            &serde_json::from_str(&strip).unwrap(),
            &closure(&[&serde_json::from_str(item).unwrap()])
        )
        .0,
        "accepted"
    );
}
