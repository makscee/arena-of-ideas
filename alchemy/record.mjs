// Films a played run at 60 frames a second with its sound, however slow this machine is:
//   node alchemy/record.mjs run.json film.mp4 [--from=frame] [--to=frame] [--size=1080] [--page=…] [--mb=120]
//   … --short=short.mp4 --floors=1,5,6,10 [--short-mb=60]   the same run once more, only these floors
// run.json is what alchemy/perform.mjs or alchemy/play.mjs wrote: the seed, and what the hand and the keys did on which frame.
import fs from 'node:fs';import {spawn,spawnSync} from 'node:child_process';import {launch,open} from './hand.mjs';
const FF='ffmpeg';
const [file,out]=process.argv.slice(2).filter(a=>!a.startsWith('--')),opt=Object.fromEntries(process.argv.filter(a=>a.startsWith('--')).map(a=>a.slice(2).split('=')));
const run=JSON.parse(fs.readFileSync(file)),from=+(opt.from||0),to=Math.min(run.frames,+(opt.to||1e9)),high=+(opt.size||1080);
/** Which frames of the run stay, as [from, to). Between two floors that are kept, every floor that is left out still shows
 *  how it moved the tower, or which heart it cost: the tower stands in the same place each time, so it seems to climb at once. */
export function clips(chapters,floors,end){
 const f=s=>Math.round(s*60),out=[];
 for(const[i,c]of chapters.entries()){const next=chapters[i+1],kept=floors.includes(c.floor),more=floors.some(x=>x>c.floor);
  if(kept)out.push([out.length?f(c.shop):0,next?f(c.home):end]);if(!next||!more||!out.length)continue;
  const follows=floors.includes(next.floor),a=kept?f(c.home):f(c.home+(c.won?.2:.3)),b=follows?f(next.shop):f(c.home+(c.won?.52:.85));out.push([a,b])}
 // What follows on without a gap is one piece.
 return out.reduce((l,[a,b])=>{if(l.length&&l.at(-1)[1]===a)l.at(-1)[1]=b;else l.push([a,b]);return l},[])}
/** The sounds of those frames, moved together. A sound from before a cut rings on, the music never stops. */
const cut=(sounds,list)=>{let t=0;const l=[];for(const[a,b]of list){const s=a/60,e=b/60,mood=sounds.filter(x=>x[0]<s&&x[1].mood).at(-1);if(mood)l.push([t,{mood:mood[1].mood}]);
  for(const[x,v]of sounds)if(x>=s&&x<e)l.push([t+x-s,v]);t+=e-s}return l};
const at={};for(const [f,...e] of run.events)(at[f]??=[[],'']) [0].push(e);for(const [f,k] of run.keys)(at[f]??=[[],''])[1]+=k;
const b=await launch(),h=await open(b,{seed:run.seed,size:[Math.round(high*16/9),high],page:opt.page});
// First every picture as it is, then the films from that. Both are the same pictures.
const raw=out+'.raw.mkv',film=spawn(FF,['-v','error','-y','-f','image2pipe','-c:v','mjpeg','-framerate','60','-i','pipe:0','-c:v','copy',raw],{stdio:['pipe','inherit','inherit']});
const N=12,began=Date.now(),took=()=>((Date.now()-began)/1000).toFixed(0)+' s';
for(let f=0;f<to;f+=N){
 const jobs=Array.from({length:Math.min(N,to-f)},(_,i)=>[at[f+i]||null,f+i>=from]);
 const shots=await h.p.evaluate(jobs=>jobs.map(([do_,keep])=>{for(const e of do_?.[0]||[])game.hand(...e);if(do_?.[1])game.keys+=do_[1];game.step();return keep?document.getElementById('arena').toDataURL('image/jpeg',.97).split(',')[1]:null}),jobs);
 for(const s of shots)if(s&&!film.stdin.write(Buffer.from(s,'base64')))await new Promise(r=>film.stdin.once('drain',r));
}
film.stdin.end();let code=await new Promise(r=>film.on('close',r));console.log(`${to-from} pictures in ${took()}`);
// Every sound was written down with its frame. The page plays them all at once into one recording.
const sounds=await h.p.evaluate(()=>game.sounds);
/** Twice through, so that all of the size it may have goes where it is needed, and most of it into the dark:
 *  the pictures are nearly black, and there a player would see steps. A grain too fine to see hides what is left of them. */
async function make(name,list,mb){
 const s=list.reduce((n,[a,b])=>n+b-a,0)/60,rate=Math.min(9000,Math.floor(mb*8000/s*.96-192)),wav=name+'.wav';
 fs.writeFileSync(wav,Buffer.from(await h.p.evaluate(([l,s])=>{game.sounds=l;return game.record(s)},[cut(sounds,list),s]),'base64'));
 const pick=list.map(([a,b])=>`between(n,${a-from},${b-from-1})`).join('+');
 const vf=`select='${pick}',setpts=N/60/TB,scale=in_color_matrix=bt601:in_range=pc:out_color_matrix=bt709:out_range=tv,format=yuv420p10le,deband=1thr=0.012:2thr=0.012:3thr=0.012:range=24:blur=1,noise=c0s=2:c0f=u,format=yuv420p`;
 const x=n=>['-nostdin','-v','error','-y','-i',raw,...(n===2?['-i',wav]:[]),'-vf',vf,'-r','60','-c:v','libx264','-preset','slow','-profile:v','high','-b:v',rate+'k','-maxrate',rate*3+'k','-bufsize',rate*4+'k','-x264-params','aq-mode=3:aq-strength=1.1:deblock=-1,-1:psy-rd=0.6,0.1','-pass',String(n),'-passlogfile',name,'-pix_fmt','yuv420p','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-color_range','tv',
  ...(n===1?['-an','-f','null','-']:['-c:a','aac','-b:a','192k','-shortest','-movflags','+faststart',name])];
 for(const n of[1,2])code||=await new Promise(r=>spawn(FF,x(n),{stdio:['ignore','inherit','inherit']}).on('close',r));
 for(const e of['.wav','-0.log','-0.log.mbtree'])fs.rmSync(name+e,{force:true});
 console.log(`${name}: ${s.toFixed(1)} s, ${(fs.statSync(name).size/1e6).toFixed(1)} MB, after ${took()}`)}
if(opt.short){const list=clips(run.chapters,opt.floors.split(',').map(Number),to);console.log('cuts',JSON.stringify(list.map(c=>c.map(f=>+(f/60).toFixed(2)))));await make(opt.short,list,+(opt['short-mb']||60))}
await make(out,[[from,to]],+(opt.mb||120));
fs.rmSync(raw,{force:true});console.log(h.errors);await b.close();process.exit(code);
