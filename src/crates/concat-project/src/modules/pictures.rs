// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The nodes that draw or treat a picture by more than their inputs: the
//! mask, the image and the text.

use std::collections::BTreeMap;

use concat_core::mask::MaskShape;
use serde::{Deserialize, Serialize};

use super::{Binding, brief};
use crate::visual_runtime::OverflowMode;

/// The outline of a `picture.shapeMask`, by the names the engine has too.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskOutline {
    /// One side of a line through the centre.
    Linear,
    /// A band along a line through the centre, `height` thick.
    Mirror,
    /// An ellipse that fills the box.
    Circle,
    /// The box, with its corners rounded by `roundness`.
    Rectangle,
    /// A heart that fills the box, point down.
    Heart,
    /// A five-pointed star that fills the box, point up.
    Star,
}

impl From<MaskOutline> for MaskShape {
    fn from(outline: MaskOutline) -> Self {
        match outline {
            MaskOutline::Linear => MaskShape::Linear,
            MaskOutline::Mirror => MaskShape::Mirror,
            MaskOutline::Circle => MaskShape::Circle,
            MaskOutline::Rectangle => MaskShape::Rectangle,
            MaskOutline::Heart => MaskShape::Heart,
            MaskOutline::Star => MaskShape::Star,
        }
    }
}

/// `picture.shapeMask`: the part of a picture inside a shape.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PictureMask {
    /// Node identity.
    pub id: String,
    /// Registry version, must be 1.
    pub version: u32,
    /// What is kept. `linear` keeps what is above a line through the centre,
    /// turned clockwise by `rotationDeg`, and looks at neither `width` nor
    /// `height`; `mirror` looks at `height` and not `width`; `roundness` is
    /// only for `rectangle`.
    pub shape: MaskOutline,
    /// Whether to keep what is outside the shape instead.
    pub invert: bool,
    /// Inputs `picture`, `centerX`, `centerY`, `width`, `height`,
    /// `rotationDeg`, `feather`, `roundness`.
    pub inputs: BTreeMap<String, Binding>,
}

/// How the colour tags of an image are read.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageColor {
    /// The file must say itself that it is sRGB.
    Metadata,
    /// A file that says nothing is sRGB; one tagged as anything else is
    /// refused.
    Srgb,
}

/// `source.image`: a still image resource at its native size.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SourceImage {
    /// Node identity.
    pub id: String,
    /// Registry version, must be 1.
    pub version: u32,
    /// The blob resource of this definition it reads: a PNG or a JPEG.
    pub resource_id: String,
    /// How its colour tags are read. Only sRGB is supported.
    pub color_interpretation: ImageColor,
}

/// The side of its box each line of a text keeps to.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    /// Each line begins at the left edge.
    Left,
    /// Each line is in the middle.
    Center,
    /// Each line ends at the right edge.
    Right,
}

/// `text.basic`: one block of text in a box on a surface.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TextBasic {
    /// Node identity.
    pub id: String,
    /// Registry version, must be 1.
    pub version: u32,
    /// The surface it pictures.
    pub surface_id: String,
    /// The surface.input of `surfaceId`.
    pub surface: Binding,
    /// The text, kept as it is written. `\n` breaks a line; no other control
    /// character may be in it, nor U+2028 or U+2029. Empty, it draws nothing.
    pub content: String,
    /// The fontFace resources of this definition it is set in, the first one
    /// first and each later one for what those before it lack. At least one,
    /// and none twice.
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub font_ids: Vec<String>,
    /// Where each line is in the box.
    pub align: TextAlign,
    /// What happens to text the box has no room for.
    pub overflow: OverflowMode,
    /// Inputs `x`, `y`, `width`, `height`, `fontSize`, `lineHeight`, `fill`.
    pub inputs: BTreeMap<String, Binding>,
}

impl TextBasic {
    /// What is wrong with its list of fonts, or else with its text.
    pub(super) fn check_contents(&self) -> Result<(), String> {
        let ids = &self.font_ids;
        if ids.is_empty() {
            return Err("fontIds is empty: it needs one font at least".to_owned());
        }
        if let Some(at) = (1..ids.len()).find(|at| ids[..*at].contains(&ids[*at])) {
            let id = brief(&ids[at]);
            return Err(format!("fontIds[{at}] is {id}, which is there already"));
        }
        // Not `char::is_control`: that leaves the two separators in.
        let refused = |c: &char| matches!(c, '\0'..='\u{9}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{2028}' | '\u{2029}');
        match self.content.chars().find(refused) {
            Some(c) => Err(format!(
                "content has U+{:04X} in it; only \\n can break a line",
                u32::from(c)
            )),
            None => Ok(()),
        }
    }
}
