// End-to-end checks for the optional, isolated expansion build.
// ALCHEMY_TRIAL=... node alchemy/trial.mjs [--gallery] [--shots=directory] [--verify-seals=file] [key...]
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import {launch,open} from './hand.mjs';

const root=process.env.ALCHEMY_TRIAL;
assert(root,'Set ALCHEMY_TRIAL to the private build folder');
const page=path.join(root,'out/play.html'), gallery=path.join(root,'out/gallery.html');
const load=f=>JSON.parse(fs.readFileSync(f));
const saved=load(path.join(root,'examples.json')), index=load(path.join(root,'index.json'));
const content=load(path.join(root,'content.json'));
const orig=load(new URL('../crates/arena_alchemy/content.json',import.meta.url));
const added=content.heroes.slice(orig.heroes.length).map(h=>h.name);
assert.deepEqual(content.heroes.slice(0,orig.heroes.length),orig.heroes);
assert.equal(content.budget,10);
assert(fs.readFileSync(page,'utf8').includes("KEY='arena-alchemy-trial'"));
const args=process.argv.slice(2),keys=args.filter(x=>!x.startsWith('--'));
const capture=args.find(s=>s.startsWith('--shots='))?.slice(8);
if(capture)fs.mkdirSync(capture,{recursive:true});
// Optional native reference. These outcomes never enter the playable file.
const reference=args.find(s=>s.startsWith('--verify-seals='))?.split('=').slice(1).join('=');
const expected=reference?fs.readFileSync(reference,'utf8').trim().split(/\r?\n/).map(s=>JSON.parse(s)):null;
const b=await launch();
// Same storage restrictions as the private file viewer. The response is
// fulfilled from disk so the test cannot send a run or contact the network.
async function isolated(){
 const p=await b.newPage({viewport:{width:1366,height:810}});
 const errors=[];
 p.on('pageerror',err=>errors.push(err.message));
 const url='https://arena.invalid/';
 const files=new Map([['play.html',page],['gallery.html',gallery]]);
 await p.route('**/*',route=>{
   const f=files.get(route.request().url().slice(url.length));
   if(!f)return route.abort();
   return route.fulfill({path:f,contentType:'text/html; charset=utf-8',
     headers:{'Content-Security-Policy':'sandbox allow-scripts allow-popups allow-forms'}});
 });
 const row=index.find(q=>q.kind==='fusion')||index.at(-1);
 await p.goto(url+'play.html#seed='+row.seed+'&try='+row.key);
 await p.waitForFunction(f=>globalThis.game?.state?.()?.floor===f,row.before.floor,{timeout:60000});
 assert.equal(await p.evaluate(()=>game.state().gold),row.before.gold);
 await p.goto(url+'gallery.html');
 await p.waitForFunction(()=>document.querySelector('#cast').readyState>=2);
 const frame=await (await p.locator('#shelf').elementHandle()).contentFrame();
 await frame.waitForFunction(n=>globalThis.game?.state?.()?.units?.length===n,added.length,{timeout:60000});
 await p.locator('#added').click();
 await frame.waitForFunction(n=>globalThis.game?.state?.()?.units?.length===n,content.heroes.length,{timeout:60000});
 assert.deepEqual(errors,[]);
 await p.close();
 console.log('ok private viewer, saved shop and embedded gallery with no storage or external files');
}
async function exchange(h,key,j,row){
 const to=j+1,unit=h.place(j),rest=h.row().filter(u=>u.id!==unit.id);
 const x=to===rest.length?rest.at(-1).at[0]-95:(rest[to-1].at[0]+rest[to].at[0])/2;
 const y=h.st.start[1]-8, slot='Slot('+to+')';
 await h.drag(unit.at,[Math.max(58,x),y]);
 for(let i=0;i<40&&h.st.aim!==slot;i++){
  const current=+(/Slot\((\d+)\)/.exec(h.st.aim)?.[1]??to);
  const step=current<to?-16:current>to?16:(i%2?1:-1)*7*(i+1);
  await h.run(h.path([Math.max(40,Math.min(h.st.start[0],h.at[0]+step)),y],3,1));
 }
 assert.equal(h.st.aim,slot,key);await h.drop();await h.step(70);
 const after=row.slice();[after[j],after[to]]=[after[to],after[j]];
 assert.deepEqual(h.row().map(u=>u.data.looks),after,key);
 assert.deepEqual(h.st.bad,[],key);assert.deepEqual(h.errors,[]);
 assert(!h.st.opponent,key+' still hidden');
}
async function tryOrder(entry){
 const key=entry.key, index=entry.switch, row=entry.before.team;
 const h=await open(b,{page,seed:entry.seed,hash:'&try='+key});
 try{
  await h.step(65);
  assert(index>0&&row[index].trigger==='asummon'&&row[index+1].trigger==='asummon');
  await exchange(h,key,index,row.map(u=>u.names));
  if(capture)await h.shot(path.join(capture,key+'-moved.png'));
  await h.click(h.st.start);
  for(let i=0;i<60&&!h.st.playing;i++)await h.step(2);
  assert(h.st.fighting && h.st.playing,key);
  await h.click(h.st.skip);
  for(let i=0;i<8&&!h.st.done;i++)await h.step(20);
  assert(h.st.done,key+' reordered team fights');
  assert.deepEqual(h.st.bad,[],key+' reordered team');
  assert.deepEqual(h.errors,[]);
  console.log('ok played',key,'in the other order');
 }finally{await h.p.close()}
}
async function finishSeal(h,key,test){
 const label=[key,test.trigger,test.moved?'moved':'original'].join(' ');
 await h.click(h.st.start);
 for(let i=0;i<60&&!h.st.playing;i++)await h.step(2);
 assert(h.st.fighting && h.st.playing,label);
 await h.click(h.st.skip);
 for(let i=0;i<12&&!h.st.done;i++)await h.step(20);
 assert(h.st.done,label+' tally');await h.step(45);
 await h.click(h.st.onward);await h.step(115);
 assert(!h.st.fighting,label);
 for(const k of ['lives','floor','over'])assert.equal(h.st[k],test[k],label+' '+k);
 assert.deepEqual(h.st.bad,[],label);assert.deepEqual(h.errors,[],label);
 assert.equal(await h.p.evaluate(()=>localStorage.getItem('arena-alchemy-trial')),null,label);
 console.log('ok native and playable',label,'floor',h.st.floor,'lives',h.st.lives);
}
async function trySeals(key){
 const {choice:q}=load(path.join(root,'seals/selected.json')).picks.find(item=>item.key===key);
 const locked=expected?.filter(item=>item.key===key&&item.seed===q.seed);
 if(expected){assert.equal(locked.length,1,key);assert.equal(locked[0].cases.length,4,key)}
 for(let swap=0;swap<2;swap++)for(const moved of expected?[false,true]:[true]){
  const h=await open(b,{page,seed:q.seed,hash:'&try='+key});
  const teams=()=>h.row().map(u=>u.data.looks);
  const checkChoice=()=>{
    const u=h.place(q.owner).data;
    assert.equal(u.trigger,q.triggers[swap],key);
    assert.deepEqual(u.nodes.map(({ability,dir,key,level,parent})=>({ability,dir,key,level,parent})),q.nodes,key);
    assert(!h.st.opponent,key);
  };
  try{
   await h.step(65);
   assert(h.st.legal.some(a=>a.Fuse?.from===q.from&&a.Fuse?.into===q.into),key);
   const id=h.place(q.into).id;
   await h.drag(h.place(q.from).at,()=>h.unit(id).sky);
   for(let i=0;i<24&&h.st.aim!=='Fuse("'+id+'")';i++)await h.run(h.path(h.unit(id).sky,3,1));
   assert.equal(h.st.aim,'Fuse("'+id+'")',key);await h.drop();await h.step(70);
   for(let i=0;i<15&&!h.st.open;i++)await h.step(8);
   assert(h.st.open,key);
   if(swap){await h.click(h.unit(h.st.merge).tiles.find(t=>t.key==='r').at);await h.step(48)}
   if(capture&&moved)await h.shot(path.join(capture,key+'-option-'+swap+'.png'));
   await h.click(h.st.seal);await h.step(70);
   assert(!h.st.open,key);assert.deepEqual(teams(),q.team,key);checkChoice();
   if(moved){
    if(capture)await h.shot(path.join(capture,key+'-kept-'+swap+'.png'));
    await exchange(h,key,q.swap,q.team);checkChoice();
    if(capture)await h.shot(path.join(capture,key+'-moved-'+swap+'.png'));
   }
   if(expected){
    const choices=locked[0].cases.filter(c=>c.trigger===q.triggers[swap]&&c.moved===moved);
    assert.equal(choices.length,1,key);
    await finishSeal(h,key,choices[0]);
   }else console.log('ok played',key,q.triggers[swap],'in both layouts');
  }finally{await h.p.close()}
 }
}
try{
 for(const key of (keys.length ? keys : Object.keys(saved))){
   const {run:r,best}=saved[key],entry=index.find(q=>q.key===key);
   assert.equal(entry.seed,r.seed);
   const h=await open(b,{page,seed:r.seed,hash:'&try='+key});
   try{
    await h.step(65);
    const st=h.st;
    assert.equal(st.floor,r.floor,key);
    assert.equal(st.gold,r.gold,key);
    assert.equal(st.lives,r.lives,key);
    assert.equal(st.record,best.hit,key);
    assert.deepEqual(h.row().map(u=>u.data.looks),r.team.map(u=>u.looks),key);
    assert.deepEqual(h.offers().map(u=>u.data.looks),r.offers.filter(Boolean).map(o=>o.unit.looks),key);
    assert.equal(st.units.length,r.team.length+r.bench.filter(Boolean).length+r.offers.filter(Boolean).length,key);
    assert(!st.fighting && !st.over && !st.opponent,key);
    for(const action of st.legal){
     if(!action.Fuse)continue;
     const get=i=>i>=100?r.bench[i-100]:r.team[i];
     assert(get(action.Fuse.from).battles>0 && get(action.Fuse.into).battles>0);
    }
    assert.deepEqual(st.bad,[],key+' shop text');
    if(capture)await h.shot(path.join(capture,key+'.png'));
    if(entry.kind==='ready'){
     await h.click(st.start);
     for(let i=0;i<60&&!h.st.playing;i++)await h.step(2);
     assert(h.st.fighting && h.st.playing,key);
     await h.step(20);
     if(capture)await h.shot(path.join(capture,key+'-battle.png'));
     await h.click(h.st.skip);
     for(let i=0;i<8&&!h.st.done;i++)await h.step(20);
     await h.step(15);
     assert(h.st.done,key+' fight plays through');
     assert.deepEqual(h.st.bad,[],key+' final frame');
    }
    assert.equal(await h.p.evaluate(()=>localStorage.getItem('arena-alchemy-trial')),null);
    assert.equal(await h.p.evaluate(()=>localStorage.getItem('arena-alchemy')),null);
    assert.deepEqual(h.errors,[]);
    console.log('ok',key,'floor',r.floor,'gold',r.gold);
    if(key.startsWith('seal-'))await trySeals(key);
    if(key.startsWith('order-'))await tryOrder(entry);
   }finally{await h.p.close()}
 }
 if(args.includes('--isolated'))await isolated();
 if(args.includes('--gallery')){
  assert(fs.readFileSync(gallery,'utf8').includes("KEY='arena-gallery-trial'"));
  const p=await b.newPage({viewport:{width:1440,height:910}}),errors=[];
  p.on('pageerror',e=>errors.push(e.message));
  p.on('console',m=>{if(/panick/.test(m.text()))errors.push(m.text().slice(0,250))});
  await p.goto(pathToFileURL(gallery).href);
  await p.waitForFunction(()=>document.querySelector('#cast').readyState>=2);
  assert.equal(await p.locator('#count').innerText(),added.length+' of '+content.heroes.length);
  assert.equal(await p.locator('#added').getAttribute('aria-pressed'),'true');
  const film=p.locator('#cast');
  const [w,h]=await film.evaluate(v=>[v.videoWidth,v.videoHeight]);
  assert.equal(h,w/8*Math.ceil((content.heroes.length+2)/8));
  const expectedPlay=args.find(s=>s.startsWith('--play-url='))?.slice(11)||'play.html';
  assert.equal(await p.locator('#play').getAttribute('href'),expectedPlay);
  const frame=await (await p.locator('#shelf').elementHandle()).contentFrame();
  assert(frame);
  await frame.waitForFunction(n=>globalThis.game?.state?.()?.units?.length===n,added.length,{timeout:60000});
  if(capture)await p.screenshot({path:path.join(capture,'gallery.png')});
  await p.locator('#added').click();
  assert.equal(await p.locator('#count').innerText(),content.heroes.length+' heroes');
  await p.locator('#added').click();
  for(const name of added){
   await p.goto(pathToFileURL(gallery).href+'#'+encodeURIComponent(name));
   await p.locator(`aside canvas[data-look="${name}"]`).waitFor({state:'attached'});
  }
  await p.setViewportSize({width:390,height:844});
  await p.waitForFunction(()=>document.documentElement.scrollWidth<=innerWidth+2,null,{timeout:5000});
  if(capture)await p.screenshot({path:path.join(capture,'gallery-mobile.png')});
  assert.deepEqual(errors,[]);
  console.log('ok gallery',added.length,'new heroes, all portraits, roster switch and direct links');
  await p.close();
 }
} finally{await b.close()}
