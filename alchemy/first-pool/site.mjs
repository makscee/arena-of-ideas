// Exercise the split site, including the gallery's real game frame and old save keys.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';
import {once} from 'node:events';

const root='alchemy/out/host', live=process.argv.includes('--live');
const second=process.argv.includes('--second');
const version=second?3:2;
const roster=second?'alchemy/second-playtest/frozen/second-90.json':'alchemy/first-pool/frozen/weave-90.json';
const expected=fs.readFileSync(roster,'utf8');
const fingerprint=second?'f2d589f189341ef5':'b466ccaca3042598';
const read=f=>fs.readFileSync(root+'/'+f,'utf8');
const home=read('index.html'), gallery=read('heroes.html');
const file=home.match(/\.\/assets\/data\.[a-f0-9]+\.gz/)[0];
const data=JSON.parse(gunzipSync(fs.readFileSync(root+'/'+file)));
assert.equal(data.content,expected);
assert.equal(data.trial,version);
assert.equal(JSON.parse(data.tower).fingerprint,fingerprint);
assert(!Object.hasOwn(data,'examples'));
assert(!home.includes('Playtest'));
const gameKey='arena-alchemy-v'+version+'-'+data.data, galleryKey='arena-gallery-v'+version+'-'+data.data;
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
    // Count work, not wall-clock time, so a busy test machine is fine.
    window.links=0;
    const gl=WebGL2RenderingContext.prototype,link=gl.linkProgram;
    gl.linkProgram=function(...args){window.links++;return link.apply(this,args)};
    window.progressValues=[];
    new MutationObserver(changes=>{
      for(const {target} of changes)if(target.matches('#wait progress'))progressValues.push(target.value);
    }).observe(document,{subtree:true,attributes:true,attributeFilter:['value']});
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
  const [values,shopLinks]=await page.evaluate(()=>[progressValues,window.links]);
  assert(values.some(v=>v>0&&v<80),'progress during engine download');
  assert(values.some(v=>v>85&&v<100),'progress during renderer startup');
  assert.deepEqual(values,values.toSorted((a,b)=>a-b));
  assert.equal(await page.locator('#wait').count(),0);
  assert.equal(first.content,expected);
  assert.equal(first.fingerprint,fingerprint);
  assert(!first.save);
  assert.equal(first.gold,second?5:4);
  if(second)assert.equal(await page.locator('#corners button.pin:visible').count(),2);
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
  const readyLinks=await frame.evaluate(()=>window.links);
  assert(shopLinks>0&&shopLinks<readyLinks/2,'the shop must not warm the gallery roster');
  // A real wheel over the heroes must move the shelf, and the next click must
  // select the unit at its new position. Run this on the live build too.
  const box=await page.locator('#shelf').boundingBox();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
  await page.mouse.wheel(0,420);
  await frame.waitForFunction(()=>scrollY>250&&game.state()?.units.length===90);
  const target=await frame.evaluate(()=>{
    const {units,chosen}=game.state();
    const unit=units.find(u=>u.name!==chosen&&u.at[1]*game.zoom>50&&u.at[1]*game.zoom<innerHeight-50);
    return {name:unit.name,x:unit.at[0]*game.zoom,y:unit.at[1]*game.zoom};
  });
  await page.mouse.click(box.x+target.x,box.y+target.y);
  await page.waitForFunction(name=>document.querySelector('aside canvas')?.dataset.look===name,target.name);
  await page.waitForFunction(()=>document.querySelector('#cast').readyState>=2);
  // A fast jump into unseen rows must reuse prepared portraits.
  await frame.evaluate(()=>scrollTo(0,document.documentElement.scrollHeight));
  await frame.waitForFunction(n=>game.frames>n+6,await frame.evaluate(()=>game.frames));
  assert.equal(await frame.evaluate(()=>window.links),readyLinks,'no compilation during scrolling');
  await page.selectOption('#sort','hp');
  assert.equal(await page.evaluate(k=>JSON.parse(localStorage.getItem(k+'-view')).sort,galleryKey),'hp');
  if(second){
    const responder=JSON.parse(expected).heroes.find(h=>h.trigger==='eshield');
    await page.goto(url+'heroes#'+encodeURIComponent(responder.name));
    await page.waitForFunction(()=>globalThis.gallery?.now);
    assert.match(await page.locator('aside').textContent(),/An enemy gains Shield/);
    await page.goto(url+'heroes#Saboteur');
    await page.waitForFunction(()=>document.querySelector('aside h2')?.textContent==='Saboteur');
    const saboteur=await page.locator('aside').textContent();
    assert.match(saboteur,/Split Shot ↑ random enemy/);
    assert.doesNotMatch(saboteur,/last foe|Same Target to the unit hit/i);
    await page.goto(url+'heroes#Bat');
    await page.waitForFunction(()=>document.querySelector('aside h2')?.textContent==='Bat');
    const bat=await page.locator('aside').textContent();
    assert.match(bat,/An enemy gains HP/);
    assert.match(bat,/Siphon/);
    for(const [name,event,ability] of [
      ['Nurse','An ally gains a debuff','Cleanse'],
      ['Director','An ally gains a debuff','Magic Missile'],
      ['Equalizer','An enemy gains a debuff','Ricochet']
    ]){
      await page.goto(url+'heroes#'+name);
      await page.waitForFunction(hero=>document.querySelector('aside')?.textContent.includes(hero),name);
      const card=await page.locator('aside').textContent();
      assert(card.includes(event)&&card.includes(ability)&&card.includes('debuff added'),name);
    }
    await page.goto(url+'heroes#rules');
    await page.waitForFunction(()=>globalThis.gallery?.now);
    const rules=await page.locator('#rules').textContent();
    assert.match(rules,/Resets each floor/);
    assert.match(rules,/Another ally anywhere/);
    assert.doesNotMatch(rules,/Adjacent Ally Death/);
  }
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
