import test from 'node:test';
import assert from 'node:assert/strict';
import {Profiles} from './profiles.mjs';

function fixture() {
  let now = 0;
  const inbox = [], logins = [];
  const profiles = new Profiles(()=>now,message=>inbox.push(message));
  function device(guest = false) {
    let token;
    const set = value => { token = value; };
    const player = guest ? profiles.guest(token,set) : null;
    const post = (op,fields={}) => profiles.handle(token,{op,player,...fields},set,p=>logins.push(p));
    return {player,post,begin:(method,slot='A')=>post('begin',{method,slot}).id,
      confirm:(id,fields)=>post('confirm',{id,...fields}),open:()=>profiles.guest(token,set)};
  }
  return {device,inbox,logins,expire:()=>{now += 300_000;}};
}

for (const method of ['Discord','Telegram','Email']) {
  test(method+' requires a fresh proof for each link and return',()=>{
    const {device,inbox,logins,expire} = fixture();
    const a = device(true), b = device(true);
    function proof() {
      const delivery = inbox.at(-1);
      assert.equal(delivery.method,method);
      if (method === 'Email') return {code:delivery.code};
      delivery.approve();
      return {};
    }
    const fail = d => {
      let id = d.begin(method);
      assert(d.confirm(id,{approved:true}).error);
      id = d.begin(method);
      assert(d.confirm(id,method==='Email' ? {code:'wrong'} : {}).error);
      id = d.begin(method);
      const fields = proof();
      assert(d.post('cancel',{id}).cancelled);
      assert(d.confirm(id,fields).error);
      id = d.begin(method);
      expire();
      assert(d.confirm(id,proof()).error);
      id = d.begin(method);
      const stale = proof();
      d.begin(method);
      assert(d.confirm(id,stale).error);
    };
    fail(a);
    assert.deepEqual(a.post('read').linked,[]);
    const id = a.begin(method), fields = proof();
    assert(b.confirm(id,fields).error);
    assert.deepEqual(a.confirm(id,fields).linked,[method]);
    assert(a.confirm(id,fields).error);
    assert(b.confirm(b.begin(method),proof()).error);
    assert.deepEqual(b.post('read').linked,[]);
    assert(a.confirm(a.begin(method,'B'),proof()).error);
    const c = device();
    fail(c);
    assert(c.confirm(c.begin(method,'B'),proof()).error);
    const returning = c.begin(method), proofOfReturn = proof();
    assert(device().confirm(returning,proofOfReturn).error);
    assert.deepEqual(logins,[]);
    assert(c.confirm(returning,proofOfReturn).recovered);
    assert(c.confirm(returning,proofOfReturn).error);
    assert.deepEqual(logins,[a.player]);
  });
}

test('opening a new save cancels pending recovery and protects it against stale tabs',()=>{
  const {device,inbox,logins} = fixture();
  const a = device(true), b = device();
  const claim = a.begin('Discord');
  inbox.at(-1).approve();
  assert(a.confirm(claim).linked);
  const old = b.begin('Discord');
  inbox.at(-1).approve();
  const replacement = b.open();
  assert(b.confirm(old).error);
  assert(b.post('read',{player:a.player}).error);
  assert.deepEqual(b.post('read',{player:replacement}),{name:'',linked:[]});
  assert.deepEqual(logins,[]);
});
