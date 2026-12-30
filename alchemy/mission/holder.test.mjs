import test from 'node:test';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';

test('winning against your own floor never records a lost defense', () => {
  const commands = [{}];
  let revision = 0;
  for (let run=0; run<2; run++) {
    if (run) commands.push({revision:revision++, restart:true});
    for (let floor=1; floor<=6; floor++) {
      if (floor<6) commands.push({revision:revision++, action:{Buy:{offer:0,place:0}}});
      commands.push({revision:revision++, action:'StartFight'});
    }
  }
  const input = commands.map(c=>JSON.stringify({...c,guest:1,entropy:0})).join('\n')+'\n';
  const lines = execFileSync('./guest',['content.json','tower.json','--walk'],
    {cwd:'target/guest-test',input,encoding:'utf8'}).trim().split('\n').map(s=>JSON.parse(s));
  assert.equal(lines.at(-1).battle.defender,1);
  assert.equal(lines.at(-1).battle.winner,'A');
  assert.equal(lines.at(-1).holder,1);
  assert.equal(lines.at(-1).defense,null);
});
