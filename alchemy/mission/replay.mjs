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
  p.setDefaultTimeout(5000);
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
    const [left,right] = ['a','b'].map(i=>p.locator('#team-'+i));
    const tap = (root,name)=>root.getByRole('button',{name,exact:true}).tap();
    const choice = text=>p.locator('#choices button').filter({hasText:text}).first().tap();
    const press = id=>p.locator('#'+id).tap();
    const tile = name=>tap(p.locator('#space'),name);
    const arrow = name=>p.locator('#space .arrow[aria-label^="Move '+name+' ·"]').first().tap();
    const plus = dir=>p.locator('#space .add[aria-label*="· '+dir+' ·"]').tap();
    const number = async value=>{
      await p.locator('.num input').fill(String(value));
      await press('choices .apply');
    };
    const find = async name=>{
      await p.locator('#search').fill(name);
      await choice(name);
    };
    await edit();
    await tap(left,'Nurse');
    await choice('Remove');
    const without = await run(p,'run');
    assert(!without.units.some(u=>u.id==='A3'));
    assert.notDeepEqual(without,start);
    await edit();
    await right.locator('.stats button:last-child').first().tap();
    await number(47);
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
        await tap(side,'+ Unit');
        await find(h);
      }
      await tap(side,'Bolla');
      await choice('Earlier');
      const first=side.locator('article').first();
      await first.locator('.stats button').first().tap();
      await number(13);
      await choice('Change trigger');
      await find('Strike');
      await tile('Grow');
      await choice('Change ability');
      await find('Magic Missile');
      await press('space .level');
      await number(7);
      await arrow('Magic Missile');
      await choice('Right');
      await plus('Up');
      await choice('Fuse from hero');
      await find('Keeper');
      await press('teams');
    }
    await press('seed');
    await number(4294967295);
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
    // Build the approved fork on a portrait phone. Two teal abilities, an
    // extra branch, and two copies of Shield must all reach the real engine.
    await p.setViewportSize({width:390,height:844});
    await edit();
    await tap(left.locator('article').last(),'Cleanse');
    await plus('Left');await find('Shield');
    await plus('Up');await find('Vitality');
    await tile('Cleanse');await plus('Right');await find('Magic Missile');
    await arrow('Shield');await choice('Same target');
    await press('undo');
    await arrow('Shield');await choice('Swap with Magic Missile');
    await press('undo');
    await tile('Cleanse');await plus('Up');await find('Shield');
    // The top Shield's left cell is occupied by Vitality.
    assert.equal(await p.locator('#choices button').filter({hasText:'Blocked'}).count(),1);
    await tile('Cleanse');await arrow('Magic Missile');
    await choice('Change target');await choice('Front enemy');
    await p.locator('#space .root').tap();await choice('Change trigger');await find('Battle Start');
    const fork=await run(p,'run');
    const nurse=fork.units.find(u=>u.id==='A3');
    assert.deepEqual(nurse.spots,[[0,-1],[-1,-1],[-1,-2],[1,-1],[0,-2]]);
    assert.equal(nurse.nodes.length,5);
    const shot=fork.events.find(e=>e.unit==='A3'&&e.ability==='shot');
    assert.match(shot.targets[0].unit,/^B/);
    assert.deepEqual(await run(p,'play'),fork);
    await edit();
    await tap(left.locator('article').last(),'Cleanse');
    await arrow('Magic Missile');await choice('Change target');await choice('Self');
    const self=await run(p,'run');
    assert.equal(self.events.find(e=>e.unit==='A3'&&e.ability==='shot').targets[0].unit,'A3');
    await edit();
    await tap(left.locator('article').last(),'Cleanse');
    await choice('Remove branch');
    await press('cancel');
    assert.deepEqual(await run(p,'play'),self);
    assert.deepEqual(await run(p,'reset'),start);
    assert.deepEqual(errors,[]);
    assert.deepEqual(network,[]);
    console.log('Replay OK: native trace, both sides, forks, swaps, repeated colours, overrides, seed and exact reset',record.content);
  } catch (e) {
    console.error(await p.locator('body').innerText().then(s=>s.slice(0,600)));
    throw e;
  } finally { await browser.close(); }
}

export async function checkReplay(anon,url,fight,record) {
  const p = await anon.newPage();
  await watch(p);
  if (record) p.on('request',record);
  const response = await p.goto(url);
  assert(!response.headers()['set-cookie']);
  // The full player exceeds Chromium's response inspection cache.
  const html = await (await anon.request.get(url)).text();
  const payload = JSON.parse(html.match(/const original = (\{.*\});/)[1]);
  assert.deepEqual(payload,publicFight(fight));
  assert.doesNotMatch(html,/\/guest|\/test-count|localStorage|indexedDB|document\.cookie/);
  const original = await ready(p);
  assert.equal(original.winner,fight.winner);
  await p.locator('#edit').tap();
  await p.locator('#team-a .stats button:last-child').first().tap();
  await p.locator('.num input').fill('301');
  assert.equal((await run(p,'run')).events[0].after.A1.hp,301);
  assert.deepEqual(await run(p,'reset'),original);
  await p.close();
  assert.deepEqual(errors,[]);
  return {html,original};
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
  const fight = returned.defense ?? returned.battle;
  if (returned.defense) {
    await guest.locator('#which').selectOption('defense');
    assert.equal(await rows.count(),1);
    assert.match(await rows.innerText(),new RegExp('Guest '+fight.attacker+' took floor 6'));
  }
  const row = rows.filter({hasText:'Floor 6'});
  const link = await row.locator('a').first().getAttribute('href');
  assert.match(link,/^\/replay\/[a-f0-9]{36}$/);
  await guest.evaluate(()=>Object.defineProperty(navigator,'clipboard',{value:{writeText:s=>window.copied=s}}));
  await row.getByText('Copy link').tap();
  assert.equal(await guest.evaluate(()=>window.copied),url+link);
  const anon = await browser.newContext(phone);
  try {
    const historyUrl = url+'/guest/history';
    const headers = {'X-Arena-Player':String(returned.guest)};
    assert.equal((await anon.request.get(historyUrl,{headers})).status(),403);
    // Opening the old tab after another profile replaced its cookie must fail closed.
    assert.equal((await context.request.get(historyUrl,{headers:{
      'X-Arena-Player':String(returned.guest+1)
    }})).status(),403);
    assert.equal((await anon.request.get(url+'/replay/1')).status(),404);
    const {html} = await checkReplay(anon,url+link,fight,record);
    assert.deepEqual(await anon.storageState({indexedDB:true}),{cookies:[],origins:[]});
    assert.deepEqual(requests,[['GET',url+'/guest/history'],['GET',url+link]]);
    const download = guest.waitForEvent('download');
    await row.getByText('Save replay').tap();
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
  console.log('History OK: 6 attacks, anonymous public replay, zero writes',returned.defense?'after takeover':'with measurement active');
}
if (import.meta.main) await example();
