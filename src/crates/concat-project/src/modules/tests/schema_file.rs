//! Makes `schema/schemas.json` from the types the parser decodes into, and
//! compares the two.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde_json::{Value, json};

use super::*;
use crate::modules::kinds::KINDS;
use crate::modules::schema::{BINDING, NODE_ID};

/// The text of `schemas.json`: each schema by its name, on a line of its
/// own.
fn generate_schemas() -> String {
    let nodes = schema::<Node>();
    let mut schemas = vec![(BINDING, schema::<Binding>())];
    for kind in &KINDS {
        let mut variants = nodes["oneOf"].as_array().into_iter().flatten();
        let node = variants.find(|node| node["properties"]["kind"]["const"] == kind.name);
        schemas.push((kind.name, node.expect("a kind the parser reads").clone()));
    }
    let mut definition = schema::<Definition>();
    definition["properties"]["nodes"]["items"] = any_node();
    schemas.push(("definition", definition));
    let mut edit = schema::<EditOp>();
    for op in edit["oneOf"].as_array_mut().into_iter().flatten() {
        if let Some(node) = op["properties"].get_mut("AddNode") {
            *node = any_node();
        }
    }
    let text =
        "The edits of one batch, applied in order. Only the definition they end in is validated.";
    let edits = json!({"type": "array", "description": text, "items": edit});
    schemas.push(("editOps", edits));
    let lines = schemas.iter();
    let lines: Vec<String> = lines
        .map(|(name, schema)| format!("{}: {schema}", json!(name)))
        .collect();
    format!("{{\n{}\n}}\n", lines.join(",\n"))
}

fn schema<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
        settings.meta_schema = None;
    });
    let mut schema = settings
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    tidy(&mut schema);
    schema
}

/// Leaves out what says nothing of the JSON, and gives every branch of a
/// flattened enum the fields around it: apart, neither half could refuse
/// a field it does not know.
fn tidy(schema: &mut Value) {
    let Value::Object(rules) = schema else {
        return;
    };
    for word in ["title", "format", "default"] {
        rules.remove(word);
    }
    if rules.contains_key("const") {
        rules.retain(|word, _| word == "const" || word == "description");
    }
    if let Some(Value::String(text)) = rules.get_mut("description") {
        *text = text.replace("\n\n", " ").replace('\n', " ");
    }
    for word in ["items", "additionalProperties"] {
        rules.get_mut(word).into_iter().for_each(tidy);
    }
    let fields = rules.get_mut("properties").and_then(Value::as_object_mut);
    fields
        .into_iter()
        .flatten()
        .for_each(|(_, field)| tidy(field));
    let branches = rules.get_mut("oneOf").and_then(Value::as_array_mut);
    branches.into_iter().flatten().for_each(tidy);
    if rules.contains_key("oneOf")
        && let Some(Value::Object(around)) = rules.remove("properties")
    {
        let required = rules.remove("required").unwrap_or_else(|| json!([]));
        rules.remove("type");
        for branch in rules["oneOf"].as_array_mut().into_iter().flatten() {
            let fields = branch["properties"]
                .as_object_mut()
                .expect("a branch with a tag");
            fields.extend(around.clone());
            let own = branch["required"]
                .as_array_mut()
                .expect("a branch with a tag");
            own.extend(required.as_array().into_iter().flatten().cloned());
            branch["additionalProperties"] = json!(false);
        }
    }
}

/// A node where the kind is not known yet.
fn any_node() -> Value {
    let kinds: Vec<&str> = KINDS.iter().map(|kind| kind.name).collect();
    json!({
        "type": "object",
        "description": "A node. The schema of its kind has the version and all other fields.",
        "properties": {
            "id": {"type": "string", "description": format!("Node identity.{NODE_ID}")},
            "kind": {"enum": kinds},
            "version": {"type": "integer"},
        },
        "required": ["id", "kind", "version"],
    })
}

/// Run with `WRITE_SCHEMAS=1` to write the file anew.
#[test]
fn the_checked_in_schemas_are_what_the_types_generate() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/modules/schema/schemas.json"
    );
    let made = generate_schemas();
    if std::env::var_os("WRITE_SCHEMAS").is_some() {
        std::fs::write(file, &made).unwrap();
    }
    // A checkout on Windows may end its lines in CRLF.
    let kept = std::fs::read_to_string(file).unwrap();
    let kept = kept.replace("\r\n", "\n");
    let old: Vec<&str> = made
        .lines()
        .filter(|line| !kept.contains(*line))
        .filter_map(|line| line.get(..30))
        .collect();
    assert!(kept == made, "written by hand or out of date: {old:?}");
}
