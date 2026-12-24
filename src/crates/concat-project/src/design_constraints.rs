// SPDX-License-Identifier: AGPL-3.0-or-later

//! Per-size design conditions for chosen roles. It binds existing owners and
//! never lays text out itself, renders, or edits a project.

use crate::editing_strategies::Guide;
use crate::video_evidence::TimeSpan;

/// Output-frame pixels, half-open: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x0: u32,
    /// Top edge.
    pub y0: u32,
    /// Right edge, exclusive.
    pub x1: u32,
    /// Bottom edge, exclusive.
    pub y1: u32,
}

impl Rect {
    /// Width in pixels.
    pub fn width(self) -> u32 {
        self.x1.saturating_sub(self.x0)
    }

    /// Height in pixels.
    pub fn height(self) -> u32 {
        self.y1.saturating_sub(self.y0)
    }

    /// Whether two rectangles share any pixel.
    pub fn overlaps(self, other: Rect) -> bool {
        self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }

    /// Whether this rectangle is wholly inside `outer`.
    pub fn inside(self, outer: Rect) -> bool {
        self.x0 >= outer.x0 && self.y0 >= outer.y0 && self.x1 <= outer.x1 && self.y1 <= outer.y1
    }
}

/// A playback size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// One size's declared safe area and minimum readable text height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Actual playback size.
    pub size: Size,
    /// Caller-declared safe area in output-frame pixels.
    pub safe: Rect,
    /// Caller-declared floor for readable text, never a hidden constant.
    pub minimum_text_height: u32,
}

/// A measured piece of essential content. The width and height are supplied
/// by the owner of text measurement, not guessed here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a> {
    /// Stable label shown to the reviewer.
    pub label: &'a str,
    /// Measured width at the declared minimum height.
    pub width: u32,
    /// Measured height.
    pub height: u32,
}

/// The roles chosen for one scene, with the intent carried unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene<'a> {
    /// Required title text.
    pub title: Option<Item<'a>>,
    /// Consent options, all essential and all kept.
    pub consent: &'a [Item<'a>],
    /// Required privacy mask.
    pub mask: Option<Rect>,
    /// Cool or warm primary.
    pub palette: Palette,
    /// Cue role.
    pub motion: Guide,
    /// Optional focus target.
    pub focus: Option<Rect>,
    /// Cut point carried through untouched.
    pub cut: Option<TimeSpan>,
    /// Caption text carried through untouched.
    pub caption: Option<&'a str>,
    /// Interval carried through untouched.
    pub interval: Option<TimeSpan>,
}

/// Primary accent role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    /// Cool blue.
    Cool,
    /// Warm amber.
    Warm,
}

/// Which owner capabilities this build actually has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owners {
    /// Text measurement and evaluation.
    pub typography: bool,
    /// Light layers.
    pub lighting: bool,
    /// Camera and framing.
    pub camera: bool,
    /// Group and instance arrangement.
    pub group: bool,
    /// Creative intent concepts.
    pub intent: bool,
}

impl Owners {
    /// Every capability present, before a caller restricts it.
    pub fn native() -> Self {
        Self {
            typography: true,
            lighting: true,
            camera: true,
            group: true,
            intent: true,
        }
    }
}

/// An owner a condition is handed to. Never a service of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    /// Text measurement and typography.
    Typography,
    /// Light layers.
    Lighting,
    /// Camera and framing.
    Camera,
    /// Group and instance arrangement.
    Group,
    /// Creative intent concepts.
    Intent,
}

/// Essential content that has no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Essential {
    /// Required title text.
    Title,
    /// One or more consent options.
    Consent,
    /// Required privacy mask.
    PrivacyMask,
}

/// Why constraints cannot be produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Sizes and safe areas do not pair up, or a declared value is unusable.
    Contract,
    /// An essential item cannot stay readable and inside the safe area.
    NoRoom {
        /// Which essential item has no room.
        what: Essential,
    },
    /// The owner of a needed capability has not handed it over.
    NeedsCapability(Capability),
}

/// One placed role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Role label.
    pub role: &'static str,
    /// Output-frame rectangle.
    pub rect: Rect,
}

/// One requirement handed to an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    /// Owner capability.
    pub capability: Capability,
    /// Existing capability key, never a new service.
    pub key: &'static str,
}

/// Two conditions that cannot both hold as declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Two roles share pixels.
    Overlap {
        /// First role.
        a: &'static str,
        /// Second role.
        b: &'static str,
    },
    /// A role falls outside the safe area.
    OutsideSafe {
        /// The role.
        role: &'static str,
    },
}

/// One size's conditions. Nothing here is a rendered picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Constraints<'a> {
    /// The size these conditions are for.
    pub size: Size,
    /// Primary accent role.
    pub palette: Palette,
    /// Placed roles, in declaration order.
    pub placements: Vec<Placement>,
    /// Existing owners this depends on.
    pub bindings: Vec<Binding>,
    /// Every conflict, none silently resolved.
    pub conflicts: Vec<Conflict>,
    /// Items a later owner must recheck at this size.
    pub recheck: Vec<&'static str>,
    /// Carried through untouched.
    pub cut: Option<TimeSpan>,
    /// Carried through untouched.
    pub caption: Option<&'a str>,
    /// Carried through untouched.
    pub interval: Option<TimeSpan>,
}

/// Makes conditions for every declared size, each computed on its own.
///
/// # Errors
///
/// Refuses the whole batch for unpaired or unusable declarations, for an
/// essential item that cannot stay readable inside the safe area, or for a
/// capability no owner has handed over.
pub fn constrain<'a>(
    scene: &Scene<'a>,
    layouts: &[Layout],
    owners: Owners,
) -> Result<Vec<Constraints<'a>>, Refusal> {
    if layouts.is_empty() {
        return Ok(Vec::new());
    }
    // Capabilities are checked once, before any size is laid out.
    let has_text = scene.title.is_some() || !scene.consent.is_empty();
    if has_text && !owners.typography {
        return Err(Refusal::NeedsCapability(Capability::Typography));
    }
    if scene.mask.is_some() && !owners.group {
        return Err(Refusal::NeedsCapability(Capability::Group));
    }
    if scene.focus.is_some() && !owners.camera {
        return Err(Refusal::NeedsCapability(Capability::Camera));
    }
    if !owners.lighting {
        return Err(Refusal::NeedsCapability(Capability::Lighting));
    }
    if !owners.intent {
        return Err(Refusal::NeedsCapability(Capability::Intent));
    }
    layouts
        .iter()
        .map(|layout| conditions(scene, *layout))
        .collect()
}

/// One size's conditions, computed from that size alone.
fn conditions<'a>(scene: &Scene<'a>, layout: Layout) -> Result<Constraints<'a>, Refusal> {
    if layout.minimum_text_height == 0 || layout.safe.width() == 0 || layout.safe.height() == 0 {
        return Err(Refusal::Contract);
    }
    let mut essentials: Vec<(Essential, Item<'a>)> = Vec::new();
    if let Some(title) = scene.title {
        essentials.push((Essential::Title, title));
    }
    for option in scene.consent {
        essentials.push((Essential::Consent, *option));
    }
    let height_of = |item: &Item<'a>| item.height.max(layout.minimum_text_height);
    let total: u64 = essentials
        .iter()
        .map(|(_, item)| u64::from(height_of(item)))
        .sum();
    if total > u64::from(layout.safe.height()) {
        // Name the group that actually has no room; the title comes first.
        let what = if scene
            .title
            .is_some_and(|title| u64::from(height_of(&title)) > u64::from(layout.safe.height()))
        {
            Essential::Title
        } else {
            Essential::Consent
        };
        return Err(Refusal::NoRoom { what });
    }
    for (essential, item) in &essentials {
        if item.width > layout.safe.width() {
            return Err(Refusal::NoRoom { what: *essential });
        }
    }
    if let Some(mask) = scene.mask
        && !mask.inside(layout.safe)
    {
        return Err(Refusal::NoRoom {
            what: Essential::PrivacyMask,
        });
    }

    // Stacked from the bottom of the safe area, each at its own declared
    // height or the minimum, never below either.
    let mut placements = Vec::new();
    let mut y = layout.safe.y1 - total as u32;
    if let Some(title) = scene.title {
        let height = height_of(&title);
        placements.push(Placement {
            role: "title",
            rect: Rect {
                x0: layout.safe.x0,
                y0: y,
                x1: layout.safe.x1,
                y1: y + height,
            },
        });
        y += height;
    }
    for option in scene.consent {
        let height = height_of(option);
        placements.push(Placement {
            role: "consent",
            rect: Rect {
                x0: layout.safe.x0,
                y0: y,
                x1: layout.safe.x1,
                y1: y + height,
            },
        });
        y += height;
    }
    if let Some(mask) = scene.mask {
        placements.push(Placement {
            role: "privacy mask",
            rect: mask,
        });
    }
    if let Some(focus) = scene.focus {
        placements.push(Placement {
            role: "focus",
            rect: focus,
        });
    }

    // No essential role may end outside the safe area: if the stack does
    // not fit, refuse instead of placing it off frame.
    for placement in &placements {
        if placement.role != "focus" && !placement.rect.inside(layout.safe) {
            let what = match placement.role {
                "title" => Essential::Title,
                "privacy mask" => Essential::PrivacyMask,
                _ => Essential::Consent,
            };
            return Err(Refusal::NoRoom { what });
        }
    }

    let mut conflicts = Vec::new();
    for i in 0..placements.len() {
        for j in i + 1..placements.len() {
            if placements[i].rect.overlaps(placements[j].rect) {
                conflicts.push(Conflict::Overlap {
                    a: placements[i].role,
                    b: placements[j].role,
                });
            }
        }
    }
    for placement in &placements {
        if !placement.rect.inside(layout.safe) {
            conflicts.push(Conflict::OutsideSafe {
                role: placement.role,
            });
        }
    }

    let mut bindings = vec![Binding {
        capability: Capability::Intent,
        key: "creative-intents",
    }];
    if has_text(scene) {
        bindings.push(Binding {
            capability: Capability::Typography,
            key: "creation-typography",
        });
    }
    if scene.mask.is_some() {
        bindings.push(Binding {
            capability: Capability::Group,
            key: "module-instance-lifecycle",
        });
    }
    if scene.focus.is_some() {
        bindings.push(Binding {
            capability: Capability::Camera,
            key: "camera-candidates",
        });
    }
    bindings.push(Binding {
        capability: Capability::Lighting,
        key: "lighting-scenes",
    });

    let mut recheck = Vec::new();
    if has_text(scene) {
        recheck.push("text height and width at this playback size");
    }
    if scene.mask.is_some() {
        recheck.push("mask coverage");
    }
    if scene.focus.is_some() {
        recheck.push("camera crop and target visibility");
    }
    recheck.push("lighting contrast");
    if scene.motion != Guide::None {
        recheck.push("motion guide");
    }

    Ok(Constraints {
        size: layout.size,
        palette: scene.palette,
        placements,
        bindings,
        conflicts,
        recheck,
        cut: scene.cut,
        caption: scene.caption,
        interval: scene.interval,
    })
}

/// Whether the scene needs text measurement.
fn has_text(scene: &Scene<'_>) -> bool {
    scene.title.is_some() || !scene.consent.is_empty()
}

#[cfg(test)]
mod tests;
