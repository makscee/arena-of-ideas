// Pictures of the gallery at three sizes, and what a hand does to it: node alchemy/gallery/look.mjs [outdir]
import {createRequire} from 'node:module';import path from 'node:path';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT||'playwright'),out=process.argv[2]||'alchemy/out',url=process.argv[3]||pathToFileURL(path.resolve('alchemy/out/gallery.html')).href;
const b=await chromium.launch({args:['--use-gl=angle','--use-angle=metal','--enable-gpu']}),errors=[];
await Promise.all([[1728,1000,'wide'],[1280,720,'laptop'],[390,844,'phone']].map(async([width,height,name])=>{
 const p=await b.newPage({viewport:{width,height},deviceScaleFactor:1});p.on('pageerror',e=>errors.push(`${name}: ${e.message}`));p.on('console',m=>m.type()==='error'&&!/autofocusing/.test(m.text())&&errors.push(`${name}: ${m.text()}`));
 const shot=n=>p.screenshot({path:`${out}/g-${name}-${n}.png`});
 // The heroes are in the game's own frame: it says where each one stands.
 const heroes=async()=>{const fr=p.frames().find(f=>f.url().includes('#show'));for(let i=0;i<100;i++){const st=await fr?.evaluate(()=>globalThis.game?.state?.()&&{...game.state(),zoom:game.zoom}).catch(()=>0);if(st?.units?.length)return st;await p.waitForTimeout(100)}throw new Error('no heroes in the frame')};
 const at=async(n,k)=>{const st=await heroes(),u=st.units.find(u=>u.name===n),q=k===undefined?u.at:u.tiles[k].at,b=await(await p.$('#shelf')).boundingBox();return[b.x+q[0]*st.zoom,b.y+q[1]*st.zoom]};
 await p.goto(url);await p.waitForTimeout(500);await heroes();await p.waitForTimeout(500);await shot('1');
 await p.mouse.move(...await at('Keeper'));await p.waitForTimeout(700);await shot('hover');
 await p.mouse.click(...await at('Passer',1));await p.waitForTimeout(400);if(!await p.evaluate(()=>document.querySelector('aside h2').textContent==='Passer'))errors.push(name+': a click chose nobody');
 if(name==='phone')await p.click('#close');await p.evaluate(()=>{});await p.fill('#q','caster');await p.waitForTimeout(400);await p.mouse.click(...await at('Caster'));await p.waitForTimeout(300);await p.fill('aside [data-field=hp]','6');await p.press('aside [data-field=hp]','Enter');await p.selectOption('aside [data-field=trigger]','taken');await p.waitForTimeout(400);{const u=(await heroes()).units[0];if(u.name!=='Caster'||u.hp!==6||u.tiles[0].key!=='ttaken'.slice(1))errors.push(name+': the frame shows other numbers')}await shot('2');
 if(name==='phone')await p.click('#close');await p.fill('#q','');
 await p.click('[data-set=abilities][data-v=shot]');await p.click('[data-set=abilities][data-v=plague]');await p.selectOption('#group','house');await p.waitForTimeout(400);await shot('3');
 await p.click('#tab-rules');await p.waitForTimeout(150);await shot('4');
 const wide=await p.evaluate(()=>document.documentElement.scrollWidth-innerWidth);if(wide>0)errors.push(`${name}: ${wide} px too wide`);
}));
await b.close();console.log(errors.length?errors.join('\n'):'no errors');process.exit(errors.length?1:0);
