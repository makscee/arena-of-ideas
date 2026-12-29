// node alchemy/second-playtest/icons.mjs path/to/play.html [target/second/icons.png]
// Use the self-contained page and PLAYWRIGHT as in alchemy/README.md.
// The shop saves exercise the renderer with real heroes. Exclude them from balance measurements.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {gunzipSync} from 'node:zlib';
import {launch,open} from '../hand.mjs';

const page=process.argv[2];
assert(page,'Pass the local playtest page with its embedded gallery');
const out=process.argv[3]||'target/second/icons.png';
const rules=JSON.parse(fs.readFileSync('alchemy/second-playtest/rules.json'));
const entries=['abilities','triggers'].flatMap(f=>Object.entries(rules[f]).map(([key,v])=>({key:f[0]+key,name:v.name})));
const keys=entries.map(e=>e.key);
assert.equal(Object.keys(rules.abilities).length,18);
assert.equal(Object.keys(rules.triggers).length,15);

const html=fs.readFileSync(page,'utf8');
const unpack=prefix=>{
 const at=html.indexOf(prefix);
 assert(at>=0,'Missing '+prefix+' in '+page);
 const from=at+prefix.length;
 return gunzipSync(Buffer.from(html.slice(from,html.indexOf("'",from)),'base64'));
};
const binary=unpack("wasm=unzip('");
const setup=JSON.parse(unpack("data=await(await unzip('"));
const c=JSON.parse(setup.content),tower=JSON.parse(setup.tower);
assert.equal(c.rules_version,3);
assert.deepEqual({...c,heroes:[]},rules);
// Match from the first opaque pixel. Whole-mask searches spend most of
// their time comparing long identical transparent runs against zero padding.
function embedded(mask){
 const start=mask.indexOf(255),ink=mask.subarray(start,start+40);
 for(let i=binary.indexOf(ink);i>=0;i=binary.indexOf(ink,i+1)){
  if(i>=start&&binary.subarray(i-start,i-start+mask.length).equals(mask))return true;
 }
 return false;
}
const masks={};
for(const key of keys){
 const mask=fs.readFileSync('game/src/alchemy/icons/'+key+'.alpha');
 assert.equal(mask.length,128*128);
 assert(mask.includes(0)&&mask.includes(255)&&embedded(mask),key+' missing or stale in game');
 masks[key]=mask.toString('base64');
}
for(const family of ['a','t']){
 const images=keys.filter(k=>k[0]===family).map(k=>masks[k]);
 assert.equal(new Set(images).size,images.length);
}

// Each chosen hero covers at least one new tile. Prefer two, then high levels
// so the sheet also shows whether the badge covers the picture.
const missing=new Set(keys),sample=[];
while(missing.size){
 const need=h=>Number(missing.has('a'+h.ability))+Number(missing.has('t'+h.trigger));
 const hero=c.heroes.slice().sort((a,b)=>need(b)-need(a)||b.level-a.level)[0];
 assert(need(hero),'No carriers for '+[...missing].join(', '));
 sample.push(hero);
 missing.delete('a'+hero.ability);
 missing.delete('t'+hero.trigger);
}

const browser=await launch(),frames={shop:{},fight:{},phone:{}};
try{
 // Gallery filter buttons use the same raw masks exported to PNG by gallery/build.py.
 const p=await browser.newPage({viewport:{width:1660,height:840}});
 const pocket=html.match(/<script [^>]*id="pocket-gallery">([^<]+)<\/script>/);
 assert(pocket,'Build the self-contained playtest page with its gallery');
 await p.setContent(gunzipSync(Buffer.from(pocket[1],'base64')).toString('utf8'));
 await p.waitForSelector('#filters i.icon');
 const cards=await p.locator('#filters i.icon').evaluateAll(async nodes=>{
  await document.fonts.ready;
  return Promise.all(nodes.map(async n=>{
   const {set,v}=n.parentElement.dataset,key=set[0]+v;
   const img=new Image();
   img.src=getComputedStyle(n).maskImage.slice(5,-2);
   await img.decode();
   const ctx=document.createElement('canvas').getContext('2d');
   ctx.canvas.width=ctx.canvas.height=128;
   ctx.drawImage(img,0,0);
   const pixels=ctx.getImageData(0,0,128,128).data.filter((_,i)=>i%4===3);
   const {x,y,width,height}=n.getBoundingClientRect();
   return {key,x,y,width,height,pixels:btoa(String.fromCharCode(...pixels))};
  }));
 });
 assert.deepEqual(cards.map(c=>c.key).sort(),[...keys].sort());
 for(const {key,width,height,pixels} of cards){
  assert.equal(width,24);assert.equal(height,24);
  assert(pixels===masks[key],key+' missing or stale in gallery');
 }
 const strip='data:image/png;base64,'+(await p.screenshot()).toString('base64');
 await p.close();

 // The first fight frame still has the table's settled entry coordinates.
 for(let start=0;start<sample.length;start+=5){
  const team=sample.concat(sample.slice(0,4)).slice(start,start+5).map(({p,hp,name,ability,trigger,side,level},i)=>({
   id:i+1,p,hp,trigger,looks:[name],battles:0,nodes:[{key:i+1,ability,level,parent:-1,dir:side}]
  }));
  const seed=7577,run={seed,rng:seed,floor:7,gold:10,lives:4,wins:6,losses:0,spare:1,team,
   bench:[null,null],offers:Array(5).fill(null),opponent:tower.floors[6][0],fusion:null,next_id:10,over:false,won:false};
  const save={data:setup.data,run,path:Array(6).fill(true),top:[],best:{hit:0,unit:''}};
  const settings={page,seed,hash:'&save='+encodeURIComponent(JSON.stringify(save))};
  const h=await open(browser,settings);
  const collect=async(label,side)=>{
   const coords=h.row().flatMap(u=>u.tiles.map(t=>[t.key==='t'?'t'+u.data.trigger:'a'+u.data.nodes[0].ability,...t.at]));
   const crops=await h.p.evaluate(({coords,side})=>{
    game.step();
    const src=document.getElementById('arena'),ctx=document.createElement('canvas').getContext('2d');
    if(src.width!==Math.round(innerWidth*devicePixelRatio))throw Error('Unexpected game resolution '+src.width);
    ctx.canvas.width=ctx.canvas.height=side;
    return coords.map(([key,x,y])=>{
     const dx=Math.round(x*src.width/1280-side/2),dy=Math.round(y*src.height/720-side/2);
     ctx.drawImage(src,dx,dy,side,side,0,0,side,side);
     const pixel=ctx.getImageData(side*0.25,side*0.25,side*0.5,side*0.5).data;
     if(!pixel.some((v,i)=>i%4!==3 && v>48))throw Error('Empty tile '+key+' at '+src.width);
     return [key,ctx.canvas.toDataURL()];
    });
   },{coords,side});
   for(const [key,crop] of crops)frames[label][key]??=crop;
  };
  await h.step(105);
  assert.deepEqual(h.row().map(u=>u.data),team);
  await collect('shop',60);
  // The held engine clock can run twelve steps before Chromium delivers
  // a resize. Wait for the actual drawing buffer before taking a crop.
  const resize=async(width,height)=>{
   await h.p.setViewportSize({width,height});
   await h.p.waitForFunction(w=>{
    game.step();
    return document.getElementById('arena').width===Math.round(w*devicePixelRatio);
   },width,{polling:25,timeout:10000});
   await h.step(12);
  };
  await resize(390,844);
  await collect('phone',20);
  await resize(1280,720);
  await h.key('p');
  await h.step(65);
  for(let i=0;i<15&&!h.st.playing;i++)await h.step();
  assert(h.st.playing,'Fight never started');
  await collect('fight',60);
  console.log('Captured',team.map(u=>u.looks[0]).join(', '));
  assert.deepEqual(h.errors,[]);
  await h.p.close();
 }
 for(const group of Object.values(frames))assert.deepEqual(Object.keys(group).sort(),[...keys].sort());
 const canvas=await browser.newPage();
 const sheet=await canvas.evaluate(async({entries,strip,cards,frames,build})=>{
  const load=async src=>{const img=new Image();img.src=src;await img.decode();return img};
  const bar=await load(strip),ctx=document.createElement('canvas').getContext('2d');
  ctx.canvas.width=1140;ctx.canvas.height=1420;
  ctx.fillStyle='#090b16';ctx.fillRect(0,0,1140,1340);
  const label=(s,x,y,size,fill='#dce6fd',weight=400)=>{
   ctx.font=weight+' '+size+'px system-ui';ctx.fillStyle=fill;ctx.fillText(s,x,y);
  };
  const accent='#7ae4cc',muted='#a3afcb';
  label('Arena    /    Second playtest',30,42,24,'#edf4ff',630);
  ctx.textAlign='right';
  label('Icon inspection    ·    '+build,1114,40,15,muted);
  ctx.textAlign='left';
  for(const [kind,x] of [['18 abilities',30],['15 triggers',596]]){
   label(kind,x,96,19,accent,600);
   ctx.textAlign='center';
   for(const [i,t] of ['Shop','Fight','Gallery','Phone'].entries())label(t,x+262+i*72,96,13,muted);
   ctx.textAlign='left';
  }
  for(const [i,{key,name}] of entries.entries()){
   const x=i<18?30:596,y=145+(i<18?i:i-18)*66;
   ctx.fillStyle='#1b2338';ctx.fillRect(x,y-33,518,1);
   label(name,x,y+5,16);
   for(const [j,g] of [[0,'shop'],[1,'fight'],[3,'phone']]){
    const img=await load(frames[g][key]);
    ctx.drawImage(img,x+262+j*72-img.width/2,y-img.height/2);
   }
   const pos=cards.find(c=>c.key===key);
   ctx.drawImage(bar,Math.round(pos.x),Math.round(pos.y),24,24,x+395,y-12,24,24);
  }
  label('Reading the sheet',596,1120,19,accent,600);
  ['Open at 100% to see each crop at its original size.',
   'Shop and fight use a 1280 × 720 viewport.',
   'Gallery shows the 24 px filter buttons.',
   'Phone shows shop tiles in a 390 × 844 viewport.',
   'All four columns use one device pixel per CSS pixel.',
   'The floor 7 saves are display fixtures using roster heroes.'
  ].forEach((s,i)=>label(s,596,1158+i*29,15,muted));
  label('Icons by Lorc, Delapouite and sbed from game-icons.net',596,1357,14,muted);
  label('Adapted as masks under CC BY 3.0',596,1381,14,muted);
  label('https://creativecommons.org/licenses/by/3.0/',596,1405,14,muted);
  return ctx.canvas.toDataURL();
 },{entries,strip,cards,frames,build:setup.data});
 fs.mkdirSync(path.dirname(out),{recursive:true});
 fs.writeFileSync(out,Buffer.from(sheet.split(',')[1],'base64'));
 console.log('33 masks in WASM and gallery, 132 native crops · '+out);
}finally{await browser.close()}
