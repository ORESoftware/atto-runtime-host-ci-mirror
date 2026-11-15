import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const source = readFileSync(new URL('../contracts/v1/deployment_intent.atto', import.meta.url), 'utf8');
const schema = JSON.parse(readFileSync(new URL('../contracts/v1/deployment-intent.schema.json', import.meta.url), 'utf8'));
function gate(code, name) {
    const matches = new RegExp('pub\\s+fnc\\s+' + name + '\\s*\\([^)]*\\)\\s*:\\s*bool\\s*\\{([^}]*)\\}').exec(code);
    return matches?.[1] || '';
}
function conforms(code) {
    const p = schema.properties;
    return gate(code,'valid_v1_version').includes('version == ' + p.version.const)
      && gate(code,'valid_v1_memory_bytes').includes(
        'And(memory_bytes >= ' + p.memory_bytes.minimum + ', memory_bytes <= ' + p.memory_bytes.maximum + '))
      && gate(code,'valid_v1_cpu_millis').includes(
        'And(cpu_millis >= ' + p.cpu_millis.minimum + ', cpu_millis <= ' + p.cpu_millis.maximum + '));
}
test('AttoLang numeric projections match canonical v1 JSON Schema', () => {
    assert.equal(conforms(source), true);
    assert.equal(schema.additionalProperties, false);
    assert.deepEqual(schema.properties.backend.enum, ['java','llvm','wasm','forge','net']);
});
test('mutations fail, including bumped schema version and widened resource bounds', () => {
    for (const [from, to] of [['version == 1','version == 2'],
        ['memory_bytes <= 1099511627776','memory_bytes <= 1099511627777'],
        ['memory_bytes >= 1048576','memory_bytes >= 0'],
        ['cpu_millis <= 60000','cpu_millis <= 60001'],
        ['cpu_millis >= 1','cpu_millis >= 0']]) {
        assert.ok(source.includes(from));
        assert.equal(conforms(source.replace(from, to)), false);
    }
});
test('numeric projection has no tenant authorization or runtime effects', () => {
    assert.doesNotMatch(source, /\b(?:spawn|send|deploy|authorize|place_order)\s*\(/i);
    assert.doesNotMatch(source, /&&/);
});
