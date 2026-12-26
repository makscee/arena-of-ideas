const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright');
const [, , file, shots] = process.argv;
if (shots) fs.mkdirSync(shots,{recursive:true});
// The shop draws each portrait and its numbers inside the panel recorded for its
// title. Test those panels as well as the actual graph bounds and hit targets.
function checkLayout(s, name, targets, amounts) {
  const context = s.viewport.join('×')+' '+name;
  const contains = ([l,t,r,b],[x,y,a,z])=>x>=l-1 && y>=t-1 && a<=r+1 && z<=b+1;
  const apart = ([l,t,r,b],[x,y,a,z])=>r<=x || b<=y || a<=l || z<=t;
  const screen = [0,0,...s.viewport];
  const controls = new Map(s.control_rects.map(([id,...r])=>[id,r]));
  const labels = new Map(s.text_rects.map(([text,...r])=>[text,r]));
  const areas = [];
  for (const [id,r] of controls) {
    assert.ok(contains(screen,r) && r[2]-r[0]>=40 && r[3]-r[1]>=40,context+' target '+id);
    for (const [other,rect] of areas) assert.ok(apart(rect,r),context+' overlap '+other+' / '+id);
    areas.push([id,r]);
  }
  for (const [hero,id] of targets) {
    const title = labels.get(hero);
    assert.ok(title && contains(controls.get(id),title.slice(4)),context+' portrait '+hero);
  }
  assert.equal(s.graphs.length,amounts.length,context);
  for (const [i,[id,count]] of amounts.entries()) {
    const g = s.graphs[i];
    assert.ok(contains(controls.get(id),g.bounds),context+' graph outside '+id);
    assert.equal(g.nodes,count,context);
    assert.equal(g.painted_edges,count-1,context);
    assert.ok(g.circle_d>=15,context+' tiny nodes');
    for (const [hero] of targets) {
      assert.ok(apart(labels.get(hero).slice(4),g.bounds),context+' graph covers '+hero);
    }
  }
  for (const [i,[text,...r]] of s.text_rects.entries()) {
    assert.ok(contains(screen,r) && contains(r.slice(4),r),context+' clipped '+text);
    for (const [other,...b] of s.text_rects.slice(i+1)) {
      assert.ok(apart(r,b),context+' overlap '+text+' / '+other);
    }
    for (const [key,x,y,radius] of s.node_circles) {
      const dx = Math.max(0,r[0]-x,x-r[2]), dy = Math.max(0,r[1]-y,y-r[3]);
      assert.ok(Math.hypot(dx,dy)>=radius-1,context+' '+text+' covers '+key);
    }
  }
  for (const [i,[key,x,y,r]] of s.node_circles.entries()) {
    for (const [other,a,b,d] of s.node_circles.slice(i+1)) {
      assert.ok(Math.hypot(x-a,y-b)>r+d,context+' nodes '+key+' / '+other);
    }
  }
}

async function route(browser,width,height) {
  const page = await browser.newPage({viewport:{width,height},hasTouch:true,isMobile:true});
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on('pageerror', e=>errors.push(e.message));
  const state = () => page.evaluate(()=>window.arenaReview);
  const press = async id => {
    const s = await state();
    const target = s.controls.find(([name])=>name===id);
    assert.ok(target,width+' missing '+id+' '+s.controls.map(c=>c[0]));
    await page.touchscreen.tap(...target.slice(1));
    await page.waitForFunction(n=>arenaReview.pointer_releases>n,s.pointer_releases);
    await page.waitForFunction(n=>arenaReview.app_frames>=n,(await state()).app_frames+3);
  };
  const shot = async name => {
    if (shots) await page.screenshot({path:path.join(shots,width+'-'+name+'.png')});
  };
  const inspect = async (name,id,keys,amount) => {
    const before = await state();
    await press(id);
    const card = await state();
    await shot(name+'-card');
    const footer = card.control_rects.find(([id])=>id==='card-rules')[2];
    for (const key of keys) {
      const row = card.control_rects.find(([id])=>id==='inspect-'+key);
      if (!row || row[4]>footer) errors.push(name+' clipped '+key);
    }
    const key = keys.at(-1);
    await press('inspect-'+key);
    const picked = await state();
    if (picked.card_key!==key || !picked.text_rects.some(([text])=>text===amount)) {
      errors.push(name+' cannot read '+amount);
    }
    await press('card-rules');
    await shot(name+'-rules');
    const rules = await state();
    assert.ok(rules.card_rules && rules.text_rects.some(([text])=>text.startsWith('When ')));
    await press('close-inspect');
    assert.deepEqual((await state()).state,before.state);
  };
  const capture = async name => {
    const s = await state();
    await shot(name);
    const shop = s.state.screen==='Shop';
    if (s.state.screen==='Fusion') {
      const [left,top,right,bottom] = s.editor.board;
      for (const {bounds:[x,y,r,b],circle_d,nodes,painted_edges} of s.graphs) {
        assert.ok(x>=left && y>=top && r<=right && b<=bottom && circle_d>=15,name);
        assert.equal(painted_edges,nodes-1,name);
      }
      for (const [id,x,y,r,b] of s.control_rects) {
        if (!id.startsWith('slot-') && !id.startsWith('node-')) {
          assert.ok(r<=left || x>=right || b<=top || y>=bottom,name+' '+id);
        }
      }
    } else if (s.state.screen==='Battle') {
      assert.ok(s.replay && s.controls.some(([id])=>id==='next'));
      assert.ok(s.graphs.some(g=>g.nodes===6 && g.painted_edges===5 && g.circle_d>=15));
    } else {
      assert.ok(shop || ['Ready','Next'].includes(s.state.screen));
      const targets = shop ? [['Protector','shop-unit-1'],['Digger','shop-unit-4']]
        : [['Morbid','shop-unit-2'],['Protector','shop-unit-1']];
      const graphs = shop ? [['shop-unit-1',4],['shop-unit-4',3]] : [['shop-graph-1',6]];
      try {
        checkLayout(s,name,targets,graphs);
        const missile = name==='shop' ? 2 : name==='stacked' ? 4 : 3;
        for (const label of ['Shield 3','Heal 1','Thorns 3','Expose 3','Missile '+missile]) {
          assert.ok(s.text_rects.some(([text])=>text===label),name+' missing '+label);
        }
      } catch (e) { errors.push(e.message); }
    }
    return s;
  };
  try {
    await page.goto(pathToFileURL(path.resolve(file)).href);
    await page.waitForFunction(()=>window.arenaReview?.app_frames>6);
    const support = ['wound','shield','thorn','heal'];
    const donor = ['hurt','expose','shot'];
    const team = [...support,'expose','shot'];
    await capture('shop');
    await inspect('support','shop-unit-1',support,'Heal 1');
    await inspect('donor','shop-unit-4',donor,'Missile 2');
    await press('buy');
    await capture('bought');
    await inspect('bought','shop-unit-4',donor,'Missile 3');
    await press('fuse');
    await capture('hurt');
    await press('wound');
    await capture('ally');
    await press('item-expose');
    await press('slot-shield-R');
    await capture('expose');
    await press('item-shot');
    await press('slot-expose-U');
    const complete = await capture('complete');
    assert.deepEqual(complete.graph.nodes.at(-1).parent,[9,'Up']);
    await press('confirm');
    const ready = await capture('team');
    assert.ok(ready.can_fight);
    await inspect('team','shop-graph-1',team,'Missile 3');
    await press('fight');
    await page.waitForFunction(()=>arenaReview.controls.some(([id])=>id==='next'),null,{timeout:45000});
    await capture('battle');
    await press('next');
    const next = await capture('next');
    assert.deepEqual(next.graph,ready.graph);
    await inspect('next','shop-unit-1',team,'Missile 3');
    await press('stack-next');
    const stacked = await capture('stacked');
    assert.deepEqual(stacked.replay,next.replay);
    await inspect('stacked','shop-graph-1',team,'Missile 4');
    assert.deepEqual(errors,[]);
    console.log(width+'×'+height,'guided Shop → Fusion → Team → Fight → Shop 02 OK');
  } finally {await page.context().close();}
}
(async()=>{
  const browser = await chromium.launch({args:process.platform==='darwin'
    ? ['--use-gl=angle','--use-angle=metal','--enable-gpu']
    : ['--use-gl=angle','--use-angle=swiftshader-webgl','--enable-unsafe-swiftshader']});
  try {await Promise.all([[568,320],[720,390]].map(size=>route(browser,...size)));}
  finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
