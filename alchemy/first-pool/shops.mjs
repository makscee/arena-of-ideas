// node alchemy/first-pool/shops.mjs TRIAL/out/play.html [OUTPUT_DIR]
// Exercise both lines from each baked bookmark with the real shop controls.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {launch,open} from '../hand.mjs';

const [page,dir]=process.argv.slice(2);
assert(page,'shops.mjs TRIAL/out/play.html [OUTPUT_DIR]');
const read=name=>JSON.parse(fs.readFileSync(path.join(dir??path.dirname(path.dirname(page)),name)));
const report=read('shops.json'), examples=read('examples.json');
assert.equal(report.rules_version,2);
assert.deepEqual(report.shops.map(s=>s.key).sort(),Object.keys(examples).sort());
assert(new Set(report.shops.map(s=>s.seed)).size>=3);

function hidden(h) {
  assert(!h.st.fighting && !h.st.units.some(u=>u.home.startsWith('Foe')),'enemy visible in shop');
  for(const a of h.st.legal) if(a.Fuse) {
    for(const i of [a.Fuse.from,a.Fuse.into]) assert(h.place(i).data.battles>0,'fresh fusion');
  }
}

async function play(h,action) {
  hidden(h);
  assert(h.st.legal.some(a=>same(a,action)),JSON.stringify(action)+' missing');
  const offer=i=>h.offers().find(o=>o.home==='Offer('+i+')');
  const drag=async(from,to)=>{await h.drag(from,to);await h.drop()};
  if(action.Buy) {
    assert.equal(action.Buy.place,h.row().length);
    await drag(offer(action.Buy.offer).at,[32,h.st.start[1]]);
  } else if(action.BuyAndStack) {
    const {offer:i,into}=action.BuyAndStack;
    await drag(offer(i).at,()=>h.place(into).sky);
  } else if(action.Fuse) {
    const {from,into}=action.Fuse;
    await drag(h.place(from).at,()=>h.place(into).sky);
  } else if(action==='SwapTrigger') {
    await h.click(h.unit(h.st.merge).tiles.find(t=>t.key==='r').at);
  } else if(action==='Seal') {
    await h.click(h.st.seal);
  } else throw Error('Unsupported action '+JSON.stringify(action));
  await h.step(90);
  hidden(h);
}

async function check(browser,s,line) {
  const {key,seed,hash}=s, example=examples[key], branch=s.branches[line];
  assert.equal(hash,'#seed='+seed+'&try='+key);
  const h=await open(browser,{page,seed,hash:'&try='+key});
  try {
    await h.step(90);
    const setup=await h.p.evaluate(()=>{
      const {data,save,trial}=JSON.parse(gameSetup());
      return {data,save:JSON.parse(save),trial};
    });
    assert.equal(setup.trial,2);
    assert.equal(setup.data,report.build,'wrong content or tower file');
    assert.equal(example.fingerprint,report.fingerprint);
    assert(same(setup.save,{...example,data:report.build}),'missing or stale baked example');
    // A valid fragment alone is insufficient. Rust can reject a save and start on floor one.
    for(const k of ['gold','lives','floor']) assert.equal(h.st[k],s[k],k);
    assert.equal(h.st.record,example.best.hit);
    assert.deepEqual(h.row().map(u=>u.data),s.team);
    assert.deepEqual(s.bench.map((_,i)=>h.place(100+i)?.data??null),s.bench);
    assert.deepEqual(s.offers.map((_,i)=>{
      const u=h.offers().find(o=>o.home==='Offer('+i+')');
      return u?{unit:u.data,frozen:u.frozen}:null;
    }),s.offers);
    for(const a of branch.actions) await play(h,a);
    const save=await h.p.evaluate(()=>JSON.parse(game.saved));
    const {team,gold,offers}=branch;
    assert(same(save.run,{...example.run,team,gold,offers}),'browser run differs after '+branch.how);
    assert.deepEqual(save.path,example.path);
    assert.deepEqual(save.best,example.best);
    assert.deepEqual(h.row().map(u=>u.data),team);
    await h.go(h.st.start);
    hidden(h);
    await h.click(h.st.start);
    for(let i=0;i<30&&!h.st.playing;i++) await h.step(5);
    assert(h.st.playing && await h.p.evaluate(()=>game.trace?.events.length>0),'fight did not start');
    assert.deepEqual(h.errors,[]);
    console.log(hash,'floor',s.floor,'line',line+1,'ok');
  } finally {await h.p.close()}
}

const browser=await launch();
try {
  for(const s of report.shops) {
    assert.equal(s.branches.length,2);
    for(const line of [0,1]) await check(browser,s,line);
  }
} finally {await browser.close()}
