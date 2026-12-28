// node lab/perf/browsers.mjs PAGE zen|chrome [TEAM]: serves PAGE with a self-playing script, opens the browser hidden, prints what the page measured.
// Zen starts itself again on a new profile, so it is closed by its profile folder, never by name.
import http from 'node:http';import fs from 'node:fs';import {spawn,spawnSync} from 'node:child_process';
const [,,page,which]=process.argv,W=1440,H=810;
const probe=`<script>{const r=requestAnimationFrame.bind(window),P={gap:[],cpu:[],last:0};window.requestAnimationFrame=f=>r(t=>{const a=performance.now();f(t);P.cpu.push(performance.now()-a);if(P.last)P.gap.push(a-P.last);P.last=a});
const wait=m=>new Promise(o=>setTimeout(o,m)),q=(a,p)=>{a=[...a].sort((x,y)=>x-y);return +(a[Math.floor((a.length-1)*p)]||0).toFixed(1)},out=[];let last=[0,0];
const ev=(n,x,y,b)=>{const c=document.getElementById('stage').getBoundingClientRect();dispatchEvent(new PointerEvent(n,{clientX:c.left+x*c.width/1280,clientY:c.top+y*c.height/720,buttons:b,button:0,pointerId:1,bubbles:true}));last=[x,y]};
const go=async(x,y,b,ms)=>{const[a,z]=last,t0=performance.now();for(let t;(t=(performance.now()-t0)/ms)<1;){ev('pointermove',a+(x-a)*t,z+(y-z)*t,b);await wait(8)}ev('pointermove',x,y,b)};
const take=n=>{out.push(n+': '+Math.round(1000*P.gap.length/P.gap.reduce((s,x)=>s+x,0))+' fps, gap median '+q(P.gap,.5)+' p95 '+q(P.gap,.95)+' worst '+q(P.gap,1)+', script median '+q(P.cpu,.5)+' p95 '+q(P.cpu,.95));P.gap=[];P.cpu=[]};
(async()=>{while(!(window.lab&&lab.frames>5))await wait(100);await wait(2500);P.gap=[];P.cpu=[];await wait(1500);take('start');
for(const[x,to]of[[791,480],[962,300]]){await go(x,551,0,200);ev('pointerdown',x,551,1);await go(to,570,1,500);ev('pointerup',to,570,0);await wait(1200)}take('buying');await wait(2000);take('idle, 2 units');
await go(791,551,0,200);ev('pointerdown',791,551,1);for(let i=0;i<8;i++)await go(500+250*Math.cos(i),380+120*Math.sin(i),1,400);take('dragging');await go(1000,300,1,200);ev('pointerup',1000,300,0);await wait(1200);
ev('pointermove',640,547,0);ev('pointerdown',640,547,1);await wait(60);ev('pointerup',640,547,0);P.gap=[];P.cpu=[];await wait(6000);take('fight');
const g=document.createElement('canvas').getContext('webgl2'),e=g&&g.getExtension('WEBGL_debug_renderer_info');out.unshift(navigator.userAgent.split(' ').slice(-2).join(' ')+' '+innerWidth+'x'+innerHeight+'@'+devicePixelRatio+' '+(g?g.getParameter(e?e.UNMASKED_RENDERER_WEBGL:g.RENDERER):'no webgl2'));
fetch('/done',{method:'POST',body:out.join('\\n')})})().catch(e=>fetch('/done',{method:'POST',body:'FAILED '+e}))}</script>`;
const html=fs.readFileSync(page,'utf8').replace('<div id="stage">',()=>probe+'<div id="stage">');let kid;const prof=fs.mkdtempSync('prof-');
const end=m=>{console.log(m);kid&&kid.kill();spawnSync('pkill',['-f',process.cwd()+'/'+prof]);s.close();setTimeout(()=>{fs.rmSync(prof,{recursive:true,force:true});process.exit()},1500)};
const s=http.createServer((r,w)=>{if(r.url==='/done'){let b='';r.on('data',d=>b+=d);r.on('end',()=>{w.end();end(b)});return}w.writeHead(200,{'Content-Type':'text/html; charset=utf-8'});w.end(html)}).listen(0,'127.0.0.1',()=>{const u='http://127.0.0.1:'+s.address().port+'/play.html#seed=7'+(process.argv[4]?'&team='+process.argv[4]:'');
 if(which==='zen'){fs.writeFileSync(prof+'/user.js','user_pref("layout.css.devPixelsPerPx","2.0");user_pref("browser.shell.checkDefaultBrowser",false);user_pref("app.update.enabled",false);user_pref("datareporting.policy.dataSubmissionEnabled",false);');kid=spawn('/Applications/Zen.app/Contents/MacOS/zen',['--headless','--no-remote','--profile',process.cwd()+'/'+prof,`--window-size=${W},${H}`,u],{stdio:'ignore',env:{...process.env,MOZ_HEADLESS_WIDTH:String(W),MOZ_HEADLESS_HEIGHT:String(H)}})}
 else kid=spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--use-angle=metal','--enable-gpu','--force-device-scale-factor=2',`--window-size=${W},${H}`,`--user-data-dir=${process.cwd()}/${prof}`,'--no-first-run',u],{stdio:'ignore'})});
setTimeout(()=>end('TIMED OUT '+which),50000);
