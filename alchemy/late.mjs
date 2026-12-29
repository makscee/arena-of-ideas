// The fullest board the tower knows, as a stored run: node alchemy/late.mjs [page] > late.json. Open it with #seed=1&save=…
import fs from 'node:fs';import {pathToFileURL} from 'node:url';import {launch,open} from './hand.mjs';
export async function late(browser,page='alchemy/out/index.html',floor=9){
 const h=await open(browser,{seed:5,page});await h.step(60);await h.click(h.offers()[0].at);await h.step(3);const s=JSON.parse(await h.p.evaluate(()=>game.saved));await h.p.close();
 const {offers,life_every}=JSON.parse(fs.readFileSync(process.env.ALCHEMY_TRIAL ? process.env.ALCHEMY_TRIAL+'/content.json' : new URL('../crates/arena_alchemy/content.json',import.meta.url))),n=offers[Math.min(floor,offers.length)-1];
 const all=JSON.parse(fs.readFileSync(process.env.ALCHEMY_TRIAL ? process.env.ALCHEMY_TRIAL+'/tower.json' : new URL('../crates/arena_alchemy/tower.json',import.meta.url))).floors[floor-1].map(o=>o.team),size=t=>t.reduce((n,u)=>n+3+u.nodes.length,0);
 all.sort((a,b)=>size(b)-size(a));const top=Math.max(...all.flat().flatMap(u=>u.nodes.map(n=>n.key))),r=s.run,own=r.offers.filter(Boolean).map(o=>o.unit);
 r.team=structuredClone(all[0]);r.opponent.team=structuredClone(all[1]);r.floor=floor;r.wins=floor-1;r.losses=0;r.spare=Math.floor(floor/life_every);r.gold=9;r.next_id=top+100;
 // Somebody waits on the bench: the smallest of the other team that has fought.
 const waits=structuredClone(all[1].toSorted((a,b)=>a.nodes.length-b.nodes.length)[0]);waits.id=top+50;waits.nodes.forEach((n,i)=>n.key=top+50+i);r.bench=[waits,null];
 r.offers=Array.from({length:n},(_,i)=>{const unit=structuredClone(own[i%own.length]),key=top+1+i;unit.id=key;unit.nodes[0].key=key;return{unit,frozen:i===2}});
 return JSON.stringify(s)}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href){const b=await launch();console.log(await late(b,process.argv[2]));await b.close()}
