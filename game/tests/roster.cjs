// Exercise the standalone review page using the same inputs as a player.
const {chromium} = require('playwright');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {pathToFileURL} = require('node:url');
const [, , file, shots] = process.argv;
async function check(browser,width){
  const phone=width<700;
  const page=await browser.newPage({viewport:{width,height:phone?720:600},isMobile:phone,hasTouch:phone});
  const errors=[];
  page.on('pageerror', e=>errors.push(e.message.slice(0,200)));
  page.on('console', m=>{if(m.type()==='error')console.error(m.text().slice(0,250))});
  const press=async selector=>phone?page.tap(selector):page.click(selector);
  const read=id=>page.locator('#'+id).innerText();
  const shot=async name=>{
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    if(shots)await page.screenshot({path:shots+'/'+width+'-'+name+'.png'});
  };
  await page.goto(pathToFileURL(file).href);
  await page.waitForSelector('#duel:visible',{timeout:20000});
  assert.match(await read('about'),/Passer.*Hurt.*Missile 1/);
  await shot('opening');
  await press('#swap');
  await press('#combo');
  await press('#body');
  assert.match(await read('about'),/Wizard.*Ally Hurt.*Expose 3.*Missile 1/);
  await press('#step');await press('#step');await press('#step');
  await shot('combo');
  await press('#end');
  const end=await read('score');
  assert.match(end,/Wizard/);
  await press('#reset');
  await press('[data-tab="sheet"]');
  assert.equal(await page.locator('#cards article').count(),8);
  await shot('sheet');
  const all=[];
  for(let tier=1;tier<=4;tier++){
    await press('#sheet [data-tier="'+tier+'"]');
    all.push(...await page.locator('#cards button').evaluateAll(bs=>bs.map(b=>b.dataset.hero)));
  }
  assert.equal(new Set(all).size,32);
  await press('[data-hero="Gardener"]');
  await press('#end');
  assert.match(await read('score'),/Gardener · [1-9]/);
  await press('[data-tab="results"]');
  await shot('results');
  await press('[data-peak]');
  await press('#end');
  assert.match(await read('score'),/ability damage/);
  if(width===960){
    for(const h of all){
      await page.selectOption('#ally1','');
      await page.selectOption('#ally2','');
      await page.selectOption('#hero',h);
      await press('#end');
      assert.ok((await read('score')).includes(h));
    }
    for(let i=1;i<=5;i++){
      await page.selectOption('#example',{index:i});
      await press('#end');
      console.log(i,await read('score'));
    }
  }
  await press('#reset');
  assert.match(await read('about'),/Passer.*177/s);
  assert.deepEqual(errors,[]);
  console.log(width,end,'OK');
  await page.close();
}
(async()=>{
  if(shots)fs.mkdirSync(shots,{recursive:true});
  const browser=await chromium.launch();
  try{for(const width of [960,320,375,390])await check(browser,width);}
  finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
