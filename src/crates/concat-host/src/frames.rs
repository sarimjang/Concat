// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Frames of a media file at given source times, written as files into the
//! project's cache: what an agent reads to find text or faces to redact.
//!
//! A request names its times as a [`Series`], a grid (`every` seconds from
//! `start` to `end`) or a list, and asks for one [`Page`] of it at a time,
//! so a whole episode is walked a page per call. Every time is a whole
//! number of microseconds, so a grid's frame k is the same instant however
//! the pages were cut.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use concat_core::frame::Frame;
use concat_core::time::Rational;
use concat_media::{ColorRange, DecodeOptions, Decoder, FrameSource, SeekableSource};
use serde::{Deserialize, Serialize};

/// The most times a list series holds.
pub const MAX_TIMES: usize = 10_000;

/// The most frames a grid series holds: hours of footage at a frame a
/// second, with room to spare.
pub const MAX_SERIES: usize = 1_000_000;

/// Seconds as whole microseconds.
pub fn micros(seconds: f64) -> i64 {
    (seconds * 1e6).round() as i64
}

/// Whole microseconds as seconds.
pub fn seconds(micros: i64) -> f64 {
    micros as f64 / 1e6
}

/// The source times a request names, in microseconds.
#[derive(Clone, Debug, PartialEq)]
pub enum Series {
    /// `start + k × every` for each k whose time is before `end`.
    Every {
        /// Frame 0's time in seconds, on a whole microsecond.
        start: f64,
        /// Seconds between frames.
        every: f64,
        /// How many frames.
        total: usize,
    },
    /// The times as given, in the caller's order.
    List(Vec<i64>),
}

/// One page of a [`Series`].
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The index of the page's first frame in the series.
    pub from: usize,
    /// The page's times, in microseconds, in series order.
    pub times: Vec<i64>,
    /// The `from` of the next page, when frames remain.
    pub next: Option<usize>,
    /// The time of frame `next`, in microseconds.
    pub next_time: Option<i64>,
}

impl Series {
    /// A frame every `every` seconds from `start` up to, not including,
    /// `end`, in media `length` seconds long.
    pub fn every(start: f64, end: f64, every: f64, length: f64) -> Result<Series, String> {
        if !every.is_finite() || every <= 0.0 {
            return Err(format!(
                "every is {every}: it is the seconds between frames, more than 0"
            ));
        }
        if !start.is_finite() || start < 0.0 {
            return Err(format!(
                "start is {start}: a source time is a number of seconds, 0 or more"
            ));
        }
        if !end.is_finite() || end > length + 1e-6 {
            return Err(format!("end is {end}: past the media's end at {length} s"));
        }
        if start >= end {
            return Err(format!(
                "start {start} is not before end {end}: the frames are taken from start up to end"
            ));
        }
        let (start_us, end_us) = (micros(start), micros(end));
        let at = |k: usize| micros(start + k as f64 * every);
        let estimate = ((end - start) / every).ceil();
        if estimate > MAX_SERIES as f64 + 1.0 {
            return Err(format!(
                "every {every} s from {start} to {end} s is {estimate} frames, over the {MAX_SERIES} one series takes: take a longer every or a shorter span"
            ));
        }
        let mut total = estimate as usize;
        while total > 0 && at(total - 1) >= end_us {
            total -= 1;
        }
        while at(total) < end_us {
            total += 1;
        }
        if total > MAX_SERIES {
            return Err(format!(
                "every {every} s from {start} to {end} s is {total} frames, over the {MAX_SERIES} one series takes: take a longer every or a shorter span"
            ));
        }
        Ok(Series::Every {
            start: seconds(start_us),
            every,
            total,
        })
    }

    /// The times in `times`, in media `length` seconds long.
    pub fn list(times: &[f64], length: f64) -> Result<Series, String> {
        if times.is_empty() {
            return Err("times is empty: name one source time or more".to_owned());
        }
        if times.len() > MAX_TIMES {
            return Err(format!(
                "times holds {} values, over the {MAX_TIMES} one call takes: ask in parts, or use every",
                times.len()
            ));
        }
        let length_us = micros(length);
        let mut list = Vec::with_capacity(times.len());
        for (index, &time) in times.iter().enumerate() {
            if !time.is_finite() || time < 0.0 {
                return Err(format!(
                    "times[{index}] is {time}: a source time is a number of seconds, 0 or more"
                ));
            }
            let at = micros(time);
            if at >= length_us {
                return Err(format!(
                    "times[{index}] is {time}: at or past the media's end at {length} s"
                ));
            }
            list.push(at);
        }
        Ok(Series::List(list))
    }

    /// How many frames the series holds.
    pub fn total(&self) -> usize {
        match self {
            Series::Every { total, .. } => *total,
            Series::List(times) => times.len(),
        }
    }

    /// Frame `index`'s time, in microseconds.
    pub fn at(&self, index: usize) -> i64 {
        match self {
            Series::Every { start, every, .. } => micros(start + index as f64 * every),
            Series::List(times) => times[index],
        }
    }

    /// Frames `from` up to `from + limit`.
    pub fn page(&self, from: usize, limit: usize) -> Page {
        let total = self.total();
        let end = from.saturating_add(limit).min(total);
        let times = (from.min(end)..end).map(|index| self.at(index)).collect();
        let next = (end < total && from < total).then_some(end);
        Page {
            from,
            times,
            next,
            next_time: next.map(|index| self.at(index)),
        }
    }
}

/// The picture format a frame is written in.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// JPEG at the best quality: a third of a PNG's bytes or less.
    #[default]
    Jpeg,
    /// 8-bit RGBA PNG: the decoded pixels exactly.
    Png,
}

impl Format {
    /// The file extension and the name in a folder's.
    pub fn name(self) -> &'static str {
        match self {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
        }
    }
}

/// The size frames of a picture `native` pixels across and down are
/// written at: its own, or its longer side `size` with the shorter in
/// proportion. Never larger than the picture.
pub fn frame_size(native: (u32, u32), size: Option<u32>) -> Result<(u32, u32), String> {
    let (width, height) = native;
    let Some(size) = size else {
        return Ok(native);
    };
    let longer = width.max(height);
    if size == 0 {
        return Err("size is 0: it is the frame's longer side in pixels; leave it out for the media's own pixels".to_owned());
    }
    if size > longer {
        return Err(format!(
            "size {size} is larger than the media's longer side, {longer} px: frames are never larger than the media; leave size out for its own pixels"
        ));
    }
    let share =
        |side: u32| ((f64::from(side) * f64::from(size) / f64::from(longer)).round() as u32).max(1);
    Ok(if width >= height {
        (size, share(height))
    } else {
        (share(width), size)
    })
}

/// What names a media file's frames in the cache: its path, size and
/// modification time, so a file replaced under the same name never reuses
/// the old one's frames. `None` for a file that cannot be stat'ed.
pub fn media_key(path: &str) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs());
    let mut bytes = path.as_bytes().to_vec();
    bytes.extend_from_slice(&meta.len().to_le_bytes());
    bytes.extend_from_slice(&modified.to_le_bytes());
    Some(format!("{:016x}", crate::media::fnv1a(&bytes)))
}

/// Where a project keeps every media file's frames.
pub fn frames_root(project: &Path) -> PathBuf {
    project.join("cache").join("frames")
}

/// The folder of one media file's frames at one size and format, read at
/// the bin's `range` over the file's tag: another range is other pixels.
/// Every range of a file sits under its one media key, so a sweep keeps or
/// drops them together.
pub fn folder(
    project: &Path,
    key: &str,
    (width, height): (u32, u32),
    format: Format,
    range: Option<ColorRange>,
) -> PathBuf {
    let range = match range {
        None => "",
        Some(ColorRange::Limited) => "-limited",
        Some(ColorRange::Full) => "-full",
    };
    frames_root(project)
        .join(key)
        .join(format!("{width}x{height}-{}{range}", format.name()))
}

/// A media file to take frames of, and how its pictures are read.
pub struct Source<'a> {
    /// The file.
    pub path: &'a str,
    /// The size its pictures decode at with no scaling.
    pub native: (u32, u32),
    /// The size the frames are written at.
    pub size: (u32, u32),
    /// The levels the picture is read as, over the file's own tag.
    pub range: Option<ColorRange>,
}

/// One frame written, or found written.
#[derive(Clone, Debug, PartialEq)]
pub struct Took {
    /// The source time asked for, in microseconds.
    pub source: i64,
    /// The timestamp of the picture on screen then, in microseconds.
    pub frame: i64,
    /// Its file.
    pub path: PathBuf,
}

/// The frames of one page, in the order their times were asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    /// One per time.
    pub frames: Vec<Took>,
    /// Pictures decoded for this page.
    pub decoded: usize,
    /// Frames whose file was already there.
    pub reused: usize,
}

/// How far ahead of the last picture a time may be and still be reached
/// by decoding on rather than seeking, in microseconds. A seek decodes
/// from the keyframe before its time: up to a whole group of pictures,
/// eight seconds of them in the 1080p fixture. Walking costs the gap.
/// Past about half a group, a seek is cheaper on average.
pub const WALK_LIMIT: i64 = 5_000_000;

/// How close after a time a picture's timestamp may be and still be the
/// picture a seek to that time lands on: the decoder's slack, one tick of
/// the stream's clock and never more than a millisecond. A walk that meets
/// a picture this close seeks instead, so it never has to guess.
const SLACK: i64 = 1_000;

/// The frames of `source` at `times` (microseconds, each before its end),
/// in `folder`: the files already there as they are, the rest decoded and
/// written. Each is the picture on screen at its time, as a seek finds it.
pub fn take(
    folder: &Path,
    source: &Source,
    format: Format,
    times: &[i64],
) -> Result<Taken, String> {
    take_with(folder, source, format, times, WALK_LIMIT)
}

/// [`take`], walking from one time to the next up to `walk_limit` ahead.
fn take_with(
    folder: &Path,
    source: &Source,
    format: Format,
    times: &[i64],
    walk_limit: i64,
) -> Result<Taken, String> {
    let mut written = written_in(folder, format);
    let mut wanted: Vec<i64> = times
        .iter()
        .copied()
        .filter(|time| !written.contains_key(time))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    let reused = times.len()
        - times
            .iter()
            .filter(|time| wanted.binary_search(time).is_ok())
            .count();
    if !wanted.is_empty() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
        let mut reader = Reader::open(source)?;
        for &time in &wanted {
            let (frame, picture) = reader.at(time, walk_limit)?;
            let path = folder.join(format!("{time:012}@{frame:012}.{}", format.name()));
            write(&path, picture, format)?;
            written.insert(
                time,
                Took {
                    source: time,
                    frame,
                    path,
                },
            );
        }
    }
    let frames = times.iter().map(|time| written[time].clone()).collect();
    Ok(Taken {
        frames,
        decoded: wanted.len(),
        reused,
    })
}

/// The pictures of `source` at `times` (microseconds, ascending, each
/// before its end), handed to `see` in order with the picture's timestamp,
/// or why that one could not be decoded; nothing is written. The walk is
/// [`take`]'s, so a picture is the one [`take`] would write. `see` answers
/// false to stop. A picture that fails is followed by a seek.
pub fn each(
    source: &Source,
    times: &[i64],
    see: &mut dyn FnMut(i64, Result<(i64, &Frame), String>) -> bool,
) -> Result<(), String> {
    let mut reader = Reader::open(source)?;
    for &time in times {
        let more = match reader.at(time, WALK_LIMIT) {
            Ok(picture) => see(time, Ok(picture)),
            Err(error) => {
                reader.current = None;
                reader.ahead = None;
                see(time, Err(error))
            }
        };
        if !more {
            break;
        }
    }
    Ok(())
}

/// A decoder asked for pictures at times that only go forward, and the
/// picture it last gave with the one after it, if it has read that far.
struct Reader<'a> {
    decoder: Decoder,
    path: &'a str,
    /// The last picture handed out, by its timestamp.
    current: Option<(i64, Frame)>,
    /// The picture after it, read to learn that it was past a time.
    ahead: Option<(Option<i64>, Frame)>,
}

impl<'a> Reader<'a> {
    fn open(source: &Source<'a>) -> Result<Reader<'a>, String> {
        let mut options = DecodeOptions::default().in_range(source.range);
        if source.size != source.native {
            options = options.scaled_to(source.size.0, source.size.1);
        }
        Ok(Reader {
            decoder: Decoder::open(source.path, &options).map_err(crate::media::describe)?,
            path: source.path,
            current: None,
            ahead: None,
        })
    }

    /// The picture on screen at `time` and its timestamp: decoded on from
    /// the last when `time` is ahead of it by at most `walk_limit`, sought
    /// otherwise.
    fn at(&mut self, time: i64, walk_limit: i64) -> Result<(i64, &Frame), String> {
        let walkable = self
            .current
            .as_ref()
            .is_some_and(|(at, _)| *at <= time && time - *at <= walk_limit);
        if !(walkable && self.walk(time)?) {
            self.seek(time)?;
        }
        let (at, picture) = self.current.as_ref().expect("a picture");
        Ok((*at, picture))
    }

    /// Decodes on until the next picture is past `time`. False, with
    /// nothing decided, when a picture is stamped so near after `time`
    /// that a seek might land on it.
    fn walk(&mut self, time: i64) -> Result<bool, String> {
        loop {
            let next = match self.ahead.take() {
                Some(next) => Some(next),
                None => self.next()?,
            };
            match next {
                None => return Ok(true),
                Some((None, _)) => return Ok(false),
                Some((Some(at), picture)) if at <= time => self.current = Some((at, picture)),
                Some((Some(at), _)) if at <= time + SLACK => return Ok(false),
                Some(next) => {
                    self.ahead = Some(next);
                    return Ok(true);
                }
            }
        }
    }

    fn seek(&mut self, time: i64) -> Result<(), String> {
        self.ahead = None;
        self.decoder
            .seek(Rational::new(time, 1_000_000))
            .map_err(crate::media::describe)?;
        let (at, picture) = self
            .next()?
            .ok_or_else(|| format!("{} gave no picture at {} s", self.path, seconds(time)))?;
        self.current = Some((at.unwrap_or(time), picture));
        Ok(())
    }

    /// The next picture and its timestamp, when the decoder knows it.
    fn next(&mut self) -> Result<Option<(Option<i64>, Frame)>, String> {
        let Some(picture) = self.decoder.next_frame().map_err(crate::media::describe)? else {
            return Ok(None);
        };
        let at = self
            .decoder
            .position()
            .map(|position| micros(position.as_f64()));
        Ok(Some((at, picture)))
    }
}

/// The frames already in `folder`, by the source time each was taken at.
/// A name that is not a frame's - a write that stopped half way, which is
/// still under its temporary name - is not one.
fn written_in(folder: &Path, format: Format) -> HashMap<i64, Took> {
    let mut found = HashMap::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return found;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(stem) = name.strip_suffix(&format!(".{}", format.name())) else {
            continue;
        };
        let Some((source, frame)) = stem.split_once('@') else {
            continue;
        };
        let digits = |text: &str| -> Option<i64> {
            (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| text.parse().ok())
                .flatten()
        };
        if let (Some(source), Some(frame)) = (digits(source), digits(frame)) {
            found.insert(
                source,
                Took {
                    source,
                    frame,
                    path: entry.path(),
                },
            );
        }
    }
    found
}

/// Writes `picture` to `path` as `format`: under a temporary name first,
/// renamed into place only when whole, so a file that is there is a frame
/// that is complete.
fn write(path: &Path, picture: &Frame, format: Format) -> Result<(), String> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("frame");
    let partial = path.with_file_name(format!(
        ".{name}.part-{}-{}",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    ));
    let could_not =
        |error: &dyn std::fmt::Display| format!("could not write {}: {error}", path.display());
    let bytes = match format {
        Format::Jpeg => concat_media::jpeg(picture, 2).map_err(crate::media::describe)?,
        Format::Png => {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, picture.width(), picture.height());
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|error| could_not(&error))?;
            writer
                .write_image_data(picture.pixels())
                .map_err(|error| could_not(&error))?;
            writer.finish().map_err(|error| could_not(&error))?;
            bytes
        }
    };
    std::fs::write(&partial, bytes).map_err(|error| could_not(&error))?;
    std::fs::rename(&partial, path).map_err(|error| {
        let _ = std::fs::remove_file(&partial);
        could_not(&error)
    })
}

/// Removes the folders under `project`'s frames whose media key is not in
/// `keep`. How many went. Nothing goes when `cache` or `cache/frames` is a
/// link: what it points at is not the project's cache. A link inside
/// `cache/frames` is left as it is, with what it points at.
pub fn sweep(project: &Path, keep: &HashSet<String>) -> usize {
    let root = frames_root(project);
    let real = project
        .canonicalize()
        .is_ok_and(|project| root.canonicalize().ok() == Some(frames_root(&project)));
    if !real {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(&root) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let stale = entry
            .file_name()
            .to_str()
            .is_none_or(|name| !keep.contains(name));
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if stale && folder && std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod series_tests {
    use super::*;

    #[test]
    fn a_grid_lands_on_whole_microseconds() {
        let series = Series::every(0.0, 10.0, 0.1, 10.0).expect("a series");
        assert_eq!(series.total(), 100);
        assert_eq!(series.at(20), 2_000_000);
        assert_eq!(series.at(99), 9_900_000);
    }

    #[test]
    fn the_end_is_not_a_frame() {
        let series = Series::every(1.0, 7.0, 2.0, 60.0).expect("a series");
        let times: Vec<i64> = (0..series.total()).map(|k| series.at(k)).collect();
        assert_eq!(times, vec![1_000_000, 3_000_000, 5_000_000]);
        let series = Series::every(0.0, 7.0, 1.0, 7.0).expect("a series");
        assert_eq!(series.total(), 7);
    }

    #[test]
    fn one_frame_pages_walk_the_whole_series_once() {
        let series = Series::every(0.0, 7.0, 1.0, 7.0).expect("a series");
        let mut seen = Vec::new();
        let mut from = Some(0);
        let mut pages = 0;
        while let Some(at) = from {
            let page = series.page(at, 1);
            assert_eq!(page.next_time, page.next.map(|next| series.at(next)));
            seen.extend(page.times);
            from = page.next;
            pages += 1;
            assert!(pages <= 7, "the pages do not end");
        }
        assert_eq!(
            seen,
            (0..7).map(|second| second * 1_000_000).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_page_past_the_end_is_empty_and_last() {
        let series = Series::list(&[1.0, 2.0], 10.0).expect("a series");
        let page = series.page(2, 5);
        assert!(page.times.is_empty());
        assert_eq!(page.next, None);
        let page = series.page(9, 5);
        assert!(page.times.is_empty());
        assert_eq!(page.next, None);
    }

    #[test]
    fn a_whole_episode_every_two_seconds() {
        let series = Series::every(0.0, 10_080.0, 2.0, 10_080.0).expect("a series");
        assert_eq!(series.total(), 5_040);
        let page = series.page(0, 100);
        assert_eq!(page.times.len(), 100);
        assert_eq!(page.next, Some(100));
        assert_eq!(page.next_time, Some(200_000_000));
        let last = series.page(5_000, 100);
        assert_eq!(last.times.len(), 40);
        assert_eq!(last.next, None);
    }

    #[test]
    fn a_list_keeps_its_order_and_repeats() {
        let series = Series::list(&[3.5, 1.0, 3.5], 10.0).expect("a series");
        assert_eq!(
            series.page(0, 10).times,
            vec![3_500_000, 1_000_000, 3_500_000]
        );
    }

    #[test]
    fn times_outside_the_media_are_refused() {
        let past = Series::list(&[1.0, 75.0], 60.0).expect_err("refused");
        assert!(
            past.contains("times[1] is 75") && past.contains("60 s"),
            "{past}"
        );
        assert!(Series::list(&[60.0], 60.0).is_err());
        assert!(Series::list(&[-1.0], 60.0).is_err());
        assert!(Series::list(&[f64::NAN], 60.0).is_err());
        assert!(Series::list(&[], 60.0).is_err());
        assert!(Series::list(&vec![1.0; MAX_TIMES + 1], 60.0).is_err());
        assert!(Series::every(0.0, 61.0, 1.0, 60.0).is_err());
        assert!(Series::every(5.0, 5.0, 1.0, 60.0).is_err());
        assert!(Series::every(0.0, 60.0, 0.0, 60.0).is_err());
        assert!(Series::every(0.0, 60.0, -2.0, 60.0).is_err());
        let many = Series::every(0.0, 60.0, 0.00001, 60.0).expect_err("refused");
        assert!(many.contains("1000000"), "{many}");
    }
}

#[cfg(test)]
mod take_tests {
    use super::*;
    use concat_core::time::FrameRate;
    use concat_media::{
        DecodeOptions, Decoder, EncodeOptions, Encoder, FrameSink, FrameSource, SeekableSource,
    };

    /// Three seconds at 30 a second, 64 by 32, frame n a flat colour whose
    /// red is 8n up to 240 and back down: which frame a picture is can be
    /// read off its red.
    fn footage(dir: &Path) -> String {
        let path = dir.join("footage.mp4");
        let mut encoder =
            Encoder::create(&path, 64, 32, FrameRate::THIRTY, &EncodeOptions::default())
                .expect("encodes");
        for index in 0..90u32 {
            let mut frame = Frame::black(64, 32);
            frame.fill([red_of(index), 40, 200, 255]);
            encoder.write_frame(&frame).expect("writes");
        }
        encoder.finish().expect("finishes");
        path.to_string_lossy().into_owned()
    }

    fn red_of(index: u32) -> u8 {
        let step = index % 60;
        (if step <= 30 {
            step * 8
        } else {
            (60 - step) * 8
        })
        .min(240) as u8
    }

    fn source(path: &str, size: (u32, u32)) -> Source<'_> {
        Source {
            path,
            native: (64, 32),
            size,
            range: None,
        }
    }

    fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
        let decoder = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(path).expect("opens"),
        ));
        let mut reader = decoder.read_info().expect("a png");
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).expect("reads");
        pixels.truncate(info.buffer_size());
        (info.width, info.height, pixels)
    }

    #[test]
    fn a_png_frame_is_the_picture_a_seek_lands_on() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let folder = scratch.path().join("frames");
        let times = [1_500_000, 0, 1_000_000, 2_966_667, 1_016_000];
        let taken = take(&folder, &source(&path, (64, 32)), Format::Png, &times).expect("takes");
        assert_eq!(taken.frames.len(), times.len());
        assert_eq!(taken.decoded, times.len());
        let mut decoder = Decoder::open(&path, &DecodeOptions::default()).expect("opens");
        for (took, &time) in taken.frames.iter().zip(&times) {
            assert_eq!(took.source, time);
            assert!(took.frame <= time + 1_000, "{took:?}");
            decoder
                .seek(Rational::new(took.frame, 1_000_000))
                .expect("seeks");
            let expected = decoder.next_frame().expect("decodes").expect("a frame");
            let (width, height, pixels) = read_png(&took.path);
            assert_eq!((width, height), (64, 32));
            assert!(
                pixels == expected.pixels(),
                "{took:?} differs from the decoded picture"
            );
            let index = (time * 30 / 1_000_000) as u32;
            let red = i32::from(pixels[0]);
            assert!(
                (red - i32::from(red_of(index))).abs() <= 3,
                "{took:?}: red {red}, frame {index}"
            );
        }
    }

    #[test]
    fn the_frame_time_is_the_picture_on_screen() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let folder = scratch.path().join("frames");
        let taken = take(
            &folder,
            &source(&path, (64, 32)),
            Format::Png,
            &[1_000_000, 1_020_000, 0],
        )
        .expect("takes");
        let frames: Vec<i64> = taken.frames.iter().map(|took| took.frame).collect();
        assert_eq!(frames, vec![1_000_000, 1_000_000, 0]);
    }

    #[test]
    fn a_smaller_size_and_a_jpeg() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let folder = scratch.path().join("frames");
        let taken =
            take(&folder, &source(&path, (32, 16)), Format::Jpeg, &[500_000]).expect("takes");
        let took = &taken.frames[0];
        assert_eq!(took.path.extension().and_then(|e| e.to_str()), Some("jpeg"));
        let info = concat_media::probe(&took.path).expect("probes");
        let video = info.video.expect("a picture");
        assert_eq!((video.width, video.height), (32, 16));
    }

    #[test]
    fn the_same_request_again_decodes_nothing() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let folder = scratch.path().join("frames");
        let times = [0, 500_000, 1_000_000, 500_000];
        let first = take(&folder, &source(&path, (64, 32)), Format::Png, &times).expect("takes");
        assert_eq!((first.decoded, first.reused), (3, 0));
        let stamps: Vec<_> = first
            .frames
            .iter()
            .map(|took| {
                std::fs::metadata(&took.path)
                    .and_then(|meta| meta.modified())
                    .expect("stamped")
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let again = take(&folder, &source(&path, (64, 32)), Format::Png, &times).expect("takes");
        assert_eq!((again.decoded, again.reused), (0, 4));
        assert_eq!(again.frames, first.frames);
        for (took, stamp) in again.frames.iter().zip(stamps) {
            let now = std::fs::metadata(&took.path)
                .and_then(|meta| meta.modified())
                .expect("stamped");
            assert_eq!(now, stamp, "{took:?} was written again");
        }
    }

    #[test]
    fn a_write_left_half_way_is_not_a_frame() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let folder = scratch.path().join("frames");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(
            folder.join(".000000500000@000000500000.png.part-1-0"),
            b"half",
        )
        .expect("writes");
        let taken =
            take(&folder, &source(&path, (64, 32)), Format::Png, &[500_000]).expect("takes");
        assert_eq!((taken.decoded, taken.reused), (1, 0));
        assert_eq!(read_png(&taken.frames[0].path).0, 64);
    }

    #[test]
    fn a_sweep_keeps_only_the_bins_media() {
        let scratch = tempfile::tempdir().expect("scratch");
        let project = scratch.path();
        let path = footage(project);
        let key = media_key(&path).expect("a key");
        let kept = folder(project, &key, (64, 32), Format::Png, None);
        take(&kept, &source(&path, (64, 32)), Format::Png, &[0]).expect("takes");
        let stale = frames_root(project)
            .join("00000000deadbeef")
            .join("64x32-png");
        std::fs::create_dir_all(&stale).expect("folder");
        assert_eq!(sweep(project, &HashSet::from([key.clone()])), 1);
        assert!(kept.is_dir() && !stale.parent().expect("parent").exists());
        assert_eq!(sweep(project, &HashSet::new()), 1);
        assert!(!frames_root(project).join(&key).exists());
    }

    /// A folder outside the project holding what a sweep would take for a
    /// stale media key, and the file that must outlive it.
    fn bait(dir: &Path) -> PathBuf {
        let stale = dir.join("00000000deadbeef");
        std::fs::create_dir_all(&stale).expect("folder");
        std::fs::write(stale.join("sentinel"), b"keep").expect("writes");
        stale.join("sentinel")
    }

    #[test]
    fn a_sweep_never_follows_a_linked_frames_folder() {
        let scratch = tempfile::tempdir().expect("scratch");
        let project = scratch.path().join("Cut");
        std::fs::create_dir_all(project.join("cache")).expect("folder");
        let sentinel = bait(&scratch.path().join("elsewhere"));
        std::os::unix::fs::symlink(scratch.path().join("elsewhere"), frames_root(&project))
            .expect("links");
        assert_eq!(sweep(&project, &HashSet::new()), 0);
        assert!(sentinel.is_file(), "the sweep followed cache/frames out");
    }

    #[test]
    fn a_sweep_never_follows_a_linked_cache_folder() {
        let scratch = tempfile::tempdir().expect("scratch");
        let project = scratch.path().join("Cut");
        std::fs::create_dir_all(&project).expect("folder");
        let sentinel = bait(&scratch.path().join("elsewhere").join("frames"));
        std::os::unix::fs::symlink(scratch.path().join("elsewhere"), project.join("cache"))
            .expect("links");
        assert_eq!(sweep(&project, &HashSet::new()), 0);
        assert!(sentinel.is_file(), "the sweep followed cache out");
    }

    #[test]
    fn a_sweep_leaves_a_link_inside_frames_and_what_it_points_at() {
        let scratch = tempfile::tempdir().expect("scratch");
        let project = scratch.path().join("Cut");
        std::fs::create_dir_all(frames_root(&project)).expect("folder");
        let sentinel = bait(&scratch.path().join("elsewhere"));
        let link = frames_root(&project).join("00000000cafebabe");
        std::os::unix::fs::symlink(sentinel.parent().expect("parent"), &link).expect("links");
        assert_eq!(sweep(&project, &HashSet::new()), 0);
        assert!(sentinel.is_file(), "the sweep followed a link in frames");
        assert!(link.symlink_metadata().is_ok(), "only real folders go");
    }

    #[test]
    fn a_range_over_the_tag_has_its_own_folder() {
        let project = Path::new("/p");
        let tag = folder(project, "k", (64, 32), Format::Png, None);
        let full = folder(project, "k", (64, 32), Format::Png, Some(ColorRange::Full));
        let limited = folder(
            project,
            "k",
            (64, 32),
            Format::Png,
            Some(ColorRange::Limited),
        );
        assert_eq!(tag, frames_root(project).join("k").join("64x32-png"));
        assert!(
            tag != full && full != limited && tag != limited,
            "{full:?} {limited:?}"
        );
        assert_eq!(full.parent(), tag.parent(), "one media key, swept as one");
    }

    #[test]
    fn a_replaced_file_has_another_key() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = footage(scratch.path());
        let before = media_key(&path).expect("a key");
        std::fs::write(&path, b"another file").expect("writes");
        assert_ne!(media_key(&path).expect("a key"), before);
        assert_eq!(
            media_key(&scratch.path().join("gone.mp4").to_string_lossy()),
            None
        );
    }

    /// Twelve seconds at 30 a second, a keyframe every two (the encoder's
    /// own spacing), frame n's red its number mod 240: a walk from one time
    /// to the next crosses keyframes.
    fn long_footage(dir: &Path) -> String {
        let path = dir.join("long.mp4");
        let mut encoder =
            Encoder::create(&path, 64, 32, FrameRate::THIRTY, &EncodeOptions::default())
                .expect("encodes");
        for index in 0..360u32 {
            let mut frame = Frame::black(64, 32);
            frame.fill([(index % 240) as u8, (index / 240 * 120) as u8, 30, 255]);
            encoder.write_frame(&frame).expect("writes");
        }
        encoder.finish().expect("finishes");
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn walking_forward_finds_the_pictures_a_seek_finds() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = long_footage(scratch.path());
        let pts = |frame: i64| frame * 1_000_000 / 30;
        let mut times = vec![0, 1, 33_333, 33_334, 66_666, 66_667, 999_999, 1_000_000];
        for frame in [29, 30, 31, 119, 120, 121, 239, 240, 359] {
            times.extend([
                pts(frame) - 1,
                pts(frame),
                pts(frame) + 1,
                pts(frame) + 16_000,
            ]);
        }
        times.extend((0..23).map(|step| step * 500_000 + 7_000));
        times.extend([4_100_000, 9_900_000, 11_990_000]);
        times.retain(|&time| (0..12_000_000).contains(&time));
        let source = Source {
            path: &path,
            native: (64, 32),
            size: (64, 32),
            range: None,
        };
        let sought = take_with(
            &scratch.path().join("sought"),
            &source,
            Format::Png,
            &times,
            0,
        )
        .expect("seeks");
        let walked = take_with(
            &scratch.path().join("walked"),
            &source,
            Format::Png,
            &times,
            60_000_000,
        )
        .expect("walks");
        for (seek, walk) in sought.frames.iter().zip(&walked.frames) {
            assert_eq!(seek.source, walk.source);
            assert_eq!(seek.frame, walk.frame, "at {}", seek.source);
            assert!(
                read_png(&seek.path) == read_png(&walk.path),
                "the pictures at {} differ",
                seek.source
            );
        }
        assert_eq!(walked.decoded, sought.decoded);
    }

    #[test]
    fn each_hands_over_the_pictures_take_writes() {
        let scratch = tempfile::tempdir().expect("scratch");
        let path = long_footage(scratch.path());
        let times: Vec<i64> = (0..24).map(|step| step * 500_000).collect();
        let source = Source {
            path: &path,
            native: (64, 32),
            size: (64, 32),
            range: None,
        };
        let taken =
            take(&scratch.path().join("taken"), &source, Format::Png, &times).expect("takes");
        let mut handed = Vec::new();
        each(&source, &times, &mut |time, picture| {
            let (frame, picture) = picture.expect("decodes");
            handed.push((
                time,
                frame,
                picture.width(),
                picture.height(),
                picture.pixels().to_vec(),
            ));
            true
        })
        .expect("walks");
        assert_eq!(handed.len(), taken.frames.len());
        for (took, (time, frame, width, height, pixels)) in taken.frames.iter().zip(handed) {
            assert_eq!((took.source, took.frame), (time, frame));
            assert!(
                read_png(&took.path) == (width, height, pixels),
                "the picture at {time} differs"
            );
        }
        let mut seen = 0;
        each(&source, &times, &mut |_, _| {
            seen += 1;
            seen < 3
        })
        .expect("stops");
        assert_eq!(seen, 3, "false stops the walk");
    }

    #[test]
    fn sizes() {
        assert_eq!(frame_size((1920, 1080), None), Ok((1920, 1080)));
        assert_eq!(frame_size((1920, 1080), Some(640)), Ok((640, 360)));
        assert_eq!(frame_size((1080, 1920), Some(640)), Ok((360, 640)));
        assert_eq!(frame_size((1920, 1080), Some(1920)), Ok((1920, 1080)));
        let zero = frame_size((1920, 1080), Some(0)).expect_err("refused");
        assert!(zero.contains("size is 0"), "{zero}");
        let large = frame_size((1920, 1080), Some(4000)).expect_err("refused");
        assert!(
            large.contains("1920 px") && large.contains("never larger"),
            "{large}"
        );
    }
}
