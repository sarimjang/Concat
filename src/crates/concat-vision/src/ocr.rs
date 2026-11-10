// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Text on a picture, and how strongly each keyword is in it.
//!
//! PaddlePaddle's PP-OCRv5 mobile pair: a detector that marks where text
//! is (DB, a probability per pixel at half size), and a recognizer that
//! reads each marked box as a sequence of class probabilities (CTC over
//! an 18,383-character dictionary). The recognizer is not asked what the
//! text says: on small, compressed screen text its best guess is often a
//! character or two off ("已钉退" for 已釘選), and a string comparison then
//! has to choose between missing and over-matching. A keyword is scored
//! straight from the probabilities instead - see [`spot`].

use std::path::{Path, PathBuf};

use concat_core::frame::Frame;

use crate::redact::{MaskRect, Rule, Seen, anchors};
use crate::runtime::{Data, Input, Model};

/// One file the recognizer needs, as published upstream.
pub struct OcrFile {
    /// Its name in the models folder.
    pub file: &'static str,
    /// Where it is published, at a fixed commit.
    pub upstream: &'static str,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its SHA-256, hex.
    pub sha256: &'static str,
}

/// The detector, the recognizer and the recognizer's dictionary:
/// PaddlePaddle's own ONNX exports, Apache-2.0.
pub const OCR_FILES: [OcrFile; 3] = [
    OcrFile {
        file: "PP-OCRv5_mobile_det.onnx",
        upstream: "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/inference.onnx",
        bytes: 4_826_518,
        sha256: "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d",
    },
    OcrFile {
        file: "PP-OCRv5_mobile_rec.onnx",
        upstream: "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/ed152b8b495f84de93cda5709d768548a9127622/inference.onnx",
        bytes: 16_534_782,
        sha256: "da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092",
    },
    OcrFile {
        file: "PP-OCRv5_mobile_rec.yml",
        upstream: "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/ed152b8b495f84de93cda5709d768548a9127622/inference.yml",
        bytes: 148_345,
        sha256: "5dfeb2777f6d0db8177d8128a8acfcf6e6276dc4ac73ea3bf0dc06d6a5e85d8e",
    },
];

/// Where the files live: `<data>/ocr-models`.
pub fn models_dir(data: &Path) -> PathBuf {
    data.join("ocr-models")
}

/// Every file is in `dir` at its size. The hash is checked as a file is
/// fetched, not on every use.
pub fn installed(dir: &Path) -> bool {
    OCR_FILES.iter().all(|file| {
        std::fs::metadata(dir.join(file.file)).is_ok_and(|meta| meta.len() == file.bytes)
    })
}

/// The recognizer's characters from its `inference.yml`, in class order
/// after the CTC blank (class 0), with the space PaddleOCR adds last.
pub fn dictionary(yml: &str) -> Result<Vec<String>, String> {
    let mut lines = yml
        .lines()
        .skip_while(|line| line.trim_end() != "  character_dict:");
    if lines.next().is_none() {
        return Err("the recognizer's dictionary has no character_dict".to_owned());
    }
    let mut characters: Vec<String> = lines
        .map_while(|line| line.strip_prefix("  - "))
        .map(|entry| {
            if entry.len() >= 2 && entry.starts_with('\'') && entry.ends_with('\'') {
                entry[1..entry.len() - 1].replace("''", "'")
            } else {
                entry.to_owned()
            }
        })
        .collect();
    if characters.is_empty() {
        return Err("the recognizer's dictionary is empty".to_owned());
    }
    characters.push(" ".to_owned());
    Ok(characters)
}

/// A keyword as the recognizer's classes: one set of classes per
/// character, any of which counts.
pub type Keyword = Vec<Vec<usize>>;

/// The spellings of one keyword as [`Keyword`]s: spellings of one length
/// merged position by position, so text mixing them still matches; each
/// other length its own.
pub fn keywords(spellings: &[String], dictionary: &[String]) -> Result<Vec<Keyword>, String> {
    let class = |character: char| {
        let text = character.to_string();
        dictionary
            .iter()
            .position(|entry| *entry == text)
            .map(|index| index + 1)
            .ok_or_else(|| {
                format!("keyword character {character:?} is not one the recognizer can read")
            })
    };
    let mut merged: Vec<Keyword> = Vec::new();
    for spelling in spellings {
        let classes = spelling
            .trim()
            .chars()
            .map(class)
            .collect::<Result<Vec<usize>, String>>()?;
        match merged
            .iter_mut()
            .find(|keyword| keyword.len() == classes.len())
        {
            Some(keyword) => {
                for (set, class) in keyword.iter_mut().zip(classes) {
                    if !set.contains(&class) {
                        set.push(class);
                    }
                }
            }
            None => merged.push(classes.into_iter().map(|class| vec![class]).collect()),
        }
    }
    Ok(merged)
}

/// How strongly `keyword` is in one box's recognition: `probabilities` is
/// `steps × classes`, row-major, class 0 the blank. The best alignment of
/// the keyword as a substring of the box's sequence, each character on a
/// step of its own and in order; the steps between two of its characters
/// count `P(blank) + P(the earlier character)`, so another character
/// squeezed between them costs. The score is the geometric mean over the
/// keyword's characters, 0..=1.
pub fn spot(probabilities: &[f32], steps: usize, classes: usize, keyword: &[Vec<usize>]) -> f64 {
    let n = keyword.len();
    if n == 0 || steps == 0 {
        return 0.0;
    }
    let tiny = 1e-12_f64;
    let p = |step: usize, set: &[usize]| -> f64 {
        set.iter()
            .map(|&class| f64::from(probabilities[step * classes + class]))
            .sum::<f64>()
            .min(1.0)
    };
    let mut best = vec![f64::NEG_INFINITY; n];
    let mut top = f64::NEG_INFINITY;
    for step in 0..steps {
        let blank = f64::from(probabilities[step * classes]);
        let mut next = vec![f64::NEG_INFINITY; n];
        for index in 0..n {
            let emit = p(step, &keyword[index]);
            let stay = best[index] + (blank + emit).min(1.0).max(tiny).ln();
            let enter = if index == 0 {
                emit.max(tiny).ln()
            } else {
                best[index - 1] + emit.max(tiny).ln()
            };
            next[index] = stay.max(enter);
        }
        best = next;
        top = top.max(best[n - 1]);
    }
    (top / n as f64).exp().clamp(0.0, 1.0)
}

/// A box of text the detector found, in the picture's px.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Found {
    rect: MaskRect,
}

/// The picture as the detector takes it: the longer side 960, both sides
/// a multiple of 32, blue-green-red, ImageNet's mean and spread.
const DETECT_LONG: f32 = 960.0;
const DB_THRESHOLD: f32 = 0.3;
const DB_BOX_SCORE: f32 = 0.6;
const DB_UNCLIP: f32 = 1.5;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const SPREAD: [f32; 3] = [0.229, 0.224, 0.225];
/// The recognizer reads lines 48 px tall, 8 at a time, a batch as wide as
/// its widest line and at least 64 px. PaddleOCR pads to 320; on 13 frames
/// of screen recording that padding made reading 1.6 times slower and
/// lowered the weakest keyword scores (0.175 to 0.488, 0.244 to 0.739),
/// while no other box scored over 0.001 either way.
const LINE_HEIGHT: usize = 48;
const LINE_MIN_WIDTH: usize = 64;
const LINE_MAX_WIDTH: usize = 3200;
const BATCH: usize = 8;
/// A box narrower than this many times its height holds one character or
/// an icon, and every keyword has two characters or more.
const MIN_ASPECT: f64 = 1.2;
/// A box this close to one on the sample before, edge by edge in px,
/// whose grey levels differ by no more than [`SAME_GREY`] on average, is
/// the same text: its scores are carried over.
const SAME_EDGE: f64 = 2.0;
const SAME_GREY: f64 = 2.0;

fn bilinear(rgba: &[u8], width: usize, height: usize, x: f32, y: f32, channel: usize) -> f32 {
    let x = x.clamp(0.0, (width - 1) as f32);
    let y = y.clamp(0.0, (height - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (ax, ay) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| f32::from(rgba[(y * width + x) * 4 + channel]);
    (at(x0, y0) * (1.0 - ax) + at(x1, y0) * ax) * (1.0 - ay)
        + (at(x0, y1) * (1.0 - ax) + at(x1, y1) * ax) * ay
}

/// The text boxes of a DB probability map `map` (`mw × mh`), in a
/// picture of `width × height` px.
fn boxes_of(map: &[f32], mw: usize, mh: usize, width: usize, height: usize) -> Vec<Found> {
    let mut seen = vec![false; mw * mh];
    let mut found = Vec::new();
    let mut stack = Vec::new();
    let (sx, sy) = (width as f32 / mw as f32, height as f32 / mh as f32);
    for start in 0..mw * mh {
        if seen[start] || map[start] <= DB_THRESHOLD {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1) = (mw, mh, 0, 0);
        let (mut count, mut sum) = (0usize, 0f32);
        while let Some(at) = stack.pop() {
            let (x, y) = (at % mw, at / mw);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            count += 1;
            sum += map[at];
            let neighbours = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for (nx, ny) in neighbours {
                if nx < mw && ny < mh {
                    let next = ny * mw + nx;
                    if !seen[next] && map[next] > DB_THRESHOLD {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        if bw.min(bh) < 2.0 || count < 4 || sum / (count as f32) < DB_BOX_SCORE {
            continue;
        }
        let grow = bw * bh * DB_UNCLIP / (2.0 * (bw + bh));
        found.push(Found {
            rect: MaskRect {
                x0: f64::from(((x0 as f32 - grow) * sx).max(0.0)),
                y0: f64::from(((y0 as f32 - grow) * sy).max(0.0)),
                x1: f64::from(((x1 as f32 + 1.0 + grow) * sx).min(width as f32)),
                y1: f64::from(((y1 as f32 + 1.0 + grow) * sy).min(height as f32)),
            },
        });
    }
    found
}

/// The picture's grey levels, for telling a box unchanged.
fn grey(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4)
        .map(|pixel| {
            ((u32::from(pixel[0]) * 77 + u32::from(pixel[1]) * 150 + u32::from(pixel[2]) * 29) >> 8)
                as u8
        })
        .collect()
}

fn same_text(a: &[u8], b: &[u8], width: usize, rect: MaskRect) -> bool {
    let (x0, y0) = (rect.x0.max(0.0) as usize, rect.y0.max(0.0) as usize);
    let (x1, y1) = (rect.x1 as usize, rect.y1 as usize);
    let (mut sum, mut count) = (0u64, 0u64);
    for y in (y0..y1).step_by(2) {
        for x in (x0..x1).step_by(2) {
            let at = y * width + x;
            if let (Some(&p), Some(&q)) = (a.get(at), b.get(at)) {
                sum += u64::from(p.abs_diff(q));
                count += 1;
            }
        }
    }
    count > 0 && (sum as f64 / count as f64) <= SAME_GREY
}

struct Previous {
    size: (u32, u32),
    grey: Vec<u8>,
    seen: Vec<Seen>,
}

/// The detector and recognizer, loaded, with the rules' keywords.
pub struct Reader {
    detector: Model,
    recognizer: Model,
    /// Per anchor, in the order of [`anchors`], its keyword's spellings.
    keywords: Vec<Vec<Keyword>>,
    classes: usize,
    previous: Option<Previous>,
    recognized: u64,
    reused: u64,
}

impl Reader {
    /// Loads the models in `dir` for `rules`; refuses a dictionary that
    /// does not fit the recognizer, and a keyword it cannot read.
    pub fn open(dir: &Path, rules: &[Rule]) -> Result<Reader, String> {
        let yml_path = dir.join(OCR_FILES[2].file);
        let yml = std::fs::read_to_string(&yml_path)
            .map_err(|error| format!("could not read {}: {error}", yml_path.display()))?;
        let dictionary = dictionary(&yml)?;
        let keywords = anchors(rules)
            .iter()
            .map(|(rule, anchor)| {
                keywords(&anchor.keywords, &dictionary)
                    .map_err(|error| format!("rule {:?}: {error}", rules[*rule].id))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let detector = Model::from_file_cpu(&dir.join(OCR_FILES[0].file))?;
        let mut recognizer = Model::from_file_cpu(&dir.join(OCR_FILES[1].file))?;
        let probe = recognizer.run(
            vec![Input {
                name: "x",
                dims: vec![1, 3, LINE_HEIGHT, LINE_MIN_WIDTH],
                data: Data::F32(vec![0.0; 3 * LINE_HEIGHT * LINE_MIN_WIDTH]),
            }],
            &["fetch_name_0"],
        )?;
        let classes = probe[0].dims.last().copied().unwrap_or(0);
        if classes != dictionary.len() + 1 {
            return Err(format!(
                "the recognizer reads {classes} classes but its dictionary holds {} characters: the model and {} do not belong together",
                dictionary.len(),
                OCR_FILES[2].file
            ));
        }
        Ok(Reader {
            detector,
            recognizer,
            keywords,
            classes,
            previous: None,
            recognized: 0,
            reused: 0,
        })
    }

    /// Boxes recognized, and boxes whose scores were carried over.
    pub fn counts(&self) -> (u64, u64) {
        (self.recognized, self.reused)
    }

    /// The text boxes on `frame`, each with its score for every rule.
    pub fn read(&mut self, frame: &Frame) -> Result<Vec<Seen>, String> {
        let (width, height) = (frame.width() as usize, frame.height() as usize);
        let rgba = frame.pixels();
        let found = self.detect(rgba, width, height)?;
        let grey = grey(rgba);
        let previous = self
            .previous
            .take()
            .filter(|previous| previous.size == (frame.width(), frame.height()));
        let rules = self.keywords.len();
        let mut seen: Vec<Option<Seen>> = vec![None; found.len()];
        let mut to_read = Vec::new();
        for (index, text) in found.iter().enumerate() {
            let rect = text.rect;
            let (w, h) = (rect.x1 - rect.x0, rect.y1 - rect.y0);
            if w < MIN_ASPECT * h {
                seen[index] = Some(Seen {
                    rect,
                    scores: vec![0.0; rules],
                });
                continue;
            }
            let carried = previous.as_ref().and_then(|previous| {
                previous.seen.iter().find(|before| {
                    let b = before.rect;
                    (b.x0 - rect.x0).abs() <= SAME_EDGE
                        && (b.y0 - rect.y0).abs() <= SAME_EDGE
                        && (b.x1 - rect.x1).abs() <= SAME_EDGE
                        && (b.y1 - rect.y1).abs() <= SAME_EDGE
                        && same_text(&previous.grey, &grey, width, rect)
                })
            });
            match carried {
                Some(before) => {
                    self.reused += 1;
                    seen[index] = Some(Seen {
                        rect,
                        scores: before.scores.clone(),
                    });
                }
                None => to_read.push(index),
            }
        }
        to_read.sort_by(|&a, &b| {
            let ratio = |r: MaskRect| (r.x1 - r.x0) / (r.y1 - r.y0).max(1.0);
            ratio(found[a].rect).total_cmp(&ratio(found[b].rect))
        });
        for batch in to_read.chunks(BATCH) {
            let rects: Vec<MaskRect> = batch.iter().map(|&index| found[index].rect).collect();
            let scores = self.recognize(rgba, width, height, &rects)?;
            for (&index, scores) in batch.iter().zip(scores) {
                self.recognized += 1;
                seen[index] = Some(Seen {
                    rect: found[index].rect,
                    scores,
                });
            }
        }
        let seen: Vec<Seen> = seen.into_iter().flatten().collect();
        self.previous = Some(Previous {
            size: (frame.width(), frame.height()),
            grey,
            seen: seen.clone(),
        });
        Ok(seen)
    }

    fn detect(&mut self, rgba: &[u8], width: usize, height: usize) -> Result<Vec<Found>, String> {
        let ratio = DETECT_LONG / width.max(height) as f32;
        let side = |px: usize| ((((px as f32 * ratio) / 32.0).round() as usize).max(1)) * 32;
        let (dw, dh) = (side(width), side(height));
        let plane = dw * dh;
        let mut input = vec![0f32; 3 * plane];
        for y in 0..dh {
            let sy = (y as f32 + 0.5) * height as f32 / dh as f32 - 0.5;
            for x in 0..dw {
                let sx = (x as f32 + 0.5) * width as f32 / dw as f32 - 0.5;
                for channel in 0..3 {
                    let value = bilinear(rgba, width, height, sx, sy, 2 - channel) / 255.0;
                    input[channel * plane + y * dw + x] = (value - MEAN[channel]) / SPREAD[channel];
                }
            }
        }
        let output = self.detector.run(
            vec![Input {
                name: "x",
                dims: vec![1, 3, dh, dw],
                data: Data::F32(input),
            }],
            &["fetch_name_0"],
        )?;
        let map = &output[0];
        let (mh, mw) = match map.dims.as_slice() {
            [.., mh, mw] => (*mh, *mw),
            _ => return Err("the detector answered no map".to_owned()),
        };
        Ok(boxes_of(&map.data, mw, mh, width, height))
    }

    fn recognize(
        &mut self,
        rgba: &[u8],
        width: usize,
        height: usize,
        rects: &[MaskRect],
    ) -> Result<Vec<Vec<f64>>, String> {
        let line_width = |r: MaskRect| {
            ((LINE_HEIGHT as f64 * (r.x1 - r.x0) / (r.y1 - r.y0).max(1.0)).ceil() as usize)
                .clamp(8, LINE_MAX_WIDTH)
        };
        let batch_width = rects
            .iter()
            .map(|&r| line_width(r))
            .max()
            .unwrap_or(0)
            .max(LINE_MIN_WIDTH);
        let plane = LINE_HEIGHT * batch_width;
        let mut input = vec![0f32; rects.len() * 3 * plane];
        for (index, &rect) in rects.iter().enumerate() {
            let used = line_width(rect).min(batch_width);
            let (bw, bh) = ((rect.x1 - rect.x0) as f32, (rect.y1 - rect.y0) as f32);
            for y in 0..LINE_HEIGHT {
                let sy = rect.y0 as f32 + (y as f32 + 0.5) * bh / LINE_HEIGHT as f32 - 0.5;
                for x in 0..used {
                    let sx = rect.x0 as f32 + (x as f32 + 0.5) * bw / used as f32 - 0.5;
                    for channel in 0..3 {
                        let value = bilinear(rgba, width, height, sx, sy, 2 - channel) / 255.0;
                        input[(index * 3 + channel) * plane + y * batch_width + x] =
                            (value - 0.5) / 0.5;
                    }
                }
            }
        }
        let output = self.recognizer.run(
            vec![Input {
                name: "x",
                dims: vec![rects.len(), 3, LINE_HEIGHT, batch_width],
                data: Data::F32(input),
            }],
            &["fetch_name_0"],
        )?;
        let probabilities = &output[0];
        let (steps, classes) = match probabilities.dims.as_slice() {
            [_, steps, classes] => (*steps, *classes),
            _ => return Err("the recognizer answered no sequence".to_owned()),
        };
        if classes != self.classes {
            return Err("the recognizer changed its number of classes".to_owned());
        }
        Ok((0..rects.len())
            .map(|index| {
                let one =
                    &probabilities.data[index * steps * classes..(index + 1) * steps * classes];
                self.keywords
                    .iter()
                    .map(|spellings| {
                        spellings
                            .iter()
                            .map(|keyword| spot(one, steps, classes, keyword))
                            .fold(0.0, f64::max)
                    })
                    .collect()
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A probability matrix over `classes`, one row per step, each row
    /// putting `p` on its class and the rest on the blank.
    fn sequence(classes: usize, rows: &[(usize, f32)]) -> Vec<f32> {
        let mut out = vec![0.0; rows.len() * classes];
        for (step, &(class, p)) in rows.iter().enumerate() {
            out[step * classes + class] += p;
            out[step * classes] += 1.0 - p;
        }
        out
    }

    #[test]
    fn a_keyword_read_cleanly_scores_one() {
        let probabilities = sequence(
            10,
            &[(0, 1.0), (3, 1.0), (0, 1.0), (4, 1.0), (4, 1.0), (5, 1.0)],
        );
        let score = spot(&probabilities, 6, 10, &[vec![3], vec![4], vec![5]]);
        assert!((score - 1.0).abs() < 1e-9, "{score}");
    }

    #[test]
    fn a_keyword_inside_a_longer_line_matches() {
        let probabilities = sequence(
            10,
            &[(7, 1.0), (8, 1.0), (3, 0.9), (4, 0.8), (5, 0.7), (9, 1.0)],
        );
        let score = spot(&probabilities, 6, 10, &[vec![3], vec![4], vec![5]]);
        let expected = (0.9f64 * 0.8 * 0.7).powf(1.0 / 3.0);
        assert!((score - expected).abs() < 1e-6, "{score} vs {expected}");
    }

    #[test]
    fn a_character_squeezed_between_costs() {
        let clean = sequence(10, &[(3, 1.0), (4, 1.0), (5, 1.0)]);
        let squeezed = sequence(10, &[(3, 1.0), (9, 1.0), (4, 1.0), (5, 1.0)]);
        let keyword = [vec![3], vec![4], vec![5]];
        assert!(spot(&clean, 3, 10, &keyword) > 0.99);
        assert!(spot(&squeezed, 4, 10, &keyword) < 1e-3);
    }

    #[test]
    fn unrelated_text_scores_near_nothing() {
        let probabilities = sequence(10, &[(7, 1.0), (8, 1.0), (9, 1.0)]);
        assert!(spot(&probabilities, 3, 10, &[vec![3], vec![4]]) < 0.01);
    }

    #[test]
    fn spellings_of_one_length_merge_so_mixed_text_matches() {
        let dictionary: Vec<String> = ["已", "釘", "選", "钉", "选", "搜", "尋"]
            .iter()
            .map(|c| c.to_string())
            .collect();
        let merged = keywords(
            &["已釘選".to_owned(), "已钉选".to_owned(), "搜尋".to_owned()],
            &dictionary,
        )
        .unwrap();
        assert_eq!(
            merged,
            vec![
                vec![vec![1], vec![2, 4], vec![3, 5]],
                vec![vec![6], vec![7]]
            ]
        );
        let mixed = sequence(8, &[(1, 1.0), (4, 0.9), (3, 0.8)]);
        let score = spot(&mixed, 3, 8, &merged[0]);
        assert!(score > 0.85, "已钉選 matches {score}");
        let missing = keywords(&["已訂".to_owned()], &dictionary).unwrap_err();
        assert!(
            missing.contains("not one the recognizer can read"),
            "{missing}"
        );
    }

    #[test]
    fn a_score_never_passes_one() {
        let mut probabilities = sequence(4, &[(1, 1.0), (2, 1.0)]);
        probabilities[2] = 1.0;
        assert!(spot(&probabilities, 2, 4, &[vec![1, 2], vec![1, 2]]) <= 1.0);
    }

    #[test]
    fn the_dictionary_reads_quoted_entries_and_ends_with_a_space() {
        let yml = "PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - 一\n  - '!'\n  - ''''\n  - '0'\nother: 1\n";
        assert_eq!(dictionary(yml).unwrap(), vec!["一", "!", "'", "0", " "]);
        assert!(dictionary("nothing").is_err());
    }

    #[test]
    fn db_boxes_are_grown_and_scaled() {
        let (mw, mh) = (20, 10);
        let mut map = vec![0.0; mw * mh];
        for y in 4..6 {
            for x in 2..10 {
                map[y * mw + x] = 0.9;
            }
        }
        map[0] = 0.95;
        let found = boxes_of(&map, mw, mh, 40, 20);
        assert_eq!(found.len(), 1, "a single pixel is no text");
        let grow = 8.0 * 2.0 * 1.5 / (2.0 * 10.0);
        let r = found[0].rect;
        assert!(
            (r.x0 - (2.0 - grow) * 2.0).abs() < 1e-5 && (r.x1 - (10.0 + grow) * 2.0).abs() < 1e-5,
            "{r:?}"
        );
    }

    /// The models, from `CONCAT_OCR_MODELS`.
    fn models() -> PathBuf {
        PathBuf::from(
            std::env::var("CONCAT_OCR_MODELS").expect("CONCAT_OCR_MODELS names the models folder"),
        )
    }

    #[test]
    #[ignore = "needs the OCR models (CONCAT_OCR_MODELS) and synth.py's folder (CONCAT_OCR_SYNTH) with t5.rgba"]
    fn ocr_finds_drawn_keywords_where_they_were_drawn() {
        let synth = PathBuf::from(std::env::var("CONCAT_OCR_SYNTH").expect("CONCAT_OCR_SYNTH"));
        let truth: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(synth.join("truth.json")).expect("truth"),
        )
        .expect("json");
        let rules: Vec<Rule> = serde_json::from_value(serde_json::json!([
            {"id": "pinned", "keywords": ["已釘選", "已钉选"]},
            {"id": "search", "keywords": ["搜尋聊天", "搜寻聊天"]}
        ]))
        .unwrap();
        let mut reader = Reader::open(&models(), &rules).expect("loads");
        let frame = Frame::from_rgba(
            1280,
            720,
            std::fs::read(synth.join("t5.rgba")).expect("raw rgba"),
        )
        .expect("the size fits");
        let seen = reader.read(&frame).expect("reads");
        for (rule, name) in ["pinned", "search"].iter().enumerate() {
            let found = seen
                .iter()
                .max_by(|a, b| a.scores[rule].total_cmp(&b.scores[rule]))
                .expect("a box");
            let truth: MaskRect =
                serde_json::from_value(truth[name]["rect"].clone()).expect("a rect");
            let edges = [
                found.rect.x0 - truth.x0,
                found.rect.y0 - truth.y0,
                found.rect.x1 - truth.x1,
                found.rect.y1 - truth.y1,
            ];
            eprintln!(
                "{name}: score {:.3}, box {:?}, ink {truth:?}, edges {edges:?}",
                found.scores[rule], found.rect
            );
            assert!(
                found.scores[rule] >= 0.05,
                "{name} scores {}",
                found.scores[rule]
            );
            let outward = [-edges[0], -edges[1], edges[2], edges[3]];
            assert!(
                outward.iter().all(|edge| (0.0..=12.0).contains(edge)),
                "{name}: the box {:?} holds the ink {truth:?} with at most 12 px to spare",
                found.rect
            );
            let others = seen
                .iter()
                .filter(|other| other.rect != found.rect)
                .map(|other| other.scores[rule])
                .fold(0.0, f64::max);
            assert!(others < 0.01, "{name}: another box scores {others}");
        }
        let again = reader.read(&frame).expect("reads again");
        assert_eq!(again.len(), seen.len());
        let (recognized, reused) = reader.counts();
        assert!(
            reused >= recognized.min(1),
            "an unchanged picture carries its scores over: {recognized} {reused}"
        );
    }
}
