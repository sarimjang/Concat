//! A refusal says where, whatever it quotes, and stays short enough to read.

use super::dynamic::*;
use super::repeat::*;
use super::schema::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::resolve_ir;
use serde_json::{Value, json};

const MOST: usize = 4096;

/// How `def` is refused by the text parser and, decoded as the API decodes
/// it, by a draft.
pub(super) fn both(
    def: &Value,
    below: &BTreeMap<String, Definition>,
) -> [(&'static str, String); 2] {
    let decoded = serde_json::from_value::<Definition>(def.clone());
    let api = match decoded {
        Ok(def) => {
            match Workspace::new("ws", 1, Limits::default()).create_draft(&owner(), &def, below) {
                Ok(_) => ("accepted", String::new()),
                Err(e) => (e.code(), e.to_string()),
            }
        }
        // This is all the API passes on, so the code has to be in it.
        Err(e) => {
            let e = e.to_string();
            let (code, message) = e.split_once(": ").unwrap_or(("", &e));
            assert_eq!(code, "invalidDefinition", "{e:.200}");
            ("invalidDefinition", message.to_owned())
        }
    };
    [drafted(def, below), api]
}

/// The JSON pointer of every string in `value`.
fn strings(value: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for at in objects(value) {
        for (name, field) in value.pointer(&at).unwrap().as_object().unwrap() {
            match field {
                Value::String(_) => out.push(format!("{at}/{name}")),
                Value::Array(items) => {
                    let texts = items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| item.is_string());
                    out.extend(texts.map(|(i, _)| format!("{at}/{name}/{i}")));
                }
                _ => {}
            }
        }
    }
    out
}

#[test]
fn a_megabyte_in_any_field_is_named_and_not_repeated() {
    let mut wrong = Vec::new();
    let mut tried = 0;
    for (def, below) in examples() {
        let below = closure(&below.iter().collect::<Vec<_>>());
        let nodes = def["nodes"].as_array().unwrap();
        let ids: Vec<&str> = nodes
            .iter()
            .map(|node| node["id"].as_str().unwrap())
            .collect();
        for (at, node) in nodes.iter().enumerate() {
            let kind = &node["kind"];
            let mut edits: Vec<(String, Value)> = Vec::new();
            for place in strings(node) {
                let mut node = node.clone();
                *node.pointer_mut(&place).unwrap() = json!("é".repeat(500_000));
                if place == "/id" {
                    // Alone it is no fault of this node: ids have no limit.
                    node["version"] = json!(9);
                }
                edits.push((place, node));
            }
            for place in objects(node) {
                let mut node = node.clone();
                node.pointer_mut(&place).unwrap()["é".repeat(500_000)] = json!(1);
                edits.push((format!("{place} + key"), node));
            }
            for (place, node) in edits {
                tried += 1;
                let mut def = def.clone();
                def["nodes"][at] = node;
                let decoded = serde_json::from_value::<Definition>(def);
                let message = match decoded.map_err(|e| e.to_string()) {
                    Err(message) => message,
                    Ok(def) => match validate_definition(&def, &below, &Limits::default()) {
                        Ok(_) => continue,
                        Err(e) => e.to_string(),
                    },
                };
                // A node that uses this one may be the first to object.
                let named = if place == "/id" {
                    vec!["é"]
                } else {
                    ids.clone()
                };
                let named = named
                    .iter()
                    .any(|id| message.contains(&format!("node {id}")));
                if message.len() > MOST || !named || message.contains('\u{fffd}') {
                    wrong.push(format!(
                        "{}{place}: {} bytes: {message:.300}",
                        kind,
                        message.len()
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried}: {wrong:#?}", wrong.len());
    assert!(tried > 200, "{tried}");
}

#[test]
fn a_megabyte_outside_the_nodes_is_not_repeated_either() {
    let long = || "x".repeat(1_000_000);
    let base = with!(glow(), {
        "surfaces.tile.width" => json!({"kind": "parameter", "parameterId": "side"}),
        "parameters" => scalar("side", "px", true, [1.0, 100.0], 100.0),
        "resources.clip.provenanceUrl" => json!("https://example.org")});
    assert_eq!(
        drafted(&base, &BTreeMap::new()),
        ("accepted", String::new())
    );
    let mut wrong = Vec::new();
    // Nothing refers to these three, and an id has no limit of its own.
    let free = ["outputs/id", "resources/id", "resources/provenanceUrl"];
    let mut check = |place: String, def: &Value| {
        for (code, message) in both(def, &BTreeMap::new()) {
            if message.len() > MOST || (code == "accepted") != free.contains(&place.as_str()) {
                wrong.push(format!(
                    "{place}: {code}: {} bytes: {message:.300}",
                    message.len()
                ));
            }
        }
    };
    for list in ["parameters", "surfaces", "outputs", "resources"] {
        for place in strings(&base[list][0]) {
            let mut def = base.clone();
            *def[list][0].pointer_mut(&place).unwrap() = json!(long());
            check(format!("{list}{place}"), &def);
        }
        let mut def = base.clone();
        def[list][0][long()] = json!(1);
        check(format!("{list} + key"), &def);
        let mut def = base.clone();
        def[list] = json!(long());
        check(list.to_owned(), &def);
    }
    let mut def = base.clone();
    def[long()] = json!(1);
    check("a field".to_owned(), &def);
    check(
        "schemaVersion".to_owned(),
        &with!(base.clone(), {"schemaVersion" => json!(long())}),
    );
    check("all of it".to_owned(), &json!(long()));
    // The same key twice can only be in a text.
    let (key, text) = (long(), base.to_string());
    let twice = format!("{{\"{key}\":1,\"{key}\":2,{}", &text[1..]);
    let refused = parse_definition(&twice, &Limits::default()).unwrap_err();
    assert_eq!(refused.code(), "duplicateKey");
    assert!(refused.to_string().len() < MOST);
    // An edit names what it is about, by the same rules.
    let mut ws = Workspace::new("ws", 1, Limits::default());
    let draft = ws
        .create_draft(&owner(), &parsed(&base), &BTreeMap::new())
        .unwrap();
    for edit in [
        json!({"RemoveNode": long()}),
        json!({"RemoveOutput": long()}),
        json!({"BindInput": {"node": long(), "input": "x", "binding": px(0.0)}}),
        json!({"BindInput": {"node": "surf", "input": long(), "binding": px(0.0)}}),
        json!({"UnbindInput": {"node": "surf", "input": long()}}),
        json!({"AddOutput": output("again", &long(), json!({"kind": "color"}))}),
        json!({"AddNode": with!(glow()["nodes"][3].clone(), {"version" => json!(7), "id" => json!(long())})}),
        json!({long(): 1}),
    ] {
        let message = match serde_json::from_value::<EditOp>(edit.clone()) {
            Err(e) => e.to_string(),
            Ok(op) => ws
                .transform(&owner(), &draft, vec![op], &BTreeMap::new())
                .unwrap_err()
                .to_string(),
        };
        if message.len() > MOST {
            wrong.push(format!("{edit:.80}: {} bytes", message.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_is_short_is_quoted_whole() {
    let refused = |id: &str, unit: &str| {
        let node =
            json!({"kind": "literal.scalar", "id": id, "version": 1, "value": 1, "unit": unit});
        drafted(&with!(glow(), {"nodes" => node}), &BTreeMap::new()).1
    };
    let whole = "é".repeat(64);
    let message = refused(&whole, &whole);
    assert_eq!(message.matches(&whole).count(), 2, "{message}");
    let long = format!("{whole}x{whole}");
    let message = refused(&long, &long);
    assert!(
        !message.contains(&whole) && message.contains("node é") && message.contains("é..."),
        "{message}"
    );
    assert!(
        message.contains("expected") && message.contains("unitless"),
        "{message}"
    );
}

/// 16 calls deep over `leaf`, each by a node of 36 characters: the
/// outermost, the closure and the ids from the outside in.
fn deep(leaf: &Value, port: &str) -> (Value, BTreeMap<String, Definition>, Vec<String>) {
    let mut below = BTreeMap::new();
    let mut ids = Vec::new();
    let mut top = leaf.clone();
    let mut port = port.to_owned();
    for level in 0..16 {
        let def: Definition = serde_json::from_value(top).unwrap();
        let id = format!("call-{level:02}-{}", "abcdefghij".repeat(3))[..36].to_owned();
        top = json!({"schemaVersion": 1, "surfaces": [surface("tile", 100.0, 100.0)],
            "nodes": [node!("compound.call", id, {"definitionDigest": def.digest(), "bindings": {}})],
            "outputs": [with!(output("pic", &id, json!({"kind": "picture", "surfaceId": "tile"})), {"port" => json!(port)})]});
        port = "pic".to_owned();
        below.insert(def.digest(), def);
        ids.insert(0, id);
    }
    (top, below, ids)
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn a_call_path_is_never_cut() {
    let faulty = with!(card(), {"nodes.rect.inputs.height" => px(0.0)});
    let old = with!(card(), {"nodes.size.version" => json!(2)});
    let mut wrong = Vec::new();
    let mut whole = |what: &str, message: &str, ids: &[String], between: &str| {
        if message.len() > MOST || !message.contains(&ids.join(between)) {
            wrong.push(format!("{what}: {} bytes: {message}", message.len()));
        }
    };
    for (what, leaf, last) in [("a value", &faulty, "rect"), ("a version", &old, "size")] {
        let (top, below, mut ids) = deep(leaf, "pic");
        let (code, message) = drafted(&top, &below);
        assert_ne!(code, "accepted");
        ids.push(last.to_owned());
        whole(what, &message, &ids, ": node ");
    }
    // The path of a type is one as well.
    let (top, below, ids) = deep(&card(), "pic");
    let sum = node!("scalar.mulAdd", "sum", {"inputs": {"x": port(&ids[0], "pic"), "gain": px(1.0), "offset": px(0.0)}});
    let (code, message) = drafted(&with!(top, {"nodes" => sum}), &below);
    assert_eq!(code, TYPE);
    whole("a type", &message, &ids, "/");
    // Nor is the digest of a record, whatever else is quoted with it.
    let digest = digest_of(&ramp());
    let mut film = film();
    set(
        &mut film,
        &format!("nodes.call.playbackMap.records128.{digest}.interpolation"),
        json!("x".repeat(1_000_000)),
    );
    let (_, message) = drafted(&film, &closure(&[&card()]));
    whole("a record", &message, &[digest], "");
    assert!(message.contains("node call"), "{message}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Old graph is not silently retimed
#[test]
fn every_path_reports_the_first_version_it_cannot_read() {
    let map = "nodes.call.playbackMap";
    let card = card();
    let below = closure(&[&card]);
    let old_map = with!(film(), {map => json!({"formatVersion": 1})});
    let rect = |version: u32| with!(card["nodes"][2].clone(), {"id" => json!("flat"), "version" => json!(version)});
    let (first, last) = {
        let mut first = old_map.clone();
        first["nodes"].as_array_mut().unwrap().insert(0, rect(2));
        (first, with!(old_map.clone(), {"nodes" => rect(2)}))
    };
    let unknown = |def: Value| with!(def, {"nodes" => json!({"kind": "effect.glow", "id": "odd"})});
    let mut wrong = Vec::new();
    for (def, code, named) in [
        (first.clone(), UNSUPPORTED, "node flat"),
        (last, UNAVAILABLE, "node call"),
        (unknown(first), UNSUPPORTED, "node flat"),
        (unknown(film()), "unknownNodeKind", "node odd"),
        (
            with!(unknown(film()), {"nodes" => rect(2)}),
            "unknownNodeKind",
            "node odd",
        ),
        // A version comes before any other fault between nodes.
        (
            with!(film(), {"nodes.shot.resourceId" => json!("nope"), "nodes" => rect(2)}),
            UNSUPPORTED,
            "node flat",
        ),
        (
            with!(film(), {"nodes" => rect(1), "nodes" => rect(2)}),
            UNSUPPORTED,
            "node flat",
        ),
    ] {
        let [text, api] = both(&def, &below);
        if text != api || text.0 != code || !text.1.contains(named) {
            wrong.push(format!("{code} {named}: {text:?} / {api:?}"));
        }
        let def: Definition = serde_json::from_value(def).unwrap();
        let checked = validate_definition(&def, &below, &Limits::default()).unwrap_err();
        let prepared = resolve_ir(&def, &below, &Limits::default()).unwrap_err();
        if [
            (checked.code(), checked.to_string()),
            (prepared.code(), prepared.to_string()),
        ] != [text.clone(), text]
        {
            wrong.push(format!("{code} {named}: {checked} / {prepared}"));
        }
    }
    // Each edit is a path of its own, and so is a package.
    let mut ws = Workspace::new("ws", 1, Limits::default());
    let draft = ws.create_draft(&owner(), &parsed(&film()), &below).unwrap();
    let text = build_package(
        &parsed(&card),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &Limits::default(),
    )
    .unwrap()
    .text;
    for (node, code) in [
        (rect(2), UNSUPPORTED),
        (
            json!({"kind": "effect.glow", "id": "flat", "version": 1, "glow": 3}),
            "unknownNodeKind",
        ),
        (
            json!({"kind": "phase.root", "id": "flat", "version": 1}),
            UNAVAILABLE,
        ),
        (
            json!({"kind": "phase.root", "id": "flat", "version": 2, "inputs": {}}),
            UNAVAILABLE,
        ),
        (
            json!({"kind": "scalar.curve", "id": "flat", "version": 1, "keys": 3}),
            UNAVAILABLE,
        ),
        (
            json!({"kind": "visibility.window", "id": "flat", "version": 1}),
            UNAVAILABLE,
        ),
        (
            json!({"kind": "scalar.curve", "id": "flat", "version": 3}),
            UNSUPPORTED,
        ),
        (
            json!({"kind": "picture.shapeMask", "id": "flat", "version": 2, "shape": 3}),
            UNSUPPORTED,
        ),
        (
            json!({"kind": "effect.motionBlur", "id": "flat", "version": 2}),
            UNSUPPORTED,
        ),
        (
            json!({"kind": "source.image", "id": "flat", "version": 0}),
            UNSUPPORTED,
        ),
        (
            json!({"kind": "text.basic", "id": "flat", "version": 2, "font": "serif"}),
            UNSUPPORTED,
        ),
    ] {
        let edits: Vec<EditOp> = [json!({"AddNode": node}), json!({"RemoveNode": "nope"})]
            .map(|edit| serde_json::from_value(edit).unwrap())
            .into();
        let edited = ws.transform(&owner(), &draft, edits, &below).unwrap_err();
        let mut package: Value = serde_json::from_str(&text).unwrap();
        package["definition"]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(node.clone());
        let reopened = parse_package(&package.to_string(), &Limits::default()).unwrap_err();
        for (path, e) in [("AddNode", edited), ("package", reopened)] {
            if e.code() != code || !e.to_string().contains("node flat") {
                wrong.push(format!("{path} {node}: {}: {e}", e.code()));
            }
        }
        let [text, api] = both(&with!(film(), {"nodes" => node.clone()}), &below);
        if text != api || text.0 != code {
            wrong.push(format!("{node}: {text:?} / {api:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn json_is_written_in_one_way_on_every_path() {
    let bezier =
        json!({"at": 1, "value": 8, "ease": {"tag": "bezier", "x1": 0, "y1": 0, "x2": 1, "y2": 1}});
    let grow = json!({"kind": "scalar.curve", "id": "grow", "version": 2, "unit": "px", "inputs": {},
        "keys": [{"at": 0, "value": 1, "ease": {"tag": "linear"}}, bezier]});
    let film = with!(film(), {
        "nodes" => grow,
        "nodes" => with!(video("bent"), {"leafTiming" => json!({"tag": "curveWideF64", "interpolation": "hermite",
            "points": bend()["points"]})}),
        "nodes" => node!("shape.rectangle", "rect", {"surfaceId": "stage", "inputs": {"surface": out("ssurf"),
            "x": px(0.0), "y": out("grow"), "width": px(9.0), "height": px(9.0),
            "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}}),
        "nodes" => node!("scalar.mulAdd", "sum", {"inputs": {"x": num(1.0), "gain": par("wide"), "offset": px(0.0)}}),
        "parameters" => json!([scalar("wide", "px", true, [1.0, 9.0], 1.0)])});
    let below = closure(&[&card()]);
    assert_eq!(
        both(&film, &below),
        [("accepted", String::new()), ("accepted", String::new())]
    );
    let record = format!("/playbackMap/records128/{}", digest_of(&ramp()));
    let time = json!(["0", "1"]);
    let rows: Vec<(&str, String, Value, &str)> = vec![
        // The number of a name.
        (
            "grow",
            "/keys/0/ease/tag".into(),
            json!(0),
            "keys[0].ease.tag",
        ),
        (
            "grow",
            "/keys/1/ease/tag".into(),
            json!(1),
            "keys[1].ease.tag",
        ),
        ("rect", "/inputs/x/kind".into(), json!(0), "inputs.x.kind"),
        (
            "rect",
            "/inputs/fill/kind".into(),
            json!(1),
            "inputs.fill.kind",
        ),
        (
            "rect",
            "/inputs/surface/kind".into(),
            json!(2),
            "inputs.surface.kind",
        ),
        (
            "sum",
            "/inputs/gain/kind".into(),
            json!(3),
            "inputs.gain.kind",
        ),
        ("call", format!("{record}/tag"), json!(1), "tag"),
        ("shot", "/leafTiming/tag".into(), json!(0), "leafTiming.tag"),
        ("bent", "/leafTiming/tag".into(), json!(1), "leafTiming.tag"),
        // An object around a name.
        ("grow", "/unit".into(), json!({"px": null}), "unit"),
        (
            "rect",
            "/inputs/x/unit".into(),
            json!({"px": null}),
            "inputs.x.unit",
        ),
        (
            "shot",
            "/colorInterpretation".into(),
            json!({"metadata": null}),
            "colorInterpretation",
        ),
        (
            "bent",
            "/leafTiming/interpolation".into(),
            json!({"hermite": null}),
            "leafTiming.interpolation",
        ),
        // An array for an object.
        (
            "grow",
            "/keys/0".into(),
            json!([0, 1, {"tag": "linear"}]),
            "keys[0]",
        ),
        (
            "grow",
            "/keys/0/ease".into(),
            json!(["linear"]),
            "keys[0].ease",
        ),
        (
            "grow",
            "/keys/1/ease".into(),
            json!(["bezier", 0, 0, 1, 1]),
            "keys[1].ease",
        ),
        (
            "rect",
            "/inputs/x".into(),
            json!(["literalScalar", 0, "px"]),
            "inputs.x",
        ),
        (
            "comp",
            "/items/0".into(),
            json!([out("call"), film["nodes"][3]["items"][0]["placement"]]),
            "items[0]",
        ),
        (
            "comp",
            "/items/0/placement".into(),
            json!([0, 0, 0, 0, 1, 0]),
            "items[0].placement",
        ),
        (
            "shot",
            "/sourceSpan".into(),
            json!([wide(0, 1), wide(8, 1)]),
            "sourceSpan",
        ),
        ("shot", "/sourceSpan/start".into(), time, "num"),
        (
            "bent",
            "/leafTiming/points/0".into(),
            json!([0, 1, 0]),
            "leafTiming.points[0]",
        ),
        (
            "bent",
            "/leafTiming".into(),
            json!(["rateRational", wide(2, 1)]),
            "leafTiming",
        ),
        (
            "call",
            "/playbackMap/rootRef".into(),
            json!([2, digest_of(&ramp())]),
            "playbackMap.rootRef",
        ),
        (
            "call",
            format!("{record}/contentSpan"),
            json!([wide(0, 1), wide(8, 1)]),
            "contentSpan",
        ),
    ];
    let mut ws = Workspace::new("ws", 1, Limits::default());
    let draft = ws.create_draft(&owner(), &parsed(&card()), &below).unwrap();
    let text = build_package(
        &parsed(&card()),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &Limits::default(),
    )
    .unwrap()
    .text;
    let mut wrong = Vec::new();
    for (id, at, value, named) in rows {
        let mut def = film.clone();
        let nodes = def["nodes"].as_array_mut().unwrap();
        let node = nodes.iter_mut().find(|node| node["id"] == id).unwrap();
        *node.pointer_mut(&at).unwrap() = value.clone();
        let node = node.clone();
        let mut package: Value = serde_json::from_str(&text).unwrap();
        package["definition"]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(node.clone());
        let reopened = parse_package(&package.to_string(), &Limits::default());
        let edit = serde_json::from_value::<EditOp>(json!({"AddNode": node}));
        let added = edit.map(|edit| ws.transform(&owner(), &draft, vec![edit], &below));
        let [text, api] = both(&def, &below);
        let told =
            |message: &str| message.contains(&format!("node {id}: ")) && message.contains(named);
        if text != api || text.0 != SHAPE || !told(&text.1) {
            wrong.push(format!("{id}{at} = {value}: {text:?} / {api:?}"));
        }
        if !matches!(&reopened, Err(e) if (e.code(), e.to_string()) == text) {
            wrong.push(format!("{id}{at} = {value}, package: {reopened:?}"));
        }
        if !matches!(&added, Err(e) if e.to_string() == format!("{SHAPE}: AddNode: {}", text.1)) {
            wrong.push(format!("{id}{at} = {value}, AddNode: {added:?}"));
        }
    }
    // Nor around the nodes, in an edit, or beside the bytes of a package.
    let font =
        json!({"id": "font", "blobDigest": "a".repeat(64), "kind": "blob", "packing": "allowed"});
    for (at, value) in [
        ("/parameters/0/ty/kind", json!(0)),
        ("/parameters/0/ty", json!(["scalar", "px", true, 1, 9])),
        ("/parameters/0/default/unit", json!({"px": null})),
        ("/surfaces/0/width/kind", json!(0)),
        (
            "/surfaces/0",
            json!(["stage", {"kind": "literal", "value": 9}, {"kind": "literal", "value": 9}]),
        ),
        ("/outputs/0/ty/kind", json!(2)),
        (
            "/outputs/0",
            json!(["pic", "comp", "value", {"kind": "picture", "surfaceId": "stage"}]),
        ),
        ("/resources/0/kind", json!({"blob": null})),
        (
            "/resources/0",
            json!(["clip", sha256_hex(b"clip"), "blob", "allowed"]),
        ),
        (
            "",
            json!([
                1,
                film["parameters"],
                film["surfaces"],
                film["nodes"],
                film["outputs"],
                film["resources"]
            ]),
        ),
    ] {
        let mut def = film.clone();
        *def.pointer_mut(at).unwrap() = value;
        let [text, api] = both(&def, &below);
        let member = at.split('/').nth(1).unwrap_or("definition");
        if text != api || text.0 != SHAPE || !text.1.contains(member) {
            wrong.push(format!("{at}: {text:?} / {api:?}"));
        }
    }
    for (edit, named) in [
        (
            json!({"BindInput": {"node": "rect", "input": "x", "binding": {"kind": 0, "value": 0, "unit": "px"}}}),
            "rect",
        ),
        (json!({"BindInput": ["rect", "x", px(0.0)]}), "BindInput"),
        (
            json!({"AddParameter": with!(scalar("wide", "px", true, [1.0, 9.0], 1.0), {"ty.kind" => json!(0)})}),
            "AddParameter",
        ),
        (
            json!({"AddResource": with!(font.clone(), {"kind" => json!(0)})}),
            "AddResource",
        ),
    ] {
        match serde_json::from_value::<EditOp>(edit.clone()) {
            Err(e) if e.to_string().starts_with(SHAPE) && e.to_string().contains(named) => {}
            other => wrong.push(format!("{edit}: {other:?}")),
        }
    }
    let mut package: Value = serde_json::from_str(&text).unwrap();
    package["resources"] = json!([{"descriptor": with!(font, {"packing" => json!({"allowed": null})}), "bytesHex": ""}]);
    match parse_package(&package.to_string(), &Limits::default()) {
        Err(e) if e.code() == SHAPE && e.to_string().contains("packing") => {}
        other => wrong.push(format!("descriptor: {other:?}")),
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// Every run of 64 hex digits in `text`.
fn digests(text: &str) -> Vec<&str> {
    let words = text.split(|c: char| !c.is_ascii_hexdigit());
    words.filter(|word| is_hex64(word)).collect()
}

/// Whoever writes a record cannot hash it: the refusals have to be enough.
#[test]
fn a_made_up_digest_is_put_right_from_the_refusals() {
    let below = closure(&[&card()]);
    let [low, high] = ["0", "f"].map(|digit| digit.repeat(64));
    let chain = [ramp(), scaled(&ramp(), wide(3, 1))];
    for (records, made_up, most) in [
        (&chain[..1], [&low, &high], 1),
        // Whichever of the two comes first in the table.
        (&chain[..], [&low, &high], 2),
        (&chain[..], [&high, &low], 2),
    ] {
        let mut map = envelope(records).to_string();
        for (record, digest) in records.iter().zip(made_up) {
            map = map.replace(&digest_of(record), digest);
        }
        let mut refusals = 0;
        loop {
            let def =
                with!(film(), {"nodes.call.playbackMap" => serde_json::from_str(&map).unwrap()});
            let (code, message) = drafted(&def, &below);
            if code == "accepted" {
                break;
            }
            refusals += 1;
            assert!(refusals <= most, "{refusals}: {message}");
            assert_eq!(code, SHAPE, "{message}");
            assert!(
                message.contains("node call") && message.contains("rootRef or priorRef"),
                "{message}"
            );
            let [wrong, right] = digests(&message)[..] else {
                panic!("not one digest for another: {message}");
            };
            map = map.replace(wrong, right);
        }
        assert_eq!(refusals, most, "{} records", records.len());
        assert_eq!(
            serde_json::from_str::<Value>(&map).unwrap(),
            envelope(records)
        );
    }
}

/// Every field around the definition of a package, and around the nodes of
/// a definition, is of one JSON type, and a refusal says which is not.
#[test]
fn the_outer_fields_have_one_form_and_are_named() {
    let entry = json!({"descriptor": clip(), "bytesHex": "636c6970"});
    let package = json!({"schemaVersion": 1, "requiredFeatures": [], "definition": film(),
        "closure": [card()], "resources": [entry]});
    let opened = |package: &Value| match parse_package(&package.to_string(), &Limits::default()) {
        Ok(_) => ("accepted", String::new()),
        Err(e) => (e.code(), e.to_string()),
    };
    // Hex is read in either case, and a list nothing needs can be left out.
    for good in [
        package.clone(),
        with!(package.clone(), {"-resources" => json!(0), "resources" => json!([{"descriptor": clip(), "bytesHex": "636C6970"}])}),
        with!(package.clone(), {"definition" => card(), "-closure" => json!(0), "-resources" => json!(0)}),
    ] {
        assert_eq!(opened(&good), ("accepted", String::new()), "{good}");
    }
    let mut rows: Vec<(String, Value, &str)> = Vec::new();
    for list in ["closure", "resources", "requiredFeatures"] {
        for value in [json!(null), json!(true), json!(0), json!(""), json!({})] {
            rows.push((format!("/{list}"), value, list));
        }
    }
    for value in [
        json!(null),
        json!(true),
        json!("1"),
        json!([]),
        json!({}),
        json!(1.5),
    ] {
        rows.push(("/schemaVersion".into(), value.clone(), "schemaVersion"));
        rows.push(("/definition/schemaVersion".into(), value, "schemaVersion"));
    }
    for value in [json!(null), json!(true), json!(0), json!(""), json!([])] {
        rows.push(("/definition".into(), value.clone(), "definition"));
        rows.push(("/closure/0".into(), value.clone(), "closure[0]"));
        rows.push(("/resources/0".into(), value.clone(), "resources[0]"));
        if !value.is_string() {
            rows.push((
                "/resources/0/bytesHex".into(),
                value,
                "resources[0]: bytesHex",
            ));
        }
    }
    // What an object holds is not to blame where no object goes.
    let held = json!({"w": {"id": "w"}, "zz": 1});
    for list in ["parameters", "surfaces", "nodes", "outputs", "resources"] {
        for value in [
            json!(null),
            json!(true),
            json!(0),
            json!(""),
            json!({}),
            held.clone(),
        ] {
            rows.push((format!("/definition/{list}"), value, list));
        }
    }
    rows.push(("/definition/schemaVersion".into(), held, "schemaVersion"));
    rows.push((
        "/requiredFeatures".into(),
        json!([0]),
        "requiredFeatures[0]",
    ));
    let mut whole = package.clone();
    whole["definition"]["parameters"] = json!([]);
    let mut wrong = Vec::new();
    for (at, value, named) in rows {
        let mut package = whole.clone();
        *package.pointer_mut(&at).unwrap_or_else(|| panic!("{at}")) = value.clone();
        let (code, message) = opened(&package);
        let why = message.strip_prefix(&format!("{named}: "));
        if code != SHAPE || why.is_none_or(|why| why.starts_with("w: ") || why.starts_with("zz: "))
        {
            wrong.push(format!("{at} = {value}: {code}: {message}"));
        }
        if at.starts_with("/definition/") {
            let [text, api] = both(&package["definition"], &closure(&[&card()]));
            if text != (code, message) || text != api {
                wrong.push(format!("{at} = {value}: {text:?} / {api:?}"));
            }
        }
    }
    // What already says where it is, is not told so twice.
    for (at, value) in [
        ("formatVersion", json!("2")),
        ("rootRef", json!(5)),
        ("records128", json!([])),
    ] {
        let mut film = film();
        let shot = film["nodes"].as_array_mut().expect("nodes").iter_mut();
        let mut maps = shot.filter_map(|node| node.get_mut("playbackMap"));
        maps.next().expect("a timed call")[at] = value;
        let [(code, message), _] = both(&film, &closure(&[&card()]));
        if code != SHAPE || message.matches("playbackMap").count() != 1 {
            wrong.push(format!("playbackMap {at}: {code}: {message}"));
        }
    }
    // The same in a node, whether its version is read first or not.
    for at in 0..film()["nodes"].as_array().map_or(0, Vec::len) {
        let mut film = film();
        film["nodes"][at]["version"] = json!({"zz": 1});
        let [(code, message), _] = both(&film, &closure(&[&card()]));
        if code != SHAPE || !message.contains(": version: invalid type: map") {
            wrong.push(format!("version of node {at}: {code}: {message}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}
