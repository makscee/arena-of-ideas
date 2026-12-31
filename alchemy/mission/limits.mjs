// Fixed, disposable loopback traffic. Never accepts a URL or a player save.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {start} from './server.mjs';
import {report} from './report.mjs';

function session(url) {
  let cookie = '';
  return async (data, status=200, path='', {origin=url,drop=false}={}) => {
    const response = await fetch(url+'/guest'+path, {
      method:'POST', signal:AbortSignal.timeout(15000), body:JSON.stringify(data),
      headers:{cookie,origin,'content-type':'application/json','x-arena-season':'1',
        'user-agent':'Arena rehearsal bot'}
    });
    assert.equal(response.status,status);
    if (drop) return response.body.cancel();
    if (response.headers.has('set-cookie')) cookie = response.headers.get('set-cookie').split(';')[0];
    const text = await response.text();
    if (status===200) return JSON.parse(text);
  };
}

async function race() {
  let draw;
  const {url,counts,close} = await start({draw:()=>draw});
  try {
    for (const floor of [3,10,11]) {
      const steps = JSON.parse(readFileSync('target/guest-test/route-'+floor+'.json'));
      const players = [session(url),session(url)];
      let shops;
      for (const [entropy,body] of steps) {
        draw = entropy;
        // The native test plays an extra climb between races. Always use
        // this server's displayed title version, not its fixture battle ID.
        shops = await Promise.all(players.map((send,i)=>{
          const choice = body.choice && {...body.choice,
            version:shops[i].board[body.choice.floor-3].version};
          return send({...body,choice,player:shops?.[i].guest});
        }));
      }
      const claims = shops.map(({guest,revision,board,run})=>{
        assert.equal(run.floor,floor);
        return {player:guest,revision,action:'StartFight',
          choice:{floor,version:board[floor-3].version,challenge:true}};
      });
      const claim = i=>players[i](claims[i]);
      draw = 123;
      // Both requests reached the server, but neither client gets its body.
      await Promise.all(players.map((send,i)=>send(claims[i],200,'',{drop:true})));
      draw = 456;
      const results = await Promise.all([claim(0),claim(1)]);
      const i = results.findIndex(r=>r.battle?.winner==='A');
      assert(i>=0);
      const win = results[i], stale = results[1-i];
      const title = win.board[floor===3 ? 0 : floor-2];
      assert.equal(title.holder,win.guest);
      assert.deepEqual(title.team,shops[i].run.team);
      assert(stale.changed && !stale.battle);
      assert.deepEqual(stale.board,win.board);
      assert.deepEqual(stale.run,shops[1-i].run);
      assert.equal(stale.revision,shops[1-i].revision);
      assert.deepEqual(win.battle.b,shops[i].board[floor-3].team);
      assert.deepEqual(await claim(i),win);
      for (const [j,send] of players.entries()) {
        const stats = await send({player:shops[j].guest},200,'/stats');
        assert.equal(stats.current.fights,floor-1+Number(i===j));
        assert.equal(stats.current.titles,Number(i===j));
      }
      console.log('Concurrent claim OK, floor',floor,'now held at',title.floor);
    }
    const r = await report(counts);
    assert.equal(r.kinds.TitleChanged,6);
    assert.equal(r.fights,2*(2+9+10)+3);
    assert.equal(r.source,'tower-fixture');
  } finally { close(); }
}

async function burst(n) {
  const {url,counts,close} = await start({deliver:()=>{}});
  try {
    const timings = [];
    const startTime = performance.now();
    const guests = await Promise.all(Array.from({length:n},async ()=>{
      const send = session(url);
      async function time(body) {
        const t = performance.now();
        const result = await send(body);
        timings.push(performance.now()-t);
        return result;
      }
      const {guest:player,revision} = await time({});
      const buy = await time({player,revision,action:{Buy:{offer:0,place:0}}});
      const fight = {player,revision:buy.revision,action:'StartFight'};
      const [a,b] = await Promise.all([time(fight),time(fight)]);
      assert.deepEqual(a,b);
      assert.equal(a.battle.attacker,player);
      return {send,player};
    }));
    const elapsed = performance.now()-startTime;
    assert.equal(new Set(guests.map(g=>g.player)).size,n);
    const metrics = await counts.measure();
    assert.equal(metrics.lost,0);
    const r = await report(counts);
    assert.equal(r.source,'tower-fixture');
    assert.equal(r.funnel.battle.count,n);
    assert.equal(r.fights,n);
    timings.sort((a,b)=>a-b);
    console.log('Bot fixtures only', {guests:n,requests:timings.length,ms:elapsed,
      p95ms:timings[Math.ceil(.95*timings.length)-1],maxMs:timings.at(-1),metrics});
    const {send,player} = guests[0];
    await send({},403,'',{origin:'https://invalid.example'});
    await send({seed:4954},400);
    await send({player,revision:0,action:'Reroll'},409);
    await send({player:guests[1].player},403,'/stats');
    await send({player},404,'/events');
    for (const length of [4096,4097]) {
      const body = {player:0,op:'name',name:''};
      body.name = 'x'.repeat(length-JSON.stringify(body).length);
      const reply = await send(body,length===4096 ? 200 : 413,'/profile');
      if (reply) assert(reply.error);
    }
    const begin = {player,op:'begin',method:'Email',slot:'A'};
    const proofs = await Promise.all(Array.from({length:16},()=>send(begin,200,'/profile')));
    assert.equal(new Set(proofs.map(p=>p.id)).size,16);
    assert(proofs.every(p=>p.id));
    assert.deepEqual((await send({player,op:'read'},200,'/profile')).linked,[]);
    assert.equal((await send({player},200,'/stats')).career.fights,1);
    console.log('ASCII 4096 parsed, 4097 refused. All 16 simulated requests issued.');
  } finally { close(); }
}

await race();
await burst(64);
