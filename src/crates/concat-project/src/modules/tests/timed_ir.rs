//! What timed calls and videos resolve to, and that it survives editing,
//! publication and a package unchanged.

use super::repeat::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::{
    Clock, Moment, PictureSource, Ratio128, ResolvedIr, Time128, VisualError, resolve_ir,
};
use serde_json::{Value, json};

fn t(num: i128, den: i128) -> Time128 {
    Time128::new(num, den).unwrap()
}

fn resolve(def: &Value, below: &BTreeMap<String, Definition>) -> ResolvedIr {
    resolve_ir(&parsed(def), below, &Limits::default()).unwrap_or_else(|e| panic!("{e}"))
}

/// `u`, where the clock plays it, and where its inverse puts that.
type Point = [(i128, i128); 3];

fn plays(clock: &Clock, points: &[Point]) {
    for [u, content, back] in points.iter().map(|point| point.map(|(n, d)| t(n, d))) {
        assert_eq!(
            (clock.forward(u), clock.inverse(content)),
            (Ok(content), Ok(back))
        );
    }
}

/// A film of three timed calls and two videos, by the edits that make it.
fn montage() -> (Value, Vec<Vec<Value>>) {
    let digest = parsed(&card()).digest();
    let twice = [bend(), scaled(&bend(), wide(3, 1))];
    let twice = [&twice[..], &[scaled(&twice[1], wide(5, 7))]].concat();
    let third = json!({"start": wide(1, 3), "end": wide(25, 3)});
    let nodes = [
        node!("literal.scalar", "lit", {"value": 60.0, "unit": "px"}),
        with!(timed("fast", &digest, envelope(&[rate(wide(2, 1), wide(4, 1))])), {"callerStart" => wide(-7, 3)}),
        with!(timed("ramped", &digest, envelope(&[ramp()])), {"callerStart" => wide(1000, 1)}),
        timed("twice", &digest, envelope(&twice)),
        video("shot"),
        with!(video("slow"), {"leafTiming" => leaf(&bend()), "sourceSpan" => third, "moduleStart" => wide(1, 7),
            "streamIndex" => json!(3), "colorInterpretation" => json!("bt709Limited")}),
        layers(
            "stage",
            "ssurf",
            &["fast", "ramped", "twice", "shot", "slow"],
        ),
    ];
    let pic = |node: &str| {
        output(
            "pic",
            node,
            json!({"kind": "picture", "surfaceId": "stage"}),
        )
    };
    let start = with!(card(), {"surfaces" => surface("stage", 240.0, 100.0)});
    let rect = with!(start["nodes"][2].clone(), {"surfaceId" => json!("stage"), "inputs.surface" => out("ssurf"), "inputs.width" => px(9.0)});
    let base = node!("surface.input", "ssurf", {"surfaceId": "stage"});
    let add = |node: &Value| vec![json!({"AddNode": node})];
    let mut steps = vec![vec![
        json!({"AddSurface": surface("stage", 240.0, 100.0)}),
        json!({"AddNode": base}),
        json!({"AddNode": rect}),
        json!({"AddOutput": pic("rect")}),
        json!({"AddResource": clip()}),
    ]];
    steps.extend(nodes.iter().map(add));
    steps.push(vec![
        json!({"BindInput": {"node": "fast", "input": "wide", "binding": out("lit")}}),
    ]);
    steps.push(vec![
        json!({"RemoveOutput": "pic"}),
        json!({"RemoveNode": "rect"}),
        json!({"AddOutput": pic("comp")}),
    ]);
    let mut film = json!({"schemaVersion": 1, "surfaces": [surface("stage", 240.0, 100.0)], "resources": [clip()],
        "nodes": [base], "outputs": [pic("comp")]});
    film["nodes"].as_array_mut().unwrap().extend(nodes);
    set(&mut film, "nodes.fast.bindings.wide", out("lit"));
    (film, steps)
}

/// The clock of every timed call and video, by occurrence.
fn clocks(ir: &ResolvedIr) -> BTreeMap<&str, &Clock> {
    let calls = ir
        .timed_calls
        .iter()
        .map(|(id, call)| (id.as_str(), &*call.clock));
    let videos = ir
        .videos
        .iter()
        .map(|(id, video)| (id.as_str(), &*video.clock));
    calls.chain(videos).collect()
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
// spectra-scenario: composition-evaluation / Constant and curve semantics are distinct
#[test]
fn clocks_survive_editing_publication_and_the_package() {
    let (film, steps) = montage();
    let below = closure(&[&card()]);
    let limits = Limits::default();
    let mut ws = Workspace::new("ws-film", 1, limits.clone());
    ws.resources_mut()
        .ingest(serde_json::from_value(clip()).unwrap(), b"clip", &limits)
        .unwrap();
    ws.set_dependency_rights(owner(), parsed(&card()).digest(), team_rights());
    let mut draft = ws
        .create_draft(&owner(), &Definition::empty(), &below)
        .unwrap();
    for step in steps {
        let ops = step
            .into_iter()
            .map(|op| serde_json::from_value(op).unwrap())
            .collect();
        draft = ws.transform(&owner(), &draft, ops, &below).unwrap();
    }
    let digest = parsed(&film).digest();
    assert_eq!(draft.digest, digest);
    let evidence = ws.validate_draft(&owner(), &draft, &below).unwrap();
    let to = target("team", "film", vec![owner()]);
    ws.publish(&owner(), &draft, &evidence, &to, "op", None, &below)
        .unwrap();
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

    let mut records = 0;
    for node in &reopened.definition.nodes {
        if let Node::CompoundTimedCall(call) = node {
            for (key, record) in &call.playback_map.records128 {
                assert_eq!(
                    (key, &record.digest()),
                    (&digest_of(&serde_json::to_value(record).unwrap()), key)
                );
                records += 1;
            }
        }
    }
    assert_eq!(records, 5);

    let before = resolve(&film, &below);
    let after = resolve_ir(&reopened.definition, &reopened.closure, &limits).unwrap();
    assert_eq!(after, before);
    let clock = clocks(&after);
    assert_eq!(
        clock.keys().copied().collect::<Vec<_>>(),
        ["fast", "ramped", "shot", "slow", "twice"]
    );
    // The curves' values come from a separate implementation of §5.
    let exact: [Point; 2] = [[(1, 3), (2, 3), (1, 3)], [(3, 1), (6, 1), (3, 1)]];
    plays(clock["fast"], &exact);
    plays(clock["shot"], &exact);
    let tenth = 1_000_000_000_000_000;
    plays(
        clock["ramped"],
        &[
            [(0, 1), (0, 1), (0, 1)],
            [(4, 5), (24, 25), (7_999_999_999_999_989, 10 * tenth)],
            [(2, 1), (3, 1), (9_999_999_999_999_991, 5 * tenth)],
            [
                (36, 11),
                (11_900_826_446_280_993, 2 * tenth),
                (8_181_818_181_818_179, 2_500_000_000_000_000),
            ],
            [(4, 1), (8, 1), (4, 1)],
        ],
    );
    plays(
        clock["twice"],
        &[
            [(0, 1), (0, 1), (0, 1)],
            [(1, 7), (536, 625), (7_999_999_999_999_989, 56 * tenth)],
            [(5, 14), (11, 4), (9_999_999_999_999_991, 28 * tenth)],
            [
                (45, 77),
                (11_449_013_045_557, 1_953_125_000_000),
                (8_181_818_181_818_179, 14 * tenth),
            ],
            [(5, 7), (8, 1), (5, 7)],
        ],
    );
    plays(
        clock["slow"],
        &[
            [(0, 1), (1, 3), (0, 1)],
            [(2, 1), (37, 12), (9_999_999_999_999_991, 5 * tenth)],
            [
                (36, 11),
                (36_300_164_136_671, 5_859_375_000_000),
                (8_181_818_181_818_179, 2_500_000_000_000_000),
            ],
            [(4, 1), (25, 3), (4, 1)],
        ],
    );
    let starts = ["fast", "ramped", "twice"].map(|id| after.timed_calls[id].caller_start);
    assert_eq!(starts, [t(-7, 3), t(1000, 1), t(0, 1)]);
    let slow = &after.videos["slow"];
    assert_eq!(
        (
            slow.module_start,
            slow.resource_id.as_str(),
            slow.stream_index
        ),
        (t(1, 7), "clip", 3)
    );
    let named = |id: &str| serde_json::to_value(after.videos[id].color_interpretation).unwrap();
    assert_eq!([named("shot"), named("slow")], ["metadata", "bt709Limited"]);
    let width = |surface: &str| after.surfaces[&format!("{digest}/{surface}/tile")].0;
    assert_eq!(
        [width("fast"), width("twice")],
        [60.0, 100.0],
        "a bound node output reaches the side"
    );
}

/// [`body`] placing `picture`, one node of its own, instead of its Tile.
fn placing(node: Value) -> Value {
    let id = node["id"].as_str().unwrap().to_owned();
    with!(body(), {"nodes" => node, "nodes.place.inputs.picture" => out(&id), "resources" => json!([clip()])})
}

fn sources(ir: &ResolvedIr, list: &str) -> Vec<PictureSource> {
    ir.lists[list]
        .iter()
        .map(|item| item.source.clone())
        .collect()
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn timed_calls_and_repeats_nest_either_way() {
    let digest = parsed(&card()).digest();
    let call = with!(timed("t", &digest, envelope(&[ramp()])), {"callerStart" => wide(-1, 3)});
    let inner = placing(call);
    let below = closure(&[&card(), &inner]);
    let ir = resolve(&parent(&inner), &below);
    let drawn = |at: &str| PictureSource::Surface(format!("{}/{at}/tile", ir.root_digest));
    assert_eq!(sources(&ir, "list"), [drawn("rep/0/t"), drawn("rep/1/t")]);
    assert_eq!(
        ir.timed_calls.keys().collect::<Vec<_>>(),
        ["rep/0/t", "rep/1/t"]
    );
    assert_eq!(ir.timed_calls["rep/1/t"].caller_start, t(-1, 3));
    let valid = validate_definition(&parsed(&parent(&inner)), &below, &Limits::default()).unwrap();
    assert_eq!(
        (valid.expanded_occurrences, valid.max_depth),
        (1 + 2 * 2, 2)
    );

    let strip = parent(&body());
    let root = with!(film(), {"nodes.call.definitionDigest" => json!(parsed(&strip).digest())});
    let ir = resolve(&root, &closure(&[&body(), &strip]));
    let drawn = |at: &str| PictureSource::Surface(format!("{}/{at}/tile", ir.root_digest));
    assert_eq!(
        sources(&ir, "call/list"),
        [drawn("call/rep/0"), drawn("call/rep/1")]
    );
    assert_eq!(
        ir.lists["call/list"][1].target,
        format!("{}/call/stage", ir.root_digest)
    );
    assert_eq!(
        ir.occurrences
            .iter()
            .filter(|o| o.path == ["call", "rep", "1"])
            .count(),
        5
    );
}

// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn a_list_draws_the_native_picture_of_each_occurrence() {
    // Its id is also that of the body's own surface.
    let inner = placing(video("tile"));
    let ir = resolve(&parent(&inner), &closure(&[&inner]));
    let native = |at: &str| PictureSource::Video(at.to_owned());
    assert_eq!(
        sources(&ir, "list"),
        [native("rep/0/tile"), native("rep/1/tile")]
    );
    assert_eq!(
        ir.videos.keys().collect::<Vec<_>>(),
        ["rep/0/tile", "rep/1/tile"]
    );
    let extents = ir.surfaces.values().filter(|side| side.0 == 100.0).count();
    assert_eq!(
        (ir.surfaces.len(), extents),
        (3, 2),
        "a video adds no surface of a known size"
    );
    let listed = qualified_surfaces(
        &parsed(&parent(&inner)),
        &closure(&[&inner]),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        listed.keys().collect::<Vec<_>>(),
        ir.surfaces.keys().collect::<Vec<_>>()
    );
}

// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn occurrences_of_one_node_share_its_clock() {
    use std::sync::Arc;
    let digest = parsed(&card()).digest();
    let call = timed(
        "t",
        &digest,
        envelope(&[bend(), scaled(&bend(), wide(3, 1))]),
    );
    let slow = with!(video("slow"), {"leafTiming" => leaf(&bend())});
    let inner = with!(placing(call), {"nodes" => slow, "nodes" => video("fast")});
    let twice = with!(parent(&inner), {"nodes" => with!(parent(&inner)["nodes"][1].clone(), {"id" => json!("more")})});
    let below = closure(&[&card(), &inner]);
    let ir = resolve(&twice, &below);
    let video = |at: &str| &ir.videos[at].clock;
    let call = |at: &str| &ir.timed_calls[at].clock;
    for other in ["rep/1", "more/0", "more/1"] {
        for (first, second) in [
            (video("rep/0/slow"), video(&format!("{other}/slow"))),
            (video("rep/0/fast"), video(&format!("{other}/fast"))),
            (call("rep/0/t"), call(&format!("{other}/t"))),
        ] {
            assert!(Arc::ptr_eq(first, second), "{other} has a clock of its own");
        }
    }
    assert_ne!(
        video("rep/0/slow"),
        video("rep/0/fast"),
        "another node, another clock"
    );
    assert_ne!(call("rep/0/t"), video("rep/0/slow"));
    // What is equal is still decided by the clocks, not by where they are.
    let again = resolve(&twice, &below);
    assert!(!Arc::ptr_eq(
        video("rep/0/slow"),
        &again.videos["rep/0/slow"].clock
    ));
    assert_eq!(again, ir);
    let mut other = again;
    other.videos.get_mut("more/1/slow").unwrap().clock = video("rep/0/fast").clone();
    assert_ne!(other, ir);
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn a_call_placed_outside_its_parent_is_accepted_and_silent() {
    let (film, _) = montage();
    let ir = resolve(&film, &closure(&[&card()]));
    let sampled = |id: &str, at: Time128| {
        let span = concat_core::Interval::new(t(0, 1), t(8, 1)).unwrap();
        let parent = Clock::rate(span, Ratio128::new(1, 1).unwrap()).unwrap();
        let call = &ir.timed_calls[id];
        let content = parent.sample_from(t(0, 1), Moment::exact(at)).unwrap();
        let inside = content.map(|content| call.clock.sample_from(call.caller_start, content.at));
        Ok::<_, VisualError>(inside.transpose()?.flatten().map(|inside| inside.at.time))
    };
    // `fast` began 7/3 before its parent and has 5/3 left to play.
    assert_eq!(
        [t(0, 1), t(8, 5), t(5, 3)].map(|at| sampled("fast", at)),
        [Ok(Some(t(14, 3))), Ok(Some(t(118, 15))), Ok(None)]
    );
    assert_eq!(
        [t(0, 1), t(7, 1)].map(|at| sampled("ramped", at)),
        [Ok(None), Ok(None)]
    );
}

#[test]
fn a_prior_chain_is_walked_without_recursion() {
    let limits = Limits {
        max_clock_records: 3000,
        max_definition_bytes: 1 << 24,
        max_package_bytes: 1 << 24,
        ..Default::default()
    };
    let film = with!(film(), {"nodes.call.playbackMap" => envelope(&long_chain(3000))});
    let def = parse_definition(&film.to_string(), &limits).unwrap();
    let Some(Node::CompoundTimedCall(call)) = def.node("call") else {
        panic!("no call");
    };
    std::thread::scope(|scope| {
        let small = std::thread::Builder::new().stack_size(128 * 1024);
        let walk = || {
            let clock = call.playback_map.check(&limits).unwrap();
            assert_eq!(clock.duration(), t(2999, 1));
            plays(
                &clock,
                &[[
                    (2999, 2),
                    (3, 1),
                    (2_999 * 9_999_999_999_999_991, 20_000_000_000_000_000),
                ]],
            );
        };
        small.spawn_scoped(scope, walk).unwrap().join().unwrap();
    });
    let raised = Limits {
        max_curve_points: 257,
        max_clock_records: 65,
        ..Default::default()
    };
    let accepted = |path: &str, value: Value| {
        let film = parsed(&with!(self::film(), {path => value}));
        [&Limits::default(), &raised]
            .map(|l| validate_definition(&film, &closure(&[&card()]), l).is_ok())
    };
    assert_eq!(
        accepted("nodes.call.playbackMap", envelope(&long_chain(65))),
        [false, true]
    );
    assert_eq!(
        accepted("nodes.call.playbackMap", envelope(&[flat(257)])),
        [false, true]
    );
    assert_eq!(
        accepted("nodes.shot.leafTiming", leaf(&flat(257))),
        [false, true]
    );
}

#[test]
fn a_loop_of_records_ends_the_walk() {
    let mut def = parsed(&film());
    let Some(Node::CompoundTimedCall(call)) = def.nodes.iter_mut().find(|n| n.id() == "call")
    else {
        panic!("no call");
    };
    let mut link = scaled(&ramp(), wide(4, 1));
    link["priorRef"]["digest"] = json!("a".repeat(64));
    let map = &mut call.playback_map;
    map.root_ref.digest = "a".repeat(64);
    map.records128 = [("a".repeat(64), serde_json::from_value(link).unwrap())].into();
    // Past the key check, which no such record can pass.
    let refused = map.clock().unwrap_err();
    assert_eq!(refused.code(), "invalidDefinition");
    assert!(refused.to_string().contains("comes round"), "{refused}");
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn a_non_finite_curve_point_is_refused_before_any_digest() {
    let (mut def, below) = (
        parsed(&with!(film(), {"nodes.shot.leafTiming" => leaf(&bend())})),
        closure(&[&card()]),
    );
    let refused = |def: &Definition| {
        let refused = validate_definition(def, &below, &Limits::default()).unwrap_err();
        (
            refused.code(),
            refused.to_string().split(':').next().unwrap().to_owned(),
        )
    };
    let Some(Node::SourceVideo(video)) = def.nodes.iter_mut().find(|n| n.id() == "shot") else {
        panic!("no video");
    };
    video.leaf_timing = crate::visual_runtime::LeafTiming::CurveWideF64 {
        interpolation: crate::visual_runtime::Interpolation::Linear,
        points: vec![crate::visual_runtime::CurvePoint {
            at: f64::NAN,
            speed: 1.0,
            slope: None,
        }],
    };
    assert_eq!(refused(&def), ("nonFinite", "node shot".to_owned()));
}
