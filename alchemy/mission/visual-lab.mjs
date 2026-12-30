import assert from 'node:assert/strict';
import fs from 'node:fs';

// Exercise the real GPU preview at the walk's 844 × 390 touch viewport.
export async function visualLab(guest, counts) {
  const context = guest.context();
  const storage = () => context.storageState({indexedDB:true});
  const before = await storage();
  const roster = () => fs.readFileSync('target/guest-test/content.json','utf8');
  const originals = roster(), totals = counts.report();
  const requests = [];
  const record = r => { if (r.url().startsWith('http')) requests.push([r.method(), r.url()]); };
  context.on('request', record);
  const popup = context.waitForEvent('page');
  await guest.getByText('Visual Lab').tap();
  const lab = await popup;
  try {
    await lab.waitForSelector('#copy:enabled',{timeout:90000});
    assert.equal(await lab.evaluate(() => window.opener),null);
    assert.equal(await lab.locator('#units option').count(),102); // Units + 101 originals
    // Keep the machine clipboard untouched. Exercise success and denied access.
    await lab.evaluate(() => {
      Object.defineProperty(navigator,'clipboard',{value:{writeText:async text => {
        if (window.deny) throw Error('denied');
        window.copied = text;
      }}});
    });
    const copy = async () => {
      await lab.locator('#copy').tap();
      return lab.evaluate(() => window.copied);
    };
    const edit = async text => {
      await lab.locator('#edit').tap();
      await lab.locator('#source').fill(text);
      await lab.getByText('Apply').tap();
      await lab.waitForFunction(() => document.getElementById('status').textContent !== 'Copied');
    };
    const portrait = () => lab.screenshot({clip:{x:50,y:165,width:80,height:80}});
    const rose = await copy();
    assert.match(rose,/Index \* 0\.1 \* sin\(Time\)/);
    // winit must leave the native clipboard action enabled on the canvas.
    for (const key of ['c','x','v']) {
      assert(await lab.locator('#arena').evaluate((canvas, key) =>
        canvas.dispatchEvent(new KeyboardEvent('keydown',{key,code:'Key'+key.toUpperCase(),
          ctrlKey:true,bubbles:true,cancelable:true})),key));
    }
    await lab.locator('#edit').tap();
    await lab.locator('#source').evaluate(el => {
      const clipboardData = new DataTransfer();
      clipboardData.setData('text/plain','Circle');
      el.dispatchEvent(new ClipboardEvent('paste',{bubbles:true,clipboardData}));
    });
    await lab.getByText('Cancel').tap();
    assert.equal(await copy(),rose,'cancelled paste escaped the text dialog');
    await lab.touchscreen.tap(29,360); // Pause, so identical frames mean identical drawings.
    await lab.waitForTimeout(500);
    const original = await portrait();
    const disk = 'Color(Disk(0.7), UnitColor)';
    await edit(disk);
    assert.equal(await copy(),disk);
    await lab.waitForTimeout(800);
    const changed = await portrait();
    assert(!original.equals(changed),'edited portrait did not change');
    await edit(disk.slice(0,-1));
    assert.equal(await copy(),disk.slice(0,-1));
    assert(changed.equals(await portrait()),'incomplete expression replaced the preview');
    await lab.touchscreen.tap(665,111); // Undo
    await lab.waitForFunction(() => document.getElementById('status').textContent !== 'Copied');
    assert.equal(await copy(),disk);
    await lab.touchscreen.tap(567,111); // Reset
    await lab.waitForFunction(() => document.getElementById('status').textContent !== 'Copied');
    assert.equal(await copy(),rose);
    await lab.waitForTimeout(800);
    assert(original.equals(await portrait()),'reset did not restore Rose');
    await lab.locator('#units').selectOption('Bolla');
    await lab.waitForFunction(() => document.getElementById('status').textContent !== 'Copied');
    const bolla = await copy();
    assert.notEqual(bolla,rose);
    await lab.evaluate(() => { window.deny = true; });
    await lab.locator('#copy').tap();
    await lab.waitForSelector('dialog[open]');
    assert.equal(await lab.locator('#source').evaluate(t => t.value.slice(t.selectionStart,t.selectionEnd)),bolla);
  } finally {
    context.off('request',record);
    await lab.close();
  }
  assert.deepEqual(requests,[['GET',new URL('/visual-lab',guest.url()).href]]);
  assert.equal(roster(),originals);
  assert.deepEqual(await storage(),before);
  assert.deepEqual(counts.report(),totals);
  console.log('Visual Lab OK: preview, unfinished edit, undo, reset, copy, no writes or counts');
}
