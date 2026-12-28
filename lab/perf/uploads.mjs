// node lab/perf/uploads.mjs PAGE [WIDTHxHEIGHT@SCALE ...]
// What a frame sends to the graphics card as pictures, and when the longest frames of the first seconds happen.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const sizes=process.argv.slice(3).length?process.argv.slice(3):['1280x720@1','1728x972@2','2560x1440@2'];
for(const size of sizes){const[w,h,d]=size.split(/[x@]/).map(Number);
 const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu',`--force-device-scale-factor=${d}`,`--window-size=${w},${h}`]});
 const p=await(await b.newContext({viewport:null})).newPage();
 await p.addInitScript(()=>{const U=window.U={n:0,px:0,full:0,max:0,long:[],f:0};const G=WebGL2RenderingContext.prototype;
  const s=G.texSubImage2D;G.texSubImage2D=function(...a){const w=a[4],h=a[5];U.n++;if(typeof w==='number'&&typeof h==='number'){U.px+=w*h;U.max=Math.max(U.max,w*h);if(h>=512)U.full++}return s.apply(this,a)};
  const r=requestAnimationFrame.bind(window);window.requestAnimationFrame=f=>r(t=>{const a=performance.now();f(t);const z=performance.now()-a;U.f++;if(z>40)U.long.push(`frame ${U.f} at ${(a/1000).toFixed(2)}s: ${z.toFixed(0)} ms`)})});
 await p.goto(pathToFileURL(process.argv[2]).href+'#play&seed=7');await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});await p.waitForTimeout(1500);
 const k=w/1280;for(const[x,to]of[[791,480],[962,300]]){await p.mouse.move(x*k,551*k,{steps:8});await p.mouse.down();await p.mouse.move(to*k,570*k,{steps:20});await p.mouse.up();await p.waitForTimeout(1200)}
 const long=await p.evaluate(()=>{const l=U.long;Object.assign(U,{n:0,px:0,full:0,max:0,f:0});return l});await p.waitForTimeout(2000);
 console.log(size,await p.evaluate(()=>`idle: ${(U.n/U.f).toFixed(2)} uploads a frame, ${(U.px/U.f/1e6).toFixed(2)} megapixels, largest ${(U.max/1e6).toFixed(2)}, ${U.f} frames in 2 s`),'| long frames:',long.slice(0,6).join('; ')+(long.length>6?` … ${long.length}`:''));await b.close()}
