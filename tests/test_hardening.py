import json
import pathlib
import re
import unittest
from contracts.strict_json import load_and_validate, MAX_WIRE_BYTES

ROOT = pathlib.Path(__file__).resolve().parents[1] / "contracts" / "v1"
SCHEMA = json.loads((ROOT / "deployment-intent.schema.json").read_text())
WIT = (ROOT / "deployment-intent.wit").read_text()
TSP = (ROOT / "deployment-intent.tsp").read_text()
CAP = (ROOT / "capability-authority.wit").read_text()
BASE = {"version": 1, "request_id": "req-1", "tenant_id": "tenant-a",
        "backend": "llvm", "artifact_digest": "sha256:" + "a"*64,
        "memory_bytes": 1048576, "cpu_millis": 1000}

def wit_fields(text):
    m = re.search(r"record\s+deployment-intent\s*\{([^}]*)\}", text)
    if not m:
        raise AssertionError("missing deployment WIT record")
    return dict((k, v.strip()) for k, v in re.findall(r"(?m)^\s*([a-z-]+):\s*([^,\n]+)", m.group(1)))

def tsp_fields(text):
    result = {}
    for name, typ in re.findall(r"(?m)^\s*([a-z][a-z0-9_]*)\s*:\s*([^;\n]+);", text):
        result.setdefault(name, set()).add(typ.strip())
    return result

WIT_EXPECTED = {
    "version": "u32", "request-id": "string", "tenant-id": "string",
    "backend": "backend", "artifact-digest": "string",
    "memory-bytes": "u64", "cpu-millis": "u32",
}
TSP_EXPECTED = {
    "version": {"1"}, "request_id": {"string"}, "tenant_id": {"string"},
    "backend": {"Backend"}, "artifact_digest": {"string"},
    "memory_bytes": {"uint64"}, "cpu_millis": {"uint32"},
}
class HardeningTests(unittest.TestCase):
    def test_structural_projection(self):
        self.assertEqual(wit_fields(WIT), WIT_EXPECTED)
        self.assertEqual(tsp_fields(TSP), TSP_EXPECTED)
        self.assertEqual(set(SCHEMA["properties"]), {k.replace("-", "_") for k in WIT_EXPECTED})
        self.assertEqual(set(SCHEMA["required"]), set(SCHEMA["properties"]))

    def test_projection_mutation_detection(self):
        self.assertNotEqual(wit_fields(WIT.replace("memory-bytes: u64", "memory-bytes: u32")), WIT_EXPECTED)
        self.assertNotEqual(tsp_fields(TSP.replace("cpu_millis: uint32;", "cpu_millis: string;")), TSP_EXPECTED)

    def test_capability_resource_is_host_minted_and_borrowed(self):
        self.assertRegex(CAP, r"\bresource\s+deployment-capability\s*;")
        self.assertRegex(CAP, r"authorize:\s*func\(capability:\s*borrow<deployment-capability>")
        self.assertRegex(CAP, r"revoke:\s*func\(capability:\s*own<deployment-capability>")
        self.assertNotIn("constructor(", CAP)
        self.assertNotIn("access_token", CAP)
        m = re.search(r"enum\s+access-error\s*\{([^}]*)\}", CAP)
        self.assertIsNotNone(m)
        self.assertEqual({part.strip() for part in m.group(1).split(",") if part.strip()},
                         {"denied", "expired", "revoked", "wrong-tenant"})

    def test_all_five_backends_have_valid_payloads(self):
        for backend in ["java", "llvm", "wasm", "forge", "net"]:
            value = {**BASE, "backend": backend}
            with self.subTest(backend=backend):
                self.assertEqual(load_and_validate(json.dumps(value), SCHEMA), value)

    def test_type_confusion_matrix(self):
        bad_text = [None, True, 123, 1.5, [], {}, ""]
        bad_num = [None, True, False, "500", 0, -1, 1.5, [], {}]
        groups = [
            ("request_id", bad_text), ("tenant_id", bad_text),
            ("backend", [None, True, 123, [], {}, "LLVM", "other"]),
            ("artifact_digest", [None, True, 123, [], {}, "", "sha256:" + "g"*64,
                                 "sha256:" + "a"*64 + "\n"]),
            ("memory_bytes", bad_num), ("cpu_millis", bad_num),
            ("version", [None, True, False, -1, 2, "1", 1.0]),
        ]
        count = 0
        for name, forbidden in groups:
            for replacement in forbidden:
                with self.subTest(name=name, value=repr(replacement)):
                    with self.assertRaises(ValueError):
                        load_and_validate(json.dumps({**BASE, name: replacement}), SCHEMA)
                count += 1
        self.assertGreaterEqual(count, 54)

    def test_boundary_rejection(self):
        bad = [
            {**BASE, "request_id": "x"*129}, {**BASE, "tenant_id": "x"*129},
            {**BASE, "artifact_digest": "sha256:" + "a"*63},
            {**BASE, "artifact_digest": "sha256:" + "a"*65},
            {**BASE, "artifact_digest": "sha256:" + "a"*64 + "\n"},
            {**BASE, "memory_bytes": 1048575}, {**BASE, "memory_bytes": 1099511627777},
            {**BASE, "cpu_millis": 0}, {**BASE, "cpu_millis": 60001},
            {**BASE, "access_token": "leaked"}, {k: v for k, v in BASE.items() if k != "tenant_id"},
        ]
        for record in bad:
            with self.subTest(record=str(record)[:100]):
                with self.assertRaises(ValueError):
                    load_and_validate(json.dumps(record), SCHEMA)

    def test_reject_ambiguous_or_noncanonical_json(self):
        raw = json.dumps(BASE)
        for key in BASE:
            duplicate = raw[:-1] + ", " + json.dumps(key) + ": " + json.dumps(BASE[key]) + "}"
            with self.subTest(key=key):
                with self.assertRaises(ValueError):
                    load_and_validate(duplicate, SCHEMA)
        for candidate in [b"\xff", b"{", b"null", b"[]", b"{}", b" "*(MAX_WIRE_BYTES+1),
                          json.dumps({**BASE, "version": 1.0}),
                          json.dumps({**BASE, "tenant_id": "\ud800"}),
                          raw[:-1] + ', "ignored": NaN}']:
            with self.subTest(candidate=repr(candidate[:80])):
                with self.assertRaises((ValueError, UnicodeError)):
                    load_and_validate(candidate, SCHEMA)

if __name__ == "__main__":
    unittest.main()
