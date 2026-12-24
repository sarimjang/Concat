//! How far off the clocks of a sampled module may be, where that is told and
//! where it is refused.

use super::repeat::*;
use super::sample::*;
use super::timed::*;
use crate::visual_runtime::{
    Clock, Evaluated, Interval, Moment, Prepared, Ratio128, Sample, SampleContext, Time128,
    Transparent, default_temporal_error,
};
use serde_json::{Value, json};

pub(super) type Points = &'static [(f64, f64)];
const FLAT: Points = &[(0.0, 1.0), (1.0, 1.0)];
const RAMP: Points = &[(0.0, 1.0), (1.0, 2.0)];
/// Smooth, with the mean 2.
const BEND: Points = &[(0.0, 1.0), (1.0, 3.0)];

/// An envelope that plays `[start, start + length)` on a curve through
/// `points`, which is smooth for [`BEND`] and otherwise of straight lines.
pub(super) fn curved_from(start: Time128, length: Time128, points: Points) -> Value {
    let end = start.checked_add(length).unwrap();
    let slope = (points == BEND).then_some(0.0);
    let slopes = slope.map(|slope| vec![slope; points.len()]);
    let span = Interval::new(start, end).unwrap();
    let duration = Clock::curve_strict(span, points, slopes.as_deref())
        .unwrap()
        .duration();
    let points: Vec<Value> = points
        .iter()
        .map(|(at, speed)| json!({"at": at, "speed": speed, "slope": slope}))
        .collect();
    let number = |time: Time128| wide(time.num(), time.den());
    envelope(&[
        json!({"recordVersion": 2, "tag": "curveWideF64", "numericVersion": "module-wide-map-v1",
        "contentSpan": {"start": number(start), "end": number(end)}, "duration": number(duration),
        "interpolation": if slope.is_some() { "hermite" } else { "linear" }, "points": points}),
    ])
}

fn curved(length: Time128, points: Points) -> Value {
    curved_from(t(0, 1), length, points)
}

/// A still card on the clock `map`, at `fps` from output time 0.
fn still(map: &Value, fps: i128) -> Prepared {
    prepare(
        at_rate(map, fps),
        &stage("card", Vec::new()),
        &[],
        Vec::new(),
    )
    .unwrap()
}

/// The same with the call `call` of a still card on the clock `inner`, from
/// `start` in the content of the root.
fn calling(map: &Value, fps: i128, start: Time128, inner: Value) -> Prepared {
    let child = stage("card", Vec::new());
    let call = with!(timed("call", &parsed(&child).digest(), inner), {
        "callerStart" => wide(start.num(), start.den())});
    let root = stage("call", vec![call]);
    prepare(at_rate(map, fps), &root, &[&child], Vec::new()).unwrap()
}

fn call_of(made: &Prepared, sample: &Sample) -> Evaluated {
    of(made, sample, "call").unwrap().clone()
}

/// The exact value of a binary64 that is a fraction, as a time.
fn exactly(value: f64) -> Time128 {
    let twos = (0..127).find(|twos| (value * 2_f64.powi(*twos)).fract() == 0.0);
    let twos = twos.expect("a short enough one");
    t((value * 2_f64.powi(twos)) as i128, 1 << twos)
}

fn refused(made: &Prepared, n: u64) -> (&'static str, String) {
    let refused = made.sample(n).map(|_| ()).expect_err("an error");
    (refused.code(), refused.to_string())
}

// spectra-scenario: composition-evaluation / Interior clock sample at rounding
#[test]
fn the_last_frame_of_a_curve_is_inside_it() {
    for (length, points, fps, last) in [
        (t(100, 240), BEND, 24, 5),
        (t(16, 240), FLAT, 30, 2),
        (t(348, 240), RAMP, 30, 29),
    ] {
        let made = still(&curved(length, points), fps);
        assert_eq!(made.samples(), 0..last + 1, "{length:?}");
        let [before, end] = [last - 1, last].map(|n| sample(&made, n));
        assert!(before.module_time < end.module_time && end.module_time < length);
        assert_eq!(before.clock.clock_end, None);
        let moved = end.clock.clock_end.expect("clockEnd");
        assert!(moved > t(0, 1) && end.clock.at.error > 0.0, "{moved:?}");
        for one in [&before, &end] {
            assert_eq!(one.clock.at.time, one.module_time);
            assert!(one.clock.at.error < 1e-14, "{one:?}");
        }
    }
}

/// The same content at the mean of each curve: there the frame is the end.
#[test]
fn at_a_constant_rate_that_frame_is_past_the_end() {
    for (length, rate, fps, last) in [
        (t(100, 240), (2, 1), 24, 5),
        (t(16, 240), (1, 1), 30, 2),
        (t(348, 240), (3, 2), 30, 29),
    ] {
        let rate = Ratio128::new(rate.0, rate.1).unwrap();
        let made = still(&plays(length, rate), fps);
        assert_eq!(made.samples(), 0..last, "{length:?}");
        assert_eq!(made.sample(last), Ok(None));
        let before = sample(&made, last - 1);
        assert_eq!(before.clock.at, Moment::exact(before.module_time));
        assert_eq!(before.clock.clock_end, None);
    }
}

// spectra-scenario: composition-evaluation / Interior clock sample at rounding
#[test]
fn the_first_frame_is_exactly_the_start_of_the_content() {
    let made = still(&curved_from(t(1, 3), t(100, 240), BEND), 24);
    let first = sample(&made, 0);
    assert_eq!(first.clock.at, Moment::exact(t(1, 3)));
    assert_eq!((first.module_time, first.clock.clock_end), (t(1, 3), None));
}

// spectra-scenario: composition-evaluation / Child exactly filling an accommodated parent
#[test]
fn a_child_that_ends_where_its_parent_was_moved_to_is_off() {
    let parent = curved(t(56, 240), FLAT);
    let made = calling(&parent, 30, t(0, 1), curved(t(84, 240), RAMP));
    let end = sample(&made, 7);
    assert!(end.clock.clock_end.is_some());
    let call = call_of(&made, &end);
    assert_eq!(call.transparent, Some(Transparent::CallInactive));
    assert_eq!((call.clock, call.clock_boundary_sensitive), (None, true));
    assert!(of(&made, &end, "call/card").is_none());
    // The frame before that is not near any end.
    let call = call_of(&made, &sample(&made, 6));
    assert_eq!(
        (call.transparent, call.clock_boundary_sensitive),
        (None, false)
    );
    let inside = call.clock.expect("it plays");
    assert!(inside.at.error > 0.0 && inside.at.time < t(84, 240));
}

/// A third of a second into a parent at normal speed, and the least before.
// spectra-scenario: composition-evaluation / Nested leaf input boundary
#[test]
fn an_exact_moment_is_never_near_a_boundary_only_on_it() {
    let one = Ratio128::new(1, 1).unwrap();
    let child = stage("card", Vec::new());
    let made = |start: Time128, length: Time128, placement: Time128| {
        let call = with!(timed("call", &parsed(&child).digest(), plays(length, one)), {
            "callerStart" => wide(start.num(), start.den())});
        let context = SampleContext {
            caller_placement: placement,
            ..at_rate(&plain(1), 3)
        };
        let root = stage("call", vec![call]);
        let made = prepare(context, &root, &[&child], Vec::new()).unwrap();
        let call = call_of(&made, &sample(&made, 1));
        (
            call.clock.map(|clock| clock.at),
            call.clock_boundary_sensitive,
        )
    };
    let least = t(1, 1_000_000_000_000_000_000_000_000_000_000);
    let (third, now) = (t(1, 3), t(0, 1));
    assert_eq!(made(third, third, now), (Some(Moment::exact(now)), false));
    assert_eq!(made(third, third, least), (None, false));
    assert_eq!(made(now, third, now), (None, false), "its own end");
    let inside = third.checked_sub(least).unwrap();
    assert_eq!(
        made(now, third, least),
        (Some(Moment::exact(inside)), false)
    );
}

/// The start and the end of a call, each off by exactly the error of the
/// frame it is reached at, and by the least there is over that.
#[test]
fn a_boundary_is_near_up_to_the_error_itself() {
    let root = curved(t(8, 1), BEND);
    let one = Ratio128::new(1, 1).unwrap();
    let half = sample(&still(&root, 1), 2);
    let Moment { time, error, .. } = half.clock.at;
    assert_eq!(time, t(11, 4));
    let (error, least) = (exactly(error), t(1, 1 << 120));
    let more = error.checked_add(least).unwrap();
    let near = |start: Time128, length: Time128| {
        let made = calling(&root, 1, start, plays(length, one));
        let call = call_of(&made, &sample(&made, 2));
        (call.transparent.is_none(), call.clock_boundary_sensitive)
    };
    let before = |by: Time128| time.checked_sub(by).unwrap();
    let after = |by: Time128| time.checked_add(by).unwrap();
    assert_eq!(near(time, t(4, 1)), (true, true));
    assert_eq!(near(before(error), t(4, 1)), (true, true));
    assert_eq!(near(before(more), t(4, 1)), (true, false));
    assert_eq!(near(after(error), t(4, 1)), (false, true));
    assert_eq!(near(after(more), t(4, 1)), (false, false));
    // The end, of a call that starts with the module.
    assert_eq!(near(t(0, 1), time), (false, true));
    assert_eq!(near(t(0, 1), before(error)), (false, true));
    assert_eq!(near(t(0, 1), before(more)), (false, false));
    assert_eq!(near(t(0, 1), after(error)), (true, true));
    assert_eq!(near(t(0, 1), after(more)), (true, false));
}

/// Where the gap to a boundary is no `Time128`, it is told as near only if
/// it may be.
#[test]
fn a_boundary_out_of_reach_is_not_near() {
    let far = t(1 - Time128::MAX, 1);
    let made = calling(&curved(t(8, 1), BEND), 1, far, plain(1));
    let call = call_of(&made, &sample(&made, 2));
    assert_eq!(call.transparent, Some(Transparent::CallInactive));
    assert!(!call.clock_boundary_sensitive);
    // Just over a third, in parts that no decimal is made of.
    let parts = (1 << 126) + 1;
    let third = t(parts / 3 + 1, parts);
    let made = calling(&curved(t(8, 1), FLAT), 3, third, plain(1));
    let half = sample(&made, 1);
    assert!(half.module_time < third && half.module_time.checked_sub(third).is_err());
    let call = call_of(&made, &half);
    assert_eq!((call.clock, call.clock_boundary_sensitive), (None, true));
}

/// A video by its own ends, and by those of the frame it shows.
#[test]
fn a_video_says_which_of_its_boundaries_are_near() {
    let shown = |start: Time128, length: Time128, speed: i128, map: &Value| {
        let shot = with!(shot("shot", wide(length.num(), length.den()), wide(speed, 1)), {
            "moduleStart" => wide(start.num(), start.den())});
        let evidence = proven(footage(24, 240));
        let made = prepare(at_rate(map, 1), &screening(shot), &[], evidence).unwrap();
        let half = sample(&made, 2);
        let made = of(&made, &half, "shot").unwrap().clone();
        let video = made.video.map(|video| {
            assert_eq!(made.transparent, None);
            (video.frame.ordinal, video.boundary_sensitive, video.error)
        });
        (made.clock_boundary_sensitive, video, half.clock.at.error)
    };
    let root = curved(t(8, 1), BEND);
    // The root is at 11/4 then.
    let (own, video, error) = shown(t(11, 4), t(1, 1), 2, &root);
    assert_eq!(
        (own, video),
        (true, Some((0, true, (2.0 * error).next_up())))
    );
    let (own, video, _) = shown(t(7, 4), t(1, 1), 1, &root);
    assert_eq!((own, video), (true, None), "its end");
    // A frame that ends, or one that has just begun, but no end of the video.
    let into = |by: Time128| t(11, 4).checked_sub(by).unwrap();
    let least = t(1, 100_000_000_000_000_000);
    let frame = t(1, 24);
    for (by, ordinal, near) in [
        (frame.checked_sub(least).unwrap(), 0, true),
        (frame, 1, true),
        (frame.checked_add(least).unwrap(), 1, true),
        (t(1, 48), 0, false),
        (t(1, 16), 1, false),
    ] {
        let (own, video, error) = shown(into(by), t(1, 1), 1, &root);
        assert_eq!(
            (own, video),
            (false, Some((ordinal, near, error.next_up()))),
            "{by:?}"
        );
    }
    // On an exact clock, on the same boundaries.
    let one = Ratio128::new(1, 1).unwrap();
    let (own, video, _) = shown(t(2, 1), t(1, 1), 2, &plays(t(8, 1), one));
    assert_eq!((own, video), (false, Some((0, false, 0.0))));
    let (own, video, _) = shown(t(1, 1), t(1, 1), 1, &plays(t(8, 1), one));
    assert_eq!((own, video), (false, None));
}

/// `depth` calls one in the other, each 16 times as fast as what it is in,
/// under a bend one second long.
fn tower(depth: u32) -> Prepared {
    let speed = Ratio128::new(16, 1).unwrap();
    let mut below = vec![stage("card", Vec::new())];
    for level in (1..=depth).rev() {
        let digest = parsed(below.last().unwrap()).digest();
        let call = timed("call", &digest, plays(t(16_i128.pow(level), 1), speed));
        below.push(stage("call", vec![call]));
    }
    let root = below.pop().unwrap();
    let below: Vec<&Value> = below.iter().collect();
    let context = at_rate(&curved(t(1, 1), BEND), 30);
    prepare(context, &root, &below, Vec::new()).unwrap()
}

// spectra-scenario: composition-evaluation / Numerically unresolvable domain
#[test]
fn an_error_that_grows_past_the_limit_is_refused_at_the_call_it_does() {
    let seven = tower(7);
    let made = sample(&seven, 5);
    let deepest = of(&seven, &made, "call/call/call/call/call/call/call").unwrap();
    let error = deepest.clock.unwrap().at.error;
    assert!(error > 1e-8 && error <= 1e-6, "{error}");
    let (code, message) = refused(&tower(8), 5);
    assert_eq!(code, "numericPrecisionLimit", "{message}");
    let place = "sample 5: node call/call/call/call/call/call/call/call: playbackMap: ";
    assert!(message.starts_with(place), "{message}");
}

// spectra-scenario: composition-evaluation / Numerically unresolvable domain
#[test]
fn a_curve_too_long_to_be_told_to_a_microsecond_is_refused() {
    let made = still(&curved(t(1_000_000_000, 1), BEND), 1);
    let (code, message) = refused(&made, 250_000_000);
    assert_eq!(code, "numericPrecisionLimit", "{message}");
    let place = format!(
        "sample 250000000: root: playbackMap: at moduleTime {:?}, a speed curve, {:?} long, \
         content {:?}: ",
        t(250_000_000, 1),
        t(500_000_000, 1),
        Interval::new(t(0, 1), t(1_000_000_000, 1)).unwrap()
    );
    assert!(
        message.starts_with(&place),
        "{message}\nshould start {place}"
    );
    // The same moment of one at a constant speed, and its own start.
    let two = Ratio128::new(2, 1).unwrap();
    let constant = still(&plays(t(1_000_000_000, 1), two), 1);
    assert_eq!(sample(&constant, 250_000_000).clock.at.error, 0.0);
    assert_eq!(sample(&made, 0).clock.at.error, 0.0);
}

/// What the greatest error may be, and that it is compared as it is.
#[test]
fn the_limit_can_only_be_lowered_and_holds_for_every_clock() {
    let limited = |map: &Value, limit: Time128, shot: Value| {
        let context = SampleContext {
            max_temporal_error: limit,
            ..at_rate(map, 1)
        };
        prepare(context, &screening(shot), &[], proven(footage(24, 2400)))
    };
    let slow = || shot("shot", wide(8, 1), wide(1, 1));
    let (bend, one) = (curved(t(8, 1), BEND), Ratio128::new(1, 1).unwrap());
    let told = |map: &Value, limit, n| {
        let made = limited(map, limit, slow()).map_err(|e| e.code())?;
        made.sample(n).map(|_| ()).map_err(|e| e.code())
    };
    assert_eq!(default_temporal_error(), t(1, 1_000_000));
    assert_eq!(told(&bend, t(1, 1_000_000), 2), Ok(()));
    let over = t(1, 1_000_000).checked_add(t(1, 1 << 100)).unwrap();
    for wrong in [t(2, 1_000_000), over, t(-1, 1 << 100)] {
        assert_eq!(told(&bend, wrong, 0), Err("invalidValue"), "{wrong:?}");
    }
    // Nothing off at all: a curve only at its start, a rate everywhere.
    assert_eq!(told(&bend, t(0, 1), 0), Ok(()));
    assert_eq!(told(&bend, t(0, 1), 2), Err("numericPrecisionLimit"));
    assert_eq!(told(&plays(t(8, 1), one), t(0, 1), 2), Ok(()));

    // The error itself, and the least under it.
    let made = limited(&bend, default_temporal_error(), slow()).unwrap();
    assert_eq!(made.context().max_temporal_error, t(1, 1_000_000));
    let half = sample(&made, 2);
    let (root, video) = (
        half.clock.at.error,
        of(&made, &half, "shot").unwrap().video.clone().unwrap(),
    );
    assert_eq!(video.error, root.next_up(), "that times 1, rounded up");
    let under = |error: f64| exactly(error).checked_sub(t(1, 1 << 120)).unwrap();
    assert_eq!(told(&bend, exactly(video.error), 2), Ok(()));
    let at = |limit, shot: Value| {
        let (code, message) = refused(&limited(&bend, limit, shot).unwrap(), 2);
        assert_eq!(code, "numericPrecisionLimit", "{message}");
        message
    };
    let message = at(under(video.error), slow());
    assert!(
        message.starts_with("sample 2: node shot: leafTiming: at moduleTime "),
        "{message}"
    );
    let message = at(under(root), slow());
    assert!(
        message.starts_with("sample 2: root: playbackMap: at moduleTime "),
        "{message}"
    );
}

/// The clock of a call is moved back as that of the root is, and what is in
/// the call goes by where it was moved to.
#[test]
fn a_call_is_moved_back_from_its_own_end() {
    let length = t(100, 240);
    let made = calling(&plain(1), 24, t(1, 24), curved(length, BEND));
    let last = sample(&made, 6);
    assert_eq!(last.clock.at.error, 0.0);
    let clock = call_of(&made, &last).clock.unwrap();
    assert!(clock.clock_end.is_some() && clock.at.time < length);
    let card = of(&made, &last, "call/card").unwrap();
    assert_eq!(card.module_time, clock.at.time);
    let call = call_of(&made, &sample(&made, 7));
    assert_eq!((call.clock, call.clock_boundary_sensitive), (None, false));
}

/// The error of what a call is in reaches the clock of the call, whose scale
/// makes it smaller or greater before its curve does.
#[test]
fn a_scaled_curve_in_a_curve_adds_what_it_was_given() {
    let root = curved(t(8, 1), BEND);
    let inner =
        |target: Time128| envelope(&[bend(), scaled(&bend(), wide(target.num(), target.den()))]);
    let error = |target: Time128| {
        let start = t(11, 4)
            .checked_sub(
                target
                    .checked_mul_ratio(Ratio128::new(1, 2).unwrap())
                    .unwrap(),
            )
            .unwrap();
        let made = calling(&root, 1, start, inner(target));
        let half = sample(&made, 2);
        let clock = call_of(&made, &half).clock.unwrap();
        assert_eq!(clock.at.time, t(11, 4));
        (half.clock.at.error, clock.at.error)
    };
    // 4 s in 1 and in 4; three times that at the greatest speed.
    let ((outer, fast), (same, plain)) = (error(t(1, 1)), error(t(4, 1)));
    assert_eq!(outer, same);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9 * b;
    assert!(
        near(fast - plain, 3.0 * 3.0 * outer),
        "{fast} {plain} {outer}"
    );
}
