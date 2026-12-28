// Experiment 2: does building a chain feel good? No battle, only the first turn's forecast against an enemy that does nothing.
// port: direction -> [side, who]. side: me | ally | foe | same (keeps the parent's target)
const D={U:[0,-1],R:[1,0],D:[0,1],L:[-1,0]},OPP={U:'D',D:'U',L:'R',R:'L'},ARROW={U:'↑',R:'→',D:'↓',L:'←'};
const FRONT=['foe','the front enemy'],RND=['foe','a random enemy'],ME=['me','this unit'],PAL=['ally','a random ally'],SAME=['same','the same target'];
const TRIG={
 start:{name:'Battle Start',when:'Once, when the battle begins',num:'Starts at 0',io:{U:ME,R:FRONT,L:PAL}},
 strike:{name:'Strike',when:'When this unit strikes. Only the front unit does',num:'Starts at its power',io:{U:ME,R:['foe','the enemy it struck']}},
 dealt:{name:'Damage Dealt',when:'After damage lands on enemies, unless this unit caused it',num:'Starts at the damage',io:{U:ME,R:['foe','the damaged enemy'],L:PAL}},
 taken:{name:'Damage Taken',when:'After this unit loses HP and survives',num:'Starts at the HP lost',io:{U:ME,R:['foe','the attacker']}},
 asummon:{name:'Ally Summoned',when:'When another unit summons an ally',num:'Starts at its HP',io:{U:ME,L:['ally','the new ally'],R:FRONT}},
 esummon:{name:'Enemy Summoned',when:'When an enemy is summoned',num:'Starts at its HP',io:{U:ME,R:['foe','the new enemy'],L:PAL}},
 adeath:{name:'Ally Death',when:'When another ally dies',num:'Starts at its max HP',io:{U:ME,R:['foe','the killer'],L:PAL}},
 edeath:{name:'Enemy Death',when:'When an enemy dies',num:'Starts at the last hit',io:{U:ME,R:RND,L:PAL}},
 ashield:{name:'Ally gains Shield',when:'When another unit shields your team',num:'Starts at that Shield',io:{U:ME,L:['ally','the shielded ally'],R:FRONT}},
 ahp:{name:'Ally gains HP',when:'When another unit gives your team HP',num:'Starts at that HP',io:{U:ME,L:['ally','the ally who gained it'],R:FRONT}},
 apower:{name:'Ally gains Power',when:'When another unit gives your team power',num:'Starts at that power',io:{U:ME,L:['ally','the ally who gained it'],R:FRONT}},
 eshield:{name:'Enemy gains Shield',when:'When an enemy gains Shield',num:'Starts at that Shield',io:{U:ME,R:['foe','the shielded enemy'],D:RND}},
};
const ABIL={
 shot:{name:'Magic Missile',likes:'foe',hit:1,say:(t,n)=>`Hit ${t} for ${n}`,io:{U:SAME,R:RND}},
 ricochet:{name:'Ricochet',likes:'foe',hit:1,say:(t,n,l,c)=>`Hit ${t} ${c} times for 1`,io:{U:SAME,R:RND,D:ME}},
 split:{name:'Split Shot',likes:'foe',hit:1,say:(t,n)=>`Hit ${t} and one more enemy for ${n} each`,io:{U:SAME,R:['foe','the second target'],D:RND}},
 plague:{name:'Plague',likes:'foe',hit:1,say:(t,n)=>`Infect ${t} for ${n} damage every turn`,io:{U:SAME,R:RND,L:ME}},
 bomb:{name:'Bomb',likes:'foe',say:(t,n)=>`Arm ${t}. On death, it deals ${n} to all its allies`,io:{U:SAME,R:RND}},
 expose:{name:'Expose',likes:'foe',say:t=>`The next hit on ${t} deals double`,io:{U:SAME,R:RND}},
 bone:{name:'Bone Cannon',likes:'any',hit:1,say:(t,n)=>`Sacrifice your weakest other ally. Hit an enemy for ${n}, once per HP it had`,io:{R:['foe','the enemy hit'],U:PAL,L:ME}},
 treant:{name:'Summon Treant',likes:'any',say:(t,n)=>`Summon a Treant with ${n} HP`,io:{U:['ally','the Treant'],R:FRONT,L:ME}},
 reanimate:{name:'Reanimate',likes:'any',say:(t,n)=>`Bring back your last fallen ally with ${n} HP`,io:{U:['ally','the revived ally'],R:FRONT,L:ME}},
 shield:{name:'Shield',likes:'us',say:(t,n)=>`Give ${t} ${n} Shield`,io:{U:SAME,R:FRONT,L:PAL}},
 heal:{name:'Heal',likes:'us',say:(t,n)=>`Heal ${t} for ${n}`,io:{U:SAME,L:PAL,D:ME}},
 vitality:{name:'Vitality',likes:'us',say:(t,n)=>`Give ${t} ${n} max HP`,io:{U:SAME,L:PAL}},
 strength:{name:'Strength',likes:'us',say:(t,n)=>`Give ${t} ${n} power`,io:{U:SAME,R:FRONT}},
};
const BUDGET=10,GUESS=5;
// unit: {id,p,h,t,spare:[],n:[{a,l,p,d}]}; parents come before children, p=-1 is the trigger
function layout(u){const pos=[],seen=new Set(['0,0']);for(const x of u.n){const from=x.p<0?[0,0]:pos[x.p],io=x.p<0?TRIG[u.t].io:ABIL[u.n[x.p].a].io;if(!io[x.d])return null;const q=[from[0]+D[x.d][0],from[1]+D[x.d][1]],k=q+'';if(seen.has(k))return null;seen.add(k);pos.push(q)}return pos}
function open(u){const pos=layout(u),seen=new Set(['0,0',...pos.map(String)]),r=[];[-1,...u.n.keys()].forEach(i=>{const f=i<0?[0,0]:pos[i],io=i<0?TRIG[u.t].io:ABIL[u.n[i].a].io;for(const d in io){const q=[f[0]+D[d][0],f[1]+D[d][1]];if(!seen.has(q+''))r.push({p:i,d,q})}});return r}
function target(u,i){if(i<0)return ME;const x=u.n[i],io=x.p<0?TRIG[u.t].io:ABIL[u.n[x.p].a].io,o=io[x.d];return o[0]==='same'?target(u,x.p):o}
function portTarget(u,p,d){const o=(p<0?TRIG[u.t].io:ABIL[u.n[p].a].io)[d];return o[0]==='same'?target(u,p):o}
const depth=(u,i)=>i<0?0:1+depth(u,u.n[i].p);
const suits=(a,s)=>{const l=ABIL[a].likes;return l==='any'||(l==='foe')===(s==='foe')};
function best(u,a,near){let b=null,bs=-1e9;for(const o of open(u)){const s=(suits(a,portTarget(u,o.p,o.d)[0])?100:0)+depth(u,o.p)*3+(o.p===near?40:0)-(o.d==='D'?1:0);if(s>bs){bs=s;b=o}}return b}
// Put every node back, honouring the wanted spot when it still exists.
function settle(u){const out={...u,n:[]},map=new Map([[-1,-1]]),todo=u.n.map((x,i)=>({...x,i}));let guard=99;
 while(todo.length&&guard--){const k=todo.findIndex(x=>map.has(x.p)),x=todo.splice(Math.max(0,k),1)[0],p=map.has(x.p)?map.get(x.p):-1,fr=open(out),o=fr.find(o=>o.p===p&&o.d===x.d)||best(out,x.a,p);if(!o)return null;map.set(x.i,out.n.length);out.n.push({a:x.a,l:x.l,p:o.p,d:o.d})}return out}
function without(u,i){const x=u.n[i],n=[];u.n.forEach((y,j)=>{if(j!==i)n.push({...y,j})});for(const y of n)if(y.p===i){y.p=x.p;if(!n.some(z=>z!==y&&z.p===x.p&&z.d===x.d))y.d=x.d}
 const ord=[],put=p=>n.filter(y=>y.p===p).forEach(y=>{ord.push(y);put(y.j)});put(-1);const ix=new Map([[-1,-1],...ord.map((y,k)=>[y.j,k])]);return settle({...u,n:ord.map(y=>({a:y.a,l:y.l,p:ix.get(y.p),d:y.d}))})}
// at: {p,d} for a free arrow, or {on:i} to push in front of node i
function insert(u,x,at){if(at.on===undefined)return settle({...u,n:[...u.n,{a:x.a,l:x.l,p:at.p,d:at.d}]});
 const o=u.n[at.on],N=u.n.length,n=u.n.map(y=>({...y})),me={a:x.a,l:x.l,p:o.p,d:o.d};n[at.on].p=N;const all=[...n,me],ord=[],put=p=>all.forEach((y,j)=>{if(y.p===p){ord.push(j);put(j)}});put(-1);const ix=new Map([[-1,-1],...ord.map((j,k)=>[j,k])]);return settle({...u,n:ord.map(j=>({...all[j],p:ix.get(all[j].p)}))})}
function retrigger(u,t){const spare=u.spare.filter(x=>x!==t);if(u.t!==t)spare.push(u.t);return settle({...u,t,spare})}
function fuse(a,b){let u={...a,p:a.p+b.p,h:a.h+b.h,spare:[...new Set([...a.spare,b.t,...b.spare])].filter(t=>t!==a.t),n:a.n.map(x=>({...x}))};
 for(const x of b.n){const s=u.n.find(y=>y.a===x.a);if(s){s.l+=x.l;continue}const o=best(u,x.a);if(!o)return null;u.n.push({a:x.a,l:x.l,p:o.p,d:o.d})}return u}
function wakes(u,i){const a=u.n[i].a,s=target(u,i)[0],foe=s==='foe',w=[];
 if(a==='bone')w.push('dealt','edeath','adeath');else if(ABIL[a].hit)foe?w.push('dealt','edeath'):w.push(a==='split'?'dealt':'','taken');
 if(a==='treant'||a==='reanimate')w.push('asummon');if(a==='shield')w.push(foe?'eshield':'ashield');if(!foe&&(a==='heal'||a==='vitality'))w.push('ahp');if(!foe&&a==='strength')w.push('apower');return w.filter(Boolean)}
function link(u,v){const r=[];u.n.forEach((x,i)=>{if(wakes(u,i).includes(v.t))r.push({i,a:x.a,maybe:v.t==='edeath'||v.t==='taken'&&target(u,i)[0]!=='ally'})});return r.filter(x=>!(v.t==='taken'&&target(u,x.i)[0]==='me'))}
function walk(u,a0,c0,fx){const num=[];const go=(p,a,c)=>u.n.forEach((x,i)=>{if(x.p!==p)return;let n=a+x.l,k=c;if(x.a==='ricochet'){k=c*n;n=1}else if(x.a==='split'){n=Math.ceil(n/2);k=c*2}
  const r=fx?fx(x,i,n,k):{a:n,c:k};num[i]=r?{a:r.a,c:r.c}:{a:0,c:0,off:true};if(r)go(i,r.a,r.c)});go(-1,a0,c0);return num}
const guess=u=>u.t==='strike'?u.p:u.t==='start'?0:GUESS;
function forecast(team){const live=team.filter(Boolean).map(u=>({u,id:u.id,hp:u.h,max:u.h,p:u.p,sh:0,on:true})),front=live[0],nums={},starts={},sum={dmg:0,shield:0,hp:0,power:0,treant:0},fallen=[],order=[];let left=BUDGET,q=[],dealt=new Map,taken=new Map,expo=new Map,infected=0;
 const emit=(ev,a,c,src)=>live.forEach(w=>{if(w.on&&w.u&&w.u.t===ev&&w.id!==src&&a*c>0)q.push({w,a,c})}),die=(w,src)=>{w.on=false;if(w.u)fallen.push(w);emit('adeath',w.max,1,src)};
 const run=()=>{while(q.length&&left){const{w,a,c}=q.shift();if(!w.on)continue;left--;const u=w.u,ev={};order.push(w.id);
   const who=i=>{const[s]=target(u,i);return s==='foe'?null:s==='me'?w:live.find(z=>z.on&&z!==w)||w};
   const add=(t,n)=>t?taken.set(t,(taken.get(t)||0)+n):dealt.set(w.id,(dealt.get(w.id)||0)+n);
   const res=walk(u,a,c,(x,i,n,k)=>{const t=who(i),A=x.a;if(ABIL[A].hit&&A!=='bone'){if(expo.get(t)){expo.delete(t);n*=2}if(A==='split'){add(t,n*k/2);add(null,n*k/2)}else add(t,n*k)}
    else if(A==='bone'){const v=live.filter(z=>z.on&&z!==w).sort((x,y)=>x.hp-y.hp)[0];if(!v)return null;k*=v.hp;v.on=false;if(v.u)fallen.push(v);ev.adeath=[v.max,1];if(expo.get(null)){expo.delete(null);n*=2}add(null,n*k)}
    else if(A==='expose')expo.set(t,1);
    else if(A==='treant'){for(let z=0;z<Math.min(k,5);z++)if(live.filter(z=>z.on).length<12)live.push({id:'t'+live.length,hp:n,max:n,p:1,sh:0,on:true});sum.treant+=k;ev.asummon=[n,k]}
    else if(A==='reanimate'){const v=fallen.pop();if(!v)return null;v.on=true;v.hp=n;v.sh=0;ev.asummon=[n,1]}
    else if(A==='shield'){if(t){t.sh+=n*k;sum.shield+=n*k;ev.ashield=[n,k]}else ev.eshield=[n,k]}
    else if(t&&(A==='heal'||A==='vitality')){t.hp+=n*k;if(A==='vitality')t.max+=n*k;sum.hp+=n*k;ev.ahp=[n,k]}
    else if(t&&A==='strength'){t.p+=n*k;sum.power+=n*k;ev.apower=[n,k]}
    return{a:n,c:k}});
   if(!nums[w.id]){nums[w.id]=res;starts[w.id]={a,c}}for(const e in ev)emit(e,...ev[e],w.id)}};
 live.forEach(w=>{if(w.u.t==='start')q.push({w,a:0,c:1})});if(front){dealt.set('strike',front.p);if(front.u.t==='strike')q.push({w:front,a:front.p,c:1})}
 for(let r=0;r<30;r++){run();const tot=[...dealt.values()].reduce((a,b)=>a+b,0);sum.dmg+=tot;const D0=dealt,T0=taken;dealt=new Map;taken=new Map;q=[];
  live.forEach(w=>{if(w.on&&w.u&&w.u.t==='dealt'){const n=tot-(D0.get(w.id)||0);if(n>0)q.push({w,a:n,c:1})}});
  for(const[w,n]of T0){if(!w.on)continue;const b=Math.min(w.sh,n);w.sh-=b;w.hp-=n-b;if(w.hp<=0)die(w);else if(n>b&&w.u&&w.u.t==='taken')q.push({w,a:n-b,c:1})}
  if(!q.length||!left)break}
 return{nums,starts,sum,used:BUDGET-left,order,more:q.length>0}}
let uid=0;
function roll(rnd=Math.random){const pick=o=>{const k=Object.keys(o);return k[Math.floor(rnd()*k.length)]},t=pick(TRIG),a=pick(ABIL),p=1+Math.floor(rnd()*3),u={id:'u'+(++uid),p,h:7-p-Math.floor(rnd()*2),t,spare:[],n:[]};const o=best(u,a);u.n.push({a,l:1,p:o.p,d:o.d});return u}
if(typeof module!=='undefined')module.exports={TRIG,ABIL,layout,open,settle,without,insert,retrigger,fuse,forecast,roll,link,target,walk};
