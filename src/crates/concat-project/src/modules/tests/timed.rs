//! `compound.timedCall`@2 and `source.video`@3: the order their clock
//! records are checked in, their types, and every path a draft takes.

use super::repeat::*;
use super::*;
use serde_json::{Value, json};

const UNAVAILABLE: &str = "unsupportedCapability";
const LIMIT: &str = "resourceLimit";
const MAP: &str = "nodes.call.playbackMap";
const MAX: i128 = i128::MAX;

/// The bytes a record's digest is taken over, written from the table in
/// short-main-wide-time-v1.md §9.1 rather than from the crate's encoder.
pub(super) fn record_bytes(record: &Value) -> Vec<u8> {
    fn text(out: &mut Vec<u8>, value: &Value) {
        let value = value.as_str().expect("text");
        out.extend((value.len() as u64).to_le_bytes());
        out.extend(value.as_bytes());
    }
    fn wide(out: &mut Vec<u8>, value: &Value) {
        text(out, &value["num"]);
        text(out, &value["den"]);
    }
    let int = |value: &Value| (value.as_u64().expect("integer") as u32).to_le_bytes();
    let float = |value: &Value| value.as_f64().expect("number").to_le_bytes();
    let mut out = Vec::new();
    text(&mut out, &json!("module-time/record/v2"));
    out.extend(int(&record["recordVersion"]));
    text(&mut out, &record["tag"]);
    text(&mut out, &record["numericVersion"]);
    wide(&mut out, &record["contentSpan"]["start"]);
    wide(&mut out, &record["contentSpan"]["end"]);
    wide(&mut out, &record["duration"]);
    match record["tag"].as_str() {
        Some("rateRational") => wide(&mut out, &record["rate"]),
        Some("curveWideF64") => {
            text(&mut out, &record["interpolation"]);
            let points = record["points"].as_array().expect("points");
            out.extend((points.len() as u64).to_le_bytes());
            for point in points {
                out.extend(float(&point["at"]));
                out.extend(float(&point["speed"]));
                out.push(u8::from(!point["slope"].is_null()));
                if !point["slope"].is_null() {
                    out.extend(float(&point["slope"]));
                }
            }
        }
        Some("durationScale128") => {
            out.extend(int(&record["priorRef"]["recordVersion"]));
            text(&mut out, &record["priorRef"]["digest"]);
            wide(&mut out, &record["targetDuration"]);
        }
        _ => {}
    }
    out
}

pub(super) fn digest_of(record: &Value) -> String {
    sha256_hex(&record_bytes(record))
}

pub(super) fn wide(num: i128, den: i128) -> Value {
    json!({"num": num.to_string(), "den": den.to_string()})
}

/// `value` and the least a `Time128` can hold on top of it.
fn just_over(value: i128) -> (i128, i128) {
    let den = (MAX - 1) / value;
    (value * den + 1, den)
}

/// A record over content `[0, 8)`.
fn record(tag: &str, duration: Value, payload: Value) -> Value {
    let mut record = json!({"recordVersion": 2, "tag": tag, "numericVersion": "module-wide-map-v1",
        "contentSpan": {"start": wide(0, 1), "end": wide(8, 1)}, "duration": duration});
    let fields = record.as_object_mut().unwrap();
    fields.extend(payload.as_object().unwrap().clone());
    record
}

pub(super) fn rate(rate: Value, duration: Value) -> Value {
    record("rateRational", duration, json!({"rate": rate}))
}

fn curve(interpolation: &str, points: &[(f64, f64, Option<f64>)], duration: Value) -> Value {
    let point =
        |&(at, speed, slope): &_| json!({"at": at, "speed": speed, "slope": slope as Option<f64>});
    let points: Vec<Value> = points.iter().map(point).collect();
    let payload = json!({"interpolation": interpolation, "points": points});
    record("curveWideF64", duration, payload)
}

/// Speed 1 to 3 along a line; the mean is 2, so `[0, 8)` plays in 4.
pub(super) fn ramp() -> Value {
    curve("linear", &[(0.0, 1.0, None), (1.0, 3.0, None)], wide(4, 1))
}

/// Speed 1 to 3, flat at both ends; also 4 long.
pub(super) fn bend() -> Value {
    let points = [(0.0, 1.0, Some(0.0)), (1.0, 3.0, Some(0.0))];
    curve("hermite", &points, wide(4, 1))
}

/// `prior` played in `target` instead.
pub(super) fn scaled(prior: &Value, target: Value) -> Value {
    let mut made = record("durationScale128", target.clone(), json!({}));
    made["priorRef"] = json!({"recordVersion": 2, "digest": digest_of(prior)});
    made["targetDuration"] = target;
    made["contentSpan"] = prior["contentSpan"].clone();
    made
}

/// An envelope of `records`, the last of them its root.
pub(super) fn envelope(records: &[Value]) -> Value {
    let root = digest_of(records.last().expect("a root"));
    let table: serde_json::Map<String, Value> = records
        .iter()
        .map(|record| (digest_of(record), record.clone()))
        .collect();
    json!({"formatVersion": 2, "rootRef": {"recordVersion": 2, "digest": root},
        "legacyRecords": {}, "records128": table})
}

/// `links` records: a ramp under duration scales of 1, 2, ..
pub(super) fn long_chain(links: usize) -> Vec<Value> {
    let mut chain = vec![ramp()];
    for target in 1..links {
        chain.push(scaled(&chain[target - 1], wide(target as i128, 1)));
    }
    chain
}

/// A Tile `wide` by 100, which also hands out that width and a surface.
pub(super) fn card() -> Value {
    json!({"schemaVersion": 1, "parameters": [scalar("wide", "px", true, [1.0, 400.0], 100.0)],
        "surfaces": [with!(surface("tile", 100.0, 100.0), {"width" => json!({"kind": "parameter", "parameterId": "wide"})})],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "tile"}),
            node!("parameter.ref", "size", {"parameterId": "wide"}),
            node!("shape.rectangle", "rect", {"surfaceId": "tile", "inputs": {
                "surface": out("surf"), "x": px(0.0), "y": px(0.0), "width": par("wide"), "height": px(100.0),
                "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}})],
        "outputs": [output("pic", "rect", json!({"kind": "picture", "surfaceId": "tile"})),
            output("size", "size", json!({"kind": "scalar", "unit": "px"})),
            output("canvas", "surf", json!({"kind": "surfaceRef", "surfaceId": "tile"}))]})
}

pub(super) fn timed(id: &str, digest: &str, map: Value) -> Value {
    json!({"kind": "compound.timedCall", "id": id, "version": 2, "definitionDigest": digest, "outputPort": "pic",
        "callerStart": wide(0, 1), "playbackMap": map, "bindings": {}})
}

/// Content `[0, 8)` of the resource `clip` at double speed, so 4 long.
pub(super) fn video(id: &str) -> Value {
    json!({"kind": "source.video", "id": id, "version": 3, "resourceId": "clip", "streamIndex": 1,
        "sourceSpan": {"start": wide(0, 1), "end": wide(8, 1)}, "moduleStart": wide(0, 1),
        "leafTiming": {"tag": "rateRational", "rate": wide(2, 1)}, "colorInterpretation": "metadata"})
}

/// An M1 composite of `pictures` in order.
pub(super) fn layers(surface_id: &str, surface: &str, pictures: &[&str]) -> Value {
    let place = json!({"positionX": 0, "positionY": 0, "pivotX": 0, "pivotY": 0, "scale": 1, "rotationDeg": 0});
    let items: Vec<Value> = pictures
        .iter()
        .map(|picture| json!({"picture": out(picture), "placement": place}))
        .collect();
    json!({"kind": "composite.ordered", "id": "comp", "version": 1, "surfaceId": surface_id,
        "surface": out(surface), "items": items})
}

pub(super) fn clip() -> Value {
    json!({"id": "clip", "blobDigest": sha256_hex(b"clip"), "kind": "blob", "packing": "allowed"})
}

/// One timed call of the card and one video, composited on a stage.
pub(super) fn film() -> Value {
    json!({"schemaVersion": 1, "surfaces": [surface("stage", 240.0, 100.0)], "resources": [clip()],
        "nodes": [
            node!("surface.input", "ssurf", {"surfaceId": "stage"}),
            timed("call", &parsed_digest(&card()), envelope(&[ramp()])),
            video("shot"),
            layers("stage", "ssurf", &["call", "shot"])],
        "outputs": [output("pic", "comp", json!({"kind": "picture", "surfaceId": "stage"}))]})
}

fn parsed_digest(def: &Value) -> String {
    parsed(def).digest()
}

/// How a film whose call carries `map` is met.
fn met(map: Value) -> (&'static str, String) {
    drafted(&with!(film(), {MAP => map}), &closure(&[&card()]))
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn an_envelope_of_another_shape_or_age_is_refused() {
    let root = digest_of(&ramp());
    let at = |field: &str| format!("{MAP}.{field}");
    let in_record = |field: &str| format!("{MAP}.records128.{root}.{field}");
    let (version, reference, legacy) = (at("formatVersion"), at("rootRef"), at("legacyRecords"));
    let gone = |field: &str| format!("-{field}");
    let digest = |digest: String| json!({"recordVersion": 2, "digest": digest});
    let old = json!({"recordVersion": 1, "digest": "a".repeat(64)});
    refuses(
        &film(),
        &[&card()],
        cases! {
            // 1: an object with an integer version, and only then the rest.
            MAP => json!([]); SHAPE "node call";
            MAP => Value::Null; SHAPE "node call";
            &gone(&version) => Value::Null; SHAPE "node call" "formatVersion";
            &version => json!("2"); SHAPE "node call" "formatVersion";
            &version => json!(2.5); SHAPE "node call" "formatVersion";
            MAP => json!({"formatVersion": 1}); UNAVAILABLE "node call" "pure-time-v1";
            MAP => json!({"formatVersion": 0}); UNSUPPORTED "node call" "0";
            MAP => json!({"formatVersion": -1}); SHAPE "node call" "formatVersion";
            &version => json!(3); UNSUPPORTED "node call" "3";
            &version => json!(u64::MAX); UNSUPPORTED "node call" "18446744073709551615";
            // 2: the four fields, the references and each record's own.
            &gone(&reference) => Value::Null; SHAPE "node call" "rootRef";
            &gone(&legacy) => Value::Null; SHAPE "node call" "legacyRecords";
            &gone(&at("records128")) => Value::Null; SHAPE "node call" "records128";
            &at("extra") => json!(1); SHAPE "node call" "extra";
            &legacy => json!([]); SHAPE "node call";
            &at("records128") => json!([]); SHAPE "node call";
            &at("rootRef.recordVersion") => json!(0); SHAPE "node call" "rootRef";
            &at("rootRef.recordVersion") => json!(3); SHAPE "node call" "rootRef";
            &at("rootRef.extra") => json!(3); SHAPE "node call" "extra";
            &reference => digest(root.to_uppercase()); SHAPE "node call" "rootRef";
            &reference => digest(root[1..].to_owned()); SHAPE "node call" "rootRef";
            &in_record("recordVersion") => json!(1); SHAPE "node call" "record " "recordVersion";
            &in_record("numericVersion") => json!("module-wide-map-v2"); SHAPE "node call" "record " "numericVersion";
            &in_record("tag") => json!("linkedTransport"); SHAPE "node call" "record ";
            &in_record("tag") => json!("rateRational"); SHAPE "node call" "record ";
            &in_record("extra") => json!(1); SHAPE "node call" "record " "extra";
            &in_record("interpolation") => json!("cubic"); SHAPE "node call" "record ";
            &gone(&in_record("points")) => Value::Null; SHAPE "node call" "record " "points";
            &gone(&in_record("duration")) => Value::Null; SHAPE "node call" "record " "duration";
            &in_record("duration") => json!({"num": "8", "den": "2"}); SHAPE "node call" "record ";
            // One more point, without the field that may be null.
            &in_record("points") => json!({"at": 1, "speed": 3}); SHAPE "node call" "record " "slope";
            // 4 and 5: the historical table and references into it.
            &legacy => json!({&root: {}}); SHAPE "node call" "both";
            &legacy => json!({"old": {"priorDigest": root}}); SHAPE "node call" "legacy";
            &legacy => json!({"old": {"beforeMain": {"mapDigest": root}}}); SHAPE "node call" "legacy";
            &legacy => json!({"old": {"priorDigest": "a".repeat(64)}}); UNAVAILABLE "node call" "pure-time-v1";
            &reference => old; UNAVAILABLE "node call" "pure-time-v1";
        },
    );
    for (field, value) in [("recordVersion", json!(3)), ("extra", json!(1))] {
        let (_, message) = drafted(
            &with!(film(), {&in_record(field) => value}),
            &closure(&[&card()]),
        );
        assert!(message.contains(&root), "{field}: {message}");
    }
}

/// A record 1.6 will read; nothing in it is checked before then.
fn linked() -> Value {
    record("linkedTransportV2", wide(4, 1), json!({"anything": [1]}))
}

/// Two scales that name each other. No digest can close such a loop, so
/// the keys are made up.
fn looped() -> Value {
    let (a, b) = ("a".repeat(64), "b".repeat(64));
    let link =
        |prior: &str| with!(scaled(&ramp(), wide(4, 1)), {"priorRef.digest" => json!(prior)});
    json!({"formatVersion": 2, "rootRef": {"recordVersion": 2, "digest": a}, "legacyRecords": {},
        "records128": {&a: link(&b), &b: link(&a)}})
}

/// `map` with its root moved to the key `to`.
fn rekeyed(map: &Value, to: &str) -> Value {
    let mut map = map.clone();
    let root = map["rootRef"]["digest"].as_str().unwrap().to_owned();
    let moved = map["records128"].as_object_mut().unwrap().remove(&root);
    map["records128"][to] = moved.expect("root");
    map["rootRef"]["digest"] = json!(to);
    map
}

// spectra-scenario: composition-evaluation / Converted main windows and forged transport
#[test]
fn records_must_close_and_rebuild_exactly() {
    let root = digest_of(&ramp());
    let one_off = format!(
        "{}{}",
        &root[..63],
        if root.ends_with('0') { '1' } else { '0' }
    );
    let mut stray = envelope(&[bend(), ramp()]);
    let missing = envelope(&[scaled(&ramp(), wide(5, 7))]);
    let (over_16, over_4) = (just_over(16), just_over(4));
    let half = |(num, den): (i128, i128)| wide(8 * den, num);
    let from = |start: Value, end: Value, duration: Value| with!(rate(wide(2, 1), duration), {"contentSpan" => json!({"start": start, "end": end})});
    let line =
        |points: &[(f64, f64, Option<f64>)]| envelope(&[curve("linear", points, wide(4, 1))]);
    let smooth =
        |points: &[(f64, f64, Option<f64>)]| envelope(&[curve("hermite", points, wide(4, 1))]);
    let onto = |target: Value| envelope(&[ramp(), scaled(&ramp(), target)]);
    let other_span = with!(scaled(&ramp(), wide(5, 7)), {"contentSpan.end" => wide(9, 1)});
    let off = |record: Value, duration: Value| with!(record, {"duration" => duration});
    let longer = || wide(over_4.0, over_4.1);
    let wrong: Vec<String> = [
        // 7: every key is its record's digest, and the root reaches them all.
        (
            rekeyed(&envelope(&[ramp()]), &one_off),
            SHAPE,
            one_off.as_str(),
        ),
        (looped(), SHAPE, "does not hash"),
        (missing, SHAPE, root.as_str()),
        (std::mem::take(&mut stray), SHAPE, &digest_of(&bend())),
        // 8: the maps themselves.
        (
            envelope(&[rate(wide(over_16.0, over_16.1), half(over_16))]),
            VALUE,
            "rate",
        ),
        (
            envelope(&[rate(wide(over_16.1, over_16.0), wide(128, 1))]),
            VALUE,
            "rate",
        ),
        (
            envelope(&[from(wide(-1, 1), wide(8, 1), wide(9, 2))]),
            VALUE,
            "start",
        ),
        (
            envelope(&[from(wide(8, 1), wide(8, 1), wide(0, 1))]),
            VALUE,
            "length",
        ),
        (
            envelope(&[from(wide(8, 1), wide(6, 1), wide(-1, 1))]),
            VALUE,
            "length",
        ),
        (
            envelope(&[from(wide(0, 1), wide(MAX, 1), wide(MAX, 2))]),
            "accepted",
            "",
        ),
        (
            envelope(&[with!(from(wide(0, 1), wide(MAX, 1), wide(1, 1)), {"rate" => wide(1, 2)})]),
            VALUE,
            "overflow",
        ),
        (
            envelope(&[off(rate(wide(2, 1), wide(4, 1)), longer())]),
            VALUE,
            "duration",
        ),
        (envelope(&[off(ramp(), longer())]), VALUE, "duration"),
        (
            envelope(&[ramp(), off(scaled(&ramp(), wide(4, 1)), longer())]),
            VALUE,
            "duration",
        ),
        (
            line(&[(0.0, 1.0, None), (0.5, 3.0, None)]),
            VALUE,
            "endpoints",
        ),
        (
            line(&[(0.0, 1.0, None), (0.0, 2.0, None), (1.0, 3.0, None)]),
            VALUE,
            "increasing",
        ),
        (line(&[(0.0, 2.0, None)]), VALUE, "two"),
        (
            line(&[(0.0, 1.0, None), (1.0, 16.5, None)]),
            VALUE,
            "[1/16, 16]",
        ),
        (
            line(&[(0.0, 1.0, Some(0.0)), (1.0, 3.0, Some(0.0))]),
            VALUE,
            "slope",
        ),
        (
            smooth(&[(0.0, 1.0, Some(0.0)), (1.0, 3.0, None)]),
            VALUE,
            "slope",
        ),
        (
            smooth(&[(0.0, 1.0, Some(40.0)), (1.0, 3.0, Some(40.0))]),
            VALUE,
            "normalization",
        ),
        (onto(wide(0, 1)), VALUE, "positive"),
        (onto(wide(-5, 7)), VALUE, "positive"),
        (envelope(&[ramp(), other_span]), VALUE, "prior"),
        // And the nearest neighbours of those that are fine.
        (envelope(&[rate(wide(16, 1), wide(1, 2))]), "accepted", ""),
        (envelope(&[rate(wide(1, 16), wide(128, 1))]), "accepted", ""),
        (
            envelope(&[from(wide(6, 1), wide(8, 1), wide(1, 1))]),
            "accepted",
            "",
        ),
        (line(&[(0.0, 1.0, None), (1.0, 3.0, None)]), "accepted", ""),
        (
            smooth(&[(0.0, 1.0, Some(0.0)), (1.0, 3.0, Some(0.0))]),
            "accepted",
            "",
        ),
        (onto(longer()), "accepted", ""),
        (onto(wide(5, 7)), "accepted", ""),
    ]
    .into_iter()
    .filter_map(|(map, code, named)| {
        let root = map["rootRef"]["digest"].as_str().unwrap().to_owned();
        let (got, message) = met(map);
        let located = ["node call", "record ", named]
            .iter()
            .all(|part| message.contains(part));
        // A fault of the maps is the root's here, except in a chain's base.
        let named_record = code != VALUE || message.contains(&root);
        let fine = got == code && (code == "accepted" || (located && named_record));
        (!fine).then(|| format!("wants {code} {named}: {got}: {message}"))
    })
    .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn the_earlier_of_two_envelope_faults_is_the_one_reported() {
    let good = || envelope(&[ramp()]);
    let root = digest_of(&ramp());
    let old_root = |mut map: Value| {
        map["rootRef"]["recordVersion"] = json!(1);
        map
    };
    let also = |mut map: Value, record: Value| {
        let digest = digest_of(&record);
        map["records128"][digest] = record;
        map
    };
    let unknown = with!(ramp(), {"tag" => json!("warp")});
    let long = with!(ramp(), {"duration" => wide(5, 1)});
    let mut both = envelope(&long_chain(65));
    let any = both["records128"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .cloned()
        .unwrap();
    both["legacyRecords"][any] = json!({});
    let wrong_key = rekeyed(&envelope(std::slice::from_ref(&long)), &"c".repeat(64));
    let steps = [
        (
            "1 before 2",
            json!({"formatVersion": 1, "rootRef": 7}),
            UNAVAILABLE,
            "formatVersion",
        ),
        (
            "1 before 2",
            json!({"formatVersion": 9, "extra": 7}),
            UNSUPPORTED,
            "9",
        ),
        (
            "2 before 3",
            also(envelope(&long_chain(65)), unknown.clone()),
            SHAPE,
            "warp",
        ),
        ("2 before 5", also(old_root(good()), unknown), SHAPE, "warp"),
        ("3 before 4", both, LIMIT, "clockRecords"),
        (
            "4 before 5",
            old_root(with!(good(), {"legacyRecords" => json!({&root: {}})})),
            SHAPE,
            "both",
        ),
        (
            "5 before 6",
            old_root(also(good(), linked())),
            UNAVAILABLE,
            "pure-time-v1",
        ),
        (
            "6 before 7",
            also(rekeyed(&good(), &"c".repeat(64)), linked()),
            UNAVAILABLE,
            "linkedTransportV2",
        ),
        ("7 before 8", wrong_key, SHAPE, "does not hash"),
        // Each later fault on its own.
        (
            "2",
            also(good(), with!(ramp(), {"tag" => json!("warp")})),
            SHAPE,
            "warp",
        ),
        ("3", envelope(&long_chain(65)), LIMIT, "clockRecords"),
        (
            "4",
            with!(good(), {"legacyRecords" => json!({&root: {}})}),
            SHAPE,
            "both",
        ),
        ("5", old_root(good()), UNAVAILABLE, "pure-time-v1"),
        (
            "6",
            also(good(), linked()),
            UNAVAILABLE,
            "linkedTransportV2",
        ),
        (
            "7",
            rekeyed(&good(), &"c".repeat(64)),
            SHAPE,
            "does not hash",
        ),
        ("8", envelope(&[long]), VALUE, "duration"),
    ];
    let wrong: Vec<String> = steps
        .into_iter()
        .filter_map(|(step, map, code, named)| {
            let (got, message) = met(map);
            (got != code || !message.contains(named)).then(|| format!("{step}: {got}: {message}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A flat curve of `count` points whose binary64 mean is exactly 1.
pub(super) fn flat(count: usize) -> Value {
    let at = |index: usize| match index + 1 == count {
        true => 1.0,
        false => index as f64 / 256.0,
    };
    let points: Vec<_> = (0..count).map(|index| (at(index), 1.0, None)).collect();
    curve("linear", &points, wide(8, 1))
}

/// The `leafTiming` a curve record describes.
pub(super) fn leaf(record: &Value) -> Value {
    json!({"tag": record["tag"], "interpolation": record["interpolation"], "points": record["points"]})
}

#[test]
fn records_and_curve_points_are_limited() {
    let below = closure(&[&card()]);
    let leaf = |count| {
        drafted(
            &with!(film(), {"nodes.shot.leafTiming" => leaf(&flat(count))}),
            &below,
        )
    };
    let limit = |what: &str| (LIMIT, format!("resource limit exceeded: {what}"));
    let fine = || ("accepted", String::new());
    assert_eq!(
        [
            met(envelope(&long_chain(64))),
            met(envelope(&long_chain(65)))
        ],
        [fine(), limit("clockRecords")]
    );
    assert_eq!(
        [met(envelope(&[flat(256)])), met(envelope(&[flat(257)]))],
        [fine(), limit("curvePoints")]
    );
    assert_eq!([leaf(256), leaf(257)], [fine(), limit("curvePoints")]);
}

#[test]
fn a_native_picture_has_no_declared_surface() {
    let at = |field: &str| format!("nodes.shot.{field}");
    let (span, start, leaf_timing) = (at("sourceSpan"), at("moduleStart"), at("leafTiming"));
    let between = |start: Value, end: Value| json!({"start": start, "end": end});
    let list = node!("composite.list", "list", {"surfaceId": "stage", "surface": out("shot"), "items": out("shot")});
    let rect = with!(body()["nodes"][1].clone(), {"surfaceId" => json!("stage"), "inputs.surface" => out("shot")});
    let bound = node!("compound.call", "plain", {"definitionDigest": parsed(&card()).digest(), "bindings": {"wide": out("shot")}});
    let stretched = |to: f64| {
        leaf(&curve(
            "hermite",
            &[(0.0, 1.0, Some(to)), (1.0, 3.0, Some(to))],
            wide(4, 1),
        ))
    };
    let film = with!(film(), {"nodes" => place("put", out("shot"), out("ssurf"), px(0.0))});
    refuses(
        &film,
        &[&card()],
        cases! {
            "outputs.pic.node" => json!("shot"); TYPE "output pic" "node shot";
            // The same name on both sides is still not the same surface.
            "surfaces" => surface("shot", 240.0, 100.0), "outputs.pic.node" => json!("shot"),
                "outputs.pic.ty.surfaceId" => json!("shot"); TYPE "output pic" "node shot";
            "outputs.pic.node" => json!("shot"), "outputs.pic.ty" => json!({"kind": "surfaceRef", "surfaceId": "stage"}); TYPE "node shot";
            "nodes.comp.surface" => out("shot"); TYPE "node comp";
            "nodes.put.inputs.target" => out("shot"); TYPE "node put" "target";
            "nodes" => list; TYPE "node list" "surface";
            "nodes" => rect; TYPE "node rect" "surface";
            "nodes" => bound; TYPE "wide";
            "nodes.call.bindings.wide" => out("shot"); TYPE "node call" "wide";
            "nodes.comp.surface" => port("shot", "frame"); DANGLING "frame";
            &at("resourceId") => json!("nope"); DANGLING "node shot" "nope";
            "resources.clip.kind" => json!("fontFace"), "resources.clip.faceIndex" => json!(0); TYPE "node shot" "clip";
            &span => between(wide(-1, 1), wide(8, 1)); VALUE "node shot" "sourceSpan";
            &span => between(wide(8, 1), wide(8, 1)); VALUE "node shot" "sourceSpan";
            &span => between(wide(8, 1), wide(2, 1)); VALUE "node shot" "sourceSpan";
            // The rate is in range, but 2 (2^127 - 1) seconds are not.
            &span => between(wide(0, 1), wide(MAX, 1)), &leaf_timing => json!({"tag": "rateRational", "rate": wide(1, 2)}); VALUE "node shot";
            &start => wide(-1, 1); VALUE "node shot" "moduleStart";
            &start => wide(MAX - 3, 1); VALUE "node shot" "moduleStart";
            &leaf_timing => json!({"tag": "rateRational", "rate": wide(17, 1)}); VALUE "node shot" "rate";
            &leaf_timing => stretched(40.0); VALUE "node shot" "normalization";
            &leaf_timing => json!({"tag": "durationScale128", "targetDuration": wide(1, 1)}); SHAPE "node shot";
            &leaf_timing => json!({"tag": "rateRational", "rate": wide(2, 1), "duration": wide(4, 1)}); SHAPE "node shot" "duration";
            &at("colorInterpretation") => json!("bt601"); SHAPE "node shot";
            &at("streamIndex") => json!(-1); SHAPE "node shot";
            &at("streamIndex") => Value::Null; SHAPE "node shot";
            &at("streamId") => json!(0); SHAPE "node shot" "streamId";
            &format!("-{start}") => Value::Null; SHAPE "node shot" "moduleStart";
        },
    );
    for (path, value) in [
        (&start, wide(MAX - 4, 1)),
        (&span, between(wide(3, 1), wide(MAX, 1))),
        (&leaf_timing, stretched(0.0)),
        (&at("colorInterpretation"), json!("bt709Limited")),
        (&at("streamIndex"), json!(u32::MAX)),
    ] {
        let fine = with!(film.clone(), {path => value});
        assert_eq!(
            drafted(&fine, &closure(&[&card()])),
            ("accepted", String::new()),
            "{path}"
        );
    }
}

// spectra-scenario: creation-modules / Missing or misused surface binding
// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn a_timed_call_binds_as_a_repeat_does_and_returns_only_a_picture() {
    let (start, exit) = ("nodes.call.callerStart", "nodes.call.outputPort");
    let wide_param = "nodes.call.bindings.wide";
    let literal =
        |value: f64, unit: &str| node!("literal.scalar", "lit", {"value": value, "unit": unit});
    let needs_surface =
        json!({"id": "onto", "ty": {"kind": "surfaceRef"}, "default": {"kind": "unbound"}});
    let borrowed = with!(card(), {"parameters" => needs_surface});
    let to_borrowed = || json!(parsed(&borrowed).digest());
    let digest = "nodes.call.definitionDigest";
    let base = with!(film(), {"nodes" => node!("literal.color", "paint", {"rgba": [0, 1, 0, 1]})});
    refuses(
        &base,
        &[&card(), &borrowed],
        cases! {
            digest => to_borrowed(); TYPE "node call" "onto";
            digest => to_borrowed(), "nodes.call.bindings.onto" => out("ssurf"); TYPE "node call" "onto";
            exit => json!("size"); TYPE "node call" "size";
            exit => json!("canvas"); TYPE "node call" "canvas";
            exit => json!("nope"); DANGLING "node call" "nope";
            "nodes.comp.surface" => port("call", "pic"); DANGLING "pic";
            "nodes.call.bindings.nope" => px(1.0); DANGLING "node call" "nope";
            wide_param => px(401.0); VALUE "node call" "wide";
            "nodes" => literal(1.5, "px"), wide_param => out("lit"); TYPE "node call" "wide";
            "nodes" => literal(401.0, "px"), wide_param => out("lit"); TYPE "node call" "wide";
            wide_param => out("paint"); TYPE "node call" "wide";
            start => wide(MAX - 3, 1); VALUE "node call" "callerStart";
            "nodes.call.count" => num(1.0); SHAPE "node call" "count";
            "-nodes.call.bindings" => Value::Null; SHAPE "node call" "bindings";
        },
    );
    let below = closure(&[&card()]);
    for start_at in [wide(MAX - 4, 1), wide(-MAX, 1), wide(-1, 3)] {
        let fine = with!(base.clone(), {start => start_at, "nodes" => literal(40.0, "px"), wide_param => out("lit")});
        assert_eq!(drafted(&fine, &below), ("accepted", String::new()));
    }
}

/// How each way in refuses `def`, a [`film`] whose node `held` is at fault.
fn everywhere(def: &Value, held: &Value) -> Vec<(&'static str, ModuleError)> {
    let refused = |(path, met): (_, Result<(), _>)| (path, met.expect_err(path));
    ways_in(def, held).into_iter().map(refused).collect()
}

/// How each way in meets `def`, a [`film`] whose node `held` is at fault: as
/// text, decoded as the API does it, as an edit and out of a package.
fn ways_in(def: &Value, held: &Value) -> Vec<(&'static str, Result<(), ModuleError>)> {
    let limits = Limits::default();
    let below = closure(&[&card()]);
    let undecoded = |e: serde_json::Error| ModuleError::InvalidDefinition(e.to_string());
    let decoded = serde_json::from_value::<Definition>(def.clone()).map_err(undecoded);
    let mut ws = Workspace::new("ws-every", 1, limits.clone());
    ws.resources_mut()
        .ingest(serde_json::from_value(clip()).unwrap(), b"clip", &limits)
        .unwrap();
    let place = film()["nodes"][3]["items"][0]["placement"].clone();
    let item = json!({"picture": out("call"), "placement": place});
    let draft = with!(film(), {"nodes.comp.items" => item});
    let draft = ws.create_draft(&owner(), &parsed(&draft), &below).unwrap();
    // A good draft gets as far as the rights nobody has granted here.
    let unready = ws.validate_draft(&owner(), &draft, &below).unwrap_err();
    assert_eq!(unready.code(), "scopeViolation");
    let added = with!(json!({"AddNode": held}), {"AddNode.id" => json!("late")});
    let op = serde_json::from_value::<EditOp>(added).map_err(undecoded);
    // No draft can hold it, so publication is shown a forced one.
    let forced = decoded.clone();
    let forced = forced.and_then(|def| ws.insert_snapshot(owner(), def));
    let digest = decoded.as_ref().map(Definition::digest).ok();
    let digest = digest.unwrap_or("d".repeat(64));
    let evidence = ValidationEvidence {
        definition_digest: digest.clone(),
        registry_fingerprint: registry_fingerprint(),
        closure_fingerprint: String::new(),
        resource_fingerprint: String::new(),
    };
    let to = target("team", "every", vec![owner()]);
    let caller = json!({"schemaVersion": 1, "nodes": [
        node!("compound.call", "outer", {"definitionDigest": digest, "bindings": {}})]});
    let packed = |root: &Value, closure: &[&Value]| {
        let bytes = concat!("63", "6c", "69", "70");
        let resource = json!({"descriptor": clip(), "bytesHex": bytes});
        let package = json!({"schemaVersion": 1, "requiredFeatures": [], "definition": root,
            "closure": closure, "resources": [resource]});
        parse_package(&package.to_string(), &limits).map(drop)
    };
    // The same package is fine with a film that is.
    assert_eq!(packed(&film(), &[&card()]), Ok(()));
    let validate = |def: &Definition, below: &BTreeMap<String, Definition>| {
        validate_definition(def, below, &limits).map(drop)
    };
    let found = [
        (
            "parse",
            parse_definition(&def.to_string(), &limits).map(drop),
        ),
        (
            "add",
            op.and_then(|op| ws.transform(&owner(), &draft, vec![op], &below))
                .map(drop),
        ),
        (
            "create",
            decoded
                .clone()
                .and_then(|def| ws.create_draft(&owner(), &def, &below))
                .map(drop),
        ),
        (
            "validate",
            decoded.clone().and_then(|def| validate(&def, &below)),
        ),
        (
            "validate draft",
            forced
                .clone()
                .and_then(|made| ws.validate_draft(&owner(), &made, &below))
                .map(drop),
        ),
        (
            "publish",
            forced
                .clone()
                .and_then(|made| ws.publish(&owner(), &made, &evidence, &to, "op", None, &below))
                .map(drop),
        ),
        (
            "child",
            decoded.clone().and_then(|def| {
                let mut below = below.clone();
                below.insert(def.digest(), def);
                validate(&parsed(&caller), &below)
            }),
        ),
        (
            "build",
            decoded
                .clone()
                .and_then(|def| build_package(&def, &below, &BTreeMap::new(), &limits))
                .map(drop),
        ),
        ("reopen", packed(def, &[&card()])),
        ("reopen closure", packed(&caller, &[&card(), def])),
        (
            "prepare",
            decoded.and_then(|def| {
                crate::visual_runtime::resolve_ir(&def, &below, &limits)
                    .map(drop)
                    .map_err(|e| match e {
                        crate::visual_runtime::VisualError::Module(e) => e,
                        other => panic!("{other}"),
                    })
            }),
        ),
    ];
    let left = (ws.draft_count(), ws.published_count());
    assert_eq!(left, (1 + usize::from(forced.is_ok()), 0));
    found.into()
}

/// The ways in that do not refuse `node`, a member of `def`, with `code`
/// and a message that names it and `why`.
fn astray(def: &Value, node: &str, code: &str, why: &str) -> Vec<String> {
    let nodes = def["nodes"].as_array().unwrap();
    let held = nodes.iter().find(|held| held["id"] == node).unwrap();
    let mut wrong = Vec::new();
    for (path, refused) in everywhere(def, held) {
        let id = format!("node {}", if path == "add" { "late" } else { node });
        let message = refused.to_string();
        if refused.code() != code || !message.contains(&id) || !message.contains(why) {
            wrong.push(format!("{path}: {held}: {}: {message}", refused.code()));
        }
    }
    wrong
}

// spectra-scenario: composition-evaluation / Old graph is not silently retimed
#[test]
fn an_older_timed_node_is_refused_the_same_way_everywhere() {
    let mut wrong = Vec::new();
    for (node, version, code) in [
        ("call", 1, UNAVAILABLE),
        ("shot", 1, UNAVAILABLE),
        ("shot", 2, UNAVAILABLE),
        ("call", 0, UNSUPPORTED),
        ("call", 3, UNSUPPORTED),
        ("shot", 4, UNSUPPORTED),
    ] {
        let whole = with!(film(), {&format!("nodes.{node}.version") => json!(version)});
        let at = |held: &Value| held["id"] == node;
        let index = whole["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .position(at)
            .unwrap();
        let bare = json!({"kind": whole["nodes"][index]["kind"], "id": node, "version": version});
        let junk = with!(bare.clone(), {"playbackMap" => json!(7), "sourceSpan" => json!("x"), "other" => json!([])});
        for held in [whole["nodes"][index].clone(), bare, junk] {
            let mut def = whole.clone();
            def["nodes"][index] = held;
            wrong.extend(astray(&def, node, code, &version.to_string()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn a_format_version_is_malformed_or_unsupported_the_same_way_everywhere() {
    let version = |value: Value| with!(film(), {&format!("{MAP}.formatVersion") => value});
    let mut wrong = Vec::new();
    for value in [
        json!(-1),
        json!(i64::MIN),
        json!(-0.5),
        json!(2.0),
        json!(2.5),
        json!(2f64.powi(64)),
    ] {
        wrong.extend(astray(&version(value), "call", SHAPE, "formatVersion"));
    }
    for value in [0, 3, u64::MAX] {
        let why = format!("formatVersion {value}");
        wrong.extend(astray(&version(json!(value)), "call", UNSUPPORTED, &why));
    }
    wrong.extend(astray(
        &version(json!(1)),
        "call",
        UNAVAILABLE,
        "pure-time-v1",
    ));
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Written out as integers, which no JSON value here can hold.
    let text = film().to_string();
    for beyond in ["18446744073709551616", "-9223372036854775809"] {
        let text = text.replace(
            "\"formatVersion\":2",
            &format!("\"formatVersion\":{beyond}"),
        );
        let refused = parse_definition(&text, &Limits::default()).unwrap_err();
        assert_eq!(refused.code(), SHAPE, "{refused}");
    }
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn an_older_record_is_refused_the_same_way_everywhere() {
    let old = json!({"recordVersion": 1, "digest": "a".repeat(64)});
    let root = digest_of(&ramp());
    let at = |field: &str| format!("{MAP}.{field}");
    let older = with!(scaled(&ramp(), wide(5, 7)), {"priorRef.recordVersion" => json!(1)});
    let mut wrong = Vec::new();
    for (map, code, why) in [
        (
            with!(film(), {&at("rootRef") => old}),
            UNAVAILABLE,
            "pure-time-v1",
        ),
        (
            with!(film(), {&at("legacyRecords") => json!({"b": {}})}),
            UNAVAILABLE,
            "pure-time-v1",
        ),
        (
            with!(film(), {MAP => envelope(&[ramp()]), &at("legacyRecords") => json!({&root: {}})}),
            SHAPE,
            "both",
        ),
        (
            with!(film(), {MAP => envelope(&[ramp()]),
                &at("legacyRecords") => json!({"old": {"priorDigest": root}})}),
            SHAPE,
            "a legacy record refers to",
        ),
        (
            with!(film(), {MAP => envelope(&[ramp(), older])}),
            UNAVAILABLE,
            "pure-time-v1",
        ),
    ] {
        let nodes = map["nodes"].as_array().unwrap();
        let held = nodes.iter().find(|held| held["id"] == "call").unwrap();
        for (path, met) in ways_in(&map, held) {
            let id = if path == "add" {
                "node late"
            } else {
                "node call"
            };
            let fine = match &met {
                // Text alone is read for its shape: no record is followed.
                Ok(()) => path == "parse",
                Err(e) => {
                    let message = e.to_string();
                    e.code() == code && message.contains(id) && message.contains(why)
                }
            };
            if !fine {
                wrong.push(format!("{path}: {why}: {met:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn a_prior_of_another_version_is_refused_whatever_the_root_is() {
    // Keyed by its own digest, so the version is all that is wrong with it.
    let over = |version: u32| {
        let link = scaled(&ramp(), wide(5, 7));
        envelope(&[
            ramp(),
            with!(link, {"priorRef.recordVersion" => json!(version)}),
        ])
    };
    assert_eq!(met(over(2)), ("accepted", String::new()));
    for (version, code, why) in [
        (1, UNAVAILABLE, "pure-time-v1"),
        (3, SHAPE, "priorRef: recordVersion"),
    ] {
        let map = over(version);
        assert_eq!(map["rootRef"]["recordVersion"], 2);
        let (got, message) = met(map);
        assert!(
            got == code && message.contains(why),
            "{version}: {got}: {message}"
        );
    }
}

// spectra-scenario: composition-evaluation / Historical record without its evaluator
#[test]
fn both_tables_count_towards_the_record_limit() {
    let with_old = |new: usize, old: usize| {
        let old: serde_json::Map<String, Value> =
            (0..old).map(|at| (format!("old{at}"), json!({}))).collect();
        met(with!(envelope(&long_chain(new)), {"legacyRecords" => Value::Object(old)}))
    };
    let limit = (LIMIT, "resource limit exceeded: clockRecords".to_owned());
    for (new, old) in [(40, 25), (1, 64), (64, 1)] {
        assert_eq!(with_old(new, old), limit, "{new} and {old}");
    }
    // One fewer, and what is wrong is that there are old ones at all.
    for (new, old) in [(40, 24), (1, 63), (63, 1)] {
        assert_eq!(with_old(new, old).0, UNAVAILABLE, "{new} and {old}");
    }
}

#[test]
fn a_refusal_stays_short_whatever_it_quotes() {
    let root = digest_of(&ramp());
    let record = format!("record {root}");
    let in_record = |field: &str| format!("{MAP}.records128.{root}.{field}");
    let (call, shot) = ("node call", "node shot");
    for long in ["9".repeat(1 << 20), "\u{8a9e}".repeat(350_000)] {
        let text = || json!(long);
        // Within the size limit, so that these get past decoding.
        let name: String = long.chars().take(100_000).collect();
        let named = || json!(name);
        let cases = [
            (MAP.to_owned(), text(), vec![call]),
            (format!("{MAP}.{long}"), json!(1), vec![call, "expected"]),
            (format!("{MAP}.rootRef"), text(), vec![call]),
            (
                format!("{MAP}.rootRef.{long}"),
                json!(1),
                vec![call, "expected"],
            ),
            (format!("{MAP}.records128.{long}"), json!(1), vec![call]),
            (in_record(&long), json!(1), vec![call, &record]),
            (in_record("tag"), text(), vec![call, &record, "expected"]),
            (
                in_record("interpolation"),
                text(),
                vec![call, &record, "expected"],
            ),
            (in_record("contentSpan"), text(), vec![call, &record]),
            (
                in_record(&format!("contentSpan.{long}")),
                json!(1),
                vec![call, &record, "expected"],
            ),
            (in_record("points"), text(), vec![call, &record]),
            (
                format!("nodes.call.{long}"),
                json!(1),
                vec![call, "expected"],
            ),
            (
                "nodes.call.bindings.wide".to_owned(),
                json!({"kind": long}),
                vec![call, "expected"],
            ),
            (
                format!("nodes.shot.{long}"),
                json!(1),
                vec![shot, "expected"],
            ),
            (
                "nodes.shot.colorInterpretation".to_owned(),
                text(),
                vec![shot, "expected"],
            ),
            (
                "nodes.shot.leafTiming.tag".to_owned(),
                text(),
                vec![shot, "expected"],
            ),
            ("nodes.shot.sourceSpan".to_owned(), text(), vec![shot]),
            // Decoded, and only then found to name nothing.
            (in_record("numericVersion"), named(), vec![call, &record]),
            ("nodes.shot.resourceId".to_owned(), named(), vec![shot]),
            ("nodes.call.outputPort".to_owned(), named(), vec![call]),
            (format!("nodes.call.bindings.{name}"), px(1.0), vec![call]),
        ];
        for (path, value, parts) in cases {
            let what: String = path.chars().take(90).collect();
            let def = match path.ends_with(".points") {
                // `with!` would append to the array.
                true => with!(film(), {&format!("-{path}") => Value::Null, &path => value}),
                false => with!(film(), {&path => value}),
            };
            let (code, message) = drafted(&def, &closure(&[&card()]));
            assert_ne!(code, "accepted", "{what}");
            assert!(message.len() < 1024, "{what}: {} bytes", message.len());
            for part in parts {
                assert!(message.contains(part), "{what}: no {part}: {message}");
            }
            let start = message.find("node ").expect("a node") + 9;
            assert!(!message[..start].contains("..."), "{what}: {message}");
        }
    }
}

/// Calls each digest once, timed, and hands on the last picture, or the
/// card's own when it calls nothing.
fn timing(digests: &[&str]) -> Definition {
    let mut def = card();
    for (at, digest) in digests.iter().enumerate() {
        set(
            &mut def,
            "nodes",
            timed(&format!("t{at}"), digest, envelope(&[ramp()])),
        );
        set(&mut def, "outputs.pic.node", json!(format!("t{at}")));
    }
    parsed(&def)
}

// spectra-scenario: creation-modules / Expansion is not uniqueness
// spectra-scenario: module-authoring / Private dependency cannot be redistributed by a reader
#[test]
fn a_timed_call_counts_as_any_other_call() {
    let limits = Limits::default();
    let mut top = timing(&[]);
    let mut below = BTreeMap::new();
    let mut depth = |levels: usize| {
        for _ in 0..levels {
            let next = timing(&[&top.digest()]);
            below.insert(top.digest(), std::mem::replace(&mut top, next));
        }
        validate_definition(&top, &below, &limits)
            .map(|v| (v.expanded_occurrences, v.max_depth, v.closure_digests.len()))
            .map_err(|e| e.to_string())
    };
    assert_eq!(depth(16), Ok((17, 16, 17)));
    assert_eq!(depth(1), Err("resource limit exceeded: depth".to_owned()));

    let leaf = timing(&[]);
    let twenty = timing(&[leaf.digest().as_str(); 20]);
    let wide = |calls: usize| {
        let def = timing(&vec![twenty.digest().as_str(); calls]);
        let below = [
            (leaf.digest(), leaf.clone()),
            (twenty.digest(), twenty.clone()),
        ]
        .into();
        validate_definition(&def, &below, &limits)
            .map(|v| v.expanded_occurrences)
            .map_err(|e| e.to_string())
    };
    let too_many = "resource limit exceeded: expandedOccurrences".to_owned();
    assert_eq!([wide(24), wide(25)], [Ok(1 + 24 * 21), Err(too_many)]);

    let stand_in = "b".repeat(64);
    let looping = timing(&[&stand_in]);
    let refused =
        validate_definition(&looping, &[(stand_in, looping.clone())].into(), &limits).unwrap_err();
    assert_eq!(refused.code(), "cycle");
    assert!(refused.to_string().contains("node t0"), "{refused}");

    // One dependency: it needs rights and travels with the package.
    let (def, below) = (
        timing(&[&leaf.digest()]),
        BTreeMap::from([(leaf.digest(), leaf.clone())]),
    );
    let rights = |can_read_use, scope: &str| DependencyRights {
        can_read_use,
        redistribute_to: [scope.to_owned()].into(),
    };
    let publish_with = |rights| {
        publish(&def, &below, &rights)
            .map(|r| r.closure)
            .map_err(|e| e.code())
    };
    assert_eq!(publish_with(rights(false, "team")), Err("scopeViolation"));
    assert_eq!(
        publish_with(rights(true, "elsewhere")),
        Err("scopeViolation")
    );
    assert_eq!(publish_with(rights(true, "team")), Ok(below.clone()));
    let text = build_package(&def, &below, &BTreeMap::new(), &limits)
        .unwrap()
        .text;
    let mut stripped: Value = serde_json::from_str(&text).unwrap();
    stripped["closure"] = json!([]);
    let refused = parse_package(&stripped.to_string(), &limits).unwrap_err();
    assert_eq!(refused, ModuleError::MissingDependency(leaf.digest()));
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
#[test]
fn a_timed_call_rebinds_only_its_bindings() {
    let below = closure(&[&card()]);
    let mut ws = Workspace::new("ws-edit", 1, Limits::default());
    let draft = ws.create_draft(&owner(), &parsed(&film()), &below).unwrap();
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
        ws.transform(&owner(), draft, vec![op], &below)
    };
    let bound = apply(&draft, "call", "wide", Some(px(40.0))).unwrap();
    assert_eq!(
        bound.digest,
        parsed(&with!(film(), {"nodes.call.bindings.wide" => px(40.0)})).digest()
    );
    assert_eq!(
        apply(&bound, "call", "wide", None).unwrap().digest,
        draft.digest
    );
    for (node, input) in [("call", "callerStart"), ("shot", "moduleStart")] {
        let refused = apply(&draft, node, input, Some(px(0.0))).unwrap_err();
        assert!(refused.to_string().contains(input), "{refused}");
    }
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn only_the_canonical_length_limits_a_definition() {
    let limits = Limits::default();
    // Seven thousand placements of one Tile: long to write, short to hash.
    let pictures = vec!["rect"; 7000];
    let long = with!(card(), {"surfaces" => surface("stage", 240.0, 100.0), "nodes" => node!("surface.input", "ssurf", {"surfaceId": "stage"}),
        "nodes" => layers("stage", "ssurf", &pictures), "outputs.pic.node" => json!("comp"), "outputs.pic.ty.surfaceId" => json!("stage")});
    let def = parsed(&long);
    let (json, canonical) = (
        serde_json::to_string(&def).unwrap().len(),
        def.canonical_bytes().len(),
    );
    assert!(
        canonical < limits.max_definition_bytes && json > limits.max_definition_bytes,
        "{canonical} {json}"
    );
    let record = publish(&def, &BTreeMap::new(), &team_rights()).unwrap();
    let text = build_package(
        &record.definition,
        &record.closure,
        &BTreeMap::new(),
        &limits,
    )
    .unwrap()
    .text;
    assert_eq!(parse_package(&text, &limits).unwrap().definition, def);

    // The records a map names by digest count in full.
    let (film, below) = (
        with!(film(), {MAP => envelope(&long_chain(3))}),
        closure(&[&card()]),
    );
    let def = parsed(&film);
    let records: usize = long_chain(3)
        .iter()
        .map(|record| record_bytes(record).len())
        .sum();
    let within = |max_definition_bytes: usize| {
        let limits = Limits {
            max_definition_bytes,
            ..Default::default()
        };
        let mut ws = Workspace::new("ws-size", 1, limits.clone());
        [
            parse_definition(&film.to_string(), &limits).map(|_| ()),
            validate_definition(&def, &below, &limits).map(|_| ()),
            ws.create_draft(&owner(), &def, &below).map(|_| ()),
            ws.insert_snapshot(owner(), def.clone()).map(|_| ()),
        ]
    };
    let size = def.canonical_bytes().len() + records;
    assert_eq!(within(size), [Ok(()), Ok(()), Ok(()), Ok(())]);
    let refused = Err(ModuleError::ResourceLimit("definitionBytes"));
    assert_eq!(
        within(size - 1),
        [refused.clone(), refused.clone(), refused.clone(), refused]
    );
    let guarded = Limits {
        max_package_bytes: 100,
        ..Default::default()
    };
    assert_eq!(
        parse_definition(&film.to_string(), &guarded)
            .unwrap_err()
            .code(),
        LIMIT
    );
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn a_repeated_record_key_is_a_duplicate_key() {
    let (text, root) = (film().to_string(), digest_of(&ramp()));
    let entry = format!("\"{root}\":{}", ramp());
    assert!(text.contains(&entry));
    let twice = text.replace(&entry, &format!("{entry},{entry}"));
    let limits = Limits::default();
    let refused = parse_definition(&twice, &limits).unwrap_err();
    assert_eq!(refused, ModuleError::DuplicateKey(root));
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn canonical_digest_goldens_cover_clocks_and_their_records() {
    // Digests and lengths come from a separate implementation of the
    // encoding, which reads these literals; none was taken from this one.
    let rate = r#"{"recordVersion":2,"tag":"rateRational","numericVersion":"module-wide-map-v1","contentSpan":{"start":{"num":"0","den":"1"},"end":{"num":"8","den":"1"}},"duration":{"num":"4","den":"1"},"rate":{"num":"2","den":"1"}}"#;
    let line = r#"{"recordVersion":2,"tag":"curveWideF64","numericVersion":"module-wide-map-v1","contentSpan":{"start":{"num":"0","den":"1"},"end":{"num":"8","den":"1"}},"duration":{"num":"4","den":"1"},"interpolation":"linear","points":[{"at":0,"speed":1,"slope":null},{"at":1,"speed":3,"slope":null}]}"#;
    let bend = r#"{"recordVersion":2,"tag":"curveWideF64","numericVersion":"module-wide-map-v1","contentSpan":{"start":{"num":"1","den":"3"},"end":{"num":"25","den":"3"}},"duration":{"num":"4020942408376963","den":"1000000000000000"},"interpolation":"hermite","points":[{"at":0,"speed":1,"slope":-0.0},{"at":0.5,"speed":2,"slope":1.5},{"at":1,"speed":3,"slope":0.5}]}"#;
    let scaled = r#"{"recordVersion":2,"tag":"durationScale128","numericVersion":"module-wide-map-v1","contentSpan":{"start":{"num":"1","den":"3"},"end":{"num":"25","den":"3"}},"duration":{"num":"5","den":"7"},"priorRef":{"recordVersion":2,"digest":"<bend#>"},"targetDuration":{"num":"5","den":"7"}}"#;
    let child = r#"{"schemaVersion":1,"parameters":[{"id":"wide","ty":{"kind":"scalar","unit":"px","integerOnly":false,"min":1,"max":400},"default":{"kind":"scalar","value":100,"unit":"px"}}],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"parameterRef","parameterId":"wide"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#;
    let film = r#"{"schemaVersion":1,"resources":[{"id":"clip","blobDigest":"0f0d6f5ca0ac6b9d9ed8b1ff0eb2ee1b8f3c1e5c0c8e3f0a1b2c3d4e5f607182","kind":"blob","packing":"allowed"}],"nodes":[{"kind":"compound.timedCall","id":"a","version":2,"definitionDigest":"<child#>","outputPort":"pic","callerStart":{"num":"-7","den":"3"},"playbackMap":{"formatVersion":2,"rootRef":{"recordVersion":2,"digest":"<rate#>"},"legacyRecords":{},"records128":{<rate>}},"bindings":{"wide":{"kind":"literalScalar","value":50,"unit":"px"}}},{"kind":"compound.timedCall","id":"b","version":2,"definitionDigest":"<child#>","outputPort":"pic","callerStart":{"num":"0","den":"1"},"playbackMap":{"formatVersion":2,"rootRef":{"recordVersion":2,"digest":"<line#>"},"legacyRecords":{},"records128":{<line>}},"bindings":{}},{"kind":"compound.timedCall","id":"c","version":2,"definitionDigest":"<child#>","outputPort":"pic","callerStart":{"num":"1","den":"240"},"playbackMap":{"formatVersion":2,"rootRef":{"recordVersion":2,"digest":"<scaled#>"},"legacyRecords":{},"records128":{<scaled>,<bend>}},"bindings":{}},{"kind":"source.video","id":"d","version":3,"resourceId":"clip","streamIndex":0,"sourceSpan":{"start":{"num":"1","den":"3"},"end":{"num":"25","den":"3"}},"moduleStart":{"num":"0","den":"1"},"leafTiming":{"tag":"rateRational","rate":{"num":"3","den":"2"}},"colorInterpretation":"metadata"},{"kind":"source.video","id":"e","version":3,"resourceId":"clip","streamIndex":258,"sourceSpan":{"start":{"num":"0","den":"1"},"end":{"num":"8","den":"1"}},"moduleStart":{"num":"1","den":"7"},"leafTiming":{"tag":"curveWideF64","interpolation":"linear","points":[{"at":0,"speed":1,"slope":null},{"at":1,"speed":3,"slope":null}]},"colorInterpretation":"bt709Limited"},{"kind":"source.video","id":"f","version":3,"resourceId":"clip","streamIndex":1,"sourceSpan":{"start":{"num":"0","den":"1"},"end":{"num":"8","den":"1"}},"moduleStart":{"num":"0","den":"1"},"leafTiming":{"tag":"curveWideF64","interpolation":"hermite","points":[{"at":0,"speed":1,"slope":-0.0},{"at":0.5,"speed":2,"slope":1.5},{"at":1,"speed":3,"slope":0.5}]},"colorInterpretation":"metadata"}],"outputs":[{"id":"pic","node":"a","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#;
    let keys = [
        (
            "rate",
            rate,
            "b9d11420bfaccaa9a94a2d6354a4e4fc381bc6704e33d70c9de789b28b8c35c8",
        ),
        (
            "line",
            line,
            "a9fabbac6fd562ded67dc428a8a22a8131f8c0f750c9ff1a89d7be21c2974b84",
        ),
        (
            "bend",
            bend,
            "4e679e0f58523b455db6c65c72e56305f6288fae92984a3ebaf6adce413fb14d",
        ),
        (
            "scaled",
            scaled,
            "fe90e767758efd1f144ac3426d3e1f7a3264bd7e02db2ea04e5117c10fab187b",
        ),
    ];
    let child_digest = "9832abe42bf3d88e498d4af253759c8c2d9ce2dfaa0db938e5852cca549df938";
    let mut film = film.replace("<child#>", child_digest);
    for (name, text, key) in keys {
        let text = text.replace("<bend#>", keys[2].2);
        let record: crate::visual_runtime::ClockRecord = serde_json::from_str(&text).unwrap();
        assert_eq!(record.digest(), key, "{name}");
        film = film.replace(&format!("<{name}#>"), key);
        film = film.replace(&format!("<{name}>"), &format!("\"{key}\":{text}"));
    }
    let limits = Limits::default();
    let (child, film) = (
        parse_definition(child, &limits).unwrap(),
        parse_definition(&film, &limits).unwrap(),
    );
    assert_eq!(child.digest(), child_digest);
    let golden = (film.canonical_bytes().len(), film.digest());
    assert_eq!(
        golden,
        (
            1828,
            "8751c63eb680783d7ca76ff0237345b2753fd67a03e6619da4bfcbee44bd6812".to_owned()
        )
    );
    // The durations were worked out separately too, so they have to match.
    validate_definition(&film, &[(child.digest(), child)].into(), &limits).unwrap();
}
