// How loud is it? node alchemy/loud.mjs [seed] [out.wav] [--page=…]
// `--again` measures the same recording's log with the sounds as they are now, in seconds. `--ten` measures ten fast triggers in a row.
// A bot plays a run, the page renders everything it heard into one recording, and ffmpeg measures shops, fights and blows apart.
import fs from 'node:fs';import {spawnSync} from 'node:child_process';import {launch,open} from './hand.mjs';import {play} from './play.mjs';
const a=process.argv.slice(2).filter(x=>!x.startsWith('--')),seed=+(a[0]||31),out=a[1]||`/tmp/loud-${seed}.wav`,page=process.argv.find(x=>x.startsWith('--page='))?.slice(7);
const ff=(args)=>spawnSync('ffmpeg',['-nostdin','-hide_banner',...args],{encoding:'utf8',maxBuffer:1<<28}).stderr;
/** Integrated and loudest momentary LUFS and true peak of a stretch. */
export function loud(file,from,to){const e=ff(['-ss',String(from),'-t',String(to-from),'-i',file,'-af','ebur128=peak=true','-f','null','-']);
 const m=[...e.matchAll(/ M:\s*(-?[\d.]+)/g)].map(x=>+x[1]).filter(x=>x>-120),f=e.slice(e.lastIndexOf('Summary:'));return{I:+/I:\s+(-?[\d.]+)/.exec(f)[1],top:Math.max(...m),peak:+/Peak:\s+(-?[\d.]+|-inf)/.exec(f)[1]}}
if(process.argv[1].endsWith('loud.mjs')){
 const b=await launch();let marks=[],sounds;const log=out.replace(/\.wav$/,'.json'),save=async(h,s)=>fs.writeFileSync(out,Buffer.from(await h.p.evaluate(s=>game.record(s),s),'base64'));
 if(process.argv.includes('--ten')){const h=await open(b,{page}),scale=k=>[0,3,5,7,10][k%5]+12*Math.floor(k/5),at=(n,gap)=>{const l=[[0,{mood:[1,0]}]];let k=0;for(let i=0;i<n;i++){const t=2+i*gap,x=i%2?.5:-.5;l.push([t,{mood:[1,Math.max(0,(i-4)/6)],play:[['wake',1,2,x],['trigger',1,Math.min(k,7),x]]}]);for(let j=0;j<3;j++)l.push([t+gap*(j+1)/4,{play:[['node',.8,scale(Math.min(k++,12)),x]]}])}l.push([2+n*gap+.4,{play:[['hit',.8,-2,.4]]}]);return l};
  for(const[n,gap]of[[1,.4],[10,.4],[10,.2],[10,.1]]){await h.p.evaluate(l=>{game.sounds=l},at(n,gap));await save(h,2+n*gap+2);const l=loud(out,2,2+n*gap+.3),x=loud(out,2+n*gap+.3,2+n*gap+1.5);console.log(`${n} triggers, one every ${gap} s: loudest 0.4 s ${l.top} peak ${l.peak}, then the blow ${x.top} peak ${x.peak}`)}
  await b.close();process.exit()}
 if(process.argv.includes('--again')){({marks,sounds}=JSON.parse(fs.readFileSync(log)));const h=await open(b,{page});await h.p.evaluate(l=>{game.sounds=l},sounds);await save(h,marks.at(-1)[1])}else{
 const r=await play(b,{seed,page,fast:false,look:async(n,h)=>{marks.push([n,h.frame/60]);if(n==='end'){sounds=await h.p.evaluate(()=>game.sounds);await save(h,h.frame/60);fs.writeFileSync(log,JSON.stringify({marks,sounds}))}}});
 console.log(JSON.stringify({faults:r.faults,errors:r.errors,did:r.did,end:r.end}))}
 const parts=[];let from=0;for(const[n,t]of marks){if(n==='fight'){parts.push(['shop',from,t-1.2]);from=t}if(n==='home'){parts.push(['fight',from,t-2]);from=t}}
 for(const[n,f,t]of parts)if(t-f>3){const l=loud(out,f,t);console.log(n.padEnd(6),`${f.toFixed(1)} to ${t.toFixed(1)}`.padEnd(16),'LUFS',l.I,'loudest 0.4 s',l.top,'peak',l.peak)}
 const hits=sounds.flatMap(([t,e])=>(e.play||[]).filter(p=>p[0]==='hit').map(p=>[t,p[1]])).sort((a,b)=>b[1]-a[1]);
 if(hits[0]){const[t,h]=hits[0],l=loud(out,Math.max(0,t-.1),t+1.2);console.log('biggest hit',t.toFixed(1),'force',h,'loudest 0.4 s',l.top,'peak',l.peak)}
 const kinds={};for(const[,e]of sounds)for(const p of e.play||[])kinds[p[0]]=(kinds[p[0]]||0)+1;console.log(JSON.stringify(kinds));
 console.log('whole',JSON.stringify(loud(out,0,1e5)));await b.close()}
