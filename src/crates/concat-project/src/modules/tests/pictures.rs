//! The mask, the blur, the image and the text: their fields, their order of
//! checks, their ranges, and what they do with a picture of its own size.

use super::dynamic::*;
use super::messages::both;
use super::repeat::*;
use super::timed::*;
use super::*;
use serde_json::{Value, json};

const FINE: (&str, String) = ("accepted", String::new());

pub(super) fn mask(id: &str, picture: Value) -> Value {
    node!("picture.shapeMask", id, {"shape": "rectangle", "invert": false, "inputs": {"picture": picture,
        "centerX": px(50.0), "centerY": px(40.0), "width": px(60.0), "height": px(20.0),
        "rotationDeg": deg(30.0), "feather": px(10.0), "roundness": num(0.5)}})
}

pub(super) fn blur(id: &str, picture: Value) -> Value {
    node!("effect.motionBlur", id, {"inputs": {"picture": picture, "length": px(18.0), "angleDeg": deg(-30.0)}})
}

pub(super) fn image(id: &str) -> Value {
    node!("source.image", id, {"resourceId": "clip", "colorInterpretation": "metadata"})
}

pub(super) fn text(id: &str, surface_id: &str, surface: &str) -> Value {
    node!("text.basic", id, {"surfaceId": surface_id, "surface": out(surface), "content": "One\nTwo",
        "fontIds": ["serif", "plain"], "align": "left", "overflow": "wrap", "inputs": {
            "x": px(4.0), "y": px(6.0), "width": px(180.0), "height": px(80.0), "fontSize": px(24.0),
            "lineHeight": num(1.25), "fill": par("tint")}})
}

fn face(id: &str) -> Value {
    json!({"id": id, "blobDigest": sha256_hex(id.as_bytes()), "kind": "fontFace", "packing": "allowed", "faceIndex": 0})
}

/// All four kinds: a rectangle cut out and blurred, an image, and a title.
pub(super) fn poster() -> Value {
    json!({"schemaVersion": 1,
        "parameters": [scalar("soft", "px", false, [0.0, 100.0], 10.0),
            json!({"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 1, 1]}})],
        "surfaces": [surface("tile", 200.0, 100.0)],
        "resources": [clip(), face("serif"), face("plain")],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "tile"}),
            glow()["nodes"][1],
            mask("cut", out("rect")),
            blur("streak", out("cut")),
            image("photo"),
            text("title", "tile", "surf")],
        "outputs": [output("pic", "streak", json!({"kind": "picture", "surfaceId": "tile"}))]})
}

/// A curve in `unit` between two values, on the clock of the module.
pub(super) fn moving(id: &str, unit: &str, low: f64, high: f64) -> Value {
    curve(id, unit, vec![key(0.0, low), key(1.0, high)], Value::Null)
}

fn draft(def: &Value) -> (&'static str, String) {
    drafted(def, &BTreeMap::new())
}

const KINDS: [&str; 4] = ["cut", "streak", "photo", "title"];

#[test]
fn every_field_is_needed_and_every_name_of_a_closed_set_is_taken() {
    let base = poster();
    assert_eq!(draft(&base), FINE);
    let nodes = base["nodes"].as_array().unwrap();
    let mut wrong = Vec::new();
    let mut tried = 0;
    // Whole phrases: an `x` alone is in "expected" as well.
    let mut refused = |def: &Value, id: &str, says: &str| {
        tried += 1;
        for (code, message) in both(def, &BTreeMap::new()) {
            if code != SHAPE || !message.starts_with(&format!("node {id}: {says}")) {
                wrong.push(format!("{id} {says}: {code}: {message}"));
            }
        }
    };
    for id in KINDS {
        let node = nodes.iter().find(|node| node["id"] == id).unwrap();
        for name in node.as_object().unwrap().keys() {
            if !["id", "kind", "version"].contains(&name.as_str()) {
                let def = with!(base.clone(), {&format!("-nodes.{id}.{name}") => json!(0)});
                refused(&def, id, &format!("missing field `{name}`"));
            }
        }
        for name in node["inputs"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name)
        {
            let def = with!(base.clone(), {&format!("-nodes.{id}.inputs.{name}") => json!(0)});
            refused(&def, id, &format!("missing required input {name}"));
        }
        let extra = with!(base.clone(), {&format!("nodes.{id}.extra") => json!(1)});
        refused(&extra, id, "unknown field `extra`");
        if id != "photo" {
            let extra = with!(base.clone(), {&format!("nodes.{id}.inputs.phase") => num(1.0)});
            refused(&extra, id, "unknown input phase,");
        }
    }
    let closed: [(&str, &[&str], &[&str]); 4] = [
        (
            "cut.shape",
            &["linear", "mirror", "circle", "rectangle", "heart", "star"],
            &["oval", "Linear", " linear", ""],
        ),
        (
            "photo.colorInterpretation",
            &["metadata", "srgb"],
            &["bt709Limited", "sRGB"],
        ),
        (
            "title.align",
            &["left", "center", "right"],
            &["justify", "centre"],
        ),
        (
            "title.overflow",
            &["wrap", "clip", "error"],
            &["fit", "Wrap"],
        ),
    ];
    for (field, names, others) in closed {
        let path = format!("nodes.{field}");
        let (id, at) = field.split_once('.').unwrap();
        for name in names {
            let def = with!(base.clone(), {&path => json!(name)});
            assert_eq!(both(&def, &BTreeMap::new()), [FINE, FINE], "{field} {name}");
        }
        for name in others {
            let says = format!("{at}: unknown variant `{name}`");
            refused(&with!(base.clone(), {&path => json!(name)}), id, &says);
        }
        // One way to write it: neither by number nor in anything.
        for other in [json!(0), json!({names[0]: null}), json!([names[0]])] {
            let says = format!("{at}: ");
            refused(&with!(base.clone(), {&path => other}), id, &says);
        }
    }
    let inverted = with!(base.clone(), {"nodes.cut.invert" => json!(true)});
    assert_eq!(draft(&inverted), FINE);
    refused(
        &with!(base, {"nodes.cut.invert" => json!(1)}),
        "cut",
        "invert: invalid type: integer `1`",
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    // 13 fields, 18 inputs, 7 that should not be there, 10 names, 12 other
    // forms of one and a flag.
    assert_eq!(tried, 61);
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn every_range_ends_exactly_where_it_says() {
    const ALL: f64 = f64::MAX;
    let least = f64::from_bits(1);
    // The shorter side is 100, and a mask is drawn in f32.
    let far = f64::from(f32::MAX) * 100.0;
    let rows: [(&str, &str, [f64; 2]); 17] = [
        ("cut.centerX", "px", [-far, far]),
        ("cut.centerY", "px", [-far, far]),
        ("cut.width", "px", [least, far]),
        ("cut.height", "px", [least, far]),
        ("cut.feather", "px", [0.0, 100.0]),
        ("cut.roundness", "unitless", [0.0, 1.0]),
        ("streak.length", "px", [2.0, 60.0]),
        ("streak.angleDeg", "deg", [-90.0, 90.0]),
        ("title.x", "px", [-ALL, ALL]),
        ("title.y", "px", [-ALL, ALL]),
        ("title.width", "px", [least, ALL]),
        ("title.height", "px", [least, ALL]),
        ("title.fontSize", "px", [least, ALL]),
        ("title.lineHeight", "unitless", [least, ALL]),
        (
            "cut.rotationDeg",
            "deg",
            [-f64::from(f32::MAX), f64::from(f32::MAX)],
        ),
        ("title.lineHeight", "unitless", [1.0, 2.0]),
        ("cut.rotationDeg", "deg", [-720.0, 720.0]),
    ];
    let mut wrong = Vec::new();
    for (at, unit, [low, high]) in rows {
        let (id, input) = at.split_once('.').unwrap();
        let path = format!("nodes.{id}.inputs.{input}");
        let literal = |value: f64| json!({"kind": "literalScalar", "value": value, "unit": unit});
        let met = |binding: Value| draft(&with!(poster(), {&path => binding}));
        // A curve that only just reaches past the end is as wrong as a number.
        let between = |low: f64, high: f64| {
            let curve = moving("moves", unit, low, high);
            draft(&with!(poster(), {"nodes" => curve, &path => out("moves")}))
        };
        let mut check = |what: String, met: (&'static str, String), fine: bool| {
            let named =
                met.1.contains(&format!("node {id}")) && met.1.contains(&format!("input {input}"));
            if (met == FINE) != fine || !fine && (met.0 != VALUE || !named) {
                wrong.push(format!("{at} {what}: {met:?}"));
            }
        };
        for value in [low, high] {
            check(format!("= {value}"), met(literal(value)), true);
        }
        if (high - low).is_finite() {
            check(format!("{low}..={high}"), between(low, high), true);
        }
        // Not every end is one: the rest of these only show what is inside.
        let ends = match input {
            "x" | "y" => continue,
            _ if [low, high] == [1.0, 2.0] || high == 720.0 => continue,
            "width" | "height" | "fontSize" | "lineHeight" if id == "title" => vec![0.0],
            "centerX" | "centerY" | "rotationDeg" => vec![low * 3.0, high * 3.0],
            "width" | "height" => vec![0.0, high * 3.0],
            _ => vec![low.next_down(), high.next_up()],
        };
        for value in ends {
            check(format!("= {value}"), met(literal(value)), false);
            let (from, to) = if value < high {
                (value, high)
            } else {
                (low, value)
            };
            check(format!("{from}..={to}"), between(from, to), false);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn each_step_of_their_checks_refuses_in_its_own_way() {
    let input = |node: &str, input: &str| format!("nodes.{node}.inputs.{input}");
    let (cut, feather, turn) = (
        input("cut", "picture"),
        input("cut", "feather"),
        input("cut", "rotationDeg"),
    );
    let (length, angle) = (input("streak", "length"), input("streak", "angleDeg"));
    let (size, fill, line) = (
        input("title", "fontSize"),
        input("title", "fill"),
        input("title", "lineHeight"),
    );
    let (fonts, on) = ("nodes.title.fontIds", "nodes.title.surface");
    let color = |red: f64| json!({"kind": "literalColor", "rgba": [red, 0, 0, 1]});
    let ids = |ids: &[&str]| json!(ids);
    let open = with!(scalar("open", "px", false, [0.0, 1.0], 0.5), {"ty.min" => json!(null)});
    let other = node!("surface.input", "osurf", {"surfaceId": "other"});
    let base = with!(poster(), {"surfaces" => surface("other", 9.0, 9.0), "nodes" => other,
        "parameters" => open, "parameters" => surface_param("target"),
        "nodes" => node!("parameter.ref", "onto", {"parameterId": "target"}),
        "nodes" => node!("compound.call", "card", {"definitionDigest": parsed(&card()).digest(), "bindings": {}})});
    let without = |id: &str| -> Value {
        let mut left = poster()["resources"].clone();
        left.as_array_mut().unwrap().retain(|r| r["id"] != id);
        left
    };
    // `set` appends to a list, so a list that is there goes first.
    let gone = |path: &str| format!("-{path}");
    let none = || json!(0);
    refuses(
        &base,
        &[&card()],
        cases! {
            "nodes.cut.version" => json!(2); UNSUPPORTED "node cut" "2" "picture.shapeMask";
            "nodes.streak.version" => json!(0); UNSUPPORTED "node streak" "0" "effect.motionBlur";
            "nodes.photo.version" => json!(2); UNSUPPORTED "node photo" "2" "source.image";
            "nodes.title.version" => json!(3); UNSUPPORTED "node title" "3" "text.basic";
            // What is referred to exists.
            &cut => out("nope"); DANGLING "node cut" "input picture" "nope";
            &feather => par("nope"); DANGLING "node cut" "input feather" "nope";
            &length => port("rect", "size"); DANGLING "node streak" "input length" "size";
            "nodes.photo.resourceId" => json!("nope"); DANGLING "node photo" "nope";
            "nodes.title.surfaceId" => json!("nope"); DANGLING "node title" "nope";
            on => out("nope"); DANGLING "node title" "input surface" "nope";
            &fill => par("nope"); DANGLING "node title" "input fill" "nope";
            &gone(fonts) => none(), fonts => ids(&["serif", "nope"]); DANGLING "node title" "fontIds[1]" "nope";
            &gone("resources") => none(), "resources" => without("plain"); DANGLING "node title" "fontIds[1]" "plain";
            &gone("resources") => none(), "resources" => without("clip"); DANGLING "node photo" "clip";
            // Types and units.
            &cut => out("surf"); TYPE "node cut" "input picture";
            &cut => color(1.0); TYPE "node cut" "input picture";
            &feather => num(1.0); TYPE "node cut" "input feather" "px";
            &turn => px(1.0); TYPE "node cut" "input rotationDeg" "deg";
            &angle => num(1.0); TYPE "node streak" "input angleDeg" "deg";
            &length => out("rect"); TYPE "node streak" "input length";
            &size => par("tint"); TYPE "node title" "input fontSize";
            &line => px(1.0); TYPE "node title" "input lineHeight" "unitless";
            &fill => px(1.0); TYPE "node title" "input fill" "colour";
            &fill => out("rect"); TYPE "node title" "input fill" "colour";
            &fill => par("soft"); TYPE "node title" "input fill" "colour";
            "nodes.photo.resourceId" => json!("serif"); TYPE "node photo" "serif" "blob";
            &gone(fonts) => none(), fonts => ids(&["clip"]); TYPE "node title" "fontIds[0]" "clip" "font";
            // The surface is the one it names, declared here, by a node.
            on => out("osurf"); TYPE "node title" "input surface" "other";
            on => out("rect"); TYPE "node title" "input surface";
            on => out("onto"); TYPE "node title" "input surface" "target";
            on => port("card", "canvas"); TYPE "node title" "input surface" "card";
            on => par("target"); TYPE "node title" "input surface";
            on => px(1.0); TYPE "node title" "input surface";
            on => color(2.0); TYPE "node title" "input surface";
            // Ranges.
            &feather => par("open"); VALUE "node cut" "input feather";
            &length => par("soft"); VALUE "node streak" "input length";
            &size => par("soft"); VALUE "node title" "input fontSize";
            &fill => color(1.5); VALUE "node title" "input fill";
            &gone(fonts) => none(), fonts => ids(&[]); VALUE "node title" "fontIds";
            &gone(fonts) => none(), fonts => ids(&["serif", "plain", "serif"]); VALUE "node title" "fontIds[2]" "serif";
        },
    );
    for (path, value) in [
        (&fill, color(1.0)),
        (&fill, par("tint")),
        (&feather, par("soft")),
        (&gone(fonts), ids(&["plain"])),
    ] {
        let (def, path) = match path.strip_prefix('-') {
            Some(list) => (with!(base.clone(), {path => none()}), list),
            None => (base.clone(), path.as_str()),
        };
        let fine = with!(def, {path => value.clone()});
        assert_eq!(
            drafted(&fine, &closure(&[&card()])),
            FINE,
            "{path}: {value}"
        );
    }
}

/// Two faults at once, for every two steps a kind has a check in. None of
/// the four has a limit of its own, nor an input that takes one value only.
#[test]
fn of_two_faults_the_earlier_step_is_the_one_reported() {
    type Fault = (&'static str, Vec<(&'static str, Value)>, &'static str);
    let color = |red: f64| json!({"kind": "literalColor", "rgba": [red, 0, 0, 1]});
    let steps: [(&str, Vec<Fault>); 4] = [
        (
            "cut",
            vec![
                (UNSUPPORTED, vec![("version", json!(9))], "9"),
                (SHAPE, vec![("shape", json!("oval"))], "oval"),
                (DANGLING, vec![("inputs.width", out("nope"))], "input width"),
                (TYPE, vec![("inputs.roundness", px(1.0))], "input roundness"),
                (VALUE, vec![("inputs.centerX", px(1e300))], "input centerX"),
            ],
        ),
        (
            "cut",
            vec![
                (UNSUPPORTED, vec![("version", json!(9))], "9"),
                (SHAPE, vec![("-invert", json!(0))], "invert"),
                (
                    DANGLING,
                    vec![("inputs.roundness", par("nope"))],
                    "input roundness",
                ),
                (TYPE, vec![("inputs.picture", px(1.0))], "input picture"),
                (VALUE, vec![("inputs.feather", px(101.0))], "input feather"),
            ],
        ),
        (
            "streak",
            vec![
                (UNSUPPORTED, vec![("version", json!(9))], "9"),
                (SHAPE, vec![("inputs.extra", px(1.0))], "extra"),
                (
                    DANGLING,
                    vec![("inputs.angleDeg", out("nope"))],
                    "input angleDeg",
                ),
                (TYPE, vec![("inputs.picture", out("surf"))], "input picture"),
                (VALUE, vec![("inputs.length", px(1.0))], "input length"),
            ],
        ),
        (
            "title",
            vec![
                (UNSUPPORTED, vec![("version", json!(9))], "9"),
                (SHAPE, vec![("align", json!("top"))], "top"),
                (
                    DANGLING,
                    vec![("-fontIds", json!(0)), ("fontIds", json!(["nope", "nope"]))],
                    "fontIds[0]",
                ),
                (TYPE, vec![("surface", color(2.0))], "input surface"),
                (VALUE, vec![("content", json!("\t"))], "content"),
            ],
        ),
    ];
    let mut wrong = Vec::new();
    let mut check = |id: &str, faults: &[&Fault]| {
        let mut def = poster();
        for (path, value) in faults.iter().flat_map(|fault| &fault.1) {
            let (remove, field) = match path.strip_prefix('-') {
                Some(field) => ("-", field),
                None => ("", *path),
            };
            set(
                &mut def,
                &format!("{remove}nodes.{id}.{field}"),
                value.clone(),
            );
        }
        let (code, _, named) = faults[0];
        for met in both(&def, &BTreeMap::new()) {
            if met.0 != *code || !met.1.contains(named) || !met.1.contains(&format!("node {id}")) {
                let steps: Vec<_> = faults.iter().map(|fault| fault.0).collect();
                wrong.push(format!("{id} {steps:?}: {met:?}"));
            }
        }
    };
    for (id, faults) in &steps {
        for (at, first) in faults.iter().enumerate() {
            check(id, &[first]);
            faults[at + 1..]
                .iter()
                .for_each(|then| check(id, &[first, then]));
        }
    }
    let more: [(&str, Fault, Fault); 6] = [
        // A resource, a surface and an input are looked up before any is
        // looked at; so are the kinds of the fonts before the text itself.
        (
            "photo",
            (UNSUPPORTED, vec![("version", json!(9))], "9"),
            (DANGLING, vec![("resourceId", json!("nope"))], ""),
        ),
        (
            "photo",
            (SHAPE, vec![("colorInterpretation", json!("p3"))], "p3"),
            (TYPE, vec![("resourceId", json!("serif"))], ""),
        ),
        (
            "title",
            (DANGLING, vec![("inputs.x", out("nope"))], "input x"),
            (
                TYPE,
                vec![("-fontIds", json!(0)), ("fontIds", json!(["clip"]))],
                "",
            ),
        ),
        (
            "title",
            (DANGLING, vec![("surfaceId", json!("nope"))], "nope"),
            (TYPE, vec![("inputs.x", num(1.0))], ""),
        ),
        (
            "title",
            (
                TYPE,
                vec![("-fontIds", json!(0)), ("fontIds", json!(["clip", "clip"]))],
                "fontIds[0]",
            ),
            (VALUE, vec![("inputs.width", px(0.0))], ""),
        ),
        (
            "title",
            (TYPE, vec![("inputs.y", num(1.0))], "input y"),
            (VALUE, vec![("inputs.fill", color(2.0))], ""),
        ),
    ];
    for (id, first, then) in &more {
        check(id, &[first, then]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_text_is_kept_as_it_is_written_and_only_its_breaks_are_limited() {
    let met = |content: &str| draft(&with!(poster(), {"nodes.title.content" => json!(content)}));
    let around = |c: u32| format!("a{}b", char::from_u32(c).unwrap());
    let mut wrong = Vec::new();
    // The first and the last of every range that is refused.
    for c in [
        0x00, 0x09, 0x0b, 0x0d, 0x1f, 0x7f, 0x80, 0x85, 0x9f, 0x2028, 0x2029,
    ] {
        let (code, message) = met(&around(c));
        let named = ["node title", "content", &format!("U+{c:04X}")];
        if code != VALUE || !named.iter().all(|part| message.contains(part)) {
            wrong.push(format!("U+{c:04X}: {code}: {message}"));
        }
    }
    // The nearest on either side of each, and what is easily taken for one.
    let composed = "é";
    let combining = "e\u{301}";
    let others = [
        0x0a, 0x20, 0x7e, 0xa0, 0xad, 0x200b, 0x200d, 0x202a, 0x202e, 0x2027, 0xfeff, 0xfffd,
        0x1f600, 0x10ffff,
    ];
    let texts = others.map(around);
    let texts = texts.iter().map(String::as_str);
    for content in texts.chain([
        "",
        "\n",
        "\n\n",
        " a ",
        composed,
        combining,
        "👩‍👧 𠮷\n第二行",
    ]) {
        let def = with!(poster(), {"nodes.title.content" => json!(content)});
        if draft(&def) != FINE {
            wrong.push(format!("{content:?}: {:?}", draft(&def)));
            continue;
        }
        let kept = serde_json::to_value(parsed(&def).node("title").unwrap()).unwrap();
        if kept["content"] != content {
            wrong.push(format!("{content:?} became {}", kept["content"]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let digest = |content: &str| {
        parsed(&with!(poster(), {"nodes.title.content" => json!(content)})).digest()
    };
    assert_ne!(digest(composed), digest(combining));
    // The same text, whichever way its JSON is written.
    let text = with!(poster(), {"nodes.title.content" => json!("HERE")}).to_string();
    let read = |written: &str| {
        let def = parse_definition(&text.replace("HERE", written), &Limits::default());
        def.unwrap().digest()
    };
    assert_eq!(read(r"\ud83d\ude00\n"), digest("😀\n"));
}

#[test]
fn an_image_is_treated_like_a_video() {
    for (native, id) in [(image("still"), "still"), (video("shot"), "shot")] {
        let base = with!(poster(), {"nodes" => native, "surfaces" => surface("stage", 9.0, 9.0),
            "nodes" => node!("surface.input", "ssurf", {"surfaceId": "stage"}),
            "nodes" => mask("part", out(id)), "nodes" => blur("fast", out("part")),
            "nodes" => opacity("faint", out("fast"), num(0.5)),
            "nodes" => window("shown", out("faint"), frac(0.0), frac(1.0), Value::Null),
            "nodes" => layers("stage", "ssurf", &[id, "part", "fast", "shown", "title"])});
        // On no declared surface, however it is treated: not even one named
        // as the node is.
        let named = output("own", id, json!({"kind": "picture", "surfaceId": id}));
        refuses(
            &base,
            &[],
            cases! {
                "outputs.pic.node" => json!(id); TYPE "output pic";
                "outputs.pic.node" => json!("part"); TYPE "output pic" "node part";
                "outputs.pic.node" => json!("fast"); TYPE "output pic" "node fast";
                "surfaces" => surface(id, 9.0, 9.0), "outputs" => named; TYPE "output own";
                "nodes.comp.surface" => out(id); TYPE "node comp";
                "nodes.title.surface" => out(id); TYPE "node title" "input surface";
            },
        );
        // How large it is nobody knows yet, so the feather is not refused.
        let soft = with!(base, {"nodes.part.inputs.feather" => px(1e6)});
        assert_eq!(draft(&soft), FINE);
    }
}

/// What can be told of a feather before anyone calls the definition: not
/// more than it can ever have room for.
#[test]
fn a_feather_no_caller_can_put_right_is_refused_at_once() {
    let feather = "nodes.cut.inputs.feather";
    let sided = with!(poster(), {"parameters" => scalar("side", "px", true, [10.0, 80.0], 40.0),
        "surfaces.tile.width" => json!({"kind": "parameter", "parameterId": "side"})});
    let ranged = |low: f64, high: f64| scalar("own", "px", false, [low, high], high);
    // The picture of a call is on a surface of the definition it calls.
    let far = with!(poster(), {
        "nodes" => node!("compound.call", "plain", {"definitionDigest": parsed(&card()).digest(), "bindings": {}}),
        "nodes.cut.inputs.picture" => port("plain", "pic"), "outputs.pic.ty" => json!({"kind": "picture", "surfaceId": "tile"})});
    // Three surfaces of one name: only the innermost, 60 high, is the size.
    let low = with!(card(), {"surfaces.tile.height" => json!({"kind": "literal", "value": 60})});
    let call = |id: &str, def: &Value| node!("compound.call", id, {"definitionDigest": parsed(def).digest(), "bindings": {}});
    let middle = json!({"schemaVersion": 1, "surfaces": [surface("tile", 30.0, 30.0)], "nodes": [call("inner", &low)],
        "outputs": [with!(output("pic", "inner", json!({"kind": "picture", "surfaceId": "tile"})), {"port" => json!("pic")})]});
    let twice = with!(poster(), {"nodes" => call("outer", &middle), "nodes.cut.inputs.picture" => port("outer", "pic")});
    let clocked = with!(poster(), {"nodes" => timed("shown", &parsed(&low).digest(), envelope(&[ramp()])),
        "nodes.cut.inputs.picture" => out("shown")});
    // What it is, the definition, what is set in it, and whether it is fine.
    type Case<'a> = (&'a str, &'a Value, Vec<(&'a str, Value)>, bool);
    let cases: [Case; 16] = [
        ("two calls down", &twice, vec![(feather, px(60.0))], true),
        (
            "over two calls down",
            &twice,
            vec![(feather, px(60.5))],
            false,
        ),
        ("a timed call's", &clocked, vec![(feather, px(60.0))], true),
        (
            "over a timed call's",
            &clocked,
            vec![(feather, px(60.5))],
            false,
        ),
        ("the side", &poster(), vec![(feather, px(100.0))], true),
        (
            "just over",
            &poster(),
            vec![(feather, px(100.0_f64.next_up()))],
            false,
        ),
        (
            "up to the side",
            &poster(),
            vec![
                ("nodes", moving("m", "px", 0.0, 100.0)),
                (feather, out("m")),
            ],
            true,
        ),
        (
            "past the side",
            &poster(),
            vec![
                ("nodes", moving("m", "px", 0.0, 100.5)),
                (feather, out("m")),
            ],
            false,
        ),
        (
            "may fit",
            &poster(),
            vec![("parameters", ranged(100.0, 900.0)), (feather, par("own"))],
            true,
        ),
        (
            "cannot fit",
            &poster(),
            vec![("parameters", ranged(100.5, 900.0)), (feather, par("own"))],
            false,
        ),
        ("the widest", &sided, vec![(feather, px(80.0))], true),
        ("over the widest", &sided, vec![(feather, px(80.5))], false),
        ("a call's", &far, vec![(feather, px(100.0))], true),
        ("over a call's", &far, vec![(feather, px(100.5))], false),
        (
            "a call's, far off",
            &far,
            vec![("nodes.cut.inputs.centerY", px(1e300))],
            false,
        ),
        (
            "a call's, moving",
            &far,
            vec![
                ("nodes", moving("m", "px", 0.0, 100.5)),
                (feather, out("m")),
            ],
            false,
        ),
    ];
    for (what, base, edits, fine) in cases {
        let mut def = base.clone();
        for (path, value) in edits {
            set(&mut def, path, value);
        }
        let (code, message) = drafted(&def, &closure(&[&card(), &low, &middle]));
        if fine {
            assert_eq!((code, message.as_str()), ("accepted", ""), "{what}");
        } else {
            assert_eq!(code, VALUE, "{what}: {message}");
            assert!(message.contains("node cut: input "), "{what}: {message}");
        }
    }
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
#[test]
fn edits_bind_every_input_and_unbind_none() {
    let base = with!(poster(), {"nodes" => node!("surface.input", "again", {"surfaceId": "tile"}),
        "nodes" => node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]})});
    let none = BTreeMap::new();
    let mut ws = Workspace::new("ws", 1, Limits::default());
    let draft = ws.create_draft(&owner(), &parsed(&base), &none).unwrap();
    let mut apply = |edit: Value| {
        let made = ws.transform(
            &owner(),
            &draft,
            vec![serde_json::from_value(edit).unwrap()],
            &none,
        );
        made.map(|made| ws.read_draft(&made, &owner()).unwrap())
    };
    let mut bound = 0;
    for id in ["cut", "streak", "title"] {
        let nodes = base["nodes"].as_array().unwrap();
        let node = nodes.iter().find(|node| node["id"] == id).unwrap();
        let inputs = node["inputs"].as_object().unwrap().iter();
        let own = (id == "title").then_some(("surface".to_owned(), node["surface"].clone()));
        for (name, old) in inputs
            .map(|(name, old)| (name.clone(), old.clone()))
            .chain(own)
        {
            let binding = match name.as_str() {
                "picture" => out(if id == "cut" { "title" } else { "rect" }),
                "surface" => out("again"),
                "fill" => out("paint"),
                "length" => px(20.0),
                "roundness" => num(0.25),
                _ => json!({"kind": "literalScalar", "value": 7, "unit": old["unit"]}),
            };
            let path = if name == "surface" {
                "surface".to_owned()
            } else {
                format!("inputs.{name}")
            };
            let wanted = with!(base.clone(), {&format!("nodes.{id}.{path}") => binding.clone()});
            let made = apply(json!({"BindInput": {"node": id, "input": name, "binding": binding}}));
            assert_eq!(made, Ok(parsed(&wanted)), "{id} {name}");
            let refused = apply(json!({"UnbindInput": {"node": id, "input": name}})).unwrap_err();
            assert_eq!(refused.code(), VALUE, "{id} {name}: {refused}");
            assert!(
                refused.to_string().contains(&format!("node {id}")),
                "{refused}"
            );
            bound += 1;
        }
    }
    assert_eq!(bound, 19);
    let refused =
        apply(json!({"BindInput": {"node": "photo", "input": "picture", "binding": out("rect")}}));
    assert_eq!(refused.unwrap_err().code(), VALUE);
}

#[test]
fn canonical_digest_goldens_cover_the_picture_nodes() {
    let golden = |text: &str| {
        let def = parse_definition(text, &Limits::default()).unwrap();
        assert_eq!(draft(&serde_json::from_str(text).unwrap()), FINE);
        (def.canonical_bytes().len(), def.digest())
    };
    // Not taken from this encoder: a second one, written in Python from the
    // byte layout in node-wire-v1, gave them, and gives every older golden.
    let poster = r#"{"schemaVersion":1,"parameters":[{"id":"soft","ty":{"kind":"scalar","unit":"px","integerOnly":false,"min":0,"max":8},"default":{"kind":"scalar","value":2.5,"unit":"px"}},{"id":"ink","ty":{"kind":"color"},"default":{"kind":"color","rgba":[1,0.5,0,1]}}],"surfaces":[{"id":"dot","width":{"kind":"literal","value":12},"height":{"kind":"literal","value":8}}],"nodes":[{"kind":"surface.input","id":"own","version":1,"surfaceId":"dot"},{"kind":"shape.rectangle","id":"box","version":1,"surfaceId":"dot","inputs":{"surface":{"kind":"nodeOutput","node":"own","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":12,"unit":"px"},"height":{"kind":"literalScalar","value":8,"unit":"px"},"fill":{"kind":"literalColor","rgba":[0.25,0.5,0.75,1]}}},{"kind":"scalar.curve","id":"grow","version":2,"unit":"px","keys":[{"at":0,"value":2,"ease":{"tag":"linear"}},{"at":1,"value":60,"ease":{"tag":"linear"}}],"inputs":{}},{"kind":"picture.shapeMask","id":"cut","version":1,"shape":"heart","invert":true,"inputs":{"width":{"kind":"literalScalar","value":6,"unit":"px"},"roundness":{"kind":"literalScalar","value":0,"unit":"unitless"},"rotationDeg":{"kind":"literalScalar","value":-0.0,"unit":"deg"},"picture":{"kind":"nodeOutput","node":"box","port":"value"},"height":{"kind":"literalScalar","value":4.5,"unit":"px"},"feather":{"kind":"parameterRef","parameterId":"soft"},"centerY":{"kind":"literalScalar","value":4,"unit":"px"},"centerX":{"kind":"literalScalar","value":-3,"unit":"px"}}},{"kind":"effect.motionBlur","id":"streak","version":1,"inputs":{"picture":{"kind":"nodeOutput","node":"cut","port":"value"},"length":{"kind":"nodeOutput","node":"grow","port":"value"},"angleDeg":{"kind":"literalScalar","value":-45,"unit":"deg"}}},{"kind":"text.basic","id":"title","version":1,"surfaceId":"dot","surface":{"kind":"nodeOutput","node":"own","port":"value"},"content":"Ça\n第二行 😀 é","fontIds":["sans","han"],"align":"center","overflow":"clip","inputs":{"y":{"kind":"literalScalar","value":1,"unit":"px"},"x":{"kind":"literalScalar","value":-0.5,"unit":"px"},"width":{"kind":"literalScalar","value":12,"unit":"px"},"lineHeight":{"kind":"literalScalar","value":1.2,"unit":"unitless"},"height":{"kind":"literalScalar","value":8,"unit":"px"},"fontSize":{"kind":"literalScalar","value":3,"unit":"px"},"fill":{"kind":"parameterRef","parameterId":"ink"}}},{"kind":"composite.ordered","id":"all","version":1,"surfaceId":"dot","surface":{"kind":"nodeOutput","node":"own","port":"value"},"items":[{"picture":{"kind":"nodeOutput","node":"streak","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}},{"picture":{"kind":"nodeOutput","node":"title","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}}]}],"outputs":[{"id":"pic","node":"all","port":"value","ty":{"kind":"picture","surfaceId":"dot"}}],"resources":[{"id":"sans","blobDigest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","kind":"fontFace","packing":"allowed","faceIndex":0,"variations":{"wght":650}},{"id":"han","blobDigest":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","kind":"fontFace","packing":"allowed","faceIndex":2}]}"#;
    let still = r#"{"schemaVersion":1,"surfaces":[{"id":"dot","width":{"kind":"literal","value":12},"height":{"kind":"literal","value":8}}],"nodes":[{"kind":"surface.input","id":"own","version":1,"surfaceId":"dot"},{"kind":"source.image","id":"tagged","version":1,"resourceId":"jpeg","colorInterpretation":"metadata"},{"kind":"source.image","id":"bare","version":1,"resourceId":"png","colorInterpretation":"srgb"},{"kind":"picture.shapeMask","id":"cut","version":1,"shape":"linear","invert":false,"inputs":{"picture":{"kind":"nodeOutput","node":"bare","port":"value"},"centerX":{"kind":"literalScalar","value":0,"unit":"px"},"centerY":{"kind":"literalScalar","value":100,"unit":"px"},"width":{"kind":"literalScalar","value":1,"unit":"px"},"height":{"kind":"literalScalar","value":1,"unit":"px"},"rotationDeg":{"kind":"literalScalar","value":90,"unit":"deg"},"feather":{"kind":"literalScalar","value":0,"unit":"px"},"roundness":{"kind":"literalScalar","value":1,"unit":"unitless"}}},{"kind":"effect.motionBlur","id":"streak","version":1,"inputs":{"picture":{"kind":"nodeOutput","node":"tagged","port":"value"},"length":{"kind":"literalScalar","value":2,"unit":"px"},"angleDeg":{"kind":"literalScalar","value":90,"unit":"deg"}}},{"kind":"text.basic","id":"none","version":1,"surfaceId":"dot","surface":{"kind":"nodeOutput","node":"own","port":"value"},"content":"","fontIds":["sans"],"align":"right","overflow":"error","inputs":{"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":1,"unit":"px"},"height":{"kind":"literalScalar","value":1,"unit":"px"},"fontSize":{"kind":"literalScalar","value":1,"unit":"px"},"lineHeight":{"kind":"literalScalar","value":1,"unit":"unitless"},"fill":{"kind":"literalColor","rgba":[0,0,0,0]}}},{"kind":"composite.ordered","id":"all","version":1,"surfaceId":"dot","surface":{"kind":"nodeOutput","node":"own","port":"value"},"items":[{"picture":{"kind":"nodeOutput","node":"cut","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}},{"picture":{"kind":"nodeOutput","node":"streak","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}},{"picture":{"kind":"nodeOutput","node":"none","port":"value"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}}]}],"outputs":[{"id":"pic","node":"all","port":"value","ty":{"kind":"picture","surfaceId":"dot"}}],"resources":[{"id":"sans","blobDigest":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","kind":"fontFace","packing":"allowed","faceIndex":0},{"id":"png","blobDigest":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd","kind":"blob","packing":"denied"},{"id":"jpeg","blobDigest":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee","kind":"blob","packing":"denied"}]}"#;
    assert_eq!(
        [golden(poster), golden(still)],
        [
            (
                1845,
                "935afe053b0a90948ae23f9d52d3aa747fd0990e2fe5665188dfe1e94c070dc1".to_owned()
            ),
            (
                1659,
                "793f9160c07e256540231c5dda3953fc6366f6331d25f00c643b669d4794f474".to_owned()
            )
        ]
    );
}
