// What only the page can show, in about a minute: node alchemy/check.mjs [page]
// A hand that is taken away, a second finger, more actions than the log holds, a reload in the middle of a fight,
// a full storage, and more champions than the tower keeps. Says what is wrong and ends with 1.
import fs from 'node:fs';import path from 'node:path';import {pathToFileURL} from 'node:url';import {launch,open} from './hand.mjs';import {late} from './late.mjs';
const page=process.argv[2]||'alchemy/out/index.html',b=await launch(),bad=[];
const storage=fs.readFileSync(page,'utf8').match(/KEY='(arena-alchemy[^']*)'/)[1];
const is=(what,ok,more='')=>{console.log(ok?'ok  ':'BAD ',what,more);if(!ok)bad.push(what)};
const saved=h=>h.p.evaluate(()=>JSON.parse(game.saved)),from=(s,o={})=>open(b,{page,seed:5,hash:'&save='+encodeURIComponent(typeof s==='string'?s:JSON.stringify(s)),...o});
/** Real pointer events, in the picture's own 1280 × 720. */
const point=(h,kind,at,more={})=>h.p.evaluate(([kind,at,more])=>{const r=document.getElementById('stage').getBoundingClientRect();
 const e=new PointerEvent(kind,{bubbles:true,cancelable:true,pointerId:1,button:0,buttons:kind==='pointerup'?0:1,clientX:r.left+at[0]*r.width/1280,clientY:r.top+at[1]*r.height/720,...more});document.getElementById('stage').dispatchEvent(e);game.step()},[kind,at,more]);
const stands=h=>JSON.stringify([h.st.gold,h.row().map(u=>u.id),h.offers().map(u=>[u.id,u.frozen])]);
const all={
 async hands(){
  const g=await open(b,{page,seed:5});await g.step(100);await g.drag(g.offers()[0].at,[420,g.st.start[1]]);await g.drop();await g.step(90);
  // One unit stands. With more gold than floor 1 gives, so that an offer can still be bought.
  const s=await saved(g);s.run.gold=9;await g.p.close();const h=await from(s);await h.step(100);
  const carry=async(from,to)=>{await h.step(80);for(const [k,p] of [['pointermove',from],['pointerdown',from],['pointermove',to],['pointermove',to]]){await point(h,k,p,k==='pointermove'&&p===from?{buttons:0}:{});await h.step(6)}};
  for(const [how,go] of [['blur',()=>h.p.evaluate(()=>{dispatchEvent(new Event('blur'));game.step()})],['pointercancel',at=>point(h,'pointercancel',at)]]){
   await h.step(60);const was=stands(h);await carry(h.row()[0].at,h.st.coins);is(`${how}: a unit hangs over the coins first`,h.st.aim==='Sell',h.st.aim);await go(h.st.coins);await h.step(60);is(`${how} over the coins sells nothing`,stands(h)===was&&!h.st.held);
   // The button may still be down when the pointer comes back: that is no new grip.
   await point(h,'pointermove',h.row()[0].at);await h.step(4);is(`${how}: coming back with the button down holds nothing`,!h.st.held);await point(h,'pointerup',[640,250])}
  const was=stands(h);await carry(h.offers()[0].at,[200,h.st.start[1]]);is('an offer hangs over our ground',/Slot/.test(h.st.aim),h.st.aim);
  await point(h,'pointerdown',h.st.coins,{pointerId:2});await point(h,'pointerup',h.st.coins,{pointerId:2});await h.step(4);is('a second finger lets go of nothing',!!h.st.held&&stands(h)===was);
  await point(h,'pointermove',[-60,h.st.start[1]]);await point(h,'pointerup',[-60,h.st.start[1]]);await h.step(60);is('dropped beside the board it goes back',stands(h)===was&&!h.st.held);
  is('no complaints',!h.errors.length,h.errors[0])},
 async counts(){
  const s=JSON.parse(await late(b,page,9));s.run.gold=600;const h=await from(s);await h.step(60);
  for(let i=0;i<440;i++)await h.p.evaluate(()=>{game.keys+='r';game.step(2)});await h.step(2);const kept=await saved(h);
  is('440 actions later the run is still being saved',h.st.gold===160&&kept.run.gold===160,`gold ${h.st.gold}, saved ${kept.run.gold}`)},
 async fights(){
  const s=await late(b,page,9),before=JSON.parse(s).path.length,h=await from(s);await h.step(60);await h.click(h.st.start);for(let i=0;i<90&&!h.st.playing;i++)await h.step(2);await h.step(30);
  const mid=await saved(h),shown=h.st.record;is('the fight plays',h.st.playing);is('its floor is already in the path',mid.path.length===before+1&&mid.run.floor===10,`path ${mid.path.length}, floor ${mid.run.floor}`);
  await h.click(h.st.skip);for(let i=0;i<900&&h.st.fighting;i++){if(h.st.done)await h.key('p');await h.step(10)}await h.step(30);const end=await saved(h);
  is('a save from the middle is the save from the end',JSON.stringify([mid.run,mid.best,mid.path])===JSON.stringify([end.run,end.best,end.path]),`record ${shown} then ${mid.best.hit}`);
  const again=await from(mid);await again.step(60);is('reloaded there, the run goes on with its record',again.st.floor===end.run.floor&&again.st.record===end.best.hit,`floor ${again.st.floor}, record ${again.st.record}`)},
 /** The line below gives nothing away, and the end tells any moment. */
 async moments(){
  const f=await open(b,{page,seed:5});await f.step(60);is('no bench beside a small team',f.st.bench.every(x=>!x));await f.p.close();
  const h=await from(await late(b,page,5));await h.step(60);is('a bench behind a full team',h.row().length===5&&h.st.bench[0]&&h.st.bench[0][0]<Math.min(...h.row().map(u=>u.at[0])),JSON.stringify(h.st.bench));
  await h.click(h.st.start);for(let i=0;i<90&&!h.st.playing;i++)await h.step(2);await h.step(120);
  is('the line holds only what was seen',h.st.seen<3&&h.st.span<h.st.end,`seen ${h.st.seen.toFixed(1)}, holds ${h.st.span.toFixed(1)} of ${h.st.end.toFixed(1)}`);
  const at=h.st.seen;await h.click([1100,706]);await h.step(2);is('and nobody gets past it',h.st.tau<at+1,`${at} to ${h.st.tau}`);
  await h.click(h.st.skip);await h.step(130);is('the end is there to read',h.st.done&&h.st.span===h.st.end&&h.st.pin===null);
  await h.click([640,150]);await h.step(4);const pin=h.st.pin;is('a press on the graph tells that moment',pin>h.st.end*.3&&pin<h.st.end*.7&&h.st.done,`${pin} of ${h.st.end}`);is('nothing is covered',!h.st.bad?.length,JSON.stringify(h.st.bad?.slice(0,3)));
  await h.click(h.st.whole);await h.step(4);is('and back to the whole',h.st.pin===null&&h.st.done);
  await h.click([640,150]);await h.step(4);await h.click(h.st.open);await h.step(4);is('the fight opens there',!h.st.done&&!h.st.paused&&h.st.tau>pin-6&&h.st.tau<pin+.5,`${h.st.tau} for ${pin}`);
  await h.click(h.st.skip);await h.step(60);is('and one press leads back',h.st.done);await h.click(h.st.onward);await h.step(60);is('and on',!h.st.fighting);is('no complaints there',!h.errors.length,h.errors[0])},
 async champions(){
  const s=JSON.parse(await late(b,page,10)),tower=JSON.parse(fs.readFileSync(process.env.ALCHEMY_TRIAL ? process.env.ALCHEMY_TRIAL+'/tower.json' : new URL('../crates/arena_alchemy/tower.json',import.meta.url))).floors;
  const champion=i=>({team:tower[9][0].team,origin:{strategy:'player',wins:i,losses:0}});s.top=Array.from({length:40},(_,i)=>[champion(i+1)]);
  // On the last floor, against the last of them, with a team that cannot lose.
  Object.assign(s.run,{floor:50,wins:49,losses:0,spare:Math.floor(50/JSON.parse(fs.readFileSync(process.env.ALCHEMY_TRIAL ? process.env.ALCHEMY_TRIAL+'/content.json' : new URL('../crates/arena_alchemy/content.json',import.meta.url))).life_every)});s.run.opponent=champion(40);for(const u of s.run.team){u.p=9e6;u.hp=9e6}
  const h=await from(s);await h.step(60);is('a tower of 50 floors opens',h.st.floor===50,`floor ${h.st.floor}`);await h.click(h.st.start);for(let i=0;i<90&&!h.st.playing;i++)await h.step(2);
  await h.key('p');for(let i=0;i<900&&h.st.fighting;i++){if(i===3||h.st.done)await h.key('p');if(i===6)await h.click(h.st.skip);await h.step(10)}await h.step(600);const end=await saved(h);
  is('it is won',h.st.won);is('40 champions stay, the oldest leaves, the newest is on top',end.top.length===40&&end.top[0][0].origin.wins===2&&end.top[39][0].origin.wins===50,`${end.top.length}, ${end.top[0][0].origin.wins} to ${end.top.at(-1)[0].origin.wins}`);is('nothing is off the screen or covered',!h.st.bad?.length,JSON.stringify(h.st.bad?.slice(0,3)));
  await h.click(h.st.again);await h.step(60);is('and a new run begins',h.st.floor===1&&!h.st.over);is('no complaints',!h.errors.length,h.errors[0])},
 // A page of its own, with a real clock and the browser's real storage.
 async storage(){
  const c=await b.newContext({viewport:{width:1280,height:720}}),url=pathToFileURL(path.resolve(page)).href,p=await c.newPage();
  const ready=()=>p.waitForFunction(()=>globalThis.game?.frames>90,null,{timeout:60000}),deeds=()=>p.evaluate(()=>JSON.parse(game.saved).run);await p.goto(url);await ready();
  const fill=()=>p.evaluate(()=>{let n=0;for(const size of [1<<20,1<<16,1<<12,1<<8,1<<4,1])try{for(;;)localStorage.setItem('ballast'+n++,'x'.repeat(size))}catch{}});
  const roll=async()=>{await p.keyboard.press('r');await p.waitForTimeout(400)};
  await roll();const first=await deeds();await fill();
  // What is there may be replaced by something as short. A longer save does not fit.
  await p.evaluate(key=>localStorage.removeItem(key),storage);await fill();await roll();const full=await deeds();
  is('the storage is full',await p.evaluate(()=>{try{localStorage.setItem('more','x'.repeat(4000));return false}catch{return true}})&&!await p.evaluate(key=>localStorage.getItem(key),storage));
  await p.reload();await ready();await roll();const next=await deeds();is('the run survives a reload all the same',next.seed===full.seed&&next.gold===full.gold-1&&full.gold===first.gold-1,`gold ${first.gold}, ${full.gold}, ${next.gold}`);
  await p.evaluate(()=>{for(const k of Object.keys(localStorage))if(k.startsWith('ballast'))localStorage.removeItem(k)});await roll();const back=await deeds();await p.reload();await ready();
  is('with room again it moves back',await p.evaluate(key=>!!localStorage.getItem(key),storage)&&JSON.parse(await p.evaluate(key=>localStorage.getItem(key),storage)).run.gold===back.gold);await c.close()},
};
const test=([n,f])=>f().catch(e=>is(n,false,e.message.slice(0,300)));
if(process.env.ALCHEMY_TRIAL){
 // Keep independent WebGL pages from competing for GPU memory on large towers.
 for(const entry of Object.entries(all)){
  await test(entry);
  for(const context of b.contexts())await context.close();
 }
}else await Promise.all(Object.entries(all).map(test));
await b.close();console.log(bad.length?`${bad.length} wrong`:'all well');process.exit(bad.length?1:0);
