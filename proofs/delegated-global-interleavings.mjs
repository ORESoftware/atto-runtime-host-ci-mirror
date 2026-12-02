// Bounded abstract composition of delegated and global lifetime accounting.
// Three slots, four lifetime reservations (including a pre-existing root), three delegated credits.
// All transitions are serialized and authority/settlement facts are assumed trusted.
// Atomic pending-record updates are modeled, not implemented; no durable crash recovery proof.
// A failed post-debit reservation burns credits; no refund or untrusted receipt admission.
function verifyDelegation(mutant="none"){
 const CAP=3,LIMIT=4,ROOT=3;
 const initial={slots:[{g:1,p:2,b:ROOT,e:0},{g:0,p:0,b:0,e:0},{g:0,p:0,b:0,e:0}],issued:1,spent:0,burned:0,committed:0,pending:null};
 const key=JSON.stringify;
 function transition(s,a){
  const t=JSON.parse(JSON.stringify(s)),x=t.slots[a.i];
  if(a.op==="begin"){
   if(t.pending||x.p!==2||x.g!==a.g||x.e!==a.e||a.grant>=x.b||t.issued>=LIMIT||!t.slots.some(z=>z.p===0))return s;
   if(mutant!=="duplicateGrant")x.b-=1+a.grant;
   x.e++;t.spent++;t.pending={id:t.spent,i:a.i,g:a.g,grant:a.grant};
  }else if(a.op==="commit"){
   const p=t.pending;
   if(!p||p.id!==a.id)return s;
   const parent=t.slots[p.i],i=t.slots.findIndex(z=>z.p===0);
   if((parent.p!==2||parent.g!==p.g)&&mutant!=="deadParent")return s;
   if(i<0||t.issued>=LIMIT)return s;
   t.slots[i]={g:t.slots[i].g+1,p:1,b:p.grant,e:0};t.issued++;t.committed|=1<<(p.id-1);
   if(mutant!=="replayCommit")t.pending=null;
  }else if(a.op==="abort"){
   if(!t.pending||t.pending.id!==a.id)return s;
   t.burned+=t.pending.grant;t.pending=null;
  }else{
   if(x.g!==a.g)return s;
   if(a.op==="ready"&&x.p===1)x.p=2;
   else if(a.op==="retire"&&(x.p===1||x.p===2)){t.burned+=x.b;x.b=0;x.p=3}
   else if(a.op==="settle"&&x.p===3&&a.settled)x.p=0;
   else return s;
  }
  return t;
 }
 function events(){
  const a=[];
  for(let i=0;i<CAP;i++)for(let g=0;g<=LIMIT;g++){
   for(let e=0;e<=ROOT;e++)for(let grant=0;grant<=ROOT;grant++)a.push({op:"begin",i,g,e,grant});
   for(const op of ["ready","retire"])a.push({op,i,g});
   for(const settled of [false,true])a.push({op:"settle",i,g,settled});
  }
  for(let id=0;id<=ROOT+1;id++)for(const op of ["commit","abort"])a.push({op,id});
  return a;
 }
 const ev=events(),q=[initial],seen=new Set([key(initial)]);
 let attempts=0,accepted=0,aborts=0,commits=0,retirePending=0,reuses=0;
 for(let k=0;k<q.length;k++){
  const s=q[k];
  for(const a of ev){
   const t=transition(s,a);attempts++;if(t===s)continue;accepted++;
   const err=(why)=>({why,state:s,event:a,next:t});
   if(t.slots.reduce((n,z)=>n+z.b,0)+(t.pending?.grant||0)+t.spent+t.burned!==ROOT)return err("credit conservation");
   if(t.issued<s.issued||t.issued>LIMIT||t.issued-1>t.spent)return err("global lifetime debit");
   if(t.slots.reduce((n,z)=>n+z.g,0)!==t.issued)return err("slot generation debit");
   if(t.slots.some(z=>z.b<0||z.b>ROOT||(z.p===0||z.p===3)&&z.b!==0))return err("slot invariant");
   if(a.op==="commit"){
    const p=s.pending,parent=s.slots[p.i];
    if(parent.p!==2||parent.g!==p.g)return err("parent no longer live");
    if(s.committed&(1<<(p.id-1)))return err("duplicate reservation");
    commits++;if(t.slots.some((z,i)=>z.g>s.slots[i].g&&s.slots[i].g>0))reuses++;
   }
   if(a.op==="abort")aborts++;
   if(a.op==="retire"&&s.pending&&s.pending.i===a.i)retirePending++;
   let k2=key(t);if(!seen.has(k2)){seen.add(k2);q.push(t)}
  }
 }
 if(!aborts||!commits||!retirePending||!reuses)throw Error("vacuous model");
 return {states:q.length,attempts,accepted,aborts,commits,retirePending,reuses};
}
const result={baseline:verifyDelegation(),mutations:['duplicateGrant','deadParent','replayCommit'].map(x=>({name:x,...verifyDelegation(x)}))};
const expected={"baseline":{"states":1679,"attempts":520490,"accepted":4054,"aborts":284,"commits":98,"retirePending":98,"reuses":52},"mutations":[{"name":"duplicateGrant","why":"credit conservation","state":{"slots":[{"g":1,"p":2,"b":3,"e":0},{"g":0,"p":0,"b":0,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":1,"spent":0,"burned":0,"committed":0,"pending":null},"event":{"op":"begin","i":0,"g":1,"e":0,"grant":0},"next":{"slots":[{"g":1,"p":2,"b":3,"e":1},{"g":0,"p":0,"b":0,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":1,"spent":1,"burned":0,"committed":0,"pending":{"id":1,"i":0,"g":1,"grant":0}}},{"name":"deadParent","why":"parent no longer live","state":{"slots":[{"g":1,"p":3,"b":0,"e":1},{"g":0,"p":0,"b":0,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":1,"spent":1,"burned":2,"committed":0,"pending":{"id":1,"i":0,"g":1,"grant":0}},"event":{"op":"commit","id":1},"next":{"slots":[{"g":1,"p":3,"b":0,"e":1},{"g":1,"p":1,"b":0,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":2,"spent":1,"burned":2,"committed":1,"pending":null}},{"name":"replayCommit","why":"credit conservation","state":{"slots":[{"g":1,"p":2,"b":1,"e":1},{"g":0,"p":0,"b":0,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":1,"spent":1,"burned":0,"committed":0,"pending":{"id":1,"i":0,"g":1,"grant":1}},"event":{"op":"commit","id":1},"next":{"slots":[{"g":1,"p":2,"b":1,"e":1},{"g":1,"p":1,"b":1,"e":0},{"g":0,"p":0,"b":0,"e":0}],"issued":2,"spent":1,"burned":0,"committed":1,"pending":{"id":1,"i":0,"g":1,"grant":1}}}]};
if(JSON.stringify(result)!==JSON.stringify(expected))throw Error('model receipt changed');
console.log(JSON.stringify(result));
