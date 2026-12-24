//! Which fault of an invocation or a sample is told, and where it says it is.

use super::dynamic::*;
use super::pictures::*;
use super::repeat::*;
use super::sample::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::{
    DecoderBackend, Interval, Prepared, PresentationEvidence, PresentedStream, Ratio128,
    SampleContext, StreamKey, Time128,
};
use serde_json::{Value, json};

/// Next to 1, in lowest terms, with no half: twice the greater of the two is
/// past what a `Time128` holds.
const LESS: i128 = (1 << 126) - 1;
const MORE: i128 = (1 << 126) + 1;

/// An envelope of one second at a speed that has no half.
fn hard_clock() -> Value {
    plays(t(LESS, MORE), Ratio128::new(LESS, MORE).unwrap())
}

/// One at normal speed, half a second into which is no phase.
fn hard_phase() -> Value {
    plays(t(MORE, LESS), Ratio128::new(1, 1).unwrap())
}

fn refusal(made: &Prepared, n: u64) -> (&'static str, String) {
    let refused = made.sample(n).map(|_| ()).expect_err("an error");
    (refused.code(), refused.to_string())
}

/// Calls `child` for as long as `map` says, on a stage of its own.
fn calling(child: &Value, map: Value) -> Prepared {
    let root = stage("call", vec![timed("call", &parsed(child).digest(), map)]);
    prepare(at_rate(&plain(1), 2), &root, &[child], Vec::new()).unwrap()
}

/// One of each place an error can be at; each is fine at another frame.
#[test]
fn an_error_says_which_frame_node_and_input() {
    const NUMERIC: &str = "numericRepresentability";
    let check = |made: &Prepared, n: u64, fine: u64, code: &str, place: &str| {
        let (found, message) = refusal(made, n);
        assert_eq!(found, code, "{message}");
        let place = format!("sample {n}: {place}");
        assert!(
            message.starts_with(&place),
            "{message}\nshould start {place}"
        );
        assert!(made.sample(fine).unwrap().is_some());
    };

    // A formula: its own node and inputs, not the node that uses it.
    let shown = |id| window(id, out("card"), frac(-1.0), frac(2.0), out("bad"));
    let nodes = faulty("bad").into_iter().chain([shown("show")]);
    let formula = prepare(sixths(), &stage("show", nodes.collect()), &[], Vec::new()).unwrap();
    check(&formula, 2, 3, NUMERIC, "node bad: inputs phase 3.33");
    // The same two calls down; ids are escaped as in the IR.
    let nodes = faulty("bad").into_iter().chain([shown("show")]);
    let inner = stage("show", nodes.collect());
    let call = |id: &str, of: &Value| {
        node!("compound.call", id, {
        "definitionDigest": parsed(of).digest(), "bindings": {}})
    };
    let handed_on = |id: &str, of: &Value| with!(stage(id, vec![call(id, of)]), {"outputs.pic.port" => json!("pic")});
    let middle = handed_on("b", &inner);
    let top = handed_on("a/a", &middle);
    let deep = prepare(sixths(), &top, &[&inner, &middle], Vec::new()).unwrap();
    check(&deep, 2, 3, NUMERIC, "node a~1a/b/bad: inputs phase ");

    // A value that does not fit: the node that uses it. A parameter without
    // bounds is where only the sample can tell.
    let free = |unit: &str| {
        with!(scalar("far", unit, false, [0.0, 0.0], 0.0), {
        "ty.min" => Value::Null, "ty.max" => Value::Null})
    };
    let cut = with!(mask("cut", out("card")), {"inputs.centerX" => par("far")});
    let child = with!(stage("cut", vec![cut]), {"parameters" => json!([free("px")])});
    let nodes = vec![
        moving("away", "px", 0.0, 1e300),
        with!(timed("call", &parsed(&child).digest(), plain(1)), {"bindings.far" => out("away")}),
    ];
    let unfit = prepare(sixths(), &stage("call", nodes), &[&child], Vec::new()).unwrap();
    check(
        &unfit,
        3,
        0,
        "invalidValue",
        "node call/cut: input centerX ",
    );

    // How far the module is: the node that asks, and its phase.
    let child = stage(
        "show",
        vec![window(
            "show",
            out("card"),
            frac(-1.0),
            frac(2.0),
            Value::Null,
        )],
    );
    check(
        &calling(&child, hard_phase()),
        1,
        0,
        NUMERIC,
        "node call/show: input phase: module phase: ",
    );
    // It may ask through a phase.module and an input of another name.
    let child = stage(
        "dim",
        vec![
            node!("phase.module", "now", {}),
            node!("scalar.mulAdd", "part", {"inputs": {"x": num(1.0), "gain": out("now"), "offset": frac(0.0)}}),
            curve(
                "fade",
                "unitless",
                vec![key(0.0, 0.0), key(1.0, 1.0)],
                out("part"),
            ),
            opacity("dim", out("card"), out("fade")),
        ],
    );
    check(
        &calling(&child, hard_phase()),
        1,
        0,
        NUMERIC,
        "node call/part: input gain: module phase: ",
    );

    // A clock: the call it is of, or the root.
    let still = stage("card", Vec::new());
    check(
        &calling(&still, hard_clock()),
        1,
        0,
        NUMERIC,
        "node call: playbackMap: ",
    );
    let root = prepare(at_rate(&hard_clock(), 2), &still, &[], Vec::new()).unwrap();
    check(&root, 1, 0, NUMERIC, "root: playbackMap: ");
    // A source time.
    let odd = shot("shot", wide(LESS, MORE), wide(LESS, MORE));
    let video = prepare(
        at_rate(&plain(1), 2),
        &screening(odd),
        &[],
        proven(footage(1, 4)),
    )
    .unwrap();
    check(&video, 1, 0, NUMERIC, "node shot: leafTiming: ");
}

/// What is asked of a clock and what it plays, as one of the two is wrong.
#[test]
fn a_time_that_fails_is_told_with_the_clock_it_is_on() {
    let still = stage("card", Vec::new());
    let told = |made: &Prepared, n: u64, place: &str, at: &str, clock: &[String]| {
        let (code, message) = refusal(made, n);
        let place = format!("sample {n}: {place}: at moduleTime {at}, ");
        assert!(
            message.starts_with(&place),
            "{code}: {message}\nshould start {place}"
        );
        for part in clock {
            assert!(message.contains(part), "{message}\nshould have {part}");
        }
    };
    let over =
        |from: Time128, to: Time128| format!("content {:?}", Interval::new(from, to).unwrap());
    let (half, hard) = (format!("{:?}", t(1, 2)), Ratio128::new(LESS, MORE).unwrap());
    let clock = [
        format!("rate {hard:?}"),
        over(t(0, 1), t(LESS, MORE)),
        format!("{:?} long", t(1, 1)),
    ];
    let root = prepare(at_rate(&hard_clock(), 2), &still, &[], Vec::new()).unwrap();
    told(&root, 1, "root: playbackMap", &half, &clock);
    told(
        &calling(&still, hard_clock()),
        1,
        "node call: playbackMap",
        &half,
        &clock,
    );
    let odd = screening(shot("shot", wide(LESS, MORE), wide(LESS, MORE)));
    let video = prepare(at_rate(&plain(1), 2), &odd, &[], proven(footage(1, 4))).unwrap();
    told(&video, 1, "node shot: leafTiming", &half, &clock);
    // A curve has no one rate.
    let curve = json!({"recordVersion": 2, "tag": "curveWideF64", "numericVersion": "module-wide-map-v1",
        "contentSpan": {"start": wide(0, 1), "end": wide(1, 15)}, "interpolation": "linear",
        "duration": {"num": "6666666666666667", "den": "100000000000000000"},
        "points": [{"at": 0.0, "speed": 1.0, "slope": null}, {"at": 1.0, "speed": 1.0, "slope": null}]});
    let context = SampleContext {
        max_temporal_error: t(0, 1),
        ..at_rate(&envelope(&[curve]), 30)
    };
    let short = prepare(context, &still, &[], Vec::new()).unwrap();
    let clock = ["a speed curve".to_owned(), over(t(0, 1), t(1, 15))];
    told(
        &short,
        2,
        "root: playbackMap",
        &format!("{:?}", t(1, 15)),
        &clock,
    );
}

#[test]
fn a_frame_that_is_at_no_time_is_told_with_the_rate_it_is_at() {
    let rate = Ratio128::new((1 << 20) - 1, 1 << 120).unwrap();
    let context = SampleContext {
        output_rate: rate,
        ..context(&plain(1 << 120))
    };
    let made = prepare(context, &stage("card", Vec::new()), &[], Vec::new()).unwrap();
    let (code, message) = refusal(&made, 1024);
    assert_eq!(code, "numericRepresentability");
    let from = Time128::ZERO;
    let place = format!(
        "sample 1024: root: playbackMap: at outputRate {rate:?}, callerPlacement {from:?}: "
    );
    assert!(message.starts_with(&place), "{message}");
}

/// A range of samples that cannot be counted, by where it starts and by where
/// it ends.
#[test]
fn a_range_past_every_frame_says_which_end_of_it_is() {
    let told = |from: i128, length: i128| {
        let context = SampleContext {
            caller_placement: t(from, 1),
            ..at_rate(&plain(length), 2)
        };
        let made = prepare(context, &stage("card", Vec::new()), &[], Vec::new());
        made.map(|made| made.samples())
            .map_err(|e| (e.code(), e.to_string()))
    };
    let last = i128::from(u64::MAX / 2);
    assert_eq!(told(last - 1, 1), Ok(u64::MAX - 3..u64::MAX - 1));
    let (code, message) = told(last + 1, 1).unwrap_err();
    assert_eq!(code, "numericRepresentability");
    let (from, rate) = (t(last + 1, 1), Ratio128::new(2, 1).unwrap());
    let place = format!("callerPlacement {from:?} at outputRate {rate:?}: ");
    assert!(message.starts_with(&place), "{message}");
    let (code, message) = told(last - 1, 3).unwrap_err();
    assert_eq!(code, "numericRepresentability");
    let (from, length) = (t(last - 1, 1), t(3, 1));
    let place =
        format!("callerPlacement {from:?} plus duration {length:?} at outputRate {rate:?}: ");
    assert!(message.starts_with(&place), "{message}");
}

/// Of two faults in one frame the first from the output down is told: the
/// numbers of a node in the order its kind lists them, then its pictures.
#[test]
fn the_first_fault_from_the_output_down_is_told() {
    let two = || faulty("a").into_iter().chain(faulty("b"));
    let shown = |id: &str, source: &str, phase: &str| {
        window(id, out(source), frac(-1.0), frac(2.0), out(phase))
    };
    let told = |node: &str, nodes: Vec<Value>, below: &[&Value]| {
        let made = prepare(sixths(), &stage(node, nodes), below, Vec::new()).unwrap();
        refusal(&made, 2).1.split(": ").nth(1).unwrap().to_owned()
    };
    // Its own number before that of the picture it takes.
    for (first, second) in [("a", "b"), ("b", "a")] {
        let nodes = two().chain([shown("in", "card", second), shown("over", "in", first)]);
        assert_eq!(told("over", nodes.collect(), &[]), format!("node {first}"));
        // The first item, with all that is under it, before the second.
        let under = [
            shown("in", "card", first),
            opacity("dim", out("in"), num(1.0)),
            shown("next", "card", second),
        ];
        let nodes = two()
            .chain(under)
            .chain([layers("stage", "ssurf", &["dim", "next"])]);
        assert_eq!(told("comp", nodes.collect(), &[]), format!("node {first}"));
    }
    // A place: x before the pivot, whichever way round they are bound, and
    // both before its picture. The unit comes from a curve on each stagger.
    let body = |x: &str, pivot: &str, inner: &str| {
        let slide = |id: &str| {
            curve(
                &format!("{id}-px"),
                "px",
                vec![key(0.0, 0.0), key(1.0, 9.0)],
                out(id),
            )
        };
        let nodes = two().chain(faulty("c")).chain([
            slide("a"),
            slide("b"),
            shown("in", "card", inner),
            node!("parameter.ref", "onto", {"parameterId": "target"}),
            with!(place("place", out("in"), out("onto"), out(&format!("{x}-px"))), {
                "inputs.pivotX" => out(&format!("{pivot}-px"))}),
        ]);
        with!(stage("card", nodes.collect()), {
            "parameters" => json!([surface_param("target"), scalar("index", "unitless", true, [0.0, 9.0], 0.0)]),
            "-outputs" => Value::Null, "outputs" => json!([output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))])})
    };
    for (x, pivot) in [("a", "b"), ("b", "a")] {
        let body = body(x, pivot, "c");
        let nodes = vec![
            node!("compound.repeat", "rep", {"count": num(2.0), "definitionDigest": parsed(&body).digest(),
                "outputPort": "item", "indexParameterId": "index", "bindings": {"target": out("ssurf")}}),
            node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")}),
        ];
        assert_eq!(told("list", nodes, &[&body]), format!("node rep/0/{x}"));
    }
    // A stagger: what its phase takes before what its delay does.
    for (phase, delay) in [("a", "b"), ("b", "a")] {
        let nested = vec![
            shown("over", "card", "late"),
            stagger("late", out(phase), num(0.0), out(delay), frac(1.0)),
        ];
        assert_eq!(
            told("over", two().chain(nested).collect(), &[]),
            format!("node {phase}")
        );
    }
    // The clock of a call before anything inside it.
    let child = stage(
        "over",
        faulty("a")
            .into_iter()
            .chain([shown("over", "card", "a")])
            .collect(),
    );
    let call = timed("call", &parsed(&child).digest(), hard_clock());
    let root = stage("call", vec![call]);
    let made = prepare(sixths(), &root, &[&child], Vec::new()).unwrap();
    assert!(
        refusal(&made, 1)
            .1
            .starts_with("sample 1: node call: playbackMap: ")
    );
}

type Change = Box<dyn Fn(&mut Invocation)>;

/// What [`prepare`] takes, for a fault to be put in.
#[derive(Clone)]
struct Invocation {
    context: SampleContext,
    root: Value,
    evidence: Vec<PresentedStream>,
}

impl Invocation {
    /// Three videos, each of a stream of its own, and a window whose start
    /// is a parameter.
    fn fine() -> Self {
        let stream = |id: &str, index: u32| with!(shot(id, wide(1, 1), wide(1, 1)), {"streamIndex" => json!(index)});
        let show = window("show", out("comp"), par("from"), frac(0.5), Value::Null);
        let root = with!(stage("show", vec![stream("x", 1), stream("y", 2), stream("z", 3), show,
            layers("stage", "ssurf", &["x", "y", "z"])]), {
            "parameters" => json!([scalar("from", "fraction", false, [0.0, 1.0], 0.0)])});
        let evidence = |stream_index| {
            let of = footage(24, 24);
            let blob_digest = of.key.blob_digest.clone();
            PresentedStream {
                key: StreamKey {
                    blob_digest,
                    stream_index,
                },
                ..of
            }
        };
        Invocation {
            context: context(&plain(1)),
            root,
            evidence: [1, 2, 3].map(evidence).into(),
        }
    }

    fn told(&self) -> Result<(), (&'static str, String)> {
        let evidence = self.evidence.iter().cloned();
        let evidence = evidence.map(|stream| PresentationEvidence::new(stream).unwrap());
        let made = prepare(self.context.clone(), &self.root, &[], evidence.collect());
        made.map(|_| ()).map_err(|e| (e.code(), e.to_string()))
    }
}

fn literal(value: f64, unit: Unit) -> Binding {
    Binding::LiteralScalar { value, unit }
}

/// One fault for each step of preparing, then every two of them together.
/// The last three are in videos the IR has in the opposite order.
#[test]
fn the_earlier_of_two_faults_of_an_invocation_is_the_one_told() {
    let bent = json!({"tag": "curveWideF64", "interpolation": "linear", "points": [
        {"at": 0.0, "speed": 1.0, "slope": null}, {"at": 1.0, "speed": 1.0, "slope": null}]});
    let faults: Vec<(&str, &str, Change)> = vec![
        (
            "unsupportedCapability",
            "profile",
            Box::new(|i| i.context.profile = "sdr-rgba-v1".into()),
        ),
        (
            "danglingBinding",
            "node lost: ",
            Box::new(|i| {
                set(
                    &mut i.root,
                    "nodes",
                    opacity("lost", out("nothing"), num(1.0)),
                );
            }),
        ),
        (
            "danglingBinding",
            "unknown output none",
            Box::new(|i| i.context.output = "none".into()),
        ),
        (
            "danglingBinding",
            "unknown parameter nobody",
            Box::new(|i| {
                i.context
                    .bindings
                    .insert("nobody".into(), literal(1.0, Unit::Px));
            }),
        ),
        (
            "unsupportedCapability",
            "playbackMap",
            Box::new(|i| i.context.playback_map.format_version = 1),
        ),
        (
            "invalidValue",
            "outputRate",
            Box::new(|i| i.context.output_rate = Ratio128::new(0, 1).unwrap()),
        ),
        (
            "invalidValue",
            "maxTemporalError",
            Box::new(|i| i.context.max_temporal_error = t(2, 1_000_000)),
        ),
        (
            "numericRepresentability",
            "callerPlacement",
            Box::new(|i| {
                i.context.caller_placement = t(Time128::MAX, 1);
            }),
        ),
        (
            "invalidValue",
            "node show: ",
            Box::new(|i| {
                i.context
                    .bindings
                    .insert("from".into(), literal(0.75, Unit::Fraction));
            }),
        ),
        (
            "invalidValue",
            "extent",
            Box::new(|i| i.context.extent = [100, 240]),
        ),
        (
            "unsupportedCapability",
            "node z: ",
            Box::new(move |i| {
                set(&mut i.root, "nodes.z.leafTiming", bent.clone());
            }),
        ),
        (
            "presentationEvidence",
            "node y: ",
            Box::new(|i| i.evidence.retain(|e| e.key.stream_index != 2)),
        ),
        (
            "coverage",
            "node x: ",
            Box::new(|i| i.evidence[0].terminal.clear()),
        ),
    ];
    assert_eq!(faults.len(), 13);
    assert_eq!(Invocation::fine().told(), Ok(()));
    let mut wrong = Vec::new();
    for (first, (code, named, change)) in faults.iter().enumerate() {
        for (second, (.., other)) in faults.iter().enumerate().skip(first) {
            // Put in from either end, so that the order they are put in is
            // not what decides.
            let mut both = Invocation::fine();
            if second > first {
                other(&mut both);
            }
            change(&mut both);
            let (found, message) = both.told().expect_err("a fault");
            if found != *code || !message.contains(named) {
                wrong.push(format!(
                    "{} and {}: {found}: {message}",
                    first + 1,
                    second + 1
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A root binding is held to what a call's is, and to being a literal; of
/// two the one whose parameter comes first is told.
#[test]
fn a_root_binding_is_checked_as_that_of_a_call() {
    let root = with!(stage("card", Vec::new()), {"parameters" => json!([
        scalar("count", "unitless", true, [0.0, 9.0], 1.0), scalar("part", "fraction", false, [0.0, 1.0], 0.0),
        json!({"id": "tint", "ty": {"kind": "color"}, "default": {"kind": "color", "rgba": [0, 0, 1, 1]}}),
        json!({"id": "side", "ty": {"kind": "surfaceDimension", "min": 1, "max": 200},
            "default": {"kind": "scalar", "value": 100, "unit": "px"}})])});
    let told = |bindings: &[(&str, Binding)]| {
        let named = |(id, binding): &(&str, Binding)| ((*id).to_owned(), binding.clone());
        let context = SampleContext {
            bindings: bindings.iter().map(named).collect(),
            ..context(&plain(1))
        };
        let made = prepare(context, &root, &[], Vec::new());
        made.map(|_| ()).map_err(|e| (e.code(), e.to_string()))
    };
    let color = |red| Binding::LiteralColor {
        rgba: [red, 0.0, 0.0, 1.0],
    };
    let whole = |value| literal(value, Unit::Unitless);
    let share = |value| literal(value, Unit::Fraction);
    let fine = [
        ("count", whole(9.0)),
        ("part", share(1.0)),
        ("side", literal(200.0, Unit::Px)),
        ("tint", color(1.0)),
    ];
    assert_eq!(told(&fine), Ok(()));
    let parameter = Binding::ParameterRef {
        parameter_id: "part".into(),
    };
    let node = Binding::NodeOutput {
        node: "card".into(),
        port: "value".into(),
    };
    for (id, binding, code) in [
        ("other", whole(1.0), "danglingBinding"),
        ("count", share(1.0), "typeMismatch"),
        ("count", color(1.0), "typeMismatch"),
        ("tint", whole(1.0), "typeMismatch"),
        ("part", parameter, "typeMismatch"),
        ("tint", node, "typeMismatch"),
        ("count", whole(1.5), "invalidValue"),
        ("count", whole(10.0), "invalidValue"),
        ("part", share(-0.5), "invalidValue"),
        ("side", literal(201.0, Unit::Px), "invalidValue"),
        ("tint", color(1.5), "invalidValue"),
        ("part", share(f64::NAN), "nonFinite"),
        ("tint", color(f64::NAN), "nonFinite"),
    ] {
        let (found, message) = told(&[(id, binding)]).unwrap_err();
        assert_eq!(found, code, "{message}");
        assert!(message.contains(id), "{message}");
    }
    let two = told(&[
        ("part", share(2.0)),
        ("count", whole(-1.0)),
        ("zz", whole(1.0)),
    ]);
    assert!(two.unwrap_err().1.contains("count"));

    let lent = with!(stage("card", Vec::new()), {"parameters" => json!([surface_param("target")])});
    let made = prepare(context(&plain(1)), &lent, &[], Vec::new());
    assert_eq!(
        made.map(|_| ()).unwrap_err().code(),
        "unsupportedCapability"
    );
}

#[test]
fn only_a_picture_can_be_sampled() {
    let with_output = |output: &str| SampleContext {
        output: output.to_owned(),
        extent: [100, 100],
        ..context(&plain(1))
    };
    let told = |output| {
        let made = prepare(with_output(output), &card(), &[], Vec::new());
        made.map(|_| ()).map_err(|e| e.code())
    };
    assert_eq!(told("pic"), Ok(()));
    for other in ["size", "canvas"] {
        assert_eq!(told(other), Err("typeMismatch"));
    }
    assert_eq!(
        told("rect"),
        Err("danglingBinding"),
        "a node is not an output"
    );
}

// spectra-scenario: composition-evaluation / Presentation evidence and backend identity
#[test]
fn every_video_the_output_uses_has_its_own_evidence_and_no_other_needs_any() {
    let made = |change: &dyn Fn(&mut Invocation)| {
        let mut invocation = Invocation::fine();
        change(&mut invocation);
        invocation.told()
    };
    let refused = |change: &dyn Fn(&mut Invocation), named: &str| {
        let (code, message) = made(change).unwrap_err();
        assert_eq!(code, "presentationEvidence", "{message}");
        assert!(message.contains(named), "{message}");
    };
    refused(&|i| i.evidence[1].key.stream_index = 7, "node y: ");
    refused(
        &|i| i.evidence[0].key.blob_digest = sha256_hex(b"other").into(),
        "node x: ",
    );
    refused(&|i| i.evidence.clear(), "node x: ");
    refused(&|i| i.evidence.push(i.evidence[2].clone()), "node z: ");
    // What is given for a stream nobody plays is left out, twice or not.
    let spare = |i: &mut Invocation| {
        let mut spare = i.evidence[0].clone();
        spare.key.stream_index = 9;
        i.evidence.extend([spare.clone(), spare]);
    };
    assert_eq!(made(&spare), Ok(()));
    // Nor does a video off the way to the output need any, or a rate.
    let unused = |i: &mut Invocation| {
        let odd = with!(shot("w", wide(100, 1), wide(1, 1)), {"streamIndex" => json!(8)});
        set(&mut i.root, "nodes", odd);
    };
    assert_eq!(made(&unused), Ok(()));
}

// spectra-scenario: composition-evaluation / Presentation evidence and backend identity
#[test]
fn a_decoder_that_is_not_the_prepared_one_is_refused() {
    let evidence = proven(footage(24, 24));
    let root = screening(shot("shot", wide(1, 1), wide(1, 1)));
    let made = prepare(context(&plain(1)), &root, &[], evidence).unwrap();
    let key = footage(24, 24).key;
    let check = |key, decoder| made.check_decoder(key, decoder).map_err(|e| e.code());
    assert_eq!(check(&key, software(4)), Ok(()));
    let hardware = crate::visual_runtime::Decoder {
        backend: DecoderBackend::Hardware,
        ..software(4)
    };
    let other = StreamKey {
        stream_index: 0,
        ..key.clone()
    };
    for (key, decoder) in [(&key, software(5)), (&key, hardware), (&other, software(4))] {
        assert_eq!(check(key, decoder), Err("presentationEvidence"));
    }
}
