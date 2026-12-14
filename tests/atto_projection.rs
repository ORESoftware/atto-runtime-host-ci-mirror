use atto_cloud_contract_conformance::decode_and_validate;
use serde_json::{json, Value};

const SOURCE: &str = include_str!("../contracts/v1/deployment_intent.atto");
const SCHEMA: &str = include_str!("../contracts/v1/deployment-intent.schema.json");

// Strict, whole-source comparison to the intentionally tiny projection.
// This is not an Atto parser or a compiler/runtime refinement proof.
fn projection(schema: &Value) -> String {
    let p = &schema["properties"];
    format!("pub fnc valid_v1_version(int version): bool {{ return version == {}; }}\n\
             pub fnc valid_v1_memory_bytes(int memory_bytes): bool {{ return And(memory_bytes >= {}, memory_bytes <= {}); }}\n\
             pub fnc valid_v1_cpu_millis(int cpu_millis): bool {{ return And(cpu_millis >= {}, cpu_millis <= {}); }}",
        p["version"]["const"].as_i64().unwrap(),
        p["memory_bytes"]["minimum"].as_i64().unwrap(),
        p["memory_bytes"]["maximum"].as_i64().unwrap(),
        p["cpu_millis"]["minimum"].as_i64().unwrap(),
        p["cpu_millis"]["maximum"].as_i64().unwrap())
}
fn tokens(source: &str) -> Vec<&str> {
    // Only whole-line comments are permitted; preserve token boundaries.
    source.lines().filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::split_whitespace).collect()
}
fn conforms(source: &str, schema: &Value) -> bool {
    let expected = projection(schema);
    tokens(source) == tokens(&expected)
}

#[test]
fn exact_source_projection_matches_schema() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    assert!(conforms(SOURCE, &schema));
}

#[test]
fn rejects_semantic_drift_and_false_positive_substrings() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    for (old, new) in [
        ("version == 1", "version == 2"),
        ("memory_bytes >= 1048576", "memory_bytes >= 0"),
        ("memory_bytes <= 1099511627776", "memory_bytes <= 1099511627777"),
        ("cpu_millis >= 1", "cpu_millis >= 0"),
        ("cpu_millis <= 60000", "cpu_millis <= 60001"),
        ("return And(", "return Or("),
        ("return version == 1;", "return true; // version == 1"),
        ("int version", "float version"),
        ("return version == 1;", "return version == 1; return true;"),
    ] {
        assert!(SOURCE.contains(old));
        assert!(!conforms(&SOURCE.replacen(old, new, 1), &schema), "{old} -> {new}");
    }
    assert!(!conforms(&format!("{SOURCE}\npub fnc unrelated(): bool {{ return true; }}"), &schema));
    assert!(!conforms(&SOURCE.replace("pub fnc", "pubfnc"), &schema));
}

#[test]
fn boundary_matrix_matches_actual_wire_validator() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let mut checked = 0;
    for version in [-1i64, 0, 1, 2, i64::MAX] {
        for memory in [i64::MIN, -1, 0, 1048575, 1048576, 1048577, 1099511627775, 1099511627776, 1099511627777, i64::MAX] {
            for cpu in [i64::MIN, -1, 0, 1, 2, 59999, 60000, 60001, i64::MAX] {
                let v = json!({"version":version,"request_id":"req-1","tenant_id":"tenant-a",
                    "backend":"llvm","artifact_digest":format!("sha256:{}", "a".repeat(64)),
                    "memory_bytes":memory,"cpu_millis":cpu});
                let expected = version == 1 && (1048576..=1099511627776).contains(&memory)
                    && (1..=60000).contains(&cpu);
                assert_eq!(decode_and_validate(v.to_string().as_bytes(), &schema).is_ok(), expected, "{v}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 450);
    println!("ATTO_NUMERIC_PROJECTION_WIRE_BOUNDARY_PASS cases={checked} scope=source-and-host-validator-only");
}
