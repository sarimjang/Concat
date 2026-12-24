// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What each registry kind takes and makes, written once. The decoder, the
//! validator and `node_schema` all read it here.

use super::{Binding, ScalarGuarantee, Unit};

/// One registry kind, at the one version of it this build reads.
pub(super) struct Kind {
    pub(super) name: &'static str,
    pub(super) version: u32,
    /// Its other fields belong to its version, which is read before them.
    pub(super) versioned: bool,
    /// The members of its `inputs`, if it has that field.
    pub(super) inputs: &'static [Input],
    /// What its output ports carry, for `node_schema`.
    pub(super) makes: &'static str,
}

/// One member of `inputs`.
pub(super) struct Input {
    pub(super) name: &'static str,
    pub(super) required: bool,
    pub(super) takes: Takes,
    /// What it does, for `node_schema`.
    pub(super) text: &'static str,
}

#[derive(Clone, Copy)]
pub(super) enum Takes {
    Picture,
    Surface,
    Color,
    Scalar(Numbers),
}

/// The numbers a scalar input takes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Numbers {
    /// `None` takes any unit.
    pub(super) unit: Option<Unit>,
    pub(super) least: Option<f64>,
    /// A bound it must stay above.
    pub(super) above: Option<f64>,
    pub(super) most: Option<f64>,
    pub(super) whole: bool,
    /// Both ends of its range must be known.
    pub(super) bounded: bool,
    /// One value for the whole definition: a literal or a parameter.
    pub(super) fixed: bool,
}

impl Input {
    /// Whether `binding` is written in a form this input can take.
    pub(super) fn admits(&self, form: &Binding) -> bool {
        let node = matches!(form, Binding::NodeOutput { .. });
        let parameter = matches!(form, Binding::ParameterRef { .. });
        match self.takes {
            Takes::Picture | Takes::Surface => node,
            Takes::Color => node || parameter || matches!(form, Binding::LiteralColor { .. }),
            Takes::Scalar(numbers) => {
                let literal = matches!(form, Binding::LiteralScalar { .. });
                literal || parameter || node && !numbers.fixed
            }
        }
    }
}

const ANY: Numbers = Numbers {
    unit: None,
    least: None,
    above: None,
    most: None,
    whole: false,
    bounded: false,
    fixed: false,
};
const PX: Numbers = Numbers {
    unit: Some(Unit::Px),
    ..ANY
};
const UNITLESS: Numbers = Numbers {
    unit: Some(Unit::Unitless),
    ..ANY
};
const FRACTION: Numbers = Numbers {
    unit: Some(Unit::Fraction),
    ..ANY
};
const DEG: Numbers = Numbers {
    unit: Some(Unit::Deg),
    ..ANY
};
const INDEX: Numbers = Numbers {
    whole: true,
    ..UNITLESS.least(0.0).bounded()
};
const STEADY: Numbers = Numbers {
    fixed: true,
    ..FRACTION
};
const SHARE: Numbers = UNITLESS.least(0.0).most(1.0);

impl Numbers {
    /// What a value of this range, whole or not, would have to be instead.
    pub(super) fn lacks(&self, whole: bool, range: ScalarGuarantee) -> Option<String> {
        let ScalarGuarantee { lower, upper } = range;
        if self.whole && !whole {
            return Some("a whole number".to_owned());
        }
        if let Some(least) = self
            .least
            .filter(|least| lower.is_none_or(|lower| lower < *least))
        {
            return Some(format!("a value proven to be {least} or more"));
        }
        if let Some(above) = self
            .above
            .filter(|above| lower.is_none_or(|lower| lower <= *above))
        {
            return Some(format!("a value proven to be above {above}"));
        }
        if let Some(most) = self
            .most
            .filter(|most| upper.is_none_or(|upper| upper > *most))
        {
            return Some(format!("a value proven to be {most} or less"));
        }
        let open = self.bounded && (lower.is_none() || upper.is_none());
        open.then(|| "both a lower and an upper bound".to_owned())
    }

    /// The same of one value, worked out at a sample.
    pub(crate) fn lacks_at(&self, value: f64) -> Option<String> {
        let [lower, upper] = [Some(value); 2];
        self.lacks(value.fract() == 0.0, ScalarGuarantee { lower, upper })
    }

    const fn least(self, bound: f64) -> Self {
        Numbers {
            least: Some(bound),
            ..self
        }
    }

    const fn most(self, bound: f64) -> Self {
        Numbers {
            most: Some(bound),
            ..self
        }
    }

    const fn above(self, bound: f64) -> Self {
        Numbers {
            above: Some(bound),
            ..self
        }
    }

    const fn bounded(self) -> Self {
        Numbers {
            bounded: true,
            ..self
        }
    }
}

const fn input(name: &'static str, takes: Takes, text: &'static str) -> Input {
    Input {
        name,
        required: true,
        takes,
        text,
    }
}

const fn number(name: &'static str, numbers: Numbers, text: &'static str) -> Input {
    input(name, Takes::Scalar(numbers), text)
}

const RECTANGLE: [Input; 6] = [
    input(
        "surface",
        Takes::Surface,
        "The surface.input of `surfaceId`.",
    ),
    number("x", PX, "Left edge, from the left of the surface."),
    number("y", PX, "Top edge, from the top of the surface."),
    number("width", PX.above(0.0), "Must be proven above 0."),
    number("height", PX.above(0.0), "Must be proven above 0."),
    input("fill", Takes::Color, "The colour of all of it."),
];

const MUL_ADD: [Input; 3] = [
    number(
        "x",
        UNITLESS.bounded(),
        "Such as a repeat's index. All three need a known lower and upper bound.",
    ),
    number(
        "gain",
        ANY.bounded(),
        "In any unit, which is the unit of the result.",
    ),
    number("offset", ANY.bounded(), "In the unit of `gain`."),
];

const PLACE: [Input; 9] = [
    input("picture", Takes::Picture, "The picture to place."),
    input(
        "target",
        Takes::Surface,
        "What to place it on: a parameter.ref of a surfaceRef parameter, or a surface.input here.",
    ),
    number(
        "positionX",
        PX,
        "How far right the picture goes, in px of the target.",
    ),
    number(
        "positionY",
        PX,
        "How far down the picture goes, in px of the target.",
    ),
    number(
        "pivotX",
        PX,
        "What scale and rotation leave in place, in px of the picture.",
    ),
    number(
        "pivotY",
        PX,
        "What scale and rotation leave in place, in px of the picture.",
    ),
    number(
        "scaleX",
        UNITLESS,
        "1 keeps the width; a negative one mirrors.",
    ),
    number(
        "scaleY",
        UNITLESS,
        "1 keeps the height; a negative one mirrors.",
    ),
    number("rotationDeg", DEG, "Clockwise, in degrees."),
];

const STAGGER: [Input; 4] = [
    number(
        "phase",
        FRACTION.bounded(),
        "What the entrances are spread over, usually a phase.module. All four need a known lower and upper bound.",
    ),
    number(
        "index",
        INDEX,
        "Which entrance this is, usually the index parameter of a repeat: whole, from 0 up.",
    ),
    number(
        "delay",
        FRACTION.least(0.0).bounded(),
        "How much later each entrance begins than the one before; 0 or more.",
    ),
    number(
        "span",
        FRACTION.above(0.0).bounded(),
        "How long each entrance takes; above 0.",
    ),
];

/// It follows the module when it is left out.
const PHASE: Input = Input {
    required: false,
    ..number(
        "phase",
        FRACTION,
        "Where the node is on its way, such as the output of a phase.stagger; not limited to 0..=1. Left out, \
it is the progress of the module the node is in, as phase.module gives it: compound.call and the body of a repeat \
keep the caller's clock and do not start again from 0. Use compound.timedCall for a clock of its own.",
    )
};

const WINDOW: [Input; 4] = [
    input(
        "picture",
        Takes::Picture,
        "The picture to show; a video as well.",
    ),
    number(
        "start",
        STEADY,
        "The phase from which the picture shows, itself included; not limited to 0..=1, and not after `end`. \
It takes one value for the whole module: a literal, or a parameter that is never bound to one that changes.",
    ),
    number(
        "end",
        STEADY,
        "The picture disappears as soon as the phase reaches this; not limited to 0..=1. When `phase` is a \
phase.stagger and `end` is 1, that is the moment its entrance is complete: to keep the picture on screen, `end` must \
be above the largest value the stagger can have. Without `phase`, 1 is the end of the module. It takes one value, \
as `start` does.",
    ),
    PHASE,
];

const OPACITY: [Input; 2] = [
    input(
        "picture",
        Takes::Picture,
        "The picture to fade; a video as well.",
    ),
    number(
        "amount",
        SHARE,
        "0 is transparent and 1 leaves the picture as it is. Must be proven to stay in 0..=1.",
    ),
];

const BOX: &str = "Of the box of the shape, in px of the picture itself: scaled with it when it is placed. Must be \
proven above 0, and however small it is, about a pixel stays: to hide the picture use visibility.window.";

const MASK: [Input; 8] = [
    input("picture", Takes::Picture, "The picture to cut."),
    number(
        "centerX",
        PX,
        "How far right the centre of the shape is, in px of the picture itself: scaled with it when it is placed.",
    ),
    number(
        "centerY",
        PX,
        "How far down the centre of the shape is, in px of the picture itself: scaled with it when it is placed.",
    ),
    number("width", PX.above(0.0), BOX),
    number("height", PX.above(0.0), BOX),
    number("rotationDeg", DEG, "Clockwise about the centre."),
    number(
        "feather",
        PX.least(0.0),
        "The soft edge is half as wide as this and lies half inside the shape: for one of 20 px write 40. Below 2 it \
changes nothing. 0 or more, and never more than the shorter side of the picture, which one that changes has to \
prove by an upper bound. In px of the picture itself: scaled with it when it is placed.",
    ),
    number(
        "roundness",
        SHARE,
        "How round the corners are, only for `rectangle`: 0 is square, and 1 takes the shorter side of the box \
whole. Must be proven to stay in 0..=1.",
    ),
];

const BLUR: [Input; 3] = [
    input("picture", Takes::Picture, "The picture to blur."),
    number(
        "length",
        PX.least(2.0).most(60.0),
        "The sigma of the blur, not the whole length of the streak, in px of the picture itself: scaled with it \
when it is placed. Must be proven to stay in 2..=60, so a blur cannot fade to 0.",
    ),
    number(
        "angleDeg",
        DEG.least(-90.0).most(90.0),
        "Counter-clockwise from the horizontal, in degrees; it is clockwise in a mask and in a placement. Must be \
proven to stay in -90..=90.",
    ),
];

const TEXT: [Input; 7] = [
    number("x", PX, "Left edge of the box on the surface."),
    number("y", PX, "Top edge of the box on the surface."),
    number("width", PX.above(0.0), "Must be proven above 0."),
    number("height", PX.above(0.0), "Must be proven above 0."),
    number("fontSize", PX.above(0.0), "Must be proven above 0."),
    number(
        "lineHeight",
        UNITLESS.above(0.0),
        "From one line to the next, as a multiple of `fontSize`. Must be proven above 0.",
    ),
    input("fill", Takes::Color, "The colour of all of it."),
];

const SURFACE_PICTURE: &str = "a picture on the surface `surfaceId`";
const SAME_PICTURE: &str = "a picture on the surface of `picture`";

const PHASE_SCALAR: &str = "a scalar in fraction, from 0 to 1, that changes with the sample";
const CURVE_SCALAR: &str =
    "a scalar in `unit`, from the least to the greatest key value; never a whole number by proof";
const STAGGER_SCALAR: &str =
    "a scalar in fraction, (phase - index * delay) / span; it may be below 0 or above 1";
const MUL_ADD_SCALAR: &str = "a scalar in the unit of `gain`, over the range the inputs allow";
const EACH_OUTPUT: &str =
    "one port for each output of the definition, named by its id and of its type";
const VIDEO: &str =
    "a picture of the video's own size, on no declared surface; it cannot be a definition output";

const IMAGE: &str =
    "a picture of the image's own size, on no declared surface; it cannot be a definition output";

const fn kind(name: &'static str, inputs: &'static [Input], makes: &'static str) -> Kind {
    Kind {
        name,
        version: 1,
        versioned: false,
        inputs,
        makes,
    }
}

/// A kind whose fields are read only for its `version`.
const fn at(version: u32, kind: Kind) -> Kind {
    Kind {
        version,
        versioned: true,
        ..kind
    }
}

pub(super) static KINDS: [Kind; 22] = [
    kind("literal.scalar", &[], "a scalar in `unit`"),
    kind("literal.color", &[], "a colour"),
    kind("parameter.ref", &[], "what the parameter holds"),
    kind(
        "surface.input",
        &[],
        "a reference to the surface `surfaceId`",
    ),
    kind("shape.rectangle", &RECTANGLE, SURFACE_PICTURE),
    kind("composite.ordered", &[], SURFACE_PICTURE),
    kind("compound.call", &[], EACH_OUTPUT),
    kind("scalar.mulAdd", &MUL_ADD, MUL_ADD_SCALAR),
    kind("picture.place", &PLACE, "a composition item on `target`"),
    kind(
        "compound.repeat",
        &[],
        "a list of `outputPort`, one for each index",
    ),
    kind("composite.list", &[], SURFACE_PICTURE),
    at(
        2,
        kind("compound.timedCall", &[], "the picture `outputPort`"),
    ),
    at(3, kind("source.video", &[], VIDEO)),
    at(1, kind("phase.module", &[], PHASE_SCALAR)),
    at(2, kind("scalar.curve", &[PHASE], CURVE_SCALAR)),
    at(1, kind("phase.stagger", &STAGGER, STAGGER_SCALAR)),
    at(2, kind("visibility.window", &WINDOW, SAME_PICTURE)),
    at(1, kind("picture.opacity", &OPACITY, SAME_PICTURE)),
    at(1, kind("picture.shapeMask", &MASK, SAME_PICTURE)),
    at(1, kind("effect.motionBlur", &BLUR, SAME_PICTURE)),
    at(1, kind("source.image", &[], IMAGE)),
    at(1, kind("text.basic", &TEXT, SURFACE_PICTURE)),
];

/// The registry entry of this name.
pub(super) fn find(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.name == name)
}

/// The scalar inputs of a kind and what each takes, in the order it lists
/// them.
pub(crate) fn scalar_inputs(kind: &str) -> impl Iterator<Item = (&'static str, Numbers)> {
    let inputs = find(kind).map_or(&[][..], |kind| kind.inputs);
    inputs.iter().filter_map(|input| match input.takes {
        Takes::Scalar(numbers) => Some((input.name, numbers)),
        _ => None,
    })
}

/// Every name in the registry, for a message.
pub(super) fn names() -> String {
    let names: Vec<&str> = KINDS.iter().map(|kind| kind.name).collect();
    names.join(", ")
}
