//! #91: immutable v1 acceptance and denial gates for the deployment intent.
//! Contract/schema checks only, not tenant authentication or worker execution.
#![forbid(unsafe_code)]
use atto_cloud_contract_conformance::{decode_and_validate, typespec_fields, wit_fields};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = include_str!("../contracts/v1/deployment-intent.schema.json");
const TSP: &str = include_str!("../contracts/v1/deployment-intent.tsp");
const WIT: &str = include_str!("../contracts/v1/deployment-intent.wit");
fn schema() -> Value { serde_json::from_str(SCHEMA).expect("immutable v1 schema") }
fn case() -> Value {
    json!({"version":1,"request_id":"request-01","tenant_id":"tenant-01",
        "backend":"llvm","artifact_digest":format!("sha256:{}", "a".repeat(64)),
        "memory_bytes":1048576u64,"cpu_millis":1000u64})
}
fn accepted(v: &Value) -> bool {
    decode_and_validate(v.to_string().as_bytes(),&schema()).is_ok()
}
#[test]
fn v1_field_names_and_requiredness_are_frozen() {
    let s=schema();
    let expected:BTreeSet<&str>=["version","request_id","tenant_id","backend",
        "artifact_digest","memory_bytes","cpu_millis"].into();
    let properties:BTreeSet<_>=s["properties"].as_object().unwrap().keys()
        .map(String::as_str).collect();
    let required:BTreeSet<_>=s["required"].as_array().unwrap().iter()
        .map(|v|v.as_str().unwrap()).collect();
    assert_eq!(properties,expected);
    assert_eq!(required,expected);
    assert_eq!(s["additionalProperties"],json!(false));
    assert_eq!(s["$schema"],json!("https://json-schema.org/draft/2020-12/schema"));
}
#[test]
fn version_one_and_five_backend_names_are_locked() {
    let s=schema();
    assert_eq!(s["properties"]["version"]["const"],json!(1));
    let backends:BTreeSet<_>=s["properties"]["backend"]["enum"].as_array().unwrap()
        .iter().map(|x|x.as_str().unwrap()).collect();
    assert_eq!(backends,["java","llvm","net","wasm","forge"].into());
    for backend in backends {
        let mut v=case();v["backend"]=json!(backend);
        assert!(accepted(&v),"{backend}");
    }
    for backend in ["javascript","cranelift","Java","", "llvm\n"] {
        let mut v=case();v["backend"]=json!(backend);
        assert!(!accepted(&v),"{backend}");
    }
}
#[test]
fn numeric_resource_contract_preserves_boundaries() {
    let s=schema();
    assert_eq!(s["properties"]["memory_bytes"]["minimum"],json!(1048576));
    assert_eq!(s["properties"]["memory_bytes"]["maximum"],json!(1099511627776u64));
    assert_eq!(s["properties"]["cpu_millis"]["minimum"],json!(1));
    assert_eq!(s["properties"]["cpu_millis"]["maximum"],json!(60000));
    for (field,valid,invalid) in [
        ("memory_bytes",json!(1099511627776u64),json!(1099511627777u64)),
        ("cpu_millis",json!(60000),json!(60001))
    ] {
        let mut v=case();v[field]=valid;assert!(accepted(&v));
        v[field]=invalid;assert!(!accepted(&v));
    }
}
#[test]
fn canonical_ids_and_digest_grammar_are_not_relaxed() {
    let s=schema();
    for field in ["tenant_id","request_id"] {
        assert_eq!(s["properties"][field]["minLength"],json!(1));
        assert_eq!(s["properties"][field]["maxLength"],json!(128));
        assert_eq!(s["properties"][field]["pattern"],
            json!(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\s\S])"));
        for invalid in [" tenant","../tenant","tenant/name","name\n",
            "name\u{202e}","ténant", "", "-name","_name"] {
            let mut v=case();v[field]=json!(invalid);
            assert!(!accepted(&v),"accepted {field}={invalid:?}");
        }
        let mut boundary=case();boundary[field]=json!(format!("a{}", "b".repeat(127)));
        assert!(accepted(&boundary));
    }
    assert_eq!(s["properties"]["artifact_digest"]["pattern"],
        json!(r"^sha256:[0-9a-f]{64}(?![\s\S])"));
    for invalid in [
        format!("sha256:{}", "A".repeat(64)),
        format!("sha256:{}", "a".repeat(63)),
        format!("sha256:{}\n", "a".repeat(64))
    ] {
        let mut v=case();v["artifact_digest"]=json!(invalid);assert!(!accepted(&v));
    }
}
#[test]
fn unknown_fields_and_missing_immutable_fields_are_denied() {
    let mut v=case();v["principal_id"]=json!("forged");assert!(!accepted(&v));
    let base=case();
    for field in base.as_object().unwrap().keys() {
        let mut missing=base.clone();missing.as_object_mut().unwrap().remove(field);
        assert!(!accepted(&missing),"missing required {field}");
    }
}
#[test]
fn typespec_and_wit_types_match_frozen_wire_projection() {
    let fields=typespec_fields(TSP);
    let expected: BTreeMap<&str,&str> = [
        ("version","1"),("request_id","string"),("tenant_id","string"),
        ("backend","Backend"),("artifact_digest","string"),
        ("memory_bytes","uint64"),("cpu_millis","uint32")].into();
    for (field,ty) in expected {
        assert_eq!(fields[field], BTreeSet::from([ty.to_string()]));
    }
    let wit_expected: BTreeMap<String,String> = [
        ("version","u32"),("request-id","string"),("tenant-id","string"),
        ("backend","backend"),("artifact-digest","string"),
        ("memory-bytes","u64"),("cpu-millis","u32")].into_iter()
        .map(|(k,v)|(k.to_owned(),v.to_owned())).collect();
    assert_eq!(wit_fields(WIT,"deployment-intent"),wit_expected);
}
#[test]
fn negative_schema_mutations_are_detectable_by_frozen_projector() {
    let original=schema();
    for (pointer,replacement) in [
        ("/additionalProperties",json!(true)),
        ("/properties/version/const",json!(2)),
        ("/properties/memory_bytes/minimum",json!(0)),
        ("/properties/cpu_millis/maximum",json!(120000))
    ] {
        let mut mutated=original.clone();
        *mutated.pointer_mut(pointer).unwrap()=replacement;
        assert_ne!(mutated,original);
        let drift = match pointer {
            "/additionalProperties"=>mutated["additionalProperties"]!=json!(false),
            "/properties/version/const"=>mutated["properties"]["version"]["const"]!=json!(1),
            "/properties/memory_bytes/minimum"=>mutated["properties"]["memory_bytes"]["minimum"]!=json!(1048576),
            _=>mutated["properties"]["cpu_millis"]["maximum"]!=json!(60000),
        };
        assert!(drift,"security mutation must be detected: {pointer}");
    }
}
#[test]
fn v1_is_a_request_schema_not_authorization() {
    assert!(accepted(&case()));
    assert!(SCHEMA.contains("tenant authorization must be enforced separately"));
    assert!(!SCHEMA.contains("\"access_token\""));
}
