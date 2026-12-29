// What the gallery works out by itself: changed numbers, who wakes whom, and what fits the filters. No page in here, so
// `alchemy/gallery/check.mjs` can hold it against the rules crate.
export const TIERS=['I','II','III','IV'];
export const WAY={U:'↑',R:'→',L:'←'};
/** Whom a hero's one ability touches. */
export const target=(c,h)=>c.triggers[h.trigger].sides[h.side];
export const foe=t=>['front','enemy','that-enemy','other'].includes(t);
/** The rules table shows all ports. On a card the arrow back into the trigger is occupied. */
export function arrows(sides,placed){
 const blocked={L:'R',R:'L'}[placed];
 return Object.keys(WAY).filter(d=>sides[d]&&d!==blocked).map(d=>[d,sides[d]])}
export function label(c,ui,part,who){
 if(c.rules_version>=2)return c.words[who];
 return (ui.whom[part+':'+who]||ui.whom[who])[0]}

/** Ordinary events for shop offers (Trigger::target_side). In battle the actual giver can be on either side. */
export function enemyTarget(trigger,who){
 if(who==='same')return ['strike','dealt','esummon','eshield','ehp','edebuff'].includes(trigger);
 if(who==='source')return ['taken','adeath','esummon','eshield','ehp','adebuff'].includes(trigger);
 return foe(who)}
export function startingArrows(c,trigger,ability){
 const t=c.triggers[trigger],a=c.abilities[ability];
 if(!t||!a||t.colour&&t.colour!==a.colour)return [];
 if(!(c.rules_version>=2))return arrows(t.sides);
 if(trigger==='start'&&ability==='reanimate')return [];
 return arrows(t.sides).filter(([,who])=>a.likes==='any'||a.likes===(enemyTarget(trigger,who)?'foe':'us'))}

/** The first ability's value. A strike is the only nonzero event known from the printed stats. */
export function sum(c,h){
 const d=c.triggers[h.trigger];
 if(c.rules_version>=2){
  const extra={break:'Shield taken',siphon:'extra HP taken',bone:'HP sacrificed'}[h.ability];
  const source={start:'0',strike:'power ('+h.p+')',dealt:'damage dealt',taken:'damage taken',
   asummon:'new ally HP',esummon:'new enemy HP',adeath:'max HP at death',edeath:'max HP at death',
   ashield:'Shield gained',eshield:'Shield gained',apower:'power gained',ahp:'HP gained',ehp:'HP gained',
   adebuff:'debuff added',edebuff:'debuff added'}[h.trigger];
  const known=h.trigger==='strike'?h.p:h.trigger==='start'?0:null;
  return source+' + '+h.level+(extra?' + '+extra:'')+(known!==null&&!extra?' = '+Math.min(1e9,known+h.level):'')}
 const [a,b]=d.mult,by=a===b?'':' '+times(d.mult);
 if(!d.source)return String(h.level);
 if(h.trigger==='strike'){const power=Math.ceil(h.p*a/b);return 'its power'+by+' ('+power+') + '+h.level+' = '+(power+h.level)}
 const source={power:'power',hp:'HP',damage:'damage',shield:'Shield'};
 return 'the '+(h.trigger==='adeath'?'max HP':source[d.source])+by+' + '+h.level}
/** As in `alchemy links`: producer first, listener second, a third ally behind them.
 * The listener's neighbours are the producer and the third ally. A new summon
 * enters beyond them. A neighbour of the producer is the listener itself. */
function trialSets(ability,who,trigger){
 const sure=[],maybe=[],enemy=enemyTarget(trigger,who);
 const nearby=!(who==='same'&&['asummon','ashield','apower'].includes(trigger)||who==='source'&&trigger==='dealt');
 const gain=who==='self'?sure:maybe;
 if(['plague','bomb','expose','siphon'].includes(ability))
  (ability==='siphon'?maybe:sure).push(enemy?'edebuff':'adebuff');
 switch(ability){
  case 'treant':sure.push('asummon');break;
  case 'reanimate':maybe.push('asummon');break;
  case 'shield':if(enemy)sure.push('eshield');else if(nearby)gain.push('ashield');break;
  case 'strength':case 'grow':
   if(!enemy&&nearby)gain.push('apower');
   if(ability==='grow')sure.push(enemy?'ehp':'ahp');break;
  case 'vitality':sure.push(enemy?'ehp':'ahp');break;
  case 'cleanse':maybe.push(enemy?'ehp':'ahp');break;
  case 'rob':maybe.push('ahp','ashield','apower');break;
  case 'shot':case 'split':case 'ricochet':sure.push('dealt');maybe.push('edeath');break;
  case 'bone':maybe.push('dealt','edeath','adeath');break;
  case 'bomb':maybe.push('edeath');break;
  case 'plague':maybe.push('edeath','asummon');break;
  case 'thorns':if(nearby)maybe.push('dealt');maybe.push('edeath');break;
 }
 return {sure,maybe}}
/** Triggers one ability can set off in the units beside it, and whether that depends on the outcome. */
export function sets(c,ability,who,trigger){
 if(c.rules_version>=2)return trialSets(ability,who,trigger);
 const f=foe(who),sure=[],maybe=[],mine=c.triggers.edeath.where==='kill';
 if(ability==='bone')sure.push('dealt'),maybe.push('ehurt','edeath','adeath');
 if(['shot','split','ricochet'].includes(ability)){if(f)sure.push('dealt'),maybe.push('ehurt','edeath');else{maybe.push('adeath');if(who!=='self'||ability==='split')maybe.push('taken')}}
 if(ability==='plague')maybe.push(...(f?mine?['asummon']:['edeath','asummon']:['adeath']));
 if(ability==='bomb')maybe.push(...(f?mine?['ehurt']:['ehurt','edeath']:['taken','adeath']));
 if(ability==='treant')sure.push('asummon');if(ability==='reanimate')maybe.push('asummon');
 if(ability==='shield')sure.push(f?'eshield':'ashield');
 if(!f&&['heal','vitality'].includes(ability))sure.push('ahp');
 if(!f&&ability==='strength')sure.push('apower');
 if(!f&&['blessing','grow'].includes(ability))sure.push('ahp','apower');
 if(ability==='rob')sure.push('arob'),maybe.push('ashield','ahp','apower');
 if(ability==='siphon')maybe.push('ahp');
 if(ability==='siphon'&&f)sure.push('dealt'),maybe.push('ehurt','edeath');
 if((ability==='rob'&&f)||(ability==='thorns'&&!f))maybe.push('dealt','ehurt','edeath');
 if(['shot','split','ricochet','bone','bomb','plague','siphon','thorns','rob'].includes(ability))maybe.push('anydeath');
 return{sure,maybe}}
const emissions=(c,h)=>sets(c,h.ability,target(c,h),h.trigger);
export function wakes(c,h){const s=emissions(c,h);return c.heroes.filter(x=>x.name!==h.name).flatMap(x=>s.sure.includes(x.trigger)?[{hero:x,maybe:false}]:s.maybe.includes(x.trigger)?[{hero:x,maybe:true}]:[])}
export const wokenBy=(c,h)=>c.heroes.filter(x=>x.name!==h.name).flatMap(x=>{const s=emissions(c,x);return s.sure.includes(h.trigger)?[{hero:x,maybe:false}]:s.maybe.includes(h.trigger)?[{hero:x,maybe:true}]:[]});

/** Changes are kept apart from the content: {heroes:{Caster:{hp:6}},triggers:{taken:{mult:[1,1]}},rules:{reroll:2}}. */
export function tuned(base,t){
 const c=structuredClone(base);
 for(const h of c.heroes)Object.assign(h,t.heroes?.[h.name]);
 if(base.rules_version>=2)return c;
 for(const[k,v]of Object.entries(t.triggers||{}))if(c.triggers[k])Object.assign(c.triggers[k],v);
 for(const[k,v]of Object.entries(t.rules||{}))if(k in c)c[k]=v;
 return c}
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
/** Sets one value. Back at the shipped one, the change is gone. */
export function change(base,t,kind,name,field,value){
 if(base.rules_version>=2&&kind!=='heroes')return t;
 t=structuredClone(t);
 if(kind==='rules'){(t.rules||={})[name]=value;if(same(base[name],value))delete t.rules[name]}
 else{const was=kind==='heroes'?base.heroes.find(h=>h.name===name):base[kind][name],o=((t[kind]||={})[name]||={});o[field]=value;if(same(was[field],value))delete o[field];if(!Object.keys(o).length)delete t[kind][name]}
 for(const k of Object.keys(t))if(!Object.keys(t[k]).length)delete t[k];
 return t}
/** Preserve the arrow when possible. A new trigger or ability can require a different direction. */
export function editHero(base,t,name,field,value){
 const hero=base.heroes.find(h=>h.name===name);
 const h={...hero,...t.heroes?.[name],[field]:value};
 if(field==='tier'&&value!==1&&!base.heroes.some(o=>o.name!==name&&(t.heroes?.[o.name]?.tier??o.tier)===1))return t;
 const options=startingArrows(base,h.trigger,h.ability);
 if(!options.length)return t;
 const next=change(base,t,'heroes',name,field,value);
 if(options.some(([d])=>d===h.side))return next;
 if(field==='side')return t;
 const dir=options.find(([d])=>d===hero.side)||options.find(([d])=>d==='R')||options[0];
 return change(base,next,'heroes',name,'side',dir[0])}
/** Drops what the shipped content no longer knows or already says. */
export function settle(base,t){let out={};
 for(const[n,o]of Object.entries(t.heroes||{})){
  const hero=base.heroes.find(h=>h.name===n);
  if(!hero||!o)continue;
  if(base.rules_version>=2){
   const h={...hero,...o};
   if(!startingArrows(base,h.trigger,h.ability).some(([d])=>d===h.side))continue;
   if(![h.p,h.hp,h.level,h.tier].every(v=>Number.isInteger(v)&&v>0&&v<=1e9)||h.tier>TIERS.length)continue}
  for(const[f,v]of Object.entries(o))if(['p','hp','level','tier','trigger','side','ability'].includes(f))out=change(base,out,'heroes',n,f,v)}
 if(base.rules_version>=2){
  // Undoing a promotion can otherwise leave no opening offer. Recover one
  // original starter without discarding unrelated edits.
  if(!base.heroes.some(h=>(out.heroes?.[h.name]?.tier??h.tier)===1)){
   const starter=base.heroes.find(h=>h.tier===1);
   if(starter)return change(base,out,'heroes',starter.name,'tier',1)}
  return out}
 for(const[n,o]of Object.entries(t.triggers||{}))if(base.triggers[n])for(const[f,v]of Object.entries(o))out=change(base,out,'triggers',n,f,v);
 for(const[n,v]of Object.entries(t.rules||{}))if(n in base)out=change(base,out,'rules',n,null,v);
 return out}
export const called=n=>n.replaceAll('_',' ');
const times=([a,b])=>'×'+Math.round(a/b*100)/100;
export{times};
export function told(base,t,about,whom){
 const names={p:'power',hp:'HP',level:'level',tier:'tier',trigger:'trigger',side:'direction',ability:'ability'},lines=[];
 const now=tuned(base,t);
 for(const[n,o]of Object.entries(t.heroes||{})){const was=base.heroes.find(h=>h.name===n),is=now.heroes.find(h=>h.name===n);
  const say=(f,h)=>f==='trigger'?base.triggers[h.trigger].name:f==='ability'?base.abilities[h.ability].name:f==='tier'?TIERS[h.tier-1]:f==='side'?whom(h):h[f];
  lines.push(`${called(n)}: ${Object.keys(o).map(f=>`${names[f]} ${say(f,was)} → ${say(f,is)}`).join(', ')}`)}
 for(const[n,o]of Object.entries(t.triggers||{}))lines.push(`${base.triggers[n].name}: ${times(base.triggers[n].mult)} → ${times(o.mult)}`);
 for(const[n,v]of Object.entries(t.rules||{}))lines.push(`${about.rules[n][0]}: ${[base[n]].flat().join(' ')} → ${[v].flat().join(' ')}`);
 return lines}
/** For the address of a game that plays with these numbers. */
export const pack=t=>btoa(JSON.stringify(t)).replaceAll('+','-').replaceAll('/','_').replaceAll('=','');

export const SORTS={tier:['Tier',h=>h.tier],name:['Name',h=>0],p:['Power',h=>-h.p],hp:['HP',h=>-h.hp],body:['Power + HP',h=>-(h.p+h.hp)],level:['Level',h=>-h.level],late:['Late teams',(h,x)=>-(x.late[h.name]||0)],links:['Links',(h,x)=>-x.links(h)]};
export const GROUPS={tier:'Tier',house:'House',trigger:'Trigger',ability:'Ability',none:'None'};
/** Heroes that pass, in groups. A row of buttons with none pressed lets everything through. */
export function view(c,f,x){
 const q=f.q.trim().toLowerCase(),hit=(set,v)=>!set.length||set.includes(v);
 const text=h=>[called(h.name),c.triggers[h.trigger].name,c.abilities[h.ability].name,c.abilities[h.ability].colour,x.houses?.[c.abilities[h.ability].colour]].join(' ').toLowerCase();
 const list=c.heroes.filter(h=>(!f.added||x.added?.has(h.name))&&hit(f.tiers,h.tier)&&hit(f.triggers,h.trigger)&&hit(f.abilities,h.ability)&&(!f.changed||x.changed(h.name))&&(!q||q.split(/\s+/).every(w=>text(h).includes(w))));
 const by=SORTS[f.sort][1];list.sort((a,b)=>by(a,x)-by(b,x)||(f.sort==='name'?0:a.tier-b.tier)||a.name.localeCompare(b.name));
 const house=h=>c.abilities[h.ability].colour,key=h=>f.group==='none'?'':f.group==='house'?house(h):h[f.group],order=f.group==='tier'?[1,2,3,4]:f.group==='house'?[...new Set(Object.values(c.abilities).map(a=>a.colour))]:f.group==='trigger'?Object.keys(c.triggers):f.group==='ability'?Object.keys(c.abilities):[''];
 return order.map(k=>({key:k,heroes:list.filter(h=>key(h)===k)})).filter(g=>g.heroes.length)}
