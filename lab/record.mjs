// node lab/record.mjs video OUT.mp4 [--fps 60] [--from 0] [--to END] [--size 1280x720]
// node lab/record.mjs stills OUT.png [--from 0] [--to END] [--every 0.5] [--cols 5]   one tiled sheet
// node lab/record.mjs still OUT.png --at 12.4
import {createRequire} from 'node:module';import {pathToFileURL} from 'node:url';import {spawnSync} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';import path from 'node:path';
const {chromium}=createRequire(import.meta.url)('/Users/admin/Work/void-vault/control/tools/playwright/node_modules/playwright');
const [mode,out,...rest]=process.argv.slice(2),o={};for(let i=0;i<rest.length;i+=2)o[rest[i].slice(2)]=rest[i+1];
const [width,height]=(o.size||'1280x720').split('x').map(Number),page0=pathToFileURL(path.resolve('lab/out/index.html')).href+'?film';
const browser=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu']});const errors=[];
async function open(){const p=await browser.newPage({viewport:{width,height}});p.on('pageerror',e=>errors.push(e.message));p.on('console',m=>{if(m.type()==='error'||/panicked/.test(m.text()))errors.push(m.text().slice(0,400))});await p.goto(page0);await p.waitForFunction(()=>lab.frames>5,null,{timeout:60000});return p}
async function shot(p,t,file){const n=await p.evaluate(t=>{lab.hold=t;return lab.frames},t);await p.waitForFunction(([t,n])=>lab.frames>n+2&&Math.abs(lab.time-t)<1e-3,[t,n],{timeout:20000,polling:'raf'});await p.screenshot({path:file})}
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'lab-'));
try{const first=await open(),end=await first.evaluate(()=>lab.duration),from=+(o.from||0),to=Math.min(+(o.to||end),end),fps=+(o.fps||60);
 let times;if(mode==='still')times=[+o.at];else if(mode==='stills'){times=[];for(let t=from;t<to;t+=+(o.every||.5))times.push(t)}else{times=[];for(let i=0;i<Math.floor((to-from)*fps);i++)times.push(from+i/fps)}
 const W=Math.min(mode==='video'?4:2,times.length),pages=[first,...await Promise.all(Array.from({length:W-1},open))],step=Math.ceil(times.length/W);
 await Promise.all(pages.map(async(p,k)=>{for(let i=k*step;i<Math.min(times.length,(k+1)*step);i++)await shot(p,times[i],`${dir}/${String(i).padStart(5,'0')}.png`)}));
 if(errors.length){console.error('PAGE ERRORS\n'+[...new Set(errors)].slice(0,5).join('\n'));process.exitCode=1}
 fs.mkdirSync(path.dirname(path.resolve(out)),{recursive:true});const cols=+(o.cols||5);
 const args=mode==='video'?['-framerate',fps,'-i',`${dir}/%05d.png`,'-c:v','libx264','-crf','16','-pix_fmt','yuv420p','-movflags','+faststart',out]:mode==='still'?['-i',`${dir}/00000.png`,out]:['-i',`${dir}/%05d.png`,'-vf',`scale=640:-1,tile=${cols}x${Math.ceil(times.length/cols)}:padding=4`,'-frames:v','1',out];
 const r=spawnSync('/opt/homebrew/bin/ffmpeg',['-nostdin','-v','error','-y',...args.map(String)],{encoding:'utf8'});if(r.status){console.error(r.stderr);process.exitCode=1}else console.log(out,`${times.length} frames, film is ${end.toFixed(1)}s`)}
finally{await browser.close();fs.rmSync(dir,{recursive:true,force:true})}
