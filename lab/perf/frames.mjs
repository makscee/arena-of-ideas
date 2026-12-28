// node lab/perf/frames.mjs PAGE [WIDTHxHEIGHT@SCALE ...]
// Frame gaps and work per frame: loading and two buys, an idle table, dragging, then a full table.
// Every size gets its own browser with a true screen scale. An emulated one reports the wrong number of real pixels.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const q=(a,p)=>{a=[...a].sort((x,y)=>x-y);return a.length?+a[Math.floor((a.length-1)*p)].toFixed(1):null};
const sizes=process.argv.slice(3).length?process.argv.slice(3):['1280x720@1','1728x972@2','2560x1440@2'];
for(const size of sizes){const[w,h,d]=size.split(/[x@]/).map(Number);
 const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu','--disable-frame-rate-limit','--disable-gpu-vsync',`--force-device-scale-factor=${d}`,`--window-size=${w},${h}`]});
 const p=await(await b.newContext({viewport:null})).newPage();
 await p.addInitScript(()=>{const r=requestAnimationFrame.bind(window);window.P={gap:[],cpu:[],last:0};window.requestAnimationFrame=f=>r(t=>{const a=performance.now();f(t);const z=performance.now();P.cpu.push(z-a);if(P.last)P.gap.push(a-P.last);P.last=a})});
 await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7');await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});await p.waitForTimeout(1500);
 const real=await p.evaluate(()=>{const c=document.querySelector('canvas');return[innerWidth,innerHeight,devicePixelRatio,c.width,c.height]}),k=real[0]/1280;console.log(`${size}: window ${real[0]}x${real[1]} scale ${real[2]}, picture ${real[3]}x${real[4]}`);
 const go=(x,y,s)=>p.mouse.move(x*k,y*k,{steps:s});
 const take=async n=>{const r=await p.evaluate(()=>{const o={gap:P.gap,cpu:P.cpu};P.gap=[];P.cpu=[];return o});console.log(`  ${n}: frames ${r.cpu.length} | gap median ${q(r.gap,.5)} p95 ${q(r.gap,.95)} worst ${q(r.gap,1)} | cpu median ${q(r.cpu,.5)} p95 ${q(r.cpu,.95)} worst ${q(r.cpu,1)} ms`)};
 await take('load');
 for(const[x,to]of[[791,480],[962,300]]){await go(x,551,8);await p.mouse.down();await go(to,570,20);await p.mouse.up();await p.waitForTimeout(1200)}
 await take('two buys');await p.waitForTimeout(2000);await take('idle');
 await go(791,551,5);await p.mouse.down();const end=Date.now()+3000;let i=0;while(Date.now()<end){await go(500+300*Math.cos(i),380+120*Math.sin(i),4);i+=.3}await take('dragging');await p.mouse.up();
 if(process.env.SHOT)await p.screenshot({path:`${process.env.SHOT}-${w}.png`});await b.close()}
