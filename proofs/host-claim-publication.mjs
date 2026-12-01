// Abstract model: one physical child and one owner, two serialized CAS claimers.
// States: open, clean-before-barrier, available, failed, held0, held1, lost, recorded.
// Binding and host authority are assumptions; no claim of JVM memory-model or implementation proof.
function exploreClaims(mutant="none"){
 const events=["clean","fail","barrier","claim0","claim1","record0","record1","lose0","lose1"];
 const init=[0,0,0];
 function step(s,e,i,valid,host){
  if(e==="release"){
   if(s[2]===0&&s[0]===7&&(s[1]===7||mutant==="childOnly"))return [s[0],s[1],1];
   return s;
  }
  if(s[2]===1)return s;
  let x=s[i],y=x;
  if(e==="clean"&&x===0)y=1;
  if(e==="fail"&&x===0)y=3;
  if(e==="barrier"&&x===1)y=2;
  if(e.startsWith("claim")&&(x===2||(mutant==="earlyClaim"&&x===1))&&valid&&host)y=e==="claim0"?4:5;
  if(e==="record0"&&(x===4||(mutant==="lostReceipt"&&x===6)))y=7;
  if(e==="record1"&&x===5)y=7;
  if(e==="lose0"&&x===4)y=6;
  if(e==="lose1"&&x===5)y=6;
  if(y===x)return s;
  const n=s.slice();n[i]=y;return n;
 }
 const queue=[init],seen=new Set([init.join(",")]);let attempts=0,accepted=0,wrong=0,early=0,lost=0,releases=0;
 const bad=(why,s,e)=>({why,state:s,event:e});
 for(let k=0;k<queue.length;k++){
  const s=queue[k];
  for(const e of [...events,"release"])for(let i=0;i<2;i++)for(const valid of [false,true])for(const host of [false,true]){
   const n=step(s,e,i,valid,host);attempts++;
   if(e.startsWith("claim")&&(!valid||!host)){wrong++;if(n!==s)return bad("unbound claim",s,e);}
   if(e.startsWith("claim")&&s[i]===1){early++;if(n!==s)return bad("claim before barrier",s,e);}
   if(s[i]===6&&e.startsWith("record")){lost++;if(n!==s)return bad("lost claim synthesized",s,e);}
   if(n[2]===1&&(n[0]!==7||n[1]!==7))return bad("release before both records",s,e);
   if(n!==s){
    accepted++;
    if(n[2]!==s[2])releases++;
    if(n[2]===s[2]&&n[1-i]!==s[1-i])return bad("cross handle mutation",s,e);
    const key=n.join(",");if(!seen.has(key)){seen.add(key);queue.push(n);}
   }
  }
 }
 if(!early||!lost||!releases)throw Error("vacuous controls");
 return {states:queue.length,attempts,accepted,wrong,early,lost,releases};
}
const result={baseline:exploreClaims(),mutants:['childOnly','earlyClaim','lostReceipt'].map(x=>[x,exploreClaims(x)])};
const expected={"baseline":{"states":65,"attempts":5200,"accepted":488,"wrong":780,"early":128,"lost":128,"releases":8},"mutants":[["childOnly",{"why":"release before both records","state":[7,0,0],"event":"release"}],["earlyClaim",{"why":"claim before barrier","state":[1,0,0],"event":"claim0"}],["lostReceipt",{"why":"lost claim synthesized","state":[6,0,0],"event":"record0"}]]};
if(JSON.stringify(result)!==JSON.stringify(expected))throw Error('receipt model changed');
console.log(JSON.stringify(result));
