// The operator switches between the mission build and the pinned disposable
// overlay. Only this fixture controls the server draws. No save imports.
import assert from 'node:assert/strict';
import {writeFileSync} from 'node:fs';
import {launch} from '../hand.mjs';
import {retention} from './counts.mjs';
import {report} from './report.mjs';
import {checkReplay} from './replay.mjs';
import {start} from './server.mjs';

let now = Date.UTC(2026,11,1), draw = 2, proof;
const arena = await start({draw:()=>draw,now:()=>now,deliver:m=>proof=m});
const {url,counts:first} = arena;
const browser = await launch();
const phone = {viewport:{width:844,height:390}, isMobile:true, hasTouch:true};
const stale = await browser.newPage(phone), fresh = await browser.newPage(phone);
const anon = await browser.newContext(phone);
const frames = [];
async function capture(caption) {
  const shot = await fresh.screenshot({type:'jpeg',quality:85});
  frames.push('<h2>'+caption+'</h2><img alt="" src="data:image/jpeg;base64,'+shot.toString('base64')+'">');
}
async function post(page,season,data={},path='',status=200) {
  const r = await page.request.post(url+'/guest'+path,{
    headers:{Origin:url,'X-Arena-Season':String(season)},data
  });
  assert.equal(r.status(),status,JSON.stringify(data));
  if (status===200) return r.json();
}
async function verify(page,season,player) {
  const account = fields=>post(page,season,{player,...fields},'/profile');
  const {id} = await account({op:'begin',method:'Discord',slot:'A'});
  proof.approve();
  const reply = await account({op:'confirm',id});
  if (player) assert.deepEqual(reply.linked,['Discord']);
  else assert(reply.recovered);
}
const stats = (p,s,player)=>post(p,s,{player},'/stats');
const history = async (p,player)=>(await p.request.get(url+'/guest/history',
  {headers:{'X-Arena-Player':String(player)}})).json();
const ready = p=>p.waitForFunction(()=>globalThis.game?.frames && game.state()?.t>.8,null,{timeout:90000});

async function play(page,season,view,challenge) {
  let firstFight;
  const act = fields=>post(page,season,{player:view.guest,revision:view.revision,...fields});
  for (let floor=1; floor<=(challenge ? 3 : 7); floor++) {
    assert.equal(view.run.floor,floor);
    for (let offer=0; offer<(floor===1 ? 1 : floor<=3 ? 2 : 0); offer++) {
      view = await act({action:{Buy:{offer,place:0}}});
    }
    if (!challenge) draw = [8,8,8,0,17,17,17][floor-1];
    const choice = floor>=3 ? {floor,version:view.board[floor-3].version,challenge} : undefined;
    view = await act({action:'StartFight',choice});
    firstFight ??= view.battle;
  }
  if (challenge) assert.equal(view.board[0].holder,view.guest);
  return {view,firstFight};
}

try {
  const local = async ()=>(await (await fetch(url+'/local')).text()).match(/KEY='([^']+)'/)[1];
  const saveKey = await local();
  await stale.goto(url);
  await ready(stale);
  const initial = await post(stale,1), player = initial.guest;
  await verify(stale,1,player);
  const old = await play(stale,1,initial,true);
  const restart = await post(stale,1,{player,revision:old.view.revision,restart:true});
  const {view:eight} = await play(stale,1,restart,false);
  assert.equal(eight.run.floor,8);
  assert.equal(eight.run.over,false);
  const prior = await stats(stale,1,player);
  assert.equal(prior.current.titles,1);
  assert.equal(prior.current.fights,10);
  const rows = await history(stale,player);
  const oldUrl = url+rows.at(-1).link;
  const before = await checkReplay(anon,oldUrl,old.firstFight);
  await assert.rejects(arena.switchSeason('target/missing-build'));
  assert.deepEqual((await post(stale,1)).run,eight.run);

  assert.equal(await arena.switchSeason('target/season-two'),2);
  assert.equal(await local(),saveKey);
  const second = arena.counts;
  await verify(fresh,2,null);
  draw = 0;
  const start = await post(fresh,2);
  assert.equal(start.guest,player);
  assert.deepEqual(start.finals,[{season:1,board:eight.board}]);
  assert.equal(start.height,10);
  assert(start.board.every(t=>!t.holder && t.version===0));
  assert.notDeepEqual(start.board.map(t=>t.team),eight.board.map(t=>t.team));
  assert.equal(start.run.floor,1);
  assert.deepEqual(start.run.team,[]);
  assert.equal(start.revision,initial.revision);
  const empty = await stats(fresh,2,player);
  assert.deepEqual(empty.past,[{season:1,record:{...prior.current,archivedFloor:8}}]);
  assert.equal(empty.current.fights,0);
  assert.deepEqual(empty.career,{...prior.career,runs:prior.career.runs+1});

  // The old tab and the recovered shop both have revision zero.
  const baseline = [first.report(),second.report()];
  const rejected = stale.waitForResponse(r=>r.url()===url+'/guest');
  await stale.keyboard.press('r');
  assert.equal((await rejected).status(),409);
  await stale.getByText('Reload',{exact:true}).waitFor();
  await post(stale,1,{player,revision:0,restart:true},'',409);
  await post(stale,1,{player,revision:eight.revision,action:'StartFight',
    choice:{floor:8,version:0,challenge:true}},'',409);
  await post(stale,1,{},'',409);
  assert.deepEqual([first.report(),second.report()],baseline);
  assert.deepEqual(await post(fresh,2,{player}),start);
  assert.deepEqual(await stats(fresh,2,player),empty);

  const next = await play(fresh,2,start,true);
  assert.equal(old.firstFight.id,1);
  assert.equal(next.firstFight.id,1);
  assert.deepEqual([old.firstFight.rules,next.firstFight.rules],[2,3]);
  for (const key of ['engine','content','a','b']) assert.notDeepEqual(old.firstFight[key],next.firstFight[key]);
  const all = await history(fresh,player);
  assert.deepEqual(all.slice(3),rows);
  assert(all.slice(0,3).every(f=>f.season===2));
  assert.equal(new Set(all.map(f=>f.link)).size,13);
  const saved = await stats(fresh,2,player);
  assert.deepEqual(saved.past,empty.past);
  assert.deepEqual([saved.current.fights,saved.career.fights,saved.career.titles],[3,13,2]);
  const reports = await Promise.all([first,second].map(c=>report(c,now)));
  assert.deepEqual(reports.map(r=>[Number(r.season),r.fights,r.logins]),[[1,10,0],[2,3,1]]);
  assert.notEqual(reports[0].build,reports[1].build);
  now += retention;
  for (const c of [first,second]) {
    c.expire();
    assert.deepEqual(await c.query('SELECT * FROM events'),[]);
    assert((await c.query('SELECT * FROM totals')).length);
  }

  await fresh.goto(url);
  await ready(fresh);
  await fresh.locator('#board').tap();
  await fresh.locator('#boards').selectOption({index:1});
  assert.match(await fresh.locator('#floors summary').last().innerText(),/Floor 3 · You/);
  await fresh.locator('#standings').evaluate(panel=>panel.scrollTop=panel.scrollHeight);
  await capture('Season 1 · final holder on floor 3');
  await fresh.locator('#standings button').tap();
  await fresh.locator('#mine').tap();
  await fresh.locator('#past').selectOption({index:1});
  assert.match(await fresh.locator('#record').innerText(),/Run archived at floor 8/);
  await capture('Season 1 · the unfinished run');
  for (const [id,n,label] of [['current',3,'Season 2'],['career',13,'Career']]) {
    await fresh.locator('#'+id).tap();
    assert.match(await fresh.locator('#record').innerText(),new RegExp('of '+n+' fights'));
    await capture(label+' · '+n+' fights');
  }
  await fresh.locator('#stats form button').tap();
  const untouched = [first.report(),second.report()];
  await fresh.locator('#history').tap();
  const boundary = fresh.locator('#battles article').nth(2);
  await boundary.evaluate(row=>row.scrollIntoView({block:'start'}));
  assert.match(await boundary.innerText(),/Season 2/);
  assert.match(await fresh.locator('#battles article').nth(3).innerText(),/Season 1/);
  await capture('History · both seasons');
  const after = await checkReplay(anon,oldUrl,old.firstFight);
  assert.deepEqual(after.original,before.original);
  assert(after.html===before.html);
  await checkReplay(anon,url+all[2].link,next.firstFight);
  assert.deepEqual([first.report(),second.report()],untouched);
  assert.deepEqual(await stats(fresh,2,player),saved);
  assert.deepEqual(await history(fresh,player),all);
  const final = await post(fresh,2,{player});
  assert.deepEqual(final.finals,start.finals);
  assert.deepEqual(final.board,next.view.board);
  assert.deepEqual(final.run,next.view.run);
  writeFileSync('target/guest-test/out/seasons.html','<!doctype html><meta charset="utf-8">'+
    '<meta name="viewport" content="width=device-width,initial-scale=1"><title>Arena · Season switch</title>'+
    '<style>body{background:#101425;color:white;font:16px system-ui;max-width:844px;margin:auto;padding:1em}img{width:100%}</style>'+
    '<h1>Arena · Season switch</h1><p>One recovered guest on a disposable tower.</p>'+frames.join(''));
  console.log('Seasons OK · archived at 8, frozen holders, stale tab refused, 10 + 3 fights, both #1 replays edited and reset');
} finally {
  arena.close();
  await browser.close();
}
