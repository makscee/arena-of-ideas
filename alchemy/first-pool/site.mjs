// Exercise the split site, including the gallery's real game frame and old save keys.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';
import {once} from 'node:events';

const root='alchemy/out/host', live=process.argv.includes('--live');
const expected=fs.readFileSync('alchemy/first-pool/frozen/weave-90.json','utf8');
const read=f=>fs.readFileSync(root+'/'+f,'utf8');
const home=read('index.html'), gallery=read('heroes.html');
const file=home.match(/\.\/assets\/data\.[a-f0-9]+\.gz/)[0];
const data=JSON.parse(gunzipSync(fs.readFileSync(root+'/'+file)));
assert.equal(data.content,expected);
assert.equal(data.trial,2);
assert.equal(JSON.parse(data.tower).fingerprint,'b466ccaca3042598');
assert(!Object.hasOwn(data,'examples'));
assert(!home.includes('Playtest'));
const gameKey='arena-alchemy-v2-'+data.data, galleryKey='arena-gallery-v2-'+data.data;
assert(home.includes(`KEY='${gameKey}'`));
assert(gallery.includes(`KEY='${galleryKey}'`));

const browser=await launch();
const server=live?null:serve(root,0);
try{
  if(server)await once(server,'listening');
  const url=live?'https://arena.makscee.ru/':`http://127.0.0.1:${server.address().port}/`;
  const page=await browser.newPage({viewport:{width:1280,height:720}});
  const errors=[];
  page.on('pageerror',err=>errors.push(err.message));
  page.on('response',r=>{if(r.status()>=400)errors.push(r.status()+' '+r.url())});
  await page.addInitScript(()=>{
    if(localStorage.getItem('arena-alchemy')===null){
      localStorage.setItem('arena-alchemy','old run');
      localStorage.setItem('arena-gallery','old edits');
    }
  });
  async function shop(){
    await page.goto(url+'#hold');
    await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:60000});
    return page.evaluate(()=>{
      game.step(30);
      const {content,tower,save}=JSON.parse(gameSetup());
      return {content,fingerprint:JSON.parse(tower).fingerprint,save,gold:game.state().gold};
    });
  }
  const first=await shop();
  assert.equal(first.content,expected);
  assert.equal(first.fingerprint,'b466ccaca3042598');
  assert(!first.save);
  const saved=await page.evaluate(key=>{
    game.keys+='r';game.step(8);
    return localStorage.getItem(key);
  },gameKey);
  assert(saved);
  await page.goto(url+'heroes');
  await page.waitForFunction(()=>globalThis.gallery?.now);
  assert.equal(await page.textContent('#count'),'90 heroes');
  assert.deepEqual(await page.evaluate(()=>gallery.now),JSON.parse(expected));
  assert.equal(await page.locator('#play').getAttribute('href'),'/');
  const frame=await page.locator('#shelf').elementHandle().then(el=>el.contentFrame());
  await frame.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:60000});
  assert.equal(frame.url(),url+'#show');
  await page.selectOption('#sort','hp');
  assert.equal(await page.evaluate(k=>JSON.parse(localStorage.getItem(k+'-view')).sort,galleryKey),'hp');
  const resumed=await shop();
  assert.equal(resumed.save,saved);
  assert.equal(resumed.gold,first.gold-1);
  assert.deepEqual(await page.evaluate(()=>[localStorage.getItem('arena-alchemy'),localStorage.getItem('arena-gallery')]),['old run','old edits']);
  assert.deepEqual(errors,[]);
  console.log(url,'90 heroes, matching tower, gallery frame, reroll and resume, legacy saves intact');
}finally{
  server?.close();
  await browser.close();
}
