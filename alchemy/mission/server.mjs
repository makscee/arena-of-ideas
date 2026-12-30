// Test-only loopback transport. One Rust arena and one private counter per process.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {randomBytes, randomInt} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {once} from 'node:events';
import {History, player} from './history.mjs';
import {Counts} from './counts.mjs';

export async function start({walk = false, draw = () => randomInt(2**32)} = {}) {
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
  const sessions = new Map(), counts = new Counts();
  const sweep = setInterval(() => counts.expire(), 60_000);
  const server = createServer(async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    const fail = code => res.writeHead(code).end();
    if (req.headers.host !== new URL(url).host) return fail(403);
    const cookie = 'arena_test_'+server.address().port;
    let token = req.headers.cookie?.split('; ').find(s => s.startsWith(cookie+'='))?.slice(cookie.length+1);
    if (req.method === 'GET') {
      if (req.url === '/guest/history') {
        if (!sessions.has(token)) return fail(403);
        return res.writeHead(200, {'Content-Type':'application/json'}).end(JSON.stringify(history.forGuest(sessions.get(token))));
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
    if (req.method !== 'POST' || !['/guest', '/test-count'].includes(req.url)) return fail(404);
    if (req.headers.origin !== url || req.headers['content-type'] !== 'application/json') return fail(403);
    try {
      let raw = '';
      for await (const chunk of req) {
        raw += chunk;
        if (raw.length > 4096) return fail(413);
      }
      const body = JSON.parse(raw);
      if (req.url === '/test-count') return fail(counts.record(body) ? 204 : 400);
      if (!body || Array.isArray(body) || typeof body !== 'object' ||
          Object.keys(body).some(k => !['action','restart','revision','choice','player'].includes(k))) return fail(400);
      if (!sessions.has(token)) {
        if (Object.keys(body).length) return fail(409);
        token = randomBytes(24).toString('hex');
        sessions.set(token, sessions.size + 1);
        res.setHeader('Set-Cookie', cookie+'='+token+'; Path=/guest; HttpOnly; SameSite=Strict; Max-Age=2592000');
      }
      // A stale tab must never play under a replacement cookie.
      if (Object.keys(body).length && body.player !== sessions.get(token)) return fail(409);
      delete body.player;
      if (engine.exitCode !== null) return fail(503);
      const request = {...body, guest:sessions.get(token), entropy:draw()};
      const result = await new Promise(done => {
        pending.push(done);
        engine.stdin.write(JSON.stringify(request)+'\n');
      });
      res.writeHead(result.error ? 409 : 200, {'Content-Type':'application/json'}).end(JSON.stringify(result));
    } catch { fail(400); }
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const url = 'http://127.0.0.1:'+server.address().port;
  return {url, counts, close() {
    clearInterval(sweep);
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
