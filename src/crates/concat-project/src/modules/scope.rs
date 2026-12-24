// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The occurrences a validated definition expands to, and where every
//! output of each of them gets its value.

use std::collections::BTreeMap;

use super::{
    Binding, Definition, DefinitionCall, Node, ParamValue, TextBasic, brief, dependency_order,
};
use crate::visual_runtime::{
    ClockOwner, InputSource, OutputRef, PictureSource, ScalarSource, VisualError, curve_value,
    mul_add, stagger_phase,
};

/// `id` qualified by its call path, joined with `/`. Ids may contain `/`
/// themselves, so each one is escaped like a JSON Pointer token (`~` as
/// `~0`, `/` as `~1`): different paths never read the same, and an id
/// with neither character is unchanged.
pub(crate) fn path_identity(path: &[String], id: &str) -> String {
    let escape = |text: &str| text.replace('~', "~0").replace('/', "~1");
    let mut out = String::new();
    for segment in path {
        out.push_str(&escape(segment));
        out.push('/');
    }
    out.push_str(&escape(id));
    out
}

/// What each parameter of one occurrence holds, by identity.
pub(crate) type Values = BTreeMap<String, InputSource>;

/// The declared default of every parameter that has one.
pub(crate) fn default_values(def: &Definition) -> Values {
    let value = |default: &ParamValue| match default {
        ParamValue::Scalar { value, .. } => Some((*value).into()),
        ParamValue::Color { rgba } => Some(InputSource::Color(*rgba)),
        ParamValue::Unbound {} => None,
    };
    let params = def.parameters.iter();
    params
        .filter_map(|p| Some((p.id.clone(), value(&p.default)?)))
        .collect()
}

/// One occurrence of a definition with the values its caller gave it, and
/// below it every occurrence it calls. Only for a validated closure, whose
/// limits bound how many there are.
pub(crate) struct Scope<'a> {
    pub(crate) def: &'a Definition,
    /// Call path from the root: the calling node's id, then for a repeat
    /// the index.
    pub(crate) path: Vec<String>,
    pub(crate) values: Values,
    /// Whose content its module phase measures.
    pub(crate) clock: ClockOwner,
    /// Every output but items and lists, by node and port. One that only
    /// hands on another, such as a call's, is that other.
    outputs: BTreeMap<(&'a str, &'a str), InputSource>,
    /// The occurrences each calling node makes, in index order.
    calls: BTreeMap<&'a str, Vec<Scope<'a>>>,
}

impl<'a> Scope<'a> {
    /// `def` with its defaults, called by nothing.
    pub(crate) fn root(
        def: &'a Definition,
        resolver: &'a BTreeMap<String, Definition>,
    ) -> Result<Self, VisualError> {
        Scope::new(
            def,
            resolver,
            Vec::new(),
            default_values(def),
            ClockOwner::Root,
        )
    }

    /// `Err` names the input that has no value; validation rules it out.
    pub(crate) fn new(
        def: &'a Definition,
        resolver: &'a BTreeMap<String, Definition>,
        path: Vec<String>,
        values: Values,
        clock: ClockOwner,
    ) -> Result<Self, VisualError> {
        let mut scope = Scope {
            def,
            path,
            values,
            clock,
            outputs: BTreeMap::new(),
            calls: BTreeMap::new(),
        };
        for node in dependency_order(def).map_err(VisualError::Module)? {
            let id = node.id();
            let Some(call) = node.definition_call() else {
                if let Some(source) = scope.output(node)? {
                    scope.outputs.insert((id, "value"), source);
                }
                continue;
            };
            let made = scope.call(node, call, resolver)?;
            if let (None, [only]) = (call.repeat, made.as_slice()) {
                for output in &only.def.outputs {
                    let port = match node {
                        Node::CompoundTimedCall(timed) if timed.output_port == output.id => "value",
                        Node::CompoundTimedCall(_) => continue,
                        _ => &output.id,
                    };
                    let source = only
                        .outputs
                        .get(&(output.node.as_str(), output.port.as_str()));
                    scope
                        .outputs
                        .extend(source.map(|source| ((id, port), source.clone())));
                }
            }
            scope.calls.insert(id, made);
        }
        Ok(scope)
    }

    /// Where the `value` of a node that calls nothing comes from. What
    /// follows only from fixed values is worked out here.
    fn output(&self, node: &Node) -> Result<Option<InputSource>, VisualError> {
        let made_by = OutputRef {
            occurrence: self.identity(node.id()),
            port: "value".to_owned(),
        };
        let shows = match node {
            Node::LiteralScalar { value, .. } => return Ok(Some((*value).into())),
            Node::LiteralColor { rgba, .. } => return Ok(Some(InputSource::Color(*rgba))),
            Node::ParameterRef { parameter_id, .. } => {
                return Ok(self.values.get(parameter_id).cloned());
            }
            Node::SurfaceInput { surface_id, .. } => {
                return Ok(Some(InputSource::Surface(self.identity(surface_id))));
            }
            Node::PhaseModule { .. } => return Ok(Some(self.module_phase())),
            Node::ScalarMulAdd { .. } => {
                let value = |inputs| Ok(mul_add(inputs));
                return self.computed(node, made_by, ["x", "gain", "offset"], value);
            }
            Node::ScalarCurve { keys, .. } => {
                let value = |[phase]: [f64; 1]| curve_value(keys, phase);
                return self.computed(node, made_by, ["phase"], value);
            }
            Node::PhaseStagger { .. } => {
                let value = |[phase, index, delay, span]: [f64; 4]| {
                    stagger_phase(phase, index, delay, span)
                };
                return self.computed(node, made_by, ["phase", "index", "delay", "span"], value);
            }
            Node::ShapeRectangle { surface_id, .. }
            | Node::CompositeOrdered { surface_id, .. }
            | Node::CompositeList { surface_id, .. }
            | Node::TextBasic(TextBasic { surface_id, .. }) => {
                PictureSource::Surface(self.identity(surface_id))
            }
            Node::SourceVideo(video) => PictureSource::Video(self.identity(&video.id)),
            Node::SourceImage(image) => PictureSource::Image(self.identity(&image.id)),
            Node::VisibilityWindow { .. }
            | Node::PictureOpacity { .. }
            | Node::PictureShapeMask(_)
            | Node::MotionBlur { .. } => match self.input(node, "picture")? {
                InputSource::Picture { shows, .. } => shows,
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(InputSource::Picture { made_by, shows }))
    }

    /// `value` of the named inputs once all are fixed; else the output
    /// changes with the sample as they do.
    fn computed<const N: usize>(
        &self,
        node: &Node,
        made_by: OutputRef,
        inputs: [&str; N],
        value: impl Fn([f64; N]) -> Result<f64, VisualError>,
    ) -> Result<Option<InputSource>, VisualError> {
        let mut fixed = [0.0; N];
        for (fixed, input) in fixed.iter_mut().zip(inputs) {
            match self.input(node, input)? {
                InputSource::Scalar(ScalarSource::Fixed(value)) => *fixed = value,
                _ => return Ok(Some(InputSource::Scalar(ScalarSource::Sampled(made_by)))),
            }
        }
        let value = value(fixed).map_err(|e| e.at(&self.place(node.id())))?;
        Ok(Some(value.into()))
    }

    fn call(
        &self,
        node: &Node,
        call: DefinitionCall<'a>,
        resolver: &'a BTreeMap<String, Definition>,
    ) -> Result<Vec<Scope<'a>>, VisualError> {
        let id = node.id();
        let missing =
            |what: &str| VisualError::UnsupportedCapability(format!("{}: {what}", self.place(id)));
        let child = resolver
            .get(call.digest)
            .ok_or_else(|| missing("the definition is not in the closure"))?;
        let mut values = default_values(child);
        for (key, binding) in call.bindings {
            values.insert(key.clone(), self.source(binding, id, key)?);
        }
        let clock = match node {
            Node::CompoundTimedCall(_) => ClockOwner::Call(self.identity(id)),
            _ => self.clock.clone(),
        };
        let indexes: Vec<Option<usize>> = match call.repeat {
            None => vec![None],
            Some((count, _)) => {
                let count = self.scalar(count, id, "count")?.fixed();
                let count = count.ok_or_else(|| missing("the count is not one value"))?;
                (0..count as usize).map(Some).collect()
            }
        };
        let occurrence = |index: Option<usize>| {
            let (mut path, mut values) = (self.path.clone(), values.clone());
            path.push(id.to_owned());
            if let (Some(index), Some((_, parameter))) = (index, call.repeat) {
                path.push(index.to_string());
                values.insert(parameter.to_owned(), (index as f64).into());
            }
            Scope::new(child, resolver, path, values, clock.clone())
        };
        indexes.into_iter().map(occurrence).collect()
    }

    /// `id` qualified by this occurrence's call path.
    pub(crate) fn identity(&self, id: &str) -> String {
        path_identity(&self.path, id)
    }

    /// How a message names a node here: the ids that lead to it.
    pub(crate) fn place(&self, id: &str) -> String {
        let path = self.path.iter().map(String::as_str).chain([id]);
        let path: Vec<_> = path.map(brief).collect();
        format!("node {}", path.join("/"))
    }

    /// The occurrences one calling node makes, in index order.
    pub(crate) fn called(&self, node: &str) -> &[Scope<'a>] {
        self.calls.get(node).map_or(&[], Vec::as_slice)
    }

    /// Every occurrence this one calls directly.
    pub(crate) fn below(&self) -> impl Iterator<Item = &Scope<'a>> {
        self.calls.values().flatten()
    }

    fn module_phase(&self) -> InputSource {
        InputSource::Scalar(ScalarSource::ModulePhase(self.clock.clone()))
    }

    /// Where a member of a node's `inputs` gets its value. The only one that
    /// can be left out is a phase, which then follows the module.
    pub(crate) fn input(&self, node: &Node, input: &str) -> Result<InputSource, VisualError> {
        let mut named = node.named_bindings().into_iter();
        match named.find(|(name, _)| *name == input) {
            Some((_, binding)) => self.source(binding, node.id(), input),
            None => Ok(self.module_phase()),
        }
    }

    /// Where a binding of `node` gets its value. One with none is an error
    /// naming that input, never absent.
    pub(crate) fn source(
        &self,
        binding: &Binding,
        node: &str,
        input: &str,
    ) -> Result<InputSource, VisualError> {
        let found = match binding {
            Binding::LiteralScalar { value, .. } => Some((*value).into()),
            Binding::LiteralColor { rgba } => Some(InputSource::Color(*rgba)),
            Binding::ParameterRef { parameter_id } => self.values.get(parameter_id).cloned(),
            Binding::NodeOutput { node, port } => {
                self.outputs.get(&(node.as_str(), port.as_str())).cloned()
            }
        };
        found.ok_or_else(|| self.unresolved(node, input))
    }

    /// [`Scope::source`] of a binding that has to be a scalar.
    pub(crate) fn scalar(
        &self,
        binding: &Binding,
        node: &str,
        input: &str,
    ) -> Result<ScalarSource, VisualError> {
        match self.source(binding, node, input)? {
            InputSource::Scalar(source) => Ok(source),
            _ => Err(self.unresolved(node, input)),
        }
    }

    fn unresolved(&self, node: &str, input: &str) -> VisualError {
        let (place, input) = (self.place(node), brief(input));
        VisualError::UnsupportedCapability(format!("{place}: input {input} has no value"))
    }
}
