// From the repository root:
// PLAYWRIGHT=/path/to/playwright node alchemy/second-playtest/walk.mjs HOST_OR_PLAY_HTML [--touch] [--gallery] [--short]
// Every run writes a fresh report directory. No roster or tower from the working
// tree enters the test. The browser only gets the seed and its own unedited save.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {once} from 'node:events';
import {execFileSync} from 'node:child_process';
import {gunzipSync} from 'node:zlib';
import {isDeepStrictEqual as same} from 'node:util';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';

const artifact=path.resolve(process.argv[2]||'alchemy/out/host');
const host=fs.statSync(artifact).isDirectory();
const touch=process.argv.includes('--touch'),gallery=process.argv.includes('--gallery'),short=process.argv.includes('--short');
const parent=path.resolve(process.env.WALK_OUTPUT||'target/second/walk');
fs.mkdirSync(parent,{recursive:true});
const out=fs.mkdtempSync(path.join(parent,touch?'touch-':'desktop-'));
console.log('Evidence',out);
const write=(name,body)=>fs.writeFileSync(path.join(out,name),body);
const html=fs.readFileSync(host?path.join(artifact,'index.html'):artifact,'utf8');
const compressed=html.match(/,data=await\(await unzip\('([^']+)'\)\).json\(\)/)?.[1];
assert(compressed,'cannot find the packaged roster and tower');
if(host)assert.match(compressed,/^\.\/assets\/data\.[a-f0-9]+\.gz$/);
const bundle=JSON.parse(gunzipSync(host?fs.readFileSync(path.join(artifact,compressed)):Buffer.from(compressed,'base64')));
assert.equal(bundle.trial,3,'use alchemy/first-pool/walk.sh for v1 or v2');
write('content.json',bundle.content);write('tower.json',bundle.tower);
const content=JSON.parse(bundle.content);
const native=execFileSync('cargo',['run','--locked','-p','arena_alchemy','--example','pool_walk'],{
  env:{...process.env,ALCHEMY_TRIAL:out},maxBuffer:32*1024*1024
});
write('native.json',native);
const {seed,steps,rules_version,fingerprint}=JSON.parse(native);
assert.equal(rules_version,3);assert.equal(JSON.parse(bundle.tower).fingerprint,fingerprint);
const view=steps.find(s=>s.action==='Seal').view;
const index=view.nodes.findIndex(n=>n.parent>=0), child=view.nodes[index];
assert(child.same,'the chosen child needs to inherit its target');
const label={self:'itself',front:'the same front foe',enemy:'the same random foe'}[child.who];
const badge=child.who==='self'?'SELF':'FOE';
assert(label,'unknown inherited target');
const report={artifact,seed,fingerprint,build:bundle.data,touch,gallery,short,view,steps:[],events:0};
console.log('Native',seed,fingerprint,view.looks,child.ability,label);
const server=host?serve(artifact,0):null;
if(server)await once(server,'listening');
const url=host?'http://127.0.0.1:'+server.address().port+'/':pathToFileURL(artifact).href;
const browser=await launch(),errors=[];
let page,box,cdp,st;
const row=i=>st.units.find(u=>u.home==='Row('+i+')');
const offer=i=>st.units.find(u=>u.home==='Offer('+i+')');
const node=k=>row(0).tiles.find(t=>t.key===String(k));
const xy=([x,y])=>[box.x+x*box.width/1280,box.y+y*box.height/720];
const shot=name=>page.screenshot({path:path.join(out,name+'.png')});
const hidden=()=>assert(!st.units.some(u=>u.home.startsWith('Foe')),'opponent shown in shop');
const saved=()=>page.evaluate(()=>JSON.parse(game.saved));
const step=async(n=1)=>{
  while(n>8){await page.evaluate(()=>game.step(8));n-=8}
  st=await page.evaluate(n=>{game.step(n);return game.state()},n);
};
async function open(save){
  if(page)await page.close();
  page=await browser.newPage(touch?{viewport:{width:844,height:390},isMobile:true,hasTouch:true,deviceScaleFactor:3}:{viewport:{width:1280,height:720}});
  page.on('pageerror',err=>errors.push(err.message));
  cdp=await page.context().newCDPSession(page);
  // #hold installs its own requestAnimationFrame after navigation.
  await page.addInitScript(()=>{globalThis.testPaint=requestAnimationFrame.bind(window)});
  await page.goto(url+'#seed='+seed+'&hold'+(save?'&save='+encodeURIComponent(JSON.stringify(save)):''));
  await page.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:120000,polling:50});
  assert.equal(await page.evaluate(()=>JSON.parse(gameSetup()).data),bundle.data);
  box=await page.locator('#stage').boundingBox();
  await step(60);hidden();
}
const finger=(type,at)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:at?[{x:xy(at)[0],y:xy(at)[1],id:1}]:[]});
const down=async at=>{
  if(touch)await finger('touchStart',at);
  else{await page.mouse.move(...xy(at));await page.mouse.down()}
};
const move=async at=>touch?finger('touchMove',at):page.mouse.move(...xy(at));
const release=async()=>{if(touch)await finger('touchEnd');else await page.mouse.up();await step()};
const click=async at=>{await down(at);await release()};
const drag=async(from,to)=>{await down(from);await move(to);await step(12)};
const drop=async n=>{await release();assert.equal(st.price,0);await step(n)};
const caption=kind=>{
  const words=st.said.map(s=>s.trim().toLowerCase());
  console.log(kind,words.join(' '));
  write(kind+'.json',JSON.stringify({said:st.said,bad:st.bad}));
  assert(words.includes(content.abilities[child.ability].name.toLowerCase()),kind+' ability');
  assert(st.said.includes(badge),kind+' side');
  assert(words.includes(label),kind+' final target');
};
async function menus(){
  const before=await saved();
  const press=id=>page.locator('#'+id)[touch?'tap':'click']();
  await press('settings-button');await step(2);
  await page.evaluate(()=>Promise.all(document.getAnimations().map(anim=>anim.finished.catch(()=>{}))));
  await shot('audio');
  await press('dismiss');await step();
  await press('menu-button');await press('browse');
  const frame=await page.locator('#book iframe').elementHandle({timeout:15000}).then(e=>e.contentFrame());
  await frame.waitForFunction(()=>globalThis.gallery?.now,null,{timeout:90000,polling:100});
  assert.deepEqual(await frame.evaluate(()=>gallery.now),content);
  const shelf=await frame.locator('#shelf').elementHandle().then(e=>e.contentFrame());
  await shelf.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:120000,polling:100});
  await shot('gallery');await press('back');
  await page.locator('#book iframe').waitFor({state:'detached'});
  // game.step drives the engine only. Give Chromium a paint after the
  // nested gallery frame disappears before dispatching another touch.
  await page.evaluate(()=>new Promise(resolve=>testPaint(()=>testPaint(()=>resolve()))));
  await step(4);
  assert.deepEqual(await saved(),before);
}
function reconcile(trace){
  const childEvent=trace.events.find(e=>e.type==='node'&&e.unit==='A1'&&e.node===index&&e.targets.length&&!e.fizzle);
  assert(childEvent,'rewired ability never fired');
  const parentEvent=trace.events.find(e=>e.type==='node'&&e.unit==='A1'&&e.node===child.parent&&e.cause===childEvent.cause);
  assert(parentEvent,'missing parent activation');
  assert.equal(childEvent.ability,child.ability);
  assert.equal(childEvent.from.a,parentEvent.a);
  assert.equal(childEvent.level,child.level);
  const unit=childEvent.targets[0].unit;
  assert.equal(unit,parentEvent.targets[0].unit,'Same changed targets');
  if(child.who==='self')assert.equal(unit,'A1');else assert.match(unit,/^B/);
  const extra=['break','siphon'].includes(child.ability)?childEvent.targets[0].rob||0:
    child.ability==='bone'?childEvent.after[childEvent.sacrifice].hp:0;
  assert.equal(childEvent.a,parentEvent.a+child.level+extra);
  report.chain={parent:parentEvent.ability,child:child.ability,target:unit,label,from:parentEvent.a,level:child.level,extra,total:childEvent.a,events:[parentEvent.i,childEvent.i]};
  console.log('Fired',report.chain);
}
async function inspectFight(trace){
  // The trace is exact. For visual review use the player's step control
  // near the firing, then inspect A1's child in the paused film. Animation
  // can combine several simultaneous steps, so save its actual time too.
  const events=trace.events.slice(0,report.chain.events[1]+1);
  const count=events.filter((e,i)=>e.type==='node'&&e.a>0||
      e.type==='queue'&&events[i-1]?.type!=='queue'||['strike','slam','summon','bomb'].includes(e.type)).length;
  for(let i=0;i<Math.min(20,count)&&st.tau<st.end;i++)await click([110,706]);
  if(!st.paused&&st.tau<st.end)await click([70,706]);
  const tag='thing A1 '+index+' ';
  const tile=st.bad.find(t=>t.startsWith(tag));
  if(tile){
    const at=tile.slice(tag.length).split(',').map(Number);
    if(touch)await click(at);else await move(at);
    await step(18);
    report.filmTime=st.tau;
    await shot('battle-card');
  }
}
try{
  await open();
  assert.equal(st.gold,5);
  for(const {action,after,fight} of steps){
    const kind=typeof action==='string'?action:Object.keys(action)[0],v=action[kind];
    const floor=st.floor,gold=st.gold;
    hidden();assert(st.legal.some(a=>same(a,action)),kind+' unavailable at floor '+floor);
    console.log('Floor',floor,'gold',gold,JSON.stringify(action));
    let price=0;
    switch(kind){
      case 'Buy':
        assert.equal(v.place,0);
        await drag(offer(v.offer).at,[525,st.start[1]]);
        assert.equal(st.aim,'Slot(0)');price=st.price;assert.equal(price,3);
        assert.equal(st.gold,gold);await shot('buy-'+floor);await drop(40);
        if(floor===2){
          assert(!st.legal.some(a=>a.Fuse));
          const before=await saved();
          await drag(row(0).at,row(1).sky);assert.match(st.aim,/^Shun/);
          await drop(35);assert(!st.open);assert.deepEqual(await saved(),before);
        }
        break;
      case 'BuyAndStack':
        await drag(offer(v.offer).at,row(v.into).sky);
        assert.match(st.aim,/^Stack/);price=st.price;assert.equal(price,2);
        await shot('stack');await drop(38);break;
      case 'Fuse':
        assert(row(v.from).data.battles>0&&row(v.into).data.battles>0);
        await drag(row(v.from).at,row(v.into).sky);assert.match(st.aim,/^Fuse/);
        await drop(70);assert(st.open);await shot('fusion');break;
      case 'SwapTrigger':
        await click(node('r').at);await step(35);break;
      case 'MoveAbility':{
        assert.equal(v.key,child.key);
        const [x,y]=node(v.key).at;
        await drag([x,y],[x+8,y-32]);
        const i=st.tos.findIndex(a=>same(a,v.to));assert(i>=0,'missing legal drop socket');
        await move(st.places[i]);await step(14);
        assert.equal(st.aim,'Put('+i+')');
        await shot('placement');caption('placement');
        await drop(45);break;
      }
      case 'Seal':
        await click(st.seal);await step(50);assert(!st.open);
        if(touch)await click(node(child.key).at);else await move(node(child.key).at);
        await step(22);await shot('inspection');caption('inspection');break;
      case 'StartFight':{
        await click(st.start);await step(76);
        assert(st.playing,'fight did not start');
        const trace=await page.evaluate(()=>game.trace);
        assert.deepEqual(trace,fight,'native vs browser fight '+floor);
        report.events+=trace.events.length;
        if(floor===3){
          reconcile(trace);await step(50);await shot('battle');await inspectFight(trace);
        }
        if(!st.done)await click(st.skip);
        for(let i=0;i<20&&!st.done;i++)await step(6);
        assert(st.done);await click(st.onward);await step(85);
        assert(!st.fighting);
        break;
      }
      default:throw Error(kind);
    }
    const save=await saved();
    assert.deepEqual(save.run,after,'native vs browser save after '+kind);
    if(!fight)assert.equal(st.gold,gold-price);
    if(!st.over){
      hidden();assert.equal(st.gold,after.gold);
      assert.equal(st.gold,fight?Math.min(10,5+floor):gold-price);
    }
    report.steps.push({floor,action,gold,price,after:st.gold,events:fight?.events.length});
    if(floor===1&&fight){
      assert.equal(st.gold,6);await shot('second-shop');
      if(gallery)await menus();
    }
    if(floor===2&&fight){
      await open(save);
      assert.equal(st.gold,7);
      assert.deepEqual([row(0).data,row(1).data],save.run.team);
      await shot('resumed');
    }
    if(short&&floor===3&&fight)break;
  }
  assert(report.chain);
  if(!short)assert(st.over);
  assert.deepEqual(errors,[]);
  report.complete=true;
  console.log('PASS',report.steps.length,'actions',report.events,'events');
}catch(e){
  if(page&&!page.isClosed())await shot('failure').catch(()=>{});
  console.error('At failure',st?.floor,st?.aim,st?.said,errors);
  throw e;
}finally{
  write('report.json',JSON.stringify(report,null,2));
  await browser.close();server?.close();
}
