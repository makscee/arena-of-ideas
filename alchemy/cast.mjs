// The portraits of the gallery, alive: node alchemy/cast.mjs [--page=alchemy/out/index.html]
// Eight seconds of the actual game, with the last second fading into the first.
// Rebuild the atlas after a portrait or roster change. Trial files stay under the trial.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {launch,open} from './hand.mjs';

const trial=process.env.ALCHEMY_TRIAL, out=trial?path.join(trial,'out'):'alchemy/gallery';
const page=process.argv.find(x=>x.startsWith('--page='))?.slice(7);
const content=JSON.parse(fs.readFileSync(path.join(trial||'crates/arena_alchemy','content.json')));
const cast=[...content.heroes.map(h=>h.name).sort(),'Treant','Skeleton'];
const CELL=216, COLUMNS=8, TOTAL=COLUMNS*5, FPS=20, LOOP=7, FADE=1;
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'cast-'));
const input=[], filters=[], slices=[];
const movie=path.join(out,'cast.mp4');
const b=await launch();
try {
  // At 1920x1080 the game can draw only five full rows at a time.
  for(let offset=0,i=0;offset<cast.length;offset+=TOTAL,i++){
    const names=cast.slice(offset,offset+TOTAL);
    const h=await open(b,{page,size:[1920,1080],hash:`&cast=${encodeURIComponent(names.join(','))}`});
    await h.step(30);
    for(let n=0;n<(LOOP+FADE)*FPS;n++){
      await h.shot(path.join(dir,i+'-'+String(n).padStart(4,'0')+'.png'));
      await h.step(60/FPS-1);
    }
    await h.p.close();
    if(h.errors.length)throw new Error(h.errors.join('\n'));
    input.push('-framerate',FPS,'-i',path.join(dir,i+'-%04d.png'));
    filters.push(`[${i}]crop=${COLUMNS*CELL}:${Math.ceil(names.length/COLUMNS)*CELL}:0:0[grid${i}]`);
    slices.push(`[grid${i}]`);
  }
  const combine=slices.length===1?'':`vstack=inputs=${slices.length},`;
  filters.push(slices.join('')+combine+'split[a][b]',
    `[a]trim=start=${FADE},setpts=PTS-STARTPTS[a1]`,
    `[b]trim=end=${FADE},setpts=PTS-STARTPTS[b1]`,
    `[a1][b1]xfade=duration=${FADE}:offset=${LOOP-FADE}`);
  const result=spawnSync('ffmpeg',['-nostdin','-v','error','-y',...input,
    '-filter_complex_threads',2,'-filter_complex',filters.join(';'),
    '-c:v','libx264','-threads',3,'-preset','slow','-crf','26','-pix_fmt','yuv420p',
    '-movflags','+faststart',path.join(dir,'cast.mp4')].map(String),{encoding:'utf8'});
  if(result.status)throw new Error(result.stderr);
  if(result.error)throw result.error;
  fs.copyFileSync(path.join(dir,'cast.mp4'),movie);
  fs.writeFileSync(path.join(out,'cast.json'),JSON.stringify(cast));
  console.log(cast.length,'portraits,',(fs.statSync(movie).size/1e6).toFixed(1),'MB');
} finally {
  await b.close();
  fs.rmSync(dir,{recursive:true});
}
