// Scripted touch checks only. The uncoached handoff stops before moving Shield.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {launch} from '../hand.mjs';
import {start} from './server.mjs';

const out = 'target/guest-test/out/';
const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const browser = await launch();
const {url, close} = await start();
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
async function fight() {
  await tap(s.start,85);
  assert(s.playing);
  await tap(s.skip,120);
  assert(s.done);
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
  console.log('Uncoached handoff ready. Human discovery untested.');
}

async function invite() {
  await page.goto(url);
  await page.getByText('No thanks').tap();
  const link = page.getByRole('link',{name:'Discord'});
  await link.waitFor();
  assert(await link.locator('img').evaluate(img => img.naturalWidth > 0));
  assert.deepEqual(external,[]);
  const navigation = page.waitForEvent('requestfailed', r => r.isNavigationRequest());
  await link.tap();
  const request = await navigation;
  assert.equal(request.url(),'https://discord.gg/c3UT58M9wb');
  assert.equal(request.method(),'GET');
  assert(!request.headers().referer);
  assert.deepEqual(external.map(r => r.url()),[request.url()]);
  assert.deepEqual(posts,[url+'/guest']);
  console.log('Guest invite OK: navigation intercepted, no external traffic');
}

try {
  const before = await keeper();
  await stack();
  await handoff(before);
  assert.deepEqual(posts,[]);
  assert.deepEqual(await context.cookies(),[]);
  await invite();
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  close();
}
