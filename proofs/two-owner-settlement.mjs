// Bounded two-slot abstract model. Trust is an assumed runtime fact, not an exposed Boolean protocol.
// Separate child and owner cleanup; no claim of actual runtime refinement, liveness or full 64-slot concurrency.
function explore(){
 const init=()=>({g:0,p:0,c:0,o:0});
 // p free/reserved/spawning/live/retiring/settling; c absent/inflight/ready/terminal/reclaimed;
 // o absent/active/terminal/reclaimed. Slot-scoped receipts are authenticated inputs by assumption.
 const commands=["reserve","dispatch","publish","cancel","retire","observe","settle"];
 const receipts=["ready","failed","terminate","childReclaim","ownerDone","ownerReclaim"];
 const events=[...commands,...receipts];
 function apply(s,e){
  const {g,p,c,o}=s;
  if(e==="reserve"&&p===0&&g<2)return {g:g+1,p:1,c:0,o:0};
  if(e==="dispatch"&&p===1)return {...s,p:2,c:1,o:1};
  if(e==="ready"&&c===1)return {...s,c:2};
  if(e==="failed"&&c===1)return {...s,c:3};
  if(e==="publish"&&p===2&&c===2&&o===1)return {...s,p:3};
  if(e==="cancel"&&(p===1||p===2))return {...s,p:5};
  if(e==="retire"&&p===3)return {...s,p:4};
  if(e==="terminate"&&c===2)return {...s,c:3};
  if(e==="observe"&&(p===2||p===3||p===4)&&(c===3||c===4))return {...s,p:5};
  if(e==="childReclaim"&&c===3)return {...s,c:4};
  if(e==="ownerDone"&&o===1&&(c===3||c===4)&&p===5)return {...s,o:2};
  if(e==="ownerReclaim"&&o===2)return {...s,o:3};
  if(e==="settle"&&p===5&&(c===0||c===4)&&(o===0||o===3))return {g,p:0,c:0,o:0};
  return s;
 }
 function step(a,i,e,ledger,slot,g,trusted){
  if(ledger!==0||slot!==i||g!==a[i].g||(receipts.includes(e)&&!trusted))return a;
  const n=apply(a[i],e);if(n===a[i])return a;
  return i===0?[n,a[1]]:[a[0],n];
 }
 const must=(v,m)=>{if(!v)throw Error(m)};
 const q=[[init(),init()]],seen=new Set([JSON.stringify(q[0])]);
 let attempts=0,accepted=0,mismatch=0,untrusted=0,early=0,late=0,releases=0,reuses=0,failed=0,dual=0;
 for(let k=0;k<q.length;k++){
  const a=q[k];if(a.every(s=>s.p!==0))dual++;
  for(const s of a){must(s.p!==0||(s.c===0&&s.o===0),"free with obligations");must(s.g>=0&&s.g<=2,"generation range");must(s.c===0||s.o!==0,"child without owner");}
  for(let i=0;i<2;i++)for(const e of events)for(let ledger=0;ledger<2;ledger++)for(let slot=0;slot<2;slot++)for(let g=-1;g<=3;g++)for(const trusted of [false,true]){
   const n=step(a,i,e,ledger,slot,g,trusted),s=a[i],t=n[i];attempts++;
   const wrong=ledger!==0||slot!==i||g!==s.g;
   if(wrong){mismatch++;must(n===a,"mismatched receipt changed ledger");}
   else if(receipts.includes(e)&&!trusted){untrusted++;must(n===a,"untrusted receipt admitted");}
   must(n[1-i]===a[1-i],"cross-slot mutation");
   if(!wrong&&e==="settle"&&s.p===5&&(!(s.c===0||s.c===4)||!(s.o===0||s.o===3))){early++;must(n===a,"premature release");}
   if(!wrong&&e==="publish"&&s.p===5){late++;must(n===a,"late publication");}
   if(n!==a){accepted++;
    if(s.p!==0&&t.p===0){releases++;must(e==="settle"&&(s.c===0||s.c===4)&&(s.o===0||s.o===3),"release without both receipts");}
    if(t.g!==s.g){must(e==="reserve"&&t.g===s.g+1&&s.p===0,"generation change");if(s.g>0)reuses++;}
    if(e==="failed")failed++;
    const key=JSON.stringify(n);if(!seen.has(key)){seen.add(key);q.push(n);}
   }
  }
 }
 must([early,late,releases,reuses,failed,dual,untrusted].every(x=>x>0),"vacuous coverage");
 return {states:q.length,attempts,accepted,mismatch,untrusted,early,late,releases,reuses,failed,dual};
}
const result=explore();
const expected={"states":1849,"attempts":1922960,"accepted":9632,"mismatch":1826812,"untrusted":22188,"early":2408,"late":3096,"releases":688,"reuses":172,"failed":344,"dual":1600};
if(JSON.stringify(result)!==JSON.stringify(expected))throw Error('state-space receipt changed');
console.log(JSON.stringify(result));
