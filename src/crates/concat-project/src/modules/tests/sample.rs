//! Root invocations sampled frame by frame: which frames there are, what is
//! worked out for each, and which frame of video is on.

use super::dynamic::*;
use super::pictures::*;
use super::repeat::*;
use super::timed::*;
use super::*;
use crate::visual_runtime::{
    Decoder, DecoderBackend, Evaluated, PROFILE_V3, Prepared, PresentationEvidence,
    PresentedStream, Ratio128, Sample, SampleContext, StreamKey, TerminalDuration, TerminalSource,
    Time128, Transparent, VisualError, default_temporal_error,
};
use serde_json::{Value, json};

pub(super) fn t(num: i128, den: i128) -> Time128 {
    Time128::new(num, den).unwrap()
}

/// An envelope that plays content `[0, length)` at `speed`.
pub(super) fn plays(length: Time128, speed: Ratio128) -> Value {
    let duration = length.checked_div_ratio(speed).unwrap();
    let made = rate(
        wide(speed.num(), speed.den()),
        wide(duration.num(), duration.den()),
    );
    envelope(&[with!(made, {"contentSpan.end" => wide(length.num(), length.den())})])
}

pub(super) fn plain(length: i128) -> Value {
    plays(t(length, 1), Ratio128::new(1, 1).unwrap())
}

/// The output `pic` at 30 fps from output time 0, on the 240 x 100 stage.
pub(super) fn context(map: &Value) -> SampleContext {
    SampleContext {
        profile: PROFILE_V3.to_owned(),
        output: "pic".to_owned(),
        bindings: BTreeMap::new(),
        seed: 0,
        caller_placement: t(0, 1),
        playback_map: serde_json::from_value(map.clone()).unwrap(),
        output_rate: Ratio128::new(30, 1).unwrap(),
        max_temporal_error: default_temporal_error(),
        extent: [240, 100],
    }
}

/// [`context`] at `fps` frames in a second.
pub(super) fn at_rate(map: &Value, fps: i128) -> SampleContext {
    SampleContext {
        output_rate: Ratio128::new(fps, 1).unwrap(),
        ..context(map)
    }
}

pub(super) fn software(threads: u32) -> Decoder {
    Decoder {
        backend: DecoderBackend::Software,
        threads: threads.try_into().unwrap(),
    }
}

/// `count` frames of 1/`fps` s each of stream 1 of the resource `clip`.
pub(super) fn footage(fps: i128, count: i64) -> PresentedStream {
    PresentedStream {
        key: StreamKey {
            blob_digest: sha256_hex(b"clip").into(),
            stream_index: 1,
        },
        time_base: Ratio128::new(1, fps).unwrap(),
        frames: (0..count).map(Some).collect(),
        edits: Vec::new(),
        terminal: vec![TerminalDuration {
            source: TerminalSource::SampleTable,
            ticks: 1,
        }],
        decoder: software(4),
    }
}

pub(super) fn proven(stream: PresentedStream) -> Vec<PresentationEvidence> {
    vec![PresentationEvidence::new(stream).unwrap()]
}

pub(super) fn prepare(
    context: SampleContext,
    root: &Value,
    below: &[&Value],
    evidence: Vec<PresentationEvidence>,
) -> Result<Prepared, VisualError> {
    let (root, below) = (parsed(root), closure(below));
    Prepared::new(context, &root, &below, evidence, &Limits::default())
}

pub(super) fn sample(prepared: &Prepared, n: u64) -> Sample {
    let made = prepared.sample(n).unwrap_or_else(|e| panic!("{e}"));
    made.unwrap_or_else(|| panic!("{n} is not a sample"))
}

/// What a sample holds of one occurrence, if it was worked out.
pub(super) fn of<'a>(
    prepared: &Prepared,
    sample: &'a Sample,
    identity: &str,
) -> Option<&'a Evaluated> {
    let named = |made: &&Evaluated| {
        let occurrence = &prepared.ir().occurrences[made.occurrence];
        occurrence.identity == identity
    };
    let known = prepared.ir().occurrences.iter();
    assert!(known.map(|o| &o.identity).any(|known| known == identity));
    sample.evaluated.iter().find(named)
}

pub(super) fn scalar_of(made: &Evaluated, input: &str) -> f64 {
    let found = made.scalars.iter().find(|(name, _)| *name == input);
    found.unwrap_or_else(|| panic!("no {input}")).1
}

pub(super) fn picture(id: &str, node: &str, surface: &str) -> Value {
    output(id, node, json!({"kind": "picture", "surfaceId": surface}))
}

pub(super) fn rectangle(id: &str, surface_id: &str, surface: &str) -> Value {
    node!("shape.rectangle", id, {"surfaceId": surface_id, "inputs": {
        "surface": out(surface), "x": px(0.0), "y": px(0.0), "width": px(50.0), "height": px(50.0),
        "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}})
}

/// A definition whose output `pic` is what `made` draws on its 240 x 100
/// `stage`, among `nodes` and a rectangle `card`.
pub(super) fn stage(made: &str, nodes: Vec<Value>) -> Value {
    let mut all = vec![
        node!("surface.input", "ssurf", {"surfaceId": "stage"}),
        rectangle("card", "stage", "ssurf"),
    ];
    all.extend(nodes);
    json!({"schemaVersion": 1, "surfaces": [surface("stage", 240.0, 100.0)], "resources": [clip()],
        "nodes": all, "outputs": [picture("pic", made, "stage")]})
}

/// The first `length` seconds of `clip` at `speed`.
pub(super) fn shot(id: &str, length: Value, speed: Value) -> Value {
    with!(video(id), {"sourceSpan.end" => length, "leafTiming.rate" => speed})
}

/// A stage that shows only that one video, `shot`.
pub(super) fn screening(shot: Value) -> Value {
    stage("comp", vec![shot, layers("stage", "ssurf", &["shot"])])
}

/// `node`, a stagger on a curve `<node>-of` whose value a third of the way
/// through the module is no representable time, and half way through is.
pub(super) fn faulty(node: &str) -> [Value; 2] {
    let of = format!("{node}-of");
    let tiny = curve(
        &of,
        "fraction",
        vec![key(0.0, 0.0), key(1.0, 1e-25)],
        Value::Null,
    );
    [
        tiny,
        stagger(node, out(&of), num(0.0), frac(0.0), frac(1.0)),
    ]
}

/// Content `[0, 1)` at 6 fps: frame 2 is a third of the way, frame 3 half.
pub(super) fn sixths() -> SampleContext {
    at_rate(&plain(1), 6)
}
const THIRD: u64 = 2;
const HALF: u64 = 3;

fn code(prepared: &Prepared, n: u64) -> Result<(), &'static str> {
    prepared.sample(n).map(|_| ()).map_err(|e| e.code())
}

#[test]
fn the_samples_are_the_output_frames_inside_the_module() {
    let root = stage("card", Vec::new());
    let made = |placement, length, rate: (i128, i128)| {
        let context = SampleContext {
            caller_placement: placement,
            output_rate: Ratio128::new(rate.0, rate.1).unwrap(),
            ..context(&plays(length, Ratio128::new(1, 1).unwrap()))
        };
        prepare(context, &root, &[], Vec::new()).unwrap()
    };
    let off_grid = made(t(1, 7), t(2, 1), (30, 1));
    assert_eq!(off_grid.samples(), 5..65);
    for outside in [0, 4, 65, u64::MAX] {
        assert_eq!(off_grid.sample(outside), Ok(None), "{outside}");
    }
    let first = sample(&off_grid, 5);
    assert_eq!(
        (first.n, first.instant, first.module_time),
        (5, t(1, 6), t(1, 42))
    );

    let none = made(t(1, 100), t(1, 100), (30, 1));
    assert!(none.samples().is_empty(), "{:?}", none.samples());
    assert_eq!([0, 1].map(|n| none.sample(n)), [Ok(None), Ok(None)]);

    let begun = made(t(-1, 2), t(2, 1), (30, 1));
    assert_eq!(begun.samples(), 0..45);
    let first = sample(&begun, 0);
    assert_eq!((first.instant, first.module_time), (t(0, 1), t(1, 2)));
    let over = made(t(-3, 1), t(2, 1), (30, 1));
    assert!(over.samples().is_empty());

    let ntsc = made(t(0, 1), t(2, 1), (30_000, 1001));
    let second = sample(&ntsc, 1);
    assert_eq!(
        (second.instant, second.module_time),
        (t(1001, 30_000), t(1001, 30_000))
    );
}

/// Every sample with the frame of its only video.
fn frames(prepared: &Prepared) -> Vec<(u64, usize)> {
    let frame = |n| {
        let sample = sample(prepared, n);
        let [frame] = &sample.frames[..] else {
            panic!("{n}: {:?}", sample.frames);
        };
        (n, frame.ordinal)
    };
    prepared.samples().map(frame).collect()
}

fn first_ten(frames: &[(u64, usize)]) -> Vec<usize> {
    frames[..10].iter().map(|(_, frame)| *frame).collect()
}

// spectra-scenario: composition-evaluation / Native presentation intervals
#[test]
fn footage_at_24_fps_repeats_frames_at_30() {
    let root = screening(shot("shot", wide(1, 1), wide(1, 1)));
    let made = prepare(context(&plain(1)), &root, &[], proven(footage(24, 24))).unwrap();
    let shown = frames(&made);
    assert_eq!(shown.len(), 30);
    assert_eq!(first_ten(&shown), [0, 0, 1, 2, 3, 4, 4, 5, 6, 7]);
}

// spectra-scenario: composition-evaluation / Slow motion and off-grid placement
#[test]
fn slow_motion_from_an_off_grid_start_is_not_snapped() {
    let root = screening(shot("shot", wide(1, 1), wide(1, 2)));
    let context = SampleContext {
        caller_placement: t(1, 7),
        ..context(&plain(2))
    };
    let made = prepare(context, &root, &[], proven(footage(24, 24))).unwrap();
    let shown = frames(&made);
    assert_eq!((shown.len(), shown[0].0, shown[59]), (60, 5, (64, 23)));
    assert_eq!(first_ten(&shown), [0, 0, 1, 1, 1, 2, 2, 3, 3, 3]);
    assert_eq!(made.context().caller_placement, t(1, 7));
    // n = 5 is 1/6 s, 1/42 s into the module and 1/84 s into the source.
    let sample = sample(&made, 5);
    let video = of(&made, &sample, "shot").unwrap().video.clone().unwrap();
    assert_eq!((video.source_time, video.pts), (t(1, 84), 0));
    assert_eq!((video.start, video.end), (t(0, 1), t(1, 24)));
    assert_eq!(video.frame, sample.frames[0]);
    assert_eq!(video.frame.stream, footage(24, 24).key);
}

// spectra-scenario: composition-evaluation / Nested order and exclusive end
#[test]
fn a_timed_call_is_off_from_its_end_on() {
    // On from 1/2 to 3/2 of the parent, at 2 fps: samples 1 and 2.
    let child = stage("card", Vec::new());
    let call =
        with!(timed("call", &parsed(&child).digest(), plain(1)), {"callerStart" => wide(1, 2)});
    let root = stage(
        "comp",
        vec![call, layers("stage", "ssurf", &["call", "card"])],
    );
    let made = prepare(at_rate(&plain(2), 2), &root, &[&child], Vec::new()).unwrap();
    assert_eq!(made.samples(), 0..4);
    let told = |n: u64| {
        let sample = sample(&made, n);
        let call = of(&made, &sample, "call").unwrap();
        assert_eq!(call.module_time, t(n.into(), 2), "the time of the caller");
        let inside = of(&made, &sample, "call/card").map(|card| card.module_time);
        (call.transparent, inside)
    };
    let off = (Some(Transparent::CallInactive), None);
    assert_eq!(
        [0, 1, 2, 3].map(told),
        [off, (None, Some(t(0, 1))), (None, Some(t(1, 2))), off]
    );
}

// spectra-scenario: composition-evaluation / Motion does not retime media
#[test]
fn a_stagger_moves_a_value_and_never_the_video() {
    let nodes = vec![
        node!("phase.module", "now", {}),
        stagger("late", out("now"), num(1.0), frac(0.1), frac(0.5)),
        curve(
            "fade",
            "unitless",
            vec![key(0.0, 0.25), key(1.0, 1.0)],
            out("late"),
        ),
        shot("shot", wide(8, 1), wide(1, 1)),
        opacity("dim", out("shot"), out("fade")),
        layers("stage", "ssurf", &["dim"]),
    ];
    let made = prepare(
        at_rate(&plain(8), 5),
        &stage("comp", nodes),
        &[],
        proven(footage(24, 192)),
    )
    .unwrap();
    let sample = sample(&made, 2);
    assert_eq!(sample.module_time, t(2, 5));
    let made_at = |identity: &str| of(&made, &sample, identity).unwrap();
    assert_eq!(scalar_of(made_at("late"), "phase"), 0.05);
    assert_eq!(scalar_of(made_at("fade"), "phase"), -0.1);
    assert_eq!(scalar_of(made_at("dim"), "amount"), 0.25);
    let video = made_at("shot").video.as_ref().unwrap();
    assert_eq!((video.source_time, video.frame.ordinal), (t(2, 5), 9));
}

#[test]
fn a_window_is_open_at_its_start_and_shut_at_its_end() {
    let shown = window("show", out("card"), frac(0.25), frac(0.5), Value::Null);
    let map = plays(t(8, 1), Ratio128::new(2, 1).unwrap());
    let made = prepare(
        at_rate(&map, 1),
        &stage("show", vec![shown]),
        &[],
        Vec::new(),
    )
    .unwrap();
    let told = |n| {
        let sample = sample(&made, n);
        let show = of(&made, &sample, "show").unwrap();
        (
            scalar_of(show, "phase"),
            show.transparent,
            of(&made, &sample, "card").is_some(),
        )
    };
    let shut = Some(Transparent::WindowClosed);
    assert_eq!(
        [0, 1, 2].map(told),
        [(0.0, shut, false), (0.25, None, true), (0.5, shut, false)]
    );
}

#[test]
fn a_root_binding_reaches_every_size_and_number() {
    let binding = |value: f64| Binding::LiteralScalar {
        value,
        unit: Unit::Px,
    };
    let made = |bound: Option<f64>, extent| {
        let bindings = bound.map(|value| ("wide".to_owned(), binding(value)));
        let context = SampleContext {
            bindings: bindings.into_iter().collect(),
            extent,
            ..context(&plain(1))
        };
        prepare(context, &card(), &[], Vec::new())
    };
    let bound = made(Some(120.0), [120, 100]).unwrap();
    let digest = parsed(&card()).digest();
    let ir = bound.ir();
    assert_eq!(ir.root_digest, digest, "the definition is the same one");
    assert_eq!(ir.surfaces[&format!("{digest}/tile")], (120.0, 100.0));
    let sample = sample(&bound, 0);
    let rect = of(&bound, &sample, "rect").unwrap();
    assert_eq!(scalar_of(rect, "width"), 120.0);

    assert_eq!(made(None, [100, 100]).unwrap().samples(), 0..30);
    for (bound, extent) in [
        (Some(120.0), [100, 100]),
        (None, [120, 100]),
        (None, [100, 101]),
    ] {
        assert_eq!(
            made(bound, extent).map(|_| ()).unwrap_err().code(),
            "invalidValue"
        );
    }
}

#[test]
fn what_is_not_shown_is_not_worked_out() {
    let inner = window("inner", out("card"), frac(-1.0), frac(2.0), out("bad"));
    let behind = |start: f64, end: f64| {
        let outer = window("outer", out("inner"), frac(start), frac(end), Value::Null);
        let nodes = faulty("bad").into_iter().chain([inner.clone(), outer]);
        prepare(sixths(), &stage("outer", nodes.collect()), &[], Vec::new()).unwrap()
    };
    let open = behind(0.0, 1.0);
    assert_eq!(code(&open, THIRD), Err("numericRepresentability"));
    assert_eq!(code(&open, HALF), Ok(()));
    let shut = behind(0.4, 0.6);
    assert_eq!([THIRD, HALF].map(|n| code(&shut, n)), [Ok(()), Ok(())]);
    let hidden = sample(&shut, THIRD);
    assert_eq!(hidden.evaluated.len(), 1, "{:?}", hidden.evaluated);

    // The same in a timed call that is on for all of the module, or from
    // half way: there its own first half is over the root's second.
    let nodes = faulty("bad").into_iter().chain([inner]);
    let child = stage("inner", nodes.collect());
    let called = |start: (i128, i128)| {
        let call = timed("call", &parsed(&child).digest(), plain(1));
        let root = stage(
            "call",
            vec![with!(call, {"callerStart" => wide(start.0, start.1)})],
        );
        prepare(sixths(), &root, &[&child], Vec::new()).unwrap()
    };
    let on = called((0, 1));
    assert_eq!(code(&on, THIRD), Err("numericRepresentability"));
    assert_eq!(code(&on, HALF), Ok(()));
    let later = called((1, 2));
    assert_eq!([THIRD, HALF].map(|n| code(&later, n)), [Ok(()), Ok(())]);
    assert_eq!(code(&later, HALF + THIRD), Err("numericRepresentability"));
}

/// Nothing but a shut window, an inactive call and an inactive video stops
/// what is behind it, and what one path hides another may need.
#[test]
fn a_picture_that_cannot_be_seen_is_still_worked_out() {
    let inner = || window("inner", out("card"), frac(-1.0), frac(2.0), out("bad"));
    let made = |node: &str, nodes: Vec<Value>| {
        let nodes = faulty("bad").into_iter().chain([inner()]).chain(nodes);
        prepare(sixths(), &stage(node, nodes.collect()), &[], Vec::new()).unwrap()
    };
    let faint = made("dim", vec![opacity("dim", out("inner"), num(0.0))]);
    let shut = || window("shut", out("inner"), frac(0.0), frac(0.0), Value::Null);
    let covered = made(
        "comp",
        vec![shut(), layers("stage", "ssurf", &["shut", "inner", "card"])],
    );
    for made in [faint, covered] {
        assert_eq!(code(&made, THIRD), Err("numericRepresentability"));
        assert_eq!(code(&made, HALF), Ok(()));
    }
    let hidden = made("cut", vec![shut(), mask("cut", out("shut"))]);
    let sample = sample(&hidden, THIRD);
    let told = |identity| of(&hidden, &sample, identity).map(|made| made.transparent);
    assert_eq!(told("shut"), Some(Some(Transparent::WindowClosed)));
    assert_eq!(told("cut"), Some(None), "it does not repeat the reason");
    assert_eq!(told("inner"), None);
    assert!(of(&hidden, &sample, "cut").unwrap().mask.is_some());
}

#[test]
fn a_call_binding_is_worked_out_only_where_it_is_used() {
    let child = |phase: Value| {
        let shown = window("show", out("card"), frac(-1.0), frac(2.0), phase);
        with!(stage("show", vec![shown]), {"parameters" => json!([scalar("late", "fraction", false, [-1.0, 2.0], 0.0)])})
    };
    let made = |child: Value, start: (i128, i128)| {
        let call = with!(timed("call", &parsed(&child).digest(), plain(1)), {
            "bindings.late" => out("bad"), "callerStart" => wide(start.0, start.1)});
        let nodes = faulty("bad").into_iter().chain([call]);
        prepare(
            sixths(),
            &stage("call", nodes.collect()),
            &[&child],
            Vec::new(),
        )
        .unwrap()
    };
    let used = made(child(par("late")), (0, 1));
    let refused = used.sample(THIRD).unwrap_err().to_string();
    assert!(
        refused.contains("node bad: "),
        "on the clock of the caller: {refused}"
    );
    let half = sample(&used, HALF);
    let show = of(&used, &half, "call/show").unwrap();
    assert_eq!(scalar_of(show, "phase"), 5e-26);
    let unused = made(child(Value::Null), (0, 1));
    let inactive = made(child(par("late")), (1, 2));
    for made in [unused, inactive] {
        let sample = sample(&made, THIRD);
        assert!(of(&made, &sample, "bad").is_none());
    }
}

#[test]
fn a_video_nobody_sees_still_has_to_be_covered() {
    let made = |end: (i128, i128)| {
        let nodes = vec![
            shot("shot", wide(end.0, end.1), wide(1, 1)),
            window("never", out("shot"), frac(0.0), frac(0.0), Value::Null),
            layers("stage", "ssurf", &["never"]),
        ];
        let open = PresentedStream {
            terminal: Vec::new(),
            ..footage(24, 24)
        };
        prepare(context(&plain(1)), &stage("comp", nodes), &[], proven(open))
    };
    assert_eq!(made((1, 1)).map(|_| ()).unwrap_err().code(), "coverage");
    let covered = made((23, 24)).unwrap();
    let sample = sample(&covered, 0);
    assert_eq!(of(&covered, &sample, "shot"), None);
    assert!(sample.frames.is_empty());
}

#[test]
fn a_video_its_module_cuts_short_still_has_to_be_covered() {
    // Half a second is played, of a video that says it has `end`.
    let half = plays(t(1, 2), Ratio128::new(1, 1).unwrap());
    let made = |end: (i128, i128)| {
        let open = PresentedStream {
            terminal: Vec::new(),
            ..footage(24, 24)
        };
        let root = screening(shot("shot", wide(end.0, end.1), wide(1, 1)));
        prepare(context(&half), &root, &[], proven(open))
    };
    assert_eq!(made((1, 1)).map(|_| ()).unwrap_err().code(), "coverage");
    assert_eq!(frames(&made((23, 24)).unwrap()).len(), 15);
}

#[test]
fn one_frame_that_three_occurrences_show_is_needed_once() {
    let body = json!({"schemaVersion": 1, "resources": [clip()],
        "parameters": [surface_param("target"), scalar("index", "unitless", true, [0.0, 9.0], 0.0)],
        "nodes": [shot("shot", wide(1, 1), wide(1, 1)), node!("parameter.ref", "onto", {"parameterId": "target"}),
            place("place", out("shot"), out("onto"), px(0.0))],
        "outputs": [output("item", "place", json!({"kind": "compositionItem", "parameterId": "target"}))]});
    let root = stage(
        "list",
        vec![
            node!("compound.repeat", "rep", {"count": num(3.0), "definitionDigest": parsed(&body).digest(),
            "outputPort": "item", "indexParameterId": "index", "bindings": {"target": out("ssurf")}}),
            node!("composite.list", "list", {"surfaceId": "stage", "surface": out("ssurf"), "items": out("rep")}),
        ],
    );
    let made = prepare(context(&plain(1)), &root, &[&body], proven(footage(24, 24))).unwrap();
    let sample = sample(&made, 7);
    let shows = |i: usize| {
        of(&made, &sample, &format!("rep/{i}/shot"))
            .unwrap()
            .video
            .clone()
    };
    let video = shows(0).unwrap();
    assert_eq!((video.source_time, video.frame.ordinal), (t(7, 30), 5));
    assert_eq!(
        [shows(1), shows(2)],
        [Some(video.clone()), Some(video.clone())]
    );
    assert_eq!(sample.frames, [video.frame]);
    let list = of(&made, &sample, "list").unwrap();
    assert_eq!(list.placements.len(), 3);
}

#[test]
fn the_extent_is_that_of_the_picture_and_not_of_a_surface_by_its_name() {
    let sized = |width: f64, node: &str, more: Vec<Value>| {
        let mut nodes = vec![
            node!("surface.input", "surf", {"surfaceId": "s"}),
            rectangle("card", "s", "surf"),
        ];
        nodes.extend(more);
        json!({"schemaVersion": 1, "surfaces": [surface("s", width, 100.0)], "nodes": nodes,
            "outputs": [picture("pic", node, "s")]})
    };
    let child = sized(200.0, "card", Vec::new());
    let root = sized(
        100.0,
        "call",
        vec![timed("call", &parsed(&child).digest(), plain(1))],
    );
    let made = |extent| {
        let context = SampleContext {
            extent,
            ..context(&plain(1))
        };
        prepare(context, &root, &[&child], Vec::new()).map(|made| made.samples())
    };
    assert_eq!(made([200, 100]), Ok(0..30));
    assert_eq!(made([100, 100]).unwrap_err().code(), "invalidValue");
}
