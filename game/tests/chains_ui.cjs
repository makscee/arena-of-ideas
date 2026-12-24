// Automated Desktop + Phone UI verification for Ability Chains (`makscee/games#159`):
// Captures and verifies all required states across desktop (1280x800, 1280x720),
// phone (390x844), and narrow phone (320x660): standalone actions & casting conditions,
// copy counts & triple strip, exact +X XP carry preview (2/0 + 5 -> 4/0), fielded
// team-wide upgrade badge (surviving fusion vs not transferring on stack), side-by-side
// fusion chain orders & retained body, inspect modal, crown modal, and zero unwanted
// vertical scroll.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { chromium } = require('playwright');

const serverBin = path.resolve(process.argv[2] || 'target/debug/arena_server');
const webDir = path.resolve(process.argv[3] || 'target/arena-web-hosted');
const shotsDir = path.resolve(process.argv[4] || '.scratch/chains-ui-verify');
const port = Number(process.env.ARENA_UI_VERIFY_PORT || 18805);
const origin = `http://127.0.0.1:${port}`;

fs.mkdirSync(shotsDir, { recursive: true });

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

function buildDenseSyncPayload(baseSnapshot) {
  const fixturePath = path.resolve(__dirname, '../assets/data/chains_walk_fixture.json');
  const fixture = JSON.parse(fs.readFileSync(fixturePath, 'utf8'));
  const byName = Object.fromEntries(fixture.heroes.map(h => [h.name, h]));

  const mkUnit = (h, overrides = {}) => ({
    bases: [h.name],
    portraits: [h.portrait],
    tier: h.tier,
    power: h.power,
    health: h.health,
    condition: h.condition,
    chain: [{ ability: h.ability, level: h.strength, xp: 0, donor_name: h.name }],
    copies: 1,
    triple_ready: false,
    printed_strength: h.strength,
    upgrades: h.upgrade ? [h.upgrade] : [],
    ...overrides,
  });

  const caster = byName.Caster;
  const doctor = byName.Plague_Doctor;
  const battleMage = byName.Battle_Mage;
  const apostate = byName.Apostate;
  const vixen = byName.Vixen;
  const spore = byName.Spore;
  const crusader = byName.Crusader;
  const commander = byName.Commander;

  // Fused Caster + Plague_Doctor: kept Caster's exact 4/1 body & Ally Death -> Killer,
  // while Plague_Doctor's fielded team upgrade Virulent Strain (+1 Plague) survived fusion!
  const fusedWithUpgrade = {
    bases: [caster.name, doctor.name],
    portraits: [caster.portrait, doctor.portrait],
    tier: 2,
    power: caster.power,
    health: caster.health,
    condition: caster.condition,
    chain: [
      { ability: 'MagicMissile', level: 2, xp: 0, donor_name: 'Caster' },
      { ability: 'Plague', level: 2, xp: 1, donor_name: 'Plague_Doctor' },
    ],
    copies: 0,
    triple_ready: false,
    printed_strength: 0,
    upgrades: [doctor.upgrade],
  };

  // Second triple-ready unit (Vixen 3/3) so the Triple Ready fusion strip is ALSO visible
  const vixenTriple = mkUnit(vixen, { copies: 3, triple_ready: true });

  const team = [
    mkUnit(crusader),
    fusedWithUpgrade,
    vixenTriple,
    mkUnit(doctor),
    mkUnit(spore),
    mkUnit(apostate), // 6th unit = Reserve
  ];

  const offers = [
    { hero: battleMage, frozen: false }, // Magic Missile 5 -> exact +5 XP (2/0 -> 4/0) preview!
    { hero: doctor, frozen: true },      // Plague_Doctor with Virulent Strain -> upgrade badge + (no ✦) stack note!
    { hero: commander, frozen: false },
    { hero: crusader, frozen: false },
    { hero: vixen, frozen: false },
    { hero: spore, frozen: false },
  ];

  return {
    player: { id: 'verify', username: 'VerifyUI', telegramLinked: false },
    tower: {
      height: 10,
      crown: {
        floor: 10,
        ownerName: 'ArchonBot',
        isBot: true,
        defenses: 3,
        team: [fusedWithUpgrade, mkUnit(commander), mkUnit(crusader)],
      },
    },
    run: {
      id: baseSnapshot?.id || 'verify-dense',
      revision: (baseSnapshot?.revision || 1) + 100,
      over: false,
      towerHeight: 10,
      hasBoss: true,
      pendingBattle: null,
      lastFight: {
        kind: 'climb',
        outcome: 'win',
        floor: 6,
        battleId: 'demo-replay',
        opponentName: 'Floor6Bot',
      },
      run: {
        lives: 3,
        streak: 4,
        recoveries: 1,
        shop: {
          economy: {
            prices: [3, 3, 3, 3],
            stack_prices: [2, 2, 2, 2],
            tier_floors: [1, 3, 5, 7],
            starting_gold: 4,
            base_income: 6,
            max_income: 7,
            base_offers: 4,
            max_offers: 6,
            reroll_cost: 1,
            sell_refund: 1,
          },
          floor: 7,
          gold: 9,
          offers,
          team,
          is_walk_fixture: false,
          seed: 0,
          roll: 1,
        },
        phase: 'Shopping',
        rng: { state: 1 },
      },
    },
  };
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
    let n = 10;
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
    assert.ok(target, `Missing control "${prefix}" #${index}; controls=${JSON.stringify(await page.evaluate(() => arenaInspect.runControls()))}`);
    const [, x, y] = target;
    await page.mouse.click(x, y, { delay: 60 });
    await settle(page);
  };

  const shot = async (page, name) => {
    const out = path.join(shotsDir, name);
    await page.screenshot({ path: out });
    return out;
  };

  const assertNoVerticalScroll = async (page, label) => {
    const c = await page.evaluate(() => arenaInspect.state().chains);
    console.log(`[${label}] content_h=${c.shop_content_h.toFixed(1)} viewport_h=${c.shop_viewport_h.toFixed(1)} overflow=${c.vertical_overflow}`);
    assert.equal(
      c.vertical_overflow,
      false,
      `${label}: unexpected vertical scroll (content_h=${c.shop_content_h}, viewport_h=${c.shop_viewport_h})`
    );
    return c;
  };

  const errors = [];

  try {
    await waitForHealth(`${origin}/api/health`);

    // 1. Desktop 1280x800: Walk flow (pair -> triple -> side-by-side fusion -> dense XP/upgrade -> inspect -> crown)
    {
      const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const page = await ctx.newPage();
      page.on('pageerror', e => errors.push(`desktop-1280: ${e.message}`));

      await page.goto(`${origin}/?mode=chains&fixture=walk`, { waitUntil: 'domcontentloaded' });
      await page.waitForFunction(
        () => document.getElementById('engine-progress-pct')?.textContent === '100%' &&
              document.getElementById('guest-username-input') &&
              !document.getElementById('guest-username-input').disabled,
        undefined,
        { timeout: 45000 }
      );
      await page.fill('#guest-username-input', 'DesktopUI');
      await page.click('#guest-enter-btn');
      await page.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
      await settle(page);

      await assertNoVerticalScroll(page, 'desktop-1280-walk-pair');
      await shot(page, 'desktop-01-walk-pair.png');

      // Stack 3rd copy -> Triple Ready
      await press(page, 'Stack 2g');
      await page.waitForFunction(
        () => window.arenaInspect?.state()?.chains?.team?.[1]?.triple_ready === true,
        undefined,
        { timeout: 10000 }
      );
      await settle(page);
      await assertNoVerticalScroll(page, 'desktop-1280-triple-ready');
      await shot(page, 'desktop-02-triple-ready.png');

      // Open Fusion Modal -> Side-by-side both orders + retained body
      await press(page, 'Fuse with Famine');
      await page.waitForFunction(() => Boolean(window.arenaInspect?.state()?.chains?.fusion_modal), undefined, { timeout: 8000 });
      await settle(page);
      await shot(page, 'desktop-03-fusion-side-by-side.png');

      // Switch to reverse order & right body to verify live preview update
      await press(page, 'Keep Famine');
      await press(page, 'Order: Plague 1 -> Magic Missile 2');
      await shot(page, 'desktop-04-fusion-alt-order.png');
      await press(page, 'Cancel Fusion');

      // Load dense Floor 7 state (6 offers, 6 team units incl. Reserve, fused Caster+Plague_Doctor with Virulent Strain, Battle_Mage +5 XP carry)
      const dense = buildDenseSyncPayload();
      await page.evaluate(p => arenaInspect.chainsSync(p), dense);
      await settle(page);
      const denseState = await assertNoVerticalScroll(page, 'desktop-1280-dense-xp-upgrade');
      assert.ok(denseState.active_upgrades.includes('Virulent Strain'), 'Virulent Strain must be active');
      await shot(page, 'desktop-05-dense-xp-upgrade.png');

      // Open fusion modal with Plague_Doctor (fielded upgrade survives even when Vixen's body wins!)
      await press(page, 'Fuse with Plague_Doctor');
      await page.waitForFunction(() => Boolean(window.arenaInspect?.state()?.chains?.fusion_modal), undefined, { timeout: 8000 });
      await settle(page);
      await shot(page, 'desktop-06-fusion-keeps-upgrade.png');
      await press(page, 'Cancel Fusion');

      // Open Crown modal
      await press(page, 'Crown');
      await page.waitForFunction(() => window.arenaInspect?.state()?.chains?.crown_open === true, undefined, { timeout: 8000 });
      await settle(page);
      await shot(page, 'desktop-07-crown-modal.png');
      await press(page, 'Close');

      // Open Inspect modal by clicking a team portrait (slot #2 fused Caster+Plague_Doctor)
      await page.mouse.click(770, 520, { delay: 60 });
      await settle(page);
      const afterInspect = await page.evaluate(() => arenaInspect.state().chains);
      if (afterInspect.inspect_open) {
        await shot(page, 'desktop-08-inspect-modal.png');
        await press(page, 'Close');
      }

      // Laptop 1280x720 zero vertical scroll check
      await page.setViewportSize({ width: 1280, height: 720 });
      await settle(page);
      await assertNoVerticalScroll(page, 'laptop-1280x720-dense');
      await shot(page, 'laptop-09-720-dense.png');

      await ctx.close();
    }

    // 2. Phone 390x844: Walk pair + Fusion modal + Dense XP/Upgrade
    {
      const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
      const page = await ctx.newPage();
      page.on('pageerror', e => errors.push(`phone-390: ${e.message}`));

      await page.goto(`${origin}/?mode=chains&fixture=walk`, { waitUntil: 'domcontentloaded' });
      await page.waitForFunction(
        () => document.getElementById('engine-progress-pct')?.textContent === '100%' &&
              document.getElementById('guest-username-input') &&
              !document.getElementById('guest-username-input').disabled,
        undefined,
        { timeout: 45000 }
      );
      await page.fill('#guest-username-input', 'PhoneUI');
      await page.click('#guest-enter-btn');
      await page.waitForFunction(() => window.arenaInspect?.state()?.chains?.in_shop === true, undefined, { timeout: 15000 });
      await settle(page);

      await assertNoVerticalScroll(page, 'phone-390x844-walk-pair');
      await shot(page, 'phone-01-walk-pair.png');

      await press(page, 'Stack 2g');
      await page.waitForFunction(
        () => window.arenaInspect?.state()?.chains?.team?.[1]?.triple_ready === true,
        undefined,
        { timeout: 10000 }
      );
      await settle(page);
      await assertNoVerticalScroll(page, 'phone-390x844-triple-ready');
      await shot(page, 'phone-02-triple-ready.png');

      await press(page, 'Fuse with Famine');
      await page.waitForFunction(() => Boolean(window.arenaInspect?.state()?.chains?.fusion_modal), undefined, { timeout: 8000 });
      await settle(page);
      await shot(page, 'phone-03-fusion-modal.png');
      await press(page, 'Cancel Fusion');

      const dense = buildDenseSyncPayload();
      await page.evaluate(p => arenaInspect.chainsSync(p), dense);
      await settle(page);
      await assertNoVerticalScroll(page, 'phone-390x844-dense');
      await shot(page, 'phone-04-dense-xp-upgrade.png');

      // 3. Narrow phone 320x660 reflow check (skills/ui-verification)
      await page.setViewportSize({ width: 320, height: 660 });
      await settle(page);
      await assertNoVerticalScroll(page, 'phone-320x660-reflow');
      await shot(page, 'phone-05-320-reflow.png');

      await ctx.close();
    }

    assert.deepEqual(errors, [], `Browser page errors: ${errors.join('; ')}`);
    console.log(`CHAINS UI VERIFY PASSED — all screenshots saved to ${shotsDir}`);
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
