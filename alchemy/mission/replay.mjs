import assert from 'node:assert/strict';
import fs from 'node:fs';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {publicFight} from './history.mjs';

const dir = 'target/guest-test/';
const read = file => JSON.parse(fs.readFileSync(dir+file));
const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const errors = [];
const watch = async p => {
  p.on('pageerror', e => { errors.push(e.message); console.error(e.message.slice(0,400)); });
  // Observe the film's real engine output, not the result printed on the page.
  await p.addInitScript(() => {
    window.traces = [];
    Object.defineProperty(window,'gameTrace',{set(fn) {
      Object.defineProperty(window,'gameTrace',{value:raw=>{ traces.push(JSON.parse(raw)); fn(raw); }});
    }, configurable:true});
  });
};
const trace = p => p.evaluate(()=>traces.at(-1));
async function run(p,id) {
  const count = await p.evaluate(()=>traces.length);
  await p.locator('#'+id).tap();
  await p.waitForFunction(n=>traces.length>n,count,{timeout:15000});
  return trace(p);
}
async function ready(p) {
  await p.locator('#edit:enabled').waitFor({timeout:90000});
  return trace(p);
}
async function example() {
  const browser = await launch();
  const p = await browser.newPage(phone);
  try {
    await watch(p);
    const network = [];
    p.on('request',r=>{if(r.url().startsWith('http')) network.push(r.url())});
    await p.goto(pathToFileURL(dir+'out/example.html').href);
    const start = await ready(p);
    assert.deepEqual(start,read('trace.json'));
    const record = read('sample.json');
    if (record.rules === 3) {
      assert.deepEqual(record.a.map(u=>u.looks[0]),['Bolla','Keeper','Nurse']);
      const cleanse = start.events.find(e=>e.turn===1 && e.unit==='A3' && e.ability==='cleanse');
      assert.deepEqual([cleanse.from.a,cleanse.level,cleanse.a,cleanse.targets[0].plague,cleanse.after.A1.plague],[10,3,13,10,0]);
    }
    const edit = ()=>p.locator('#edit').tap();
    const [left,right] = [0,1].map(i=>p.locator('section').nth(i));
    const tap = (root,name)=>root.getByRole('button',{name,exact:true}).tap();
    await edit();
    await tap(left.locator('article').nth(2),'Remove');
    const without = await run(p,'run');
    assert(!without.units.some(u=>u.id==='A3'));
    assert.notDeepEqual(without,start);
    await edit();
    await right.getByLabel('HP').first().fill('47');
    const other = await run(p,'run');
    assert.equal(other.events[0].after.B1.hp,47);
    assert(!other.units.some(u=>u.id==='A3'));
    assert.deepEqual(await run(p,'reset'),start);

    for (const [side,winner] of [[left,'B'],[right,'A']]) {
      await edit();
      await tap(side,'Clear');
      const empty = await run(p,'run');
      assert.equal(empty.winner,winner);
      assert.equal(empty.turns,0);
      assert.deepEqual(await run(p,'reset'),start);
    }
    await edit();
    for (const side of [left,right]) {
      await tap(side,'Clear');
      assert.equal(await side.locator('article').count(),0);
      for (const h of ['Keeper','Bolla']) {
        await side.getByLabel('Hero',{exact:true}).selectOption(h);
        await tap(side,'Add unit');
      }
      await tap(side.locator('article').last(),'Earlier');
      const first = side.locator('article').first();
      await first.getByLabel('Power').fill('13');
      await first.getByLabel('Trigger',{exact:true}).selectOption('strike');
      await first.getByLabel('Ability 1').selectOption('shot');
      await first.getByLabel('Level').fill('7');
      await first.getByLabel('Branch & target').selectOption('-1:R');
      await first.getByLabel('Fuse from').selectOption('Keeper');
      await tap(first,'Add ability');
      await first.getByLabel('Branch & target').nth(1).selectOption('0:U');
    }
    await p.getByLabel('Fight seed').fill('4294967295');
    const branches = left.getByLabel('Branch & target');
    await branches.nth(1).selectOption('-1:R');
    await p.locator('#run').tap();
    await p.getByText(/occupied grid spot/).waitFor();
    assert.deepEqual(await trace(p),start);
    await branches.nth(1).selectOption('0:U');
    const rebuilt = await run(p,'run');
    assert.equal(rebuilt.seed,4294967295);
    for (const id of ['A1','B1']) {
      const first = rebuilt.units.find(u=>u.id===id);
      assert.equal(first.looks[0],'Bolla');
      assert.equal(first.trigger,'strike');
      assert.equal(rebuilt.events[0].after[id].p,13);
      assert.deepEqual(first.nodes.map(n=>[n.ability,n.level,n.parent,n.dir]),[['shot',7,-1,'R'],['shield',4,0,'U']]);
    }
    assert.deepEqual(await run(p,'play'),rebuilt);
    assert.deepEqual(await run(p,'reset'),start);
    assert.deepEqual(errors,[]);
    assert.deepEqual(network,[]);
    console.log('Replay OK: native trace, both sides, branches, invalid target, seed and exact reset',record.content);
  } catch (e) {
    console.error(await p.locator('body').innerText().then(s=>s.slice(0,600)));
    throw e;
  } finally { await browser.close(); }
}

export async function history(guest, returned, counts) {
  const context = guest.context(), browser = context.browser();
  const before = await context.storageState({indexedDB:true}), totals = counts.report();
  const requests = [];
  const record = r => {if(r.url().startsWith('http')) requests.push([r.method(),r.url()])};
  context.on('request',record);
  const url = new URL(guest.url()).origin;
  await guest.locator('#history').tap();
  await guest.locator('#which').selectOption('attack');
  const rows = guest.locator('#battles article');
  await rows.first().waitFor();
  assert.equal(await rows.count(),6);
  await guest.locator('#which').selectOption('defense');
  assert.equal(await rows.count(),1);
  assert.match(await rows.innerText(),new RegExp('Guest '+returned.defense.attacker+' took floor 6'));
  const link = await rows.locator('a').first().getAttribute('href');
  assert.match(link,/^\/replay\/[a-f0-9]{36}$/);
  await guest.evaluate(()=>Object.defineProperty(navigator,'clipboard',{value:{writeText:s=>window.copied=s}}));
  await rows.getByText('Copy link').tap();
  assert.equal(await guest.evaluate(()=>window.copied),url+link);
  const anon = await browser.newContext(phone);
  try {
    assert.equal((await anon.request.get(url+'/guest/history')).status(),403);
    assert.equal((await anon.request.get(url+'/replay/1')).status(),404);
    const p = await anon.newPage();
    await watch(p);
    p.on('request',record);
    const response = await p.goto(url+link);
    assert(!response.headers()['set-cookie']);
    // The full player exceeds Chromium's response inspection cache.
    const html = await (await anon.request.get(url+link)).text();
    const payload = JSON.parse(html.match(/const original = (\{.*\});/)[1]);
    assert.deepEqual(payload,publicFight(returned.defense));
    assert.doesNotMatch(html,/\/guest|\/test-count|localStorage|indexedDB|document\.cookie/);
    const original = await ready(p);
    assert.equal(original.winner,returned.defense.winner);
    await p.locator('#edit').tap();
    await p.locator('article').first().getByLabel('HP').fill('301');
    assert.equal((await run(p,'run')).events[0].after.A1.hp,301);
    assert.deepEqual(await run(p,'reset'),original);
    assert.deepEqual(await anon.storageState({indexedDB:true}),{cookies:[],origins:[]});
    assert.deepEqual(requests,[['GET',url+'/guest/history'],['GET',url+link]]);
    const download = guest.waitForEvent('download');
    await rows.getByText('Save replay').tap();
    assert.equal(fs.readFileSync(await (await download).path(),'utf8'),html);
    fs.writeFileSync(dir+'out/shared.html',html);
  } finally {
    await anon.close();
    context.off('request',record);
    await guest.locator('#records').getByText('Close').tap();
  }
  assert.deepEqual(await context.storageState({indexedDB:true}),before);
  assert.deepEqual(counts.report(),totals);
  assert.deepEqual(errors,[]);
  console.log('History OK: 6 attacks, 1 defense, anonymous public replay, zero writes');
}
if (import.meta.main) await example();
