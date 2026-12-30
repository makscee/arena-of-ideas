// Feed real, excluded phone gestures into an independent memory fixture.
// This never enables counting in the seeded page.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { launch } from '../hand.mjs';
import { serve } from '../serve.mjs';
import { collector, observe } from './measure.mjs';

const content = JSON.parse(readFileSync(new URL('../second-playtest/frozen/second-90.json',import.meta.url)));
const storage = new Map();
let serial = 0;
const meter = collector({storage:{getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v)},
  random:() => ++serial, now:() => 0, key:'fixture'});
meter.allow(true);
meter.emit('visit');
const sample = observe(content,meter.emit);
const server = serve('target/offline-review/candidate',0);
const browser = await launch();
try {
  const page = await browser.newPage({viewport:{width:844,height:390}, isMobile:true,hasTouch:true});
  const cdp = await page.context().newCDPSession(page);
  await page.goto('http://127.0.0.1:'+server.address().port+'/#seed=4954&hold');
  await page.waitForFunction(()=>globalThis.game?.frames>0,null,{polling:50});
  const box = await page.locator('#stage').boundingBox();
  let s;
  const unit = home => s.units.find(u => u.home === home);
  async function step(n) {
    while (n > 10) { await page.evaluate(()=>game.step(10)); n-=10; }
    s = await page.evaluate(n=>{game.step(n);return game.state()},n);
    sample(s, s.fighting ? await page.evaluate(()=>game.saved) : null);
    if (!s.fighting) assert(!s.units.some(u=>u.home.startsWith('Foe')));
  }
  async function touch(type,at) {
    await cdp.send('Input.dispatchTouchEvent',{type:'touch'+type,touchPoints:at?
      [{x:box.x+at[0]*box.width/1280,y:box.y+at[1]*box.height/720,id:1}]:[]});
  }
  async function tap(at,n) { await touch('Start',at); await touch('End'); await step(n); }
  async function drag(from,to) {
    await touch('Start',from); await touch('Move',to); await step(12);
  }
  async function drop() { await touch('End'); await step(1); await step(84); }
  async function fight() {
    await tap(s.start,85);
    assert(s.playing);
    await tap(s.skip,120);
    assert(s.done);
    await tap(s.onward,100);
  }
  await step(80);
  const first = unit('Offer(0)');
  assert.equal(first.data.looks[0],'Bolla');
  await drag(first.tiles[1].at,[465,405]);
  assert.match(s.held,/^Unit/);
  await drop();
  await fight();
  assert.equal(unit('Offer(0)').data.looks[0],'Keeper');
  await drag(unit('Offer(0)').at,[145,420]);
  await drop();
  assert(!s.legal.some(a=>a.Fuse));
  const shield = () => unit('Row(1)').tiles[1].at;
  await drag(shield(),[400,100]);
  assert.match(s.held,/^Tile/);
  const left = s.whom.indexOf('start:ally');
  assert(left >= 0);
  await touch('Move',s.places[left]); await step(15);
  await drop();
  assert.equal(unit('Row(1)').data.nodes[0].dir,'L');
  await fight();
  assert(await page.evaluate(()=>game.trace.events.some(e=>e.type==='node' && e.unit==='A2' &&
    e.ability==='shield' && e.targets.some(t=>t.unit==='A1' && t.shield===4))));
  for (const decision of ['cancel','seal']) {
    assert(s.legal.some(a=>a.Fuse));
    await drag(unit('Row(1)').at,unit('Row(0)').sky);
    assert.match(s.aim,/^Fuse/);
    await drop();
    assert(s.open);
    await tap(s[decision],80);
    assert(!s.open);
  }
  assert.equal(await page.evaluate(()=>Object.keys(localStorage).filter(k=>k.startsWith('review213')).length),0);
  const {counts,events} = meter.report();
  for (const [k,v] of Object.entries({buy:2,shop:3,move:1,moveAttempt:1,fight:2,result:2,
    fusionAttempt:2,fusionCancel:1,fusion:1})) assert.equal(counts[k],v,k);
  assert.deepEqual(events.find(e=>e.kind==='move').team.map(u=>u.names[0]),['Bolla','Keeper']);
  console.log(JSON.stringify({source:'Excluded touch fixture only · second-90 · 9d9eab033',
    counts, layout:events.find(e=>e.kind==='move').team},null,2));
} finally {
  await browser.close();
  server.close();
}
