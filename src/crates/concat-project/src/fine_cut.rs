// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only local fine cuts for a single original-speed video occurrence.

use crate::editing_profile::{Profile, Scope};
use crate::editing_recipes::{Anchor, Capabilities, Plan, Refusal};
use crate::editing_recipes::{Request, expand};
use crate::editing_rules::{CURRENT, Protection, Reason, Recipe, Rule};
use crate::model::Clip;
use crate::model::{
    ClipKind,
    ranges::{MAX_TIME, MIN_CLIP_DURATION},
};
use crate::source_map::engine_clip;
use crate::video_evidence::VideoEvidenceIndex;
use crate::video_evidence::Visibility;
use concat_core::Rational;

/// What was observed across one boundary, not an instruction to cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Confirmed clear on both sides of this boundary.
    Clear,
    /// A spoken word crosses the boundary.
    Word,
    /// Preserve the speaker's breath.
    Breath,
    /// No reliable observation.
    Unknown,
}
/// A transcript segment within the observed project version.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    /// Segment identifier, checked against the evidence.
    pub id: &'a str,
    /// Verified wording, never inferred from silence.
    pub words: &'a str,
}
/// Audio context for a requested comparison with the next input window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audio {
    /// Only the final mix is available.
    Mixed,
    /// Separate audio exists, but no transition has been verified.
    Separate,
}
/// One observation window; observed spans supply both boundaries.
pub struct Window<'a> {
    /// Evidence indexed from tick zero for this window.
    pub evidence: VideoEvidenceIndex,
    /// Incoming and outgoing boundary observations, in that order.
    pub edges: [Edge; 2],
    /// Optional transcript for comparing takes.
    pub line: Option<Line<'a>>,
    /// Request comparison with the following window, not a speech edit.
    pub compare_next: Option<Audio>,
}
/// Batch refusal. No partial candidates may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    /// Unresolved privacy: stop rather than pass the original through.
    Stop,
    /// A window cannot be placed unambiguously on this clip.
    Binding,
    /// Coverage or channel evidence is incomplete.
    Incomplete,
    /// The clip is not a supported original video cut.
    Clip,
}
/// Why this particular alternative must not be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Veto {
    /// Keep the actual refusal from the current recipe evaluation.
    Recipe(Refusal),
    /// The process would be visible for less than two seconds.
    TooBrief,
    /// The entry boundary cannot safely be split.
    Entry(Edge),
    /// The exit boundary cannot safely be split.
    Exit(Edge),
    /// A split would leave too little of the original clip.
    Sliver,
    /// Another window observes some of the same time.
    Overlap,
    /// Keep both sides of any requested retake comparison at 1x.
    Retake,
}
/// A hypothetical constant-rate alternative, even when vetoed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    /// Whole-number multiplier.
    pub speed: u8,
    /// Potential seconds saved, not credited if vetoed.
    pub saved: Rational,
    /// Controlling reason to keep this alternative out of the plan.
    pub veto: Option<Veto>,
}
/// Why a pair cannot be reviewed as a duplicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetakeVeto {
    /// No immediately following take at this cut.
    NotAdjacent,
    /// An observation blocks a clean boundary.
    UnsafeEdge,
    /// Both takes must be speech with no other protection.
    Protected,
    /// Missing, ambiguous or reused transcript identity.
    Transcript,
    /// Different wording is not evidence of equivalent meaning.
    Wording,
}
/// An option for human review only. All three retain the later take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewCut {
    /// Shorten the first take.
    Shorten,
    /// Omit the first take.
    RemoveFirst,
    /// Review a direct picture cut to the repeated take.
    Jump,
}
/// Why sound-first, sound-last and fade transitions are not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLimit {
    /// Only a combined mix is available.
    NoIndependentTrack,
    /// No verified operation for this join.
    Unverified,
}
/// Disposition of alternatives that discard source material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtherCuts {
    /// No trim or removal: retain all source content.
    Preserve,
    /// Requested comparison was inconclusive or unsafe.
    Refused(RetakeVeto),
    /// An exact repeat for discussion, not permission to edit.
    ReviewOnly {
        /// Verified first and second segment identifiers, in order.
        lines: [String; 2],
        /// Destructive options to inspect without acting on them.
        options: [ReviewCut; 3],
        /// A shared limitation for J cut, L cut and fade respectively.
        j_l_fade: AudioLimit,
    },
}
/// Comparison with the original (1x, zero seconds saved).
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Observed source and timeline bounds before any changes.
    pub anchor: Anchor,
    /// Hypothetical rates in ascending order.
    pub rates: [Rate; 3],
    /// Recommended multiplier; one means leave unchanged.
    pub speed: u8,
    /// Estimated savings of the recommendation only, in seconds.
    pub saved: Rational,
    /// The selected current recipe, absent at original speed.
    pub recipe: Option<Plan>,
    /// Review of potentially destructive alternatives, never commands.
    pub other: OtherCuts,
}

// An L4 pacing hypothesis, not a measured preference.
const MIN_PROCESS_SECONDS: Rational = Rational::from_int(2);

fn compare(
    profile: &Profile<'_>,
    clip: &Clip,
    caps: Capabilities,
    window: &Window<'_>,
    anchor: Anchor,
    guard: Option<Veto>,
) -> Result<Candidate, Block> {
    // Probe the same source endpoints under each constant speed. The probe
    // covers the full original duration so even the last source boundary
    // is strictly inside its half-open range at every faster rate.
    let mut probe = engine_clip(clip);
    let from = Rational::approximate(anchor.source.start).ok_or(Block::Binding)?;
    let to = Rational::approximate(anchor.source.end).ok_or(Block::Binding)?;
    let original = to - from;
    let mut chosen = (1, Rational::ZERO, None);
    let mut inspect = |speed| {
        probe.speed = Rational::from_int(i64::from(speed));
        let duration = probe.timeline_time_of(to).ok_or(Block::Binding)?
            - probe.timeline_time_of(from).ok_or(Block::Binding)?;
        let saved = original - duration;
        let request = Request {
            catalog: CURRENT,
            version: anchor.version,
            rule: Rule::Speed,
            recipe: Recipe::RetainWait(1),
            privacy_resolved: true,
            speed,
            demonstration: false,
            target: None,
        };
        let veto = match expand(profile, &window.evidence, request, caps) {
            Err(reason) => Some(Veto::Recipe(reason)),
            Ok(_) if guard.is_some() => guard,
            Ok(_) if duration < MIN_PROCESS_SECONDS => Some(Veto::TooBrief),
            Ok(plan) => {
                chosen = (speed, saved, Some(plan));
                None
            }
        };
        Ok(Rate { speed, saved, veto })
    };
    let rates = [inspect(2)?, inspect(3)?, inspect(5)?];
    let (speed, saved, recipe) = chosen;
    Ok(Candidate {
        anchor,
        rates,
        speed,
        saved,
        recipe,
        other: OtherCuts::Preserve,
    })
}

struct Bound {
    anchor: Anchor,
    guard: Option<Veto>,
    transcript_matches: bool,
}

fn bind(window: &Window<'_>, clip: &Clip, version: u32) -> Result<Bound, Block> {
    if !window.evidence.is_complete() {
        return Err(Block::Incomplete);
    }
    let engine = engine_clip(clip);
    let end = engine.start + engine.duration;
    let matches = |time, source| {
        let t = Rational::approximate(time).ok_or(Block::Binding)?;
        let s = Rational::approximate(source).ok_or(Block::Binding)?;
        let actual = if t == end {
            engine.source_start + engine.source_duration()
        } else {
            engine.source_time_at(t).ok_or(Block::Binding)?
        };
        if s != actual {
            return Err(Block::Binding);
        }
        Ok(t)
    };
    // Unlike a successful speed recipe, a protected observation has no
    // RC1 anchor. Validate it too: it still participates in overlap checks.
    let mut transcript_matches = window.line.is_some_and(|line| !line.id.trim().is_empty());
    let mut tick = 0;
    let mut anchor: Option<Anchor> = None;
    while let Some(&span) = window.evidence.spans_at(tick).first() {
        let source = span.source.as_ref().ok_or(Block::Binding)?;
        let timeline = span.timeline.ok_or(Block::Binding)?;
        if span.version != version
            || span.occurrence != clip.id
            || source.media != clip.media_id
            || span.retimed
            || span.visibility != Visibility::Visible
            || timeline.start < 0.
            || source.start < 0.
            || matches(timeline.start, source.start)? >= matches(timeline.end, source.end)?
        {
            return Err(Block::Binding);
        }
        if let Some(a) = &mut anchor {
            if a.source.end != source.start || a.timeline.end != timeline.start {
                return Err(Block::Binding);
            }
            a.source.end = source.end;
            a.timeline.end = timeline.end;
        } else {
            anchor = Some(Anchor {
                version,
                occurrence: clip.id.clone(),
                source: source.clone(),
                timeline,
            });
        }
        transcript_matches &= matches!(
            (window.line, span.transcript_refs.as_slice()),
            (Some(line), [id]) if id == line.id
        );
        tick = span.range.end;
    }
    let anchor = anchor.ok_or(Block::Binding)?;
    let t = anchor.timeline;
    let sliver = |seconds: f64| seconds != 0. && seconds <= MIN_CLIP_DURATION;
    let guard = (sliver(t.start - clip.start)
        || sliver(clip.start + clip.duration - t.end)
        || sliver(t.end - t.start))
    .then_some(Veto::Sliver);
    Ok(Bound {
        anchor,
        guard,
        transcript_matches,
    })
}

// A boundary belongs to both neighbours. A clear observation on one side
// must not override a crossing word, breath or uncertainty on the other.
// Use the same microsecond domain as engine_clip without changing anchors.
fn protect_edges(bounds: &mut [Bound], windows: &[Window<'_>]) -> Result<(), Block> {
    let mut unsafe_edges = std::collections::BTreeMap::new();
    let instant = |time| Rational::approximate(time).ok_or(Block::Binding);
    for (b, w) in bounds.iter().zip(windows) {
        let t = b.anchor.timeline;
        for (time, edge) in [t.start, t.end].into_iter().zip(w.edges) {
            if edge != Edge::Clear {
                unsafe_edges.entry(instant(time)?).or_insert(edge);
            }
        }
    }
    for b in bounds {
        let t = b.anchor.timeline;
        if let Some(&edge) = unsafe_edges.get(&instant(t.start)?) {
            b.guard = Some(Veto::Entry(edge));
        } else if let Some(&edge) = unsafe_edges.get(&instant(t.end)?) {
            b.guard = Some(Veto::Exit(edge));
        }
    }
    Ok(())
}

// Keep the farthest end, not just the previous end: nested observations
// must not hide a longer overlap. Leave the caller's ordering untouched.
fn protect_overlaps(bounds: &mut [Bound]) {
    let mut order: Vec<_> = (0..bounds.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        bounds[a]
            .anchor
            .timeline
            .start
            .total_cmp(&bounds[b].anchor.timeline.start)
    });
    let Some((&first, rest)) = order.split_first() else {
        return;
    };
    let mut far = first;
    for &i in rest {
        let last = bounds[far].anchor.timeline.end;
        let t = bounds[i].anchor.timeline;
        if t.start < last {
            bounds[i].guard = Some(Veto::Overlap);
            bounds[far].guard = Some(Veto::Overlap);
        } else if t.start > last && t.start - last <= MIN_CLIP_DURATION {
            bounds[i].guard.get_or_insert(Veto::Sliver);
            bounds[far].guard.get_or_insert(Veto::Sliver);
        }
        if t.end > last {
            far = i;
        }
    }
}

fn review_pair(
    audio: Audio,
    pair: &[Window<'_>],
    bounds: &[Bound],
    cuts: &[Candidate],
) -> Result<OtherCuts, RetakeVeto> {
    use RetakeVeto::*;
    if pair.len() < 2
        || cuts[0].anchor.timeline.end != cuts[1].anchor.timeline.start
        || cuts[0].anchor.source.end != cuts[1].anchor.source.start
    {
        return Err(NotAdjacent);
    }
    for i in 0..2 {
        if bounds[i].guard.is_some() {
            return Err(UnsafeEdge);
        }
        let s = pair[i].evidence.summary();
        // The controlling E0 reason alone could mask a lower-priority
        // protection (for example reading alongside speech).
        if cuts[i].rates[0].veto
            != Some(Veto::Recipe(Refusal::Advice(Reason::Protected(
                Protection::Speech,
            ))))
            || s.reading
            || s.deliberate_pause
            || s.consent
            || s.action
            || s.first_result
            || s.update
        {
            return Err(Protected);
        }
        if !bounds[i].transcript_matches {
            return Err(Transcript);
        }
    }
    let a = pair[0].line.ok_or(Transcript)?;
    let b = pair[1].line.ok_or(Transcript)?;
    if a.id == b.id {
        return Err(Transcript);
    }
    if a.words.trim().is_empty() || a.words.trim() != b.words.trim() {
        return Err(Wording);
    }
    Ok(OtherCuts::ReviewOnly {
        lines: [a.id.to_owned(), b.id.to_owned()],
        options: [ReviewCut::Shorten, ReviewCut::RemoveFirst, ReviewCut::Jump],
        j_l_fade: match audio {
            Audio::Mixed => AudioLimit::NoIndependentTrack,
            Audio::Separate => AudioLimit::Unverified,
        },
    })
}

/// Compare windows in input order without applying any of the alternatives.
/// An error invalidates the entire batch. The caller supplies a single
/// occurrence and the current evidence revision; there is no project I/O.
/// Privacy stops even an empty batch. For valid windows a recipe refusal
/// takes precedence over overlap, unsafe edges, slivers, retake review and
/// minimum process visibility, in that order.
pub fn plan(
    profile: &Profile<'_>,
    clip: &Clip,
    version: u32,
    privacy_resolved: bool,
    caps: Capabilities,
    windows: &[Window<'_>],
) -> Result<Vec<Candidate>, Block> {
    if !privacy_resolved || windows.iter().any(|w| w.evidence.summary().sensitive) {
        return Err(Block::Stop);
    }
    if windows.is_empty() {
        return Ok(Vec::new());
    }
    if clip.kind != ClipKind::Video
        || clip.speed != 1.
        || clip.speed_curve.is_some()
        || clip.id.trim().is_empty()
        || clip.media_id.trim().is_empty()
        || !(0.0..=MAX_TIME).contains(&clip.start)
        || !(0.0..=MAX_TIME).contains(&clip.source_start)
        || !(MIN_CLIP_DURATION..=MAX_TIME).contains(&clip.duration)
    {
        return Err(Block::Clip);
    }
    if matches!(profile.scope(),Scope::Segment(id) if id!=clip.id) {
        return Err(Block::Binding);
    }
    let mut bounds = windows
        .iter()
        .map(|w| bind(w, clip, version))
        .collect::<Result<Vec<_>, _>>()?;
    protect_edges(&mut bounds, windows)?;
    protect_overlaps(&mut bounds);
    let mut cuts = Vec::with_capacity(windows.len());
    let mut following = false;
    for (window, b) in windows.iter().zip(&bounds) {
        let reviewing = following || window.compare_next.is_some();
        let guard = b.guard.or(reviewing.then_some(Veto::Retake));
        cuts.push(compare(
            profile,
            clip,
            caps,
            window,
            b.anchor.clone(),
            guard,
        )?);
        following = window.compare_next.is_some();
    }
    for (i, window) in windows.iter().enumerate() {
        if let Some(audio) = window.compare_next {
            cuts[i].other = review_pair(audio, &windows[i..], &bounds[i..], &cuts[i..])
                .unwrap_or_else(OtherCuts::Refused);
        }
    }
    Ok(cuts)
}

#[cfg(test)]
mod tests;
