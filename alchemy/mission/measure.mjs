// Feed the same real, disposable six-floor Rust trajectory to the writer.
// Measure one queued transaction per revision, including indexes and totals.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdtempSync,rmSync,readFileSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {Counts} from './counts.mjs';
import {Records} from './stats.mjs';
import {report,winsByFloor} from './report.mjs';

const cwd = 'target/guest-test', runs = 40;
const requests = [{}];
for (let floor=1; floor<=6; floor++) {
  if (floor<6) requests.push({action:{Buy:{offer:0,place:0}}});
  requests.push({action:'StartFight'});
}
const input = requests.map((r,i)=>JSON.stringify({...r,guest:1,entropy:0,revision:i?i-1:null})).join('\n')+'\n';
const turns = execFileSync('./guest',['content.json','tower.json','--walk'],{cwd,input,encoding:'utf8'})
  .trim().split('\n').map(line=>JSON.parse(line));
assert.equal(turns.at(-1).battle.floor,6);
const dir = mkdtempSync(join(tmpdir(),'arena-measure-'));
const cutoff = Date.UTC(2026,11,1);
const counts = new Counts({source:'benchmark-fixture',season:1,build:turns.at(-1).battle.content,
  file:join(dir,'report.sqlite'),now:()=>cutoff});
try {
  const empty = await counts.measure();
  const start = performance.now();
  for (let i=1;i<=runs;i++) for (const turn of turns) counts.observe(i,turn,turn.command==='Start');
  const metrics = await counts.measure();
  const elapsed = performance.now()-start;
  assert.equal(metrics.lost,0);
  assert.equal(metrics.writes,runs*turns.length);
  const r = await report(counts,cutoff);
  assert.equal(r.fights,runs*6);
  assert.equal(r.funnel.battle.count,runs);
  console.log('Disposable SQLite · 40 copies of the six-floor walk',metrics,
    {bytesPerRun:(metrics.bytes-empty.bytes)/runs,drainMs:elapsed});
  console.log(await winsByFloor(counts,cutoff));
} finally {
  await counts.close();
  rmSync(dir,{recursive:true});
}

// An isolated phone preview using the exact scorecard and two fixture seasons.
const stats = new Records();
for (const turn of turns) stats.commit(1,turn);
for (const turn of turns.slice(0,7)) stats.commit(2,turn);
const template = readFileSync('alchemy/mission/guest.html','utf8');
const part = (from,to)=>template.slice(template.indexOf(from),template.indexOf(to,template.indexOf(from)));
writeFileSync(cwd+'/out/my-stats.html',`<!doctype html><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Arena · My stats</title>
${part('<style>','<header id="rail"')}
<style>body{background:#101425;text-align:center;padding:1em}dialog{text-align:left}</style>
<h1>Arena</h1><p>Two disposable seasons · no account or live data</p>
<header id="rail"><button id="open">My stats</button></header>
${part('<dialog id="stats"','<script type="module">')}
<script>
const el = id=>document.getElementById(id);
${part('function scorecard(', "el('mine').onclick")}
el('open').onclick = () => scorecard(${JSON.stringify(stats.read(1,2))});
el('open').click();
</script>`);
