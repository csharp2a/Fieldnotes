use notes_api::{ApiEndpointManifest, remove_endpoint_manifest, write_endpoint_manifest};
use std::fs;

#[test]
fn endpoint_manifest_is_discoverable_and_cleaned_up_for_its_process() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("api-endpoint-1234.json");
    let manifest = ApiEndpointManifest {
        schema_version: 1,
        pid: 1234,
        base_url: "http://127.0.0.1:43123".to_owned(),
    };

    write_endpoint_manifest(&path, &manifest).unwrap();
    let saved: ApiEndpointManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, manifest);
    assert!(remove_endpoint_manifest(&path, 1234).unwrap());
    assert!(!path.exists());
}

#[test]
fn endpoint_cleanup_does_not_remove_another_process_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("api-endpoint-1234.json");
    let manifest = ApiEndpointManifest {
        schema_version: 1,
        pid: 1234,
        base_url: "http://127.0.0.1:43123".to_owned(),
    };

    write_endpoint_manifest(&path, &manifest).unwrap();
    assert!(!remove_endpoint_manifest(&path, 5678).unwrap());
    assert!(path.exists());
}

#[test]
fn endpoint_manifest_refuses_non_loopback_listeners() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("api-endpoint-1234.json");
    let manifest = ApiEndpointManifest {
        schema_version: 1,
        pid: 1234,
        base_url: "http://0.0.0.0:43123".to_owned(),
    };

    assert!(write_endpoint_manifest(&path, &manifest).is_err());
    assert!(!path.exists());
}
