use super::*;
fn migrate(document: &Value) -> Option<Map<String, Value>> {
    let mut document = document.as_object()?.clone();
    if document_version(&Value::Object(document.clone())) > DOCUMENT_VERSION {
        return None;
    }
    for migration in MIGRATIONS {
        (migration.apply)(&mut document);
    }
    Some(document)
}
#[test] fn candidate_legacy_gate(){ assert!(migrate(&serde_json::json!({"version":3,"prototypeRequires":"short-carry-v1"})).is_none()); println!("OBS unchanged legacy migrate rejects v3 before migrations"); }
