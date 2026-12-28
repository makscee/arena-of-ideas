// Two-team battle for experiment 3. Produces a full event log; the prototypes only draw it.
const E=require('./engine.js');
const BUDGET=10,MAXSIDE=7,CAP=1e9; // Loops double without end: no single effect goes past CAP.
const cap=(n,k)=>{n=Math.min(n,CAP);return[n,Math.max(1,Math.min(k,Math.floor(CAP/Math.max(n,1))))]};
const WHEN={start:'Battle starts',strike:'I strike',dealt:'An ally deals damage',taken:'I get hurt',asummon:'An ally is summoned',esummon:'An enemy is summoned',adeath:'An ally dies',edeath:'An enemy dies',ashield:'An ally gains Shield',ahp:'An ally gains HP',apower:'An ally gains power',eshield:'An enemy gains Shield'};
const DOES={shot:'Deal {n}',ricochet:'Deal 1, {c} times',split:'Deal {n} to 2 enemies',plague:'Deal {n} every turn',bomb:'On death, deal {n} to its team',expose:'Next hit is doubled',bone:'Sacrifice an ally. Deal {n} per HP',treant:'Summon a {n} HP Treant',reanimate:'Revive an ally with {n} HP',shield:'{n} Shield',heal:'Heal {n}',vitality:'+{n} max HP',strength:'+{n} power'};
const rng=s=>()=>{s|=0;s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296};
// spec unit: [look, power, hp, trigger, [ability, level, parent, dir], ...]
function unit(side,k,s){const[look,p,h,t,...n]=s,u={t,n:n.map(([a,l,p,d])=>({a,l,p,d}))};if(!E.layout(u))throw Error('bad build '+look+' '+t);
 return{id:'AB'[side]+(k+1),side,look,p,hp:h,max:h,sh:0,expose:0,plague:0,bomb:0,alive:true,u}}
function fight({name,seed,teams},maxTurns=12){
 const R=rng(seed),all=[],line=[[],[]],log=[];teams.forEach((t,s)=>t.forEach((x,k)=>{const w=unit(s,k,x);all.push(w);line[s].push(w)}));
 const by=id=>all.find(w=>w.id===id),up=s=>line[s].filter(w=>w.alive),snap=()=>Object.fromEntries(all.map(w=>[w.id,{alive:w.alive,rank:w.alive?up(w.side).indexOf(w):-1,p:w.p,hp:w.hp,max:w.max,sh:w.sh,expose:w.expose,plague:w.plague,bomb:w.bomb}]));
 let turn=0,round=0,left=BUDGET,queue=[],pending=[],fallen=[[],[]],treants=0,graves=[];
 const ev=(type,o)=>{const e={i:log.length,turn,round,budget:left,type,...o};log.push(e);e.after=snap();e.queue=queue.map(q=>q.w.id);return e.i};
 const pick=l=>l.length?l[Math.floor(R()*l.length)]:null;
 const wake=(t,side,a,c,src,cause,ref)=>{for(const s of [side])for(const w of up(s))if(w.u&&w.u.t===t&&w.id!==src&&a*c>0){queue.push({w,a,c,cause,ref});ev('queue',{unit:w.id,trigger:t,a,c,cause})}};
 const hit=(w,node,t,a,c,cause)=>{if(!t)return null;let x=1;if(t.expose){x=2;t.expose--}pending.push({src:w&&w.id,side:w?w.side:null,node,t:t.id,a:a*x,c,cause});return{unit:t.id,a:a*x,c,damage:a*x*c,exposed:x===2}};
 const summon=(w,hp,look)=>{if(up(w.side).length>=MAXSIDE)return null;const v={id:'AB'[w.side]+'t'+(++treants),side:w.side,look,p:1,hp,max:hp,sh:0,expose:0,plague:0,bomb:0,alive:true,u:null};all.push(v);line[w.side].push(v);return v};
 const die=(w,killer,last,cause)=>{w.alive=false;w.sh=0;fallen[w.side].push(w);const i=ev('death',{unit:w.id,killer,cause});if(w.bomb){const n=w.bomb;w.bomb=0;const ts=up(w.side);ts.forEach(t=>hit(null,'bomb',t,n,1,i));ev('bomb',{unit:w.id,n,targets:ts.map(t=>t.id),cause:i})}
  wake('adeath',w.side,w.max,1,w.id,i,{foe:killer});wake('edeath',1-w.side,last,1,null,i,{});return i};
 function run(q){const{w,a,c}=q;left--;const at=ev('trigger',{unit:w.id,trigger:w.u.t,a,c,cause:q.cause});const got=[],hits=[];
  const resolve=(o,i)=>{const[s,who]=o;if(s==='same')return i<0?w:got[i];if(s==='me')return w;const foes=up(1-w.side),pals=up(w.side).filter(z=>z!==w);
   if(s==='foe'){const r=q.ref&&q.ref.foe&&by(q.ref.foe);if(/struck|attacker|killer|damaged|new enemy|shielded enemy/.test(who)&&r&&r.alive)return r;if(/front|struck/.test(who))return foes[0];return pick(foes)}
   if(/new ally|shielded ally|who gained/.test(who)){const r=q.ref&&q.ref.pal&&by(q.ref.pal);if(r&&r.alive)return r}
   return pick(pals)||w};
  const go=(p,a,c)=>w.u.n.forEach((x,i)=>{if(x.p!==p)return;const io=(p<0?E.TRIG[w.u.t].io:E.ABIL[w.u.n[p].a].io)[x.d];let t=resolve(io,p),n=a+x.l,k=c,A=x.a;const out=[],o={unit:w.id,node:i,parent:p,ability:A,level:x.l,from:{a,c}};let note={};
    if(A==='ricochet'){k=c*n;n=1}else if(A==='split')n=Math.ceil(n/2);[n,k]=cap(n,k);
    if(!t||!t.alive&&A!=='bone'){ev('node',{...o,a:0,c:0,fizzle:true,cause:at,targets:[]});return}
    if(A==='shot'||A==='ricochet'){out.push(hit(w,i,t,n,k))}
    else if(A==='split'){const t2=pick(up(t.side).filter(z=>z!==t));out.push(hit(w,i,t,n,k));if(t2)out.push(hit(w,i,t2,n,k))}
    else if(A==='plague'){t.plague+=n*k;out.push({unit:t.id,plague:n*k})}
    else if(A==='bomb'){t.bomb+=n*k;out.push({unit:t.id,bomb:n*k})}
    else if(A==='expose'){t.expose++;out.push({unit:t.id,expose:1})}
    else if(A==='bone'){const v=up(w.side).filter(z=>z!==w).sort((x,y)=>x.hp-y.hp)[0],f=pick(up(1-w.side));if(!v||!f){ev('node',{...o,a:0,c:0,fizzle:true,cause:at,targets:[]});return}[n,k]=cap(n,k*v.hp);note.sacrifice=v.id;got[i]=f;t=f;out.push(hit(w,i,f,n,k));got[i]=t;const id=ev('node',{...o,a:n,c:k,cause:at,targets:out,...note});die(v,null,v.hp,id);go(i,n,k);return}
    else if(A==='treant'){for(let z=0;z<Math.min(k,5);z++){const v=summon(w,n,'treant');if(!v)break;out.push({unit:v.id,summon:n});got[i]=v}if(!out.length){ev('node',{...o,a:0,c:0,fizzle:true,cause:at,targets:[]});return}t=got[i]}
    else if(A==='reanimate'){const v=fallen[w.side].pop();if(!v||up(w.side).length>=MAXSIDE){ev('node',{...o,a:0,c:0,fizzle:true,cause:at,targets:[]});return}v.alive=true;v.hp=n;v.expose=v.plague=v.bomb=0;out.push({unit:v.id,summon:n,revived:true});t=v}
    else if(A==='shield'){t.sh+=n*k;out.push({unit:t.id,shield:n*k})}
    else if(A==='heal'){const g=Math.min(n*k,t.max-t.hp);t.hp+=g;out.push({unit:t.id,heal:g})}
    else if(A==='vitality'){t.hp+=n*k;t.max+=n*k;out.push({unit:t.id,vitality:n*k})}
    else if(A==='strength'){t.p+=n*k;out.push({unit:t.id,strength:n*k})}
    got[i]=t;const id=ev('node',{...o,a:n,c:k,cause:at,targets:out});
    if(A==='treant'||A==='reanimate')for(const z of out){wake('asummon',w.side,n,1,w.id,id,{pal:z.unit});wake('esummon',1-w.side,n,1,null,id,{foe:z.unit})}
    const g=out[0]||{};if(A==='shield'){wake('ashield',t.side,n*k,1,w.id,id,{pal:t.id});wake('eshield',1-t.side,n*k,1,null,id,{foe:t.id})}
    if(A==='heal'&&g.heal||A==='vitality')wake('ahp',t.side,g.heal||n*k,1,w.id,id,{pal:t.id});if(A==='strength')wake('apower',t.side,n*k,1,w.id,id,{pal:t.id});
    go(i,n,k)});
  go(-1,a,c);ev('done',{unit:w.id})}
 function slam(kind){const P=pending;pending=[];if(!P.length)return;const m=new Map;for(const p of P){const t=by(p.t);if(!t.alive)continue;if(!m.has(t))m.set(t,[]);m.get(t).push(p)}if(!m.size)return;
  const hits=[];for(const[t,ps]of m){const total=ps.reduce((s,p)=>s+p.a*p.c,0),soak=Math.min(t.sh,total);t.sh-=soak;t.hp-=total-soak;hits.push({unit:t.id,total,soak,lost:total-soak,parts:ps.map(p=>({src:p.src,node:p.node,a:p.a,c:p.c}))})}
  const id=ev('slam',{kind,hits});const by1=[0,1].map(s=>P.filter(p=>p.side===s&&m.has(by(p.t))&&by(p.t).side!==s));
  for(const s of[0,1]){for(const w of up(s))if(w.hp>0&&w.u&&w.u.t==='dealt'){const f=by1[s].filter(p=>p.src!==w.id),n=f.reduce((q,p)=>q+p.a*p.c,0);if(n>0){queue.push({w,a:n,c:1,cause:id,ref:{foe:f[f.length-1].t}});ev('queue',{unit:w.id,trigger:'dealt',a:n,c:1,cause:id})}}}
  for(const h of hits){const t=by(h.unit),l=h.parts[h.parts.length-1];if(t.hp<=0)die(t,l.src,l.a*l.c,id);else if(h.lost>0&&t.u&&t.u.t==='taken'){queue.push({w:t,a:h.lost,c:1,cause:id,ref:{foe:l.src}});ev('queue',{unit:t.id,trigger:'taken',a:h.lost,c:1,cause:id})}}}
 const settle=()=>{for(let g=0;g<99&&(queue.length||pending.length);g++){round++;while(queue.length&&left){const q=queue.shift();if(q.w.alive)run(q)}if(queue.length){const d=queue.map(q=>q.w.id);queue=[];ev('spent',{dropped:d})}slam('chain')}};
 const over=()=>!up(0).length||!up(1).length;
 ev('begin',{});
 while(!over()&&turn<maxTurns){turn++;round=0;left=BUDGET;queue=[];ev('turn',{n:turn});
  const f=[up(0)[0],up(1)[0]];if(turn===1){const n=Math.max(up(0).length,up(1).length);for(let k=0;k<n;k++)for(const s of[0,1]){const w=up(s)[k];if(w&&w.u&&w.u.t==='start'){queue.push({w,a:0,c:1,cause:0,ref:{}});ev('queue',{unit:w.id,trigger:'start',a:0,c:1,cause:0})}}}
  const st=[0,1].map(s=>ev('strike',{unit:f[s].id,target:f[1-s].id,a:f[s].p}));[0,1].forEach(s=>{hit(f[s],'strike',f[1-s],f[s].p,1);if(f[s].u&&f[s].u.t==='strike'){queue.push({w:f[s],a:f[s].p,c:1,cause:st[s],ref:{foe:f[1-s].id}});ev('queue',{unit:f[s].id,trigger:'strike',a:f[s].p,c:1,cause:st[s]})}});
  settle();if(over())break;const pl=all.filter(w=>w.alive&&w.plague);if(pl.length){pl.forEach(t=>pending.push({src:null,side:null,node:'plague',t:t.id,a:t.plague,c:1}));slam('plague');settle()}}
 const a=up(0).length,b=up(1).length;ev('end',{winner:a&&!b?'A':b&&!a?'B':a||b?'unfinished':'draw'});
 return{name,seed,budget:BUDGET,units:all.map(w=>({id:w.id,side:'AB'[w.side],look:w.look,trigger:w.u&&w.u.t,nodes:w.u?w.u.n.map((x,i)=>({ability:x.a,level:x.l,parent:x.p,dir:x.d})):[],spots:w.u?E.layout(w.u):[]})),events:log}}
function check(b){const bad=[],E2=b.events;for(const e of E2){if(e.budget<0||e.budget>BUDGET)bad.push(e.i+' budget');for(const id in e.after){const u=e.after[id];if(!Number.isSafeInteger(u.hp)||u.sh<0||u.p<0)bad.push(e.i+' '+id)}
  if(e.cause!==undefined&&e.cause>=e.i)bad.push(e.i+' cause');if(e.type==='slam')for(const h of e.hits){const was=E2[e.i-1].after[h.unit],now=e.after[h.unit];if(was.hp-now.hp!==h.lost||was.sh-now.sh!==h.soak||h.parts.reduce((s,p)=>s+p.a*p.c,0)!==h.total)bad.push(e.i+' slam '+h.unit)}}
 for(let t=1;t<=E2.at(-1).turn;t++){const n=E2.filter(e=>e.turn===t&&e.type==='trigger').length;if(n>BUDGET)bad.push('turn '+t+' used '+n)}return bad}
function say(b){return b.events.filter(e=>!['done','begin','bomb'].includes(e.type)).map(e=>{const h=`${e.turn}.${e.round} [${BUDGET-e.budget}/${BUDGET}] `;return h+({turn:()=>`--- turn ${e.n}`,strike:()=>`${e.unit} strikes ${e.target} ${e.a}`,queue:()=>`   queue ${e.unit} ${e.trigger} ${e.a}`,trigger:()=>`${e.unit} ${e.trigger} ${e.a}`,node:()=>`   ${e.unit} ${e.ability} ${e.fizzle?'nothing':e.a+'×'+e.c} → ${e.targets.map(t=>t.unit).join(',')}`,slam:()=>`SLAM ${e.kind}: `+e.hits.map(h=>`${h.unit} -${h.total}(${h.soak} soaked) hp ${e.after[h.unit].hp}`).join(' | '),death:()=>`${e.unit} dies`,spent:()=>`budget spent, dropped ${e.dropped}`,end:()=>`winner ${e.winner}`}[e.type])()}).join('\n')}
module.exports={fight,check,say,WHEN,DOES,rng,E,BUDGET};
