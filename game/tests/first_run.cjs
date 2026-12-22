// End-to-end test of the shareable tower. The inspection bridge is read-only
// here. All actions go through the packaged canvas, including on touch.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');

const file = path.resolve(process.argv[2] || 'target/arena-web/play.html');
const captures = process.argv[3];

async function walk(browser, width, height, touch) {
  const page = await browser.newPage({ viewport: { width, height }, hasTouch: touch });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.route('https://localhost/play', route => route.fulfill({
    path: file, contentType: 'text/html',
    headers: { 'Content-Security-Policy': 'sandbox allow-scripts' },
  }));
  const snapshot = () => page.evaluate(() => arenaInspect.state());
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let n = 5;
    function frame() { if (--n) requestAnimationFrame(frame); else resolve(); }
    requestAnimationFrame(frame);
  }));
  const wait = async (condition, timeout = 6000) => {
    await page.waitForFunction(condition, undefined, { timeout });
    await settle();
  };
  const capture = async name => {
    if (captures) await page.screenshot({path: path.join(captures, width + '-' + name + '.png')});
  };
  // The rightmost offer is the Family Slot. Work from actual painted
  // controls so a longer ability or a wrapped title can move the buttons.
  const buttons = async label => (await page.evaluate(() => arenaInspect.runControls()))
    .filter(([text]) => text === label || text.startsWith(label + ' '))
    .sort((a, b) => b[1] - a[1]);
  const press = async (label, index = 0) => {
    const target = (await buttons(label))[index];
    assert.ok(target, 'Missing visible control ' + label + ' #' + index);
    const [, x, y] = target;
    assert.ok(x > 0 && x < width && y > 0 && y < height, label + ' outside viewport');
    if (touch) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 85 });
    await settle();
  };
  try {
    await page.goto('https://localhost/play');
    await wait(() => window.arenaInspect?.state()?.run.in_shop, 30000);
    assert.equal(await page.evaluate(() => self.origin), 'null');
    const start = (await snapshot()).run;
    assert.deepEqual([start.floor, start.gold, start.team.length, start.lives], [1, 5, 0, 4]);
    assert.ok(start.tower_height >= 20, 'default startup uses seeded Floor 20 tower');
    assert.equal(start.has_boss, false, 'starter ghost Floor 1 never has a floor boss');
    assert.equal((await buttons('Boss Battle')).length, 0, 'Boss Battle hidden on ghosts');

    // Switch to an empty 3-Ghost tower via Crown modal (works on both phone & desktop).
    await press('Crown');
    await press('Empty Tower');
    await wait(() => arenaInspect.state().run.tower_height === 3);
    const emptyStart = (await snapshot()).run;
    assert.deepEqual([emptyStart.floor, emptyStart.gold, emptyStart.team.length, emptyStart.lives], [1, 5, 0, 4]);
    await capture('opening');
    await press('Freeze', 1);
    assert.equal((await snapshot()).run.offers[1][1], true);
    for (let floor = 1; floor <= 3; floor++) {
      const shop = (await snapshot()).run;
      assert.equal(shop.floor, floor);
      assert.equal((await buttons('Boss Battle')).length, 0, 'Boss Battle hidden on ghost floor ' + floor);
      await press('Buy');
      const bought = (await snapshot()).run;
      assert.equal(bought.team[0].name, shop.offers[0][0]);
      assert.equal(bought.gold, shop.gold - 3);
      assert.equal(bought.offers[0], null);
      if (floor === 1) {
        await press('Reroll');
        const rolled = (await snapshot()).run;
        assert.deepEqual(rolled.offers[1], [emptyStart.offers[1][0], true]);
        assert.equal(rolled.free, 1);
        assert.equal(rolled.offers[0][0], bought.team[0].name);
        await press('Stack');
        const stacked = (await snapshot()).run;
        assert.deepEqual([stacked.gold, stacked.team.length, stacked.team[0].lvl], [0, 1, 2]);
        assert.equal((await buttons('Sell')).length, 0, 'last hero cannot be sold for 1g');
        await capture('stack');
      }
      await press(floor === 3 ? 'Final Battle' : 'Start Battle');
      await wait(() => !!arenaInspect.state().run.fight);
      const battle = await snapshot();
      assert.equal(battle.run.fight, floor === 3 ? 'Champion' : 'Climb');
      assert.deepEqual(battle.counts, [floor, floor]);
      if (floor === 2) {
        if (touch) await press('Pause');
        else await page.keyboard.press('p');
        await wait(() => arenaInspect.state().paused);
        const paused = (await snapshot()).time;
        if (touch) await press('Next beat');
        else await page.keyboard.press(']');
        await settle();
        assert.ok((await snapshot()).time > paused);
        await capture('paused');
        if (touch) await press('Resume');
        else await page.keyboard.press('p');
      }
      const ended = () => !!arenaInspect.state().verdict;
      await wait(ended, 45000);
      const result = await snapshot();
      await capture('result-' + floor);
      if (floor === 1) {
        await press('Replay');
        await wait(() => !arenaInspect.state().verdict);
        await wait(ended, 15000);
        const replay = await snapshot();
        assert.equal(replay.verdict, result.verdict);
        assert.deepEqual(replay.run, result.run);
      }
      await press('Finish');
      await wait(() => arenaInspect.state().run.in_shop);
      const next = (await snapshot()).run;
      assert.equal(next.over, floor === 3);
      if (floor < 3) {
        assert.equal(next.gold, result.run.gold + 5);
        assert.deepEqual(next.offers[1], [emptyStart.offers[1][0], true]);
      }
    }
    await capture('champion');
    assert.equal((await snapshot()).run.tower_height, 4);
    await press('New Run');
    await wait(() => arenaInspect.state().run.floor === 1);
    const fresh = (await snapshot()).run;
    assert.deepEqual([fresh.tower_height, fresh.gold, fresh.team.length], [4, 5, 0]);
    assert.equal((await buttons('Boss Battle')).length, 0, 'Boss Battle still hidden on Floor 1 ghosts');
    assert.deepEqual(errors, []);
    console.log(width + 'px tower climb, replay, crown and fresh run passed');
  } catch (error) {
    await capture('failure');
    console.error(width, errors, await snapshot().then(s => s?.run).catch(() => null));
    throw error;
  } finally {
    await page.close();
  }
}

(async () => {
  const browser = await chromium.launch();
  try {
    await walk(browser, 390, 720, true);
    await walk(browser, 960, 600, false);
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
