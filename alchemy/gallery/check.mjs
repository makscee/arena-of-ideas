// From the repository root, optionally with ALCHEMY_TRIAL and ALCHEMY_ENGINE.
// --model-only runs without Playwright or a built gallery.
import fs from 'node:fs';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
import {wakes,wokenBy,tuned,change,editHero,settle,pack,told,view,startingArrows,
        arrows,sum,label,target,WAY} from './model.mjs';

const read=file=>JSON.parse(fs.readFileSync(file));
const trial=process.env.ALCHEMY_TRIAL;
const base=read((trial||'crates/arena_alchemy')+'/content.json'),v2=base.rules_version>=2;
const about=read('alchemy/gallery/about.json'),ui=read('game/src/alchemy/ui.json');
if(v2){
 for(const [k,v] of Object.entries(about.v2))Object.assign(about[k],v);
 assert.deepEqual({...base,heroes:[]},read(base.rules_version===3?'alchemy/second-playtest/rules.json':'alchemy/first-pool/rules.json'));
 assert.equal(about.houses.grey,'Robots');
 assert.equal(about.houses.green,'Death');
 assert.notEqual(ui.colours.grey,ui.colours.teal);
 assert.deepEqual(startingArrows(base,'eshield','shield'),[]);
 assert.deepEqual(startingArrows(base,'ashield','shot'),[]);
 assert.deepEqual(startingArrows(base,'start','reanimate'),[]);
 assert.deepEqual(startingArrows(base,'edeath','plague'),[]);
 assert.deepEqual(startingArrows(base,'adeath','plague'),[['R','source']]);
 assert.deepEqual(startingArrows(base,'dealt','shot'),[['U',base.rules_version===3?'enemy':'same']]);
 assert.deepEqual(startingArrows(base,'dealt','vitality'),[['L','source']]);
 if(base.triggers.adebuff){
  assert.deepEqual(startingArrows(base,'adebuff','cleanse'),[['U','same']]);
  assert.deepEqual(startingArrows(base,'adebuff','shot'),[['R','source']]);
  assert.deepEqual(startingArrows(base,'edebuff','ricochet'),[['U','same']]);
  assert.deepEqual(startingArrows(base,'edebuff','shield'),[['R','source']]);
  assert.equal(sum(base,{trigger:'adebuff',ability:'cleanse',level:3}),'debuff added + 3');
 }
 if(base.triggers.ehp){
  assert.deepEqual(startingArrows(base,'ehp','siphon'),[['U','same'],['R','source']]);
  assert.equal(sum(base,{trigger:'ehp',ability:'siphon',level:5}),'HP gained + 5 + extra HP taken');
 }
 assert.deepEqual(arrows(base.abilities.split.sides),[['U','same']]);
 assert.deepEqual(arrows(base.abilities.vitality.sides,'R'),[['U','same']]);
 assert.equal(sum(base,{trigger:'strike',ability:'ricochet',p:14,level:2}),'power (14) + 2 = 16');
 assert.equal(sum(base,{trigger:'eshield',ability:'break',level:2}),'Shield gained + 2 + Shield taken');
 assert.equal(sum(base,{trigger:'edeath',ability:'grow',level:2}),'max HP at death + 2');
 assert.equal(sum(base,{trigger:'taken',ability:'bone',level:4}),'damage taken + 4 + HP sacrificed');
 assert.equal(sum(base,{trigger:'taken',ability:'siphon',level:3}),'damage taken + 3 + extra HP taken');
 for(const h of base.heroes)assert(startingArrows(base,h.trigger,h.ability).some(([d])=>d===h.side),h.name);
}else{
 assert.equal(about.houses.green,'Death Knights');
 assert.match(sum(base,{trigger:'taken',ability:'shot',level:2}),/×0.5/);
}
for(const kind of ['triggers','abilities'])for(const [part,d] of Object.entries(base[kind])){
 assert(about[kind][part],part);
 if(d.colour)assert(about.houses[d.colour]&&ui.colours[d.colour],d.colour);
 assert.deepEqual(Object.fromEntries(arrows(d.sides)),d.sides);
 for(const who of Object.values(d.sides))assert(label(base,ui,part,who),part+' '+who);
 if(v2)assert.doesNotMatch(about[kind][part],/repeats|weakest|most hurt|×|largest bonus/);
}

// Check all legal offers against the Rust engine, including conditional links in both directions.
// V1 accepts the historical full Cartesian product, even sides that wouldn't be chosen for a shop.
const heroes=[];
for(const [trigger,t] of Object.entries(base.triggers))for(const ability of Object.keys(base.abilities)){
 for(const [side] of v2?startingArrows(base,trigger,ability):arrows(t.sides)){
  heroes.push({tier:1,name:[trigger,side,ability].join('-'),p:1,hp:1+heroes.length%13,trigger,side,ability,level:1})}}
const every={...base,heroes};
const engine=process.env.ALCHEMY_ENGINE;
// With a native binary we can also test the complement cheaply. Each rejected
// offer has to be loaded independently, since validation stops at the first one.
if(v2&&engine){
 let rejected=0;
 for(const [trigger,t] of Object.entries(base.triggers))for(const side of Object.keys(t.sides))for(const ability of Object.keys(base.abilities)){
  if(startingArrows(base,trigger,ability).some(([d])=>d===side))continue;
  const h={...heroes[0],trigger,side,ability};
  const result=spawnSync(engine,['links'],{input:JSON.stringify({...base,heroes:[h]}),encoding:'utf8'});
  assert.ifError(result.error);
  assert.equal(result.status,1,JSON.stringify(h));
  assert.match(result.stderr,/invalid or duplicate hero/);
  rejected++}
 console.log('ok  ',rejected,'omitted starting combinations rejected by the rules')}
const r=spawnSync(engine||'cargo',engine?['links']:['run','-q','--release','--locked','-p','arena_alchemy','--bin','alchemy','--','links'],
 {input:JSON.stringify(every),encoding:'utf8',maxBuffer:1e8});
assert.ifError(r.error);
assert.equal(r.status,0,r.stderr);
const crate=new Map(r.stdout.trim().split('\n').map(l=>{
 const [a,b,m]=l.split(' ');
 return [heroes[a].name+' '+heroes[b].name,m==='true']}));
let n=0,reverse=0;
for(const h of heroes){
 for(const l of wakes(every,h)){
  n++;
  assert.equal(crate.get(h.name+' '+l.hero.name),l.maybe,h.name+' wakes '+l.hero.name)}
 for(const l of wokenBy(every,h)){
  reverse++;
  assert.equal(crate.get(l.hero.name+' '+h.name),l.maybe,h.name+' woken by '+l.hero.name)}}
assert.equal(n,crate.size);
assert.equal(reverse,n);
console.log('ok  ',n,'links among',heroes.length,'kinds of hero, all as the rules say');

const first=base.heroes[0],name=first.name,hp=first.hp===9?10:9;
let t=editHero(base,{},name,'hp',hp);
if(v2){
 const stale={triggers:{taken:{mult:[1,2]}},rules:{gold:[9],budget:100}};
 assert.deepEqual(settle(base,{...t,...stale}),t);
 assert.deepEqual(change(base,t,'rules','budget',null,100),t);
 assert.deepEqual(tuned(base,stale),base);
 assert.deepEqual(settle(base,{heroes:{[name]:{ability:'heal'}}}),{});
 const demo={...base,heroes:[{...first,tier:1,trigger:'start',side:'R',ability:'shot'}]};
 const swapped=editHero(demo,{},name,'ability','shield');
 assert.equal(target(demo,tuned(demo,swapped).heroes[0]),'self');
 assert.deepEqual(settle(demo,swapped),swapped);
 assert.deepEqual(editHero(demo,swapped,name,'side','R'),swapped);
 assert.deepEqual(editHero(demo,swapped,name,'tier',2),swapped);
 assert.deepEqual(settle(demo,{heroes:{[name]:{tier:3,hp}}}),t);
 assert.deepEqual(editHero(demo,swapped,name,'ability','shot'),{});
}else{
 t=change(base,t,'rules','reroll',null,2);
 t=change(base,t,'triggers','taken','mult',[1,1])}
assert.equal(tuned(base,t).heroes[0].hp,hp);
assert.equal(told(base,t,about,()=>'').length,v2?1:3);
assert.deepEqual(settle(base,{...t,heroes:{...t.heroes,Nobody:{hp:1}}}),t);
let undo=change(base,t,'heroes',name,'hp',first.hp);
if(!v2){
 undo=change(base,undo,'rules','reroll',null,base.reroll);
 undo=change(base,undo,'triggers','taken','mult',base.triggers.taken.mult)}
assert.deepEqual(undo,{});
const f={q:'',tiers:[],triggers:[],abilities:[],group:'none',sort:'hp',changed:false};
const context={late:{},houses:about.houses,links:()=>0,changed:()=>false};
const all=view(every,f,context)[0].heroes;
assert.equal(all.length,heroes.length);
assert(all.length>100);
assert.deepEqual(view(every,{...f,q:all[99].name},context)[0].heroes,[all[99]]);
const v=view(every,{...f,q:v2?'Robots':'Plague'},context)[0].heroes;
assert(v.length&&v.every(h=>h.ability===(v2?'ricochet':'plague'))&&v.every((h,i)=>!i||h.hp<=v[i-1].hp));
console.log('ok   arrows, values, descriptions, changes, undoing, search and sorting');
if(process.argv.includes('--model-only'))process.exit(0);

// Pick an actual opening offer so this works with any roster or order.
const {launch,open}=await import('../hand.mjs');
const page=process.argv.find(x=>x.startsWith('--page='))?.slice(7)||path.join(trial||'alchemy','out/index.html');
const b=await launch();
try{
 const g=await open(b,{page,seed:1});
 await g.step(30);
 assert.equal(g.st.gold,base.gold[0]);
 const offer=g.offers()[0].data,hero=offer.looks[0],power=offer.p===77?78:77;
 assert.deepEqual(g.errors,[]);
 await g.p.close();
 let changes=editHero(base,{},hero,'p',power);
 if(!v2)changes=change(base,changes,'rules','gold',null,[9]);
 if(v2){
  const p=await b.newPage(),errors=[];
  p.on('pageerror',e=>errors.push(e.message));
  const gallery=pathToFileURL(path.resolve(path.dirname(page),'gallery.html')).href;
  await p.goto(gallery+'#'+encodeURIComponent(hero));
  await p.waitForFunction(()=>globalThis.gallery?.now);
  assert.equal(await p.textContent('#count'),base.heroes.length+' heroes');
  assert.equal(await p.locator('#added').isVisible(),false);
  await p.fill('[data-field=p]',String(power));
  await p.press('[data-field=p]','Tab');
  assert.equal(new URL(await p.locator('#try').getAttribute('href'),gallery).hash,'#tune='+pack(changes));
  await p.click('#tab-rules');
  assert.equal(await p.locator('[data-times],[data-rule]').count(),0);
  const rows=await p.locator('#rules tr:has(.sides)').evaluateAll(rows=>rows.map(r=>Array.from(r.querySelectorAll('.sides>*'),e=>e.textContent)));
  const expected=[...Object.entries(base.triggers),...Object.entries(base.abilities)]
   .map(([k,d])=>arrows(d.sides).flatMap(([dir,to])=>[WAY[dir],label(base,ui,k,to)]));
  assert.deepEqual(rows,expected);
  assert.deepEqual(errors,[]);
  await p.close()}
 const edited=await open(b,{page,seed:1,hash:'&tune='+pack(changes)});
 await edited.step(40);
 assert.equal(edited.st.gold,v2?base.gold[0]:9);
 assert.equal(edited.offers().find(o=>o.data.looks[0]===hero)?.data.p,power);
 assert.equal(await edited.p.textContent('#tuned'),'Your numbers');
 assert.deepEqual(edited.errors,[]);
 console.log('ok   the game plays with changed numbers, and without them as shipped\nall well');
}finally{await b.close()}
