// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Envelope2: the content-addressed clock records of a time-bearing node.
//!
//! Decoding settles only the JSON shape. [`Envelope2::check`] is what
//! accepts an envelope, in the order node-wire-v1 §4.3 fixes, and gives the
//! clock its root record stands for.

use std::collections::BTreeMap;

use concat_core::wide_time::excerpt;
use concat_core::{Interval, Time128};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::{Clock, CurveKey, Ease, NUMERIC_VERSION, VisualError, WireRatio, WireTime, invalid};
use crate::modules::{
    Limits, ModuleError, encode_opt_f64, is_hex64, put_f64, put_str, put_u32, put_usize, sha256_hex,
};

/// The envelope and record versions this build reads.
const WIRE_VERSION: u32 = 2;
const HISTORICAL: &str = "needs the historical pure-time-v1 evaluator, which this build lacks";

/// `start` and `end` as authored: they may be empty or reversed until
/// [`WireInterval::content_span`] has checked them.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireInterval {
    /// Inclusive start.
    pub start: WireTime,
    /// Exclusive end.
    pub end: WireTime,
}

impl WireInterval {
    /// The interval, if `0 <= start < end`.
    fn content_span(&self) -> Result<Interval, VisualError> {
        if self.start.0 < Time128::ZERO {
            return Err(invalid("the start is below 0"));
        }
        Ok(Interval::new(self.start.0, self.end.0)?)
    }

    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        self.start.encode(out);
        self.end.encode(out);
    }
}

impl WireTime {
    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, &self.0.num().to_string());
        put_str(out, &self.0.den().to_string());
    }
}

impl WireRatio {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, &self.0.num().to_string());
        put_str(out, &self.0.den().to_string());
    }
}

/// How a speed curve joins its points.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Interpolation {
    /// Straight lines; every slope is null.
    Linear,
    /// Monotone cubics; every slope is a number.
    Hermite,
}

/// One authored point of a speed curve.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("required" = ["at", "speed", "slope"])))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurvePoint {
    /// Fraction of the playback duration, `0..=1`.
    pub at: f64,
    /// Content seconds per playback second there, `1/16..=16`.
    pub speed: f64,
    /// Speed per unit of `at`. The field is required, null included.
    #[serde(deserialize_with = "Option::deserialize")]
    pub slope: Option<f64>,
}

/// The clock of `points` over `span`; they are refused, never tidied.
fn curve_clock(
    span: Interval,
    interpolation: Interpolation,
    points: &[CurvePoint],
) -> Result<Clock, VisualError> {
    let slopes: Vec<f64> = points.iter().filter_map(|point| point.slope).collect();
    let slopes = match interpolation {
        Interpolation::Linear if slopes.is_empty() => None,
        Interpolation::Hermite if slopes.len() == points.len() => Some(slopes.as_slice()),
        _ => {
            return Err(invalid(
                "a linear curve has a null slope at every point and a hermite curve at none",
            ));
        }
    };
    let speeds: Vec<(f64, f64)> = points.iter().map(|p| (p.at, p.speed)).collect();
    Clock::curve_strict(span, &speeds, slopes)
}

fn encode_curve(out: &mut Vec<u8>, interpolation: Interpolation, points: &[CurvePoint]) {
    put_str(
        out,
        match interpolation {
            Interpolation::Linear => "linear",
            Interpolation::Hermite => "hermite",
        },
    );
    put_usize(out, points.len());
    for point in points {
        put_f64(out, point.at);
        put_f64(out, point.speed);
        encode_opt_f64(out, point.slope);
    }
}

impl CurveKey {
    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        put_f64(out, self.at);
        put_f64(out, self.value);
        match self.ease {
            Ease::Linear => put_str(out, "linear"),
            Ease::Bezier { x1, y1, x2, y2 } => {
                put_str(out, "bezier");
                [x1, y1, x2, y2]
                    .iter()
                    .for_each(|control| put_f64(out, *control));
            }
        }
    }
}

/// How a video plays its own source span. It names no prior, so its
/// duration is derived and never stored.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tag", deny_unknown_fields, rename_all = "camelCase")]
pub enum LeafTiming {
    /// One exact rate.
    RateRational {
        /// Source seconds per playback second, `1/16..=16`.
        rate: WireRatio,
    },
    /// A speed curve in binary64.
    CurveWideF64 {
        /// How the points are joined.
        interpolation: Interpolation,
        /// 2 to 256 points: the first at 0, the last at 1, each `at` above
        /// the one before, each `speed` in `1/16..=16`.
        points: Vec<CurvePoint>,
    },
}

impl LeafTiming {
    /// The clock that plays `span`.
    pub(crate) fn clock(&self, span: &WireInterval) -> Result<Clock, VisualError> {
        let span = span
            .content_span()
            .map_err(|e| invalid(format!("sourceSpan: {e}")))?;
        match self {
            LeafTiming::RateRational { rate } => Clock::rate(span, rate.0),
            LeafTiming::CurveWideF64 {
                interpolation,
                points,
            } => curve_clock(span, *interpolation, points),
        }
    }

    pub(crate) fn points(&self) -> &[CurvePoint] {
        match self {
            LeafTiming::RateRational { .. } => &[],
            LeafTiming::CurveWideF64 { points, .. } => points,
        }
    }

    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        match self {
            LeafTiming::RateRational { rate } => {
                put_str(out, "rateRational");
                rate.encode(out);
            }
            LeafTiming::CurveWideF64 {
                interpolation,
                points,
            } => {
                put_str(out, "curveWideF64");
                encode_curve(out, *interpolation, points);
            }
        }
    }
}

/// A reference to one record by version and digest.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RecordRef {
    /// 2 for a record of this envelope, 1 for a historical one.
    pub record_version: u32,
    /// Lower-case hex SHA-256 of the record's canonical bytes.
    pub digest: String,
}

impl RecordRef {
    fn check_shape(&self, field: &str) -> Result<(), String> {
        if !matches!(self.record_version, 1 | 2) {
            return Err(format!("{field}: recordVersion is not 1 or 2"));
        }
        if !is_hex64(&self.digest) {
            return Err(format!("{field}: the digest is not lower-case hex sha256"));
        }
        Ok(())
    }

    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.record_version);
        put_str(out, &self.digest);
    }
}

/// What one record maps, by its tag.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "tag",
    deny_unknown_fields,
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClockMap {
    /// One exact rate.
    RateRational {
        /// Content seconds per playback second, `1/16..=16`.
        rate: WireRatio,
    },
    /// A speed curve in binary64.
    CurveWideF64 {
        /// How the points are joined.
        interpolation: Interpolation,
        /// 2 to 256 points: the first at 0, the last at 1, each `at` above
        /// the one before, each `speed` in `1/16..=16`.
        points: Vec<CurvePoint>,
    },
    /// Another record played in another duration.
    DurationScale128 {
        /// The record played.
        prior_ref: RecordRef,
        /// Its new duration.
        target_duration: WireTime,
    },
    /// A linked transport. Refused until its payload can be rebuilt; the
    /// payload is kept as it came.
    #[cfg_attr(feature = "schema", schemars(skip))]
    LinkedTransportV2(Map<String, Value>),
}

/// One content-addressed clock record.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockRecord {
    /// The version of this record.
    #[cfg_attr(feature = "schema", schemars(extend("const" = WIRE_VERSION)))]
    pub record_version: u32,
    /// The arithmetic the record was made with.
    #[cfg_attr(feature = "schema", schemars(extend("const" = NUMERIC_VERSION)))]
    pub numeric_version: String,
    /// The content the record plays.
    pub content_span: WireInterval,
    /// How long that takes, compared with what follows from the rest:
    /// (end - start) / rate, or (end - start) / the mean speed of a curve, or
    /// `targetDuration`. A refusal gives that value.
    pub duration: WireTime,
    /// The tag and its own fields.
    #[serde(flatten)]
    pub map: ClockMap,
}

impl ClockRecord {
    /// The record's identity, over its content alone.
    pub fn digest(&self) -> String {
        sha256_hex(&self.canonical_bytes())
    }

    pub(crate) fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_str(&mut out, "module-time/record/v2");
        put_u32(&mut out, self.record_version);
        let tag = match &self.map {
            ClockMap::RateRational { .. } => "rateRational",
            ClockMap::CurveWideF64 { .. } => "curveWideF64",
            ClockMap::DurationScale128 { .. } => "durationScale128",
            ClockMap::LinkedTransportV2(_) => "linkedTransportV2",
        };
        put_str(&mut out, tag);
        put_str(&mut out, &self.numeric_version);
        self.content_span.encode(&mut out);
        self.duration.encode(&mut out);
        match &self.map {
            ClockMap::RateRational { rate } => rate.encode(&mut out),
            ClockMap::CurveWideF64 {
                interpolation,
                points,
            } => encode_curve(&mut out, *interpolation, points),
            ClockMap::DurationScale128 {
                prior_ref,
                target_duration,
            } => {
                prior_ref.encode(&mut out);
                target_duration.encode(&mut out);
            }
            // Refused before its digest is compared with anything.
            ClockMap::LinkedTransportV2(_) => {}
        }
        out
    }

    fn prior(&self) -> Option<&RecordRef> {
        match &self.map {
            ClockMap::DurationScale128 { prior_ref, .. } => Some(prior_ref),
            _ => None,
        }
    }

    pub(crate) fn points(&self) -> &[CurvePoint] {
        match &self.map {
            ClockMap::CurveWideF64 { points, .. } => points,
            _ => &[],
        }
    }

    fn check_shape(&self) -> Result<(), String> {
        if self.record_version != WIRE_VERSION {
            return Err("recordVersion is not 2".to_owned());
        }
        if self.numeric_version != NUMERIC_VERSION {
            return Err(format!("numericVersion is not {NUMERIC_VERSION}"));
        }
        self.prior().map_or(Ok(()), |at| at.check_shape("priorRef"))
    }

    /// The record's clock over `prior`, the clock of the record it names.
    fn clock(&self, prior: Option<Clock>) -> Result<Clock, VisualError> {
        let span = self
            .content_span
            .content_span()
            .map_err(|e| invalid(format!("contentSpan: {e}")))?;
        let clock = match (&self.map, prior) {
            (ClockMap::RateRational { rate }, None) => Clock::rate(span, rate.0)?,
            (
                ClockMap::CurveWideF64 {
                    interpolation,
                    points,
                },
                None,
            ) => curve_clock(span, *interpolation, points)?,
            (
                ClockMap::DurationScale128 {
                    target_duration, ..
                },
                Some(prior),
            ) => {
                if prior.span() != span {
                    return Err(invalid("contentSpan differs from the prior record's"));
                }
                Clock::scale(prior, target_duration.0)?
            }
            _ => return Err(invalid("the record cannot follow this prior")),
        };
        if clock.duration() != self.duration.0 {
            return Err(invalid(format!(
                "duration is not the derived {:?}",
                clock.duration()
            )));
        }
        Ok(clock)
    }
}

/// The records of one clock, addressed by digest, with their root.
///
/// When `format_version` is not 2 nothing else was read, and
/// [`Envelope2::check_version`] refuses it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Envelope2 {
    /// The version of this envelope.
    #[cfg_attr(feature = "schema", schemars(extend("const" = WIRE_VERSION)))]
    pub format_version: u64,
    /// The record that is the clock.
    pub root_ref: RecordRef,
    /// Historical records. This build evaluates none, so it must be empty.
    #[cfg_attr(feature = "schema", schemars(extend("additionalProperties" = false)))]
    pub legacy_records: Map<String, Value>,
    /// Exactly the records `rootRef` reaches, each by its own digest.
    #[serde(deserialize_with = "read_records")]
    pub records128: BTreeMap<String, ClockRecord>,
}

/// Decodes `playbackMap`. The other fields belong to `formatVersion`, so
/// they are read only for the version this build knows.
pub(crate) fn read_envelope<'de, D: Deserializer<'de>>(d: D) -> Result<Envelope2, D::Error> {
    let fields = Map::<String, Value>::deserialize(d)?;
    let Some(format_version) = fields.get("formatVersion").and_then(Value::as_u64) else {
        return Err(D::Error::custom(
            "playbackMap has no formatVersion that is a whole number from 0 up",
        ));
    };
    if format_version != u64::from(WIRE_VERSION) {
        return Ok(Envelope2::unread(format_version));
    }
    Envelope2::deserialize(Value::Object(fields))
        .map_err(|e| D::Error::custom(format_args!("playbackMap: {e}")))
}

/// Decodes the table one record at a time, to say which one is wrong.
fn read_records<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, ClockRecord>, D::Error> {
    let read = |(digest, record): (String, Value)| match ClockRecord::deserialize(record) {
        Ok(record) => Ok((digest, record)),
        Err(e) => Err(D::Error::custom(format_args!("{}: {e}", named(&digest)))),
    };
    let records = Map::<String, Value>::deserialize(d)?;
    records.into_iter().map(read).collect()
}

/// A record for a message. Its key may still be anything.
fn named(digest: &str) -> String {
    if is_hex64(digest) {
        format!("record {digest}")
    } else {
        format!("record {}", excerpt(digest))
    }
}

impl Envelope2 {
    /// An envelope of a version whose other fields this build cannot read.
    pub(crate) fn unread(format_version: u64) -> Self {
        Envelope2 {
            format_version,
            root_ref: RecordRef {
                record_version: WIRE_VERSION,
                digest: String::new(),
            },
            legacy_records: Map::new(),
            records128: BTreeMap::new(),
        }
    }

    /// Refuse an envelope of which only the version was read.
    pub(crate) fn check_version(&self) -> Result<(), ModuleError> {
        match self.format_version {
            1 => Err(ModuleError::UnsupportedCapability(format!(
                "playbackMap formatVersion 1 {HISTORICAL}"
            ))),
            version if version != u64::from(WIRE_VERSION) => Err(ModuleError::UnsupportedVersion(
                format!("unsupported playbackMap formatVersion {version}"),
            )),
            _ => Ok(()),
        }
    }

    /// Accept the envelope and rebuild its clock, or refuse with the first
    /// fault in the order of node-wire-v1 §4.3.
    pub(crate) fn check(&self, limits: &Limits) -> Result<Clock, ModuleError> {
        // 1. The version.
        self.check_version()?;
        // 2. What decoding leaves open of the shape.
        let malformed = ModuleError::InvalidDefinition;
        self.root_ref.check_shape("rootRef").map_err(malformed)?;
        for (digest, record) in &self.records128 {
            record
                .check_shape()
                .map_err(|why| malformed(format!("{}: {why}", named(digest))))?;
        }
        // 3. The limits.
        if self.legacy_records.len() + self.records128.len() > limits.max_clock_records {
            return Err(ModuleError::ResourceLimit("clockRecords"));
        }
        let mut records = self.records128.values();
        if records.any(|record| record.points().len() > limits.max_curve_points) {
            return Err(ModuleError::ResourceLimit("curvePoints"));
        }
        // 4. The two tables share no digest, and the old never names the new.
        let known = |digest: &&str| self.records128.contains_key(*digest);
        if let Some(digest) = self.legacy_records.keys().map(String::as_str).find(known) {
            return Err(malformed(format!("{} is in both tables", named(digest))));
        }
        if let Some(digest) = self.legacy_refs().into_iter().find(known) {
            return Err(malformed(format!(
                "a legacy record refers to {}",
                named(digest)
            )));
        }
        // 5. Nothing needs the historical evaluator.
        let mut refs = self.records128.values().filter_map(ClockRecord::prior);
        let is_old = |at: &RecordRef| at.record_version == 1;
        if !self.legacy_records.is_empty() || is_old(&self.root_ref) || refs.any(is_old) {
            return Err(ModuleError::UnsupportedCapability(format!(
                "a version 1 record {HISTORICAL}"
            )));
        }
        // 6. Nor a linked transport.
        for (digest, record) in &self.records128 {
            if let ClockMap::LinkedTransportV2(_) = record.map {
                return Err(ModuleError::UnsupportedCapability(format!(
                    "{}: linkedTransportV2",
                    named(digest)
                )));
            }
        }
        // 7. The digests, then the closure; 8. the maps.
        let misnamed = |digest: &str| {
            let made = self.records128.get(digest).map(ClockRecord::digest);
            made.filter(|made| made != digest)
        };
        // The digest of a record follows from that of its prior, so one
        // whose prior is right comes first: then each is told only once.
        let wrong = self.records128.iter().filter_map(|(digest, record)| {
            let made = misnamed(digest)?;
            let prior = record.prior().and_then(|at| misnamed(&at.digest));
            Some((prior.is_some(), digest, made))
        });
        if let Some((_, digest, made)) = wrong.min_by_key(|(later, ..)| *later) {
            return Err(malformed(format!(
                "{}: its content does not hash to that key but to {made}: use that both as the key and in the rootRef or priorRef that names it",
                named(digest)
            )));
        }
        self.clock()
    }

    /// The clock of the root record, rebuilt from the innermost prior out.
    /// This is all of [`Envelope2::check`] that an accepted one still needs.
    pub(crate) fn clock(&self) -> Result<Clock, ModuleError> {
        let mut clock = None;
        for (digest, record) in self.chain()?.into_iter().rev() {
            let built = record.clock(clock.take());
            let refused = |e| ModuleError::InvalidValue(format!("{}: {e}", named(digest)));
            clock = Some(built.map_err(refused)?);
        }
        clock.ok_or_else(|| ModuleError::InvalidDefinition("rootRef reaches no record".to_owned()))
    }

    /// Every record from the root down to the one with no prior.
    fn chain(&self) -> Result<Vec<(&str, &ClockRecord)>, ModuleError> {
        let malformed = |digest: &str, why: &str| {
            ModuleError::InvalidDefinition(format!("{} {why}", named(digest)))
        };
        let mut chain: Vec<(&str, &ClockRecord)> = Vec::new();
        let mut next = Some(&self.root_ref);
        while let Some(at) = next {
            let Some((digest, record)) = self.records128.get_key_value(&at.digest) else {
                return Err(malformed(&at.digest, "is referred to but missing"));
            };
            // One more link than there are records means one was met before.
            if chain.len() == self.records128.len() {
                return Err(malformed(digest, "comes round again as its own prior"));
            }
            chain.push((digest, record));
            next = record.prior();
        }
        if chain.len() < self.records128.len() {
            let reached = |digest: &&String| chain.iter().any(|(met, _)| met == digest);
            if let Some(stray) = self.records128.keys().find(|digest| !reached(digest)) {
                return Err(malformed(stray, "is not reachable from rootRef"));
            }
        }
        Ok(chain)
    }

    /// The canonical length of all the records.
    pub(crate) fn records_len(&self) -> usize {
        let len = |record: &ClockRecord| record.canonical_bytes().len();
        self.records128.values().map(len).sum()
    }

    /// Every digest a historical record refers to, wherever it holds it.
    fn legacy_refs(&self) -> Vec<&str> {
        let mut found = Vec::new();
        let mut open: Vec<&Value> = self.legacy_records.values().collect();
        while let Some(value) = open.pop() {
            match value {
                Value::Object(fields) => {
                    for (name, value) in fields {
                        if ["priorDigest", "mapDigest"].contains(&name.as_str()) {
                            found.extend(value.as_str());
                        }
                        open.push(value);
                    }
                }
                Value::Array(items) => open.extend(items),
                _ => {}
            }
        }
        found
    }

    /// Records go in by the digest of their content, never by their key.
    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, WIRE_VERSION);
        self.root_ref.encode(out);
        let mut digests: Vec<String> = self.records128.values().map(ClockRecord::digest).collect();
        digests.sort();
        put_usize(out, digests.len());
        for digest in digests {
            put_str(out, &digest);
        }
    }
}
