// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! [`Request::MediaFrames`]: pictures of a bin video at source times, as
//! files in the project's cache, a page per call.
//!
//! The frames are in `media-source` px: a box measured on one goes to
//! `setClipMaskRect` with `space: "media-source"`, `unit: "px"` as it is,
//! or divided by [`MediaFrames::scale`] when the frames were asked smaller.
//! What a time means, which picture it is and where the files go are
//! `concat_host::frames`'; this finds the media, says no in the API's
//! words, and writes only where the API may.
//!
//! [`Request::MediaFrames`]: crate::Request::MediaFrames

use std::collections::HashSet;
use std::path::Path;

use concat_host::frames::{self, Format, Series, Source};
use concat_project::model::{ColorRange, MediaKind};
use serde::{Deserialize, Serialize};

use crate::{Api, ApiError, ErrorCode};

/// The most frames one call returns: a page is decoded while every other
/// caller of the API waits.
pub const MAX_FRAMES_PER_CALL: usize = 100;

/// What a [`crate::Request::MediaFrames`] asks, beside the project and the
/// media.
pub(crate) struct Ask {
    pub every: Option<f64>,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub times: Option<Vec<f64>>,
    pub size: Option<u32>,
    pub format: Format,
    pub from: usize,
    pub limit: Option<usize>,
}

/// A width and a height in pixels.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct FrameSize {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

/// One frame of a [`MediaFrames`] page.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFrame {
    /// The source time asked for, in seconds.
    pub source_time: f64,
    /// The timestamp of the picture on screen then, in seconds: at or just
    /// before `sourceTime`.
    pub frame_time: f64,
    /// The file.
    pub path: String,
}

/// [`crate::Request::MediaFrames`]: one page of frames.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFrames {
    /// The bin item.
    pub media_id: String,
    /// "jpeg" or "png".
    pub format: Format,
    /// The media's own size: the `media-source` px a mask box is given in.
    pub media: FrameSize,
    /// The frames' size.
    pub frame: FrameSize,
    /// `frame.width / media.width`: a box measured on a frame, divided by
    /// this (y by `frame.height / media.height`), is in `media-source` px.
    pub scale: f64,
    /// Frames in the whole series.
    pub total: usize,
    /// The index of this page's first frame.
    pub from: usize,
    /// The `from` of the next page; absent on the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
    /// The source time of frame `next`, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_time: Option<f64>,
    /// Pictures decoded for this page.
    pub decoded: usize,
    /// Frames whose file was already there from an earlier call.
    pub reused: usize,
    /// The page, in the order its times were asked.
    pub frames: Vec<MediaFrame>,
}

impl Api {
    /// [`crate::Request::MediaFrames`].
    pub(crate) fn media_frames(
        &self,
        path: &str,
        media_id: &str,
        ask: Ask,
    ) -> Result<MediaFrames, ApiError> {
        let project = self.session(path)?.project();
        let item = project.media_by_id(media_id).ok_or_else(|| {
            ApiError::new(
                ErrorCode::NotFound,
                format!("no media {media_id:?} in this project's bin"),
            )
        })?;
        match item.kind {
            MediaKind::Video => {}
            MediaKind::Audio => {
                return Err(ApiError::invalid(format!(
                    "media {media_id:?} is audio: it has no pictures to take frames of"
                )));
            }
            MediaKind::Image => {
                return Err(ApiError::invalid(format!(
                    "media {media_id:?} is a still image: its one picture is the file itself, {}",
                    item.path
                )));
            }
        }
        let limit = match ask.limit {
            None => MAX_FRAMES_PER_CALL,
            Some(limit) if (1..=MAX_FRAMES_PER_CALL).contains(&limit) => limit,
            Some(limit) => {
                return Err(ApiError::invalid(format!(
                    "limit is {limit}: a page holds 1 to {MAX_FRAMES_PER_CALL} frames"
                )));
            }
        };
        if ask.every.is_some() == ask.times.is_some() {
            return Err(ApiError::invalid(if ask.every.is_some() {
                "every and times are both given: name the frames by one, not both"
            } else {
                "name the frames by every or times: every seconds from start to end, or a list of source times"
            }));
        }

        let failed = |why: String| ApiError::failed(format!("media {media_id:?}: {why}"));
        let info = concat_media::probe(&item.path)
            .map_err(|error| failed(concat_host::media::describe(error)))?;
        let video = info
            .require_video()
            .map_err(|error| failed(concat_host::media::describe(error)))?;
        let length = info
            .duration
            .map(|duration| duration.as_f64())
            .or(item.duration)
            .ok_or_else(|| {
                ApiError::invalid(format!(
                    "the length of {} is unknown, so no source time can be checked against it",
                    item.path
                ))
            })?;
        let series = match (ask.every, ask.times) {
            (Some(every), _) => Series::every(
                ask.start.unwrap_or(0.0),
                ask.end.unwrap_or(length),
                every,
                length,
            ),
            (None, Some(times)) => Series::list(&times, length),
            (None, None) => unreachable!("one of the two, checked above"),
        }
        .map_err(ApiError::invalid)?;
        let native = (video.width, video.height);
        let size = frames::frame_size(native, ask.size).map_err(ApiError::invalid)?;
        let key = frames::media_key(&item.path)
            .ok_or_else(|| failed(format!("could not read {}", item.path)))?;
        let range = item.color_range.map(|range| match range {
            ColorRange::Limited => concat_media::ColorRange::Limited,
            ColorRange::Full => concat_media::ColorRange::Full,
        });

        let root = Path::new(path);
        let folder = frames::folder(root, &key, size, ask.format, range);
        self.writable(&folder.to_string_lossy())?;
        // Writes and the sweep stay in the project's own cache: a link at
        // `cache`, `cache/frames` or a media key's folder would take them to
        // wherever it points, roots or no roots.
        let cache = crate::resolved(root).join("cache").join("frames");
        let lands = crate::resolved(&folder);
        if !lands.starts_with(&cache) {
            return Err(ApiError::new(
                ErrorCode::Refused,
                format!(
                    "{} leads to {} through a link: frames are written only into the project's own cache/frames folder; replace the link with a folder",
                    folder.display(),
                    lands.display()
                ),
            ));
        }
        // A bin item whose file cannot be stat'ed - a drive unplugged - has
        // no key to keep its frames by, so nothing is swept until it is back.
        let keep: Option<HashSet<String>> = project
            .media
            .iter()
            .map(|media| frames::media_key(&media.path))
            .collect();
        if let Some(keep) = keep {
            frames::sweep(root, &keep);
        }

        let page = series.page(ask.from, limit);
        let source = Source {
            path: &item.path,
            native,
            size,
            range,
        };
        let taken = frames::take(&folder, &source, ask.format, &page.times).map_err(failed)?;
        let media = FrameSize {
            width: item.width.unwrap_or(native.0),
            height: item.height.unwrap_or(native.1),
        };
        Ok(MediaFrames {
            media_id: media_id.to_owned(),
            format: ask.format,
            media,
            frame: FrameSize {
                width: size.0,
                height: size.1,
            },
            scale: f64::from(size.0) / f64::from(media.width.max(1)),
            total: series.total(),
            from: ask.from,
            next: page.next,
            next_time: page.next_time.map(frames::seconds),
            decoded: taken.decoded,
            reused: taken.reused,
            frames: taken
                .frames
                .into_iter()
                .map(|took| MediaFrame {
                    source_time: frames::seconds(took.source),
                    frame_time: frames::seconds(took.frame),
                    path: took.path.to_string_lossy().into_owned(),
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Reply, Request, Response};
    use concat_core::frame::Frame;
    use concat_core::time::FrameRate;
    use concat_media::{EncodeOptions, Encoder, FrameSink};
    use concat_project::Command;
    use concat_project::commands::NewMedia;
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    struct Bench {
        api: Api,
        scratch: tempfile::TempDir,
        project: String,
        footage: String,
        media_id: String,
    }

    /// An API on a scratch folder with one project open whose bin holds
    /// three seconds of 64 by 32 video at 30 a second, imported as the
    /// window imports it.
    fn bench() -> Bench {
        let scratch = tempfile::tempdir().expect("scratch");
        let dirs = crate::AppDirs {
            config: scratch.path().join("config"),
            data: scratch.path().join("data"),
        };
        let events = Arc::new(Mutex::new(Vec::<Event>::new()));
        let mut api = Api::with_dirs(
            dirs,
            Arc::new(move |event| events.lock().expect("events").push(event)),
        );
        let footage = scratch.path().join("footage.mp4");
        let mut encoder = Encoder::create(
            &footage,
            64,
            32,
            FrameRate::THIRTY,
            &EncodeOptions::default(),
        )
        .expect("encodes");
        for index in 0..90u32 {
            let mut frame = Frame::black(64, 32);
            frame.fill([(index * 2) as u8, 90, 160, 255]);
            encoder.write_frame(&frame).expect("writes");
        }
        encoder.finish().expect("finishes");
        let footage = footage.to_string_lossy().into_owned();
        ok(api.dispatch(Request::ProjectCreate {
            location: scratch.path().to_string_lossy().into_owned(),
            name: "Cut".to_owned(),
            video: None,
        }));
        let project = scratch.path().join("Cut").to_string_lossy().into_owned();
        let Reply::View(view) = ok(api.dispatch(Request::MediaImport {
            path: project.clone(),
            file: footage.clone(),
        })) else {
            panic!("not a view");
        };
        let media_id = view.project.media[0].id.clone();
        Bench {
            api,
            scratch,
            project,
            footage,
            media_id,
        }
    }

    fn ok(response: Response) -> Reply {
        match response {
            Response::Result(reply) => reply,
            Response::Error(error) => panic!("refused: {error}"),
        }
    }

    fn frames_of(bench: &mut Bench, fields: serde_json::Value) -> Result<MediaFrames, ApiError> {
        let mut request = json!({
            "method": "media.frames",
            "path": bench.project,
            "mediaId": bench.media_id,
        });
        for (key, value) in fields.as_object().expect("fields") {
            request[key] = value.clone();
        }
        let request: Request = serde_json::from_value(request).expect("a request");
        match bench.api.dispatch(request) {
            Response::Result(Reply::MediaFrames(frames)) => Ok(frames),
            Response::Result(_) => panic!("not frames"),
            Response::Error(error) => Err(error),
        }
    }

    fn refused(
        bench: &mut Bench,
        fields: serde_json::Value,
        code: ErrorCode,
        says: &str,
    ) -> String {
        let error = frames_of(bench, fields).expect_err("refused");
        assert_eq!(error.code, code, "{}", error.message);
        assert!(
            error.message.contains(says),
            "{:?} lacks {says:?}",
            error.message
        );
        assert!(
            !frames::frames_root(Path::new(&bench.project)).exists(),
            "a refusal wrote frames"
        );
        error.message
    }

    fn add(bench: &mut Bench, item: NewMedia) -> String {
        let Reply::View(view) = ok(bench.api.dispatch(Request::EditApply {
            path: bench.project.clone(),
            command: Box::new(Command::AddMedia { item }),
        })) else {
            panic!("not a view");
        };
        view.project.media.last().expect("added").id.clone()
    }

    fn described(path: &str, kind: MediaKind) -> NewMedia {
        NewMedia {
            path: path.to_owned(),
            name: "described".to_owned(),
            duration: Some(3.0),
            kind,
            width: (kind != MediaKind::Audio).then_some(64),
            height: (kind != MediaKind::Audio).then_some(32),
            frame_rate: None,
            frame_rate_fraction: None,
            video_codec: None,
            audio_codec: None,
            has_audio: kind == MediaKind::Audio,
            audio_tracks: Vec::new(),
            origin: None,
            color_space: Default::default(),
        }
    }

    #[test]
    fn media_frames_every_second_lists_files_of_the_medias_own_size() {
        let mut bench = bench();
        let Reply::Document(before) = ok(bench.api.dispatch(Request::ProjectDocument {
            path: bench.project.clone(),
        })) else {
            panic!("not a document");
        };
        let page = frames_of(&mut bench, json!({ "every": 1.0, "format": "png" })).expect("frames");
        assert_eq!(page.media_id, bench.media_id);
        assert_eq!(page.format, Format::Png);
        assert_eq!(
            page.media,
            FrameSize {
                width: 64,
                height: 32
            }
        );
        assert_eq!(page.frame, page.media);
        assert_eq!(page.scale, 1.0);
        assert_eq!(
            (page.total, page.from, page.next, page.next_time),
            (3, 0, None, None)
        );
        assert_eq!((page.decoded, page.reused), (3, 0));
        let times: Vec<f64> = page.frames.iter().map(|frame| frame.source_time).collect();
        assert_eq!(times, vec![0.0, 1.0, 2.0]);
        let cache = frames::frames_root(Path::new(&bench.project));
        for frame in &page.frames {
            assert!(frame.frame_time <= frame.source_time + 1e-3, "{frame:?}");
            assert!(Path::new(&frame.path).starts_with(&cache), "{frame:?}");
            assert!(Path::new(&frame.path).is_file(), "{frame:?}");
        }
        let Reply::Document(after) = ok(bench.api.dispatch(Request::ProjectDocument {
            path: bench.project.clone(),
        })) else {
            panic!("not a document");
        };
        assert_eq!(before, after, "the project is as it was");
        let Reply::View(view) = ok(bench.api.dispatch(Request::ProjectGet {
            path: bench.project.clone(),
        })) else {
            panic!("not a view");
        };
        assert!(view.can_undo, "the import is still the last edit");
        ok(bench.api.dispatch(Request::EditUndo {
            path: bench.project.clone(),
        }));
        let Reply::View(view) = ok(bench.api.dispatch(Request::ProjectGet {
            path: bench.project.clone(),
        })) else {
            panic!("not a view");
        };
        assert!(
            view.project.media.is_empty(),
            "one undo takes the import back"
        );
    }

    #[test]
    fn media_frames_smaller_say_their_scale() {
        let mut bench = bench();
        let page = frames_of(&mut bench, json!({ "times": [1.5], "size": 32 })).expect("frames");
        assert_eq!(page.format, Format::Jpeg);
        assert_eq!(
            page.frame,
            FrameSize {
                width: 32,
                height: 16
            }
        );
        assert_eq!(
            page.media,
            FrameSize {
                width: 64,
                height: 32
            }
        );
        assert_eq!(page.scale, 0.5);
        assert!(
            page.frames[0].path.ends_with(".jpeg"),
            "{:?}",
            page.frames[0]
        );
    }

    #[test]
    fn media_frames_pages_of_one_cover_the_series_once() {
        let mut bench = bench();
        let mut from = Some(0);
        let mut seen = Vec::new();
        while let Some(at) = from {
            let page = frames_of(
                &mut bench,
                json!({ "every": 0.5, "end": 2.5, "limit": 1, "from": at }),
            )
            .expect("frames");
            assert_eq!(page.total, 5);
            assert_eq!(page.frames.len(), 1);
            if let Some(next) = page.next {
                assert_eq!(next, at + 1);
                assert_eq!(page.next_time, Some(next as f64 * 0.5));
            }
            seen.push(page.frames[0].source_time);
            from = page.next;
            assert!(seen.len() <= 5, "the pages do not end");
        }
        assert_eq!(seen, vec![0.0, 0.5, 1.0, 1.5, 2.0]);
        let past =
            frames_of(&mut bench, json!({ "every": 0.5, "end": 2.5, "from": 5 })).expect("frames");
        assert!(past.frames.is_empty() && past.next.is_none(), "{past:?}");
    }

    #[test]
    fn media_frames_sent_again_decode_nothing() {
        let mut bench = bench();
        let ask = json!({ "every": 1.0, "format": "png" });
        let first = frames_of(&mut bench, ask.clone()).expect("frames");
        let stamps: Vec<_> = first
            .frames
            .iter()
            .map(|frame| {
                std::fs::metadata(&frame.path)
                    .and_then(|meta| meta.modified())
                    .expect("a file")
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let again = frames_of(&mut bench, ask).expect("frames");
        assert_eq!((again.decoded, again.reused), (0, 3));
        assert_eq!(again.frames, first.frames);
        for (frame, stamp) in again.frames.iter().zip(stamps) {
            let now = std::fs::metadata(&frame.path)
                .and_then(|meta| meta.modified())
                .expect("a file");
            assert_eq!(now, stamp, "{frame:?} was written again");
        }
    }

    #[test]
    fn media_frames_of_media_gone_from_the_bin_are_swept() {
        let mut bench = bench();
        let first = frames_of(&mut bench, json!({ "times": [0.5] })).expect("frames");
        let old = Path::new(&first.frames[0].path)
            .parent()
            .and_then(Path::parent)
            .expect("the media's folder")
            .to_path_buf();
        // Replaced by a longer file under the same name: another key.
        let mut encoder = Encoder::create(
            &bench.footage,
            64,
            32,
            FrameRate::THIRTY,
            &EncodeOptions::default(),
        )
        .expect("encodes");
        for _ in 0..120 {
            encoder.write_frame(&Frame::black(64, 32)).expect("writes");
        }
        encoder.finish().expect("finishes");
        let again = frames_of(&mut bench, json!({ "times": [0.5] })).expect("frames");
        assert_eq!(again.decoded, 1);
        assert!(!old.exists(), "the old file's frames are gone");
        assert!(Path::new(&again.frames[0].path).is_file());
    }

    #[test]
    fn media_frames_keep_the_frames_of_media_that_is_offline() {
        let mut bench = bench();
        let other = bench.scratch.path().join("other.mp4");
        std::fs::copy(&bench.footage, &other).expect("copies");
        let Reply::View(view) = ok(bench.api.dispatch(Request::MediaImport {
            path: bench.project.clone(),
            file: other.to_string_lossy().into_owned(),
        })) else {
            panic!("not a view");
        };
        let other_id = view.project.media.last().expect("imported").id.clone();
        let kept =
            frames_of(&mut bench, json!({ "mediaId": other_id, "times": [0.5] })).expect("frames");
        // The drive it was on is unplugged: its file cannot be stat'ed.
        std::fs::remove_file(&other).expect("removes");
        frames_of(&mut bench, json!({ "times": [0.5] })).expect("frames");
        assert!(
            Path::new(&kept.frames[0].path).is_file(),
            "frames of media that is only offline are kept"
        );
    }

    /// `cache/frames` replaced by a link to `target`, which holds a folder
    /// a sweep would take for a stale media key: the file in it.
    fn link_frames_to(bench: &Bench, target: &Path) -> std::path::PathBuf {
        let stale = target.join("00000000deadbeef");
        std::fs::create_dir_all(&stale).expect("a folder");
        std::fs::write(stale.join("sentinel"), b"keep").expect("writes");
        let root = frames::frames_root(Path::new(&bench.project));
        std::fs::create_dir_all(root.parent().expect("cache")).expect("a folder");
        let _ = std::fs::remove_dir_all(&root);
        std::os::unix::fs::symlink(target, &root).expect("links");
        stale.join("sentinel")
    }

    fn refused_through_a_link(bench: &mut Bench, sentinel: &Path) {
        let outcome = frames_of(bench, json!({ "times": [0.5] }));
        assert!(
            sentinel.is_file(),
            "the call deleted {}",
            sentinel.display()
        );
        let error = outcome.expect_err("refused");
        assert_eq!(error.code, ErrorCode::Refused, "{}", error.message);
        assert!(error.message.contains("cache/frames"), "{}", error.message);
        println!("refusal: {}", error.message);
    }

    #[test]
    fn media_frames_never_follow_a_linked_cache_into_the_roots() {
        let mut bench = bench();
        bench
            .api
            .restrict_writes_to(vec![bench.scratch.path().to_path_buf()]);
        let target = bench.scratch.path().join("work");
        let sentinel = link_frames_to(&bench, &target);
        refused_through_a_link(&mut bench, &sentinel);
    }

    #[test]
    fn media_frames_never_follow_a_linked_cache_out_of_the_roots() {
        let mut bench = bench();
        bench
            .api
            .restrict_writes_to(vec![PathBuf::from(&bench.project)]);
        let outside = tempfile::tempdir().expect("outside");
        let sentinel = link_frames_to(&bench, outside.path());
        refused_through_a_link(&mut bench, &sentinel);
    }

    #[test]
    fn media_frames_never_follow_a_linked_cache_with_no_roots() {
        let mut bench = bench();
        let outside = tempfile::tempdir().expect("outside");
        let sentinel = link_frames_to(&bench, outside.path());
        refused_through_a_link(&mut bench, &sentinel);
    }

    #[test]
    fn media_frames_decode_again_when_the_range_changes() {
        let mut bench = bench();
        let ask = json!({ "times": [1.0], "format": "png" });
        let tag = frames_of(&mut bench, ask.clone()).expect("frames");
        let tag_bytes = std::fs::read(&tag.frames[0].path).expect("a file");
        ok(bench.api.dispatch(Request::EditApply {
            path: bench.project.clone(),
            command: Box::new(Command::SetMediaColorRange {
                media_id: bench.media_id.clone(),
                range: Some(ColorRange::Full),
            }),
        }));
        let full = frames_of(&mut bench, ask.clone()).expect("frames");
        assert_eq!((full.decoded, full.reused), (1, 0));
        let full_bytes = std::fs::read(&full.frames[0].path).expect("a file");
        assert_ne!(full_bytes, tag_bytes, "full range reads other pixels");
        std::fs::remove_dir_all(frames::frames_root(Path::new(&bench.project))).expect("clears");
        let fresh = frames_of(&mut bench, ask).expect("frames");
        assert_eq!(fresh.decoded, 1);
        assert_eq!(
            std::fs::read(&fresh.frames[0].path).expect("a file"),
            full_bytes,
            "the frame after the change is the frame a cleared cache decodes"
        );
    }

    #[test]
    fn media_frames_of_a_file_gone_name_the_media() {
        let mut bench = bench();
        std::fs::remove_file(&bench.footage).expect("removes");
        let error = frames_of(&mut bench, json!({ "every": 1.0 })).expect_err("refused");
        assert_eq!(error.code, ErrorCode::Failed);
        assert!(
            error
                .message
                .contains(&format!("media {:?}", bench.media_id)),
            "{}",
            error.message
        );
        println!("refusal: {}", error.message);
    }

    #[test]
    fn media_frames_refusals() {
        let mut bench = bench();
        let not_open = {
            let request: Request = serde_json::from_value(json!({
                "method": "media.frames", "path": "/nowhere/Cut", "mediaId": "m1", "every": 1.0
            }))
            .expect("a request");
            match bench.api.dispatch(request) {
                Response::Error(error) => error,
                Response::Result(_) => panic!("worked"),
            }
        };
        assert_eq!(not_open.code, ErrorCode::NotOpen);
        let mut said = vec![not_open.message];
        said.push(refused(
            &mut bench,
            json!({ "mediaId": "m9", "every": 1.0 }),
            ErrorCode::NotFound,
            "m9",
        ));
        let audio = add(&mut bench, described("/tmp/tone.wav", MediaKind::Audio));
        said.push(refused(
            &mut bench,
            json!({ "mediaId": audio, "every": 1.0 }),
            ErrorCode::Invalid,
            "audio",
        ));
        let still = add(&mut bench, described("/tmp/still.png", MediaKind::Image));
        said.push(refused(
            &mut bench,
            json!({ "mediaId": still, "every": 1.0 }),
            ErrorCode::Invalid,
            "still image",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "times": [1.0] }),
            ErrorCode::Invalid,
            "not both",
        ));
        said.push(refused(
            &mut bench,
            json!({}),
            ErrorCode::Invalid,
            "every or times",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 0.0 }),
            ErrorCode::Invalid,
            "every is 0",
        ));
        said.push(refused(
            &mut bench,
            json!({ "times": [] }),
            ErrorCode::Invalid,
            "times is empty",
        ));
        said.push(refused(
            &mut bench,
            json!({ "times": vec![1.0; 10_001] }),
            ErrorCode::Invalid,
            "10000",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 0.000001 }),
            ErrorCode::Invalid,
            "1000000",
        ));
        said.push(refused(
            &mut bench,
            json!({ "times": [-1.0] }),
            ErrorCode::Invalid,
            "times[0] is -1",
        ));
        said.push(refused(
            &mut bench,
            json!({ "times": [1.0, 3.5] }),
            ErrorCode::Invalid,
            "times[1] is 3.5",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "start": 2.0, "end": 2.0 }),
            ErrorCode::Invalid,
            "not before end",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "end": 9.0 }),
            ErrorCode::Invalid,
            "end is 9",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "size": 0 }),
            ErrorCode::Invalid,
            "size is 0",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "size": 200 }),
            ErrorCode::Invalid,
            "never larger",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "limit": 0 }),
            ErrorCode::Invalid,
            "limit is 0",
        ));
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0, "limit": 101 }),
            ErrorCode::Invalid,
            "limit is 101",
        ));
        let format = serde_json::from_value::<Request>(json!({
            "method": "media.frames", "path": bench.project, "mediaId": bench.media_id,
            "every": 1.0, "format": "gif"
        }))
        .expect_err("not a format");
        assert!(format.to_string().contains("gif"), "{format}");
        said.push(format.to_string());
        let elsewhere = bench.scratch.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).expect("a folder");
        bench.api.restrict_writes_to(vec![elsewhere]);
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0 }),
            ErrorCode::Refused,
            "outside where this API writes",
        ));
        bench.api.restrict_writes_to(Vec::new());
        std::fs::remove_file(&bench.footage).expect("removes");
        said.push(refused(
            &mut bench,
            json!({ "every": 1.0 }),
            ErrorCode::Failed,
            "footage.mp4",
        ));
        for message in said {
            println!("refusal: {message}");
        }
    }
}
