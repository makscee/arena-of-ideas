// node lab/perf/profile.mjs PAGE [TEAM.json] : which functions a frame's script time goes to, at laptop size with a true 2x screen.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';import fs from 'node:fs';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu','--force-device-scale-factor=2','--window-size=1440,810']}),p=await(await b.newContext({viewport:null})).newPage();
await p.addInitScript(()=>{const r=requestAnimationFrame.bind(window);window.C=[];window.requestAnimationFrame=f=>r(t=>{const a=performance.now();f(t);C.push(performance.now()-a)})
 window.V={n:0,b:0};const G=WebGL2RenderingContext.prototype;for(const k of['bufferSubData','bufferData']){const o=G[k];G[k]=function(...a){V.n++;V.b+=a[4]||a[2]?.byteLength||0;return o.apply(this,a)}}for(const k of['drawElements','drawElementsInstanced','drawArrays','drawArraysInstanced']){const o=G[k];G[k]=function(...a){V.d=(V.d||0)+1;return o.apply(this,a)}}});
const team=process.argv[3]?'&team='+encodeURIComponent(fs.readFileSync(process.argv[3],'utf8')):'';
await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7'+team);await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});await p.waitForTimeout(3000);
const c=await p.context().newCDPSession(p);await c.send('Profiler.enable');await c.send('Profiler.setSamplingInterval',{interval:200});await p.evaluate(()=>{C=[];V={n:0,b:0,d:0}});await c.send('Profiler.start');await p.waitForTimeout(4000);const {profile:r}=await c.send('Profiler.stop');
const {C:cpu,V:v}=await p.evaluate(()=>({C,V})),N=cpu.length;cpu.sort((x,y)=>x-y);
const by={},n=new Map(r.nodes.map(x=>[x.id,x]));r.samples.forEach((s,i)=>{const f=n.get(s).callFrame.functionName||'(anon)';by[f]=(by[f]||0)+r.timeDeltas[i]/1000});
console.log(`${N} frames, script median ${cpu[N>>1].toFixed(2)} ms, ${(v.b/N/1024).toFixed(0)} KB in ${(v.n/N).toFixed(0)} buffer writes, ${(v.d/N).toFixed(0)} draws a frame`);
for(const[k,t]of Object.entries(by).sort((a,b)=>b[1]-a[1]).slice(0,+(process.argv[4]||32)))console.log('  '+(t/N).toFixed(3)+'  '+k.slice(0,130));await b.close();
