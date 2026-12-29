// Replay the native witness using only the actual shop controls.
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import {isDeepStrictEqual as same} from 'node:util';
import {launch,open} from '../hand.mjs';

const root=process.env.ALCHEMY_TRIAL;
const {seed,steps,rules_version}=JSON.parse(fs.readFileSync(path.join(root,'walk.json')));
const page=path.join(root,'out',process.argv[2]||'index.html');
const b=await launch();
try {
 const h=await open(b,{seed,page});
 await h.step(65);
 const saved=()=>h.p.evaluate(()=>JSON.parse(game.saved).run);
 const drag=async(from,to)=>{await h.drag(from,to);await h.drop();await h.step(80)};
 const offer=i=>h.offers().find(o=>o.home==='Offer('+i+')');
 const tile=k=>h.unit(h.st.merge).tiles.find(t=>t.key===String(k));
 const shots=n=>h.shot(path.join(root,n+'.png'));
 const hidden=()=>assert(!h.st.units.some(u=>u.home.startsWith('Foe')),'opponent in shop');
 let floor=0, events=0;
 for(const {action,after,fight} of steps){
   const kind=typeof action==='string'?action:Object.keys(action)[0], v=action[kind];
   console.log(h.st.floor,JSON.stringify(action));
   hidden();
   assert(h.st.legal.some(a=>same(a,action)),kind+' not offered');
   switch(kind){
     case 'Buy':
       await drag(offer(v.offer).at,[h.row().length?h.row()[0].at[0]-76:480,h.st.start[1]]);
       if(h.row().length===2){
         assert(!h.st.legal.some(a=>a.Fuse));
         await h.drag(h.place(0).at,()=>h.place(1).sky);
         assert(!h.st.open);
         await h.run(h.path([50,h.st.start[1]],14,1));await h.drop();await h.step(60);
       }
       break;
     case 'BuyAndStack':
       await drag(offer(v.offer).at,()=>h.place(v.into).sky);
       break;
     case 'Fuse':
       assert(h.row().every(u=>u.data.battles>0));
       await drag(h.place(v.from).at,()=>h.place(v.into).sky);
       assert(h.st.open);
       break;
     case 'SwapTrigger':
       await h.click(tile('r').at);await h.step(60);break;
     case 'MoveAbility': {
       const [x,y]=tile(v.key).at;
       await h.drag([x,y],[x+8,y-30],{hold:3});
       const i=h.st.tos.findIndex(p=>same(p,v.to));
       assert(i>=0,'missing arrow '+JSON.stringify(v.to));
       await h.run(h.path(h.st.places[i],18,1));
       await h.run(Array(8).fill([...h.at,1]));await h.drop();await h.step(75);
       break;
     }
     case 'Seal':
       await h.click(h.st.seal);await h.step(90);await shots('fusion');break;
     case 'StartFight': {
       floor++;
       await h.go(h.st.start);await h.step(35);hidden();
       await h.click(h.st.start);
       for(let i=0;i<60&&!h.st.playing;i++) await h.step(5);
       assert(h.st.playing);
       const trace=await h.p.evaluate(()=>game.trace);
       assert.deepEqual(trace,fight,'native vs WASM fight '+floor);
       events+=trace.events.length;
       if(floor===3){
         const child=trace.events.find(e=>e.type==='node'&&e.unit==='A1'&&e.parent>=0&&e.targets.length);
         assert(child);
         console.log('link',child.ability,child.from,child.a,child.targets);
       }
       for(let i=0;i<750&&h.st.fighting;i++){
         if(h.st.done){await h.key('p');await h.step(10);continue}
         if(floor!==3&&i===5) await h.click(h.st.skip);
         await h.step(10);
         if(floor===3 && i%5===0 && i<75) await shots('fight-'+i);
       }
       assert(!h.st.fighting);await h.step(145);break;
     }
     default: throw Error(kind);
   }
   assert.deepEqual(await saved(),after,kind+' saved state');
 }
 assert(h.st.over);
 await h.step(330);await shots('result');
 assert.deepEqual(h.errors,[]);
 console.log({rules_version,seed,floor,events,won:h.st.won});
} finally {await b.close()}
