// Live shop rules. Every call takes and returns plain units, nothing is remembered here.
// Node: require('./shop.js'). In the lab page: globalThis.rules, and rules.call(name, argsJSON) -> JSON.
const E=require('./engine.js'),{fight,check,rng}=require('./battle.js');
// Colour = the hero's house. An ability belongs to one house, and so does its hero.
const HOUSE={blue:{abilities:['shot','ricochet','split'],heroes:{any:['Passer','Caster','Balista','Wizard']}},pink:{abilities:['shield','reanimate'],heroes:{shield:['Guardian','Protector'],reanimate:['Victim','Sexton']}},orange:{abilities:['treant'],heroes:{any:['Spore','Planter','Gardener']}},yellow:{abilities:['expose'],heroes:{any:['Digger','Detective']}},teal:{abilities:['heal','vitality'],heroes:{any:['Physician','Nurse']}},purple:{abilities:['bomb','bone'],heroes:{bomb:['Cursed'],bone:['Ritualist','Henchman','Pit']}},green:{abilities:['plague'],heroes:{any:['Injector','Virus']}},brown:{abilities:['strength'],heroes:{any:['Fighter','Fodder']}}};
const colorOf=a=>Object.keys(HOUSE).find(c=>HOUSE[c].abilities.includes(a));
const NUM={start:null,strike:'power',dealt:'damage',taken:'damage',edeath:'damage',asummon:'hp',esummon:'hp',adeath:'hp',ahp:'hp',ashield:'shield',eshield:'shield',apower:'power'};
// Whom an arrow reaches: self, ally (random), that-ally (the one it was about), front, enemy (random), that-enemy, other (a second enemy)
const WHO={'this unit':'self','a random ally':'ally','the front enemy':'front','a random enemy':'enemy','the second target':'other'};
const who=([side,text])=>WHO[text]||(side==='foe'?'that-enemy':'that-ally');
// Not on the table yet: it only appears in the fight.
const FRESH=['the new ally','the new enemy','the Treant','the revived ally'];
const port=(u,p,d)=>(p<0?E.TRIG[u.t].io:E.ABIL[u.n[p].a].io)[d];
const reach=(u,p,d)=>{const o=port(u,p,d),same=o[0]==='same',r=same?E.target(u,p):o;// `says` is what the side is called on its node, `whom` is whom that means here. They differ only when it passes the target on.
 return{side:r[0]==='foe'?'foe':'us',who:who(r),same,says:o[1],whom:r[1],fresh:FRESH.includes(r[1])}};
const STEP={U:[0,-1],R:[1,0],D:[0,1],L:[-1,0]};
// plain unit <-> engine unit
const inn=u=>({id:u.id,looks:u.looks,colors:u.colors,p:u.p,h:u.hp,t:u.trigger,spare:[],keys:Object.fromEntries(u.nodes.map(x=>[x.ability,x.key])),n:u.nodes.map(x=>({a:x.ability,l:x.level,p:x.parent,d:x.dir}))});
function out(u){const pos=E.layout(u);if(!pos)return null;const key=i=>i<0?'trigger':u.keys[u.n[i].a],taken=new Set(['0,0',...pos.map(String)]);
 const arrows=[-1,...u.n.keys()].flatMap(i=>{const at=i<0?[0,0]:pos[i];return Object.keys(i<0?E.TRIG[u.t].io:E.ABIL[u.n[i].a].io).map(d=>{const q=[at[0]+STEP[d][0],at[1]+STEP[d][1]],child=u.n.findIndex(x=>x.p===i&&x.d===d);return{from:key(i),dir:d,at:q,...reach(u,i,d),child:child<0?null:key(child),free:!taken.has(q+'')}})});
 return{id:u.id,looks:u.looks,colors:u.colors,p:u.p,hp:u.h,trigger:u.t,source:NUM[u.t],nodes:u.n.map((x,i)=>({key:key(i),ability:x.a,level:x.l,parent:x.p,dir:x.d,...reach(u,x.p,x.d)})),spots:pos,arrows}}
function make(id,look,p,h,t,a,dir){const u={id,looks:[look],colors:[colorOf(a)],p,h,t,spare:[],keys:{[a]:id},n:[]},o=dir?{p:-1,d:dir}:E.best?E.best(u,a):pickSpot(u,a);u.n.push({a,l:1,p:o.p,d:o.d});return out(u)}
function pickSpot(u,a){const l=E.ABIL[a].likes,o=E.open(u);return o.find(o=>l==='any'||(l==='foe')===(reach(u,o.p,o.d).side==='foe'))||o[0]}
const canFuse=(a,b)=>a.id!==b.id&&!a.colors.some(c=>b.colors.includes(c));
// `a` keeps its place. `trigger` is picked once and stays: a.trigger or b.trigger.
function fuse(a,b,trigger){if(!canFuse(a,b)||![a.trigger,b.trigger].includes(trigger))return null;const x=inn(a),y=inn(b);x.t=trigger;const base=E.settle(x);if(!base)return null;const u=E.fuse({...base,spare:[]},y);if(!u)return null;return out({...u,id:a.id,looks:[...a.looks,...b.looks],colors:[...a.colors,...b.colors],keys:{...x.keys,...y.keys},spare:[]})}
const wrap=(v,x)=>x&&out({...x,looks:v.looks,colors:v.colors,keys:Object.fromEntries(v.nodes.map(n=>[n.ability,n.key]))});
// The unit while one of its abilities is in the hand.
const without=(v,key)=>{const u=inn(v),i=v.nodes.findIndex(n=>n.key===key);return wrap(v,E.without(u,i))};
// to: {from,dir} for a free arrow, or {before:key} to push in front of an ability.
function move(v,key,to){const u=inn(v),i=v.nodes.findIndex(n=>n.key===key),x=u.n[i],bare=E.without(u,i);if(!bare)return null;const at=k=>k==='trigger'?-1:bare.n.findIndex(n=>u.keys[n.a]===k);
 if(to.before)return wrap(v,E.insert(bare,x,{on:at(to.before)}));const p=at(to.from);return E.open(bare).some(o=>o.p===p&&o.d===to.dir)?wrap(v,E.insert(bare,x,{p,d:to.dir})):null}
// While a fusion is open the trigger can still change. `was` is how the unit stood the last time it had `trigger`,
// `moved` the abilities the player has moved since. Those keep their new places, the others go back to where they were.
function swap(v,trigger,was,moved=[]){const u=inn(v),now=new Map(u.n.map((x,i)=>[v.nodes[i].key,{...x,up:x.p<0?null:v.nodes[x.p].key}])),old=new Map((was?was.nodes:[]).map(n=>[n.key,{p:n.parent,d:n.dir,up:n.parent<0?null:was.nodes[n.parent].key}]));
 const want=new Map([...now].map(([k,x])=>[k,!moved.includes(k)&&old.has(k)?{...x,...old.get(k)}:x])),order=[],go=up=>{for(const[k,x]of want)if(x.up===up){order.push(k);go(k)}};go(null);
 const from=order.length===want.size?want:now;if(from===now)order.splice(0,order.length,...now.keys());
 // The player's own places are taken first, so nothing settles into them.
 const n=order.map(k=>{const x=from.get(k);return{a:x.a,l:x.l,p:x.up===null?-1:order.indexOf(x.up),d:x.d}});return wrap(v,E.settle({...u,t:trigger,n}))}
// Which ability wakes which unit. Never depends on the order in the row.
const links=team=>team.flatMap(a=>team.filter(b=>b.id!==a.id).flatMap(b=>E.link(inn(a),inn(b)).map(l=>({from:a.id,node:a.nodes[l.i].key,to:b.id,trigger:b.trigger,maybe:!!l.maybe}))));
const any=(R,l)=>l[Math.floor(R()*l.length)];
let made=0;
function roll(seed){const R=rng(seed),a=any(R,Object.keys(E.ABIL)),h=HOUSE[colorOf(a)].heroes,p=1+Math.floor(R()*3);return make('r'+(++made),any(R,h[a]||h.any),p,7-p-Math.floor(R()*2),any(R,Object.keys(E.TRIG)),a)}
const deal=seed=>[0,1,2].map(i=>roll(seed*97+i*13));
// Abilities are listed in the order the number visits them, so step k of a chain is ability k.
const spec=u=>{const ord=[],go=p=>u.nodes.forEach((x,i)=>{if(x.parent===p){ord.push(i);go(i)}});go(-1);return[u.looks[0],u.p,u.hp,u.trigger,...ord.map(i=>{const x=u.nodes[i];return[x.ability,x.level,x.parent<0?-1:ord.indexOf(x.parent),x.dir]})]};
// Front unit first. Fight unit ids are A1.. and B1.. in that order.
function battle(team,foes,seed){const b=fight({name:'shop',seed,teams:[team.map(spec),foes.map(spec)]}),bad=check(b);if(bad.length)throw Error(bad.join());for(const u of b.units){const v=(u.side==='A'?team:foes)[u.id.slice(1)-1];if(u.look==='treant')u.look='Treant';u.looks=v&&!u.id.includes('t')?v.looks:[u.look]}return b}
// Opponents for free play: `level` grows with every win.
function foes(level,seed){const n=Math.min(2+Math.floor(level/2),5);return Array.from({length:n},(_,i)=>{let u=roll(seed*31+i);for(let k=0;k<Math.min(level,3);k++){const v=roll(seed*31+i+k*7+50);u=(i%2?null:fuse(u,v,u.trigger))||u}return{...u,hp:u.hp*(2+level*2)}})}
const words=()=>require('./words.js');
const api={colorOf,words,make,canFuse,fuse,swap,without,move,links,roll,deal,battle,foes};
module.exports={...api,call:(name,args)=>JSON.stringify(api[name](...(JSON.parse(args)??[]))??null)};
