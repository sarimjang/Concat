// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A mask given as a box in pixels or fractions of a named space, turned
//! into the [`ClipMask`] the picture is masked by.
//!
//! A mask's numbers are of the clip's own picture (`clip-picture`): the crop
//! of the media contain-fitted into the frame, before the placement moves,
//! scales and turns it. A box found on the output frame or on the media as
//! shot is somewhere else on that picture depending on all of those, which
//! is why the conversion lives here and not in every caller.
//!
//! An effect layer has no media: its picture is the output frame itself, so
//! its caller passes the frame's size as the media, with no crop, flip or
//! placement, and the same conversion lays the box on the frame.

use serde::{Deserialize, Serialize};

use crate::model::{ClipMask, MaskShape};

/// A box: its left, top, right and bottom edges.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct MaskRect {
    /// Left edge.
    pub x0: f64,
    /// Top edge.
    pub y0: f64,
    /// Right edge, past `x0`.
    pub x1: f64,
    /// Bottom edge, past `y0`.
    pub y1: f64,
}

/// Which picture a box is measured on. y is down in all three.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MaskSpace {
    /// The timeline's output frame; origin top-left.
    OutputFrame,
    /// The clip's fitted picture before its placement; origin its centre.
    ClipPicture,
    /// The media as shot, before crop and flips; origin top-left.
    MediaSource,
}

/// What a box's numbers count.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaskUnit {
    /// Pixels of the space.
    Px,
    /// Fractions of the space's width (x) and height (y).
    Fraction,
}

/// Where the picture is put in the frame: the clip's placement at one
/// moment, its keys already read.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    /// Multiplier over the fitted size.
    pub scale: f64,
    /// The centre's offset, a fraction of the frame's width.
    pub offset_x: f64,
    /// The same of the frame's height.
    pub offset_y: f64,
    /// Clockwise degrees about the picture's centre.
    pub rotation: f64,
    /// Width multiplier beyond `scale`.
    pub stretch_x: f64,
    /// Height multiplier beyond `scale`.
    pub stretch_y: f64,
}

impl Placement {
    /// Fitted, centred, unturned.
    pub const IDENTITY: Placement = Placement {
        scale: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
        rotation: 0.0,
        stretch_x: 1.0,
        stretch_y: 1.0,
    };
}

/// Everything a box needs to become a mask.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RectInput {
    /// The box.
    pub rect: MaskRect,
    /// What it is measured on.
    pub space: MaskSpace,
    /// What its numbers count.
    pub unit: MaskUnit,
    /// The media's pixel size.
    pub media: (u32, u32),
    /// Fractions off the media's left, top, right and bottom.
    pub crop: [f64; 4],
    /// Mirrored left to right.
    pub flip_h: bool,
    /// Mirrored top to bottom.
    pub flip_v: bool,
    /// The output frame's pixel size.
    pub output: (u32, u32),
    /// The placement the box was seen at; read only for `output-frame`.
    pub placement: Placement,
    /// The mask's shape: one with a box.
    pub shape: MaskShape,
    /// Keep the outside instead.
    pub invert: bool,
}

/// How near a turn has to be to a right angle, in degrees, to count as one.
const RIGHT_ANGLE_SLACK: f64 = 1e-6;

/// The mask that keeps `input.rect`, or why there is none: the sentence a
/// person or an agent is shown.
pub fn to_mask(input: &RectInput) -> Result<ClipMask, String> {
    let MaskRect { x0, y0, x1, y1 } = input.rect;
    if !(x0 < x1 && y0 < y1) {
        return Err("The box needs x0 < x1 and y0 < y1.".to_owned());
    }
    if matches!(input.shape, MaskShape::Linear | MaskShape::Mirror) {
        return Err(
            "A linear or mirror mask has no box; use rectangle, circle, heart or star.".to_owned(),
        );
    }
    if input.media.0 == 0 || input.media.1 == 0 {
        return Err("That clip's media has no known size.".to_owned());
    }
    let picture = concat_core::mask::fitted_picture(input.media, input.crop, input.output);
    let (fw, fh) = (f64::from(picture.fitted.0), f64::from(picture.fitted.1));
    let (width, height) = (f64::from(input.output.0), f64::from(input.output.1));
    let per = |unit_x: f64, unit_y: f64| match input.unit {
        MaskUnit::Px => (1.0, 1.0),
        MaskUnit::Fraction => (unit_x, unit_y),
    };

    // A box wholly off its space's picture masks the whole clip away, which
    // is a misplaced box far more often than a wish; one over an edge is kept.
    let (name, (pw, ph), origin) = match input.space {
        MaskSpace::OutputFrame => ("output frame", input.output, 0.0),
        MaskSpace::ClipPicture => ("clip's picture", picture.fitted, -0.5),
        MaskSpace::MediaSource => ("media", input.media, 0.0),
    };
    let (ux, uy) = per(f64::from(pw), f64::from(ph));
    let (across, down) = (f64::from(pw) / ux, f64::from(ph) / uy);
    let (left, top) = (origin * across, origin * down);
    let (right, bottom) = (left + across, top + down);
    // Strict: a box that only touches an edge keeps none of the picture.
    if !(x0 < right && x1 > left && y0 < bottom && y1 > top) {
        let unit = match input.unit {
            MaskUnit::Px => "px",
            MaskUnit::Fraction => "fractions",
        };
        return Err(format!(
            "That box is wholly outside the {name} ({pw} x {ph} px; in {unit}, x {left}..{right}, y {top}..{bottom}), so its mask would hide the whole clip. A box has to overlap it; check the box's space and numbers."
        ));
    }

    // The box on the picture: its centre from the picture's centre, its
    // size, both in fitted pixels, and the mask's turn.
    let (centre, size, turn) = match input.space {
        MaskSpace::ClipPicture => {
            let (ux, uy) = per(fw, fh);
            (
                ((x0 + x1) / 2.0 * ux, (y0 + y1) / 2.0 * uy),
                ((x1 - x0) * ux, (y1 - y0) * uy),
                0.0,
            )
        }
        MaskSpace::MediaSource => {
            let (ux, uy) = per(f64::from(input.media.0), f64::from(input.media.1));
            let [cx, cy, cw, ch] = picture.source_rect.map(f64::from);
            // Through the crop, then the flip, as `Mapping::frame_of` goes.
            let across = |a: f64, b: f64, origin: f64, span: f64, flip: bool| {
                let (a, b) = ((a - origin) / span, (b - origin) / span);
                if flip { (1.0 - b, 1.0 - a) } else { (a, b) }
            };
            let (u0, u1) = across(x0 * ux, x1 * ux, cx, cw, input.flip_h);
            let (v0, v1) = across(y0 * uy, y1 * uy, cy, ch, input.flip_v);
            (
                (((u0 + u1) / 2.0 - 0.5) * fw, ((v0 + v1) / 2.0 - 0.5) * fh),
                ((u1 - u0) * fw, (v1 - v0) * fh),
                0.0,
            )
        }
        MaskSpace::OutputFrame => {
            let (ux, uy) = per(width, height);
            let place = input.placement;
            let picture_centre = (
                picture.corner.0 as f64 + fw / 2.0 + place.offset_x * width,
                picture.corner.1 as f64 + fh / 2.0 + place.offset_y * height,
            );
            let scale = (
                (place.scale * place.stretch_x).max(1e-6),
                (place.scale * place.stretch_y).max(1e-6),
            );
            let (dx, dy) = (
                (x0 + x1) / 2.0 * ux - picture_centre.0,
                (y0 + y1) / 2.0 * uy - picture_centre.1,
            );
            // Turned back: the placement turns the picture clockwise.
            let (sin, cos) = place.rotation.to_radians().sin_cos();
            let centre = (
                (dx * cos + dy * sin) / scale.0,
                (-dx * sin + dy * cos) / scale.1,
            );
            let (w, h) = ((x1 - x0) * ux, (y1 - y0) * uy);
            let quarters = place.rotation / 90.0;
            let size = if (quarters - quarters.round()).abs() * 90.0 <= RIGHT_ANGLE_SLACK {
                // A box turned a right angle is still a box on a picture
                // pulled out of shape, its sides on the other axes.
                if (quarters.round() as i64).rem_euclid(2) == 0 {
                    (w / scale.0, h / scale.1)
                } else {
                    (w / scale.1, h / scale.0)
                }
            } else if (scale.0 - scale.1).abs() <= 1e-9 * scale.0.max(scale.1) {
                (w / scale.0, h / scale.1)
            } else {
                return Err("That clip is stretched and turned off a right angle, so a box on the frame is no box on its picture.".to_owned());
            };
            (centre, size, -place.rotation)
        }
    };

    let short = fw.min(fh);
    let mut mask = ClipMask::of(input.shape);
    mask.x = centre.0 / fw;
    mask.y = centre.1 / fh;
    mask.width = size.0 / short;
    mask.height = size.1 / short;
    // Not -0: a box on an unturned clip reads as unturned.
    mask.rotation = turn + 0.0;
    mask.invert = input.invert;
    let held = mask.x.abs() <= ClipMask::MAX_OFFSET
        && mask.y.abs() <= ClipMask::MAX_OFFSET
        && (ClipMask::MIN_SIZE..=ClipMask::MAX_SIZE).contains(&mask.width)
        && (ClipMask::MIN_SIZE..=ClipMask::MAX_SIZE).contains(&mask.height);
    if !held || !mask.rotation.is_finite() {
        return Err("That box lands outside what a mask can hold: within two picture sides of its centre, 0.01 to 4 of its shorter side across.".to_owned());
    }
    Ok(mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(media: (u32, u32), space: MaskSpace, unit: MaskUnit, rect: [f64; 4]) -> RectInput {
        RectInput {
            rect: MaskRect {
                x0: rect[0],
                y0: rect[1],
                x1: rect[2],
                y1: rect[3],
            },
            space,
            unit,
            media,
            crop: [0.0; 4],
            flip_h: false,
            flip_v: false,
            output: (1920, 1080),
            placement: Placement::IDENTITY,
            shape: MaskShape::Rectangle,
            invert: false,
        }
    }

    fn numbers(mask: &ClipMask) -> [f64; 5] {
        [mask.x, mask.y, mask.width, mask.height, mask.rotation]
    }

    #[track_caller]
    fn assert_mask(got: Result<ClipMask, String>, want: [f64; 5]) {
        let mask = got.expect("a mask");
        let got = numbers(&mask);
        for (index, (a, b)) in got.iter().zip(want).enumerate() {
            assert!(
                (a - b).abs() < 1e-6,
                "field {index}: got {got:?}, want {want:?}"
            );
        }
        assert_eq!(mask.shape, MaskShape::Rectangle);
        assert_eq!((mask.roundness, mask.feather), (0.0, 0.0));
    }

    const OUT: MaskSpace = MaskSpace::OutputFrame;
    const PICTURE: MaskSpace = MaskSpace::ClipPicture;
    const SOURCE: MaskSpace = MaskSpace::MediaSource;
    const PX: MaskUnit = MaskUnit::Px;
    const FRACTION: MaskUnit = MaskUnit::Fraction;

    #[test]
    fn a_box_on_a_picture_that_fills_the_frame() {
        let box_ = [860.0, 440.0, 1060.0, 640.0];
        let want = [0.0, 0.0, 200.0 / 1080.0, 200.0 / 1080.0, 0.0];
        assert_mask(to_mask(&input((1920, 1080), OUT, PX, box_)), want);
        let fractions = [
            860.0 / 1920.0,
            440.0 / 1080.0,
            1060.0 / 1920.0,
            640.0 / 1080.0,
        ];
        assert_mask(
            to_mask(&input((1920, 1080), OUT, FRACTION, fractions)),
            want,
        );
        let off = to_mask(&input((1920, 1080), OUT, PX, [0.0, 0.0, 480.0, 270.0])).expect("mask");
        assert!(
            (off.x + 0.375).abs() < 1e-9 && (off.y + 0.375).abs() < 1e-9,
            "{off:?}"
        );
        assert!(off.rotation.is_sign_positive(), "no -0");
    }

    #[test]
    fn a_picture_fitted_with_bars_is_narrower_than_the_frame() {
        // 1440 wide in a 1920 frame: 240 px bars either side.
        assert_mask(
            to_mask(&input((1440, 1080), OUT, PX, [240.0, 0.0, 600.0, 270.0])),
            [-0.375, -0.375, 1.0 / 3.0, 0.25, 0.0],
        );
        // A tall picture in a wide frame: the short side is its width.
        assert_mask(
            to_mask(&input((1080, 1920), OUT, PX, [656.0, 0.0, 960.0, 540.0])),
            [-0.25, -0.25, 0.5, 540.0 / 608.0, 0.0],
        );
    }

    #[test]
    fn scale_and_offset_move_and_size_the_box_on_the_picture() {
        let mut case = input((1920, 1080), OUT, PX, [1152.0, 540.0, 1352.0, 740.0]);
        case.placement.scale = 2.0;
        case.placement.offset_x = 0.1;
        assert_mask(
            to_mask(&case),
            [
                50.0 / 1920.0,
                50.0 / 1080.0,
                100.0 / 1080.0,
                100.0 / 1080.0,
                0.0,
            ],
        );
        // Filled: a 4:3 picture scaled to cover a 16:9 frame.
        let mut fill = input((1440, 1080), OUT, PX, [0.0, 0.0, 960.0, 540.0]);
        fill.placement.scale = 1920.0 / 1440.0;
        assert_mask(to_mask(&fill), [-0.25, -0.1875, 2.0 / 3.0, 0.375, 0.0]);
    }

    #[test]
    fn a_turned_clip_turns_the_mask_back() {
        let mut case = input((1920, 1080), OUT, PX, [860.0, 590.0, 1060.0, 690.0]);
        case.placement.rotation = 90.0;
        assert_mask(
            to_mask(&case),
            [100.0 / 1920.0, 0.0, 200.0 / 1080.0, 100.0 / 1080.0, -90.0],
        );
        // Thirty degrees: the box's centre 100 px right of the picture's
        // lands 100 px along the picture's own turned x axis.
        let mut thirty = input((1920, 1080), OUT, PX, [0.0; 4]);
        let (sin, cos) = 30f64.to_radians().sin_cos();
        let (cx, cy) = (960.0 + 100.0 * cos, 540.0 + 100.0 * sin);
        thirty.rect = MaskRect {
            x0: cx - 50.0,
            y0: cy - 25.0,
            x1: cx + 50.0,
            y1: cy + 25.0,
        };
        thirty.placement.rotation = 30.0;
        thirty.placement.scale = 0.5;
        assert_mask(
            to_mask(&thirty),
            [200.0 / 1920.0, 0.0, 200.0 / 1080.0, 100.0 / 1080.0, -30.0],
        );
    }

    #[test]
    fn a_stretch_divides_each_axis_and_swaps_them_on_a_right_angle() {
        let mut case = input((1920, 1080), OUT, PX, [860.0, 440.0, 1060.0, 640.0]);
        case.placement.stretch_x = 2.0;
        assert_mask(
            to_mask(&case),
            [0.0, 0.0, 100.0 / 1080.0, 200.0 / 1080.0, 0.0],
        );
        case.placement.rotation = 90.0;
        assert_mask(
            to_mask(&case),
            [0.0, 0.0, 200.0 / 1080.0, 100.0 / 1080.0, -90.0],
        );
        case.placement.rotation = 30.0;
        let refused = to_mask(&case).expect_err("no box on the picture");
        assert!(refused.contains("stretched"), "{refused}");
    }

    #[test]
    fn a_box_on_the_media_goes_through_the_crop_and_the_flip() {
        let mut case = input((1920, 1080), SOURCE, PX, [480.0, 0.0, 840.0, 270.0]);
        case.crop = [0.25, 0.0, 0.0, 0.0];
        assert_mask(to_mask(&case), [-0.375, -0.375, 1.0 / 3.0, 0.25, 0.0]);
        case.flip_h = true;
        assert_mask(to_mask(&case), [0.375, -0.375, 1.0 / 3.0, 0.25, 0.0]);
        case.flip_v = true;
        assert_mask(to_mask(&case), [0.375, 0.375, 1.0 / 3.0, 0.25, 0.0]);
        let mut fractions = case;
        fractions.unit = FRACTION;
        fractions.rect = MaskRect {
            x0: 0.25,
            y0: 0.0,
            x1: 0.4375,
            y1: 0.25,
        };
        assert_mask(to_mask(&fractions), [0.375, 0.375, 1.0 / 3.0, 0.25, 0.0]);
    }

    #[test]
    fn a_box_on_the_media_ignores_the_placement() {
        let mut case = input((1440, 1080), SOURCE, FRACTION, [0.0, 0.0, 0.5, 0.5]);
        let still = to_mask(&case).expect("mask");
        case.placement.scale = 3.0;
        case.placement.rotation = 45.0;
        case.placement.offset_x = 0.2;
        assert_eq!(to_mask(&case).expect("mask"), still);
        assert_mask(Ok(still), [-0.25, -0.25, 2.0 / 3.0, 0.5, 0.0]);
    }

    #[test]
    fn a_box_on_the_picture_is_centred_on_it() {
        assert_mask(
            to_mask(&input(
                (1440, 1080),
                PICTURE,
                FRACTION,
                [-0.5, -0.5, 0.0, 0.0],
            )),
            [-0.25, -0.25, 2.0 / 3.0, 0.5, 0.0],
        );
        assert_mask(
            to_mask(&input(
                (1440, 1080),
                PICTURE,
                PX,
                [-720.0, -540.0, 0.0, 0.0],
            )),
            [-0.25, -0.25, 2.0 / 3.0, 0.5, 0.0],
        );
        // A crop changes the picture's size, and the box is of that size.
        let mut cropped = input((1920, 1080), PICTURE, PX, [-720.0, -540.0, 0.0, 0.0]);
        cropped.crop = [0.25, 0.0, 0.0, 0.0];
        assert_mask(to_mask(&cropped), [-0.25, -0.25, 2.0 / 3.0, 0.5, 0.0]);
    }

    #[test]
    fn shape_and_invert_are_carried_and_the_rest_starts_fresh() {
        let mut case = input((1920, 1080), PICTURE, FRACTION, [-0.1, -0.1, 0.1, 0.1]);
        case.shape = MaskShape::Circle;
        case.invert = true;
        let mask = to_mask(&case).expect("mask");
        assert_eq!(mask.shape, MaskShape::Circle);
        assert!(mask.invert);
        case.shape = MaskShape::Linear;
        assert!(to_mask(&case).expect_err("no box").contains("linear"));
    }

    #[test]
    fn an_empty_or_unholdable_box_is_refused() {
        let flat = input((1920, 1080), OUT, PX, [100.0, 100.0, 100.0, 200.0]);
        assert!(to_mask(&flat).expect_err("empty").contains("x0 < x1"));
        let wide = input((1920, 1080), OUT, PX, [-3000.0, 0.0, 3000.0, 100.0]);
        assert!(to_mask(&wide).expect_err("too wide").contains("outside"));
        let far = input((1920, 1080), OUT, PX, [9000.0, 0.0, 9100.0, 100.0]);
        assert!(to_mask(&far).expect_err("too far").contains("outside"));
        let unknown = input((0, 0), OUT, PX, [0.0, 0.0, 10.0, 10.0]);
        assert!(to_mask(&unknown).expect_err("no size").contains("size"));
    }

    #[track_caller]
    fn off(case: RectInput, names: &[&str]) {
        let reason = to_mask(&case).expect_err("wholly off its picture");
        for name in names {
            assert!(reason.contains(name), "{reason:?} lacks {name:?}");
        }
    }

    #[test]
    fn a_box_wholly_off_its_picture_is_refused_and_one_partly_off_is_kept() {
        let frame = ["outside the output frame", "1920 x 1080 px"];
        off(
            input((1920, 1080), OUT, PX, [3000.0, 100.0, 3200.0, 300.0]),
            &frame,
        );
        off(
            input((1920, 1080), OUT, PX, [-300.0, 100.0, -100.0, 300.0]),
            &frame,
        );
        off(
            input((1920, 1080), OUT, FRACTION, [1.1, 0.1, 1.2, 0.2]),
            &frame,
        );
        // Touching an edge is no overlap: nothing of the picture is kept.
        off(
            input((1920, 1080), OUT, PX, [1920.0, 100.0, 2000.0, 300.0]),
            &frame,
        );
        off(
            input((1920, 1080), OUT, PX, [100.0, -50.0, 300.0, 0.0]),
            &frame,
        );
        assert!(
            to_mask(&input(
                (1920, 1080),
                OUT,
                PX,
                [1900.0, 100.0, 2000.0, 300.0]
            ))
            .is_ok()
        );
        assert!(to_mask(&input((1920, 1080), OUT, PX, [-50.0, -50.0, 50.0, 50.0])).is_ok());

        // The picture is the fitted size, centred: 1440 x 1080, x ±720.
        let picture = ["outside the clip's picture", "1440 x 1080 px"];
        off(
            input((1440, 1080), PICTURE, PX, [720.0, 0.0, 800.0, 100.0]),
            &picture,
        );
        off(
            input((1440, 1080), PICTURE, FRACTION, [-0.7, -0.1, -0.5, 0.1]),
            &picture,
        );
        assert!(
            to_mask(&input(
                (1440, 1080),
                PICTURE,
                PX,
                [700.0, 0.0, 800.0, 100.0]
            ))
            .is_ok()
        );
        let mut cropped = input((1920, 1080), PICTURE, PX, [720.0, 0.0, 800.0, 100.0]);
        cropped.crop = [0.25, 0.0, 0.0, 0.0];
        off(cropped, &picture);

        // The media as shot, before its crop: 1920 x 1080 from the top left.
        let media = ["outside the media", "1920 x 1080 px"];
        off(
            input((1920, 1080), SOURCE, PX, [0.0, 1080.0, 100.0, 1200.0]),
            &media,
        );
        off(
            input((1920, 1080), SOURCE, FRACTION, [-0.2, 0.0, -0.1, 0.1]),
            &media,
        );
        assert!(
            to_mask(&input(
                (1920, 1080),
                SOURCE,
                PX,
                [0.0, 1000.0, 100.0, 1200.0]
            ))
            .is_ok()
        );
    }
}
