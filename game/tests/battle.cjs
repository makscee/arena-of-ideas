// Exercise the packaged game without localStorage or asynchronous clipboard access.
// Run the same way as input.cjs. The canvas is in desktop logical pixels.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');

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
  const copyCode = async () => {
    await click(765, 342);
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
  await click(893, 261); // Load
  await click(830, 292);
  assert.equal(await copyCode(), code);

  await load();
  await click(220, 26);
  await click(766, 312);
  await page.evaluate(value => {
    const data = new DataTransfer();
    data.setData('text/plain', value);
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', {
      bubbles: true, cancelable: true, clipboardData: data,
    }));
  }, code);
  await settle();
  await click(892, 312); // Import
  await click(830, 292);
  assert.equal(await copyCode(), code);
  await click(878, 20); // Done
  await click(702, 25); // Hide
  await click(923, 25); // Show
  for (const x of [295, 315, 545, 425, 280]) await click(x, 538);
  assert.deepEqual(await cues(), [], 'scrubbing must stay silent');
  await click(482, 571);
  await waitForCue('death_double');
  const hits = await page.evaluate(() => arenaAudioLog.events.filter(e => e.slot === 0));
  assert.deepEqual(hits.map(e => e.cue), ['impact_survive', 'impact_fall']);
  assert.ok(hits.every(e => e.channels === 2 && e.peak > 0 && Math.abs(e.volume - 0.675) < 0.001));
  assert.deepEqual(errors, []);
  console.log('Opaque-origin setup round trip, controls, silent seeking and two strikes passed.');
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
