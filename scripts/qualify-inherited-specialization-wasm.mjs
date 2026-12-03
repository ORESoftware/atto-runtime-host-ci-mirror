// Test orchestration only; both actual guests are unchanged AttoLang.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile,writeFile,mkdtemp,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const {compileOresToWasm,readBoundedRegularFile}=await import(pathToFileURL(join(resolve(process.env.ATTO_WASM_ROOT),'scripts/compile-ores.mjs')));
const hash=b=>createHash('sha256').update(b).digest('hex');
const compilerBytes=(await readBoundedRegularFile(resolve(process.env.ORESLANG_LLVMC),256*1024*1024,'compiler snapshot unavailable')).bytes;
const digest=hash(compilerBytes);
const scratch=await mkdtemp(join(tmpdir(),'biology-wasm-'));
try {
  const compiler=join(scratch,'compiler');
  await writeFile(compiler,compilerBytes,{flag:'wx',mode:0o500});
  for(const name of ['inherited-specialization']){
    const source=join(scratch,name+'.atto'), output=join(scratch,name+'.wasm');
    const bytes=Buffer.concat([await readFile('src/genome-learning.atto'),await readFile('src/specialization-gate.atto'),await readFile('src/inherited-specialization.atto'),await readFile('tests/inherited-specialization-boundaries.atto')]);
    await writeFile(source,bytes,{flag:'wx',mode:0o400});
    const result=await compileOresToWasm({compiler,compilerSha256:digest,source,output,operatorProfile:'canonical-i64-v5'});
    assert.equal(result.compilerSha256,digest);
    assert.equal(result.sourceSha256,hash(bytes));
    const wasm=await readFile(output);
    assert.equal(result.wasmSha256,hash(wasm));
    const module=await WebAssembly.compile(wasm);
    assert.deepEqual(WebAssembly.Module.imports(module),[]);
    const instance=await WebAssembly.instantiate(module,{});
    assert.equal(instance.exports.main(),0n);
    console.log(JSON.stringify({kind:'EXECUTED_WASM',name,source:result.sourceSha256,wasm:result.wasmSha256,compiler:digest,result:'0'}));
  }
}finally{await rm(scratch,{recursive:true,force:true});}
