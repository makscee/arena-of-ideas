// node lab/check/drive.mjs : a real mouse goes through everything once and checks what the rules say about it, how many words
// are on screen, that no text covers another, and that nothing moves while a place is looked for.
// Every kind of trigger and ability is hovered, one of each is moved to every place it offers, then buy, fuse, swap, seal, fight, home.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';import path from 'node:path';
const require=createRequire(import.meta.url),{chromium}=require('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright'),S=require('../rules/shop.js'),E=require('../rules/engine.js');
const page=pathToFileURL(path.resolve('lab/out/index.html')).href,T=Object.keys(E.TRIG),A=Object.keys(E.ABIL),out=[],bad=[];
const units=A.map((a,i)=>S.make('k'+i,S.roll(1).looks[0]&&heroOf(a),2,5,T[i%T.length],a));function heroOf(a){for(let s=1;;s++){const u=S.roll(s);if(u.nodes[0].ability===a)return u.looks[0]}}
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu']});
const open=async team=>{const p=await b.newPage({viewport:{width:1280,height:720}});p.on('console',m=>{if(m.type()==='error'||/panick/.test(m.text()))bad.push(m.text().slice(0,300))});p.on('pageerror',e=>bad.push(e.message));
 await p.goto(page+'#play&seed=11&team='+encodeURIComponent(JSON.stringify(team)));await p.waitForFunction(()=>lab.frames>5&&lab.state,null,{timeout:60000});await rest(p,1600);const s=await st(p);if(words(s).length)bad.push('words at rest: '+words(s));return p};
// Waits are in drawn frames as well as in time, so a busy machine does not fail the page.
const rest=async(p,ms,n=Math.ceil(ms/17)+1)=>{const f=await p.evaluate(()=>lab.frames);await p.waitForTimeout(ms);await p.waitForFunction(([f,n])=>lab.frames>=f+n,[f,n],{polling:10})};
const st=async p=>{await rest(p,40);return p.evaluate(()=>lab.state)},find=(s,i)=>s.units.find(u=>u.id===i),go=(p,q,n=4)=>p.mouse.move(q[0],q[1],{steps:n}),row=s=>s.units.filter(u=>u.home.startsWith('Row')),off=s=>s.units.filter(u=>u.home.startsWith('Offer'));
const words=s=>s.said.filter(x=>/[a-z]/i.test(x)).join(' ').split(/\s+/).filter(Boolean),over=(s,n)=>s.bad.forEach(x=>bad.push(n+': '+x));
let hovered=0,moved=0,most=0;
const join=(...i)=>i.map(k=>units[k]).reduce((a,b)=>S.fuse(a,b,a.trigger)||a),fused=n=>[join(0+n,3,7),join(5+n,9,0),join(12,1+n,8)].map((u,i)=>({...u,id:'f'+i}));
const places=Promise.all([units.slice(0,5),units.slice(5,10),units.slice(10),...fused(0).map(u=>[u]),...fused(1).map(u=>[u])].map(async team=>{const p=await open(team);let s=await st(p);
 for(const u of [...row(s),...off(s)])for(const t of u.tiles){await go(p,t.at);await rest(p,120);const v=await st(p),w=words(v);hovered++;most=Math.max(most,w.length);if(w.length>12||w.length<3)bad.push(`${u.id} ${t.key}: ${w.length} words, ${w.join(' ')}`);over(v,'hover '+u.data.trigger+' '+u.data.nodes[0].ability)}
 for(const u of row(s).slice(0,3))for(const key of u.tiles.filter(t=>t.key!=='t').map(t=>t.key)){let n=1;
  for(let i=0;i<n;i++){s=await st(p);const at=find(s,u.id).tiles.find(t=>t.key===key).at;await go(p,at);await p.mouse.down();await go(p,[at[0]+44,at[1]-34],3);await rest(p,i?420:700);s=await st(p);if(!s.places?.length){bad.push('no places '+u.id);await p.mouse.up();break}
   n=s.places.length;const say=s.whom[i];await go(p,s.places[i],5);await rest(p,260);{const v=await st(p);over({bad:v.bad.filter(x=>!x.startsWith('off '+find(s,u.id).data.nodes.find(n=>n.key===key).ability+' '))},'place '+say);for(const x of find(s,u.id).tiles)if(x.key!==key){const y=find(v,u.id).tiles.find(z=>z.key===x.key);if(Math.hypot(x.at[0]-y.at[0],x.at[1]-y.at[1])>9)bad.push('moved while aiming: '+x.key)}}await p.mouse.up();await rest(p,260);s=await st(p);const now=find(s,u.id).data.nodes.find(x=>x.key===key).whom;moved++;if(now!==say)bad.push(`${u.id} place ${i}: said ${say}, is ${now}`)}}
 await p.close()}));
const p=await open(units.slice(0,2));let s=await st(p);
const step=async(n,ok)=>{for(let i=0;i<60;i++){s=await st(p);if(ok(s)){out.push(n);return true}await rest(p,60)}bad.push('failed: '+n);return false};
const free=()=>off(s).find(o=>row(s).some(r=>S.canFuse(r.data,o.data)&&r.data.trigger!==o.data.trigger));
let o=off(s)[0];await go(p,o.at);await p.mouse.down();await go(p,[300,500],10);await p.mouse.up();await step('buy',s=>row(s).length===3);await step('new offers',s=>off(s).length===3&&!s.deal);await rest(p,700);s=await st(p);
for(let i=0;i<12&&!free();i++){await go(p,s.roll);await p.mouse.down();await p.mouse.up();await rest(p,800);s=await st(p)}
o=free();const host=row(s).find(r=>S.canFuse(r.data,o.data)&&r.data.trigger!==o.data.trigger),mid=[host.at[0],host.tiles.reduce((a,t)=>a+t.at[1],0)/host.tiles.length];
await go(p,o.at);await p.mouse.down();await go(p,mid,14);await rest(p,250);await p.mouse.up();
// Before the whirl is over.
await step('fuse',s=>s.merge);await step('open',s=>s.open);const was=find(s,host.id).data.trigger;await rest(p,500);s=await st(p);await go(p,find(s,host.id).tiles.find(t=>t.key==='r').at);await p.mouse.down();await p.mouse.up();
await step('swap',s=>find(s,host.id).data.trigger!==was);await go(p,s.seal);await p.mouse.down();await p.mouse.up();await step('seal',s=>!s.merge);
await rest(p,300);await go(p,s.start);await p.mouse.down();await p.mouse.up();await step('fight',s=>s.fighting);await rest(p,1700);await p.mouse.click(640,520);await step('pause',s=>s.paused);{const q=s.bad.filter(x=>/^thing A1 0 /.test(x))[0].split(' ')[3].split(',').map(Number);await go(p,q);await step('card in the fight',s=>s.bad.some(x=>/^card .*names \w/.test(x)))}await p.mouse.click(640,520);await step('on',s=>!s.paused);await p.mouse.click(1202,703);await rest(p,150);await p.mouse.click(700,200);await step('home',s=>!s.fighting&&!s.fight&&row(s).length===3);
await step('offers again',s=>off(s).length===3);await places;
console.log(`${hovered} hovers, at most ${most} words, ${moved} moves, ${out.join(', ')}`,bad.length?'\nBAD '+[...new Set(bad)].slice(0,8).join('\nBAD '):'ok');await b.close();process.exit(bad.length?1:0);
