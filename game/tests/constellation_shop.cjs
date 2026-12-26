// Ordinary, unforced seed 372. Use the same canvas controls a player uses.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { chromium } = require('playwright');
const [, , file, shots, guided, seedOne] = process.argv;
const url = pathToFileURL(path.resolve(file)).href;
if (shots) fs.mkdirSync(shots, { recursive: true });

async function play(browser, width, height) {
  const touch = width < 800;
  const page = await browser.newPage({ viewport: { width, height }, hasTouch: touch });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 200)));
  page.setDefaultTimeout(15000);
  const state = () => page.evaluate(() => window.arenaReview);
  const ready = () => page.waitForFunction(() => window.arenaReview?.app_frames >= 10);
  const advance = async () => {
    const n = (await state()).app_frames;
    await page.waitForFunction((n) => window.arenaReview.app_frames >= n + 3, n);
  };
  const labels = async () => (await state()).text_rects.map((t) => t[0]).join(' | ');
  const shot = async (name) => {
    const snap = await state();
    for (const [label, x, y, right, bottom, l, t, r, b] of snap.text_rects) {
      assert(
        x >= l - 2 && y >= t - 2 && right <= r + 2 && bottom <= b + 2,
        JSON.stringify([name, label, x, y, right, bottom, l, t, r, b]),
      );
    }
    for (const g of snap.graphs) assert(g.circle_d >= 14.99);
    if (shots) await page.screenshot({ path: path.join(shots, page.viewportSize().width + '-' + name + '.png') });
  };
  const has = async (id) => (await state()).controls.some((c) => c[0] === id);
  const press = async (id) => {
    const snap = await state();
    const found = snap.controls.find((c) => c[0] === id);
    assert(
      found,
      width + ' missing ' + id + ' among ' + snap.controls.map((c) => c[0]) + ' ' + (await labels()),
    );
    const [, x, y] = found;
    if (touch) await page.touchscreen.tap(x, y);
    else {
      await page.mouse.move(x, y);
      await advance(); // Let drag targets see the hover before the press.
      await page.mouse.down();
      await advance();
      await page.mouse.up();
    }
    await page.waitForFunction((n) => window.arenaReview.pointer_releases > n, snap.pointer_releases);
    await advance();
  };
  const center = async (id) => {
    const target = (await state()).controls.find(([name]) => name === id);
    assert(target, 'Missing ' + id);
    return target.slice(1);
  };
  const hover = async (id, text) => {
    await page.mouse.move(...await center(id));
    await page.waitForFunction(
      (word) => arenaReview.text_rects.some(([s]) => s.includes(word)), text,
    );
    await advance();
  };
  const drag = async (from, to) => {
    const before = (await state()).state;
    const start = await center('team-' + from);
    const end = await center('team-' + to);
    await page.mouse.move(...start);
    await advance();
    await page.mouse.down();
    await advance();
    await page.mouse.move(...end, { steps: 8 });
    await advance();
    // The neighbour has already shifted into the vacated slot, but no edit was saved.
    assert.deepEqual((await state()).state, before);
    assert.deepEqual(await center('team-' + to), start);
    await shot('insertion');
    await page.mouse.up();
    await advance();
    const expected = before.team.slice();
    expected.splice(to, 0, expected.splice(from, 1)[0]);
    assert.deepEqual((await state()).state.team, expected);
  };
  const select = async (row, i) => {
    const id = row + '-' + i;
    for (let n = 0; n < 5 && !(await has(id)); n++) {
      const first = (await state()).controls.find(([s]) => s.startsWith(row + '-') && /\d$/.test(s));
      await press(
        row +
          (!(await has(row + '-more')) || (first && Number(first[0].split('-')[1]) > i) ? '-prev' : '-more'),
      );
    }
    await press(id);
  };
  const member = async (name) =>
    select(
      'team',
      (await state()).state.team.findIndex((u) => u.body.hero === name),
    );
  const reload = async () => {
    const before = (await state()).state;
    await page.reload();
    await ready();
    assert.deepEqual((await state()).state, before);
  };
  const watch = async (id, beats) => {
    await press(id);
    await page.waitForFunction(() => window.arenaReview?.battle_view);
    assert.equal((await state()).battle_view.landings.length, beats);
    assert.equal((await state()).state.replaying, id === 'replay');
    assert.match(await labels(), id === 'replay' ? /Back/ : /Settle/);
  };
  const restoreBattle = async () => {
    const before = await state();
    assert(!before.playing);
    const checkpoint = page.url();
    await reload();
    const after = await state();
    assert(!after.playing);
    assert.equal(after.battle_time, before.battle_time);
    for (const field of ['beat', 'hp', 'status_ids', 'lines', 'winner', 'events', 'unit_names']) {
      assert.deepEqual(after.battle_view[field], before.battle_view[field], field);
    }
    assert.equal(page.url(), checkpoint);
  };
  if (guided) {
    await page.goto(pathToFileURL(path.resolve(guided)).href);
    await ready();
    assert.match(await labels(), /Passer · Missile 2 → 3/);
    await press('shop-unit-4');
    assert.match(await labels(), /Assassins/);
    await press('close-inspect');
    await press('buy');
    await reload();
    assert(await has('fuse'));
    await press('shop-unit-4');
    assert.match(await labels(), /Missile 3/);
    assert.match(await labels(), /Assassins/);
    await shot('passer');
    await press('close-inspect');
  }
  if (!touch && seedOne) {
    await page.setViewportSize({ width: 1280, height: 720 });
    await page.goto(pathToFileURL(path.resolve(seedOne)).href);
    await ready();
    await press('buy-0');
    assert.equal((await state()).state.team[0].body.hero, 'Rose');
    await press('fight');
    await page.waitForFunction(() => window.arenaReview?.battle_view);
    await press('exit');
    await press('buy-0');
    assert.equal((await state()).state.gold, 4);
    assert.match(await labels(), /1\/3 · Heal 1/);
    assert.match(await labels(), /Stack 2g/);
    await press('buy-1');
    assert.equal((await state()).state.gold, 2);
    assert.match(await labels(), /2\/3 · Heal 2/);
    assert(!(await has('partner-0-1')));
    await hover('offer-2', 'Can fuse with Rose');
    assert.match(await labels(), /Physician ×2 → ×3/);
    assert.match(await labels(), /Heal 2 → 3/);
    await shot('unlock');
    await press('buy-2');
    const readyTeam = (await state()).state;
    assert.equal(readyTeam.gold, 0);
    assert.equal(readyTeam.team[0].graph.nodes[1].amount, 3);
    assert.match(await labels(), /Fusion ready/);
    assert(!(await has('buy-3')), 'cannot overspend');
    await shot('ready');
    for (const [left, right] of [[0, 1], [1, 0]]) {
      await press('team-' + left);
      assert(await has('fuse'));
      await press('partner-' + left + '-' + right);
      assert.deepEqual((await state()).state.pair, [left, right]);
      await press('cancel');
      assert.deepEqual((await state()).state, readyTeam);
    }
    await drag(0, 1);
    await reload();
    await page.setViewportSize({ width, height });
  }
  await page.goto(url);
  await ready();
  await shot('opening');
  if (width === 320) {
    const { text_rects, control_rects } = await state();
    const status = text_rects.find(([s]) => s.includes('4 lives'));
    const reset = control_rects.find(([id]) => id === 'reset');
    assert(reset[1] - status[3] >= 8, 'leave space between lives and Reset');
  }
  assert((await state()).graphs.length >= 2);
  if (!touch) {
    for (let i = 0; i < 12 && (await state()).focused !== 'offer-0'; i++) {
      await page.keyboard.press('Tab');
      await advance();
    }
    assert.equal((await state()).focused, 'offer-0');
    await page.keyboard.press('Enter');
    await advance();
    assert(await has('buy'));
    await page.keyboard.press('Escape');
    await advance();
    const opening = (await state()).state;
    const before = await center('offer-0');
    await hover('offer-2', 'adjacent ally');
    assert.match(await labels(), /After Strike → opponent/);
    assert.deepEqual(await center('offer-0'), before);
    await press('offer-0');
    await hover('offer-1', 'steals up to');
    assert.deepEqual((await state()).state, opening);
    assert(await has('buy-0'));
    assert(!(await has('buy')), 'hover must not redirect a pinned purchase');
    await shot('compare');
    await page.mouse.move(1, 1);
    await advance();
    assert.match(await labels(), /Restores up to/);
    await press('freeze-1');
    assert.match(await labels(), /Unfreeze/);
  } else {
    await select('offer', 1);
    await press('freeze');
  }
  await press('reroll');
  assert.deepEqual((await state()).state.offers[1], ['Bat', true]);
  if (!touch) {
    assert.match(await labels(), /Unfreeze/);
    await shot('frozen');
    await press('freeze-1');
    assert.deepEqual((await state()).state.offers[1], ['Bat', false]);
    assert.doesNotMatch(await labels(), /Unfreeze/);
  }
  await press('reset');
  await press('fresh');
  for (const [floor, slots, gold, beats] of [
    [1, [0], 1, 1],
    [2, [0, 1], 1, 7],
    [3, [2, 3, 0], 0, 22],
    [4, [0, 1, 2], 0, 24],
  ]) {
    assert.equal((await state()).state.floor, floor);
    for (const i of slots) {
      if (touch || floor === 1 || (floor === 3 && i === 3)) await select('offer', i);
      if (floor === 1) {
        assert.match(await labels(), /HP and survives/);
        await shot('physician');
        await press('card-rules');
        await shot('rules');
        await press('card-rules');
      }
      if (floor === 3 && i === 3) {
        assert.match(await labels(), /Victim ×2 → ×3/);
        assert.match(await labels(), /Revive 2 → 3 · Fuse · 3 gold left/);
        await shot('third');
      }
      await press(touch ? 'buy' : 'buy-' + i);
      assert.equal((await state()).state.offers[i], null);
    }
    assert.equal((await state()).state.gold, gold);
    if (!touch && floor === 2) {
      await drag(0, 1);
      await reload();
      await drag(1, 0);
    }
    if (floor === 3) {
      const start = (await state()).state.team;
      const pair = async () => {
        await member('Physician');
        await press('fuse');
        await member('Victim');
      };
      await pair();
      if (width === 320) {
        await page.setViewportSize({ width: 568, height: 320 });
        await advance();
        await shot('landscape');
        await page.setViewportSize({ width, height });
        await advance();
      }
      assert((await state()).editor.impossible);
      await press('clear');
      await press('item-revive');
      assert(!(await has('confirm')));
      await shot('impossible');
      await press('cancel');
      assert.deepEqual((await state()).state.team, start);
      await pair();
      await press('death');
      await press('item-heal');
      await press('slot-death-R');
      await shot('first-fusion');
      await press('confirm');
    }
    if (floor === 4) {
      const before = (await state()).state;
      await member('Victim');
      await press('fuse');
      // Check the first page before member() can auto-page to an offscreen partner.
      const partner = before.team.findIndex((u) => u.body.hero === 'Planter');
      const target = 'team-' + partner;
      const checkPicker = async () => {
        const tiles = (await state()).controls.map(([id]) => id).filter(id => /^team-\d+$/.test(id));
        assert.deepEqual(tiles, [target], width + ' must open on the only eligible partner');
        assert.match(await labels(), /Victim .*pick partner/);
        assert.match(await labels(), /Can fuse/);
        assert.match(await labels(), /Unavailable/);
        if (!touch) {
          assert.match(await labels(), /Offers/);
          assert(!(await has('freeze-4')), 'picker keeps offers visible and inactive');
        }
      };
      await checkPicker();
      if (touch) {
        await press('team-more');
        assert(!(await has(target)));
        await shot('source');
      }
      assert.match(await labels(), /Selected/);
      await press('cancel');
      assert.deepEqual((await state()).state, before);
      await member('Victim');
      await press('fuse');
      await checkPicker();
      await shot('partners');
      await member('Planter');
      await press('item-summon');
      await press('slot-revive-L');
      await press('read-build');
      assert.match(await labels(), /rescuer/);
      await shot('second-rules');
      await press('close-read');
      await press('confirm');
      const team = (await state()).state.team;
      assert.deepEqual(
        team.map((u) => u.body.hero),
        ['Bat', 'Spore', 'Victim'],
      );
      assert.deepEqual(
        team[2].graph.nodes.map((n) => [n.key, n.amount]),
        [
          ['death', 1],
          ['revive', 3],
          ['heal', 1],
          ['summon', 3],
        ],
      );
      await member('Victim');
      await shot('fused');
      assert.match(await labels(), /Victim ×3 · Next copy · Revive 3 → 4/);
      await press('inspect-heal');
      assert.match(await labels(), /Physician ×1 · Next copy · Heal 1 → 2/);
      await shot('donor');
      await press('inspect-summon');
      assert.match(await labels(), /Planter ×3 · Next copy · Treant 3 → 4/);
      await press('close-inspect');
    }
    await watch('fight', beats);
    if (beats === 1) {
      await page.waitForFunction(() => !arenaReview.playing);
      assert.match(await labels(), /Victory|Defeat|Draw/);
    } else {
      await press('pause');
      await press('next-beat');
      await press('next-beat');
      await press('event-log');
      assert((await state()).battle_view.inspect_open);
      await press('close-inspect');
      await restoreBattle();
      if (floor === 4) {
        await restoreBattle();
        await shot('battle');
      }
      await press('prev-beat');
    }
    await press('exit');
    await reload();
    console.log(width, 'floor', floor, 'gold', gold, 'beats', beats);
  }
  const end = (await state()).state;
  assert.equal(end.floor, 5);
  assert.equal(end.lives, 1);
  assert.match(await labels(), /1 life/);
  await shot('shop5');
  await member('Bat');
  await press('back');
  await press('close-inspect');
  await reload();
  assert.equal((await state()).state.team[1].body.hero, 'Bat');
  const saved = page.url();
  await watch('replay', 24);
  await press('seek');
  await restoreBattle();
  await press('exit');
  assert.equal(page.url(), saved);
  assert.equal((await state()).state.floor, 5);
  await member('Bat');
  await press('front');
  await press('close-inspect');
  await watch('fight', 25);
  await press('exit');
  await reload();
  assert.equal((await state()).state.phase, 'Over');
  assert.match(await labels(), /New run/);
  await press('fight');
  assert.equal((await state()).state.floor, 1);
  assert.equal((await state()).state.lives, 4);
  await press('reset');
  await press('fresh');
  assert.equal((await state()).state.team.length, 0);
  await page.goto(url + '#run-372.arena.constellation.run.v1=%xx');
  await page.reload();
  await ready();
  assert((await state()).state.failed);
  assert(page.url().endsWith('%xx'));
  assert.deepEqual(errors, []);
  await page.close();
}
(async () => {
  const args =
    process.platform === 'darwin'
      ? ['--use-gl=angle', '--use-angle=metal', '--enable-gpu']
      : ['--use-gl=angle', '--use-angle=swiftshader-webgl', '--enable-unsafe-swiftshader'];
  const browser = await chromium.launch({ args });
  try {
    await Promise.all(
      [
        [960, 600],
        [320, 568],
      ].map(([w, h]) => play(browser, w, h)),
    );
    await Promise.all(
      [
        [375, 667],
        [390, 844],
      ].map(([w, h]) => play(browser, w, h)),
    );
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
