//! The largest invocations the limits allow. What a frame of each takes is
//! printed, not asserted: `cargo test -- sample_worst --nocapture`.

use super::dynamic::*;
use super::repeat::*;
use super::sample::*;
use super::sample_precision::{Points, curved_from};
use super::timed::*;
use crate::visual_runtime::{Prepared, PresentationEvidence, VisualError};
use serde_json::{Value, json};
use std::time::Instant;

/// Prints how long `prepare` and each of eight samples take.
fn measured(what: &str, prepare: impl FnOnce() -> Result<Prepared, VisualError>) -> Prepared {
    let begun = Instant::now();
    let made = prepare().unwrap_or_else(|e| panic!("{e}"));
    let prepared = begun.elapsed();
    let samples = made.samples();
    let step = ((samples.end - samples.start) / 8).max(1) as usize;
    let begun = Instant::now();
    let mut taken = 0;
    for n in samples.step_by(step).take(8) {
        sample(&made, n);
        taken += 1;
    }
    let each = begun.elapsed() / taken;
    println!("{what}: prepare {prepared:?}, {each:?} a frame");
    made
}

/// 2^254 ways lead down to the one rectangle.
#[test]
fn a_picture_used_twice_254_times_over_is_worked_out_once() {
    let mut nodes = Vec::new();
    for at in 0..254 {
        let below = if at == 0 {
            "card".to_owned()
        } else {
            format!("c{:03}", at - 1)
        };
        let mut node = layers("stage", "ssurf", &[&below, &below]);
        node["id"] = json!(format!("c{at:03}"));
        nodes.push(node);
    }
    let root = stage("c253", nodes);
    let made = measured("254 composites", || {
        prepare(context(&plain(1)), &root, &[], Vec::new())
    });
    let sample = sample(&made, 0);
    assert_eq!(sample.evaluated.len(), 255);
}

/// The root and 511 occurrences of a definition of 256 nodes, of which each
/// feeds the next.
#[test]
fn as_many_nodes_as_the_limits_allow_are_worked_out_without_recursion() {
    let mut nodes = vec![
        node!("surface.input", "surf", {"surfaceId": "tile"}),
        rectangle("rect", "tile", "surf"),
        node!("parameter.ref", "onto", {"parameterId": "target"}),
        curve(
            "n000",
            "fraction",
            vec![key(0.0, 0.0), key(1.0, 1.0)],
            Value::Null,
        ),
    ];
    // Half of them a chain of numbers, half a chain of pictures.
    let line = |at: usize| match at {
        0 => "rect".to_owned(),
        at => format!("p{at:03}"),
    };
    for at in 1..=125 {
        let before = format!("n{:03}", at - 1);
        nodes.push(curve(
            &format!("n{at:03}"),
            "fraction",
            vec![key(0.0, 0.0), key(1.0, 1.0)],
            out(&before),
        ));
    }
    nodes.push(curve(
        "last",
        "unitless",
        vec![key(0.0, 0.0), key(1.0, 1.0)],
        out("n125"),
    ));
    for at in 1..=124 {
        nodes.push(opacity(&line(at), out(&line(at - 1)), out("last")));
    }
    nodes.push(place("place", out(&line(124)), out("onto"), px(0.0)));
    assert_eq!(nodes.len(), 255);
    nodes.push(json!({"kind": "phase.module", "id": "now", "version": 1}));
    let body = json!({"schemaVersion": 1, "surfaces": [surface("tile", 50.0, 50.0)],
        "parameters": [surface_param("target"), scalar("index", "unitless", true, [0.0, 511.0], 0.0)],
        "nodes": nodes,
        "outputs": [output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))]});
    let root = stage(
        "list",
        vec![
            node!("compound.repeat", "rep", {"count": num(511.0), "definitionDigest": parsed(&body).digest(),
            "outputPort": "item", "indexParameterId": "index", "bindings": {"target": out("ssurf")}}),
            node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")}),
        ],
    );
    let made = measured("511 x 256 nodes", || {
        prepare(context(&plain(1)), &root, &[&body], Vec::new())
    });
    let sample = sample(&made, 15);
    // All but the surface, the surface parameter and the loose phase.
    assert_eq!(sample.evaluated.len(), 511 * 253 + 1);
    let faded = of(&made, &sample, "rep/510/p124").unwrap();
    assert_eq!(scalar_of(faded, "amount"), 0.5);
}

/// As many calls beside each other, on a clock at one speed and on a curve.
#[test]
fn two_hundred_curves_are_each_worked_out_for_every_frame() {
    const WAVE: Points = &[
        (0.0, 1.0),
        (0.2, 2.0),
        (0.4, 0.5),
        (0.6, 3.0),
        (0.8, 1.0),
        (1.0, 2.0),
    ];
    let child = stage("card", Vec::new());
    let digest = parsed(&child).digest();
    let curve = curved_from(t(0, 1), t(8, 1), WAVE);
    for (what, map) in [("one speed", plain(8)), ("a curve", curve)] {
        let names: Vec<String> = (0..200).map(|at| format!("call{at:03}")).collect();
        let mut nodes: Vec<Value> = names
            .iter()
            .map(|name| timed(name, &digest, map.clone()))
            .collect();
        let pictures: Vec<&str> = names.iter().map(String::as_str).collect();
        nodes.push(layers("stage", "ssurf", &pictures));
        let made = measured(&format!("200 calls at {what}"), || {
            prepare(
                context(&plain(4)),
                &stage("comp", nodes),
                &[&child],
                Vec::new(),
            )
        });
        let sample = sample(&made, 30);
        let last = of(&made, &sample, "call199").unwrap();
        assert_eq!(last.clock.unwrap().at.error > 0.0, what == "a curve");
    }
}

/// An hour of footage at 60 fps, all of it checked once.
#[test]
fn an_hour_of_timestamps_is_searched_and_not_walked() {
    let begun = Instant::now();
    let hour = footage(60, 216_000);
    let evidence = vec![PresentationEvidence::new(hour).unwrap()];
    println!("216000 timestamps: evidence {:?}", begun.elapsed());
    assert_eq!(evidence[0].coverage_end(), t(3600, 1));
    let root = screening(shot("shot", wide(3600, 1), wide(1, 1)));
    let made = measured("an hour at 60 fps", || {
        prepare(context(&plain(3600)), &root, &[], evidence)
    });
    let last = sample(&made, 107_999);
    assert_eq!(last.frames[0].ordinal, 215_998);
}
