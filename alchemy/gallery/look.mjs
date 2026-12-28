// Pictures of the gallery at three sizes, and what a hand does to it: node alchemy/gallery/look.mjs [outdir]
import {createRequire} from 'node:module';import path from 'node:path';import {pathToFileURL} from 'node:url';
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT||'playwright'),out=process.argv[2]||'alchemy/out',url=pathToFileURL(path.resolve('alchemy/out/gallery.html')).href;
const b=await chromium.launch(),errors=[];
await Promise.all([[1728,1000,'wide'],[1280,720,'laptop'],[390,844,'phone']].map(async([width,height,name])=>{
 const p=await b.newPage({viewport:{width,height},deviceScaleFactor:name==='phone'?2:1});p.on('pageerror',e=>errors.push(`${name}: ${e.message}`));p.on('console',m=>m.type()==='error'&&errors.push(`${name}: ${m.text()}`));
 const shot=n=>p.screenshot({path:`${out}/g-${name}-${n}.png`});
 await p.goto(url);await p.waitForTimeout(900);await shot('1');
 await p.click('.card[data-hero=Caster]');if(name==='phone')await p.waitForTimeout(200);await p.fill('aside [data-field=hp]','6');await p.press('aside [data-field=hp]','Enter');await p.selectOption('aside [data-field=trigger]','taken');await p.waitForTimeout(200);await shot('2');
 if(name==='phone')await p.click('#close');
 await p.click('[data-set=abilities][data-v=shot]');await p.click('[data-set=abilities][data-v=plague]');await p.selectOption('#group','ability');await p.waitForTimeout(150);await shot('3');
 await p.click('#tab-rules');await p.waitForTimeout(150);await shot('4');
 const wide=await p.evaluate(()=>document.documentElement.scrollWidth-innerWidth);if(wide>0)errors.push(`${name}: ${wide} px too wide`);
}));
await b.close();console.log(errors.length?errors.join('\n'):'no errors');process.exit(errors.length?1:0);
