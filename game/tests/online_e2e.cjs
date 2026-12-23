// Full end-to-end verification of the hosted online build (arena_server + streaming WASM):
// 10-floor bot tower, guest-with-username flow, reload persistence, online battle & settle,
// Crown + Recent Tower Activity, direct /b/<id> shareable replay URL, and desktop + phone UI.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { chromium } = require('playwright');

const serverBin = path.resolve(process.argv[2] || 'target/debug/arena_server');
const webDir = path.resolve(process.argv[3] || 'target/arena-web-hosted');
const shotsDir = process.argv[4] ? path.resolve(process.argv[4]) : null;
const port = Number(process.env.ARENA_TEST_PORT || 18791);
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
      ARENA_TELEGRAM_FAKE: '1',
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

  const buttons = async (page, label) => (await page.evaluate(() => arenaInspect.runControls()))
    .filter(([text]) => text === label || text.startsWith(label + ' '))
    .sort((a, b) => b[1] - a[1]);

  const press = async (page, label, { touch = false, index = 0 } = {}) => {
    const target = (await buttons(page, label))[index];
    assert.ok(target, `Missing visible control "${label}" #${index}`);
    const [, x, y] = target;
    if (touch) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 80 });
    await settle(page);
  };

  const shot = async (page, name) => {
    if (shotsDir) await page.screenshot({ path: path.join(shotsDir, name) });
  };

  try {
    await waitForHealth(`${origin}/api/health`);

    // --- DESKTOP WALK (1280x800) ---
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));

    await page.goto(origin, { waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() =>
      document.getElementById('tower-height-pill')?.textContent?.includes('Floor 10'),
      undefined, { timeout: 10000 }
    );
    await page.waitForFunction(() =>
      document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );
    // Verify Champion preview shows real hero names and numeric stats (never undefined)
    const champText = await page.textContent('#crown-units');
    assert.ok(!champText.includes('undefined'), `Champion chips had undefined stats: ${champText}`);
    assert.ok(champText.includes('Victim'), `Champion chips missing single hero name: ${champText}`);
    await shot(page, '01-desktop-lobby.png');

    // Validation rejects reserved bot- prefix
    await page.fill('#guest-username-input', 'bot-nope');
    await page.click('#guest-enter-btn');
    await page.waitForFunction(() =>
      document.getElementById('lobby-error')?.textContent?.includes('reserved'),
      undefined, { timeout: 5000 }
    );

    // Valid username enters online Floor 1 shop
    await page.fill('#guest-username-input', 'Playtester');
    await page.click('#guest-enter-btn');
    await page.waitForFunction(() => window.arenaInspect?.state()?.run?.in_shop === true, undefined, { timeout: 15000 });
    await settle(page);

    // Dev buttons must be hidden in player build
    assert.equal((await buttons(page, 'Sandbox')).length, 0, 'Sandbox hidden in online player build');
    assert.equal((await buttons(page, 'Empty Tower')).length, 0, 'Empty Tower hidden in online player build');
    await shot(page, '02-desktop-online-shop.png');

    // Reroll (server-side RNG) and Buy 3g
    await press(page, 'Reroll');
    await page.waitForTimeout(300);
    await settle(page);
    await press(page, 'Buy');
    await page.waitForFunction(() => arenaInspect.state().run.gold === 2 && arenaInspect.state().run.team.length === 1, undefined, { timeout: 8000 });
    await settle(page);

    // Full reload resumes via session cookie & lobby Continue button
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(() =>
      document.getElementById('authed-username')?.textContent === 'Playtester' &&
      document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );
    const continueText = await page.textContent('#authed-play-btn');
    assert.ok(continueText.includes('Floor 1') && continueText.includes('2g'), `Unexpected Continue text: ${continueText}`);
    await shot(page, '03-desktop-returning-lobby.png');

    await page.click('#authed-play-btn');
    await page.waitForFunction(() => arenaInspect.state().run.in_shop && arenaInspect.state().run.gold === 2, undefined, { timeout: 10000 });
    await settle(page);

    // Start Floor 1 Battle against Ghost -> plays deterministically and finishes
    await press(page, 'Start Battle');
    await page.waitForFunction(() => arenaInspect.state().run.fight === 'Climb', undefined, { timeout: 10000 });
    await page.waitForFunction(() => (arenaInspect.runControls() || []).some(([t]) => t === 'Finish'), undefined, { timeout: 25000 });
    await settle(page);
    await shot(page, '04-desktop-battle-end.png');

    // Fetch active run to grab the shareable battle ID before settling
    const meBeforeSettle = await page.evaluate(() => fetch('/api/me', { credentials: 'same-origin' }).then(r => r.json()));
    const battleId = meBeforeSettle.activeRun?.pendingBattle?.id;
    assert.ok(battleId && battleId.length >= 6, 'Pending battle must have shareable id');

    // Settle -> Floor 2
    await press(page, 'Finish');
    await page.waitForFunction(() => arenaInspect.state().run.in_shop && arenaInspect.state().run.floor === 2, undefined, { timeout: 10000 });
    await settle(page);

    // Crown modal shows online Champion + Recent Tower Activity
    await press(page, 'Crown');
    await page.waitForFunction(() => arenaInspect.state().run.selection === 'Crown', undefined, { timeout: 5000 });
    await settle(page);
    await shot(page, '05-desktop-crown-activity.png');
    await press(page, 'Back');

    // --- SHAREABLE REPLAY URL /b/<id> IN FRESH LOGGED-OUT CONTEXT ---
    const anonCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const replayPage = await anonCtx.newPage();
    replayPage.on('pageerror', e => errors.push(e.message));
    const replayHtmlResp = await replayPage.goto(`${origin}/b/${battleId}`, { waitUntil: 'domcontentloaded' });
    assert.equal(replayHtmlResp.status(), 200);
    const ogTitle = await replayPage.locator('meta[property="og:title"]').getAttribute('content');
    assert.ok(ogTitle && ogTitle.includes('Playtester vs Ghost'), `Missing battle OG title: ${ogTitle}`);
    await replayPage.waitForFunction(() => {
      const st = window.arenaInspect?.state();
      return st && st.run && st.run.active && !st.run.in_shop;
    }, undefined, { timeout: 45000 });
    await replayPage.waitForTimeout(1200);
    await shot(replayPage, '06-desktop-replay-url.png');
    await anonCtx.close();

    // --- PHONE WALK (390x844) ---
    const phoneCtx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
    const phonePage = await phoneCtx.newPage();
    phonePage.on('pageerror', e => errors.push(e.message));
    await phonePage.goto(origin, { waitUntil: 'domcontentloaded' });
    await phonePage.waitForFunction(() =>
      document.getElementById('engine-progress-pct')?.textContent === '100%',
      undefined, { timeout: 45000 }
    );
    const overflow = await phonePage.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
    assert.equal(overflow, false, 'Phone lobby must have zero horizontal overflow');
    await shot(phonePage, '07-phone-lobby.png');

    await phonePage.fill('#guest-username-input', 'PhoneHero');
    await phonePage.tap('#guest-enter-btn');
    await phonePage.waitForFunction(() => window.arenaInspect?.state()?.run?.in_shop === true, undefined, { timeout: 15000 });
    await settle(phonePage);
    assert.equal((await buttons(phonePage, 'Sandbox')).length, 0, 'Phone online bar hides Sandbox');
    await shot(phonePage, '08-phone-shop.png');

    // Open Account / Telegram link modal from phone top bar
    await press(phonePage, 'Account', { touch: true });
    await phonePage.waitForFunction(() => !document.getElementById('account-overlay').classList.contains('hidden'), undefined, { timeout: 5000 });
    await phonePage.tap('#acct-link-tg-btn');
    await phonePage.waitForFunction(() => !document.getElementById('acct-tg-sheet').classList.contains('hidden'), undefined, { timeout: 5000 });
    const tgHref = await phonePage.getAttribute('#acct-tg-link', 'href');
    assert.ok(tgHref.startsWith('https://t.me/arenaofideas_bot?start='), `Unexpected TG deep link: ${tgHref}`);
    await shot(phonePage, '09-phone-account-modal.png');

    await phoneCtx.close();
    await ctx.close();
    assert.deepEqual(errors, [], `Browser page errors: ${errors.join('; ')}`);
    console.log('ONLINE E2E PASSED (desktop + reload + battle + Crown + /b/<id> replay + phone + Telegram link)');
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
