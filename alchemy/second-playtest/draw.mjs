// An ordinary opening on the private tower, followed by a separate champion fixture.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {launch,open} from '../hand.mjs';

const page=process.argv[2], out=process.argv[3];
if(out)fs.mkdirSync(out,{recursive:true});
const browser=await launch();
const saved=h=>h.p.evaluate(()=>JSON.parse(game.saved));
const resume=s=>open(browser,{page,hash:'&save='+encodeURIComponent(JSON.stringify(s))});
async function neutral(h){
  const cues=await h.p.evaluate(()=>game.sounds.flatMap(([,e])=>(e.play||[]).map(c=>c[0])));
  assert(cues.length>0);
  assert(!cues.some(c=>['loss','heart','crack','lost','win','won'].includes(c)));
}
try {
  const h=await open(browser,{page,seed:7210367});
  await h.step(65);
  assert.equal(h.st.lives,4);
  await h.drag(h.offers()[0].at,[465,405]);
  await h.drop();
  await h.step(50);
  assert.equal(h.st.gold,2);
  assert(!h.st.units.some(u=>u.home.startsWith('Foe')));
  await h.click(h.st.start);
  await h.step(85);
  assert(h.st.playing);
  assert.equal(await h.p.evaluate(()=>game.trace.winner),'draw');
  const mid=await saved(h);
  assert.deepEqual(mid.path,[null]);
  const r=mid.run;
  assert.deepEqual(r.team[0].looks,['Bolla']);
  assert.deepEqual([r.floor,r.gold,r.lives,r.wins,r.losses,r.draws,r.team[0].battles],[2,6,4,0,0,1,1]);
  await h.click(h.st.skip);
  await h.step(115);
  assert(h.st.done);
  if(out)await h.shot(path.join(out,'recap.png'));
  await h.click(h.st.onward);
  await h.step(100);
  assert(!h.st.fighting);
  assert.deepEqual(await saved(h),mid);
  assert.deepEqual([h.st.floor,h.st.gold,h.st.lives],[2,6,4]);
  await neutral(h);
  if(out)await h.shot(path.join(out,'shop.png'));
  assert.deepEqual(h.errors,[]);
  await h.p.close();
  const next=await resume(mid);
  await next.step(60);
  assert.deepEqual([next.st.floor,next.st.gold,next.st.lives],[2,6,4]);
  assert.equal(next.row().length,1);
  assert.deepEqual(next.errors,[]);
  await next.p.close();
  console.log('Draw with Bolla, four hearts, second shop, neutral audio, reload OK');

  // Repeat this mirror at the top of a tower with a player-added champion.
  const prepared=structuredClone(mid);
  const champ={team:r.team,origin:{strategy:'player',wins:10,losses:0}};
  prepared.top=[[champ]];
  prepared.path.push(...Array(6).fill(true),false,false,false);
  Object.assign(prepared.run,{floor:11,wins:6,losses:3,lives:1,spare:2,gold:10,opponent:champ});
  prepared.run.offers.push(null);
  const last=await resume(prepared);
  await last.step(65);
  assert.deepEqual([last.st.floor,last.st.lives],[11,1]);
  await last.click(last.st.start);
  await last.step(85);
  assert.equal(await last.p.evaluate(()=>game.trace.winner),'draw');
  await last.click(last.st.skip);
  await last.step(115);
  assert(last.st.done);
  await last.click(last.st.onward);
  await last.step(180);
  const end=await saved(last);
  assert(last.st.over&&!last.st.won&&!last.st.fighting);
  assert.deepEqual([end.run.floor,end.run.lives,end.run.spare,end.run.draws],[11,1,2,2]);
  assert.deepEqual(end.top,prepared.top);
  assert.deepEqual(end.path,[...prepared.path,null]);
  await neutral(last);
  if(out)await last.shot(path.join(out,'champion.png'));
  assert.deepEqual(last.errors,[]);
  console.log('Player champion draw ends the run with one heart, two banked, no promotion');
} finally {
  await browser.close();
}
