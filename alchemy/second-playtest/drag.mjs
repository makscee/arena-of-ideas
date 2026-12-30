// Run from the repository root with PLAYWRIGHT set as in alchemy/README.md.
// Pass a hosted directory or a standalone game file. --before reproduces the
// missed first drag in the original 90-hero release (seed 3 at 1280 × 720).
// Optionally select DRAG_CASE=edge, quick, bench or touch and set DRAG_SHOTS to save frames.
import {strict as assert} from 'node:assert';
import {once} from 'node:events';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {serve} from '../serve.mjs';

const root=process.argv[2]||'alchemy/out/host', baseline=process.argv.includes('--before');
const output=process.env.DRAG_SHOTS, runCase=process.env.DRAG_CASE;
assert(!runCase||['edge','quick','bench','touch'].includes(runCase));
if(output)fs.mkdirSync(output,{recursive:true});
const live=root==='https://arena.makscee.ru/';
const server=!live&&fs.statSync(root).isDirectory()?serve(root,0):null;
if(server)await once(server,'listening');
const page=live?root:server?'http://127.0.0.1:'+server.address().port+'/':pathToFileURL(path.resolve(root)).href;
const browser=await launch(), errors=[];
let p, box, st, cdp;
const row=()=>st.units.filter(u=>u.home.startsWith('Row')).sort((a,b)=>a.home.localeCompare(b.home));
const offer=i=>st.units.find(u=>u.home==='Offer('+i+')');
const shot=async label=>{if(output)await p.screenshot({path:path.join(output,label+'.png')})};
const step=async(n=1)=>{
  while(n>8){await p.evaluate(()=>game.step(8));n-=8}
  st=await p.evaluate(n=>{game.step(n);return game.state()},n);
  assert(st,'missing game state');
  if(!st.fighting)assert(!st.units.some(u=>u.home?.startsWith('Foe')),'enemy leaked into shop');
};
async function fresh({width=1280,height=720,frames=60,save,mobile=false,show=false,seed=3}={}){
  if(p)await p.close();
  p=await browser.newPage({viewport:{width,height},hasTouch:true,deviceScaleFactor:mobile?3:1,isMobile:mobile});
  p.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
  if(mobile)await p.addInitScript(()=>{globalThis.testPaint=requestAnimationFrame.bind(window)});
  cdp=await p.context().newCDPSession(p);
  const hash='#seed='+seed+'&hold'+(show?'&show':'')+(save?'&save='+encodeURIComponent(JSON.stringify(save)):'');
  await p.goto(page+hash);
  await p.waitForFunction(()=>globalThis.game?.frames>0,null,{timeout:120000,polling:50});
  box=await p.locator('#stage').boundingBox();
  await step(frames);
}
const xy=([x,y])=>[box.x+x*box.width/1280,box.y+y*box.height/720];
const move=at=>p.mouse.move(...xy(at));
const press=async at=>{await move(at);await p.mouse.down()};
const drop=async()=>{await p.mouse.up();await step()};
const click=async at=>{await p.mouse.click(...xy(at));await step()};
const touch=(type,at)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:at?[{x:xy(at)[0],y:xy(at)[1],id:5}]:[]});
const saved=()=>p.evaluate(()=>JSON.parse(game.saved));
const sounds=()=>p.evaluate(()=>game.sounds.flatMap(([,e])=>e.play||[]).filter(s=>s[0]==='step'&&s[1]===0.7).length);
const empty=[292,142];
const assertBought=(id,gold)=>{
  assert.deepEqual(row().map(u=>u.id),[id],'first drop at intended place');
  assert.equal(st.gold,gold-3);
  assert.equal(st.price,0);
  assert(!st.held&&st.log===1,'one debit only');
};
async function edge(via){
  await fresh();
  const id=offer(0).id, gold=st.gold;
  await press(offer(0).at);
  if(via){await move([455,343]);await step(3)}
  await move([465,405]);await step(2);
  console.log(via?'From above':'Straight across',st.aim,st.price);
  if(!baseline){assert.equal(st.price,3);await shot('coins-buy')}
  await drop();
  if(!baseline)assertBought(id,gold);
  return st.gold;
}
// The gap next to Bolla's constellation used to refuse a drop until the
// preview slid her away. All three gestures end at the same board point.
async function quick(){
  await fresh({seed:7,frames:65});
  const first=offer(0);
  await press(first.at);await move([440,489]);await drop();
  assertBought(first.id,5);
  await step(55);await click(st.start);await step(89);await click(st.skip);
  await step(96);await click(st.onward);await step(145);
  const save=await saved();
  for(const mode of ['mouse','touch','held']){
    if(mode!=='mouse')await fresh({seed:7,save,frames:145});
    assert.equal(st.gold,6);
    const ally=row()[0], [x,y]=ally.sky, gap=[x-90,y];
    const unit=st.units.find(u=>u.home.startsWith('Offer')&&u.data.nodes[0].ability!==ally.data.nodes[0].ability);
    if(mode==='touch'){
      await touch('touchStart',unit.at);await touch('touchMove',gap);await touch('touchEnd');await step();
    }else{
      await press(unit.at);await move(gap);
      if(mode==='held'){await step(24);assert.equal(st.price,3)}
      await drop();
    }
    console.log(mode,gap,st.gold,row().length);
    assert.equal(st.gold,3,'single purchase next to the first constellation');
    assert.deepEqual(row().map(u=>u.id),[ally.id,unit.id]);
    assert(!st.open&&!st.held);
    await step(10);assert.equal(st.gold,3);
  }
}
async function shop(){
  await fresh({frames:7});
  const first=offer(0);
  // One render sees the entire gesture while this offer is still falling.
  await press(first.at);await move([300,338]);await drop();
  assertBought(first.id,5);
  await step(55);
  const before=await saved(),waves=await sounds();
  await click(empty);await step(7);
  assert.equal(await sounds(),waves+1);assert.deepEqual(await saved(),before);
  await shot('shop-wave');
  await press(empty);await move([310,100]);await move(empty);await drop();
  assert.equal(await sounds(),waves+1,'a drag back to the start was mistaken for a tap');
  await click(st.start);
  for(let i=0;i<20&&!st.playing;i++)await step(6);
  assert(st.playing);
  const live=await saved();
  assert.equal(live.run.gold,6,'floor two resets the two remaining coins');
  await p.evaluate(()=>game.keys+='p');await step();
  assert(st.paused);
  const tau=st.tau,n=await sounds();
  await click(empty);await step(6);
  assert.equal(await sounds(),n+1);assert.equal(st.tau,tau);
  assert.deepEqual(await saved(),live);
  await shot('fight-wave');
  const actor=st.bad.find(t=>t.includes(' body '));
  assert(actor,'missing inspectable fighter');
  await click(actor.split(' ').pop().split(',').map(Number));
  await press(empty);await move([310,100]);await move(empty);await drop();
  assert.equal(await sounds(),n+1,'an actor or a drag sent a wave');
  await press([250,706]);await step();await move([158,706]);await step(2);await drop();
  assert.equal(st.tau,0,'scrub to the start');assert(st.paused);
  assert.equal(await sounds(),n+1,'scrubbing sent a wave');
  await click(st.skip);await step(60);
  assert(st.done);await click(st.onward);await step(80);
  assert.equal(st.floor,2);assert.equal(st.gold,6);
  console.log('Moving offer, shop and battle taps, pause, skip, fresh gold');
  return live;
}
// Input coordinates stay correct even when rendering is cropped. Check the
// actual phone pixels at both ends of the board and underneath the offers.
async function phoneView(name){
  box=await p.locator('#stage').boundingBox();
  const png=await p.screenshot();
  if(output)fs.writeFileSync(path.join(output,name+'.png'),png);
  const hits=await p.evaluate(async({png,box,roll})=>{
    const image=await createImageBitmap(await (await fetch('data:image/png;base64,'+png)).blob());
    const c=document.createElement('canvas');
    c.width=image.width;c.height=image.height;
    const ctx=c.getContext('2d');ctx.drawImage(image,0,0);
    const scale=box.width*devicePixelRatio/1280;
    const count=([x,y],radius,test)=>{
      const d=Math.round(2*radius*scale);
      const data=ctx.getImageData(Math.round(box.x*devicePixelRatio+x*scale-d/2),Math.round(box.y*devicePixelRatio+y*scale-d/2),d,d).data;
      let n=0;for(let i=0;i<data.length;i+=4)if(test(data[i],data[i+1],data[i+2]))n++;
      return n;
    };
    return {
      dpr:devicePixelRatio,
      heart:count([92,22],14,(r,g,b)=>r>130&&r>g*1.35),
      reroll:count(roll,32,(r,g,b)=>b>65&&r>45&&g>45),
      purse:count([640,580],54,(r,g,b)=>r>115&&g>75&&r>b*1.4)
    };
  },{png:png.toString('base64'),box,roll:st.roll});
  console.log(name,hits);
  assert.equal(hits.dpr,3);
  assert(hits.heart>4&&hits.reroll>4&&hits.purse>4,'DPR 3 render clipped or misaligned');
}
// #hold advances game frames synchronously. Give the browser a layout and
// paint after rotation so the resize reaches the canvas before advancing.
async function rotate(width,height){
  await p.setViewportSize({width,height});
  await p.evaluate(()=>new Promise(resolve=>testPaint(()=>testPaint(()=>resolve()))));
}
async function fingers(){
  await fresh({width:390,height:844,mobile:true});
  await phoneView('portrait');
  const unit=offer(0), how=unit.tiles[0].at;
  await touch('touchStart',how);await touch('touchEnd');await step(18);
  assert(!offer(0).frozen);assert.equal(st.log,0,'inspecting a node must not buy or freeze');
  assert(st.said.length>0,'missing card on touch');
  await shot('touch-inspect');
  const here=[201,478];
  await touch('touchStart',unit.at);await touch('touchMove',here);await step(3);
  assert.equal(st.price,3);await shot('touch-buy');
  await touch('touchCancel');await step(65);
  assert.equal(st.gold,5);assert(!st.held);assert.equal(st.price,0);
  await touch('touchStart',offer(0).at);await touch('touchMove',here);await step(2);
  await touch('touchMove',[210,-125]);await step(2);
  assert.equal(st.price,0,'no preview outside the stage');
  await touch('touchEnd');await step(65);
  assert.equal(st.gold,5);assert(!st.held);assert.equal(st.log,0);
  await rotate(844,390);await step(18);
  await phoneView('landscape');
  await touch('touchStart',offer(0).tiles[0].at);await touch('touchMove',here);await touch('touchEnd');await step();
  assertBought(unit.id,5);
  await rotate(390,844);await step(45);
  await phoneView('return');assertBought(unit.id,5);
  console.log('Touch inspect, canceled and first completed drags on the narrow stage');
}
async function shelf(){
  await fresh({width:390,height:844,mobile:true,show:true,frames:25});
  const zoom=await p.evaluate(()=>{
    addEventListener('message',e=>{if(e.data?.arena==='pick')window.lastHero=e.data.hero});
    return game.zoom;
  });
  const firstRow=st.units.filter(u=>u.at[1]===st.units[0].at[1]);
  assert(firstRow.at(-1).at[0]*zoom>300,'shelf hit boxes squeezed into left edge');
  await shot('shelf-3x');
  const pick=async unit=>{
    // postMessage is delivered after the held render step, on its own task.
    await p.evaluate(()=>{window.lastHero=null});
    await p.touchscreen.tap(...unit.at.map(v=>v*zoom));await step(2);
    await p.waitForFunction(()=>window.lastHero!==null,null,{polling:25,timeout:3000});
    assert.equal(await p.evaluate(()=>window.lastHero),unit.name);
  };
  await pick(firstRow.at(-1));
  await p.evaluate(()=>scrollBy(0,200));await step(12);
  await pick(st.units.find(u=>u.at[1]*zoom>250&&u.at[1]*zoom<500));
  console.log('Touch picks the displayed hero before and after scrolling');
}
function sample(save){
  // A full bench and paired offers independently of the hero selection.
  // Fixtures use real starter data, different IDs, and explicit battle eligibility.
  const data=structuredClone(save),r=data.run;
  const unit=(id,ability,trigger,dir,battles=1)=>{
    const u=structuredClone(r.team[0]);
    Object.assign(u,{id,battles,trigger});
    Object.assign(u.nodes[0],{key:id,ability,dir});
    return u;
  };
  r.team=[unit(20,'shot','strike','R'),unit(21,'shield','start','U'),unit(22,'strength','start','U'),
          unit(23,'shot','strike','R'),unit(24,'shield','start','U')];
  r.bench=[unit(25,'grow','start','U',0),unit(26,'strength','taken','U',0)];
  r.offers[0]={unit:unit(27,'shot','strike','R',0),frozen:false};
  r.next_id=28;
  return data;
}
async function bench(save){
  const setup=sample(save);
  setup.best={hit:42,unit:'21'};
  await fresh({save:setup,frames:90});
  assert.equal(row().length,5);
  assert(st.bench.every(Boolean));
  await press(offer(0).at);await move([300,478]);await step(5);
  assert.equal(st.aim,'Full');assert.equal(st.price,0);await drop();await step(60);
  assert.equal(st.gold,6);assert.equal(st.log,0);
  const hp=row()[0].data.hp,power=row()[0].data.p,level=row()[0].data.nodes[0].level;
  await press(offer(0).at);await move(row()[0].sky);await step(14);
  assert.equal(st.price,2);await shot('coins-stack');
  await drop();await step(65);
  assert.equal(st.gold,4);
  assert.equal(row()[0].data.nodes[0].level,level+setup.run.offers[0].unit.nodes[0].level);
  assert.equal(row()[0].data.hp,hp);assert.equal(row()[0].data.p,power);
  const before=await saved();
  await press(row()[1].at);await move(row()[0].sky);await step(9);await drop();await step(76);
  assert(st.open);assert.equal(row().length,5);
  assert.equal(row()[4].id,'25');assert.equal(row()[4].data.battles,0);
  const pending=await saved();
  assert.equal(pending.run.bench[0].id,26);assert(!pending.run.bench[1]);
  await shot('bench-promoted');
  assert(st.cancel&&st.seal,'an open fusion needs both choices');
  await click(row()[0].tiles.find(t=>t.key==='r').at);await step(45);
  assert.notEqual(row()[0].data.trigger,pending.run.team[0].trigger);
  await click(st.cancel);await step(75);
  assert.deepEqual(await saved(),before,'cancel restores the entire shop after changing triggers');
  assert.deepEqual(row().map(u=>u.data),before.run.team);
  assert.deepEqual(st.units.filter(u=>u.home.startsWith('Bench')).sort((a,b)=>a.home.localeCompare(b.home)).map(u=>u.data),before.run.bench);
  assert(!st.open&&!st.cancel&&!st.seal);
  await press(row()[1].at);await move(row()[0].sky);await step(9);await drop();await step(76);
  await click(st.seal);await step(70);
  assert(!st.open);assert.equal(row()[4].id,'25');
  assert.deepEqual((await saved()).best,{hit:42,unit:'20'});
  assert(!st.legal.some(a=>a.Fuse&&(a.Fuse.from===4||a.Fuse.into===4)),'bench time counted as combat');
  await press(row()[3].at);await move(st.bench[1]);await step(8);
  assert.equal(st.aim,'Home','empty bench must decline a row unit');
  await drop();await step(65);
  await press(row()[0].at);await move(st.coins);await step(12);await drop();await step(60);
  assert.equal(row()[4].id,'26');assert.equal(row().length,5);
  assert((await saved()).run.bench.every(x=>x===null));
  // Restoring an unsealed fusion cancels the preview including its bench promotion.
  await fresh({save:pending,frames:90});
  assert.deepEqual(row().map(u=>u.data),before.run.team);
  assert.deepEqual(st.units.filter(u=>u.home.startsWith('Bench')).map(u=>u.data),before.run.bench);
  assert(!st.open);
  await press(row()[3].at);await move(st.bench[0]);await step(9);await drop();await step(70);
  assert.equal(row()[3].id,'25');assert.equal((await saved()).run.bench[0].id,23);
  await press(row()[2].at);await move(st.units.find(u=>u.id==='23').sky);await step(10);await drop();await step(78);
  assert(st.open);assert.equal(st.merge,'23');assert.equal(row()[4].id,'23');
  assert.equal((await saved()).run.bench[0].id,26);
  await click(st.cancel);await step(70);
  assert.equal((await saved()).run.bench[0].id,23);
  assert.equal(row()[3].id,'25');
  await press(row()[2].at);await move(st.units.find(u=>u.id==='23').sky);await step(10);await drop();await step(78);
  await click(st.seal);await step(60);assert(!st.open);
  assert.equal(row()[4].data.nodes.length,2,'bench fusion must follow the promoted host');
  console.log('Stack price and level, promoted bench on fuse and sell, seal, reload cancellation, no free fights');
}
async function plague(save){
  const setup=sample(save);
  const r=setup.run;
  r.team=r.team.slice(0,2);
  r.bench=[null,null];
  // Two veterans share Battle Start. Putting Plague above the ally buff
  // changes its target to our own unit, even without a trigger swap.
  r.team[0].trigger='start';
  Object.assign(r.team[0].nodes[0],{ability:'plague',dir:'R'});
  await fresh({save:setup,frames:80,width:844,height:390,mobile:true});
  const before=setup;
  assert.deepEqual(row().map(u=>u.data),before.run.team);
  const combine=async()=>{
    await touch('touchStart',row()[0].at);await touch('touchMove',row()[1].sky);
    await step(12);await touch('touchEnd');await step(105);
    assert(st.open&&st.cancel&&st.seal,'matching triggers must still wait for confirmation');
    assert(!row()[0].tiles.some(t=>t.key==='r'),'no duplicate trigger');
  };
  await combine();
  const [x,y]=row()[0].tiles.find(t=>t.key==='20').at;
  await touch('touchStart',[x,y]);await touch('touchMove',[x+8,y-32]);await step(15);
  const i=st.tos.findIndex(a=>a.Arrow?.from===21&&a.Arrow.dir==='U');
  assert(i>=0,'attach Plague to Shield');
  await touch('touchMove',st.places[i]);await step(15);await touch('touchEnd');await step(60);
  assert.equal(row()[0].data.nodes.find(n=>n.key===20).parent,0);
  await shot('plague-cancel');
  await touch('touchStart',st.cancel);await touch('touchEnd');await step(75);
  assert.deepEqual(await saved(),before);
  assert.deepEqual(row().map(u=>u.data),before.run.team);
  await combine();
  await touch('touchStart',st.seal);await touch('touchEnd');await step(65);
  assert(!st.open&&!st.cancel&&!st.seal);
  assert.equal(row().length,1);assert.equal(row()[0].data.nodes.length,2);
  console.log('Matching triggers, Plague on Self, touch cancel restores both veterans, explicit seal works');
}
try{
  if(baseline||!runCase||runCase==='edge'){
    const above=await edge(true),direct=await edge(false);
    assert.deepEqual([above,direct],baseline?[4,1]:[2,2]);
  }
  if(!baseline){
    if(!runCase||runCase==='quick')await quick();
    if(!runCase||runCase==='bench'){
      const save=await shop();
      await bench(save);
      await plague(save);
    }
    if(!runCase||runCase==='touch'){await fingers();await shelf()}
  }
  assert.deepEqual(errors,[]);
}finally{
  await browser.close();server?.close();
}
