import {history} from './replay.mjs';
import {visualLab} from './visual-lab.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {launch} from '../hand.mjs';
import {report,winsByFloor} from './report.mjs';
import {retention} from './counts.mjs';
import {start} from './server.mjs';

const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const browser = await launch();
let now = Date.UTC(2026,11,1);
const {url, counts, close} = await start({walk:true,now:()=>now});
const errors = [];
const context = async () => {
  const c = await browser.newContext(phone);
  c.on('page', p => p.on('pageerror', e => {console.error(e.message); errors.push(e.message)}));
  return c;
};
const wait = (p, fn) => p.waitForFunction(fn, null, {timeout:90000});
const state = p => p.evaluate(() => game.state());
const view = p => p.evaluate(async () => (await fetch('/guest',{method:'POST',
  headers:{'Content-Type':'application/json','X-Arena-Season':'1'},body:JSON.stringify({player:JSON.parse(gameSetup()).guest.guest})})).json());
async function ready(p) {
  await wait(p, () => globalThis.game?.frames && game.state()?.t > .8);
  await p.evaluate(() => {
    globalThis.gameTrace = s => game.trace = JSON.parse(s);
    globalThis.gameAsked = () => true;
  });
}
async function point(p, [x,y]) {
  const box = await p.locator('#stage').boundingBox();
  return {x:box.x+x*box.width/1280, y:box.y+y*box.height/720};
}
async function tap(p, at) {
  const {x,y} = await point(p, at);
  await p.touchscreen.tap(x,y);
}
async function buy(p) {
  const s = await state(p);
  const row = s.units.filter(u => u.home.startsWith('Row'));
  const from = s.units.find(u => u.home === 'Offer(0)').at;
  const to = [605, s.start[1]]; // Front of the left team, nearest the center.
  const cdp = await p.context().newCDPSession(p);
  const touch = async (type, at) => cdp.send('Input.dispatchTouchEvent',
    {type,touchPoints:at ? [{...await point(p,at),id:1}] : []});
  await touch('touchStart',from);
  await touch('touchMove',to);
  await p.waitForFunction(() => game.state().aim === 'Slot(0)',null,{timeout:3000});
  await touch('touchEnd');
  await cdp.detach();
  await p.waitForFunction(n => game.state().units.filter(u => u.home.startsWith('Row')).length === n
    && !document.querySelector('#stage').inert, row.length+1);
}
function hidden(run) {
  for (const key of ['opponent','rng','seed']) assert(!Object.hasOwn(run,key), key);
  if (run.fusion) hidden(run.fusion.before);
}
async function climb(p) {
  const initial = await p.evaluate(() => JSON.parse(gameSetup()));
  assert(!initial.save && !initial.tower);
  hidden(initial.guest.run);
  assert.deepEqual(initial.guest.board.map(t=>t.floor),[6]);
  for (let floor=1; floor<=6; floor++) {
    const s = await state(p);
    console.log('Guest', initial.guest.guest, 'floor',floor, 'hearts',s.lives);
    assert.equal(s.floor,floor);
    assert(!s.units.some(u=>u.home.startsWith('Foe')));
    const before = await view(p);
    hidden(before.run);
    assert(before.boss.length);
    if (floor <= 5) await buy(p);
    const shop = await view(p);
    assert.equal(shop.run.team.length, Math.min(floor,5));
    assert.deepEqual(shop.run.team[0].looks, floor<=5 ? before.run.offers[0].unit.looks : before.run.team[0].looks);
    if (floor === 1) {
      await p.reload();
      await ready(p);
      assert.deepEqual(await view(p),shop);
      assert.equal((await state(p)).units.filter(u=>u.home.startsWith('Row')).length,1);
    }
    const committed = p.waitForResponse(r => r.url() === url+'/guest' && r.request().postDataJSON().action === 'StartFight');
    await tap(p,(await state(p)).start);
    const result = await (await committed).json();
    hidden(result.run);
    await wait(p, () => game.state().playing);
    const trace = await p.evaluate(() => game.trace);
    assert.equal(trace.seed, result.battle.seed);
    assert.equal(trace.winner, result.battle.winner);
    assert.deepEqual(result.battle.a,shop.run.team);
    if (floor === 6) {
      assert.equal(result.holder, initial.guest.guest);
      assert.equal(result.battle.winner,'A');
      assert.deepEqual(result.battle.b,shop.boss);
      assert.deepEqual(result.boss,result.battle.a);
      return result;
    }
    await tap(p,(await state(p)).skip);
    await wait(p, () => game.state().done);
    await tap(p,(await state(p)).onward);
    await wait(p, () => !game.state().fighting && game.state().units.some(u=>u.home==='Offer(0)'));
    // Slow frames advance the game clock by at most 50 ms each. Let the
    // offers settle in game time before reading the next drag coordinates.
    await p.waitForFunction(t => game.state().t >= t, (await state(p)).t + 1.7);
  }
}
try {
  const a = await context(), b = await context();
  let first = await a.newPage();
  let posts = 0;
  first.on('request', r => { if (r.method()==='POST') posts++; });
  for (const path of ['/?seed=4954','/local?seed=4954']) {
    const r = await fetch(url+path,{redirect:'manual'});
    assert.equal(r.headers.get('location'),'/local#seed=4954');
  }
  await first.goto(url+'/#seed=4954');
  await first.waitForURL(url+'/local#seed=4954');
  await ready(first);
  assert.equal(await first.evaluate(()=>JSON.parse(gameSetup()).seed),4954);
  assert.equal(posts,0);
  await first.goto(url+'/local');
  await ready(first);
  await buy(first);
  const save = p => p.evaluate(() => Object.entries(localStorage).filter(([k])=>k.startsWith('arena-alchemy')));
  const prior = await save(first);
  assert(prior.some(([,s]) => JSON.parse(s).run?.team.length === 1));
  const paths = [];
  for (const context of [a,b]) context.on('request',r=>{
    if (r.method()==='POST') paths.push(new URL(r.url()).pathname);
  });
  await first.goto(url);
  await ready(first);
  for (const body of [{seed:4954},{run:JSON.parse(prior[0][1]).run},{entropy:42}]) {
    const status = await first.evaluate(async body => (await fetch('/guest',{method:'POST',
      headers:{'Content-Type':'application/json','X-Arena-Season':'1'},body:JSON.stringify(body)})).status,body);
    assert.equal(status,400);
  }
  const win = await climb(first);
  const stats = (ctx,player) => ctx.request.post(url+'/guest/stats',{headers:{Origin:url,'X-Arena-Season':'1'},data:{player}});
  const record = async (ctx,player) => {
    const response = await stats(ctx,player);
    assert.equal(response.status(),200);
    return response.json();
  };
  const earned = await record(a,win.guest);
  assert.equal(earned.current.fights,6);
  assert.equal(earned.current.titles,1);
  assert.equal(earned.current.best,6);
  assert.equal(earned.current.runs,1);
  assert(Object.keys(earned.current.heroes).length);
  assert.equal((await stats(b,win.guest)).status(),403);
  const r = await report(counts,now);
  assert.equal(r.source,'walk-fixture');
  assert.equal(r.fights,6);
  assert.equal(r.kinds.Buy,5);
  assert.equal(r.funnel.battle.count,1);
  console.log('Walk fixture only',r.funnel,await counts.measure());
  console.log(await winsByFloor(counts,now));
  // Check real SQLite rows while measurement is still available.
  const events = await counts.query('SELECT * FROM events');
  await history(first, win, counts);
  assert.deepEqual(await counts.query('SELECT * FROM events'),events);
  assert.deepEqual(await record(a,win.guest),earned);
  await first.close();
  now += retention;
  counts.expire();
  assert.deepEqual(await counts.query('SELECT * FROM events'),[]);
  assert.deepEqual(await record(a,win.guest),earned);
  counts.close(); // the next player must still be able to play, take a title and return
  const second = await b.newPage();
  await second.goto(url);
  await ready(second);
  assert.equal((await stats(b,win.guest)).status(),403);
  const takeover = await climb(second);
  assert.equal((await record(b,takeover.guest)).career.fights,6);
  assert(counts.report().lost>0);
  assert.notEqual(win.guest,takeover.guest);
  assert.deepEqual(takeover.battle.b,win.boss);
  await second.close();

  first = await a.newPage();
  await first.goto(url);
  await ready(first);
  const returned = await view(first);
  assert.equal(returned.guest,win.guest);
  assert.equal(returned.holder,takeover.guest);
  assert.deepEqual(returned.defense,takeover.battle);
  assert.match(await first.locator('#standing').innerText(), new RegExp('Guest '+takeover.guest+' took floor 6'));
  const before = counts.report();
  await first.getByRole('button',{name:'My stats'}).tap();
  const panel = first.locator('#stats');
  await panel.waitFor();
  assert.match(await panel.innerText(),/Held 0 of 1 defenses/);
  assert.equal(await panel.locator('tbody tr').count(),Object.keys(earned.current.heroes).length);
  await first.locator('#career').tap();
  assert.equal(await first.locator('#career').getAttribute('aria-pressed'),'true');
  await first.screenshot({path:'target/guest-test/stats.png'});
  await panel.getByText('Close',{exact:true}).tap();
  assert.deepEqual(counts.report(),before);
  await visualLab(first, counts);
  const bothRecords = () => Promise.all([record(a,win.guest),record(b,takeover.guest)]);
  const priorRecords = await bothRecords();
  await history(first, returned, counts);
  assert.deepEqual(await bothRecords(),priorRecords);
  assert.deepEqual(await view(first),returned);
  assert.deepEqual(await save(first),prior);
  let writes = 0;
  first.on('request', r => {if(r.method()==='POST') writes++});
  async function replay(id) {
    await first.evaluate(()=>{game.trace=null});
    await first.locator('#'+id).tap();
    await wait(first, () => game.trace && game.state().playing);
    return first.evaluate(()=>game.trace);
  }
  const original = await replay('watch');
  assert.equal(original.winner,returned.defense.winner);
  assert.equal(original.seed,returned.defense.seed);
  await first.locator('#swap').tap();
  const changed = await replay('rerun');
  assert.notDeepEqual(changed.units,original.units);
  assert.deepEqual(await replay('reset'),original);
  assert.equal(writes,0);
  assert.equal((await record(a,win.guest)).career.fights,6);
  assert.deepEqual(counts.report(),before);
  assert.deepEqual(await view(first),returned);
  assert.deepEqual(await save(first),prior);
  const template = fs.readFileSync('target/guest-test/out/guest.html','utf8');
  fs.writeFileSync('target/guest-test/out/defense.html',template.replace('/* OFFLINE_DEFENSE */null',JSON.stringify(returned)));
  await Promise.all([first.waitForEvent('load'), first.locator('#again').tap()]);
  await ready(first);
  const fresh = await view(first);
  assert.equal(fresh.holder,takeover.guest);
  assert.deepEqual(fresh.defense,returned.defense);
  assert.equal(fresh.run.team.length,0);
  assert.equal(fresh.run.floor,1);
  // Two keys arrive within the same frame. The fight must follow the reroll.
  await buy(first);
  await first.evaluate(() => { game.keys += 'rp'; });
  await wait(first, () => game.state().playing);
  const buffered = await view(first);
  assert.equal(buffered.revision, fresh.revision+3);
  assert.equal(buffered.run.floor,2);
  assert.deepEqual(buffered.defense,returned.defense);
  await first.goto(url+'/local');
  await ready(first);
  assert.deepEqual(await save(first),prior);
  assert.equal((await state(first)).units.filter(u=>u.home.startsWith('Row')).length,1);
  await tap(first,(await state(first)).start);
  await wait(first, () => game.state().playing);
  assert.equal((await record(a,win.guest)).career.runs,2);
  assert(paths.every(path=>['/guest','/guest/stats'].includes(path)));
  assert.equal(await first.evaluate(()=>localStorage.getItem('guest-test-counts')),null);
  assert.deepEqual(errors,[]);
  console.log('Floor 6 OK: two touch guests, outage, return, replay, local edit, reset, restart and separate local save');
} catch (error) {
  for (const c of browser.contexts()) for (const p of c.pages()) {
    console.error(p.url(), await p.evaluate(()=>{const s=globalThis.game?.state();return [document.body.innerText.slice(0,200),game?.frames,s?.t,s?.aim,s?.held,s?.floor,s?.fighting,s?.done,s?.last]}).catch(String));
    await p.screenshot({path:'target/guest-test/failure.png'});
  }
  throw error;
} finally {
  await browser.close();
  close();
}
