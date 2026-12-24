//! What `node_schema` says of each kind, against what the parser does. The
//! schema and the parser must refuse the same things, so both are asked.

use super::dynamic::*;
use super::pictures::poster;
use super::repeat::*;
use super::timed::*;
use super::*;
use serde_json::{Map, Value, json};

/// A definition that is accepted, with the closure it needs.
pub(super) type Example = (Value, Vec<Value>);

/// Definitions that between them hold every kind, and every form of the
/// parts that have more than one.
pub(super) fn examples() -> Vec<Example> {
    let graph = with!(glow(), {
        "nodes" => node!("parameter.ref", "onto", {"parameterId": "target"}),
        "nodes" => node!("scalar.mulAdd", "sum", {"inputs": {"x": par("index"), "gain": px(9.0), "offset": out("slide")}}),
        "nodes" => place("place", out("show"), out("onto"), out("sum")),
        "nodes" => node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]}),
        "nodes.rect.inputs.fill" => out("paint"),
        "nodes" => layers("tile", "surf", &["dim"])});
    let film = with!(film(), {
        "nodes" => node!("compound.call", "plain", {"definitionDigest": parsed(&card()).digest(), "bindings": {"wide": px(9.0)}}),
        "nodes.call.bindings.wide" => px(9.0),
        "nodes" => timed("again", &parsed(&card()).digest(), envelope(&[bend(), scaled(&bend(), wide(3, 1))])),
        "nodes" => timed("flat", &parsed(&card()).digest(), envelope(&[rate(wide(2, 1), wide(4, 1))])),
        "nodes" => with!(video("bent"), {"leafTiming" => json!({"tag": "curveWideF64", "interpolation": "hermite",
            "points": bend()["points"]})})});
    vec![
        (graph, vec![]),
        (parent(&body()), vec![body()]),
        (film, vec![card()]),
        (poster(), vec![]),
    ]
}

/// The keywords [`fits`] knows, and those that decide nothing.
const KNOWN: [&str; 13] = [
    "type",
    "const",
    "enum",
    "oneOf",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "minItems",
    "maxItems",
    "minimum",
    "maximum",
    "exclusiveMinimum",
];
const NOTES: [&str; 4] = ["$id", "description", "x-output", "title"];

/// Whether `value` fits `schema`. A keyword it does not know is a fault of
/// the schema, so that nothing is let through unread.
fn fits(schema: &Value, value: &Value) -> bool {
    let rules = match schema {
        Value::Bool(all) => return *all,
        schema => schema.as_object().expect("a schema"),
    };
    for word in rules.keys() {
        assert!(
            [&KNOWN[..], &NOTES[..]].concat().contains(&word.as_str()),
            "{word} in {schema}"
        );
    }
    let is = |name: &Value| match name.as_str().expect("a type") {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.is_u64() || value.is_i64(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => panic!("type {other}"),
    };
    let number = |word: &str| {
        rules
            .get(word)
            .map(|bound| bound.as_f64().expect("a bound"))
    };
    let within = value.as_f64().is_none_or(|v| {
        number("minimum").is_none_or(|low| v >= low)
            && number("maximum").is_none_or(|high| v <= high)
            && number("exclusiveMinimum").is_none_or(|low| v > low)
    });
    let ty = rules.get("type").is_none_or(|ty| match ty {
        Value::Array(any) => any.iter().any(is),
        one => is(one),
    });
    let none = Map::new();
    let fields = value.as_object().unwrap_or(&none);
    let named = rules
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&none);
    let anything = Value::Bool(true);
    let others = rules.get("additionalProperties").unwrap_or(&anything);
    let required = rules
        .get("required")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let items = value.as_array().map_or(&[][..], Vec::as_slice);
    ty && within
        && rules.get("const").is_none_or(|only| only == value)
        && rules
            .get("enum")
            .is_none_or(|any| any.as_array().unwrap().contains(value))
        && rules.get("oneOf").is_none_or(|any| {
            any.as_array()
                .unwrap()
                .iter()
                .filter(|one| fits(one, value))
                .count()
                == 1
        })
        && (!value.is_object()
            || required
                .iter()
                .all(|name| fields.contains_key(name.as_str().unwrap())))
        && fields
            .iter()
            .all(|(name, field)| fits(named.get(name).unwrap_or(others), field))
        && rules
            .get("items")
            .is_none_or(|item| items.iter().all(|v| fits(item, v)))
        && (!value.is_array() || number("minItems").is_none_or(|low| items.len() as f64 >= low))
        && (!value.is_array() || number("maxItems").is_none_or(|high| items.len() as f64 <= high))
}

pub(super) fn schema_of(name: &str) -> Value {
    let text = node_schema(name).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(
        text.len() < MAX_DISCOVERY_BYTES,
        "{name}: {} bytes",
        text.len()
    );
    serde_json::from_str(&text).unwrap()
}

/// The JSON pointer of everything in `value`, itself included.
fn places(value: &Value) -> Vec<String> {
    fn walk(value: &Value, at: &str, out: &mut Vec<String>) {
        out.push(at.to_owned());
        match value {
            Value::Object(fields) => {
                fields
                    .iter()
                    .for_each(|(name, field)| walk(field, &format!("{at}/{name}"), out));
            }
            Value::Array(items) => {
                let mut each = items.iter().enumerate();
                each.by_ref()
                    .for_each(|(i, item)| walk(item, &format!("{at}/{i}"), out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(value, "", &mut out);
    out
}

/// The JSON pointer of every object in `value`, itself included.
pub(super) fn objects(value: &Value) -> Vec<String> {
    let mut all = places(value);
    all.retain(|at| value.pointer(at).unwrap().is_object());
    all
}

/// Every order of `items`.
fn orders(items: &[Value]) -> Vec<Vec<Value>> {
    if items.is_empty() {
        return vec![vec![]];
    }
    let each = items.iter().enumerate().flat_map(|(at, first)| {
        let mut rest = items.to_vec();
        rest.remove(at);
        let rest = orders(&rest).into_iter();
        rest.map(|rest| [vec![first.clone()], rest].concat())
    });
    each.collect()
}

/// `value` with each thing in it written as every other JSON type, and what
/// was done. Among them are the ways serde has of writing the same thing: a
/// name as its number or as an object, and an object as its values in order.
/// JSON has one type of number, so a whole one written the other way, 1 for
/// 1.0, is no other type; it is marked `~`.
fn retyped(value: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for at in places(value) {
        let old = value.pointer(&at).unwrap();
        let mut new = vec![
            json!("x"),
            json!(true),
            json!(null),
            json!([]),
            json!({}),
            json!(0),
            json!(0.5),
        ];
        new.retain(|new| std::mem::discriminant(new) != std::mem::discriminant(old));
        match old {
            Value::String(name) => {
                new.extend((1..=4).map(|number| json!(number)));
                new.extend([json!([name]), json!({ name: null })]);
            }
            Value::Object(fields) if fields.len() <= 4 => {
                let values: Vec<Value> = fields.values().cloned().collect();
                new.extend(
                    orders(&values)
                        .into_iter()
                        .filter(|all| !all.is_empty())
                        .map(Value::Array),
                );
            }
            Value::Number(number) => {
                new.extend([json!(number.to_string()), json!([number])]);
            }
            _ => {}
        }
        for new in new {
            let mut value = value.clone();
            *value.pointer_mut(&at).unwrap() = new.clone();
            out.push((format!("{at} = {new}"), value));
        }
        if let Some(whole) = old.as_f64().filter(|number| number.fract() == 0.0) {
            let new = if old.is_f64() {
                json!(whole as i64)
            } else {
                json!(whole)
            };
            let mut value = value.clone();
            *value.pointer_mut(&at).unwrap() = new.clone();
            out.push((format!("{at} ~ {new}"), value));
        }
    }
    out
}

/// The field a change was made in, for one of [`retyped`].
fn field(how: &str) -> &str {
    let place = how.split([' ']).next().unwrap();
    let mut names = place
        .rsplit('/')
        .filter(|name| name.parse::<usize>().is_err());
    names.next().unwrap()
}

/// `value` with one member fewer or one more anywhere in it, and what was
/// done. The members of a table are its own to choose, so none is taken.
fn changed(value: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for at in objects(value) {
        let edit = |change: &dyn Fn(&mut Map<String, Value>)| {
            let mut value = value.clone();
            change(value.pointer_mut(&at).unwrap().as_object_mut().unwrap());
            value
        };
        out.push((
            format!("{at} + extra"),
            edit(&|fields| _ = fields.insert("extra".into(), json!(1))),
        ));
        let table = ["/bindings", "/records128", "/legacyRecords"]
            .iter()
            .any(|table| at.ends_with(table));
        let names: Vec<String> = value
            .pointer(&at)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        for name in names.iter().filter(|_| !table) {
            out.push((
                format!("{at} - {name}"),
                edit(&|fields| _ = fields.remove(name)),
            ));
        }
    }
    out
}

#[test]
fn every_schema_agrees_with_the_parser() {
    let mut met = BTreeSet::new();
    let mut optional = BTreeSet::new();
    let mut either_number = BTreeSet::new();
    let (mut wrong, mut tried) = (Vec::new(), 0);
    for (def, below) in examples() {
        let below = closure(&below.iter().collect::<Vec<_>>());
        assert_eq!(drafted(&def, &below), ("accepted", String::new()));
        for (at, node) in def["nodes"].as_array().unwrap().iter().enumerate() {
            let kind = node["kind"].as_str().unwrap();
            let schema = schema_of(kind);
            assert!(fits(&schema, node), "{kind}: {node}\n{schema}");
            met.insert(kind.to_owned());
            for (how, node) in changed(node) {
                let mut def = def.clone();
                def["nodes"][at] = node.clone();
                let (code, message) = drafted(&def, &below);
                let (parser, schema) = (code == "accepted", fits(&schema, &node));
                assert_eq!(schema, parser, "{kind}{how}: {code}: {message}");
                assert!(!how.contains('+') || !parser, "{kind}{how} is let through");
                if parser {
                    optional.insert(format!("{kind}{how}"));
                }
            }
            for (how, node) in retyped(node) {
                tried += 1;
                let mut def = def.clone();
                def["nodes"][at] = node.clone();
                let (code, message) = drafted(&def, &below);
                match (code == "accepted", fits(&schema, &node)) {
                    (false, false) => {}
                    // Wherever a fraction could stand.
                    (true, true) if how.contains(" ~ ") => {
                        _ = either_number.insert(field(&how).to_owned())
                    }
                    // Whether a slope is null follows from `interpolation`,
                    // which the schema only says in words.
                    (false, true) if field(&how) == "slope" => {}
                    (parser, schema) => {
                        wrong.push(format!(
                            "{kind}{how}: parser {parser} {message}, schema {schema}"
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried}: {wrong:#?}", wrong.len());
    assert!(tried > 3000, "{tried}");
    assert_eq!(
        either_number.iter().collect::<Vec<_>>(),
        [
            "at",
            "pivotX",
            "pivotY",
            "positionX",
            "positionY",
            "rgba",
            "rotationDeg",
            "scale",
            "slope",
            "speed",
            "value",
            "y1",
            "y2"
        ]
    );
    let every: BTreeSet<String> = registry_index().into_iter().map(|e| e.kind).collect();
    assert_eq!(met, every);
    assert_eq!(
        optional.into_iter().collect::<Vec<_>>(),
        [
            "scalar.curve/inputs - phase",
            "visibility.window/inputs - phase"
        ]
    );
}

/// What a schema rules out in a binding is refused: it may say less than
/// the validator, never more.
#[test]
fn no_schema_rules_out_a_binding_the_validator_takes() {
    let units = ["unitless", "px", "fraction", "deg"];
    let mut bindings: Vec<Value> = [-1.0, 0.0, 0.5, 1.0, 2.0]
        .iter()
        .flat_map(|value| {
            units.map(|unit| json!({"kind": "literalScalar", "value": value, "unit": unit}))
        })
        .collect();
    bindings.push(json!({"kind": "literalColor", "rgba": [0, 0, 0, 1]}));
    let (mut ruled_out, mut taken) = (0, 0);
    for (def, below) in examples() {
        let below = closure(&below.iter().collect::<Vec<_>>());
        let nodes = def["nodes"].as_array().unwrap();
        // Each output and parameter there is, whatever it carries.
        let outputs = nodes.iter().map(|node| out(node["id"].as_str().unwrap()));
        let params = def["parameters"].as_array().into_iter().flatten();
        let named = outputs.chain(params.map(|param| par(param["id"].as_str().unwrap())));
        let bindings: Vec<Value> = bindings.iter().cloned().chain(named).collect();
        for (at, node) in nodes.iter().enumerate() {
            let schema = schema_of(node["kind"].as_str().unwrap());
            let places = objects(node).into_iter().filter(|place| {
                let kind = &node.pointer(place).unwrap()["kind"];
                !place.is_empty() && kind.is_string()
            });
            for place in places {
                for binding in &bindings {
                    let mut def = def.clone();
                    *def["nodes"][at].pointer_mut(&place).unwrap() = binding.clone();
                    let fit = fits(&schema, &def["nodes"][at]);
                    let (code, _) = drafted(&def, &below);
                    assert!(
                        fit || code != "accepted",
                        "{}{place}: {binding}",
                        node["kind"]
                    );
                    ruled_out += usize::from(!fit);
                    taken += usize::from(code == "accepted");
                }
            }
        }
    }
    assert!(ruled_out > 500 && taken > 100, "{ruled_out} {taken}");
}

fn read<T: serde::de::DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

#[test]
fn the_definition_and_the_edits_have_a_schema_too() {
    let font = json!({"id": "font", "blobDigest": "a".repeat(64), "kind": "fontFace", "packing": "denied",
        "provenanceUrl": "https://example.org", "faceIndex": 0, "variations": {"wght": 400.0}});
    let every_type = with!(glow(), {
        "parameters" => json!({"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 0, 1]}}),
        "parameters" => json!({"id": "side", "ty": {"kind": "surfaceDimension", "min": 1, "max": 90},
            "default": {"kind": "scalar", "value": 9, "unit": "px"}}),
        "surfaces" => json!({"id": "s", "width": {"kind": "parameter", "parameterId": "side"}, "height": {"kind": "literal", "value": 9}}),
        "resources" => font.clone(),
        "outputs" => output("a", "fade", json!({"kind": "scalar", "unit": "unitless"})),
        "outputs" => output("b", "fade", json!({"kind": "color"})),
        "outputs" => output("c", "fade", json!({"kind": "surfaceRef", "surfaceId": "s"})),
        "outputs" => output("d", "fade", json!({"kind": "compositionItem", "parameterId": "target"}))});
    let schema = schema_of("definition");
    assert!(fits(&schema, &every_type), "{schema}");
    // What both take of another type, which is a number written the other
    // way or a field that may be null.
    let mut either = BTreeSet::new();
    let mut agree = |schema: &Value,
                     whole: &Value,
                     read: &dyn Fn(&Value) -> bool,
                     named: &dyn Fn(&str) -> bool| {
        for (how, value) in changed(whole).into_iter().chain(retyped(whole)) {
            // A node is only named here; its own schema says the rest.
            if !named(&how) {
                let fit = fits(schema, &value);
                assert_eq!(fit, read(&value), "{how}: {value}");
                if fit && how.contains(['=', '~']) {
                    let new = how.split(" = ").nth(1).unwrap_or("the other way");
                    either.insert(format!("{} {new}", field(&how)));
                }
            }
        }
    };
    agree(&schema, &every_type, &read::<Definition>, &|how| {
        how.starts_with("/nodes/")
    });
    let kinds = &schema["properties"]["nodes"]["items"]["properties"]["kind"]["enum"];
    let every: Vec<String> = registry_index().into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, &json!(every));

    let schema = schema_of("editOps");
    let edits = [
        json!({"AddSurface": surface("s", 9.0, 9.0)}),
        json!({"AddParameter": scalar("p", "px", false, [0.0, 1.0], 0.0)}),
        json!({"RemoveNode": "rect"}),
        json!({"BindInput": {"node": "rect", "input": "x", "binding": px(1.0)}}),
        json!({"BindInput": {"node": "rect", "input": "x", "binding": par("p")}}),
        json!({"BindInput": {"node": "rect", "input": "x", "binding": out("fade")}}),
        json!({"BindInput": {"node": "rect", "input": "fill", "binding": {"kind": "literalColor", "rgba": [0, 0, 0, 1]}}}),
        json!({"UnbindInput": {"node": "rect", "input": "x"}}),
        json!({"AddOutput": output("a", "fade", json!({"kind": "color"}))}),
        json!({"RemoveOutput": "pic"}),
        json!({"SetOutputOrder": ["pic"]}),
        json!({"AddResource": font}),
        json!({"AddNode": glow()["nodes"][1]}),
    ];
    let items = &schema["items"];
    for edit in &edits {
        assert!(
            fits(items, edit) && read::<EditOp>(edit),
            "{edit}\n{schema}"
        );
        let named = edit.get("AddNode").is_some();
        agree(items, edit, &read::<EditOp>, &|how| {
            named && how.starts_with("/AddNode") && !how.starts_with("/AddNode = ")
        });
    }
    let either: Vec<_> = either.iter().map(String::as_str).collect();
    assert_eq!(
        either,
        [
            "faceIndex null",
            "max null",
            "max the other way",
            "min null",
            "min the other way",
            "provenanceUrl null",
            "rgba the other way",
            "value the other way",
            "wght the other way"
        ]
    );
    let names: BTreeSet<&str> = edits
        .iter()
        .map(|edit| edit.as_object().unwrap().keys().next().unwrap().as_str())
        .collect();
    assert_eq!(items["oneOf"].as_array().unwrap().len(), names.len());
}

#[test]
fn what_validates_but_surprises_is_written_at_its_field() {
    let inputs = "/properties/inputs/properties";
    let ease = "/properties/keys/items/properties/ease";
    const CURVE: [&str; 6] = [
        "2 to 256",
        "first at 0",
        "last at 1",
        "above the one before",
        "1/16",
        "16",
    ];
    const ID: [&str; 4] = [
        "not empty",
        "no other",
        "white space at either end",
        "control character",
    ];
    const OWN: [&str; 2] = ["px of the picture itself", "scaled"];
    let said: Vec<(&str, String, &[&str])> = vec![
        (
            "visibility.window",
            format!("{inputs}/end"),
            &["reaches", "disappears", "phase.stagger", "largest"],
        ),
        (
            "visibility.window",
            format!("{inputs}/end"),
            &["not seconds", "not limited to 0..=1"],
        ),
        (
            "visibility.window",
            format!("{inputs}/start"),
            &["not seconds", "not limited to 0..=1"],
        ),
        (
            "visibility.window",
            format!("{inputs}/phase"),
            &["not seconds", "compound.call", "compound.timedCall"],
        ),
        (
            "scalar.curve",
            format!("{inputs}/phase"),
            &["not seconds", "not limited to 0..=1", "compound.timedCall"],
        ),
        ("scalar.curve", ease.to_owned(), &["first key", "no effect"]),
        ("phase.stagger", format!("{inputs}/phase"), &["not seconds"]),
        ("phase.stagger", format!("{inputs}/delay"), &["not seconds"]),
        ("phase.stagger", format!("{inputs}/span"), &["not seconds"]),
        (
            "phase.module",
            String::new(),
            &["compound.call", "repeat", "from 0", "compound.timedCall"],
        ),
        (
            "compound.timedCall",
            "/properties/callerStart".into(),
            &["negative", "outside"],
        ),
        (
            "picture.place",
            String::new(),
            &["compound.repeat", "composite.list", "count` of 1"],
        ),
        ("picture.opacity", format!("{inputs}/amount"), &["0..=1"]),
        ("shape.rectangle", format!("{inputs}/width"), &["above 0"]),
        ("scalar.mulAdd", format!("{inputs}/x"), &["bound"]),
        ("compound.repeat", "/properties/count".into(), &["integer"]),
        (
            "composite.list",
            "/properties/items".into(),
            &["compound.repeat"],
        ),
        // What no schema can say, but refuses the definition.
        ("source.video", "/properties/leafTiming/oneOf/1/properties/points".into(), &CURVE),
        (
            "compound.timedCall",
            "/properties/playbackMap/properties/records128/additionalProperties/oneOf/1/properties/points".into(),
            &CURVE,
        ),
        ("source.video", "/properties/moduleStart".into(), &["below 0"]),
        ("scalar.curve", "/properties/keys".into(), &["256"]),
        (
            "compound.timedCall",
            "/properties/playbackMap".into(),
            &["any 64 lower-case hex digits", "refusal", "key", "rootRef", "priorRef"],
        ),
        (
            "compound.repeat",
            "/properties/bindings".into(),
            &["every surfaceRef parameter", "surface side", "`count`", "`start`", "`end`", "changes with the sample"],
        ),
        (
            "compound.timedCall",
            "/properties/bindings".into(),
            &["surface side", "`count`", "`start`", "`end`", "changes with the sample"],
        ),
        (
            "definition",
            "/properties/nodes/items/properties/id".into(),
            &ID,
        ),
        ("definition", "/properties/parameters/items/properties/id".into(), &ID),
        ("definition", "/properties/surfaces/items/properties/id".into(), &ID),
        ("definition", "/properties/outputs/items/properties/id".into(), &ID),
        ("definition", "/properties/resources/items/properties/id".into(), &ID),
        ("definition", "/properties/resources/items/properties/id".into(), &["slash"]),
        (
            "definition",
            "/properties/surfaces/items/properties/width/oneOf/1/properties/parameterId".into(),
            &["changes with the sample"],
        ),
        ("picture.shapeMask", format!("{inputs}/centerX"), &OWN),
        ("picture.shapeMask", format!("{inputs}/centerY"), &OWN),
        ("picture.shapeMask", format!("{inputs}/width"), &OWN),
        ("picture.shapeMask", format!("{inputs}/height"), &OWN),
        ("picture.shapeMask", format!("{inputs}/feather"), &OWN),
        ("effect.motionBlur", format!("{inputs}/length"), &OWN),
        (
            "picture.shapeMask",
            format!("{inputs}/feather"),
            &["half as wide", "40", "20 px", "shorter side", "0 or more"],
        ),
        (
            "picture.shapeMask",
            "/properties/shape".into(),
            &[
                "`linear` keeps what is above", "turned clockwise by `rotationDeg`", "neither `width` nor `height`",
                "`mirror`", "not `width`", "`roundness`", "only for `rectangle`",
            ],
        ),
        ("picture.shapeMask", format!("{inputs}/width"), &["above 0", "about a pixel", "visibility.window"]),
        ("picture.shapeMask", format!("{inputs}/height"), &["above 0", "about a pixel", "visibility.window"]),
        ("picture.shapeMask", format!("{inputs}/rotationDeg"), &["Clockwise"]),
        ("picture.shapeMask", format!("{inputs}/roundness"), &["0..=1", "only for `rectangle`"]),
        (
            "effect.motionBlur",
            format!("{inputs}/length"),
            &["sigma", "not the whole length", "2..=60", "cannot fade to 0"],
        ),
        ("effect.motionBlur", format!("{inputs}/angleDeg"), &["Counter-clockwise", "-90..=90", "clockwise in a mask"]),
        ("source.image", "/properties/resourceId".into(), &["blob", "PNG", "JPEG"]),
        ("source.image", "/properties/colorInterpretation".into(), &["sRGB"]),
        (
            "text.basic",
            "/properties/content".into(),
            &["`\\n`", "control character", "U+2028", "U+2029", "Empty", "as it is written"],
        ),
        ("text.basic", "/properties/fontIds".into(), &["fontFace", "At least one", "none twice", "first"]),
        ("text.basic", format!("{inputs}/x"), &["Left edge"]),
        ("text.basic", format!("{inputs}/y"), &["Top edge"]),
        ("text.basic", format!("{inputs}/width"), &["above 0"]),
        ("text.basic", format!("{inputs}/height"), &["above 0"]),
        ("text.basic", format!("{inputs}/fontSize"), &["above 0"]),
        ("text.basic", format!("{inputs}/lineHeight"), &["above 0", "`fontSize`"]),
    ];
    for (kind, at, phrases) in said {
        let schema = schema_of(kind);
        let text = schema
            .pointer(&format!("{at}/description"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let missing: Vec<_> = phrases
            .iter()
            .filter(|phrase| !text.contains(**phrase))
            .collect();
        assert!(missing.is_empty(), "{kind}{at} lacks {missing:?}: {text}");
    }
    for RegistryEntry { kind, version, .. } in registry_index() {
        let schema = schema_of(&kind);
        assert_eq!(schema["properties"]["kind"]["const"], json!(kind));
        assert_eq!(schema["properties"]["version"]["const"], json!(version));
        assert!(
            schema["x-output"]["type"].is_string(),
            "{kind} does not say what it makes"
        );
        let id = schema["properties"]["id"]["description"].as_str().unwrap();
        assert!(ID.iter().all(|rule| id.contains(rule)), "{kind}: {id}");
        // Every input and field says what it is.
        let fields = schema["properties"].as_object().unwrap();
        let inputs = schema
            .pointer(inputs)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (name, field) in fields
            .iter()
            .chain(&inputs)
            .filter(|(name, _)| *name != "kind")
        {
            assert!(field["description"].is_string(), "{kind} {name}: {field}");
        }
    }
    // The unit and the forms an input takes are its own.
    let delay = &schema_of("phase.stagger")["properties"]["inputs"]["properties"]["delay"];
    let forms = |of: &Value| -> Vec<Value> {
        of["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|form| form["properties"]["kind"]["const"].clone())
            .collect()
    };
    assert_eq!(
        forms(delay),
        ["literalScalar", "nodeOutput", "parameterRef"]
    );
    assert_eq!(delay["oneOf"][0]["properties"]["unit"]["const"], "fraction");
    let end = &schema_of("visibility.window")["properties"]["inputs"]["properties"]["end"];
    assert_eq!(forms(end), ["literalScalar", "parameterRef"]);
}

#[test]
fn an_unknown_name_has_no_schema() {
    let long = "x".repeat(1_000_000);
    for name in [
        "effect.glow",
        "phase.root",
        "",
        "Definition",
        "binding",
        &long,
    ] {
        let refused = node_schema(name).unwrap_err();
        assert_eq!(refused.code(), "unknownNodeKind", "{refused}");
        let message = refused.to_string();
        assert!(
            message.len() < 4096 && message.contains("scalar.curve"),
            "{message}"
        );
    }
}
