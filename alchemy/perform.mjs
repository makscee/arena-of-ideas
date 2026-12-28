// Performs a written run with a hand at human speed: node alchemy/perform.mjs alchemy/film/01.json run.json [--page=…] [--floors=3] [--brisk=2,3,7]
// On the brisk floors the shop goes faster: for a viewer there is less to see in them.
// Takes any file in the format of alchemy/film. Every action has to happen, and every fight has to end as written.
// run.json is what the hand did on which frame. alchemy/record.mjs films it.
import fs from 'node:fs';import {pathToFileURL} from 'node:url';import {launch,open} from './hand.mjs';
const kind=a=>typeof a==='string'?a:Object.keys(a)[0],arg=a=>typeof a==='string'?{}:Object.values(a)[0];
/** The same place, however its fields are ordered. */
const flat=v=>v&&typeof v==='object'?JSON.stringify(Object.entries(v).sort().map(([k,x])=>[k,flat(x)])):JSON.stringify(v),same=(a,b)=>flat(a)===flat(b);
export async function perform(browser,run,{page,floors=99,brisk=[],look=async()=>{}}={}){
 const h=await open(browser,{seed:run.seed,page}),faults=[],chapters=[],known=new Set;
 const fault=s=>{faults.push(`floor ${h.st.floor}: ${s}`);throw new Error(faults.at(-1))};
 // Later in the run both the hand and whoever watches know the moves.
 let calm=1;const rest=s=>h.step(Math.max(1,Math.round(s*60*calm)));
 const row=i=>h.row()[i]||fault(`nobody at place ${i}`),offer=i=>h.offers().find(o=>o.home===`Offer(${i})`)||fault(`nothing on offer at ${i}`);
 const far=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
 /** A move takes longer the further it goes, as a hand's does. */
 const time=to=>Math.round((13+far(h.at,to)/26)*(.55+.45*calm));
 const go=(to,down=0)=>h.run(h.path(to,time(to),down));
 const still=(s,down)=>h.run(Array(Math.max(1,Math.round(s*60*calm))).fill([...h.at,down]));
 /** Rests on a unit long enough to read it: a new hero longer than one that was seen before. */
 const read=async(u,extra=0)=>{const names=u.data.looks.join('+'),news=!known.has(names);known.add(names);await go(u.at);await still((news?.55:.16)+extra,0)};
 const press=()=>h.run([[...h.at,0],[...h.at,1],[...h.at,1],[...h.at,1]]);
 const did=async(what,f)=>{const was=h.st.log;await f();for(let i=0;i<10&&h.st.log<=was;i++)await h.step(1);if(h.st.log<=was)fault(`${what} did not happen, aim ${h.st.aim}`)};
 /** Moves on with the thing in the hand until the table offers exactly this. */
 const until=async(want,to,step)=>{await go(to,1);for(let i=0;i<40&&h.st.aim!==want;i++){const p=step(i,h.at);await h.run(h.path(p,3,1))}if(h.st.aim!==want)fault(`wanted ${want}, got ${h.st.aim}`)};
 const slot=async place=>{
  // Between the neighbours it will have. The front is on the right.
  const me=/"([^"]+)"/.exec(h.st.held)[1],r=h.row().filter(u=>u.id!==me),y=h.st.start[1]-8,mid=h.st.start[0];
  const x=!r.length?mid-150:place===0?Math.min(mid-20,r[0].at[0]+62):place>=r.length?r.at(-1).at[0]-95:(r[place-1].at[0]+r[place].at[0])/2;
  await until(`Slot(${place})`,[Math.max(66,x),y],(i,at)=>{const now=+(/Slot\((\d+)\)/.exec(h.st.aim)?.[1]??place),d=now<place?-16:now>place?16:(i%2?1:-1)*14*(i+1)/2;return[Math.max(40,Math.min(mid,at[0]+d)),y]})};
 const onto=async(what,id)=>until(`${what}("${id}")`,h.unit(id).sky,(i,at)=>{const s=h.unit(id).sky;return[s[0]+Math.cos(i)*i*2,s[1]+Math.sin(i)*i*2]});
 /** Waits over a unit, and stays over it when the row closes up. */
 const with_=async(what,id,s)=>{const end=h.frame+s*60*calm;while(h.frame<end||h.st.aim!==`${what}("${id}")`){if(h.frame>end+90)fault(`lost ${what} on ${id}, aim ${h.st.aim}`);const p=h.unit(id).sky;await h.run(far(h.at,p)>9?h.path(p,8,1):Array(5).fill([...h.at,1]))}};
 const act={
  async Buy({offer:o,place}){const u=offer(o);await read(u);await press();await slot(place);await still(.1,1);await did('Buy',()=>h.drop());await rest(.38)},
  async Reorder({from,to}){
   // It decides something, or nobody would do it.
   const u=row(from);await read(u,.3);await press();await slot(to);await still(.35,1);const same=from===to;if(same)await h.drop();else await did('Reorder',()=>h.drop());await rest(.5)},
  async Stack({from,into}){await join('Stack',row(from),row(into),.35)},
  async BuyAndStack({offer:o,into}){await join('Stack',offer(o),row(into),.3)},
  async Fuse({from,into}){await join('Fuse',row(from),row(into),.7)},
  async BuyAndFuse({offer:o,into}){await join('Fuse',offer(o),row(into),.7)},
  async SwapTrigger(){const t=h.unit(h.st.merge).tiles.find(t=>t.key==='r');await go(t.at);await still(.5,0);await did('SwapTrigger',()=>h.click());await rest(.75)},
  async Seal(){await go(h.st.seal);await still(.28,0);await did('Seal',()=>h.click());await rest(.95)},
  async MoveAbility({unit,key,to}){const u=row(unit),t=u.tiles.find(t=>t.key===String(key));// The moment it is about: nothing hurries it, however late in the run.
   await go(t.at);await still(1/calm,0);
   const b=t.at;await h.run([[...h.at,0],[...h.at,1]]);await h.run(h.path([b[0]+14,b[1]-46],16,1));await still(.25,1);
   const i=(h.st.tos||[]).findIndex(x=>same(x,to));if(i<0)fault(`no place ${JSON.stringify(to)} among ${JSON.stringify(h.st.tos)}`);
   await until(`Put(${i})`,h.st.places[i],()=>h.st.places[i]);await still(.8/calm,1);await did('MoveAbility',()=>h.drop());await rest(.9/calm)},
  async Sell({unit}){await read(row(unit));await press();await until('Sell',h.st.coins,()=>h.st.coins);await still(.18,1);await did('Sell',()=>h.drop());await rest(.35)},
  async Freeze({offer:o}){await go(offer(o).at);await still(.12,0);await did('Freeze',()=>h.click());await rest(.35)},
  async Reroll(){await go(h.st.roll);await still(.15,0);await did('Reroll',()=>h.click());await rest(.7)}};
 async function join(what,u,host,wait){await read(u);await press();await onto(what,host.id);await with_(what,host.id,wait);await did(what,()=>h.drop());if(what==='Fuse')for(let i=0;i<90&&h.st.merge&&!h.st.open;i++)await h.step(1);await rest(what==='Fuse'?.45:.5)}
 try{
  await h.step(66);
  for(const f of run.floors.slice(0,floors)){
   calm=[1,1,.95,.9,.9,.8,.75,.75,.75,.85][f.floor-1]??.8;if(brisk.includes(f.floor))calm*=.62;
   if(h.st.floor!==f.floor||h.st.gold!==f.gold)fault(`expected floor ${f.floor} with ${f.gold} gold, not ${h.st.gold}`);
   chapters.push({floor:f.floor,shop:h.frame/60});await look('shop',h);
   const enemy=async()=>{await go(h.st.start);await still(.35,0);const foe=h.st.units.filter(u=>u.there&&u.home.startsWith('Foe')).sort((a,b)=>a.at[0]-b.at[0])[0];if(!foe)fault('the enemy did not show');await go([foe.at[0],foe.at[1]]);await still(.7,0);await go([h.st.start[0]-60,250]);await rest(.25)};
   // Standing somewhere else, or hanging something elsewhere, only makes sense against somebody.
   let who=f.actions.findIndex(a=>['Reorder','MoveAbility'].includes(kind(a)));
   // Nobody can look over while two are being fused: then before that. The last enemy is always worth a look.
   const open=f.actions.slice(0,Math.max(0,who)).findLastIndex(a=>/Fuse|Seal/.test(kind(a)));
   if(open>=0&&kind(f.actions[open])!=='Seal')who=open;
   if(who<0&&f===run.floors.at(-1))who=f.actions.length-1;
   for(const[i,a]of f.actions.entries()){
    const k=kind(a);
    if(i===who){await enemy();await look('enemy',h)}
    if(k==='StartFight'){
     await go(h.st.start);await still(f===run.floors.at(-1)?.9:.12,0);const lives=h.st.lives,at=h.frame/60;await did('StartFight',()=>h.click());await h.step(14);await go([1236,662]);
     for(let n=0;n<200&&h.st.fighting&&!h.st.playing;n++)await h.step(1);chapters.at(-1).fight=h.frame/60;await look('fight',h);const{marks,last,end}=h.st;Object.assign(chapters.at(-1),{marks:marks?.map(m=>[+(h.frame/60+m[0]).toFixed(1),m[2]]),blow:last&&+(h.frame/60+last[0]).toFixed(1)});
     for(let n=0;n<3000&&h.st.fighting;n++)await h.step(n*20<end*60-30?20:2);
     const won=h.st.over?h.st.won:h.st.lives===lives;Object.assign(chapters.at(-1),{home:h.frame/60,won});
     if((f.result==='A')!==won||h.st.lives!==f.lives)fault(`the fight should have ended ${f.result}, with ${f.lives} lives, not ${h.st.lives}`);
     if(!h.st.over)await h.step(won?92:112);await look('home',h)}
    else{if(!act[k])fault(`cannot do ${k}`);await act[k](arg(a));await look(k,h)}
    const bad=(h.st.bad||[]).filter(b=>!b.startsWith('thing'));if(bad.length)faults.push(`floor ${f.floor}, ${k}: ${bad[0]}`)}}
  // The last picture stays as long as it has something to say.
  if(h.st.over){await h.step(h.st.won?600:330);await look('end',h)}
 }catch(e){if(!faults.includes(e.message))faults.push(e.message)}
 return{h,out:{seed:run.seed,frames:h.frame,events:h.events,keys:h.keys,chapters},faults:[...faults,...h.errors]}}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href){
 const[file,out]=process.argv.slice(2).filter(a=>!a.startsWith('--')),opt=Object.fromEntries(process.argv.filter(a=>a.startsWith('--')).map(a=>a.slice(2).split('=')));
 const b=await launch(),r=await perform(b,JSON.parse(fs.readFileSync(file)),{page:opt.page,floors:+(opt.floors||99),brisk:(opt.brisk||'').split(',').map(Number)});fs.writeFileSync(out,JSON.stringify(r.out));
 console.log(`${file}: ${(r.out.frames/60).toFixed(0)} s`,r.faults);for(const c of r.out.chapters)console.log(JSON.stringify(c));await b.close();process.exit(r.faults.length?1:0)}
