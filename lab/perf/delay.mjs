// node lab/perf/delay.mjs PAGE [WIDTHxHEIGHT@SCALE ...]
// From a mouse move to the picture: hold a unit still, jump 130 px, and watch where it is drawn, frame by frame.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const sizes=process.argv.slice(3).length?process.argv.slice(3):['1280x720@1','1728x972@2'];
const med=a=>[...a].sort((x,y)=>x-y)[a.length>>1];
for(const size of sizes){const[w,h,d]=size.split(/[x@]/).map(Number);
 const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu','--disable-frame-rate-limit','--disable-gpu-vsync',`--force-device-scale-factor=${d}`,`--window-size=${w},${h}`]});
 const p=await(await b.newContext({viewport:null})).newPage();
 await p.addInitScript(()=>{const r=requestAnimationFrame.bind(window);window.D={on:false,at:[],t0:0};
  window.requestAnimationFrame=f=>r(t=>{f(t);if(D.on&&window.lab?.state?.held){const id=/"([^"]+)"/.exec(lab.state.held)?.[1],u=lab.state.units.find(u=>u.id===id);if(u)D.at.push([performance.now()-D.t0,u.at[0],u.at[1]])}});
  addEventListener('pointermove',()=>{if(D.arm){D.arm=false;D.t0=performance.now();D.at=[];D.on=true}},true)});
 await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7');await p.waitForFunction(()=>lab.frames>5&&lab.state,null,{timeout:60000});await p.waitForTimeout(1800);
 const k=w/1280,go=(x,y,s=1)=>p.mouse.move(x*k,y*k,{steps:s});await go(791,551,6);await p.mouse.down();await go(900,250,10);await p.waitForTimeout(700);
 const half=[],full=[];let x=900;for(let i=0;i<8;i++){x=x===900?1030:900;await p.evaluate(()=>{D.arm=true});await go(x,250);await p.waitForTimeout(700);
  const a=await p.evaluate(()=>{D.on=false;return D.at}),end=a.at(-1)[1],from=a[0][1],near=f=>a.findIndex((q,j)=>a.slice(j).every(q=>Math.abs(q[1]-end)<=f));const span=130;
  half.push(a[near(span/2)][0]);full.push(a[near(4)][0])}
 console.log(size,`half way after ${med(half).toFixed(0)} ms, there (4 px) after ${med(full).toFixed(0)} ms`);await b.close()}
