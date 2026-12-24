// End-to-end disposable-DB verification of the hosted Ability Chains online build
// (`makscee/games#153`, `#161`):
// - one-time clean reset via `scripts/clean-reset-arena-db.sh --local` on a disposable SQLite DB
// - stale client session cookie + stale localStorage automatic recovery to Lobby
// - 10-floor bot-built Tower with zero Ghosts, climb-only Floors 1-2, Crown + Recent Tower Activity
// - guest login, shop buy, reload resume, Floor 1 battle + settle to Floor 2, shareable /b/<id> replay
// - phone viewport + Account / Telegram deep-link modal
// - actual server process stop + restart against the same disposable DB verifying persistence!
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawn } = require('node:child_process');
const { chromium } = require('playwright');

const repoRoot = path.resolve(__dirname, '../..');
const serverBin = path.resolve(process.argv[2] || 'target/debug/arena_server');
const webDir = path.resolve(process.argv[3] || 'target/arena-web-hosted');
const shotsDir = process.argv[4] ? path.resolve(process.argv[4]) : null;
const port = Number(process.env.ARENA_TEST_PORT || 18793);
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

function startServer(dbPath) {
  const srvEnv = { ...process.env };
  delete srvEnv.ARENA_TELEGRAM_BOT_TOKEN;
  delete srvEnv.ARENA_TELEGRAM_ENV;
  const srv = spawn(serverBin, [], {
    env: {
      ...srvEnv,
      HOST: '127.0.0.1',
      PORT: String(port),
      ARENA_DB: dbPath,
      ARENA_WEB_DIR: webDir,
      ARENA_PUBLIC_ORIGIN: origin,
      ARENA_TELEGRAM_FAKE: '1',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let logs = '';
  srv.stdout.on('data', d => { logs += d.toString(); });
  srv.stderr.on('data', d => { logs += d.toString(); });
  return { srv, getLogs: () => logs };
}

async function stopServer(srv) {
  if (!srv || srv.exitCode !== null) return;
  await new Promise(resolve => {
    srv.once('exit', resolve);
    srv.kill('SIGTERM');
    setTimeout(resolve, 4000);
  });
}

async function run() {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'arena-online-e2e-'));
  const dbPath = path.join(tmpDir, 'disposable-arena.db');
  const preservedCfg = path.join(tmpDir, 'telegram.env');
  fs.writeFileSync(preservedCfg, 'ARENA_TELEGRAM_BOT_TOKEN=preserved-local-test\n');
  // Seed garbage bytes at dbPath first to verify clean-reset wipes and replaces it cleanly.
  fs.writeFileSync(dbPath, 'dirty-pre-release-placeholder');

  // 1. Rehearse explicit one-time clean reset script against disposable temp DB with validated 10-floor seed.
  const seedPath = path.join(repoRoot, 'game/assets/data/chains_seed_tower_10.json');
  const resetOut = execFileSync(
    path.join(repoRoot, 'scripts/clean-reset-arena-db.sh'),
    ['--local', dbPath, '--yes-wipe-arena-db', '--server-bin', serverBin, '--seed', seedPath],
    { encoding: 'utf8' }
  );
  assert.ok(resetOut.includes('"towerHeight": 10'), `Expected 10-floor reset report: ${resetOut}`);
  assert.ok(resetOut.includes('"humanPlayers": 0'), `Expected 0 human players after reset: ${resetOut}`);
  assert.equal(
    fs.readFileSync(preservedCfg, 'utf8'),
    'ARENA_TELEGRAM_BOT_TOKEN=preserved-local-test\n',
    'Preserved config file must stay untouched'
  );

  let proc = startServer(dbPath);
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

  const press = async (page, prefix, { touch = false, index = 0 } = {}) => {
    await page.waitForFunction(
      ([p, i]) => (window.arenaInspect?.runControls() || []).filter(([t]) => t === p || t.startsWith(p)).length > i,
      [prefix, index],
      { timeout: 10000 }
    );
    const target = (await buttons(page, prefix))[index];
    assert.ok(target, `Missing visible control "${prefix}" #${index}`);
    const [, x, y] = target;
    if (touch) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 75 });
    await settle(page);
  };

  const shot = async (page, name) => {
    if (shotsDir) await page.screenshot({ path: path.join(shotsDir, name) });
  };

  try {
    await waitForHealth(`${origin}/api/health`);

    // 2. Stale client cookie + stale localStorage recovery on Desktop (1280x800).
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    await ctx.addCookies([{
      name: 'arena_sid',
      value: 'stale-cookie-from-before-clean-reset',
      url: origin,
      httpOnly: true,
    }]);
    await ctx.addInitScript(() => {
      window.localStorage.setItem('arena_legacy_run', '{"floor":9}');
      window.localStorage.setItem('arena_editor_draft', 'keep-me');
      window.sessionStorage.setItem('arena_legacy_tab', '1');
    });

    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));

    await page.goto(origin, { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(
      () => document.getElementById('tower-height-pill')?.textContent?.includes('Floor 10'),
      undefined, { timeout: 10000 }
    );
    await page.waitForFunction(
      () => document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );

    // Stale cookie & localStorage must have been cleared cleanly and guest form ready.
    const remainingCookies = (await ctx.cookies(origin)).filter(c => c.name === 'arena_sid' && c.value);
    assert.equal(remainingCookies.length, 0, 'Stale arena_sid cookie must be cleared on /api/me');
    const staleLs = await page.evaluate(() => window.localStorage.getItem('arena_legacy_run'));
    assert.equal(staleLs, null, 'Stale arena_* localStorage must be cleared on unauthenticated boot');
    const unrelatedLs = await page.evaluate(() => window.localStorage.getItem('arena_editor_draft'));
    assert.equal(unrelatedLs, 'keep-me', 'Unrelated arena_* origin storage keys must be preserved');

    const champText = await page.textContent('#crown-units');
    assert.ok(!champText.includes('undefined'), `Champion chips had undefined stats: ${champText}`);
    assert.ok(!champText.toLowerCase().includes('ghost'), `Crown must never contain Ghosts: ${champText}`);
    await shot(page, '01-desktop-lobby-after-reset.png');

    // Reserved username rejected, valid guest enters Floor 1 Ability Chains shop.
    await page.fill('#guest-username-input', 'bot-nope');
    await page.click('#guest-enter-btn');
    await page.waitForFunction(
      () => document.getElementById('lobby-error')?.textContent?.includes('reserved'),
      undefined, { timeout: 5000 }
    );

    await page.fill('#guest-username-input', 'OnlineHero');
    await page.click('#guest-enter-btn');
    await page.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
    await settle(page);

    // Floor 1 is climb-only (no Boss Battle button), opening economy is 6g with 4 offers.
    const f1State = await page.evaluate(() => arenaInspect.state().chains);
    assert.equal(f1State.floor, 1);
    assert.equal(f1State.has_boss, false);
    assert.equal(f1State.gold, 6, `Expected 6g opening gold, got ${f1State.gold}`);
    assert.equal(f1State.offers.length, 4, `Expected 4 opening offers, got ${f1State.offers.length}`);
    assert.equal((await buttons(page, 'Boss Battle')).length, 0, 'Floor 1 must not show Boss Battle');
    await shot(page, '02-desktop-chains-shop.png');

    // Buy a unit -> gold drops 6 -> 3, team len == 1.
    await press(page, 'Buy 3g');
    await page.waitForFunction(
      () => arenaInspect.state().chains.gold === 3 && arenaInspect.state().chains.team.length === 1,
      undefined, { timeout: 10000 }
    );
    await settle(page);

    // Crown modal shows summit Champion + Recent Tower Activity.
    await press(page, 'Crown');
    await page.waitForFunction(() => arenaInspect.state().chains.crown_open === true, undefined, { timeout: 5000 });
    await settle(page);
    assert.ok(await page.evaluate(() => arenaInspect.state().chains.activity_count >= 1), 'Crown must show Tower activity');
    await shot(page, '03-desktop-crown-modal.png');
    await press(page, 'Close');

    // Start Floor 1 Battle -> faces non-Ghost team -> finishes -> settle to Floor 2!
    await press(page, 'Start Battle');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === false && Boolean(arenaInspect.state().chains.pending_battle_id),
      undefined, { timeout: 10000 }
    );
    await page.evaluate(() => arenaInspect.seekFraction(1));
    await page.waitForFunction(
      () => (arenaInspect.runControls() || []).some(([t]) => t === 'Finish'),
      undefined, { timeout: 15000 }
    );
    await settle(page);
    const battleId = await page.evaluate(() => arenaInspect.state().chains.pending_battle_id);
    assert.ok(battleId && battleId.startsWith('cb_'), `Expected Ability Chains battle ID, got: ${battleId}`);

    await press(page, 'Finish');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === true && arenaInspect.state().chains.floor === 2,
      undefined, { timeout: 10000 }
    );
    await settle(page);
    assert.equal(await page.evaluate(() => arenaInspect.state().chains.has_boss), false, 'Floor 2 must still be climb-only');

    // Explicit Copy Link button alongside Replay Last Fight copies /b/<battleId> and shows toast.
    await page.evaluate(() => {
      window.__copiedReplayUrl = null;
      Object.defineProperty(navigator, 'clipboard', {
        configurable: true,
        value: { writeText: async text => { window.__copiedReplayUrl = text; } },
      });
    });
    await press(page, 'Copy Link');
    await page.waitForFunction(() => Boolean(window.__copiedReplayUrl), undefined, { timeout: 5000 });
    const copiedUrl = await page.evaluate(() => window.__copiedReplayUrl);
    assert.equal(copiedUrl, `${origin}/b/${battleId}`, `Copy Link copied wrong URL: ${copiedUrl}`);

    // 3. ACTUAL SERVER RESTART against the same disposable SQLite DB -> verify all progress persists!
    await stopServer(proc.srv);
    proc = startServer(dbPath);
    await waitForHealth(`${origin}/api/health`);

    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(
      () => document.getElementById('authed-username')?.textContent === 'OnlineHero' &&
            document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );
    const continueText = await page.textContent('#authed-play-btn');
    assert.ok(continueText.includes('Floor 2'), `Expected Continue Run Floor 2 after server restart, got: ${continueText}`);
    await page.click('#authed-play-btn');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === true && arenaInspect.state().chains.floor === 2,
      undefined, { timeout: 15000 }
    );
    await settle(page);

    // 3b. Climb Floor 2 -> reach Floor 3 -> Boss Battle becomes eligible -> finish Boss Battle
    // -> finished-run screen renders with New Run button -> start a fresh Floor 1 run without reloading!
    await press(page, 'Start Battle');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === false && Boolean(arenaInspect.state().chains.pending_battle_id),
      undefined, { timeout: 10000 }
    );
    await page.evaluate(() => arenaInspect.seekFraction(1));
    await page.waitForFunction(
      () => (arenaInspect.runControls() || []).some(([t]) => t === 'Finish'),
      undefined, { timeout: 15000 }
    );
    await settle(page);
    await press(page, 'Finish');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === true && arenaInspect.state().chains.floor === 3,
      undefined, { timeout: 10000 }
    );
    await settle(page);
    assert.equal(await page.evaluate(() => arenaInspect.state().chains.has_boss), true, 'Floor 3 must enable Boss Battle');
    assert.ok((await buttons(page, 'Boss Battle')).length >= 1, 'Boss Battle button must appear on Floor 3');

    await press(page, 'Boss Battle');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === false && Boolean(arenaInspect.state().chains.pending_battle_id),
      undefined, { timeout: 10000 }
    );
    await page.evaluate(() => arenaInspect.seekFraction(1));
    await page.waitForFunction(
      () => (arenaInspect.runControls() || []).some(([t]) => t === 'Finish'),
      undefined, { timeout: 15000 }
    );
    await settle(page);
    await press(page, 'Finish');
    await page.waitForFunction(
      () => arenaInspect.state().chains.over === true &&
            (arenaInspect.runControls() || []).some(([t]) => t === 'New Run'),
      undefined, { timeout: 10000 }
    );
    await settle(page);

    // Click New Run without reloading -> fresh Floor 1 shop immediately!
    await press(page, 'New Run');
    await page.waitForFunction(
      () => arenaInspect.state().chains.in_shop === true &&
            arenaInspect.state().chains.over === false &&
            arenaInspect.state().chains.floor === 1,
      undefined, { timeout: 10000 }
    );
    await settle(page);

    // 4. Shareable /b/<id> replay URL works in a fresh anonymous context after server restart!
    const anonCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const replayPage = await anonCtx.newPage();
    replayPage.on('pageerror', e => errors.push(e.message));
    const resp = await replayPage.goto(`${origin}/b/${battleId}`, { waitUntil: 'domcontentloaded' });
    assert.equal(resp.status(), 200);
    const ogTitle = await replayPage.locator('meta[property="og:title"]').getAttribute('content');
    assert.ok(ogTitle && ogTitle.includes('OnlineHero'), `Missing OG title: ${ogTitle}`);
    assert.ok(!ogTitle.toLowerCase().includes('ghost'), `Replay OG must not mention Ghost: ${ogTitle}`);
    await replayPage.waitForFunction(
      () => Boolean(window.arenaInspect?.state()?.chains?.replay) && Boolean(window.arenaInspect?.state()?.verdict),
      undefined, { timeout: 45000 }
    );
    assert.ok(
      (await buttons(replayPage, 'Back to Lobby')).length >= 1,
      'Anonymous replay viewer must see Back to Lobby (not Back to Shop)'
    );
    await shot(replayPage, '04-desktop-replay-after-restart.png');
    await anonCtx.close();

    // 5. Phone viewport (390x844) + Account & Telegram deep-link modal.
    const phoneCtx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
    const phonePage = await phoneCtx.newPage();
    phonePage.on('pageerror', e => errors.push(e.message));
    await phonePage.goto(origin, { waitUntil: 'domcontentloaded' });
    await phonePage.waitForFunction(
      () => document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );
    const overflow = await phonePage.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
    assert.equal(overflow, false, 'Phone lobby must have zero horizontal overflow');
    await phonePage.fill('#guest-username-input', 'PhoneHero');
    await phonePage.tap('#guest-enter-btn');
    await phonePage.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
    await settle(phonePage);

    await press(phonePage, 'Account', { touch: true });
    await phonePage.waitForFunction(() => !document.getElementById('account-overlay').classList.contains('hidden'), undefined, { timeout: 5000 });
    await phonePage.tap('#acct-link-tg-btn');
    await phonePage.waitForFunction(() => !document.getElementById('acct-tg-sheet').classList.contains('hidden'), undefined, { timeout: 5000 });
    const tgHref = await phonePage.getAttribute('#acct-tg-link', 'href');
    assert.ok(tgHref.startsWith('https://t.me/arenaofideas_bot?start='), `Unexpected TG deep link: ${tgHref}`);
    // Unlinked guest logout must show warning confirmation instead of immediately locking out the name.
    await phonePage.tap('#acct-tg-cancel');
    await phonePage.tap('#acct-logout-btn');
    await phonePage.waitForFunction(
      () => !document.getElementById('acct-logout-confirm').classList.contains('hidden'),
      undefined, { timeout: 5000 }
    );
    await phonePage.tap('#acct-logout-cancel');
    await phonePage.waitForFunction(
      () => document.getElementById('acct-logout-confirm').classList.contains('hidden'),
      undefined, { timeout: 5000 }
    );
    await shot(phonePage, '05-phone-account-tg.png');

    // 5b. Narrow phone (320x660) battle HUD regression (sol-loop S1):
    // Opening the Causal Chain Log must never cover wrapped Copy Link or Finish buttons.
    await phonePage.tap('#acct-close-btn');
    await phonePage.waitForFunction(() => document.getElementById('account-overlay').classList.contains('hidden'), undefined, { timeout: 5000 });
    await phonePage.setViewportSize({ width: 320, height: 660 });
    await settle(phonePage);
    await press(phonePage, 'Buy 3g', { touch: true });
    await phonePage.waitForFunction(() => arenaInspect.state().chains.team.length === 1, undefined, { timeout: 10000 });
    await settle(phonePage);
    await press(phonePage, 'Buy 3g', { touch: true });
    await phonePage.waitForFunction(() => arenaInspect.state().chains.team.length === 2, undefined, { timeout: 10000 });
    await settle(phonePage);
    await press(phonePage, 'Start Battle', { touch: true });
    await phonePage.waitForFunction(
      () => arenaInspect.state().chains.in_shop === false && Boolean(arenaInspect.state().chains.pending_battle_id),
      undefined, { timeout: 10000 }
    );
    await phonePage.evaluate(() => arenaInspect.seekFraction(1));
    await phonePage.waitForFunction(
      () => (arenaInspect.runControls() || []).some(([t]) => t === 'Finish'),
      undefined, { timeout: 15000 }
    );
    await settle(phonePage);
    const phoneBattleId = await phonePage.evaluate(() => arenaInspect.state().chains.pending_battle_id);
    if ((await buttons(phonePage, 'Log (')).length > 0) {
      await press(phonePage, 'Log (', { touch: true });
      await phonePage.waitForFunction(
        () => (arenaInspect.runControls() || []).some(([t]) => t.startsWith('Hide Log (')),
        undefined, { timeout: 5000 }
      );
      await settle(phonePage);
    }
    await shot(phonePage, '06-phone-320-battle-log-open.png');
    await phonePage.evaluate(() => {
      window.__phoneCopiedUrl = null;
      Object.defineProperty(navigator, 'clipboard', {
        configurable: true,
        value: { writeText: async text => { window.__phoneCopiedUrl = text; } },
      });
    });
    await press(phonePage, 'Copy Link', { touch: true });
    await phonePage.waitForFunction(() => Boolean(window.__phoneCopiedUrl), undefined, { timeout: 5000 });
    assert.equal(await phonePage.evaluate(() => window.__phoneCopiedUrl), `${origin}/b/${phoneBattleId}`);
    await press(phonePage, 'Finish', { touch: true });
    await phonePage.waitForFunction(
      () => arenaInspect.state().chains.in_shop === true && arenaInspect.state().chains.floor === 2,
      undefined, { timeout: 10000 }
    );
    await settle(phonePage);
    await shot(phonePage, '07-phone-320-after-battle.png');

    // Capture 390x844 Floor 2 (5-button bar with Copy Link) for S2 visual verification.
    await phonePage.setViewportSize({ width: 390, height: 844 });
    await settle(phonePage);
    await shot(phonePage, '08-phone-390-floor2-five-btns.png');

    await phoneCtx.close();
    await ctx.close();
    assert.deepEqual(errors, [], `Browser page errors: ${errors.join('; ')}`);
    console.log('ONLINE E2E PASSED (disposable clean-reset + stale cookie/storage recovery + no-Ghost 10f Tower + Crown/activity + server restart persistence + /b/<id> replay + phone Telegram modal)');
  } catch (err) {
    console.error('Server logs:\n', proc.getLogs());
    throw err;
  } finally {
    await browser.close();
    await stopServer(proc.srv);
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

run().catch(err => {
  console.error(err);
  process.exit(1);
});
