// A hand for the page: opens it with the clock held, moves the pointer along human paths, and reads `game.state()`.
// Everything goes through the page's own pointer handling, so what it does can be written down and filmed again.
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';import fs from 'node:fs';import path from 'node:path';
// Any installed Playwright will do: PLAYWRIGHT=path/to/node_modules/playwright.
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT||'playwright');
export const launch=()=>chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu']});
export async function open(browser,{seed=1,page='alchemy/out/index.html',size=[1280,720],scale=1,hash=''}={}){
 const p=await browser.newPage({viewport:{width:size[0],height:size[1]},deviceScaleFactor:scale}),errors=[];
 p.on('console',m=>{if(m.type()==='error'||/panick/.test(m.text()))errors.push(m.text().slice(0,400))});p.on('pageerror',e=>errors.push(e.message));
 await p.goto(pathToFileURL(path.resolve(page)).href+`#seed=${seed}&hold${hash}`);await p.waitForFunction(()=>game.frames>0,null,{timeout:60000,polling:50});
 const h={p,errors,frame:0,at:[640,300],events:[],keys:[],
  // Every frame of the script is one call, so nothing depends on how fast this machine is.
  // Half a second at most in one go: between two calls the browser frees what the last pictures used.
  async step(n=1){h.frame+=n;do{const k=Math.min(n,30);n-=k;h.st=await p.evaluate(n=>{game.step(n);return game.state()},k)}while(n>0);return h.st},
  /** A list of [x,y,down], one a frame. */
  async run(list){list.forEach((e,i)=>h.events.push([h.frame+i,...e.map(v=>Math.round(v*10)/10)]));h.frame+=list.length;h.at=list.at(-1).slice(0,2);return h.st=await p.evaluate(l=>{for(const e of l){game.hand(...e);game.step()}return game.state()},list)},
  path(to,n,down){const [x,y]=h.at,d=Math.hypot(to[0]-x,to[1]-y);n??=Math.max(4,Math.round(8+d/38));const bow=[(to[1]-y)*.07,(x-to[0])*.07];return Array.from({length:n},(_,i)=>{const u=(i+1)/n,s=u*u*u*(u*(6*u-15)+10),b=Math.sin(s*Math.PI);return[x+(to[0]-x)*s+bow[0]*b,y+(to[1]-y)*s+bow[1]*b,down?1:0]})},
  go(to,n){return h.run(h.path(to,n,0))},
  async click(to,n){if(to)await h.go(to,n);await h.run([[...h.at,0],[...h.at,1],[...h.at,1],[...h.at,1],[...h.at,0]]);return h.st},
  async drag(from,to,{n,hold=5}={}){await h.go(from);await h.run([[...h.at,1],[...h.at,1]]);await h.run(h.path(typeof to==='function'?to(h.st):to,n,1));await h.run(Array(hold).fill([...h.at,1]));return h.st},
  async drop(){await h.run([[...h.at,0]]);return h.st},
  async key(k){h.keys.push([h.frame,k]);await p.evaluate(k=>{game.keys+=k},k);return h.step()},
  async shot(file){const b=await p.evaluate(()=>{game.step();const c=document.getElementById('arena');return c.toDataURL('image/png')});h.frame++;fs.writeFileSync(file,Buffer.from(b.split(',')[1],'base64'))},
  /** Whoever the rules call place `i`: the row from the front, from 100 on the bench. */
  place:i=>i<100?h.row()[i]:h.st.units.find(u=>u.home===`Bench(${i-100})`),bench:()=>h.st.units.filter(u=>u.home.startsWith('Bench')),
  unit:id=>h.st.units.find(u=>u.id===String(id)),row:()=>h.st.units.filter(u=>u.home.startsWith('Row')).sort((a,b)=>a.home<b.home?-1:1),offers:()=>h.st.units.filter(u=>u.home.startsWith('Offer')).sort((a,b)=>a.home<b.home?-1:1)};
 return h}
/** Several pictures under each other or side by side. */
export async function sheet(files,out,cols=2,width=960){const {spawnSync}=await import('node:child_process');const r=spawnSync('ffmpeg',['-nostdin','-v','error','-y',...files.flatMap(f=>['-i',f]),'-filter_complex',files.map((_,i)=>`[${i}]scale=${width}:-1[a${i}]`).join(';')+';'+files.map((_,i)=>`[a${i}]`).join('')+`xstack=inputs=${files.length}:fill=black:layout=${files.map((_,i)=>`${i%cols?Array(i%cols).fill('w0').join('+'):0}_${i>=cols?Array(Math.floor(i/cols)).fill('h0').join('+'):0}`).join('|')}`,'-frames:v','1',out],{encoding:'utf8'});if(r.status)console.error(r.stderr)}
