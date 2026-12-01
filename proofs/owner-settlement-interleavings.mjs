// Abstract finite-state model, not implementation refinement or runtime authentication.
// Allocation=true conservatively includes in-flight creation. Reclaim is a trusted event.
function checkOwnerSettlement(){
  const initial={g:0,phase:0,owner:0,allocated:false};
  const events=["reserve","dispatch","ready","publish","cancel","retire","finish","observe","reclaim","settle"];
  function step(s,event,token){
    if(token!==s.g)return s;
    const {g,phase,owner,allocated}=s;
    if(event==="reserve"&&phase===0&&g<3)return {g:g+1,phase:1,owner:0,allocated:false};
    if(event==="dispatch"&&phase===1)return {...s,phase:2,owner:1,allocated:true};
    if(event==="ready"&&owner===1)return {...s,owner:2};
    if(event==="publish"&&phase===2&&owner===2)return {...s,phase:3};
    if(event==="cancel"&&(phase===2||phase===1))return {...s,phase:5};
    if(event==="retire"&&phase===3)return {...s,phase:4};
    if(event==="finish"&&(owner===1||owner===2))return {...s,owner:3};
    if(event==="observe"&&owner===3&&(phase===2||phase===3||phase===4))return {...s,phase:5};
    if(event==="reclaim"&&owner===3&&allocated)return {...s,allocated:false};
    if(event==="settle"&&phase===5&&(owner===0||owner===3)&&!allocated)return {...s,phase:0,owner:0};
    return s;
  }
  const queue=[initial],seen=new Set([JSON.stringify(initial)]);
  let transitions=0,rejections=0,stale=0,logicalOnly=0,lateReady=0,releases=0;
  const must=(c,m)=>{if(!c)throw Error(m)};
  for(let i=0;i<queue.length;i++){
    const s=queue[i];
    must(s.phase!==0||(!s.allocated&&s.owner===0),"free slot contains child or owner");
    for(const event of events)for(let token=-1;token<=4;token++){
      const n=step(s,event,token);transitions++;
      if(n===s)rejections++;
      if(token!==s.g){stale++;must(n===s,"stale token changed state")}
      if(s.allocated&&s.owner===3&&event==="settle"&&token===s.g){logicalOnly++;must(n===s,"logical completion freed capacity")}
      if(s.phase===5&&event==="publish"&&token===s.g){lateReady++;must(n===s,"late readiness resurrected slot")}
      if(s.phase!==0&&n.phase===0){releases++;must(event==="settle"&&!s.allocated&&(s.owner===0||s.owner===3),"release without settlement")}
      must(n.g>=s.g&&n.g<=3,"generation wrap");
      must(n.g===s.g||event==="reserve","unexpected generation increment");
      const key=JSON.stringify(n);if(!seen.has(key)){seen.add(key);queue.push(n)}
    }
  }
  must(logicalOnly>0&&lateReady>0&&releases>0,"vacuous controls");
  return {states:queue.length,transitions,rejections,stale,logicalOnly,lateReady,releases};
}
const results=checkOwnerSettlement();
const expected={"states":52,"transitions":3120,"rejections":3027,"stale":2600,"logicalOnly":12,"lateReady":15,"releases":6};
if(JSON.stringify(results)!==JSON.stringify(expected))throw Error('state-space receipt changed');
console.log(JSON.stringify(results));
