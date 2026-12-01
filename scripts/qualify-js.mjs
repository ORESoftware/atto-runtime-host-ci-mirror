import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileToProgramIRV2,compileProgramIRV2,compileProgramV2}=await import(pathToFileURL(join(resolve(process.env.ATTO_JS_ROOT),'src/program-v2.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
for(const name of ['ring','run','life']){
  const source=Buffer.concat([await readFile(name==='life'?'src/life.atto':'src/ring.atto'),await readFile('tests/'+name+'.atto')]);
  const decoded=new TextDecoder('utf-8',{fatal:true}).decode(source);
  const ir=JSON.parse(JSON.stringify(compileToProgramIRV2(decoded)));
  const esm=compileProgramIRV2(ir);
  assert.equal(esm,compileProgramV2(decoded),'direct and serialized IR emission differ');
  const module=await import('data:text/javascript;charset=utf-8,'+encodeURIComponent(esm));
  assert.equal(module.main(),0n);
  console.log(JSON.stringify({kind:'EXECUTED_JS',name,source:hash(source),esm:hash(esm),result:'0'}));
}
