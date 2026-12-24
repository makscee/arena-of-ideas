// End-to-end automated Ability Chains Walk verification (`makscee/games#153`, `#154`):
// Reproducible test shop (pair + compatible partner) -> buy 3rd copy -> preview both orders
// & retain casting condition with exact body -> fuse Magic Missile 2 -> Plague -> battle
// where ally dies to 2-HP enemy -> Magic Missile lethal hit -> Plague infects on impact ->
// friendly Skeleton raised -> see cause in playback -> reach Floor 2 shop -> reload ->
// replay the exact same fight (plus verify normal shops have no guaranteed triple).
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { chromium } = require('playwright');

const serverBin = path.resolve(process.argv[2] || 'target/debug/arena_server');
const webDir = path.resolve(process.argv[3] || 'target/arena-web-hosted');
const shotsDir = process.argv[4] ? path.resolve(process.argv[4]) : null;
const port = Number(process.env.ARENA_WALK_PORT || 18799);
const origin = `http://127.0.0.1:${port}`;

if (shotsDir) fs.mkdirSync(shotsDir, { recursive: true });

async function waitForHealth(url, timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const r = await fetch(url);
      if (r.ok) return;
    } catch (_) {}
    await new Promise(r => setTimeout(r, 150));
  }
  throw new Error(`arena_server did not become healthy at ${url}`);
}

async function run() {
  const srvEnv = { ...process.env };
  delete srvEnv.ARENA_TELEGRAM_BOT_TOKEN;
  delete srvEnv.ARENA_TELEGRAM_ENV;
  const srv = spawn(serverBin, [], {
    env: {
      ...srvEnv,
      HOST: '127.0.0.1',
      PORT: String(port),
      ARENA_DB: ':memory:',
      ARENA_WEB_DIR: webDir,
      ARENA_PUBLIC_ORIGIN: origin,
      ARENA_ALLOW_TEST_FIXTURES: '1',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let srvLogs = '';
  srv.stdout.on('data', d => { srvLogs += d.toString(); });
  srv.stderr.on('data', d => { srvLogs += d.toString(); });

  const browser = await chromium.launch({
    args: ['--use-gl=angle', '--use-angle=swiftshader-webgl', '--enable-webgl', '--ignore-gpu-blocklist'],
  });

  const settle = page => page.evaluate(() => new Promise(resolve => {
    let n = 6;
    function frame() { if (--n) requestAnimationFrame(frame); else resolve(); }
    requestAnimationFrame(frame);
  }));

  const buttons = async (page, prefix) => (await page.evaluate(() => arenaInspect.runControls()))
    .filter(([text]) => text === prefix || text.startsWith(prefix));

  const press = async (page, prefix, index = 0) => {
    await page.waitForFunction(
      ([p, i]) => (window.arenaInspect?.runControls() || []).filter(([t]) => t === p || t.startsWith(p)).length > i,
      [prefix, index],
      { timeout: 10000 }
    );
    const list = await buttons(page, prefix);
    const target = list[index];
    assert.ok(target, `Missing visible control "${prefix}" #${index}; available: ${JSON.stringify(await page.evaluate(() => arenaInspect.runControls()))}`);
    const [, x, y] = target;
    await page.mouse.click(x, y, { delay: 75 });
    await settle(page);
  };

  const shot = async (page, name) => {
    if (shotsDir) await page.screenshot({ path: path.join(shotsDir, name) });
  };

  try {
    await waitForHealth(`${origin}/api/health`);

    // --- 0. Verify normal shop has NO guaranteed triple (no fixture param) ---
    const normalCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const normalPage = await normalCtx.newPage();
    const errors = [];
    normalPage.on('pageerror', e => errors.push(e.message));
    await normalPage.goto(`${origin}/?mode=chains`, { waitUntil: 'domcontentloaded' });
    await normalPage.waitForFunction(
      () => document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined,
      { timeout: 45000 }
    );
    await normalPage.fill('#guest-username-input', 'NormalPlayer');
    await normalPage.click('#guest-enter-btn');
    await normalPage.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
    const normalState = await normalPage.evaluate(() => arenaInspect.state().chains);
    assert.equal(normalState.is_walk_fixture, false, 'normal shop must not be walk fixture');
    assert.equal(normalState.team.length, 0, 'normal opening shop must start with empty team (no guaranteed triple)');
    assert.equal(normalState.has_boss, false, 'Floor 1 must be climb-only (no boss)');
    await normalCtx.close();

    // --- 1. Full playable Walk in reproducible test shop ---
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const page = await ctx.newPage();
    page.on('pageerror', e => errors.push(e.message));

    await page.goto(`${origin}/?mode=chains&fixture=walk`, { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(
      () => document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined,
      { timeout: 45000 }
    );
    await page.fill('#guest-username-input', 'WalkHero');
    await page.click('#guest-enter-btn');
    await page.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
    await settle(page);

    const startShop = await page.evaluate(() => arenaInspect.state().chains);
    assert.equal(startShop.is_walk_fixture, true);
    assert.equal(startShop.floor, 1);
    assert.equal(startShop.has_boss, false, 'Floor 1 must have no Boss Battle');
    assert.equal(startShop.team.length, 3);
    assert.equal(startShop.team[1].name, 'Caster');
    assert.equal(startShop.team[1].copies, 2, 'Walk shop starts with Caster pair (2/3)');
    assert.equal(startShop.team[2].name, 'Famine', 'Walk shop has compatible Plague partner Famine');
    assert.equal((await buttons(page, 'Boss Battle')).length, 0, 'Boss Battle must not appear on Floor 1');
    await shot(page, '01-walk-shop-pair.png');

    // 2. Buy the third copy onto Caster -> becomes 3/3 TRIPLE with unchanged 4/1 stats
    await press(page, 'Stack 2g');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.team?.[1]?.triple_ready === true,
      undefined,
      { timeout: 10000 }
    );
    await settle(page);
    const afterTriple = await page.evaluate(() => arenaInspect.state().chains);
    assert.equal(afterTriple.team[1].copies, 3);
    assert.equal(afterTriple.team[1].power, 4);
    assert.equal(afterTriple.team[1].health, 1);
    await shot(page, '02-walk-triple-ready.png');

    // 3. Open Fusion modal, preview BOTH orders and retaining body+condition independently
    await press(page, 'Fuse with Famine');
    await page.waitForFunction(
      () => Boolean(window.arenaInspect?.state()?.chains?.fusion_modal),
      undefined,
      { timeout: 8000 }
    );
    await settle(page);
    const modal1 = await page.evaluate(() => arenaInspect.state().chains.fusion_modal);
    assert.equal(modal1.preview.left_then_right.chain_label, 'Magic Missile 2 -> Plague 1');
    assert.equal(modal1.preview.right_then_left.chain_label, 'Plague 1 -> Magic Missile 2');
    assert.equal(modal1.preview.retained_power, 4);
    assert.equal(modal1.preview.retained_health, 1);
    await shot(page, '03-walk-fusion-preview-mm-plague.png');

    // Preview reverse order (Plague 1 -> Magic Missile 2) and alternative body (Famine 2/4)
    await press(page, 'Order: Plague 1 -> Magic Missile 2');
    await press(page, 'Keep Famine');
    await settle(page);
    const modalAlt = await page.evaluate(() => arenaInspect.state().chains.fusion_modal);
    assert.equal(modalAlt.chain_order, 'right_then_left');
    assert.equal(modalAlt.keep_body, 'right');
    assert.equal(modalAlt.preview.retained_power, 2);
    assert.equal(modalAlt.preview.retained_health, 4);

    // Switch back to Magic Missile 2 -> Plague 1 keeping Caster's 4/1 body & Ally Death -> Killer
    await press(page, 'Keep Caster');
    await press(page, 'Order: Magic Missile 2 -> Plague 1');
    await settle(page);

    // Commit fusion!
    await press(page, 'Accept Fusion');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.team?.length === 2,
      undefined,
      { timeout: 10000 }
    );
    await settle(page);
    const afterFuse = await page.evaluate(() => arenaInspect.state().chains);
    assert.equal(afterFuse.team[1].chain, 'Magic Missile 2 -> Plague 1');
    assert.equal(afterFuse.team[1].power, 4);
    assert.equal(afterFuse.team[1].health, 1);
    assert.equal(afterFuse.team[1].condition, 'Ally Death -> Killer');
    await shot(page, '04-walk-fused-team.png');

    // 4. Start Battle -> watch Magic Missile 2 lethal hit -> Plague on impact -> friendly Skeleton raised!
    await press(page, 'Start Battle');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.in_shop === false,
      undefined,
      { timeout: 10000 }
    );
    await page.waitForFunction(
      () => (window.arenaInspect?.runControls() || []).some(([t]) => t === 'Finish'),
      undefined,
      { timeout: 25000 }
    );
    await settle(page);

    const battleEnd = await page.evaluate(() => arenaInspect.state());
    const battleId = battleEnd.chains.pending_battle_id;
    assert.ok(battleId && battleId.length >= 6, 'Battle must have shareable replay ID');
    const trace = battleEnd.causal_trace;
    assert.ok(
      trace.some(e => e.ability === 'MagicMissile' && e.lethal_contact === true),
      `Expected lethal MagicMissile in playback trace: ${JSON.stringify(trace)}`
    );
    assert.ok(
      trace.some(e => e.ability === 'Plague' && e.lethal_contact === true && !e.raised_skeleton),
      `Expected Plague on lethal contact in playback trace: ${JSON.stringify(trace)}`
    );
    assert.ok(
      trace.some(e => Array.isArray(e.raised_skeleton) && e.raised_skeleton[0] === 0),
      `Expected friendly Skeleton raised in playback trace: ${JSON.stringify(trace)}`
    );
    await shot(page, '05-walk-battle-causality.png');

    // 4b. Deterministic 320x660 battle HUD regression (sol-loop S1/S5):
    // With the 3-event Causal Chain Log open on narrow phone, Copy Link and Finish must both remain clickable.
    await page.setViewportSize({ width: 320, height: 660 });
    await settle(page);
    if ((await buttons(page, 'Hide Log (3)')).length === 0) {
      await press(page, 'Log (3)');
    }
    await page.waitForFunction(
      () => (window.arenaInspect?.runControls() || []).some(([t]) => t === 'Hide Log (3)'),
      undefined,
      { timeout: 5000 }
    );
    await settle(page);
    await page.evaluate(() => {
      window.__walkCopiedUrl = null;
      Object.defineProperty(navigator, 'clipboard', {
        configurable: true,
        value: { writeText: async text => { window.__walkCopiedUrl = text; } },
      });
    });
    await press(page, 'Copy Link');
    await page.waitForFunction(() => Boolean(window.__walkCopiedUrl), undefined, { timeout: 5000 });
    assert.equal(await page.evaluate(() => window.__walkCopiedUrl), `${origin}/b/${battleId}`);

    // 5. Reach next shop (Floor 2) by clicking Finish while the 320x660 log is open
    await press(page, 'Finish');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.in_shop === true &&
            window.arenaInspect?.state()?.chains?.floor === 2,
      undefined,
      { timeout: 10000 }
    );
    await page.setViewportSize({ width: 1280, height: 800 });
    await settle(page);
    const floor2Shop = await page.evaluate(() => arenaInspect.state().chains);
    assert.equal(floor2Shop.floor, 2);
    assert.equal(floor2Shop.has_boss, false, 'Floor 2 must still be climb-only');
    assert.equal(floor2Shop.last_fight.battleId, battleId);
    await shot(page, '06-walk-floor2-shop.png');

    // 6. Reload the page -> resumes Floor 2 shop via session cookie -> Replay the exact same fight!
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(
      () => document.getElementById('authed-username')?.textContent === 'WalkHero' &&
            document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined,
      { timeout: 45000 }
    );
    const continueText = await page.textContent('#authed-play-btn');
    assert.ok(continueText.includes('Floor 2'), `Expected Continue Run Floor 2 after reload, got: ${continueText}`);
    await page.click('#authed-play-btn');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.in_shop === true &&
            window.arenaInspect?.state()?.chains?.floor === 2,
      undefined,
      { timeout: 15000 }
    );
    await settle(page);

    await press(page, 'Replay Last Fight');
    await page.waitForFunction(
      () => Boolean(window.arenaInspect?.state()?.chains?.replay),
      undefined,
      { timeout: 10000 }
    );
    await page.waitForFunction(
      () => Boolean(window.arenaInspect?.state()?.verdict),
      undefined,
      { timeout: 25000 }
    );
    await settle(page);
    const replayState = await page.evaluate(() => arenaInspect.state());
    assert.equal(replayState.chains.replay.id, battleId);
    assert.equal(replayState.verdict, battleEnd.verdict, 'Replay verdict must match original fight');
    assert.deepEqual(replayState.causal_trace, battleEnd.causal_trace, 'Replay causal trace must match original fight');
    await shot(page, '07-walk-replayed-fight.png');

    // Return to Floor 2 shop cleanly
    await press(page, 'Back to Shop');
    await page.waitForFunction(
      () => window.arenaInspect?.state()?.chains?.in_shop === true &&
            window.arenaInspect?.state()?.chains?.floor === 2,
      undefined,
      { timeout: 10000 }
    );

    // 7. Also verify direct shareable /c/<id> replay URL works in a fresh logged-out context!
    const anonCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const replayPage = await anonCtx.newPage();
    replayPage.on('pageerror', e => errors.push(e.message));
    const resp = await replayPage.goto(`${origin}/c/${battleId}`, { waitUntil: 'domcontentloaded' });
    assert.equal(resp.status(), 200);
    const ogTitle = await replayPage.locator('meta[property="og:title"]').getAttribute('content');
    assert.ok(ogTitle && ogTitle.includes('WalkHero'), `Missing Ability Chains OG title: ${ogTitle}`);
    await replayPage.waitForFunction(
      () => Boolean(window.arenaInspect?.state()?.chains?.replay) && Boolean(window.arenaInspect?.state()?.verdict),
      undefined,
      { timeout: 45000 }
    );
    const anonState = await replayPage.evaluate(() => arenaInspect.state());
    assert.deepEqual(anonState.causal_trace, battleEnd.causal_trace);
    await anonCtx.close();

    await ctx.close();
    assert.deepEqual(errors, [], `Browser page errors: ${errors.join('; ')}`);
    console.log('ABILITY CHAINS WALK PASSED (normal-shop guard + pair -> 3rd copy -> preview both orders & body -> fuse MM2->Plague -> lethal hit + Plague + Skeleton + causal playback -> Floor 2 -> reload -> replay + /c/<id>)');
  } catch (err) {
    console.error('Server logs:\n', srvLogs);
    throw err;
  } finally {
    await browser.close();
    srv.kill('SIGTERM');
  }
}

run().catch(err => {
  console.error(err);
  process.exit(1);
});
