// Actual Chromium + web workers + Rust-compiled compiler + guest Wasm.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {mkdtemp,readFile,rm} from 'node:fs/promises';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
const root=new URL('.',import.meta.url), tmp=await mkdtemp(join(tmpdir(),'atto-rust-browser-'));
const requests=[];
const files=new Map([
  ['/index.html',[new URL('./browser/index.html',import.meta.url),'text/html; charset=utf-8']],
  ['/worker.mjs',[new URL('./browser/worker.mjs',import.meta.url),'text/javascript; charset=utf-8']],
  ['/atto_compiler.wasm',[new URL('../target/wasm32-unknown-unknown/release/atto_compiler.wasm',import.meta.url),'application/wasm']],
]);
const server=createServer(async(req,res)=>{
  requests.push({method:req.method,path:req.url});
  const entry=files.get(req.url||'');
  if(req.method!=='GET'||!entry){res.writeHead(404);res.end('Not found');return}
  try{const body=await readFile(entry[0]);res.writeHead(200,{'content-type':entry[1],'x-content-type-options':'nosniff','cache-control':'no-store'});res.end(body)}
  catch{res.writeHead(404);res.end('missing')}
});
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label){
  let last;
  for(let i=0;i<400;i++){
    try{const value=await fn();if(value)return value;last=value}catch(e){last=e.message}
    await sleep(100);
  }
  throw new Error(label+' timed out: '+last);
}
let chrome,ws;
try{
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const browser=process.env.CHROME_BIN||'/usr/bin/google-chrome';
  chrome=spawn(browser,['--headless=new','--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-first-run','--no-proxy-server','--disable-background-networking','--remote-debugging-port=0','--user-data-dir='+tmp,'about:blank'],{stdio:['ignore','ignore','pipe']});
  let stderr='';chrome.stderr.on('data',x=>stderr=(stderr+x.toString()).slice(-2000));
  const port=await until(async()=>{
    if(chrome.exitCode!==null)throw new Error('Chrome exited: '+stderr);
    try{const value=Number((await readFile(join(tmp,'DevToolsActivePort'),'utf8')).split('\n')[0]);return value>0?value:null}catch{return null}
  },'chromium port');
  const targets=await (await fetch('http://127.0.0.1:'+port+'/json/list')).json();
  const page=targets.find(x=>x.type==='page'&&x.webSocketDebuggerUrl);
  assert.ok(page,'page target exists');
  ws=new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{ws.addEventListener('open',resolve,{once:true});ws.addEventListener('error',reject,{once:true})});
  let id=0;const pending=new Map();
  ws.addEventListener('message',event=>{
    const msg=JSON.parse(event.data);if(!pending.has(msg.id))return;
    const {resolve,reject}=pending.get(msg.id);pending.delete(msg.id);
    if(msg.error)reject(new Error(msg.error.message));else resolve(msg.result);
  });
  function command(method,params={}){
    return new Promise((resolve,reject)=>{
      const next=++id;pending.set(next,{resolve,reject});
      ws.send(JSON.stringify({id:next,method,params}));
    });
  }
  const evaluate=async code=>{
    const result=await command('Runtime.evaluate',{expression:code,returnByValue:true,awaitPromise:true});
    if(result.exceptionDetails)throw new Error(result.exceptionDetails.text);
    return result.result?.value;
  };
  async function run(kind,expected) {
    await click('run');
    return poll(async()=>{
      const s=await view();
      return !s?.runDisabled&&s.kind===kind&&(s.output?.includes(expected)||s.diagnostics?.includes(expected))?s:null;
    },'Run '+kind+' '+expected);
  }
  await cdp('Page.enable');
  await cdp('Runtime.enable');
  await cdp('Page.setDownloadBehavior',{behavior:'allow',downloadPath:downloads});
  await navigate(base);
  ok('static site resolves under /play/');

  const unformatted='fnc main() -> int {\nreturn 42;\n}\n';
  await source(unformatted);
  await click('check-format');
  await poll(async()=> (await js("document.querySelector('#status').textContent"))?.includes('Formatting differs'), 'format check (no mutation)');
  assert.equal((await view()).source,unformatted);
  await click('format');
  const formatted=await poll(async()=>{const s=await view();return s.source?.includes('\n  return 42;\n')?s:null;},'real formatter in browser worker');
  assert.equal(formatted.source.includes('\n  return 42;\n'),true);
  assert.equal(await js("document.querySelector('#syntax-layer').textContent"),formatted.source);
  await click('format');
  await poll(async()=> (await js("document.querySelector('#status').textContent"))?.includes('Already canonically formatted'),'format idempotence');
  assert.equal((await view()).source,formatted.source);
  await run('success','main() → 42');
  ok('canonical Rust formatter executes in browser worker; check is nonmutating, format idempotent and compiler still works');
  const malformed='fnc identity(int x) -> int do return x; end\n';
  await source(malformed);
  await click('format');
  await poll(async()=> (await js("document.querySelector('#status').textContent"))?.includes('Formatter rejected source'),'formatter failure');
  assert.equal((await view()).source,malformed);
  ok('formatter rejects invalid syntax without overwriting edited source');
  await example('hello');

  await example('fib');
  await poll(async () => (await view()).source?.includes('if n < 2 then'), 'conditional Fibonacci loaded');
  await example('fib-match');
  const matchFib = await poll(async () => { const s = await view(); return s.source?.includes('return match n over') ? s : null; }, 'match Fibonacci loaded');
  assert.equal(await js("document.querySelector('#example').value"), 'fib-match');
  assert.match(matchFib.source, /return match n over[\s\S]*default ->[\s\S]*,\s+end\s*\n}/);
  const matchedRun = await run('success', 'main() → 144');
  assert.match(matchedRun.output, /^0 1 1 2 3 5 8 13 21 34 \nmain\(\) → 144/);
  assert.equal(matchedRun.downloadDisabled, false);
  await example('fib');
  await poll(async () => (await view()).source?.includes('if n < 2 then'), 'conditional Fibonacci reloaded');
  const originalFib = await run('success', 'main() → 144');
  assert.match(originalFib.output, /^0 1 1 2 3 5 8 13 21 34 \nmain\(\) → 144/);
  ok('both Fibonacci dropdown variants compile and execute real Wasm with identical results');

  // Both source files now compile to genuine Wasm with JSPI suspension in
  // the disposable runner worker. A non-JSPI browser must fail closed.
  for (const [name, sourceMarker] of [
    ['suspends-await', 'suspends fnc delayedAnswer()'],
    ['task-future', 'val first = task {'],
  ]) {
    await example(name);
    await poll(async () => (await view()).source?.includes(sourceMarker), 'async ' + name + ' loaded');
    const executed = await run('success', 'main() → 42');
    assert.match(executed.output, /^42\nmain\(\) → 42/, 'real guest output: ' + name);
    assert.equal(executed.downloadDisabled, false, 'real downloadable Wasm: ' + name);
    assert.match(executed.bytes, /\d+ bytes/, 'guest binary size: ' + name);
    assert.match(executed.output, /2 cooperative yield\(s\)/, 'every await yields, including already-resolved task handles: ' + name);
  }
  ok('suspends/await and task/Future run as actual compiled Wasm via JSPI');
  await source('pub suspends fnc main(): int { val first = task { await rt.barrier(2); return 20; }; val second = task { await rt.barrier(2); return 22; }; return await first + await second; }');
  const barrier = await run('success', 'main() → 42');
  assert.match(barrier.output, /^main\(\) → 42/);
  ok('two Wasm tasks reach strict two-party barrier: no sequential/eager simulation');
  await source('pub suspends fnc main(): int { await 42; return await 42; }');
  const alreadyReady = await run('success', 'main() → 42');
  assert.match(alreadyReady.output, /main\(\) → 42/);
  assert.equal(alreadyReady.downloadDisabled, false);
  assert.match(alreadyReady.output, /2 cooperative yield\(s\)/, 'two immediate await sites must actually release worker carrier');
  ok('await 42; always yields twice to the Worker scheduler before returning 42');
  for (const [kind, program] of [
    ['bool', 'pub suspends fnc main(): int { val ready = await true; if ready then return 42; fi return 0; }'],
    ['float', 'pub suspends fnc main(): int { val ready: float = await 1.5; if ready > 1.0 then return 42; fi return 0; }'],
    ['string', 'pub suspends fnc main(): int { val ready = await "hello"; if ready eq "hello" then return 42; fi return 0; }'],
    ['nested', 'pub suspends fnc main(): int { return await (await 42); }'],
  ]) {
    await source(program);
    const result = await run('success', 'main() → 42');
    const count = kind === 'nested' ? 2 : 1;
    assert.match(result.output, new RegExp(count + ' cooperative yield\\(s\\)'), kind + ' loses value or does not suspend');
  }
  ok('bool, float, string and nested immediate awaits all survive genuine JSPI stack suspension');
  await source('pub define class Worker as pub suspends mtd answer(): int { await 21; return await 42; } end pub suspends fnc main(): int { val worker = new Worker(); return await worker.answer(); }');
  const classAwait = await run('success', 'main() → 42');
  assert.match(classAwait.output, /3 cooperative yield\(s\)/, 'suspends mtd and its caller must cooperatively yield');
  ok('suspends mtd and caller perform three real cooperative yields');
  await source('pub define class Worker as pub suspends mtd answer(): int { return await 42; } end pub fnc main(): int { val worker = new Worker(); return worker.answer(); }');
  const classEffect = await run('error', 'E_EFFECT');
  assert.equal(classEffect.bytes, '—');
  ok('non-suspends caller of suspends mtd is rejected without guest Wasm');
  await source('pub fnc main(): int { return await 42; }');
  const badEffect = await run('error', 'E_EFFECT');
  assert.equal(badEffect.bytes, '—');
  assert.equal(badEffect.downloadDisabled, true);
  ok('await remains an effect error in a non-suspending function');


  // Custom program library and syntax mirror, both on the real static origin.
  const customSource='fnc main() -> int { return 20 + 22; }';
  await js("(()=>{const e=document.querySelector('#example');e.value='custom:new';e.dispatchEvent(new Event('change',{bubbles:true}));})()");
  await source(customSource);
  await js("(()=>{document.querySelector('#program-name').value='Demo 42';document.querySelector('#save-custom').click()})()");
  const saved=await js("(()=>{const x=JSON.parse(localStorage.getItem('atto.playground.saved-programs.v1'));return {name:x?.[0]?.name,source:x?.[0]?.source,selected:document.querySelector('#example').value}})()");
  assert.deepEqual(saved,{name:'Demo 42',source:customSource,selected:'saved:Demo 42'});
  assert.equal(await js("document.querySelector('#syntax-layer .tok-keyword')?.textContent"),'fnc');
  assert.equal(await js("document.querySelector('#syntax-layer').textContent"),customSource);
  ok('custom + saves a named program in browser localStorage with syntax coloring');
  await example('primes');
  await js("(()=>{const e=document.querySelector('#example');e.value='saved:Demo 42';e.dispatchEvent(new Event('change',{bubbles:true}));})()");
  assert.equal((await view()).source,customSource);
  await run('success','main() → 42');
  ok('saved program reloads from the custom dropdown and compiles in real Wasm');
  await cdp('Page.navigate',{url:'about:blank'});
  await navigate(base);
  await js("(()=>{const e=document.querySelector('#example');e.value='saved:Demo 42';e.dispatchEvent(new Event('change',{bubbles:true}));})()");
  assert.equal((await view()).source,customSource);
  await example('hello');
  await source('// <img src=x onerror="window.__attoInjected=true">\nfnc main() -> int { return 42; }');
  assert.equal(await js("document.querySelector('#syntax-layer img')!==null"),false);
  assert.equal(await js("document.querySelector('#syntax-layer').textContent"),
    '// <img src=x onerror="window.__attoInjected=true">\nfnc main() -> int { return 42; }');
  assert.equal((await view()).injected,false);
  ok('programs persist after navigation, and highlighted source is never executable HTML');
  await example('hello');
  let s=await run('success','main() → 42');
  assert.match(s.output,/^Hello from WebAssembly!\n42\nmain\(\) → 42/);
  assert.match(s.bytes,/^\d+ bytes$/);
  assert.equal(s.downloadDisabled,false);
  ok('real Run control compiles Atto into Wasm and executes 42');
  assert.equal(await js("document.querySelector('#tab-console').getAttribute('aria-selected')"), 'true');
  await click('tab-wasm');
  const preview=await js("document.querySelector('#wasm-preview').textContent");
  assert.match(preview,/WebAssembly binary\nSize: \d+ bytes\nHeader and first \d+ bytes:\n00 61 73 6d/);
  assert.equal(await js("document.querySelector('#panel-console').hidden"),true);
  await click('tab-console');
  ok('accessible tabs expose a bounded Wasm hex preview without replacing the console');
  await click('download');
  const wasm=await poll(async()=>{
    const files=(await readdir(downloads)).filter(n=>n.endsWith('.wasm'));
    if(!files.length)return null;
    const bytes=await readFile(join(downloads,files[0]));
    return WebAssembly.validate(bytes)?bytes:null;
  },'downloaded binary');
  const printed=[];
  const atto={print_i64:v=>printed.push(String(v)),print_bool:v=>printed.push(String(!!v)),print_str:()=>printed.push('str'),print_newline:()=>{}};
  assert.equal((await WebAssembly.instantiate(wasm,{atto})).instance.exports.main(),42n);
  assert.deepEqual(printed,['str','42']);
  ok('downloaded real guest Wasm validates and executes');
  await source('fnc main() -> int { return 17 + 8; }');
  s=await view();
  assert.equal(s.bytes,'—');
  assert.equal(s.downloadDisabled,true);
  await run('success','main() → 25');
  ok('editing invalidates old download and changes guest result');
  await example('primes');
  s=await run('success','main() → 10');
  assert.match(s.output,/^2\n3\n5\n7\n11\n13\n17\n19\n23\n29\nmain\(\) → 10/);
  ok('loops example executes with stdout');
  await example('error');
  s=await run('error','E_IMMUTABLE');
  assert.equal(s.bytes,'—');assert.equal(s.downloadDisabled,true);
  ok('immutable reassignment rejected without output artifact');
  assert.equal(await js("document.querySelector('#tab-diagnostics').getAttribute('aria-selected')"),'true');
  assert.equal(await js("document.querySelector('#diagnostics button')?.tagName"),'BUTTON');
  await js("document.querySelector('#diagnostics button').click()");
  assert.equal(await js("document.activeElement?.id"),'source');
  ok('compiler errors switch to Diagnostics and jump to the native editor');
  await source('fnc main() -> int { return 2 + ; }');
  s=await run('error','E_SYNTAX');
  assert.equal(s.downloadDisabled,true);
  ok('syntax error rejected in UI');
  await source('define class N as\n  pub int v: 1\nend\nfnc main() -> int {\n  let t = 0;\n  for (let i = 0; i < 1000000; i++) {\n    val n = new N();\n    t = t + n.v;\n  }\n  return t;\n}');
  s=await run('error','E_PANIC: heap exhausted');
  assert.match(s.bytes,/^\d+ bytes$/);
  ok('runtime panic distinguished from compile error');
  await example('classes');
  s=await run('success','main() → 42');
  assert.match(s.output,/^Account\{id=7, balance=100\}\n125\nmain\(\) → 42/);
  ok('define class: constructor, fields, methods, static fnc and new execute as Wasm');
  await example('enums');
  s=await run('success','main() → 7');
  assert.match(s.output,/^green after 7 changes\nmain\(\) → 7/);
  ok('define enum values compare and flow through functions');
  await example('floats');
  s=await run('success','main() → 18');
  assert.match(s.output,/^12\.566370614359172\n3\.5\n0\.30000000000000004\n1\.0E7\nInfinity\n1477\.8918800354004\nmain\(\) → 18/);
  ok('float example prints exactly what the Java reference prints');
  await example('strings');
  s=await run('success','main() → 0');
  assert.match(s.output,/^Hello, Atto!\ntrue\ntrue\ntrue\nstrings compare by content\nmain\(\) → 0/);
  ok('string values: join, trim, members, content equality and ordering');
  await example('match');
  s=await run('success','main() → 1');
  assert.match(s.output,/^-\n-\nFizz\n-\nBuzz\nbool arms\nmain\(\) → 1/);
  ok('match over/on and legacy arms with bindings execute in order');
  await source('pub fnc main(): int {\n  let s: string = "0123456789abcdef";\n  loop {\n    s = s + s;\n  }\n}');
  s=await run('error','E_PANIC: heap exhausted');
  ok('runaway string concatenation hits the bounded heap, not the browser');
  await example('actors');
  s=await run('success','main() → 0');
  assert.match(s.output,/^main sent 5 messages\n1\n3\n6\n10\n15\nmain\(\) → 0/);
  assert.match(s.output,/1 actor in dedicated Web Workers/);
  ok('define actor: mail is delivered FIFO to actor state in a dedicated Web Worker');
  const counter='define actor Counter as\n  let int total = 0;\n  receive(ActorMail<int> mail): void {\n    self.total = self.total + mail.value;\n    stdio.println(mail.sequence * 1000 + self.total);\n    return;\n  }\nend\n';
  await source(counter+'pub fnc main(): int {\n  val a = spawn Counter();\n  val b = spawn Counter();\n  a.send(1);\n  b.send(10);\n  a.send(2);\n  b.send(20);\n  return 3;\n}');
  s=await run('success','main() → 3');
  {
    const lines=s.output.split('\nmain()')[0].split('\n').sort();
    assert.deepEqual(lines,['1','10','1003','1030'].sort(),'each actor owns its state and sequence');
  }
  assert.match(s.output,/2 actors in dedicated Web Workers/);
  ok('two actors run in separate workers with independent state');
  // Actor A suspends twice while retaining its mailbox lease. Actor B has
  // another Worker and must finish before A's first slow completion.
  const slowActor = `define actor Slow as
  let int sum = 0;
  suspends mtd delay(int n): int {
    await rt.sleep(175);
    return n;
  }
  suspends receive(ActorMail<int> mail): void {
    self.sum = self.sum + (await self.delay(mail.value));
    stdio.println(self.sum);
    return;
  }
end
define actor Fast as
  receive(ActorMail<int> mail): void {
    stdio.println(900);
    return;
  }
end
pub fnc main(): int {
  val slow = spawn Slow();
  val fast = spawn Fast();
  slow.send(20);
  slow.send(22);
  fast.send(1);
  return 42;
}`;
  await source(slowActor);
  s=await run('success','main() → 42');
  assert.deepEqual(s.output.split('\nmain()')[0].trim().split('\n'), ['900','20','42'],
    'other actor must progress, Slow mailbox order and state cannot reenter while suspended');
  assert.match(s.output,/2 actors in dedicated Web Workers/);
  ok('suspended actor releases carrier but retains serial mailbox lease; sibling makes progress');

  const actorTask = `define actor Owner as
  let int total = 0;
  suspends receive(ActorMail<int> mail): void {
    val child = task {
      await rt.sleep(70);
      return 20;
    };
    val result = await child;
    self.total = self.total + result + mail.value;
    stdio.println(self.total);
    return;
  }
end
pub fnc main(): int {
  val owner = spawn Owner();
  owner.send(0);
  owner.send(2);
  return 42;
}`;
  await source(actorTask);
  s=await run('success','main() → 42');
  assert.match(s.output,/^20\n42\nmain\(\) → 42/);
  assert.match(s.output,/1 actor in dedicated Web Workers/);
  ok('structured child task executes inside actor-owned Worker; no supervisor guest task execution');

  // Real Chromium/JSPI contention: 48 immediate awaits are mandatory
  // suspension points while this actor's mailbox remains non-reentrant.
  const cooperativeBurst = `define actor Bursty as
    let int count = 0;
    suspends receive(ActorMail<int> mail): void {
      await 42;
      self.count = self.count + 1;
      stdio.println(mail.sequence * 1000 + self.count);
      return;
    }
  end
  define actor Peer as
    receive(ActorMail<int> mail): void {
      stdio.println(900);
      return;
    }
  end
  pub fnc main(): int {
    val burst = spawn Bursty();
    val peer = spawn Peer();
    for (let i = 0; i < 48; i++) {
      burst.send(1);
    }
    peer.send(1);
    return 42;
  }`;
  await source(cooperativeBurst);
  s = await run('success','main() → 42');
  const burstLines=s.output.split('\nmain()')[0].trim().split('\n').map(Number);
  const cleanBurst=burstLines.filter(x=>x!==900);
  assert.ok(burstLines.includes(900),'sibling actor completes under burst contention');
  assert.deepEqual(cleanBurst,Array.from({length:48},(_,i)=>i*1000+i+1),
    '48 suspended mailboxes must resume in FIFO order without duplication or loss');
  assert.match(s.output,/2 actors in dedicated Web Workers/);
  ok('real Chromium: 48 immediate awaits preserve actor FIFO and sibling progress');

  // Real Worker / real JSPI: restart a suspended actor while a sibling
  // retains a separate Worker. Stale stdout from terminated incarnations
  // must not be accepted into the new actor generation.
  const browserRestart=await js("(async()=>{\n  const [{createCompiler},{createActorHost},{actorNames}] = await Promise.all([\n    import('./src/compiler.js'),\n    import('./src/actor-host.js'),\n    import('./src/guest.js'),\n  ]);\n  const response=await fetch('./public/atto_compiler.wasm',{cache:'no-store'});\n  if(!response.ok) throw Error('compiler binary unavailable');\n  const compiler=await createCompiler(new Uint8Array(await response.arrayBuffer()));\n  const result=compiler.compile(\"define actor Survivor as\\n  suspends receive(ActorMail<int> mail): void {\\n    await rt.sleep(500);\\n    stdio.println(mail.value);\\n    return;\\n  }\\nend\\npub fnc main(): int { return 0; }\");\n  if(!result.ok) throw Error('actor compiler failed: '+JSON.stringify(result.diagnostics));\n  const module=await WebAssembly.compile(result.wasm);\n  const out={text:'',truncated:false};\n  const host=createActorHost({\n    wasm:result.wasm,\n    names:actorNames(module),\n    out,\n    workerUrl:new URL('./src/actor-worker.js',location.href),\n  });\n  try {\n    const ref=host.spawn(0),sibling=host.spawn(0);\n    let epoch=0;\n    for(let i=0;i<8;i++) {\n      host.send(ref,BigInt(10000+i));\n      await new Promise(resolve=>setTimeout(resolve,55));\n      if(host.restart(ref)!==ref) throw Error('ActorRef changed after restart');\n      epoch++;\n    }\n    host.send(ref,42n);\n    host.send(sibling,99n);\n    const fault=await host.drain();\n    return {fault,stdout:out.text,count:host.count,epochs:epoch,truncated:out.truncated};\n  } finally {host.close();}\n})()");
  assert.equal(browserRestart.fault,null,'real Worker restart must complete without stale fault');
  assert.equal(browserRestart.epochs,8);
  assert.equal(browserRestart.count,2);
  assert.equal(browserRestart.truncated,false);
  assert.deepEqual(browserRestart.stdout.trim().split('\n').sort(),['42','99'],
    'only newest actor and healthy sibling may produce output after restart');
  ok('real Chromium: eight suspended actor restart epochs fence stale stdout and preserve sibling');


  const staleHandler = `define actor Long as
  suspends receive(ActorMail<int> mail): void {
    await rt.sleep(1000);
    stdio.println(111);
    return;
  }
end
pub fnc main(): int {
  val x = spawn Long();
  x.send(1);
  return 42;
}`;
  await source(staleHandler);
  await click('run');
  await poll(async () => (await view())?.runDisabled, 'long actor handler active');
  await click('stop');
  await poll(async () => !(await view())?.runDisabled, 'actor handler cancelled');
  await source('pub fnc main(): int { return 7; }');
  s=await run('success','main() → 7');
  assert.doesNotMatch(s.output,/111/, 'cancelled actor output must never appear in later generation');
  ok('Stop cancels suspended actor and next run fences stale mailbox continuation');

  await source('define actor W as\n  receive(ActorMail<int> mail): void {\n    stdio.println(mail.value);\n    stdio.println(mail.value * 9223372036854775807);\n    return;\n  }\nend\npub fnc main(): int {\n  val w = spawn W();\n  w.send(7);\n  w.send(8);\n  return 0;\n}');
  s=await run('error','E_PANIC: integer overflow in actor W#0');
  assert.match(s.output,/^7\nE_PANIC: integer overflow in actor W#0/);
  ok('a panicking actor reports its name and keeps earlier output');
  const siblingAfterFault = `define actor Broken as
    receive(ActorMail<int> mail): void {
      stdio.println(mail.value * 9223372036854775807);
      return;
    }
  end
  define actor Healthy as
    receive(ActorMail<int> mail): void {
      stdio.println(mail.value);
      return;
    }
  end
  pub fnc main(): int {
    val bad = spawn Broken();
    val good = spawn Healthy();
    bad.send(7);
    good.send(99);
    return 0;
  }`;
  await source(siblingAfterFault);
  s=await run('error','E_PANIC: integer overflow in actor Broken#0');
  assert.ok(s.output.split('\n').includes('99'), 'healthy sibling finishes queued work after another actor traps');
  ok('actor trap quarantines only failed actor; healthy sibling still drains its mailbox');
  await source('define actor Spin as\n  receive(ActorMail<int> mail): void {\n    loop { }\n  }\nend\npub fnc main(): int {\n  val s = spawn Spin();\n  s.send(1);\n  return 0;\n}');
  s=await run('error','deadline');
  await example('actors');
  s=await run('success','main() → 0');
  assert.match(s.output,/^main sent 5 messages\n1\n3\n6\n10\n15\nmain\(\) → 0/);
  ok('a non-terminating actor is stopped by the run deadline and the next run recovers');
  await source('define actor W as\n  receive(int value): int {\n    return value + 2;\n  }\nend\npub fnc main(): int { return 0; }');
  s=await run('error','E_TYPE');
  assert.match(s.diagnostics,/ActorMail<T>/);
  ok('non-canonical receive(int): int is rejected like the Java reference');
  await example('overflow');
  s=await run('error','E_PANIC: integer overflow');
  assert.match(s.output,/4611686018427387904\nE_PANIC: integer overflow/);
  ok('checked int overflow panics and keeps earlier output');
  await source('fnc main() -> int { loop { } }');
  s=await run('error','deadline');
  ok('infinite loop is stopped by the worker deadline');
  await source('fnc main() -> int { return 42; }'+' '.repeat(70000));
  s=await run('error','E_SOURCE_LIMIT');
  assert.equal(s.downloadDisabled,true);
  ok('oversized source fails closed');
  await source('fnc main() -> int { return 6 * 7; }');
  await run('success','main() → 42');
  ok('recovery from syntax and runtime errors');
  await source('fnc main() -> int {\n  return 41;\n}');
  await js("(()=>{const e=document.querySelector('#source');e.focus();e.setSelectionRange(e.value.indexOf('return'),e.value.indexOf('return'));e.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',bubbles:true,cancelable:true}));})()");
  assert.match((await view()).source,/\n    return 41;/);
  await js("document.querySelector('#source').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',ctrlKey:true,bubbles:true,cancelable:true}))");
  s=await poll(async()=>{const x=await view();return x?.kind==='success'&&x.output?.includes('main() → 41')&&!x.runDisabled?x:null;},'keyboard shortcut Run');
  ok('Tab indents and Ctrl+Enter invokes the real compiler and runtime');
  const shared='// 🚀 文字\nfnc main() -> int { return 29 + 13; }';
  await source(shared);
  await click('share');
  const hash=await poll(async()=>{const x=(await view()).hash;return x.startsWith('#code=')?x:null;},'share link');
  await cdp('Page.navigate',{url:'about:blank'});
  await navigate(base+hash);
  assert.equal((await view()).source,shared);
  await run('success','main() → 42');
  ok('share URL preserves Unicode source across full reload');
  await source('fnc main() -> int { return 41; }');
  await js("(()=>{document.querySelector('#run').click();document.querySelector('#stop').click();})()");
  s=await view();
  assert.match(s.output,/cancelled/i);
  assert.equal(s.stopDisabled,true);
  await run('success','main() → 41');
  await sleep(3300);
  s=await view();
  assert.equal(s.kind,'success');
  assert.match(s.output,/main\(\) → 41/);
  ok('Stop cancels request and stale completion cannot clobber new run');
  await source('<img src=x onerror="window.__attoInjected=true">');
  s=await run('error','E_TOPLEVEL');
  assert.equal(s.injected,false);
  ok('HTML injection input rejected and not executed');
  assert.ok(requests.some(r=>r.url.includes('/play/public/atto_compiler.wasm')));
  assert.ok(requests.some(r=>r.url.includes('/play/src/actor-worker.js')),'actor worker script served statically');
  assert.ok(requests.every(r=>r.method==='GET'),'Unexpected server-side submission of code');
  ok('compiler Wasm served as static GET, no source POST');
  console.log('PASS: '+passed+' real-browser E2E scenarios');
} finally {
  try {socket?.close();}catch{}
  if(chrome&&chrome.exitCode===null){
    const closed=new Promise(resolve=>chrome.once('close',resolve));
    chrome.kill('SIGKILL');
    await deadline(closed,3000).catch(()=>{});
  }
  if(listening) await new Promise(resolve=>server.close(resolve));
  await Promise.all([
    rm(profile,{recursive:true,force:true,maxRetries:10,retryDelay:100}),
    rm(downloads,{recursive:true,force:true,maxRetries:10,retryDelay:100})
  ]);
}
