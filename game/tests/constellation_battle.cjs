// Run after scripts/arena-review walk, with the same Playwright installation.
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { pathToFileURL } = require('node:url');
const { chromium } = require('playwright');
const root = path.resolve(process.env.CARGO_TARGET_DIR || 'target', 'arena-review');
const out = process.argv[2];
if (out) fs.mkdirSync(out, { recursive: true });

async function play(browser, width, height) {
  const touch = width < 800;
  const page = await browser.newPage({ viewport: { width, height }, hasTouch: touch });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const read = () => page.evaluate(() => arenaReview);
  const wait = async (frames = 0) => {
    await page.waitForFunction(
      (n) => window.arenaReview?.battle_view && arenaReview.app_frames > n + 4,
      frames,
    );
    return read();
  };
  const load = async (name) => {
    await page.goto(pathToFileURL(path.join(root, 'record-' + name + '.html')).href);
    return wait();
  };
  const shot = async (name) => {
    if (out) await page.screenshot({ path: path.join(out, width + '-' + name + '.png') });
  };
  // Start counting settled frames after the input actually reached egui.
  // The draw loop may run between reading a control and dispatching its event.
  async function afterInput(s, counter) {
    await page.waitForFunction(([k, n]) => arenaReview[k] > n, [counter, s[counter]]);
    const frames = await page.evaluate(() => arenaReview.app_frames);
    await page.waitForFunction((n) => arenaReview.app_frames > n, frames);
    return read();
  }
  async function press(id) {
    const s = await read();
    const c = s.controls.find((c) => c[0] === id);
    assert.ok(c, width + ' missing ' + id + ' at ' + s.state.beat);
    if (touch) await page.touchscreen.tap(c[1], c[2]);
    else await page.mouse.click(c[1], c[2]);
    const done = await afterInput(s, 'pointer_releases');
    if (!touch) await page.mouse.move(2, 2);
    return done;
  }
  async function key(k) {
    const s = await read();
    await page.keyboard.press(k);
    return afterInput(s, 'key_presses');
  }
  async function seek(sec) {
    const s = await read();
    const [, l, t, r, b] = s.control_rects.find((c) => c[0] === 'seek');
    const x = Math.min(r - 1, l + Math.max(1, ((r - l) * sec) / s.battle_view.total));
    await page.mouse.click(x, (t + b) / 2);
    return afterInput(s, 'pointer_releases');
  }
  function checkBounds(s) {
    for (const [key, x, y, r] of s.exchange) {
      assert.ok(
        x - r >= 0 && x + r <= width && y - r >= 0 && y + r <= height,
        width + ' clips ' + key + ' at ' + s.state.beat,
      );
    }
  }
  const visible = (s) => ['hp', 'status_ids', 'active', 'casts', 'events'].map((k) => s.battle_view[k]);
  try {
    let s = await load('sources');
    s = await key(']');
    s = await key(']');
    assert.equal(s.battle_view.status_ids.length, 3);
    await shot('sources');
    for (const [id] of s.battle_view.status_ids) {
      let card = await press('status-' + id);
      assert.equal(card.battle_view.inspect_status, id);
      assert.ok(card.graphs[0].circle_d >= 15);
      await shot('application-' + id);
      if (width === 320) {
        await page.setViewportSize({ width: 568, height: 320 });
        assert.equal((await wait(card.app_frames)).battle_view.inspect_status, id);
        await page.setViewportSize({ width, height });
        await wait((await read()).app_frames);
      }
      assert.deepEqual(visible(await press('close-inspect')), visible(s));
    }
    await key(']');
    s = await key(']');
    assert.ok(s.battle_view.events.some(([, d]) => d.kind === 'Heal'));
    assert.ok(s.battle_view.events.some(([, d]) => d.kind === 'Hit'));
    checkBounds(s);
    assert.ok(s.exchange.some(([key]) => key === 'swap'));
    assert.ok(s.exchange.some(([key]) => key === 'expose'));
    await shot('two-branches');
    // Protector's Shield was spent on the preceding hit. Wizard's
    // remaining Shield is a separate application on the same bearer.
    const node = (key) => s.exchange.find(([k]) => k === key);
    const tapNode = async ([, x, y]) => {
      const before = await read();
      if (touch) await page.touchscreen.tap(x, y);
      else await page.mouse.click(x, y);
      return afterInput(before, 'pointer_releases');
    };
    const words = (card) => card.text_rects.map(([text]) => text).join(' ');
    if (width === 320 || width === 390) {
      const [, healX] = node('heal');
      for (const word of ['Heal 3', 'on block'])
        assert.ok(s.text_rects.some(([text, l, , r]) =>
          text === word && Math.abs((l + r) / 2 - healX) < 1), word + ' drifted onto a different branch');
    }
    if (width === 390) {
      const [, cx] = s.controls.find(([id]) => id === 'unit-1');
      for (const [id, bearer] of s.battle_view.status_ids) {
        if (bearer !== 1) continue;
        const [, x] = s.controls.find(([k]) => k === 'status-' + id);
        assert.ok(Math.abs(x - cx) < 4, 'Trickster chip at ' + x + ' vs ' + cx);
      }
    }
    if (width === 320) {
      const [, healX] = node('heal');
      const shield = s.exchange.find(([k, x]) => k === 'shield' && Math.abs(x - healX) < 1);
      const graph = await tapNode(shield);
      await shot('spent-graph');
      const rules = await press('card-rules');
      await shot('spent-rules');
      for (const card of [graph, rules]) {
        assert.match(words(card), /Protector/);
        assert.match(words(card), /Shield · spent/);
        assert.match(words(card), /Heal/);
        assert.doesNotMatch(words(card), /Blocks the next/);
      }
      const live = s.battle_view.status_ids.find(([, bearer]) => bearer === 1);
      assert.ok(live);
      await press('application-' + live[0]);
      const current = await press('card-rules');
      await shot('live-rules');
      assert.match(words(current), /Wizard/);
      assert.match(words(current), /Shield 1/);
      assert.match(words(current), /Missile/);
      assert.doesNotMatch(words(current), /Protector|Heal/);
      await press('close-inspect');
    }
    if (width === 960) {
      for (const w of [960, 800, 810, 820, 900, 930, 1024, 640, 790, 799, 801]) {
        const h = w === 1024 ? 640 : 600;
        await page.setViewportSize({ width: w, height: h });
        s = await wait((await read()).app_frames);
        const missile = node('shot');
        const [, x, y] = missile;
        await page.mouse.move(x, y);
        const hover = await wait((await read()).app_frames);
        const stable = await wait(hover.app_frames);
        assert.equal(stable.card_key, 'shot');
        assert.deepEqual(stable.card, hover.card);
        await shot('hover-' + w);
        const pinned = await tapNode(missile);
        assert.ok(pinned.battle_view.inspect_pinned);
        await shot('missile-' + w);
        assert.deepEqual(pinned.card, hover.card);
        const [left, , right] = pinned.card;
        const clear = (l, r, name) => assert.ok(r < left || l > right,
          w + ' card ' + pinned.card + ' overlaps ' + name + ' at ' + [l, r]);
        for (const [k, cx, , r] of s.exchange) clear(cx - r, cx + r, k);
        for (const word of ['Heal 3', 'Missile 3', 'Expose 1', 'on block']) {
          const caption = s.text_rects.find(([t]) => t === word);
          assert.ok(caption, w + ' missing ' + word);
          clear(caption[1] - 2, caption[3] + 2, word);
        }
        // Below 800 the card may cover the inactive back ranks. Protect
        // both actors and their health, damage and graph at every width.
        for (const [id, l, , r] of s.control_rects)
          if (/^unit-(graph-)?(1|12)$/.test(id) || (w >= 800 && /^unit-\d+$/.test(id)))
            clear(l, r, id);
        if (w >= 800)
          for (const [cx, , r] of s.orbs) clear(cx - r, cx + r, 'orb');
        for (const [, label, cx, , r] of s.numbers) clear(cx - r, cx + r, label);
        assert.equal(pinned.graphs[0].nodes, 2);
        await press('close-inspect');
        const closed = await wait((await read()).app_frames);
        assert.deepEqual(closed.exchange, s.exchange);
        assert.deepEqual(closed.orbs, s.orbs);
        assert.equal(closed.battle_time, s.battle_time);
      }
      await page.goto(pathToFileURL(path.join(root, 'impact.html')).href);
      await wait();
      for (const w of [800, 960, 640]) {
        await page.setViewportSize({ width: w, height });
        s = await wait((await read()).app_frames);
        const missile = node('shot');
        await page.mouse.move(missile[1], missile[2]);
        const hover = await wait((await read()).app_frames);
        await shot('impact-hover-' + w);
        const pinned = await tapNode(missile);
        await shot('impact-pin-' + w);
        assert.ok(pinned.battle_view.inspect_pinned);
        assert.deepEqual(pinned.card, hover.card);
        const [left, , right] = pinned.card;
        for (const view of [hover, pinned]) {
          assert.equal(view.graphs[0].nodes, 6);
          assert.match(words(view), /another ally/);
          const labels = view.text_rects.filter(([t]) => ['another ally', 'on block', 'on', 'block'].includes(t));
          assert.ok(labels.length >= 3);
          for (const [i, [text, l, t, r, b]] of labels.entries()) {
            assert.ok(l >= left + 6 && r <= right - 6, w + ' guided label at edge: ' + text);
            for (const [, x, y, x1, y1] of labels.slice(0, i))
              assert.ok(x1 <= l || r <= x || y1 <= t || b <= y, w + ' colliding ' + text);
          }
        }
        for (const [, label, x, , r] of s.numbers) assert.ok(x + r < left, w + ' hidden ' + label);
        await press('close-inspect');
        const closed = await wait((await read()).app_frames);
        assert.deepEqual(closed.orbs, s.orbs);
        assert.deepEqual(closed.exchange, s.exchange);
      }
      await page.setViewportSize({ width, height });
    }
    if ([320, 375, 390, 960].includes(width)) {
      await page.goto(pathToFileURL(path.join(root, 'crowd.html')).href);
      await wait();
      await key(']');
      const wave = await key(']');
      assert.equal(wave.exchange.length, 7);
      assert.equal(wave.battle_view.casts.length, 4);
      await shot('crowd-rest');
      if (width === 320 || width === 390) {
        const card = await press('unit-graph-51');
        assert.ok(card.graphs.some((g) => g.nodes === 6), JSON.stringify(card.graphs));
        await shot('protector');
        await press('close-inspect');
      }
      const log = await press('event-log');
      assert.match(words(log), /Scroll/);
      await shot('crowd-log');
      await page.mouse.move(width / 2, height / 2);
      await page.mouse.wheel(0, 900);
      await page.waitForFunction(() => arenaReview.text_rects.some(([t]) => t.includes('↑')));
      await shot('crowd-scrolled');
      await press('close-inspect');
    }
    if (width === 320) {
      await page.goto(pathToFileURL(path.join(root, 'block.html')).href);
      await wait();
      await shot('block');
    }
    s = await load('shield-counter');
    const { focus, landings } = s.battle_view;
    assert.equal(s.battle_time, 0);
    const first = await key(']');
    await page.reload();
    assert.deepEqual(visible(await wait()), visible(first));
    await press('reset');
    await page.reload();
    const reset = await wait();
    assert.equal(reset.battle_time, 0);
    assert.deepEqual(reset.battle_view.hp, s.battle_view.hp);
    for (let i = 0; i < 6; i++) {
      const beat = await key(']');
      assert.equal(beat.battle_view.casts.length, 1, 'Shield actor ' + i);
      if (width === 960 && i >= 4) {
        for (const w of [800, 960, 640, 820, 1024]) {
          await page.setViewportSize({ width: w, height });
          const field = await wait((await read()).app_frames);
          const missile = field.exchange.find(([k]) => k === 'shot');
          await shot('shield-field-' + w + '-' + i);
          await page.mouse.move(missile[1], missile[2]);
          const hover = await wait((await read()).app_frames);
          assert.equal(hover.card_key, 'shot');
          await shot('shield-hover-' + w + '-' + i);
          const pinned = await tapNode(missile);
          assert.ok(pinned.battle_view.inspect_pinned);
          assert.deepEqual(pinned.card, hover.card);
          await shot('shield-pin-' + w + '-' + i);
          const [l, t, r, b] = pinned.card;
          const clear = (x, label) => assert.ok(x < l, w + ' beat ' + i + ': ' + label + ' at ' + x + ' under ' + l);
          for (const [id, , , right] of field.control_rects)
            if (/^(unit|status|spent)-/.test(id)) clear(right, id);
          for (const [x, , radius] of field.orbs) clear(x + radius, 'orb');
          for (const [k, x, , radius] of field.exchange) clear(x + radius, k);
          for (const [, label, x, , radius] of field.numbers) clear(x + radius, label);
          assert.ok(field.controls.some(([id]) => id === 'unit-16'));
          assert.ok(field.controls.some(([id]) => id === (i === 4 ? 'status-3' : 'spent-3')));
          if (i === 5) assert.deepEqual(field.numbers.map((n) => n[1]), ['−6', '×2']);
          for (const view of [hover, pinned]) {
            const graph = view.graphs[0];
            assert.equal(graph.nodes, i === 4 ? 4 : 6);
            const [x0, y0, x1, y1] = graph.bounds;
            assert.ok(x0 >= l && y0 >= t && x1 <= r && y1 <= b, w + ' clipped Shield tree ' + graph.bounds);
            assert.match(words(view), /Missile 3/);
          }
          await press('close-inspect');
          const closed = await wait((await read()).app_frames);
          assert.deepEqual(closed.exchange, field.exchange);
          assert.deepEqual(closed.orbs, field.orbs);
          assert.equal(closed.battle_time, field.battle_time);
        }
        await page.setViewportSize({ width, height });
        await wait((await read()).app_frames);
      }
    }
    for (const i of [2, 4]) {
      const mid = await seek(landings[i] + 0.18);
      assert.equal(mid.state.beat, i);
      await press('unit-2');
      const closed = await press('close-inspect');
      assert.deepEqual(visible(mid), visible(closed));
      assert.equal(closed.battle_time, mid.battle_time);
      assert.equal(closed.playing, false);
      await press('pause');
      const paused = await press('pause');
      assert.ok(paused.battle_time > mid.battle_time);
      assert.deepEqual(paused.battle_view.hp, mid.battle_view.hp);
    }
    const before = await seek(focus[3]);
    const shield = before.battle_view.events.find(([e, d]) => d.kind === 'Strike' && e.target === 2);
    assert.deepEqual([shield[0].consumed[0].absorbed, shield[1].hp_lost], [2, 0]);
    const impact = await seek(focus[5]);
    const missile = impact.battle_view.events.find(([, d]) => d.kind === 'Hit');
    assert.deepEqual([missile[0].hp_delta, missile[1].hp_lost], [-6, 1]);
    await press('event-log');
    await shot('log');
    await press('close-inspect');
    const count = () =>
      page.evaluate(() => arenaAudioLog.events.filter((e) => e.cue.startsWith('impact_')).length);
    const contacts = await count();
    assert.deepEqual(visible(await seek(focus[3])), visible(before));
    await key(']');
    await key('[');
    assert.equal(await count(), contacts);
    await page.reload();
    assert.deepEqual(visible(await wait()), visible(before));
    for (const name of ['summon', 'return', 'effects', 'crowd']) {
      const start = await load(name);
      const n = start.battle_view.focus.length;
      const seen = [];
      for (let i = 0; i < n; i++) {
        const step = await key(']');
        assert.equal(step.state.beat, i, name + ' forward');
        checkBounds(step);
        seen.push(visible(step));
        if (name === 'crowd')
          assert.equal(step.battle_view.casts.length, [0, 4, 3, 0, 0, 3, 2, 2, 0, 1, 2, 0][i]);
        if ([0, 1, 2].includes(i) || (name === 'effects' && i === 14)) await shot(name + '-' + i);
      }
      for (let i = n - 2; i >= 0; i--)
        assert.deepEqual(visible(await key('[')), seen[i], name + ' seek ' + i);
    }
    if (width === 320 || width === 960) {
      for (const [name, index] of [
        ['historical', 175],
        ['dense', 89],
      ]) {
        const { battle_view: b } = await load(name);
        let at = await seek(b.focus[index]);
        for (let i = 0; i < 4 && at.state.beat !== index; i++)
          at = await key(at.state.beat < index ? ']' : '[');
        assert.equal(at.state.beat, index);
        await shot(name);
        assert.equal(at.replay, null);
        if (name === 'historical') {
          const row = at.battle_view.lines[1];
          assert.equal(row.length, 47);
          for (let i = 0; i < row.length; i += 5) {
            assert.equal(at.state.beat, index);
            for (const id of row.slice(i, i + 5)) {
              assert.ok(
                at.controls.some(([key]) => key === 'unit-' + id),
                'missing rank ' + id,
              );
            }
            if (i === 45) await shot('last-page');
            at = await press('ranks');
          }
        }
        const unit = at.battle_view.status_ids.find(([, id]) =>
          at.controls.some(([key]) => key === 'unit-' + id),
        )[1];
        const card = await press('unit-' + unit);
        assert.ok(card.battle_view.inspect_open);
        assert.ok(card.graphs.length, 'missing graph on ' + name);
        await shot(name + '-inspect');
        await press('close-inspect');
        await seek(b.total);
        await seek(0);
      }
    }
    assert.deepEqual(errors, []);
    console.log(width + 'x' + height + ' record playback, inspection, ordered hits and reverse seek OK');
  } finally {
    await page.close();
  }
}
(async () => {
  const browser = await chromium.launch({
    args:
      process.platform === 'darwin'
        ? ['--use-gl=angle', '--use-angle=metal', '--enable-gpu']
        : ['--enable-unsafe-swiftshader'],
  });
  try {
    for (const [w, h] of [
      [320, 568],
      [375, 667],
      [390, 720],
      [568, 320],
      [720, 390],
      [960, 600],
    ]) {
      if (!process.env.BATTLE_WIDTH || w === Number(process.env.BATTLE_WIDTH)) await play(browser, w, h);
    }
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
