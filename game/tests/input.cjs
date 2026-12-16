// Run with Node and Playwright's Chromium after game/build-web.sh.
// Test the packaged canvas with browser key presses, before egui decoding.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');

const game = path.resolve(process.argv[2] || 'target/arena-web/index.html');
const opening = 'Join(\n  Orbit(9, 84),\n  Sparks(9),\n  Halo(38 + 8 * sin(3.0 * t))\n)';

async function exercise(browser, mac) {
  const page = await browser.newPage({
    viewport: { width: 960, height: 600 },
    userAgent: mac ? 'Mozilla/5.0 (Macintosh)' : 'Mozilla/5.0 (X11; Linux x86_64)',
  });
  const command = mac ? 'Meta' : 'Control';
  await page.route('https://localhost/game', route => route.fulfill({
    path: game,
    contentType: 'text/html',
    headers: { 'Content-Security-Policy': 'sandbox allow-scripts allow-popups allow-forms' },
  }));
  await page.goto('https://localhost/game');
  await page.locator('#loading').waitFor({ state: 'detached' });
  // Wait between gestures, never between the press and release of a chord.
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let count = 0;
    function frame() {
      if (++count === 6) resolve();
      else requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);
  }));
  const press = async key => {
    await page.keyboard.press(key);
    await settle();
  };
  const click = async (x, y) => {
    await page.mouse.click(x, y, { delay: 90 });
    await settle();
  };
  // Only inspect the canvas selection, without reading the OS clipboard.
  const selected = () => page.evaluate(() => {
    const data = new DataTransfer();
    document.activeElement.dispatchEvent(new ClipboardEvent('copy', {
      bubbles: true, cancelable: true, clipboardData: data,
    }));
    return data.getData('text/plain');
  });
  const expectText = async expected => {
    await press(command + '+a');
    assert.equal(await selected(), expected);
  };
  await settle();
  await click(898, 28);
  await click(597, 86);
  await expectText(opening);
  for (const steep of [true, false]) {
    await click(597, 86);
    await page.mouse.move(667, 86);
    await page.mouse.down();
    await settle();
    await page.mouse.move(737, steep ? 186 : 86, { steps: 10 });
    if (!steep) await page.mouse.move(737, 186, { steps: 10 });
    await page.mouse.up();
    await settle();
    assert.equal(await selected(), '94');
    await press('7');
    await expectText(opening.replace('84', '7'));
    await press(command + '+z');
    await expectText(opening.replace('84', '94'));
    await press(command + '+z');
    await expectText(opening);
    await press(command + '+Shift+z');
    await expectText(opening.replace('84', '94'));
    await press(command + '+z');
    await expectText(opening);
  }
  await page.keyboard.press(command + '+a');
  await press('7');
  await expectText('7');
  await press(command + '+z');
  await expectText(opening);

  // The host chooses which key invokes Chromium's clipboard actions.
  if (mac === (process.platform === 'darwin')) {
    await press(command + '+c');
    assert.equal(await selected(), opening);
    await press('7');
    await expectText('7');
    await press(command + '+v');
    await expectText(opening);
    await press(command + '+x');
    await expectText('');
    await press(command + '+v');
    await expectText(opening);
  }
  console.log(command, 'passed');
  await page.close();
}

(async () => {
  const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] });
  try {
    await exercise(browser, false);
    await exercise(browser, true);
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
