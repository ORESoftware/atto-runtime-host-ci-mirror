import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileToProgramIRV2,compileProgramIRV2,compileProgramV2}=await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT),'src/program-v2.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
const bytes=Buffer.concat(await Promise.all(["src/genome-learning.atto","src/specialization-gate.atto","src/inherited-specialization.atto"].map(p=>readFile(p))));
const source=new TextDecoder('utf-8',{fatal:true}).decode(bytes);
const ir=JSON.parse(JSON.stringify(compileToProgramIRV2(source)));
const esm=compileProgramIRV2(ir);
assert.equal(esm,compileProgramV2(source));
const module=await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm));
const values=[0n,4n,8n];
function ref(m,t,old,a,b,c,p){
 if(m<1n||m>7n||t<1n||t>8n||p<0n||p>15n||[a,b,c].some(v=>v<0n||v>256n))return -1n;
 const allowed=[0n,1n,2n].filter(r=>(m&(1n<<r))!==0n);
 if(old!==-1n&&!allowed.includes(old))return -1n;
 if(p<3n&&allowed.includes(p))return p;
 const score=[a,b,c];
 let best=allowed[0];
 for(const r of allowed)if(score[Number(r)]>score[Number(best)])best=r;
 return old===-1n||score[Number(best)]-score[Number(old)]>=t?best:old;
}
let grid=0,adjacent=0;
for(let m=1n;m<=7n;m++)for(let t=1n;t<=8n;t++)for(let old=-1n;old<3n;old++)
for(const a of values)for(const b of values)for(const c of values)for(let p=0n;p<16n;p++){
 const args=[m,t,old,a,b,c,p];assert.equal(module.inherited_specialization(...args),ref(...args));grid++;
}
for(let a=0n;a<=256n;a+=16n)for(let t=1n;t<=8n;t++)for(let d=-1n;d<=1n;d++){
 const args=[3n,t,0n,a,a+t+d,0n,3n];assert.equal(module.inherited_specialization(...args),ref(...args));adjacent++;
}
const invalid=[[0n,1n,-1n,0n,0n,0n,0n],[8n,1n,-1n,0n,0n,0n,0n],[7n,0n,-1n,0n,0n,0n,0n],[7n,9n,-1n,0n,0n,0n,0n],[7n,1n,-2n,0n,0n,0n,0n],[7n,1n,3n,0n,0n,0n,0n],[7n,1n,-1n,0n,0n,0n,16n],[7n,1n,-1n,9223372036854775807n,0n,0n,0n],[7n,1n,-1n,-9223372036854775808n,0n,0n,0n]];
for(const args of invalid)assert.equal(module.inherited_specialization(...args),-1n);
assert.equal(grid,96768);assert.equal(adjacent,408);
console.log(JSON.stringify({kind:'EXECUTED_JS_INHERITED_SPECIALIZATION',source:hash(bytes),esm:hash(esm),grid,adjacent,negative:invalid.length}));
