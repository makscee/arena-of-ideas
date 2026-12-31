import test from 'node:test';
import assert from 'node:assert/strict';
import {History, player, publicFight} from './history.mjs';

const unit = {id:2, looks:['A'], p:1, hp:2, trigger:'start', battles:1,
  nodes:[{ability:'shot',level:2,key:2,parent:-1,dir:'R',owner:'private'}], profile:'private'};
const fight = {id:1, floor:6, attacker:13, defender:7, challenge:true, crown:false, winner:'A',
  seed:12, engine:'original', rules:2, content:'old', a:[unit], b:[unit], email:'private'};
const template = 'const versions = {"engine":"original","rules":2,"content":"old"};\n/* RECORDED_FIGHT */null\n';
const render = player(template);

test('share only the recorded fight, even after nested private fields are added', () => {
  const clean = publicFight(fight);
  assert.deepEqual(Object.keys(clean).sort(), ['a','b','content','engine','floor','rules','seed','winner']);
  assert.doesNotMatch(JSON.stringify(clean),/private|profile|owner|attacker|defender|email/);
  assert(!render({...fight,a:[{...unit,looks:['</script>']}]}).includes('</script>'));
  for (const k of ['engine','content','rules']) assert.throws(()=>render({...fight,[k]:0}),/Wrong replay/);
});

test('retry, held defense, defeat, unrelated guest and later roster', () => {
  const history = new History();
  const first = structuredClone(fight);
  history.record(first,render,1);
  history.record(first,render,1);
  const old = history.forGuest(7)[0].link;
  first.a[0].nodes[0].level++;
  first.b[0].looks.pop();
  history.record({...fight,id:2,winner:'B'},render,1);
  history.record({...fight,id:1,defender:null,content:'new'},player(template.replace('old','new')),2);
  assert.deepEqual(history.forGuest(13).map(f=>f.season),[2,1,1]);
  assert.equal(history.forGuest(13).length,3);
  assert.deepEqual(history.forGuest(7).map(f=>f.winner),['B','A']);
  assert.deepEqual(history.forGuest(1),[]);
  assert.equal(history.open('/replay/1'),undefined);
  assert.equal(history.open(old),render(fight));
  assert.match(history.open(history.forGuest(13)[0].link),/"content":"new"/);
});
