// Exercise a local trial report, including keyboard use and the saved shop URLs.
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {resolve,join} from 'node:path';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT||'playwright');
const root=process.env.ALCHEMY_TRIAL;
assert(root,'Set ALCHEMY_TRIAL first');
const entries=JSON.parse(readFileSync(join(root,'index.json')));
const page=pathToFileURL(resolve(process.argv[2]||join(root,'out/decisions.html'))).href;
const browser=await chromium.launch();
try {
 const p=await browser.newPage(),errors=[];
 p.on('pageerror',err=>errors.push(err.message));
 p.on('request',req=>{if(/^https?:/.test(req.url()))errors.push('Unexpected request '+req.url())});
 for(const width of [360,430,1440]){
   await p.setViewportSize({width,height:820});
   const key=entries.find(x=>x.key==='stack')?.key||entries[0].key;
   await p.goto('about:blank');
   await p.goto(page+'#lab-'+key);
   const report=p.locator('#try-arena');
   assert.equal(await report.locator('select').inputValue(),key);
   await report.locator('.sb-preview').click();
   await report.locator('dialog[open] img').waitFor();
   const size=await report.locator('dialog img').evaluate(async img=>{
     await img.decode();return [img.naturalWidth,img.width,img.closest('dialog').offsetWidth];
   });
   assert.equal(size[0],size[1]);assert(size[2]<=width);
   await p.keyboard.press('Escape');
   assert.equal(await report.locator('dialog').isVisible(),false);
   const result=await report.evaluate(async(root,items)=>{
     const picker=root.querySelector('select');
     const byKey=new Map(items.map(e=>[e.key,e]));
     let attempts=0,problems=[];
     const check=key=>{
       const el=root.querySelector('.sb-body');
       if(/NaN|undefined|[o]bject Object|null/.test(el.innerText))problems.push([key,'missing value']);
       if(el.scrollWidth>el.clientWidth+1)problems.push([key,el.scrollWidth,el.clientWidth]);
     };
     if(items.length!==picker.length)problems.push('some setups are missing');
     for(let i=0;i<picker.length;i++){
       picker.selectedIndex=i;picker.dispatchEvent(new Event('change'));
       const key=picker.value;
       const item=byKey.get(key);
       if(!item){problems.push(key);continue;}
       const target=root.querySelector('.sb-link');
       if(target.hash!=='#seed='+item.seed+'&try='+key)problems.push([key,target.hash]);
       const photo=root.querySelector('.sb-preview img');
       await photo.decode();
       if(photo.naturalWidth<900)problems.push('image');
       if(root.querySelector('.sb-res')?.innerText)problems.push('answer revealed too early');
       root.querySelector('.sb-names').open=true;check(key);
       const opts=root.querySelectorAll('[data-choice]');
       if(item.switch!=null&&Array.from(opts,b=>b.dataset.choice).join(',')!=='keep,swap')
         problems.push([key,'missing order choice']);
       for(const btn of opts){
         btn.click();
         const r=root.querySelector('.sb-res');
         if(btn.ariaPressed!=='true'||!r.innerText.includes('★'))problems.push(key);
         if(item.switch!=null&&(!r.innerText.includes('Keep order')||!r.innerText.includes('Swap them')||
                                 !r.innerText.includes('starting sides')))problems.push([key,'incomplete order result']);
         for(const d of r.querySelectorAll('details'))d.open=true;
         check(key);attempts++;
       }
       if(item.kind==='shop'&&opts.length<2)problems.push(key);
     }
     const [back,next]=root.querySelectorAll('.sb-nav button');
     next.click();if(picker.selectedIndex!==0)problems.push('next');
     back.click();if(picker.selectedIndex!==picker.length-1)problems.push('back');
     return {attempts,problems};
   },entries);
   assert.deepEqual(result.problems,[]);
   console.log(width,entries.length,'shops and positions',result.attempts,'answers');
 }
 assert.deepEqual(errors,[]);
}finally{await browser.close()}
