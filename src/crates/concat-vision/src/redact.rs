// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! From keyword matches on sampled pictures to the source-time spans a
//! redaction covers, and the report of where one could have been missed.
//!
//! Everything here is arithmetic on boxes and times: the boxes are
//! `media-source` px, the times `sourceTime` seconds. What found the text
//! and how sure it was arrives as numbers ([`Seen`]); this module never
//! looks at a picture, so it is tested with made-up sightings.

use serde::{Deserialize, Serialize};

pub use concat_project::mask_rect::MaskRect;

/// A box's score below this is not even a near miss.
pub const NEAR_MISS: f64 = 0.01;
/// A rule's default `minScore`.
pub const DEFAULT_MIN_SCORE: f64 = 0.05;
/// The most review entries a report carries.
pub const MAX_REVIEW: usize = 1_000;
/// The longest `hold` a rule may ask for, in seconds; also how far past a
/// span's ends text left in its region is followed for `textRemains`.
pub const MAX_HOLD: f64 = 600.0;
/// A rule's default `hold`, in seconds. 0: text left in a region after its
/// anchors are gone is, more often than not, the window that came after
/// (the user's verdicts on round 2); a span is carried over a missed sample
/// by `bridge`, which needs a match on both sides.
pub const DEFAULT_HOLD: f64 = 0.0;
/// The boxes of a span's latest match that must still stand where they
/// were for the span to be kept without a match (`persisted`).
pub const PERSIST_BOXES: usize = 3;
/// A rule's default `persist`, in seconds: 0, as `hold`.
pub const DEFAULT_PERSIST: f64 = 0.0;
/// The default most seconds between two matches of one span: a window
/// the recognizer misses for a few samples stays one span.
pub const DEFAULT_BRIDGE: f64 = 4.0;
/// How closely a box must sit on one of those to count as still standing.
pub const PERSIST_IOU: f64 = 0.5;

/// One edge of a region: px past the text box's same edge, or the frame's.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Edge {
    /// `media-source` px added to the text box's edge; negative is left or up.
    Px(f64),
    /// The frame's edge on that side: the string `"frame"`.
    Frame(FrameEdge),
}

/// The word `"frame"`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameEdge {
    /// The frame's edge.
    Frame,
}

impl Default for Edge {
    fn default() -> Edge {
        Edge::Px(0.0)
    }
}

/// How far a match's region reaches past its text box, side by side.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Region {
    /// Left edge.
    #[serde(default)]
    pub left: Edge,
    /// Top edge.
    #[serde(default)]
    pub top: Edge,
    /// Right edge.
    #[serde(default)]
    pub right: Edge,
    /// Bottom edge.
    #[serde(default)]
    pub bottom: Edge,
}

/// Another text that marks the same private area, with its own region.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    /// Spellings of one text, each two characters or more.
    pub keywords: Vec<String>,
    /// As the rule's.
    #[serde(default)]
    pub min_score: Option<f64>,
    /// As the rule's, from this text's box.
    #[serde(default)]
    pub region: Option<Region>,
    /// False: it only keeps one of the rule's spans going, never starts one.
    #[serde(default = "yes")]
    pub opens: bool,
}

fn yes() -> bool {
    true
}

fn default_hold() -> f64 {
    DEFAULT_HOLD
}

fn default_persist() -> f64 {
    DEFAULT_PERSIST
}

impl Anchor {
    /// The score a box needs to match.
    pub fn threshold(&self) -> f64 {
        self.min_score.unwrap_or(DEFAULT_MIN_SCORE)
    }
}

/// One keyword and what to cover when it is seen.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// The rule's name in spans and the report.
    pub id: String,
    /// Spellings of one keyword, each two characters or more.
    pub keywords: Vec<String>,
    /// The score a box needs to match; 0.05 when left out.
    #[serde(default)]
    pub min_score: Option<f64>,
    /// The region a match covers; the text box when left out.
    #[serde(default)]
    pub region: Option<Region>,
    /// More texts of the same private area, each with the region that
    /// reaches the same area from it: the span goes on while any is seen,
    /// so a heading scrolled off or covered does not end it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<Anchor>,
    /// Seconds a span is kept going after its last match with no box of
    /// that match standing, while some text is inside its last region
    /// (0 when left out, 0 to [`MAX_HOLD`]).
    #[serde(default = "default_hold")]
    pub hold: f64,
    /// Seconds after its last match a span is kept while three or more
    /// boxes of that match still stand where they were (`persisted`):
    /// a window over its keyword while its list stays (0 when left out, 0 to
    /// [`MAX_HOLD`]).
    #[serde(default = "default_persist")]
    pub persist: f64,
    /// A span whose first match scores below this starts one sample before
    /// the match, as every span does; a clearer first match starts it at the
    /// match, so the sample before, where a window laid over the area may
    /// still be on top, is not covered. Recognition is late in the first
    /// frames of a window that is fading in, and clear when it has come in
    /// whole. Left out, every span starts one sample before. 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_below: Option<f64>,
    /// A span whose last match scores at least this ends one microsecond
    /// before the next sample, instead of on it. The unseen interval stays
    /// covered, while the next sampled picture is not. A faint last match
    /// keeps the full safety margin. Left out, every span ends on the next
    /// sample. 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail_below: Option<f64>,
    /// Fit each match's region to the text in it; left out, the region is
    /// used as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<Fit>,
    /// How the regions of anchors seen on one sample combine.
    #[serde(default, skip_serializing_if = "Combine::is_union")]
    pub regions: Combine,
    /// Only text whose box's centre is inside this area, `media-source` px,
    /// matches the rule: one word in two layouts (a tile strip at the top,
    /// a grid at the side) is two rules. Left out, the whole frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<MaskRect>,
}

/// A region cut down to the text in it: the box around the matched anchors'
/// text and the text boxes that belong with them, `pad` px out on every
/// side, kept inside the region.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    /// Margin, px.
    pub pad: f64,
    /// Only text boxes whose left edge is this many px right of the
    /// region's left edge (within [`ROW_TOLERANCE`]): the rows of a list,
    /// not a window laid over it; the region is then cut only top and
    /// bottom, keeping its width. Left out, every box centred in the region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows_at: Option<f64>,
    /// Only text reached from the anchors through boxes at most this many
    /// px apart up or down: the list that goes on from them, not text
    /// further off. Left out, all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<f64>,
}

/// The IoU under which a new area ends a span of an intersected rule and
/// starts the next.
pub const FOLLOW_IOU: f64 = 0.8;

/// How far a row's left edge may be from `rowsAt`, px.
pub const ROW_TOLERANCE: f64 = 8.0;

/// How the regions of one rule's anchors seen together make one area.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Combine {
    /// The box around them: each region reaches part of the area.
    #[default]
    Union,
    /// Where they all agree: each region bounds the whole area from its
    /// anchor, so one seen alone covers it all and several seen together
    /// cut it to where it is, whatever the window's size.
    Intersect,
}

impl Combine {
    fn is_union(&self) -> bool {
        *self == Combine::Union
    }

    /// How much two regions of one area overlap: their IoU for a union;
    /// for an intersection, whose regions run from a whole envelope down
    /// to a fitted list, the share of the smaller one.
    fn overlap(self, a: MaskRect, b: MaskRect) -> f64 {
        match self {
            Combine::Union => iou(a, b),
            Combine::Intersect => contains_share(a, b),
        }
    }
}

impl Rule {
    /// The score a box needs to match the rule's own keyword.
    pub fn threshold(&self) -> f64 {
        self.min_score.unwrap_or(DEFAULT_MIN_SCORE)
    }

    /// Its anchors: its own keyword and region first, then `anchors`.
    pub fn all_anchors(&self) -> Vec<Anchor> {
        let own = Anchor {
            keywords: self.keywords.clone(),
            min_score: self.min_score,
            region: self.region,
            opens: true,
        };
        std::iter::once(own)
            .chain(self.anchors.iter().cloned())
            .collect()
    }

    /// Why this rule cannot be used, if it cannot.
    pub fn check(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err(
                "a rule's id is empty: name it, so spans can say which rule made them".to_owned(),
            );
        }
        if let Some(area) = self.inside
            && !(area.x0 < area.x1 && area.y0 < area.y1)
        {
            return Err(format!(
                "rule {:?} inside is {area:?}: x0 must be left of x1 and y0 above y1",
                self.id
            ));
        }
        for (name, value) in [("hold", self.hold), ("persist", self.persist)] {
            if !(0.0..=MAX_HOLD).contains(&value) {
                return Err(format!(
                    "rule {:?} {name} is {value}: it is seconds, from 0 to {MAX_HOLD}",
                    self.id
                ));
            }
        }
        for (name, below) in [
            ("leadBelow", self.lead_below),
            ("trailBelow", self.trail_below),
        ] {
            if let Some(below) = below
                && !(below > 0.0 && below <= 1.0)
            {
                return Err(format!(
                    "rule {:?} {name} is {below}: it is a score from 0 to 1, above 0",
                    self.id
                ));
            }
        }
        if let Some(fit) = self.fit {
            for (name, value) in [
                ("pad", Some(fit.pad)),
                ("rowsAt", fit.rows_at),
                ("gap", fit.gap),
            ] {
                if let Some(px) = value
                    && !(px.is_finite() && px >= 0.0)
                {
                    return Err(format!(
                        "rule {:?} fit {name} is {px}: it is px, 0 or more",
                        self.id
                    ));
                }
            }
        }
        for (index, anchor) in self.all_anchors().iter().enumerate() {
            let what = if index == 0 {
                format!("rule {:?}", self.id)
            } else {
                format!("rule {:?} anchor {index}", self.id)
            };
            if anchor.keywords.is_empty() {
                return Err(format!(
                    "{what} has no keywords: give one or more spellings"
                ));
            }
            if let Some(short) = anchor
                .keywords
                .iter()
                .find(|word| word.trim().chars().count() < 2)
            {
                return Err(format!(
                    "{what} keyword {short:?} is shorter than two characters: one character matches too much text"
                ));
            }
            let min = anchor.threshold();
            if !(min > 0.0 && min <= 1.0) {
                return Err(format!(
                    "{what} minScore is {min}: it is a score from 0 to 1, above 0"
                ));
            }
            for edge in anchor
                .region
                .iter()
                .flat_map(|r| [r.left, r.top, r.right, r.bottom])
            {
                if let Edge::Px(px) = edge
                    && !px.is_finite()
                {
                    return Err(format!("{what} region has an edge that is not a number"));
                }
            }
        }
        Ok(())
    }
}

/// Every rule's anchors in one list, each with its rule's index: the
/// order of [`Seen::scores`].
pub fn anchors(rules: &[Rule]) -> Vec<(usize, Anchor)> {
    rules
        .iter()
        .enumerate()
        .flat_map(|(index, rule)| rule.all_anchors().into_iter().map(move |a| (index, a)))
        .collect()
}

/// The region `rule` covers when its own keyword matches `text`, clamped
/// to a frame of `frame` px; None when nothing of it is left on the frame.
pub fn region_of(rule: &Rule, text: MaskRect, frame: (u32, u32)) -> Option<MaskRect> {
    place(rule.region, text, frame)
}

fn place(region: Option<Region>, text: MaskRect, frame: (u32, u32)) -> Option<MaskRect> {
    let region = region.unwrap_or_default();
    let (width, height) = (f64::from(frame.0), f64::from(frame.1));
    let edge = |edge: Edge, from: f64, frame_edge: f64| match edge {
        Edge::Px(px) => from + px,
        Edge::Frame(_) => frame_edge,
    };
    let rect = MaskRect {
        x0: edge(region.left, text.x0, 0.0).clamp(0.0, width),
        y0: edge(region.top, text.y0, 0.0).clamp(0.0, height),
        x1: edge(region.right, text.x1, width).clamp(0.0, width),
        y1: edge(region.bottom, text.y1, height).clamp(0.0, height),
    };
    (rect.x0 < rect.x1 && rect.y0 < rect.y1).then_some(rect)
}

/// A text box found on one sample, and its score for every anchor, in the
/// order of [`anchors`].
#[derive(Clone, PartialEq, Debug)]
pub struct Seen {
    /// The box, `media-source` px.
    pub rect: MaskRect,
    /// One score per anchor, 0..=1.
    pub scores: Vec<f64>,
}

/// How the matches are merged and the samples laid out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Seconds between samples.
    pub every: f64,
    /// The first sample's time.
    pub start: f64,
    /// Where the samples stop: no sample is at or after it.
    pub end: f64,
    /// The overlap a match needs with a span's last region to join it.
    pub iou: f64,
    /// The most seconds between two matches of one span.
    pub bridge: f64,
    /// The frame's size, px.
    pub frame: (u32, u32),
}

/// An unmatched stretch a span was joined across.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stretch {
    /// The first unmatched sample.
    pub from: f64,
    /// The last unmatched sample.
    pub to: f64,
}

/// A source-time span to redact.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    /// `s1`, `s2`, … in order of `sourceStart`.
    pub id: String,
    /// The rule that made it.
    pub rule: String,
    /// The sample before its first match.
    pub source_start: f64,
    /// The sample after its last match.
    pub source_end: f64,
    /// The union of its matches' regions, `media-source` px.
    pub rect: MaskRect,
    /// Samples that matched.
    pub hits: u32,
    /// Samples from its first match to its last.
    pub samples: u32,
    /// Its lowest match score.
    pub min_score: f64,
    /// Its mean match score.
    pub mean_score: f64,
    /// Unmatched stretches inside it.
    pub bridged: Vec<Stretch>,
    /// Stretches it was held over because text stayed inside its rect.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Stretch>,
    /// Stretches it was kept over because boxes of its last match stood.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub persisted: Vec<Stretch>,
}

/// What a review entry is about.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewKind {
    /// Before or after a span, no anchor but text inside its last region,
    /// from `at` to `to`.
    TextRemains,
    /// A box scored near a rule's minScore without reaching it.
    NearMiss,
    /// A span was joined across samples that did not match.
    Bridged,
    /// A match scored under twice its rule's minScore.
    LowScore,
    /// A rule matched nothing.
    NeverMatched,
    /// Samples that could not be decoded.
    DecodeFailed,
    /// A span was held over samples without its keyword, text still
    /// inside its rect.
    Held,
    /// A span was kept over samples with no match because boxes of its
    /// last match still stood.
    Persisted,
    /// A span went on while anchors it had matched were gone (`missing`):
    /// a heading scrolled off or covered, or one anchor handing over.
    AnchorLost,
}

/// One place a person or an agent should look.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// What it is.
    pub kind: ReviewKind,
    /// The first sample it is about; absent for `neverMatched`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    /// The last sample, when it runs over several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// The span it is next to or inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<String>,
    /// The rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The score: the highest for a near miss, the lowest for a low score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// The box or the span's rect, `media-source` px.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<MaskRect>,
    /// Text boxes inside the rect, for `textRemains`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxes: Option<u32>,
    /// For `anchorLost`: the anchors gone, by their first spelling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<Vec<String>>,
}

/// A rule's tally.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct RuleTally {
    /// The rule.
    pub id: String,
    /// Its matches.
    pub hits: u32,
    /// Its spans.
    pub spans: u32,
}

/// Where the redaction could have been missed.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Seconds between samples.
    pub every: f64,
    /// Samples taken.
    pub samples: u32,
    /// The first sample's time.
    pub start: f64,
    /// Where the samples stop.
    pub end: f64,
    /// How far a span's ends can be from where the text came or went:
    /// one sample either way, already added to every span.
    pub edge_uncertainty: f64,
    /// Text boxes recognized.
    pub recognized: u64,
    /// Text boxes whose recognition was reused from the sample before.
    pub reused: u64,
    /// Each rule's tally.
    pub rules: Vec<RuleTally>,
    /// Where to look, by time.
    pub review: Vec<Review>,
    /// Review entries were left out past [`MAX_REVIEW`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub review_truncated: bool,
    /// Review entries found.
    pub review_total: u32,
}

/// Spans and the report.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    /// By `sourceStart`.
    pub spans: Vec<Span>,
    /// The report.
    pub report: Report,
}

/// The overlap of two boxes over their union.
pub fn iou(a: MaskRect, b: MaskRect) -> f64 {
    let w = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0);
    let h = (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0);
    let inter = w * h;
    let area = |r: MaskRect| (r.x1 - r.x0).max(0.0) * (r.y1 - r.y0).max(0.0);
    let union = area(a) + area(b) - inter;
    if union > 0.0 { inter / union } else { 0.0 }
}

fn intersect(a: MaskRect, b: MaskRect) -> Option<MaskRect> {
    let r = MaskRect {
        x0: a.x0.max(b.x0),
        y0: a.y0.max(b.y0),
        x1: a.x1.min(b.x1),
        y1: a.y1.min(b.y1),
    };
    (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
}

/// The overlap of two boxes over the smaller one.
fn contains_share(a: MaskRect, b: MaskRect) -> f64 {
    let area = |r: MaskRect| (r.x1 - r.x0).max(0.0) * (r.y1 - r.y0).max(0.0);
    let small = area(a).min(area(b));
    match intersect(a, b) {
        Some(both) if small > 0.0 => area(both) / small,
        _ => 0.0,
    }
}

fn union(a: MaskRect, b: MaskRect) -> MaskRect {
    MaskRect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

fn centre(rect: MaskRect) -> (f64, f64) {
    ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0)
}

fn holds(of: MaskRect, (cx, cy): (f64, f64)) -> bool {
    cx >= of.x0 && cx <= of.x1 && cy >= of.y0 && cy <= of.y1
}

fn inside(rect: MaskRect, of: MaskRect) -> bool {
    holds(of, centre(rect))
}

/// `region` cut down by `fit` to the text that goes with `seeds`, the
/// matched anchors' boxes; `region` itself when there is none.
fn fitted(region: MaskRect, seeds: &[MaskRect], boxes: &[Seen], fit: Fit) -> MaskRect {
    let rows: Vec<MaskRect> = boxes
        .iter()
        .map(|seen| seen.rect)
        .filter(|rect| inside(*rect, region))
        .filter(|rect| {
            fit.rows_at
                .is_none_or(|at| (rect.x0 - (region.x0 + at)).abs() <= ROW_TOLERANCE)
        })
        .collect();
    let mut text = seeds
        .iter()
        .copied()
        .filter(|rect| inside(*rect, region))
        .reduce(union);
    let mut taken = vec![false; rows.len()];
    loop {
        let mut grew = false;
        for (row, done) in rows.iter().zip(taken.iter_mut()) {
            let near = match (text, fit.gap) {
                (None, _) | (_, None) => true,
                (Some(have), Some(gap)) => (row.y0 - have.y1).max(have.y0 - row.y1) <= gap,
            };
            if !*done && near {
                *done = true;
                grew = true;
                text = Some(text.map_or(*row, |have| union(have, *row)));
            }
        }
        if !grew {
            break;
        }
    }
    let Some(text) = text else {
        return region;
    };
    let pad = fit.pad;
    // A list keeps its column's width: a row's text ends anywhere, and
    // what is right-aligned in it (a time, a badge) is not a row.
    let across = fit.rows_at.is_none();
    MaskRect {
        x0: if across {
            (text.x0 - pad).max(region.x0)
        } else {
            region.x0
        },
        y0: (text.y0 - pad).max(region.y0),
        x1: if across {
            (text.x1 + pad).min(region.x1)
        } else {
            region.x1
        },
        y1: (text.y1 + pad).min(region.y1),
    }
}

/// Text inside a region from `from` to `to`, `boxes` of it on the sample
/// next to the span.
#[derive(Clone, Copy)]
struct Remains {
    from: f64,
    to: f64,
    boxes: u32,
}

/// A stretch of a span's matches without some anchors it had matched.
struct Lost {
    from: f64,
    to: f64,
    missing: Vec<usize>,
}

struct Open {
    rule: usize,
    first: f64,
    /// The best score of the first match.
    first_score: f64,
    /// The best score of the latest match.
    last_score: f64,
    last: f64,
    /// The latest sample that matched.
    matched: f64,
    last_region: MaskRect,
    rect: MaskRect,
    hits: u32,
    min: f64,
    sum: f64,
    bridged: Vec<Stretch>,
    held: Vec<Stretch>,
    persisted: Vec<Stretch>,
    /// Boxes inside `last_region` on the latest match.
    marks: Vec<MaskRect>,
    /// Anchors, by their index in [`anchors`], that matched this span.
    seen: Vec<usize>,
    lost: Vec<Lost>,
    /// Text inside the region on the samples before the first match.
    before: Option<Remains>,
    /// The same on the unmatched samples after the latest match; stays
    /// open after the span closes while the text stays.
    after: Option<Remains>,
    low: Vec<Review>,
    /// Ended by a change of area; closes on the next sample.
    ended: bool,
}

/// One sample's matches of one rule that overlap: one area, seen through
/// one or more anchors.
struct Cluster {
    rule: usize,
    region: MaskRect,
    /// The matched text boxes.
    texts: Vec<MaskRect>,
    anchors: Vec<usize>,
    score: f64,
    opens: bool,
}

/// A run of one kind of review entry, folded as samples go by.
struct Run {
    entry: Review,
    last: f64,
}

/// The text box centres of one sample.
type Centres = Vec<(f64, f64)>;

/// Merges sightings, sample by sample, into spans.
pub struct Merger {
    rules: Vec<Rule>,
    anchors: Vec<(usize, Anchor)>,
    settings: Settings,
    open: Vec<Open>,
    closed: Vec<Open>,
    /// Closed spans whose `after` text is still being followed.
    watching: Vec<usize>,
    hits: Vec<u32>,
    /// The latest samples' text box centres, newest last; None for one
    /// that could not be decoded.
    history: std::collections::VecDeque<(f64, Option<Centres>)>,
    /// How many samples `history` keeps: [`MAX_HOLD`] seconds of them.
    keep: usize,
    near: Vec<Run>,
    failed: Option<Run>,
    review: Vec<Review>,
    samples: u32,
}

/// Extends `run` by the sample at `time` with `inside` boxes in the region,
/// if it is the next sample, there is text, and it is within [`MAX_HOLD`]
/// of the span; says whether the run goes on.
fn follow(run: &mut Remains, time: f64, inside: u32, gap: f64) -> bool {
    let next = inside > 0 && run.boxes > 0 && time - run.to <= gap && time - run.from <= MAX_HOLD;
    if next {
        run.to = time;
    }
    next
}

impl Merger {
    /// A merger for `rules` over `settings`.
    pub fn new(rules: Vec<Rule>, settings: Settings) -> Merger {
        let keep = (MAX_HOLD / settings.every).ceil() as usize + 1;
        Merger {
            hits: vec![0; rules.len()],
            anchors: anchors(&rules),
            rules,
            settings,
            open: Vec::new(),
            closed: Vec::new(),
            watching: Vec::new(),
            history: std::collections::VecDeque::new(),
            keep,
            near: Vec::new(),
            failed: None,
            review: Vec::new(),
            samples: 0,
        }
    }

    fn count_inside(boxes: &[Seen], rect: MaskRect) -> u32 {
        boxes.iter().filter(|seen| inside(seen.rect, rect)).count() as u32
    }

    fn remember(&mut self, time: f64, boxes: Option<&[Seen]>) {
        while self.history.len() >= self.keep {
            self.history.pop_front();
        }
        self.history.push_back((
            time,
            boxes.map(|boxes| boxes.iter().map(|seen| centre(seen.rect)).collect()),
        ));
    }

    /// The sample at `time`: the boxes seen on it, or None when it could
    /// not be decoded. Samples come in time order.
    pub fn push(&mut self, time: f64, seen: Option<Vec<Seen>>) {
        self.samples += 1;
        let gap = self.settings.every * 1.5;
        let bridge = self.settings.bridge;
        let (still, done): (Vec<Open>, Vec<Open>) = std::mem::take(&mut self.open)
            .into_iter()
            .partition(|open| {
                let rule = &self.rules[open.rule];
                let keep = bridge.max(rule.hold).max(rule.persist);
                !open.ended && time - open.last <= keep + 1e-9
            });
        for open in done {
            if open.after.is_some_and(|run| run.boxes > 0) {
                self.watching.push(self.closed.len());
            }
            self.closed.push(open);
        }
        self.open = still;
        let Some(boxes) = seen else {
            match &mut self.failed {
                Some(run) if time - run.last <= gap => {
                    run.entry.to = Some(time);
                    run.last = time;
                }
                _ => {
                    if let Some(run) = self.failed.take() {
                        self.review.push(run.entry);
                    }
                    self.failed = Some(Run {
                        entry: Review::of(ReviewKind::DecodeFailed, time),
                        last: time,
                    });
                }
            }
            self.watching.clear();
            self.remember(time, None);
            return;
        };
        let mut clusters: Vec<Cluster> = Vec::new();
        for seen in &boxes {
            for index in 0..self.anchors.len() {
                let (rule, anchor) = &self.anchors[index];
                let (rule, threshold, opens) = (*rule, anchor.threshold(), anchor.opens);
                if let Some(area) = self.rules[rule].inside
                    && !holds(area, centre(seen.rect))
                {
                    continue;
                }
                let score = seen.scores.get(index).copied().unwrap_or(0.0);
                if score >= threshold {
                    let Some(region) = place(anchor.region, seen.rect, self.settings.frame) else {
                        continue;
                    };
                    self.hits[rule] += 1;
                    let combine = self.rules[rule].regions;
                    let iou_need = self.settings.iou;
                    match clusters.iter_mut().find(|cluster| {
                        cluster.rule == rule && combine.overlap(cluster.region, region) >= iou_need
                    }) {
                        Some(cluster) => {
                            cluster.region = match combine {
                                Combine::Union => union(cluster.region, region),
                                Combine::Intersect => {
                                    intersect(cluster.region, region).unwrap_or(cluster.region)
                                }
                            };
                            if !cluster.anchors.contains(&index) {
                                cluster.anchors.push(index);
                            }
                            cluster.score = cluster.score.max(score);
                            cluster.texts.push(seen.rect);
                            cluster.opens |= opens;
                        }
                        None => clusters.push(Cluster {
                            rule,
                            region,
                            texts: vec![seen.rect],
                            anchors: vec![index],
                            score,
                            opens,
                        }),
                    }
                } else if score >= NEAR_MISS {
                    self.near_miss(rule, time, seen.rect, score, gap);
                }
            }
        }
        for cluster in &mut clusters {
            if let Some(fit) = self.rules[cluster.rule].fit {
                cluster.region = fitted(cluster.region, &cluster.texts, &boxes, fit);
            }
        }
        let mut joined = vec![false; self.open.len()];
        for cluster in clusters {
            self.hit(cluster, time, &boxes, &mut joined, gap);
        }
        for (open, joined) in self.open.iter_mut().zip(&joined) {
            if *joined || open.last >= time {
                continue;
            }
            let inside = Self::count_inside(&boxes, open.last_region);
            if let Some(run) = &mut open.after {
                follow(run, time, inside, gap);
                continue;
            }
            let standing = open
                .marks
                .iter()
                .filter(|mark| {
                    boxes
                        .iter()
                        .any(|seen| iou(**mark, seen.rect) >= PERSIST_IOU)
                })
                .count();
            let Rule { hold, persist, .. } = self.rules[open.rule];
            let stretches = if standing >= PERSIST_BOXES && time - open.matched <= persist + 1e-9 {
                &mut open.persisted
            } else if hold > 0.0 && inside > 0 && time - open.matched <= hold + 1e-9 {
                &mut open.held
            } else {
                open.after = Some(Remains {
                    from: time,
                    to: time,
                    boxes: inside,
                });
                continue;
            };
            match stretches.last_mut() {
                Some(stretch) if time - stretch.to <= gap => stretch.to = time,
                _ => stretches.push(Stretch {
                    from: time,
                    to: time,
                }),
            }
            open.last = time;
        }
        let closed = &mut self.closed;
        self.watching.retain(|&index| {
            let open = &mut closed[index];
            let inside = Self::count_inside(&boxes, open.last_region);
            open.after
                .as_mut()
                .is_some_and(|run| follow(run, time, inside, gap))
        });
        self.remember(time, Some(&boxes));
    }

    fn hit(
        &mut self,
        cluster: Cluster,
        time: f64,
        boxes: &[Seen],
        joined: &mut Vec<bool>,
        gap: f64,
    ) {
        let Cluster {
            rule,
            region,
            anchors,
            score,
            opens,
            ..
        } = cluster;
        let best = self
            .open
            .iter()
            .enumerate()
            .filter(|(index, open)| {
                open.rule == rule
                    && !joined.get(*index).copied().unwrap_or(false)
                    && (open.after.is_none() || time - open.matched <= self.settings.bridge + 1e-9)
            })
            .map(|(index, open)| {
                (
                    index,
                    self.rules[rule].regions.overlap(open.last_region, region),
                )
            })
            .filter(|(_, overlap)| *overlap >= self.settings.iou)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let low_line = 2.0 * self.rules[rule].threshold();
        let marks: Vec<MaskRect> = boxes
            .iter()
            .filter(|seen| inside(seen.rect, region))
            .map(|seen| seen.rect)
            .collect();
        // A span of an intersected rule follows its area: when the area
        // changes (a window laid over the list, the window moved), the span
        // ends at this sample and a new one starts with the new area, the
        // two overlapping by a sample, instead of one growing to cover both.
        let best = match best {
            Some((index, _))
                if self.rules[rule].regions == Combine::Intersect
                    && iou(self.open[index].rect, region) < FOLLOW_IOU =>
            {
                joined[index] = true;
                let every = self.settings.every;
                let open = &mut self.open[index];
                if time - open.last > gap {
                    open.bridged.push(Stretch {
                        from: open.last + every,
                        to: time - every,
                    });
                }
                open.last = time - every;
                open.ended = true;
                self.start_span(rule, region, anchors, score, marks, time, gap, false);
                joined.push(true);
                return;
            }
            best => best,
        };
        match best {
            Some((index, _)) => {
                joined[index] = true;
                let open = &mut self.open[index];
                if time - open.last > gap {
                    open.bridged.push(Stretch {
                        from: open.last + self.settings.every,
                        to: time - self.settings.every,
                    });
                }
                let missing: Vec<usize> = open
                    .seen
                    .iter()
                    .copied()
                    .filter(|anchor| !anchors.contains(anchor))
                    .collect();
                if !missing.is_empty() {
                    match open.lost.last_mut() {
                        Some(lost) if time - lost.to <= self.settings.bridge + gap => {
                            lost.to = time;
                            for anchor in missing {
                                if !lost.missing.contains(&anchor) {
                                    lost.missing.push(anchor);
                                }
                            }
                        }
                        _ => open.lost.push(Lost {
                            from: time,
                            to: time,
                            missing,
                        }),
                    }
                }
                for anchor in anchors {
                    if !open.seen.contains(&anchor) {
                        open.seen.push(anchor);
                    }
                }
                open.last = time;
                open.matched = time;
                open.last_score = score;
                open.last_region = region;
                open.rect = union(open.rect, region);
                open.marks = marks;
                open.hits += 1;
                open.min = open.min.min(score);
                open.sum += score;
                open.after = None;
                if score < low_line {
                    fold_low(&mut open.low, time, score, gap);
                }
            }
            None if !opens => {}
            None => {
                self.start_span(rule, region, anchors, score, marks, time, gap, true);
                joined.push(true);
            }
        }
    }

    /// Opens a span of `rule` at its first match; `fresh` when no span of
    /// the same area ran up to it.
    #[allow(clippy::too_many_arguments)]
    fn start_span(
        &mut self,
        rule: usize,
        region: MaskRect,
        anchors: Vec<usize>,
        score: f64,
        marks: Vec<MaskRect>,
        time: f64,
        gap: f64,
        fresh: bool,
    ) {
        let low_line = 2.0 * self.rules[rule].threshold();
        {
            // A span starts at its first match: text inside the region
            // before it is only reported, as `before`, never covered,
            // since what was there may be another window.
            let mut before: Option<Remains> = None;
            for (at, centres) in self.history.iter().rev().filter(|_| fresh) {
                let Some(centres) = centres else { break };
                let inside = centres.iter().filter(|c| holds(region, **c)).count() as u32;
                if inside == 0 || time - at > MAX_HOLD + 1e-9 {
                    break;
                }
                let run = before.get_or_insert(Remains {
                    from: *at,
                    to: *at,
                    boxes: inside,
                });
                run.from = *at;
            }
            let mut low = Vec::new();
            if score < low_line {
                fold_low(&mut low, time, score, gap);
            }
            self.open.push(Open {
                rule,
                first: time,
                first_score: score,
                last_score: score,
                last: time,
                matched: time,
                last_region: region,
                rect: region,
                hits: 1,
                min: score,
                sum: score,
                bridged: Vec::new(),
                held: Vec::new(),
                persisted: Vec::new(),
                marks,
                seen: anchors,
                lost: Vec::new(),
                before,
                after: None,
                low,
                ended: false,
            });
        }
    }

    fn near_miss(&mut self, rule: usize, time: f64, rect: MaskRect, score: f64, gap: f64) {
        if let Some(run) = self.near.iter_mut().find(|run| {
            run.entry.rule.as_deref() == Some(self.rules[rule].id.as_str())
                && time - run.last <= gap
                && run.last < time
                && run.entry.rect.is_some_and(|r| iou(r, rect) >= 0.5)
        }) {
            run.entry.to = Some(time);
            run.last = time;
            run.entry.score = run.entry.score.map(|best| best.max(score));
            return;
        }
        let (stale, live): (Vec<Run>, Vec<Run>) = std::mem::take(&mut self.near)
            .into_iter()
            .partition(|run| time - run.last > gap);
        self.review.extend(stale.into_iter().map(|run| run.entry));
        self.near = live;
        let mut entry = Review::of(ReviewKind::NearMiss, time);
        entry.rule = Some(self.rules[rule].id.clone());
        entry.score = Some(score);
        entry.rect = Some(rect);
        self.near.push(Run { entry, last: time });
    }

    /// Ends the merge: `recognized` and `reused` are the recognizer's counts.
    pub fn finish(mut self, recognized: u64, reused: u64) -> Found {
        let Settings {
            every, start, end, ..
        } = self.settings;
        self.closed.append(&mut self.open);
        self.closed
            .sort_by(|a, b| a.first.total_cmp(&b.first).then(a.rule.cmp(&b.rule)));
        let mut review = std::mem::take(&mut self.review);
        review.extend(self.near.drain(..).map(|run| run.entry));
        review.extend(self.failed.take().map(|run| run.entry));
        let mut tallies: Vec<RuleTally> = self
            .rules
            .iter()
            .zip(&self.hits)
            .map(|(rule, &hits)| RuleTally {
                id: rule.id.clone(),
                hits,
                spans: 0,
            })
            .collect();
        let label = |anchor: usize| {
            self.anchors[anchor]
                .1
                .keywords
                .first()
                .cloned()
                .unwrap_or_default()
        };
        let isolated_starts: Vec<bool> = self
            .closed
            .iter()
            .enumerate()
            .map(|(index, open)| {
                !self.closed.iter().enumerate().any(|(other_index, other)| {
                    other_index != index
                        && other.rule == open.rule
                        && other.last < open.first
                        && other.last >= open.first - every * 1.5 - 1e-9
                })
            })
            .collect();
        let isolated_ends: Vec<bool> = self
            .closed
            .iter()
            .enumerate()
            .map(|(index, open)| {
                !self.closed.iter().enumerate().any(|(other_index, other)| {
                    other_index != index
                        && other.rule == open.rule
                        && other.first >= open.last - 1e-9
                        && other.first <= open.last + every * 1.5 + 1e-9
                })
            })
            .collect();
        let mut spans = Vec::with_capacity(self.closed.len());
        for (number, ((open, isolated_start), isolated_end)) in self
            .closed
            .into_iter()
            .zip(isolated_starts)
            .zip(isolated_ends)
            .enumerate()
        {
            let id = format!("s{}", number + 1);
            let rule = self.rules[open.rule].id.clone();
            tallies[open.rule].spans += 1;
            let span_review = |kind: ReviewKind, at: f64, to: f64| {
                let mut entry = Review::of(kind, at);
                entry.to = (to > at).then_some(to);
                entry.span = Some(id.clone());
                entry.rule = Some(rule.clone());
                entry
            };
            for run in open.before.into_iter().chain(open.after) {
                if run.boxes > 0 {
                    let mut entry = span_review(ReviewKind::TextRemains, run.from, run.to);
                    entry.boxes = Some(run.boxes);
                    entry.rect = Some(open.last_region);
                    review.push(entry);
                }
            }
            for (kind, stretches) in [
                (ReviewKind::Bridged, &open.bridged),
                (ReviewKind::Held, &open.held),
                (ReviewKind::Persisted, &open.persisted),
            ] {
                for stretch in stretches {
                    let mut entry = span_review(kind, stretch.from, stretch.to);
                    entry.to = Some(stretch.to);
                    review.push(entry);
                }
            }
            for lost in &open.lost {
                let mut entry = span_review(ReviewKind::AnchorLost, lost.from, lost.to);
                entry.missing = Some(lost.missing.iter().map(|&a| label(a)).collect());
                review.push(entry);
            }
            for low in open.low {
                let mut entry =
                    span_review(ReviewKind::LowScore, low.at.unwrap_or(open.first), 0.0);
                entry.to = low.to;
                entry.score = low.score;
                review.push(entry);
            }
            let lead = match self.rules[open.rule].lead_below {
                Some(below) if isolated_start && open.first_score >= below => 0.0,
                _ => every,
            };
            let trail = match self.rules[open.rule].trail_below {
                Some(below)
                    if isolated_end && open.last == open.matched && open.last_score >= below =>
                {
                    (every - 0.000_001).max(0.0)
                }
                _ => every,
            };
            spans.push(Span {
                rule,
                source_start: (open.first - lead).max(start),
                source_end: (open.last + trail).min(end),
                rect: open.rect,
                hits: open.hits,
                samples: ((open.last - open.first) / every).round() as u32 + 1,
                min_score: open.min,
                mean_score: open.sum / f64::from(open.hits),
                bridged: open.bridged,
                held: open.held,
                persisted: open.persisted,
                id,
            });
        }
        for tally in tallies.iter().filter(|tally| tally.hits == 0) {
            let mut entry = Review::of(ReviewKind::NeverMatched, start);
            entry.at = None;
            entry.rule = Some(tally.id.clone());
            review.push(entry);
        }
        review.sort_by(|a, b| {
            a.at.unwrap_or(f64::NEG_INFINITY)
                .total_cmp(&b.at.unwrap_or(f64::NEG_INFINITY))
        });
        let total = review.len();
        let truncated = total > MAX_REVIEW;
        review.truncate(MAX_REVIEW);
        Found {
            spans,
            report: Report {
                every,
                samples: self.samples,
                start,
                end,
                edge_uncertainty: every,
                recognized,
                reused,
                rules: tallies,
                review,
                review_truncated: truncated,
                review_total: total as u32,
            },
        }
    }
}

fn fold_low(runs: &mut Vec<Review>, time: f64, score: f64, gap: f64) {
    if let Some(last) = runs.last_mut()
        && time - last.to.or(last.at).unwrap_or(time) <= gap
    {
        last.to = Some(time);
        last.score = last.score.map(|low| low.min(score));
        return;
    }
    let mut entry = Review::of(ReviewKind::LowScore, time);
    entry.score = Some(score);
    runs.push(entry);
}

impl Review {
    fn of(kind: ReviewKind, at: f64) -> Review {
        Review {
            kind,
            at: Some(at),
            to: None,
            span: None,
            rule: None,
            score: None,
            rect: None,
            boxes: None,
            missing: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> MaskRect {
        MaskRect { x0, y0, x1, y1 }
    }

    fn rule(id: &str, region: Option<Region>) -> Rule {
        Rule {
            id: id.to_owned(),
            keywords: vec!["已釘選".to_owned()],
            min_score: None,
            region,
            anchors: Vec::new(),
            hold: 0.0,
            persist: DEFAULT_PERSIST,
            lead_below: None,
            trail_below: None,
            fit: None,
            regions: Combine::Union,
            inside: None,
        }
    }

    fn settings(end: f64) -> Settings {
        Settings {
            every: 0.5,
            start: 0.0,
            end,
            iou: 0.3,
            bridge: 2.0,
            frame: (1920, 1080),
        }
    }

    fn seen(r: MaskRect, score: f64) -> Seen {
        Seen {
            rect: r,
            scores: vec![score],
        }
    }

    fn run(rules: Vec<Rule>, settings: Settings, samples: &[(f64, Vec<Seen>)]) -> Found {
        let mut merger = Merger::new(rules, settings);
        let mut index = 0;
        let mut k = 0;
        loop {
            let time = settings.start + f64::from(k) * settings.every;
            if time >= settings.end {
                break;
            }
            let boxes = if index < samples.len() && (samples[index].0 - time).abs() < 1e-9 {
                index += 1;
                samples[index - 1].1.clone()
            } else {
                Vec::new()
            };
            merger.push(time, Some(boxes));
            k += 1;
        }
        merger.finish(0, 0)
    }

    #[test]
    fn a_region_moves_each_edge_or_takes_the_frames() {
        let codex = rule(
            "codex",
            Some(Region {
                left: Edge::Px(-150.0),
                top: Edge::Px(-100.0),
                right: Edge::Px(300.0),
                bottom: Edge::Px(530.0),
            }),
        );
        assert_eq!(
            region_of(&codex, rect(596.0, 391.0, 650.0, 421.0), (1920, 1080)),
            Some(rect(446.0, 291.0, 950.0, 951.0))
        );
        let line: Rule = serde_json::from_value(serde_json::json!({
            "id": "line", "keywords": ["搜尋聊天"],
            "region": {"left": -33, "top": "frame", "right": 1314, "bottom": 818}
        }))
        .unwrap();
        assert_eq!(
            region_of(&line, rect(534.0, 157.0, 662.0, 185.0), (1920, 1080)),
            Some(rect(501.0, 0.0, 1920.0, 1003.0))
        );
        assert_eq!(
            region_of(
                &rule("bare", None),
                rect(10.0, 20.0, 110.0, 50.0),
                (1920, 1080)
            ),
            Some(rect(10.0, 20.0, 110.0, 50.0))
        );
        let off = rule(
            "off",
            Some(Region {
                left: Edge::Px(5000.0),
                right: Edge::Px(5000.0),
                ..Region::default()
            }),
        );
        assert_eq!(
            region_of(&off, rect(10.0, 20.0, 110.0, 50.0), (1920, 1080)),
            None
        );
    }

    #[test]
    fn a_moving_box_splits_into_overlapping_spans() {
        let a = rect(0.0, 0.0, 100.0, 100.0);
        let b = rect(80.0, 80.0, 180.0, 180.0);
        assert!(iou(a, b) < 0.3);
        let found = run(
            vec![rule("r", None)],
            settings(10.0),
            &[
                (1.0, vec![seen(a, 0.9)]),
                (1.5, vec![seen(a, 0.9)]),
                (2.0, vec![seen(a, 0.9)]),
                (2.5, vec![seen(b, 0.9)]),
                (3.0, vec![seen(b, 0.9)]),
            ],
        );
        let spans: Vec<(f64, f64, MaskRect)> = found
            .spans
            .iter()
            .map(|s| (s.source_start, s.source_end, s.rect))
            .collect();
        assert_eq!(spans, vec![(0.5, 2.5, a), (2.0, 3.5, b)]);
        assert_eq!(found.spans[0].id, "s1");
        assert_eq!(found.spans[1].hits, 2);
    }

    #[test]
    fn a_one_sample_flicker_is_bridged_and_a_long_gap_splits() {
        let a = rect(0.0, 0.0, 100.0, 100.0);
        let mut samples: Vec<(f64, Vec<Seen>)> = (20..=40)
            .map(|k| f64::from(k) * 0.5)
            .filter(|&t| t != 15.0)
            .map(|t| (t, vec![seen(a, 0.8)]))
            .collect();
        samples.push((23.0, vec![seen(a, 0.8)]));
        let found = run(vec![rule("r", None)], settings(30.0), &samples);
        assert_eq!(
            found.spans.len(),
            2,
            "2.5 s past the last match is past bridge 2"
        );
        let first = &found.spans[0];
        assert_eq!((first.source_start, first.source_end), (9.5, 20.5));
        assert_eq!(
            first.bridged,
            vec![Stretch {
                from: 15.0,
                to: 15.0
            }]
        );
        assert_eq!(first.hits, 20);
        assert_eq!(first.samples, 21);
        assert_eq!(
            (found.spans[1].source_start, found.spans[1].source_end),
            (22.5, 23.5)
        );
        assert!(
            found
                .report
                .review
                .iter()
                .any(|r| r.kind == ReviewKind::Bridged
                    && r.at == Some(15.0)
                    && r.span.as_deref() == Some("s1"))
        );
    }

    #[test]
    fn every_match_lies_inside_its_span_and_ends_clamp_to_the_range() {
        let a = rect(0.0, 0.0, 100.0, 100.0);
        let found = run(
            vec![rule("r", None)],
            settings(2.0),
            &[(0.0, vec![seen(a, 0.9)]), (1.5, vec![seen(a, 0.9)])],
        );
        assert_eq!(found.spans.len(), 1);
        assert_eq!(
            (found.spans[0].source_start, found.spans[0].source_end),
            (0.0, 2.0)
        );
    }

    #[test]
    fn the_report_names_where_to_look() {
        let key = rect(100.0, 100.0, 160.0, 120.0);
        let list = rect(100.0, 130.0, 300.0, 150.0);
        let sidebar = rule(
            "sidebar",
            Some(Region {
                bottom: Edge::Px(200.0),
                right: Edge::Px(200.0),
                ..Region::default()
            }),
        );
        let mut merger = Merger::new(
            vec![sidebar, rule("never", None)],
            Settings {
                end: 10.0,
                ..settings(10.0)
            },
        );
        let two = |r: MaskRect, a: f64| Seen {
            rect: r,
            scores: vec![a, 0.0],
        };
        merger.push(0.0, Some(vec![two(list, 0.0)]));
        merger.push(0.5, Some(vec![two(key, 0.06), two(list, 0.0)]));
        merger.push(1.0, Some(vec![two(key, 0.9), two(list, 0.0)]));
        merger.push(
            1.5,
            Some(vec![
                two(list, 0.0),
                two(rect(900.0, 900.0, 960.0, 920.0), 0.02),
            ]),
        );
        merger.push(2.0, None);
        merger.push(2.5, None);
        for k in 6..20 {
            merger.push(f64::from(k) * 0.5, Some(Vec::new()));
        }
        let found = merger.finish(7, 3);
        let kinds: Vec<(ReviewKind, Option<f64>)> =
            found.report.review.iter().map(|r| (r.kind, r.at)).collect();
        assert_eq!(
            kinds,
            vec![
                (ReviewKind::NeverMatched, None),
                (ReviewKind::TextRemains, Some(0.0)),
                (ReviewKind::LowScore, Some(0.5)),
                (ReviewKind::NearMiss, Some(1.5)),
                (ReviewKind::TextRemains, Some(1.5)),
                (ReviewKind::DecodeFailed, Some(2.0)),
            ]
        );
        let remains = &found.report.review[4];
        assert_eq!(remains.boxes, Some(1));
        assert_eq!(remains.span.as_deref(), Some("s1"));
        assert_eq!(found.report.review[5].to, Some(2.5));
        assert_eq!(found.report.review[2].score, Some(0.06));
        assert_eq!(
            found.report.rules,
            vec![
                RuleTally {
                    id: "sidebar".into(),
                    hits: 2,
                    spans: 1
                },
                RuleTally {
                    id: "never".into(),
                    hits: 0,
                    spans: 0
                },
            ]
        );
        assert_eq!((found.report.recognized, found.report.reused), (7, 3));
        assert_eq!(found.report.samples, 20);
        assert!(!found.report.review_truncated);
    }

    #[test]
    fn a_held_span_lasts_while_text_stays_inside_it() {
        let heading = rect(100.0, 100.0, 160.0, 120.0);
        let item = rect(100.0, 130.0, 300.0, 150.0);
        let list = Region {
            bottom: Edge::Px(200.0),
            right: Edge::Px(200.0),
            ..Region::default()
        };
        let mut held = rule("list", Some(list));
        held.hold = 30.0;
        let mut plain = held.clone();
        plain.hold = 0.0;
        let samples = |k: u32| -> Vec<Seen> {
            let t = f64::from(k) * 0.5;
            let mut boxes = Vec::new();
            if (2.0..20.0).contains(&t) {
                boxes.push(seen(item, 0.0));
            }
            if (5.0..8.0).contains(&t) {
                boxes.push(seen(heading, 0.9));
            }
            boxes
        };
        let found_with = |rule: Rule| {
            let mut merger = Merger::new(vec![rule], settings(30.0));
            for k in 0..60 {
                merger.push(f64::from(k) * 0.5, Some(samples(k)));
            }
            merger.finish(0, 0)
        };
        let plain = found_with(plain);
        assert_eq!(
            (plain.spans[0].source_start, plain.spans[0].source_end),
            (4.5, 8.0)
        );
        assert!(
            plain.report.review.iter().any(
                |r| r.kind == ReviewKind::TextRemains && (r.at, r.to) == (Some(2.0), Some(4.5))
            )
        );
        let held = found_with(held);
        assert_eq!(held.spans.len(), 1);
        let span = &held.spans[0];
        assert_eq!(
            (span.source_start, span.source_end),
            (4.5, 20.0),
            "from the sample before the first match to the one after the text"
        );
        assert_eq!(
            span.held,
            vec![Stretch {
                from: 8.0,
                to: 19.5
            }],
            "text before the first match is not held: it may be another window"
        );
        let remains: Vec<_> = held
            .report
            .review
            .iter()
            .filter(|r| r.kind == ReviewKind::TextRemains)
            .map(|r| (r.at, r.to))
            .collect();
        assert_eq!(remains, vec![(Some(2.0), Some(4.5))]);
    }

    #[test]
    fn hold_still_applies_when_bridge_is_zero() {
        let box_ = rect(100.0, 100.0, 200.0, 130.0);
        let mut held_rule = rule("r", None);
        held_rule.hold = 2.0;
        let mut settings = settings(4.0);
        settings.bridge = 0.0;
        let found = run(
            vec![held_rule],
            settings,
            &[
                (1.0, vec![seen(box_, 0.9)]),
                (1.5, vec![seen(box_, 0.0)]),
                (2.0, vec![seen(box_, 0.0)]),
            ],
        );
        assert_eq!(found.spans[0].held, vec![Stretch { from: 1.5, to: 2.0 }]);

        let separated = run(
            vec![{
                let mut rule = rule("r", None);
                rule.hold = 2.0;
                rule
            }],
            settings,
            &[
                (1.0, vec![seen(box_, 0.9)]),
                (1.5, Vec::new()),
                (2.0, vec![seen(box_, 0.9)]),
            ],
        );
        assert_eq!(
            separated.spans.len(),
            2,
            "an empty gap is not hold or bridge"
        );
    }

    #[test]
    fn a_hold_stops_its_seconds_from_a_match_and_says_where_to_look() {
        let heading = rect(100.0, 100.0, 160.0, 120.0);
        let item = rect(100.0, 130.0, 300.0, 150.0);
        let found_with = |hold: f64| {
            let mut rule = rule(
                "list",
                Some(Region {
                    bottom: Edge::Px(200.0),
                    right: Edge::Px(200.0),
                    ..Region::default()
                }),
            );
            rule.hold = hold;
            let mut merger = Merger::new(vec![rule], settings(100.0));
            for k in 0..120 {
                let t = f64::from(k) * 0.5;
                let mut boxes = vec![seen(item, 0.0)];
                if t == 30.0 {
                    boxes.push(seen(heading, 0.9));
                }
                merger.push(t, Some(boxes));
            }
            merger.finish(0, 0)
        };
        let remains = |found: &Found| -> Vec<(Option<f64>, Option<f64>)> {
            found
                .report
                .review
                .iter()
                .filter(|r| r.kind == ReviewKind::TextRemains)
                .map(|r| (r.at, r.to))
                .collect()
        };
        let held = found_with(10.0);
        let span = &held.spans[0];
        assert_eq!((span.source_start, span.source_end), (29.5, 40.5));
        assert_eq!(
            span.held,
            vec![Stretch {
                from: 30.5,
                to: 40.0
            }]
        );
        assert_eq!(
            remains(&held),
            vec![(Some(0.0), Some(29.5)), (Some(40.5), Some(59.5))],
            "text is still there past the hold either way"
        );
        let plain = found_with(0.0);
        let span = &plain.spans[0];
        assert_eq!((span.source_start, span.source_end), (29.5, 30.5));
        assert!(span.held.is_empty());
        assert_eq!(
            remains(&plain),
            vec![(Some(0.0), Some(29.5)), (Some(30.5), Some(59.5))]
        );
    }

    #[test]
    fn a_hold_is_seconds_from_zero_to_its_cap() {
        let mut held = rule("list", None);
        held.hold = MAX_HOLD + 1.0;
        assert!(held.check().unwrap_err().contains("hold"));
        held.hold = -1.0;
        assert!(held.check().is_err());
        held.hold = MAX_HOLD;
        assert!(held.check().is_ok());
    }

    #[test]
    fn nothing_matched_makes_no_span() {
        let found = run(
            vec![rule("r", None)],
            settings(5.0),
            &[(1.0, vec![seen(rect(0.0, 0.0, 10.0, 10.0), 0.001)])],
        );
        assert!(found.spans.is_empty());
        assert_eq!(found.report.review.len(), 1);
        assert_eq!(found.report.review[0].kind, ReviewKind::NeverMatched);
    }

    #[test]
    fn the_review_stops_at_its_cap() {
        let mut merger = Merger::new(vec![rule("r", None)], settings(5000.0));
        for k in 0..2_400 {
            let time = f64::from(k) * 0.5;
            let boxes = if k % 2 == 0 {
                vec![seen(rect(0.0, 0.0, 10.0, 10.0), 0.02)]
            } else {
                Vec::new()
            };
            merger.push(time, Some(boxes));
        }
        let report = merger.finish(0, 0).report;
        assert_eq!(report.review.len(), MAX_REVIEW);
        assert!(report.review_truncated);
        assert_eq!(report.review_total, 1_201);
    }

    #[test]
    fn rules_are_checked() {
        let mut bad = rule("r", None);
        bad.keywords = vec!["已".to_owned()];
        assert!(bad.check().unwrap_err().contains("shorter than two"));
        bad.keywords.clear();
        assert!(bad.check().unwrap_err().contains("no keywords"));
        let mut low = rule("r", None);
        low.min_score = Some(0.0);
        assert!(low.check().unwrap_err().contains("minScore"));
        assert!(rule("r", None).check().is_ok());
    }

    #[test]
    fn clear_edge_matches_need_no_margin_and_unclear_ones_keep_it() {
        let clear = [(2.0, vec![seen(rect(100.0, 100.0, 200.0, 130.0), 0.9)])];
        let faint = [(2.0, vec![seen(rect(100.0, 100.0, 200.0, 130.0), 0.3)])];
        let mut below = rule("r", None);
        below.lead_below = Some(0.5);
        below.trail_below = Some(0.5);
        let span = |rules: Vec<Rule>, samples: &[(f64, Vec<Seen>)]| {
            let span = run(rules, settings(10.0), samples).spans.remove(0);
            (span.source_start, span.source_end)
        };
        assert_eq!(span(vec![rule("r", None)], &clear), (1.5, 2.5));
        assert_eq!(span(vec![below.clone()], &clear), (2.0, 2.499_999));
        assert_eq!(span(vec![below.clone()], &faint), (1.5, 2.5));
        let moving = [
            (2.0, vec![seen(rect(100.0, 100.0, 200.0, 130.0), 0.9)]),
            (2.5, vec![seen(rect(400.0, 100.0, 500.0, 130.0), 0.9)]),
        ];
        let spans = run(vec![below.clone()], settings(10.0), &moving).spans;
        assert_eq!((spans[0].source_start, spans[0].source_end), (2.0, 2.5));
        assert_eq!(
            (spans[1].source_start, spans[1].source_end),
            (2.0, 2.999_999)
        );
        assert!(below.check().is_ok());
        below.lead_below = Some(0.0);
        assert!(below.check().unwrap_err().contains("leadBelow"));
        below.lead_below = Some(0.5);
        below.trail_below = Some(0.0);
        assert!(below.check().unwrap_err().contains("trailBelow"));
    }

    /// A sidebar: its heading at the top, a footer at the bottom, and the
    /// regions that reach the same list from each.
    fn sidebar(opens: bool) -> Rule {
        serde_json::from_value(serde_json::json!({
            "id": "sidebar", "keywords": ["已釘選"], "hold": 0, "persist": 600,
            "region": {"left": -10, "top": -10, "right": 200, "bottom": 400},
            "anchors": [{"keywords": ["語音"], "opens": opens,
                         "region": {"left": -10, "top": -390, "right": 200, "bottom": 20}}]
        }))
        .unwrap()
    }

    const HEADING: MaskRect = MaskRect {
        x0: 100.0,
        y0: 100.0,
        x1: 160.0,
        y1: 120.0,
    };
    const FOOTER: MaskRect = MaskRect {
        x0: 100.0,
        y0: 490.0,
        x1: 160.0,
        y1: 510.0,
    };

    fn sight(r: MaskRect, scores: [f64; 2]) -> Seen {
        Seen {
            rect: r,
            scores: scores.to_vec(),
        }
    }

    fn push_all(rules: Vec<Rule>, end: f64, at: impl Fn(f64) -> Vec<Seen>) -> Found {
        let mut merger = Merger::new(rules, settings(end));
        let mut k = 0;
        while f64::from(k) * 0.5 < end {
            let t = f64::from(k) * 0.5;
            merger.push(t, Some(at(t)));
            k += 1;
        }
        merger.finish(0, 0)
    }

    #[test]
    fn another_anchor_keeps_a_span_while_its_heading_is_gone() {
        let found = push_all(vec![sidebar(true)], 30.0, |t| {
            let mut boxes = Vec::new();
            if t < 5.0 {
                boxes.push(sight(HEADING, [0.9, 0.0]));
            }
            if t < 20.0 {
                boxes.push(sight(FOOTER, [0.0, 0.9]));
            }
            boxes
        });
        assert_eq!(
            found.spans.len(),
            1,
            "both anchors on one sample make one span"
        );
        let span = &found.spans[0];
        assert_eq!((span.source_start, span.source_end), (0.0, 20.0));
        assert_eq!(span.hits, 40);
        assert_eq!(span.rect, rect(90.0, 90.0, 360.0, 530.0));
        let lost: Vec<_> = found
            .report
            .review
            .iter()
            .filter(|r| r.kind == ReviewKind::AnchorLost)
            .map(|r| (r.at, r.to, r.missing.clone()))
            .collect();
        assert_eq!(
            lost,
            vec![(Some(5.0), Some(19.5), Some(vec!["已釘選".to_owned()]))],
            "the heading gone while the footer keeps the span is where to look"
        );
        assert_eq!(found.report.rules[0].hits, 50);
    }

    #[test]
    fn an_anchor_that_does_not_open_only_keeps_a_span_going() {
        let found = push_all(vec![sidebar(false)], 30.0, |t| {
            let mut boxes = Vec::new();
            if (10.0..12.0).contains(&t) {
                boxes.push(sight(HEADING, [0.9, 0.0]));
            }
            if t < 20.0 {
                boxes.push(sight(FOOTER, [0.0, 0.9]));
            }
            boxes
        });
        let spans: Vec<(f64, f64)> = found
            .spans
            .iter()
            .map(|s| (s.source_start, s.source_end))
            .collect();
        assert_eq!(
            spans,
            vec![(9.5, 20.0)],
            "the footer alone before 10 s opens nothing"
        );
    }

    #[test]
    fn boxes_left_standing_keep_a_span_and_moving_ones_do_not() {
        let item = |k: u32, y: f64| {
            rect(
                100.0,
                y + 30.0 * f64::from(k),
                300.0,
                y + 20.0 + 30.0 * f64::from(k),
            )
        };
        let found = push_all(vec![sidebar(true)], 60.0, |t| {
            let mut boxes = Vec::new();
            if t < 5.0 {
                boxes.push(sight(HEADING, [0.9, 0.0]));
            }
            let top = if t < 30.0 { 130.0 } else { 145.0 };
            for k in 0..4 {
                if t < 5.0 || k > 0 {
                    boxes.push(sight(item(k, top), [0.0, 0.0]));
                }
            }
            boxes
        });
        assert_eq!(found.spans.len(), 1);
        let span = &found.spans[0];
        assert_eq!(
            span.persisted,
            vec![Stretch {
                from: 5.0,
                to: 29.5
            }],
            "three list rows stand where they were while the heading is covered"
        );
        assert_eq!(span.source_end, 30.0);
        let kinds: Vec<(ReviewKind, Option<f64>, Option<f64>)> = found
            .report
            .review
            .iter()
            .map(|r| (r.kind, r.at, r.to))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (ReviewKind::Persisted, Some(5.0), Some(29.5)),
                (ReviewKind::TextRemains, Some(30.0), Some(59.5)),
            ],
            "once the rows move, the text left in the region is followed to the end"
        );
    }

    fn rows(top: f64) -> Vec<Seen> {
        (0..4)
            .map(|k| {
                let y = top + 30.0 * f64::from(k);
                sight(rect(100.0, y, 300.0, y + 20.0), [0.0, 0.0])
            })
            .collect()
    }

    #[test]
    fn standing_boxes_keep_a_span_only_for_its_persist_seconds() {
        let mut short = sidebar(true);
        short.persist = 10.0;
        let found = push_all(vec![short], 60.0, |t| {
            let mut boxes = rows(130.0);
            if t < 5.0 {
                boxes.push(sight(HEADING, [0.9, 0.0]));
            }
            boxes
        });
        let span = &found.spans[0];
        assert_eq!(
            span.persisted,
            vec![Stretch {
                from: 5.0,
                to: 14.5
            }],
            "ten seconds from the last match, though the rows stand to the end"
        );
        assert_eq!(span.source_end, 15.0);
        let mut off = sidebar(true);
        off.persist = 0.0;
        let found = push_all(vec![off], 60.0, |t| {
            let mut boxes = rows(130.0);
            if t < 5.0 {
                boxes.push(sight(HEADING, [0.9, 0.0]));
            }
            boxes
        });
        assert!(found.spans[0].persisted.is_empty());
        assert_eq!(found.spans[0].source_end, 5.0);
    }

    #[test]
    fn a_fitted_region_shrinks_to_the_text_inside_it() {
        let mut fitted = sidebar(true);
        fitted.fit = Some(Fit {
            pad: 8.0,
            rows_at: None,
            gap: None,
        });
        let found = push_all(vec![fitted.clone()], 10.0, |_| {
            let mut boxes = rows(130.0);
            boxes.push(sight(HEADING, [0.9, 0.0]));
            boxes.push(sight(rect(1000.0, 130.0, 1100.0, 150.0), [0.0, 0.0]));
            boxes
        });
        assert_eq!(
            found.spans[0].rect,
            rect(92.0, 92.0, 308.0, 248.0),
            "the heading and the rows, 8 px out; the box outside the region is not taken"
        );
        let wide = push_all(vec![sidebar(true)], 10.0, |_| {
            let mut boxes = rows(130.0);
            boxes.push(sight(HEADING, [0.9, 0.0]));
            boxes
        });
        assert_eq!(wide.spans[0].rect, rect(90.0, 90.0, 360.0, 520.0));
        fitted.fit = Some(Fit {
            pad: -1.0,
            rows_at: None,
            gap: None,
        });
        assert!(fitted.check().unwrap_err().contains("fit pad"));
        fitted.fit = None;
        fitted.persist = MAX_HOLD + 1.0;
        assert!(fitted.check().unwrap_err().contains("persist"));
    }

    #[test]
    fn a_fit_on_rows_leaves_out_a_window_laid_over_the_list() {
        let mut rows_only = sidebar(true);
        rows_only.fit = Some(Fit {
            pad: 10.0,
            rows_at: Some(20.0),
            gap: Some(40.0),
        });
        let found = push_all(vec![rows_only], 5.0, |_| {
            let mut boxes = vec![sight(FOOTER, [0.0, 0.9])];
            for k in 0..3 {
                let y = 400.0 + 30.0 * f64::from(k);
                boxes.push(sight(rect(110.0, y, 300.0, y + 20.0), [0.0, 0.0]));
            }
            boxes.push(sight(rect(150.0, 368.0, 330.0, 388.0), [0.0, 0.0]));
            boxes.push(sight(rect(112.0, 200.0, 250.0, 220.0), [0.0, 0.0]));
            boxes
        });
        assert_eq!(
            found.spans[0].rect,
            rect(90.0, 390.0, 360.0, 520.0),
            "the column's width, from the rows that go on from the footer; not a window's text off the rows' edge, nor a row 160 px away"
        );
    }

    #[test]
    fn a_rule_inside_an_area_reads_only_text_there() {
        let strip: Rule = serde_json::from_value(serde_json::json!({
            "id": "tiles", "keywords": ["已釘選"],
            "inside": {"x0": 0, "y0": 0, "x1": 1920, "y1": 500},
            "region": {"left": -50, "top": -50, "right": 50, "bottom": 50}
        }))
        .unwrap();
        let low = rect(100.0, 700.0, 160.0, 720.0);
        let found = push_all(vec![strip.clone()], 5.0, |t| {
            if t < 2.5 {
                vec![sight(HEADING, [0.9, 0.0])]
            } else {
                vec![sight(low, [0.9, 0.0])]
            }
        });
        let parts: Vec<_> = found
            .spans
            .iter()
            .map(|span| (span.source_start, span.source_end, span.rect))
            .collect();
        assert_eq!(
            parts,
            vec![(0.0, 2.5, rect(50.0, 50.0, 210.0, 170.0))],
            "the same word lower down is another layout, read by another rule"
        );
        let mut outside = strip;
        outside.inside = Some(rect(0.0, 0.0, 1920.0, -1.0));
        assert!(outside.check().unwrap_err().contains("inside"));
    }

    #[test]
    fn intersected_regions_are_where_the_anchors_agree() {
        let envelope: Rule = serde_json::from_value(serde_json::json!({
            "id": "sidebar", "keywords": ["已釘選"], "hold": 0, "regions": "intersect",
            "region": {"left": -10, "top": -10, "right": 200, "bottom": 700},
            "anchors": [{"keywords": ["語音"],
                         "region": {"left": -10, "top": -700, "right": 200, "bottom": 20}}]
        }))
        .unwrap();
        let both = push_all(vec![envelope.clone()], 5.0, |_| {
            vec![sight(HEADING, [0.9, 0.0]), sight(FOOTER, [0.0, 0.9])]
        });
        assert_eq!(both.spans.len(), 1);
        assert_eq!(
            both.spans[0].rect,
            rect(90.0, 90.0, 360.0, 530.0),
            "from the heading's top to the footer's bottom, however tall the window"
        );
        let alone = push_all(vec![envelope.clone()], 5.0, |_| {
            vec![sight(HEADING, [0.9, 0.0])]
        });
        assert_eq!(
            alone.spans[0].rect,
            rect(90.0, 90.0, 360.0, 820.0),
            "one anchor alone covers all its region could be"
        );
        let mut united = envelope;
        united.regions = Combine::Union;
        let wide = push_all(vec![united], 5.0, |_| {
            vec![sight(HEADING, [0.9, 0.0]), sight(FOOTER, [0.0, 0.9])]
        });
        assert_eq!(wide.spans[0].rect, rect(90.0, 0.0, 360.0, 820.0));
        let follows = push_all(vec![envelope_again()], 10.0, |t| {
            if t < 5.0 {
                vec![sight(HEADING, [0.9, 0.0]), sight(FOOTER, [0.0, 0.9])]
            } else {
                vec![sight(HEADING, [0.9, 0.0])]
            }
        });
        let parts: Vec<_> = follows
            .spans
            .iter()
            .map(|span| (span.source_start, span.source_end, span.rect))
            .collect();
        assert_eq!(
            parts,
            vec![
                (0.0, 5.0, rect(90.0, 90.0, 360.0, 530.0)),
                (4.5, 10.0, rect(90.0, 90.0, 360.0, 820.0)),
            ],
            "a span ends where its area changes and the next starts with the new one"
        );
    }

    fn envelope_again() -> Rule {
        serde_json::from_value(serde_json::json!({
            "id": "sidebar", "keywords": ["已釘選"], "hold": 0, "regions": "intersect",
            "region": {"left": -10, "top": -10, "right": 200, "bottom": 700},
            "anchors": [{"keywords": ["語音"],
                         "region": {"left": -10, "top": -700, "right": 200, "bottom": 20}}]
        }))
        .unwrap()
    }

    #[test]
    fn a_rule_holds_and_persists_for_nothing_unless_it_says_otherwise_and_its_anchors_are_checked()
    {
        let plain: Rule = serde_json::from_value(serde_json::json!({
            "id": "r", "keywords": ["已釘選"], "anchors": [{"keywords": ["語音"]}]
        }))
        .unwrap();
        assert_eq!((plain.hold, plain.persist), (DEFAULT_HOLD, DEFAULT_PERSIST));
        assert_eq!((DEFAULT_HOLD, DEFAULT_PERSIST), (0.0, 0.0));
        assert!(plain.anchors[0].opens);
        assert_eq!(anchors(&[plain.clone(), rule("x", None)]).len(), 3);
        let mut bad = plain.clone();
        bad.anchors[0].keywords = vec!["語".to_owned()];
        assert!(bad.check().unwrap_err().contains("anchor 1 keyword"));
        bad.anchors[0].keywords.clear();
        assert!(
            bad.check()
                .unwrap_err()
                .contains("anchor 1 has no keywords")
        );
        let mut low = plain;
        low.anchors[0].min_score = Some(2.0);
        assert!(low.check().unwrap_err().contains("anchor 1 minScore"));
    }
}
