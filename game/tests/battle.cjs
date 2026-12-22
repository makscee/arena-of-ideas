// Exercise the packaged game without localStorage or asynchronous clipboard access.
// Run the same way as input.cjs. The canvas is in desktop logical pixels.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');
const { heroes } = require('../assets/data/heroes.json');

function rosterStats(name) {
  const { power, health } = heroes.find(hero => hero.name === name);
  return { power, health };
}

async function battle(browser) {
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.route('https://localhost/battle', route => route.fulfill({
    path: path.resolve(process.argv[2] || 'target/arena-web/index.html'),
    contentType: 'text/html',
    headers: { 'Content-Security-Policy': 'sandbox allow-scripts allow-popups allow-forms' },
  }));
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let count = 0;
    function frame() {
      if (++count === 6) resolve();
      else requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);
  }));
  const click = async (x, y) => {
    await page.mouse.click(x, y, { delay: 90 });
    await settle();
  };
  const load = async () => {
    await page.goto('https://localhost/battle');
    await page.locator('#loading').waitFor({ state: 'detached' });
    await settle();
    assert.equal(await page.evaluate(() => self.origin), 'null');
    assert.deepEqual(await cues(), []);
  };
  const cues = () => page.evaluate(() => arenaAudioLog.cues);
  const waitForCue = cue => page.waitForFunction(
    name => arenaAudioLog.cues.includes(name), cue, { timeout: 12000 });
  const copyCode = async (y = 342) => {
    await click(765, y);
    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+a' : 'Control+a');
    await settle();
    return page.evaluate(() => {
      const data = new DataTransfer();
      document.activeElement.dispatchEvent(new ClipboardEvent('copy', {
        bubbles: true, cancelable: true, clipboardData: data,
      }));
      return data.getData('text/plain');
    });
  };
  await load();
  await click(220, 26); // Edit
  await click(704, 42); // Plain duel
  await click(878, 20); // Done
  await click(77, 26); // 1v2
  await click(330, 571); // +1 HP
  await click(220, 26); // Edit
  await click(830, 292); // Save
  const code = await copyCode();
  const setup = JSON.parse(code);
  assert.deepEqual(setup.counts, [1, 2]);
  assert.equal(setup.teams[0][0].stats.health, 4);
  assert.equal(setup.tuning.weight, 1.45);
  assert.equal(setup.tuning.loop_replay, true);
  await click(808, 18); // Reset teams
  await click(893, 508); // Load from the full team view
  await click(830, 292);
  assert.equal(await copyCode(), code);

  await load();
  await click(220, 26);
  await click(766, 558);
  await page.evaluate(value => {
    const data = new DataTransfer();
    data.setData('text/plain', value);
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', {
      bubbles: true, cancelable: true, clipboardData: data,
    }));
  }, code);
  await settle();
  await click(892, 558); // Import
  await click(830, 292);
  assert.equal(await copyCode(), code);
  await click(878, 20); // Done
  await click(702, 25); // Hide
  await click(923, 25); // Show
  const beforeScrub = (await cues()).length;
  for (const x of [295, 315, 545, 425, 280]) await click(x, 538);
  assert.deepEqual((await cues()).slice(beforeScrub), [], 'scrubbing must stay silent');
  await click(482, 571);
  await waitForCue('death_double');
  const hits = await page.evaluate(() => arenaAudioLog.events.filter(e => e.slot === 0));
  assert.deepEqual(hits.map(e => e.cue), ['impact_survive', 'impact_fall']);
  assert.ok(hits.every(e => e.channels === 2 && e.peak > 0 && Math.abs(e.volume - 0.675) < 0.001));
  assert.deepEqual(errors, []);
  console.log('Opaque-origin setup round trip, controls, silent seeking and two strikes passed.');

  await load();
  await click(220, 26); // Edit
  await click(830, 508); // Save with both teams expanded
  const preset = JSON.parse(await copyCode(558));
  assert.deepEqual(preset.counts, [5, 5]);
  assert.equal(new Set(preset.teams.flat().map(u => u.hero)).size, 9);
  assert.equal(preset.teams[0][0].hero, 'Cursed');
  assert.equal(preset.teams[1][0].hero, 'Hypnotist');
  await click(707, 117); // Pick a different front
  await click(726, 204); // T1 Fighter (below tier filter bar + Plain)
  await click(892, 42); // Reroll
  await click(830, 508);
  const changed = JSON.parse(await copyCode(558));
  assert.equal(changed.teams[0][0].hero, 'Fighter');
  assert.deepEqual(changed.teams[0][0].stats, rosterStats('Fighter'));
  assert.notEqual(changed.seed, preset.seed);
  // Browse Tier 2 in the hero picker and pick a Tier 2 hero (Bat).
  await click(707, 117); // Reopen L1 hero picker
  await click(776, 148); // T2 filter tab
  await click(726, 184); // First T2 hero (Bat)
  await click(830, 508);
  const t2Changed = JSON.parse(await copyCode(558));
  assert.equal(t2Changed.teams[0][0].hero, 'Bat');
  assert.deepEqual(t2Changed.teams[0][0].stats, rosterStats('Bat'));
  await click(808, 18); // Restore the opening chain
  await click(878, 20);
  await click(482, 571);
  await waitForCue('step_up');
  // Hypnotist survives the strike; Caster's Magic Missile (remote_attack -> face_hit) finishes it
  // in Wave 1 alongside Right Prepper's Vitality (buff) and Cursed's Weakness (status), then both
  // fallen fronts dissolve before Wave 2 (Prepper/Apostate buff + Syren Weakness status) and step_up.
  const battleCues = (await cues()).filter(c => c !== 'click');
  assert.deepEqual(battleCues.slice(0, 10), [
    'windup', 'impact_survive', 'remote_attack', 'face_hit', 'buff', 'status', 'death_double', 'buff', 'status', 'step_up',
  ]);
  assert.deepEqual(errors, []);
  console.log('Tier 1 preset, hero picker, reroll and reaction playback passed.');

  const switchBattle = async change => {
    const before = (await cues()).filter(cue => cue === 'windup').length;
    await change();
    await settle();
    assert.equal((await cues()).filter(cue => cue === 'windup').length, before + 1);
  };
  await switchBattle(() => click(408, 570)); // Next, from 5v5 into Duel
  await switchBattle(() => click(251, 570)); // Previous
  await click(330, 570); // Open the battle menu
  await switchBattle(() => click(305, 395)); // Shields
  await switchBattle(() => page.keyboard.press('1'));
  await switchBattle(() => page.keyboard.press('ArrowLeft')); // Wrap to Tier 2+ fuse
  await switchBattle(() => page.keyboard.press('ArrowRight'));
  for (const key of ['2', '3', '4', '6', '7', '8', '9', '0', '1', '5']) {
    await switchBattle(() => page.keyboard.press(key));
  }
  await click(220, 26); // Inspect Back line
  await click(830, 354);
  const backLine = JSON.parse(await copyCode(404));
  assert.deepEqual(backLine.counts, [2, 3]);
  assert.equal(backLine.teams[0][0].hero, 'Rot');
  assert.equal(backLine.teams[1][1].hero, 'Caster');
  assert.ok(backLine.teams.flat().every(u => u.hero));
  assert.deepEqual(errors, []);
  console.log('All ten battles (incl. Tier 2+ presets), tier picker, shortcuts and reserve heroes passed.');

  // Exercise Fuse UI mode inside Edit: open Fuse, place a fused unit, and fight live.
  await click(926, 20); // Fuse toggle button in Edit header
  assert.equal(await page.evaluate(() => globalThis.arenaInspect.state().fuse_open), true);
  await page.mouse.move(820, 320);
  await page.mouse.wheel(0, 800);
  await settle();
  const mergesBefore = (await cues()).filter(c => c === 'merge').length;
  await click(742, 574); // Fuse & place
  assert.equal((await cues()).filter(c => c === 'merge').length, mergesBefore + 1);
  const windupsBefore = (await cues()).filter(c => c === 'windup').length;
  await click(844, 574); // Fight now
  assert.equal(await page.evaluate(() => globalThis.arenaInspect.state().fuse_open), false);
  assert.equal((await cues()).filter(c => c === 'windup').length, windupsBefore + 1);
  assert.deepEqual(errors, []);
  console.log('Sandbox Fuse UI, merge SFX, placement and live fight passed.');
}

(async () => {
  const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] });
  try {
    await battle(browser);
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
