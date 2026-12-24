// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What every element of a prepared module is at one output frame, and which
//! frames of video that takes. Nothing is decoded or drawn.

use std::collections::BTreeSet;

use concat_core::mask::ShapeMask;
use concat_core::wide_source_time;

use super::moment::grown;
use super::prepare::{Does, Feed, Step};
use super::{
    ClockSample, Interval, ItemPlacement, Moment, Prepared, ResolvedVideo, StreamKey, Time128,
    VisualError, curve_value, invalid, module_phase, mul_add, output_instant, representability,
    stagger_phase, visible_in_window,
};
use crate::modules::Numbers;

/// One output frame.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Sample {
    /// Its number, counted from output time 0.
    pub n: u64,
    /// When it is, in output time.
    pub instant: Time128,
    /// When that is in the content of the root.
    pub module_time: Time128,
    /// That with how far off it may be.
    pub clock: ClockSample,
    /// What was worked out for it, in the order of the IR. An occurrence
    /// that is not here was not needed, or only hands on or holds a value.
    pub evaluated: Vec<Evaluated>,
    /// The frames of video it takes, each once.
    pub frames: Vec<FrameRef>,
}

/// One occurrence at one output frame.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Evaluated {
    /// Its index in [`super::ResolvedIr::occurrences`].
    pub occurrence: usize,
    /// When it is in the content it plays in; for a timed call, its caller's.
    pub module_time: Time128,
    /// What the clock of a timed call is at, while it plays.
    pub clock: Option<ClockSample>,
    /// `module_time` may be off by as much as it is from where the timed call
    /// or video starts or ends. Whether it plays goes by the time alone.
    pub clock_boundary_sensitive: bool,
    /// Why its picture is transparent, if it is because of this node. The
    /// nodes that take that picture do not repeat it.
    pub transparent: Option<Transparent>,
    /// The value of each scalar input, in the order its kind lists them.
    pub scalars: Vec<(&'static str, f64)>,
    /// For a `picture.place` where it puts its picture, and for a composite
    /// where it puts each item, in order.
    pub placements: Vec<ItemPlacement>,
    /// What a `source.video` shows, while it plays.
    pub video: Option<VideoSample>,
    /// The mask over a picture of known size, and the `pixel` to draw it with.
    pub mask: Option<(ShapeMask, f64)>,
}

/// Why the picture of a node is transparent all over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transparent {
    /// The timed call is not playing.
    CallInactive,
    /// The video is not playing.
    VideoInactive,
    /// The phase is outside the window.
    WindowClosed,
}

/// What one video shows.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct VideoSample {
    /// The moment of the source, from its first frame.
    pub source_time: Time128,
    /// How many seconds off that may be at most.
    pub error: f64,
    /// It may be off by as much as it is from where that frame starts or ends.
    pub boundary_sensitive: bool,
    /// The frame that is on then.
    pub frame: FrameRef,
    /// The timestamp of that frame, in ticks of the stream.
    pub pts: i64,
    /// When that frame comes on, in source time.
    pub start: Time128,
    /// When it goes off.
    pub end: Time128,
}

/// One frame of one stream.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FrameRef {
    /// The stream.
    pub stream: StreamKey,
    /// Which frame, counted from 0 in the order they are shown.
    pub ordinal: usize,
}

impl Prepared {
    /// Everything at output frame `n`, or `None` when the module is not on
    /// then. An error names the frame, the node by its call path, and the
    /// input it was met at; the other frames may still be fine.
    pub fn sample(&self, n: u64) -> Result<Option<Sample>, VisualError> {
        if !self.samples.contains(&n) {
            return Ok(None);
        }
        let root = self.steps.len();
        let mut run = Run {
            of: self,
            n,
            on: vec![None; root + 1],
            phases: vec![None; root + 1],
            values: vec![None; root],
            seen: vec![false; root],
            evaluated: Vec::new(),
        };
        let start = || {
            let (rate, from) = (self.context.output_rate, self.context.caller_placement);
            let instant = output_instant(Time128::ZERO, rate, n);
            let both = instant.and_then(|at| Ok((at, at.checked_sub(from)?)));
            let given = || format!("at outputRate {rate:?}, callerPlacement {from:?}");
            let (instant, inside) = both.map_err(|e| e.at(&given()))?;
            let on = self.clock.sample_from(Time128::ZERO, Moment::exact(inside));
            let on = on.and_then(|on| on.ok_or_else(|| representability("not in the module")));
            let on = on.and_then(|on| self.held(on.at.error, on));
            Ok((instant, on.map_err(|e| e.at(&self.clock.asked(inside)))?))
        };
        let refused = |e: VisualError| run.refused(root, e.at("playbackMap"));
        let (instant, clock) = start().map_err(refused)?;
        run.on[root] = Some((clock.at, self.clock.span()));
        // Each once and depth first: a node, then all that is under its first
        // picture, then the next. Of two errors that order tells the first.
        let mut open = vec![self.output];
        while let Some(at) = open.pop() {
            if !std::mem::replace(&mut run.seen[at], true) {
                open.extend(run.picture(at)?.iter().rev());
            }
        }
        let mut evaluated = run.evaluated;
        evaluated.sort_unstable_by_key(|made| made.occurrence);
        // Only now is every place an item of a list is put by worked out.
        for at in 0..evaluated.len() {
            let step = self.steps[evaluated[at].occurrence].as_ref();
            if let Some(step) = step.filter(|step| matches!(step.does, Does::List)) {
                let place = |item| evaluated.binary_search_by_key(item, |made| made.occurrence);
                let item = |item| &evaluated[place(item).expect("a list takes all its items")];
                let items = step.pictures.iter().map(item);
                evaluated[at].placements = items.flat_map(|item| item.placements.clone()).collect();
            }
        }
        let mut taken = BTreeSet::new();
        let shown = evaluated.iter().filter_map(|made| made.video.as_ref());
        let frames = shown.map(|video| &video.frame);
        let frames = frames.filter(|frame| taken.insert(*frame)).cloned();
        let frames = frames.collect();
        Ok(Some(Sample {
            n,
            instant,
            module_time: clock.at.time,
            clock,
            evaluated,
            frames,
        }))
    }

    /// `made`, unless its `error` is above the greatest there may be.
    fn held<T>(&self, error: f64, made: T) -> Result<T, VisualError> {
        if error <= self.most_error {
            return Ok(made);
        }
        let most = self.context.max_temporal_error;
        let why = format!("it may be off by {error:e} s, and by {most:?} at most");
        Err(VisualError::NumericPrecisionLimit(why))
    }
}

/// Where a clock that is on is in the content it plays, and all of that.
type On = (Moment, Interval);

/// One sample while it is worked out. All but `evaluated` is by occurrence,
/// with one more for the clock of the root.
struct Run<'a> {
    of: &'a Prepared,
    n: u64,
    on: Vec<Option<On>>,
    phases: Vec<Option<f64>>,
    /// The output of each scalar node.
    values: Vec<Option<f64>>,
    seen: Vec<bool>,
    evaluated: Vec<Evaluated>,
}

type Scalars = Vec<(&'static str, f64)>;

impl<'a> Run<'a> {
    fn step(&self, at: usize) -> &'a Step {
        self.of.steps[at].as_ref().expect("only steps lead to one")
    }

    /// A clock something is reached on: nothing is inside a call that is off.
    fn on(&self, clock: usize) -> On {
        self.on[clock].expect("the clock is on")
    }

    /// `error` led by the frame and the node.
    fn refused(&self, at: usize, error: VisualError) -> VisualError {
        let place = self.of.ir.occurrences.get(at);
        let place = place.map_or("root".to_owned(), |occurrence| occurrence.place());
        error.at(&format!("sample {}: {place}", self.n))
    }

    /// Works out one node that has a picture, and returns the ones it takes.
    fn picture(&mut self, at: usize) -> Result<&'a [usize], VisualError> {
        let scalars = self.scalars(at)?;
        let Step {
            clock,
            pictures,
            does,
            ..
        } = self.step(at);
        let (when, _) = self.on(*clock);
        let time = when.time;
        let given = |input: &str| {
            let found = scalars.iter().find(|(name, _)| *name == input);
            found.map(|(_, value)| *value)
        };
        let number = |input: &str| given(input).expect("its kind lists it");
        let mut made = Evaluated::new(at, time);
        match does {
            Does::Call(call) => {
                let (start, clock) = (call.caller_start, &*call.clock);
                let inside = clock.sample_from(start, when);
                let error = |on: &Option<ClockSample>| on.map_or(0.0, |on| on.at.error);
                let inside = inside.and_then(|on| self.of.held(error(&on), on));
                let told = |e: VisualError| e.at(&clock.asked(time)).at("playbackMap");
                made.clock = inside.map_err(|e| self.refused(at, told(e)))?;
                made.clock_boundary_sensitive = when.is_near_end(start, clock);
                self.on[at] = made.clock.map(|inside| (inside.at, clock.span()));
                if made.clock.is_none() {
                    made.transparent = Some(Transparent::CallInactive);
                }
            }
            Does::Video(video) => {
                let shown = self.video(video, when);
                let told = |e: VisualError| e.at(&video.clock.asked(time)).at("leafTiming");
                made.video = shown.map_err(|e| self.refused(at, told(e)))?;
                made.clock_boundary_sensitive = when.is_near_end(video.module_start, &video.clock);
                if made.video.is_none() {
                    made.transparent = Some(Transparent::VideoInactive);
                }
            }
            Does::Window => {
                if !visible_in_window(number("phase"), number("start"), number("end")) {
                    made.transparent = Some(Transparent::WindowClosed);
                }
            }
            Does::Mask(mask, Some(size)) => {
                let mask = mask.over(number, *size);
                made.mask = Some(mask.map_err(|e| self.refused(at, e))?);
            }
            Does::Place => made.placements.extend(ItemPlacement::of_inputs(given)),
            Does::Ordered(placed) => made.placements.clone_from(placed),
            _ => {}
        }
        let open = made.transparent.is_none();
        made.scalars = scalars;
        self.evaluated.push(made);
        Ok(if open { pictures } else { &[] })
    }

    fn video(
        &self,
        video: &ResolvedVideo,
        when: Moment,
    ) -> Result<Option<VideoSample>, VisualError> {
        let (start, source, rate) = (video.module_start, video.clock.span(), video.rate()?);
        let Some(source_time) = wide_source_time(when.time, start, source, rate)? else {
            return Ok(None);
        };
        let error = grown(when.error, |e| e * rate.enclosure());
        let shown = self.of.held(error, Moment::new(source_time, error)?)?;
        let stream = video.stream();
        let evidence = &self.of.evidence[&stream];
        let ordinal = evidence.select(source_time)?;
        let (pts, start, end) = evidence.frame(ordinal);
        Ok(Some(VideoSample {
            source_time,
            error,
            boundary_sensitive: shown.is_near(start) || shown.is_near(end),
            frame: FrameRef { stream, ordinal },
            pts,
            start,
            end,
        }))
    }

    /// The scalar inputs of one node, after every node they come from. Those
    /// are kept on a list of their own: a chain of them may be long.
    fn scalars(&mut self, at: usize) -> Result<Scalars, VisualError> {
        let mut open = Vec::new();
        loop {
            let here = open.last().copied().unwrap_or(at);
            match self.ready(here)? {
                Err(source) => open.push(source),
                Ok(scalars) if open.is_empty() => return Ok(scalars),
                Ok(scalars) => {
                    let Step { clock, does, .. } = self.step(here);
                    let value = formula(does, &scalars).map_err(|e| {
                        let told = scalars
                            .iter()
                            .map(|(name, value)| format!("{name} {value:?}"));
                        let told: Vec<String> = told.collect();
                        self.refused(here, e.at(&format!("inputs {}", told.join(", "))))
                    });
                    self.values[here] = Some(value?);
                    let made = Evaluated::new(here, self.on(*clock).0.time);
                    self.evaluated.push(Evaluated { scalars, ..made });
                    open.pop();
                }
            }
        }
    }

    /// The scalar inputs of one node, or the first node one of them comes
    /// from that has no value yet. Each is held to what its kind takes, in
    /// order, though validation has proven that all of them fit.
    fn ready(&mut self, at: usize) -> Result<Result<Scalars, usize>, VisualError> {
        let inputs = &self.step(at).scalars;
        let mut scalars = Vec::with_capacity(inputs.len());
        for (input, numbers, feed) in inputs {
            let found = match *feed {
                Feed::Fixed(value) => {
                    scalars.push((*input, value));
                    continue;
                }
                Feed::Phase(clock) => self.phase(clock).map_err(|e| e.at("module phase")),
                Feed::Step(from) => match self.values[from] {
                    Some(value) => Ok(value),
                    None => return Ok(Err(from)),
                },
            };
            let value = found.and_then(|value| fits(value, numbers));
            let value = value.map_err(|e| self.refused(at, e.at(&format!("input {input}"))))?;
            scalars.push((*input, value));
        }
        Ok(Ok(scalars))
    }

    fn phase(&mut self, clock: usize) -> Result<f64, VisualError> {
        if let Some(known) = self.phases[clock] {
            return Ok(known);
        }
        let (at, content) = self.on(clock);
        let phase = module_phase(at.time, content)?;
        self.phases[clock] = Some(phase);
        Ok(phase)
    }
}

/// `value` if an input that takes `numbers` can have it.
pub(super) fn fits(value: f64, numbers: &Numbers) -> Result<f64, VisualError> {
    if !value.is_finite() {
        return Err(representability(format!("{value:?} is not finite")));
    }
    match numbers.lacks_at(value) {
        Some(lacks) => Err(invalid(format!("{value:?} is not {lacks}"))),
        None => Ok(value),
    }
}

impl Evaluated {
    fn new(occurrence: usize, module_time: Time128) -> Self {
        Evaluated {
            occurrence,
            module_time,
            clock: None,
            clock_boundary_sensitive: false,
            transparent: None,
            scalars: Vec::new(),
            placements: Vec::new(),
            video: None,
            mask: None,
        }
    }
}

/// What a scalar node makes of its inputs.
fn formula(does: &Does, scalars: &[(&str, f64)]) -> Result<f64, VisualError> {
    match (does, scalars) {
        (Does::MulAdd, &[(_, x), (_, gain), (_, offset)]) => Ok(mul_add([x, gain, offset])),
        (Does::Stagger, &[(_, phase), (_, index), (_, delay), (_, span)]) => {
            stagger_phase(phase, index, delay, span)
        }
        (Does::Curve(curve), &[(_, phase)]) => curve_value(&curve.keys, phase),
        _ => unreachable!("no other node makes a number"),
    }
}
