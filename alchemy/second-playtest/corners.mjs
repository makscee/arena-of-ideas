// Run from the repository root with a pocket game or the directory staged for hosting.
// Set CORNER_FRAMES to save representative desktop and touch screenshots.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {once} from 'node:events';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';

const file=process.argv[2]||'alchemy/out/host',shots=process.env.CORNER_FRAMES;
const remote=file.startsWith('https://');
const server=!remote&&fs.statSync(file).isDirectory()?serve(file,0):null;
if(server)await once(server,'listening');
const url=remote?file:server?'http://127.0.0.1:'+server.address().port+'/':pathToFileURL(path.resolve(file)).href;
const browser=await launch();
const errors=[];
const ready=page=>page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:90000,polling:50});
// Exercise native input over the canvas itself. Programmatic scrollTo and
// dragging the scrollbar both work even if the renderer eats wheel events.
async function scrollHeroes(page,frame,shelf,mobile){
 const box=await shelf.locator('#arena').boundingBox();
 const x=Math.round(box.x+box.width*.45), y=Math.round(box.y+box.height*.7);
 const name=()=>frame.locator('aside h2').textContent();
 const first=await name();
 if(mobile){
  const session=await page.context().newCDPSession(page);
  const touch=(type,y)=>session.send('Input.dispatchTouchEvent',{type,touchPoints:y?[{x,y}]:[]});
  await touch('touchStart',y);
  for(let i=1;i<=8;i++)await touch('touchMove',y-i*24);
  await touch('touchEnd');
  await session.detach();
 }else{
  await page.mouse.move(x,y);
  await page.mouse.wheel(0,320);
 }
 await shelf.waitForFunction(()=>scrollY>100,null,{timeout:5000});
 assert.equal(await name(),first,'scrolling must not pick a hero');
 if(!mobile){
  await page.mouse.wheel(0,-320);
  await shelf.waitForFunction(()=>scrollY===0,null,{timeout:5000});
  await frame.waitForFunction(()=>document.querySelector('#cast').readyState>=2);
 }
}
// A clean browser only. The title must preserve a saved shop through inspection and reload.
async function title(mobile){
 const page=await browser.newPage({viewport:mobile?{width:844,height:390}:{width:1280,height:720},hasTouch:mobile,isMobile:mobile});
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto(url,{timeout:90000});
 await ready(page);
 const pins=page.locator('#corners > button:visible');
 const frame=await page.locator('#stage').boundingBox();
 const tap=async ([x,y])=>{
  const {size,bad}=await page.evaluate(()=>game.state());
  assert.deepEqual(bad,[]);
  const at=[frame.x+x*frame.width/size[0],frame.y+y*frame.height/size[1]];
  return mobile?page.touchscreen.tap(...at):page.mouse.click(...at);
 };
 const floor=n=>page.waitForFunction(n=>game.state()?.title===n&&game.state().units.every(u=>!u.air),n);
 await floor(10);
 assert.equal(await pins.count(),0);
 const action=async key=>tap(await page.evaluate(k=>game.state().controls[k],key));
 await tap(await page.evaluate(()=>game.state().floors[2]));
 await floor(8);
 const [x,y]=await page.evaluate(()=>game.state().units[1].center);
 await tap([x,y]);
 await page.waitForFunction(()=>game.state().words.some(w=>w.includes('tier ')));
 await action('settings');
 await page.locator('#audio').waitFor();
 const rect=await page.locator('#audio').boundingBox(),view=page.viewportSize();
 assert(Math.abs(rect.x+rect.width/2-view.width/2)<1&&Math.abs(rect.y+rect.height/2-view.height/2)<1);
 await page.click('#close-audio');
 await action('gallery');
 const book=page.frameLocator('#book iframe');
 await book.getByText('90 heroes',{exact:true}).first().waitFor({timeout:90000});
 await page.click('#back');
 await floor(8);
 assert.equal(await pins.count(),0);
 const shop=gold=>page.waitForFunction(gold=>game.state()?.gold===gold,gold);
 await action('play');
 await shop(5);
 assert.equal(await pins.count(),2);
 assert(!await page.evaluate(()=>game.state().units.some(u=>u.home.startsWith('Foe'))));
 await page.keyboard.press('r');
 await shop(4);
 const saved=await page.evaluate(()=>JSON.parse(game.saved).run);
 await page.reload({timeout:90000});
 await ready(page);
 await floor(10);
 await page.keyboard.press('Space');
 await shop(4);
 assert.deepEqual(await page.evaluate(()=>JSON.parse(JSON.parse(gameSetup()).save).run),saved);
 await page.close();
 console.log(mobile?'touch title passed':'desktop title passed');
}
async function walk(mobile){
 const context=await browser.newContext({viewport:mobile?{width:390,height:844}:{width:1280,height:720},hasTouch:mobile,isMobile:mobile});
 let page=await context.newPage();
 context.on('weberror',e=>{errors.push(e.error().message);console.error(e.error().message.slice(0,200))});
 context.on('response',r=>{if(r.status()>=400)errors.push(r.status()+' '+r.url().slice(0,128))});
 const shot=async label=>{
  if(!shots)return;
  fs.mkdirSync(shots,{recursive:true});
  await page.evaluate(()=>Promise.all(document.getAnimations().map(anim=>anim.finished.catch(()=>{}))));
  await page.screenshot({path:path.join(shots,(mobile?'phone-':'desktop-')+label+'.png')});
 };
 const press=selector=>mobile?page.tap(selector):page.click(selector);
 // Let the real-time renderer release its GPU work normally, also while
 // the gallery's independent game draws its shelf.
 const step=async n=>{
  const first=await page.evaluate(()=>{game.state();return game.frames});
  await page.waitForFunction(target=>{game.state();return game.frames>=target},first+n);
  const state=await page.evaluate(()=>game.state());
  assert.deepEqual(state.bad.filter(x=>!x.startsWith('thing ')),[]);
  return state;
 };
 const run=()=>page.evaluate(()=>game.saved);
 const prefs=()=>page.evaluate(()=>{const {sound,music,mute}=game.sound();return [sound,music,mute]});
 const panel=()=>page.evaluate(()=>document.querySelector('#corners dialog').open);
 const wake=async(gold=5)=>{
  await ready(page);
  assert.equal(await page.locator('#corners button.pin:visible').count(),2);
  assert.equal((await step(42)).gold,gold);
 };
 await page.goto(url+'#seed=3',{timeout:90000});
 await wake();console.log('fresh shop');
 await shot('shop');
 await press('#settings-button');
 assert(await panel());
 assert.equal(await page.locator('#audio input:visible').count(),2);
 if(mobile){
  await page.locator('#audio input[name=sound]').tap({position:{x:1,y:22}});
  await press('#audio input[name=music]');
 }else{
  await press('#audio input[name=sound]');
  await page.keyboard.press('Home');
  await press('#audio input[name=music]');
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
 }
 const [,score]=await prefs();
 if(mobile)assert(Math.abs(score-50)<=1);else assert.equal(score,99);
 await page.keyboard.press('r');
 await page.keyboard.press('s');
 assert.deepEqual(await prefs(),[0,score,false]);
 assert.equal((await step(4)).gold,5);
 assert.equal(await page.evaluate(()=>game.keys),'');
 await shot('settings');
 if(!mobile){
  for(let i=0;i<4;i++){await page.keyboard.press('Tab');await page.keyboard.press('r')}
  assert.equal(await page.evaluate(()=>game.keys),'');
 }
 await page.keyboard.press('m');
 assert.deepEqual(await prefs(),[0,score,true]);
 await page.keyboard.press('Escape');
 assert(!await panel());
 // Restore a non-empty tower extension in exactly the same way as check.mjs.
 await page.keyboard.press('r');
 assert.equal((await step(16)).gold,4);
 const resume=await page.evaluate(()=>{
  const s=JSON.parse(game.saved),tower=JSON.parse(JSON.parse(gameSetup()).tower);
  s.top=[[{team:tower.floors[9][0].team,origin:{strategy:'player',wins:10,losses:0}}]];
  return encodeURIComponent(JSON.stringify(s));
 });
 await page.close();
 page=await context.newPage();
 await page.goto(url+'#seed=3&save='+resume,{timeout:90000});
 await wake(4);console.log('resumed shop');
 assert.deepEqual(await prefs(),[0,score,true]);
 await page.keyboard.press('m');
 assert.deepEqual(await prefs(),[0,score,false]);
 await page.keyboard.press('r');
 assert.equal((await step(64)).gold,3);
 const saved=await run();
 assert(saved);
 await press('#menu-button');
 await shot('menu');
 await press('#browse');
 const frame=await page.locator('#book iframe').elementHandle({timeout:10000}).then(el=>el.contentFrame());
 await frame.waitForFunction(()=>globalThis.gallery?.now,null,{timeout:90000,polling:100});
 assert.equal(await frame.locator('#count').textContent(),'90 heroes');
 assert.deepEqual(await frame.evaluate(()=>gallery.now),await page.evaluate(()=>JSON.parse(JSON.parse(gameSetup()).content)));
 const shelf=await frame.locator('#shelf').elementHandle().then(el=>el.contentFrame());
 await ready(shelf);
 assert.equal(await shelf.locator('#corners').count(),0);
 await shot('gallery');console.log('gallery loaded');
 await scrollHeroes(page,frame,shelf,mobile);
 await frame.locator('#q').pressSequentially('rs');
 assert.notEqual(await frame.locator('#count').textContent(),'90 heroes');
 // Embedded and local frames may reject a history update. The tabs must
 // still work. Leave the desktop case on the browser's real history API.
 if(mobile)await frame.evaluate(()=>{
   window.deniedWrites=0;
   history.replaceState=()=>{window.deniedWrites++;throw new DOMException('Opaque document','SecurityError')};
 });
 await frame.locator('#tab-rules').click();
 assert(await frame.locator('#rules').isVisible());
 await frame.locator('#tab-heroes').click();
 assert(await frame.locator('#q').isVisible());
 if(mobile)assert.equal(await frame.evaluate(()=>window.deniedWrites),2);
 assert.equal(await page.evaluate(()=>game.keys),'');
 await press('#back');
 assert(!await panel());
 assert.equal((await step(8)).gold,3);
 assert.equal(await run(),saved);
 await press('#menu-button');
 await press('#restart');
 await shot('restart');
 await press('#cancel');
 assert.equal((await step(4)).gold,3);
 assert.equal(await run(),saved);
 await press('#menu-button');
 await press('#restart');
 await press('#confirm');
 const first=await step(40);
 assert.equal(first.gold,5);
 const before=JSON.parse(saved),after=JSON.parse(await run());
 assert.equal(before.top.length,1);
 assert.deepEqual(after.top,before.top);
 assert.notEqual(after.run.seed,before.run.seed);
 assert.equal(after.run.floor,1);console.log('restart checked');
 assert.equal(after.run.team.length,0);
 assert.equal(after.run.gold,5);
 if(!mobile){
  const [x,y]=first.units.find(u=>u.home==='Offer(0)').at;
  await page.mouse.move(x,y);await page.mouse.down();
  await page.evaluate(()=>document.querySelector('#menu-button').click());
  assert(!await panel(),'ignore another finger during a drag');
  await page.mouse.move(first.start[0]*0.7,first.start[1],{steps:6});await page.mouse.up();
  assert.equal((await step(64)).gold,2);
  await page.keyboard.press('Space');
  await page.waitForFunction(()=>game.state()?.playing);
  await press('#settings-button');
  const fight=await step(2);
  assert(fight.playing);
  const pausedFrame=await page.evaluateHandle(()=>game.state());
  await page.keyboard.press('r');
  await page.keyboard.press('ArrowRight');
  assert.equal((await step(24)).tau,fight.tau);
  assert(await page.evaluate(frame=>frame!==game.state(),pausedFrame),'the open menu must report fresh frames');
  await pausedFrame.dispose();
  await press('#close-audio');
  const resumed=await step(1);
  assert(resumed.tau>=fight.tau&&resumed.tau-fight.tau<.25,'resume the same moment in battle');
  await press('#menu-button');await press('#restart');await press('#confirm');
  assert.equal((await step(45)).fighting,false);
  assert.equal(JSON.parse(await run()).run.floor,1);
  assert.deepEqual(JSON.parse(await run()).top,before.top);
 }
 if(!mobile){
  await page.waitForFunction(()=>game.sound().ready&&game.sound().state==='running');
  await press('#settings-button');
  // Use the packaged Web Audio graph to test each bus alone and silence.
  // The shop step is an existing short sound. No sound leaves the browser.
  const audible=()=>page.evaluate(async()=>{
   game.sounds=[[0,{play:[['step']]}]];
   const samples=atob(await game.record(.45)).slice(44);
   game.sounds=[];
   return /[^\0]/.test(samples);
  });
  assert(await audible(),'music alone');
  await press('#audio input[name=music]');
  await page.keyboard.press('Home');
  assert(!await audible(),'both buses silent');
  await press('#audio input[name=sound]');
  await page.keyboard.press('End');
  assert(await audible(),'effects alone');
  await page.keyboard.press('m');
  assert(!await audible(),'M silences both');
  await page.keyboard.press('m');
  await page.mouse.click(...first.start);
  assert(!await panel());
 }
 await context.close();
 console.log(mobile?'touch':'desktop','passed');
}
// The gallery animates independently even when the game clock is held. An old
// RAF shim forgot cancellations, leaving hundreds of render passes per step.
async function held(){
 const page=await browser.newPage({viewport:{width:1280,height:720}});
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto(url+'#seed=3&hold',{timeout:90000});await ready(page);
 const calls=await page.evaluate(()=>{
  const log=[];
  const early=requestAnimationFrame(()=>log.push('early'));
  cancelAnimationFrame(early);
  requestAnimationFrame(()=>{
   log.push('first');
   cancelAnimationFrame(later);
   requestAnimationFrame(()=>log.push('next'));
  });
  const later=requestAnimationFrame(()=>log.push('later'));
  game.step();
  log.push('between');
  game.step();
  return log;
 });
 assert.deepEqual(calls,['first','between','next']);
 // Use browser coordinates since the page owns animation frame delivery.
 const press=async selector=>{
  const [x,y]=await page.locator(selector).evaluate(async el=>{
   await Promise.all(document.getAnimations().map(anim=>anim.finished.catch(()=>{})));
   const r=el.getBoundingClientRect();
   return [r.left+r.width/2,r.top+r.height/2];
  });
  await page.mouse.click(x,y);
 };
 await press('#menu-button');
 await press('#browse');
 const frame=await page.locator('#book iframe').elementHandle({timeout:15000}).then(el=>el.contentFrame());
 await frame.waitForFunction(()=>globalThis.gallery?.now,null,{timeout:90000,polling:100});
 await ready(await frame.locator('#shelf').elementHandle().then(el=>el.contentFrame()));
 await press('#back');
 // One step at a time so a regression fails before exhausting GPU memory.
 for(let i=0;i<3;i++)assert.equal(await page.evaluate(()=>{
  const before=game.frames;game.step();return game.frames-before;
 }),1,'one draw per held clock step');
 await page.close();
 console.log('held frame cancellation passed');
}
try{
 await title(false);
 await title(true);
 if(!remote){
  await walk(false);
  await walk(true);
  await held();
 }
 assert.deepEqual(errors,[]);
}finally{
 await browser.close();
 server?.close();
}
