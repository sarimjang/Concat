// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The flattened clip list becoming the engine's timeline.
//!
//! `flatten` turns the document into `ExportClip`s; this turns those into
//! a `concat_core::Timeline` plus the per-clip facts the decoders and the
//! compositor need that the engine's model has no field for. It is the
//! one place a document value stops being approximate: every time is
//! quantised to the frame grid here, and every chain, pass, size and mask
//! a clip renders with is decided here. `render` and the preview read
//! what this builds and never look at an `ExportClip` again.

use super::*;
use concat_vision::stabilize::{self, Correction, Motion};

/// The tint a highlighted cutout wears: the interface's accent, the same
/// lime the brushes and the selection are drawn in.
pub(crate) const HIGHLIGHT: [u8; 3] = [0xcb, 0xf5, 0x3f];

/// A cutout as the frame loop runs it: the masks, what to paint on them,
/// and how a decoded pixel finds its place in the source.
pub(crate) struct CutoutJob {
    pub(crate) store: MaskStore,
    pub(crate) cutout: Cutout,
    pub(crate) mapping: Mapping,
    /// The source's width over its height, for round brushes.
    pub(crate) aspect: f32,
}

impl CutoutJob {
    /// The job for a clip, or `None` when it has no cutout or no masks to
    /// cut with.
    /// `treated` says whether the frame the cut is given has the clip's
    /// crop and flips in it already: it has when they run in the decoder's
    /// chain, and not when the frame plan draws them (see
    /// [`planned_geometry`]); the mask is mapped onto the frame as it is.
    pub(crate) fn of(clip: &ExportClip, treated: bool) -> Option<CutoutJob> {
        let cutout = clip.cutout.clone()?;
        if clip.mask_dir.is_empty() {
            return None;
        }
        let aspect = match (clip.media_width, clip.media_height) {
            (Some(width), Some(height)) if width > 0 && height > 0 => width as f32 / height as f32,
            _ => 1.0,
        };
        Some(CutoutJob {
            store: MaskStore::open(Path::new(&clip.mask_dir)),
            cutout,
            mapping: Mapping {
                crop: clip
                    .crop
                    .filter(|_| treated)
                    .map(|edges| edges.map(|edge| edge as f32))
                    .unwrap_or([0.0; 4]),
                flip_h: clip.flip_h && treated,
                flip_v: clip.flip_v && treated,
            },
            aspect,
        })
    }

    /// The frame with its background gone, when the instant has a mask.
    /// `None` leaves the picture whole: an instant not analysed yet is
    /// shown as shot rather than not at all.
    pub(crate) fn cut(&self, frame: &Frame, source_time: Rational) -> Option<Frame> {
        let mask = self
            .store
            .resolved(source_time.as_f64(), &self.cutout, self.aspect)?;
        let mut out = frame.clone();
        concat_vision::cut(&mut out, &mask, &self.mapping);
        Some(out)
    }

    /// The frame whole, with what the cutout keeps tinted over it: the
    /// painting view. `None` as for `cut`.
    pub(crate) fn highlight(&self, frame: &Frame, source_time: Rational) -> Option<Frame> {
        let mask = self
            .store
            .resolved(source_time.as_f64(), &self.cutout, self.aspect)?;
        let mut out = frame.clone();
        concat_vision::highlight(&mut out, &mask, &self.mapping, HIGHLIGHT);
        Some(out)
    }
}

/// A stabilization as the frame loop runs it: the clip's correction for
/// every frame it shows, worked out once from the media's measured
/// movement and the clip's settings when the timeline is built. Nothing
/// is cached past that: the working out is a few milliseconds even for a
/// long clip, and a changed setting is a rebuilt timeline anyway.
pub(crate) struct StabilizeJob {
    correction: Correction,
}

impl StabilizeJob {
    /// The job for a clip, or `None` when it is not stabilized or its
    /// media's movement has not been measured.
    pub(crate) fn of(clip: &ExportClip) -> Option<StabilizeJob> {
        let settings = clip.stabilize?;
        if clip.kind != ClipKind::Video || clip.motion_dir.is_empty() {
            return None;
        }
        let motion = Motion::read(Path::new(&clip.motion_dir))?;
        // The same clamp the picture's own pacing applies; a curve's mean
        // is its speed.
        let speed = audio::clamp_speed(clip.speed);
        let range = (
            clip.source_start,
            clip.source_start + clip.duration.max(0.0) * speed,
        );
        let correction = stabilize::path::correct(
            &motion,
            range,
            speed,
            &stabilize::Settings {
                smoothness: settings.smoothness,
                max_zoom: settings.max_zoom,
                tripod: settings.tripod,
                keep_rotation: settings.keep_rotation,
            },
        );
        (!correction.is_empty()).then_some(StabilizeJob { correction })
    }

    /// The correction for the frame on screen at `source_time`, as the
    /// compositor takes it.
    pub(crate) fn warp_at(&self, source_time: Rational) -> concat_render::Warp {
        let map = self.correction.at(source_time.as_f64());
        concat_render::Warp {
            a: map.a as f32,
            b: map.b as f32,
            tx: map.tx as f32,
            ty: map.ty as f32,
        }
    }

    /// The zoom the clip is drawn at, `>= 1`.
    pub(crate) fn zoom(&self) -> f64 {
        self.correction.zoom
    }
}

/// An engine timeline plus the per-clip facts the decoders need that the
/// engine's model has no field for.
pub(crate) struct BuiltTimeline {
    pub(crate) timeline: Timeline,
    /// Clips that are stills: one-frame streams, decoded looping.
    pub(crate) stills: std::collections::HashSet<ClipId>,
    /// Contain-fitted decode size per clip, where the source's size is known.
    pub(crate) decode_sizes: HashMap<ClipId, (u32, u32)>,
    /// Each picture's track, so a treatment knows what lies beneath it.
    pub(crate) tracks: HashMap<ClipId, usize>,
    /// The crop and flips the frame plan draws. See [`planned_geometry`].
    pub(crate) geometry: HashMap<ClipId, PlannedGeometry>,
    /// The fades to a colour and wipes the frame plan draws, per clip.
    pub(crate) shapes: HashMap<ClipId, Vec<crate::TransitionShape>>,
    /// The levels the clip's file is read as, where the person has said.
    pub(crate) ranges: HashMap<ClipId, concat_media::ColorRange>,
    /// The clip's applied effects: the passes are resolved from them at
    /// each frame, because a knob with keys is worth something different
    /// each frame and the resolution is cheap.
    pub(crate) chains: HashMap<ClipId, Vec<AppliedFilter>>,
    /// A title's per-word reveal order, for the clips that have one -
    /// carried beside `chains` rather than inside it, since it is baked
    /// once by the host and never resolved per frame the way effects are.
    pub(crate) reveal_maps: HashMap<ClipId, Arc<RevealMap>>,
    /// The clip whose cutout is drawn tinted rather than cut, if one is.
    pub(crate) highlight: Option<ClipId>,
    /// The layers: treatments over the stack, by span.
    pub(crate) treatments: Vec<Treatment>,
    /// The packaged transitions over cuts, resolved before the timeline.
    pub(crate) transitions: Vec<TransitionSpan>,
    /// The clips whose background a mask takes away.
    pub(crate) cutouts: HashMap<ClipId, CutoutJob>,
    /// What fills the frame behind each picture that has a background; see
    /// [`crate::with_backdrops`].
    pub(crate) backdrops: HashMap<ClipId, crate::ExportBackdrop>,
    /// The clips whose camera shake is taken out.
    pub(crate) stabilized: HashMap<ClipId, StabilizeJob>,
}

/// A transition, as the compositor draws it: over `[start, end)`, the
/// stack beneath `track` drawn twice - as it is before the cut, `from`'s
/// clips in it and `to`'s left out, and as it is after, the other way
/// round - and the two combined through the package's two-input shader.
/// With no cut under it both sets are empty and the two pictures are the
/// same. A machine with no GPU dissolves between them instead.
#[derive(Clone, Debug)]
pub(crate) struct TransitionSpan {
    pub(crate) start: Rational,
    pub(crate) end: Rational,
    pub(crate) track: usize,
    pub(crate) id: String,
    pub(crate) params: BTreeMap<String, f64>,
    /// The outgoing side's clips: the clip before the cut and its stand-in
    /// after it. Filled in as the timeline is built.
    pub(crate) from: std::collections::HashSet<ClipId>,
    /// The incoming side's: the clip after the cut and its stand-in before.
    pub(crate) to: std::collections::HashSet<ClipId>,
}

impl TransitionSpan {
    pub(crate) fn covers(&self, time: Rational) -> bool {
        self.start <= time && time < self.end
    }

    /// How far through the cut `time` is, `0..=1`.
    pub(crate) fn progress(&self, time: Rational) -> f64 {
        let span = self.end.as_f64() - self.start.as_f64();
        if span <= 0.0 {
            return 1.0;
        }
        ((time.as_f64() - self.start.as_f64()) / span).clamp(0.0, 1.0)
    }
}

/// A layer clip, as the compositor needs it: when, over which tracks, what
/// effects, and how hard.
#[derive(Clone, Debug)]
pub(crate) struct Treatment {
    pub(crate) start: Rational,
    pub(crate) end: Rational,
    pub(crate) track: usize,
    /// The layer's applied effects, resolved to passes at each frame, so a
    /// keyed knob rides.
    pub(crate) effects: Vec<AppliedFilter>,
    pub(crate) strength: f32,
    pub(crate) ramp_in: f64,
    pub(crate) ramp_out: f64,
    /// The layer-mask over the output frame, or None for the whole frame.
    pub(crate) mask: Option<concat_core::mask::ShapeMask>,
    /// The keys on the mask's numbers, at the layer's own fraction.
    pub(crate) mask_keys: concat_core::animate::MaskTracks,
}

impl Treatment {
    pub(crate) fn covers(&self, time: Rational) -> bool {
        self.start <= time && time < self.end
    }

    /// The shader passes at `time`, each keyed knob at its value there. A
    /// layer is never a title, so it never carries a reveal map.
    pub(crate) fn passes_at(&self, time: Rational) -> Vec<ShaderPass> {
        Catalogue::builtin().shader_passes_at(&self.effects, self.fraction_at(time), None)
    }

    /// Where in the layer `time` falls, `0..=1`: what its keys are at.
    fn fraction_at(&self, time: Rational) -> f64 {
        let span = (self.end - self.start).as_f64();
        if span > 0.0 {
            ((time - self.start).as_f64() / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The layer-mask at `time`, its keyed numbers at their values there.
    pub(crate) fn mask_at(&self, time: Rational) -> Option<concat_core::mask::ShapeMask> {
        let mask = self.mask?;
        Some(self.mask_keys.mask_at(mask, self.fraction_at(time)))
    }

    /// The treatment as the compositor draws it at `time`. The export and
    /// the paused preview both plan a frame's treatments through here.
    pub(crate) fn planned_at(&self, time: Rational) -> PlannedTreatment {
        PlannedTreatment {
            track: self.track,
            effects: self.passes_at(time),
            strength: self.strength_at(time),
            mask: self.mask_at(time),
        }
    }

    /// How hard the treatment is applied at `time`: the strength, eased in
    /// and out over the ramps at either end.
    pub(crate) fn strength_at(&self, time: Rational) -> f32 {
        let at = time.as_f64() - self.start.as_f64();
        let left = self.end.as_f64() - time.as_f64();
        let mut ramp = 1.0_f64;
        if self.ramp_in > 0.0 && at < self.ramp_in {
            ramp = ramp.min(at / self.ramp_in);
        }
        if self.ramp_out > 0.0 && left < self.ramp_out {
            ramp = ramp.min(left / self.ramp_out);
        }
        (f64::from(self.strength) * ramp.clamp(0.0, 1.0)) as f32
    }
}

/// Converts the flattened clip list into an engine timeline.
pub(crate) fn build_timeline(
    request: &ExportRequest,
    rate: FrameRate,
    visible: &[&ExportClip],
    mut transitions: Vec<TransitionSpan>,
) -> BuiltTimeline {
    let mut timeline = Timeline::new(request.width, request.height, rate);
    timeline.canvas = request.canvas;
    let mut stills = std::collections::HashSet::new();
    let mut decode_sizes: HashMap<ClipId, (u32, u32)> = HashMap::new();
    let mut tracks_of: HashMap<ClipId, usize> = HashMap::new();
    let mut treatments: Vec<Treatment> = Vec::new();
    let mut geometry: HashMap<ClipId, PlannedGeometry> = HashMap::new();
    let mut shapes: HashMap<ClipId, Vec<crate::TransitionShape>> = HashMap::new();
    let mut ranges: HashMap<ClipId, concat_media::ColorRange> = HashMap::new();
    let mut chains: HashMap<ClipId, Vec<AppliedFilter>> = HashMap::new();
    let mut reveal_maps: HashMap<ClipId, Arc<RevealMap>> = HashMap::new();
    let mut cutouts: HashMap<ClipId, CutoutJob> = HashMap::new();
    let mut backdrops: HashMap<ClipId, crate::ExportBackdrop> = HashMap::new();
    let mut stabilized: HashMap<ClipId, StabilizeJob> = HashMap::new();
    let mut highlight: Option<ClipId> = None;

    let lanes = visible.iter().map(|clip| clip.track).max().unwrap_or(0) + 1;
    // A lane is one engine track per stacked picture it holds, bottom up,
    // so a lane with none above its first is the one track it always was.
    let mut stacked = vec![0_u8; lanes];
    for clip in visible {
        stacked[clip.track] = stacked[clip.track].max(clip.sublane);
    }
    let tracks: Vec<Vec<_>> = (0..lanes)
        .map(|index| {
            (0..=stacked[index])
                .map(|sub| {
                    let name = if sub == 0 {
                        format!("T{index}")
                    } else {
                        format!("T{index}.{sub}")
                    };
                    timeline.add_track(Track::new(name, TrackKind::Video))
                })
                .collect()
        })
        .collect();

    for clip in visible {
        // Quantise to the frame grid on the way in. The UI works in f64
        // seconds; the engine works in exact rationals, and this is the seam
        // where a value stops being approximate.
        let start = quantise_at(clip.start, rate, request.effect_time_offset);
        let duration = quantise(clip.duration, rate);
        if duration.is_zero() {
            continue;
        }

        // A layer has no pixels to decode: it is a treatment over the
        // stack, kept beside the timeline rather than in it.
        if clip.kind == ClipKind::Layer {
            let effects = shaded(&clip.effects);
            if !effects.is_empty() {
                treatments.push(Treatment {
                    start,
                    end: start + duration,
                    track: clip.track,
                    effects,
                    strength: clip.opacity.clamp(0.0, 1.0) as f32,
                    ramp_in: clip.fade_in.max(0.0),
                    ramp_out: clip.fade_out.max(0.0),
                    mask: clip.mask.map(|mask| mask.engine()),
                    mask_keys: animation_of(&clip.animation)
                        .map(|animation| animation.mask)
                        .unwrap_or_default(),
                });
            }
            continue;
        }

        let mut engine_clip = Clip::new(MediaRef::new(&clip.path), start, duration);
        engine_clip.source_start = quantise(clip.source_start, rate);
        engine_clip.hold = clip.hold;
        // The same clamp the audio path applies, so a 2x clip means the same
        // thing to picture and sound. A still has no meaningful rate.
        if clip.kind != ClipKind::Image {
            engine_clip.speed =
                Rational::approximate(audio::clamp_speed(clip.speed)).unwrap_or(Rational::ONE);
            engine_clip.retime = clip.retime();
        }
        engine_clip.animation = animation_of(&clip.animation);
        engine_clip.blend = concat_core::timeline::Blend::parse(&clip.blend);
        engine_clip.mask = clip.mask.map(|mask| mask.engine());
        engine_clip.overscan = overscan_of(clip);
        engine_clip.transform = Transform {
            scale: clip.scale,
            offset_x: clip.offset_x,
            offset_y: clip.offset_y,
            rotation: clip.rotation,
            stretch_x: clip.stretch_x,
            stretch_y: clip.stretch_y,
        };
        engine_clip.opacity = clip.opacity.clamp(0.0, 1.0) as f32;
        // Quantised like every other time: the ramp must land on the same
        // frame grid the overlap does, or the dissolve ends a frame early.
        engine_clip.video_fade_in = quantise(clip.video_fade_in, rate);

        if let Some(id) =
            timeline.add_clip(tracks[clip.track][usize::from(clip.sublane)], engine_clip)
        {
            // A stand-in is stacked where the clip it extends is.
            tracks_of.insert(id, clip.stack_at.unwrap_or(clip.track));
            for &(span, incoming) in &clip.roles {
                if let Some(span) = transitions.get_mut(span) {
                    if incoming {
                        span.to.insert(id);
                    } else {
                        span.from.insert(id);
                    }
                }
            }
            if clip.kind == ClipKind::Image {
                stills.insert(id);
            }
            let planned = planned_geometry(clip);
            let steadied = StabilizeJob::of(clip);
            if let Some(size) = fitted_size(request, clip, planned.is_some()) {
                // A stabilized picture is drawn larger by its zoom: decoded
                // that much larger too, up to the file's own size, so the
                // zoom costs no sharpness the file had.
                let size = match (&steadied, clip.media_width, clip.media_height) {
                    (Some(job), Some(width), Some(height)) if job.zoom() > 1.0 => {
                        let grow = job
                            .zoom()
                            .min(f64::from(width) / f64::from(size.0.max(1)))
                            .min(f64::from(height) / f64::from(size.1.max(1)))
                            .max(1.0);
                        (
                            ((f64::from(size.0) * grow).round() as u32).max(2) & !1,
                            ((f64::from(size.1) * grow).round() as u32).max(2) & !1,
                        )
                    }
                    _ => size,
                };
                decode_sizes.insert(id, size);
            }
            if let Some(job) = steadied {
                stabilized.insert(id, job);
            }
            if !clip.transition_shapes.is_empty() {
                shapes.insert(id, clip.transition_shapes.clone());
            }
            if let Some(planned) = planned {
                geometry.insert(id, planned);
            }
            if let Some(range) = clip.color_range {
                ranges.insert(id, crate::engine_range(range));
            }
            let effects = shaded(&clip.effects);
            if !effects.is_empty() {
                chains.insert(id, effects);
            }
            if let Some(map) = &clip.reveal_map {
                reveal_maps.insert(id, Arc::clone(map));
            }
            if let Some(job) = CutoutJob::of(clip, planned.is_none()) {
                cutouts.insert(id, job);
            }
            if clip.highlighted {
                highlight = Some(id);
            }
            if let Some(backdrop) = &clip.backdrop {
                backdrops.insert(id, backdrop.clone());
            }
        }
    }

    BuiltTimeline {
        timeline,
        stills,
        decode_sizes,
        tracks: tracks_of,
        treatments,
        transitions,
        geometry,
        shapes,
        ranges,
        chains,
        reveal_maps,
        cutouts,
        stabilized,
        highlight,
        backdrops,
    }
}

/// The crop and flips the frame plan draws for a clip.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct PlannedGeometry {
    pub(crate) crop: concat_render::Crop,
    pub(crate) flip_h: bool,
    pub(crate) flip_v: bool,
}

/// The crop and flips the frame plan draws for this clip, or `None` when
/// it has neither. The plan crops and flips the picture as it draws it,
/// before the clip's effects run over it: a vignette is centred on the
/// picture as cropped, a wipe on a mirrored clip still wipes the way the
/// frame is seen. A stabilized clip always has them drawn by the plan,
/// even when it has neither: its correction is of the whole picture as
/// shot, before any crop, so the decoder must hand over the whole of it.
pub(crate) fn planned_geometry(clip: &ExportClip) -> Option<PlannedGeometry> {
    let crop = clip
        .crop
        .map_or(concat_render::Crop::NONE, concat_render::Crop::of);
    let stabilized = clip.stabilize.is_some() && !clip.motion_dir.is_empty();
    if crop.is_none() && !clip.flip_h && !clip.flip_v && !stabilized {
        return None;
    }
    Some(PlannedGeometry {
        crop,
        flip_h: clip.flip_h,
        flip_v: clip.flip_v,
    })
}

/// The enabled entries of a chain whose package has a shader: the ones
/// resolved to passes each frame. A link to a package not installed here
/// draws nothing.
pub(crate) fn shaded(effects: &[AppliedFilter]) -> Vec<AppliedFilter> {
    let catalogue = Catalogue::builtin();
    effects
        .iter()
        .filter(|applied| {
            applied.enabled
                && catalogue
                    .get(&applied.id)
                    .is_some_and(|package| package.shader().is_some())
        })
        .cloned()
        .collect()
}

/// The engine's keys for a flattened clip's animation, or None for none.
pub(crate) fn animation_of(keys: &[ExportKey]) -> Option<Animation> {
    use concat_core::animate::{Ease, Key, Track};
    if keys.is_empty() {
        return None;
    }
    let mut tracks: [Vec<Key>; 13] = Default::default();
    for key in keys {
        let slot = match key.property.as_str() {
            "scale" => 0,
            "offsetX" => 1,
            "offsetY" => 2,
            "rotation" => 3,
            "opacity" => 4,
            "volume" => 5,
            "maskX" => 6,
            "maskY" => 7,
            "maskWidth" => 8,
            "maskHeight" => 9,
            "maskRotation" => 10,
            "maskRoundness" => 11,
            "maskFeather" => 12,
            _ => continue,
        };
        let [x1, y1, x2, y2] = key.ease;
        tracks[slot].push(Key {
            at: key.at,
            value: key.value,
            ease: Ease::new(x1, y1, x2, y2),
        });
    }
    let [
        scale,
        x,
        y,
        rotation,
        opacity,
        volume,
        mask_x,
        mask_y,
        mask_width,
        mask_height,
        mask_rotation,
        mask_roundness,
        mask_feather,
    ] = tracks;
    let animation = Animation {
        scale: Track::new(scale),
        offset_x: Track::new(x),
        offset_y: Track::new(y),
        rotation: Track::new(rotation),
        opacity: Track::new(opacity),
        volume: Track::new(volume),
        mask: concat_core::animate::MaskTracks {
            x: Track::new(mask_x),
            y: Track::new(mask_y),
            width: Track::new(mask_width),
            height: Track::new(mask_height),
            rotation: Track::new(mask_rotation),
            roundness: Track::new(mask_roundness),
            feather: Track::new(mask_feather),
        },
    };
    (!animation.is_empty()).then_some(animation)
}

/// The source's contain-fitted size inside the output frame, or `None` when
/// the UI never learnt the source's dimensions.
/// `whole` asks for the uncropped picture - the frame plan crops it - at
/// the scale that fits the part the crop keeps, so the kept part lands at
/// the same size either way and a crop costs no sharpness.
pub(crate) fn fitted_size(
    request: &ExportRequest,
    clip: &ExportClip,
    whole: bool,
) -> Option<(u32, u32)> {
    let source_width = clip.media_width.filter(|value| *value > 0)?;
    let source_height = clip.media_height.filter(|value| *value > 0)?;
    let (media_width, media_height) = (source_width, source_height);
    // What is left after the crop is what gets fitted.
    let (media_width, media_height) = match clip.crop {
        Some([left, top, right, bottom]) => (
            (f64::from(media_width) * (1.0 - left - right).max(0.1))
                .round()
                .max(2.0) as u32,
            (f64::from(media_height) * (1.0 - top - bottom).max(0.1))
                .round()
                .max(2.0) as u32,
        ),
        None => (media_width, media_height),
    };

    let fit = (f64::from(request.width) / f64::from(media_width))
        .min(f64::from(request.height) / f64::from(media_height))
        * overscan_of(clip);
    let (fit_width, fit_height) = if whole {
        (source_width, source_height)
    } else {
        (media_width, media_height)
    };
    let width = ((f64::from(fit_width) * fit).round() as u32).max(2);
    let height = ((f64::from(fit_height) * fit).round() as u32).max(2);
    // Even, because a decoder asked for an odd width may round it itself and
    // then every frame read is misaligned by a pixel's worth of bytes.
    Some((width & !1, height & !1))
}

/// The clip's overscan, held to what it can mean: one, or more for a
/// picture several frames across; a number that is not one is one.
fn overscan_of(clip: &ExportClip) -> f64 {
    if clip.overscan.is_finite() {
        clip.overscan.max(1.0)
    } else {
        1.0
    }
}

pub(crate) fn quantise(seconds: f64, rate: FrameRate) -> Rational {
    concat_project::source_map::quantise_video_time(seconds, rate)
}

/// Rebase a frame-grid timestamp without rounding a raw subtraction. Audio
/// keeps the raw local placement; video retains its original global grid.
pub(crate) fn quantise_at(seconds: f64, rate: FrameRate, origin: f64) -> Rational {
    concat_project::source_map::quantise_video_time_at(seconds, rate, origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::model::{Clip, ClipKind as ProjectClipKind, SpeedPoint};
    use concat_project::source_map::{
        quantise_video_time, quantise_video_time_at, video_source_at,
    };

    fn project_video_clip(
        id: &str,
        start: f64,
        duration: f64,
        source_start: f64,
        speed: f64,
        curve: Option<Vec<(f64, f64)>>,
    ) -> Clip {
        let mut clip = Clip::blank(id, "T1", ProjectClipKind::Video, id, start, duration);
        clip.source_start = source_start;
        clip.speed = speed;
        clip.speed_curve = curve.map(|pts| {
            pts.into_iter()
                .map(|(at, speed)| SpeedPoint {
                    at,
                    speed,
                    slope: None,
                })
                .collect()
        });
        clip
    }

    fn export_video_clip(clip: &Clip) -> ExportClip {
        ExportClip {
            path: "/m.mp4".to_owned(),
            source_start: clip.source_start,
            speed: clip.speed,
            speed_curve: clip
                .speed_curve
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|pt| (pt.at, pt.speed))
                .collect(),
            ..ExportClip::blank(ClipKind::Video, clip.start, clip.duration, 0)
        }
    }

    fn planned_source_at(export_clip: ExportClip, at: f64) -> f64 {
        let plan = preview_plan(
            &[export_clip],
            320,
            180,
            30,
            1,
            ColorSpace::Sdr,
            [0, 0, 0, 255],
        );
        let frame = plan_frame(&plan.built.timeline, quantise(at, FrameRate::THIRTY));
        frame.layers[0].source_time.as_f64()
    }

    #[test]
    // spectra-scenario: time-mapping / Shared video frame-grid quantisation matches export and resists non-finite inputs
    fn export_quantise_delegates_to_project_source_map() {
        for rate in [FrameRate::THIRTY, FrameRate::NTSC_30] {
            for t in [
                0.0,
                0.01,
                1.001,
                2.01,
                29.0 / 30.0,
                -3.0,
                f64::NAN,
                f64::INFINITY,
                1e300,
            ] {
                assert_eq!(quantise(t, rate), quantise_video_time(t, rate));
                assert_eq!(
                    quantise_at(t, rate, 0.02),
                    quantise_video_time_at(t, rate, 0.02)
                );
            }
        }
    }

    #[test]
    // spectra-scenario: time-mapping / Off-grid clips match video export frames through video_engine_clip and video_source_at
    // spectra-scenario: time-mapping / Off-grid clips match video export frames through video_engine_clip and video_source_at / Empirical off-grid 30 fps cases from concat-egy.3.15
    fn build_timeline_and_plan_frame_match_video_source_at_on_empirical_cases() {
        let cases = [
            ("constant", 2.01, 1.01, 0.0, 2.0, None, 2.5, 300_i64),
            (
                "up",
                0.0,
                1.01,
                0.0,
                2.0,
                Some(vec![(0.0, 1.0), (1.0, 3.0)]),
                29.0 / 30.0,
                570,
            ),
            (
                "down",
                0.0,
                1.01,
                0.0,
                8.05,
                Some(vec![(0.0, 16.0), (1.0, 0.1)]),
                29.0 / 30.0,
                2411,
            ),
            ("inpoint", 0.0, 1.0, 0.01, 1.0, None, 0.5, 150),
        ];
        for (name, start, dur, src_start, speed, curve, at, expected_id_300fps) in cases {
            let p_clip = project_video_clip(name, start, dur, src_start, speed, curve);
            let e_clip = export_video_clip(&p_clip);
            let export_src = planned_source_at(e_clip, at);
            let helper_src = video_source_at(&p_clip, at, FrameRate::THIRTY);
            assert!(
                (export_src - helper_src).abs() < 1e-12,
                "{name}: export {export_src} vs video_source_at {helper_src}"
            );
            let observed_id = (export_src * 300.0).floor() as i64;
            assert_eq!(observed_id, expected_id_300fps, "{name}");
        }

        // Aligned controls agree identically with export, video_source_at, and microsecond engine_clip.
        let aligned = [
            ("ctrl_constant", 2.0, 1.0, 2.0, None, 2.5),
            (
                "ctrl_up",
                0.0,
                1.0,
                2.0,
                Some(vec![(0.0, 1.0), (1.0, 3.0)]),
                29.0 / 30.0,
            ),
            (
                "ctrl_down",
                0.0,
                1.0,
                8.05,
                Some(vec![(0.0, 16.0), (1.0, 0.1)]),
                29.0 / 30.0,
            ),
        ];
        for (name, start, dur, speed, curve, at) in aligned {
            let p_clip = project_video_clip(name, start, dur, 0.0, speed, curve);
            let export_src = planned_source_at(export_video_clip(&p_clip), at);
            let video_src = video_source_at(&p_clip, at, FrameRate::THIRTY);
            let micro_exact_src = concat_project::source_map::engine_clip(&p_clip)
                .source_time_at(quantise(at, FrameRate::THIRTY))
                .expect("in span")
                .as_f64();
            assert!((export_src - video_src).abs() < 1e-12, "{name}");
            assert!(
                (export_src - micro_exact_src).abs() < 1e-12,
                "{name}: {export_src} vs {micro_exact_src}"
            );
        }
    }

    #[test]
    // spectra-scenario: time-mapping / Audio, editing and source-to-timeline API paths stay on microsecond timing
    fn audio_pieces_retains_unquantised_off_grid_timing() {
        let steady = ExportClip {
            path: "/a.wav".to_owned(),
            source_start: 0.01,
            speed: 2.0,
            ..ExportClip::blank(ClipKind::Audio, 2.01, 1.01, 0)
        };
        let pieces = audio_pieces(&steady);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].start, 2.01);
        assert_eq!(pieces[0].duration, 1.01);
        assert_eq!(pieces[0].source_start, 0.01);

        let curved = ExportClip {
            path: "/a.wav".to_owned(),
            source_start: 0.01,
            speed: 2.0,
            speed_curve: vec![(0.0, 1.0), (1.0, 3.0)],
            ..ExportClip::blank(ClipKind::Audio, 0.0, 1.01, 0)
        };
        let curved_pieces = audio_pieces(&curved);
        assert_eq!(curved_pieces.len(), 11);
        assert_eq!(curved_pieces[0].source_start, 0.01);
        let total_dur: f64 = curved_pieces.iter().map(|piece| piece.duration).sum();
        assert!((total_dur - 1.01).abs() < 1e-12, "{total_dur}");
    }
}
