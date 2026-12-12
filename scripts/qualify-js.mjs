import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const args = process.argv.slice(2);
assert.ok(args.length === 0 || (args.length === 1 && args[0] === '--audit'),
    'usage: node scripts/qualify-js.mjs [--audit]');
const audit = args[0] === '--audit';
const { compileToProgramIRV2, compileProgramIRV2, compileProgramV2 } =
    await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT), 'src/program-v2.mjs')));
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const recursion = 'error: program v2: recursive call graph unsupported pending fuel budget';
const fixtures = [
    ['ring', 'ring', '9cdba7842b491e6a24d7d24503eda7973acccbf8ae40fd27c2e072e0ba53a2c0', recursion],
    ['run', 'ring', 'eab4f9d91a883b7e5903760d9a11d3bdc578c00c5beee2518772ccdc9152ad29', recursion],
    ['life', 'life', 'b7b15bce0645bc8d4de7b422e35593fa6f7656795aecddf75c9d9c0584ecc9b8',
        'error: program v2: LOCAL_BRANCH_SCOPE_UNSUPPORTED at 100:13'],
];

if (audit) {
    // Demonstrate that this compiler can execute the separately qualified acyclic guest.
    await import('./qualify-js-acyclic.mjs');
    const reducedFixtures = [
        ['js-recursion', recursion],
        ['js-branch-local', 'error: program v2: LOCAL_BRANCH_SCOPE_UNSUPPORTED at 3:13'],
    ];
    for (const [name, message] of reducedFixtures) {
        const source = await readFile('tests/admission/' + name + '.atto', 'utf8');
        const expected = { name: 'ProgramCompileError', message };
        assert.throws(() => compileToProgramIRV2(source), expected, name + ' IR admission changed');
        assert.throws(() => compileProgramV2(source), expected, name + ' ESM admission changed');
        console.log(JSON.stringify({ kind: 'UNSUPPORTED_JS_REDUCED', name, diagnostic: message }));
    }
}

for (const [name, kernel, expectedHash, message] of fixtures) {
    const source = Buffer.concat([await readFile('src/' + kernel + '.atto'),
        await readFile('tests/' + name + '.atto')]);
    assert.equal(hash(source), expectedHash, name + ' fixture bytes changed');
    const decoded = new TextDecoder('utf-8', { fatal: true }).decode(source);
    if (audit) {
        const expected = { name: 'ProgramCompileError', message };
        assert.throws(() => compileToProgramIRV2(decoded), expected, name + ' IR admission changed');
        assert.throws(() => compileProgramV2(decoded), expected, name + ' ESM admission changed');
        console.log(JSON.stringify({ kind: 'UNSUPPORTED_JS', name, source: expectedHash, diagnostic: message }));
        continue;
    }
    const ir = JSON.parse(JSON.stringify(compileToProgramIRV2(decoded)));
    const esm = compileProgramIRV2(ir);
    assert.equal(esm, compileProgramV2(decoded), 'direct and serialized IR emission differ');
    const module = await import('data:text/javascript;charset=utf-8,' + encodeURIComponent(esm));
    assert.equal(module.main(), 0n);
    console.log(JSON.stringify({ kind: 'EXECUTED_JS', name, source: expectedHash, esm: hash(esm), result: '0' }));
}
