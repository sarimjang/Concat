//! What a stream has to report before a frame of it can be named, and which
//! frame that is.

use super::*;

/// A stream of `ticks` in decoding order, each 1/`rate` s, whose last frame
/// lasts `last` by the sample table and then by the decoder.
pub(super) fn stream(rate: i128, ticks: &[i64], last: &[i64]) -> PresentedStream {
    let sources = [TerminalSource::SampleTable, TerminalSource::DecodedFrame];
    PresentedStream {
        key: StreamKey {
            blob_digest: "clip".into(),
            stream_index: 0,
        },
        time_base: ratio(1, rate),
        frames: ticks.iter().copied().map(Some).collect(),
        edits: Vec::new(),
        terminal: (last.iter().zip(sources))
            .map(|(&ticks, source)| TerminalDuration { source, ticks })
            .collect(),
        decoder: Decoder {
            backend: DecoderBackend::Software,
            threads: 4.try_into().unwrap(),
        },
    }
}

fn shown(start_pts: i64, length: WideTime) -> EditSegment {
    EditSegment { start_pts, length }
}

type Selected = Vec<Result<usize, &'static str>>;

fn select(evidence: &PresentationEvidence, at: &[WideTime]) -> Selected {
    let frame = |at: &WideTime| evidence.select(*at).map_err(|e| e.code());
    at.iter().map(frame).collect()
}

// spectra-scenario: composition-evaluation / Native presentation intervals
#[test]
fn a_frame_is_on_from_its_own_timestamp_until_the_next() {
    let at = [
        wt(39, 1000),
        wt(1, 25),
        wt(99, 1000),
        wt(1, 10),
        wt(199, 1000),
        wt(1, 5),
        wt(-1, 1000),
        wt(0, 1),
    ];
    let expected = vec![
        Ok(0),
        Ok(1),
        Ok(1),
        Ok(2),
        Ok(3),
        Err("coverage"),
        Err("coverage"),
        Ok(0),
    ];
    let plain = PresentationEvidence::new(stream(100, &[0, 4, 10, 15], &[5])).unwrap();
    assert_eq!(plain.coverage_end(), wt(1, 5));
    assert_eq!(select(&plain, &at), expected);
    // The same frames in a finer time base, from a timestamp of 3600 on.
    let ticks = [3600, 7200, 12_600, 17_100];
    let late = PresentationEvidence::new(stream(90_000, &ticks, &[4500])).unwrap();
    assert_eq!(late.coverage_end(), wt(1, 5));
    assert_eq!(select(&late, &at), expected);
    // And decoded in another order than they are shown in.
    let ticks = [3600, 17_100, 7200, 12_600];
    let reordered = PresentationEvidence::new(stream(90_000, &ticks, &[4500, 4500])).unwrap();
    assert_eq!(select(&reordered, &at), expected);
}

// spectra-scenario: composition-evaluation / Native presentation intervals
#[test]
fn frames_are_counted_in_the_order_they_are_shown() {
    let evidence = PresentationEvidence::new(stream(25, &[0, 3, 1, 2, 4], &[1])).unwrap();
    assert_eq!(select(&evidence, &[wt(3, 50)]), [Ok(1)]);
    assert_eq!(select(&evidence, &[wt(3, 25), wt(4, 25)]), [Ok(3), Ok(4)]);
}

/// Every way a report can fall short, beside the one that does not.
// spectra-scenario: composition-evaluation / Presentation evidence and backend identity
#[test]
fn a_report_that_leaves_a_frame_open_is_refused() {
    let fine = || stream(1, &[0, 1, 2, 3], &[1, 1]);
    let made = |change: &dyn Fn(&mut PresentedStream)| {
        let mut stream = fine();
        change(&mut stream);
        PresentationEvidence::new(stream)
            .map(|made| made.coverage_end())
            .map_err(|e| e.code())
    };
    assert_eq!(made(&|_| ()), Ok(wt(4, 1)));
    assert_eq!(made(&|s| s.edits = vec![shown(1, wt(2, 1))]), Ok(wt(2, 1)));
    type Change = Box<dyn Fn(&mut PresentedStream)>;
    let cases: Vec<(&str, Change)> = vec![
        ("no timestamp", Box::new(|s| s.frames[2] = None)),
        ("one twice", Box::new(|s| s.frames[2] = Some(1))),
        ("no frame", Box::new(|s| s.frames.clear())),
        ("no such length", Box::new(|s| s.terminal[1].ticks = 2)),
        (
            "no length",
            Box::new(|s| s.terminal.iter_mut().for_each(|t| t.ticks = 0)),
        ),
        (
            "below 0",
            Box::new(|s| s.terminal.iter_mut().for_each(|t| t.ticks = -1)),
        ),
        ("no time base", Box::new(|s| s.time_base = ratio(0, 1))),
        ("backwards", Box::new(|s| s.time_base = ratio(-1, 1))),
        (
            "between frames",
            Box::new(|s| s.edits = vec![shown(5, wt(1, 1))]),
        ),
        (
            "empty segment",
            Box::new(|s| s.edits = vec![shown(1, wt(0, 1))]),
        ),
        (
            "negative segment",
            Box::new(|s| s.edits = vec![shown(1, wt(-1, 1))]),
        ),
        (
            "two segments",
            Box::new(|s| s.edits = vec![shown(0, wt(1, 1)), shown(2, wt(1, 1))]),
        ),
        (
            "one frame, how long",
            Box::new(|s| {
                s.frames.truncate(1);
                s.terminal.clear();
            }),
        ),
    ];
    for (what, change) in cases {
        assert_eq!(made(&*change), Err("presentationEvidence"), "{what}");
    }
    // A tick so long that the second frame is at no representable time.
    let far = made(&|s| s.time_base = ratio(i128::MAX, 1));
    assert_eq!(far, Err("numericRepresentability"));
}

/// The stream, the frame by its place and its timestamp, and the numbers that
/// do not agree. What was reported does not say which of them is wrong.
#[test]
fn a_refused_report_says_which_frame_and_which_numbers() {
    let mut wrong = Vec::new();
    let mut told = |named: &[&str], change: &dyn Fn(&mut PresentedStream)| {
        let mut stream = stream(1, &[3, 5, 4, 6], &[1, 1]);
        change(&mut stream);
        let message = PresentationEvidence::new(stream).unwrap_err().to_string();
        let led = message.starts_with("stream 0 of blob clip: ");
        if !led || !named.iter().all(|part| message.contains(part)) {
            wrong.push(format!("{named:?}: {message}"));
        }
    };
    told(&["frame 2 as decoded"], &|s| s.frames[2] = None);
    told(&["frame 1 at PTS 5 and frame 2"], &|s| {
        s.frames[2] = Some(5)
    });
    told(&["frame 3 at PTS 6", "ticks: 1", "ticks: 2"], &|s| {
        s.terminal[1].ticks = 2;
    });
    told(&["frame 3 at PTS 6", "ticks: 0"], &|s| {
        s.terminal = vec![TerminalDuration {
            source: TerminalSource::SampleTable,
            ticks: 0,
        }];
    });
    told(&["start_pts: 7", "frame 3 at PTS 6"], &|s| {
        s.edits = vec![shown(7, wt(1, 1))]
    });
    let two = vec![shown(3, wt(1, 1)), shown(5, wt(1, 1))];
    told(&["2 segments", "start_pts: 3"], &|s| s.edits = two.clone());
    told(
        &["1 segments", "start_pts: 3", &format!("{:?}", wt(0, 1))],
        &|s| s.edits = vec![shown(3, wt(0, 1))],
    );
    told(&["frame 0 at PTS 3"], &|s| {
        s.frames.truncate(1);
        s.terminal.clear();
    });
    told(&["frame 2 at PTS 5"], &|s| {
        s.time_base = ratio(i128::MAX, 1)
    });
    told(&[&format!("time base {:?}", ratio(-1, 1))], &|s| {
        s.time_base = ratio(-1, 1)
    });
    // How long a file says its frame is may be out of reach too.
    told(&["frame 1 at PTS 1", "2 ticks long"], &|s| {
        *s = stream(1, &[0, 1], &[2]);
        s.time_base = ratio(i128::MAX / 2, 1);
    });
    assert!(wrong.is_empty(), "{wrong:#?}");

    let fine = PresentationEvidence::new(stream(1, &[3, 5, 4, 6], &[1])).unwrap();
    let past = fine.select(wt(4, 1)).unwrap_err().to_string();
    assert!(past.contains("stream 0 of blob clip"), "{past}");
    assert!(past.contains("frame 3 at PTS 6"), "{past}");
}

/// A frame of a segment is counted from the first of that, as a sample
/// counts it, and the message says which one that is.
#[test]
fn a_frame_in_a_segment_says_what_it_is_counted_from() {
    let made = |rate: Ratio128| {
        let mut stream = stream(1, &[3, 5, 4, 6], &[1]);
        stream.time_base = rate;
        stream.edits = vec![shown(4, wt(3, 1))];
        PresentationEvidence::new(stream)
    };
    let fine = made(ratio(1, 1)).unwrap();
    let past = fine.select(wt(3, 1)).unwrap_err().to_string();
    let last = "by frame 2 at PTS 6, counted from PTS 4";
    assert!(past.ends_with(last), "{past}");
    let far = made(ratio(i128::MAX, 1)).unwrap_err().to_string();
    let second = "frame 2 at PTS 6, counted from PTS 4: ";
    assert!(far.contains(second), "{far}");
}

// spectra-scenario: composition-evaluation / Presentation evidence and backend identity
#[test]
fn a_segment_only_ever_shortens_what_is_covered() {
    let cut = |rate, ticks: &[i64], last: &[i64], segment| {
        let mut stream = stream(rate, ticks, last);
        stream.edits = vec![segment];
        PresentationEvidence::new(stream).unwrap()
    };
    // The frame at 3 is where the one before it ends, and is not shown.
    let first = cut(1, &[0, 1, 2, 3], &[1], shown(0, wt(3, 1)));
    assert_eq!(first.coverage_end(), wt(3, 1));
    let at = [wt(0, 1), wt(1, 1), wt(2, 1), wt(5, 2), wt(3, 1)];
    assert_eq!(
        select(&first, &at),
        [Ok(0), Ok(1), Ok(2), Ok(2), Err("coverage")]
    );
    // It counts from its own first frame, and ends inside its last one.
    let later = cut(1, &[0, 1, 2, 3], &[], shown(1, wt(3, 2)));
    assert_eq!(later.coverage_end(), wt(3, 2));
    assert_eq!(
        select(&later, &at),
        [
            Ok(0),
            Ok(1),
            Err("coverage"),
            Err("coverage"),
            Err("coverage")
        ]
    );

    let hundred: Vec<i64> = (0..100).collect();
    let past_the_end = shown(0, wt(4167, 1000));
    let proven = cut(24, &hundred, &[1], past_the_end);
    assert_eq!(proven.coverage_end(), wt(25, 6));
    assert_eq!(select(&proven, &[wt(99, 24)]), [Ok(99)]);
    let open = cut(24, &hundred, &[], past_the_end);
    assert_eq!(open.coverage_end(), wt(99, 24));
    assert_eq!(
        select(&open, &[wt(197, 48), wt(99, 24)]),
        [Ok(98), Err("coverage")]
    );
}
