// Scripted touch checks only. The uncoached handoff stops before moving Shield.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {launch} from '../hand.mjs';
import {start} from './server.mjs';

const out = 'target/guest-test/out/';
const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const browser = await launch();
const {url, counts, close} = await start();
const errors = [];
const context = await browser.newContext(phone);
context.on('page', p => p.on('pageerror', e => errors.push(e.message)));
const page = await context.newPage();
const cdp = await context.newCDPSession(page);
const posts = [], external = [];
await context.route('**/*', route => {
  const request = route.request();
  if (new URL(request.url()).origin !== url) {
    external.push(request);
    return route.abort();
  }
  if (request.method() === 'POST') posts.push(request.url());
  return route.continue();
});
let s, box;
const row = i => s.units.find(u => u.home === 'Row('+i+')');
const offer = i => s.units.find(u => u.home === 'Offer('+i+')');
const saved = () => page.evaluate(() => JSON.parse(game.saved));
async function step(n) {
  while (n > 10) { await page.evaluate(() => game.step(10)); n -= 10; }
  s = await page.evaluate(n => { game.step(n); return game.state() }, n);
  if (!s.fighting) assert(!s.units.some(u => u.home.startsWith('Foe')));
}
async function shop(seed) {
  await page.goto(url+'/#seed='+seed+'&hold');
  await page.waitForURL(url+'/local#seed='+seed+'&hold');
  await page.waitForFunction(() => globalThis.game?.frames > 0, null, {polling:50});
  box = await page.locator('#stage').boundingBox();
  await step(80);
  assert.equal(s.floor,1);
}
async function touch(type, at) {
  await cdp.send('Input.dispatchTouchEvent',{type:'touch'+type, touchPoints:at ?
    [{x:box.x+at[0]*box.width/1280, y:box.y+at[1]*box.height/720, id:1}] : []});
}
async function tap(at, frames) {
  await touch('Start',at);
  await touch('End');
  await step(frames);
}
async function drag(from, to) {
  await touch('Start',from);
  await touch('Move',to);
  await step(12);
}
async function drop() {
  await touch('End');
  await step(85);
}
const practice = page.locator('#practice');
const press = action => practice.locator('[data-a="'+action+'"]').last().tap({timeout:5000});
async function help() {
  await page.locator('#practice-open').tap({timeout:10000});
  await practice.waitFor({state:'visible', timeout:5000});
}

// Exercise the packaged screens, the wasm evaluator and the real input boundary.
// No use of programmed pointer positions counts as discovery.
async function challenges() {
  const snapshot = () => page.evaluate(() => {
    const {units,gold,lives,floor} = game.state();
    return {gold,lives,floor,units:units.map(u => [u.home,u.data]),save:game.saved};
  });
  const before = await snapshot();
  const priorPosts = posts.slice();
  await help();
  // Repainting replaces the focused SVG control. Even if focus falls back
  // to the document, shop and battle shortcuts must stay inside the modal.
  await practice.locator('[data-a=list]').focus();
  await page.keyboard.press('Enter');
  await page.keyboard.press('r');
  await page.keyboard.press('Space');
  assert.match(await practice.textContent(), /0 \/ 6/);
  const moves = [
    [744,177,230,346], [216,346,412,346], [222,177,150,247],
    [744,346,230,206], [209,346,430,208], [308,107,308,212],
  ];
  for (const [index,[x,y,u,v]] of moves.entries()) {
    await press('go'+index);
    await press('test');
    assert.match(await practice.textContent(), /Try again/);
    await press('again');
    const r = await practice.boundingBox();
    async function move() {
      const finger = async (type,a,b) => cdp.send('Input.dispatchTouchEvent',{
        type, touchPoints:type==='touchEnd'?[]:[{x:r.x+r.width*a/960,y:r.y+r.height*b/540}],
      });
      await finger('touchStart',x,y);
      await finger('touchMove',(x+u)/2,(y+v)/2);
      await finger('touchMove',u,v);
      await finger('touchEnd');
    }
    await move();
    if(index===4) {
      await press('cancel');
      await press('test');
      assert.match(await practice.textContent(), /Try again/);
      await press('again');
      await move();
      await press('seal');
    }
    await press('test');
    assert.match(await practice.textContent(), /Challenge complete/);
    await press('replay');
    const text = await practice.textContent();
    assert.match(text, /Slate/);
    assert.match(text, [/4 Shield/,/Pearl blocks/,/Flint 4 Shield/,/8 Shield/,/Both abilities/,/\+6/][index]);
    await press('recap');
    await press('list');
    assert((await practice.textContent()).includes((index+1)+' / 6'));
  }
  await press('board');
  await practice.waitFor({state:'hidden'});
  const last = await page.evaluate(() => game.frames);
  await page.waitForFunction(last => game.frames > last && game.state()?.units.length, last);
  assert.deepEqual(await snapshot(),before);
  assert.deepEqual(posts,priorPosts);
  console.log('Six practice checks OK, no shop changes or requests');
}

async function fight() {
  await tap(s.start,85);
  assert(s.playing);
  await help();
  assert.match(await practice.textContent(), /timeline/);
  await step(25);
  const at = s.tau;
  await step(24);
  assert.equal(s.tau,at);
  await press('board');
  assert(!await practice.isVisible());
  await tap(s.skip,120);
  assert(s.done);
  await help();
  assert.match(await practice.textContent(), /graph/);
  await press('board');
  const trace = await page.evaluate(() => game.trace);
  await tap(s.onward,100);
  assert(!s.fighting);
  return trace;
}

async function keeper() {
  await shop(4954);
  const second = JSON.parse(readFileSync('target/guest-test/content.json')).rules_version === 3;
  const bolla = offer(0);
  assert.deepEqual(bolla.data.looks,['Bolla']);
  await drag(bolla.tiles[1].at,[465,s.start[1]]);
  assert.match(s.held,/^Unit/);
  await drop();
  assert.deepEqual(row(0).data,bolla.data);
  await fight();
  // The earlier 90's floor-two shop takes four paid rerolls at this seed.
  if (!second) for (let i=0; i<4; i++) await tap(s.roll,80);
  const keeper = offer(second ? 0 : 3);
  assert.deepEqual(keeper.data.looks,['Keeper']);
  await drag(keeper.at,[145,s.start[1]]);
  await drop();
  const before = await saved();
  assert.deepEqual(before.run.team.map(u => u.looks),[['Bolla'],['Keeper']]);
  assert.deepEqual(before.run.team.map(u => u.battles),[1,0]);
  assert.equal(row(1).data.nodes[0].dir,'U');
  assert(!s.legal.some(a => a.Fuse));
  await drag(row(1).at,row(0).sky);
  assert.match(s.aim,/^Shun/);
  await drop();
  assert.deepEqual(await saved(),before);

  await drag(row(1).tiles[1].at,[400,100]);
  assert.match(s.held,/^Tile/);
  const ally = s.whom.indexOf('start:ally');
  assert(ally >= 0);
  await touch('Move',s.places[ally]);
  await step(15);
  await drop();
  const expected = structuredClone(before.run.team);
  expected[1].nodes[0].dir = 'L';
  assert.deepEqual((await saved()).run.team,expected);
  await help();
  assert.match(await practice.textContent(), /Only Bolla can receive Shield/);
  await press('help4');
  assert.match(await practice.textContent(), /must fight/);
  await press('board');
  const trace = await fight();
  const shield = trace.events.find(e => e.type === 'node' && e.unit === 'A2' && e.ability === 'shield');
  assert.deepEqual(shield.targets.map(t => [t.unit,t.shield]),[['A1',4]]);
  assert(row(0).data.battles && row(1).data.battles);
  assert(s.legal.some(a => a.Fuse));
  await drag(row(1).at,row(0).sky);
  assert.match(s.aim,/^Fuse/);
  await drop();
  // Only the second playtest prompts for confirmation on equal triggers.
  if (second) { assert(s.open); await tap(s.seal,80); }
  assert(!s.open && !row(1));
  assert.deepEqual(row(0).data.nodes.map(n => n.ability).sort(),['grow','shield']);
  console.log('Seed 4954 OK: Bolla, Keeper, Shield +4, earned fusion,', trace.winner);
  return before;
}

async function stack() {
  await shop(10);
  await drag(offer(0).at,[465,s.start[1]]);
  await drop();
  await fight();
  const base = structuredClone(row(0).data);
  const {offer:i} = s.legal.find(a => a.BuyAndStack).BuyAndStack;
  const other = offer(i);
  assert.notDeepEqual(base.looks,other.data.looks);
  base.nodes[0].level += other.data.nodes[0].level;
  const gold = s.gold;
  await drag(other.at,row(0).sky);
  assert.match(s.aim,/^Stack/);
  await drop();
  assert.equal(s.gold,gold-2);
  assert(!s.open && !offer(i));
  assert.deepEqual(row(0).data,base);
  console.log('Stack OK: only the matching level changed');
}

async function handoff(before) {
  const local = readFileSync(out+'local.html','utf8');
  const hash = new URLSearchParams({seed:4954,save:JSON.stringify(before)});
  const html = local.replace('new URLSearchParams(location.hash.slice(1))',
    () => 'new URLSearchParams('+JSON.stringify(hash.toString())+')');
  assert.notEqual(html,local);
  writeFileSync(out+'keeper.html',html);
  await page.route(url+'/keeper',route => route.fulfill({contentType:'text/html',
    headers:{'Content-Security-Policy':'sandbox allow-scripts'}, body:html}));
  await page.goto(url+'/keeper');
  await page.waitForFunction(() => globalThis.game?.frames && game.state()?.t > .8);
  const units = await page.evaluate(() => game.state().units);
  assert(!units.some(u => u.home.startsWith('Foe')));
  for (const [i,unit] of before.run.team.entries()) {
    assert.deepEqual(units.find(u => u.home === 'Row('+i+')').data,unit);
  }
  await help();
  assert.match(await practice.textContent(), /Keeper gives itself 4 Shield/);
  await press('try2');
  await press('back');
  await press('board');
  console.log('Uncoached handoff ready. Human discovery untested.');
}

async function invite() {
  await page.goto(url);
  const link = page.getByRole('link',{name:'Discord'});
  await link.waitFor();
  await page.waitForFunction(() => globalThis.game?.frames && game.state()?.t > 1);
  const player = await page.evaluate(()=>JSON.parse(gameSetup()).guest.guest);
  async function snapshot() {
    const response = await context.request.post(url+'/guest/stats',{
      headers:{Origin:url,'X-Arena-Season':'1'},data:{player}
    });
    assert.equal(response.status(),200);
    return [await response.json(),await counts.query('SELECT * FROM events ORDER BY seq')];
  }
  assert.doesNotMatch(await page.locator('body').innerText(),/analytics|allow tracking/i);
  const before = await snapshot();
  await challenges();
  assert.deepEqual(await snapshot(),before);
  await page.reload();
  await page.waitForFunction(() => globalThis.game?.frames && game.state()?.t > 1);
  await help();
  assert.match(await practice.textContent(), /Challenges 6\/6/);
  await press('board');
  await link.waitFor();
  assert(await link.locator('img').evaluate(img => img.naturalWidth > 0));
  assert.deepEqual(external,[]);
  const navigation = page.waitForEvent('requestfailed', r => r.isNavigationRequest());
  const resumed = await snapshot();
  await link.tap();
  const request = await navigation;
  assert.equal(request.url(),'https://discord.gg/c3UT58M9wb');
  assert.equal(request.method(),'GET');
  assert(!request.headers().referer);
  assert.deepEqual(external.map(r => r.url()),[request.url()]);
  assert.deepEqual(posts,[url+'/guest',url+'/guest']);
  assert.deepEqual(await snapshot(),resumed);
  console.log('Guest invite OK: navigation intercepted, no external traffic');
}

try {
  const before = await keeper();
  await stack();
  await handoff(before);
  assert.deepEqual(posts,[]);
  assert.deepEqual(await context.cookies(),[]);
  assert.deepEqual(await counts.query('SELECT * FROM events'),[]);
  await invite();
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  close();
}
