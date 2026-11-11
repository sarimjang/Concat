// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Two analysis services in one process on one project, as an embedded
//! API's export pre-analysis and the window's auto-analysis are once the
//! window takes the project over: the API's job is still running when the
//! window asks for the same media. The window must neither mistake the
//! running job for a crash nor write over it; it waits, then fills only
//! what is still missing, and the caches end whole.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::Duration;

use concat_core::frame::Frame;
use concat_core::time::FrameRate;
use concat_host::cutout::Progress;
use concat_host::{AnalyseRequest, Cutouts, StabilizeRequest, Stabilizers};
use concat_media::{EncodeOptions, Encoder, FrameSink};
use concat_project::model::Subject;
use concat_vision::stabilize::Motion;
use concat_vision::{MaskStore, ModelId, mask_dir, models};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 72;

/// Two seconds at 30 a second of a textured picture that drifts, so
/// both a segmenter and a motion tracker have something to read.
fn footage(dir: &Path) -> String {
    let path = dir.join("footage.mp4");
    let mut encoder = Encoder::create(
        &path,
        WIDTH,
        HEIGHT,
        FrameRate::THIRTY,
        &EncodeOptions::default(),
    )
    .expect("encodes");
    for index in 0..60u32 {
        let mut frame = Frame::black(WIDTH, HEIGHT);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let v = ((((x + index) * 7) ^ (y * 13)) % 256) as u8;
                frame.set_pixel(x, y, [v, v / 2, 255 - v, 255]);
            }
        }
        encoder.write_frame(&frame).expect("writes");
    }
    encoder.finish().expect("finishes");
    path.to_string_lossy().into_owned()
}

/// A data folder whose person model is a file that will not load, so the
/// analysis answers with the compiled-in model and fetches nothing.
fn offline_data(dir: &Path) -> std::path::PathBuf {
    let data = dir.join("data");
    let file = models::model_file(&data, ModelId::Person);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"not a model").unwrap();
    data
}

#[test]
fn the_window_waits_for_the_apis_cutout_analysis_and_fills_only_the_rest() {
    let scratch = tempfile::tempdir().expect("scratch");
    let media = footage(scratch.path());
    let data = offline_data(scratch.path());
    let project = scratch.path().join("project");
    let request = |ranges: Vec<(f64, f64)>| AnalyseRequest {
        project: project.clone(),
        media_path: media.clone(),
        media_size: (WIDTH, HEIGHT),
        still: false,
        subject: Subject::Person,
        ranges,
    };
    let api_request = request(vec![(0.0, 1.0)]);
    let window_request = request(vec![(0.0, 1.9)]);
    let dir = mask_dir(&project, &media, Subject::Person);

    // The API's export pre-analysis, paused part way through its run.
    let (started, at_work) = mpsc::channel();
    let (resume, resumed) = mpsc::channel::<()>();
    let api_data = data.clone();
    let api = std::thread::spawn(move || {
        let api = Cutouts::new(&api_data);
        let mut paused = false;
        api.analyse(&api_request, &mut |step| {
            if let Progress::Analysing(done) = step
                && done > 0.0
                && !paused
            {
                paused = true;
                started.send(()).unwrap();
                resumed.recv().unwrap();
            }
        })
    });
    at_work
        .recv_timeout(Duration::from_secs(60))
        .expect("the API's analysis began");

    // The window, with its own service, after taking the project over.
    assert!(
        !Cutouts::tripped(&window_request),
        "a job running in this process is not a crash"
    );
    let window = Cutouts::new(&data);
    let (done, finished) = mpsc::channel();
    let waiting = window_request.clone();
    let window = std::thread::spawn(move || {
        let outcome = window.analyse(&waiting, &mut |_| {});
        done.send(()).unwrap();
        outcome
    });
    assert!(
        finished.recv_timeout(Duration::from_millis(300)).is_err(),
        "the window waits while the API writes"
    );
    resume.send(()).unwrap();
    let by_api = api.join().unwrap().expect("the API's analysis");
    let by_window = window.join().unwrap().expect("the window's analysis");

    let store = MaskStore::open(&dir);
    assert!(store.missing(0.0, 1.9).is_empty(), "every instant is there");
    assert_eq!(
        by_api + by_window,
        store.len(),
        "no instant was written twice"
    );
    assert!(by_api > 0 && by_window > 0);
    for millis in (0..1900).step_by(100) {
        assert!(
            store.mask_at(millis as f64 / 1000.0).is_some(),
            "mask at {millis} ms decodes"
        );
    }
    assert!(Cutouts::outstanding(&window_request) == 0);
}

#[test]
fn the_window_waits_for_the_apis_stabilization_and_fills_only_the_rest() {
    let scratch = tempfile::tempdir().expect("scratch");
    let media = footage(scratch.path());
    let project = scratch.path().join("project");
    let request = |ranges: Vec<(f64, f64)>| StabilizeRequest {
        project: project.clone(),
        media_path: media.clone(),
        media_size: Some((WIDTH, HEIGHT)),
        ranges,
    };
    let api_request = request(vec![(0.0, 1.0)]);
    let window_request = request(vec![(0.0, 1.9)]);

    let (started, at_work) = mpsc::channel();
    let (resume, resumed) = mpsc::channel::<()>();
    let api = std::thread::spawn(move || {
        let api = Stabilizers::new();
        let mut paused = false;
        api.analyse_until(&api_request, &AtomicBool::new(false), &mut |done| {
            if done > 0.0 && !paused {
                paused = true;
                started.send(()).unwrap();
                resumed.recv().unwrap();
            }
        })
    });
    at_work
        .recv_timeout(Duration::from_secs(60))
        .expect("the API's measurement began");

    assert!(
        !Stabilizers::tripped(&window_request),
        "a job running in this process is not a crash"
    );
    let (done, finished) = mpsc::channel();
    let waiting = window_request.clone();
    let window = std::thread::spawn(move || {
        let outcome = Stabilizers::new().analyse(&waiting, &mut |_| {});
        done.send(()).unwrap();
        outcome
    });
    assert!(
        finished.recv_timeout(Duration::from_millis(300)).is_err(),
        "the window waits while the API writes"
    );
    resume.send(()).unwrap();
    assert!(api.join().unwrap().expect("the API's measurement") > 0);
    assert!(window.join().unwrap().expect("the window's measurement") > 0);

    let motion = Motion::read(&Stabilizers::dir(&window_request)).expect("motion");
    assert!(
        motion.missing(&[(0.0, 1.9)]).is_empty(),
        "covered: {:?}",
        motion.covered
    );
    assert!(Stabilizers::outstanding(&window_request).is_empty());
}
