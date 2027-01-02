import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {once} from 'node:events';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';

const path=process.argv[2]||'alchemy/out/host';
const server=path.startsWith('https://')?null:serve(path,0);
if(server) await once(server,'listening');
const url=server?'http://127.0.0.1:'+server.address().port+'/':path;
const fixtures=JSON.parse(readFileSync('crates/arena_alchemy/puzzles/catalog.json'));
const checks=JSON.parse(readFileSync('crates/arena_alchemy/puzzles/checks.json'));
const browser=await launch();
const errors=[];
async function run(mobile) {
  const page=await browser.newPage({viewport:mobile?{width:844,height:390}:{width:1280,height:720},hasTouch:mobile,isMobile:mobile});
  page.setDefaultTimeout(9000);
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message.slice(0,200))});
  const press=sel=>mobile?page.tap(sel):page.click(sel);
  const act=name=>press('[data-do="'+name+'"]');
  const shot=async label=>{
    if(process.env.PUZZLE_FRAMES)await page.screenshot({path:process.env.PUZZLE_FRAMES+'/'+(mobile?'phone':'desktop')+'-'+label+'.png'});
  };
  const load=async hash=>{
    await page.goto(url+hash,{timeout:90000});
    await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:90000});
  };
  await load('#shop');
  const saved=()=>page.evaluate(()=>game.saved);
  await page.keyboard.press('r');
  await page.waitForFunction(()=>game.state()?.gold===4);
  const before=await saved();
  await press('#menu-button');
  await press('#puzzle-menu');
  const count=async n=>assert.match(await page.locator('#puzzles header').innerText(),new RegExp(n+' remaining'));
  await count(fixtures.length);
  assert.equal(await page.locator('.entries button').count(),fixtures.length);
  await shot('list');
  await act('open-0');
  await shot('first');
  assert.match(await page.locator('.foes').innerText(),/10\s*HP/);
  const result=async win=>{
    await act('fight');
    await act('end');
    assert.match(await page.locator('.events').innerText(),win?/Victory/:/Defeat/);
  };
  await act('buy-0');await act('buy-1');await result(false);
  await act('list');await count(fixtures.length);
  await act('open-0');
  await act('buy-0');await act('buy-1');
  if(mobile){
    await act('unit-0');await act('unit-1');
  }else{
    await page.dragAndDrop('[data-do="unit-0"]','[data-do="unit-1"]');
  }
  await shot('ordered');
  await act('fight');
  await act('pause');
  for(let i=0;i<6;i++)await act('step');
  assert.match(await page.locator('.events').innerText(),/4 \+ 4 = 8/);
  await shot('shot');
  await act('end');
  assert.match(await page.locator('.events').innerText(),/Victory/);
  await act('list');await count(fixtures.length-1);
  await act('exit');
  assert.equal(await saved(),before);
  await page.waitForFunction(()=>game.state()?.gold===4);
  assert(!await page.evaluate(()=>game.state().units.some(u=>u.home.startsWith('Foe'))));
  await page.reload({timeout:90000});
  await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:90000});
  await press('#menu-button');await press('#puzzle-menu');await count(fixtures.length-1);
  if (!mobile) {
    for(let i=1;i<fixtures.length;i++){
      await act('open-'+i);
      const {id}=fixtures[i];
      if(checks[id]){
        for(const n of checks[id].order)await act('buy-'+n);
      }else if(id==='stack')await act('buy-0');
      else await act('pick-1');
      if(id==='siphon_fork')await shot('fork');
      await result(true);
      await act('list');
    }
    await count(0);
  } else {
    await act('open-'+fixtures.findIndex(p=>p.id==='siphon_fork'));
    await act('buy-1');await act('buy-0');await shot('fork');
    await page.setViewportSize({width:390,height:844});await shot('portrait');
    await act('list');await shot('portrait-list');
  }
  await page.close();
  console.log(mobile?'Touch, progress and isolation passed':'All catalog entries won. Wrong order lost. Save isolation and progress passed.');
}
try{
  await run(false);
  await run(true);
  const page=await browser.newPage();
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(url+'#puzzles',{timeout:90000});
  await page.waitForSelector('#puzzles .entries',{timeout:90000});
  await page.close();
  assert.deepEqual(errors,[]);
}finally{
  await browser.close();
  server?.close();
}
