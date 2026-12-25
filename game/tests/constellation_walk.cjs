// Inputs go through the canvas. The read-only probe supplies hit centres and
// serializable state, never a shortcut to a later step.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright');
const fixture = require('../fixtures/constellation/shield-counter.json');
const [, , directory, shots] = process.argv;
const expected = {id: 17701, seed: 177, graphs: [fixture.build], beats: fixture.beats};
if (shots) fs.mkdirSync(shots, {recursive: true});

async function walk(browser, origin, phone) {
  const size = phone ? {width: 390, height: 720} : {width: 960, height: 600};
  const recordVideo = phone && shots ? {dir: shots, size} : undefined;
  const page = await browser.newPage({viewport: size, hasTouch: phone, isMobile: phone, recordVideo});
  const device = phone ? 'phone' : 'desktop';
  const errors = [];
  page.on('pageerror', e => errors.push(e.message.slice(0, 180)));
  page.on('console', m => { if (m.type() === 'error') console.error(m.text().slice(0, 250)); });
  const state = () => page.evaluate(() => window.arenaReview);
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let count = 5;
    const frame = () => --count ? requestAnimationFrame(frame) : resolve();
    requestAnimationFrame(frame);
  }));
  const ready = async screen => {
    await page.waitForFunction(s => window.arenaReview?.state.screen === s, screen, {timeout: 20000});
    await settle();
  };
  async function open(scene, screen) {
    await page.goto(origin + '/' + scene + '.html');
    await ready(screen);
  }
  async function at(id) {
    const {controls} = await state();
    const found = controls.find(([name]) => name === id);
    assert.ok(found, 'Missing ' + id + ' in ' + JSON.stringify(controls));
    return found.slice(1);
  }
  async function press(id) {
    const [x,y] = await at(id);
    if (phone) await page.touchscreen.tap(x,y);
    else await page.mouse.click(x,y,{delay:75});
    await settle();
  }
  async function shot(key) {
    if (shots) await page.screenshot({path: path.join(shots, device + '-' + key + '.png')});
  }
  const contains = async id => (await state()).controls.some(([name]) => name === id);
  try {
    await open('block','Battle');
    assert.equal((await state()).state.beat, 2);
    assert.equal((await state()).playing, false);
    assert.deepEqual((await state()).replay, expected);
    await press('reset');
    await ready('Shop');
    assert.equal((await state()).state.bought, false);
    await open('fusion','Fusion');
    assert.ok((await state()).state.bought);
    await press('cancel');
    assert.ok(await contains('fuse'));
    await open('shop','Shop');
    await page.evaluate(() => localStorage.setItem('ordinary-save-probe', 'unchanged'));
    assert.equal(await contains('fuse'), false);
    assert.equal((await state()).graph.nodes[2].amount, 1);
    await shot('shop');
    await press('buy');
    assert.equal((await state()).graph.nodes[2].amount, 2);
    await press('fuse');
    await ready('Fusion');
    assert.equal((await state()).graph.nodes[0].key,'strike');
    await press('wound');
    await press('strike');
    await press('wound');
    await press('item-shot');
    await press('slot-expose');
    assert.deepEqual((await state()).state.placed, [1,2,3]);
    assert.equal(await contains('confirm'), false);
    await press('clear');
    assert.deepEqual((await state()).state.placed, []);
    await press('undo');
    await shot('fusion');
    if (phone) {
      await press('item-expose');
      await press('slot-expose');
    } else {
      const [x,y] = await at('item-expose');
      const [u,v] = await at('slot-expose');
      await page.mouse.move(x,y);
      await page.mouse.down();
      await page.mouse.move(u,v,{steps:14});
      await settle();
      await page.mouse.up();
      await settle();
    }
    assert.equal(await contains('confirm'), false);
    await press('item-shot');
    await press('slot-shot');
    await press('return-shot');
    assert.equal(await contains('confirm'), false);
    await press('item-shot');
    await press('slot-shot');
    await shot('placed');
    await press('confirm');
    assert.deepEqual((await state()).graph,fixture.build);
    await press('fight');
    await press('pause');
    assert.equal((await state()).playing, false);
    assert.equal((await state()).state.beat,0);
    await shot('wound');
    await press('step');
    await shot('grant');
    await press('step');
    await press('inspect-shield');
    const block=await state();
    assert.equal(block.focus,11);
    assert.deepEqual(block.replay,expected);
    assert.equal(block.state.beat,2);
    const beat=block.replay.beats[2];
    assert.deepEqual(beat.statuses.map(s=>[s.root,s.charges,s.bearer,s.remaining]),
      [[1,1,2,[3,4,5]],[2,1,2,[]],[4,1,3,[]]]);
    assert.deepEqual(beat.waves[1].map(e=>[e.node,e.hp_delta]),[[3,1],[4,0]]);
    await shot('block');
    assert.deepEqual(beat.waves[0][0].consumed, [{status:11,charges:1,absorbed:1}]);
    await press('inspect-thorn');
    assert.equal((await state()).focus,12);
    await press('step');
    const result=await state();
    assert.equal(result.state.beat,3);
    assert.deepEqual(result.replay.beats[3].hp,[[1,1],[2,3],[3,2]]);
    assert.equal(result.replay.beats[3].waves[0][0].hp_delta,-4);
    assert.deepEqual(result.replay.beats[3].waves[0][0].consumed, [{status:13,charges:1,absorbed:0}]);
    await shot('impact');
    await press('replay');
    assert.equal((await state()).state.beat,0);
    await page.waitForFunction(()=>window.arenaReview.state.beat===3,null,{timeout:30000});
    assert.deepEqual((await state()).replay,result.replay);
    await press('next');
    await ready('Next');
    await page.reload();
    await ready('Next');
    assert.deepEqual((await state()).graph,fixture.build);
    await shot('reload');
    await press('stack-next');
    assert.equal((await state()).graph.nodes[5].amount,3);
    assert.deepEqual((await state()).replay,result.replay);
    await press('replay');
    await press('impact');
    assert.equal((await state()).state.beat,3);
    assert.deepEqual((await state()).replay,result.replay);
    assert.equal(await page.evaluate(()=>localStorage.getItem('ordinary-save-probe')),'unchanged');
    await press('reset');
    await ready('Shop');
    assert.equal((await state()).replay,null);
    assert.deepEqual(errors,[]);
    console.log(device, 'seed 177: shop -> triple -> fusion -> block -> 4 damage -> replay -> shop -> reload -> same replay -> reset OK');
  } catch (e) {
    await shot('failure');
    console.error(device, errors, (await state())?.state);
    throw e;
  } finally {
    await page.close();
    if (recordVideo) await page.video().saveAs(path.join(shots,'phone.webm'));
  }
}

async function main() {
  const server = http.createServer((req,res)=>{
    if (!/^\/(shop|fusion|block)\.html$/.test(req.url)) return res.writeHead(204).end();
    res.writeHead(200,{'Content-Type':'text/html; charset=utf-8'});
    fs.createReadStream(path.join(directory,req.url)).pipe(res);
  });
  const browser = await chromium.launch({args:['--use-gl=angle','--use-angle=swiftshader-webgl','--enable-unsafe-swiftshader']});
  try {
    await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
    const origin='http://127.0.0.1:'+server.address().port;
    for(const phone of [false,true]) await walk(browser,origin,phone);
  } finally { server.close(); await browser.close(); }
}
main().catch(e=>{ console.error(e); process.exitCode=1; });
