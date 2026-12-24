use super::*;
use concat_project::modules::{Limits, Packing, ResourceKind};

#[test]
fn delivery_stage_take_consumes_once() {
    let mut store = ModuleDeliveryStore::new();
    let id = store.stage(Principal::Owner, "d".repeat(64), "pkg".into());
    assert_eq!(store.len(), 1);
    let taken = store.take(&id).unwrap();
    assert_eq!(taken.package_text, "pkg");
    assert!(store.take(&id).is_none(), "a delivery attempt consumes it");
    assert!(store.is_empty());
}

#[test]
fn ingest_and_package_through_the_store() {
    let mut ws = Workspace::new("store-ws", 1, Limits::default());
    let bytes = b"font-bytes";
    let descriptor = ResourceDescriptor {
        id: "font".into(),
        blob_digest: concat_project::modules::sha256_hex(bytes),
        kind: ResourceKind::FontFace,
        packing: Packing::Allowed,
        provenance_url: None,
        face_index: Some(1),
        variations: BTreeMap::new(),
    };
    let digest = ingest_resource(&mut ws, descriptor.clone(), bytes).unwrap();
    assert_eq!(digest, descriptor.blob_digest);
    assert_eq!(
        ingest_resource(&mut ws, descriptor.clone(), b"changed")
            .unwrap_err()
            .code(),
        "assetMismatch"
    );
}
