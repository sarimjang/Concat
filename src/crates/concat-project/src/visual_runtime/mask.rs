// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! From the numbers of a `picture.shapeMask`, in px of its picture, to the
//! engine's mask, in fractions of it.

use concat_core::mask::{MaskShape, ShapeMask};

use super::{VisualError, invalid};

/// What a mask is apart from its numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedMask {
    /// The shape that is kept.
    pub shape: MaskShape,
    /// Whether what is outside it is kept instead.
    pub invert: bool,
    /// The most px its feather can be at any sample. A native picture has no
    /// size yet, so this is still to be held against its shorter side.
    pub feather_most: f64,
}

impl ResolvedMask {
    /// The engine's mask over a picture of `size`, with `number` giving the
    /// value of each scalar input at one sample, and the `pixel` to draw it
    /// with: one px of the picture itself, however it is placed.
    pub fn over(
        &self,
        number: impl Fn(&str) -> f64,
        size: (f64, f64),
    ) -> Result<(ShapeMask, f64), VisualError> {
        let pixel = scaled("pixel", 1.0, size).map_err(invalid)?;
        let scaled = |input: &str| scaled(input, number(input), size).map_err(invalid);
        let mask = ShapeMask {
            shape: self.shape,
            x: scaled("centerX")?,
            y: scaled("centerY")?,
            width: scaled("width")?,
            height: scaled("height")?,
            rotation: scaled("rotationDeg")?,
            roundness: scaled("roundness")?,
            feather: scaled("feather")?,
            invert: self.invert,
        };
        Ok((mask, pixel))
    }
}

/// One number of a mask in the unit the engine has it in. The engine cuts a
/// feather off at the shorter side and draws in `f32`; what it would draw as
/// something else is refused here.
fn scaled(input: &str, value: f64, (width, height): (f64, f64)) -> Result<f64, String> {
    let short = width.min(height);
    if input == "feather" && value > short {
        return Err(format!(
            "input feather can be {value:?} px, more than the shorter side of its picture, {short:?} px"
        ));
    }
    let made = match input {
        "centerX" => (value - width / 2.0) / width,
        "centerY" => (value - height / 2.0) / height,
        "width" | "height" | "feather" | "pixel" => value / short,
        _ => value,
    };
    match (made as f32).is_finite() {
        true => Ok(made),
        false => Err(format!(
            "input {input} is out of range for a mask: {value:?}"
        )),
    }
}

/// What is known of one number before any sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Known {
    /// The proven bounds of every value it can have.
    pub(crate) bounds: [Option<f64>; 2],
    /// Whether it is another value at each sample.
    pub(crate) changes: bool,
}

/// Refuses what no sample or caller can put right in the numbers of a mask
/// over a picture of `size`, or of a size not known yet. One that changes
/// has to fit as far as it is known to reach; of one that does not, it is
/// enough that some value it may have does.
pub(crate) fn check_mask<'a>(
    numbers: impl IntoIterator<Item = (&'a str, Known)>,
    size: Option<(f64, f64)>,
) -> Result<(), String> {
    for (input, Known { bounds, changes }) in numbers {
        let [lower, upper] = bounds;
        if changes && input == "feather" && upper.is_none() {
            let why = "input feather changes with the sample and has no upper bound";
            return Err(why.to_owned());
        }
        let nearest = 0.0_f64
            .min(upper.unwrap_or(0.0))
            .max(lower.unwrap_or(f64::NEG_INFINITY));
        let ends = if changes {
            bounds
        } else {
            [Some(nearest), None]
        };
        // A turn is the same whatever the size is.
        let any_size = (input == "rotationDeg").then_some((1.0, 1.0));
        let Some(size) = size.or(any_size) else {
            continue;
        };
        for value in ends.into_iter().flatten() {
            scaled(input, value, size)?;
        }
    }
    Ok(())
}
