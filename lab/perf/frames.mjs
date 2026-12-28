// node perf.mjs PAGE  -> frame gaps and CPU work per frame, small window and full Retina window, idle table then dragging
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu','--disable-frame-rate-limit','--disable-gpu-vsync']});
const q=(a,p)=>{a=[...a].sort((x,y)=>x-y);return a.length?+a[Math.floor((a.length-1)*p)].toFixed(1):null};
for(const[w,h,d]of[[1280,720,1],[1728,972,2],[2560,1440,2]]){
 const p=await b.newPage({viewport:{width:w,height:h},deviceScaleFactor:d});
 await p.addInitScript(()=>{const r=requestAnimationFrame.bind(window);window.P={gap:[],cpu:[],last:0};window.requestAnimationFrame=f=>r(t=>{const a=performance.now();f(t);const z=performance.now();P.cpu.push(z-a);if(P.last)P.gap.push(a-P.last);P.last=a})});
 await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7');await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});await p.waitForTimeout(2000);
 const k=w/1280,go=(x,y,s)=>p.mouse.move(x*k,y*k,{steps:s});
 const take=async n=>{const r=await p.evaluate(()=>{const o={gap:P.gap,cpu:P.cpu};P.gap=[];P.cpu=[];return o});console.log(`${w}x${h}@${d} ${n}: frames ${r.cpu.length} | gap median ${q(r.gap,.5)} p95 ${q(r.gap,.95)} worst ${q(r.gap,1)} | cpu median ${q(r.cpu,.5)} p95 ${q(r.cpu,.95)} worst ${q(r.cpu,1)} ms`)};
 for(const[x,to]of[[791,480],[962,300]]){await go(x,551,8);await p.mouse.down();await go(to,570,20);await p.mouse.up();await p.waitForTimeout(1500)}
 await take('load+buy');await p.waitForTimeout(3000);await take('idle');
 await go(791,551,5);await p.mouse.down();const end=Date.now()+4000;let i=0;while(Date.now()<end){await go(500+300*Math.cos(i),380+120*Math.sin(i),4);i+=.3}await take('dragging');await p.mouse.up();await p.close()}
await b.close();
