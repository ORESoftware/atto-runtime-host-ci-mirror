//! Cross-repository source-of-truth acceptance/rejection vectors for tenant IDs.
#![forbid(unsafe_code)]
use atto_cloud_contract_conformance::decode_and_validate;
use serde_json::{json,Value};
const SCHEMA:&str=include_str!("../contracts/v1/deployment-intent.schema.json");
const VECTORS:&str=include_str!("../contracts/v1/tenant-id-v1-vectors.json");
fn schema()->Value{serde_json::from_str(SCHEMA).unwrap()}
fn sample()->Value{
    json!({"version":1,"request_id":"request-1","tenant_id":"tenant-1",
        "backend":"llvm","artifact_digest":format!("sha256:{}", "a".repeat(64)),
        "memory_bytes":1048576,"cpu_millis":1000})
}
#[test]
fn v1_vectors_are_bounded_and_match_deployment_intent() {
    let vectors:Value=serde_json::from_str(VECTORS).unwrap();
    let schema=schema();
    assert_eq!(vectors["contract"],json!("atto.co/tenant-id/v1"));
    assert_eq!(vectors["max_utf8_bytes"],json!(128));
    assert_eq!(vectors["normalization"],json!("none"));
    assert_eq!(vectors["case_sensitive"],json!(true));
    assert_eq!(vectors["grammar"],schema["properties"]["tenant_id"]["pattern"]);
    assert_eq!(schema["properties"]["tenant_id"]["pattern"],
        schema["properties"]["request_id"]["pattern"]);
    // The deployment request_id currently uses this *same syntax* but
    // remains a separate semantic namespace from tenant_id.
    for field in ["tenant_id","request_id"] {
        for id in vectors["accepted"].as_array().unwrap() {
            let name=id.as_str().unwrap();
            assert!((1..=128).contains(&name.len())&&name.is_ascii());
            let mut input=sample();input[field]=json!(name);
            assert!(decode_and_validate(input.to_string().as_bytes(),&schema).is_ok(),
                "rejected approved {field}: {name:?}");
        }
        for id in vectors["rejected"].as_array().unwrap() {
            let name=id.as_str().unwrap();
            let mut input=sample();input[field]=json!(name);
            assert!(decode_and_validate(input.to_string().as_bytes(),&schema).is_err(),
                "accepted invalid {field}: {name:?}");
        }
    }
}
#[test]
fn case_variant_tenant_id_is_not_collapsed_by_ingress() {
    let schema=schema();
    let mut upper=sample();upper["tenant_id"]=json!("Tenant_42");
    let mut lower=sample();lower["tenant_id"]=json!("tenant_42");
    assert_ne!(upper["tenant_id"],lower["tenant_id"]);
    assert_eq!(decode_and_validate(upper.to_string().as_bytes(),&schema).unwrap(),upper);
    assert_eq!(decode_and_validate(lower.to_string().as_bytes(),&schema).unwrap(),lower);
}
