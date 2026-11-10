// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Research harness, not run by `cargo test`: record what OCR saw on every
//! sample of a media file once, then merge the recording under other rules
//! as often as wanted, without reading a picture again.
//!
//! `record` needs the models and the footage:
//!
//! ```text
//! CONCAT_OCR_MODELS=<dir> CONCAT_OCR_MEDIA=<file> CONCAT_OCR_RULES=<rules.json> \
//! CONCAT_OCR_RECORD=<out.jsonl> [CONCAT_OCR_RANGE=<start>,<end>] [CONCAT_OCR_EVERY=0.5] \
//! cargo test --profile quick -p concat-api --test ocr_replay -- --ignored --exact record
//! ```
//!
//! `replay` merges a recording under `CONCAT_OCR_RULES` (every anchor's
//! spellings must be ones the recording scored) and writes the spans and the
//! report as `ocr_redaction` returns them, to `CONCAT_OCR_OUT`:
//!
//! ```text
//! CONCAT_OCR_RECORD=<in.jsonl> CONCAT_OCR_RULES=<rules.json> CONCAT_OCR_OUT=<result.json> \
//! [CONCAT_OCR_RANGE=<start>,<end>] cargo test --profile quick -p concat-api --test ocr_replay -- --ignored --exact replay
//! ```

use std::io::{BufRead, Write};
use std::path::PathBuf;

use concat_host::frames;
use concat_vision::redact::{MaskRect, Merger, Rule, Seen, Settings, anchors};
use serde_json::{Value, json};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("set {name}"))
}

fn rules() -> Vec<Rule> {
    let text = std::fs::read_to_string(var("CONCAT_OCR_RULES")).expect("rules file");
    let rules: Vec<Rule> = serde_json::from_str(&text).expect("rules JSON");
    for rule in &rules {
        rule.check().expect("a usable rule");
    }
    rules
}

fn range() -> Option<(f64, f64)> {
    let text = std::env::var("CONCAT_OCR_RANGE").ok()?;
    let (a, b) = text.split_once(',').expect("CONCAT_OCR_RANGE is start,end");
    Some((a.trim().parse().unwrap(), b.trim().parse().unwrap()))
}

fn spellings(keywords: &[String]) -> Vec<String> {
    let mut sorted = keywords.to_vec();
    sorted.sort();
    sorted
}

#[test]
#[ignore = "needs CONCAT_OCR_MODELS and footage"]
fn record() {
    let rules = rules();
    let models = PathBuf::from(var("CONCAT_OCR_MODELS"));
    let media = var("CONCAT_OCR_MEDIA");
    let info = concat_media::probe(&media).expect("probe");
    let video = info.require_video().expect("a video");
    let length = info.duration.expect("a length").as_f64();
    let every: f64 = std::env::var("CONCAT_OCR_EVERY").map_or(0.5, |e| e.parse().unwrap());
    let (start, end) = range().unwrap_or((0.0, length));
    let times: Vec<i64> = (0..)
        .map(|k: u64| frames::micros(start + k as f64 * every))
        .take_while(|&time| (time as f64) < end.min(length) * 1e6 - 0.5)
        .collect();
    let size = (video.width, video.height);
    let source = frames::Source {
        path: &media,
        native: size,
        size,
        range: None,
    };
    let mut reader = concat_vision::ocr::Reader::open(&models, &rules).expect("models");
    let mut out = std::io::BufWriter::new(
        std::fs::File::create(var("CONCAT_OCR_RECORD")).expect("record file"),
    );
    let columns: Vec<Vec<String>> = anchors(&rules)
        .iter()
        .map(|(_, anchor)| spellings(&anchor.keywords))
        .collect();
    let header = json!({"frame": [size.0, size.1], "every": every, "start": start,
                        "end": end.min(length), "anchors": columns});
    writeln!(out, "{header}").unwrap();
    let began = std::time::Instant::now();
    let mut count = 0usize;
    frames::each(&source, &times, &mut |time, picture| {
        let t = frames::seconds(time);
        let boxes = match picture {
            Ok((_, frame)) => {
                let seen = reader.read(frame).expect("read");
                Value::Array(
                    seen.iter()
                        .map(|s| {
                            let r = s.rect;
                            let tenth = |v: f64| json!((v * 10.0).round() / 10.0);
                            let mut row = vec![tenth(r.x0), tenth(r.y0), tenth(r.x1), tenth(r.y1)];
                            row.extend(s.scores.iter().map(|v| json!((v * 1e4).round() / 1e4)));
                            Value::Array(row)
                        })
                        .collect(),
                )
            }
            Err(_) => Value::Null,
        };
        writeln!(out, "{}", json!({"t": t, "b": boxes})).unwrap();
        count += 1;
        if count % 200 == 0 {
            eprintln!(
                "{count}/{} {:.0} s",
                times.len(),
                began.elapsed().as_secs_f64()
            );
            out.flush().unwrap();
        }
        true
    })
    .expect("frames");
    let (recognized, reused) = reader.counts();
    writeln!(
        out,
        "{}",
        json!({"recognized": recognized, "reused": reused,
                               "seconds": began.elapsed().as_secs_f64()})
    )
    .unwrap();
}

#[test]
#[ignore = "needs a recording"]
fn replay() {
    let rules = rules();
    let file = std::fs::File::open(var("CONCAT_OCR_RECORD")).expect("recording");
    let mut lines = std::io::BufReader::new(file).lines();
    let header: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    let recorded: Vec<Vec<String>> = serde_json::from_value(header["anchors"].clone()).unwrap();
    let columns: Vec<usize> = anchors(&rules)
        .iter()
        .map(|(_, anchor)| {
            let want = spellings(&anchor.keywords);
            recorded
                .iter()
                .position(|have| *have == want)
                .unwrap_or_else(|| panic!("the recording did not score {want:?}"))
        })
        .collect();
    let every = header["every"].as_f64().unwrap();
    let (start, end) = range().unwrap_or((
        header["start"].as_f64().unwrap(),
        header["end"].as_f64().unwrap(),
    ));
    let frame = (
        header["frame"][0].as_u64().unwrap() as u32,
        header["frame"][1].as_u64().unwrap() as u32,
    );
    let mut merger = Merger::new(
        rules,
        Settings {
            every,
            start,
            end,
            iou: 0.3,
            bridge: std::env::var("CONCAT_OCR_BRIDGE")
                .map_or(concat_vision::redact::DEFAULT_BRIDGE, |b| {
                    b.parse().unwrap()
                }),
            frame,
        },
    );
    let mut counts = (0, 0);
    for line in lines {
        let Ok(row) = serde_json::from_str::<Value>(&line.unwrap()) else {
            break;
        };
        let Some(t) = row["t"].as_f64() else {
            counts = (
                row["recognized"].as_u64().unwrap_or(0),
                row["reused"].as_u64().unwrap_or(0),
            );
            continue;
        };
        if t >= end - 1e-9 {
            break;
        }
        if t < start - 1e-9 {
            continue;
        }
        let seen = row["b"].as_array().map(|boxes| {
            boxes
                .iter()
                .map(|b| {
                    let v: Vec<f64> = b
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_f64().unwrap())
                        .collect();
                    Seen {
                        rect: MaskRect {
                            x0: v[0],
                            y0: v[1],
                            x1: v[2],
                            y1: v[3],
                        },
                        scores: columns.iter().map(|&c| v[4 + c]).collect(),
                    }
                })
                .collect()
        });
        merger.push(t, seen);
    }
    let found = merger.finish(counts.0, counts.1);
    let out = json!({"state": "finished", "spans": found.spans, "report": found.report});
    std::fs::write(var("CONCAT_OCR_OUT"), serde_json::to_string(&out).unwrap()).unwrap();
}
