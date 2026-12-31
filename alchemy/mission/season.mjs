// One disposable Rust arena, its guest page and its own reporting window.
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {Counts} from './counts.mjs';
import {player} from './history.mjs';

export async function openSeason(dir, season, walk, now) {
  const read = path => readFileSync(dir+'/'+path);
  const template = read('out/guest.html').toString();
  if (!template.includes('/* SEASON */null')) throw Error('Missing season in guest page');
  const guest = template.replace('/* SEASON */null',String(season));
  const render = player(read('out/replay.html').toString());
  const build = createHash('sha256').update(read('guest')).update(read('content.json')).digest('hex').slice(0,16);
  const engine = spawn('./guest', ['content.json', 'tower.json', ...(walk ? ['--walk'] : [])],
    {cwd:dir, stdio:['pipe','pipe','inherit']});
  const pending = [];
  const lines = createInterface({input:engine.stdout});
  let closed = false;
  function stopped() {
    closed = true;
    for (const done of pending.splice(0)) done({error:'arena stopped'});
  }
  engine.on('error',stopped);
  engine.stdin.on('error',stopped);
  lines.on('close',stopped);
  lines.on('line',line=>pending.shift()?.(JSON.parse(line)));
  function send(line) {
    return new Promise(done=>{
      if (closed || !engine.stdin.writable || engine.exitCode !== null) return done({error:'arena stopped'});
      pending.push(done);
      engine.stdin.write(line+'\n');
    });
  }
  try {
    const initial = await send('snapshot');
    render.check(initial);
    const counts = new Counts({build,season,source:walk ? 'walk-fixture' : 'tower-fixture',now});
    return {season,guest,render,counts,send,stop:()=>engine.stdin.end()};
  } catch (error) {
    engine.stdin.end();
    throw error;
  }
}
