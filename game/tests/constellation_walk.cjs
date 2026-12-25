// Inputs go through the canvas. The read-only probe supplies hit centres,
// bounding rects and serializable state, never a shortcut to a later step.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright');
const fixture = require('../fixtures/constellation/shield-counter.json');
const [, , directory, shots] = process.argv;
const expected = { id: 17701, seed: 177, graphs: [fixture.build], beats: fixture.beats };
if (shots) fs.mkdirSync(shots, { recursive: true });

const BANNED_TEXT = /\b(application|absorption|amplified|impact)\b|hit\(s\)/i;

function gpuArgs() {
  if (process.platform === 'darwin') {
    return ['--use-gl=angle', '--use-angle=metal', '--enable-gpu'];
  }
  return ['--use-gl=angle', '--use-angle=swiftshader-webgl', '--enable-unsafe-swiftshader'];
}

function checkGeometry(snap, context) {
  const [vw, vh] = snap.viewport || [0, 0];
  assert.ok(vw > 0 && vh > 0, `Missing viewport in ${context}`);
  const tol = 1.5;
  const texts = snap.text_rects || [];
  const circles = snap.node_circles || [];
  for (const row of texts) {
    const [text, x0, y0, x1, y1, px0, py0, px1, py1] = row;
    assert.ok(
      !BANNED_TEXT.test(text),
      `Banned wording in ${context}: "${text}"`,
    );
    assert.ok(
      x0 >= -tol && y0 >= -tol && x1 <= vw + tol && y1 <= vh + tol,
      `Text clipped outside ${vw}x${vh} in ${context}: "${text}" [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}]`,
    );
    if (px0 !== undefined && px1 !== undefined && px1 > px0 && py1 > py0) {
      assert.ok(
        x0 >= px0 - tol && y0 >= py0 - tol && x1 <= px1 + tol && y1 <= py1 + tol,
        `Text outside owning panel in ${context}: "${text}" [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}] panel [${px0.toFixed(1)},${py0.toFixed(1)},${px1.toFixed(1)},${py1.toFixed(1)}]`,
      );
    }
    for (const [key, cx, cy, r] of circles) {
      const nx = Math.max(x0, Math.min(cx, x1));
      const ny = Math.max(y0, Math.min(cy, y1));
      const dist = Math.hypot(cx - nx, cy - ny);
      assert.ok(
        dist >= r - 1.0,
        `Text overlaps circle "${key}" in ${context}: "${text}" [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}] vs (${cx.toFixed(1)},${cy.toFixed(1)},r=${r.toFixed(1)}) dist=${dist.toFixed(1)}`,
      );
    }
  }
  for (let i = 0; i < texts.length; i++) {
    const [aText, ax0, ay0, ax1, ay1] = texts[i];
    for (let j = i + 1; j < texts.length; j++) {
      const [bText, bx0, by0, bx1, by1] = texts[j];
      const overlap =
        ax0 < bx1 - 0.5 && bx0 < ax1 - 0.5 && ay0 < by1 - 0.5 && by0 < ay1 - 0.5;
      assert.ok(
        !overlap,
        `Text rects overlap in ${context}: "${aText}" [${ax0.toFixed(1)},${ay0.toFixed(1)},${ax1.toFixed(1)},${ay1.toFixed(1)}] vs "${bText}" [${bx0.toFixed(1)},${by0.toFixed(1)},${bx1.toFixed(1)},${by1.toFixed(1)}]`,
      );
    }
  }
  const rects = snap.control_rects || [];
  for (let i = 0; i < rects.length; i++) {
    const [aId, ax0, ay0, ax1, ay1] = rects[i];
    for (let j = i + 1; j < rects.length; j++) {
      const [bId, bx0, by0, bx1, by1] = rects[j];
      const overlap =
        ax0 < bx1 - 0.5 && bx0 < ax1 - 0.5 && ay0 < by1 - 0.5 && by0 < ay1 - 0.5;
      assert.ok(
        !overlap,
        `Interactive rects overlap in ${context}: ${aId} [${ax0.toFixed(1)},${ay0.toFixed(1)},${ax1.toFixed(1)},${ay1.toFixed(1)}] vs ${bId} [${bx0.toFixed(1)},${by0.toFixed(1)},${bx1.toFixed(1)},${by1.toFixed(1)}]`,
      );
    }
  }
}

async function createHelpers(page, origin, device, phone) {
  const state = () => page.evaluate(() => window.arenaReview);
  const settle = () =>
    page.evaluate(
      () =>
        new Promise((resolve) => {
          let count = 4;
          const frame = () => (--count ? requestAnimationFrame(frame) : resolve());
          requestAnimationFrame(frame);
        }),
    );
  const ready = async (screen) => {
    await page.waitForFunction(
      (s) => window.arenaReview?.state.screen === s,
      screen,
      { timeout: 25000 },
    );
    await settle();
  };
  async function open(scene, screen) {
    await page.goto(origin + '/' + scene + '.html');
    await ready(screen);
  }
  async function at(id) {
    const { controls } = await state();
    const found = controls.find(([name]) => name === id);
    assert.ok(found, `Missing ${id} on ${device} in ${JSON.stringify(controls.map((c) => c[0]))}`);
    return found.slice(1);
  }
  async function press(id) {
    const [x, y] = await at(id);
    if (phone) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 60 });
    await settle();
  }
  async function shot(key) {
    if (shots) await page.screenshot({ path: path.join(shots, `${device}-${key}.png`) });
  }
  async function check(label) {
    checkGeometry(await state(), `${device}/${label}`);
  }
  const contains = async (id) => (await state()).controls.some(([name]) => name === id);
  return { state, settle, ready, open, at, press, shot, check, contains };
}

async function runKeyboardFusion(origin) {
  const browser = await chromium.launch({ args: gpuArgs() });
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 180)));
  const h = await createHelpers(page, origin, 'desktop-kbd', false);
  try {
    await h.open('fusion', 'Fusion');
    // Focus the canvas purely via DOM .focus() (no mouse/touch clicks!)
    await page.evaluate(() => document.querySelector('#arena').focus());
    await h.settle();

    const focusAndEnter = async (targetId) => {
      for (let k = 0; k < 50; k++) {
        if ((await h.state()).focused === targetId) {
          await page.keyboard.press('Enter');
          await h.settle();
          return;
        }
        await page.keyboard.press('Tab');
        await h.settle();
      }
      const snap = await h.state();
      throw new Error(
        `Tab could not focus ${targetId} (last focused=${snap.focused}, controls=${JSON.stringify(snap.controls.map((c) => c[0]))})`,
      );
    };

    await focusAndEnter('wound');
    assert.equal((await h.state()).state.ally, true, 'kbd switched to Ally Hurt');

    // Test Escape clears selection via keyboard
    await focusAndEnter('item-expose');
    assert.equal((await h.state()).picked, 'expose', 'kbd selected Expose');
    await page.keyboard.press('Escape');
    await h.settle();
    assert.equal((await h.state()).picked, null, 'Escape cleared Expose selection');

    // Re-focus canvas cleanly and complete the full guided fusion via keyboard only
    await focusAndEnter('item-expose');
    assert.equal((await h.state()).picked, 'expose');
    await focusAndEnter('slot-shield-R');
    assert.ok((await h.state()).placed.includes('expose'), 'kbd placed Expose on Shield R');

    await focusAndEnter('item-shot');
    assert.equal((await h.state()).picked, 'shot');
    await focusAndEnter('slot-expose-U');
    assert.ok((await h.state()).placed.includes('shot'), 'kbd placed Missile on Expose U');

    await focusAndEnter('confirm');
    await h.ready('Ready');
    assert.deepEqual((await h.state()).graph, fixture.build, 'kbd fusion produced exact guided build');
    assert.deepEqual(errors, []);
    console.log('keyboard-only fusion (Tab/Enter/Escape) OK');
  } finally {
    await page.close();
    await browser.close();
  }
}

async function walk(origin, cfg) {
  const { device, size, phone, fullSuite, dpr2 } = cfg;
  const launchArgs = dpr2
    ? [...gpuArgs(), '--force-device-scale-factor=2', `--window-size=${size.width},${size.height}`]
    : gpuArgs();
  const browser = await chromium.launch({ args: launchArgs });
  const recordVideo = device === 'phone' && shots ? { dir: shots, size } : undefined;
  const pageOpts = dpr2
    ? { viewport: null, hasTouch: phone }
    : { viewport: size, hasTouch: phone, isMobile: phone, recordVideo };
  const page = await browser.newPage(pageOpts);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 180)));
  page.on('console', (m) => {
    if (m.type() === 'error') console.error(device, m.text().slice(0, 250));
  });
  const h = await createHelpers(page, origin, device, phone);

  try {
    // 1. Scale screen + words/colour toggles + Credits modal
    await h.open('scale', 'Scale');
    if (dpr2) {
      const dpr = await page.evaluate(() => window.devicePixelRatio);
      assert.equal(dpr, 2, `Expected devicePixelRatio=2 on ${device}, got ${dpr}`);
      const [vw, vh] = (await h.state()).viewport;
      assert.equal(vw, size.width, `Expected viewport width ${size.width} on ${device}, got ${vw}`);
      assert.equal(vh, size.height, `Expected viewport height ${size.height} on ${device}, got ${vh}`);
    }
    await h.check('scale');
    await h.shot('scale');
    await h.press('words');
    await h.press('colour');
    await h.check('scale-silhouette');
    if (fullSuite) {
      await h.shot('scale-silhouette');
      await h.press('words');
      await h.press('colour');
      await h.press('credits');
      await h.check('credits-modal');
      await h.shot('credits');
      await h.press('close-credits');
      await h.check('scale-after-credits');
    }

    // 2. Direct battle beat open + reset
    await h.open('block', 'Battle');
    assert.equal((await h.state()).state.beat, 2);
    assert.equal((await h.state()).playing, false);
    assert.deepEqual((await h.state()).replay, expected);
    await h.check('battle-block-entry');
    await h.press('reset');
    await h.ready('Shop');
    assert.equal((await h.state()).state.bought, false);

    // 3. Direct fusion open + Cancel preserves triple without spending it
    await h.open('fusion', 'Fusion');
    assert.ok((await h.state()).state.bought);
    await h.check('fusion-entry');
    await h.press('cancel');
    await h.ready('Shop');
    assert.ok(await h.contains('fuse'));

    // 4. Shop -> Buy -> Fuse
    await h.open('shop', 'Shop');
    await page.evaluate(() => localStorage.setItem('ordinary-save-probe', 'unchanged'));
    assert.equal(await h.contains('fuse'), false);
    assert.equal((await h.state()).graph.nodes[2].amount, 1);
    await h.check('shop');
    await h.shot('shop');
    await h.press('buy');
    assert.equal((await h.state()).graph.nodes[2].amount, 2);
    await h.check('shop-bought');
    await h.press('fuse');
    await h.ready('Fusion');
    assert.equal((await h.state()).graph.nodes[0].key, 'strike');
    await h.check('fusion-strike');

    // 5. Switch triggers mid-edit and back preserves BOTH drafts (+ undo covers switch)
    await h.press('item-heal');
    await h.press('slot-strike-U');
    assert.ok((await h.state()).placed.includes('heal'), 'Heal placed on After Strike');
    await h.press('wound');
    assert.equal((await h.state()).state.ally, true);
    assert.deepEqual((await h.state()).placed.slice().sort(), ['heal', 'shield', 'thorn']);
    await h.press('strike');
    assert.ok((await h.state()).placed.includes('heal'), 'After Strike draft preserved after switch');

    // 6. Dead-end refusal on After Strike (keeps selection & explains why)
    if (fullSuite) {
      await h.press('clear');
      await h.press('item-expose');
      await h.press('slot-strike-R');
      await h.press('item-heal');
      await h.press('slot-expose-U');
      await h.press('item-shot');
      await h.press('slot-expose-D');
      // Now placing Thorns on strike U leaves 0 outputs while Shield is still unplaced -> dead end!
      await h.press('item-thorn');
      await h.press('slot-strike-U');
      const deadSnap = await h.state();
      assert.equal(deadSnap.picked, 'thorn', 'dead-end refusal keeps selection');
      assert.ok(
        deadSnap.message && deadSnap.message.includes('Shield'),
        `dead-end refusal should name remaining ability, got: ${deadSnap.message}`,
      );
      assert.ok(!deadSnap.placed.includes('thorn'), 'dead-end placement did not attach');
      await h.check('fusion-dead-end');
    }

    // Switch to Ally Hurt (preserved intact!)
    await h.press('wound');
    assert.equal((await h.state()).state.ally, true);
    await h.check('fusion-wound');

    // Inspect placed Shield & pick Expose (verifies defects #1 and #3 on all sizes)
    await h.press('node-shield');
    assert.equal((await h.state()).selected_node, 'shield');
    assert.ok(await h.contains('return'), 'Return button visible when Shield selected');
    await h.check('fusion-tap-shield');
    if (phone) await h.shot('tap-shield');

    await h.press('item-expose');
    assert.equal((await h.state()).picked, 'expose');
    await h.check('fusion-pick-expose');
    if (phone) await h.shot('pick-expose');

    // 7. Invalid tap/drop keeps selection and explains
    await h.press('item-shot');
    await h.press('node-thorn');
    const invSnap = await h.state();
    assert.equal(invSnap.picked, 'shot', 'invalid drop keeps selection');
    assert.ok(
      invSnap.message && invSnap.message.includes('Thorns'),
      `invalid drop should explain with name, got: ${invSnap.message}`,
    );
    await h.check('fusion-invalid-drop');

    // Clear + Undo restores Ally Hurt draft
    await h.press('clear');
    assert.deepEqual((await h.state()).placed, []);
    await h.press('undo');
    assert.deepEqual((await h.state()).placed.slice().sort(), ['heal', 'shield', 'thorn']);
    await h.shot('fusion');

    // 8. Place Expose (drag on desktop, tap on phone)
    if (phone) {
      await h.press('item-expose');
      await h.press('slot-shield-R');
    } else {
      const [x, y] = await h.at('item-expose');
      const [u, v] = await h.at('slot-shield-R');
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(u, v, { steps: 14 });
      await h.settle();
      await page.mouse.up();
      await h.settle();
    }
    assert.equal(await h.contains('confirm'), false);

    // 9. Drag cancel with Escape (desktop)
    if (!phone && fullSuite) {
      const [x, y] = await h.at('item-shot');
      const [u, v] = await h.at('slot-expose-U');
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(u, v, { steps: 10 });
      await h.settle();
      await page.keyboard.press('Escape');
      await h.settle();
      await page.mouse.up();
      await h.settle();
      assert.ok(!(await h.state()).placed.includes('shot'), 'Escape cancelled drag');
    }

    // 10. Different legal build can fuse & see result, but Fight is disabled + edit-again works
    if (fullSuite) {
      await h.press('item-shot');
      await h.press('slot-expose-D');
      await h.press('confirm');
      await h.ready('Ready');
      const altSnap = await h.state();
      assert.equal(altSnap.can_fight, false, 'alternate build cannot fight guided recording');
      assert.equal(await h.contains('fight'), false, 'Fight disabled for alternate build');
      assert.ok(await h.contains('edit-again'), 'edit-again button shown');
      await h.check('ready-alt-build');
      await h.press('edit-again');
      await h.ready('Fusion');
      // Tap-to-inspect placed circle (does NOT return on first tap!) then press Return
      await h.press('node-shot');
      assert.ok((await h.state()).placed.includes('shot'), 'first tap inspects, does not return');
      assert.equal((await h.state()).selected_node, 'shot');
      assert.ok(await h.contains('return'), 'Return button visible when placed node selected');
      await h.press('return');
      assert.ok(!(await h.state()).placed.includes('shot'), 'Return button returned shot');
    }

    // 11. Place Missile on Expose ↑ -> tap-to-inspect & Return -> re-place -> Read build -> Confirm
    await h.press('item-shot');
    await h.press('slot-expose-U');
    await h.press('node-shot');
    assert.ok((await h.state()).placed.includes('shot'), 'tap inspects without returning');
    await h.press('return');
    assert.equal(await h.contains('confirm'), false);
    await h.press('item-shot');
    await h.press('slot-expose-U');
    await h.check('fusion-placed');
    await h.shot('placed');

    if (!phone) {
      assert.equal(await h.contains('read-build'), false, 'Desktop Fusion omits Read button');
      const placedTexts = (await h.state()).text_rects.map((r) => r[0]).join('\n');
      assert.ok(
        placedTexts.includes('When another ally loses HP') &&
          placedTexts.includes('Missile 2 at the exposed unit'),
        'Desktop Fusion shows live read.rs text in message panel',
      );
    } else if (fullSuite) {
      await h.press('read-build');
      await h.check('fusion-read');
      await h.press('close-read');
    }

    await h.press('confirm');
    await h.ready('Ready');
    assert.deepEqual((await h.state()).graph, fixture.build);
    assert.equal((await h.state()).can_fight, true);
    await h.check('ready-guided');
    await h.shot('ready');

    // 12. Battle: Wound -> Grant -> Block -> inspect Shield & Thorns -> Impact -> Replay -> Next -> Reload
    const [fx, fy] = await h.at('fight');
    if (phone) await page.touchscreen.tap(fx, fy);
    else await page.mouse.click(fx, fy, { delay: 40 });
    await page.waitForFunction(
      () =>
        window.arenaReview?.state.screen === 'Battle' &&
        window.arenaReview.controls.some(([id]) => id === 'pause'),
      null,
      { timeout: 25000 },
    );
    await h.press('pause');
    assert.equal((await h.state()).playing, false);
    if ((await h.state()).state.beat !== 0) {
      await h.press('wound');
    }
    assert.equal((await h.state()).state.beat, 0);
    await h.check('battle-wound');
    if (device === 'phone' || device === 'se' || device === 'phone2x') {
      assert.ok(await h.contains('open-inspect'), `${device} battle keeps Open button`);
      const woundTexts = (await h.state()).text_rects.map((r) => r[0]).join('\n');
      assert.ok(
        woundTexts.includes('When another ally loses HP'),
        `${device} battle inspect panel shows generated read text`,
      );
    }
    await h.shot('wound');

    await h.press('step');
    await h.check('battle-grant');
    await h.shot('grant');

    await h.press('step');
    await h.press('inspect-shield');
    if (await h.contains('close-inspect')) {
      await h.check('battle-block-sheet');
      await h.shot('block-sheet');
      await h.press('close-inspect');
    }
    const block = await h.state();
    assert.equal(block.focus, 11);
    assert.deepEqual(block.replay, expected);
    assert.equal(block.state.beat, 2);
    const beat = block.replay.beats[2];
    assert.deepEqual(
      beat.statuses.map((s) => [s.root, s.charges, s.bearer, s.remaining]),
      [
        [1, 1, 2, [3, 4, 5]],
        [2, 1, 2, []],
        [4, 1, 3, []],
      ],
    );
    assert.deepEqual(
      beat.waves[1].map((e) => [e.node, e.hp_delta]),
      [
        [3, 1],
        [4, 0],
      ],
    );
    await h.check('battle-block');
    await h.shot('block');
    assert.deepEqual(beat.waves[0][0].consumed, [{ status: 11, charges: 1, absorbed: 1 }]);

    await h.press('inspect-thorn');
    if (await h.contains('close-inspect')) {
      await h.press('close-inspect');
    }
    assert.equal((await h.state()).focus, 12);

    await h.press('step');
    const result = await h.state();
    assert.equal(result.state.beat, 3);
    assert.deepEqual(result.replay.beats[3].hp, [
      [1, 1],
      [2, 3],
      [3, 2],
    ]);
    assert.equal(result.replay.beats[3].waves[0][0].hp_delta, -4);
    assert.deepEqual(result.replay.beats[3].waves[0][0].consumed, [
      { status: 13, charges: 1, absorbed: 0 },
    ]);
    await h.check('battle-impact');
    await h.shot('impact');

    if (fullSuite) {
      await h.press('replay');
      assert.equal((await h.state()).state.beat, 0);
      await page.waitForFunction(() => window.arenaReview.state.beat === 3, null, {
        timeout: 30000,
      });
      await h.settle();
      assert.deepEqual((await h.state()).replay, result.replay);
    }

    await h.press('next');
    await h.ready('Next');
    await page.reload();
    await h.ready('Next');
    assert.deepEqual((await h.state()).graph, fixture.build);
    await h.check('next-reload');
    await h.shot('reload');

    await h.press('stack-next');
    assert.equal((await h.state()).graph.nodes[5].amount, 3);
    assert.deepEqual((await h.state()).replay, result.replay);
    await h.press('replay');
    await page.waitForFunction(
      () =>
        window.arenaReview?.state.screen === 'Battle' &&
        window.arenaReview.controls.some(([id]) => id === 'impact'),
      null,
      { timeout: 25000 },
    );
    await h.settle();
    await h.press('impact');
    assert.equal((await h.state()).state.beat, 3);
    assert.deepEqual((await h.state()).replay, result.replay);
    assert.equal(
      await page.evaluate(() => localStorage.getItem('ordinary-save-probe')),
      'unchanged',
    );
    await h.press('reset');
    await h.ready('Shop');
    assert.equal((await h.state()).replay, null);
    assert.deepEqual(errors, []);
    console.log(
      device,
      `(${size.width}x${size.height}${dpr2 ? '@2x' : ''}) seed 177: scale -> shop -> fusion -> battle -> replay -> reload -> reset OK`,
    );
  } catch (e) {
    await h.shot('failure');
    console.error(device, errors, (await h.state())?.state);
    throw e;
  } finally {
    await page.close();
    if (recordVideo) await page.video().saveAs(path.join(shots, 'phone.webm'));
    await browser.close();
  }
}

async function main() {
  const server = http.createServer((req, res) => {
    if (!/^\/(shop|fusion|wound|grant|block|impact|scale)\.html$/.test(req.url))
      return res.writeHead(204).end();
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    fs.createReadStream(path.join(directory, req.url)).pipe(res);
  });
  try {
    await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
    const origin = 'http://127.0.0.1:' + server.address().port;
    const viewports = [
      { device: 'desktop', size: { width: 960, height: 600 }, phone: false, fullSuite: true },
      { device: 'phone', size: { width: 390, height: 720 }, phone: true, fullSuite: true },
      {
        device: 'phone2x',
        size: { width: 390, height: 720 },
        phone: true,
        fullSuite: false,
        dpr2: true,
      },
      { device: 'se', size: { width: 375, height: 667 }, phone: true, fullSuite: false },
      { device: 'tiny', size: { width: 320, height: 568 }, phone: true, fullSuite: false },
    ];
    await Promise.all([
      ...viewports.map((vp) => walk(origin, vp)),
      runKeyboardFusion(origin),
    ]);
  } finally {
    server.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
