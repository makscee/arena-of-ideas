// The gallery against the rules: node alchemy/gallery/check.mjs
// 1. For every trigger, side and ability there is, "wakes" says what the crate says. 2. Changes add up, undo and describe themselves.
// 3. Changed numbers reach the game: a page opened with them plays with them, and keeps that run apart.
import fs from 'node:fs';import {spawnSync} from 'node:child_process';import assert from 'node:assert/strict';
import {wakes,wokenBy,tuned,change,settle,pack,told,view} from './model.mjs';import {launch,open} from '../hand.mjs';
const base=JSON.parse(fs.readFileSync((process.env.ALCHEMY_TRIAL||'crates/arena_alchemy')+'/content.json')),about=JSON.parse(fs.readFileSync('alchemy/gallery/about.json'));
const every={...base,heroes:Object.entries(base.triggers).flatMap(([trigger,t])=>Object.keys(t.sides).flatMap(side=>Object.keys(base.abilities).map(ability=>({tier:1,name:`${trigger}-${side}-${ability}`,p:1,hp:1,trigger,side,ability,level:1}))))};
const engine=process.env.ALCHEMY_ENGINE;
const r=spawnSync(engine||'cargo',engine?['links']:['run','-q','--release','--locked','-p','arena_alchemy','--bin','alchemy','--','links'],{input:JSON.stringify(every),encoding:'utf8',maxBuffer:1e8});assert.equal(r.status,0,r.stderr);
const crate=new Map(r.stdout.trim().split('\n').map(l=>{const[a,b,m]=l.split(' ');return[every.heroes[a].name+' '+every.heroes[b].name,m==='true']}));
let n=0;for(const h of every.heroes)for(const l of wakes(every,h)){n++;assert.equal(crate.get(h.name+' '+l.hero.name),l.maybe,`${h.name} wakes ${l.hero.name}`)}
assert.equal(n,crate.size);const h0=every.heroes[7];assert.equal(wokenBy(every,h0).length,[...crate.keys()].filter(k=>k.endsWith(' '+h0.name)).length);
console.log(`ok   ${n} links among ${every.heroes.length} kinds of hero, all as the rules say`);
for(const k of Object.keys(base.triggers))assert(about.triggers[k],k);for(const k of Object.keys(base.abilities))assert(about.abilities[k],k);
let t=change(base,{},'heroes','Caster','hp',9);t=change(base,t,'rules','reroll',null,2);t=change(base,t,'triggers','taken','mult',[1,1]);
assert.equal(tuned(base,t).heroes.find(h=>h.name==='Caster').hp,9);assert.equal(told(base,t,about,()=>'').length,3);assert.deepEqual(settle(base,{...t,heroes:{...t.heroes,Nobody:{hp:1}}}),t);
const was=base.heroes.find(h=>h.name==='Caster').hp;assert.deepEqual(change(base,change(base,change(base,t,'heroes','Caster','hp',was),'rules','reroll',null,base.reroll),'triggers','taken','mult',base.triggers.taken.mult),{});
const f={q:'plague',tiers:[],triggers:[],abilities:[],group:'none',sort:'hp',changed:false},v=view(base,f,{late:{},links:()=>0,changed:()=>false})[0].heroes;
assert(v.length&&v.every(h=>h.ability==='plague')&&v.every((h,i)=>!i||h.hp<=v[i-1].hp));console.log('ok   changes, undoing, search and sorting');
if(process.argv.includes('--model-only'))process.exit(0);
const page=process.argv.find(x=>x.startsWith('--page='))?.slice(7),b=await launch();
const rich=change(base,change(base,{},'rules','gold',null,[9]),'heroes','Passer','p',77);
for(let seed=1,found=false;!found;seed++){assert(seed<30);const g=await open(b,{page,seed,hash:'&tune='+pack(rich)});await g.step(40);assert.equal(g.st.gold,9);const c=g.offers().find(o=>o.data.looks[0]==='Passer');if(c){assert.equal(c.data.p,77);found=true;assert.equal(await g.p.textContent('#tuned'),'Your numbers')}assert.deepEqual(g.errors,[]);await g.p.close()}
const g=await open(b,{page,seed:1});await g.step(30);assert.equal(g.st.gold,base.gold[0]);await b.close();console.log('ok   the game plays with changed numbers, and without them as shipped\nall well');
