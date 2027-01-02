// Exercise the actual canvas. Pass a staged directory or the single-file build.
import assert from 'node:assert/strict';
import {readFileSync,statSync,mkdirSync} from 'node:fs';
import {once} from 'node:events';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';

const file=process.argv[2]||'alchemy/out/host',shots=process.env.PUZZLE_FRAMES;
const server=statSync(file).isDirectory()?serve(file,0):null;
if(server)await once(server,'listening');
const url=server?'http://127.0.0.1:'+server.address().port+'/':pathToFileURL(file).href;
const ids=JSON.parse(readFileSync('crates/arena_alchemy/puzzles/catalog.json')).map(p=>p.id);
const browser=await launch(), errors=[];
if(shots)mkdirSync(shots,{recursive:true});
const progress='arena-puzzle-v1-formation';

async function run(label,width,height){
 const mobile=label!=='desktop';
 const page=await browser.newPage({viewport:{width,height},hasTouch:mobile,isMobile:mobile,deviceScaleFactor:mobile?2:1});
 page.setDefaultTimeout(12000);
 page.on('pageerror',e=>{errors.push(e.message);console.error(e.message.slice(0,250))});
 page.on('console',m=>{if(m.type()==='error'||/panicked/.test(m.text())){errors.push(m.text().slice(0,400));console.error(errors.at(-1))}});
 const load=async hash=>{
  await page.goto("about:blank");
  await page.goto(url+hash,{timeout:90000});
  await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:90000,polling:80});
 };
 const get=()=>page.evaluate(()=>game.state());
 const shot=async name=>{
  if(shots)await page.screenshot({path:shots+'/'+label+'-'+name+'.png'});
 };
 const wait=async (condition,arg)=>{
  try{await page.waitForFunction(condition,arg)}catch(e){
   await shot('failure');
   const s=await get();
   console.error(label,String(condition),arg,s?.screen,s?.bad,s?.said,s?.units?.map(u=>[u.home,u.at]),s?.tau,s?.verdict);
   throw e;
  }
  const state=await get();
  assert.deepEqual(state.bad,[],label+' '+state.screen+' '+JSON.stringify(state.bad));
  return state;
 };
 const screen=name=>wait(name=>game.state()?.screen===name&&(name!=='title'||game.state().units.every(u=>!u.air))&&(name!=='tower'||game.state().t>1),name);
 const frame=async (n=4)=>wait(n=>game.frames>=n,await page.evaluate(n=>game.frames+n,n));
 const xy=async ([x,y])=>{
  const box=await page.locator('#stage').boundingBox();
  const [w,h]=(await get()).size;
  return [box.x+x*box.width/w,box.y+y*box.height/h];
 };
 const tap=async box=>{
  const p=await xy(box);
  await (mobile?page.touchscreen.tap(...p):page.mouse.click(...p));
 };
 const button=async key=>tap((await get()).controls[key]);
 const drag=async (a,b,cancel=false)=>{
  const [x,y]=await xy(a),[u,v]=await xy(b);
  if(!mobile){
   await page.mouse.move(x,y);await page.mouse.down();
   await page.mouse.move(u,v,{steps:10});
   if(cancel)await page.evaluate(()=>window.dispatchEvent(new Event('blur')));
   await page.mouse.up();
  }else{
   const cdp=await page.context().newCDPSession(page);
   const touch=(type,i)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:i==null?[]:[{x:x+(u-x)*i/10,y:y+(v-y)*i/10}]});
   await touch('touchStart',0);
   for(let i=1;i<=10;i++)await touch('touchMove',i);
   await touch(cancel?'touchCancel':'touchEnd');await cdp.detach();
  }
 };
 const unit=async home=>(await get()).units.find(u=>u.home===home);
 const gold=n=>wait(n=>game.state()?.gold===n,n);
 const saved=()=>page.evaluate(()=>game.saved);
 const credit=()=>page.evaluate(k=>localStorage.getItem(k),progress);
 const first=async()=>{
  const row=(await screen('list')).entries[0];
  assert.equal(row.id,ids[0]);
  await tap(row.bounds);
  await screen('puzzle');
  await frame(20);
 };
 const win=async()=>{
  await tap((await unit('Offer(1)')).at);await gold(3);
  await frame(20);
  await tap((await unit('Offer(0)')).at);await gold(0);
  await frame(24);
  assert.equal((await unit('Row(0)')).data.hp,4);
  await button('fight');await screen('film');
 };
 await load('');
 const title=await screen('title');await frame(50);
 await shot('title');
 const box=await page.locator('#stage').boundingBox();
 for(const [, ,w,h] of Object.values(title.controls))assert(Math.min(w*box.width/title.size[0],h*box.height/title.size[1])>=44);
 await button('play');
 await screen('tower');
 await page.keyboard.press('r');
 await wait(()=>game.state().gold===4&&game.state().units.every(u=>u.at[1]>300));
 const before=await saved();
 assert(before);
 assert(!(await get()).units.some(u=>u.home.startsWith('Foe')));
 await page.click('#menu-button');await page.click('#puzzle-menu');
 await screen('list');await button('title');await screen('title');
 await button('puzzles');
 const list=await screen('list');assert.equal(list.remaining,48);
 await shot('list');
 await tap(list.entries[1].bounds);await frame();assert.equal((await get()).screen,'list');
 if(!mobile)await page.mouse.wheel(0,240);
 else await drag(list.entries[0].bounds,[list.entries[0].bounds[0]-200,list.entries[0].bounds[1]]);
 await wait(()=>game.state()?.page===1);
 await button('previous');await wait(()=>game.state()?.page===0);
 const all=[];
 for(let i=0;i<list.pages;i++){
  const st=await wait(i=>game.state()?.page===i,i);
  all.push(...st.entries);
  if(i<list.pages-1)await button('next');
 }
 assert.deepEqual(all.map(r=>r.id),ids);
 assert.deepEqual(all.filter(r=>r.enabled).map(r=>r.id),[ids[0]]);
 for(let i=list.pages-2;i>=0;i--){await button('previous');await wait(i=>game.state()?.page===i,i)}
 await first();await shot('shop');
 await tap((await unit('Offer(0)')).at);await gold(3);
 await button('reset');await gold(6);await frame(20);
 const foe=await unit('Foe(0)'),offer=await unit('Offer(0)'),ally=(await get()).allies;
 assert.equal(foe.data.hp,10);assert.equal(foe.tiles.length,0);
 await tap(foe.at);await wait(()=>game.state()?.said.some(w=>w==='Enemy 1'));
 await shot('enemy');
 await drag(foe.at,ally);await drag(offer.at,foe.at);await frame(30);
 await drag(offer.at,ally,true);await frame(25);
 await page.keyboard.press('r');await page.keyboard.press('Space');await frame();
 assert.equal((await get()).gold,6);
 assert.equal((await get()).fighting,false);
 await tap(offer.tiles.find(t=>t.key!=='t').at);
 await wait(()=>game.state()?.said.some(w=>/Magic Missile/i.test(w)));
 await frame(12);await shot('inspect');
 await drag(offer.at,ally);await gold(3);await frame(24);
 await tap((await unit('Offer(1)')).at);await gold(0);await frame(24);
 assert.equal((await unit('Row(0)')).data.hp,5);
 await shot('wrong');
 await drag((await unit('Row(1)')).at,[ally[0]+ally[2]*0.4,ally[1]]);
 await wait(()=>game.state().units.find(u=>u.home==='Row(0)').data.hp===4);
 await frame(25);
 await drag((await unit('Row(1)')).at,[ally[0]+ally[2]*0.4,ally[1]]);
 await wait(()=>game.state().units.find(u=>u.home==='Row(0)').data.hp===5);
 await frame(25);
 await button('fight');await screen('film');
 await button('skip');
 await wait(()=>game.state()?.verdict==='Loss');
 await shot('loss');assert.equal(await credit(),null);
 await button('onward');await screen('puzzle');await gold(6);
 await win();
 await button('pause');await wait(()=>game.state()?.paused);
 const paused=(await get()).tau;await frame(15);assert.equal((await get()).tau,paused);
 await button('list');await screen('list');assert.equal(await credit(),null);
 await first();await win();await shot('film');
 const trace=await page.evaluate(()=>game.trace);
 assert(trace.events.some(e=>e.ability==='shot'&&e.a===8));
 await wait(()=>game.state()?.hits?.some(([hold,impact,damage])=>damage===8&&game.state().tau>=hold&&game.state().tau<impact+.35));
 await shot('death-shot');
 await wait(()=>game.state()?.verdict==='Win');
 await shot('win');
 if(!mobile){
  await button('graph');
  await wait(()=>game.state().pin!=null);
  await page.waitForFunction(t=>game.state().tau>t,(await get()).tau+2.2);
  assert.equal((await get()).screen,'film');
  await button('whole');
 }
 const back=await screen('list');assert.equal(back.remaining,47);assert(back.entries[0].checked);
 assert.equal(await credit(),'1');
 await shot('checked');
 await first();await win();await button('skip');
 await wait(()=>game.state()?.verdict==='Win');
 assert.equal((await screen('list')).remaining,47);
 await button('title');await screen('title');await button('play');await screen('tower');
 await gold(4);assert.equal(await saved(),before);
 await page.reload({timeout:90000});await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:90000});await screen('title');await button('puzzles');
 assert.equal((await screen('list')).remaining,47);
 if(!mobile) {
  // A pre-existing check counts even when that entry is locked.
  await page.evaluate(()=>localStorage.setItem('arena-puzzle-v1-target','1'));
  await load('#puzzles');
  const restored=await screen('list');
  assert.equal(restored.remaining,46);assert(restored.entries[1].checked);
  const old=await page.evaluate(()=>JSON.parse(gameSetup()).save);
  assert.equal(old,before);
  for(const hash of ['#puzzles&seed=2','#puzzles&save='+encodeURIComponent(old),'#puzzles&hold']){
   await load(hash);
   const state=await page.evaluate(()=>{game.state();game.step?.(3);return game.state()});
   if(hash.includes('hold'))assert.equal(state.remaining,48);
   else assert.equal((await screen('list')).remaining,48);
  }
  await page.addInitScript(()=>Object.defineProperty(window,'localStorage',{get(){throw new Error('blocked')}}));
  await load('#puzzles');
  assert.equal((await screen('list')).remaining,48);
  await first();await win();await button('skip');
  assert.equal((await screen('list')).remaining,47);
 }
 await page.close();
 console.log(label,'passed');
}
try{
 await run('desktop',1280,720);
 await run('landscape',844,390);
 await run('portrait',390,844);
 assert.deepEqual(errors,[]);
}finally{await browser.close();server?.close()}
