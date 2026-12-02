import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const [out]=process.argv.slice(2);
const src=readFileSync('src/reward-decay.atto','utf8');
const test=readFileSync('tests/reward-decay-boundaries.atto','utf8');
const lines=test.split('\n').filter(l=>/^\s+if reward_decay\(.*\) != -?\d+ then return \d+; fi$/.test(l));
assert.equal(lines.length,128);
for(let i=0;i<128;i++)assert.ok(lines[i].endsWith('then return '+(i+1)+'; fi'));
const recovered=[];
for(let batch=0;batch<8;batch++){
 const part=lines.slice(batch*16,(batch+1)*16);
 const guest=src+'\npub fnc main(): int {\n'+part.join('\n')+'\n    return 0;\n}\n';
 recovered.push(...part);
 assert.ok(guest.startsWith(src));
 writeFileSync(join(out,'batch-'+batch+'.atto'),guest,{flag:'wx'});
 console.log('PARTITION '+batch+' SHA256='+createHash('sha256').update(guest).digest('hex'));
}
assert.deepEqual(recovered,lines);
console.log('PRESERVED_ASSERTIONS=128');
