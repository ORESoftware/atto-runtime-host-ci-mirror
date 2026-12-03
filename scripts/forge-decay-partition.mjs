import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';

const [out] = process.argv.slice(2);
assert.equal(process.argv.length, 3, 'usage: node scripts/forge-decay-partition.mjs OUTPUT_DIRECTORY');

const source = readFileSync('src/reward-decay.atto');
const test = new TextDecoder('utf-8', { fatal: true }).decode(readFileSync('tests/reward-decay-boundaries.atto'));
const checks = [...test.matchAll(/^(    if reward_decay\(.+\) != -?\d+ then return (\d+); fi)$/gm)];
assert.equal(checks.length, 128);
for (const [index, check] of checks.entries()) {
    assert.equal(Number(check[2]), index + 1, 'assertion IDs must be contiguous');
}

const batches = Array.from({ length: 8 }, (_, index) =>
    checks.slice(index * 16, (index + 1) * 16).map(check => check[1]).join('\n'));

// Recognize the whole harness, including its dispatch sequence. A matching
// assertion count alone could discard a nonmatching statement during partition.
const original = [
    '// Fixed boundary corpus; return first failing comparison ID.',
    ...batches.map((body, index) => `fnc decay_batch_${index}(): int {\n${body}\n    return 0;\n}`),
    'pub fnc main(): int {',
    ...batches.flatMap((_, index) => [
        `    val r${index}: int = decay_batch_${index}();`,
        `    if r${index} != 0 then return r${index}; fi`,
    ]),
    '    return 0;',
    '}',
    '',
].join('\n');
assert.equal(test, original, 'unexpected structure or executable statement in original test harness');

for (const [index, body] of batches.entries()) {
    const harness = Buffer.from(`\npub fnc main(): int {\n${body}\n    return 0;\n}\n`);
    const guest = Buffer.concat([source, harness]);
    writeFileSync(join(out, `batch-${index}.atto`), guest, { flag: 'wx' });
    console.log(`PARTITION ${index} SHA256=${createHash('sha256').update(guest).digest('hex')}`);
}
console.log('PRESERVED_ASSERTIONS=128');
