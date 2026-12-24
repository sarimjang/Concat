// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Strict creation-module definitions, registry, private immutable drafts
//! and exact publication (M1 `creation-module-kernel`).
//!
//! A module definition is *not* a Project document: it is decoded by the
//! strict decoder in this module only, never by the tolerant Project
//! reader, so a bad graph is refused whole instead of being tidied into a
//! different work. Structural validity and publication say nothing about
//! rendering: every registry node here is authorable, none is executable.
//! Evaluation, preview and Project instances stay unavailable in M1.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::visual_runtime::{
    Clock, CurveKey, CurvePoint, Envelope2, InputSource, Known, LeafTiming, Time128, WireInterval,
    WireTime, check_curve_keys, check_mask, read_envelope, stagger_range,
};

mod decode;
mod kinds;
mod pictures;
mod rights;
mod schema;
mod scope;

pub use decode::read_descriptor;
use decode::{member, typed};
use kinds::{Kind, Takes};
pub(crate) use kinds::{Numbers, scalar_inputs};
pub use pictures::{ImageColor, MaskOutline, PictureMask, SourceImage, TextAlign, TextBasic};
pub use schema::node_schema;
pub(crate) use scope::{Scope, Values, default_values, path_identity};

/// The only definition schema version this build reads.
pub const SCHEMA_VERSION: u32 = 1;
/// Finite, configured limits for one kernel. Every bound is data, never a
/// promise about performance on a particular machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    /// Largest legal composition-surface side, in logical px.
    pub max_surface_dimension: u32,
    /// Most nodes in one definition.
    pub max_nodes: usize,
    /// Most declared parameters in one definition.
    pub max_parameters: usize,
    /// Most declared surfaces in one definition.
    pub max_surfaces: usize,
    /// Most ordered outputs in one definition.
    pub max_outputs: usize,
    /// Most resource descriptors in one definition.
    pub max_resources: usize,
    /// Deepest compound-call nesting (a direct call is depth 1).
    pub max_depth: usize,
    /// Most definition occurrences after expansion; shared definitions
    /// count once per occurrence, not once per unique digest.
    pub max_expanded_occurrences: usize,
    /// Most unique definitions in one pinned closure.
    pub max_closure_definitions: usize,
    /// Largest canonical definition, in bytes.
    pub max_definition_bytes: usize,
    /// Largest standalone package, in bytes.
    pub max_package_bytes: usize,
    /// Largest single resource blob, in bytes.
    pub max_resource_bytes: usize,
    /// Largest total frozen resource bytes in one store, in bytes.
    pub max_total_resource_bytes: usize,
    /// Most retained immutable snapshots.
    pub max_snapshots: usize,
    /// Most published records; a full store refuses new identities.
    pub max_published: usize,
    /// Most retained operation outcomes in one epoch.
    pub max_operations: usize,
    /// Most prepared (staged but uncommitted) publications.
    pub max_staging: usize,
    /// Logical ticks a draft or prepared staging lives before expiry.
    pub ttl_ticks: u64,
    /// Most clock records in one `playbackMap`.
    pub max_clock_records: usize,
    /// Most points in one speed curve.
    pub max_curve_points: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_surface_dimension: 4096,
            max_nodes: 256,
            max_parameters: 64,
            max_surfaces: 64,
            max_outputs: 64,
            max_resources: 64,
            max_depth: 16,
            max_expanded_occurrences: 512,
            max_closure_definitions: 128,
            max_definition_bytes: 1024 * 1024,
            max_package_bytes: 4 * 1024 * 1024,
            max_resource_bytes: 8 * 1024 * 1024,
            max_total_resource_bytes: 16 * 1024 * 1024,
            max_snapshots: 128,
            max_published: 128,
            max_operations: 512,
            max_staging: 32,
            ttl_ticks: 100,
            max_clock_records: 64,
            max_curve_points: 256,
        }
    }
}

impl Limits {
    /// The value of the limit a [`ModuleError::ResourceLimit`] names.
    pub fn named(&self, name: &str) -> Option<usize> {
        Some(match name {
            "nodes" => self.max_nodes,
            "parameters" => self.max_parameters,
            "surfaces" => self.max_surfaces,
            "outputs" => self.max_outputs,
            "resources" => self.max_resources,
            "depth" => self.max_depth,
            "expandedOccurrences" => self.max_expanded_occurrences,
            "closureDefinitions" => self.max_closure_definitions,
            "definitionBytes" => self.max_definition_bytes,
            "packageBytes" => self.max_package_bytes,
            "resourceBytes" => self.max_resource_bytes,
            "totalResourceBytes" => self.max_total_resource_bytes,
            "snapshots" => self.max_snapshots,
            "published" => self.max_published,
            "operations" => self.max_operations,
            "staging" => self.max_staging,
            "editBatch" => self.max_edits(),
            "clockRecords" => self.max_clock_records,
            "curvePoints" => self.max_curve_points,
            _ => return None,
        })
    }

    /// Most operations in one edit batch.
    fn max_edits(&self) -> usize {
        self.max_nodes + self.max_outputs + 64
    }
}

/// Why a graph, package or publication was refused. `code` returns the
/// stable diagnostic family name; messages carry the detail.
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleError {
    /// The text is not one strict definition under the supported versions.
    InvalidDefinition(String),
    /// A JSON object repeated a key; the whole input is refused.
    DuplicateKey(String),
    /// A value is outside its declared domain (range, unit, integrality).
    InvalidValue(String),
    /// A numeric field is NaN or infinite.
    NonFinite(String),
    /// A node kind is not in the version-1 registry.
    UnknownNodeKind(String),
    /// The schema or registry version is not supported.
    UnsupportedVersion(String),
    /// A binding's type (unit, space or surface identity) does not fit.
    TypeMismatch(String),
    /// A binding names a node, port, parameter or output that is not there.
    Dangling(String),
    /// A dependency cycle; distinct from a depth or expansion limit.
    Cycle(String),
    /// A configured finite limit was exceeded.
    ResourceLimit(&'static str),
    /// A pinned definition digest is not in the closure.
    MissingDependency(String),
    /// Bytes or a digest do not match the pinned identity.
    AssetMismatch(String),
    /// The caller may not do this to this snapshot or definition.
    ScopeViolation,
    /// The caller may not call these published definitions, or not for this
    /// audience. It says which, and what to do about it.
    DependencyRefused(String),
    /// The digest is unknown or not readable by this caller; the two are
    /// deliberately indistinguishable.
    NotReadable,
    /// The same scoped label already names a different digest.
    LabelConflict,
    /// This operation id already recorded a different intent.
    OperationCollision,
    /// The operation was cancelled or its task revoked.
    Cancelled,
    /// The handle belongs to an older epoch.
    SessionChanged,
    /// The graph is empty, so there is nothing to publish.
    EmptyGraph,
    /// Validation evidence does not match the current graph/closure.
    EvidenceMismatch,
    /// A recoverable store failure happened before the commit record.
    StoreFault,
    /// The capability exists only in a later milestone, or no longer.
    UnsupportedCapability(String),
}

impl ModuleError {
    fn version(version: impl std::fmt::Display) -> Self {
        ModuleError::UnsupportedVersion(format!("unsupported version {version}"))
    }

    /// The stable diagnostic family for this refusal.
    pub fn code(&self) -> &'static str {
        match self {
            ModuleError::InvalidDefinition(_) => "invalidDefinition",
            ModuleError::DuplicateKey(_) => "duplicateKey",
            ModuleError::InvalidValue(_) => "invalidValue",
            ModuleError::NonFinite(_) => "nonFinite",
            ModuleError::UnknownNodeKind(_) => "unknownNodeKind",
            ModuleError::UnsupportedVersion(_) => "unsupportedVersion",
            ModuleError::TypeMismatch(_) => "typeMismatch",
            ModuleError::Dangling(_) => "danglingBinding",
            ModuleError::Cycle(_) => "cycle",
            ModuleError::ResourceLimit(_) => "resourceLimit",
            ModuleError::MissingDependency(_) => "missingDependency",
            ModuleError::AssetMismatch(_) => "assetMismatch",
            ModuleError::ScopeViolation | ModuleError::DependencyRefused(_) => "scopeViolation",
            ModuleError::NotReadable => "notReadable",
            ModuleError::LabelConflict => "labelConflict",
            ModuleError::OperationCollision => "operationCollision",
            ModuleError::Cancelled => "cancelled",
            ModuleError::SessionChanged => "sessionChanged",
            ModuleError::EmptyGraph => "emptyGraph",
            ModuleError::EvidenceMismatch => "evidenceMismatch",
            ModuleError::StoreFault => "storeFault",
            ModuleError::UnsupportedCapability(_) => "unsupportedCapability",
        }
    }

    /// Whether it is the workspace that is full, and not one definition that
    /// is too large.
    pub fn is_capacity(&self) -> bool {
        let shared = [
            "snapshots",
            "staging",
            "published",
            "operations",
            "totalResourceBytes",
        ];
        matches!(self, ModuleError::ResourceLimit(what) if shared.contains(what))
    }

    /// The same refusal led by where it was found. Payloads that are a
    /// digest or a limit name stay bare.
    pub(crate) fn at(self, place: &str) -> Self {
        let led = |message: String| format!("{place}: {message}");
        match self {
            ModuleError::InvalidDefinition(m) => ModuleError::InvalidDefinition(led(m)),
            ModuleError::UnsupportedVersion(m) => ModuleError::UnsupportedVersion(led(m)),
            ModuleError::UnsupportedCapability(m) => ModuleError::UnsupportedCapability(led(m)),
            ModuleError::InvalidValue(m) => ModuleError::InvalidValue(led(m)),
            ModuleError::NonFinite(m) => ModuleError::NonFinite(led(m)),
            ModuleError::TypeMismatch(m) => ModuleError::TypeMismatch(led(m)),
            ModuleError::Dangling(m) => ModuleError::Dangling(led(m)),
            ModuleError::Cycle(m) => ModuleError::Cycle(led(m)),
            ModuleError::UnknownNodeKind(m) => ModuleError::UnknownNodeKind(led(m)),
            other => other,
        }
    }
}

impl std::fmt::Display for ModuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModuleError::InvalidDefinition(m)
            | ModuleError::DuplicateKey(m)
            | ModuleError::InvalidValue(m)
            | ModuleError::NonFinite(m)
            | ModuleError::UnknownNodeKind(m)
            | ModuleError::UnsupportedVersion(m)
            | ModuleError::TypeMismatch(m)
            | ModuleError::Dangling(m)
            | ModuleError::Cycle(m)
            | ModuleError::MissingDependency(m)
            | ModuleError::DependencyRefused(m)
            | ModuleError::AssetMismatch(m) => f.write_str(&shorten(m, MAX_MESSAGE)),
            ModuleError::ResourceLimit(what) => write!(f, "resource limit exceeded: {what}"),
            ModuleError::ScopeViolation => f.write_str("scope violation"),
            ModuleError::NotReadable => f.write_str("not readable"),
            ModuleError::LabelConflict => f.write_str("label conflict"),
            ModuleError::OperationCollision => f.write_str("operation collision"),
            ModuleError::Cancelled => f.write_str("cancelled"),
            ModuleError::SessionChanged => f.write_str("session changed"),
            ModuleError::EmptyGraph => f.write_str("empty graph"),
            ModuleError::EvidenceMismatch => f.write_str("validation evidence mismatch"),
            ModuleError::StoreFault => f.write_str("recoverable store failure before commit"),
            ModuleError::UnsupportedCapability(what) => {
                write!(f, "unsupported capability: {}", shorten(what, MAX_MESSAGE))
            }
        }
    }
}

impl std::error::Error for ModuleError {}

/// A physical unit. Units never convert implicitly.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    /// A pure number.
    Unitless,
    /// Logical pixels.
    Px,
    /// A fraction of a whole. Of a module's time it is a share of its
    /// length, not seconds.
    Fraction,
    /// Degrees.
    Deg,
}

impl Unit {
    /// The name it has in JSON.
    fn name(self) -> &'static str {
        match self {
            Unit::Unitless => "unitless",
            Unit::Px => "px",
            Unit::Fraction => "fraction",
            Unit::Deg => "deg",
        }
    }
}

/// The declared type and constraint domain of one parameter.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub enum ParameterType {
    /// A scalar with a unit, optional integrality and range.
    #[serde(rename = "scalar", rename_all = "camelCase")]
    Scalar {
        /// The unit every value must carry.
        unit: Unit,
        /// Whether only integral values are legal.
        integer_only: bool,
        /// Inclusive lower bound, if any.
        min: Option<f64>,
        /// Inclusive upper bound, if any.
        max: Option<f64>,
    },
    /// An RGBA colour, each component in `0..=1`.
    #[serde(rename = "color", rename_all = "camelCase")]
    Color {},
    /// A composition-surface side: positive integral px within bounds.
    /// This is never inferred from `Scalar(px)` alone.
    #[serde(rename = "surfaceDimension", rename_all = "camelCase")]
    SurfaceDimension {
        /// Inclusive lower bound, at least 1.
        min: f64,
        /// Inclusive upper bound, at most the profile maximum.
        max: f64,
    },
    /// A surface of the calling definition, bound only by
    /// `compound.repeat` and usable only as a `picture.place` target.
    #[serde(rename = "surfaceRef", rename_all = "camelCase")]
    SurfaceRef {},
}

/// One literal parameter default.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub enum ParamValue {
    /// A scalar literal.
    #[serde(rename = "scalar", rename_all = "camelCase")]
    Scalar {
        /// The finite value.
        value: f64,
        /// The unit, which must equal the declared unit.
        unit: Unit,
    },
    /// An RGBA literal.
    #[serde(rename = "color", rename_all = "camelCase")]
    Color {
        /// Red, green, blue, alpha; each in `0..=1`.
        #[cfg_attr(feature = "schema", schemars(inner(range(min = 0.0, max = 1.0))))]
        rgba: [f64; 4],
    },
    /// No default: the caller must bind it. For `surfaceRef` only.
    #[serde(rename = "unbound", rename_all = "camelCase")]
    Unbound {},
}

/// One declared parameter with its explicit default.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Parameter {
    /// Its identity: not empty, with no white space at either end and no
    /// control character, and of no other parameter of the definition.
    pub id: String,
    /// Declared type and constraint domain.
    pub ty: ParameterType,
    /// The default every binding may override.
    pub default: ParamValue,
}

/// Where a surface side comes from.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub enum DimSource {
    /// A literal logical-pixel count.
    #[serde(rename = "literal", rename_all = "camelCase")]
    Literal {
        /// The finite side length.
        value: f64,
    },
    /// A declared parameter, substituted per call.
    #[serde(rename = "parameter", rename_all = "camelCase")]
    Parameter {
        /// The parameter identity. No call may bind it to a value that
        /// changes with the sample.
        parameter_id: String,
    },
}

/// One composition-surface declaration.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SurfaceDecl {
    /// Its identity: not empty, with no white space at either end and no
    /// control character, and of no other surface of the definition.
    pub id: String,
    /// Intrinsic width source.
    pub width: DimSource,
    /// Intrinsic height source.
    pub height: DimSource,
}

/// How one input port gets its value. `NodeOutput` is an edge; equality of
/// the endpoint types (unit, space, qualified surface) is the validator's
/// job, never a name match.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub enum Binding {
    /// A scalar literal.
    #[serde(rename = "literalScalar", rename_all = "camelCase")]
    LiteralScalar {
        /// The finite value.
        value: f64,
        /// The unit.
        unit: Unit,
    },
    /// A colour literal.
    #[serde(rename = "literalColor", rename_all = "camelCase")]
    LiteralColor {
        /// Red, green, blue, alpha; each in `0..=1`.
        #[cfg_attr(feature = "schema", schemars(inner(range(min = 0.0, max = 1.0))))]
        rgba: [f64; 4],
    },
    /// Another node's output port.
    #[serde(rename = "nodeOutput", rename_all = "camelCase")]
    NodeOutput {
        /// The source node identity.
        node: String,
        /// The source output port.
        port: String,
    },
    /// A declared parameter.
    #[serde(rename = "parameterRef", rename_all = "camelCase")]
    ParameterRef {
        /// The parameter identity.
        parameter_id: String,
    },
}

/// An explicit placement: a child picture reaches a target surface only
/// through this, never by automatic fitting.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Placement {
    /// X position in target logical px.
    pub position_x: f64,
    /// Y position in target logical px.
    pub position_y: f64,
    /// Pivot x in child logical px.
    pub pivot_x: f64,
    /// Pivot y in child logical px.
    pub pivot_y: f64,
    /// Unitless scale applied after the pivot.
    pub scale: f64,
    /// Rotation in degrees, y-down clockwise.
    pub rotation_deg: f64,
}

/// One ordered child of a composite.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CompositeItem {
    /// The child picture binding.
    pub picture: Binding,
    /// Its explicit target placement, in fixed numbers: for one that changes
    /// see `picture.place`.
    pub placement: Placement,
}

/// The most bytes a message repeats of one id or one piece of input.
const MAX_QUOTE: usize = 128;
/// The most bytes of a message, with room left for its code in front. Only
/// a path deeper than the default limits allow comes near it.
const MAX_MESSAGE: usize = 4096 - 96;

/// `text` without its middle, if it is longer than `most`.
fn shorten(text: &str, most: usize) -> Cow<'_, str> {
    if text.len() <= most {
        return text.into();
    }
    let kept = (most - 3) / 2;
    let head = text.floor_char_boundary(kept);
    let tail = text.ceil_char_boundary(text.len() - kept);
    format!("{}...{}", &text[..head], &text[tail..]).into()
}

/// An id or a piece of input, as every message has to repeat one: it may be
/// of any length.
pub(crate) fn brief(text: &str) -> Cow<'_, str> {
    shorten(text, MAX_QUOTE)
}

/// `compound.timedCall`: one picture of a pinned definition, played on a
/// clock of its own.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TimedCall {
    /// Node identity; part of the stable call path.
    pub id: String,
    /// Registry version, must be 2.
    pub version: u32,
    /// The pinned definition digest, hex-encoded SHA-256.
    pub definition_digest: String,
    /// The definition output shown; it must be a picture.
    pub output_port: String,
    /// Where it starts in the caller's content time, in seconds. It may be
    /// negative or outside what the caller plays; what falls outside is not
    /// seen.
    pub caller_start: WireTime,
    /// The clock, as content-addressed records. Nobody has to hash them:
    /// write any 64 lower-case hex digits as the key of a record and the same
    /// in the `rootRef` or `priorRef` that names it, and the refusal gives
    /// the digest to put in both places. It gives one at a time, the
    /// innermost record first.
    #[serde(deserialize_with = "read_envelope")]
    pub playback_map: Envelope2,
    /// Typed bindings keyed by child parameter identity. A parameter that
    /// is a surface side, a `count`, or the `start` or `end` of a window
    /// anywhere below takes no value that changes with the sample.
    pub bindings: BTreeMap<String, Binding>,
}

/// How the colour tags of a video are read.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorInterpretation {
    /// Every tag must be there, and be BT.709.
    Metadata,
    /// Missing tags are BT.709 limited; any other tag is refused.
    Bt709Limited,
}

/// `source.video`: a stream of a video resource at its native size, played
/// on a clock of its own.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SourceVideo {
    /// Node identity.
    pub id: String,
    /// Registry version, must be 3.
    pub version: u32,
    /// The blob resource of this definition it reads.
    pub resource_id: String,
    /// The stream, counted over all streams of the container.
    pub stream_index: u32,
    /// The source time it plays.
    pub source_span: WireInterval,
    /// Where it starts in the definition's content time, in seconds; not
    /// below 0.
    pub module_start: WireTime,
    /// How it plays that span.
    pub leaf_timing: LeafTiming,
    /// How its colour tags are read.
    pub color_interpretation: ColorInterpretation,
}

/// One registry node. Ids are unique inside a definition; a node of a
/// version not in the registry is refused whole.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(rename = "Node"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    remote = "Self",
    tag = "kind",
    deny_unknown_fields,
    rename_all = "camelCase"
)]
pub enum Node {
    /// A scalar literal.
    #[serde(rename = "literal.scalar", rename_all = "camelCase")]
    LiteralScalar {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The finite value.
        value: f64,
        /// The unit.
        unit: Unit,
    },
    /// A colour literal.
    #[serde(rename = "literal.color", rename_all = "camelCase")]
    LiteralColor {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Red, green, blue, alpha; each in `0..=1`.
        #[cfg_attr(feature = "schema", schemars(inner(range(min = 0.0, max = 1.0))))]
        rgba: [f64; 4],
    },
    /// A reference to a declared parameter.
    #[serde(rename = "parameter.ref", rename_all = "camelCase")]
    ParameterRef {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The parameter identity.
        parameter_id: String,
    },
    /// Names one declared composition surface.
    #[serde(rename = "surface.input", rename_all = "camelCase")]
    SurfaceInput {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The surface identity.
        surface_id: String,
    },
    /// An axis-aligned rectangle picture on one surface. Every number may
    /// change with the sample, so it moves by its own `x` and `y`, and may be
    /// partly or wholly off the surface. Put an edge that two shapes share on
    /// a whole px: anywhere else what is below shows through the seam.
    #[serde(rename = "shape.rectangle", rename_all = "camelCase")]
    ShapeRectangle {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The surface it pictures.
        surface_id: String,
        /// Inputs `surface`, `x`, `y`, `width`, `height`, `fill`.
        inputs: BTreeMap<String, Binding>,
    },
    /// An ordered composite into one target surface.
    #[serde(rename = "composite.ordered", rename_all = "camelCase")]
    CompositeOrdered {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The target surface.
        surface_id: String,
        /// The target surface binding.
        surface: Binding,
        /// Ordered items, from the bottom up; at least one.
        #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
        items: Vec<CompositeItem>,
    },
    /// A pinned compound definition call.
    #[serde(rename = "compound.call", rename_all = "camelCase")]
    CompoundCall {
        /// Node identity; part of the stable call path.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The pinned definition digest, hex-encoded SHA-256.
        definition_digest: String,
        /// Typed bindings keyed by child parameter identity. To bind the
        /// output of a node, call by `compound.repeat` or
        /// `compound.timedCall` instead.
        bindings: BTreeMap<String, Binding>,
    },
    /// `x * gain + offset`, in the unit `gain` and `offset` share.
    #[serde(rename = "scalar.mulAdd", rename_all = "camelCase")]
    ScalarMulAdd {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Inputs `x`, `gain`, `offset`.
        inputs: BTreeMap<String, Binding>,
    },
    /// A picture placed on a target surface, as one item of a list. Only a
    /// `compound.repeat` makes the list a `composite.list` takes: to let the
    /// position of a single element change with time, put it in a definition
    /// that outputs the composition item, and repeat that with a `count` of 1.
    /// A `shape.rectangle` or a `text.basic` needs none of this: it moves by
    /// its own `x` and `y`. The picture is drawn at the size of its own
    /// surface, so a scale above 1 makes it soft: for a large one make that
    /// surface large. So does, a little, a place between whole px. Put an edge
    /// that two pictures share on a whole px: anywhere else what is below
    /// shows through the seam.
    #[serde(rename = "picture.place", rename_all = "camelCase")]
    PicturePlace {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Inputs `picture`, `target`, `positionX`, `positionY`, `pivotX`,
        /// `pivotY`, `scaleX`, `scaleY`, `rotationDeg`.
        inputs: BTreeMap<String, Binding>,
    },
    /// One output of a pinned definition, called once per index. Numbers can
    /// follow from the index; a colour cannot, as no node makes one of numbers.
    /// For a colour by index lay pictures of fixed colours over each other,
    /// each in a `visibility.window` with a `phase` that follows from it.
    #[serde(rename = "compound.repeat", rename_all = "camelCase")]
    CompoundRepeat {
        /// Node identity; followed by the index in each call path.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// How many calls: a unitless integer from 0 up, as a literal or as
        /// a parameter with both bounds that is never bound to a value that
        /// changes with the sample.
        count: Binding,
        /// The pinned definition digest, hex-encoded SHA-256.
        definition_digest: String,
        /// The definition output collected into the list.
        output_port: String,
        /// The definition parameter that receives the index.
        index_parameter_id: String,
        /// Typed bindings keyed by child parameter identity. They bind
        /// every surfaceRef parameter, each to a surface.input here. A
        /// parameter that is a surface side, a `count`, or the `start` or
        /// `end` of a window anywhere below takes no value that changes with
        /// the sample.
        bindings: BTreeMap<String, Binding>,
    },
    /// A list of placed pictures composited in list order.
    #[serde(rename = "composite.list", rename_all = "camelCase")]
    CompositeList {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// The target surface.
        surface_id: String,
        /// The target surface binding.
        surface: Binding,
        /// The list of items placed on that surface: the output of a
        /// `compound.repeat` whose definition ends in a `picture.place`.
        items: Binding,
    },
    /// One picture of a pinned definition, on a clock of its own. It is
    /// transparent before `callerStart`, and again once its duration is over.
    /// It is on the surface the definition has `outputPort` on, and may be an
    /// output here as it is: the type then names that surface, which this
    /// definition need not declare.
    #[serde(rename = "compound.timedCall")]
    CompoundTimedCall(TimedCall),
    /// A stream of a video resource, on a clock of its own.
    #[serde(rename = "source.video")]
    SourceVideo(SourceVideo),
    /// How far the module is through its content: 0 at the start of the
    /// `contentSpan`, whichever second that is, and below 1 at its last
    /// sample. `compound.call` and the body of a repeat keep the caller's
    /// clock and do not start again from 0; for a clock of its own a
    /// definition has to be called by `compound.timedCall`.
    #[serde(rename = "phase.module", rename_all = "camelCase")]
    PhaseModule {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
    },
    /// A value that moves from key to key as its phase does, and holds the
    /// first and the last one outside them.
    #[serde(rename = "scalar.curve", rename_all = "camelCase")]
    ScalarCurve {
        /// Node identity.
        id: String,
        /// Registry version, must be 2.
        version: u32,
        /// The unit of every key value and of the output.
        unit: Unit,
        /// 1 to 256 keys, in order of `at`.
        #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
        keys: Vec<CurveKey>,
        /// Input `phase`; write `{}` to follow the module.
        inputs: BTreeMap<String, Binding>,
    },
    /// The phase of one of several entrances, each `delay` after the one
    /// before: 0 where it begins and 1 where it is complete. It hides
    /// nothing before or after that, and does not change when a video plays.
    #[serde(rename = "phase.stagger", rename_all = "camelCase")]
    PhaseStagger {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Inputs `phase`, `index`, `delay`, `span`.
        inputs: BTreeMap<String, Binding>,
    },
    /// A picture while its phase is in `start..end`, and nothing outside.
    #[serde(rename = "visibility.window", rename_all = "camelCase")]
    VisibilityWindow {
        /// Node identity.
        id: String,
        /// Registry version, must be 2.
        version: u32,
        /// Inputs `picture`, `start`, `end` and, if it does not follow the
        /// module, `phase`.
        inputs: BTreeMap<String, Binding>,
    },
    /// A picture with its opacity multiplied by `amount`.
    #[serde(rename = "picture.opacity", rename_all = "camelCase")]
    PictureOpacity {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Inputs `picture`, `amount`.
        inputs: BTreeMap<String, Binding>,
    },
    /// The part of a picture inside a shape, or outside it. All of it is
    /// measured on the picture's own surface, before any placement.
    #[serde(rename = "picture.shapeMask")]
    PictureShapeMask(PictureMask),
    /// A streak along a line, as if the camera had panned. Beyond its edges
    /// the picture goes on as its outermost pixels, and the result is cut to
    /// the same surface.
    #[serde(rename = "effect.motionBlur", rename_all = "camelCase")]
    MotionBlur {
        /// Node identity.
        id: String,
        /// Registry version, must be 1.
        version: u32,
        /// Inputs `picture`, `length`, `angleDeg`.
        inputs: BTreeMap<String, Binding>,
    },
    /// A still image resource at its native size.
    #[serde(rename = "source.image")]
    SourceImage(SourceImage),
    /// A block of text in a box, its lines from the top down.
    #[serde(rename = "text.basic")]
    TextBasic(TextBasic),
    /// A node of a kind or version this build does not read, of which it
    /// knows no more than this. No definition that holds one is accepted.
    #[serde(skip)]
    Unread {
        /// Node identity.
        id: String,
        /// Its version, or 0 when it gives none.
        version: u32,
        /// Its kind.
        kind: String,
    },
}

/// How a node calls a pinned definition. Closure, cycles, limits, rights,
/// packaging and resolution all read calls through this one view, so a new
/// calling kind cannot be missed by one of them.
#[derive(Clone, Copy)]
pub(crate) struct DefinitionCall<'a> {
    digest: &'a str,
    pub(crate) bindings: &'a BTreeMap<String, Binding>,
    /// The count and index parameter; `None` calls exactly once.
    pub(crate) repeat: Option<(&'a Binding, &'a str)>,
    /// Whether a scalar or colour parameter also takes a node output.
    takes_node_outputs: bool,
}

impl DefinitionCall<'_> {
    /// The most calls this can make, from the declared domain of its count.
    fn max_count(
        &self,
        def: &Definition,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<usize, ModuleError> {
        let Some((count, _)) = self.repeat else {
            return Ok(1);
        };
        let found = match count {
            Binding::LiteralScalar { value, unit } => literal_type(*value, *unit),
            Binding::ParameterRef { parameter_id } => {
                let param = def.parameter(parameter_id).ok_or_else(|| {
                    ModuleError::Dangling(format!(
                        "input count: unknown parameter {}",
                        brief(parameter_id)
                    ))
                })?;
                Validator::param_type(param)
            }
            Binding::NodeOutput { node, port } if changes(def, resolver, node, port) => {
                return Err(ModuleError::UnsupportedCapability(format!(
                    "input count takes one value for the whole module, and node {node} port {port} changes with the sample",
                    node = brief(node),
                    port = brief(port)
                )));
            }
            _ => {
                return Err(ModuleError::TypeMismatch(
                    "input count must be a literal or parameter reference".to_owned(),
                ));
            }
        };
        let RelType::Scalar {
            unit: Unit::Unitless,
            integer_only,
            guarantee,
            ..
        } = found
        else {
            return Err(ModuleError::TypeMismatch(format!(
                "input count expects a unitless integer, got {found}"
            )));
        };
        match (guarantee.lower, guarantee.upper) {
            // The cast saturates, which every expansion limit refuses.
            (Some(least), Some(most)) if integer_only && least >= 0.0 => Ok(most as usize),
            _ => Err(ModuleError::InvalidValue(format!(
                "input count needs an integer domain from 0 up, got {found}"
            ))),
        }
    }
}

/// Whether an output is another value at each sample. This only says why it
/// is no count, before anything else of the definition has been checked, so
/// what cannot be followed counts as steady.
fn changes(
    def: &Definition,
    resolver: &BTreeMap<String, Definition>,
    node: &str,
    port: &str,
) -> bool {
    let mut met = BTreeSet::new();
    let mut open = vec![(def, node, port)];
    while let Some((def, id, port)) = open.pop() {
        if !met.insert((std::ptr::from_ref(def), id, port)) {
            continue;
        }
        match def.node(id) {
            Some(Node::PhaseModule { .. }) => return true,
            Some(Node::ScalarCurve { inputs, .. }) if !inputs.contains_key("phase") => return true,
            Some(
                node @ (Node::ScalarCurve { .. }
                | Node::PhaseStagger { .. }
                | Node::ScalarMulAdd { .. }),
            ) => open.extend(
                node.edges()
                    .into_iter()
                    .map(|(node, port)| (def, node, port)),
            ),
            Some(Node::CompoundCall {
                definition_digest, ..
            }) => {
                if let Some(child) = resolver.get(definition_digest)
                    && let Some(output) = child.outputs.iter().find(|output| output.id == port)
                {
                    open.push((child, &output.node, &output.port));
                }
            }
            _ => {}
        }
    }
    false
}

impl Node {
    /// The node's stable identity.
    pub fn id(&self) -> &str {
        match self {
            Node::LiteralScalar { id, .. }
            | Node::LiteralColor { id, .. }
            | Node::ParameterRef { id, .. }
            | Node::SurfaceInput { id, .. }
            | Node::ShapeRectangle { id, .. }
            | Node::CompositeOrdered { id, .. }
            | Node::CompoundCall { id, .. }
            | Node::ScalarMulAdd { id, .. }
            | Node::PicturePlace { id, .. }
            | Node::CompoundRepeat { id, .. }
            | Node::CompositeList { id, .. }
            | Node::PhaseModule { id, .. }
            | Node::ScalarCurve { id, .. }
            | Node::PhaseStagger { id, .. }
            | Node::VisibilityWindow { id, .. }
            | Node::PictureOpacity { id, .. }
            | Node::MotionBlur { id, .. }
            | Node::Unread { id, .. }
            | Node::CompoundTimedCall(TimedCall { id, .. })
            | Node::SourceVideo(SourceVideo { id, .. })
            | Node::PictureShapeMask(PictureMask { id, .. })
            | Node::SourceImage(SourceImage { id, .. })
            | Node::TextBasic(TextBasic { id, .. }) => id,
        }
    }

    /// The node's registry version.
    pub fn version(&self) -> u32 {
        match self {
            Node::LiteralScalar { version, .. }
            | Node::LiteralColor { version, .. }
            | Node::ParameterRef { version, .. }
            | Node::SurfaceInput { version, .. }
            | Node::ShapeRectangle { version, .. }
            | Node::CompositeOrdered { version, .. }
            | Node::CompoundCall { version, .. }
            | Node::ScalarMulAdd { version, .. }
            | Node::PicturePlace { version, .. }
            | Node::CompoundRepeat { version, .. }
            | Node::CompositeList { version, .. }
            | Node::PhaseModule { version, .. }
            | Node::ScalarCurve { version, .. }
            | Node::PhaseStagger { version, .. }
            | Node::VisibilityWindow { version, .. }
            | Node::PictureOpacity { version, .. }
            | Node::MotionBlur { version, .. }
            | Node::Unread { version, .. }
            | Node::CompoundTimedCall(TimedCall { version, .. })
            | Node::SourceVideo(SourceVideo { version, .. })
            | Node::PictureShapeMask(PictureMask { version, .. })
            | Node::SourceImage(SourceImage { version, .. })
            | Node::TextBasic(TextBasic { version, .. }) => *version,
        }
    }

    /// Refuse a kind or version this build does not read, one that was
    /// replaced apart from one that never was. A `playbackMap` has a version
    /// too.
    fn check_version(&self) -> Result<(), ModuleError> {
        let (name, version) = (self.kind_name(), self.version());
        let refused = match (kinds::find(name), name, version) {
            (Some(kind), ..) if kind.version == version => {
                let Node::CompoundTimedCall(call) = self else {
                    return Ok(());
                };
                match call.playback_map.check_version() {
                    Ok(()) => return Ok(()),
                    Err(refused) => refused,
                }
            }
            (Some(kind), "compound.timedCall" | "scalar.curve" | "visibility.window", 1)
            | (Some(kind), "source.video", 1 | 2) => ModuleError::UnsupportedCapability(format!(
                "{name}@{version} was replaced by {name}@{}",
                kind.version
            )),
            (Some(kind), ..) => ModuleError::UnsupportedVersion(format!(
                "unsupported version {version}, {name} is at {}",
                kind.version
            )),
            (None, "phase.root", _) => ModuleError::UnsupportedCapability(
                "phase.root was replaced: leave `phase` out, or bind it to a phase.module"
                    .to_owned(),
            ),
            (None, ..) => unknown_kind(name),
        };
        Err(refused.at(&at_node(self.id())))
    }

    /// The registry entry of its kind.
    fn kind(&self) -> Option<&'static Kind> {
        kinds::find(self.kind_name())
    }

    /// The registry kind name.
    pub fn kind_name(&self) -> &str {
        match self {
            Node::LiteralScalar { .. } => "literal.scalar",
            Node::LiteralColor { .. } => "literal.color",
            Node::ParameterRef { .. } => "parameter.ref",
            Node::SurfaceInput { .. } => "surface.input",
            Node::ShapeRectangle { .. } => "shape.rectangle",
            Node::CompositeOrdered { .. } => "composite.ordered",
            Node::CompoundCall { .. } => "compound.call",
            Node::ScalarMulAdd { .. } => "scalar.mulAdd",
            Node::PicturePlace { .. } => "picture.place",
            Node::CompoundRepeat { .. } => "compound.repeat",
            Node::CompositeList { .. } => "composite.list",
            Node::CompoundTimedCall(_) => "compound.timedCall",
            Node::SourceVideo(_) => "source.video",
            Node::PhaseModule { .. } => "phase.module",
            Node::ScalarCurve { .. } => "scalar.curve",
            Node::PhaseStagger { .. } => "phase.stagger",
            Node::VisibilityWindow { .. } => "visibility.window",
            Node::PictureOpacity { .. } => "picture.opacity",
            Node::PictureShapeMask(_) => "picture.shapeMask",
            Node::MotionBlur { .. } => "effect.motionBlur",
            Node::SourceImage(_) => "source.image",
            Node::TextBasic(_) => "text.basic",
            Node::Unread { kind, .. } => kind,
        }
    }

    /// The definition this node calls, if it is a calling kind.
    pub(crate) fn definition_call(&self) -> Option<DefinitionCall<'_>> {
        match self {
            Node::CompoundCall {
                definition_digest,
                bindings,
                ..
            } => Some(DefinitionCall {
                digest: definition_digest,
                bindings,
                repeat: None,
                takes_node_outputs: false,
            }),
            Node::CompoundTimedCall(call) => Some(DefinitionCall {
                digest: &call.definition_digest,
                bindings: &call.bindings,
                repeat: None,
                takes_node_outputs: true,
            }),
            Node::CompoundRepeat {
                definition_digest,
                bindings,
                count,
                index_parameter_id,
                ..
            } => Some(DefinitionCall {
                digest: definition_digest,
                bindings,
                repeat: Some((count, index_parameter_id)),
                takes_node_outputs: true,
            }),
            // Spelled out, so a new kind has to say whether it calls.
            Node::LiteralScalar { .. }
            | Node::LiteralColor { .. }
            | Node::ParameterRef { .. }
            | Node::SurfaceInput { .. }
            | Node::ShapeRectangle { .. }
            | Node::CompositeOrdered { .. }
            | Node::ScalarMulAdd { .. }
            | Node::PicturePlace { .. }
            | Node::CompositeList { .. }
            | Node::SourceVideo(_)
            | Node::PhaseModule { .. }
            | Node::ScalarCurve { .. }
            | Node::PhaseStagger { .. }
            | Node::VisibilityWindow { .. }
            | Node::PictureOpacity { .. }
            | Node::PictureShapeMask(_)
            | Node::MotionBlur { .. }
            | Node::SourceImage(_)
            | Node::TextBasic(_)
            | Node::Unread { .. } => None,
        }
    }

    /// Every input binding with its input name.
    pub(crate) fn named_bindings(&self) -> Vec<(&str, &Binding)> {
        let mut out = Vec::new();
        let named = match self {
            Node::ShapeRectangle { inputs, .. }
            | Node::ScalarMulAdd { inputs, .. }
            | Node::PicturePlace { inputs, .. }
            | Node::ScalarCurve { inputs, .. }
            | Node::PhaseStagger { inputs, .. }
            | Node::VisibilityWindow { inputs, .. }
            | Node::PictureOpacity { inputs, .. }
            | Node::PictureShapeMask(PictureMask { inputs, .. })
            | Node::MotionBlur { inputs, .. } => inputs,
            Node::TextBasic(text) => {
                out.push(("surface", &text.surface));
                &text.inputs
            }
            Node::CompoundCall { bindings, .. }
            | Node::CompoundTimedCall(TimedCall { bindings, .. }) => bindings,
            Node::CompoundRepeat {
                count, bindings, ..
            } => {
                out.push(("count", count));
                bindings
            }
            Node::CompositeOrdered { surface, items, .. } => {
                out.push(("surface", surface));
                out.extend(items.iter().map(|item| ("items", &item.picture)));
                return out;
            }
            Node::CompositeList { surface, items, .. } => {
                return vec![("surface", surface), ("items", items)];
            }
            Node::LiteralScalar { .. }
            | Node::LiteralColor { .. }
            | Node::ParameterRef { .. }
            | Node::SurfaceInput { .. }
            | Node::SourceVideo(_)
            | Node::SourceImage(_)
            | Node::PhaseModule { .. }
            | Node::Unread { .. } => return out,
        };
        out.extend(named.iter().map(|(name, bound)| (name.as_str(), bound)));
        out
    }

    /// The points of every speed curve this node carries.
    fn curve_points(&self) -> Vec<&CurvePoint> {
        match self {
            Node::CompoundTimedCall(call) => {
                let records = call.playback_map.records128.values();
                records.flat_map(|record| record.points()).collect()
            }
            Node::SourceVideo(video) => video.leaf_timing.points().iter().collect(),
            _ => Vec::new(),
        }
    }

    /// Every node-output edge this node carries.
    pub fn edges(&self) -> Vec<(&str, &str)> {
        self.named_bindings()
            .into_iter()
            .filter_map(|(_, binding)| match binding {
                Binding::NodeOutput { node, port } => Some((node.as_str(), port.as_str())),
                _ => None,
            })
            .collect()
    }
}

/// The type an ordered output declares.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub enum OutputType {
    /// A scalar of this unit.
    #[serde(rename = "scalar", rename_all = "camelCase")]
    Scalar {
        /// The unit.
        unit: Unit,
    },
    /// A colour.
    #[serde(rename = "color", rename_all = "camelCase")]
    Color {},
    /// A picture on the named local surface.
    #[serde(rename = "picture", rename_all = "camelCase")]
    Picture {
        /// The local surface identity.
        surface_id: String,
    },
    /// A reference to the named local surface.
    #[serde(rename = "surfaceRef", rename_all = "camelCase")]
    SurfaceRef {
        /// The local surface identity.
        surface_id: String,
    },
    /// A picture placed on the surface the caller binds.
    #[serde(rename = "compositionItem", rename_all = "camelCase")]
    CompositionItem {
        /// The `surfaceRef` parameter it is placed on.
        parameter_id: String,
    },
}

/// One ordered output of a definition.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OutputDecl {
    /// Its identity: not empty, with no white space at either end and no
    /// control character, and of no other output of the definition.
    pub id: String,
    /// The producing node.
    pub node: String,
    /// The producing port (`value`, or a child output id for a call).
    pub port: String,
    /// The declared type, checked against the producing node.
    pub ty: OutputType,
}

/// Whether a resource may be packed into a publication.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Packing {
    /// Packing is explicitly granted.
    Allowed,
    /// Packing is not granted; publication must refuse.
    Denied,
}

/// What kind of resource blob a descriptor names.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResourceKind {
    /// A generic non-executable blob.
    Blob,
    /// A font face: blob plus face index and variation selection.
    FontFace,
}

/// One fixed resource identity. Private locators never appear here.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResourceDescriptor {
    /// Its identity: not empty, with no white space at either end and no
    /// control character, slash or backslash, and of no other resource of
    /// the definition.
    pub id: String,
    /// Hex-encoded SHA-256 of the verified blob bytes.
    pub blob_digest: String,
    /// Blob or font face.
    pub kind: ResourceKind,
    /// Explicit packing permission declaration.
    pub packing: Packing,
    /// Declarative provenance text; never dereferenced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance_url: Option<String>,
    /// Font face index; required for fonts, absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_index: Option<u32>,
    /// Font variation axis selections; required-empty for non-fonts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variations: BTreeMap<String, f64>,
}

/// One strict module definition. The digest is derived, never stored. It has
/// no length of its own: that is the `contentSpan` of the clock it is played
/// on, which a `compound.timedCall` gives, and for the outermost module
/// whoever plays it. What nothing is drawn on is transparent.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(rename = "Definition"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Definition {
    /// The version of the definition format.
    #[cfg_attr(feature = "schema", schemars(extend("const" = SCHEMA_VERSION)))]
    pub schema_version: u32,
    /// Declared parameters.
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    /// Declared composition surfaces.
    #[serde(default)]
    pub surfaces: Vec<SurfaceDecl>,
    /// All nodes, connected or not; all are validated.
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// Ordered outputs; order is semantic.
    #[serde(default)]
    pub outputs: Vec<OutputDecl>,
    /// Resource identities the graph may use.
    #[serde(default)]
    pub resources: Vec<ResourceDescriptor>,
}

impl Definition {
    /// An empty graph: a legal but unpublishable draft.
    pub fn empty() -> Self {
        Definition {
            schema_version: SCHEMA_VERSION,
            parameters: Vec::new(),
            surfaces: Vec::new(),
            nodes: Vec::new(),
            outputs: Vec::new(),
            resources: Vec::new(),
        }
    }

    /// Whether nothing was declared at all.
    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
            && self.surfaces.is_empty()
            && self.nodes.is_empty()
            && self.outputs.is_empty()
            && self.resources.is_empty()
    }

    /// The parameter with this identity.
    pub fn parameter(&self, id: &str) -> Option<&Parameter> {
        self.parameters.iter().find(|p| p.id == id)
    }

    /// The node with this identity.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id() == id)
    }

    /// The surface with this identity.
    pub fn surface(&self, id: &str) -> Option<&SurfaceDecl> {
        self.surfaces.iter().find(|s| s.id == id)
    }

    /// The canonical definition digest: hex-encoded SHA-256 over the
    /// canonical encoding. Object/node maps sort by key; semantic arrays
    /// (notably outputs) keep their order.
    pub fn digest(&self) -> String {
        sha256_hex(&self.canonical_bytes())
    }

    /// Refuse a version of the definition or of a node this build does not
    /// read, the first one in the order they are written. Every path a
    /// definition comes in by asks this before anything else, so that they
    /// all give the same answer.
    fn check_versions(&self) -> Result<(), ModuleError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ModuleError::version(self.schema_version));
        }
        self.nodes.iter().try_for_each(Node::check_version)
    }

    /// Refuse a definition longer than `max_definition_bytes`, its clock
    /// records included: the encoding names those by digest only.
    fn check_size(&self, limits: &Limits) -> Result<(), ModuleError> {
        let records = self.nodes.iter().filter_map(|node| match node {
            Node::CompoundTimedCall(call) => Some(call.playback_map.records_len()),
            _ => None,
        });
        if self.canonical_bytes().len() + records.sum::<usize>() > limits.max_definition_bytes {
            return Err(ModuleError::ResourceLimit("definitionBytes"));
        }
        Ok(())
    }

    /// The deterministic canonical encoding the digest is taken over.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_tag(&mut out, "creation-modules/v1");
        put_u32(&mut out, self.schema_version);
        // Parameters are a keyed map semantically: sort by identity.
        let mut params: Vec<&Parameter> = self.parameters.iter().collect();
        params.sort_by(|a, b| a.id.cmp(&b.id));
        put_usize(&mut out, params.len());
        for param in params {
            put_str(&mut out, &param.id);
            encode_parameter_type(&mut out, &param.ty);
            encode_param_value(&mut out, &param.default);
        }
        let mut surfaces: Vec<&SurfaceDecl> = self.surfaces.iter().collect();
        surfaces.sort_by(|a, b| a.id.cmp(&b.id));
        put_usize(&mut out, surfaces.len());
        for surface in surfaces {
            put_str(&mut out, &surface.id);
            encode_dim(&mut out, &surface.width);
            encode_dim(&mut out, &surface.height);
        }
        // Nodes are a keyed map semantically: sort by identity.
        let mut nodes: Vec<&Node> = self.nodes.iter().collect();
        nodes.sort_by(|a, b| a.id().cmp(b.id()));
        put_usize(&mut out, nodes.len());
        for node in nodes {
            encode_node(&mut out, node);
        }
        // Outputs are an ordered array semantically: keep the order.
        put_usize(&mut out, self.outputs.len());
        for output in &self.outputs {
            put_str(&mut out, &output.id);
            put_str(&mut out, &output.node);
            put_str(&mut out, &output.port);
            encode_output_type(&mut out, &output.ty);
        }
        let mut resources: Vec<&ResourceDescriptor> = self.resources.iter().collect();
        resources.sort_by(|a, b| a.id.cmp(&b.id));
        put_usize(&mut out, resources.len());
        for resource in resources {
            put_str(&mut out, &resource.id);
            put_str(&mut out, &resource.blob_digest);
            out.push(match resource.kind {
                ResourceKind::Blob => 0,
                ResourceKind::FontFace => 1,
            });
            out.push(match resource.packing {
                Packing::Allowed => 1,
                Packing::Denied => 0,
            });
            match &resource.provenance_url {
                Some(url) => {
                    out.push(1);
                    put_str(&mut out, url);
                }
                None => out.push(0),
            }
            match resource.face_index {
                Some(index) => {
                    out.push(1);
                    put_u32(&mut out, index);
                }
                None => out.push(0),
            }
            put_usize(&mut out, resource.variations.len());
            for (axis, value) in &resource.variations {
                put_str(&mut out, axis);
                put_f64(&mut out, *value);
            }
        }
        out
    }
}

fn put_tag(out: &mut Vec<u8>, tag: &str) {
    put_str(out, tag);
}

pub(crate) fn put_str(out: &mut Vec<u8>, value: &str) {
    put_usize(out, value.len());
    out.extend_from_slice(value.as_bytes());
}

/// The name one of a closed set has in JSON.
fn put_name(out: &mut Vec<u8>, one: impl Serialize) {
    let name = serde_json::to_value(one).expect("a plain name");
    put_str(out, name.as_str().expect("a plain name"));
}

pub(crate) fn put_usize(out: &mut Vec<u8>, value: usize) {
    out.extend_from_slice(&(value as u64).to_le_bytes());
}

pub(crate) fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_f64(out: &mut Vec<u8>, value: f64) {
    // Fixed encoding: -0.0 and 0.0 are the same number.
    let value = if value == 0.0 { 0.0 } else { value };
    out.extend_from_slice(&value.to_bits().to_le_bytes());
}

fn put_unit(out: &mut Vec<u8>, unit: Unit) {
    out.push(match unit {
        Unit::Unitless => 0,
        Unit::Px => 1,
        Unit::Fraction => 2,
        Unit::Deg => 3,
    });
}

fn encode_parameter_type(out: &mut Vec<u8>, ty: &ParameterType) {
    match ty {
        ParameterType::Scalar {
            unit,
            integer_only,
            min,
            max,
        } => {
            out.push(0);
            put_unit(out, *unit);
            out.push(if *integer_only { 1 } else { 0 });
            encode_opt_f64(out, *min);
            encode_opt_f64(out, *max);
        }
        ParameterType::Color {} => out.push(1),
        ParameterType::SurfaceDimension { min, max } => {
            out.push(2);
            put_f64(out, *min);
            put_f64(out, *max);
        }
        ParameterType::SurfaceRef {} => out.push(3),
    }
}

pub(crate) fn encode_opt_f64(out: &mut Vec<u8>, value: Option<f64>) {
    match value {
        Some(v) => {
            out.push(1);
            put_f64(out, v);
        }
        None => out.push(0),
    }
}

fn encode_param_value(out: &mut Vec<u8>, value: &ParamValue) {
    match value {
        ParamValue::Scalar { value, unit } => {
            out.push(0);
            put_f64(out, *value);
            put_unit(out, *unit);
        }
        ParamValue::Color { rgba } => {
            out.push(1);
            for component in rgba {
                put_f64(out, *component);
            }
        }
        ParamValue::Unbound {} => out.push(2),
    }
}

fn encode_dim(out: &mut Vec<u8>, dim: &DimSource) {
    match dim {
        DimSource::Literal { value } => {
            out.push(0);
            put_f64(out, *value);
        }
        DimSource::Parameter { parameter_id } => {
            out.push(1);
            put_str(out, parameter_id);
        }
    }
}

fn encode_binding(out: &mut Vec<u8>, binding: &Binding) {
    match binding {
        Binding::LiteralScalar { value, unit } => {
            out.push(0);
            put_f64(out, *value);
            put_unit(out, *unit);
        }
        Binding::LiteralColor { rgba } => {
            out.push(1);
            for component in rgba {
                put_f64(out, *component);
            }
        }
        Binding::NodeOutput { node, port } => {
            out.push(2);
            put_str(out, node);
            put_str(out, port);
        }
        Binding::ParameterRef { parameter_id } => {
            out.push(3);
            put_str(out, parameter_id);
        }
    }
}

fn encode_bindings(out: &mut Vec<u8>, bindings: &BTreeMap<String, Binding>) {
    put_usize(out, bindings.len());
    for (key, binding) in bindings {
        put_str(out, key);
        encode_binding(out, binding);
    }
}

fn encode_node(out: &mut Vec<u8>, node: &Node) {
    put_str(out, node.id());
    put_u32(out, node.version());
    put_str(out, node.kind_name());
    match node {
        Node::LiteralScalar { value, unit, .. } => {
            put_f64(out, *value);
            put_unit(out, *unit);
        }
        Node::LiteralColor { rgba, .. } => {
            for component in rgba {
                put_f64(out, *component);
            }
        }
        Node::ParameterRef { parameter_id, .. } => put_str(out, parameter_id),
        Node::SurfaceInput { surface_id, .. } => put_str(out, surface_id),
        Node::ShapeRectangle {
            surface_id, inputs, ..
        } => {
            put_str(out, surface_id);
            encode_bindings(out, inputs);
        }
        Node::CompositeOrdered {
            surface_id,
            surface,
            items,
            ..
        } => {
            put_str(out, surface_id);
            encode_binding(out, surface);
            put_usize(out, items.len());
            for item in items {
                encode_binding(out, &item.picture);
                let p = &item.placement;
                put_f64(out, p.position_x);
                put_f64(out, p.position_y);
                put_f64(out, p.pivot_x);
                put_f64(out, p.pivot_y);
                put_f64(out, p.scale);
                put_f64(out, p.rotation_deg);
            }
        }
        Node::CompoundCall {
            definition_digest,
            bindings,
            ..
        } => {
            put_str(out, definition_digest);
            encode_bindings(out, bindings);
        }
        Node::ScalarMulAdd { inputs, .. }
        | Node::PicturePlace { inputs, .. }
        | Node::PhaseStagger { inputs, .. }
        | Node::VisibilityWindow { inputs, .. }
        | Node::PictureOpacity { inputs, .. }
        | Node::MotionBlur { inputs, .. } => encode_bindings(out, inputs),
        Node::PictureShapeMask(mask) => {
            put_name(out, mask.shape);
            out.push(u8::from(mask.invert));
            encode_bindings(out, &mask.inputs);
        }
        Node::SourceImage(image) => {
            put_str(out, &image.resource_id);
            put_name(out, image.color_interpretation);
        }
        Node::TextBasic(text) => {
            put_str(out, &text.surface_id);
            encode_binding(out, &text.surface);
            put_str(out, &text.content);
            put_usize(out, text.font_ids.len());
            text.font_ids.iter().for_each(|id| put_str(out, id));
            put_name(out, text.align);
            put_name(out, text.overflow);
            encode_bindings(out, &text.inputs);
        }
        Node::ScalarCurve {
            unit, keys, inputs, ..
        } => {
            put_unit(out, *unit);
            put_usize(out, keys.len());
            keys.iter().for_each(|key| key.encode(out));
            encode_bindings(out, inputs);
        }
        // Neither has more than the prefix; the second is never accepted.
        Node::PhaseModule { .. } | Node::Unread { .. } => {}
        Node::CompoundRepeat {
            count,
            definition_digest,
            output_port,
            index_parameter_id,
            bindings,
            ..
        } => {
            encode_binding(out, count);
            put_str(out, definition_digest);
            put_str(out, output_port);
            put_str(out, index_parameter_id);
            encode_bindings(out, bindings);
        }
        Node::CompositeList {
            surface_id,
            surface,
            items,
            ..
        } => {
            put_str(out, surface_id);
            encode_binding(out, surface);
            encode_binding(out, items);
        }
        Node::CompoundTimedCall(call) => {
            put_str(out, &call.definition_digest);
            put_str(out, &call.output_port);
            call.caller_start.encode(out);
            call.playback_map.encode(out);
            encode_bindings(out, &call.bindings);
        }
        Node::SourceVideo(video) => {
            put_str(out, &video.resource_id);
            put_u32(out, video.stream_index);
            video.source_span.encode(out);
            video.module_start.encode(out);
            video.leaf_timing.encode(out);
            let color = match video.color_interpretation {
                ColorInterpretation::Metadata => "metadata",
                ColorInterpretation::Bt709Limited => "bt709Limited",
            };
            put_str(out, color);
        }
    }
}

fn encode_output_type(out: &mut Vec<u8>, ty: &OutputType) {
    match ty {
        OutputType::Scalar { unit } => {
            out.push(0);
            put_unit(out, *unit);
        }
        OutputType::Color {} => out.push(1),
        OutputType::Picture { surface_id } => {
            out.push(2);
            put_str(out, surface_id);
        }
        OutputType::SurfaceRef { surface_id } => {
            out.push(3);
            put_str(out, surface_id);
        }
        OutputType::CompositionItem { parameter_id } => {
            out.push(4);
            put_str(out, parameter_id);
        }
    }
}

/// SHA-256, implemented locally because this crate takes no new
/// dependencies. Lower-case hex output.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = sha256(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Raw SHA-256 digest bytes.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded: Vec<u8> = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
            state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// How a message names a node.
fn at_node(id: &str) -> String {
    format!("node {}", brief(id))
}

/// `what` is a kind of thing a definition declares.
pub(crate) fn unknown(what: &str, id: &str) -> ModuleError {
    ModuleError::Dangling(format!("unknown {what} {}", brief(id)))
}

fn unknown_kind(name: &str) -> ModuleError {
    ModuleError::UnknownNodeKind(format!(
        "unknown node kind {:?}, expected one of {}",
        brief(name),
        kinds::names()
    ))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && !id.chars().any(char::is_control)
}

pub(crate) fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn finite(value: f64, what: &str) -> Result<f64, ModuleError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ModuleError::NonFinite(what.to_owned()))
    }
}

/// Every numeric field in the graph must be finite; this runs before any
/// digest is compared, so a non-finite value can never hide in a hash.
fn check_finite(def: &Definition) -> Result<(), ModuleError> {
    for p in &def.parameters {
        if let ParameterType::Scalar { min, max, .. } = &p.ty {
            for bound in [min, max].into_iter().flatten() {
                finite(*bound, "parameter bound")?;
            }
        }
        if let ParameterType::SurfaceDimension { min, max } = &p.ty {
            finite(*min, "parameter bound")?;
            finite(*max, "parameter bound")?;
        }
        match &p.default {
            ParamValue::Scalar { value, .. } => {
                finite(*value, "parameter default")?;
            }
            ParamValue::Color { rgba } => {
                for component in rgba {
                    finite(*component, "parameter default")?;
                }
            }
            ParamValue::Unbound {} => {}
        };
    }
    for s in &def.surfaces {
        for dim in [&s.width, &s.height] {
            if let DimSource::Literal { value } = dim {
                finite(*value, "surface dimension")?;
            }
        }
    }
    fn binding_finite(b: &Binding) -> Result<(), ModuleError> {
        match b {
            Binding::LiteralScalar { value, .. } => finite(*value, "literal").map(|_| ()),
            Binding::LiteralColor { rgba } => {
                for c in rgba {
                    finite(*c, "literal colour")?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    for node in &def.nodes {
        let here = |e: ModuleError| e.at(&at_node(node.id()));
        match node {
            Node::LiteralScalar { value, .. } => {
                finite(*value, "literal").map_err(here)?;
            }
            Node::LiteralColor { rgba, .. } => {
                for c in rgba {
                    finite(*c, "literal colour").map_err(here)?;
                }
            }
            Node::CompositeOrdered { surface, items, .. } => {
                binding_finite(surface).map_err(here)?;
                for item in items {
                    binding_finite(&item.picture).map_err(here)?;
                    let p = &item.placement;
                    for v in [
                        p.position_x,
                        p.position_y,
                        p.pivot_x,
                        p.pivot_y,
                        p.scale,
                        p.rotation_deg,
                    ] {
                        finite(v, "placement").map_err(here)?;
                    }
                }
            }
            Node::ShapeRectangle { .. }
            | Node::CompoundCall { .. }
            | Node::ScalarMulAdd { .. }
            | Node::PicturePlace { .. }
            | Node::CompoundRepeat { .. }
            | Node::CompositeList { .. }
            | Node::CompoundTimedCall(_)
            | Node::SourceVideo(_)
            | Node::ScalarCurve { .. }
            | Node::PhaseStagger { .. }
            | Node::VisibilityWindow { .. }
            | Node::PictureOpacity { .. }
            | Node::PictureShapeMask(_)
            | Node::MotionBlur { .. }
            | Node::TextBasic(_) => {
                for (input, b) in node.named_bindings() {
                    let input = format!("input {}", brief(input));
                    binding_finite(b).map_err(|e| here(e.at(&input)))?;
                }
                for point in node.curve_points() {
                    for value in [point.at, point.speed, point.slope.unwrap_or(0.0)] {
                        finite(value, "curve point").map_err(here)?;
                    }
                }
            }
            Node::ParameterRef { .. }
            | Node::SurfaceInput { .. }
            | Node::SourceImage(_)
            | Node::PhaseModule { .. }
            | Node::Unread { .. } => {}
        };
    }
    for r in &def.resources {
        for v in r.variations.values() {
            finite(*v, "font variation")?;
        }
    }
    Ok(())
}

/// Refuse duplicate JSON object keys at any depth. Serde would silently
/// keep the last value, which would let one text name two graphs.
fn reject_duplicate_keys(text: &str) -> Result<(), ModuleError> {
    struct Scan<'a> {
        bytes: &'a [u8],
        pos: usize,
    }
    impl Scan<'_> {
        fn err(&self, what: &str) -> ModuleError {
            ModuleError::InvalidDefinition(format!("{what} at byte {}", self.pos))
        }
        fn ws(&mut self) {
            while self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
            {
                self.pos += 1;
            }
        }
        fn peek(&mut self) -> Result<u8, ModuleError> {
            self.ws();
            self.bytes
                .get(self.pos)
                .copied()
                .ok_or_else(|| self.err("truncated"))
        }
        fn value(&mut self, depth: usize) -> Result<(), ModuleError> {
            if depth > 128 {
                return Err(self.err("nesting too deep"));
            }
            match self.peek()? {
                b'{' => {
                    self.pos += 1;
                    let mut keys: BTreeSet<String> = BTreeSet::new();
                    if self.peek()? == b'}' {
                        self.pos += 1;
                        return Ok(());
                    }
                    loop {
                        let key = self.string()?;
                        if !keys.insert(key.clone()) {
                            return Err(ModuleError::DuplicateKey(brief(&key).into_owned()));
                        }
                        if self.peek()? != b':' {
                            return Err(self.err("expected ':'"));
                        }
                        self.pos += 1;
                        self.value(depth + 1)?;
                        match self.peek()? {
                            b',' => self.pos += 1,
                            b'}' => {
                                self.pos += 1;
                                return Ok(());
                            }
                            _ => return Err(self.err("expected ',' or '}'")),
                        }
                    }
                }
                b'[' => {
                    self.pos += 1;
                    if self.peek()? == b']' {
                        self.pos += 1;
                        return Ok(());
                    }
                    loop {
                        self.value(depth + 1)?;
                        match self.peek()? {
                            b',' => self.pos += 1,
                            b']' => {
                                self.pos += 1;
                                return Ok(());
                            }
                            _ => return Err(self.err("expected ',' or ']'")),
                        }
                    }
                }
                b'"' => {
                    self.string()?;
                    Ok(())
                }
                b't' => self.literal("true"),
                b'f' => self.literal("false"),
                b'n' => self.literal("null"),
                b'-' | b'0'..=b'9' => {
                    while self.pos < self.bytes.len()
                        && matches!(
                            self.bytes[self.pos],
                            b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                        )
                    {
                        self.pos += 1;
                    }
                    Ok(())
                }
                _ => Err(self.err("unexpected character")),
            }
        }
        fn literal(&mut self, word: &str) -> Result<(), ModuleError> {
            if self.bytes[self.pos..].starts_with(word.as_bytes()) {
                self.pos += word.len();
                Ok(())
            } else {
                Err(self.err("bad literal"))
            }
        }
        fn hex4(&mut self) -> Result<u32, ModuleError> {
            let mut v: u32 = 0;
            for _ in 0..4 {
                let b = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| self.err("truncated \\u"))?;
                self.pos += 1;
                let d = (b as char)
                    .to_digit(16)
                    .ok_or_else(|| self.err("bad \\u"))?;
                v = v * 16 + d;
            }
            Ok(v)
        }
        fn string(&mut self) -> Result<String, ModuleError> {
            if self.peek()? != b'"' {
                return Err(self.err("expected string"));
            }
            self.pos += 1;
            let mut out = String::new();
            loop {
                let b = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| self.err("unterminated"))?;
                self.pos += 1;
                match b {
                    b'"' => return Ok(out),
                    b'\\' => {
                        let e = *self
                            .bytes
                            .get(self.pos)
                            .ok_or_else(|| self.err("unterminated"))?;
                        self.pos += 1;
                        match e {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'b' => out.push('\u{8}'),
                            b'f' => out.push('\u{c}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => {
                                let mut cp = self.hex4()?;
                                if (0xD800..0xDC00).contains(&cp) {
                                    // High surrogate: fold the pair when present.
                                    if self.bytes.get(self.pos) == Some(&b'\\')
                                        && self.bytes.get(self.pos + 1) == Some(&b'u')
                                    {
                                        self.pos += 2;
                                        let lo = self.hex4()?;
                                        if (0xDC00..0xE000).contains(&lo) {
                                            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                        }
                                    }
                                }
                                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            }
                            _ => return Err(self.err("bad escape")),
                        }
                    }
                    _ => {
                        // Reassemble the full UTF-8 scalar starting at b.
                        let start = self.pos - 1;
                        let len = if b < 0x80 {
                            1
                        } else if b >= 0xF0 {
                            4
                        } else if b >= 0xE0 {
                            3
                        } else {
                            2
                        };
                        let end = (start + len).min(self.bytes.len());
                        match std::str::from_utf8(&self.bytes[start..end]) {
                            Ok(s) => out.push_str(s),
                            Err(_) => return Err(self.err("bad utf-8")),
                        }
                        self.pos = end;
                    }
                }
            }
        }
    }
    let mut scan = Scan {
        bytes: text.as_bytes(),
        pos: 0,
    };
    scan.value(0)?;
    scan.ws();
    if scan.pos != text.len() {
        return Err(scan.err("trailing characters"));
    }
    Ok(())
}

/// Parse one strict definition from JSON text. Duplicate keys, unknown
/// fields and unsupported versions refuse the whole input; nothing is
/// dropped or tidied.
pub fn parse_definition(text: &str, limits: &Limits) -> Result<Definition, ModuleError> {
    // Only a guard: a definition is as long as its canonical encoding, and
    // the text of a legal one may be longer than that.
    if text.len() > limits.max_package_bytes {
        return Err(ModuleError::ResourceLimit("packageBytes"));
    }
    reject_duplicate_keys(text)?;
    let value =
        serde_json::from_str(text).map_err(|e| ModuleError::InvalidDefinition(e.to_string()))?;
    let def = Definition::read(&value)?;
    def.check_versions()?;
    check_finite(&def)?;
    def.check_size(limits)?;
    Ok(def)
}

/// What full validation proved about one definition and its closure.
#[derive(Debug, Clone, PartialEq)]
pub struct Validated {
    /// The definition's own canonical digest.
    pub definition_digest: String,
    /// Pinned closure digests, root first, then sorted unique.
    pub closure_digests: Vec<String>,
    /// Definition occurrences after expansion (root counts once).
    pub expanded_occurrences: usize,
    /// Deepest compound-call nesting observed.
    pub max_depth: usize,
    pub(crate) masks: MaskNumbers,
}

/// A port type with its surface identity relative to the definition
/// being validated: `path` is the chain of compound-call node ids from
/// that definition, empty for its own surfaces.
#[derive(Debug, Clone, PartialEq)]
enum RelType {
    Scalar {
        unit: Unit,
        integer_only: bool,
        guarantee: ScalarGuarantee,
        flow: Flow,
    },
    Color,
    Picture {
        path: Vec<String>,
        surface_id: String,
    },
    /// The picture of one `source.video` or `source.image`. Its size is unknown
    /// until it is decoded, so it is on no declared surface, not even one of its name.
    NativePicture {
        node: String,
    },
    SurfaceRef {
        path: Vec<String>,
        surface_id: String,
    },
    /// The caller's surface behind one `surfaceRef` parameter.
    SurfaceParameter {
        parameter_id: String,
    },
    /// `target` is a `SurfaceRef` or a `SurfaceParameter`.
    CompositionItem {
        target: Box<RelType>,
    },
    List(Box<RelType>),
}

/// Inclusive bounds every value of a scalar is proven to keep, whatever
/// the caller binds: each binding is separately checked to lie inside the
/// declared domain, so substitution can only narrow them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScalarGuarantee {
    lower: Option<f64>,
    upper: Option<f64>,
}

/// What the value of a scalar follows. Colours follow nothing: no node makes
/// one that changes.
#[derive(Debug, Clone, PartialEq, Default)]
struct Flow {
    /// It is another value at each sample.
    changes: bool,
    /// The parameters of its definition it is made from, by index.
    parameters: BTreeSet<usize>,
}

impl Flow {
    fn changing() -> Self {
        Flow {
            changes: true,
            parameters: BTreeSet::new(),
        }
    }

    fn join(&mut self, other: &Flow) {
        self.changes |= other.changes;
        self.parameters.extend(&other.parameters);
    }
}

fn scalar_type(
    unit: Unit,
    integer_only: bool,
    [lower, upper]: [Option<f64>; 2],
    flow: Flow,
) -> RelType {
    RelType::Scalar {
        unit,
        integer_only,
        guarantee: ScalarGuarantee { lower, upper },
        flow,
    }
}

fn literal_type(value: f64, unit: Unit) -> RelType {
    let whole = value.fract() == 0.0;
    scalar_type(unit, whole, [Some(value); 2], Flow::default())
}

/// `ids` of nested calls and what they lead to, for a message.
fn called(path: &[String]) -> String {
    let ids: Vec<_> = path.iter().map(|id| brief(id)).collect();
    if ids.is_empty() {
        String::new()
    } else {
        format!(" of call {}", ids.join("/"))
    }
}

/// How a message names a type.
impl std::fmt::Display for RelType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RelType::Scalar {
                unit,
                integer_only,
                guarantee,
                flow,
            } => {
                let whole = if *integer_only { "whole " } else { "" };
                write!(f, "a {whole}{} number", unit.name())?;
                match (guarantee.lower, guarantee.upper) {
                    (Some(lower), Some(upper)) => write!(f, " from {lower} to {upper}")?,
                    (Some(lower), None) => write!(f, " from {lower} up")?,
                    (None, Some(upper)) => write!(f, " up to {upper}")?,
                    (None, None) => f.write_str(" with no known bounds")?,
                }
                let changes = if flow.changes {
                    " that changes with the sample"
                } else {
                    ""
                };
                f.write_str(changes)
            }
            RelType::Color => f.write_str("a colour"),
            RelType::Picture { path, surface_id } => {
                let (surface, call) = (brief(surface_id), called(path));
                write!(f, "a picture on surface {surface:?}{call}")
            }
            RelType::NativePicture { node } => {
                write!(f, "the native picture of node {:?}", brief(node))
            }
            RelType::SurfaceRef { path, surface_id } => {
                write!(f, "the surface {:?}{}", brief(surface_id), called(path))
            }
            RelType::SurfaceParameter { parameter_id } => {
                let parameter = brief(parameter_id);
                write!(f, "the caller's surface behind parameter {parameter:?}")
            }
            RelType::CompositionItem { target } => write!(f, "a composition item on {target}"),
            RelType::List(item) => write!(f, "a list of {item}"),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many output types validation has copied out of called definitions.
    static OUTPUTS_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many output types it has copied out of the definition's own nodes.
    static SIGNATURES_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many definitions it has gone through.
    static DEFINITIONS_CHECKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct ChildInfo {
    /// Relative type of each output of the child, by output id. Read one
    /// at a time through `Validator::child_output`.
    outputs: BTreeMap<String, RelType>,
    /// Each parameter, by index, that takes one value for the whole of the
    /// child, and what it is there. Calls further down are included.
    fixed: BTreeMap<usize, &'static str>,
    /// As [`MaskNumbers`], of the child itself.
    masks: BTreeMap<String, BTreeMap<&'static str, Known>>,
}

/// What is proven of each number of each mask, by the digest of its
/// definition and its own id.
pub(crate) type MaskNumbers = BTreeMap<String, BTreeMap<String, BTreeMap<&'static str, Known>>>;

/// One input with its binding, the type of that, and how a message names it.
type Bound<'b> = (&'static kinds::Input, &'b Binding, RelType, String);

/// What [`Validator::checked_inputs`] has found.
#[derive(Default)]
struct Found {
    picture: Option<RelType>,
    /// Of each scalar input.
    ranges: BTreeMap<&'static str, Known>,
    /// Of all of them together.
    flow: Flow,
}

/// What takes one value for a whole definition, as a message calls it.
const SIDE: &str = "a surface side";
const COUNT: &str = "a repeat count";
const WINDOW_BOUND: &str = "a visibility bound";

struct Validator<'a> {
    def: &'a Definition,
    resolver: &'a BTreeMap<String, Definition>,
    limits: &'a Limits,
    children: &'a mut BTreeMap<String, ChildInfo>,
    memo: BTreeMap<(String, String), RelType>,
    active: Vec<(String, String)>,
    /// As [`ChildInfo::fixed`], for the parameters of `def`.
    fixed: BTreeMap<usize, &'static str>,
    /// As [`ChildInfo::masks`], for the masks of `def`.
    masks: BTreeMap<String, BTreeMap<&'static str, Known>>,
}

impl<'a> Validator<'a> {
    fn of(
        def: &'a Definition,
        resolver: &'a BTreeMap<String, Definition>,
        limits: &'a Limits,
        children: &'a mut BTreeMap<String, ChildInfo>,
    ) -> Self {
        Validator {
            def,
            resolver,
            limits,
            children,
            memo: BTreeMap::new(),
            active: Vec::new(),
            fixed: BTreeMap::new(),
            masks: BTreeMap::new(),
        }
    }

    fn param_type(param: &Parameter) -> RelType {
        match &param.ty {
            ParameterType::Scalar {
                unit,
                integer_only,
                min,
                max,
            } => scalar_type(*unit, *integer_only, [*min, *max], Flow::default()),
            ParameterType::Color {} => RelType::Color,
            ParameterType::SurfaceDimension { min, max } => {
                scalar_type(Unit::Px, true, [Some(*min), Some(*max)], Flow::default())
            }
            ParameterType::SurfaceRef {} => RelType::SurfaceParameter {
                parameter_id: param.id.clone(),
            },
        }
    }

    /// The type of a parameter of the definition being validated.
    fn parameter_type(&self, id: &str) -> Result<RelType, ModuleError> {
        let at = self.def.parameters.iter().position(|param| param.id == id);
        let at = at.ok_or_else(|| unknown("parameter", id))?;
        let mut ty = Self::param_type(&self.def.parameters[at]);
        if let RelType::Scalar { flow, .. } = &mut ty {
            flow.parameters.insert(at);
        }
        Ok(ty)
    }

    /// Refuse a value that changes with the sample where `role` takes one
    /// for the whole definition, and ask the same of every parameter the
    /// value is made from. Any other fault is left to the check of the
    /// binding itself.
    fn keep_fixed(
        &mut self,
        binding: &Binding,
        what: &str,
        role: &'static str,
    ) -> Result<(), ModuleError> {
        let found = match binding {
            Binding::NodeOutput { node, port } => self.node_signature(node, port),
            Binding::ParameterRef { parameter_id } => self.parameter_type(parameter_id),
            Binding::LiteralScalar { .. } | Binding::LiteralColor { .. } => return Ok(()),
        };
        let Ok(RelType::Scalar { flow, .. }) = found else {
            return Ok(());
        };
        if flow.changes {
            return Err(ModuleError::UnsupportedCapability(format!(
                "{what} takes one value for the whole module as {role}, and its binding changes with the sample"
            )));
        }
        for at in flow.parameters {
            self.fixed.entry(at).or_insert(role);
        }
        Ok(())
    }

    fn child_info(&mut self, digest: &str) -> Result<&ChildInfo, ModuleError> {
        if !self.children.contains_key(digest) {
            let child = self
                .resolver
                .get(digest)
                .ok_or_else(|| ModuleError::MissingDependency(digest.to_owned()))?;
            if child.digest() != digest {
                return Err(ModuleError::AssetMismatch(format!(
                    "definition pinned as {digest} hashes differently"
                )));
            }
            let info = validate_local(child, self.resolver, self.limits, self.children, true)?;
            self.children.insert(digest.to_owned(), info);
        }
        // SAFETY of borrow: the entry was just inserted; re-borrow by key.
        Ok(self.children.get(digest).expect("child present"))
    }

    fn node_signature(&mut self, node_id: &str, port: &str) -> Result<RelType, ModuleError> {
        #[cfg(test)]
        SIGNATURES_COPIED.with(|copied| copied.set(copied.get() + 1));
        self.signature(node_id, port).cloned()
    }

    /// [`Validator::node_signature`] without the copy.
    fn signature(&mut self, node_id: &str, port: &str) -> Result<&RelType, ModuleError> {
        let key = (node_id.to_owned(), port.to_owned());
        if !self.memo.contains_key(&key) {
            if self.active.contains(&key) {
                return Err(ModuleError::Cycle(format!(
                    "node {node_id} port {port} depends on itself",
                    node_id = brief(node_id),
                    port = brief(port)
                )));
            }
            let def = self.def;
            let node = def.node(node_id).ok_or_else(|| unknown("node", node_id))?;
            self.active.push(key.clone());
            let result = self
                .compute_signature(node, port)
                .map_err(|e| e.at(&at_node(node_id)));
            self.active.pop();
            self.memo.insert(key.clone(), result?);
        }
        Ok(&self.memo[&key])
    }

    fn compute_signature(&mut self, node: &Node, port: &str) -> Result<RelType, ModuleError> {
        match node {
            Node::LiteralScalar { unit, value, .. } => {
                only_value_port(port)?;
                Ok(literal_type(*value, *unit))
            }
            Node::LiteralColor { .. } => {
                only_value_port(port)?;
                Ok(RelType::Color)
            }
            Node::ParameterRef { parameter_id, .. } => {
                only_value_port(port)?;
                self.parameter_type(parameter_id)
            }
            Node::SurfaceInput { surface_id, .. } => {
                only_value_port(port)?;
                Ok(RelType::SurfaceRef {
                    path: Vec::new(),
                    surface_id: surface_id.clone(),
                })
            }
            Node::ShapeRectangle { surface_id, .. } => {
                only_value_port(port)?;
                Ok(RelType::Picture {
                    path: Vec::new(),
                    surface_id: surface_id.clone(),
                })
            }
            Node::CompositeOrdered { surface_id, .. } => {
                only_value_port(port)?;
                Ok(RelType::Picture {
                    path: Vec::new(),
                    surface_id: surface_id.clone(),
                })
            }
            Node::CompoundCall {
                id,
                definition_digest,
                bindings,
                ..
            } => {
                let ty = self
                    .child_output(definition_digest, port)?
                    .ok_or_else(|| unknown("output of the definition", port))?;
                let mut ty = prefix_path(&ty, id);
                if let RelType::Scalar { flow, .. } = &mut ty {
                    // The child's parameters become what this call binds.
                    let child = &self.resolver[definition_digest].parameters;
                    for at in std::mem::take(&mut flow.parameters) {
                        // One that is not declared is for `check_call`.
                        if let Some(Binding::ParameterRef { parameter_id }) =
                            bindings.get(&child[at].id)
                            && let Ok(RelType::Scalar { flow: bound, .. }) =
                                self.parameter_type(parameter_id)
                        {
                            flow.join(&bound);
                        }
                    }
                }
                Ok(ty)
            }
            Node::ScalarMulAdd { .. }
            | Node::PicturePlace { .. }
            | Node::CompoundRepeat { .. }
            | Node::CompositeList { .. }
            | Node::CompoundTimedCall(_)
            | Node::SourceVideo(_)
            | Node::PhaseModule { .. }
            | Node::ScalarCurve { .. }
            | Node::PhaseStagger { .. }
            | Node::VisibilityWindow { .. }
            | Node::PictureOpacity { .. }
            | Node::PictureShapeMask(_)
            | Node::MotionBlur { .. }
            | Node::SourceImage(_)
            | Node::TextBasic(_)
            | Node::Unread { .. } => {
                only_value_port(port)?;
                self.checked_node_type(node)
            }
        }
    }

    /// The `value` type of a node of a kind later than M1's, once all it
    /// holds has been checked.
    fn checked_node_type(&mut self, node: &Node) -> Result<RelType, ModuleError> {
        match node {
            Node::ScalarMulAdd { inputs, .. } => {
                check_input_names(node, inputs).map_err(ModuleError::InvalidValue)?;
                let mut flow = Flow::default();
                let (_, whole_x, x) =
                    self.bounded_scalar(inputs, "x", Some(Unit::Unitless), &mut flow)?;
                let (unit, whole_gain, gain) =
                    self.bounded_scalar(inputs, "gain", None, &mut flow)?;
                let (_, whole_offset, offset) =
                    self.bounded_scalar(inputs, "offset", Some(unit), &mut flow)?;
                let (mut lower, mut upper) = (f64::INFINITY, f64::NEG_INFINITY);
                for corner in 0..8 {
                    let product = x[corner & 1] * gain[corner >> 1 & 1];
                    let end = product + offset[corner >> 2];
                    finite(end, "the result range is not finite")?;
                    (lower, upper) = (lower.min(end), upper.max(end));
                }
                let whole = whole_x && whole_gain && whole_offset;
                Ok(scalar_type(unit, whole, [Some(lower), Some(upper)], flow))
            }
            Node::PhaseModule { .. } => {
                let range = [Some(0.0), Some(1.0)];
                Ok(scalar_type(Unit::Fraction, false, range, Flow::changing()))
            }
            Node::ScalarCurve {
                unit, keys, inputs, ..
            } => {
                check_input_names(node, inputs).map_err(ModuleError::InvalidDefinition)?;
                if keys.len() > self.limits.max_curve_points {
                    return Err(ModuleError::ResourceLimit("curvePoints"));
                }
                let found = self.checked_inputs(node, inputs)?;
                check_curve_keys(keys)
                    .map_err(|e| ModuleError::InvalidValue(format!("keys: {e}")))?;
                let flow = match inputs.contains_key("phase") {
                    true => found.flow,
                    false => Flow::changing(),
                };
                let values = || keys.iter().map(|key| key.value);
                let range = [values().reduce(f64::min), values().reduce(f64::max)];
                Ok(scalar_type(*unit, false, range, flow))
            }
            Node::PhaseStagger { inputs, .. } => {
                check_input_names(node, inputs).map_err(ModuleError::InvalidDefinition)?;
                let found = self.checked_inputs(node, inputs)?;
                let range = ["phase", "index", "delay", "span"].map(|input| {
                    let ends = found.ranges[input].bounds;
                    ends.map(|end| end.expect("checked to be bounded"))
                });
                let range = stagger_range(range).map_err(|e| {
                    ModuleError::InvalidValue(format!("(phase - index * delay) / span: {e}"))
                })?;
                Ok(scalar_type(
                    Unit::Fraction,
                    false,
                    range.map(Some),
                    found.flow,
                ))
            }
            Node::SourceImage(image) => {
                let resource = self.resource(&image.resource_id)?;
                check_kind(resource, ResourceKind::Blob)?;
                Ok(RelType::NativePicture {
                    node: image.id.clone(),
                })
            }
            Node::TextBasic(text) => {
                check_input_names(node, &text.inputs).map_err(ModuleError::InvalidDefinition)?;
                if self.def.surface(&text.surface_id).is_none() {
                    return Err(unknown("surface", &text.surface_id));
                }
                let surface = self.unread_type(&text.surface);
                let surface = surface.map_err(|e| e.at("input surface"))?;
                let inputs = self.input_types(node, &text.inputs)?;
                let font = |(at, id): (usize, &String)| {
                    let place = format!("fontIds[{at}]");
                    let resource = self.resource(id).map_err(|e| e.at(&place))?;
                    Ok((resource, place))
                };
                let fonts = text.font_ids.iter().enumerate().map(font);
                let fonts = fonts.collect::<Result<Vec<_>, ModuleError>>()?;
                check_surface(surface, &text.surface_id, "input surface")?;
                self.fit_inputs(&inputs)?;
                for (font, place) in fonts {
                    check_kind(font, ResourceKind::FontFace).map_err(|e| e.at(&place))?;
                }
                text.check_contents().map_err(ModuleError::InvalidValue)?;
                self.input_ranges(inputs)?;
                Ok(RelType::Picture {
                    path: Vec::new(),
                    surface_id: text.surface_id.clone(),
                })
            }
            Node::VisibilityWindow { inputs, .. }
            | Node::PictureOpacity { inputs, .. }
            | Node::PictureShapeMask(PictureMask { inputs, .. })
            | Node::MotionBlur { inputs, .. } => {
                check_input_names(node, inputs).map_err(ModuleError::InvalidDefinition)?;
                let found = self.checked_inputs(node, inputs)?;
                let range = |input: &str| found.ranges.get(input).map(|known| known.bounds);
                if let (Some([Some(start), _]), Some([_, Some(end)])) =
                    (range("start"), range("end"))
                    && start > end
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "input start is {start} or more, which is after input end, {end} at most"
                    )));
                }
                let picture = found.picture.expect("a required input");
                if let Node::PictureShapeMask(mask) = node {
                    let numbers = found.ranges.iter().map(|(input, known)| (*input, *known));
                    check_mask(numbers, self.widest(&picture))
                        .map_err(ModuleError::InvalidValue)?;
                    self.masks.insert(mask.id.clone(), found.ranges);
                }
                Ok(picture)
            }
            Node::PicturePlace { inputs, .. } => {
                check_input_names(node, inputs).map_err(ModuleError::InvalidValue)?;
                let picture = self.binding_type(&inputs["picture"])?;
                if !is_picture(&picture) {
                    return Err(ModuleError::TypeMismatch(format!(
                        "input picture expects a picture, got {picture}"
                    )));
                }
                for (input, numbers) in scalar_inputs(node.kind_name()) {
                    self.check_scalar(&inputs[input], numbers, &format!("input {input}"))?;
                }
                let target = &inputs["target"];
                // One spelling only, so one meaning has one digest.
                if !matches!(target, Binding::NodeOutput { .. }) {
                    return Err(ModuleError::TypeMismatch(
                        "input target must be a node output".to_owned(),
                    ));
                }
                let target = match self.binding_type(target)? {
                    passed_in @ RelType::SurfaceParameter { .. } => passed_in,
                    _ => self.own_surface(target, "target")?,
                };
                Ok(RelType::CompositionItem {
                    target: Box::new(target),
                })
            }
            Node::CompoundRepeat {
                definition_digest,
                output_port,
                bindings,
                ..
            } => {
                self.check_call(node)?;
                let found = self.child_output(definition_digest, output_port)?;
                let mut item =
                    found.ok_or_else(|| unknown("output of the definition", output_port))?;
                match &mut item {
                    RelType::Scalar { .. } | RelType::Color => {}
                    RelType::CompositionItem { target } => {
                        // `check_call` has seen to it that this is bound.
                        if let RelType::SurfaceParameter { parameter_id } = &**target {
                            **target = self.own_surface(&bindings[parameter_id], parameter_id)?;
                        }
                    }
                    other => {
                        return Err(ModuleError::TypeMismatch(format!(
                            "output {} is not a scalar, colour or composition item: {other}",
                            brief(output_port)
                        )));
                    }
                }
                Ok(RelType::List(Box::new(item)))
            }
            Node::CompositeList {
                surface_id,
                surface,
                items,
                ..
            } => {
                if self.def.surface(surface_id).is_none() {
                    return Err(unknown("surface", surface_id));
                }
                check_surface(self.binding_type(surface)?, surface_id, "input surface")?;
                let (path, surface_id) = (Vec::new(), surface_id.clone());
                let here = RelType::CompositionItem {
                    target: Box::new(RelType::SurfaceRef {
                        path: path.clone(),
                        surface_id: surface_id.clone(),
                    }),
                };
                match self.binding_type(items)? {
                    RelType::List(item) if *item == here => {
                        Ok(RelType::Picture { path, surface_id })
                    }
                    other => Err(ModuleError::TypeMismatch(format!(
                        "input items expects composition items on surface {}, got {other}",
                        brief(&surface_id)
                    ))),
                }
            }
            Node::CompoundTimedCall(call) => {
                let clock = call.playback_map.check(self.limits)?;
                check_end("callerStart", call.caller_start, &clock)?;
                self.check_call(node)?;
                let port = &call.output_port;
                match self.child_output(&call.definition_digest, port)? {
                    Some(picture @ RelType::Picture { .. }) => Ok(prefix_path(&picture, &call.id)),
                    Some(other) => Err(ModuleError::TypeMismatch(format!(
                        "output {} is not a picture: {other}",
                        brief(port)
                    ))),
                    None => Err(unknown("output of the definition", port)),
                }
            }
            Node::SourceVideo(video) => {
                let resource = self.resource(&video.resource_id)?;
                check_kind(resource, ResourceKind::Blob)?;
                if video.leaf_timing.points().len() > self.limits.max_curve_points {
                    return Err(ModuleError::ResourceLimit("curvePoints"));
                }
                let clock = video.leaf_timing.clock(&video.source_span);
                let clock = clock.map_err(|e| ModuleError::InvalidValue(e.to_string()))?;
                if video.module_start.0 < Time128::ZERO {
                    let why = "moduleStart is below 0".to_owned();
                    return Err(ModuleError::InvalidValue(why));
                }
                check_end("moduleStart", video.module_start, &clock)?;
                Ok(RelType::NativePicture {
                    node: video.id.clone(),
                })
            }
            other => Err(ModuleError::TypeMismatch(format!(
                "{} makes no composition item",
                other.kind_name()
            ))),
        }
    }

    /// What the inputs of a node carry, once every one is known to be what
    /// its kind takes. Each fault is looked for in all of them before the
    /// next is in any: what is not there, another type, a value that changes
    /// where one is taken, and a range that is too wide.
    fn checked_inputs(
        &mut self,
        node: &Node,
        inputs: &BTreeMap<String, Binding>,
    ) -> Result<Found, ModuleError> {
        let types = self.input_types(node, inputs)?;
        self.fit_inputs(&types)?;
        self.input_ranges(types)
    }

    /// The first step of [`Validator::checked_inputs`]: what is there.
    fn input_types<'b>(
        &mut self,
        node: &Node,
        inputs: &'b BTreeMap<String, Binding>,
    ) -> Result<Vec<Bound<'b>>, ModuleError> {
        let mut types = Vec::new();
        for input in node.kind().map_or(&[][..], |kind| kind.inputs) {
            let Some(binding) = inputs.get(input.name) else {
                continue;
            };
            let place = format!("input {}", input.name);
            let ty = self.unread_type(binding).map_err(|e| e.at(&place))?;
            types.push((input, binding, ty, place));
        }
        Ok(types)
    }

    /// [`Validator::binding_type`] that does not ask yet whether a literal
    /// colour is one at all.
    fn unread_type(&mut self, binding: &Binding) -> Result<RelType, ModuleError> {
        match binding {
            Binding::LiteralColor { .. } => Ok(RelType::Color),
            _ => self.binding_type(binding),
        }
    }

    /// The next two: types and units, and one value where one is taken.
    fn fit_inputs(&mut self, types: &[Bound]) -> Result<(), ModuleError> {
        for (input, binding, ty, place) in types {
            let (fits, changes) = match (input.takes, ty) {
                (Takes::Scalar(taken), RelType::Scalar { unit, flow, .. }) => {
                    (taken.unit.is_none_or(|taken| taken == *unit), flow.changes)
                }
                (Takes::Scalar(_), _) => (false, false),
                (Takes::Color, ty) => (*ty == RelType::Color, false),
                (_, ty) => (is_picture(ty), false),
            };
            if !fits {
                let wanted = match input.takes {
                    Takes::Scalar(taken) => taken.unit.map_or("a number", Unit::name),
                    Takes::Color => "a colour",
                    _ => "a picture",
                };
                let why = format!("{place} expects {wanted}, got {ty}");
                return Err(ModuleError::TypeMismatch(why));
            }
            if !input.admits(binding) && !changes {
                let why = format!("{place} must be a literal or parameter reference");
                return Err(ModuleError::TypeMismatch(why));
            }
        }
        for (input, binding, _, place) in types {
            if let Takes::Scalar(Numbers { fixed: true, .. }) = input.takes {
                self.keep_fixed(binding, place, WINDOW_BOUND)?;
            }
        }
        Ok(())
    }

    /// The last: the values themselves.
    fn input_ranges(&mut self, types: Vec<Bound>) -> Result<Found, ModuleError> {
        let mut found = Found::default();
        for (input, binding, ty, place) in types {
            let (
                Takes::Scalar(numbers),
                RelType::Scalar {
                    integer_only,
                    guarantee,
                    flow,
                    ..
                },
            ) = (input.takes, &ty)
            else {
                if let Takes::Color = input.takes {
                    self.binding_type(binding).map_err(|e| e.at(&place))?;
                } else {
                    found.picture = Some(ty);
                }
                continue;
            };
            if let Some(wanted) = numbers.lacks(*integer_only, *guarantee) {
                let why = format!("{place} needs {wanted}, got {ty}");
                return Err(ModuleError::InvalidValue(why));
            }
            found.flow.join(flow);
            let known = Known {
                bounds: [guarantee.lower, guarantee.upper],
                changes: flow.changes,
            };
            found.ranges.insert(input.name, known);
        }
        Ok(found)
    }

    /// A resource this definition lists.
    fn resource(&self, id: &str) -> Result<&'a ResourceDescriptor, ModuleError> {
        let resource = self.def.resources.iter().find(|r| r.id == id);
        resource.ok_or_else(|| unknown("resource", id))
    }

    /// The largest sides the surface of a picture can have, whatever a caller
    /// binds. `None` for a native picture, which is on no surface.
    fn widest(&self, picture: &RelType) -> Option<(f64, f64)> {
        let RelType::Picture { path, surface_id } = picture else {
            return None;
        };
        let mut def = self.def;
        for call in path {
            def = &self.resolver[def.node(call)?.definition_call()?.digest];
        }
        let side = |dim: &DimSource| match dim {
            DimSource::Literal { value } => Some(*value),
            DimSource::Parameter { parameter_id } => {
                match Self::param_type(def.parameter(parameter_id)?) {
                    RelType::Scalar { guarantee, .. } => guarantee.upper,
                    _ => None,
                }
            }
        };
        let surface = def.surface(surface_id)?;
        Some((side(&surface.width)?, side(&surface.height)?))
    }

    /// One scalar input's unit, integrality and both proven bounds; what it
    /// follows goes to `joined`. With `unit`, any other unit refuses.
    fn bounded_scalar(
        &mut self,
        inputs: &BTreeMap<String, Binding>,
        input: &str,
        unit: Option<Unit>,
        joined: &mut Flow,
    ) -> Result<(Unit, bool, [f64; 2]), ModuleError> {
        let (got, integer_only, guarantee, flow) =
            self.scalar_of(&inputs[input], unit, &format!("input {input}"))?;
        joined.join(&flow);
        match (guarantee.lower, guarantee.upper) {
            (Some(lower), Some(upper)) => Ok((got, integer_only, [lower, upper])),
            _ => Err(ModuleError::InvalidValue(format!(
                "input {input} needs both a lower and an upper bound"
            ))),
        }
    }

    /// The type of a binding that must be a surface this definition
    /// declares itself: not a call's, and not one passed in to it.
    fn own_surface(&mut self, binding: &Binding, input: &str) -> Result<RelType, ModuleError> {
        match self.binding_type(binding)? {
            RelType::SurfaceRef { path, surface_id } if path.is_empty() => {
                Ok(RelType::SurfaceRef { path, surface_id })
            }
            other => Err(ModuleError::TypeMismatch(format!(
                "input {} expects a surface declared here, got {other}",
                brief(input)
            ))),
        }
    }

    /// The relative type of one output of a called definition, if it has it.
    fn child_output(&mut self, digest: &str, id: &str) -> Result<Option<RelType>, ModuleError> {
        let found = self.child_info(digest)?.outputs.get(id).cloned();
        #[cfg(test)]
        OUTPUTS_COPIED.with(|copied| copied.set(copied.get() + usize::from(found.is_some())));
        Ok(found)
    }

    fn binding_type(&mut self, binding: &Binding) -> Result<RelType, ModuleError> {
        match binding {
            Binding::LiteralScalar { value, unit } => Ok(literal_type(*value, *unit)),
            Binding::LiteralColor { rgba } => {
                for c in rgba {
                    if !(0.0..=1.0).contains(c) {
                        return Err(ModuleError::InvalidValue(
                            "colour component outside 0..=1".to_owned(),
                        ));
                    }
                }
                Ok(RelType::Color)
            }
            Binding::NodeOutput { node, port } => self.node_signature(node, port),
            Binding::ParameterRef { parameter_id } => self.parameter_type(parameter_id),
        }
    }

    /// Check a binding against a scalar port target.
    fn check_scalar(
        &mut self,
        binding: &Binding,
        numbers: Numbers,
        what: &str,
    ) -> Result<(), ModuleError> {
        let (_, _, guarantee, _) = self.scalar_of(binding, numbers.unit, what)?;
        // A strictly positive port needs a *guaranteed* lower bound above
        // zero: a valid default cannot mask a declared domain that permits
        // zero or negatives.
        if numbers.above.is_some() && !guarantee.lower.is_some_and(|lower| lower > 0.0) {
            return Err(ModuleError::InvalidValue(format!(
                "{what} must be guaranteed positive"
            )));
        }
        Ok(())
    }

    /// The unit, integrality, bounds and flow of a binding that must be a
    /// scalar, and in `unit` if one is given.
    fn scalar_of(
        &mut self,
        binding: &Binding,
        unit: Option<Unit>,
        what: &str,
    ) -> Result<(Unit, bool, ScalarGuarantee, Flow), ModuleError> {
        match self.binding_type(binding).map_err(|e| e.at(what))? {
            RelType::Scalar {
                unit: got,
                integer_only,
                guarantee,
                flow,
            } => match unit.filter(|unit| *unit != got) {
                None => Ok((got, integer_only, guarantee, flow)),
                Some(unit) => Err(ModuleError::TypeMismatch(format!(
                    "{what} expects {}, got {}",
                    unit.name(),
                    got.name()
                ))),
            },
            other => Err(ModuleError::TypeMismatch(format!(
                "{what} expects a scalar, got {other}"
            ))),
        }
    }

    fn check_color(&mut self, binding: &Binding, what: &str) -> Result<(), ModuleError> {
        match self.binding_type(binding).map_err(|e| e.at(what))? {
            RelType::Color => Ok(()),
            other => Err(ModuleError::TypeMismatch(format!(
                "{what} expects a colour, got {other}"
            ))),
        }
    }

    /// A call's bindings against the parameters of what it calls.
    fn check_call(&mut self, node: &Node) -> Result<(), ModuleError> {
        let Some(call) = node.definition_call() else {
            return Ok(());
        };
        let fixed = self.child_info(call.digest)?.fixed.clone();
        let child = self.resolver.get(call.digest).expect("child checked");
        for param in &child.parameters {
            if param.ty != (ParameterType::SurfaceRef {}) {
                continue;
            }
            if call.repeat.is_none() {
                return Err(ModuleError::TypeMismatch(format!(
                    "a {} cannot bind surface parameter {}: only compound.repeat can",
                    node.kind_name(),
                    brief(&param.id)
                )));
            }
            if !call.bindings.contains_key(&param.id) {
                return Err(ModuleError::InvalidValue(format!(
                    "input {} must bind a surface",
                    brief(&param.id)
                )));
            }
        }
        for (key, binding) in call.bindings {
            let at = child.parameters.iter().position(|param| param.id == *key);
            let at = at.ok_or_else(|| unknown("parameter of the definition", key))?;
            if let Some(role) = fixed.get(&at) {
                self.keep_fixed(
                    binding,
                    &format!("input {key}: parameter {key}", key = brief(key)),
                    role,
                )?;
            }
            let target = &child.parameters[at];
            check_call_binding(self, target, binding, call.takes_node_outputs)?;
        }
        let Some((count, index)) = call.repeat else {
            return Ok(());
        };
        self.keep_fixed(count, "input count", COUNT)?;
        let param = child
            .parameter(index)
            .ok_or_else(|| unknown("index parameter of the definition", index))?;
        let ParameterType::Scalar {
            unit: Unit::Unitless,
            integer_only: true,
            min,
            max,
        } = param.ty
        else {
            return Err(ModuleError::TypeMismatch(format!(
                "index parameter {} is not a unitless integer",
                brief(index)
            )));
        };
        if call.bindings.contains_key(index) {
            return Err(ModuleError::InvalidValue(format!(
                "index parameter {} cannot also be bound",
                brief(index)
            )));
        }
        let count = call.max_count(self.def, self.resolver)?;
        let last = count.saturating_sub(1) as f64;
        if count > 0 && !(min.is_none_or(|min| min <= 0.0) && max.is_none_or(|max| max >= last)) {
            return Err(ModuleError::InvalidValue(format!(
                "index parameter {} does not admit every index from 0 to {last}",
                brief(index)
            )));
        }
        Ok(())
    }

    /// What an M1 kind checks of its own node.
    fn check_m1_node(&mut self, node: &Node) -> Result<(), ModuleError> {
        let def = self.def;
        let declared = |surface_id: &str| match def.surface(surface_id) {
            Some(_) => Ok(()),
            None => Err(unknown("surface", surface_id)),
        };
        match node {
            Node::LiteralColor { rgba, .. } => {
                if !rgba.iter().all(|c| (0.0..=1.0).contains(c)) {
                    return Err(ModuleError::InvalidValue(
                        "literal colour component outside 0..=1".to_owned(),
                    ));
                }
            }
            Node::ParameterRef { parameter_id, .. } => {
                self.parameter_type(parameter_id)?;
            }
            Node::SurfaceInput { surface_id, .. } => declared(surface_id)?,
            Node::ShapeRectangle {
                surface_id, inputs, ..
            } => {
                declared(surface_id)?;
                check_input_names(node, inputs).map_err(ModuleError::InvalidValue)?;
                let surface = self.binding_type(&inputs["surface"])?;
                check_surface(surface, surface_id, "rectangle surface")?;
                for (input, numbers) in scalar_inputs(node.kind_name()) {
                    let what = format!("rectangle {input}");
                    self.check_scalar(&inputs[input], numbers, &what)?;
                }
                self.check_color(&inputs["fill"], "rectangle fill")?;
            }
            Node::CompositeOrdered {
                surface_id,
                surface,
                items,
                ..
            } => {
                declared(surface_id)?;
                if items.is_empty() {
                    let why = "the composite has no items".to_owned();
                    return Err(ModuleError::InvalidValue(why));
                }
                check_surface(self.binding_type(surface)?, surface_id, "composite surface")?;
                for (at, item) in items.iter().enumerate() {
                    let found = match &item.picture {
                        Binding::NodeOutput { node, port } => self.signature(node, port)?,
                        other => &self.binding_type(other)?,
                    };
                    if !is_picture(found) {
                        return Err(ModuleError::TypeMismatch(format!(
                            "input items[{at}] is not a picture: {found}"
                        )));
                    }
                }
            }
            Node::CompoundCall {
                definition_digest, ..
            } => {
                if !is_hex64(definition_digest) {
                    return Err(ModuleError::InvalidValue(
                        "the pinned digest is not lower-case hex sha256".to_owned(),
                    ));
                }
                self.check_call(node)?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// Refuses all but the surface of that id this definition declares itself.
fn check_surface(got: RelType, surface_id: &str, what: &str) -> Result<(), ModuleError> {
    match got {
        RelType::SurfaceRef {
            path,
            surface_id: got,
        } if path.is_empty() && got == surface_id => Ok(()),
        other => Err(ModuleError::TypeMismatch(format!(
            "{what} expects surface {}, got {other}",
            brief(surface_id)
        ))),
    }
}

fn check_kind(resource: &ResourceDescriptor, kind: ResourceKind) -> Result<(), ModuleError> {
    if resource.kind == kind {
        return Ok(());
    }
    let wanted = match kind {
        ResourceKind::Blob => "a blob",
        ResourceKind::FontFace => "a font face",
    };
    let id = brief(&resource.id);
    let why = format!("resource {id} is not {wanted}");
    Err(ModuleError::TypeMismatch(why))
}

fn only_value_port(port: &str) -> Result<(), ModuleError> {
    if port == "value" {
        Ok(())
    } else {
        Err(ModuleError::Dangling(format!("no port {}", brief(port))))
    }
}

/// Whether `ty` can be placed or composited.
fn is_picture(ty: &RelType) -> bool {
    matches!(ty, RelType::Picture { .. } | RelType::NativePicture { .. })
}

/// A clock started at `start` must also end at a time that exists.
fn check_end(field: &str, start: WireTime, clock: &Clock) -> Result<(), ModuleError> {
    match start.0.checked_add(clock.duration()) {
        Ok(_) => Ok(()),
        Err(e) => Err(ModuleError::InvalidValue(format!(
            "{field} plus the duration: {e}"
        ))),
    }
}

fn prefix_path(ty: &RelType, call_id: &str) -> RelType {
    match ty {
        // No call can return the last four: their definitions declare a
        // surface parameter, or no output type names them.
        RelType::Scalar { .. }
        | RelType::Color
        | RelType::NativePicture { .. }
        | RelType::SurfaceParameter { .. }
        | RelType::CompositionItem { .. }
        | RelType::List(_) => ty.clone(),
        RelType::Picture { path, surface_id } => {
            let mut p = vec![call_id.to_owned()];
            p.extend(path.iter().cloned());
            RelType::Picture {
                path: p,
                surface_id: surface_id.clone(),
            }
        }
        RelType::SurfaceRef { path, surface_id } => {
            let mut p = vec![call_id.to_owned()];
            p.extend(path.iter().cloned());
            RelType::SurfaceRef {
                path: p,
                surface_id: surface_id.clone(),
            }
        }
    }
}

/// Every input its kind takes and no other, but for one it may leave out.
fn check_input_names(node: &Node, inputs: &BTreeMap<String, Binding>) -> Result<(), String> {
    let taken = node.kind().map_or(&[][..], |kind| kind.inputs);
    if let Some(key) = inputs
        .keys()
        .find(|key| taken.iter().all(|input| input.name != **key))
    {
        let names: Vec<&str> = taken.iter().map(|input| input.name).collect();
        let names = names.join(", ");
        return Err(format!(
            "unknown input {}, expected one of {names}",
            brief(key)
        ));
    }
    let missing = |input: &&kinds::Input| input.required && !inputs.contains_key(input.name);
    match taken.iter().find(missing) {
        Some(input) => Err(format!("missing required input {}", input.name)),
        None => Ok(()),
    }
}

fn check_params(def: &Definition, limits: &Limits) -> Result<(), ModuleError> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    if def.parameters.len() > limits.max_parameters {
        return Err(ModuleError::ResourceLimit("parameters"));
    }
    for p in &def.parameters {
        if !valid_id(&p.id) || !seen.insert(p.id.as_str()) {
            return Err(ModuleError::InvalidValue(format!(
                "bad or duplicate parameter id {:?}",
                brief(&p.id)
            )));
        }
        match &p.ty {
            ParameterType::Scalar {
                min,
                max,
                integer_only,
                unit,
            } => {
                if let (Some(lo), Some(hi)) = (min, max)
                    && lo > hi
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} has an empty domain",
                        brief(&p.id)
                    )));
                }
                let ParamValue::Scalar { value, unit: du } = &p.default else {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} default does not match its type",
                        brief(&p.id)
                    )));
                };
                if *du != *unit {
                    return Err(ModuleError::TypeMismatch(format!(
                        "parameter {} default unit differs",
                        brief(&p.id)
                    )));
                }
                if *integer_only && value.fract() != 0.0 {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} default is not integral",
                        brief(&p.id)
                    )));
                }
                if let Some(lo) = min
                    && value < lo
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} default below its domain",
                        brief(&p.id)
                    )));
                }
                if let Some(hi) = max
                    && value > hi
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} default above its domain",
                        brief(&p.id)
                    )));
                }
            }
            ParameterType::Color {} => match &p.default {
                ParamValue::Color { rgba } => {
                    for c in rgba {
                        if !(0.0..=1.0).contains(c) {
                            return Err(ModuleError::InvalidValue(format!(
                                "parameter {} default colour outside 0..=1",
                                brief(&p.id)
                            )));
                        }
                    }
                }
                _ => {
                    return Err(ModuleError::InvalidValue(format!(
                        "parameter {} default does not match its type",
                        brief(&p.id)
                    )));
                }
            },
            ParameterType::SurfaceDimension { min, max } => {
                let bad = |why: &str| {
                    ModuleError::InvalidValue(format!("surface parameter {}: {why}", brief(&p.id)))
                };
                if min.fract() != 0.0 || max.fract() != 0.0 {
                    return Err(bad("bounds must be integral"));
                }
                if *min < 1.0 || min > max || *max > limits.max_surface_dimension as f64 {
                    return Err(bad("domain outside positive surface bounds"));
                }
                match &p.default {
                    ParamValue::Scalar {
                        value,
                        unit: Unit::Px,
                    } if value.fract() == 0.0 && value >= min && value <= max => {}
                    _ => return Err(bad("default is not an in-domain px integer")),
                }
            }
            ParameterType::SurfaceRef {} => {
                if p.default != (ParamValue::Unbound {}) {
                    return Err(ModuleError::InvalidValue(format!(
                        "surface parameter {} must default to unbound",
                        brief(&p.id)
                    )));
                }
            }
        }
    }
    Ok(())
}

fn check_surface_dim(
    def: &Definition,
    dim: &DimSource,
    limits: &Limits,
    what: &str,
) -> Result<(), ModuleError> {
    let max = limits.max_surface_dimension as f64;
    match dim {
        DimSource::Literal { value } => {
            if value.fract() != 0.0 || *value < 1.0 || *value > max {
                return Err(ModuleError::InvalidValue(format!(
                    "{what} surface side {value} is not a positive integer within bounds"
                )));
            }
            Ok(())
        }
        DimSource::Parameter { parameter_id } => {
            let p = def
                .parameter(parameter_id)
                .ok_or_else(|| unknown("parameter", parameter_id))?;
            let ok = match &p.ty {
                ParameterType::SurfaceDimension { min, max } => {
                    *min >= 1.0 && *max <= limits.max_surface_dimension as f64
                }
                ParameterType::Scalar {
                    unit: Unit::Px,
                    integer_only: true,
                    min: Some(lo),
                    max: Some(hi),
                } => *lo >= 1.0 && *hi <= limits.max_surface_dimension as f64,
                _ => false,
            };
            if ok {
                Ok(())
            } else {
                Err(ModuleError::InvalidValue(format!(
                    "{what} surface parameter {} declared domain is not a subset of the surface bounds",
                    brief(&p.id)
                )))
            }
        }
    }
}

fn check_surfaces(def: &Definition, limits: &Limits) -> Result<(), ModuleError> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    if def.surfaces.len() > limits.max_surfaces {
        return Err(ModuleError::ResourceLimit("surfaces"));
    }
    for s in &def.surfaces {
        if !valid_id(&s.id) || !seen.insert(s.id.as_str()) {
            return Err(ModuleError::InvalidValue(format!(
                "bad or duplicate surface id {:?}",
                brief(&s.id)
            )));
        }
        for (side, what) in [(&s.width, "width"), (&s.height, "height")] {
            check_surface_dim(def, side, limits, what)
                .map_err(|e| e.at(&format!("surface {}", brief(&s.id))))?;
        }
    }
    Ok(())
}

/// Validate one resource descriptor's own rules (no uniqueness context).
pub fn validate_resource_descriptor(r: &ResourceDescriptor) -> Result<(), ModuleError> {
    if !valid_id(&r.id) || r.id.contains('/') || r.id.contains('\\') {
        return Err(ModuleError::InvalidValue(format!(
            "bad resource id {:?}",
            brief(&r.id)
        )));
    }
    if !is_hex64(&r.blob_digest) {
        return Err(ModuleError::InvalidValue(format!(
            "resource {} blob digest is not lower-case hex sha256",
            brief(&r.id)
        )));
    }
    match r.kind {
        ResourceKind::FontFace => {
            if r.face_index.is_none() {
                return Err(ModuleError::InvalidValue(format!(
                    "font resource {} names no face index",
                    brief(&r.id)
                )));
            }
        }
        ResourceKind::Blob => {
            if r.face_index.is_some() || !r.variations.is_empty() {
                return Err(ModuleError::InvalidValue(format!(
                    "non-font resource {} carries a face selection",
                    brief(&r.id)
                )));
            }
        }
    }
    if let Some(url) = &r.provenance_url
        && (url.is_empty()
            || url.trim() != url.as_str()
            || url.chars().any(char::is_control)
            || url.contains(char::is_whitespace))
    {
        return Err(ModuleError::InvalidValue(format!(
            "resource {} provenance text is malformed",
            brief(&r.id)
        )));
    }
    for (axis, value) in &r.variations {
        if !valid_id(axis) {
            return Err(ModuleError::InvalidValue(format!(
                "resource {} variation axis {:?} is malformed",
                brief(&r.id),
                brief(axis)
            )));
        }
        finite(*value, "font variation")?;
    }
    Ok(())
}

fn check_resources(def: &Definition, limits: &Limits) -> Result<(), ModuleError> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    if def.resources.len() > limits.max_resources {
        return Err(ModuleError::ResourceLimit("resources"));
    }
    for r in &def.resources {
        if !seen.insert(r.id.as_str()) {
            return Err(ModuleError::InvalidValue(format!(
                "duplicate resource id {:?}",
                brief(&r.id)
            )));
        }
        validate_resource_descriptor(r)?;
    }
    Ok(())
}

/// Whether every value of a source domain fits a child parameter.
fn param_domain_subset(source: &ParameterType, target: &ParameterType) -> bool {
    match (source, target) {
        (
            ParameterType::Scalar {
                unit: su,
                integer_only: si,
                min: smin,
                max: smax,
            },
            ParameterType::Scalar {
                unit: tu,
                integer_only: ti,
                min: tmin,
                max: tmax,
            },
        ) => {
            su == tu
                && (!ti || *si)
                && tmin.is_none_or(|lo| smin.is_some_and(|v| v >= lo))
                && tmax.is_none_or(|hi| smax.is_some_and(|v| v <= hi))
        }
        (
            ParameterType::SurfaceDimension {
                min: smin,
                max: smax,
            },
            ParameterType::SurfaceDimension {
                min: tmin,
                max: tmax,
            },
        ) => smin >= tmin && smax <= tmax,
        (
            ParameterType::Scalar {
                unit: Unit::Px,
                integer_only: true,
                min: Some(smin),
                max: Some(smax),
            },
            ParameterType::SurfaceDimension {
                min: tmin,
                max: tmax,
            },
        ) => smin >= tmin && smax <= tmax,
        (
            ParameterType::SurfaceDimension {
                min: smin,
                max: smax,
            },
            ParameterType::Scalar {
                unit: Unit::Px,
                integer_only: ti,
                min: tmin,
                max: tmax,
            },
        ) => *ti && tmin.is_none_or(|lo| *smin >= lo) && tmax.is_none_or(|hi| *smax <= hi),
        (ParameterType::Color {}, ParameterType::Color {}) => true,
        _ => false,
    }
}

/// `takes_node_outputs` as in [`DefinitionCall`].
fn check_call_binding(
    v: &mut Validator,
    target: &Parameter,
    binding: &Binding,
    takes_node_outputs: bool,
) -> Result<(), ModuleError> {
    let from_node = takes_node_outputs && matches!(binding, Binding::NodeOutput { .. });
    match &target.ty {
        ParameterType::Scalar { .. } | ParameterType::Color {} if from_node => {
            let found = v.binding_type(binding)?;
            let fits = match &found {
                RelType::Scalar {
                    unit,
                    integer_only,
                    guarantee,
                    ..
                } => {
                    let source = ParameterType::Scalar {
                        unit: *unit,
                        integer_only: *integer_only,
                        min: guarantee.lower,
                        max: guarantee.upper,
                    };
                    param_domain_subset(&source, &target.ty)
                }
                RelType::Color => target.ty == ParameterType::Color {},
                _ => false,
            };
            if fits {
                Ok(())
            } else {
                Err(ModuleError::TypeMismatch(format!(
                    "input {} takes {}, got {found}",
                    brief(&target.id),
                    Validator::param_type(target)
                )))
            }
        }
        ParameterType::SurfaceRef {} => v.own_surface(binding, &target.id).map(|_| ()),
        ParameterType::Scalar {
            unit,
            integer_only,
            min,
            max,
        } => match binding {
            Binding::LiteralScalar { value, unit: bu } => {
                if bu != unit {
                    return Err(ModuleError::TypeMismatch(format!(
                        "binding for {} has the wrong unit",
                        brief(&target.id)
                    )));
                }
                if *integer_only && value.fract() != 0.0 {
                    return Err(ModuleError::InvalidValue(format!(
                        "binding for {} is not integral",
                        brief(&target.id)
                    )));
                }
                if let Some(lo) = min
                    && value < lo
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "binding for {} below its domain",
                        brief(&target.id)
                    )));
                }
                if let Some(hi) = max
                    && value > hi
                {
                    return Err(ModuleError::InvalidValue(format!(
                        "binding for {} above its domain",
                        brief(&target.id)
                    )));
                }
                Ok(())
            }
            Binding::ParameterRef { parameter_id } => {
                let source = v
                    .def
                    .parameter(parameter_id)
                    .ok_or_else(|| unknown("parameter", parameter_id))?;
                if param_domain_subset(&source.ty, &target.ty) {
                    Ok(())
                } else {
                    Err(ModuleError::TypeMismatch(format!(
                        "parameter {} domain is not a subset of {}",
                        brief(&source.id),
                        brief(&target.id)
                    )))
                }
            }
            _ => Err(ModuleError::TypeMismatch(format!(
                "binding for {} must be a literal or parameter reference",
                brief(&target.id)
            ))),
        },
        ParameterType::Color {} => match binding {
            Binding::LiteralColor { rgba } => {
                for c in rgba {
                    if !(0.0..=1.0).contains(c) {
                        return Err(ModuleError::InvalidValue(
                            "colour binding outside 0..=1".to_owned(),
                        ));
                    }
                }
                Ok(())
            }
            Binding::ParameterRef { parameter_id } => {
                let source = v
                    .def
                    .parameter(parameter_id)
                    .ok_or_else(|| unknown("parameter", parameter_id))?;
                if matches!(source.ty, ParameterType::Color {}) {
                    Ok(())
                } else {
                    Err(ModuleError::TypeMismatch(format!(
                        "binding for {} is not a colour parameter",
                        brief(&target.id)
                    )))
                }
            }
            _ => Err(ModuleError::TypeMismatch(format!(
                "binding for {} must be a literal or parameter reference",
                brief(&target.id)
            ))),
        },
        ParameterType::SurfaceDimension { min, max } => match binding {
            Binding::LiteralScalar {
                value,
                unit: Unit::Px,
            } if value.fract() == 0.0 && value >= min && value <= max => Ok(()),
            Binding::LiteralScalar { .. } => Err(ModuleError::InvalidValue(format!(
                "binding for {} is not an in-domain px integer",
                brief(&target.id)
            ))),
            Binding::ParameterRef { parameter_id } => {
                let source = v
                    .def
                    .parameter(parameter_id)
                    .ok_or_else(|| unknown("parameter", parameter_id))?;
                if param_domain_subset(&source.ty, &target.ty) {
                    Ok(())
                } else {
                    Err(ModuleError::TypeMismatch(format!(
                        "parameter {} domain is not a subset of {}",
                        brief(&source.id),
                        brief(&target.id)
                    )))
                }
            }
            _ => Err(ModuleError::TypeMismatch(format!(
                "binding for {} must be a literal or parameter reference",
                brief(&target.id)
            ))),
        },
    }
}

/// Every node after the nodes it reads. A back-edge is a cycle even
/// though each node's own signature is shallow.
fn dependency_order(def: &Definition) -> Result<Vec<&Node>, ModuleError> {
    fn visit<'a>(
        def: &'a Definition,
        node: &'a Node,
        state: &mut BTreeMap<&'a str, bool>,
        out: &mut Vec<&'a Node>,
    ) -> Result<(), ModuleError> {
        state.insert(node.id(), false);
        for (source, _) in node.edges() {
            match (state.get(source), def.node(source)) {
                (Some(false), _) => {
                    return Err(ModuleError::Cycle(format!(
                        "node {} is reachable from itself",
                        brief(source)
                    )));
                }
                (None, Some(source)) => visit(def, source, state, out)?,
                _ => {}
            }
        }
        state.insert(node.id(), true);
        out.push(node);
        Ok(())
    }
    let mut state: BTreeMap<&str, bool> = BTreeMap::new();
    let mut out = Vec::with_capacity(def.nodes.len());
    for node in &def.nodes {
        if !state.contains_key(node.id()) {
            visit(def, node, &mut state, &mut out)?;
        }
    }
    Ok(out)
}

/// Validate one definition's own (non-closure) graph. With
/// `require_outputs`, an empty outputs list on a non-empty graph refuses.
fn validate_local(
    def: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
    children: &mut BTreeMap<String, ChildInfo>,
    require_outputs: bool,
) -> Result<ChildInfo, ModuleError> {
    #[cfg(test)]
    DEFINITIONS_CHECKED.with(|checked| checked.set(checked.get() + 1));
    def.check_versions()?;
    check_finite(def)?;
    if def.nodes.len() > limits.max_nodes {
        return Err(ModuleError::ResourceLimit("nodes"));
    }
    if def.outputs.len() > limits.max_outputs {
        return Err(ModuleError::ResourceLimit("outputs"));
    }
    check_params(def, limits)?;
    check_surfaces(def, limits)?;
    check_resources(def, limits)?;
    let mut seen_nodes: BTreeSet<&str> = BTreeSet::new();
    for node in &def.nodes {
        if !valid_id(node.id()) || !seen_nodes.insert(node.id()) {
            return Err(ModuleError::InvalidValue(format!(
                "bad or duplicate node id {:?}",
                brief(node.id())
            )));
        }
    }
    let ordered = dependency_order(def)?;
    {
        let mut v = Validator::of(def, resolver, limits, children);
        for side in def.surfaces.iter().flat_map(|s| [&s.width, &s.height]) {
            if let DimSource::Parameter { parameter_id } = side {
                let at = def.parameters.iter().position(|p| p.id == *parameter_id);
                v.fixed.extend(at.map(|at| (at, SIDE)));
            }
        }
        // Sources first, so that a long chain of these is neither a deep
        // recursion nor an error reported at its far end.
        for node in ordered {
            let of_m1 = matches!(
                node,
                Node::LiteralScalar { .. }
                    | Node::LiteralColor { .. }
                    | Node::ParameterRef { .. }
                    | Node::SurfaceInput { .. }
                    | Node::ShapeRectangle { .. }
                    | Node::CompositeOrdered { .. }
                    | Node::CompoundCall { .. }
            );
            if !of_m1 {
                v.signature(node.id(), "value")?;
            }
        }
        for node in &def.nodes {
            v.check_m1_node(node)
                .map_err(|e| e.at(&at_node(node.id())))?;
            // Force every node's signature so unconnected nodes and local
            // cycles are validated too. A call has no port of its own to
            // force: `check_call` has validated all its definition's outputs.
            if !matches!(node, Node::CompoundCall { .. }) {
                v.signature(node.id(), "value")?;
            }
        }
        // Outputs: declared types must match the producing signatures.
        let mut seen_outputs: BTreeSet<&str> = BTreeSet::new();
        let mut outputs = BTreeMap::new();
        for output in &def.outputs {
            if !valid_id(&output.id) || !seen_outputs.insert(output.id.as_str()) {
                return Err(ModuleError::InvalidValue(format!(
                    "bad or duplicate output id {:?}",
                    brief(&output.id)
                )));
            }
            let ty = v
                .node_signature(&output.node, &output.port)
                .map_err(|e| e.at(&format!("output {}", brief(&output.id))))?;
            let matches = match (&output.ty, &ty) {
                (OutputType::Scalar { unit }, RelType::Scalar { unit: got, .. }) => unit == got,
                (OutputType::Color {}, RelType::Color) => true,
                (
                    OutputType::Picture { surface_id },
                    RelType::Picture {
                        surface_id: got, ..
                    },
                ) => surface_id == got,
                (
                    OutputType::SurfaceRef { surface_id },
                    RelType::SurfaceRef {
                        surface_id: got, ..
                    },
                ) => surface_id == got,
                (
                    OutputType::CompositionItem { parameter_id },
                    RelType::CompositionItem { target },
                ) => {
                    **target
                        == RelType::SurfaceParameter {
                            parameter_id: parameter_id.clone(),
                        }
                }
                _ => false,
            };
            if !matches {
                let declared = serde_json::to_string(&output.ty).unwrap_or_default();
                return Err(ModuleError::TypeMismatch(format!(
                    "output {} declares a type its node does not produce: {}, but node {} gives {ty}",
                    brief(&output.id),
                    brief(&declared),
                    brief(&output.node)
                )));
            }
            outputs.insert(output.id.clone(), ty);
        }
        if require_outputs && def.outputs.is_empty() && !def.nodes.is_empty() {
            return Err(ModuleError::InvalidValue(
                "a non-empty graph has no outputs".to_owned(),
            ));
        }
        let (fixed, masks) = (v.fixed, v.masks);
        Ok(ChildInfo {
            outputs,
            fixed,
            masks,
        })
    }
}

/// What one call of a definition expands to.
#[derive(Clone, Copy)]
struct Expansion {
    /// Occurrences, its own included; saturating.
    size: usize,
    /// Deepest call chain below it.
    depth: usize,
}

/// Expand the pinned call graph: cycle/depth/occurrence/closure limits are
/// measured on the expansion, never on unique definitions alone, and the
/// first refusal in node order is the one reported. A definition walked
/// before only adds its known totals, so neither shared calls nor repeat
/// counts lengthen the walk.
fn expand_closure(
    root: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
) -> Result<(Vec<String>, usize, usize), ModuleError> {
    struct Walk<'a> {
        resolver: &'a BTreeMap<String, Definition>,
        limits: &'a Limits,
        path: Vec<String>,
        /// Every definition reached; `None` while it is still open.
        closure: BTreeMap<String, Option<Expansion>>,
        /// Occurrences met so far, the root included.
        occurrences: usize,
    }
    impl Walk<'_> {
        /// Meet `each` occurrences `times` over.
        fn add(&mut self, times: usize, each: usize) -> Result<(), ModuleError> {
            let added = times.checked_mul(each);
            self.occurrences = added
                .and_then(|added| self.occurrences.checked_add(added))
                .filter(|sum| *sum <= self.limits.max_expanded_occurrences)
                .ok_or(ModuleError::ResourceLimit("expandedOccurrences"))?;
            Ok(())
        }

        /// Walk the calls of `def`, itself met `times` over on this path.
        fn expand(&mut self, def: &Definition, times: usize) -> Result<Expansion, ModuleError> {
            def.check_versions()?;
            def.check_size(self.limits)?;
            // The root is on the path but is not a call.
            let depth = self.path.len();
            let mut total = Expansion { size: 1, depth: 0 };
            for node in &def.nodes {
                let Some(call) = node.definition_call() else {
                    continue;
                };
                let digest = call.digest;
                let located = |e: ModuleError| e.at(&at_node(node.id()));
                if !is_hex64(digest) {
                    return Err(located(ModuleError::InvalidValue(
                        "pinned digest is not lower-case hex sha256".to_owned(),
                    )));
                }
                if self.path.iter().any(|open| open == digest) {
                    return Err(located(ModuleError::Cycle(format!(
                        "definition {digest} calls back into its active path"
                    ))));
                }
                let child = self
                    .resolver
                    .get(digest)
                    .ok_or_else(|| ModuleError::MissingDependency(digest.to_owned()))?;
                let count = call.max_count(def, self.resolver).map_err(located)?;
                if depth > self.limits.max_depth {
                    return Err(ModuleError::ResourceLimit("depth"));
                }
                self.add(times, count)?;
                // `add` has just checked this product.
                let times = times * count;
                // One that would go too deep from here is walked again, as
                // far as the limit it meets first.
                let known = self.closure.get(digest).copied().flatten();
                let known = known.filter(|below| depth + below.depth <= self.limits.max_depth);
                let below = match known {
                    Some(below) => {
                        self.add(times, below.size - 1)?;
                        below
                    }
                    None => {
                        self.closure.insert(digest.to_owned(), None);
                        if self.closure.len() > self.limits.max_closure_definitions {
                            return Err(ModuleError::ResourceLimit("closureDefinitions"));
                        }
                        self.path.push(digest.to_owned());
                        let below = self.expand(child, times).map_err(located)?;
                        self.path.pop();
                        self.closure.insert(digest.to_owned(), Some(below));
                        below
                    }
                };
                total.depth = total.depth.max(1 + below.depth);
                let added = count.saturating_mul(below.size);
                total.size = total.size.saturating_add(added);
            }
            Ok(total)
        }
    }
    let root_digest = root.digest();
    let mut walk = Walk {
        resolver,
        limits,
        path: vec![root_digest.clone()],
        closure: BTreeMap::new(),
        occurrences: 1,
    };
    let depth = walk.expand(root, 1)?.depth;
    let mut digests = vec![root_digest];
    digests.extend(walk.closure.into_keys());
    Ok((digests, walk.occurrences, depth))
}

/// Validate a whole definition and its pinned closure against `resolver`
/// (pinned digest -> definition). All nodes count, connected or not.
pub fn validate_definition(
    definition: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
) -> Result<Validated, ModuleError> {
    validate_inner(definition, resolver, limits, true)
}

fn validate_inner(
    definition: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
    require_outputs: bool,
) -> Result<Validated, ModuleError> {
    definition.check_versions()?;
    check_finite(definition)?;
    let (closure_digests, occurrences, max_depth) = expand_closure(definition, resolver, limits)?;
    let mut children: BTreeMap<String, ChildInfo> = BTreeMap::new();
    let info = validate_local(definition, resolver, limits, &mut children, require_outputs)?;
    let digest = definition.digest();
    children.insert(digest.clone(), info);
    let masks = children.into_iter().map(|(of, info)| (of, info.masks));
    Ok(Validated {
        definition_digest: digest,
        closure_digests,
        expanded_occurrences: occurrences,
        max_depth,
        masks: masks.collect(),
    })
}

/// What the parameters of a root hold: the literal bound to each, checked as
/// one of a call, or else its default.
pub(crate) fn root_values(
    root: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
    bindings: &BTreeMap<String, Binding>,
) -> Result<Values, ModuleError> {
    let mut values = default_values(root);
    let mut children = BTreeMap::new();
    let mut v = Validator::of(root, resolver, limits, &mut children);
    for (id, binding) in bindings {
        let target = root.parameter(id).ok_or_else(|| unknown("parameter", id))?;
        let what = format!("binding for {}", brief(id));
        let value = match binding {
            Binding::LiteralScalar { value, .. } => finite(*value, &what)?.into(),
            Binding::LiteralColor { rgba } => {
                for component in rgba {
                    finite(*component, &what)?;
                }
                InputSource::Color(*rgba)
            }
            _ => {
                let why = format!("{what} must be a literal: a root has no caller");
                return Err(ModuleError::TypeMismatch(why));
            }
        };
        check_call_binding(&mut v, target, binding, false)
            .map_err(|e| e.at(&format!("parameter {}", brief(id))))?;
        values.insert(id.clone(), value);
    }
    Ok(values)
}

/// Surface identities qualified by the root digest and the stable call
/// path, with parameters substituted per call.
#[derive(Debug, Clone, PartialEq)]
pub struct QualifiedSurface {
    /// `(rootDigest, call path, local surfaceId)` joined identity, each
    /// id escaped so that one containing `/` cannot read as another path.
    pub identity: String,
    /// The definition-local surface identity.
    pub surface_id: String,
    /// The substituted width, when it resolves to a literal.
    pub width: Option<f64>,
    /// The substituted height, when it resolves to a literal.
    pub height: Option<f64>,
}

/// Every qualified surface reachable from `definition`.
pub fn qualified_surfaces(
    definition: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
) -> Result<BTreeMap<String, QualifiedSurface>, ModuleError> {
    validate_inner(definition, resolver, limits, true)?;
    fn collect(scope: &Scope, root_digest: &str, out: &mut BTreeMap<String, QualifiedSurface>) {
        let resolve = |dim: &DimSource| match dim {
            DimSource::Literal { value } => Some(*value),
            DimSource::Parameter { parameter_id } => match scope.values.get(parameter_id) {
                Some(InputSource::Scalar(source)) => source.fixed(),
                _ => None,
            },
        };
        for surface in &scope.def.surfaces {
            let identity = format!("{root_digest}/{}", scope.identity(&surface.id));
            out.insert(
                identity.clone(),
                QualifiedSurface {
                    identity,
                    surface_id: surface.id.clone(),
                    width: resolve(&surface.width),
                    height: resolve(&surface.height),
                },
            );
        }
        for child in scope.below() {
            collect(child, root_digest, out);
        }
    }
    let root =
        Scope::root(definition, resolver).map_err(|e| ModuleError::InvalidValue(e.to_string()))?;
    let mut out: BTreeMap<String, QualifiedSurface> = BTreeMap::new();
    collect(&root, &definition.digest(), &mut out);
    Ok(out)
}

/// One frozen resource: verified bytes plus the descriptor they were
/// ingested under. Publication reads only this snapshot, never a live path.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedResource {
    /// The descriptor the bytes were verified against.
    pub descriptor: ResourceDescriptor,
    /// The frozen bytes.
    pub bytes: Vec<u8>,
}

/// Immutable local resources, keyed by blob digest. Ingestion is the
/// only way in: bytes are hashed and compared with the declared digest
/// before anything is stored, so a replaced live file can never enter.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ResourceStore {
    by_digest: BTreeMap<String, VerifiedResource>,
    total_bytes: usize,
}

impl ResourceStore {
    /// An empty store.
    pub fn new() -> Self {
        ResourceStore::default()
    }

    /// Resources currently frozen.
    pub fn len(&self) -> usize {
        self.by_digest.len()
    }

    /// Whether no resource is frozen.
    pub fn is_empty(&self) -> bool {
        self.by_digest.is_empty()
    }

    /// Total frozen bytes.
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// The frozen record for a digest, if present.
    pub fn get(&self, digest: &str) -> Option<&VerifiedResource> {
        self.by_digest.get(digest)
    }

    /// Every frozen record by digest, for package building.
    pub fn snapshot(&self) -> BTreeMap<String, FrozenResource> {
        self.by_digest
            .iter()
            .map(|(digest, record)| (digest.clone(), record.clone()))
            .collect()
    }

    /// Re-hash the frozen bytes and compare with the pinned digest.
    pub fn verify(&self, digest: &str) -> bool {
        match self.by_digest.get(digest) {
            Some(record) => sha256_hex(&record.bytes) == digest,
            None => false,
        }
    }

    /// Freeze `bytes` under `descriptor`. The computed digest must equal
    /// the declared one; on any mismatch nothing is stored. Re-ingesting
    /// the same digest under a different descriptor conflicts.
    pub fn ingest(
        &mut self,
        descriptor: ResourceDescriptor,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<String, ModuleError> {
        validate_resource_descriptor(&descriptor)?;
        if bytes.len() > limits.max_resource_bytes {
            return Err(ModuleError::ResourceLimit("resourceBytes"));
        }
        let actual = sha256_hex(bytes);
        if actual != descriptor.blob_digest {
            return Err(ModuleError::AssetMismatch(format!(
                "resource {} bytes hash to {actual}, not the declared {}",
                brief(&descriptor.id),
                descriptor.blob_digest
            )));
        }
        if let Some(existing) = self.by_digest.get(&actual) {
            if existing.descriptor != descriptor {
                return Err(ModuleError::AssetMismatch(format!(
                    "resource {} already frozen under a different descriptor",
                    brief(&descriptor.id)
                )));
            }
            return Ok(actual);
        }
        if self.total_bytes + bytes.len() > limits.max_total_resource_bytes {
            return Err(ModuleError::ResourceLimit("totalResourceBytes"));
        }
        self.total_bytes += bytes.len();
        self.by_digest.insert(
            actual.clone(),
            VerifiedResource {
                descriptor,
                bytes: bytes.to_vec(),
            },
        );
        Ok(actual)
    }
}

/// What a package entry claims to be. Only `Regular` is admitted.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PackageEntryKind {
    /// A regular file.
    Regular,
    /// A symbolic link; always refused.
    Symlink,
    /// A device or other special file; always refused.
    Device,
    /// An executable entry; always refused.
    Executable,
}

/// One file a standalone package claims to carry.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PackageEntry {
    /// Package-relative name, '/'-separated, no traversal.
    pub name: String,
    /// The claimed entry kind.
    pub kind: PackageEntryKind,
    /// Hex-encoded SHA-256 of the entry bytes.
    pub digest: String,
    /// Entry size in bytes.
    pub size: u64,
}

/// Validate package staging entries: regular supported blobs only, under
/// finite count/byte limits, with no path traversal or executable names.
pub fn validate_package_entries(
    entries: &[PackageEntry],
    limits: &Limits,
) -> Result<(), ModuleError> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut total: u64 = 0;
    for entry in entries {
        let name = &entry.name;
        let bad_name = name.is_empty()
            || name.trim() != name.as_str()
            || name.starts_with('/')
            || name.starts_with('\\')
            || name.contains('\\')
            || name.chars().any(char::is_control)
            || name
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..");
        if bad_name {
            return Err(ModuleError::InvalidValue(format!(
                "package entry name {:?} is unsafe",
                brief(name)
            )));
        }
        if !seen.insert(name.as_str()) {
            return Err(ModuleError::InvalidValue(format!(
                "duplicate package entry {:?}",
                brief(name)
            )));
        }
        if entry.kind != PackageEntryKind::Regular {
            return Err(ModuleError::InvalidValue(format!(
                "package entry {:?} is not a regular file",
                brief(name)
            )));
        }
        let lower = name.to_ascii_lowercase();
        if [".exe", ".dll", ".so", ".dylib", ".sh", ".bash", ".app"]
            .iter()
            .any(|suffix| lower.ends_with(suffix))
        {
            return Err(ModuleError::InvalidValue(format!(
                "package entry {:?} looks executable",
                brief(name)
            )));
        }
        if !is_hex64(&entry.digest) {
            return Err(ModuleError::InvalidValue(format!(
                "package entry {:?} digest is not lower-case hex sha256",
                brief(name)
            )));
        }
        total += entry.size;
        if total > limits.max_package_bytes as u64 {
            return Err(ModuleError::ResourceLimit("packageBytes"));
        }
    }
    Ok(())
}

/// A frozen resource value: verified bytes under its descriptor.
pub type FrozenResource = VerifiedResource;

/// Freeze bytes under a freshly built descriptor. The blob digest is
/// computed from the bytes, so the identity can never claim other bytes.
/// The bytes are copied; later mutation of the caller's buffer (or a
/// live path behind it) cannot change the frozen identity.
pub fn freeze_resource(
    id: &str,
    bytes: &[u8],
    kind: ResourceKind,
    packing: Packing,
    face_index: Option<u32>,
    variations: BTreeMap<String, f64>,
    provenance_url: Option<String>,
    limits: &Limits,
) -> Result<FrozenResource, ModuleError> {
    if bytes.len() > limits.max_resource_bytes {
        return Err(ModuleError::ResourceLimit("resourceBytes"));
    }
    let descriptor = ResourceDescriptor {
        id: id.to_owned(),
        blob_digest: sha256_hex(bytes),
        kind,
        packing,
        provenance_url,
        face_index,
        variations,
    };
    validate_resource_descriptor(&descriptor)?;
    Ok(FrozenResource {
        descriptor,
        bytes: bytes.to_vec(),
    })
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn hex_decode(text: &str) -> Result<Vec<u8>, ModuleError> {
    let raw = text.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return Err(ModuleError::InvalidDefinition(
            "odd-length hex bytes".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let digit = |b: u8| -> Result<u8, ModuleError> {
        (b as char)
            .to_digit(16)
            .map(|d| d as u8)
            .ok_or_else(|| ModuleError::InvalidDefinition("bad hex byte".to_owned()))
    };
    for pair in raw.as_chunks::<2>().0 {
        out.push(digit(pair[0])? * 16 + digit(pair[1])?);
    }
    Ok(out)
}

/// A standalone module package: one definition, its pinned closure and
/// the frozen resource bytes, as a single strict JSON text.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Package {
    /// The package text.
    pub text: String,
}

/// A parsed standalone package.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedPackage {
    /// The root definition.
    pub definition: Definition,
    /// Pinned closure definitions by digest (excluding the root).
    pub closure: BTreeMap<String, Definition>,
    /// Frozen resources by blob digest.
    pub resources: BTreeMap<String, FrozenResource>,
}

/// Build a standalone package. Every definition in the closure and every
/// referenced resource must be present, frozen and packable; a denied or
/// missing resource refuses the whole package.
pub fn build_package(
    definition: &Definition,
    resolver: &BTreeMap<String, Definition>,
    frozen: &BTreeMap<String, FrozenResource>,
    limits: &Limits,
) -> Result<Package, ModuleError> {
    let validated = validate_definition(definition, resolver, limits)?;
    // Collect descriptors across the closure; conflicting claims refuse.
    let mut wanted: BTreeMap<String, ResourceDescriptor> = BTreeMap::new();
    let mut all_defs: Vec<&Definition> = vec![definition];
    for digest in &validated.closure_digests[1..] {
        all_defs.push(
            resolver
                .get(digest)
                .ok_or_else(|| ModuleError::MissingDependency(digest.clone()))?,
        );
    }
    for def in &all_defs {
        for resource in &def.resources {
            match wanted.get(&resource.blob_digest) {
                Some(existing) if existing != resource => {
                    return Err(ModuleError::AssetMismatch(format!(
                        "resource {} claimed twice with different descriptors",
                        brief(&resource.id)
                    )));
                }
                _ => {
                    wanted.insert(resource.blob_digest.clone(), resource.clone());
                }
            }
        }
    }
    let mut resource_entries: Vec<serde_json::Value> = Vec::new();
    for (digest, descriptor) in &wanted {
        let record = frozen
            .get(digest)
            .ok_or_else(|| ModuleError::MissingDependency(digest.clone()))?;
        if record.descriptor != *descriptor {
            return Err(ModuleError::AssetMismatch(format!(
                "resource {} frozen bytes claim a different descriptor",
                brief(&descriptor.id)
            )));
        }
        if descriptor.packing != Packing::Allowed {
            return Err(ModuleError::ScopeViolation);
        }
        if sha256_hex(&record.bytes) != *digest {
            return Err(ModuleError::AssetMismatch(format!(
                "resource {} frozen bytes no longer hash to their digest",
                brief(&descriptor.id)
            )));
        }
        if record.bytes.len() > limits.max_resource_bytes {
            return Err(ModuleError::ResourceLimit("resourceBytes"));
        }
        resource_entries.push(serde_json::json!({
            "descriptor": serde_json::to_value(descriptor).expect("descriptor serializes"),
            "bytesHex": hex_encode(&record.bytes),
        }));
    }
    let closure_values: Vec<serde_json::Value> = all_defs[1..]
        .iter()
        .map(|d| serde_json::to_value(*d).expect("definition serializes"))
        .collect();
    let value = serde_json::json!({
        "schemaVersion": SCHEMA_VERSION,
        "requiredFeatures": [],
        "definition": serde_json::to_value(definition).expect("definition serializes"),
        "closure": closure_values,
        "resources": resource_entries,
    });
    let text = serde_json::to_string(&value).expect("package serializes");
    if text.len() > limits.max_package_bytes {
        return Err(ModuleError::ResourceLimit("packageBytes"));
    }
    Ok(Package { text })
}

/// Parse a standalone package strictly: duplicate keys, unknown fields,
/// unsupported versions/features, traversal ids and digest mismatches
/// refuse the whole package.
pub fn parse_package(text: &str, limits: &Limits) -> Result<ParsedPackage, ModuleError> {
    if text.len() > limits.max_package_bytes {
        return Err(ModuleError::ResourceLimit("packageBytes"));
    }
    reject_duplicate_keys(text)?;
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| ModuleError::InvalidDefinition(e.to_string()))?;
    let obj = value
        .as_object()
        .ok_or_else(|| ModuleError::InvalidDefinition("package is not an object".to_owned()))?;
    let allowed = [
        "schemaVersion",
        "requiredFeatures",
        "definition",
        "closure",
        "resources",
    ];
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ModuleError::InvalidDefinition(format!(
                "unknown package field {}",
                brief(key)
            )));
        }
    }
    let version = member(obj, "schemaVersion", "a whole number", Value::as_u64)?;
    if version != u64::from(SCHEMA_VERSION) {
        return Err(ModuleError::version(version));
    }
    let features = member(obj, "requiredFeatures", "an array", Value::as_array)?;
    if let Some(feature) = features.first() {
        let what = match typed(feature, "requiredFeatures[0]", "a string", Value::as_str)? {
            "execution" => "execution",
            _ => "required feature",
        };
        return Err(ModuleError::UnsupportedCapability(what.to_owned()));
    }
    let parse_one = |v: &serde_json::Value| -> Result<Definition, ModuleError> {
        let text =
            serde_json::to_string(v).map_err(|e| ModuleError::InvalidDefinition(e.to_string()))?;
        parse_definition(&text, limits)
    };
    let definition = parse_one(
        obj.get("definition")
            .ok_or_else(|| ModuleError::InvalidDefinition("missing definition".to_owned()))?,
    )?;
    // Only these two may be left out.
    let list = |name: &str| match obj.contains_key(name) {
        true => member(obj, name, "an array", Value::as_array).map(Vec::as_slice),
        false => Ok(&[][..]),
    };
    let mut closure: BTreeMap<String, Definition> = BTreeMap::new();
    for (at, item) in list("closure")?.iter().enumerate() {
        typed(
            item,
            &format!("closure[{at}]"),
            "an object",
            Value::as_object,
        )?;
        let def = parse_one(item)?;
        closure.insert(def.digest(), def);
    }
    let mut resources: BTreeMap<String, FrozenResource> = BTreeMap::new();
    for (at, item) in list("resources")?.iter().enumerate() {
        let place = format!("resources[{at}]");
        let entry = typed(item, &place, "an object", Value::as_object)?;
        for key in entry.keys() {
            if !["descriptor", "bytesHex"].contains(&key.as_str()) {
                return Err(ModuleError::InvalidDefinition(format!(
                    "unknown resource entry field {}",
                    brief(key)
                )));
            }
        }
        let descriptor = member(entry, "descriptor", "an object", Some)
            .and_then(decode::descriptor)
            .map_err(|e| e.at(&place))?;
        validate_resource_descriptor(&descriptor)?;
        if descriptor.packing != Packing::Allowed {
            return Err(ModuleError::ScopeViolation);
        }
        let bytes_hex =
            member(entry, "bytesHex", "a string", Value::as_str).map_err(|e| e.at(&place))?;
        if bytes_hex.len() / 2 > limits.max_resource_bytes {
            return Err(ModuleError::ResourceLimit("resourceBytes"));
        }
        let bytes = hex_decode(bytes_hex)?;
        if sha256_hex(&bytes) != descriptor.blob_digest {
            return Err(ModuleError::AssetMismatch(format!(
                "resource {} bytes do not hash to their descriptor",
                brief(&descriptor.id)
            )));
        }
        if resources.contains_key(&descriptor.blob_digest) {
            return Err(ModuleError::AssetMismatch(format!(
                "resource {} appears twice",
                brief(&descriptor.id)
            )));
        }
        resources.insert(
            descriptor.blob_digest.clone(),
            FrozenResource { descriptor, bytes },
        );
    }
    // Every resource the definitions claim must be present as a frozen
    // entry under the identical descriptor, and packable.
    for def in std::iter::once(&definition).chain(closure.values()) {
        for resource in &def.resources {
            let entry = resources
                .get(&resource.blob_digest)
                .ok_or_else(|| ModuleError::MissingDependency(resource.blob_digest.clone()))?;
            if entry.descriptor != *resource {
                return Err(ModuleError::AssetMismatch(format!(
                    "resource {} package entry differs from its definition",
                    brief(&resource.id)
                )));
            }
        }
    }
    // The whole graph must still validate against its own closure.
    validate_definition(&definition, &closure, limits)?;
    Ok(ParsedPackage {
        definition,
        closure,
        resources,
    })
}

/// A caller-bound immutable snapshot identity: authority, epoch,
/// principal and graph digest. It is not a mutable working alias.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftHandle {
    /// The workspace authority this snapshot belongs to.
    pub authority: crate::authority::AuthorityId,
    /// The workspace epoch it was created in.
    pub epoch: crate::authority::Epoch,
    /// The principal that owns the snapshot.
    pub principal: crate::authority::Principal,
    /// The canonical graph digest it binds.
    pub digest: String,
    /// Snapshot-local sequence; never reused inside an epoch.
    pub seq: u64,
}

/// A sharing grant on one snapshot. Grants are not part of the graph
/// digest, and `Copy` never expands resource or publication rights.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    /// Read the snapshot content.
    Read,
    /// Copy it into a new privately owned snapshot.
    Copy,
}

/// One generic graph-edit operation. A batch applies in staging first;
/// only a fully valid final graph becomes a snapshot.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(rename = "EditOp"))]
#[serde(remote = "Self")]
pub enum EditOp {
    /// Declare a surface.
    AddSurface(SurfaceDecl),
    /// Declare a parameter.
    AddParameter(Parameter),
    /// Add a node (its inputs may be bound by later ops in the batch).
    AddNode(Node),
    /// Remove a node by identity.
    RemoveNode(String),
    /// Bind (or rebind) one input port, parameter binding or call binding.
    BindInput {
        /// Target node identity.
        node: String,
        /// Input name (`surface` on a composite sets its surface binding,
        /// `items` its list, and `count` on a repeat its count).
        input: String,
        /// The binding to install.
        binding: Binding,
    },
    /// Remove one input binding; final validation then decides.
    UnbindInput {
        /// Target node identity.
        node: String,
        /// Input name to remove.
        input: String,
    },
    /// Append one ordered output.
    AddOutput(OutputDecl),
    /// Remove one output by identity.
    RemoveOutput(String),
    /// Replace the output order; must be a permutation of current ids.
    SetOutputOrder(Vec<String>),
    /// Declare one resource identity.
    AddResource(ResourceDescriptor),
}

#[derive(Clone)]
struct Snapshot {
    handle: DraftHandle,
    definition: Definition,
    expires_at: u64,
    access: BTreeMap<crate::authority::Principal, BTreeSet<Access>>,
}

/// A private immutable-draft workspace for one authority and epoch.
///
/// Drafts are snapshots: `transform` never mutates its input handle.
/// Sharing is explicit per snapshot. Publication, the ledger and the
/// store live on this same authority so commit and revocation serialize
/// here. Nothing here writes a Project document.
#[derive(Clone)]
pub struct Workspace {
    authority: crate::authority::AuthorityId,
    epoch: crate::authority::Epoch,
    limits: Limits,
    now: u64,
    next_seq: u64,
    snapshots: BTreeMap<u64, Snapshot>,
    resources: ResourceStore,
    /// Principals allowed to create/transform/publish (mutation grant).
    mutation_grants: BTreeSet<crate::authority::Principal>,
    /// Published records by digest; the single visible commit point.
    published: BTreeMap<String, PublishedRecord>,
    /// Who published each of them first. It is kept apart, as a record is
    /// handed to all of its readers.
    publishers: BTreeMap<String, crate::authority::Principal>,
    /// Scoped labels: (scope, label) -> definition digest.
    labels: BTreeMap<(String, String), String>,
    /// Operation ledger keyed by (principal, operation id) in this epoch.
    ledger: BTreeMap<(crate::authority::Principal, String), LedgerEntry>,
    revoked_tasks: BTreeSet<String>,
    dependency_rights: BTreeMap<(crate::authority::Principal, String), DependencyRights>,
    staging: BTreeMap<String, PreparedPublish>,
    /// Test-only fault injection: fail the next commit before the record.
    inject_store_fault: bool,
}

/// One committed publication record: definition, closure, resources,
/// ACL association and scoped label installed atomically.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublishedRecord {
    /// The published definition digest.
    pub definition_digest: String,
    /// The definition itself.
    pub definition: Definition,
    /// The full pinned closure by digest.
    pub closure: BTreeMap<String, Definition>,
    /// Frozen resource bytes by blob digest (descriptor + bytes).
    pub resources: BTreeMap<String, FrozenResource>,
    /// Principals allowed to read this record.
    pub acl: BTreeSet<crate::authority::Principal>,
    /// Publication scope namespace.
    pub scope: String,
    /// Scoped label.
    pub label: String,
    /// Operation that committed it.
    pub operation_id: String,
}

/// A minimal committed outcome; contains no snapshot or asset content.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PublishReceipt {
    /// The operation identity.
    pub operation_id: String,
    /// The published definition digest.
    pub definition_digest: String,
    /// Publication scope namespace.
    pub scope: String,
    /// Scoped label.
    pub label: String,
    /// Validation evidence fingerprint the commit was rechecked against.
    pub evidence_digest: String,
}

/// One ledger entry: the canonical intent digest and its outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgerEntry {
    /// Canonical intent digest (kind, base digest, fingerprints, target).
    pub intent_digest: String,
    /// The outcome receipt, when committed.
    pub receipt: Option<PublishReceipt>,
    /// Whether the operation was cancelled before commit.
    pub cancelled: bool,
}

/// A staged publication prepared against one exact snapshot.
#[derive(Debug, Clone)]
pub struct PreparedPublish {
    /// Operation identity.
    pub operation_id: String,
    /// Staging key.
    pub staging_id: String,
    /// Preparer principal.
    pub principal: crate::authority::Principal,
    /// Snapshot seq being published.
    pub snapshot_seq: u64,
    /// Task grant it runs under, if any.
    pub task_id: Option<String>,
    /// Tick at which staging expires.
    pub expires_at: u64,
    /// Snapshot graph digest being published.
    pub handle_digest: String,
    /// Staged definition clone (bounded by the staging limits).
    pub definition: Definition,
    /// Evidence the staging was prepared against.
    pub evidence: ValidationEvidence,
    /// Publication target.
    pub target: PublishTarget,
    /// Resolver merged at prepare time.
    pub resolver: BTreeMap<String, Definition>,
    /// Canonical intent digest for ledger comparison.
    pub intent_digest: String,
    /// Set by `cancel_operation` on the staged entry itself, so the
    /// cancellation holds even when the ledger has no capacity left to
    /// record it.
    pub cancelled: bool,
}

impl Workspace {
    /// A workspace for one authority life.
    pub fn new(authority: impl Into<String>, epoch: u64, limits: Limits) -> Self {
        Workspace {
            authority: crate::authority::AuthorityId(authority.into()),
            epoch: crate::authority::Epoch(epoch),
            limits,
            now: 0,
            next_seq: 1,
            snapshots: BTreeMap::new(),
            resources: ResourceStore::new(),
            mutation_grants: BTreeSet::new(),
            published: BTreeMap::new(),
            publishers: BTreeMap::new(),
            labels: BTreeMap::new(),
            ledger: BTreeMap::new(),
            revoked_tasks: BTreeSet::new(),
            dependency_rights: BTreeMap::new(),
            staging: BTreeMap::new(),
            inject_store_fault: false,
        }
    }

    /// The workspace authority identity.
    pub fn authority(&self) -> &crate::authority::AuthorityId {
        &self.authority
    }

    /// The current workspace epoch.
    pub fn epoch(&self) -> crate::authority::Epoch {
        self.epoch
    }

    /// The configured limits.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The current logical tick.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Advance the logical clock (expiry is evaluated by `expire_drafts`).
    pub fn advance_time(&mut self, ticks: u64) {
        self.now = self.now.saturating_add(ticks);
    }

    /// Retained snapshots.
    pub fn draft_count(&self) -> usize {
        self.snapshots.len()
    }

    /// Retained prepared stagings (bounded; they consume quota).
    pub fn staging_count(&self) -> usize {
        self.staging.len()
    }

    /// The frozen resource store backing publication.
    pub fn resources(&self) -> &ResourceStore {
        &self.resources
    }

    /// The frozen resource store backing publication.
    pub fn resources_mut(&mut self) -> &mut ResourceStore {
        &mut self.resources
    }

    /// Grant (or, with `false`, revoke) one principal's mutation rights:
    /// create/transform/publish. Receipt reads never need this grant.
    pub fn set_mutation_grant(&mut self, principal: crate::authority::Principal, allowed: bool) {
        if allowed {
            self.mutation_grants.insert(principal);
        } else {
            self.mutation_grants.remove(&principal);
        }
    }

    fn require_mutation(&self, principal: &crate::authority::Principal) -> Result<(), ModuleError> {
        if principal.is_owner() || self.mutation_grants.contains(principal) {
            Ok(())
        } else {
            Err(ModuleError::ScopeViolation)
        }
    }

    fn insert_snapshot(
        &mut self,
        owner: crate::authority::Principal,
        definition: Definition,
    ) -> Result<DraftHandle, ModuleError> {
        if self.snapshots.len() >= self.limits.max_snapshots {
            return Err(ModuleError::ResourceLimit("snapshots"));
        }
        definition.check_size(&self.limits)?;
        let seq = self.next_seq;
        self.next_seq += 1;
        let handle = DraftHandle {
            authority: self.authority.clone(),
            epoch: self.epoch,
            principal: owner,
            digest: definition.digest(),
            seq,
        };
        let expires_at = self.now.saturating_add(self.limits.ttl_ticks);
        self.snapshots.insert(
            seq,
            Snapshot {
                handle: handle.clone(),
                definition,
                expires_at,
                access: BTreeMap::new(),
            },
        );
        Ok(handle)
    }

    fn snapshot_for<'a>(&'a self, handle: &DraftHandle) -> Result<&'a Snapshot, ModuleError> {
        if handle.epoch != self.epoch || handle.authority != self.authority {
            return Err(ModuleError::SessionChanged);
        }
        match self.snapshots.get(&handle.seq) {
            Some(snap)
                if snap.handle.digest == handle.digest
                    && snap.handle.principal == handle.principal =>
            {
                Ok(snap)
            }
            _ => Err(ModuleError::NotReadable),
        }
    }

    /// Create one immutable draft snapshot. An empty graph is legal;
    /// a non-empty graph must validate exactly.
    pub fn create_draft(
        &mut self,
        principal: &crate::authority::Principal,
        definition: &Definition,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<DraftHandle, ModuleError> {
        self.require_mutation(principal)?;
        let merged = self.merged_resolver(principal, resolver);
        validate_inner(definition, &merged, &self.limits, true)?;
        self.insert_snapshot(principal.clone(), definition.clone())
    }

    /// Read one snapshot by handle. The owner always may; others need a
    /// Read grant. A mismatched handle reads nothing.
    pub fn read_draft(
        &self,
        handle: &DraftHandle,
        principal: &crate::authority::Principal,
    ) -> Result<Definition, ModuleError> {
        let snap = self.snapshot_for(handle)?;
        if snap.handle.principal == *principal
            || snap
                .access
                .get(principal)
                .is_some_and(|set| set.contains(&Access::Read))
        {
            Ok(snap.definition.clone())
        } else {
            Err(ModuleError::ScopeViolation)
        }
    }

    /// Read by digest, probing-safe: unknown and unreadable digests are
    /// the same answer.
    pub fn read_by_digest(
        &self,
        principal: &crate::authority::Principal,
        digest: &str,
    ) -> Result<Definition, ModuleError> {
        for snap in self.snapshots.values() {
            if snap.handle.digest == digest
                && (snap.handle.principal == *principal
                    || snap.access.get(principal).is_some_and(|set| {
                        set.contains(&Access::Read) || set.contains(&Access::Copy)
                    }))
            {
                return Ok(snap.definition.clone());
            }
        }
        Err(ModuleError::NotReadable)
    }

    /// Grant one snapshot access. Only the owner shares its own draft.
    pub fn share(
        &mut self,
        handle: &DraftHandle,
        from: &crate::authority::Principal,
        to: crate::authority::Principal,
        access: Access,
    ) -> Result<(), ModuleError> {
        let snap = self.snapshot_for(handle)?;
        if snap.handle.principal != *from {
            return Err(ModuleError::ScopeViolation);
        }
        let seq = handle.seq;
        self.snapshots
            .get_mut(&seq)
            .expect("snapshot checked")
            .access
            .entry(to)
            .or_default()
            .insert(access);
        Ok(())
    }

    /// Copy one snapshot into the recipient's own private snapshot.
    /// The copy carries the same graph digest but no expanded rights:
    /// resource and publication permissions are rechecked at publish.
    pub fn copy_draft(
        &mut self,
        handle: &DraftHandle,
        from: &crate::authority::Principal,
        to: &crate::authority::Principal,
    ) -> Result<DraftHandle, ModuleError> {
        let snap = self.snapshot_for(handle)?;
        let allowed = snap.handle.principal == *from
            || snap
                .access
                .get(from)
                .is_some_and(|set| set.contains(&Access::Copy));
        if !allowed {
            return Err(ModuleError::ScopeViolation);
        }
        let definition = snap.definition.clone();
        self.insert_snapshot(to.clone(), definition)
    }

    /// Apply one bounded edit batch atomically: ops are checked against
    /// staging syntax/scope as they apply, the final graph must validate
    /// exactly, and only then is a new snapshot exposed. The input
    /// snapshot never changes.
    pub fn transform(
        &mut self,
        principal: &crate::authority::Principal,
        handle: &DraftHandle,
        ops: Vec<EditOp>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<DraftHandle, ModuleError> {
        self.require_mutation(principal)?;
        let snap = self.snapshot_for(handle)?;
        if snap.handle.principal != *principal {
            return Err(ModuleError::ScopeViolation);
        }
        if ops.len() > self.limits.max_edits() {
            return Err(ModuleError::ResourceLimit("editBatch"));
        }
        let mut staging = snap.definition.clone();
        for op in &ops {
            apply_edit_op(&mut staging, op)?;
        }
        let merged = self.merged_resolver(principal, resolver);
        if staging.is_empty() {
            // An empty result is a legal draft, publishable by nobody.
        } else {
            validate_inner(&staging, &merged, &self.limits, true)?;
        }
        self.insert_snapshot(principal.clone(), staging)
    }

    /// Expire drafts and stagings past their TTL. Published records and
    /// their closure pins are never expired here.
    pub fn expire_drafts(&mut self) {
        let now = self.now;
        self.snapshots.retain(|_, snap| snap.expires_at > now);
        self.staging.retain(|_, prep| prep.expires_at > now);
    }
}

fn apply_edit_op(def: &mut Definition, op: &EditOp) -> Result<(), ModuleError> {
    match op {
        EditOp::AddSurface(surface) => {
            if def.surface(&surface.id).is_some() {
                return Err(ModuleError::InvalidValue(format!(
                    "surface {} already declared",
                    brief(&surface.id)
                )));
            }
            def.surfaces.push(surface.clone());
        }
        EditOp::AddParameter(param) => {
            if def.parameter(&param.id).is_some() {
                return Err(ModuleError::InvalidValue(format!(
                    "parameter {} already declared",
                    brief(&param.id)
                )));
            }
            def.parameters.push(param.clone());
        }
        EditOp::AddNode(node) => {
            node.check_version()?;
            if def.node(node.id()).is_some() {
                return Err(ModuleError::InvalidValue(format!(
                    "node {} already exists",
                    brief(node.id())
                )));
            }
            def.nodes.push(node.clone());
        }
        EditOp::RemoveNode(id) => {
            let before = def.nodes.len();
            def.nodes.retain(|n| n.id() != id.as_str());
            if def.nodes.len() == before {
                return Err(unknown("node", id));
            }
        }
        EditOp::BindInput {
            node,
            input,
            binding,
        } => {
            let target = def
                .nodes
                .iter_mut()
                .find(|n| n.id() == node.as_str())
                .ok_or_else(|| unknown("node", node))?;
            match target {
                Node::ShapeRectangle { inputs, .. }
                | Node::ScalarMulAdd { inputs, .. }
                | Node::PicturePlace { inputs, .. }
                | Node::ScalarCurve { inputs, .. }
                | Node::PhaseStagger { inputs, .. }
                | Node::VisibilityWindow { inputs, .. }
                | Node::PictureOpacity { inputs, .. }
                | Node::PictureShapeMask(PictureMask { inputs, .. })
                | Node::MotionBlur { inputs, .. } => {
                    inputs.insert(input.clone(), binding.clone());
                }
                Node::CompositeOrdered { surface, .. }
                | Node::CompositeList { surface, .. }
                | Node::TextBasic(TextBasic { surface, .. })
                    if input == "surface" =>
                {
                    *surface = binding.clone();
                }
                Node::TextBasic(text) => {
                    text.inputs.insert(input.clone(), binding.clone());
                }
                Node::CompositeList { items, .. } if input == "items" => {
                    *items = binding.clone();
                }
                Node::CompoundRepeat { count, .. } if input == "count" => {
                    *count = binding.clone();
                }
                Node::CompoundCall { bindings, .. }
                | Node::CompoundRepeat { bindings, .. }
                | Node::CompoundTimedCall(TimedCall { bindings, .. }) => {
                    bindings.insert(input.clone(), binding.clone());
                }
                _ => {
                    return Err(ModuleError::InvalidValue(format!(
                        "node {node} takes no bindable input {input}",
                        node = brief(node),
                        input = brief(input)
                    )));
                }
            }
        }
        EditOp::UnbindInput { node, input } => {
            let target = def
                .nodes
                .iter_mut()
                .find(|n| n.id() == node.as_str())
                .ok_or_else(|| unknown("node", node))?;
            match target {
                Node::ShapeRectangle { inputs, .. } => {
                    inputs.remove(input);
                }
                Node::ScalarCurve { inputs, .. } | Node::VisibilityWindow { inputs, .. }
                    if input == "phase" =>
                {
                    inputs.remove(input);
                }
                Node::CompoundCall { bindings, .. }
                | Node::CompoundTimedCall(TimedCall { bindings, .. }) => {
                    bindings.remove(input);
                }
                Node::CompoundRepeat { bindings, .. } if input != "count" => {
                    bindings.remove(input);
                }
                _ => {
                    return Err(ModuleError::InvalidValue(format!(
                        "node {node} takes no unbindable input {input}",
                        node = brief(node),
                        input = brief(input)
                    )));
                }
            }
        }
        EditOp::AddOutput(output) => {
            if def.outputs.iter().any(|o| o.id == output.id) {
                return Err(ModuleError::InvalidValue(format!(
                    "output {} already declared",
                    brief(&output.id)
                )));
            }
            if def.node(&output.node).is_none() {
                return Err(ModuleError::Dangling(format!(
                    "output {} names unknown node {}",
                    brief(&output.id),
                    brief(&output.node)
                )));
            }
            def.outputs.push(output.clone());
        }
        EditOp::RemoveOutput(id) => {
            let before = def.outputs.len();
            def.outputs.retain(|o| &o.id != id);
            if def.outputs.len() == before {
                return Err(unknown("output", id));
            }
        }
        EditOp::SetOutputOrder(order) => {
            let mut current: Vec<String> = def.outputs.iter().map(|o| o.id.clone()).collect();
            let mut wanted = order.clone();
            current.sort();
            wanted.sort();
            if current != wanted {
                return Err(ModuleError::InvalidValue(
                    "output order must be a permutation of current outputs".to_owned(),
                ));
            }
            let mut by_id: BTreeMap<String, OutputDecl> =
                def.outputs.drain(..).map(|o| (o.id.clone(), o)).collect();
            def.outputs = order
                .iter()
                .map(|id| by_id.remove(id).expect("permutation"))
                .collect();
        }
        EditOp::AddResource(resource) => {
            if def.resources.iter().any(|r| r.id == resource.id) {
                return Err(ModuleError::InvalidValue(format!(
                    "resource {} already declared",
                    brief(&resource.id)
                )));
            }
            def.resources.push(resource.clone());
        }
    }
    Ok(())
}

/// One registry entry as discovered: authorable is not executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    /// Registry kind name.
    pub kind: String,
    /// Registry version.
    pub version: u32,
    /// Whether authors may write this node in M1.
    pub authorable: bool,
    /// Whether this build can evaluate it. Always false in M1.
    pub executable: bool,
}

/// The fixed registry index: every kind is authorable, none executable.
pub fn registry_index() -> Vec<RegistryEntry> {
    kinds::KINDS
        .iter()
        .map(|kind| RegistryEntry {
            kind: kind.name.to_owned(),
            version: kind.version,
            authorable: true,
            executable: false,
        })
        .collect()
}

/// Fingerprint of the registry the validation ran against.
pub fn registry_fingerprint() -> String {
    let mut text = String::from("creation-module-registry/v1\n");
    for entry in registry_index() {
        text.push_str(&format!("{}@{}\n", entry.kind, entry.version));
    }
    sha256_hex(text.as_bytes())
}

/// Exact validation evidence bound to one graph, registry, closure and
/// resource set. Publication recomputes it; a caller-supplied copy that
/// no longer matches is refused, never trusted.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationEvidence {
    /// The definition digest validated.
    pub definition_digest: String,
    /// Registry fingerprint at validation time.
    pub registry_fingerprint: String,
    /// Pinned closure fingerprint at validation time.
    pub closure_fingerprint: String,
    /// Resource descriptor fingerprint at validation time.
    pub resource_fingerprint: String,
}

impl ValidationEvidence {
    /// One digest over all four fields, for receipts.
    pub fn evidence_digest(&self) -> String {
        sha256_hex(
            format!(
                "{}\n{}\n{}\n{}",
                self.definition_digest,
                self.registry_fingerprint,
                self.closure_fingerprint,
                self.resource_fingerprint
            )
            .as_bytes(),
        )
    }
}

/// Where one exact graph may go: scoped label plus target audience ACL.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PublishTarget {
    /// The namespace `label` is a name in. It says not who can read the
    /// record; `audience` does.
    pub scope: String,
    /// A name for the definition; within its scope it stays with one digest.
    pub label: String,
    /// Who can read the published record: `"owner"`, which is whoever calls
    /// over MCP, or `{"delegated": "<grant id>"}`. Each of them has to be in
    /// the audience of every definition called, directly or further down;
    /// those have to be published before, and by the same caller. Leave the
    /// caller out, and nothing they publish can call this one.
    pub audience: BTreeSet<crate::authority::Principal>,
}

/// Rights one principal holds over one dependency definition. Reading a
/// draft grants neither field; redistribution is per audience scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyRights {
    /// May use the definition inside a closure at all.
    pub can_read_use: bool,
    /// Scopes this principal may redistribute the definition into.
    pub redistribute_to: BTreeSet<String>,
}

fn resource_fingerprint(
    def: &Definition,
    resolver: &BTreeMap<String, Definition>,
    closure_digests: &[String],
) -> Result<String, ModuleError> {
    let mut lines: Vec<String> = Vec::new();
    let mut defs: Vec<&Definition> = vec![def];
    for digest in &closure_digests[1..] {
        defs.push(
            resolver
                .get(digest)
                .ok_or_else(|| ModuleError::MissingDependency(digest.clone()))?,
        );
    }
    for d in defs {
        for r in &d.resources {
            lines.push(format!(
                "{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}",
                r.id,
                r.blob_digest,
                r.kind,
                r.packing,
                r.face_index,
                r.provenance_url,
                r.variations
            ));
        }
    }
    lines.sort();
    lines.dedup();
    Ok(sha256_hex(lines.join("\n").as_bytes()))
}

fn evidence_for(
    def: &Definition,
    resolver: &BTreeMap<String, Definition>,
    limits: &Limits,
) -> Result<ValidationEvidence, ModuleError> {
    let validated = validate_definition(def, resolver, limits)?;
    let closure_fingerprint = sha256_hex(validated.closure_digests.join("\n").as_bytes());
    let resource_fingerprint = resource_fingerprint(def, resolver, &validated.closure_digests)?;
    Ok(ValidationEvidence {
        definition_digest: validated.definition_digest,
        registry_fingerprint: registry_fingerprint(),
        closure_fingerprint,
        resource_fingerprint,
    })
}

fn intent_digest(
    handle_digest: &str,
    evidence: &ValidationEvidence,
    target: &PublishTarget,
    task_id: Option<&str>,
) -> String {
    let audience: Vec<String> = target.audience.iter().map(|p| p.to_string()).collect();
    sha256_hex(
        format!(
            "publish/v1\ndraft={}\nevidence={}\nscope={}\nlabel={}\naudience={}\ntask={}",
            handle_digest,
            evidence.evidence_digest(),
            target.scope,
            target.label,
            audience.join(","),
            task_id.unwrap_or("")
        )
        .as_bytes(),
    )
}

impl Workspace {
    /// Record redistribution/use rights for one dependency definition. They
    /// count instead of what having published it allows, also to refuse.
    pub fn set_dependency_rights(
        &mut self,
        principal: crate::authority::Principal,
        definition_digest: String,
        rights: DependencyRights,
    ) {
        self.dependency_rights
            .insert((principal, definition_digest), rights);
    }

    /// Number of published records.
    pub fn published_count(&self) -> usize {
        self.published.len()
    }

    /// Whether a digest is pinned by a published record (never expired).
    pub fn is_pinned(&self, digest: &str) -> bool {
        self.published.contains_key(digest)
    }

    /// Arm (or disarm) a one-shot recoverable failure just before the
    /// visible commit record. Test and fault-injection seam.
    pub fn set_store_fault(&mut self, fail: bool) {
        self.inject_store_fault = fail;
    }

    fn check_resources_for_publish(
        &self,
        def: &Definition,
        resolver: &BTreeMap<String, Definition>,
        closure_digests: &[String],
    ) -> Result<BTreeMap<String, FrozenResource>, ModuleError> {
        let mut wanted: BTreeMap<String, ResourceDescriptor> = BTreeMap::new();
        let mut defs: Vec<&Definition> = vec![def];
        for digest in &closure_digests[1..] {
            defs.push(
                resolver
                    .get(digest)
                    .ok_or_else(|| ModuleError::MissingDependency(digest.clone()))?,
            );
        }
        for d in defs {
            for r in &d.resources {
                match wanted.get(&r.blob_digest) {
                    Some(existing) if existing != r => {
                        return Err(ModuleError::AssetMismatch(format!(
                            "resource {} claimed twice with different descriptors",
                            brief(&r.id)
                        )));
                    }
                    _ => {
                        wanted.insert(r.blob_digest.clone(), r.clone());
                    }
                }
            }
        }
        let mut out: BTreeMap<String, FrozenResource> = BTreeMap::new();
        for (digest, descriptor) in &wanted {
            if descriptor.packing != Packing::Allowed {
                return Err(ModuleError::ScopeViolation);
            }
            let record = self
                .resources
                .get(digest)
                .ok_or_else(|| ModuleError::MissingDependency(digest.clone()))?;
            if record.descriptor != *descriptor {
                return Err(ModuleError::AssetMismatch(format!(
                    "resource {} frozen under a different descriptor",
                    brief(&descriptor.id)
                )));
            }
            if !self.resources.verify(digest) {
                return Err(ModuleError::AssetMismatch(format!(
                    "resource {} frozen bytes no longer verify",
                    brief(&descriptor.id)
                )));
            }
            out.insert(digest.clone(), record.clone());
        }
        Ok(out)
    }

    /// Validate one draft exactly and return its evidence. Dependency
    /// read/use rights are checked here and again at commit.
    pub fn validate_draft(
        &self,
        principal: &crate::authority::Principal,
        handle: &DraftHandle,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<ValidationEvidence, ModuleError> {
        let snap = self.snapshot_for(handle)?;
        let allowed = snap.handle.principal == *principal
            || snap
                .access
                .get(principal)
                .is_some_and(|set| set.contains(&Access::Read));
        if !allowed {
            return Err(ModuleError::ScopeViolation);
        }
        let merged = self.merged_resolver(principal, resolver);
        let evidence = evidence_for(&snap.definition, &merged, &self.limits)?;
        let validated = validate_definition(&snap.definition, &merged, &self.limits)?;
        self.check_dependency_rights(principal, &validated.closure_digests, None)?;
        Ok(evidence)
    }

    fn ledger_lookup(
        &self,
        principal: &crate::authority::Principal,
        operation_id: &str,
        intent: &str,
    ) -> Result<Option<PublishReceipt>, ModuleError> {
        match self
            .ledger
            .get(&(principal.clone(), operation_id.to_owned()))
        {
            None => Ok(None),
            Some(entry) if entry.cancelled => Err(ModuleError::Cancelled),
            Some(entry) if entry.intent_digest != intent => Err(ModuleError::OperationCollision),
            Some(entry) => Ok(entry.receipt.clone()),
        }
    }

    /// Stage a publication: every precheck runs now, staging is reserved
    /// under quota, and nothing becomes visible. `commit_publish`
    /// rechecks everything against current rights and store state.
    pub fn prepare_publish(
        &mut self,
        principal: &crate::authority::Principal,
        handle: &DraftHandle,
        evidence: &ValidationEvidence,
        target: &PublishTarget,
        operation_id: &str,
        task_id: Option<&str>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<String, ModuleError> {
        let intent = intent_digest(&handle.digest, evidence, target, task_id);
        if let Some(receipt) = self.ledger_lookup(principal, operation_id, &intent)? {
            let _ = receipt;
            return Err(ModuleError::OperationCollision);
        }
        if let Some(task) = task_id
            && self.revoked_tasks.contains(task)
        {
            return Err(ModuleError::Cancelled);
        }
        let snap = self.snapshot_for(handle)?;
        if snap.handle.principal != *principal {
            return Err(ModuleError::ScopeViolation);
        }
        self.require_mutation(principal)?;
        if snap.definition.is_empty() {
            return Err(ModuleError::EmptyGraph);
        }
        let merged = self.merged_resolver(principal, resolver);
        let definition = snap.definition.clone();
        let current = evidence_for(&definition, &merged, &self.limits)?;
        if current != *evidence {
            return Err(ModuleError::EvidenceMismatch);
        }
        let validated = validate_definition(&definition, &merged, &self.limits)?;
        self.check_dependency_rights(principal, &validated.closure_digests, Some(target))?;
        self.check_resources_for_publish(&definition, &merged, &validated.closure_digests)?;
        if self.staging.len() >= self.limits.max_staging {
            return Err(ModuleError::ResourceLimit("staging"));
        }
        let staging_id = format!("{operation_id}#{}", self.next_seq);
        self.next_seq += 1;
        let expires_at = self.now.saturating_add(self.limits.ttl_ticks);
        self.staging.insert(
            staging_id.clone(),
            PreparedPublish {
                operation_id: operation_id.to_owned(),
                staging_id: staging_id.clone(),
                principal: principal.clone(),
                snapshot_seq: handle.seq,
                task_id: task_id.map(str::to_owned),
                expires_at,
                handle_digest: handle.digest.clone(),
                definition,
                evidence: evidence.clone(),
                target: target.clone(),
                resolver: merged,
                intent_digest: intent,
                cancelled: false,
            },
        );
        Ok(staging_id)
    }

    /// Commit one staged publication at the single visible boundary.
    /// All evidence, rights, resources, label, mutation-grant, task and
    /// cancellation conditions are rechecked first; a failure before
    /// the record installs exposes nothing. Grant and task checks run
    /// again here, so a revocation between prepare and commit refuses.
    ///
    /// Republishing an already-published digest under a new label
    /// reuses the existing record: the new label becomes an alias, the
    /// original ACL/scope/label are kept, and no wider audience is
    /// granted. It never overwrites the winner's record.
    pub fn commit_publish(
        &mut self,
        principal: &crate::authority::Principal,
        staging_id: &str,
    ) -> Result<PublishReceipt, ModuleError> {
        let prep = self
            .staging
            .get(staging_id)
            .cloned()
            .ok_or(ModuleError::NotReadable)?;
        if prep.principal != *principal {
            return Err(ModuleError::ScopeViolation);
        }
        // Ledger first: a committed retry returns its receipt even if
        // the draft, staging or mutation grant has since expired (the
        // ledger check needs no live grant). A cancelled entry refuses
        // and its staging is cleaned up rather than left occupying quota.
        match self.ledger_lookup(principal, &prep.operation_id, &prep.intent_digest) {
            Ok(Some(receipt)) => {
                self.staging.remove(staging_id);
                return Ok(receipt);
            }
            Ok(None) => {}
            Err(e) => {
                self.staging.remove(staging_id);
                return Err(e);
            }
        }
        let fail = |ws: &mut Workspace| {
            ws.staging.remove(staging_id);
        };
        // Re-verify the mutation grant at commit: prepare-time rights do
        // not survive a later revocation.
        if let Err(e) = self.require_mutation(principal) {
            fail(self);
            return Err(e);
        }
        if prep.cancelled {
            self.record_cancelled(principal, &prep.operation_id, &prep.intent_digest);
            fail(self);
            return Err(ModuleError::Cancelled);
        }
        if prep
            .task_id
            .as_deref()
            .is_some_and(|t| self.revoked_tasks.contains(t))
        {
            self.record_cancelled(principal, &prep.operation_id, &prep.intent_digest);
            fail(self);
            return Err(ModuleError::Cancelled);
        }
        let definition = prep.definition.clone();
        let current = evidence_for(&definition, &prep.resolver, &self.limits)?;
        if current != prep.evidence {
            fail(self);
            return Err(ModuleError::EvidenceMismatch);
        }
        let validated = validate_definition(&definition, &prep.resolver, &self.limits)?;
        let closure = &validated.closure_digests;
        if let Err(e) = self.check_dependency_rights(principal, closure, Some(&prep.target)) {
            fail(self);
            return Err(e);
        }
        let resources = match self.check_resources_for_publish(
            &definition,
            &prep.resolver,
            &validated.closure_digests,
        ) {
            Ok(r) => r,
            Err(e) => {
                fail(self);
                return Err(e);
            }
        };
        let key = (prep.target.scope.clone(), prep.target.label.clone());
        let digest = definition.digest();
        let existing_digest = self.labels.get(&key).cloned();
        // A digest that is already published keeps its original record
        // forever: a new label only aliases it (see the commit docs) and
        // can neither replace the record nor widen its ACL.
        let already_published = self.published.contains_key(&digest);
        if let Some(existing) = &existing_digest {
            if *existing != digest {
                fail(self);
                return Err(ModuleError::LabelConflict);
            }
        } else if !already_published && self.published.len() >= self.limits.max_published {
            fail(self);
            return Err(ModuleError::ResourceLimit("published"));
        }
        if self.ledger.len() >= self.limits.max_operations
            && !self
                .ledger
                .contains_key(&(principal.clone(), prep.operation_id.clone()))
        {
            fail(self);
            return Err(ModuleError::ResourceLimit("operations"));
        }
        if self.inject_store_fault {
            self.inject_store_fault = false;
            fail(self);
            return Err(ModuleError::StoreFault);
        }
        fail(self);
        let receipt = PublishReceipt {
            operation_id: prep.operation_id.clone(),
            definition_digest: digest.clone(),
            scope: prep.target.scope.clone(),
            label: prep.target.label.clone(),
            evidence_digest: prep.evidence.evidence_digest(),
        };
        if !already_published {
            let mut closure: BTreeMap<String, Definition> = BTreeMap::new();
            for dep in &validated.closure_digests[1..] {
                if let Some(d) = prep.resolver.get(dep) {
                    closure.insert(dep.clone(), d.clone());
                }
            }
            self.publishers.insert(digest.clone(), principal.clone());
            self.published.insert(
                digest.clone(),
                PublishedRecord {
                    definition_digest: digest.clone(),
                    definition,
                    closure,
                    resources,
                    acl: prep.target.audience.clone(),
                    scope: prep.target.scope.clone(),
                    label: prep.target.label.clone(),
                    operation_id: prep.operation_id.clone(),
                },
            );
        }
        if existing_digest.is_none() {
            self.labels.insert(key, digest);
        }
        // Same-digest dedup lands here too (same label, or a new label
        // aliasing the existing record): the winner's ACL is untouched
        // above, and this operation still records its own receipt.
        self.ledger.insert(
            (principal.clone(), prep.operation_id.clone()),
            LedgerEntry {
                intent_digest: prep.intent_digest.clone(),
                receipt: Some(receipt.clone()),
                cancelled: false,
            },
        );
        Ok(receipt)
    }

    fn record_cancelled(
        &mut self,
        principal: &crate::authority::Principal,
        operation_id: &str,
        intent: &str,
    ) {
        let key = (principal.clone(), operation_id.to_owned());
        if !self.ledger.contains_key(&key) && self.ledger.len() < self.limits.max_operations {
            self.ledger.insert(
                key,
                LedgerEntry {
                    intent_digest: intent.to_owned(),
                    receipt: None,
                    cancelled: true,
                },
            );
        }
    }

    /// Publish one draft in one call: ledger comparison first (so a
    /// lost reply retries from the ledger), then prepare and commit.
    pub fn publish(
        &mut self,
        principal: &crate::authority::Principal,
        handle: &DraftHandle,
        evidence: &ValidationEvidence,
        target: &PublishTarget,
        operation_id: &str,
        task_id: Option<&str>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<PublishReceipt, ModuleError> {
        let intent = intent_digest(&handle.digest, evidence, target, task_id);
        if let Some(receipt) = self.ledger_lookup(principal, operation_id, &intent)? {
            return Ok(receipt);
        }
        let staging_id = self.prepare_publish(
            principal,
            handle,
            evidence,
            target,
            operation_id,
            task_id,
            resolver,
        )?;
        self.commit_publish(principal, &staging_id)
    }

    /// Cancel one operation and record the cancellation so a later
    /// admission — and any already-staged commit — of the same identity
    /// is refused. Staging is left for `commit_publish` to refuse and
    /// clean up (or TTL expiry), so the commit path reports `cancelled`
    /// rather than a missing staging. Committed publications are never
    /// undone by this.
    pub fn cancel_operation(
        &mut self,
        principal: &crate::authority::Principal,
        operation_id: &str,
    ) -> bool {
        let key = (principal.clone(), operation_id.to_owned());
        let committed = self.ledger.get(&key).is_some_and(|e| e.receipt.is_some());
        // Mark the staged entries themselves: the ledger record below is
        // best-effort under capacity pressure, the staging flag is not.
        let mut found = committed;
        for prep in self.staging.values_mut() {
            if prep.principal == *principal && prep.operation_id == operation_id {
                prep.cancelled = true;
                found = true;
            }
        }
        if !committed {
            self.record_cancelled(principal, operation_id, "");
        }
        found
    }

    /// Revoke one task grant: staged and later publications under it
    /// are refused; already-committed records remain.
    pub fn revoke_task(&mut self, task_id: &str) {
        self.revoked_tasks.insert(task_id.to_owned());
    }

    /// Read one own-operation outcome. This needs authentication and
    /// ledger membership only — never a live mutation grant.
    pub fn operation_outcome(
        &self,
        principal: &crate::authority::Principal,
        operation_id: &str,
    ) -> Result<PublishReceipt, ModuleError> {
        match self
            .ledger
            .get(&(principal.clone(), operation_id.to_owned()))
        {
            Some(entry) if entry.cancelled => Err(ModuleError::Cancelled),
            Some(entry) => entry.receipt.clone().ok_or(ModuleError::NotReadable),
            None => Err(ModuleError::NotReadable),
        }
    }

    /// Read one published record by digest. Unreadable and unknown
    /// digests answer identically.
    pub fn read_published(
        &self,
        principal: &crate::authority::Principal,
        digest: &str,
    ) -> Result<&PublishedRecord, ModuleError> {
        match self.published.get(digest) {
            Some(record) if record.acl.contains(principal) => Ok(record),
            _ => Err(ModuleError::NotReadable),
        }
    }

    /// Read one published record by scoped label.
    pub fn read_published_by_label(
        &self,
        principal: &crate::authority::Principal,
        scope: &str,
        label: &str,
    ) -> Result<&PublishedRecord, ModuleError> {
        match self.labels.get(&(scope.to_owned(), label.to_owned())) {
            Some(digest) => self.read_published(principal, digest),
            None => Err(ModuleError::NotReadable),
        }
    }

    /// Rotate to a new epoch: drafts, staging, ledger and task
    /// revocations of the old epoch retire. Published records persist
    /// in the store under their original ACLs.
    pub fn rotate_epoch(&mut self, epoch: u64) {
        self.epoch = crate::authority::Epoch(epoch);
        self.snapshots.clear();
        self.staging.clear();
        self.ledger.clear();
        self.revoked_tasks.clear();
    }
}

/// Per-entry schema budget (unchanged by this kernel).
pub const MAX_DISCOVERY_BYTES: usize = 36_000;
/// Total `tools/list` budget this kernel must never grow (unchanged).
pub const MAX_TOTAL_TOOLS_BYTES: usize = 150_000;

/// What M1 can and cannot do, stated plainly for discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityReport {
    /// Strict structural validation is available.
    pub structural_validation: bool,
    /// Exact publication is available.
    pub publication: bool,
    /// Evaluation is a later milestone.
    pub evaluation: bool,
    /// Preview is a later milestone.
    pub preview: bool,
    /// Render is a later milestone.
    pub render: bool,
    /// Project instances are a later milestone.
    pub project_instances: bool,
    /// Executors are a later, separately authorized milestone.
    pub executor: bool,
}

/// The M1 capability report: authoring and publication only.
pub fn capabilities() -> CapabilityReport {
    CapabilityReport {
        structural_validation: true,
        publication: true,
        evaluation: false,
        preview: false,
        render: false,
        project_instances: false,
        executor: false,
    }
}

/// Compact discovery document: registry index, capability boundaries
/// and the finite configured limits. Per-kind schemas are on demand.
pub fn discovery_json(limits: &Limits) -> String {
    let caps = capabilities();
    let value = serde_json::json!({
        "schemaVersion": SCHEMA_VERSION,
        "registry": registry_index().iter().map(|e| serde_json::json!({
            "kind": e.kind, "version": e.version, "authorable": e.authorable, "executable": e.executable,
        })).collect::<Vec<_>>(),
        "capabilities": {
            "structuralValidation": caps.structural_validation,
            "publication": caps.publication,
            "evaluation": caps.evaluation,
            "preview": caps.preview,
            "render": caps.render,
            "projectInstances": caps.project_instances,
            "executor": caps.executor,
        },
        "limits": {
            "maxSurfaceDimension": limits.max_surface_dimension,
            "maxNodes": limits.max_nodes,
            "maxDepth": limits.max_depth,
            "maxExpandedOccurrences": limits.max_expanded_occurrences,
            "maxDefinitionBytes": limits.max_definition_bytes,
            "maxPackageBytes": limits.max_package_bytes,
            "maxClockRecords": limits.max_clock_records,
            "maxCurvePoints": limits.max_curve_points,
        },
    });
    serde_json::to_string(&value).expect("discovery serializes")
}

/// Evaluation is M2. M1 refuses it as unsupported, never as success.
pub fn evaluate(
    _definition: &Definition,
    _resolver: &BTreeMap<String, Definition>,
) -> Result<(), ModuleError> {
    Err(ModuleError::UnsupportedCapability("evaluation".to_owned()))
}

/// Preview is M2. M1 refuses it as unsupported, never as success.
pub fn preview(
    _definition: &Definition,
    _resolver: &BTreeMap<String, Definition>,
) -> Result<(), ModuleError> {
    Err(ModuleError::UnsupportedCapability("preview".to_owned()))
}

/// Rendering is M2/M3. M1 refuses it as unsupported, never as success.
pub fn render(
    _definition: &Definition,
    _resolver: &BTreeMap<String, Definition>,
) -> Result<(), ModuleError> {
    Err(ModuleError::UnsupportedCapability("render".to_owned()))
}

/// Project instances are M3. M1 refuses them as unsupported.
pub fn create_project_instance(_definition_digest: &str) -> Result<(), ModuleError> {
    Err(ModuleError::UnsupportedCapability(
        "projectInstances".to_owned(),
    ))
}

#[cfg(test)]
mod tests;
