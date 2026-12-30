import assert from 'node:assert/strict';
import { once } from 'node:events';
import { launch } from '../hand.mjs';
import { serve } from '../serve.mjs';

const dir = 'target/offline-review/';
let host = serve(dir + 'candidate', 0);
await once(host,'listening');
const port = host.address().port, url = 'http://127.0.0.1:' + port + '/';
const browser = await launch(), errors = [], external = [];
const key = 'review213-fixture';
async function profile(touch) {
  const page = await browser.newPage(touch ? {
    viewport:{width:844,height:390}, isMobile:true, hasTouch:true, deviceScaleFactor:2
  } : {viewport:{width:1280,height:720}});
  page.setDefaultTimeout(15000);
  page.on('pageerror', e => errors.push(e.message));
  // Capture the real link navigation, never contact Discord.
  await page.context().route('**/*', route => {
    const dest = route.request().url();
    if (dest.startsWith(url)) return route.continue();
    external.push(dest);
    return route.abort();
  });
  const click = id => page.locator('#' + id)[touch ? 'tap' : 'click']();
  const stats = () => page.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
  const saved = () => page.evaluate(() => JSON.parse(game.saved));
  const wait = async predicate => {
    await page.waitForFunction(predicate).catch(async e => {
      console.log(String(predicate), errors, await page.evaluate(() => {
        const {t,log,floor,playing,fighting,done,held,aim,gold} = game.state() || {};
        return {t,log,floor,playing,fighting,done,held,aim,gold};
      }));
      throw e;
    });
    return page.evaluate(() => game.state());
  };
  const load = async (suffix = '') => {
    await page.goto(url + suffix);
    return wait(() => globalThis.game?.frames > 5 && game.state()?.floor);
  };
  const report = async () => { await click('menu-button'); await click('report-button'); };
  const cdp = await page.context().newCDPSession(page);
  async function pointer(type,[x,y]) {
    const box = await page.locator('#stage').boundingBox();
    x = box.x+x*box.width/1280;
    y = box.y+y*box.height/720;
    if (touch) await cdp.send('Input.dispatchTouchEvent',{
      type:'touch'+type, touchPoints:type === 'End' ? [] : [{x,y,id:1}]
    });
    else {
      await page.mouse.move(x,y);
      if (type === 'Start') await page.mouse.down();
      if (type === 'End') await page.mouse.up();
    }
  }
  async function drag(from,to) {
    await pointer('Start',from);
    await pointer('Move',to);
    await wait(() => game.state().held);
    await pointer('End',to);
    await wait(() => !game.state().held);
  }
  async function tap(at) {
    await pointer('Start',at);
    await pointer('End',at);
  }
  async function buy() {
    const s = await wait(() => game.state()?.t > 1.1);
    assert(!s.units.some(u => u.home.startsWith('Foe')));
    const offer = s.units.find(u => u.home === 'Offer(0)');
    await drag(offer.at,[465,405]);
    await wait(() => game.state().gold === 2);
    return offer.data.looks[0];
  }
  async function fight() {
    await tap((await wait(() => game.state()?.start)).start);
    const film = await wait(() => game.state().playing && game.state().tau > 0.35);
    await tap(film.skip);
    const recap = await wait(() => game.state().done);
    await tap(recap.onward);
    await wait(() => !game.state().fighting && game.state().floor >= 2);
  }
  return {page,load,click,report,stats,saved,wait,buy,fight};
}

try {
  const d = await profile(false);
  await d.load();
  assert.equal(await d.stats(),null);
  await d.click('decline');
  await d.buy();
  await d.fight();
  assert.deepEqual(await d.stats(),{counts:{},declined:true});
  const old = await d.saved();
  assert.equal((await d.load()).floor,2);
  console.log('Desktop refusal, buy, result and reload passed');
  const p = await profile(true);
  await p.load();
  await p.click('allow');
  const hero = await p.buy();
  await p.fight();
  // Recap exit writes the already-saved battle result. Without the debug
  // reader's three-second override, that identical write must request a frame.
  await p.page.waitForFunction(() => !gameAsked());
  assert(await p.page.evaluate(() => {
    gameSave(game.saved);
    return gameAsked();
  }), 'missed a same-value save on recap exit');
  const outcome = (await p.saved()).path[0];
  await p.click('menu-button');
  const popup = p.page.waitForEvent('popup');
  await p.page.locator('#menu a').tap();
  await (await popup).close();
  assert.deepEqual(external,['https://discord.gg/c3UT58M9wb']);
  await p.click('report-button');
  const counts = (await p.stats()).counts;
  for (const k of ['firstVisit','visit','buy','picked/'+hero,'fight','result',
    outcome === null ? 'draw' : outcome ? 'win' : 'loss','inviteClick']) assert.equal(counts[k],1,k);
  assert.equal(counts.shop,2);
  assert.equal(counts.offers,2);
  assert(!counts.login);
  await p.click('retry');
  assert.deepEqual((await p.stats()).counts,counts);
  await p.click('dismiss');
  for (const id of ['menu-button','restart','confirm']) await p.click(id);
  await p.wait(() => game.state()?.floor === 1);
  assert.equal((await p.stats()).counts.repeatRun,1);
  assert(!(await p.stats()).counts.returnDay);
  await p.report();
  await p.click('next-day');
  await p.wait(() => globalThis.game?.frames > 5);
  assert.equal((await p.stats()).counts.returnDay,1);
  await p.report();
  await p.click('failure');
  await p.click('dismiss');
  const before = await p.stats();
  await p.buy();
  await p.fight();
  assert.deepEqual(await p.stats(),before);
  await p.report();
  await p.click('failure');
  await p.click('expire');
  await p.wait(() => globalThis.game?.frames > 5);
  assert.deepEqual(await p.stats(),{counts:before.counts});
  assert.equal(await p.page.evaluate(() => localStorage.getItem('review213')),null);
  console.log('Touch opt-in, guest click, retry, repeat, return, outage, expiry passed',before.counts);
  await p.click('allow');
  await p.report();
  await p.click('decline');
  const stopped = await p.stats();
  assert(stopped.declined && !stopped.until);
  await p.load('#seed=4954');
  await p.buy();
  await p.report();
  assert.match(await p.page.locator('#summary').textContent(),/Excluded/);
  assert.deepEqual(await p.stats(),stopped);
  assert.deepEqual(external,['https://discord.gg/c3UT58M9wb']);
  await p.page.close();

  // Restore exactly the old page at the same origin. Play a second fight
  // there, then bring its unedited save back into the candidate.
  async function switchBuild(build) {
    host.closeAllConnections();
    await new Promise(resolve => host.close(resolve));
    host = serve(dir + build,port);
    await once(host,'listening');
  }
  await switchBuild('original');
  assert.equal((await d.load()).floor,old.run.floor);
  assert.equal(await d.page.locator('#review').count(),0);
  await d.fight();
  const restored = await d.saved();
  assert.equal(restored.run.floor,3);
  await switchBuild('candidate');
  const resumed = await d.load();
  assert.equal(resumed.floor,3);
  assert.deepEqual(resumed.units.find(u => u.home === 'Row(0)').data,restored.run.team[0]);
  assert.deepEqual(await d.stats(),{counts:{},declined:true});
  console.log('Rollback and existing original save passed');
  await d.page.close();
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
  host.close();
}
