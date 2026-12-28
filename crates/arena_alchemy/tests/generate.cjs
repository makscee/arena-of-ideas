// Run from crates/arena_alchemy with node tests/generate.cjs.
// Store a digest of every canonical event byte instead of hundreds of MB of snapshots.
const fs=require('node:fs');
const {E,rng,fight}=require('../../../lab/rules/battle.js');
const R=rng(514131);
function pick(xs){return xs[Math.floor(R()*xs.length)]}
function team(){
 return Array.from({length:1+Math.floor(R()*4)},()=>{
 const u={t:pick(Object.keys(E.TRIG)),n:[]};
 const len=1+Math.floor(R()*3);
 for(let i=0;i<len;i++){
 const {p,d}=pick(E.open(u));
 u.n.push({a:pick(Object.keys(E.ABIL)),p,d,l:1+Math.floor(R()*3)});
 }
 return ['hero',1+Math.floor(R()*4),2+Math.floor(R()*7),u.t,...u.n.map(x=>[x.a,x.l,x.p,x.d])];
 })
}
function sides(table){return Object.fromEntries(Object.entries(table).map(([k,v])=>[k,Object.fromEntries(Object.entries(v.io).map(([d,[s,who]])=>[d,({'this unit':'self','a random ally':'ally','the front enemy':'front','a random enemy':'enemy','the second target':'other','the same target':'same'})[who]||(s==='foe'?'that-enemy':'that-ally')]))]))}
const file=fs.openSync(process.argv[2]?'/dev/null':'tests/prototype.jsonl','w');
fs.writeSync(file,JSON.stringify([sides(E.TRIG),sides(E.ABIL)])+'\n');
for(let seed=1;seed<=2048;seed++){
 const teams=[team(),team()];
 const {events}=fight({seed,teams});
 if(+process.argv[2]===seed){console.log(JSON.stringify(events));break}
 const keys=new Set();JSON.stringify(events,(k,v)=>{keys.add(k);return v});
 const bytes=JSON.stringify(events,Array.from(keys).sort());
 let a=2166136261,b=5381;
 for(let i=0;i<bytes.length;i++){a=Math.imul(a^bytes.charCodeAt(i),16777619);b=(Math.imul(b,33)^bytes.charCodeAt(i))}
 fs.writeSync(file,JSON.stringify([seed,teams,events.length,a>>>0,b>>>0])+'\n');
}
fs.closeSync(file);
