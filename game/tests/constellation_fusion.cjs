// Run against the three standalone pages produced by scripts/arena-review.
// Pointer coordinates and assertions come from the read-only UI probe.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright');
const [, , directory, shots] = process.argv;
if (shots) fs.mkdirSync(shots, {recursive: true});

async function exercise(browser, width, height) {
  const landscape = width > height && height < 500;
  const phone = width < 700 || landscape;
  const page = await browser.newPage({viewport: {width,height}, hasTouch:phone, isMobile:phone});
  const cdp = await page.context().newCDPSession(page);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const state = () => page.evaluate(() => window.arenaReview);
  const wait = (fn,arg) => page.waitForFunction(fn,arg,{timeout:10000});
  const frames = async (count=2) => wait(n => arenaReview.app_frames >= n, (await state()).app_frames + count);
  const open = async name => {
    await page.goto(pathToFileURL(path.resolve(directory,name+'.html')).href);
    await wait(n => window.arenaReview?.fusion?.case === n && arenaReview.app_frames > 3, name);
    assert.deepEqual((await state()).viewport, [width,height]);
  };
  const at = async id => {
    const row = (await state()).controls.find(([key]) => key === id);
    assert.ok(row, width+' missing '+id);
    return row.slice(1);
  };
  const press = async id => {
    const point = await at(id);
    const before = (await state()).pointer_releases;
    if (phone) await page.touchscreen.tap(...point);
    else {
      await page.mouse.move(...point);
      await frames(1);
      await page.mouse.down();
      await frames(1);
      await page.mouse.up();
    }
    await wait(n => arenaReview.pointer_releases > n,before);
    await frames();
  };
  const shot = async name => {
    if (shots) await page.screenshot({path:path.join(shots,width+'-'+name+'.png')});
  };
  const check = async () => {
    const s = await state();
    for (const [label,x,y,r,b] of s.text_rects) {
      assert.ok(x>=-1.5 && y>=-1.5 && r<=width+1.5 && b<=height+1.5, width+' clipped '+label);
    }
    assert.deepEqual(errors,[]);
    return s;
  };
  // Screen bounds alone miss labels painted under a parent tab or over the shelf.
  const checkBoard = async (...labels) => {
    const s = await check();
    const [left,top,right,bottom] = s.editor.board;
    for (const label of labels) {
      const row = s.text_rects.find(([key])=>key===label);
      assert.ok(row,width+' missing '+label);
      const [,x,y,r,b] = row;
      assert.ok(x>=left && y>=top && r<=right && b<=bottom,
        width+' '+label+' outside board '+s.editor.board+' at '+[x,y,r,b]);
    }
    for (const [id,x,y,r,b] of s.control_rects) {
      if (id.startsWith('node-')) {
        assert.ok(x>=left && y>=top && r<=right && b<=bottom,width+' outside board '+id);
      } else if (!id.startsWith('slot-')) {
        assert.ok(r<=left || x>=right || b<=top || y>=bottom,width+' covers board '+id);
      }
    }
  };
  const drag = async (from,to,cancel=false) => {
    const start = await at(from), end = await at(to);
    const touch = (type,p) => cdp.send('Input.dispatchTouchEvent',{
      type:'touch'+type, touchPoints:p ? [{x:p[0],y:p[1],id:1}] : [],
    });
    const before = await state();
    if (phone) {
      await touch('Start',start);
      for (let i=1;i<=8;i++) await touch('Move',start.map((v,j)=>v+(end[j]-v)*i/8));
    } else {
      await page.mouse.move(...start);
      await page.mouse.down();
      await page.mouse.move(...end,{steps:8});
    }
    await frames();
    const over = await check();
    assert.equal(over.editor.target,to,width+' snap to '+to);
    assert.deepEqual(over.fusion.graph,before.fusion.graph);
    assert.equal(over.node_circles.filter(([key])=>key===from.slice(5)).length,1);
    await shot(to);
    if (phone) await touch(cancel?'Cancel':'End');
    else {
      if (cancel) await page.keyboard.press('Escape');
      await page.mouse.up();
    }
    await wait(()=>!arenaReview.editor.drag);
    await frames();
    const after = await state();
    if (cancel || over.editor.invalid) {
      assert.deepEqual(after.fusion,before.fusion);
      assert.equal(after.undo,before.undo);
    } else {
      assert.deepEqual(after.fusion.graph,over.editor.graph);
      assert.equal(after.undo,before.undo+1);
    }
    return over;
  };
  const confirm = async () => {
    const before = await state();
    await press('confirm');
    const result = await check();
    assert.equal(result.fusion.outcome,'confirmed');
    assert.deepEqual(result.fusion.graph,before.fusion.graph);
    return result.fusion;
  };
  try {
    await open('rescue');
    const start = await check();
    assert.equal(start.fusion.hero,'Physician');
    assert.ok(start.editor.impossible);
    assert.ok(!start.controls.some(([key])=>key==='confirm'));
    await shot('dead-end');
    await checkBoard('Heal 1','self','WHEN','this unit loses','HP and survives');
    if (landscape) {
      for (const [w,h] of [[height,width],[width,height]]) {
        await page.setViewportSize({width:w,height:h});
        await wait(([w,h])=>arenaReview.viewport[0]===w && arenaReview.viewport[1]===h,[w,h]);
        await frames();
        assert.deepEqual((await state()).fusion,start.fusion);
      }
      await checkBoard('Heal 1','self','WHEN','this unit loses','HP and survives');
      await shot('rotated');
    }
    await press('clear');
    assert.ok((await state()).editor.impossible);
    const bad = await drag('item-revive','slot-hurt-R');
    assert.equal(bad.editor.invalid,'Wrong recipient');
    assert.ok(bad.text_rects.some(([line])=>line==='WHEN'));
    await press('cancel');
    assert.equal((await state()).fusion.outcome,'cancelled');
    await press('continue');
    assert.deepEqual((await state()).fusion,start.fusion);
    await press('death');
    await checkBoard('Revive 3','WHEN');
    await shot('death');
    await press('item-heal');
    await check();
    await shot('killer');
    await press('slot-death-R');
    const first = await confirm();
    assert.deepEqual(first.beats,[1,7,22]);
    await shot('victim');
    await press('continue');
    const next = await state();
    assert.deepEqual(next.fusion.graph,first.graph);
    await press('item-summon');
    await shot('rescuer');
    assert.ok((await check()).text_rects.some(([line])=>line==='Revive 3'));
    await press('slot-revive-L');
    await checkBoard('Heal 1','Revive 3','WHEN');
    await shot('second');
    await press('read-build');
    // The graph also says "rescuer". Check the explanation through its final line.
    const rules = (await check()).text_rects.map(([line])=>line).join(' ');
    for (const line of ['Heal 1 to killer','Revive on return ← Treant 3 to rescuer','Death: When this unit dies.']) {
      assert.ok(rules.includes(line),width+' missing rule '+line);
    }
    const rows = (await state()).text_rects;
    const left = prefix => rows.find(([text]) => text.startsWith(prefix))[1];
    assert.equal(left('Revive on return'), left('together:'), 'Treant must not nest under Heal');
    assert.ok(left('→ Heal') > left('together:'));
    await shot('rules');
    await press('close-read');
    const second = await confirm();
    assert.deepEqual(second.beats,[1,7,22,24]);
    assert.equal(second.floor,5);
    assert.deepEqual(second.graph.nodes.at(-1).parent,[first.graph.nodes[1].id,'Left']);
    assert.equal(second.graph.nodes.at(-1).amount,3);
    await shot('two-fusions');

    await open('twins');
    await press('item-expose');
    await press('slot-shot-U');
    const passer = (await state()).fusion.graph;
    await press('Digger');
    await press('item-shot');
    await press('slot-expose-U');
    const digger = (await state()).fusion.graph;
    assert.notEqual(passer.owner,digger.owner);
    await press('Passer');
    assert.deepEqual((await state()).fusion.graph,passer);
    await press('undo');
    assert.deepEqual((await state()).fusion.graph,digger);
    await checkBoard('Missile 3','Expose 1','WHEN');
    await shot('same-trigger');
    await confirm();

    await open('links');
    for (const [slot,parent,beats] of [['slot-expose-U',[9,'Up'],6],['slot-thorn-R',[11,'Right'],8]]) {
      await press('wound');
      if (beats===6) {
        await press('node-thorn');
        assert.ok(!(await state()).controls.some(([key])=>key==='slot-thorn-R'));
        await shot('picked-thorns');
        await press('hurt');
        await press('wound');
      }
      await press('item-expose');
      await shot('expose-source');
      await press('slot-shield-R');
      await drag('item-shot',slot,true);
      const snap = await drag('item-shot',slot);
      assert.deepEqual(snap.editor.graph.nodes.at(-1).parent,parent);
      await press('undo');
      await press('item-shot');
      await shot('shared-cell');
      await press(slot);
      assert.deepEqual((await state()).fusion.graph,snap.editor.graph);
      await press('hurt');
      await press('wound');
      assert.deepEqual((await state()).fusion.graph,snap.editor.graph);
      await checkBoard('Expose 3','Thorns 3','Missile 3','Heal 1','WHEN');
      await shot('link-'+beats);
      if (beats===8) {
        await press('node-expose');
        await shot('expose-blocked');
        const blocked = await check();
        assert.ok(!blocked.controls.some(([key])=>key==='slot-expose-D'));
        for (const name of ['Expose 3','Thorns 3','Missile 3','Heal 1']) {
          assert.ok(blocked.text_rects.some(([line])=>line===name),width+' missing '+name);
        }
      }
      assert.deepEqual((await confirm()).beats,[beats]);
      await shot('result-'+beats);
      await press('continue');
    }
    assert.deepEqual(errors,[]);
    console.log(width+'×'+height,phone?'touch':'mouse','seed 372, same trigger, both seed 177 links OK');
  } catch(e) {
    await shot('failure');
    const s = await state();
    console.error(width, errors, s?.fusion, s?.editor?.target,s?.controls?.map(c=>c[0]));
    throw e;
  } finally { await page.context().close(); }
}

(async()=>{
  const browser = await chromium.launch({args: process.platform==='darwin'
    ? ['--use-gl=angle','--use-angle=metal','--enable-gpu']
    : ['--use-gl=angle','--use-angle=swiftshader-webgl','--enable-unsafe-swiftshader']});
  try {
    const landscape = [[568,320],[720,390]];
    const sizes = process.argv.includes('--landscape') ? landscape
      : [[320,568],[375,667],[390,720],[960,600],...landscape];
    const results = await Promise.allSettled(sizes.map(size=>exercise(browser,...size)));
    for (const r of results) if (r.status==='rejected') { console.error(r.reason); process.exitCode=1; }
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1;});
