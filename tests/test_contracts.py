import json
import pathlib
import re
import unittest

from jsonschema import Draft202012Validator

ROOT = pathlib.Path(__file__).resolve().parents[1] / 'contracts' / 'v1'
SCHEMA = json.loads((ROOT / 'deployment-intent.schema.json').read_text())
TSP = (ROOT / 'deployment-intent.tsp').read_text()
WIT = (ROOT / 'deployment-intent.wit').read_text()
GOOD = {
    'version': 1, 'request_id': 'request-1', 'tenant_id': 'tenant-1',
    'backend': 'llvm', 'artifact_digest': 'sha256:' + 'a' * 64,
    'memory_bytes': 1048576, 'cpu_millis': 1000,
}
BAD = [
    {**GOOD, 'version': 2},
    {**GOOD, 'request_id': ''},
    {**GOOD, 'tenant_id': ''},
    {**GOOD, 'tenant_id': 'x' * 129},
    {**GOOD, 'backend': 'other'},
    {**GOOD, 'backend': 'LLVM'},
    {**GOOD, 'artifact_digest': 'sha256:' + 'g' * 64},
    {**GOOD, 'artifact_digest': 'sha256:' + 'a' * 63},
    {**GOOD, 'artifact_digest': 'http://example.test'},
    {**GOOD, 'memory_bytes': 1048575},
    {**GOOD, 'memory_bytes': 1099511627777},
    {**GOOD, 'memory_bytes': 1.5},
    {**GOOD, 'cpu_millis': 0},
    {**GOOD, 'cpu_millis': 60001},
    {**GOOD, 'cpu_millis': True},
    {**GOOD, 'credentials': 'never-in-contract'},
    {key: value for key, value in GOOD.items() if key != 'tenant_id'},
]

class ContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        Draft202012Validator.check_schema(SCHEMA)
        cls.validator = Draft202012Validator(SCHEMA)

    def test_accepted_backend_fixtures(self):
        for backend in SCHEMA['properties']['backend']['enum']:
            with self.subTest(backend=backend):
                self.assertTrue(self.validator.is_valid({**GOOD, 'backend': backend}))

    def test_security_and_boundary_negative_vectors(self):
        for payload in BAD:
            with self.subTest(payload=payload):
                self.assertFalse(self.validator.is_valid(payload), payload)

    def test_backend_enums_match_all_formats(self):
        json_values = set(SCHEMA['properties']['backend']['enum'])
        tsp_match = re.search(r'alias\s+Backend\s*=\s*([^;]+);', TSP)
        wit_match = re.search(r'enum\s+backend\s*\{([^}]*)\}', WIT)
        self.assertIsNotNone(tsp_match)
        self.assertIsNotNone(wit_match)
        tsp_values = set(re.findall(r'"([a-z]+)"', tsp_match.group(1)))
        wit_values = {value.strip() for value in wit_match.group(1).split(',') if value.strip()}
        self.assertEqual(json_values, {'java', 'llvm', 'wasm', 'forge', 'net'})
        self.assertEqual(json_values, tsp_values)
        self.assertEqual(json_values, wit_values)

    def test_fields_match_all_formats(self):
        wit_record = re.search(r'record\s+deployment-intent\s*\{([^}]*)\}', WIT)
        self.assertIsNotNone(wit_record)
        wit_names = set(re.findall(r'([a-z][a-z0-9-]*):', wit_record.group(1)))
        self.assertEqual(wit_names, {x.replace('_', '-') for x in SCHEMA['properties']})
        self.assertEqual(set(SCHEMA['required']), set(SCHEMA['properties']))
        for name in SCHEMA['properties']:
            with self.subTest(name=name):
                self.assertRegex(TSP, r'\b' + name + r'\s*:')

    def test_schema_closed_and_versioned(self):
        self.assertEqual(SCHEMA['$schema'], 'https://json-schema.org/draft/2020-12/schema')
        self.assertIs(SCHEMA['additionalProperties'], False)
        self.assertEqual(SCHEMA['properties']['version']['const'], 1)
        self.assertIn('package atto:cloud-contracts@1.0.0;', WIT)

if __name__ == '__main__':
    unittest.main()
