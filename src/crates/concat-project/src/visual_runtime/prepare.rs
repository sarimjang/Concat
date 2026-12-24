// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! One root invocation, checked once and then ready to be sampled.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use super::{
    Clock, ClockKind, ClockOwner, Decoder, Envelope2, InputSource, ItemPlacement, Occurrence,
    OutputRef, PROFILE_V3, PresentationEvidence, Ratio128, ResolvedCall, ResolvedCurve, ResolvedIr,
    ResolvedMask, ResolvedVideo, ScalarSource, StreamKey, Time128, VisualError, expand, invalid,
    representability, unresolved,
};
use crate::modules::{
    Binding, Definition, Limits, ModuleError, Numbers, OutputType, brief, path_identity,
    root_values, scalar_inputs, unknown, validate_definition,
};

/// What a module is sampled as. Another binding is another invocation of the
/// same definition.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleContext {
    /// Only [`super::PROFILE_V3`].
    pub profile: String,
    /// The output of the root definition to sample: a picture.
    pub output: String,
    /// A literal for each parameter of the root that is not to have its
    /// default.
    pub bindings: BTreeMap<String, Binding>,
    /// For nodes that draw at random, of which there are none yet.
    pub seed: u64,
    /// Where the module starts in output time. It may be negative, and is
    /// not moved to a frame.
    pub caller_placement: Time128,
    /// The clock of the root.
    pub playback_map: Envelope2,
    /// Frames in a second.
    pub output_rate: Ratio128,
    /// How far off, in seconds, any moment may be at most: from 0, for exact
    /// ones only, to [`default_temporal_error`].
    pub max_temporal_error: Time128,
    /// The width and height of the output, which are those of its surface.
    pub extent: [u32; 2],
}

/// What [`SampleContext::max_temporal_error`] is unless less is asked for.
pub fn default_temporal_error() -> Time128 {
    super::wt_ratio(1, 1_000_000)
}

/// A context with the definition and the evidence it is sampled from, all
/// checked. What a sample is follows from this and its number alone.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub(super) context: SampleContext,
    /// The greatest binary64 that is not above its `max_temporal_error`:
    /// made once, as it is asked for by every clock of every sample.
    pub(super) most_error: f64,
    pub(super) ir: ResolvedIr,
    pub(super) clock: Clock,
    pub(super) samples: Range<u64>,
    /// The step the output is the picture of.
    pub(super) output: usize,
    /// By occurrence; none for one the output does not use.
    pub(super) steps: Vec<Option<Step>>,
    pub(super) evidence: BTreeMap<StreamKey, PresentationEvidence>,
}

/// One occurrence with what it takes given by index, so that a sample
/// compares no names.
#[derive(Debug, Clone)]
pub(super) struct Step {
    /// The occurrence of the timed call whose clock it is on. That of the
    /// root is one past the last occurrence.
    pub(super) clock: usize,
    /// Its scalar inputs, in the order its kind lists them.
    pub(super) scalars: Vec<(&'static str, Numbers, Feed)>,
    /// The steps whose pictures it takes, in order. A picture from inside a
    /// timed call is that of the call, and so on inwards.
    pub(super) pictures: Vec<usize>,
    /// The size of the surface it draws on, if its kind has one.
    pub(super) surface: Option<[u32; 2]>,
    pub(super) does: Does,
}

/// Where a scalar input gets its value.
#[derive(Debug, Clone, Copy)]
pub(super) enum Feed {
    Fixed(f64),
    Step(usize),
    /// The module phase on that clock.
    Phase(usize),
}

/// What a step does apart from taking its inputs.
#[derive(Debug, Clone)]
pub(super) enum Does {
    MulAdd,
    Stagger,
    Curve(Arc<ResolvedCurve>),
    Call(ResolvedCall),
    Video(ResolvedVideo),
    Window,
    Mask(ResolvedMask, Option<(f64, f64)>),
    Place,
    Ordered(Vec<ItemPlacement>),
    List,
    /// The colour it has throughout.
    Rectangle([f64; 4]),
    Opacity,
    /// It has a picture, of which its inputs say everything, and that nothing
    /// draws yet.
    Undrawn,
}

impl ResolvedVideo {
    pub(super) fn stream(&self) -> StreamKey {
        StreamKey {
            blob_digest: self.blob_digest.clone(),
            stream_index: self.stream_index,
        }
    }

    /// Its speed, unless that is a curve, which nothing evaluates yet.
    pub(super) fn rate(&self) -> Result<Ratio128, VisualError> {
        let why = "leafTiming curveWideF64 cannot be sampled yet, only rateRational";
        match self.clock.kind {
            ClockKind::Rate { rate } => Ok(rate),
            ClockKind::Curve { .. } => Err(VisualError::UnsupportedCapability(why.to_owned())),
        }
    }
}

impl Prepared {
    /// Checks all of it, and refuses with the first fault: the profile, the
    /// definition, the output, the bindings, the clock, the output rate, the
    /// temporal error, the range of samples, the values the bindings lead to,
    /// the extent, and then, of the videos the output uses, their timing, that
    /// each has evidence, and that this covers all they play. Evidence of any
    /// other stream is left out.
    pub fn new(
        context: SampleContext,
        root: &Definition,
        resolver: &BTreeMap<String, Definition>,
        evidence: Vec<PresentationEvidence>,
        limits: &Limits,
    ) -> Result<Self, VisualError> {
        if context.profile != PROFILE_V3 {
            let why = format!("profile {}: only {PROFILE_V3}", brief(&context.profile));
            return Err(VisualError::UnsupportedCapability(why));
        }
        let module = VisualError::Module;
        let masks = validate_definition(root, resolver, limits)
            .map_err(module)?
            .masks;
        let output = root.outputs.iter().find(|o| o.id == context.output);
        let output = output.ok_or_else(|| module(unknown("output", &context.output)))?;
        let OutputType::Picture { .. } = output.ty else {
            let why = format!("output {} is not a picture", brief(&output.id));
            return Err(module(ModuleError::TypeMismatch(why)));
        };
        let values = root_values(root, resolver, limits, &context.bindings).map_err(module)?;
        let clock = context.playback_map.check(limits);
        let clock = clock.map_err(|e| module(e.at("playbackMap")))?;
        if context.output_rate.num() <= 0 {
            return Err(invalid("outputRate must be above 0"));
        }
        let (error, most) = (context.max_temporal_error, default_temporal_error());
        if error < Time128::ZERO || error > most {
            let why = format!("maxTemporalError {error:?} is not from 0 to {most:?}");
            return Err(invalid(why));
        }
        let samples = samples(&context, clock.duration())?;
        let ir = expand(root, resolver, masks, values)?;
        let picture = ir.outputs.get(&output.id);
        let (Some(InputSource::Picture { made_by, .. }), Some((width, height))) =
            (picture, ir.size_of(picture))
        else {
            return Err(unresolved(
                &output.id,
                "the output has no picture of a size",
            ));
        };
        let [w, h] = context.extent;
        if (f64::from(w), f64::from(h)) != (width, height) {
            let why = format!("extent {w} x {h} is not that of the output, {width} x {height}");
            return Err(invalid(why));
        }
        let compiled = Compile::new(&ir).run(made_by);
        let (output, steps) = compiled.ok_or_else(|| unresolved(&output.id, "it leads nowhere"))?;

        let videos = || {
            let steps = steps.iter().zip(&ir.occurrences);
            steps.filter_map(|(step, occurrence)| match &step.as_ref()?.does {
                Does::Video(video) => Some((video, occurrence)),
                _ => None,
            })
        };
        for (video, occurrence) in videos() {
            video.rate().map_err(|e| e.at(&occurrence.place()))?;
        }
        let mut given: BTreeMap<StreamKey, Vec<PresentationEvidence>> = BTreeMap::new();
        for one in evidence {
            given.entry(one.key.clone()).or_default().push(one);
        }
        let mut evidence = BTreeMap::new();
        for (video, occurrence) in videos() {
            let stream = video.stream();
            if evidence.contains_key(&stream) {
                continue;
            }
            let of = given.remove(&stream).unwrap_or_default();
            let [only] = <[_; 1]>::try_from(of).map_err(|of| {
                let (place, count) = (occurrence.place(), of.len());
                let why = format!("{place}: {stream} needs one piece of evidence, not {count}");
                VisualError::PresentationEvidence(why)
            })?;
            evidence.insert(stream, only);
        }
        for (video, occurrence) in videos() {
            let known = &evidence[&video.stream()];
            let end = video.clock.span().end();
            if end > known.coverage_end() {
                let (place, known) = (occurrence.place(), known.known());
                let why = format!("{place}: sourceSpan ends at {end:?}, and {known}");
                return Err(VisualError::Coverage(why));
            }
        }
        Ok(Prepared {
            most_error: context.max_temporal_error.enclosure().low,
            context,
            ir,
            clock,
            samples,
            output,
            steps,
            evidence,
        })
    }

    /// The context it was made from.
    pub fn context(&self) -> &SampleContext {
        &self.context
    }

    /// What a sample refers to by index.
    pub fn ir(&self) -> &ResolvedIr {
        &self.ir
    }

    /// Every output frame that falls inside the module. There may be none.
    pub fn samples(&self) -> Range<u64> {
        self.samples.clone()
    }

    /// Refuses any decoder for `stream` but the one its evidence is of.
    pub fn check_decoder(&self, stream: &StreamKey, decoder: Decoder) -> Result<(), VisualError> {
        match self.evidence.get(stream) {
            Some(known) if known.decoder == decoder => Ok(()),
            known => Err(VisualError::PresentationEvidence(format!(
                "{stream} was prepared for {:?}, not {decoder:?}: prepare it again",
                known.map(|known| known.decoder)
            ))),
        }
    }
}

impl Occurrence {
    /// How a message names it: by its identity, of which a very long id is
    /// cut short.
    pub(super) fn place(&self) -> String {
        let path: Vec<String> = self.path.iter().map(|id| brief(id).into_owned()).collect();
        format!("node {}", path_identity(&path, &brief(&self.node_id)))
    }
}

/// The output frames in `[placement, placement + duration)`.
fn samples(context: &SampleContext, duration: Time128) -> Result<Range<u64>, VisualError> {
    let (from, rate) = (context.caller_placement, context.output_rate);
    // The first frame that long after it starts, or later.
    let first_at = |after: Time128| {
        let at = from.checked_add(after)?.checked_mul_ratio(rate)?;
        let frame = -(-at.num()).div_euclid(at.den());
        let past = |_| representability(format!("frame {frame} is past what a u64 counts"));
        u64::try_from(frame.max(0)).map_err(past)
    };
    let place = |plus: &str| format!("callerPlacement {from:?}{plus} at outputRate {rate:?}");
    let first = first_at(Time128::ZERO).map_err(|e: VisualError| e.at(&place("")))?;
    let plus = format!(" plus duration {duration:?}");
    let end = first_at(duration).map_err(|e| e.at(&place(&plus)))?;
    Ok(first..end.max(first))
}

/// Follows a picture back to all it is made of. `None` anywhere below is a
/// name the IR does not have, which resolving it rules out.
struct Compile<'a> {
    ir: &'a ResolvedIr,
    index: BTreeMap<&'a str, usize>,
    /// Each timed call that is used -> the step whose picture it hands on.
    inside: BTreeMap<usize, usize>,
}

impl<'a> Compile<'a> {
    fn new(ir: &'a ResolvedIr) -> Self {
        let identities = ir.occurrences.iter().map(|o| o.identity.as_str());
        Compile {
            ir,
            index: identities.zip(0..).collect(),
            inside: BTreeMap::new(),
        }
    }

    fn run(mut self, output: &OutputRef) -> Option<(usize, Vec<Option<Step>>)> {
        let output = self.route(self.ir.occurrences.len(), output)?;
        let mut steps = vec![None; self.ir.occurrences.len()];
        let mut open = vec![output];
        while let Some(at) = open.pop() {
            if steps[at].is_none() {
                let step = self.step(at)?;
                open.extend(&step.pictures);
                open.extend(step.scalars.iter().filter_map(|(.., feed)| match feed {
                    Feed::Step(from) => Some(*from),
                    Feed::Fixed(_) | Feed::Phase(_) => None,
                }));
                steps[at] = Some(step);
            }
        }
        Some((output, steps))
    }

    fn clock(&self, owner: &ClockOwner) -> Option<usize> {
        match owner {
            ClockOwner::Root => Some(self.ir.occurrences.len()),
            ClockOwner::Call(call) => self.index.get(call.as_str()).copied(),
        }
    }

    /// What a node on `clock` takes a picture made by `made_by` from: that
    /// node, or the outermost of the timed calls it comes out of.
    fn route(&mut self, clock: usize, made_by: &OutputRef) -> Option<usize> {
        let mut at = *self.index.get(made_by.occurrence.as_str())?;
        loop {
            let call = self.clock(&self.ir.occurrences[at].clock)?;
            if call == clock {
                return Some(at);
            }
            // The clock of the root is not that of a call to go through.
            self.ir.occurrences.get(call)?;
            self.inside.insert(call, at);
            at = call;
        }
    }

    fn step(&mut self, at: usize) -> Option<Step> {
        let ir = self.ir;
        let Occurrence { identity, kind, .. } = &ir.occurrences[at];
        let clock = self.clock(&ir.occurrences[at].clock)?;
        let scalars = scalar_inputs(kind).map(|(input, numbers)| {
            let feed = match ir.effective_scalar(identity, input)? {
                ScalarSource::Fixed(value) => Feed::Fixed(*value),
                ScalarSource::Sampled(from) => {
                    Feed::Step(*self.index.get(from.occurrence.as_str())?)
                }
                ScalarSource::ModulePhase(owner) => Feed::Phase(self.clock(owner)?),
            };
            Some((input, numbers, feed))
        });
        let scalars = scalars.collect::<Option<_>>()?;
        let surface = match ir.input(identity, "surface") {
            Some(InputSource::Surface(surface)) => {
                let (width, height) = *ir.surfaces.get(surface)?;
                // Validation holds a side to whole px, of which there are few.
                Some([width as u32, height as u32])
            }
            _ => None,
        };
        let mut pictures = Vec::new();
        let mut take = |this: &mut Self, input: &str| {
            let InputSource::Picture { made_by, .. } = ir.input(identity, input)? else {
                return None;
            };
            pictures.push(this.route(clock, made_by)?);
            Some(())
        };
        let does = match kind.as_str() {
            "scalar.mulAdd" => Does::MulAdd,
            "phase.stagger" => Does::Stagger,
            "scalar.curve" => Does::Curve(ir.curves.get(identity)?.clone()),
            "shape.rectangle" => {
                let InputSource::Color(color) = ir.input(identity, "fill")? else {
                    return None;
                };
                Does::Rectangle(*color)
            }
            "text.basic" | "source.image" => Does::Undrawn,
            "source.video" => Does::Video(ir.videos.get(identity)?.clone()),
            "compound.timedCall" => {
                pictures.push(*self.inside.get(&at)?);
                Does::Call(ir.timed_calls.get(identity)?.clone())
            }
            "composite.list" => {
                for item in ir.lists.get(identity)? {
                    pictures.push(*self.index.get(item.place.as_str())?);
                }
                Does::List
            }
            "composite.ordered" => {
                let placed = ir.ordered.get(identity)?;
                for item in 0..placed.len() {
                    take(self, &format!("items[{item}]"))?;
                }
                Does::Ordered(placed.clone())
            }
            _ => {
                take(self, "picture")?;
                match kind.as_str() {
                    "visibility.window" => Does::Window,
                    "picture.place" => Does::Place,
                    "picture.opacity" => Does::Opacity,
                    "picture.shapeMask" => {
                        let size = ir.size_of(ir.input(identity, "picture"));
                        Does::Mask(*ir.masks.get(identity)?, size)
                    }
                    _ => Does::Undrawn,
                }
            }
        };
        Some(Step {
            clock,
            scalars,
            pictures,
            surface,
            does,
        })
    }
}
