use atto_cloud_contract_conformance::{decode_and_validate, typespec_fields, wit_fields, MAX_WIRE_BYTES};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = include_str!("../contracts/v1/deployment-intent.schema.json");
const TSP: &str = include_str!("../contracts/v1/deployment-intent.tsp");
const WIT: &str = include_str!("../contracts/v1/deployment-intent.wit");
const CAP: &str = include_str!("../contracts/v1/capability-authority.wit");

fn schema() -> Value { serde_json::from_str(SCHEMA).unwrap() }
fn intent() -> Value { json!({"version":1,"request_id":"req-1","tenant_id":"tenant-a",
    "backend":"llvm","artifact_digest":format!("sha256:{}", "a".repeat(64)),
    "memory_bytes":1048576,"cpu_millis":1000}) }
fn check(v: &Value) -> Result<Value,String> {decode_and_validate(v.to_string().as_bytes(),&schema())}
fn reject(v: Value) {assert!(check(&v).is_err(),"accepted invalid deployment intent: {v}");}

#[test]
fn supports_all_five_backend_contract_shapes() {
    assert!(jsonschema::draft202012::meta::is_valid(&schema()));
    for backend in ["java","llvm","wasm","forge","net"] {
        let mut v=intent(); v["backend"]=json!(backend);
        assert_eq!(check(&v).unwrap(),v);
    }
}
#[test]
fn rejects_invalid_digests_and_numeric_limits() {
    for digest in ["sha256:".to_string(),"sha256:".to_string()+"b".repeat(63).as_str(),
        format!("sha256:{}", "b".repeat(65)), format!("sha256:{}", "G".repeat(64)),
        format!("sha256:{}\n", "a".repeat(64)), "http://example.test".to_string()] {
        let mut v=intent();v["artifact_digest"]=json!(digest);reject(v);
    }
    for (field,value) in [
        ("memory_bytes",json!(1048575)), ("memory_bytes",json!(1099511627777u64)),
        ("memory_bytes",json!(-1)), ("cpu_millis",json!(0)),("cpu_millis",json!(60001)),
        ("cpu_millis",json!(true)),("version",json!(2)),
    ] {
        let mut v=intent();v[field]=value;reject(v);
    }
}
#[test]
fn rejects_tenant_spoofing_fields_and_type_confusion() {
    let invalid_text=[json!(null),json!(true),json!(false),json!(123),json!(1.5),json!([]),json!({})];
    let invalid_number=[json!(null),json!(true),json!(false),json!("123"),json!(1.5),json!([]),json!({}),json!(-1),json!(0)];
    let mut n=0;
    for field in ["request_id","tenant_id","backend","artifact_digest"] {
        for value in &invalid_text {
            let mut v=intent();v[field]=value.clone();reject(v);n+=1;
        }
    }
    for field in ["memory_bytes","cpu_millis"] {
        for value in &invalid_number {
            let mut v=intent();v[field]=value.clone();reject(v);n+=1;
        }
    }
    for value in &invalid_text {
        let mut v=intent();v["version"]=value.clone();reject(v);n+=1;
    }
    for field in ["request_id","tenant_id"] {
        let mut v=intent();v[field]=json!("");reject(v);
        let mut v=intent();v[field]=json!("x".repeat(129));reject(v);
    }
    for extra in ["access_token","secret","principal","credentials","impersonate"] {
        let mut v=intent();v[extra]=json!("not-authorized");reject(v);
    }
    assert!(n>=49);
}
#[test]
fn rejects_duplicate_keys_invalid_utf8_floats_and_oversize() {
    let v=intent();let encoded=v.to_string();
    for key in v.as_object().unwrap().keys() {
        let dup=format!("{},\"{}\":{}}}",&encoded[..encoded.len()-1],key,v[key]);
        assert!(decode_and_validate(dup.as_bytes(),&schema()).is_err());
    }
    for raw in [b"\xff".as_slice(),b"null",b"{}",b"[]",b"{",br#"{"a":{"x":1,"x":2}}"#,
                br#"{"version":1.0}"#,br#"{"version":1e0}"#,br#"{"foo":NaN}"#,
                br#"{"tenant_id":"\ud800"}"#,br#"{"a":1}{"b":2}"#] {
        assert!(decode_and_validate(raw,&schema()).is_err(),"{raw:?}");
    }
    assert!(decode_and_validate(&vec![b' ';MAX_WIRE_BYTES+1],&schema()).is_err());
}
#[test]
fn enforce_field_type_projection_and_detect_mutations() {
    let expected: BTreeMap<String,String>=[
        ("version","u32"),("request-id","string"),("tenant-id","string"),
        ("backend","backend"),("artifact-digest","string"),("memory-bytes","u64"),("cpu-millis","u32")
    ].into_iter().map(|(k,v)|(k.into(),v.into())).collect();
    assert_eq!(wit_fields(WIT,"deployment-intent"),expected);
    assert_ne!(wit_fields(&WIT.replace("memory-bytes: u64","memory-bytes: u32"),"deployment-intent"),expected);
    let json_fields: BTreeSet<_>=schema()["properties"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(json_fields, expected.keys().map(|x|x.replace('-',"_")).collect());
    let types=typespec_fields(TSP);
    for (name,typ) in [("version","1"),("request_id","string"),("tenant_id","string"),
                       ("backend","Backend"),("artifact_digest","string"),
                       ("memory_bytes","uint64"),("cpu_millis","uint32")] {
        assert_eq!(types[name],BTreeSet::from([typ.to_string()]));
    }
    assert_ne!(typespec_fields(&TSP.replace("cpu_millis: uint32;","cpu_millis: string;")),types);
}
#[test]
fn capability_wit_is_opaque_with_borrow_and_consuming_revoke() {
    for required in ["resource deployment-capability;",
        "authorize: func(capability: borrow<deployment-capability>",
        "revoke: func(capability: own<deployment-capability>",
        "denied","expired","revoked","wrong-tenant"] {
        assert!(CAP.contains(required),"missing capability contract {required}");
    }
    assert!(!CAP.contains("constructor("));
    assert!(!CAP.contains("access_token"));
    assert!(TSP.contains("@minValue(1048576)"));
    assert!(TSP.contains("@maxValue(1099511627776)"));
    assert!(TSP.contains("@maxValue(60000)"));
}

#[test]
fn request_and_tenant_identifiers_reject_ambiguous_spellings() {
    // These values may reach logs, capability records and tenant lookup paths;
    // no normalization may silently merge two distinct identities at ingress.
    let invalid = [
        " leading", "trailing ", "tenant space", "tenant/name",
        r"tenant\name", "../tenant", ".hidden", "-initial", "_initial",
        "tenant\n", "tenant\r", "tenant\tid", "tenant\0id",
        "ténant", "te\u{043D}ant", "tenant\u{202E}abc", "tenant\u{200B}id",
        "👤", "",
    ];
    for field in ["request_id", "tenant_id"] {
        for id in invalid {
            let mut value = intent();
            value[field] = json!(id);
            reject(value);
        }
    }
}

#[test]
fn canonical_identifiers_accept_boundaries_and_match_typespec() {
    let boundary = format!("T{}", "n".repeat(127));
    for field in ["request_id", "tenant_id"] {
        for id in ["0", "R_001", "Tenant-42", boundary.as_str()] {
            let mut value = intent();
            value[field] = json!(id);
            assert_eq!(check(&value).unwrap(), value, "{field}: {id}");
        }
        let expected = r"^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\s\S])";
        assert_eq!(schema()["properties"][field]["pattern"], json!(expected));
    }
    // TypeSpec uses escaped backslashes inside its own string literal.
    let type_spec_pattern = r#"@pattern("^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\\s\\S])")"#;
    assert_eq!(TSP.matches(type_spec_pattern).count(), 2,
        "TypeSpec and the JSON Schema must project the same strict ID grammar");
}

#[test]
fn hosted_ci_binds_pr_head_tree_and_contract_files() {
    const CI: &str = include_str!("../.github/workflows/contract-conformance.yml");
    assert!(CI.contains("ref: "));
    assert!(CI.matches("github.event.pull_request.head.sha || github.sha").count() >= 2);
    assert!(CI.contains("EXPECTED_HEAD: "));
    assert!(CI.contains("test \"$(git rev-parse HEAD)\" = \"$EXPECTED_HEAD\""));
    assert!(CI.contains("git rev-parse 'HEAD^{tree}'"));
    assert!(CI.contains("test ! -L \"$f\""));
    assert!(CI.contains("git hash-object \"$f\""));
    assert!(CI.contains("git rev-parse \"HEAD:$f\""));
    for path in [
        ".github/workflows/contract-conformance.yml",
        "Cargo.toml", "Cargo.lock", "src/lib.rs", "tests/rust_contracts.rs",
        "deployment-intent.schema.json", "deployment-intent.tsp",
        "deployment-intent.wit", "capability-authority.wit",
    ] {
        assert!(CI.contains(path), "unbound contract blob: {path}");
    }
    assert!(CI.contains("cargo +1.88.0 test --locked --all-targets"));
    assert!(CI.contains("tsp compile contracts/v1/deployment-intent.tsp"));
    assert!(CI.contains("wasm-tools component wit contracts/v1"));
}
