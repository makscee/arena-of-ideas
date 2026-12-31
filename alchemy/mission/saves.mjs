// Three ordinary standalone games share one origin with two guest seasons.
// The prior pages are intercepted locally. Only the guest page has a server.
import assert from 'node:assert/strict';
import {launch} from '../hand.mjs';
import {start} from './server.mjs';

const arena = await start();
const browser = await launch();
try {
  const page = await browser.newPage();
  const files = ['alchemy/out/index.html','target/guest-test/out/local.html','target/season-two/out/local.html'];
  const ready = async url=>{
    await page.goto(url);
    await page.waitForFunction(()=>globalThis.game?.frames && game.state()?.t>.8,null,{timeout:90000});
  };
  const saved = [];
  for (const [i,path] of files.entries()) {
    const url = arena.url+'/prior-'+i;
    await page.route(url,r=>r.fulfill({path,contentType:'text/html'}));
    await ready(url);
    const gold = await page.evaluate(()=>game.state().gold);
    await page.keyboard.press('r');
    await page.waitForFunction(g=>game.state()?.gold===g-1,gold);
    const raw = await page.evaluate(()=>game.saved);
    assert.equal(JSON.parse(raw).run.gold,gold-1);
    saved.push({url,raw,gold:gold-1});
  }
  assert.equal(arena.counts.report().submitted,0);
  const local = ()=>page.evaluate(()=>Object.fromEntries(Object.entries(localStorage)
    .filter(([k])=>/^arena-alchemy(-v[23]-[a-f0-9]+)?$/.test(k))));
  const before = await local();
  assert.deepEqual(Object.values(before).sort(),saved.map(s=>s.raw).sort());
  for (const season of [1,2]) {
    if (season===2) await arena.switchSeason('target/season-two');
    await ready(arena.url);
    const shop = await page.evaluate(()=>JSON.parse(gameSetup()).guest.run);
    assert.equal(shop.floor,1);
    assert.deepEqual(shop.team,[]);
    assert.equal(shop.gold, saved[season].gold+1);
    assert.deepEqual(await local(),before);
  }
  const counts = arena.counts.report();
  for (const {url,raw,gold} of saved) {
    await ready(url);
    assert.equal(await page.evaluate(()=>JSON.parse(gameSetup()).save),raw);
    assert.equal(await page.evaluate(()=>game.state().gold),gold);
    await page.keyboard.press('r');
    await page.waitForFunction(g=>game.state()?.gold===g-1,gold);
  }
  assert.deepEqual(arena.counts.report(),counts);
  console.log('Saves OK: 37, first 90 and second 90 resumed separately after two guest seasons');
} finally {
  await browser.close();
  arena.close();
}
