// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Reading definitions, nodes and edits from JSON.
//!
//! Each of them is decoded from a value, so that a refusal can say which
//! node and which part of it is wrong. Serde alone knows neither, and
//! quotes all of what it did not expect.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::Serializer as ToValue;
use serde_json::{Map, Value};

use super::kinds::find;
use super::{
    Binding, CompositeItem, Definition, EditOp, ModuleError, Node, OutputDecl, Parameter,
    ResourceDescriptor, SurfaceDecl, at_node, brief,
};
use crate::visual_runtime::CurveKey;

fn malformed(message: impl Into<String>) -> ModuleError {
    ModuleError::InvalidDefinition(message.into())
}

/// A decoding error, with what it quotes of the input shortened.
fn tidy(error: &serde_json::Error) -> ModuleError {
    let message = error.to_string();
    let quotes = [
        ("unknown field `", "`, "),
        ("unknown variant `", "`, "),
        ("string \"", "\", expected "),
    ];
    // What is quoted may hold anything, so its end is looked for from the
    // end: nothing after it is the caller's.
    for (open, close) in quotes {
        if let Some((before, rest)) = message.split_once(open) {
            let end = match close {
                "`, " => rest
                    .rfind("`, expected ")
                    .or_else(|| rest.rfind("`, there are ")),
                _ => rest.rfind(close),
            };
            if let Some(end) = end {
                let (quoted, after) = rest.split_at(end);
                return malformed(format!("{before}{open}{}{after}", brief(quoted)));
            }
        }
    }
    malformed(message)
}

fn decoded<T: DeserializeOwned>(value: &Value) -> Result<T, ModuleError> {
    let read = |value: &Value| T::deserialize(value);
    read(value).map_err(|e| located(value, &e, |part| read(part).err()))
}

/// `error`, which `read` gives for `value`, led by the field it is in. Serde
/// stops at the first field it cannot read and does not name it, so that is
/// the first one which alone brings the same error about.
fn located(
    value: &Value,
    error: &serde_json::Error,
    read: impl Fn(&Value) -> Option<serde_json::Error>,
) -> ModuleError {
    let said = error.to_string();
    let same = |part: Map<String, Value>| {
        read(&Value::Object(part)).is_some_and(|e| e.to_string() == said)
    };
    // These name the field already, the last by way of its own reader.
    let naming = ["missing field", "unknown field", "playbackMap"];
    let named = naming.iter().any(|start| said.starts_with(start));
    // Where no object goes, nothing in it is to blame.
    let blame = !named && !same(Map::new());
    let fields = value.as_object().filter(|_| blame).into_iter().flatten();
    // The other fields are read by the tag, so each of them goes with it.
    let (tags, rest): (Vec<_>, Vec<_>) =
        fields.partition(|(name, _)| ["kind", "tag"].contains(&name.as_str()));
    let mut tag = Map::new();
    let mut with_tag = |(name, field): &(&String, &Value)| {
        let mut part = tag.clone();
        part.insert((*name).clone(), (*field).clone());
        if tag.len() < tags.len() {
            tag.clone_from(&part);
        }
        same(part)
    };
    let blamed = tags.iter().chain(&rest).find(|field| with_tag(field));
    match blamed {
        Some((name, _)) => tidy(error).at(&brief(name)),
        None => tidy(error),
    }
}

/// `value` as `read` takes it, which is `wanted` alone.
pub(super) fn typed<'a, T>(
    value: &'a Value,
    place: &str,
    wanted: &str,
    read: fn(&'a Value) -> Option<T>,
) -> Result<T, ModuleError> {
    let why = || format!("{place}: expected {wanted}, got {}", json_type(value));
    read(value).ok_or_else(|| malformed(why()))
}

/// [`typed`] for a field that has to be there.
pub(super) fn member<'a, T>(
    fields: &'a Map<String, Value>,
    name: &str,
    wanted: &str,
    read: fn(&'a Value) -> Option<T>,
) -> Result<T, ModuleError> {
    let value = fields.get(name);
    let value = value.ok_or_else(|| malformed(format!("missing {name}")))?;
    typed(value, name, wanted, read)
}

/// The descriptor of a resource where no definition is around it.
pub(super) fn descriptor(value: &Value) -> Result<ResourceDescriptor, ModuleError> {
    typed(value, "descriptor", "an object", Value::as_object)?;
    let read = decoded::<ResourceDescriptor>(value).and_then(|read| {
        one_form(value, read.serialize(ToValue))?;
        Ok(read)
    });
    read.map_err(|e| e.at("descriptor"))
}

/// [`ResourceDescriptor`] as a field of a request.
pub fn read_descriptor<'de, D: Deserializer<'de>>(d: D) -> Result<ResourceDescriptor, D::Error> {
    descriptor(&Value::deserialize(d)?).map_err(coded)
}

/// `error` for serde, with its code in front.
fn coded<E: serde::de::Error>(error: ModuleError) -> E {
    E::custom(format_args!("{}: {error}", error.code()))
}

/// Refuse `value` where it is of another JSON type than what was read from
/// it is written as. Serde also takes the number of a name, an object around
/// a name, and an array for an object; no schema says so.
fn one_form(value: &Value, written: serde_json::Result<Value>) -> Result<(), ModuleError> {
    fn other(value: &Value, written: &Value) -> Option<(String, String)> {
        let inside = |step: String, value, written| {
            other(value, written).map(|(path, why)| (step + &path, why))
        };
        match (value, written) {
            (Value::Object(fields), Value::Object(kept)) => {
                fields.iter().find_map(|(name, field)| {
                    inside(format!(".{}", brief(name)), field, kept.get(name)?)
                })
            }
            (Value::Array(items), Value::Array(kept)) => {
                let mut each = items.iter().zip(kept).enumerate();
                each.find_map(|(at, (item, kept))| inside(format!("[{at}]"), item, kept))
            }
            _ if std::mem::discriminant(value) == std::mem::discriminant(written) => None,
            _ => {
                let wanted = match written {
                    Value::String(name) => format!("{:?}", brief(name)),
                    written => json_type(written).to_owned(),
                };
                let why = format!("expected {wanted}, got {}", json_type(value));
                Some((String::new(), why))
            }
        }
    }
    match other(value, &written.map_err(|e| tidy(&e))?) {
        None => Ok(()),
        Some((path, why)) if path.is_empty() => Err(malformed(why)),
        Some((path, why)) => Err(malformed(format!(
            "{}: {why}",
            path.trim_start_matches('.')
        ))),
    }
}

fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// The first of `values` that is no `T`, under the name it goes by.
fn fault<'a, T: DeserializeOwned>(
    values: impl IntoIterator<Item = (String, &'a Value)>,
) -> Option<ModuleError> {
    let mut faults = values
        .into_iter()
        .filter_map(|(name, value)| decoded::<T>(value).err().map(|e| e.at(&name)));
    faults.next()
}

fn members<'a>(fields: &'a Map<String, Value>, list: &'a str) -> Vec<(String, &'a Value)> {
    let items = fields.get(list).and_then(Value::as_array);
    let items = items.into_iter().flatten().enumerate();
    items
        .map(|(at, item)| (format!("{list}[{at}]"), item))
        .collect()
}

impl Definition {
    /// The definition `value` writes. Its versions are not checked yet.
    pub(super) fn read(value: &Value) -> Result<Self, ModuleError> {
        let fields = typed(value, "definition", "an object", Value::as_object)?;
        let error = match Definition::deserialize(value) {
            Ok(mut def) => {
                // Each node was held to its form as it was read.
                let nodes = std::mem::take(&mut def.nodes);
                one_form(value, Definition::serialize(&def, ToValue))
                    .map_err(|e| e.at("definition"))?;
                def.nodes = nodes;
                return Ok(def);
            }
            Err(error) => error,
        };
        let nodes = members(fields, "nodes")
            .into_iter()
            .find_map(|(place, node)| {
                let refused = Node::read(node).err()?;
                // One without an id is known only by where it is.
                Some(if node["id"].is_string() {
                    refused
                } else {
                    refused.at(&place)
                })
            });
        Err(nodes
            .or_else(|| fault::<Parameter>(members(fields, "parameters")))
            .or_else(|| fault::<SurfaceDecl>(members(fields, "surfaces")))
            .or_else(|| fault::<OutputDecl>(members(fields, "outputs")))
            .or_else(|| fault::<ResourceDescriptor>(members(fields, "resources")))
            .or_else(|| {
                let lists = ["parameters", "surfaces", "nodes", "outputs", "resources"];
                let lists = lists
                    .into_iter()
                    .filter_map(|list| Some((list.to_owned(), fields.get(list)?)));
                fault::<Vec<serde::de::IgnoredAny>>(lists)
            })
            .unwrap_or_else(|| located(value, &error, |part| Definition::deserialize(part).err())))
    }
}

impl Node {
    /// The node `value` writes. One this build does not read is only named
    /// here; [`Node::check_version`] is what refuses it.
    pub(super) fn read(value: &Value) -> Result<Self, ModuleError> {
        let fields = value
            .as_object()
            .ok_or_else(|| malformed("a node is an object"))?;
        let text = |name: &str| fields.get(name).and_then(Value::as_str);
        let id = text("id").ok_or_else(|| malformed("a node has no id"))?;
        let here = |e: ModuleError| e.at(&at_node(id));
        let kind = text("kind").ok_or_else(|| here(malformed("a node has no kind")))?;
        let known = find(kind);
        if known.is_none_or(|known| known.versioned) {
            let version = fields.get("version").unwrap_or(&Value::Null);
            let version = decoded::<u32>(version).map_err(|e| here(e.at("version")));
            if known.is_none_or(|known| version.as_ref().is_ok_and(|v| *v != known.version)) {
                return Ok(Node::Unread {
                    id: id.to_owned(),
                    version: version.unwrap_or_default(),
                    kind: kind.to_owned(),
                });
            }
            version?;
        }
        let node = Node::deserialize(value).map_err(|e| {
            let own = || located(value, &e, |part| Node::deserialize(part).err());
            here(Self::fault(fields).unwrap_or_else(own))
        })?;
        let mut written = Node::serialize(&node, ToValue);
        if let (Node::CompoundTimedCall(call), Ok(Value::Object(written))) = (&node, &mut written)
            && call.playback_map.check_version().is_err()
        {
            // Nothing but its version was read.
            written.remove("playbackMap");
        }
        one_form(value, written).map_err(here)?;
        Ok(node)
    }

    /// The part of a node that cannot be decoded, by the name of its input.
    fn fault(fields: &Map<String, Value>) -> Option<ModuleError> {
        let bound = ["inputs", "bindings"]
            .into_iter()
            .filter_map(|table| fields.get(table)?.as_object());
        let bound = bound
            .flatten()
            .map(|(name, value)| (format!("input {}", brief(name)), value));
        let own = ["surface", "count", "items"].into_iter();
        let own = own.filter_map(|name| Some((format!("input {name}"), fields.get(name)?)));
        fault::<Binding>(bound.chain(own.filter(|(_, value)| !value.is_array())))
            .or_else(|| fault::<CompositeItem>(members(fields, "items")))
            .or_else(|| fault::<CurveKey>(members(fields, "keys")))
    }
}

impl EditOp {
    /// The edit `value` writes.
    pub(super) fn read(value: &Value) -> Result<Self, ModuleError> {
        let edit = || EditOp::deserialize(value).map_err(|e| tidy(&e));
        let sole = value.as_object().filter(|op| op.len() == 1);
        let Some((name, body)) = sole.and_then(|op| op.iter().next()) else {
            return edit();
        };
        let read = match name.as_str() {
            "AddNode" => Node::read(body).map(EditOp::AddNode),
            _ => edit().and_then(|edit| {
                let written = EditOp::serialize(&edit, ToValue);
                one_form(body, written.map(|mut written| written[name].take()))?;
                Ok(edit)
            }),
        };
        read.map_err(|e| {
            let e = match body["node"].as_str() {
                Some(id) => e.at(&at_node(id)),
                None => e,
            };
            e.at(&brief(name))
        })
    }
}

/// Serde's own traits, by way of `read`: whoever decodes one of these gets
/// a message that begins with the code of the refusal.
macro_rules! through_read {
    ($($name:ident)*) => {$(
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $name::serialize(self, serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $name::read(&Value::deserialize(deserializer)?).map_err(coded)
            }
        }
    )*};
}
through_read!(Definition Node EditOp);
