// Two unnamed sessions on a disposable server. Only this process picks the
// rehearsal draws. The pages exercise the same HTTP surface as normal play.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {pathToFileURL} from 'node:url';
import {launch} from '../hand.mjs';
import {start} from './server.mjs';

const dir = 'target/guest-test/';
const rules = JSON.parse(fs.readFileSync(dir+'content.json')).rules_version;
const browser = await launch();
const {url,counts,close} = await start({draw:()=>rules===2 ? 2 : 0});
const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const errors = [];
async function send(c, data = {}, status = 200) {
  const r = await c.request.post(url+'/guest',{headers:{Origin:url,'X-Arena-Season':'1'},data});
  assert.equal(r.status(),status,JSON.stringify(data));
  if (status !== 200) return;
  const v = await r.json();
  assert.doesNotMatch(JSON.stringify(v.run),/"(opponent|rng|seed)":/);
  return v;
}
const command = (v,action) => ({revision:v.revision,player:v.guest,action});
async function enter(c, opponent) {
  let v = await send(c);
  assert.equal(v.height,10);
  assert.deepEqual(v.board.map(t=>t.floor),[3,4,5,6,7,8,9,10]);
  assert(v.board.every(t=>t.team.length && t.holder===null));
  for (let floor=1; floor<=3; floor++) {
    for (let offer=0; offer<(floor===1 ? 1 : 2); offer++) {
      const buy = command(v,{Buy:{offer,place:0}});
      v = await send(c,buy);
      assert.deepEqual(await send(c,buy),v);
      await send(c,{...buy,action:'Reroll'},409);
    }
    const battle = command(v,'StartFight');
    if (floor===3) {
      await send(c,battle,409);
      return v;
    }
    await send(c,{...battle,choice:{floor,version:0,challenge:true}},409);
    const result = await send(c,battle);
    assert.deepEqual(result.battle.a,v.run.team);
    if (opponent) assert.equal(result.battle.defender,opponent);
    v=result;
  }
}
async function ready(p) {
  await p.waitForFunction(()=>globalThis.game?.frames && game.state()?.t > .8,null,{timeout:90000});
  await p.evaluate(()=>{globalThis.gameTrace=s=>game.trace=JSON.parse(s); globalThis.gameAsked=()=>true});
}
try {
  const a=await browser.newContext(phone), b=await browser.newContext(phone);
  const first=await enter(a), second=await enter(b,first.guest);
  assert.notEqual(first.guest,second.guest);
  const p=await a.newPage();
  p.on('pageerror', e=>errors.push(e.message));
  await p.goto(url);
  await ready(p);
  const setup=await p.evaluate(()=>JSON.parse(gameSetup()));
  assert(!setup.tower && !setup.save && !setup.guest.battle);
  assert.deepEqual(setup.guest.run,first.run);
  assert(!await p.evaluate(()=>game.state().units.some(u=>u.home.startsWith('Foe'))));
  await p.keyboard.press('Space');
  await p.locator('#challenge').waitFor();
  const claim={...command(second,'StartFight'),choice:{floor:3,version:0,challenge:true}};
  const [won,duplicate]=await Promise.all([send(b,claim),send(b,claim)]);
  assert.deepEqual(won,duplicate);
  assert.equal(won.battle.winner,'A');
  assert.deepEqual(won.board[0].team,second.run.team);
  assert.equal(won.board[0].holder,second.guest);
  await send(b,{...claim,revision:won.revision},409); // Over, even with an old title version.
  await b.clearCookies();
  await send(b,claim,409);
  const replacement=await send(b);
  assert.notEqual(replacement.guest,second.guest);
  assert.deepEqual(replacement.board,won.board);
  await send(b,claim,409);
  await p.locator('#challenge').tap();
  await p.getByText(/Title changed/).waitFor();
  assert.match(await p.locator('#target').innerText(),new RegExp('Guest '+second.guest));
  assert.deepEqual((await send(a)).run,first.run);
  await p.getByText('Back to shop').tap();
  await p.waitForFunction(()=>!document.querySelector('#stage').inert && !game.state().fight);
  assert.deepEqual((await send(a)).run,first.run);
  await p.keyboard.press('Space');
  await p.locator('#challenge').waitFor();
  assert.equal(await p.locator('#change').textContent(),'');
  let dropped;
  await p.route('**/guest',async route=>{
    if (dropped) return route.continue();
    dropped=await (await route.fetch()).json();
    await route.abort();
  });
  await p.locator('#climb').tap();
  await p.waitForFunction(()=>game.trace && game.state().playing);
  assert.equal((await send(a)).revision,first.revision+1);
  assert.equal(dropped.run.floor,4);
  assert.equal(await p.evaluate(()=>game.trace.seed),dropped.battle.seed);
  const fights = await counts.query("SELECT count(*) n FROM events WHERE kind='StartFight'");
  assert.equal(fights[0].n,6); // two climbs per guest, one title, one retried climb
  const stats=await a.request.post(url+'/guest/stats',{headers:{Origin:url,'X-Arena-Season':'1'},data:{player:first.guest}});
  assert.equal((await stats.json()).career.fights,3);
  assert.equal((await a.request.post(url+'/test-count',{headers:{Origin:url,'X-Arena-Season':'1'},data:{}})).status(),404);
  await p.close();

  const crown=JSON.parse(fs.readFileSync(dir+'crown.json'));
  const template=fs.readFileSync(dir+'out/guest.html','utf8');
  const file=dir+'out/crown.html';
  fs.writeFileSync(file,template.replace('/* OFFLINE_DEFENSE */null',JSON.stringify(crown)));
  const demo=await browser.newPage(phone);
  demo.on('pageerror',e=>errors.push(e.message));
  await demo.goto(pathToFileURL(file).href);
  await ready(demo);
  await demo.locator('#board').tap();
  assert.equal(await demo.locator('#floors details').count(),10);
  assert.match(await demo.locator('#floors summary').first().innerText(),/Crown · Floor 12/);
  await demo.locator('#standings').getByText('Close',{exact:true}).tap();
  await demo.locator('#watch').tap();
  await demo.waitForFunction(()=>game.trace && game.state().playing);
  assert.equal(await demo.evaluate(()=>game.trace.winner),crown.defense.winner);
  assert.deepEqual(errors,[]);
  console.log('Tower OK: floor 1 opponents, hidden shops, stale boss, retry, lost storage and offline crown replay');
} finally {
  await browser.close();
  close();
}
