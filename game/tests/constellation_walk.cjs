// Inputs go through the canvas. The read-only probe supplies hit centres,
// bounding rects and serializable state, never a shortcut to a later step.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright');
const [, , directory, shots] = process.argv;
const build = {
  owner: 1,
  nodes: [
    { id: 2, key: 'wound', parent: null, amount: 1 },
    { id: 3, key: 'shield', parent: [2, 'Right'], amount: 3 },
    { id: 11, key: 'thorn', parent: [3, 'Up'], amount: 3 },
    { id: 13, key: 'heal', parent: [3, 'Down'], amount: 1 },
    { id: 9, key: 'expose', parent: [3, 'Right'], amount: 3 },
    { id: 15, key: 'shot', parent: [9, 'Up'], amount: 3 },
  ],
};
const health = [[2, 3], [2, 3], [2, 3], [2, 1], [3, 1], [3, 0]]
  .map(([a, b]) => [[1, 3], [2, a], [3, b]]);

function assertReplay(replay) {
  assert.equal(replay.id, 17701);
  assert.equal(replay.seed, 177);
  assert.deepEqual(replay.graphs.map(g => g.owner), [1, 2, 3]);
  assert.deepEqual(replay.graphs[0], build);
  assert.deepEqual(replay.beats.map(b => b.hp), health);
  assert.deepEqual(replay.beats[3].waves.flat()[0].consumed, [{ status: 1, charges: 2, absorbed: 2 }]);
  assert.deepEqual(replay.beats[4].waves.flat().map(e => [e.node, e.hp_delta]), [[13, 1], [9, 0]]);
}

function checkBadges(numbers, orbs) {
  const circles = [...orbs];
  for (const [, label, x, y, r] of numbers) {
    for (const [cx, cy, cr] of circles) {
      assert.ok(Math.hypot(x - cx, y - cy) >= r + cr, label + ' overlaps another badge or orb');
    }
    circles.push([x, y, r]);
  }
}

if (shots) fs.mkdirSync(shots, { recursive: true });

const BANNED_TEXT = /\b(application|absorption|amplified|impact)\b|hit\(s\)|\b[0-9]+g\b|4\s*\/\s*1/i;

function windowArgs({ width = 960, height = 600 } = {}, dpr = 1) {
  return [...gpuArgs(), `--force-device-scale-factor=${dpr}`, `--window-size=${width},${height}`];
}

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
      // The entire portrait and graph are one shop inspection target.
      // Graph labels use the screen panel. Reject labels crossing the target
      // edge, and keep checking every other control, circle and text pair.
      const shopLabel = /^shop-(unit|graph)-[0-9]+$/.test(cid) &&
        x0 >= cx0 - tol && y0 >= cy0 - tol && x1 <= cx1 + tol && y1 <= cy1 + tol;
      if (shopLabel) continue;
      // A drop zone is an invisible hit area until a piece is carried.
      if (ownsText || cid.startsWith('slot-') || cid === 'return') continue;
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
        ax0 < bx1 && bx0 < ax1 && ay0 < by1 && by0 < ay1;
      // A grey preposition and its white recipient are two runs of one label.
      const samePhrase = aText === 'to ' && ax1 === bx0 && ay0 === by0;
      if (snap.state.screen === 'Scale' && snap.state.scale_wide && !samePhrase &&
          ay0 < by1 && by0 < ay1 && ax0 !== bx0) {
        assert.ok(Math.max(bx0 - ax1, ax0 - bx1) >= 4, `Tight labels in ${context}: ${aText} / ${bText}`);
      }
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
  const resting = snap.resting_graphs || [];
  const graphs = [...snap.graphs, ...resting];
  for (const [gi, g] of graphs.entries()) {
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
  if (!snap.battle_view) {
    for (const [k,,,r] of circles) assert.ok(2*r >= 14.99, context+' small circle '+k);
    for (const [id,x,y,x1,y1] of rects) {
      assert.ok(x>=-tol && y>=-tol && x1<=vw+tol && y1<=vh+tol,context+' clipped '+id);
      assert.ok(x1-x>=39.9 && y1-y>=39.9,context+' small target '+id);
    }
    if (snap.state.screen === 'Fusion' && snap.editor?.arcs) checkPorts(snap);
    return;
  }
  for (const g of snap.graphs) assert.ok(g.circle_d >= 15, `Small expanded node in ${context}`);
  for (const [key, x, y, r] of circles) {
    assert.ok(x - r >= 0 && x + r <= vw && y - r >= 0 && y + r <= vh, `${key} clipped in ${context}`);
    if (snap.battle_view.inspect_open) assert.ok(r * 2 >= 15, `Small ${key} in ${context}`);
    else assert.ok(r * 2 >= 8, `Small resting node ${key} in ${context}`);
  }
  if (snap.battle_view.inspect_open) return;
  for (const [key,,,r] of snap.exchange) assert.ok(r * 2 >= 24, `Small chain node ${key} in ${context}`);
  for (const g of resting) assert.ok(g.circle_d >= 8, `Small diagram in ${context}`);
  const bv = snap.battle_view;
  const crowd = snap.replay.id === 17702;
  assert.equal(snap.graphs.length, bv.casts.length, 'One graph per actor in ' + context);
  assert.equal(snap.exchange.length, snap.graphs.reduce((sum,g) => sum + g.nodes,0));
  const lit = snap.graphs.flatMap(g => g.filled_nodes).sort((a,b) => a-b);
  assert.deepEqual(lit, [...bv.active].sort((a,b) => a-b), 'Active nodes in ' + context);
  if (!crowd) {
    assert.deepEqual(bv.strip_nodes.filter(n => n.firing).map(n => n.key),
      build.nodes.filter(n => bv.active.includes(n.id)).map(n => n.key));
    if (lit.length) {
      const fragment = [3,4].includes(bv.beat);
      assert.deepEqual(snap.exchange.map(n => n[0]), fragment
        ? ['shield','heal','expose','shot'] : build.nodes.map(n => n.key));
      assert.equal(bv.casts[0][0], fragment ? 2 : 1, 'Launch from caster or Shield bearer');
    }
  }
  checkBadges(snap.numbers, snap.orbs);
  for (const id of bv.pending_ids) {
    assert.ok(!snap.controls.some(([k]) => k === 'status-' + id || k === 'spent-' + id),
      'row appeared during drop');
  }
  for (const [i,g] of snap.graphs.entries()) {
    const [x0,y0,x1,y1] = g.bounds;
    for (const other of snap.graphs.slice(i+1)) {
      const [l,t,r,b] = other.bounds;
      assert.ok(x1 <= l || r <= x0 || y1 <= t || b <= y0, 'Open graphs collide in ' + context);
    }
    for (const [k,l,t,r,b] of rects) {
      assert.ok(x1 <= l || r <= x0 || y1 <= t || b <= y0, 'Open graph covers ' + k + ' in ' + context);
    }
  }
  const owners = snap.controls.filter(([k])=>k.startsWith('unit-graph-'));
  assert.equal(owners.length,snap.controls.filter(([k])=>/^unit-\d/.test(k)).length, 'Each body retains its graph');
  assert.equal(resting.length, owners.length + bv.status_ids.length + bv.spent_status_ids.length - bv.pending_ids.length,
    `Missing ability or application in ${context}`);
  if (!crowd && bv.time < bv.total) assert.deepEqual(resting[0].filled_nodes, bv.active, `Wrong ability lit in ${context}`);
  for (const [i, g] of resting.entries()) {
    const [x0, y0, x1, y1] = g.bounds;
    assert.ok(x0 >= 0 && y0 >= 0 && x1 <= vw && y1 <= vh, `Graph #${i} outside ${context}`);
    for (const other of resting.slice(i + 1)) {
      const [l, t, r, b] = other.bounds;
      assert.ok(x1 <= l || r <= x0 || y1 <= t || b <= y0, `Neighbouring graphs overlap in ${context}`);
    }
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
      // The first frames can still publish Bevy's 1280×720 startup layout.
      // Let the first WebGL pipelines finish warming up before a mouse
      // press. Under parallel load a stall around frame 15 can keep the
      // pointer down past egui's click threshold.
      ([screen, warmup]) => {
        const s = window.arenaReview;
        return s?.state.screen === screen && s.app_frames >= warmup &&
          s.viewport[0] === window.innerWidth && s.viewport[1] === window.innerHeight;
      },
      [screen, phone ? 8 : 24],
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
    if (phone) {
      await page.touchscreen.tap(x, y);
    } else {
      // A busy renderer can receive both edges of a timed click in one frame.
      // Let the game sample the hover and press before the single release.
      await page.mouse.move(x, y);
      await waitNextAppFrame((await state()).app_frames, 'hover ' + id);
      await page.mouse.down();
      await waitNextAppFrame((await state()).app_frames, 'down ' + id);
      await page.mouse.up();
    }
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
        touchPoints: [{ x: x0 + (x1 - x0) * t, y: y0 + (y1 + 64 - y0) * t, id: 1 }],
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
    if ((await state()).state.screen === 'Fusion') await page.waitForTimeout(145);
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
  const browser = await chromium.launch({ args: windowArgs() });
  const page = await browser.newPage({ viewport: null });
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
    await focusAndEnter('node-heal');
    await focusAndEnter('node-thorn');
    assert.equal(draft(await h.state()).edges[1][2],'heal');
    await focusAndEnter('undo');
    await focusAndEnter('node-shield');
    await h.pressKey('Delete','shelve branch');
    await h.waitPlaced([],'keyboard shelve');
    await focusAndEnter('undo');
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
    assert.deepEqual((await h.state()).graph, build, 'kbd fusion produced exact guided build');
    assert.deepEqual(errors, []);
    console.log(`keyboard-only fusion (Tab/Enter/Escape + auto-focus) OK [longestWait ${h.longestWait()}]`);
  } finally {
    await page.close();
    await browser.close();
  }
}

function checkCardPosition(base, inspected, phone) {
  const [x0, y0, x1, y1] = inspected.card;
  const disjoint = (l, t, r, b) => r <= x0 || l >= x1 || b <= y0 || t >= y1;
  for (const [k, x, y, r] of base.exchange) {
    assert.ok(disjoint(x-r, y-r, x+r, y+r), 'Card covers exchange ' + k);
  }
  if (!phone) {
    for (const [id, ...rect] of base.control_rects) {
      if (/^(unit|status|spent)-/.test(id)) assert.ok(disjoint(...rect), 'Card covers ' + id);
    }
  }
  for (const [id, l, t, r, b] of inspected.control_rects) {
    assert.ok(r-l >= 39.9 && b-t >= 39.9, 'Small card control ' + id);
  }
}

async function hoverBoard(page, h) {
  const base = await h.state();
  const names = { 'unit-1':'Protector', 'unit-graph-1':'Protector', 'unit-2':'Morbid',
    'unit-3':'Redirector', 'status-1':'Shield 1', 'status-2':'Thorns 3',
    'status-3':'Expose 3', 'spent-3':'Expose · spent' };
  const points = new Map(base.controls.map(([k,x,y]) => [k,[x,y]]));
  for (const id of ['unit-1','unit-graph-1','unit-2','status-1','unit-3','status-3','spent-3','status-2']) {
    if (!points.has(id)) continue;
    await page.mouse.move(...points.get(id), {steps: 5});
    await h.waitState(name => window.arenaReview?.card && window.arenaReview.text_rects.some(r => r[0] === name),
      names[id], 'switch card to ' + id);
    const snap = await h.state();
    checkCardPosition(base, snap, false);
    await h.check('hover-' + id);
  }
  await page.mouse.move(2, 2);
  await h.waitState(() => !window.arenaReview?.card, null, 'left field');
}

async function crowdBattle(h) {
  await h.open('crowd','Battle');
  const start = await h.state();
  assert.equal(start.replay.id,17702);
  assert.equal(start.replay.seed,177);
  assert.equal(start.battle_time,0);
  assert.equal(start.battle_view.winner,0);
  assert.equal(start.resting_graphs.length,10);
  const actors = [[],[3,14,51,15],[2,3,51],[],[],[12,3,51],[51,15],[2,51],[],[2],[2,51],[]];
  assert.equal(start.replay.beats.length, actors.length);
  for (const [i,beat] of start.replay.beats.entries()) {
    await h.press('next-beat');
    const snap = await h.state(), b = snap.battle_view;
    assert.equal(b.beat,i);
    assert.deepEqual(b.hp,beat.hp);
    assert.deepEqual(b.status_ids,beat.statuses.map(t=>[t.id,t.bearer,t.root,t.charges]));
    assert.deepEqual(b.casts.map(c=>c[0]),actors[i]);
    if (i===1) assert.equal(snap.exchange.length,7,'Four actors open just trigger and firing nodes');
    if (i===2) assert.equal(snap.exchange.length,10,'Three actors show full graphs');
    await h.check('crowd-'+i);
    await h.shot('crowd-'+i);
    if (i===1 || i===2) {
      await h.press(i===1?'unit-1':'unit-14');
      const text=(await h.state()).text_rects.map(t=>t[0]);
      assert.ok(text.includes(i===1?'Wizard -3  →  Caster -3':'Caster -4  →  Wizard -2'), 'Hits in report order');
      await h.check('crowd-hits-'+i);
      await h.press('close-inspect');
    }
  }
  await h.press('reset');
  await h.waitState(()=>window.arenaReview?.battle_time===0,null,'reset crowd to initial formation');
  assert.equal((await h.state()).resting_graphs.length,10);
}

async function runWideBattle(origin) {
  const size = { width: 1280, height: 760 };
  const browser = await chromium.launch({ args: windowArgs(size) });
  const page = await browser.newPage({ viewport: null, reducedMotion: 'reduce' });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const h = await createHelpers(page, origin, 'wide', false);
  try {
    await h.open('wound', 'Battle');
    assert.deepEqual((await h.state()).viewport, [size.width, size.height]);
    for (const [i, name] of ['wound', 'shield', 'grant', 'absorb', 'block', 'impact'].entries()) {
      if (i) await h.press('next-beat');
      const bv = (await h.state()).battle_view;
      assert.equal(bv.reduced_motion, true);
      assert.equal(bv.beat, i);
      assert.deepEqual(bv.hp, health[i]);
      await h.check(name);
      await h.shot(name);
      if (name === 'block' || name === 'impact') await hoverBoard(page,h);
      if (name === 'block') {
        for (const id of ['unit-1', 'status-1']) {
          await h.press(id);
          assert.equal((await h.state()).battle_view.inspect_open, true);
          await h.check(id);
          await h.press('close-inspect');
        }
      }
    }
    assert.deepEqual(errors, []);
    await crowdBattle(h);
    console.log('wide (1280x760) reduced motion battle + cards OK');
  } finally {
    await browser.close();
  }
}

async function runPauseWaveProof(origin) {
  const browser = await chromium.launch({ args: windowArgs() });
  const page = await browser.newPage({ viewport: null });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 180)));
  const h = await createHelpers(page, origin, 'pause-wave', false);
  try {
    await h.open('wound', 'Battle');
    await h.press('tune');
    await h.press('mute');
    await h.press('close-tune');
    assert.equal((await h.state()).muted, true);
    await h.press('replay');
    await h.waitState(() => window.arenaReview?.battle_view?.fx.hitstop, null, 'muted contact');
    assert.equal(await page.evaluate(() => arenaAudioLog.events.length), 0);
    await page.keyboard.press('m');
    await h.waitState(() => !window.arenaReview?.muted, null, 'unmute');
    await h.press('replay');
    const trace = await page.evaluate(() => new Promise(resolve => {
      const samples = [];
      function sample() {
        const { battle_view: b, exchange, numbers, playing } = window.arenaReview;
        samples.push({
          time: b.time, fx: b.fx, hp: b.hp, landings: b.landings, exchange, numbers,
          orbs: window.arenaReview.orbs, units: window.arenaReview.controls.filter(c => /^unit-\d/.test(c[0])),
        });
        if (playing && samples.length < 1400) requestAnimationFrame(sample);
        else resolve({ samples, events: arenaAudioLog.events });
      }
      requestAnimationFrame(sample);
    }));
    const {samples, events} = trace;
    const duration = samples.at(-1).time;
    assert.ok(duration > 8 && duration < 10, 'normal speed and holds');
    const positions = new Map();
    for (const {exchange} of samples.filter(row=>row.exchange.length)) {
      const root = exchange[0][0];
      if (!positions.has(root)) positions.set(root, exchange);
      assert.deepEqual(exchange, positions.get(root), 'fixed positions on ' + root);
    }
    assert.deepEqual([...positions.keys()], ['wound','shield']);
    assert.ok(samples.some(row => row.fx.streak));
    assert.ok(samples.some(row => row.fx.contact && row.fx.hitstop));
    for (const { time, numbers, orbs, hp, landings } of samples) {
      checkBadges(numbers, orbs);
      const landed = landings.filter(t => time >= t).length;
      if (landings.every(t => Math.abs(t - time) > 0.002)) {
        assert.deepEqual(hp, landed ? health[landed - 1] : [[1, 3], [2, 4], [3, 5]]);
      }
    }
    const labels = [['−2', '−2'], ['3'], ['3'], ['−2', '−2'], ['+1', '3'], ['−6', '×2']];
    for (const [i, land] of samples[0].landings.entries()) {
      const row = samples.find(({ time }) => time >= land + 0.08);
      assert.deepEqual(row.numbers.map(n => n[1]), labels[i], 'badges for landing ' + i);
      for (const [id, label, x, y, radius] of row.numbers) {
        const [, ux, uy] = row.units.find(c => c[0] === 'unit-' + id);
        const off = Math.hypot(x - ux, y - uy);
        if (label === '×2') {
          // The multiplier sits on the upper-right rim beside a full-size number.
          assert.ok(x > ux && y < uy && off <= row.numbers[0][4] * 2.4 && radius >= 10,
            '×2 should sit on the bearer’s rim');
        } else {
          assert.ok(off <= 1 && radius >= 10, label + ' should land on the bearer');
        }
      }
    }
    const size = i => samples.find(({ time }) => time >= samples[0].landings[i] + 0.2).numbers[0][4];
    assert.ok(size(5) >= size(0) * 0.95, 'the doubled hit keeps a full-size number');
    assert.ok(events.some(e => e.cue === 'death_single'), 'the game played Redirector’s death cue');
    assert.ok(events.length >= 5 && events.every(e => e.channels === 2 && e.peak > 0),
      'game audio, ' + JSON.stringify(events));
    await h.press('replay');
    await h.press('pause');
    await h.press('prev-beat');
    await h.press('next-beat');
    // Speed up to 2x and start playback from Wound -> Grant wave 0
    await h.press('speed');
    await h.press('pause');
    await h.waitState(
      () =>
        window.arenaReview?.battle_view?.beat === 1 &&
        window.arenaReview?.battle_view?.active?.includes(3),
      null,
      'entered Grant wave 0 (Shield firing)',
      20000,
    );
    await h.press('pause'); // Freeze mid-Grant wave 0
    const grantSnap0 = (await h.state()).battle_view;
    assert.equal(grantSnap0.beat, 1);
    assert.deepEqual(grantSnap0.active, [3], 'Grant wave 0 fires Shield only');
    assert.equal(
      grantSnap0.status_ids.some(([, , root]) => root === 11),
      false,
      'Grant wave 0 must not show Thorns status yet',
    );
    assert.equal(
      grantSnap0.active_units.includes(3),
      false,
      'Attacker must be dimmed during Grant wave 0',
    );
    assert.deepEqual(grantSnap0.strip_nodes.filter(n => n.fired).map(n => n.key), ['wound']);
    await h.check('battle-grant-wave0-paused');
    // Hold paused for 450ms and confirm frame state stays 100% identical
    await page.waitForTimeout(450);
    await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'grant-paused-hold');
    const grantSnap1 = (await h.state()).battle_view;
    assert.deepEqual(grantSnap1, grantSnap0, 'Grant wave 0 state changed while paused');

    // Read the matching frame itself. A separate probe read can arrive after
    // Thorns has gone quiet during the second windup at 2×.
    await h.press('pause');
    const firing = await page.waitForFunction(() => {
      const view = window.arenaReview?.battle_view;
      return view?.beat === 2 && view.active.includes(11) && view;
    }, null, { timeout: 15000 });
    const grantWave1 = await firing.jsonValue();
    await firing.dispose();
    assert.deepEqual(grantWave1.active, [11]);
    assert.deepEqual(grantWave1.strip_nodes.filter(n => n.firing).map(n => n.key), ['thorn']);

    // Continue into Block wave 0 (Shield absorbs 2, Front ally HP still 2, Expose not landed) -> Pause
    await h.waitState(
      () =>
        window.arenaReview?.battle_view?.beat === 3 &&
        window.arenaReview?.battle_view?.active?.includes(3),
      null,
      'entered Block wave 0 (Shield blocking)',
      20000,
    );
    await h.press('pause'); // Freeze mid-Block wave 0
    const blockSnap0 = (await h.state()).battle_view;
    assert.equal(blockSnap0.beat, 3);
    assert.deepEqual(blockSnap0.active, [3], 'Block wave 0 fires Shield only');
    assert.deepEqual(
      blockSnap0.hp,
      health[3],
      'Block wave 0 Front ally HP must remain 2 before Heal lands',
    );
    assert.equal(
      blockSnap0.status_ids.some(([, , root]) => root === 9),
      false,
      'Block wave 0 must not show Expose status yet',
    );
    assert.deepEqual(blockSnap0.strip_nodes.filter(n => n.firing).map(n => n.key), ['shield']);
    await h.check('battle-block-wave0-paused');
    await page.waitForTimeout(450);
    await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'block-paused-hold');
    const blockSnap1 = (await h.state()).battle_view;
    assert.deepEqual(blockSnap1, blockSnap0, 'Block wave 0 state changed while paused');

    // Resume and assert Front ally HP never rewinds (no 2 -> 3 -> 2 regression)
    await h.press('pause');
    let maxAllyHp = 2;
    const deadline = Date.now() + 15000;
    while (Date.now() < deadline) {
      const bv = (await h.state()).battle_view;
      const allyHp = bv.hp.find(([u]) => u === 2)[1];
      assert.ok(
        allyHp >= maxAllyHp,
        `Front ally HP went backwards on resume: saw ${allyHp} after ${maxAllyHp}`,
      );
      maxAllyHp = Math.max(maxAllyHp, allyHp);
      if (bv.beat === 4 && allyHp === 3) break;
      await page.waitForTimeout(30);
    }
    assert.equal(maxAllyHp, 3, 'Resume reached Block wave 1 with Front ally HP 3');
    const landed = await h.state();
    const blockSettled = landed.battle_view;
    assert.deepEqual(landed.resting_graphs[2].filled_nodes, [13, 9], 'Both Shield branches lit');
    assert.deepEqual(blockSettled.active, [13, 9], 'Block wave 1 fires Heal and Expose, not Shield');
    assert.ok(
      blockSettled.strip_nodes.some((n) => n.key === 'heal' && n.firing) &&
        blockSettled.strip_nodes.some((n) => n.key === 'expose' && n.firing),
      'Block wave 1 carrier shows Heal +1 and Expose 3 firing together',
    );

    // Scrubbing seek bar deterministically jumps and stays paused
    const seekRect = (await h.state()).control_rects.find(([id]) => id === 'seek');
    assert.ok(seekRect, 'Missing seek control rect');
    const [, sx0, sy0, sx1, sy1] = seekRect;
    const beforeRel = (await h.state()).pointer_releases ?? 0;
    const beforeFrames = (await h.state()).app_frames ?? 0;
    await page.mouse.click(sx0 + (sx1 - sx0) * 0.02, (sy0 + sy1) * 0.5, { delay: 40 });
    await h.waitPointerRelease('seek-start', beforeRel, beforeFrames);
    const seekedStart = await h.state();
    assert.equal(seekedStart.playing, false, 'Scrubbing seek pauses playback');
    assert.equal(seekedStart.battle_view.beat, 0, 'Scrubbing near start jumps to beat 0');
    assert.ok(seekedStart.battle_view.strip_nodes.every(n => !n.fired && !n.firing));

    // Seek back and forth during actual flights, rather than just stepping to focus frames.
    const seekFlight = async (index) => {
      const before = await h.state();
      const bv = before.battle_view;
      const t = bv.mid_flight[index];
      const x = sx0 + (sx1 - sx0) * t / bv.total;
      const y = (sy0 + sy1) / 2;
      if (index === 0) {
        await page.mouse.down();
        await page.mouse.move(x, y, { steps: 12 });
        await h.waitNextAppFrame((await h.state()).app_frames, 'drag to Grant');
        await page.mouse.up();
      } else {
        await page.mouse.click(x, y, { delay: 40 });
      }
      await h.waitPointerRelease('seek-flight', before.pointer_releases, before.app_frames);
      const snap = await h.state();
      assert.equal(snap.playing, false);
      assert.ok(Math.abs(snap.battle_view.time - t) < 0.02);
      assert.deepEqual(snap.battle_view.active, index ? [13, 9] : [3]);
      assert.deepEqual(snap.battle_view.hp, health[index ? 3 : 0]);
      assert.deepEqual(snap.battle_view.status_ids, index ? [[1, 2, 3, 1], [2, 2, 11, 3]] : []);
      await h.check(index ? 'block-flight' : 'grant-flight');
      await h.waitNextAppFrame(snap.app_frames, 'seek holds');
      assert.deepEqual((await h.state()).battle_view, snap.battle_view);
      return snap.battle_view;
    };
    const flight = await seekFlight(2);
    await seekFlight(0);
    assert.deepEqual(await seekFlight(2), flight);
    // A cast and its landing share a beat. Restoring only the beat would
    // grant the Heal and Expose early, even though the game is paused.
    for (let reload = 0; reload < 2; reload++) {
      await page.reload();
      await h.ready('Battle');
      const restored = await h.state();
      assert.equal(restored.playing, false);
      for (const key of ['time', 'beat', 'active', 'hp', 'status_ids', 'events']) {
        assert.deepEqual(restored.battle_view[key], flight[key], 'paused reload: ' + key);
      }
      assert.equal(await page.evaluate(() => arenaAudioLog.events.length), 0);
    }
    // Hover alone pauses, leaving resumes. No click is required on desktop.
    await h.press('pause');
    await page.mouse.move(...await h.at('status-1'));
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open, null, 'status hover');
    assert.equal((await h.state()).playing, false);
    await page.mouse.move(2, 2);
    await h.waitState(() => window.arenaReview?.playing, null, 'hover leave resumes');
    await h.waitState(() => window.arenaReview?.battle_view?.hp[1][1] === 3, null, 'heal after seek');
    await h.press('pause');
    await page.reload();
    await h.ready('Battle');
    assert.equal((await h.state()).playing, false);
    assert.deepEqual((await h.state()).battle_view.hp, health[4]);
    assert.deepEqual(errors, []);
    console.log(`pause mid-wave + seek (Grant wave0 + Block wave0) OK [longestWait ${h.longestWait()}]`);
  } finally {
    await page.close();
    await browser.close();
  }
}

// Derive occupied ports independently of the rendered red arcs, excluding
// the output pointing back at the parent.
function checkPorts(snapshot) {
  const d = snapshot.editor.shown;
  const delta = { U:[0,-1], R:[1,0], D:[0,1], L:[-1,0] };
  const ports = { wound:'URL', hurt:'UR', shield:'URD', thorn:'RD', heal:'', expose:'UD', shot:'U' };
  const nodes = [[d.trigger, 0, 0]];
  for (const [parent, dir, key] of d.edges) {
    const [,x,y] = nodes[parent], [dx,dy] = delta[dir[0]];
    nodes.push([key, x+dx, y+dy]);
  }
  const expected = [];
  nodes.forEach(([key,x,y], index) => {
    for (const dir of ports[key]) {
      if (d.edges.some(([i,d]) => i === index && d[0] === dir)) continue;
      const [dx,dy] = delta[dir];
      const other = nodes.find(([,cx,cy]) => cx === x+dx && cy === y+dy);
      if (other && (index === 0 || nodes[d.edges[index - 1][0]][0] !== other[0])) expected.push([key,dir,other[0]]);
    }
  });
  assert.deepEqual(snapshot.editor.arcs.sort(), expected.sort(), 'Exactly the blocked directions have arcs');
}
function draft(s) { return s.state.ally ? s.state.draft_wound : s.state.draft_hurt; }

async function exerciseEditor(page, h, phone, device) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, point) => cdp.send('Input.dispatchTouchEvent', {
    type: 'touch' + type, touchPoints:point ? [{x:point[0], y:point[1],id:1}] : [],
  });
  const drag = async (id, dest, kind, cancel) => {
    const before = await h.state();
    const from = await h.at(id), to = typeof dest === 'string' ? await h.at(dest) : dest;
    const heldKey = id.split('-')[1];
    await page.evaluate(key => {
      const trace = window.dragTrace = { errors: [], frames: 0, waves: [] };
      function sample() {
        const { editor, node_circles, app_frames } = window.arenaReview;
        if (editor.drag) {
          trace.frames++;
          const copies = node_circles.filter(([k]) => k === key).length;
          if (copies !== 1) trace.errors.push({ key, copies, app_frames });
        } else if (trace.frames && editor.lit.length) {
          // Capture the preview from release, even if the driver is still
          // waiting for the drop to settle when the first highlight ends.
          const wave = editor.lit.join(',');
          if (trace.waves.at(-1) !== wave) trace.waves.push(wave);
        }
        trace.pending = requestAnimationFrame(sample);
      }
      sample();
    }, heldKey);
    if (phone) await touch('Start',from);
    else { await page.mouse.move(...from); await page.mouse.down(); }
    const move = xy => phone ? touch('Move',xy) : page.mouse.move(...xy);
    await move([from[0]+12,from[1]-28]);
    await h.waitState(() => window.arenaReview.editor.drag,null,'lift '+id);
    if (kind === 'snapped') await h.shot('holding-'+id);
    const onePiece = s => assert.equal(s.node_circles.filter(([key]) => key === heldKey).length, 1, device+' duplicate '+heldKey);
    const lifted = await h.state();
    onePiece(lifted);
    assert.deepEqual(lifted.editor.pitch,before.editor.pitch,'board remains still on lift');
    // Aim off centre, including on the two independently reachable half-spots.
    // On the 320 board, touch lift puts an upward swap close to the press.
    // Aim a few pixels past the centre to leave the return zone.
    const dy = phone && kind === 'impossible' ? -6 : 4;
    const aim = [to[0]+(typeof dest==='string'?5:0),to[1]+(phone?64:0)+dy];
    for (let step=1;step<=5;step++) {
      await move(from.map((v,i)=>v+(aim[i]-v)*step/5));
    }
    if (typeof dest === 'string') {
      await h.waitState(t => window.arenaReview.editor.target === t,dest,'preview '+dest);
    } else await h.waitNextAppFrame((await h.state()).app_frames,'off board');
    const over = await h.state();
    onePiece(over);
    checkPorts(over);
    assert.deepEqual(draft(over),draft(before),'preview never mutates the draft');
    if (kind) await h.shot(kind === 'snapped' ? kind+'-'+id : kind);
    if (cancel === 'leave') {
      await move([-10, aim[1]]);
      await move(aim);
      await h.waitState(() => !window.arenaReview.editor.drag, null, 'left viewport');
    }
    if (cancel === 'escape') await h.pressKey('Escape','cancel drag');
    if (cancel === 'pointer' && !phone) {
      await page.evaluate(() => document.querySelector('canvas').dispatchEvent(new PointerEvent('pointercancel',{bubbles:true})));
    }
    if (phone) await touch(cancel === 'pointer' ? 'Cancel':'End');
    else await page.mouse.up();
    await h.waitState(() => !window.arenaReview.editor.drag,null,'release '+id);
    await h.waitNextAppFrame((await h.state()).app_frames,'settle '+id);
    const preview = kind === 'snapped' && id === 'item-shot';
    if (preview) {
      await h.waitState(() => window.dragTrace.waves.length >= 5, null, 'guided firing order');
    }
    const after = await h.state();
    const trace = await page.evaluate(() => {
      cancelAnimationFrame(window.dragTrace.pending);
      return window.dragTrace;
    });
    if (preview) assert.deepEqual(trace.waves, ['2', '3', '11', '13,9', '15']);
    assert.ok(trace.frames > 0, 'sampled drag '+id);
    assert.deepEqual(trace.errors, [], 'each drag frame has one '+heldKey);
    checkPorts(after);
    if (kind === 'impossible') {
      assert.equal(over.editor.invalid,'Thorns has no ↑');
      assert.deepEqual(after.state,before.state,'an impossible swap stays put');
      assert.equal(after.undo,before.undo);
      return;
    }
    if (cancel || kind === 'miss') {
      assert.deepEqual(after.state,before.state,'cancel or missed shelf item');
      assert.equal(after.undo,before.undo);
      return;
    }
    if (typeof dest === 'string') {
      assert.ok(over.editor.preview,'legal preview for '+dest);
      assert.deepEqual(draft(after),over.editor.preview,'drop matches preview');
      assert.equal(over.editor.swap,dest.startsWith('node-'));
    } else {
      assert.equal(over.editor.shelving, true);
      assert.deepEqual(after.placed, [], 'Shield and its whole branch return together');
    }
    if (kind === 'swap-lost') {
      assert.deepEqual(over.editor.falling,['shot']);
      assert.ok(over.text_rects.some(([line])=>line.includes('Shelves Missile')));
      assert.deepEqual(after.placed.slice().sort(),['expose','heal','shield','thorn']);
    }
    if (kind === 'replace') {
      assert.deepEqual(over.editor.falling, ['shield']);
      assert.deepEqual(after.placed.slice().sort(), ['expose', 'heal', 'thorn']);
    }
    if (kind === 'move-branch') {
      assert.equal(draft(after).edges[0][1], 'Left');
      assert.deepEqual(after.placed, before.placed, 'moving the root carries both children');
    }
    assert.equal(after.undo,before.undo+1,'one undo step per gesture');
    if (kind !== 'snapped') {
      await h.press('undo');
      assert.deepEqual((await h.state()).state,before.state,'undo restores '+id);
    }
  };
  await h.shot('rest');
  await h.press('node-thorn');
  await h.waitSelected('thorn','inspect Thorns');
  await h.check('fusion-inspect');
  assert.ok((await h.state()).text_rects.some(t=>t[0].includes('Deals 3 back')));
  assert.ok(!(await h.state()).text_rects.some(t=>t[0].includes('blocked by Shield')));
  await h.shot('hover');
  await h.pressKey('Escape','clear pick');
  if (['desktop','phone','tiny'].includes(device)) {
    // A small slip or a return to the press is a no-op, even with touch lift.
    for (const [id, dx] of [['node-thorn',12], ['node-shield',28], ['item-expose',13]]) {
      const before = await h.state();
      const [x,y] = await h.at(id);
      if (phone) await touch('Start',[x,y]);
      else { await page.mouse.move(x,y); await page.mouse.down(); }
      const move = xy => phone ? touch('Move',xy) : page.mouse.move(...xy);
      if (id === 'node-shield') {
        await move([12,14]);
        await h.waitState(() => window.arenaReview.editor.shelving,null,'away from press');
      }
      await move([x+dx,y]);
      await h.waitState(() => window.arenaReview.editor.home,null,'near press '+id);
      const near = await h.state();
      assert.equal(near.editor.shelving,false);
      assert.equal(near.editor.target,null);
      assert.ok(!near.text_rects.some(([line])=>line.includes('let go to shelve')));
      assert.deepEqual(near.editor.shown,draft(before));
      if (phone) await touch('End');
      else await page.mouse.up();
      await h.waitState(() => !window.arenaReview.editor.drag,null,'release near press '+id);
      const after = await h.state();
      assert.deepEqual(after.state,before.state,id+' goes home');
      assert.equal(after.undo,before.undo,'no undo step for '+id);
    }
    await drag('node-heal','node-thorn','swap');
    await drag('item-expose','node-shield','replace');
    await drag('node-shield',[12,14],'shelve');
    await h.press('node-heal');
    await h.press('node-thorn');
    assert.equal(draft(await h.state()).edges[1][2],'heal');
    await h.press('undo');
    if (device !== 'tiny') {
      await drag('item-expose',[12,14],'miss');
      await drag('node-thorn','slot-shield-R',null,'escape');
      await drag('node-shield',[12,14],null,'pointer');
      if (!phone) {
        await drag('node-thorn','node-heal',null,'leave');
        const before = await h.state();
        // Queue both clicks synchronously, before the next animation frame.
        await page.evaluate(([clientX, clientY]) => {
          const canvas = document.querySelector('canvas');
          for (const type of ['pointerdown','pointerup','pointerdown','pointerup']) {
            canvas.dispatchEvent(new PointerEvent(type, {
              bubbles: true, isPrimary: true, pointerId: 1, pointerType: 'mouse', clientX, clientY,
            }));
          }
        }, await h.at('node-thorn'));
        await h.waitPlaced(['shield','heal'], 'two clicks in one frame shelve Thorns');
        assert.equal((await h.state()).undo, before.undo + 1);
        await h.press('undo');
        assert.deepEqual((await h.state()).state, before.state);
      }
      await drag('node-shield','slot-wound-L','move-branch');
    }
  }
  await h.press('item-shot');
  await h.press('slot-wound-U');
  await h.waitPlaced(['shield','shot','thorn','heal'],'Missile on self');
  await h.check('fusion-shot-on-self');
  await h.press('undo');
  return drag;
}

async function walk(origin, cfg) {
  const { device, size, phone, fullSuite, dpr2 } = cfg;
  const browser = await chromium.launch({ args: windowArgs(size, dpr2 ? 2 : 1) });
  const recordVideo = device === 'phone' && shots ? { dir: shots, size } : undefined;
  const page = await browser.newPage({ viewport: null, hasTouch: phone, recordVideo });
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
    for (const expectedLbl of ['Shield 3', 'Thorns 3', 'Heal 1', 'Expose 3', 'Missile 3']) {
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
    await h.waitState(() => !window.arenaReview.state.scale_words, null, 'hide words');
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
    await h.waitState(() => window.arenaReview.state.scale_words, null, 'restore words');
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
    await h.waitState(() => window.arenaReview.state.scale_wide, null, 'five columns');
    await h.check('scale-5-mono');
    const scale5Texts = (await h.state()).text_rects.map((r) => r[0]);
    for (const expectedLbl of ['Shield 3', 'Thorns 3', 'Heal 1', 'Expose 3', 'Missile 3']) {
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

    await h.press('scale-5');
    await h.waitState(() => window.arenaReview.state.scale_wide, null, 'five columns for inspection');
    await h.press('colour');
    await h.waitState(() => !window.arenaReview.state.scale_colour, null, 'inspect in Mono');
    await require('./constellation_renderer.cjs')(h);

    // 2. Direct battle beat open + reset
    await h.open('block', 'Battle');
    assert.equal((await h.state()).state.beat, 4);
    assert.equal((await h.state()).playing, false);
    assertReplay((await h.state()).replay);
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
    assert.equal((await h.state()).graph.nodes[2].amount, 2);
    await h.check('shop');
    const shopTexts = (await h.state()).text_rects.map((r) => r[0]);
    for (const name of ['Protector','Digger','Shield 3','Thorns 3','Heal 1','Expose 3','Missile 2']) {
      assert.ok(shopTexts.includes(name), device+' shop missing '+name+' '+shopTexts);
    }
    for (const word of ['attacker', 'once', 'that ally', 'block']) {
      assert.ok(shopTexts.includes(word), device + ' missing shop caption ' + word);
    }
    await h.shot('shop');
    await h.press('buy');
    await h.waitState(
      () =>
        window.arenaReview?.state.bought === true &&
        window.arenaReview?.graph?.nodes?.[2]?.amount === 3 &&
        window.arenaReview?.controls?.some(([name]) => name === 'fuse'),
      null,
      'buy purchase state (bought=true, amount=3, fuse available)',
    );
    assert.equal((await h.state()).graph.nodes[2].amount, 3);
    assert.equal(await h.contains('fuse'), true, 'fuse button available after buy');
    await h.check('shop-bought');
    await h.press('fuse');
    await h.ready('Fusion');
    assert.equal((await h.state()).graph.nodes[0].key, 'hurt');
    await h.check('fusion-hurt');

    // 5. Switch triggers mid-edit and back preserves BOTH drafts (+ undo covers switch)
    await h.press('item-heal');
    await h.waitPicked('heal', 'picked Heal on Hurt');
    await h.press('slot-hurt-U');
    await h.waitPlaced(['expose', 'heal', 'shot'], 'Heal placed on Hurt');
    await h.press('wound');
    await h.waitDraft(true, ['heal', 'shield', 'thorn'], 'switched to Ally Hurt');
    await h.press('hurt');
    await h.waitDraft(false, ['expose', 'heal', 'shot'], 'Hurt draft preserved after switch');
    await h.press('undo');
    await h.waitDraft(true,['shield','heal','thorn'],'undo switch');
    await h.press('hurt');
    // 6. A legal local placement may strand the remaining Shield.
    if (fullSuite) {
      await h.press('clear');
      await h.waitPlaced([], 'clear Hurt draft');
      await h.press('item-expose');
      await h.waitPicked('expose', 'pick Expose for dead-end test');
      await h.press('slot-hurt-R');
      await h.waitPlaced(['expose'], 'place Expose on hurt R');
      await h.press('item-heal');
      await h.waitPicked('heal', 'pick Heal for dead-end test');
      await h.press('slot-expose-U');
      await h.waitPlaced(['expose', 'heal'], 'place Heal on expose U');
      await h.press('item-shot');
      await h.waitPicked('shot', 'pick Missile for dead-end test');
      await h.press('slot-expose-D');
      await h.waitPlaced(['expose', 'heal', 'shot'], 'place Missile on expose D');
      // Now placing Thorns on hurt U leaves 0 outputs while Shield is still unplaced -> dead end!
      await h.press('item-thorn');
      await h.waitPicked('thorn', 'pick Thorns for dead-end test');
      await h.press('slot-hurt-U');
      await h.waitPlaced(['expose','heal','shot','thorn'],'dead end kept');
      const dead = await h.state();
      assert.equal(dead.editor.impossible,true);
      assert.deepEqual(dead.editor.doomed,['shield']);
      assert.equal(await h.contains('confirm'),false);
      await h.press('item-shield');
      assert.ok((await h.state()).text_rects.some(t=>t[0].includes('no place left')));
      await h.shot('dead-end');
      await h.check('fusion-dead-end');
    }

    // Switch to Ally Hurt (preserved intact!)
    await h.press('wound');
    await h.waitDraft(true, ['heal', 'shield', 'thorn'], 'switched back to Ally Hurt');
    await h.check('fusion-wound');

    const drag = await exerciseEditor(page,h,phone,device);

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

    await drag('item-expose','slot-shield-R','snapped');
    await h.waitPlaced(['shield','heal','thorn','expose'],'place Expose');
    assert.equal(await h.contains('confirm'),false);
    if (['phone','desktop','tiny'].includes(device)) {
      await drag('item-shot','slot-thorn-R','shared-hit');
      await drag('item-shot','slot-expose-U','snapped');
      assert.equal((await h.state()).can_fight,true);
      await drag('node-shield','node-thorn','impossible');
      await drag('node-heal','node-expose','swap-lost');
      await h.press('undo');
      await h.waitPlaced(['shield','heal','thorn','expose'],'undo shared cell');
    }
    await h.check('fusion-4of5');
    await h.press('node-shield');
    await h.waitSelected('shield','inspect branch');
    await h.check('fusion-4of5-shield-tapped');
    await h.press('return');
    await h.waitPlaced([],'shelve whole Shield branch');
    await h.check('fusion-after-return');
    await h.press('undo');
    await h.waitPlaced(['shield','heal','thorn','expose'],'undo branch removal');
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
      assert.deepEqual((await h.state()).graph, build);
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
    for (const label of ['WHEN','another ally','loses HP','Shield 3','Heal 1','Thorns 3','Missile 3','Expose 3']) {
      assert.ok(placedCaps.includes(label),device+' missing '+label+': '+placedCaps);
    }
    assert.equal(placedSnap.controls.some(([id]) => id.startsWith('slot-')), false);
    assert.equal(placedCaps.filter(word => word.endsWith('once')).length,2);
    assert.equal(placedCaps.filter(word => word.endsWith('block')).length, 2);
    if (!phone) {
      const [l,t,r,b] = placedSnap.editor.board;
      const [x,y,x1,y1] = placedSnap.graphs[0].bounds;
      assert.ok(x>=l+12 && x1<=r-12 && y>=t+12 && y1<=b-12,'board margin');
      assert.ok((x1-x) >= 2*placedSnap.editor.pitch[0], 'three occupied columns');
    }
    await h.shot('placed');
    // Read states the rules a player needs before the fight, at every size.
    await h.press('read-build');
    await h.check('fusion-read');
    const readRows = (await h.state()).text_rects;
    const readText = readRows.map((r) => r[0]).join(' ').replace(/\s+/g, ' ');
    const indent = prefix => readRows.find(([line]) => line.startsWith(prefix))[1];
    const heading = indent('together:');
    const expose = indent('Shield on block → Expose');
    assert.ok(expose > heading, 'Expose belongs to the block group');
    assert.equal(indent('Shield on block ↓ Heal'), expose, 'Heal and Expose fire together');
    assert.equal(indent('Expose at once ↑ Missile'), heading, 'Expose triggers Missile in a new wave');
    for (const rule of [
      '→ Shield 3 to that ally',
      'Shield on block ↓ Heal 1 to that ally',
      'Shield on block → Expose 3 to attacker',
      'Expose at once ↑ Missile 3 to attacker',
      'Doubles the next 3 hits.',
      'Deals 3 back on HP loss.',
      'Blocks the next 3 damage.',
    ]) {
      assert.ok(readText.includes(rule), `${device}/fusion-read is missing the rule "${rule}" in: ${readText}`);
    }
    await h.shot('read');
    await h.press('close-read');

    await h.press('confirm');
    await h.ready('Ready');
    assert.deepEqual((await h.state()).graph, build);
    assert.equal((await h.state()).can_fight, true);
    assert.ok(
      (await h.state()).text_rects.some((r) => r[0] === 'Grants on Ally Hurt'),
      `${device}/ready should caption front ally fragments "Grants on Ally Hurt"`,
    );
    await h.check('ready-guided');
    await h.shot('ready');

    // 12. Battle: real game field + tiny status rows + live interaction strip + inspect overlay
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
    // Rewind to initial rest and step forward to the Wound focus.
    // On a busy machine the pause can land after the first contact. One step
    // back then stops on that contact and a second one reaches the start.
    await h.press('prev-beat');
    const rewound = (await h.state()).battle_view;
    if (rewound.time > 0) {
      assert.equal(rewound.beat, 0, 'one step back reaches the first contact');
      await h.press('prev-beat');
    }
    assert.equal((await h.state()).battle_view.time, 0);
    await h.press('next-beat');
    await h.waitState(() => window.arenaReview?.battle_view?.beat === 0, null, 'beat 0 wound');
    const woundSnap = await h.state();
    assert.equal(woundSnap.battle_view.beat, 0);
    assert.deepEqual(woundSnap.battle_view.hp, health[0]);

    assert.equal(woundSnap.battle_view.fx.hitstop, true);
    assert.deepEqual(woundSnap.numbers.map(n => n[1]), ['−2', '−2']);
    assert.deepEqual(woundSnap.battle_view.active, [2], 'Wound fires Ally Hurt');
    assert.ok(
      woundSnap.battle_view.strip_nodes.some((n) => n.key === 'wound' && n.firing),
      `${device}/battle-wound carrier shows Ally Hurt firing`,
    );
    await h.check('battle-wound');
    await h.shot('wound');

    await h.press('next-beat');
    const shield = await h.state();
    assert.deepEqual(shield.battle_view.hp, health[1]);
    assert.deepEqual(shield.battle_view.active, [3]);
    assert.deepEqual(shield.battle_view.status_ids, [[1, 2, 3, 3]]);
    await h.check('battle-shield');
    await h.shot('shield');
    await h.press('next-beat');
    const grantSnap = await h.state();
    assert.deepEqual(grantSnap.battle_view.hp, health[2]);

    assert.deepEqual(grantSnap.battle_view.active, [11], 'Grant fires Thorns 3');
    assert.equal(
      grantSnap.battle_view.active_units.includes(3),
      false,
      `${device}/battle-grant dims uninvolved Attacker`,
    );
    assert.deepEqual(grantSnap.battle_view.status_ids, [[1, 2, 3, 3], [2, 2, 11, 3]]);
    await h.check('battle-grant');
    await h.shot('grant');

    await h.press('next-beat');
    const absorb = await h.state();
    assert.deepEqual(absorb.battle_view.hp, health[3]);
    assert.deepEqual(absorb.battle_view.active, [3]);
    assert.deepEqual(absorb.battle_view.status_ids, [[1, 2, 3, 1], [2, 2, 11, 3]]);
    assert.deepEqual(absorb.numbers.map(n => n[1]),['−2', '−2']);
    await h.check('battle-absorb');
    await h.shot('absorb');
    await h.press('next-beat');
    const block = await h.state();
    assertReplay(block.replay);
    assert.equal(block.battle_view.beat, 4);
    assert.deepEqual(block.battle_view.hp, health[4]);

    assert.deepEqual(block.battle_view.active, [13, 9], 'Block fires Heal & Expose together');
    assert.deepEqual(
      block.battle_view.status_ids,
      [
        [1, 2, 3, 1],
        [2, 2, 11, 3],
        [3, 3, 9, 3],
      ],
      'Block shows Shield 1, Thorns 3 on Front ally and Expose 3 on Attacker',
    );
    const blockTexts = block.text_rects.map((r) => r[0]);
    for (const stName of ['Shield 1', 'Thorns 3', 'Expose 3']) {
      assert.ok(
        blockTexts.includes(stName),
        `${device}/battle-block missing resting status name "${stName}" in ${JSON.stringify(blockTexts)}`,
      );
    }
    assert.ok(
      block.battle_view.strip_nodes.some((n) => n.key === 'heal' && n.firing) &&
        block.battle_view.strip_nodes.some((n) => n.key === 'expose' && n.firing),
      `${device}/battle-block carrier shows Heal +1 and Expose 3 firing`,
    );
    const beat = block.replay.beats[4];
    assert.deepEqual(beat.statuses.map((st) => [st.root, st.charges, st.bearer, st.remaining]), [
      [3, 1, 2, [13, 9, 15]],
      [11, 3, 2, []],
      [9, 3, 3, []],
    ]);

    assert.deepEqual(block.resting_graphs.map(g => g.nodes), [6, 2, 4, 1, 2, 1]);
    assert.deepEqual(block.resting_graphs[2].filled_nodes, [13, 9]);
    await h.check('battle-block');
    await h.shot('block');
    if (!phone) await hoverBoard(page, h);

    // Tap/click unit (Support) while paused -> opens expanded card/sheet (>= 15px circles), closing stays paused
    await h.press('unit-1');
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open === true, null, 'unit-1 inspect open');
    const unitInsp = await h.state();
    assert.equal(unitInsp.playing, false, 'inspect pauses playback');
    assert.ok(unitInsp.graphs.length >= 1 && unitInsp.graphs[0].circle_d >= 15.0, 'expanded unit graph >= 15px');
    checkCardPosition(block, unitInsp, phone);
    const labels = unitInsp.text_rects.map(([text]) => text.replace(/\s+/g,' '));
    for (const label of ['WHEN','another ally','loses HP','that ally','attacker','block','once']) assert.ok(labels.includes(label), label);
    assert.equal(unitInsp.card_key,'shield');
    await h.check('battle-block-unit-inspect');
    await h.shot('block-unit-inspect');
    if (!phone) {
      for (const pos of ['unit-2','status-1'].map(id => block.controls.find(c => c[0] === id).slice(1))
        .concat([block.exchange.find(c => c[0] === 'heal').slice(1,3)])) {
        await page.mouse.move(...pos);
        await h.waitNextAppFrame((await h.state()).app_frames, 'hover while pinned');
        const pinned = await h.state();
        assert.ok(pinned.battle_view.inspect_pinned);
        assert.equal(pinned.card_key, 'shield');
        assert.ok(pinned.text_rects.some(([text]) => text === 'Protector'));
      }
    }
    if (phone) await h.press('inspect-shot');
    else await page.mouse.move(...await h.at('inspect-shot'));
    await h.waitState(() => window.arenaReview?.card_key === 'shot', null, 'Missile selected');
    await h.press('card-rules');
    await h.waitState(() => window.arenaReview?.card_rules, null, 'card rules');
    assert.ok((await h.state()).text_rects.some(([text]) => text === 'When another ally loses HP'));
    await h.shot('card-rules');
    await h.press('card-rules');
    await h.press('close-inspect');
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open === false, null, 'unit-1 inspect closed');
    assert.equal((await h.state()).playing, false, 'closing inspect stays paused when it was paused before');

    await h.press('status-2');
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open, null, 'Thorns inspect');
    await h.check('battle-thorns');
    await h.press('application-1');
    await h.waitState(() => window.arenaReview?.card_key === 'shield', null, 'switch application');
    await h.press('application-2');
    await h.waitState(() => window.arenaReview?.card_key === 'thorn', null, 'restore application');
    assert.ok((await h.state()).text_rects.some(([text]) => text.includes('Thorns 3')));
    await h.press('close-inspect');
    // Start playing, tap/click status Shield 1 -> pauses & opens expanded card/sheet, closing RESUMES!
    await h.press('pause');
    await h.waitState(() => window.arenaReview?.playing === true, null, 'battle resumed before status inspect');
    await h.press('status-1');
    await h.waitState(
      () => window.arenaReview?.battle_view?.inspect_open === true && window.arenaReview?.playing === false,
      null,
      'status-1 inspect paused playback',
    );
    const stInsp = await h.state();
    assert.ok(stInsp.graphs.length >= 1 && stInsp.graphs[0].circle_d >= 15.0, 'expanded status graph >= 15px');
    assert.ok(stInsp.text_rects.some(([line]) => line === 'this unit'), 'Shield heals this unit');
    await h.check('battle-block-status-inspect');
    await h.shot('block-status-inspect');
    await h.press('close-inspect');
    await h.waitState(
      () => window.arenaReview?.battle_view?.inspect_open === false && window.arenaReview?.playing === true,
      null,
      'closing status-1 inspect resumed playback',
    );
    await h.press('pause');
    assert.equal((await h.state()).playing, false);

    // A slow input round trip after resuming can cross the final hit.
    // Return to the Heal + Expose checkpoint before stepping to Missile.
    for (let i = 0; i < 2 && (await h.state()).battle_view.time > block.battle_view.time + 0.1; i++) {
      await h.press('prev-beat');
    }
    assert.equal((await h.state()).battle_view.beat, 4);
    await h.press('next-beat');
    const result = await h.state();
    assert.equal(result.battle_view.beat, 5);
    assert.deepEqual(result.battle_view.hp, health[5]);

    assert.deepEqual(result.battle_view.active, [15], 'Hit fires Missile 3');
    assert.deepEqual(result.battle_view.spent, [9], 'Hit spends Expose');
    assert.equal(
      result.battle_view.active_units.includes(2),
      false,
      `${device}/battle-impact dims uninvolved Front ally`,
    );
    assert.equal(result.replay.beats[5].waves[0][0].hp_delta, -6);
    assert.deepEqual(result.replay.beats[5].waves[0][0].consumed, [
      { status: 3, charges: 1, absorbed: 0 },
    ]);
    assert.deepEqual(result.battle_view.status_ids, [[1, 2, 3, 1], [2, 2, 11, 3]]);
    assert.deepEqual(result.numbers.map(n => n[1]), ['−6', '×2']);
    assert.equal(result.resting_graphs.at(-1).nodes, 1);
    await h.check('battle-impact');
    await h.shot('impact');
    if (!phone) await hoverBoard(page,h);

    // A spent application has only its slashed root
    await h.press('spent-3');
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open === true, null, 'spent-3 inspect open');
    await h.check('battle-impact-spent-inspect');
    for (const rules of [false, true]) {
      if (rules) await h.press('card-rules');
      const text = (await h.state()).text_rects.map(row => row[0]).join(' ');
      assert.match(text, /on Redirector/);
      assert.match(text, /Doubled the hit/);
      assert.doesNotMatch(text, /Expose 3|Doubles the next/);
    }
    await h.press('close-inspect');
    await h.waitState(() => window.arenaReview?.battle_view?.inspect_open === false, null, 'spent-3 inspect closed');
    await h.press('next-beat');
    const rest = (await h.state()).battle_view;
    assert.equal(rest.time, rest.total);
    assert.equal(rest.winner, 0);
    assert.ok(!(await h.contains('unit-3')), 'Redirector dissolved');
    assert.ok(rest.strip_nodes.every(n => !n.firing && !n.fired));
    assert.deepEqual(rest.active, []);
    await h.check('battle-settled');
    await h.shot('settled');

    if (fullSuite) {
      // Replay at 2x speed reaches final beat cleanly
      await h.press('speed');
      await h.press('replay');
      await h.waitState(() => window.arenaReview?.battle_view?.beat === 0, null, 'replay started at beat 0');
      await h.waitState(
        () => window.arenaReview?.battle_view?.hp[2][1] === 0,
        null,
        'replay playback reached final beat 5',
        30000,
      );
      await h.waitNextAppFrame((await h.state()).app_frames ?? 0, 'replay-beat-5');
      assert.deepEqual((await h.state()).replay, result.replay);
    }

    await h.waitState(() => window.arenaReview?.controls.some(([id]) => id === 'next'), null, 'Next shop available after damage');
    await h.press('next');
    await h.ready('Next');
    await page.reload();
    await h.ready('Next');
    assert.deepEqual((await h.state()).graph, build);
    await h.check('next-reload');
    await h.shot('reload');

    await h.press('stack-next');
    await h.waitState(
      () => window.arenaReview?.graph?.nodes?.[5]?.amount === 4,
      null,
      'stack-next upgraded Missile to 4',
    );
    assert.equal((await h.state()).graph.nodes[5].amount, 4);
    assert.deepEqual((await h.state()).replay, result.replay);
    await h.press('replay');
    await h.waitState(
      () =>
        window.arenaReview?.state.screen === 'Battle' &&
        window.arenaReview.controls.some(([id]) => id === 'next-beat'),
      null,
      'replay last fight entered Battle',
      25000,
    );
    await h.press('pause');
    for (let s = 0; s < 6; s++) {
      if ((await h.state()).battle_view?.beat === 5) break;
      await h.press('next-beat');
    }
    assert.equal((await h.state()).battle_view.beat, 5);
    assert.deepEqual((await h.state()).replay, result.replay);
    assert.equal(
      await page.evaluate(() => localStorage.getItem('ordinary-save-probe')),
      'unchanged',
    );
    await h.press('reset');
    await h.ready('Shop');
    assert.equal((await h.state()).replay, null);
    if (!dpr2) await crowdBattle(h);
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

// Separate real-time soak so a normal walk stays short. Rotate the same
// canvas with the pointer down and with each kind of inspection pinned.
async function landscape(origin, width, height) {
  const size = {width, height};
  const browser = await chromium.launch({ args: windowArgs(size) });
  const page = await browser.newPage({ viewport: null, hasTouch: true });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const h = await createHelpers(page, origin, 'rotate-' + width, true);
  async function resize(width, height) {
    await page.setViewportSize({width, height});
    await h.waitState(([w,h]) => {
      const v = window.arenaReview.viewport;
      return v[0] === w && v[1] === h;
    }, [width, height], 'resize');
    await h.waitNextAppFrame((await h.state()).app_frames, 'after resize');
  }
  try {
    for (const [scene, target] of [['crowd','unit-1'], ['block','unit-1'], ['block','cast'], ['fusion','drag']]) {
      await h.open(scene, scene === 'fusion' ? 'Fusion' : 'Battle');
      const before = await h.state();
      if (target === 'drag') {
        await page.mouse.move(...await h.at('item-shield'));
        await page.mouse.down();
        await page.mouse.move(160,280,{ steps: 6 });
        await h.waitState(() => window.arenaReview.editor.drag, null, 'held at rotation');
      } else if (target === 'cast') {
        await page.touchscreen.tap(...before.exchange.find(c => c[0] === 'heal').slice(1,3));
        await h.waitState(() => window.arenaReview.battle_view.inspect_pinned, null, 'inspect cast');
      } else await h.press(target);
      for (const [w,hgt] of [[568,320], [width,height]]) {
        await resize(w,hgt);
        const after = await h.state();
        if (target === 'drag') {
          assert.equal(after.editor.drag, false);
          assert.deepEqual(after.state, before.state);
          assert.equal(after.undo, before.undo);
        } else {
          assert.ok(after.battle_view.inspect_pinned);
          const [l,t,r,b] = after.card;
          assert.ok(l >= 0 && t >= 0 && r <= w && b <= hgt);
        }
        await h.shot(scene + '-' + target + '-' + w);
      }
      if (target === 'drag') {
        await page.mouse.up();
        await h.waitNextAppFrame((await h.state()).app_frames, 'release after resize');
        assert.deepEqual((await h.state()).state, before.state);
        assert.equal((await h.state()).undo, before.undo);
      }
    }
    await resize(height, width);
    for (const scene of ['wound','crowd']) {
      await h.open(scene, 'Battle');
      const { focus, total } = (await h.state()).battle_view;
      let inspected = 0;
      for (const time of [...focus, total]) {
        if ((await h.state()).battle_time < time - 0.005) await h.press('next-beat');
        const snap = await h.state();
        assert.ok(Math.abs(snap.battle_time - time) < 0.005, scene + ' checkpoint ' + time);
        for (const [id, bearer] of snap.battle_view.status_ids) {
          const label = scene + ' at ' + time + ' status ' + id;
          assert.ok(snap.controls.some(([key]) => key === 'status-' + id), 'Missing mark ' + label);
          await h.press('unit-' + bearer);
          const {control_rects} = await h.state();
          const chip = control_rects.find(([key]) => key === 'application-' + id);
          const close = control_rects.find(([key]) => key === 'close-inspect');
          assert.ok(chip && close && (chip[2] >= close[4] + 2 || chip[3] <= close[1] - 2), 'Obstructed chip ' + label);
          await h.press('application-' + id);
          assert.equal((await h.state()).battle_view.inspect_status, id, label);
          await h.press('close-inspect');
          inspected++;
        }
      }
      console.log(height + 'x' + width, scene, inspected, 'live statuses opened');
      await h.press('replay');
      await h.waitState(() => window.arenaReview.playing, null, 'real-time replay');
      await h.waitState(() => {
        const s = window.arenaReview;
        return !s.playing && s.battle_time >= s.battle_view.total - 0.005;
      }, null, 'end of ' + scene, 45000);
      await h.waitNextAppFrame((await h.state()).app_frames, 'after playback');
      await h.shot(scene + '-end');
    }
    console.log(height + 'x' + width + ' rotations and both real-time replays OK');
  } finally {
    await browser.close();
    assert.deepEqual(errors, []);
  }
}

async function main() {
  const server = http.createServer((req, res) => {
    if (!/^\/(shop|fusion|wound|shield|grant|absorb|block|impact|crowd|scale|houses)\.html$/.test(req.url))
      return res.writeHead(204).end();
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    fs.createReadStream(path.join(directory, req.url)).pipe(res);
  });
  try {
    await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
    const origin = 'http://127.0.0.1:' + server.address().port;
    if (process.argv[4] === '--landscape') {
      await Promise.all([landscape(origin, 320, 568), landscape(origin, 390, 720)]);
      return;
    }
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
    // More simultaneous WebGL starts can stall a mouse-down past egui's
    // click threshold or skip the first replay beat between samples.
    const cases = [
      ...viewports.map(vp => () => walk(origin, vp)),
      () => runKeyboardFusion(origin),
      () => runWideBattle(origin),
      () => runPauseWaveProof(origin),
    ];
    const results = [];
    const parallelism = process.env.ARENA_WALK_SERIAL === '1' ? 1 : 2;
    for (let i = 0; i < cases.length; i += parallelism) {
      results.push(...await Promise.allSettled(cases.slice(i, i + parallelism).map(start => start())));
    }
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
