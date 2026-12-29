// End-to-end checks for the optional, isolated expansion build.
// ALCHEMY_TRIAL=... node alchemy/trial.mjs [--gallery] [--shots=directory] [key...]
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
  assert.equal(await p.locator('#play').getAttribute('href'),'play.html');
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
