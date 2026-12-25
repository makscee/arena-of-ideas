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
  for(const seed of ['-1','','1.5','4294967296','1e2','-0']){
    await page.fill('#seed',seed);
    await page.locator('#seed').blur();
    assert.match(await read('about'),/whole seed/);
    assert.ok(await page.locator('#fight').isHidden());
  }
  await press('#reset');
  await press('#swap');
  await press('#combo');
  await press('#body');
  assert.match(await read('about'),/Wizard.*Ally Hurt.*Expose 3.*Missile 1/);
  await press('#step');
  assert.match(await read('turn'),/Turn 1 · Strike$/);
  await press('#step');await press('#step');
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
    const names=await page.locator('#cards button').evaluateAll(bs=>bs.map(b=>b.dataset.hero));
    all.push(...names);
    for(const h of names) {
      const tag=await page.locator('article').filter({has:page.locator('[data-hero="'+h+'"]')}).locator('small').first().innerText();
      if(h==='Digger'||h==='Detective')assert.match(tag,/effect/);
      if(h==='Mesmerist'||h==='Trickster'){
        const card=await page.locator('article').filter({has:page.locator('[data-hero="'+h+'"]')}).innerText();
        assert.match(card,h==='Mesmerist'?/2× power/:/up to 1 slot/);
      }
      assert.equal(tag==='Role kept',['Caster','Deceptor','Virus'].includes(h),h);
    }
    for(const h of width===960?names:names.filter((h,i)=>!i||h==='Bat'||h==='Gnat')){
      await press('[data-hero="'+h+'"]');
      if(h==='Mesmerist')assert.match(await read('read'),/2× .*power/);
      if(h==='Trickster')assert.match(await read('read'),/up to 1 (slot|in total)/);
      if(h==='Bat'||h==='Gnat'){
        assert.match(await read('about'),/Feast up to 2 HP/);
        const amount=h==='Bat'?2:1;
        const transfer=new RegExp(amount+String.raw` HP transferred · mark #\d+ spent \(max 2 HP\)`);
        while(await page.locator('#step').isEnabled()){
          await press('#step');
          if(transfer.test(await read('events')))break;
        }
        assert.match(await read('events'),transfer);
        if(h==='Gnat'){
          await page.locator('#events').evaluate(e=>e.scrollIntoView({block:'center'}));
          await shot('partial-feast');
        }
      }
      if(await page.locator('#end').isEnabled())await press('#end');
      assert.match(await read('score'),new RegExp(h+' · [1-9].*first payoff [1-9]'));
      if(h==='Bat'||h==='Gnat')assert.match(await read('score'),/Feast gave .* \+[1-9]\d* HP .*· [1-9]\d* HP removed/);
      await press('[data-tab="sheet"]');
    }
  }
  assert.equal(new Set(all).size,32);

  await press('[data-tab="results"]');
  await shot('results');
  for(const slot of ['front','back']){
    await press('[data-slot="'+slot+'"]');
    assert.equal(await page.locator('[data-slot="'+slot+'"]').getAttribute('aria-pressed'),'true');
    assert.equal(await page.locator('#numbers table').first().locator('tbody tr').count(),8);
    assert.match(await read('numbers'),/0 unfinished trials/);
    const pairs=page.locator('#numbers table').filter({hasText:'Partner'});
    assert.equal(await pairs.locator('tbody tr').count(),6);
    assert.match(await pairs.innerText(),/Hypnotist\s+Deceptor/);
    assert.match(await pairs.innerText(),/Balista\s+Protector/);
    const answers=page.locator('#numbers table').filter({hasText:'Shield host'});
    assert.equal(await answers.locator('tbody tr').count(),3);
    for(const result of await answers.locator('td:nth-child(3),td:nth-child(4)').allInnerTexts()){
      const [wins,losses,draws]=result.split('/').map(Number);
      assert.equal(wins+losses+draws,128);
      assert.ok(losses>wins);
    }
    assert.equal(await answers.locator('td:nth-child(5)').filter({hasText:'Bought then out'}).count(),3);
    assert.match(await read('numbers'),/208\s+179 \/ 46 \/ draw/);
    const mirrors=page.locator('#numbers table').filter({hasText:'Nurse copies'});
    assert.equal(await mirrors.locator('tbody tr').count(),4);
    assert.deepEqual(await mirrors.locator('tbody tr').last().locator('td').allInnerTexts(),
      ['3','3','5397','892','36478','179','37','draw']);
    const outliers=page.locator('#numbers table').filter({hasText:'Vs response'});
    assert.equal(await outliers.locator('tbody tr').count(),13);
    const nurse=outliers.locator('tbody tr').filter({hasText:'Guardian ×3 + Nurse'});
    assert.equal(await nurse.locator('td:nth-child(5)').innerText(),'93/19/16');
    for(const text of await outliers.locator('td:nth-child(6)').allInnerTexts()){
      const [,wins,total,pct]=text.match(/^(\d+) \/ (\d+)\s+([0-9.]+)%$/);
      assert.ok(+wins<=+total && +total>0);
      assert.equal(pct,(100*wins/total).toFixed(2));
    }
    assert.ok((await read('numbers')).includes('2,957,568 additional fights between fusions · 0 unfinished'));
    const bone=page.locator('#numbers table').filter({hasText:'By turn 2'});
    assert.equal(await bone.locator('tbody tr').count(),5);
    for(const row of await bone.locator('tbody tr').all()){
      const [,wins,first,early,five,host]=(await row.locator('td').allInnerTexts()).map(Number);
      assert.ok(first>=0 && first<=early && early>0 && early<=wins && wins<=128 && five>0 && five<=128 && host>=0 && host<=128);
    }
    const shards=page.locator('#numbers table').filter({hasText:'Vs named reply'});
    assert.equal(await shards.locator('tbody tr').count(),5);
    assert.match(await shards.innerText(),/Ritualist ×3 \+ Protector\s+63 → 22\s+128 → 124\s+128 → 112\s+28 → 20/);
    const offers=page.locator('#numbers table').filter({hasText:'Duel pick W/L/D'});
    assert.match(await offers.innerText(),/177–304\s+41\/33\/54\s+\d+\/\d+\/\d+\s+82\s+105\s+27\s+11/);
    const opening=page.locator('details').filter({hasText:'Opening duels'});
    await opening.locator('summary').click();
    const duels=opening.locator('tbody tr');
    assert.equal(await duels.count(),10);
    for(const row of await duels.all()){
      const [,wins,losses,draws]=(await row.locator('td').allInnerTexts()).map(Number);
      assert.equal(wins+losses+draws,10);
    }
    await opening.locator('summary').click();
    const access=page.locator('#numbers table').filter({hasText:'Focus buys'});
    assert.equal(await access.locator('tbody tr').count(),13);
    assert.ok(await access.evaluate(t=>t.rows[1].cells[0].offsetWidth+t.rows[1].cells[1].offsetWidth<=t.parentElement.clientWidth));
    for(const text of await access.locator('td:nth-child(even)').allInnerTexts()){
      const [,early,total]=text.match(/^(\d+) \/ (\d+)/);
      assert.ok(+early<=+total && +total<=128);
      const [,three,five,seven]=text.match(/Reached (\d+) · (\d+) · (\d+)/);
      assert.ok(+three===128 && +three>=+five && +five>=+seven);
      const [,lost]=text.match(/Bought then out · (\d+)/);
      assert.ok(+lost<=+total && +lost<=128-seven && total-lost<=+seven);
      if(+total)assert.match(text,/F[2-7] · seed \d+/);
    }
    if(slot==='back'){
      await access.evaluate(t=>t.scrollIntoView({block:'start'}));
      await shot('access');
      await bone.evaluate(t=>t.scrollIntoView({block:'start'}));
      await shot('bone');
    }
    const orders=page.locator('#numbers table').filter({hasText:'With Redirector'});
    assert.equal(await orders.locator('tbody tr').count(),2);
    assert.match(await orders.innerText(),/Ritualist · Sexton · Redirector/);
    assert.match(await orders.innerText(),/Ritualist · Redirector · Sexton/);
    assert.ok(await outliers.evaluate(t=>t.rows[1].cells[0].offsetWidth+100<=t.parentElement.clientWidth));
    if(slot==='back'){
      await outliers.evaluate(t=>t.scrollIntoView({block:'start'}));
      await shot('outliers');
    }
    assert.match(await outliers.innerText(),/Guardian ×3 \+ Detective\s+Back · Detective\s+Ally Hurt ↑ Shield 4 · Ally Hurt ← Expose 1/);
    assert.match(await outliers.innerText(),/Guardian ×3 \+ Nurse\s+Back · Nurse/);
    for(const result of await outliers.locator('td:nth-child(5)').allInnerTexts()){
      assert.equal(result.split('/').reduce((n,v)=>n+Number(v),0),128);
    }
  }
  for(const mode of ['hp','raw']){
    await press('[data-rank="'+mode+'"]');
    const peaks=await page.locator('[data-peak]').allInnerTexts();
    const ranks=peaks.map(text=>Number(text.match(/(\d+) raw · (\d+) HP/)[mode==='hp'?2:1]));
    assert.deepEqual(ranks,[...ranks].sort((a,b)=>b-a));
    await press('[data-peak]');
    await press('#end');
    const [,amount,hp,result]=peaks[0].match(/(\d+) raw · (\d+) HP · (win|loss|draw)/);
    assert.ok((await read('score')).endsWith(amount+' raw damage · '+hp+' HP removed'));
    assert.equal((await read('result')).toLowerCase(),result);
    if(mode==='hp')await press('[data-tab="results"]');
  }
  if(width===960){
    for(const h of all){
      await page.selectOption('#ally1','');
      await page.selectOption('#ally2','');
      await page.selectOption('#hero',h);
      await press('#end');
      assert.ok((await read('score')).includes(h));
    }
    for(let i=1;i<=9;i++){
      await page.selectOption('#example',{index:i});
      assert.ok(await page.locator('#fight').isVisible(),await read('about'));
      if(i===4){
        while(await page.locator('#step').isEnabled()&&!(await read('team')).includes('Carried'))await press('#step');
        assert.match(await read('team'),/→ Missile 4\s+Caster\s+#\d+ · Carried/);
      }
      if(i===6){
        assert.match(await read('foes'),/Virus \(foe\)/);
        assert.doesNotMatch(await read('team'),/\(foe\)/);
        // A Skeleton can carry a branch from its creator and separately catch Plague.
        const seek=async n=>page.locator('#progress').fill(String(n));
        await seek(2);
        assert.doesNotMatch(await read('foes'),/Treant 1 · Planter/);
        await seek(16);
        assert.match(await read('team'),/Skeleton 15/);
        assert.doesNotMatch(await read('team'),/Plague/);
        await seek(17);
        assert.match(await read('team'),/Plague 1\s+Virus \(foe\)/);
        await seek(20);
        const marks=await read('team');
        assert.equal((marks.match(/Plague 1\s+Virus \(foe\)/g)||[]).length,2);
        assert.equal((marks.match(/Starts next turn/g)||[]).length,1);
        await shot('skeleton');
      }
      await press('#end');
      console.log(i,await read('score'),await read('count'));
      if(i===6||i===7)assert.equal(await page.inputValue('#seed'),i===6?'234':'296');
      assert.match(await read('score'),/first payoff [1-9]/);
    }
    await page.selectOption('#example',{index:10});
    assert.equal(await page.inputValue('#seed'),'191');
    while(await page.locator('#step').isEnabled()){
      await press('#step');
      if((await read('events')).includes('Bat Strike → Hypnotist'))break;
    }
    assert.match(await page.locator('#team .focus').innerText(),/3\/1\s*Bat/);
    assert.match(await read('events'),/Hypnotist died · killed by Bat/);
    assert.equal((await read('events')).match(/0 HP transferred/g)?.length,3);
    await press('#end');
    assert.match(await read('score'),/first payoff — · 0 raw damage · 0 HP removed/);
    console.log(10,await read('score'),await read('count'));
  }
  if(width===960||width===320){
    await press('#reset');
    await page.selectOption('#hero','Virus');
    await page.selectOption('#position','Front');
    for(const [id,hero] of Object.entries({ally1:'Nurse',ally2:'Gnat',enemy1:'Virus',enemy2:'Nurse',enemy3:'Gnat'})){
      await page.selectOption('#'+id,hero);
    }
    await page.fill('#seed','9358');
    await page.locator('#seed').blur();
    await page.locator('#progress').fill('90');
    // Check both ends, then traverse every row against the native beat.
    for(const [side,first,last,sum] of [['team',2,3296,969782],['foes',1,3504,1015436]]){
      const list=page.locator('#'+side+' .marks');
      const choose=async row=>phone?row.tap():row.click();
      await choose(list.locator('button').first());
      assert.match(await read(side),new RegExp('#'+first+' · .* → '));
      if(phone)await list.evaluate(el=>el.scrollTop=el.scrollHeight);
      else await list.locator('button').first().press('End');
      await choose(list.locator('[data-mark="'+last+'"]'));
      assert.match(await read(side),new RegExp('#'+last+' · .* → '));
      const ids=await list.evaluate(el=>{
        const found=new Set();
        for(let top=0;top<el.scrollHeight;top+=el.clientHeight){
          el.scrollTop=top;
          el.dispatchEvent(new Event('scroll'));
          for(const row of el.querySelectorAll('button')){
            if(row.scrollHeight>row.clientHeight)throw Error('Clipped mark '+row.dataset.mark);
            found.add(Number(row.dataset.mark));
          }
        }
        return [...found];
      });
      assert.equal(ids.length,438);
      assert.equal(ids.reduce((n,id)=>n+id,0),sum);
      assert.ok(await list.locator('button').count()<10);
    }
    await page.locator('#team .marks').evaluate(el=>el.scrollIntoView({block:'center'}));
    await shot('dense');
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
