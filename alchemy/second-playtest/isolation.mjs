// Run from the repo root, passing the v1 (rollback-37 or its site), v2 and v3
// host directories in that order. Each page sees the same origin and storage.
// Route the exact site files, including the gallery's /#show game frame.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {gunzipSync} from 'node:zlib';
import {launch} from '../hand.mjs';

const origin='https://arena-isolation.invalid/';
const type={'.html':'text/html; charset=utf-8','.js':'text/javascript','.gz':'application/octet-stream'};

function release(folder,i){
 const root=fs.existsSync(path.join(folder,'index.html'))?folder:path.join(folder,'site');
 const html=name=>fs.readFileSync(path.join(root,name),'utf8');
 const home=html('index.html'), gallery=html('heroes.html');
 const asset=home.match(/\.\/assets\/data\.[\da-f]+\.gz/)[0];
 const data=JSON.parse(gunzipSync(fs.readFileSync(path.join(root,asset))));
 const v=i+1, content=JSON.parse(data.content);
 assert.equal(content.rules_version??1,v,`Wrong roster in ${root}`);
 assert.equal(JSON.parse(data.tower).rules_version??1,v,`Wrong tower in ${root}`);
 assert.equal(data.trial??1,v);
 assert.equal(content.heroes.length,v===1?37:90);
 const suffix=v===1?'':'-v'+v+'-'+data.data;
 const gameKey='arena-alchemy'+suffix, galleryKey='arena-gallery'+suffix;
 assert(home.includes(`KEY='${gameKey}'`));
 assert(gallery.includes(`KEY='${galleryKey}'`));
 return {root,v,content,gameKey,galleryKey,hash:data.data,sort:['hp','p','links'][i],save:null};
}

async function persisted(page,slot,fallback){
 // Wait for the full backend handoff, including deletion of stale data.
 await page.waitForFunction(async ({key,raw,fallback})=>{
  const small=localStorage.getItem(key);
  if(small!==(fallback?null:raw))return false;
  const db=await new Promise((ok,no)=>{
   const q=indexedDB.open(key,1);
   q.onsuccess=()=>ok(q.result);
   q.onerror=()=>no(q.error);
  });
  try{
   const stored=await new Promise((ok,no)=>{
    const q=db.transaction('run').objectStore('run').get(0);
    q.onsuccess=()=>ok(q.result);
    q.onerror=()=>no(q.error);
   });
   return stored===(fallback?raw:undefined);
  }finally{db.close()}
 },{key:slot.gameKey,raw:slot.save,fallback},{polling:100,timeout:15000});
}

async function visit(context,slot,phase){
 const {root,gameKey,galleryKey,hash,v,sort,content}=slot;
 const page=await context.newPage(), errors=[];
 try{
  page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',async route=>{
   const url=new URL(route.request().url()), p=url.pathname;
   const file=p==='/'?'index.html':p==='/heroes'?'heroes.html':
    /^\/assets\/[\w.-]+$/.test(p)?p.slice(1):null;
   if(url.origin+'/'!==origin||!file){
    errors.push('Unexpected request '+url);
    return route.abort();
   }
   await route.fulfill({path:path.join(root,file),contentType:type[path.extname(file)]});
  });
  if(phase==='overflow')await page.addInitScript(key=>{
   const real=Storage.prototype.setItem;
   Storage.prototype.setItem=function(k,value){
    if(k===key)throw new DOMException('Full','QuotaExceededError');
    return real.call(this,k,value);
   };
  },gameKey);
  await page.goto(origin+'#hold',{timeout:90000});
  await page.waitForFunction(()=>globalThis.game?.frames>0,null,{polling:75,timeout:90000});
  const resumed=await page.evaluate(()=>{
   game.step(32);
   const {save,data}=JSON.parse(gameSetup()), frame=game.state();
   return {save,data,gold:frame.gold,offers:frame.units.filter(u=>u.home.startsWith('Offer'))
    .sort((a,b)=>a.home.localeCompare(b.home)).map(u=>u.data.looks)};
  });
  assert.equal(resumed.data,hash);
  assert.equal(resumed.save,slot.save,`v${v} resumed wrong save at ${phase}`);
  const previous=slot.save&&JSON.parse(slot.save).run;
  assert.equal(resumed.gold,previous?.gold??content.gold[0]);
  if(previous){
   assert.deepEqual(resumed.offers,previous.offers.map(o=>o.unit.looks));
   await persisted(page,slot,phase==='recover');
  }
  if(phase!=='reopen'){
   // Change the real run on each transition to catch obsolete copies.
   await page.keyboard.press('r');
   const [save,gold]=await page.evaluate(()=>{game.step(32);return [game.saved,game.state().gold]});
   const saved=JSON.parse(save);
   assert.equal(saved.data,hash);
   assert.equal(gold,resumed.gold-content.reroll);
   assert.equal(saved.run.gold,gold);
   if(previous)assert.equal(saved.run.seed,previous.seed);
   slot.save=save;
   await persisted(page,slot,phase==='overflow');
  }

  if(phase==='create'||phase==='reopen'){
   await page.goto(origin+'heroes',{timeout:90000});
   await page.waitForFunction(()=>globalThis.gallery?.now);
   assert.deepEqual(await page.evaluate(()=>gallery.now),content);
   if(phase==='create')await page.selectOption('#sort',sort);
   assert.equal(await page.inputValue('#sort'),sort);
   assert.equal(await page.evaluate(k=>JSON.parse(localStorage.getItem(k+'-view')).sort,galleryKey),sort);
   const frame=await page.locator('#shelf').elementHandle().then(el=>el.contentFrame());
   await frame.waitForFunction(()=>globalThis.game?.frames>0,null,{polling:75,timeout:90000});
   assert.equal(frame.url(),origin+'#show');
   assert.equal(await page.evaluate(key=>localStorage.getItem(key),gameKey),slot.save);
  }
  assert.deepEqual(errors,[]);
  console.log(phase,gameKey,'gold',JSON.parse(slot.save).run.gold);
 }finally{await page.close()}
}

export async function isolation(folders){
 const slots=folders.map(release), reversed=[...slots].reverse();
 assert.equal(new Set(slots.flatMap(s=>[s.gameKey,s.galleryKey])).size,slots.length*2);
 const browser=await launch();
 try{
  const context=await browser.newContext({viewport:{width:1280,height:720},serviceWorkers:'block'});
  for(const slot of slots)await visit(context,slot,'create');
  // Reverse order for all reloads. Resume each run locally, force a newer
  // save to IndexedDB, resume it with room again, then reopen the local copy.
  for(const phase of ['overflow','recover','reopen']){
   for(const slot of reversed)await visit(context,slot,phase);
  }
  await context.close();
  console.log('Isolated runs and gallery preferences verified for',slots.map(s=>'v'+s.v).join(', '));
 }finally{await browser.close()}
}

if(import.meta.url===pathToFileURL(process.argv[1]||'').href){
 const folders=process.argv.slice(2);
 assert.equal(folders.length,3,'Pass v1, v2 and v3 host directories in order');
 await isolation(folders);
}
