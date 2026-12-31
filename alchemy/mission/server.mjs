// Test-only loopback transport. Only the terminal can switch seasons.
import {createServer} from 'node:http';
import {createInterface} from 'node:readline';
import {randomInt} from 'node:crypto';
import {once} from 'node:events';
import {readFileSync} from 'node:fs';
import {Profiles} from './profiles.mjs';
import {History} from './history.mjs';
import {Records} from './stats.mjs';
import {openSeason} from './season.mjs';

export async function start({walk = false, draw = () => randomInt(2**32), season = 1, now, deliver} = {}) {
  // Shared seasons never replace the standalone game or its save key.
  const dir = 'target/guest-test';
  const pages = new Map([['/local',readFileSync(dir+'/out/local.html')],
    ['/visual-lab',readFileSync(dir+'/out/visual-lab.html')]]);
  let active = await openSeason(dir,season,walk,now);
  const history = new History(), profiles = new Profiles(now, deliver), records = new Records();
  const finals = [], reports = [active.counts];
  const sweep = setInterval(() => { profiles.expire(); for (const c of reports) c.expire(); }, 60_000);

  let switching = false;
  async function switchSeason(dir) {
    if (switching || walk) throw Error('Cannot switch this arena now');
    switching = true;
    let next;
    try {
      next = await openSeason(dir,active.season+1,false,now);
      // POSTs are paused. All previously accepted turns precede this snapshot
      // on the same pipe, including commands whose HTTP client disconnected.
      const {board,unfinished,error} = await active.send('snapshot');
      if (error) throw Error(error);
      records.archive(active.season,unfinished);
      finals.unshift({season:active.season,board});
      active.stop();
      active = next;
      reports.push(active.counts);
      return active.season;
    } catch (error) {
      next?.stop();
      next?.counts.close();
      throw error;
    } finally { switching = false; }
  }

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
      const page = path === '/' || (path === '/recover' && !query) ? active.guest : pages.get(path);
      if (!page) return fail(404);
      const seed = new URLSearchParams(query).get('seed');
      if (seed !== null) return res.writeHead(302, {Location:'/local#seed='+encodeURIComponent(seed)}).end();
      return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8'}).end(page);
    }
    if (req.method !== 'POST' || !['/guest', '/guest/stats', '/guest/profile'].includes(req.url)) return fail(404);
    if (req.headers.origin !== url || req.headers['content-type'] !== 'application/json') return fail(403);
    try {
      let raw = '';
      for await (const chunk of req) {
        raw += chunk;
        if (raw.length > 4096) return fail(413);
      }
      // Check after reading the entire body. A slow upload may span a switch.
      const {season,counts,render,send} = active;
      if (switching || req.headers['x-arena-season'] !== String(season)) return fail(409);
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
      const request = {...body, guest:player, entropy:draw()};
      const result = await send(JSON.stringify(request));
      if (result.battle) history.record(result.battle,render,season);
      if (result.board && !request.action && !request.restart && finals.length) result.finals = finals;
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
  return {url, switchSeason, get counts() { return active.counts; }, close() {
    clearInterval(sweep);
    for (const c of reports) c.close();
    server.close();
    server.closeAllConnections();
    active.stop();
  }};
}

if (import.meta.main) {
  // Only the operator's terminal can approve a simulated provider request.
  const {mkdtempSync, writeFileSync, rmSync} = await import('node:fs');
  const {tmpdir} = await import('node:os');
  const inbox = mkdtempSync(tmpdir()+'/arena-mail-');
  process.on('exit',()=>rmSync(inbox,{recursive:true,force:true}));
  let serial = 0, pending;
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
  const terminal = createInterface({input:process.stdin,output:process.stdout});
  terminal.on('line',async line=>{
    if (line.startsWith('season ')) {
      try { console.log('Now in season',await arena.switchSeason(line.slice(7).trim()),'· reload open tabs'); }
      catch (error) { console.error('Season unchanged',error.message); }
      return;
    }
    if (pending && line === 'approve '+serial) {
      pending();
      pending = null;
      console.log('Approved. Confirm in the browser.');
    }
  });
  terminal.on('SIGINT',()=>process.emit('SIGINT'));
  console.log('Disposable arena', arena.url, '· Ctrl-C to discard');
  process.once('SIGINT', () => { terminal.close(); arena.close(); });
}
