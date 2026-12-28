// Plays whole runs through the mouse: node alchemy/play.mjs [seed] [run.json] [--fast]
// Every action has to really happen, nothing may be off screen or under something else, and the page may not complain.
// What the hand did is written to run.json, so the same run can be filmed (alchemy/record.mjs).
import fs from 'node:fs';import {pathToFileURL} from 'node:url';import {launch,open} from './hand.mjs';
const kind=a=>typeof a==='string'?a:Object.keys(a)[0],arg=a=>Object.values(a)[0];
/** `look(name)` is called at moments worth a picture. */
export async function play(browser,{seed=1,page,fast=true,floors=99,look:see=async()=>{},hash=''}={}){
 const h=await open(browser,{seed,page,hash}),look=n=>see(n,h),out={seed,did:{},faults:[],floors:[]};
 const fault=s=>{if(out.faults.length<20)out.faults.push(`floor ${h.st.floor}: ${s}`)};
 const legal=k=>h.st.legal.filter(a=>kind(a)===k).map(a=>typeof a==='string'?a:arg(a));
 const check=w=>{for(const b of h.st.bad||[])if(!b.startsWith('thing'))fault(`${w}: ${b}`)};
 const wait=n=>h.step(fast?Math.min(n,30):n);
 // Does something with the hand and looks whether the rules saw it.
 const did=async(name,f)=>{const was=h.st.log;await f();if(h.st.log<=was)await h.step(3);if(h.st.log<=was){fault(`${name} did not happen (aim ${h.st.aim}, gold ${h.st.gold})`);return false}out.did[name]=(out.did[name]||0)+1;return true};
 const worth=u=>u.p+u.hp+u.nodes.reduce((s,n)=>s+n.level*3,0);
 const mean=u=>Math.min(...h.row().map(x=>worth(x.data)))===worth(u.data);
 await h.step(50);if(fast)await h.key('s');await look('shop');
 while(!h.st.over&&h.st.floor<=floors&&out.faults.length<8){
  for(let guard=0;guard<30&&!h.st.over;guard++){
   check('shop');
   if(h.st.open){
    await look('open');const m=h.unit(h.st.merge);
    // Turn an ability around, then try the other trigger, then seal.
    const mv=legal('MoveAbility');
    if(mv.length&&!out.did.move){const k=String(mv[0].key),x=m.tiles.find(t=>t.key===k);await h.drag(x.at,[x.at[0]+8,x.at[1]-30],{hold:2});const here=h.st.places||[];const far=here.filter(p=>Math.hypot(p[0]-x.at[0],p[1]-x.at[1])>50)[0];if(far){await h.run(h.path(far,14,1));await h.run(Array(6).fill([...h.at,1]));await look('move');await did('move',()=>h.drop())}else await h.drop();await wait(30)}
    const r=h.unit(h.st.merge).tiles.find(t=>t.key==='r');
    if(r&&legal('SwapTrigger').length&&(out.did.swap||0)<=(out.did.fuse||0)/2){await did('swap',()=>h.click(r.at));await wait(40);await look('swapped')}
    if(!await did('seal',()=>h.click(h.st.seal)))break;await wait(70);await look('sealed');continue}
   const row=h.row(),offers=h.offers();
   const st=[...legal('Stack').map(a=>['Stack',row[a.from],row[a.into]]),...legal('BuyAndStack').map(a=>['BuyAndStack',offers.find(o=>o.home===`Offer(${a.offer})`),row[a.into]])][0];
   if(st){await h.drag(st[1].at,()=>h.unit(st[2].id).sky);await look('stack');await did('stack',()=>h.drop());await wait(50);await look('stacked');continue}
   const fu=legal('Fuse').filter(a=>row[a.into].data.nodes.length+row[a.from].data.nodes.length<=4);
   if(fu.length&&row.length>=4){const a=fu.sort((x,y)=>worth(row[y.into].data)-worth(row[x.into].data))[0];await h.drag(row[a.from].at,()=>h.unit(row[a.into].id).sky);await look('fuse');await did('fuse',()=>h.drop());await h.step(60);for(let i=0;i<8&&!h.st.open;i++)await h.step(10);continue}
   const buy=legal('Buy');
   if(buy.length){const best=buy.filter(b=>b.place===0).sort((a,b)=>worth(offers.find(o=>o.home===`Offer(${b.offer})`).data)-worth(offers.find(o=>o.home===`Offer(${a.offer})`).data))[0],o=offers.find(o=>o.home===`Offer(${best.offer})`);
    const x=row.length?Math.min(...row.map(u=>u.at[0]))-60:480;await h.drag(o.at,[Math.max(40,x),h.st.start[1]]);await look('buy');await did('buy',()=>h.drop());await wait(40);continue}
   if(legal('Reorder').length&&!out.did.reorder&&row.length>2){await h.drag(row[0].at,[row.at(-1).at[0]+30,row[0].at[1]]);await did('reorder',()=>h.drop());await wait(30);continue}
   if(row.length===5&&!fu.length&&h.st.gold>=5&&(out.did.sell||0)<h.st.floor){const u=row.find(mean);await h.drag(u.at,h.st.coins);await look('sell');await did('sell',()=>h.drop());await wait(30);continue}
   if(legal('Freeze').length&&h.st.gold<3&&!offers.some(o=>o.frozen)&&(out.did.freeze||0)<4){await did('freeze',()=>h.click(offers[0].at));await wait(20);await look('frozen');continue}
   if(h.st.gold>=4&&legal('Reroll').length){await did('reroll',()=>h.click(h.st.roll));await wait(50);continue}
   break}
  if(!h.row().length){fault('an empty team');break}
  // Who is next?
  if(!fast||h.st.floor%3===1){await h.go(h.st.start);await h.step(26);await look('peek');const f=h.st.units.find(u=>u.there&&u.home.startsWith('Foe'));if(!f)fault('no enemy to see');else{await h.go(f.at);await wait(30);await look('foe');if(!h.st.units.some(u=>u.there&&u.home.startsWith('Foe')))fault('the enemy left under the hand')}}
  const floor=h.st.floor,lives=h.st.lives;await did('fight',()=>h.click(h.st.start));
  for(let i=0;i<40&&h.st.fighting&&!h.st.playing;i++)await h.step(6);
  await look('fight');const end=h.st.end;let n=0;while(h.st.fighting&&n++<3000){if(!h.st.playing)break;await h.step(20);if(n===8){await look('battle');if(fast&&h.st.fighting)await h.click([1202,703],8)}if(h.st.fighting)for(const b of h.st.bad||[])fault(`fight: ${b}`)}
  if(h.st.fighting)fault('the fight does not end');
  out.floors.push({floor,end:+end?.toFixed(1),won:h.st.lives===lives,team:h.row().map(u=>u.data.nodes.length),record:h.st.record});
  await h.step(125);await look('home')}
 if(h.st.over){await h.step(600);check("end");await look('end');out.end={won:h.st.won,floor:h.st.floor,record:h.st.record};
  await h.click(h.st.again);await h.step(60);if(h.st.over||h.st.gold!==6||h.st.floor!==1)fault('no new run');else out.did.again=1;await look('again')}
 out.errors=h.errors;out.frames=h.frame;out.events=h.events;out.keys=h.keys;await h.p.close();return out}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href){const a=process.argv.slice(2).filter(x=>!x.startsWith('--')),page=process.argv.find(x=>x.startsWith('--page='))?.slice(7),b=await launch(),o=await play(b,{page,seed:+(a[0]||1),fast:process.argv.includes('--fast')});
 const {events,keys,...rest}=o;console.log(JSON.stringify(rest));if(a[1])fs.writeFileSync(a[1],JSON.stringify({seed:o.seed,frames:o.frames,events,keys}));await b.close()}
