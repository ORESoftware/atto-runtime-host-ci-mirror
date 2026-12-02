import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileToProgramIRV2,compileProgramIRV2,compileProgramV2}=await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT),'src/program-v2.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
const bytes=await readFile('src/specialization-gate.atto');
const source=new TextDecoder('utf-8',{fatal:true}).decode(bytes);
const ir=JSON.parse(JSON.stringify(compileToProgramIRV2(source)));
const esm=compileProgramIRV2(ir);
assert.equal(esm,compileProgramV2(source));
const module=await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm));
const expect=(a,b,t)=>a<0n||a>256n||b<0n||b>256n||t<1n||t>8n?-1n:(b-a>=t?1n:0n);
let cases=0;
for(let a=0n;a<=256n;a+=16n)for(let b=0n;b<=256n;b+=16n)for(let t=1n;t<=8n;t++){
 assert.equal(module.specialization_gate(a,b,t),expect(a,b,t));cases++;
}
for(let a=0n;a<=256n;a++)for(let t=1n;t<=8n;t++)for(let d=-1n;d<=1n;d++){
 const b=a+t+d;assert.equal(module.specialization_gate(a,b,t),expect(a,b,t));cases++;
}
const invalid=[[-1n,0n,1n],[257n,0n,1n],[0n,-1n,1n],[0n,257n,1n],[0n,256n,0n],[0n,256n,9n],[9223372036854775807n,0n,1n],[0n,0n,9223372036854775807n],[-9223372036854775808n,0n,1n]];
for(const args of invalid)assert.equal(module.specialization_gate(...args),-1n);
assert.equal(cases,8480);
console.log(JSON.stringify({kind:'EXECUTED_JS_SPECIALIZATION_GATE',source:hash(bytes),esm:hash(esm),cases,negative:invalid.length}));
