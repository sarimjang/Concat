// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What is known of the frames of one video stream, proven once, and which
//! of them is on at a source time.

use std::num::NonZeroU32;
use std::sync::Arc;

use super::{Ratio128, Time128, VisualError};

/// How a message names the frame at `at` in order of time.
fn frame(ticks: &[i64], at: usize) -> String {
    format!("frame {at} at PTS {}", ticks[at])
}

/// The same among the frames of a segment, which are counted from its first.
fn counted(ticks: &[i64], at: usize) -> String {
    format!("{}, counted from PTS {}", frame(ticks, at), ticks[0])
}

/// Which stream of which file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamKey {
    /// The `blobDigest` of the resource.
    pub blob_digest: Arc<str>,
    /// Counted over all streams of the container.
    pub stream_index: u32,
}

impl std::fmt::Display for StreamKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "stream {} of blob {}",
            self.stream_index, self.blob_digest
        )
    }
}

/// What decodes a stream. Another one may present other frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decoder {
    /// Where it runs.
    pub backend: DecoderBackend,
    /// On how many threads.
    pub threads: NonZeroU32,
}

/// Where a decoder runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecoderBackend {
    /// On the media engine of the machine.
    Hardware,
    /// On the processor.
    Software,
}

/// One part of a stream an edit list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditSegment {
    /// The timestamp of the frame it starts on.
    pub start_pts: i64,
    /// How long it is.
    pub length: Time128,
}

/// How long the last frame of the whole stream is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalDuration {
    /// What says so.
    pub source: TerminalSource,
    /// In the time base of the stream.
    pub ticks: i64,
}

/// What can say how long the last frame is. The length of the container, the
/// end of another stream or an average frame rate cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalSource {
    /// The sample table of the container.
    SampleTable,
    /// The decoded frame itself.
    DecodedFrame,
}

/// One video stream as its decoder reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentedStream {
    /// Which one it is.
    pub key: StreamKey,
    /// Seconds in a tick.
    pub time_base: Ratio128,
    /// The timestamp of each frame, in decoding order.
    pub frames: Vec<Option<i64>>,
    /// The segments of its edit list: none, or the one there may be.
    pub edits: Vec<EditSegment>,
    /// All there is to say how long the last frame is.
    pub terminal: Vec<TerminalDuration>,
    /// What decoded it, and has to at every sample.
    pub decoder: Decoder,
}

/// The frames of one stream in the order they are shown, from the first one
/// at 0. All of it is checked when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationEvidence {
    pub(super) key: StreamKey,
    pub(super) decoder: Decoder,
    ticks: Vec<i64>,
    times: Vec<Time128>,
    end: Time128,
}

impl PresentationEvidence {
    /// Refuses a stream whose frames do not follow from what it reports.
    pub fn new(stream: PresentedStream) -> Result<Self, VisualError> {
        let (key, base) = (stream.key, stream.time_base);
        let refused = |why: String| VisualError::PresentationEvidence(format!("{key}: {why}"));
        if base.num() <= 0 {
            return Err(refused(format!("the time base {base:?} is not above 0")));
        }
        if let Some(at) = stream.frames.iter().position(Option::is_none) {
            return Err(refused(format!("frame {at} as decoded has no timestamp")));
        }
        let mut ticks: Vec<i64> = stream.frames.into_iter().flatten().collect();
        ticks.sort_unstable();
        if let Some(at) = ticks.windows(2).position(|pair| pair[0] == pair[1]) {
            let both = format!("{} and frame {} coincide", frame(&ticks, at), at + 1);
            return Err(refused(both));
        }
        let end = ticks.len().checked_sub(1).map(|end| frame(&ticks, end));
        let end = end.ok_or_else(|| refused("there is no frame".to_owned()))?;
        let last = stream.terminal.first().map(|said| said.ticks);
        if (stream.terminal.iter()).any(|said| said.ticks <= 0 || Some(said.ticks) != last) {
            let said = format!("is not one number above 0: {:?}", stream.terminal);
            return Err(refused(format!("the length of {end} {said}")));
        }
        let segment = match stream.edits[..] {
            [] => None,
            [only] if only.length > Time128::ZERO => Some(only),
            [first, ..] => {
                let found = format!("{} segments, the first {first:?}", stream.edits.len());
                return Err(refused(format!("not one segment with a length: {found}")));
            }
        };
        if let Some(segment) = segment {
            let first = ticks.binary_search(&segment.start_pts);
            let why = |_| refused(format!("no frame up to {end} is where {segment:?} starts"));
            ticks.drain(..first.map_err(why)?);
        }
        let origin = ticks[0];
        let seconds = |ticks: i128| Time128::new(ticks, 1)?.checked_mul_ratio(base);
        let times = ticks.iter().enumerate().map(|(at, &pts)| {
            let time = seconds(i128::from(pts) - i128::from(origin));
            time.map_err(|e| VisualError::from(e).at(&format!("{key}: {}", counted(&ticks, at))))
        });
        let mut times = times.collect::<Result<Vec<_>, _>>()?;
        let length = segment.map(|segment| segment.length);
        let shown = times.partition_point(|time| length.is_none_or(|length| *time < length));
        let latest = times[shown - 1];
        let proven = match (times.get(shown), last) {
            (Some(next), _) => Some(*next),
            (None, Some(last)) => {
                let known = seconds(last.into()).and_then(|last| latest.checked_add(last));
                let place = format!("{key}: {end}, {last} ticks long");
                Some(known.map_err(|e| VisualError::from(e).at(&place))?)
            }
            (None, None) => None,
        };
        let until = proven.map_or(latest, |end| length.map_or(end, |length| end.min(length)));
        if until.is_zero() {
            return Err(refused(format!("nothing says how long {end} is shown")));
        }
        ticks.truncate(shown);
        times.truncate(shown);
        Ok(PresentationEvidence {
            key,
            decoder: stream.decoder,
            ticks,
            times,
            end: until,
        })
    }

    /// Up to where, itself excluded, it is known which frame is shown.
    pub fn coverage_end(&self) -> Time128 {
        self.end
    }

    /// How far that is, for a message.
    pub(super) fn known(&self) -> String {
        let last = counted(&self.ticks, self.ticks.len() - 1);
        format!("{} is covered until {:?}, by {last}", self.key, self.end)
    }

    /// The frame that is on at `source_time`, counted from 0 in the order
    /// they are shown. One is on from its own timestamp until the next.
    pub fn select(&self, source_time: Time128) -> Result<usize, VisualError> {
        if source_time < Time128::ZERO || source_time >= self.end {
            let known = self.known();
            let why = format!("source time {source_time:?} is not covered: {known}");
            return Err(VisualError::Coverage(why));
        }
        Ok(self.times.partition_point(|time| *time <= source_time) - 1)
    }

    /// The timestamp of one frame, and when it comes on and goes off.
    pub(super) fn frame(&self, ordinal: usize) -> (i64, Time128, Time128) {
        let end = self.times.get(ordinal + 1).copied().unwrap_or(self.end);
        (self.ticks[ordinal], self.times[ordinal], end)
    }
}
