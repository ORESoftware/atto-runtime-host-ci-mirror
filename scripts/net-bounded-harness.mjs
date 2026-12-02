import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const [sourcePath,testPath,out]=process.argv.slice(2);
const source=readFileSync(sourcePath,'utf8'),test=readFileSync(testPath,'utf8');
assert.equal(createHash('sha256').update(source+test).digest('hex'),'82e46cc0c770b9526da5ded814cb631f3f4e6972971dc2877ed4c6e1b102560b');
const lines=test.split('\n').filter(line=>/^\s+if .* then return \d+; fi$/.test(line));
assert.equal(lines.length,128);
for(let i=0;i<128;i++)assert.ok(lines[i].endsWith('then return '+(i+1)+'; fi'));
let harness='';
for(let batch=0;batch<8;batch++){
    harness+='fnc acyclic_batch_'+batch+'(): int {\n'+lines.slice(batch*16,(batch+1)*16).join('\n')+'\n    return 0;\n}\n';
}
harness+='pub fnc main(): int {\n';
for(let batch=0;batch<8;batch++){
    harness+='    val r'+batch+': int = acyclic_batch_'+batch+'();\n    if r'+batch+' != 0 then return r'+batch+'; fi\n';
}
harness+='    return 0;\n}\n';
assert.deepEqual(harness.split('\n').filter(l=>/^\s+if .* then return \d+; fi$/.test(l)),lines);
writeFileSync(out,source+harness);
console.log('ORIGINAL_CHECKS_PRESERVED 128; 8 functions, 16 checks per function');
console.log('BOUNDED_HARNESS_SHA256='+createHash('sha256').update(source+harness).digest('hex'));
