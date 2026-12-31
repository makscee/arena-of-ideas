// Test-only loopback transport. One Rust arena and one private counter per process.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createHash, randomBytes, randomInt} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {once} from 'node:events';
import {History, player} from './history.mjs';
import {Records} from './stats.mjs';
import {Counts} from './counts.mjs';

export async function start({walk = false, draw = () => randomInt(2**32), season = 1, now} = {}) {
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
  const sessions = new Map(), records = new Records();
  const build = createHash('sha256').update(readFileSync(dir+'/guest'))
    .update(readFileSync(dir+'/content.json')).digest('hex').slice(0,16);
  const counts = new Counts({build,season,source:walk ? 'walk-fixture' : 'tower-fixture',now});
  const sweep = setInterval(() => counts.expire(), 60_000);
  const server = createServer(async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    const fail = code => res.writeHead(code).end();
    if (req.headers.host !== new URL(url).host) return fail(403);
    const cookie = 'arena_test_'+server.address().port;
    let token = req.headers.cookie?.split('; ').find(s => s.startsWith(cookie+'='))?.slice(cookie.length+1);
    if (req.method === 'GET') {
      if (req.url === '/guest/history') {
        const guest = sessions.get(token);
        if (!guest || req.headers['x-arena-player'] !== String(guest)) return fail(403);
        return res.writeHead(200, {'Content-Type':'application/json'}).end(JSON.stringify(history.forGuest(guest)));
      }
      if (req.url.startsWith('/replay/')) {
        const html = history.open(req.url);
        if (!html) return fail(404);
        return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8','Referrer-Policy':'no-referrer'}).end(html);
      }
      const [path, query] = req.url.split('?');
      if (!pages.has(path)) return fail(404);
      const seed = new URLSearchParams(query).get('seed');
      if (seed !== null) return res.writeHead(302, {Location:'/local#seed='+encodeURIComponent(seed)}).end();
      return res.writeHead(200, {'Content-Type':'text/html; charset=utf-8'}).end(pages.get(path));
    }
    if (req.method !== 'POST' || !['/guest', '/guest/stats'].includes(req.url)) return fail(404);
    if (req.headers.origin !== url || req.headers['content-type'] !== 'application/json') return fail(403);
    try {
      let raw = '';
      for await (const chunk of req) {
        raw += chunk;
        if (raw.length > 4096) return fail(413);
      }
      const body = JSON.parse(raw);
      if (!body || Array.isArray(body) || typeof body !== 'object' ||
          Object.keys(body).some(k => !['action','restart','revision','choice','player'].includes(k))) return fail(400);
      if (req.url === '/guest/stats') {
        const player = sessions.get(token);
        if (!player || player !== body.player || Object.keys(body).length !== 1) return fail(403);
        res.setHeader('Content-Type','application/json');
        return res.end(JSON.stringify(records.read(player,season)));
      }
      if (!sessions.has(token)) {
        if (Object.keys(body).length) return fail(409);
        token = randomBytes(24).toString('hex');
        sessions.set(token, sessions.size + 1);
        res.setHeader('Set-Cookie', cookie+'='+token+'; Path=/guest; HttpOnly; SameSite=Strict; Max-Age=2592000');
      }
      // A stale tab must never play under a replacement cookie.
      if (Object.keys(body).length && body.player !== sessions.get(token)) return fail(409);
      const opening = !Object.keys(body).length;
      delete body.player;
      if (engine.exitCode !== null) return fail(503);
      const request = {...body, guest:sessions.get(token), entropy:draw()};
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
  const arena = await start({walk:process.argv.includes('--walk')});
  console.log('Disposable arena', arena.url, '· Ctrl-C to discard');
  process.once('SIGINT', () => arena.close());
}
