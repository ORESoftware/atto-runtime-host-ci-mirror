import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileToProgramIRV2,compileProgramIRV2,compileProgramV2}=await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT),'src/program-v2.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
const bytes=await readFile('src/genome-learning.atto');
const source=new TextDecoder('utf-8',{fatal:true}).decode(bytes);
const ir=JSON.parse(JSON.stringify(compileToProgramIRV2(source)));
const esm=compileProgramIRV2(ir);
assert.equal(esm,compileProgramV2(source));
const module=await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm));
const scores=[0n,128n,256n];
let cases=0;
for(let mask=1n;mask<=7n;mask++)for(const a of scores)for(const b of scores)for(const c of scores)for(let phase=0n;phase<16n;phase++){
  const permitted=[0n,1n,2n].filter(r=>(mask & (1n<<r))!==0n);
  const values=[a,b,c];
  let want=permitted[0];
  for(const r of permitted)if(values[Number(r)]>values[Number(want)])want=r;
  if(phase<3n && permitted.includes(phase))want=phase;
  assert.equal(module.genome_role_select(mask,a,b,c,phase),want);
  cases++;
}
const invalid=[[0n,0n,0n,0n,0n],[8n,0n,0n,0n,0n],[1n,-1n,0n,0n,0n],[1n,0n,257n,0n,0n],[1n,0n,0n,257n,0n],[1n,0n,0n,0n,-1n],[1n,0n,0n,0n,16n],[9223372036854775807n,0n,0n,0n,0n],[-9223372036854775808n,0n,0n,0n,0n],[7n,9223372036854775807n,0n,0n,0n]];
for(const args of invalid)assert.equal(module.genome_role_select(...args),-1n);
assert.equal(cases,3024);
console.log(JSON.stringify({kind:'EXECUTED_JS_GENOME_SELECTOR',source:hash(bytes),esm:hash(esm),cases,negative:invalid.length}));
