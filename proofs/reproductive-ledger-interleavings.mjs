// Bounded two-slot, four-lifetime-credit abstract model; not runtime execution.
function checkLedger() {
  const CAP=2,BUDGET=4,UNIT=524288,GENOMES=[9217,10241];
  const fail=(m)=>{throw new Error(m)};
  const need=(v,m)=>{if(!v)fail(m)};
  const pack=(g,p,k)=>k*UNIT+g*8+p;
  const unpack=w=>({g:Math.floor(w%UNIT/8),p:w%8,k:Math.floor(w/UNIT)});
  const counts=ss=>ss.map(unpack).reduce((a,s)=>[a[0]+s.g,a[1]+Number(s.p!==0)],[0,0]);
  // Packed transition model, independently compared to an unpacked transition table.
  function step(ss,e,mut="none"){
    const out=ss.slice(),[spent,occ]=counts(ss);
    if(e.op===1){
      if(spent>=BUDGET||occ===CAP)return [-7,ss];
      const i=ss.findIndex(w=>unpack(w).p===0);
      if(i<0)return [-7,ss];
      const s=unpack(ss[i]);
      out[i]=pack(s.g+(mut==="no_debit"?0:1),1,e.k);
      return [i,out];
    }
    if(e.i!==e.j&&mut!=="wrong_slot")return [-11,ss];
    const s=unpack(ss[e.i]);
    if(e.g!==s.g&&mut!=="stale_token")return [-2,ss];
    let p=-1;
    switch(e.op){
      case 2: if(s.p===1)p=2; break;
      case 3: if(s.p===1){if(!e.trusted)return [-5,ss];if(!e.settled)return [-6,ss];p=0}break;
      case 4: if(s.p===2||(mut==="late_ready"&&s.p===5)){if(!e.trusted)return [-5,ss];p=3}break;
      case 5: if(s.p===2){if(!e.trusted)return [-5,ss];p=5}break;
      case 6: if(s.p===2)p=5;break;
      case 7: if(s.p===3)p=4;break;
      case 8: if(s.p===3||s.p===4){if(!e.trusted)return [-5,ss];p=5}break;
      case 9: if(s.p===5){if(!e.trusted)return [-5,ss];if(!e.settled&&mut!=="unsettled_release")return [-6,ss];p=0}break;
    }
    if(p<0)return [-3,ss];
    const g=p===0&&mut==="refund"?0:s.g;
    out[e.i]=pack(g,p,p===0&&mut!=="retain_genome"?0:s.k);
    return [g*8+p,out];
  }
  const rules=new Map(["1:2:2:0","1:3:0:2","2:4:3:1","2:5:5:1","2:6:5:0","3:7:4:0","3:8:5:1","4:8:5:1","5:9:0:2"].map(x=>{const [p,e,n,r]=x.split(":").map(Number);return [`${p}:${e}`,[n,r]]}));
  function oracle(ss,e){
    const v=ss.map(unpack),spent=v.reduce((a,s)=>a+s.g,0),i=v.findIndex(s=>s.p===0);
    if(e.op===1){
      if(spent>=BUDGET||i<0)return [-7,ss];
      v[i]={g:v[i].g+1,p:1,k:e.k};return [i,v.map(s=>pack(s.g,s.p,s.k))];
    }
    if(e.i!==e.j)return [-11,ss];
    const s=v[e.i];
    if(s.g!==e.g)return [-2,ss];
    const rule=rules.get(`${s.p}:${e.op}`);
    if(!rule)return [-3,ss];
    const [next,req]=rule;
    if(req>=1&&!e.trusted)return [-5,ss];
    if(req===2&&!e.settled)return [-6,ss];
    v[e.i]={g:s.g,p:next,k:next===0?0:s.k};
    return [s.g*8+next,v.map(s=>pack(s.g,s.p,s.k))];
  }
  function events(ss){
    const es=GENOMES.map(k=>({op:1,k}));
    for(let i=0;i<CAP;i++)for(let j=0;j<CAP;j++)
      for(let g=0;g<=BUDGET+1;g++)for(let op=2;op<=9;op++)
        for(const trusted of [false,true])for(const settled of [false,true])
          es.push({op,i,j,g,trusted,settled});
    return es;
  }
  const key=ss=>ss.join(",");
  const seen=new Map([["0,0",[]]]),queue=[[0,0]];
  const mutants=["no_debit","wrong_slot","stale_token","late_ready","unsettled_release","refund","retain_genome"];
  const killed={};let attempts=0,accepted=0,releases=0,reuses=0;
  for(let pos=0;pos<queue.length;pos++){
    const ss=queue[pos],trace=seen.get(key(ss)),[spent,occ]=counts(ss);
    for(const e of events(ss)){
      attempts++;
      const actual=step(ss,e),expected=oracle(ss,e);
      need(actual[0]===expected[0]&&key(actual[1])===key(expected[1]),"oracle mismatch");
      const [r,ns]=actual,[nextSpent,nextOcc]=counts(ns);
      for(const m of mutants)if(!(m in killed)){
        const bad=step(ss,e,m);
        if(bad[0]!==r||key(bad[1])!==key(ns))killed[m]={path:trace,event:e,expected:actual,mutant:bad};
      }
      need(nextSpent>=spent&&nextSpent<=BUDGET&&nextOcc<=CAP&&nextOcc<=nextSpent,"budget");
      for(const w of ns){const s=unpack(w);need(s.g>=0&&s.g<=BUDGET&&s.p>=0&&s.p<=5&&(s.p===0?s.k===0:s.g>0&&GENOMES.includes(s.k)),"canonical slot")}
      if(r<0){need(key(ns)===key(ss),"failure mutation");continue}
      accepted++;
      const target=e.op===1?r:e.i;
      need(ns[1-target]===ss[1-target],"other slot");
      need(nextSpent===spent+Number(e.op===1),"debit");
      if(e.op===1&&unpack(ss[target]).g>0)reuses++;
      if(unpack(ns[target]).p===0){releases++;need(e.trusted&&e.settled&&[3,9].includes(e.op),"premature release")}
      const k=key(ns);
      if(!seen.has(k)){seen.set(k,[...trace,e]);queue.push(ns)}
    }
  }
  need(Object.keys(killed).length===mutants.length,"unreached mutant");
  need(releases>0&&reuses>0,"vacuous model");
  return {states:seen.size,attempts,accepted,releases,reuses,mutationsKilled:Object.keys(killed).length,mutationWitnesses:killed};
}
console.log(JSON.stringify(checkLedger()));
