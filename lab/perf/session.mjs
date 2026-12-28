import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu']}),w=+process.argv[3];
const p=await b.newPage({viewport:{width:w,height:Math.round(w*9/16)},deviceScaleFactor:2});await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7');await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});await p.waitForTimeout(2000);
const k=w/1280,N=+(process.argv[4]||2);const go=(x,y,n)=>p.mouse.move(x*k,y*k,{steps:n}),click=async(x,y)=>{await go(x,y,6);await p.mouse.down();await p.waitForTimeout(50);await p.mouse.up()};
const fps=async t=>{const a=await p.evaluate(()=>lab.frames);await p.waitForTimeout(1000);console.log(`width ${w}@2 ${t}: ${await p.evaluate(()=>lab.frames)-a} fps`)};
await fps('start');for(const to of [480,300]){await go(791,551,6);await p.mouse.down();await go(to,570,15);await p.mouse.up();await p.waitForTimeout(1300)}await fps('after 2 buys');
for(let i=0;i<N;i++){await click(640,547);await p.waitForTimeout(4500);await fps(`in fight ${i+1}`);await p.waitForFunction(()=>!lab.state.fighting,null,{timeout:25000}).catch(()=>{});await p.waitForTimeout(1200);await fps(`shop after fight ${i+1}`);for(const x of [250,480,600]){await go(x,390,5);await p.waitForTimeout(250)}}
const c=await p.context().newCDPSession(p);await c.send('Profiler.enable');await c.send('Profiler.start');const f0=await p.evaluate(()=>lab.frames);await p.waitForTimeout(1500);const f1=await p.evaluate(()=>lab.frames);const {profile:r}=await c.send('Profiler.stop');
const by={},n=new Map(r.nodes.map(x=>[x.id,x]));r.samples.forEach((s,i)=>{const f=n.get(s).callFrame.functionName||'(anon)';by[f]=(by[f]||0)+r.timeDeltas[i]/1000});
console.log(`width ${w}@2: ${((f1-f0)/3).toFixed(0)} fps, ms per frame by function:`);for(const[k,v]of Object.entries(by).sort((a,b)=>b[1]-a[1]).slice(0,9))console.log('  '+(v/(f1-f0)).toFixed(2)+'  '+k.slice(0,150));await b.close();
