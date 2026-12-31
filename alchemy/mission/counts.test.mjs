import test from 'node:test';
import assert from 'node:assert/strict';
import {Counts,day,retention} from './counts.mjs';
import {report,winsByFloor} from './report.mjs';
import {Records} from './stats.mjs';

const hour = day/24;
const hero = {looks:['Keeper'],trigger:'start',nodes:[
  {ability:'shield',level:4,parent:-1,dir:'L',key:34}],id:43};
const team = [hero];
const run = {floor:1,over:false,team:[],bench:[],offers:[{unit:hero,frozen:false}],seed:1337};
const start = {guest:7,run,command:'Start',options:{moves:false,fuse:false}};
const buy = {guest:7,run:{...run,team,offers:[null]},command:{Buy:{offer:0,place:0}},
  options:{moves:true,fuse:false}};
const fight = {guest:7,run:{...buy.run,floor:2},command:'StartFight',options:buy.options,
  battle:{floor:1,a:team,b:team,winner:'A',challenge:false,crown:false,id:89,seed:27,attacker:7,defender:33}};

function fixture(t) {
  let now = 0;
  const c = new Counts({source:'tower-fixture',season:2,build:'test',now:()=>now});
  t.after(()=>c.close());
  function send(result,at=now,player=7) {
    now = at;
    c.observe(player,result,!result.command && !result.battle);
  }
  return {c,send,read:at=>report(c,now=at)};
}

test('projected events, duplicate delivery, days, distinct restarts, read-only SQL and expiry',async t=>{
  const {c,send,read} = fixture(t);
  send(start);
  send(buy,100);
  send(fight,200);
  send({...fight,command:undefined},300);
  send({error:'secret input'});
  send({changed:true});
  send({...start,command:'Restart'},400);
  send({run},day);
  c.login(7);
  send(buy,day+10);
  const r = await read(day+20);
  assert.deepEqual(r.funnel,{firstShopServed:1,buy:{count:1,denominator:1},battle:{count:1,denominator:1},
    repeatRun:{count:1,denominator:1},anotherPlayDay:{count:1,denominator:1},sameVisitRestart:1});
  assert.equal(r.logins,1);
  assert.equal(r.kinds.Rejected,1);
  assert.equal(r.kinds.TitleChanged,1);
  assert.equal(r.fights,1);
  assert.equal(r.offered.Keeper,2);
  assert.equal(r.picked.Keeper,2);
  assert.equal(r.unfinished,1);
  assert.equal(r.lengths[0].state,'restarted');
  assert.match(await winsByFloor(c,day+20),/floor 1 █+ 1\/1/);
  const events = await c.query('SELECT * FROM events');
  assert.doesNotMatch(JSON.stringify(events),/guest|attacker|defender|seed|secret|entropy|cookie|profile|email|token|username|\\?"id\\?"/i);
  assert.equal(new Set(events.map(e=>e.person)).size,1);
  assert.equal(new Set(events.map(e=>e.visit)).size,2);
  for (const sql of ['DELETE FROM events','DROP TABLE totals','PRAGMA writable_schema=ON',"ATTACH ':memory:' AS other"]) {
    await assert.rejects(c.query(sql),/authorized/i);
  }
  const totals = await c.query('SELECT * FROM totals');
  await read(retention-1);
  assert.equal((await c.query('SELECT * FROM events')).length,events.length);
  await read(retention);
  assert.equal((await c.query('SELECT * FROM events')).length,events.length-1);
  await read(retention+day+10);
  assert.deepEqual(await c.query('SELECT * FROM events'),[]);
  assert.deepEqual(await c.query('SELECT * FROM totals'),totals);
  assert.doesNotMatch(JSON.stringify(totals),/person|visit|run"|timestamp|Keeper.*shield/);
});

test('first interruption per run, mature windows only and no inferred abandonment',async t=>{
  const {send,read} = fixture(t);
  send(start);
  send(buy);
  send(start,0,9);
  send(buy,0,9);
  send({run:buy.run},2*hour);
  send(fight);
  let r = await read(2*hour);
  assert.deepEqual(r.returns,{'1h':{count:0,denominator:2},'24h':{count:0,denominator:0},'7d':{count:0,denominator:0}});
  r = await read(day);
  assert.deepEqual(r.returns['24h'],{count:1,denominator:2});
  assert.equal(r.unfinished,2);
  r = await read(7*day);
  assert.deepEqual(r.returns['7d'],{count:1,denominator:2});
  assert.equal(r.funnel.sameVisitRestart,0);
});

test('unchanged wiring, preview rollback, seal and stack stay distinct',async t=>{
  const {c,send,read} = fixture(t);
  send(start);
  c.observe(7,{error:'rejected'},false,{MoveAbility:{key:'redacted'}});
  send({...buy,options:{moves:true,fuse:true}});
  send({...buy,command:{MoveAbility:{}}});
  const moved = {...hero,nodes:[{...hero.nodes[0],dir:'U'}]};
  send({...buy,run:{...buy.run,team:[moved]},command:{MoveAbility:{}}});
  for (const command of [{Fuse:{}},'Cancel',{Fuse:{}},'Seal',{Stack:{}}]) send({...buy,command});
  const r = await read(0);
  assert.deepEqual(r.moves,{use:{count:1,denominator:1},rejected:1,changed:1,unchanged:1});
  assert.deepEqual(r.fusion,{use:{count:1,denominator:1},rejected:0,opened:2,rolledBack:1,sealed:1});
  assert.equal(r.stacks,1);
});

test('private career crosses seasons, counts each fielded hero once, defenses exclude self and ordinary climbs',()=>{
  const records = new Records();
  records.commit(1,start);
  records.commit(1,fight);
  const battle = {...fight.battle,challenge:true,a:[hero,{...hero,looks:['Keeper','Bolla']}]};
  records.commit(1,{...fight,battle});
  records.commit(1,{...fight,battle:{...battle,defender:7,winner:'draw'}});
  records.commit(1,{...fight,battle:{...battle,winner:'B'}});
  records.commit(2,start);
  const {career,current} = records.read(7,2);
  assert.deepEqual(career,{runs:2,best:2,fights:4,wins:2,draws:1,titles:1,defenses:0,held:0,
    heroes:{Keeper:{fights:4,wins:2},Bolla:{fights:3,wins:1}}});
  assert.equal(current.fights,0);
  assert.equal(current.best,1);
  assert.equal(records.read(33,1).career.defenses,2);
  assert.equal(records.read(33,1).career.held,1);
});

test('a verified profile plays on a second device, with no identity payload or duplicated fight',async t=>{
  const {c,send,read} = fixture(t);
  send(start);
  send(buy);
  for (let i=0;i<3;i++) send(fight,i+1);
  c.login(7);
  send({run:fight.run},day+2);
  send(fight,day+3);
  send({...fight,command:undefined},day+4);
  const r = await read(day+5);
  assert.equal(r.fights,4);
  assert.equal(r.logins,1);
  assert.equal(r.funnel.firstShopServed,1);
  assert.equal(r.funnel.anotherPlayDay.count,1);
  assert.deepEqual(await c.query('SELECT count(DISTINCT visit) visits FROM events'),[{visits:2}]);
});
