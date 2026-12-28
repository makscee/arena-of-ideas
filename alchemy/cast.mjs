// The portraits of the gallery, alive: node alchemy/cast.mjs [--page=alchemy/out/index.html]
// The game draws every hero of the content in a grid, eight to a row. Eight seconds are filmed and the last one fades into the first.
// Run it again when a hero or a portrait changes. Writes alchemy/gallery/cast.mp4 and cast.json (who stands where).
import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import {spawnSync} from 'node:child_process';import {launch,open} from './hand.mjs';
const page=process.argv.find(x=>x.startsWith('--page='))?.slice(7),content=JSON.parse(fs.readFileSync('crates/arena_alchemy/content.json'));
const cast=[...content.heroes.map(h=>h.name).sort(),'Treant','Skeleton'],CELL=144,rows=Math.ceil(cast.length/8),FPS=20,LOOP=7,FADE=1;
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'cast-')),b=await launch(),h=await open(b,{page,size:[1920,1080],hash:`&cast=${cast.join(',')}`});
await h.step(30);
for(let i=0;i<(LOOP+FADE)*FPS;i++){await h.shot(path.join(dir,String(i).padStart(4,'0')+'.png'));await h.step(60/FPS-1)}
await b.close();if(h.errors.length)throw new Error(h.errors.join('\n'));
const w=8*CELL*1.5,t=rows*CELL*1.5,r=spawnSync('ffmpeg',['-nostdin','-v','error','-y','-framerate',FPS,'-i',path.join(dir,'%04d.png'),'-filter_complex',
 `[0]crop=${w}:${t}:0:0,split[a][b];[a]trim=start=${FADE},setpts=PTS-STARTPTS[a1];[b]trim=end=${FADE},setpts=PTS-STARTPTS[b1];[a1][b1]xfade=duration=${FADE}:offset=${LOOP-FADE}`,
 '-c:v','libx264','-preset','slow','-crf','26','-pix_fmt','yuv420p','-movflags','+faststart','alchemy/gallery/cast.mp4'].map(String),{encoding:'utf8'});
if(r.status)throw new Error(r.stderr);
fs.writeFileSync('alchemy/gallery/cast.json',JSON.stringify(cast));fs.rmSync(dir,{recursive:true});console.log(cast.length,'portraits,',(fs.statSync('alchemy/gallery/cast.mp4').size/1e6).toFixed(1),'MB');
