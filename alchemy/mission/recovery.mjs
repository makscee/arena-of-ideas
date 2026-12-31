// The simulator inbox is accessible only to this test, never over HTTP.
import assert from 'node:assert/strict';
import {writeFileSync} from 'node:fs';
import {publicFight} from './history.mjs';
import {launch} from '../hand.mjs';
import {day,retention} from './counts.mjs';
import {report} from './report.mjs';
import {start} from './server.mjs';

let now = Date.UTC(2026,11,1);
const browser = await launch();
const inbox = [], errors = [], frames = [];
const {url,counts,close} = await start({walk:true,now:()=>now,deliver:m=>inbox.push(m)});
async function device(phone=false) {
  const page = await browser.newPage(phone ? {viewport:{width:844,height:390},isMobile:true,hasTouch:true} : {});
  page.on('pageerror', e=>errors.push(e.message));
  page.on('request',r=>{
    if (/^https?:/.test(r.url()) && ![url+'/',url+'/recover',url+'/guest',url+'/guest/stats',url+'/guest/profile'].includes(r.url()))
      errors.push('Unexpected request');
  });
  return page;
}
async function post(p,path,data,status=200) {
  const r = await p.request.post(url+'/guest'+path,{headers:{Origin:url,'X-Arena-Season':'1'},data});
  assert.equal(r.status(),status);
  if (status===200) return r.json();
}
const shop = p=>post(p,'',{});
const stats = (p,player)=>post(p,'/stats',{player});
const profile = (p,player)=>post(p,'/profile',{op:'read',player});
const ready = p=>p.waitForFunction(()=>globalThis.game?.frames && game.state()?.t>.8,null,{timeout:90000});
async function fight(p,view,retry=false) {
  const player = view.guest;
  if (view.run.floor<6) view = await post(p,'',{player,revision:view.revision,action:{Buy:{offer:0,place:0}}});
  const action = {player,revision:view.revision,action:'StartFight'};
  const result = await post(p,'',action);
  if (retry) assert.deepEqual(await post(p,'',action),result);
  return result;
}
async function begin(p,method) {
  await p.locator('#methods').getByText(method,{exact:true}).click();
  await p.locator('#proof').waitFor();
  const proof = inbox.at(-1);
  assert.equal(proof.method,method);
  assert.equal(proof.purpose,p.url().endsWith('/recover')?'return':'link');
  return proof;
}
async function confirm(p,method) {
  const proof = await begin(p,method);
  if (method==='Email') await p.fill('#mail-code',proof.code);
  else proof.approve();
  await p.click('#confirm');
}
async function recover(method) {
  const p = await device();
  await p.goto(url+'/recover');
  if (method==='Discord') await capture(p,'Before opening a new shop, choose the linked method and verify again.');
  await confirm(p,method);
  await p.waitForURL(url+'/');
  await ready(p);
  return p;
}
async function capture(p,caption) {
  const image = await p.screenshot({type:'jpeg',quality:85});
  frames.push('<figure><figcaption>'+caption+'</figcaption><img alt="" src="data:image/jpeg;base64,'+
    image.toString('base64')+'"></figure>');
}
function privateCheck(value) {
  const text = JSON.stringify(value);
  assert(!/PrivateFox|discord|telegram|email|nickname|cookie|token|"linked"|identity|credential|password|mail-code/i.test(text));
  for (const {code} of inbox) if (code) assert(!text.includes('"'+code+'"'));
}
try {
  const phone = await device(true);
  let v = await shop(phone);
  const player = v.guest;
  for (let i=0;i<3;i++) v = await fight(phone,v);
  const original = await shop(phone);
  await phone.goto(url);
  await ready(phone);
  await phone.tap('#my-save');
  await phone.locator('#personal').waitFor();
  assert.match(await phone.innerText('#protection'),/loses an unlinked save/);
  await capture(phone,'After three fights on the phone, linking is still optional.');
  await phone.fill('#nickname','PrivateFox');
  await phone.tap('#rename');
  await phone.getByText('Name saved.').waitFor();
  const before = counts.report();
  const cancelled = await begin(phone,'Discord');
  await phone.tap('#dismiss');
  await phone.locator('#methods').waitFor();
  cancelled.approve();
  await begin(phone,'Telegram');
  await phone.route('**/guest/profile',route=>route.abort(),{times:1});
  await phone.tap('#dismiss');
  await phone.getByText(/Connection lost/).waitFor();
  assert.equal(await phone.innerText('#dismiss'),'Close');
  await phone.tap('#dismiss');
  await phone.locator('#profile').waitFor({state:'hidden'});
  await phone.tap('#my-save');
  assert.deepEqual(await profile(phone,player),{name:'PrivateFox',linked:[]});
  assert.deepEqual(await post(phone,'',{player}),original);
  for (const method of ['Discord','Email','Telegram']) {
    await confirm(phone,method);
    await phone.getByText('Linked. Your run is unchanged.').waitFor();
  }
  assert.deepEqual(counts.report(),before);
  await capture(phone,'All three methods now recover the same guest. No login or invitation was counted.');
  await phone.tap('#dismiss');
  assert.deepEqual(await post(phone,'',{player}),original);
  const three = await stats(phone,player);
  assert.equal(three.career.fights,3);
  assert.equal((await report(counts,now)).logins,0);
  now += day;
  const laptop = await recover('Discord');
  assert.deepEqual(await shop(laptop),original);
  assert.deepEqual(await stats(laptop,player),three);
  assert.equal((await profile(laptop,player)).name,'PrivateFox');
  await capture(laptop,'The next day on a laptop, the same shop opens on floor four.');
  v = await fight(laptop,v,true);
  const r = await report(counts,now);
  assert.equal(r.funnel.firstShopServed,1);
  assert.equal(r.runs,1);
  assert.equal(r.logins,1);
  assert.equal(r.fights,4);
  assert.equal(r.funnel.anotherPlayDay.count,1);
  const events = await counts.query('SELECT * FROM events');
  assert.equal(new Set(events.map(e=>e.person)).size,1);
  assert.equal(new Set(events.filter(e=>e.kind==='StartFight').map(e=>Math.floor(e.at/day))).size,2);
  assert.equal(events[0].at,Date.UTC(2026,11,1));
  assert.equal((await stats(phone,player)).current.fights,4);
  await laptop.click('#mine');
  await laptop.getByText(/of 4 fights/).waitFor();
  await capture(laptop,'The fourth fight counts once, even after retrying. One run across two play days.');
  await laptop.close();
  v = await fight(phone,v);
  v = await fight(phone,v);
  assert.equal(v.holder,player);
  const email = await recover('Email');
  assert.deepEqual(await shop(email),await shop(phone));
  assert.equal((await shop(email)).holder,player);
  assert.equal((await stats(email,player)).current.titles,1);
  await email.close();

  const other = await device();
  // A fresh desktop uses the mouse and resumes a different guest's own shop.
  await other.goto(url);
  await ready(other);
  const setup = () => other.evaluate(()=>JSON.parse(gameSetup()).guest);
  const initial = await setup();
  assert.equal(initial.run.team.length,0);
  const box = await other.locator('#stage').boundingBox();
  const [from,to] = await other.evaluate(()=>{
    const s = game.state();
    return [s.units.find(u=>u.home==='Offer(0)').at,[605,s.start[1]]];
  });
  const move = ([x,y])=>other.mouse.move(box.x+x*box.width/1280,box.y+y*box.height/720);
  await move(from);
  await other.mouse.down();
  await move(to);
  await other.waitForFunction(()=>game.state().aim==='Slot(0)');
  const bought = other.waitForResponse(r=>r.url()===url+'/guest');
  await other.mouse.up();
  const purchase = await (await bought).json();
  assert.deepEqual(purchase.run.team,[initial.run.offers[0].unit]);
  await other.reload();
  await ready(other);
  const resumed = await setup();
  assert.equal(resumed.guest,initial.guest);
  assert.deepEqual(resumed.run,purchase.run);
  let rival = await post(other,'',{player:resumed.guest,revision:resumed.revision,action:'StartFight'});
  for (let i=1;i<6;i++) rival = await fight(other,rival);
  assert.equal(rival.holder,rival.guest);
  const defended = await shop(phone);
  assert.deepEqual(defended.defense,rival.battle);
  const history = p=>p.request.get(url+'/guest/history',{headers:{'X-Arena-Player':String(player)}});
  const fights = await (await history(phone)).json();
  assert.equal(fights.length,7);
  assert.equal(fights[0].defender,player);
  assert.equal((await history(other)).status(),403);
  const record = await stats(phone,player);
  assert.equal(record.career.defenses,1);
  assert.equal(record.current.titles,1);
  await post(other,'/stats',{player},403);
  assert((await profile(other,player)).error);
  const attempt = await post(other,'/profile',{player:rival.guest,op:'begin',method:'Discord',slot:'A'});
  inbox.at(-1).approve();
  assert((await post(other,'/profile',{player:rival.guest,op:'confirm',id:attempt.id})).error);
  assert.equal((await report(counts,now)).logins,2);
  assert.deepEqual(await shop(phone),defended);
  assert.deepEqual((await shop(other)).run,rival.run);
  assert.deepEqual((await profile(other,rival.guest)).linked,[]);
  await other.context().clearCookies();
  const fresh = await shop(other);
  assert.notEqual(fresh.guest,rival.guest);
  assert.equal(fresh.holder,rival.guest);
  assert.deepEqual(fresh.boss,rival.battle.a);
  await post(other,'/stats',{player:rival.guest},403);
  privateCheck([original,v,defended,rival,fresh,record,events,r,await counts.query('SELECT * FROM events'),
    await counts.query('SELECT * FROM totals'),await phone.evaluate(()=>JSON.parse(gameSetup()).guest)]);
  now += retention;
  counts.expire();
  assert.deepEqual(await counts.query('SELECT * FROM events'),[]);
  await phone.context().clearCookies();
  const telegram = await recover('Telegram');
  assert.deepEqual(await shop(telegram),defended);
  assert.deepEqual(await stats(telegram,player),record);
  assert.deepEqual(await (await history(telegram)).json(),fights);
  assert.equal((await history(phone)).status(),403);
  const replay = await (await phone.request.get(url+fights[0].link)).text();
  const payload = JSON.parse(replay.match(/const original = (\{.*\});/)[1]);
  assert.deepEqual(payload,publicFight(defended.defense));
  privateCheck([fights,payload]);
  assert.deepEqual(await profile(telegram,player),{name:'PrivateFox',linked:['Discord','Email','Telegram']});
  assert.equal((await stats(other,fresh.guest)).career.fights,0);
  await post(other,'/stats',{player},403);
  assert.equal((await report(counts,now)).logins,1);
  privateCheck(await counts.query('SELECT * FROM events'));
  assert.deepEqual(errors,[]);
  writeFileSync('target/guest-test/out/recovery.html',`<!doctype html><meta charset="utf-8">
    <meta name="viewport" content="width=device-width,initial-scale=1"><title>Arena · Guest recovery</title>
    <style>body{background:#101425;color:#e2ebff;font:16px/1.5 system-ui;max-width:900px;margin:auto;padding:16px}
    figure{margin:0 0 32px}img{width:100%;margin-top:8px}h1{color:#4fe0c8}</style>
    <h1>One guest, two devices</h1><p>Recorded rehearsal · Simulated accounts only</p>${frames.join('')}`);
  console.log('Recovery OK: one profile, two play days, four fights, three verified methods, private records after expiry');
} finally {
  await browser.close();
  close();
}
