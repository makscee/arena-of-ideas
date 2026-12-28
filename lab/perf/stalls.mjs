// node lab/perf/stalls.mjs PAGE [WIDTHxHEIGHT@SCALE] [TEAM.json] : every frame over 40 ms after loading and every large picture
// sent to the graphics card, while a real mouse hovers and drags in all three ways, fights and comes home.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';import fs from 'node:fs';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const size=process.argv[3]||'1728x972@2',[w,h,d]=size.split(/[x@]/).map(Number),z=w/1280,team=process.argv[4]?'&team='+encodeURIComponent(fs.readFileSync(process.argv[4],'utf8').trim()):'';
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu',`--force-device-scale-factor=${d}`,`--window-size=${w},${h}`]}),p=await(await b.newContext({viewport:null})).newPage();
await p.addInitScript(()=>{window.G={log:[],on:0,up:0,n:0};const P=WebGL2RenderingContext.prototype;for(const k of ['texSubImage2D','texImage2D']){const o=P[k];P[k]=function(...a){const s=a.find(x=>x&&x.byteLength);if(G.on&&s&&s.byteLength>1e6)G.up++;return o.apply(this,a)}}
 const r=requestAnimationFrame.bind(window);let l=0;window.requestAnimationFrame=f=>r(t=>{const u=G.up,a=performance.now();f(t);const e=performance.now()-a;G.n++;if(G.on&&(e>40||a-l>60||G.up>u))G.log.push(`${G.at} ${((a-G.t0)/1000).toFixed(2)} s: gap ${(a-l).toFixed(0)}, script ${e.toFixed(0)} ms, uploads ${G.up-u}`);l=a})});
await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7'+team);await p.waitForFunction(()=>lab.frames>5&&lab.state,null,{timeout:60000});await p.waitForTimeout(1500);
const st=()=>p.evaluate(()=>lab.state),at=s=>p.evaluate(s=>{G.at=s;G.on=1;G.t0??=performance.now()},s),go=(q,s=6)=>p.mouse.move(q[0]*z,q[1]*z,{steps:s});
for(const way of['1','2','3']){await at('way '+way);await p.keyboard.press(way);let v=await st();
 for(const u of v.units)for(const t of u.tiles){await go(t.at,3);await p.waitForTimeout(40)}
 v=await st();const o=v.units.find(u=>u.home.startsWith('Offer')),row=v.units.filter(u=>u.home.startsWith('Row'));
 for(const u of row.slice(0,2)){const t=u.tiles.find(t=>t.key!=='t');await go(t.at);await p.mouse.down();for(const q of [[t.at[0]+60,t.at[1]-40],...((await st()).places||[]).slice(0,4)])await go(q,8);await go(t.at,8);await p.mouse.up();await p.waitForTimeout(150)}
 if(o){await go(o.at);await p.mouse.down();for(const u of row)await go([u.at[0],u.at[1]-160],10);await go([o.at[0],o.at[1]],10);await p.mouse.up();await p.waitForTimeout(300)}}
await at('fight');await go([640,547]);await p.mouse.down();await p.waitForTimeout(50);await p.mouse.up();await p.waitForTimeout(500);await p.waitForFunction(()=>lab.state.fighting,null,{timeout:9000}).catch(()=>console.log('no fight'));
await p.waitForTimeout(12000);await at('home');for(let i=0;i<3&&(await st()).fighting;i++){await p.mouse.click(640*z,300*z);await p.waitForTimeout(600)}await p.waitForTimeout(2500);
const r=await p.evaluate(()=>({n:G.n,up:G.up,log:G.log,f:lab.state.fighting}));console.log(size,'frames',r.n,'large uploads',r.up,'long frames',r.log.length,'home again',!r.f);r.log.slice(0,20).forEach(x=>console.log(' ',x));await b.close();
