// The site: node alchemy/serve.mjs DIR PORT [BASE]. Files of one folder, nothing else: no accounts, no database.
import http from 'node:http';import fs from 'node:fs';import path from 'node:path';import {createHash} from 'node:crypto';import {pathToFileURL} from 'node:url';
const TYPE={html:'text/html; charset=utf-8',js:'text/javascript',gz:'application/octet-stream',mp4:'video/mp4',json:'application/json; charset=utf-8'};
export function serve(dir,port,base=''){
 return http.createServer((q,r)=>{
  let p=q.url.split(/[?#]/)[0];if(base&&(p===base||p.startsWith(base+'/')))p=p.slice(base.length)||'/';
  const name={'/':'index.html','/heroes':'heroes.html','/version.json':'version.json'}[p]||(/^\/assets\/[\w.-]+$/.test(p)&&p.slice(1));
  const no=(c,s)=>r.writeHead(c,{'content-type':'text/plain','cache-control':'no-store'}).end(s);
  if(!['GET','HEAD'].includes(q.method))return no(405,'');
  // Whatever the old game had an address for leads to the new one.
  if(!name)return p.startsWith('/assets/')||p.startsWith('/api/')?no(404,'Not here'):r.writeHead(302,{location:'/'}).end();
  fs.readFile(path.join(dir,name),(e,b)=>{if(e)return no(404,'Not here');
   const tag='"'+createHash('sha256').update(b).digest('hex').slice(0,16)+'"',h={'content-type':TYPE[name.split('.').pop()],'cache-control':name.startsWith('assets/')?'public, max-age=31536000, immutable':'no-cache',etag:tag,'x-content-type-options':'nosniff'};
   if(q.headers['if-none-match']===tag)return r.writeHead(304,h).end();
   r.writeHead(200,{...h,'content-length':b.length}).end(q.method==='HEAD'?undefined:b)})}).listen(port,'127.0.0.1')}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href){const[dir,port,base]=process.argv.slice(2);serve(dir,+port,base);console.log(`${dir} on ${port}${base||''}`)}
