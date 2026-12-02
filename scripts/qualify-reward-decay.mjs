import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileToProgramIRV2,compileProgramIRV2,compileProgramV2}=await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT),'src/program-v2.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
const bytes=await readFile('src/reward-decay.atto');
const source=new TextDecoder('utf-8',{fatal:true}).decode(bytes);
const ir=JSON.parse(JSON.stringify(compileToProgramIRV2(source)));
const esm=compileProgramIRV2(ir);
assert.equal(esm,compileProgramV2(source));
const module=await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm));
let cases=0;
for(let s=0n;s<=256n;s++)for(let d=0n;d<=16n;d++){
  assert.equal(module.reward_decay(s,d),s<d?0n:s-d);
  cases++;
}
for(const [s,d] of [[-1n,0n],[257n,0n],[0n,-1n],[0n,17n],[9223372036854775807n,16n],[256n,9223372036854775807n],[-9223372036854775808n,0n],[0n,-9223372036854775808n]])assert.equal(module.reward_decay(s,d),-1n);
console.log(JSON.stringify({kind:'EXECUTED_JS',source:hash(bytes),esm:hash(esm),cases,negative:8}));
