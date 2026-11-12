// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A chapter overlay as pixels: the bar along the bottom of the frame, one
//! segment per chapter, and the "N / total" badge at the top right.
//!
//! One picture is one state of the bar: which chapter is current and
//! whether its segment is drawn filled. The host draws a chapter as two of
//! them, the one unfilled and the one filled revealed from the left by a
//! mask, so the picture never changes within a chapter and is painted once.
//! Labels and the badge are set by the same layout titles are, each on a
//! small canvas of its own, so a character the bundled face lacks comes
//! from the same fallbacks a title's does.

use tiny_skia::{IntRect, Paint, Pixmap, PixmapPaint, Rect, Transform};

use crate::{
    Align, BUNDLED_FAMILY, Error, Fonts, Rendered, RenderedFrame, TitleStyle, colour, paint,
    straight_rgba,
};

/// One state of a chapter overlay's bar. Sizes are fractions of the frame.
#[derive(Clone, PartialEq, Debug)]
pub struct ChapterBar {
    /// Left to right, each a fraction of the frame's width.
    pub segments: Vec<ChapterSegment>,
    /// The current chapter's segment.
    pub current: usize,
    /// The current segment drawn filled, as at the chapter's end.
    pub filled: bool,
    /// The bar's height, a fraction of the frame's.
    pub height: f64,
    /// Every segment's ground, `#rrggbb[aa]`.
    pub bar_color: String,
    /// Laid over the current segment.
    pub current_color: String,
    /// The segments already played.
    pub fill_color: String,
    /// The labels' and the badge's words.
    pub text_color: String,
    /// The badge's plate.
    pub badge_color: String,
    /// The badge's words, or none for no badge.
    pub badge: Option<String>,
}

/// One chapter's segment of the bar.
#[derive(Clone, PartialEq, Debug)]
pub struct ChapterSegment {
    /// The left edge, a fraction of the frame's width.
    pub left: f64,
    /// The right edge.
    pub right: f64,
    /// The chapter's title.
    pub label: String,
}

/// [`ChapterBar`] on a `width` × `height` transparent canvas, PNG-encoded.
pub fn render_chapter_bar(
    fonts: &Fonts,
    bar: &ChapterBar,
    width: u32,
    height: u32,
) -> Result<Rendered, Error> {
    let canvas = draw(fonts, bar, width, height)?;
    let png = canvas
        .encode_png()
        .map_err(|error| Error::Encode(error.to_string()))?;
    Ok(Rendered {
        png,
        width,
        height,
        overscan: 1.0,
        block_width: width,
        block_height: height,
        block_dx: 0,
        block_dy: 0,
        words: Vec::new(),
    })
}

/// [`render_chapter_bar`], as pixels for a monitor.
pub fn render_chapter_bar_frame(
    fonts: &Fonts,
    bar: &ChapterBar,
    width: u32,
    height: u32,
) -> Result<RenderedFrame, Error> {
    let canvas = draw(fonts, bar, width, height)?;
    Ok(RenderedFrame {
        rgba: straight_rgba(&canvas),
        width,
        height,
        overscan: 1.0,
        block_width: width,
        block_height: height,
        block_dx: 0,
        block_dy: 0,
        words: Vec::new(),
    })
}

/// The label's em as a share of the bar's height, and the least it shrinks
/// to before it is cut at the segment's edges.
const LABEL_EM: f64 = 0.5;
const LABEL_EM_MIN: f64 = 0.3;
/// Air either side of a label, a share of the bar's height.
const LABEL_PAD: f32 = 0.04;
/// The badge's em, inset, plate corner and plate air, shares of the frame's
/// height.
const BADGE_EM: f64 = 0.04;
const BADGE_INSET: f32 = 0.03;
const BADGE_RADIUS: f64 = 0.008;
const BADGE_PAD_X: f64 = 0.012;
const BADGE_PAD_Y: f64 = 0.006;
/// The other chapters' labels, as a share of the text colour's opacity.
const OTHER_LABEL_ALPHA: f32 = 0.7;

fn draw(fonts: &Fonts, bar: &ChapterBar, width: u32, height: u32) -> Result<Pixmap, Error> {
    let mut canvas = Pixmap::new(width, height).ok_or(Error::Canvas(width, height))?;
    let (w, h) = (width as f32, height as f32);
    let bar_h = ((bar.height as f32) * h).round().clamp(2.0, h);
    let top = h - bar_h;
    let gap = (0.0015 * w).round().max(1.0);
    let last = bar.segments.len().saturating_sub(1);
    let rects: Vec<Option<Rect>> = bar
        .segments
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let left = segment.left as f32 * w + if index > 0 { gap / 2.0 } else { 0.0 };
            let right = segment.right as f32 * w - if index < last { gap / 2.0 } else { 0.0 };
            Rect::from_ltrb(left, top, right, h)
        })
        .collect();
    for (index, rect) in rects.iter().enumerate() {
        let Some(rect) = *rect else { continue };
        fill(&mut canvas, rect, &bar.bar_color);
        if index == bar.current {
            fill(&mut canvas, rect, &bar.current_color);
        }
        if index < bar.current || (index == bar.current && bar.filled) {
            fill(&mut canvas, rect, &bar.fill_color);
        }
    }
    for (index, (segment, rect)) in bar.segments.iter().zip(&rects).enumerate() {
        let Some(rect) = *rect else { continue };
        if segment.label.trim().is_empty() {
            continue;
        }
        let current = index == bar.current;
        let colour = if current {
            bar.text_color.clone()
        } else {
            faded(&bar.text_color, OTHER_LABEL_ALPHA)
        };
        label(fonts, &mut canvas, &segment.label, rect, colour, current)?;
    }
    if let Some(words) = &bar.badge {
        badge(fonts, &mut canvas, words, bar, h)?;
    }
    Ok(canvas)
}

/// `rect` painted in `hex`; a colour that does not parse paints nothing.
fn fill(canvas: &mut Pixmap, rect: Rect, hex: &str) {
    let Some(color) = colour(hex) else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    canvas.fill_rect(rect, &paint, Transform::identity(), None);
}

/// `hex` at `share` of its opacity, as `#rrggbbaa`.
fn faded(hex: &str, share: f32) -> String {
    let Some(color) = colour(hex) else {
        return hex.to_owned();
    };
    let byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        byte(color.red()),
        byte(color.green()),
        byte(color.blue()),
        byte(color.alpha() * share)
    )
}

/// A title's style for one line of words at `em` of a canvas's height.
fn words(content: &str, em: f64, colour: String, weight: f64) -> TitleStyle {
    TitleStyle {
        content: content.to_owned(),
        font_family: BUNDLED_FAMILY.to_owned(),
        font_size: em,
        font_weight: weight,
        italic: false,
        underline: false,
        strikethrough: false,
        color: colour,
        align: Align::Center,
        stroke_width: 0.0,
        stroke_color: String::new(),
        shadow: false,
        background: String::new(),
        background_radius: 0.0,
        background_padding_x: 0.0,
        background_padding_y: 0.0,
        line_height: 1.2,
        tracking: 0.0,
        max_width: 0.0,
        max_height: 0.0,
        runs: Vec::new(),
    }
}

/// A chapter's title centred in its segment, shrunk to fit and cut at the
/// segment's edges. Set on a canvas the frame's width and the bar's height,
/// so a title shorter than the frame is one line.
fn label(
    fonts: &Fonts,
    canvas: &mut Pixmap,
    content: &str,
    rect: Rect,
    colour: String,
    current: bool,
) -> Result<(), Error> {
    let bar_h = rect.height();
    let room = (rect.width() - 2.0 * LABEL_PAD * bar_h).max(1.0);
    let weight = if current { 700.0 } else { 600.0 };
    let line_w = canvas.width();
    let line_h = bar_h.round().max(1.0) as u32;
    let mut style = words(content, LABEL_EM, colour, weight);
    let (mut set, mut block, _) = paint(fonts, &style, line_w, line_h)?;
    if block.0 as f32 > room {
        style.font_size = (LABEL_EM * f64::from(room) / f64::from(block.0)).max(LABEL_EM_MIN);
        (set, block, _) = paint(fonts, &style, line_w, line_h)?;
    }
    let centre_x = rect.left() + rect.width() / 2.0;
    let centre_y = rect.top() + bar_h / 2.0;
    let x = (centre_x - (set.width() as f32 / 2.0 + block.2 as f32)).round() as i32;
    let y = (centre_y - (set.height() as f32 / 2.0 + block.3 as f32)).round() as i32;
    // Only the columns inside the segment.
    let from = (rect.left().ceil() as i32 - x).max(0);
    let to = (rect.right().floor() as i32 - x).min(set.width() as i32);
    if to <= from {
        return Ok(());
    }
    let Some(cut) = IntRect::from_xywh(from, 0, (to - from) as u32, set.height())
        .and_then(|keep| set.clone_rect(keep))
    else {
        return Ok(());
    };
    canvas.draw_pixmap(
        x + from,
        y,
        cut.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Ok(())
}

/// The badge on its plate, its block's top right corner inset from the
/// frame's.
fn badge(
    fonts: &Fonts,
    canvas: &mut Pixmap,
    content: &str,
    bar: &ChapterBar,
    frame_h: f32,
) -> Result<(), Error> {
    let line_h = (f64::from(frame_h) * (BADGE_EM * 2.0 + BADGE_PAD_Y * 2.0)).ceil() as u32;
    let share = f64::from(frame_h) / f64::from(line_h.max(1));
    let mut style = words(content, BADGE_EM * share, bar.text_color.clone(), 700.0);
    style.background = bar.badge_color.clone();
    style.background_radius = BADGE_RADIUS * share;
    style.background_padding_x = BADGE_PAD_X * share;
    style.background_padding_y = BADGE_PAD_Y * share;
    let (set, block, _) = paint(fonts, &style, canvas.width(), line_h.max(1))?;
    if block.0 == 0 {
        return Ok(());
    }
    let inset = BADGE_INSET * frame_h;
    let centre_x = canvas.width() as f32 - inset - block.0 as f32 / 2.0;
    let centre_y = inset + block.1 as f32 / 2.0;
    let x = (centre_x - (set.width() as f32 / 2.0 + block.2 as f32)).round() as i32;
    let y = (centre_y - (set.height() as f32 / 2.0 + block.3 as f32)).round() as i32;
    canvas.draw_pixmap(
        x,
        y,
        set.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 1920;
    const H: u32 = 1080;

    fn bar(current: usize, filled: bool, badge: Option<&str>) -> ChapterBar {
        ChapterBar {
            segments: vec![
                ChapterSegment {
                    left: 0.0,
                    right: 0.25,
                    label: "開場".into(),
                },
                ChapterSegment {
                    left: 0.25,
                    right: 0.75,
                    label: "Prompt tips".into(),
                },
                ChapterSegment {
                    left: 0.75,
                    right: 1.0,
                    label: "結尾".into(),
                },
            ],
            current,
            filled,
            height: 0.05,
            bar_color: "#00000099".into(),
            current_color: "#ffffff40".into(),
            fill_color: "#3b82f6".into(),
            text_color: "#ffffff".into(),
            badge_color: "#000000a6".into(),
            badge: badge.map(str::to_owned),
        }
    }

    /// How long the one-time painting takes as chapters grow: each
    /// chapter is two 1080p stills (plain and filled), painted once and
    /// cached. A measurement, not a check - run it on its own:
    /// `cargo test --release -p concat-text -- --ignored --nocapture paint_cost`.
    #[test]
    #[ignore = "a measurement; prints timings"]
    fn paint_cost_grows_with_chapters() {
        let fonts = Fonts::new();
        for count in [4usize, 12, 30] {
            let segments: Vec<ChapterSegment> = (0..count)
                .map(|index| ChapterSegment {
                    left: index as f64 / count as f64,
                    right: (index + 1) as f64 / count as f64,
                    label: format!("Chapter {} title", index + 1),
                })
                .collect();
            let started = std::time::Instant::now();
            for current in 0..count {
                for filled in [false, true] {
                    let bar = ChapterBar {
                        segments: segments.clone(),
                        current,
                        filled,
                        badge: Some(format!("{}/{count}", current + 1)),
                        ..bar(0, false, None)
                    };
                    render_chapter_bar_frame(&fonts, &bar, W, H).expect("paints");
                }
            }
            let took = started.elapsed();
            println!(
                "{count} chapters: {} stills in {took:?} ({:?} each)",
                count * 2,
                took / (count as u32 * 2)
            );
        }
    }

    fn pixels(bar: &ChapterBar) -> RenderedFrame {
        render_chapter_bar_frame(&Fonts::new(), bar, W, H).expect("paints")
    }

    fn at(frame: &RenderedFrame, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * frame.width + x) * 4) as usize;
        frame.rgba[at..at + 4].try_into().expect("a pixel")
    }

    /// Pixels in `[x0, x1) × [y0, y1)` that are light and solid: words,
    /// on the dark ground or the blue.
    fn ink(frame: &RenderedFrame, (x0, x1): (u32, u32), (y0, y1): (u32, u32)) -> usize {
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let [r, g, b, a] = at(frame, x, y);
                a > 150 && r > 150 && g > 150 && b > 150
            })
            .count()
    }

    const BLUE: [u8; 4] = [0x3b, 0x82, 0xf6, 0xff];
    /// Near the bottom edge, clear of the labels.
    const LOW: u32 = H - 2;

    #[test]
    fn played_chapters_are_filled_and_later_ones_are_ground() {
        let frame = pixels(&bar(1, false, None));
        assert_eq!(at(&frame, 10, LOW), BLUE, "the chapter before is played");
        let [r, g, b, a] = at(&frame, W - 10, LOW);
        assert_eq!((r, g, b), (0, 0, 0), "a later chapter is the ground");
        assert_eq!(a, 0x99);
        let current = at(&frame, 500, LOW);
        assert_ne!(current, BLUE, "the current chapter is not filled yet");
        assert!(
            current[3] > 0x99 && current[0] > 0,
            "it is lit: {current:?}"
        );
    }

    #[test]
    fn the_filled_picture_fills_the_current_chapter() {
        let frame = pixels(&bar(1, true, None));
        assert_eq!(at(&frame, 500, LOW), BLUE);
        assert_eq!(at(&frame, W - 500, LOW), BLUE);
        assert_ne!(at(&frame, W - 10, LOW), BLUE, "the next is still to come");
    }

    #[test]
    fn segments_have_a_gap_and_nothing_is_drawn_above_the_bar() {
        let frame = pixels(&bar(0, false, None));
        let boundary = W / 4;
        assert_eq!(at(&frame, boundary, LOW)[3], 0, "the gap between segments");
        assert_eq!(at(&frame, boundary - 1, LOW)[3], 0);
        let top = H - 54;
        for y in (0..top).step_by(7) {
            for x in (0..W).step_by(13) {
                assert_eq!(at(&frame, x, y)[3], 0, "({x}, {y}) is clear");
            }
        }
    }

    #[test]
    fn every_label_is_drawn_in_its_segment() {
        let frame = pixels(&bar(1, false, None));
        let rows = (H - 54, H);
        for (x0, x1) in [(0, W / 4), (W / 4, 3 * W / 4), (3 * W / 4, W)] {
            assert!(ink(&frame, (x0, x1), rows) > 60, "a label in {x0}..{x1}");
        }
        let lit = ink(&frame, (W / 4, 3 * W / 4), rows);
        let unlit = pixels(&bar(0, false, None));
        assert!(
            lit > ink(&unlit, (W / 4, 3 * W / 4), rows),
            "the current label is brighter and bolder"
        );
    }

    #[test]
    fn a_label_too_long_for_its_segment_stays_inside_it() {
        let mut long = bar(0, false, None);
        long.segments[0].label = "A chapter title far too long for a quarter of the frame".into();
        long.segments[1].label = String::new();
        let frame = pixels(&long);
        assert!(ink(&frame, (0, W / 4), (H - 54, H)) > 60);
        assert_eq!(
            ink(&frame, (W / 4 + 2, W / 2), (H - 54, H)),
            0,
            "cut at its edge"
        );
    }

    #[test]
    fn the_badge_sits_top_right_and_can_be_left_off() {
        let with = pixels(&bar(0, false, Some("法則 01 / 10")));
        let corner = (W - W / 4, W);
        assert!(ink(&with, corner, (0, H / 8)) > 100, "the badge's words");
        let [_, _, _, a] = at(&with, W - 40, 40);
        assert!(a > 0, "on its plate");
        let without = pixels(&bar(0, false, None));
        assert_eq!(ink(&without, corner, (0, H / 8)), 0);
        assert!(
            (0..H / 8).all(|y| (W - W / 4..W)
                .step_by(3)
                .all(|x| at(&without, x, y)[3] == 0)),
            "nothing at the top right"
        );
    }

    #[test]
    fn a_colour_that_does_not_parse_paints_nothing() {
        let mut odd = bar(0, false, None);
        odd.bar_color = "blue".into();
        let frame = pixels(&odd);
        assert_eq!(at(&frame, W - 10, LOW)[3], 0);
        let past = pixels(&bar(5, false, None));
        assert_eq!(
            at(&past, W - 10, LOW),
            BLUE,
            "a current past the end leaves all played"
        );
    }

    #[test]
    fn the_png_is_the_frame() {
        let out = render_chapter_bar(&Fonts::new(), &bar(0, true, Some("1 / 3")), 640, 360)
            .expect("paints");
        assert_eq!((out.width, out.height, out.overscan), (640, 360, 1.0));
        let decoded = Pixmap::decode_png(&out.png).expect("decodes");
        assert_eq!((decoded.width(), decoded.height()), (640, 360));
    }
}
