import { test } from 'node:test';
import assert from 'node:assert/strict';
import { board, collector, eligible, observe } from './measure.mjs';

test('ordinary guests only', () => {
  assert(eligible({},false,false));
  for (const hash of ['#hold','#seed=0','#try=a','#save=test','#show','#tune=b','#cast','#test'])
    assert(!eligible({hash},false,false));
  assert(!eligible({search:'?test'},false,false));
  assert(!eligible({},true,false));
  assert(!eligible({},false,true));
});

test('refusal, deduplication, expiry in an open tab and opt-out', () => {
  let disk, time = 0, serial = 0;
  const storage = {getItem:()=>disk,setItem:(k,v)=>{disk=v;}};
  const m = collector({storage,now:()=>time,random:()=> 'ephemeral-'+(++serial)});
  m.emit('visit');
  assert.equal(disk,undefined);
  m.allow(true);
  m.emit('visit');
  m.emit('inviteClick');
  assert(!m.retry());
  assert(!disk.includes('ephemeral'));
  time = 30*86400000-1;
  assert.equal(m.report().events.length,2);
  time++;
  assert(!m.retry());
  const counts = {visit:1,firstVisit:1,inviteClick:1,'visitsWith/inviteClick':1};
  assert.deepEqual(m.report(),{counts,offline:false,events:[]});
  assert.deepEqual(JSON.parse(disk),{counts});
  m.allow(true);
  m.emit('visit');
  m.allow(false);
  assert(!m.retry());
  assert.equal(m.report().events.length,0);
});

const content = {heroes:[{name:'Bolla'}],triggers:{start:{}},abilities:{grow:{}}};
const unit = {home:'Row(0)',data:{looks:['Bolla','private'],trigger:'start',seed:123,
  nodes:[{ability:'grow',level:4,parent:-1,dir:'U',login:'private'}]}};
test('project only roster fields and player positions', () => {
  const view = board({floor:1, units:[unit,{home:'Foe(0)',data:{}},{...unit,home:'Offer(2)'}]},content);
  assert.equal(view.team.length,1);
  assert.deepEqual(view.team[0].names,['Bolla']);
  assert.equal(view.offers[2],'Bolla');
  assert.doesNotMatch(JSON.stringify(view),/private|login|seed|Foe/);
});

test('late opt-in ignores earlier actions, drag cancellation and level-only stack', () => {
  const events = [];
  const sample = observe(content,(kind,fields)=>events.push({kind,...fields}));
  const shop = {log:1,last:['Buy'],floor:1,units:[unit,{...unit,home:'Offer(0)'}],legal:[]};
  sample(shop);
  sample({...shop,held:'Tile("1", "1", [0.0 0.1])'});
  sample(shop);
  const stack = structuredClone(unit);
  stack.data.nodes[0].level += 4;
  sample({...shop,log:2,last:['BuyAndStack'],units:[stack]});
  assert.deepEqual(events.map(e=>e.kind),['shop','offers','moveAttempt','moveCancel','buy','stack']);
  assert.equal(events.at(-2).hero,'Bolla');
  assert.equal(events.at(-1).team[0].nodes[0].level,8);
});

test('swapping the rival trigger is not an ability drag', () => {
  const events = [];
  const sample = observe(content,kind=>events.push(kind));
  const preview = {log:3,last:['open'],floor:3,units:[unit],legal:[]};
  sample(preview);
  sample({...preview,held:'Tile("1", "r", [0.0 0.1])'});
  sample({...preview,log:4,last:['SwapTrigger']});
  assert.deepEqual(events,['shop','offers','swapTrigger']);
});
