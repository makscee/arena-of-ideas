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

const BANNED_TEXT = /\b(application|absorption|amplified|impact)\b|hit\(s\)|\b[0-9]+g\b|4\s*\/\s*1/i;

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
  const rects = snap.control_rects || [];
  const selectedKey = snap.selected_node || null;
  const hasExplicitRing = selectedKey
    ? circles.some(([k]) => k === `${selectedKey}-ring`)
    : false;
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
      const effR = !hasExplicitRing && selectedKey && key === selectedKey ? r + 4.0 : r;
      const nx = Math.max(x0, Math.min(cx, x1));
      const ny = Math.max(y0, Math.min(cy, y1));
      const dist = Math.hypot(cx - nx, cy - ny);
      assert.ok(
        dist >= effR - 1.0,
        `Text overlaps circle "${key}" in ${context}: "${text}" [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}] vs (${cx.toFixed(1)},${cy.toFixed(1)},r=${effR.toFixed(1)}) dist=${dist.toFixed(1)}`,
      );
    }
    for (const [cid, cx0, cy0, cx1, cy1] of rects) {
      const ownsText =
        px0 !== undefined &&
        Math.abs(px0 - cx0) <= 2.5 &&
        Math.abs(py0 - cy0) <= 2.5 &&
        Math.abs(px1 - cx1) <= 2.5 &&
        Math.abs(py1 - cy1) <= 2.5;
      if (ownsText) continue;
      const overlap =
        x0 < cx1 - 0.5 && cx0 < x1 - 0.5 && y0 < cy1 - 0.5 && cy0 < y1 - 0.5;
      assert.ok(
        !overlap,
        `Text overlaps foreign control "${cid}" in ${context}: "${text}" [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}] vs [${cx0.toFixed(1)},${cy0.toFixed(1)},${cx1.toFixed(1)},${cy1.toFixed(1)}]`,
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
  for (let gi = 0; gi < (snap.graphs || []).length; gi++) {
    const g = snap.graphs[gi];
    assert.equal(
      g.painted_edges,
      Math.max(0, g.nodes - 1),
      `Dropped graph connection in ${context} graph#${gi}: nodes=${g.nodes} painted_edges=${g.painted_edges}`,
    );
    assert.deepEqual(
      g.filled_nodes,
      g.active_nodes,
      `Filled nodes do not equal visible active nodes in ${context} graph#${gi}: filled=${JSON.stringify(g.filled_nodes)} active=${JSON.stringify(g.active_nodes)}`,
    );
  }
}

async function createHelpers(page, origin, device, phone) {
  const state = () => page.evaluate(() => window.arenaReview);
  let lastAction = 'init';
  const maxInputWait = { step: 'none', ms: 0 };
  const recordWait = (step, startMs) => {
    const ms = Date.now() - startMs;
    if (
      !step.startsWith('ready:') &&
      !step.includes('replay playback reached final beat') &&
      ms > maxInputWait.ms
    ) {
      maxInputWait.step = step;
      maxInputWait.ms = ms;
    }
  };

  const waitNextAppFrame = async (afterFrame, label, timeout = 10000) => {
    const t0 = Date.now();
    try {
      await page.waitForFunction(
        (f) => (window.arenaReview?.app_frames ?? 0) > f,
        afterFrame,
        { timeout },
      );
      recordWait(`frame:${label}`, t0);
    } catch {
      const cur = await state();
      throw new Error(
        `input never reached the app (no follow-up frame): ${label} on ${device} (prev=${lastAction}, pointer_releases=${cur?.pointer_releases}, key_presses=${cur?.key_presses}, app_frames before=${afterFrame} after=${cur?.app_frames})`,
      );
    }
  };

  const waitPointerRelease = async (id, beforeRel, beforeFrames, timeout = 10000) => {
    const t0 = Date.now();
    try {
      await page.waitForFunction(
        (rel) => (window.arenaReview?.pointer_releases ?? 0) > rel,
        beforeRel,
        { timeout },
      );
      recordWait(`release:${id}`, t0);
    } catch {
      const cur = await state();
      throw new Error(
        `input never reached the app: ${id} on ${device} (prev=${lastAction}, pointer_releases before=${beforeRel} after=${cur?.pointer_releases}, app_frames before=${beforeFrames} after=${cur?.app_frames})`,
      );
    }
    const seenFrame = (await state()).app_frames ?? 0;
    await waitNextAppFrame(seenFrame, id, timeout);
  };

  const waitKeyProcessed = async (key, contextId, beforeKeys, beforeFrames, timeout = 10000) => {
    const t0 = Date.now();
    try {
      await page.waitForFunction(
        (k) => (window.arenaReview?.key_presses ?? 0) > k,
        beforeKeys,
        { timeout },
      );
      recordWait(`key:${key}:${contextId}`, t0);
    } catch {
      const cur = await state();
      throw new Error(
        `input never reached the app: key ${key} (${contextId}) on ${device} (prev=${lastAction}, key_presses before=${beforeKeys} after=${cur?.key_presses}, app_frames before=${beforeFrames} after=${cur?.app_frames})`,
      );
    }
    const seenFrame = (await state()).app_frames ?? 0;
    await waitNextAppFrame(seenFrame, `key ${key} (${contextId})`, timeout);
  };

  const waitState = async (fn, arg, desc, timeout = 5000) => {
    const t0 = Date.now();
    try {
      await page.waitForFunction(fn, arg, { timeout });
      recordWait(`state:${desc}`, t0);
    } catch {
      const cur = await state();
      throw new Error(
        `action did not take effect after input reached the app: ${desc} on ${device} (prev=${lastAction}, pointer_releases=${cur?.pointer_releases}, key_presses=${cur?.key_presses}, app_frames=${cur?.app_frames}, screen=${cur?.state?.screen}, bought=${cur?.state?.bought}, amount=${cur?.graph?.nodes?.[2]?.amount}, ally=${cur?.state?.ally}, placed=${JSON.stringify(cur?.placed)}, picked=${JSON.stringify(cur?.picked)})`,
      );
    }
  };

  const waitDraft = async (expectedAlly, expectedPlaced, desc) => {
    const target = expectedPlaced.slice().sort();
    await waitState(
      ([ally, exp]) => {
        const s = window.arenaReview;
        if (!s || s.state?.ally !== ally || !Array.isArray(s.placed)) return false;
        const cur = s.placed.slice().sort();
        return cur.length === exp.length && cur.every((v, i) => v === exp[i]);
      },
      [expectedAlly, target],
      desc,
    );
    const snap = await state();
    assert.equal(snap.state.ally, expectedAlly, desc);
    assert.deepEqual(snap.placed.slice().sort(), target, desc);
  };

  const waitPlaced = async (expectedPlaced, desc) => {
    const target = expectedPlaced.slice().sort();
    await waitState(
      (exp) => {
        const s = window.arenaReview;
        if (!s || !Array.isArray(s.placed)) return false;
        const cur = s.placed.slice().sort();
        return cur.length === exp.length && cur.every((v, i) => v === exp[i]);
      },
      target,
      desc,
    );
    assert.deepEqual((await state()).placed.slice().sort(), target, desc);
  };

  const waitPicked = async (expectedKey, desc) => {
    await waitState(
      (k) => window.arenaReview?.picked === k,
      expectedKey,
      desc,
    );
    assert.equal((await state()).picked, expectedKey, desc);
  };

  const waitSelected = async (expectedKey, desc) => {
    await waitState(
      (k) => window.arenaReview?.selected_node === k,
      expectedKey,
      desc,
    );
    assert.equal((await state()).selected_node, expectedKey, desc);
  };

  const ready = async (screen) => {
    const t0 = Date.now();
    await page.waitForFunction(
      (s) => window.arenaReview?.state.screen === s && (window.arenaReview?.app_frames ?? 0) > 0,
      screen,
      { timeout: 25000 },
    );
    recordWait(`ready:${screen}`, t0);
    const curFrame = (await state()).app_frames ?? 0;
    await waitNextAppFrame(curFrame, `ready(${screen})`);
  };

  async function open(scene, screen) {
    lastAction = `open(${scene})`;
    await page.goto(origin + '/' + scene + '.html');
    await ready(screen);
  }
  async function at(id, timeout = 5000) {
    const t0 = Date.now();
    try {
      await page.waitForFunction(
        (target) => window.arenaReview?.controls?.some(([name]) => name === target),
        id,
        { timeout },
      );
      recordWait(`at:${id}`, t0);
    } catch {
      const cur = await state();
      throw new Error(
        `Missing ${id} on ${device} after prev=${lastAction} (pointer_releases=${cur?.pointer_releases}, key_presses=${cur?.key_presses}, app_frames=${cur?.app_frames}, screen=${cur?.state?.screen}, placed=${JSON.stringify(cur?.placed)}, picked=${JSON.stringify(cur?.picked)}, controls=${JSON.stringify((cur?.controls || []).map((c) => c[0]))})`,
      );
    }
    const { controls } = await state();
    const found = controls.find(([name]) => name === id);
    return found.slice(1);
  }
  async function press(id) {
    const [x, y] = await at(id);
    const before = await state();
    const beforeRel = before?.pointer_releases ?? 0;
    const beforeFrames = before?.app_frames ?? 0;
    lastAction = `press(${id})`;
    if (phone) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 60 });
    await waitPointerRelease(id, beforeRel, beforeFrames);
  }
  async function pressKey(key, contextId) {
    const before = await state();
    const beforeKeys = before?.key_presses ?? 0;
    const beforeFrames = before?.app_frames ?? 0;
    lastAction = `key(${key}:${contextId})`;
    await page.keyboard.press(key);
    await waitKeyProcessed(key, contextId, beforeKeys, beforeFrames);
  }
  let cdpSession = null;
  async function touchDrag(fromId, toId) {
    if (!cdpSession) cdpSession = await page.context().newCDPSession(page);
    const [x0, y0] = await at(fromId);
    const [x1, y1] = await at(toId);
    lastAction = `touchDrag(${fromId}->${toId})`;
    await cdpSession.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x: x0, y: y0, id: 1 }],
    });
    const steps = 14;
    for (let i = 1; i <= steps; i++) {
      const t = i / steps;
      await cdpSession.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t, id: 1 }],
      });
    }
    const beforeEnd = await state();
    await waitNextAppFrame(beforeEnd?.app_frames ?? 0, `touch-hover-${toId}`);
    const beforeUp = await state();
    await cdpSession.send('Input.dispatchTouchEvent', {
      type: 'touchEnd',
      touchPoints: [],
    });
    await waitPointerRelease(
      `touchDrag(${fromId}->${toId})`,
      beforeUp?.pointer_releases ?? 0,
      beforeUp?.app_frames ?? 0,
    );
  }
  async function shot(key) {
    if (shots) await page.screenshot({ path: path.join(shots, `${device}-${key}.png`) });
  }
  async function check(label) {
    checkGeometry(await state(), `${device}/${label}`);
  }
  const contains = async (id) => (await state()).controls.some(([name]) => name === id);
  const longestWait = () => `${maxInputWait.step}=${maxInputWait.ms}ms`;
  return {
    state,
    waitNextAppFrame,
    waitPointerRelease,
    waitState,
    waitDraft,
    waitPlaced,
    waitPicked,
    waitSelected,
    ready,
    open,
    at,
    press,
    pressKey,
    touchDrag,
    shot,
    check,
    contains,
    longestWait,
  };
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
    const f0 = (await h.state()).app_frames ?? 0;
    await page.evaluate(() => document.querySelector('#arena').focus());
    await h.waitNextAppFrame(f0, 'canvas-focus');

    const focusAndEnter = async (targetId) => {
      for (let k = 0; k < 50; k++) {
        if ((await h.state()).focused === targetId) {
          await h.pressKey('Enter', targetId);
          return;
        }
        await h.pressKey('Tab', `seek-${targetId}`);
      }
      const snap = await h.state();
      throw new Error(
        `Tab could not focus ${targetId} (last focused=${snap.focused}, controls=${JSON.stringify(snap.controls.map((c) => c[0]))})`,
      );
    };

    await focusAndEnter('wound');
    await h.waitDraft(true, ['heal', 'shield', 'thorn'], 'kbd switched to Ally Hurt');

    // Test Escape clears selection via keyboard
    await focusAndEnter('item-expose');
    await h.waitPicked('expose', 'kbd selected Expose');
    await h.pressKey('Escape', 'clear-selection');
    await h.waitPicked(null, 'Escape cleared Expose selection');

    // Re-focus canvas cleanly and complete the full guided fusion via keyboard only,
    // verifying automatic focus advance (pick -> first legal output; place -> next item or confirm).
    await focusAndEnter('item-expose');
    await h.waitPicked('expose', 'kbd re-selected Expose');
    await h.waitState(
      () => (window.arenaReview?.focused ?? '').startsWith('slot-'),
      null,
      'picking by keyboard focused first legal output',
    );
    await focusAndEnter('slot-shield-R');
    await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'kbd placed Expose on Shield R');
    await h.waitState(
      () => window.arenaReview?.focused === 'item-shot',
      null,
      'placing Expose by keyboard focused next inventory item (item-shot)',
    );

    await h.pressKey('Enter', 'auto-focused-item-shot');
    await h.waitPicked('shot', 'kbd selected Missile without extra Tab');
    await h.waitState(
      () => (window.arenaReview?.focused ?? '').startsWith('slot-'),
      null,
      'picking Missile by keyboard focused first legal output',
    );
    await focusAndEnter('slot-expose-U');
    await h.waitPlaced(['expose', 'heal', 'shield', 'shot', 'thorn'], 'kbd placed Missile on Expose U');
    await h.waitState(
      () => window.arenaReview?.focused === 'confirm',
      null,
      'placing last ability by keyboard focused confirm',
    );

    await h.pressKey('Enter', 'auto-focused-confirm');
    await h.ready('Ready');
    assert.deepEqual((await h.state()).graph, fixture.build, 'kbd fusion produced exact guided build');
    assert.deepEqual(errors, []);
    console.log(`keyboard-only fusion (Tab/Enter/Escape + auto-focus) OK [longestWait ${h.longestWait()}]`);
  } finally {
    await page.close();
    await browser.close();
  }
}

async function runPauseWaveProof(origin) {
  const browser = await chromium.launch({ args: gpuArgs() });
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 180)));
  const h = await createHelpers(page, origin, 'pause-wave', false);
  try {
    await h.open('wound', 'Battle');
    // Start playback from Wound -> Grant wave 0
    await h.press('pause');
    await h.waitState(
      () => window.arenaReview?.battle_view?.beat === 1 && window.arenaReview?.battle_view?.wave_index === 0,
      null,
      'entered Grant wave 0',
      15000,
    );
    await h.press('pause'); // Freeze mid-Grant wave 0
    const grantSnap0 = (await h.state()).battle_view;
    assert.equal(grantSnap0.wave_index, 0, 'Pause kept Grant in wave 0');
    assert.deepEqual(grantSnap0.active, [1], 'Grant wave 0 fires Shield only');
    assert.ok(
      !grantSnap0.narration.includes('Thorns'),
      `Grant wave 0 narration must not mention Thorns yet: "${grantSnap0.narration}"`,
    );
    assert.equal(
      grantSnap0.status_ids.some(([, , root]) => root === 2),
      false,
      'Grant wave 0 must not show Thorns status yet',
    );
    await h.check('battle-grant-wave0-paused');
    // Hold paused for 450ms and confirm frame state stays identical
    await page.waitForTimeout(450);
    await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'grant-paused-hold');
    const grantSnap1 = (await h.state()).battle_view;
    assert.deepEqual(grantSnap1, grantSnap0, 'Grant wave 0 state changed while paused');

    // Resume and verify it reaches settled Grant wave 1 in order
    await h.press('pause');
    await h.waitState(
      () => window.arenaReview?.battle_view?.beat === 1 && window.arenaReview?.battle_view?.wave_index === 1,
      null,
      'Resume reached Grant wave 1',
      10000,
    );
    const grantSettled = (await h.state()).battle_view;
    assert.deepEqual(grantSettled.active, [2], 'Grant wave 1 fires Thorns only');
    assert.ok(grantSettled.narration.includes('Thorns 1'), 'Grant wave 1 mentions Thorns 1');

    // Continue into Block wave 0 -> Pause -> verify identical -> Resume -> Block wave 1
    await h.waitState(
      () => window.arenaReview?.battle_view?.beat === 2 && window.arenaReview?.battle_view?.wave_index === 0,
      null,
      'entered Block wave 0',
      15000,
    );
    await h.press('pause'); // Freeze mid-Block wave 0
    const blockSnap0 = (await h.state()).battle_view;
    assert.equal(blockSnap0.wave_index, 0, 'Pause kept Block in wave 0');
    assert.deepEqual(blockSnap0.active, [1], 'Block wave 0 fires Shield only');
    assert.ok(
      !blockSnap0.narration.includes('Heal') && !blockSnap0.narration.includes('Expose'),
      `Block wave 0 narration must not mention Heal/Expose yet: "${blockSnap0.narration}"`,
    );
    assert.equal(
      blockSnap0.status_ids.some(([, , root]) => root === 4),
      false,
      'Block wave 0 must not show Expose status yet',
    );
    await h.check('battle-block-wave0-paused');
    await page.waitForTimeout(450);
    await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'block-paused-hold');
    const blockSnap1 = (await h.state()).battle_view;
    assert.deepEqual(blockSnap1, blockSnap0, 'Block wave 0 state changed while paused');

    await h.press('pause'); // Resume
    await h.waitState(
      () => window.arenaReview?.battle_view?.beat === 2 && window.arenaReview?.battle_view?.wave_index === 1,
      null,
      'Resume reached Block wave 1',
      10000,
    );
    const blockSettled = (await h.state()).battle_view;
    assert.deepEqual(blockSettled.active, [3, 4], 'Block wave 1 fires Heal and Expose, not Shield');
    assert.ok(
      (await h.state()).graphs.some((g) => g.nodes === 4 && JSON.stringify(g.filled_nodes) === '[3,4]'),
      'The Shield that blocked fills Heal and Expose in its own graph',
    );
    assert.ok(
      blockSettled.narration.includes('Heal') && blockSettled.narration.includes('Expose'),
      'Block wave 1 mentions Heal and Expose',
    );
    assert.deepEqual(errors, []);
    console.log(`pause mid-wave (Grant wave0 + Block wave0) OK [longestWait ${h.longestWait()}]`);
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
    // 1. Scale screen: true 132/96/66 square wells, Words invariance, 30/22/18/15 strip, 5-col names, Colour off
    await h.open('scale', 'Scale');
    if (dpr2) {
      const dpr = await page.evaluate(() => window.devicePixelRatio);
      assert.equal(dpr, 2, `Expected devicePixelRatio=2 on ${device}, got ${dpr}`);
      const [vw, vh] = (await h.state()).viewport;
      assert.equal(vw, size.width, `Expected viewport width ${size.width} on ${device}, got ${vw}`);
      assert.equal(vh, size.height, `Expected viewport height ${size.height} on ${device}, got ${vh}`);
    }
    await h.check('scale');
    const scaleBefore = await h.state();
    const scaleTexts = scaleBefore.text_rects.map((r) => r[0]);
    for (const expectedLbl of ['Shield 2', 'Thorns 1', 'Heal 1', 'Expose 1', 'Missile 2']) {
      assert.ok(
        scaleTexts.includes(expectedLbl),
        `${device}/scale should show full-size node label "${expectedLbl}"`,
      );
    }
    // Assert true 132, 96, 66 square wells!
    assert.equal(scaleBefore.scale_wells.length, 3, `${device}/scale should have 3 square wells`);
    const expectedWellSizes = [132, 96, 66];
    for (let wi = 0; wi < 3; wi++) {
      const [x0, y0, x1, y1] = scaleBefore.scale_wells[wi];
      const w = x1 - x0;
      const ht = y1 - y0;
      assert.ok(
        Math.abs(w - expectedWellSizes[wi]) <= 0.6 && Math.abs(ht - expectedWellSizes[wi]) <= 0.6,
        `${device}/scale well#${wi} expected ${expectedWellSizes[wi]}x${expectedWellSizes[wi]}, got ${w.toFixed(1)}x${ht.toFixed(1)}`,
      );
    }
    await h.shot('scale');

    // Toggle Words OFF and assert graph bounds are identical (no jump or resize!).
    await h.press('words');
    await h.check('scale-no-words');
    const scaleNoWords = await h.state();
    assert.equal(
      scaleNoWords.graphs.length,
      scaleBefore.graphs.length,
      `${device}/scale graph count changed on Words toggle`,
    );
    for (let gi = 0; gi < scaleBefore.graphs.length; gi++) {
      for (let bi = 0; bi < 4; bi++) {
        assert.ok(
          Math.abs(scaleNoWords.graphs[gi].bounds[bi] - scaleBefore.graphs[gi].bounds[bi]) <= 0.6,
          `${device}/scale graph#${gi} moved on Words toggle: before=${JSON.stringify(scaleBefore.graphs[gi].bounds)} after=${JSON.stringify(scaleNoWords.graphs[gi].bounds)}`,
        );
      }
    }
    // Toggle Words back ON, Colour OFF -> capture Colour-off 3-col shot (with strip on desktop)
    await h.press('words');
    await h.press('colour');
    await h.check('scale-3-mono');
    await h.shot('scale-3-mono');

    // Assert exact 30/22/18/15 smallest-readable-size strip + arrows (behind switch on phones)
    const verifySizeStrip = async () => {
      const snap = await h.state();
      assert.equal(
        snap.scale_size_strip.length,
        4,
        `${device}/scale should have 4 smallest-readable-size pairs`,
      );
      const wantDiams = [30, 22, 18, 15];
      for (let si = 0; si < 4; si++) {
        const [d, edges] = snap.scale_size_strip[si];
        assert.ok(
          Math.abs(d - wantDiams[si]) <= 0.2,
          `${device}/scale size strip #${si} expected ${wantDiams[si]}px, got ${d}px`,
        );
        assert.equal(edges, 1, `${device}/scale size strip #${si} (${d}px) lost its arrow`);
      }
    };
    if (phone) {
      await h.press('scale-tab-sizes');
      await h.check('scale-sizes-mono');
      await verifySizeStrip();
      await h.shot('scale-sizes-mono');
      await h.press('scale-tab-wells');
    } else {
      await verifySizeStrip();
    }

    // Switch to 5 columns (Colour off) -> assert all ability names appear with Words on, capture shot
    await h.press('scale-5');
    await h.check('scale-5-mono');
    const scale5Texts = (await h.state()).text_rects.map((r) => r[0]);
    for (const expectedLbl of ['Shield 2', 'Thorns 1', 'Heal 1', 'Expose 1', 'Missile 2']) {
      assert.ok(
        scale5Texts.includes(expectedLbl),
        `${device}/scale-5 should show ability name "${expectedLbl}" with Words on`,
      );
    }
    await h.shot('scale-5-mono');

    // Restore Colour ON and 3 columns
    await h.press('colour');
    await h.press('scale-3');
    if (fullSuite) {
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
    const shopTexts = (await h.state()).text_rects.map((r) => r[0]);
    for (const expectedCap of ['opponent', 'on apply', 'hurt ally', 'on grant', 'on block']) {
      assert.ok(
        shopTexts.includes(expectedCap),
        `${device}/shop should render edge caption "${expectedCap}", got: ${JSON.stringify(shopTexts)}`,
      );
    }
    await h.shot('shop');
    await h.press('buy');
    await h.waitState(
      () =>
        window.arenaReview?.state.bought === true &&
        window.arenaReview?.graph?.nodes?.[2]?.amount === 2 &&
        window.arenaReview?.controls?.some(([name]) => name === 'fuse'),
      null,
      'buy purchase state (bought=true, amount=2, fuse available)',
    );
    assert.equal((await h.state()).graph.nodes[2].amount, 2);
    assert.equal(await h.contains('fuse'), true, 'fuse button available after buy');
    await h.check('shop-bought');
    await h.press('fuse');
    await h.ready('Fusion');
    assert.equal((await h.state()).graph.nodes[0].key, 'strike');
    await h.check('fusion-strike');

    // 5. Switch triggers mid-edit and back preserves BOTH drafts (+ undo covers switch)
    await h.press('item-heal');
    await h.waitPicked('heal', 'picked Heal on After Strike');
    await h.press('slot-strike-U');
    await h.waitPlaced(['expose', 'heal', 'shot'], 'Heal placed on After Strike');
    await h.press('wound');
    await h.waitDraft(true, ['heal', 'shield', 'thorn'], 'switched to Ally Hurt');
    assert.equal(
      (await h.state()).message,
      'After Strike draft kept',
      `${device}: switching from non-empty After Strike should show draft kept message`,
    );
    await h.press('strike');
    await h.waitDraft(false, ['expose', 'heal', 'shot'], 'After Strike draft preserved after switch');
    assert.equal(
      (await h.state()).message,
      'Ally Hurt draft kept',
      `${device}: switching from non-empty Ally Hurt should show draft kept message`,
    );

    // 6. Dead-end refusal on After Strike (keeps selection & explains why)
    if (fullSuite) {
      await h.press('clear');
      await h.waitPlaced([], 'clear After Strike draft');
      await h.press('item-expose');
      await h.waitPicked('expose', 'pick Expose for dead-end test');
      await h.press('slot-strike-R');
      await h.waitPlaced(['expose'], 'place Expose on strike R');
      await h.press('item-heal');
      await h.waitPicked('heal', 'pick Heal for dead-end test');
      await h.press('slot-expose-U');
      await h.waitPlaced(['expose', 'heal'], 'place Heal on expose U');
      await h.press('item-shot');
      await h.waitPicked('shot', 'pick Missile for dead-end test');
      await h.press('slot-expose-D');
      await h.waitPlaced(['expose', 'heal', 'shot'], 'place Missile on expose D');
      // Now placing Thorns on strike U leaves 0 outputs while Shield is still unplaced -> dead end!
      await h.press('item-thorn');
      await h.waitPicked('thorn', 'pick Thorns for dead-end test');
      await h.press('slot-strike-U');
      await h.waitState(
        () => window.arenaReview?.picked === 'thorn' && window.arenaReview?.message?.includes('Shield'),
        null,
        'dead-end refusal message naming Shield',
      );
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
    await h.waitDraft(true, ['heal', 'shield', 'thorn'], 'switched back to Ally Hurt');
    await h.check('fusion-wound');

    // Inspect placed Shield at 3 of 5 ("Return branch · 3"), then hold Expose & Missile, and test Missile on Self
    await h.press('node-shield');
    await h.waitSelected('shield', 'tapped Shield at 3 of 5');
    assert.ok(await h.contains('return'), 'Return button visible when Shield selected');
    assert.ok(
      (await h.state()).text_rects.some((r) => r[0] === 'Return branch · 3'),
      `${device}: Shield at 3/5 should label Return button "Return branch · 3"`,
    );
    await h.check('fusion-tap-shield');
    if (phone) await h.shot('tap-shield');

    await h.press('item-expose');
    await h.waitPicked('expose', 'picked Expose at 3 of 5');
    await h.check('fusion-3of5-hold-expose');
    await h.shot('pick-expose');

    // 7. Hold Missile at 3 of 5, test invalid drop on occupied node, then place Missile on Self
    await h.press('item-shot');
    await h.waitPicked('shot', 'picked Missile at 3 of 5');
    await h.check('fusion-3of5-hold-shot');

    await h.press('node-thorn');
    await h.waitState(
      () => window.arenaReview?.picked === 'shot' && window.arenaReview?.message?.includes('Thorns'),
      null,
      'invalid drop refusal naming Thorns',
    );
    const invSnap = await h.state();
    assert.equal(invSnap.picked, 'shot', 'invalid drop keeps selection');
    assert.ok(
      invSnap.message && invSnap.message.includes('Thorns'),
      `invalid drop should explain with name, got: ${invSnap.message}`,
    );
    await h.check('fusion-invalid-drop');

    // Place Missile on Self (Wound ↑), verify geometry, then Undo back to 3 of 5
    await h.press('slot-wound-U');
    await h.waitPlaced(['heal', 'shield', 'shot', 'thorn'], 'Missile placed on Self');
    await h.check('fusion-shot-on-self');
    await h.press('undo');
    await h.waitPlaced(['heal', 'shield', 'thorn'], 'Undo reverted Missile on Self');

    // Clear + Undo restores Ally Hurt draft
    await h.press('clear');
    await h.waitPlaced([], 'Clear emptied Ally Hurt draft');

    // Widest legal graph check at 320 and 375: 5-column split (expose <- wound -> shield -> thorn -> shot + heal)
    if (device === 'tiny' || device === 'se') {
      await h.press('item-shield');
      await h.waitPicked('shield', 'wide: pick Shield');
      await h.press('slot-wound-R');
      await h.waitPlaced(['shield'], 'wide: Shield on wound R');
      await h.press('item-thorn');
      await h.waitPicked('thorn', 'wide: pick Thorns');
      await h.press('slot-shield-R');
      await h.waitPlaced(['shield', 'thorn'], 'wide: Thorns on shield R');
      await h.press('item-shot');
      await h.waitPicked('shot', 'wide: pick Missile');
      await h.press('slot-thorn-R');
      await h.waitPlaced(['shield', 'shot', 'thorn'], 'wide: Missile on thorn R');
      await h.press('item-expose');
      await h.waitPicked('expose', 'wide: pick Expose');
      await h.press('slot-wound-L');
      await h.waitPlaced(['expose', 'shield', 'shot', 'thorn'], 'wide: Expose on wound L (4/5)');
      await h.check('fusion-wide-mid');
      const wideMidSnap = await h.state();
      assert.ok(
        wideMidSnap.graphs[0].circle_d >= 27.5,
        `${device}/wide-mid circle diameter must be >= 28px, got ${wideMidSnap.graphs[0].circle_d}`,
      );
      await h.shot('wide-mid');

      await h.press('item-heal');
      await h.waitPicked('heal', 'wide: pick Heal');
      await h.press('slot-expose-D');
      await h.waitPlaced(['expose', 'heal', 'shield', 'shot', 'thorn'], 'wide: Heal on expose D (5/5)');
      await h.check('fusion-wide-full');
      const wideFullSnap = await h.state();
      assert.ok(
        wideFullSnap.graphs[0].circle_d >= 27.5,
        `${device}/wide-full circle diameter must be >= 28px, got ${wideFullSnap.graphs[0].circle_d}`,
      );
      await h.shot('wide-full');

      // Undo back to emptied draft, then Undo Clear to restore Ally Hurt draft
      for (let u = 0; u < 5; u++) await h.press('undo');
      await h.waitPlaced([], 'wide: undone back to empty draft');
    }

    await h.press('undo');
    await h.waitPlaced(['heal', 'shield', 'thorn'], 'Undo restored Ally Hurt draft');
    await h.shot('fusion');

    // 8. Place Expose on Shield → (4 of 5) via real touch drag on 390/375 or mouse drag on desktop
    if (device === 'phone' || device === 'se') {
      // Touch drag onto an occupied circle (Shield) must be refused with "already sits there"
      await h.touchDrag('item-expose', 'node-shield');
      await h.waitState(
        () =>
          window.arenaReview?.picked === 'expose' &&
          window.arenaReview?.message?.includes('already sits there'),
        null,
        'touch drag onto occupied Shield refused',
      );
      await h.touchDrag('item-expose', 'slot-shield-R');
    } else if (phone) {
      await h.press('item-expose');
      await h.waitPicked('expose', 'picked Expose for Shield R');
      await h.press('slot-shield-R');
    } else {
      const [x, y] = await h.at('item-expose');
      const [u, v] = await h.at('slot-shield-R');
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(u, v, { steps: 14 });
      await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'drag-hover-expose');
      const beforeUp = await h.state();
      await page.mouse.up();
      await h.waitPointerRelease(
        'drag-slot-shield-R',
        beforeUp.pointer_releases ?? 0,
        beforeUp.app_frames ?? 0,
      );
    }
    await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'Expose placed on Shield R (4 of 5)');
    assert.equal(await h.contains('confirm'), false);
    await h.check('fusion-4of5');

    await h.press('node-shield');
    await h.waitSelected('shield', 'Shield tapped at 4 of 5');
    assert.ok(await h.contains('return'), 'Return visible when Shield tapped at 4 of 5');
    assert.ok(
      (await h.state()).text_rects.some((r) => r[0] === 'Return branch · 4'),
      `${device}: Shield at 4/5 should label Return button "Return branch · 4"`,
    );
    await h.check('fusion-4of5-shield-tapped');
    await h.shot('4of5-shield');

    await h.press('return');
    await h.waitPlaced([], 'Return on Shield clears its whole subtree');
    await h.check('fusion-after-return');
    await h.press('undo');
    await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'Undo restored 4 of 5 after Return');

    // 9. Drag cancel with Escape (desktop)
    if (!phone && fullSuite) {
      const [x, y] = await h.at('item-shot');
      const [u, v] = await h.at('slot-expose-U');
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(u, v, { steps: 10 });
      await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'drag-hover-shot');
      await h.pressKey('Escape', 'drag-cancel');
      const beforeUp = await h.state();
      await page.mouse.up();
      await h.waitPointerRelease(
        'drag-cancel-up',
        beforeUp.pointer_releases ?? 0,
        beforeUp.app_frames ?? 0,
      );
      await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'Escape cancelled drag');
    }

    // 10. A different legal build has no recorded fight, but never dead-ends: edit again, or use the recorded build
    if (fullSuite) {
      await h.press('item-shot');
      await h.waitPicked('shot', 'picked Missile for alternate build');
      await h.press('slot-expose-D');
      await h.waitPlaced(['expose', 'heal', 'shield', 'shot', 'thorn'], 'placed Missile on Expose D');
      await h.press('confirm');
      await h.ready('Ready');
      const altSnap = await h.state();
      assert.equal(altSnap.can_fight, false, 'alternate build cannot fight guided recording');
      assert.equal(await h.contains('fight'), false, 'Fight disabled for alternate build');
      assert.ok(await h.contains('edit-again'), 'edit-again button shown');
      await h.check('ready-alt-build');
      await h.shot('ready-other-build');
      const otherBuild = page.url();
      await h.press('use-recorded');
      await h.waitState(() => window.arenaReview?.can_fight === true, null, 'recorded build loaded');
      assert.deepEqual((await h.state()).graph, fixture.build);
      await h.press('fight');
      await h.ready('Battle');
      // Return to the other build through its own link, as a player reopening it would.
      await page.goto('about:blank');
      await page.goto(otherBuild);
      await h.ready('Ready');
      await h.press('edit-again');
      await h.ready('Fusion');
      // Tap-to-inspect placed circle (does NOT return on first tap!) then press Return
      await h.press('node-shot');
      await h.waitSelected('shot', 'first tap inspects shot without returning');
      assert.ok((await h.state()).placed.includes('shot'), 'first tap inspects, does not return');
      assert.ok(await h.contains('return'), 'Return button visible when placed node selected');
      await h.press('return');
      await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'Return button returned shot');
    }

    // 11. Place Missile on Expose ↑ (via real touch drag on 390 and 375!) -> tap-to-inspect & Return -> re-place -> Confirm
    const cancelBefore = await h.at('cancel');
    const woundBefore = await h.at('wound');
    if (device === 'phone' || device === 'se') {
      await h.touchDrag('item-shot', 'slot-expose-U');
    } else {
      await h.press('item-shot');
      await h.waitPicked('shot', 'picked Missile for Expose U');
      await h.press('slot-expose-U');
    }
    await h.waitPlaced(['expose', 'heal', 'shield', 'shot', 'thorn'], 'placed Missile on Expose U');
    // Confirm Missile actually landed on Expose Up (not Thorns Right!)
    assert.equal(
      (await h.state()).can_fight,
      true,
      `${device}: dragging Missile to slot-expose-U must produce the exact guided build`,
    );
    const cancelAfter = await h.at('cancel');
    const woundAfter = await h.at('wound');
    assert.deepEqual(cancelAfter, cancelBefore, `${device}: Cancel button moved when inventory collapsed`);
    assert.deepEqual(woundAfter, woundBefore, `${device}: Trigger buttons moved when inventory collapsed`);
    await h.press('node-shot');
    await h.waitSelected('shot', 'tap inspects shot without returning');
    assert.ok((await h.state()).placed.includes('shot'), 'tap inspects without returning');
    await h.press('return');
    await h.waitPlaced(['expose', 'heal', 'shield', 'thorn'], 'returned shot before re-place');
    assert.equal(await h.contains('confirm'), false);
    await h.press('item-shot');
    await h.waitPicked('shot', 're-picked Missile');
    await h.press('slot-expose-U');
    await h.waitPlaced(['expose', 'heal', 'shield', 'shot', 'thorn'], 're-placed Missile on Expose U');
    await h.check('fusion-placed');
    const placedSnap = await h.state();
    const placedCaps = placedSnap.text_rects.map((r) => r[0]);
    for (const cap of ['hurt ally', 'on grant', 'on apply']) {
      assert.ok(
        placedCaps.includes(cap),
        `${device}/fusion-placed missing edge caption "${cap}" in ${JSON.stringify(placedCaps)}`,
      );
    }
    const onBlockCount = placedCaps.filter((t) => t === 'on block').length;
    assert.equal(
      onBlockCount,
      2,
      `${device}/fusion-placed should show "on block" twice, got ${onBlockCount} in ${JSON.stringify(placedCaps)}`,
    );
    if (!phone) {
      // Desktop 5/5 Fusion: whole drawing (nodes, labels, pills) stays centered with >= 12px margin on every side.
      const rootRow = placedSnap.text_rects.find((r) => r[0] === 'Shield 2');
      assert.ok(rootRow, 'desktop/fusion-placed missing Shield 2 label');
      const [, , , , , bx0, by0, bx1, by1] = rootRow;
      let minX = Infinity,
        maxX = -Infinity,
        minY = Infinity,
        maxY = -Infinity;
      for (const [text, x0, y0, x1, y1, px0, py0, px1, py1] of placedSnap.text_rects) {
        if (
          Math.abs(px0 - bx0) <= 1.5 &&
          Math.abs(py0 - by0) <= 1.5 &&
          Math.abs(px1 - bx1) <= 1.5 &&
          Math.abs(py1 - by1) <= 1.5
        ) {
          assert.ok(
            x0 >= bx0 + 11.5 && x1 <= bx1 - 11.5 && y0 >= by0 + 11.5 && y1 <= by1 - 11.5,
            `desktop/fusion-placed text "${text}" within 12px of board edge: [${x0.toFixed(1)},${y0.toFixed(1)},${x1.toFixed(1)},${y1.toFixed(1)}] board [${bx0.toFixed(1)},${by0.toFixed(1)},${bx1.toFixed(1)},${by1.toFixed(1)}]`,
          );
          minX = Math.min(minX, x0);
          maxX = Math.max(maxX, x1);
          minY = Math.min(minY, y0);
          maxY = Math.max(maxY, y1);
        }
      }
      for (const [cid, cx0, cy0, cx1, cy1] of placedSnap.control_rects) {
        if (cid.startsWith('slot-') || cid.startsWith('node-')) {
          assert.ok(
            cx0 >= bx0 + 11.5 && cx1 <= bx1 - 11.5 && cy0 >= by0 + 11.5 && cy1 <= by1 - 11.5,
            `desktop/fusion-placed control ${cid} within 12px of board edge: [${cx0.toFixed(1)},${cy0.toFixed(1)},${cx1.toFixed(1)},${cy1.toFixed(1)}] board [${bx0.toFixed(1)},${by0.toFixed(1)},${bx1.toFixed(1)},${by1.toFixed(1)}]`,
          );
          minX = Math.min(minX, cx0);
          maxX = Math.max(maxX, cx1);
          minY = Math.min(minY, cy0);
          maxY = Math.max(maxY, cy1);
        }
      }
      const leftMargin = minX - bx0;
      const rightMargin = bx1 - maxX;
      assert.ok(
        Math.abs(leftMargin - rightMargin) <= 10.0,
        `desktop/fusion-placed drawing not centered horizontally: left=${leftMargin.toFixed(1)} right=${rightMargin.toFixed(1)}`,
      );
    }
    await h.shot('placed');

    if (!phone) {
      const placedTexts = (await h.state()).text_rects.map((r) => r[0]).join('\n');
      assert.ok(
        placedTexts.includes('All five placed. Tap a circle to inspect or return, or Fuse.'),
        'Desktop Fusion shows All five placed message once complete',
      );
      assert.ok(
        placedTexts.includes('When another ally loses HP') &&
          placedTexts.includes('Missile 2 at the exposed unit'),
        'Desktop Fusion shows live read.rs text in message panel',
      );
    }
    // Read states the rules a player needs before the fight, at every size.
    await h.press('read-build');
    await h.check('fusion-read');
    const readText = (await h.state()).text_rects.map((r) => r[0]).join(' ').replace(/\s+/g, ' ');
    for (const rule of [
      'Doubles the next hit, then leaves.',
      'only when the bearer loses HP.',
      'block branches fire again while charges remain.',
    ]) {
      assert.ok(readText.includes(rule), `${device}/fusion-read is missing the rule "${rule}" in: ${readText}`);
    }
    await h.shot('read');
    await h.press('close-read');

    await h.press('confirm');
    await h.ready('Ready');
    assert.deepEqual((await h.state()).graph, fixture.build);
    assert.equal((await h.state()).can_fight, true);
    assert.ok(
      (await h.state()).text_rects.some((r) => r[0] === 'Grants on Ally Hurt'),
      `${device}/ready should caption front ally fragments "Grants on Ally Hurt"`,
    );
    await h.check('ready-guided');
    await h.shot('ready');

    // 12. Battle: Wound -> Grant -> Block -> inspect Shield & Thorns -> Impact -> Replay -> Next -> Reload
    await h.press('fight');
    await h.waitState(
      () =>
        window.arenaReview?.state.screen === 'Battle' &&
        window.arenaReview.controls.some(([id]) => id === 'pause'),
      null,
      'battle start with pause control',
      25000,
    );
    await h.press('pause');
    assert.equal((await h.state()).playing, false);
    if ((await h.state()).state.beat !== 0) {
      await h.press('wound');
    }
    assert.equal((await h.state()).state.beat, 0);
    await h.check('battle-wound');
    const woundTextList = (await h.state()).text_rects.map((r) => r[0]);
    assert.ok(
      woundTextList.includes('ATK 4') && woundTextList.includes('HP 2'),
      `${device}/battle-wound should label unit badges "ATK 4" and "HP 2"`,
    );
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
      await h.waitState(
        () => window.arenaReview?.state.beat === 3,
        null,
        'replay playback reached final beat 3',
        30000,
      );
      await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'replay-beat-3');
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
    await h.waitState(
      () => window.arenaReview?.graph?.nodes?.[5]?.amount === 3,
      null,
      'stack-next upgraded Missile to 3',
    );
    assert.equal((await h.state()).graph.nodes[5].amount, 3);
    assert.deepEqual((await h.state()).replay, result.replay);
    await h.press('replay');
    await h.waitState(
      () =>
        window.arenaReview?.state.screen === 'Battle' &&
        window.arenaReview.controls.some(([id]) => id === 'impact'),
      null,
      'replay last fight entered Battle with hit control',
      25000,
    );
    await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'replay-last-fight');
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
      `(${size.width}x${size.height}${dpr2 ? '@2x' : ''}) seed 177: scale -> shop -> fusion -> battle -> replay -> reload -> reset OK [longestWait ${h.longestWait()}]`,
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
    const results = await Promise.allSettled([
      ...viewports.map((vp) => walk(origin, vp)),
      runKeyboardFusion(origin),
      runPauseWaveProof(origin),
    ]);
    const failures = results.filter((r) => r.status === 'rejected');
    if (failures.length) {
      for (const f of failures) console.error(f.reason);
      throw failures[0].reason;
    }
  } finally {
    server.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
