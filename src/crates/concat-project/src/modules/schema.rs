// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `node_schema`: the JSON of each kind, of a definition and of its edits.
//!
//! What follows from the types the parser decodes into is generated into
//! `schema/schemas.json`, and what follows from the input table the
//! validator reads is added here. The file is checked in because making it
//! takes schemars, which only the `schema` feature brings; a test with that
//! feature compares the two.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::kinds::{self, Input, Kind, Takes};
use super::{Binding, ModuleError, Unit, brief};

const SCHEMAS: &str = include_str!("schema/schemas.json");

/// The entry of `schemas.json` that is only a part of the others.
pub(super) const BINDING: &str = "binding";

/// The forms a binding outside `inputs` can take, where not all of them
/// can ever be right.
const FORMS: [(&str, &str, &[&str]); 7] = [
    ("composite.ordered", "/properties/surface", &["nodeOutput"]),
    (
        "composite.ordered",
        "/properties/items/items/properties/picture",
        &["nodeOutput"],
    ),
    ("composite.list", "/properties/surface", &["nodeOutput"]),
    ("text.basic", "/properties/surface", &["nodeOutput"]),
    ("composite.list", "/properties/items", &["nodeOutput"]),
    (
        "compound.repeat",
        "/properties/count",
        &["literalScalar", "parameterRef"],
    ),
    (
        "compound.call",
        "/properties/bindings/additionalProperties",
        &["literalScalar", "literalColor", "parameterRef"],
    ),
];

/// The JSON schema of one registry kind, of a `definition` or of the
/// `editOps` of one batch. It has the shape and what can be said of each
/// field alone; the server still validates all of it.
pub fn node_schema(name: &str) -> Result<String, ModuleError> {
    let mut schemas: BTreeMap<String, Value> =
        serde_json::from_str(SCHEMAS).expect("the generated schemas are JSON");
    let binding = schemas.remove(BINDING).expect("the schema of a binding");
    let mut schema = schemas.remove(name).ok_or_else(|| {
        ModuleError::UnknownNodeKind(format!(
            "no schema for {:?}, only for definition, editOps and each kind: {}",
            brief(name),
            kinds::names()
        ))
    })?;
    let kind = kinds::find(name);
    if let Some(kind) = kind {
        complete(kind, &binding, &mut schema);
    }
    let version = kind.map_or(1, |kind| kind.version);
    schema["$id"] = json!(format!("creation-module/{name}/v{version}"));
    Ok(schema.to_string())
}

/// What every node id has to be.
pub(super) const NODE_ID: &str = " It is not empty, has no white space at either end and no control \
character, and no other node of the definition has it.";

/// Adds what the registry knows of a kind to the schema of its fields.
fn complete(kind: &Kind, binding: &Value, node: &mut Value) {
    node["properties"]["version"] =
        json!({"const": kind.version, "description": "Registry version."});
    if let Value::String(id) = &mut node["properties"]["id"]["description"] {
        id.push_str(NODE_ID);
    }
    if !kind.inputs.is_empty() {
        let named = kind.inputs.iter();
        let named: Map<String, Value> = named
            .map(|input| (input.name.to_owned(), of_input(input, binding)))
            .collect();
        let required = kind.inputs.iter().filter(|input| input.required);
        let required: Vec<&str> = required.map(|input| input.name).collect();
        let inputs = &mut node["properties"]["inputs"];
        inputs["properties"] = Value::Object(named);
        inputs["required"] = json!(required);
        inputs["additionalProperties"] = json!(false);
    }
    for (_, at, forms) in FORMS.iter().filter(|(of, ..)| *of == kind.name) {
        let binding = node.pointer_mut(at).expect("a binding of this kind");
        let all = binding["oneOf"].as_array_mut();
        all.expect("the forms of a binding").retain(|form| {
            let name = &form["properties"]["kind"]["const"];
            forms.iter().any(|taken| name == taken)
        });
    }
    node["x-output"] = json!({"type": kind.makes});
    // The ports of a plain call are those of what it calls.
    if kind.name != "compound.call" {
        node["x-output"]["port"] = json!("value");
    }
}

fn of_input(input: &Input, binding: &Value) -> Value {
    // One of each form, in the order they are declared.
    let samples = [
        Binding::LiteralScalar {
            value: 0.0,
            unit: Unit::Unitless,
        },
        Binding::LiteralColor { rgba: [0.0; 4] },
        Binding::NodeOutput {
            node: String::new(),
            port: String::new(),
        },
        Binding::ParameterRef {
            parameter_id: String::new(),
        },
    ];
    let all = binding["oneOf"].as_array().expect("the forms of a binding");
    let taken = all.iter().zip(&samples);
    let taken = taken.filter(|(_, sample)| input.admits(sample));
    let mut forms: Vec<Value> = taken.map(|(form, _)| form.clone()).collect();
    let mut text = input.text.to_owned();
    if let Takes::Scalar(numbers) = input.takes {
        let literal = &mut forms[0]["properties"];
        if let Some(unit) = numbers.unit {
            literal["unit"] = json!({"const": unit});
        }
        for (word, bound) in [
            ("minimum", numbers.least),
            ("exclusiveMinimum", numbers.above),
            ("maximum", numbers.most),
        ] {
            if let Some(bound) = bound {
                literal["value"][word] = json!(bound);
            }
        }
        if numbers.unit == Some(Unit::Fraction) {
            text.push_str(" As a fraction it is a share of the module's length, not seconds.");
        }
    }
    json!({"description": text, "oneOf": forms})
}
