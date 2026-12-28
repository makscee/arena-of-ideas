// Films a played run at 60 frames a second with its sound, however slow this machine is:
//   node alchemy/record.mjs run.json out.mp4 [--from=frame] [--to=frame] [--size=1080]
// run.json is what alchemy/perform.mjs or alchemy/play.mjs wrote: the seed, and what the hand and the keys did on which frame.
import fs from 'node:fs';import {spawn,spawnSync} from 'node:child_process';import {launch,open} from './hand.mjs';
const [file,out]=process.argv.slice(2).filter(a=>!a.startsWith('--')),opt=Object.fromEntries(process.argv.filter(a=>a.startsWith('--')).map(a=>a.slice(2).split('=')));
const run=JSON.parse(fs.readFileSync(file)),from=+(opt.from||0),to=Math.min(run.frames,+(opt.to||1e9)),high=+(opt.size||1080);
const at={};for(const [f,...e] of run.events)(at[f]??=[[],'']) [0].push(e);for(const [f,k] of run.keys)(at[f]??=[[],''])[1]+=k;
const b=await launch(),h=await open(b,{seed:run.seed,size:[Math.round(high*16/9),high],page:opt.page});
const film=spawn('/opt/homebrew/bin/ffmpeg',['-v','error','-y','-f','image2pipe','-c:v','mjpeg','-framerate','60','-i','pipe:0','-c:v','libx264','-preset','veryfast','-crf','17','-pix_fmt','yuv420p','-movflags','+faststart',out+'.silent.mp4'],{stdio:['pipe','inherit','inherit']});
const N=12,began=Date.now();
for(let f=0;f<to;f+=N){
 const jobs=Array.from({length:Math.min(N,to-f)},(_,i)=>[at[f+i]||null,f+i>=from]);
 const shots=await h.p.evaluate(jobs=>jobs.map(([do_,keep])=>{for(const e of do_?.[0]||[])game.hand(...e);if(do_?.[1])game.keys+=do_[1];game.step();return keep?document.getElementById('arena').toDataURL('image/jpeg',.97).split(',')[1]:null}),jobs);
 for(const s of shots)if(s&&!film.stdin.write(Buffer.from(s,'base64')))await new Promise(r=>film.stdin.once('drain',r));
}
film.stdin.end();let code=await new Promise(r=>film.on('close',r));
// Every sound was written down with its frame. The page plays them all at once into one recording.
fs.writeFileSync(out+'.wav',Buffer.from(await h.p.evaluate(s=>game.record(s),to/60),'base64'));
code||=spawnSync('/opt/homebrew/bin/ffmpeg',['-nostdin','-v','error','-y','-i',out+'.silent.mp4','-ss',String(from/60),'-i',out+'.wav','-c:v','copy','-c:a','aac','-b:a','224k','-shortest','-movflags','+faststart',out],{stdio:'inherit'}).status;
for(const f of['.silent.mp4','.wav'])fs.rmSync(out+f,{force:true});
console.log(`${out}: ${to-from} frames in ${((Date.now()-began)/1000).toFixed(0)} s`,h.errors);await b.close();process.exit(code);
