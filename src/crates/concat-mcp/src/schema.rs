// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Tool input schemas, cut out of the API's own.
//!
//! [`concat_api::request_schema`] is the schema of every request, made by
//! `schemars` from the types: one alternative per method, and every type
//! a request carries under `$defs`. A tool that is a method takes that
//! method's alternative with `method` taken out; a tool that is one edit
//! command takes that command's alternative with `op` taken out and the
//! project's `path` put in. Nothing here describes a field: a field's
//! type, range and description are what its Rust type and doc comment
//! say, so a tool's schema changes when - and only when - the API does.
//!
//! References are inlined, because not every MCP client follows `$ref`;
//! the one that cannot be, the edit command a batch nests inside itself,
//! stays a reference with its definition carried along under `$defs`.
//! `edit_apply` lists that command as an index of names and first
//! sentences ([`Schemas::edit_index`]); one command's whole schema is
//! asked for by name ([`Schemas::command_fields`], the `edit_schema` tool).

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

/// The API's request schema, ready to cut tools out of.
pub struct Schemas {
    /// Every type a request carries, by name.
    defs: Map<String, Value>,
    /// Each method's alternative.
    methods: Vec<Value>,
}

impl Schemas {
    /// Generates the API's schema and indexes it.
    pub fn generate() -> Schemas {
        Schemas::from_root(concat_api::request_schema())
    }

    fn from_root(mut root: Value) -> Schemas {
        let defs = match root.get_mut("$defs").map(Value::take) {
            Some(Value::Object(defs)) => defs,
            _ => Map::new(),
        };
        let methods = alternatives(&root);
        Schemas { defs, methods }
    }

    /// The arguments of `method`, as a self-contained schema: the
    /// method's params, without `method`. `None` for a method the API does
    /// not have.
    pub fn method(&self, method: &str) -> Option<Value> {
        let variant = self
            .methods
            .iter()
            .find(|variant| tag_of(variant, "method") == Some(method))?;
        Some(self.finish(without(variant.clone(), "method")))
    }

    /// The arguments of the edit command `op`, plus the project's `path`
    /// it is applied to. `None` for a command the API does not have.
    pub fn command(&self, op: &str) -> Option<Value> {
        let variant = self
            .commands()
            .into_iter()
            .find(|variant| tag_of(variant, "op") == Some(op))?;
        let mut schema = without(variant, "op");
        add_required(&mut schema, "path", self.path_property());
        Some(self.finish(schema))
    }

    /// One type's schema by its Rust name - a `TextStyle`, say - inlined,
    /// for a tool that builds its own arguments around it.
    pub fn def(&self, name: &str) -> Option<Value> {
        let def = self.defs.get(name)?.clone();
        let mut kept = BTreeSet::new();
        let inlined = inline(def, &self.defs, &mut vec![name.to_owned()], &mut kept);
        // A type that nests itself would need its definitions carried; none
        // a tool builds around does, and `finish` is for whole schemas.
        Some(terse(inlined))
    }

    /// `edit_apply`'s arguments: the project's `path` and a command named
    /// by its `op` alone. The whole vocabulary is about a third of the tool
    /// list and most sessions use a few commands of it, so the list carries
    /// each command's name and first sentence, and [`Schemas::command_fields`]
    /// the rest when asked.
    pub fn edit_index(&self) -> Option<Value> {
        let variant = self
            .methods
            .iter()
            .find(|variant| tag_of(variant, "method") == Some("edit.apply"))?;
        let mut schema = without(variant.clone(), "method");
        schema["properties"]["command"] = self.index();
        Some(self.finish(schema))
    }

    /// The edit command `op` as `edit_apply`'s `command` takes it: `op`
    /// itself and every other field, with each type it uses carried once
    /// under `$defs` as the API writes it - whole descriptions, the type's
    /// own beside the field's - and a batch's commands referring to the
    /// index. `None` for a command the API does not have.
    pub fn command_fields(&self, op: &str) -> Option<Value> {
        let mut schema = self
            .commands()
            .into_iter()
            .find(|variant| tag_of(variant, "op") == Some(op))?;
        let index = |name: &str| SHARED.contains(&name).then(|| self.index());
        let defs = self.carried(&schema, &index);
        if !defs.is_empty() {
            schema["$defs"] = Value::Object(defs);
        }
        Some(schema)
    }

    /// The arguments of several methods, each under a name of its own, with
    /// each type they use once under `$defs`; `elsewhere` says of a type
    /// where its schema is instead.
    pub fn operations(&self, methods: &[(&str, &str)], elsewhere: &[(&str, &str)]) -> Value {
        let arguments = |method: &str| {
            let mut all = self.methods.iter();
            let variant = all.find(|variant| tag_of(variant, "method") == Some(method));
            without(variant.cloned().unwrap_or_default(), "method")
        };
        let operations: Map<String, Value> = methods
            .iter()
            .map(|(name, method)| ((*name).to_owned(), arguments(method)))
            .collect();
        let operations = Value::Object(operations);
        let defs = self.carried(&operations, &|name| {
            let (_, place) = elsewhere.iter().find(|(of, _)| *of == name)?;
            Some(json!({ "type": "object", "description": place }))
        });
        json!({ "operations": operations, "$defs": defs })
    }

    /// Every type `schema` leads to, by name, as the API writes it or as
    /// `instead` does.
    fn carried(
        &self,
        schema: &Value,
        instead: &dyn Fn(&str) -> Option<Value>,
    ) -> Map<String, Value> {
        let mut defs = Map::new();
        let mut pending: Vec<String> = references(schema).into_iter().collect();
        while let Some(name) = pending.pop() {
            if defs.contains_key(&name) {
                continue;
            }
            let Some(body) = instead(&name).or_else(|| self.defs.get(&name).cloned()) else {
                continue;
            };
            pending.extend(references(&body));
            defs.insert(name, body);
        }
        defs
    }

    /// `edit_schema`'s arguments: one of the commands' names.
    pub fn edit_schema_input(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "op": {
                    "type": "string",
                    "enum": self.ops(),
                    "description": "The edit command whose fields to give: an `op` from edit_apply's list.",
                },
            },
            "required": ["op"],
        })
    }

    /// Every edit command's name, in the API's order.
    pub(crate) fn ops(&self) -> Vec<String> {
        self.commands()
            .iter()
            .filter_map(|variant| tag_of(variant, "op").map(str::to_owned))
            .collect()
    }

    /// A command as its `op` and one line per command saying what it does;
    /// its other fields are allowed, and [`Schemas::command_fields`] says
    /// what they are. The description is this server's own: the API's, of
    /// the request's field and of `Command`, says how Rust holds a command
    /// and where the code gives it meaning, and nothing an agent can use
    /// that the commands' own notes do not.
    fn index(&self) -> Value {
        let lines: Vec<String> = self
            .commands()
            .iter()
            .filter_map(|variant| {
                let op = tag_of(variant, "op")?;
                let summary = variant
                    .get("description")
                    .and_then(Value::as_str)
                    .map(first_sentence)
                    .unwrap_or_default();
                Some(format!("{op}: {summary}"))
            })
            .collect();
        json!({
            "type": "object",
            "description": "One edit command: an `op` from this list and that command's own camelCase fields, which edit_schema {\"op\": \"<op>\"} gives with their types, ranges and limits.",
            "properties": {
                "op": {
                    "type": "string",
                    "enum": self.ops(),
                    "description": lines.join("\n"),
                },
            },
            "required": ["op"],
            "additionalProperties": true,
        })
    }

    /// Every edit command's alternative.
    fn commands(&self) -> Vec<Value> {
        self.defs
            .get("Command")
            .map(alternatives)
            .unwrap_or_default()
    }

    /// The `path` every project method takes, as the API describes it.
    fn path_property(&self) -> Value {
        self.method("project.get")
            .and_then(|schema| schema.pointer("/properties/path").cloned())
            .unwrap_or_else(|| json!({ "type": "string", "description": "Project folder." }))
    }

    /// Inlines every reference that can be, and carries the definitions of
    /// those that cannot. The carried ones - the whole edit vocabulary,
    /// for a tool that takes any command - are kept as the API writes
    /// them, each type once and referred to, with every description cut
    /// to its first sentence: complete, and a few thousand tokens of an
    /// agent's context rather than twenty.
    fn finish(&self, schema: Value) -> Value {
        let mut kept = BTreeSet::new();
        let mut schema = inline(schema, &self.defs, &mut Vec::new(), &mut kept);
        if schema.get("type").is_none() {
            schema["type"] = json!("object");
        }
        if !kept.is_empty() {
            let mut defs = Map::new();
            let mut pending: Vec<String> = kept.into_iter().collect();
            while let Some(name) = pending.pop() {
                if defs.contains_key(&name) {
                    continue;
                }
                let Some(def) = self.defs.get(&name) else {
                    continue;
                };
                let body = compact(def.clone());
                pending.extend(
                    references(&body)
                        .into_iter()
                        .filter(|other| !defs.contains_key(other)),
                );
                defs.insert(name, body);
            }
            schema["$defs"] = Value::Object(defs);
        }
        schema
    }
}

/// Every `#/$defs/` name `schema` refers to.
pub(crate) fn references(schema: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut stack = vec![schema];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(object) => {
                if let Some(Value::String(reference)) = object.get("$ref")
                    && let Some(name) = reference.strip_prefix("#/$defs/")
                {
                    found.insert(name.to_owned());
                }
                stack.extend(object.values());
            }
            Value::Array(items) => stack.extend(items.iter()),
            _ => {}
        }
    }
    found
}

/// A type a tool carries made short: every description to its first
/// sentence - what the field does, its unit and range - with the rest of
/// the API's prose left to `edit_schema`, which gives one command's fields
/// whole. Structure, types, defaults and limits are untouched.
fn terse(schema: Value) -> Value {
    match schema {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, value)| match (key.as_str(), value) {
                    ("description", Value::String(text)) => {
                        (key, Value::String(first_sentence(&text)))
                    }
                    (_, value) => (key, terse(value)),
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(terse).collect()),
        other => other,
    }
}

/// A definition made short: descriptions to their first sentence, and the
/// defaults that are whole objects - a style's every field - left out,
/// the field's own description saying what absent means.
fn compact(schema: Value) -> Value {
    match schema {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .filter(|(key, value)| {
                    !(key == "default" && (value.is_object() || value.is_array()))
                })
                .map(|(key, value)| match (key.as_str(), value) {
                    ("description", Value::String(text)) => {
                        (key, Value::String(first_sentence(&text)))
                    }
                    (_, value) => (key, compact(value)),
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(compact).collect()),
        other => other,
    }
}

/// The first sentence of a doc comment, on one line.
pub(crate) fn first_sentence(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match sentence_end(&flat) {
        Some(end) => flat[..=end].to_owned(),
        None => flat,
    }
}

/// Where the first sentence of `flat` ends: the first ". " that is not
/// after an abbreviation ("e.g.", "i.e.", "vs.") or an initial.
fn sentence_end(flat: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = flat[from..].find(". ") {
        let at = from + found;
        let word = flat[..at]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let abbreviated = word.chars().count() == 1
            || matches!(
                word.as_str(),
                "e.g" | "i.e" | "etc" | "vs" | "cf" | "approx" | "no" | "fig" | "dr" | "mr" | "mrs"
            );
        if !abbreviated {
            return Some(at);
        }
        from = at + 2;
    }
    None
}

/// The alternatives of a tagged enum's schema: `oneOf`, or `anyOf`.
fn alternatives(schema: &Value) -> Vec<Value> {
    ["oneOf", "anyOf"]
        .iter()
        .find_map(|key| schema.get(*key).and_then(Value::as_array))
        .cloned()
        .unwrap_or_default()
}

/// The constant an alternative's tag property holds.
fn tag_of<'a>(variant: &'a Value, tag: &str) -> Option<&'a str> {
    let property = variant.pointer(&format!("/properties/{tag}"))?;
    property.get("const").and_then(Value::as_str).or_else(|| {
        property
            .get("enum")
            .and_then(Value::as_array)
            .and_then(|values| values.first())
            .and_then(Value::as_str)
    })
}

/// An alternative without its tag: the property and its requirement.
fn without(mut variant: Value, tag: &str) -> Value {
    if let Some(properties) = variant.get_mut("properties").and_then(Value::as_object_mut) {
        properties.remove(tag);
    }
    if let Some(required) = variant.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|name| name.as_str() != Some(tag));
        if required.is_empty() {
            variant
                .as_object_mut()
                .map(|object| object.remove("required"));
        }
    }
    if variant.get("properties").is_none() {
        variant["properties"] = json!({});
    }
    variant
}

/// Adds a required property to an object schema.
fn add_required(schema: &mut Value, name: &str, property: Value) {
    schema["properties"][name] = property;
    let mut names = vec![json!(name)];
    if let Some(Value::Array(rest)) = schema.get_mut("required").map(Value::take) {
        names.extend(
            rest.into_iter()
                .filter(|other| other.as_str() != Some(name)),
        );
    }
    schema["required"] = Value::Array(names);
}

/// The types that stay references, defined once under `$defs`: the edit
/// command, which nests inside itself and is large enough that a tool
/// taking one should not carry it twice.
const SHARED: &[&str] = &["Command"];

/// `schema` with every `#/$defs/` reference replaced by its definition,
/// except one to a [`SHARED`] type or inside its own definition - which
/// stays, and is noted in `kept` - and with the `$schema` and `$defs` of a
/// root dropped.
fn inline(
    schema: Value,
    defs: &Map<String, Value>,
    stack: &mut Vec<String>,
    kept: &mut BTreeSet<String>,
) -> Value {
    match schema {
        Value::Object(mut object) => {
            object.remove("$schema");
            object.remove("$defs");
            if let Some(Value::String(reference)) = object.get("$ref")
                && let Some(name) = reference.strip_prefix("#/$defs/")
            {
                let name = name.to_owned();
                if SHARED.contains(&name.as_str())
                    || stack.contains(&name)
                    || !defs.contains_key(&name)
                {
                    kept.insert(name);
                    return Value::Object(object);
                }
                object.remove("$ref");
                stack.push(name.clone());
                let body = inline(defs[&name].clone(), defs, stack, kept);
                stack.pop();
                let body = terse(body);
                // What sat beside the reference - a field's own
                // description, its default - wins over the type's.
                let mut merged = match body {
                    Value::Object(body) => body,
                    other => return other,
                };
                for (key, value) in object {
                    let value = inline(value, defs, stack, kept);
                    merged.insert(key, value);
                }
                return Value::Object(merged);
            }
            Value::Object(
                object
                    .into_iter()
                    .map(|(key, value)| (key, inline(value, defs, stack, kept)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| inline(item, defs, stack, kept))
                .collect(),
        ),
        other => other,
    }
}

/// A small JSON Schema checker: enough of the 2020-12 vocabulary that
/// schemars writes - types, properties, required, items, enums and
/// constants, the three combinators, local references - to test that what
/// a tool's schema accepts is what its Rust type reads, and back.
#[cfg(test)]
pub(crate) fn check(schema: &Value, value: &Value, root: &Value, at: &str) -> Result<(), String> {
    let fail = |why: String| Err(format!("{at}: {why}"));
    let Some(object) = schema.as_object() else {
        return match schema {
            Value::Bool(false) => fail("nothing is allowed here".to_owned()),
            _ => Ok(()),
        };
    };
    if let Some(Value::String(reference)) = object.get("$ref") {
        let name = reference.trim_start_matches("#/$defs/");
        let Some(def) = root.pointer(&format!("/$defs/{name}")) else {
            return fail(format!("no definition {name}"));
        };
        check(def, value, root, at)?;
    }
    if let Some(kind) = object.get("type") {
        let kinds: Vec<&str> = match kind {
            Value::String(kind) => vec![kind.as_str()],
            Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let fits = |kind: &str| match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            "number" => value.is_number(),
            "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
            _ => true,
        };
        if !kinds.iter().any(|kind| fits(kind)) {
            return fail(format!("{value} is not {kinds:?}"));
        }
    }
    if let Some(constant) = object.get("const")
        && constant != value
    {
        return fail(format!("{value} is not {constant}"));
    }
    if let Some(Value::Array(allowed)) = object.get("enum")
        && !allowed.contains(value)
    {
        return fail(format!("{value} is not one of {allowed:?}"));
    }
    if let Some(number) = value.as_f64() {
        if let Some(minimum) = object.get("minimum").and_then(Value::as_f64)
            && number < minimum
        {
            return fail(format!("{number} is under {minimum}"));
        }
        if let Some(maximum) = object.get("maximum").and_then(Value::as_f64)
            && number > maximum
        {
            return fail(format!("{number} is over {maximum}"));
        }
    }
    if let Value::Object(fields) = value {
        let properties = object.get("properties").and_then(Value::as_object);
        if let Some(Value::Array(required)) = object.get("required") {
            for name in required.iter().filter_map(Value::as_str) {
                if !fields.contains_key(name) {
                    return fail(format!("{name} is required"));
                }
            }
        }
        for (name, field) in fields {
            match properties.and_then(|properties| properties.get(name)) {
                Some(property) => check(property, field, root, &format!("{at}.{name}"))?,
                None => {
                    if let Some(extra) = object.get("additionalProperties") {
                        check(extra, field, root, &format!("{at}.{name}"))?;
                    } else if properties.is_some()
                        && object.get("oneOf").is_none()
                        && object.get("anyOf").is_none()
                        && object.get("allOf").is_none()
                    {
                        return fail(format!("{name} is not a field the schema knows"));
                    }
                }
            }
        }
    }
    if let (Value::Array(items), Some(item)) = (value, object.get("items")) {
        for (index, element) in items.iter().enumerate() {
            check(item, element, root, &format!("{at}[{index}]"))?;
        }
    }
    if let Some(Value::Array(all)) = object.get("allOf") {
        for part in all {
            check(part, value, root, at)?;
        }
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(Value::Array(choices)) = object.get(key) {
            let fitting = choices
                .iter()
                .filter(|choice| check(choice, value, root, at).is_ok())
                .count();
            let ok = if key == "oneOf" {
                fitting == 1
            } else {
                fitting >= 1
            };
            if !ok {
                let why: Vec<String> = choices
                    .iter()
                    .filter_map(|choice| check(choice, value, root, at).err())
                    .take(3)
                    .collect();
                return fail(format!("{fitting} alternatives of {key} fit: {why:?}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn a_method_is_cut_out_without_its_tag_and_with_its_references_inlined() {
        let schemas = Schemas::generate();
        let open = schemas.method("project.open").expect("a method");
        assert_eq!(open["type"], "object");
        assert!(open["properties"].get("method").is_none());
        assert_eq!(open["required"], json!(["path"]));
        assert!(schemas.method("project.nope").is_none());
        let set_video = schemas.method("project.setVideo").expect("a method");
        assert!(
            set_video
                .pointer("/properties/video/properties/width")
                .is_some(),
            "VideoSettings inlined: {set_video}"
        );
        assert!(!set_video.to_string().contains("$ref"));
    }

    #[test]
    fn a_command_carries_the_project_path() {
        let schemas = Schemas::generate();
        let trim = schemas.command("trimClip").expect("a command");
        assert_eq!(
            trim.pointer("/properties/path/type"),
            Some(&json!("string"))
        );
        assert!(trim["properties"].get("op").is_none());
        let required = trim["required"].as_array().expect("required");
        assert!(required.contains(&json!("path")) && required.contains(&json!("clipId")));
        assert!(schemas.command("doTheThing").is_none());
    }

    #[test]
    fn the_tool_list_fits_an_agents_context() {
        // Every tool's schema sits in the agent's context for the whole
        // session. Measured at about 162 KB in all once shapes became
        // editable figures (#288), 61 KB of it the whole edit vocabulary
        // under edit_apply; cutting nested descriptions to one sentence
        // saved only 7% and lost what agents need. Measured again on
        // 2026-11-05 at 182 KB once upstream and the fork's own tools met,
        // 63 KB of it edit_apply's. On 2026-11-06, at 187,808 bytes over 55
        // tools (67,046 edit_apply's), edit_apply became an index of the
        // commands and edit_schema gives one command's fields: 131,586 over
        // 56, edit_apply 9,155, the largest clip_update at 27,756; with
        // command described in this server's words, 131,383 and edit_apply
        // 8,952. On 2026-12-19, at 149,557 bytes, every type inlined inside
        // a tool's arguments kept its first sentence only (the rest is
        // edit_schema's) and the cap was lowered to 140,000: 137,984 over 60
        // tools, clip_update the largest at 23,116. A type that grows past
        // these is worth a look before it ships.
        let toolbox = crate::tools::Toolbox::new();
        let sizes: Vec<(String, usize)> = toolbox
            .list()
            .iter()
            .map(|tool| (tool["name"].to_string(), tool.to_string().len()))
            .collect();
        let total: usize = sizes.iter().map(|(_, size)| size).sum();
        eprintln!("MCP tools/list: {total} bytes over {} tools", sizes.len());
        assert!(total < 140_000, "{total}: {sizes:?}");
        for (name, size) in &sizes {
            assert!(*size < 36_000, "{name}: {size}");
        }
    }

    fn batch_sample() -> Value {
        json!({ "op": "batch", "commands": [
            { "op": "addMedia", "item": { "path": "/m.mp4", "name": "m.mp4", "duration": 3.0, "kind": "video" } },
            { "op": "updateMarker", "markerId": "mk1", "time": 20.0 }
        ] })
    }

    #[test]
    fn edit_apply_lists_every_command_by_name_and_still_takes_any() {
        let schemas = Schemas::generate();
        let index = schemas.edit_index().expect("edit.apply");
        assert!(index.get("$defs").is_none(), "no vocabulary carried");
        assert_eq!(index["required"], json!(["path", "command"]));
        let op = &index["properties"]["command"]["properties"]["op"];
        let commands = schemas.commands();
        let ops: Vec<&str> = commands
            .iter()
            .filter_map(|variant| tag_of(variant, "op"))
            .collect();
        assert!(ops.len() > 50 && ops.contains(&"updateClip") && ops.contains(&"batch"));
        assert_eq!(op["enum"], json!(ops));
        let lines: Vec<&str> = op["description"].as_str().expect("said").lines().collect();
        assert_eq!(lines.len(), ops.len());
        assert!(
            lines
                .iter()
                .zip(&ops)
                .all(|(line, op)| line.starts_with(&format!("{op}: "))),
            "{lines:?}"
        );
        assert!(
            index["properties"]["command"]["description"]
                .as_str()
                .is_some_and(|text| text.contains("edit_schema"))
        );
        for command in [
            json!({ "op": "addTrack" }),
            json!({ "op": "setClipSpeed", "clipId": "c1", "speed": 2.0 }),
            batch_sample(),
        ] {
            let call = json!({ "path": "/p", "command": command });
            check(&index, &call, &index, "edit_apply").expect("an old call fits");
        }
    }

    #[test]
    fn each_command_has_its_whole_schema_on_demand() {
        let schemas = Schemas::generate();
        assert!(schemas.command_fields("doTheThing").is_none());
        for variant in schemas.commands() {
            let op = tag_of(&variant, "op").expect("tagged");
            let fields = schemas.command_fields(op).expect("a command");
            assert_eq!(
                fields.pointer("/properties/op/const"),
                Some(&json!(op)),
                "{op}"
            );
            let unresolved: Vec<String> = references(&fields)
                .into_iter()
                .filter(|name| fields.pointer(&format!("/$defs/{name}")).is_none())
                .collect();
            assert!(unresolved.is_empty(), "{op} refers to {unresolved:?}");
        }
        let update = schemas.command_fields("updateClip").expect("updateClip");
        let required = update["required"].as_array().expect("required");
        assert!(required.contains(&json!("clipId")) && required.contains(&json!("patch")));
        assert!(
            update
                .pointer("/$defs/ClipPatch/properties/volume/description")
                .is_some(),
            "{update}"
        );
        let batch = schemas.command_fields("batch").expect("batch");
        assert_eq!(
            batch.pointer("/properties/commands/items/$ref"),
            Some(&json!("#/$defs/Command"))
        );
        let index = schemas.edit_index().expect("edit.apply");
        assert_eq!(
            batch["$defs"]["Command"]["properties"],
            index["properties"]["command"]["properties"]
        );
        check(&batch, &batch_sample(), &batch, "batch").expect("fits");
    }

    /// What a schema says along one path of property names.
    #[derive(Default, Debug)]
    struct Said {
        types: BTreeSet<String>,
        required: BTreeSet<bool>,
        described: Vec<String>,
    }

    /// What `schema` says along each path of property names (`/a/b`, `[]`
    /// for an array's items, `{}` for a map's values), its references into
    /// `defs` followed - a batch's `Command` stays a name: the types,
    /// whether the property is required, and each description with its
    /// whitespace collapsed.
    fn said_along(schema: &Value, defs: &Value) -> BTreeMap<String, Said> {
        fn walk(
            node: &Value,
            path: &str,
            defs: &Value,
            through: &mut Vec<String>,
            out: &mut BTreeMap<String, Said>,
        ) {
            let Value::Object(object) = node else {
                return;
            };
            let here = out.entry(path.to_owned()).or_default();
            if let Some(Value::String(text)) = object.get("description") {
                here.described
                    .push(text.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            match object.get("type") {
                Some(Value::String(name)) => {
                    here.types.insert(name.clone());
                }
                Some(Value::Array(names)) => here
                    .types
                    .extend(names.iter().filter_map(Value::as_str).map(str::to_owned)),
                _ => {}
            }
            if let Some(Value::String(reference)) = object.get("$ref") {
                let name = reference.trim_start_matches("#/$defs/").to_owned();
                if SHARED.contains(&name.as_str()) || through.contains(&name) {
                    here.types.insert(format!("$ref {name}"));
                } else if let Some(def) = defs.get(&name) {
                    through.push(name);
                    walk(def, path, defs, through, out);
                    through.pop();
                }
            }
            let required: Vec<&str> = object
                .get("required")
                .and_then(Value::as_array)
                .map(|names| names.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            if let Some(Value::Object(properties)) = object.get("properties") {
                for (name, child) in properties {
                    let at = format!("{path}/{name}");
                    out.entry(at.clone())
                        .or_default()
                        .required
                        .insert(required.contains(&name.as_str()));
                    walk(child, &at, defs, through, out);
                }
            }
            for key in ["anyOf", "oneOf", "allOf"] {
                for part in object
                    .get(key)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    walk(part, path, defs, through, out);
                }
            }
            if let Some(items) = object.get("items") {
                walk(items, &format!("{path}[]"), defs, through, out);
            }
            if let Some(values @ Value::Object(_)) = object.get("additionalProperties") {
                walk(values, &format!("{path}{{}}"), defs, through, out);
            }
        }
        let mut out = BTreeMap::new();
        walk(schema, "", defs, &mut Vec::new(), &mut out);
        out
    }

    /// What `before` says that `after` does not, path by path: a path
    /// gone, a type it no longer allows, a property's requirement changed,
    /// or a description no description at that path holds.
    fn lost(before: &BTreeMap<String, Said>, after: &BTreeMap<String, Said>) -> Vec<String> {
        let mut lost = Vec::new();
        for (path, was) in before {
            let Some(now) = after.get(path) else {
                lost.push(format!("{path}: gone"));
                continue;
            };
            if !was.types.is_subset(&now.types) {
                lost.push(format!("{path}: types {:?} now {:?}", was.types, now.types));
            }
            if was.required != now.required {
                lost.push(format!(
                    "{path}: required {:?} now {:?}",
                    was.required, now.required
                ));
            }
            let all = now.described.join("\n");
            lost.extend(
                was.described
                    .iter()
                    .filter(|text| !all.contains(text.as_str()))
                    .map(|text| format!("{path}: description {text:?}")),
            );
        }
        lost
    }

    /// One command's alternative in the whole vocabulary, as `edit.apply`
    /// was listed before it became an index, with the types it carried.
    fn whole_vocabulary() -> (Vec<Value>, Value) {
        let whole = Schemas::generate()
            .method("edit.apply")
            .expect("edit.apply");
        let defs = whole["$defs"].clone();
        (alternatives(&defs["Command"]), defs)
    }

    /// Command by command: whatever the whole vocabulary said of a
    /// command's fields and the types they use, that command's own
    /// `edit_schema` result says - another command's same-named field does
    /// not count.
    #[test]
    fn no_name_or_description_of_the_whole_vocabulary_is_lost() {
        let schemas = Schemas::generate();
        let (variants, defs) = whole_vocabulary();
        assert_eq!(variants.len(), schemas.commands().len());
        let mut descriptions = 0;
        for variant in &variants {
            let op = tag_of(variant, "op").expect("tagged");
            let fields = schemas
                .command_fields(op)
                .unwrap_or_else(|| panic!("{op}: no edit_schema"));
            let before = said_along(variant, &defs);
            let missing = lost(&before, &said_along(&fields, &fields["$defs"]));
            assert!(missing.is_empty(), "{op}: {missing:?}");
            descriptions += before
                .values()
                .map(|said| said.described.len())
                .sum::<usize>();
        }
        assert!(descriptions > 300, "{descriptions}");
        let whole = schemas.method("edit.apply").expect("edit.apply");
        let index = schemas.edit_index().expect("edit.apply");
        assert_eq!(index["properties"]["path"], whole["properties"]["path"]);
    }

    /// The check is per command: `clipId` gone from `setClipSpeed`'s
    /// result is caught though many other commands have a `clipId`.
    #[test]
    fn a_field_one_command_lost_is_caught_though_others_have_it() {
        let schemas = Schemas::generate();
        let (variants, defs) = whole_vocabulary();
        let variant = variants
            .iter()
            .find(|variant| tag_of(variant, "op") == Some("setClipSpeed"))
            .expect("setClipSpeed");
        let mut fields = schemas.command_fields("setClipSpeed").expect("a command");
        fields["properties"]
            .as_object_mut()
            .expect("properties")
            .remove("clipId");
        let missing = lost(
            &said_along(variant, &defs),
            &said_along(&fields, &fields["$defs"]),
        );
        assert!(
            missing.iter().any(|why| why.starts_with("/clipId:")),
            "{missing:?}"
        );
        let others = variants
            .iter()
            .filter(|variant| tag_of(variant, "op") != Some("setClipSpeed"))
            .filter(|variant| variant.pointer("/properties/clipId").is_some())
            .count();
        assert!(others > 5, "{others}");
    }

    /// `edit_apply`'s `command` opens with where a command's fields are,
    /// and leaves out what the API's doc comments say of its Rust types.
    #[test]
    fn the_command_says_where_its_fields_are_and_not_how_rust_holds_it() {
        let schemas = Schemas::generate();
        let index = schemas.edit_index().expect("edit.apply");
        let said = index["properties"]["command"]["description"]
            .as_str()
            .expect("described");
        let opening = said.split_inclusive(". ").next().unwrap_or_default();
        assert!(opening.contains("edit_schema"), "{said}");
        let batch = schemas.command_fields("batch").expect("batch");
        let nested = batch["$defs"]["Command"]["description"]
            .as_str()
            .expect("described");
        for text in [said, nested] {
            for internal in ["Boxed", "request carries", "[`apply`]"] {
                assert!(!text.contains(internal), "{internal}: {text}");
            }
        }
    }

    #[test]
    fn a_batch_keeps_the_one_reference_it_must_and_carries_its_definition() {
        let schemas = Schemas::generate();
        let batch = schemas.command("batch").expect("a command");
        assert_eq!(
            batch.pointer("/properties/commands/items/$ref"),
            Some(&json!("#/$defs/Command"))
        );
        let command = batch.pointer("/$defs/Command").expect("carried");
        assert!(
            command
                .get("oneOf")
                .or_else(|| command.get("anyOf"))
                .is_some()
        );
        let sample = json!({
            "path": "/p",
            "commands": [
                { "op": "addTrack" },
                { "op": "batch", "commands": [{ "op": "addTimeline" }] }
            ]
        });
        check(&batch, &sample, &batch, "batch").expect("fits");
    }
}
