// Test-only loopback transport. One Rust arena and one private counter per process.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createHash, randomInt} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {once} from 'node:events';
import {Profiles} from './profiles.mjs';
import {History, player} from './history.mjs';
import {Records} from './stats.mjs';
import {Counts} from './counts.mjs';

export async function start({walk = false, draw = () => randomInt(2**32), season = 1, now, deliver} = {}) {
  const dir = 'target/guest-test';
  const pages = new Map([['/', 'guest'], ['/local', 'local'], ['/visual-lab', 'visual-lab']].map(([url, name]) =>
    [url, readFileSync(dir+'/out/'+name+'.html')]));
  const history = new History(), render = player(readFileSync(dir+'/out/replay.html','utf8'));
  const engine = spawn('./guest', ['content.json', 'tower.json', ...(walk ? ['--walk'] : [])],
    {cwd:dir, stdio:['pipe','pipe','inherit']});
  const pending = [];
  const lines = createInterface({input:engine.stdout});
  lines.on('line', line => {
    const result = JSON.parse(line);
    if (result.battle) history.record(result.battle, render);
    pending.shift()(result);
  });
  lines.on('close', () => pending.splice(0).forEach(done => done({error:'arena stopped'})));
  const profiles = new Profiles(now, deliver), records = new Records();
  const build = createHash('sha256').update(readFileSync(dir+'/guest'))
    .update(readFileSync(dir+'/content.json')).digest('hex').slice(0,16);
  const counts = new Counts({build,season,source:walk ? 'walk-fixture' : 'tower-fixture',now});
  const sweep = setInterval(() => { profiles.expire(); counts.expire(); }, 60_000);
  const server = createServer(async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    const fail = code => res.writeHead(code).end();
    if (req.headers.host !== new URL(url).host) return fail(403);
    const cookie = 'arena_test_'+server.address().port;
    const token = req.headers.cookie?.split('; ').find(s => s.startsWith(cookie+'='))?.slice(cookie.length+1);
    if (req.method === 'GET') {
      if (req.url === '/guest/history') {
        const guest = profiles.player(token);
        if (!guest || req.headers['x-arena-player'] !== String(guest)) return fail(403);
        return res.writeHead(200, {'Content-Type':'application/json'}).end(JSON.stringify(history.forGuest(guest)));
      }
      if (req.url.startsWith('/replay/')) {
        const html = history.open(req.url);
        if (!html) return fail(404);
        return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8','Referrer-Policy':'no-referrer'}).end(html);
      }
      const [path, query] = req.url.split('?');
      if (path === '/recover' && !query) return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8'}).end(pages.get('/'));
      if (!pages.has(path)) return fail(404);
      const seed = new URLSearchParams(query).get('seed');
      if (seed !== null) return res.writeHead(302, {Location:'/local#seed='+encodeURIComponent(seed)}).end();
      return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8'}).end(pages.get(path));
    }
    if (req.method !== 'POST' || !['/guest', '/guest/stats', '/guest/profile'].includes(req.url)) return fail(404);
    if (req.headers.origin !== url || req.headers['content-type'] !== 'application/json') return fail(403);
    try {
      let raw = '';
      for await (const chunk of req) {
        raw += chunk;
        if (raw.length > 4096) return fail(413);
      }
      const body = JSON.parse(raw);
      if (!body || Array.isArray(body) || typeof body !== 'object') return fail(400);
      const setCookie = value => res.setHeader('Set-Cookie',
        cookie+'='+value+'; Path=/guest; HttpOnly; SameSite=Strict; Max-Age=2592000');
      res.setHeader('Content-Type','application/json');
      if (req.url === '/guest/profile') {
        const reply = profiles.handle(token,body,setCookie,player => {
          try { counts.login(player); } catch { counts.close(); }
        });
        return res.end(JSON.stringify(reply));
      }
      let player = profiles.player(token);
      if (req.url === '/guest/stats') {
        if (!player || player !== body.player || Object.keys(body).length !== 1) return fail(403);
        return res.end(JSON.stringify(records.read(player,season)));
      }
      if (Object.keys(body).some(k => !['action','restart','revision','choice','player'].includes(k))) return fail(400);
      if (!player) {
        if (Object.keys(body).length) return fail(409);
        player = profiles.guest(token,setCookie);
      }
      // A stale tab must never play under a replacement cookie.
      if (Object.keys(body).length && body.player !== player) return fail(409);
      const opening = !Object.keys(body).length;
      delete body.player;
      if (engine.exitCode !== null) return fail(503);
      const request = {...body, guest:player, entropy:draw()};
      const result = await new Promise(done => {
        pending.push(done);
        engine.stdin.write(JSON.stringify(request)+'\n');
      });
      if (result.command) records.commit(season,result);
      try { counts.observe(request.guest,result,opening,request.action); }
      catch { counts.close(); } // Losing reports must not lose a committed turn.
      delete result.command;
      delete result.options;
      res.writeHead(result.error ? 409 : 200, {'Content-Type':'application/json'}).end(JSON.stringify(result));
    } catch { fail(400); }
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const url = 'http://127.0.0.1:'+server.address().port;
  return {url, counts, close() {
    clearInterval(sweep);
    counts.close();
    server.close();
    server.closeAllConnections();
    engine.stdin.end();
  }};
}

if (import.meta.main) {
  // Only the operator's terminal can approve a simulated provider request.
  const {mkdtempSync, writeFileSync, rmSync} = await import('node:fs');
  const {tmpdir} = await import('node:os');
  const inbox = mkdtempSync(tmpdir()+'/arena-mail-');
  process.on('exit',()=>rmSync(inbox,{recursive:true,force:true}));
  const terminal = createInterface({input:process.stdin,output:process.stdout});
  let serial = 0, pending;
  terminal.on('line',line=>{
    if (pending && line === 'approve '+serial) {
      pending();
      pending = null;
      console.log('Approved. Confirm in the browser.');
    }
  });
  const arena = await start({walk:process.argv.includes('--walk'),
    deliver({method,slot,purpose,player,code,approve}) {
      const label = [method,slot,purpose,player ?? ''].join(' ');
      if (code) {
        const path = inbox+'/mail-'+slot;
        writeFileSync(path,code,{mode:0o600});
        console.log(label,'· open simulated mail at',path);
      } else {
        pending = approve;
        console.log(label,'· type approve',++serial,'to authorize this request');
      }
    }});
  terminal.on('SIGINT',()=>process.emit('SIGINT'));
  console.log('Disposable arena', arena.url, '· Ctrl-C to discard');
  process.once('SIGINT', () => { terminal.close(); arena.close(); });
}
