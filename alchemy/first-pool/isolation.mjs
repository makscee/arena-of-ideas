// One clean storage-enabled origin. Intercept every request, including the regular game.
import assert from 'node:assert/strict';
import path from 'node:path';
import fs from 'node:fs';
import {launch} from '../hand.mjs';

const pages=process.argv.slice(2);
assert.equal(pages.length,3,'Pass regular game, recommendation and fallback HTML paths');
const origin='https://first-pool.invalid/';
const files=new Map();
const keys=pages.map((file,i)=>{
 const gallery=path.join(path.dirname(file),'gallery.html');
 files.set(origin+i+'/play.html',file);
 files.set(origin+i+'/gallery.html',gallery);
 return [file,gallery].map(f=>fs.readFileSync(f,'utf8').match(/KEY='(arena-[^']+)'/)[1]);
});
assert.equal(new Set(keys.flat()).size,6);
assert.deepEqual(keys[0],['arena-alchemy','arena-gallery']);
for(const [g,k] of keys.slice(1))assert.equal(g.replace('alchemy','gallery'),k);
const sort=['hp','p','links'];
const browser=await launch();
try{
 for(const fallback of [false,true]){
  const context=await browser.newContext({viewport:{width:1280,height:720}});
  await context.route('**/*',route=>{
   const f=files.get(route.request().url().split('#')[0]);
   return f?route.fulfill({path:f,contentType:'text/html'}):route.abort();
  });
  if(fallback)await context.addInitScript(()=>{
   const real=Storage.prototype.setItem;
   Storage.prototype.setItem=function(k,v){
    if(k.startsWith('arena-alchemy'))throw new DOMException('Full','QuotaExceededError');
    return real.call(this,k,v);
   };
  });
  const errors=[], p=await context.newPage(), restored=[];
  p.on('pageerror',e=>errors.push(e.message));
  for(const i of [0,1,2,2,1,0]){
   const reverse=!!restored[i];
   await p.goto(origin+i+'/play.html#hold');
   await p.waitForFunction(()=>globalThis.game?.frames>0,null,{polling:50,timeout:60000});
   const data=await p.evaluate(({reverse,i})=>{
    game.step(24);
    const before=JSON.parse(gameSetup()).save;
    if(!reverse) {
     for(let j=0;j<=i;j++){game.keys+='r';game.step(2)}
    }
    const s=game.state();
    const raw=JSON.parse(reverse?before:game.saved);
    return {seed:raw.run.seed,gold:s.gold,seen:s.units.filter(u=>u.home.startsWith('Offer')).map(u=>u.data.looks),data:raw.data,offers:raw.run.offers.map(o=>o.unit.looks)};
   },{reverse,i});
   assert.deepEqual(data.seen,data.offers);
   assert.equal(data.gold,3-i);
   if(reverse)assert.deepEqual(data,restored[i]);else restored[i]=data;
   if(fallback)await p.waitForFunction(async key=>{
    const db=await new Promise(r=>{const req=indexedDB.open(key,1);req.onsuccess=()=>r(req.result)});
    const result=await new Promise(r=>{const q=db.transaction('run').objectStore('run').get(0);q.onsuccess=()=>r(q.result)});
    db.close();return !!result&&(result===game.saved||result===JSON.parse(gameSetup()).save);
   },keys[i][0],{polling:75,timeout:15000});
   assert.equal(!!await p.evaluate(k=>localStorage.getItem(k),keys[i][0]),!fallback);
   await p.goto(origin+i+'/gallery.html');
   await p.locator('#sort option').first().waitFor({state:'attached'});
   if(!reverse)await p.selectOption('#sort',sort[i]);
   assert.equal(await p.inputValue('#sort'),sort[i]);
   assert.equal(await p.evaluate(k=>JSON.parse(localStorage.getItem(k+'-view')).sort,keys[i][1]),sort[i]);
  }
  assert.equal(new Set(restored.map(d=>d.seed)).size,3);
  assert.deepEqual(errors,[]);
  console.log(fallback?'IndexedDB':'localStorage',keys,restored.map(r=>[r.seed,r.gold]),'reverse reload passed');
  await context.close();
 }
}finally{await browser.close()}
