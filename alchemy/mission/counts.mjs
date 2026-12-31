// One disposable, isolated population per server. No browser event endpoint.
// Project only game vocabulary before crossing the worker boundary.
import {randomUUID} from 'node:crypto';
import {Worker} from 'node:worker_threads';

export const day = 86_400_000, retention = 30*day;
const team = units => units.map(u => u && [u.looks,u.trigger,
  u.nodes.map(n => [n.ability,n.level,n.parent,n.dir])]);
const offers = run => run.offers.map(o => o && [o.unit.looks[0],o.frozen]);

export class Counts {
  #people = new Map();
  #pending = new Map();
  #writer;
  #sent = 0;
  #queued = 0;
  #lost = 0;
  #samples = [];
  #bytes = 0;
  #now;
  constructor({build,season,source,now=Date.now,file}) {
    this.#now = now;
    const worker = this.#writer = new Worker(new URL('./writer.mjs',import.meta.url),
      {workerData:{build,season,source,file}});
    worker.on('message', ({id,rows,error,writeMs,bytes}) => {
      if (!this.#writer) return;
      if (!id) {
        if (writeMs !== undefined) {
          this.#samples.push(writeMs);
          if (this.#samples.length > 1024) this.#samples.shift();
        }
        this.#queued--;
        if (error) this.#lost++;
        return;
      }
      if (bytes !== undefined) this.#bytes = bytes;
      const job = this.#pending.get(id);
      this.#pending.delete(id);
      if (job) error ? job.reject(Error(error)) : job.resolve(rows);
    });
    worker.on('error', error => { console.error('Reports unavailable',error.message); this.close(); });
    worker.on('exit', () => this.close());
  }

  close() {
    const stopped = this.#writer?.terminate();
    this.#writer = null;
    this.#lost += this.#queued;
    this.#queued = 0;
    for (const job of this.#pending.values()) job.reject(Error('reports unavailable'));
    this.#pending.clear();
    return stopped;
  }

  report() { return {submitted:this.#sent, lost:this.#lost}; }

  async measure() {
    await this.query('SELECT 1');
    const times = this.#samples.slice().sort((a,b) => a-b);
    return {...this.report(),bytes:this.#bytes,writes:times.length,
      p95ms:times[Math.ceil(times.length*.95)-1] ?? null};
  }

  // Local analysis only. The worker authorizes reads, never arbitrary writes.
  query(sql, ...params) {
    return new Promise((resolve,reject) => {
      if (!this.#writer) return reject(Error('reports unavailable'));
      const id = randomUUID();
      this.#pending.set(id,{resolve,reject});
      this.#writer.postMessage({id,sql,params,now:this.#now()});
    });
  }

  expire() {
    const now = this.#now();
    for (const [id,p] of this.#people) if (now >= p.until) this.#people.delete(id);
    this.#writer?.postMessage({now});
  }

  #emit(p, at, kind, floor, data) {
    if (!this.#writer || this.#queued >= 1024) { this.#lost++; return; }
    this.#sent++;
    this.#queued++;
    this.#writer.postMessage({event:{at,person:p.person,run:p.run,visit:p.visit,kind,floor,data}});
  }

  #profile(player,now) {
    let p = this.#people.get(player);
    if (!p || now >= p.until) {
      p = {person:randomUUID(),run:randomUUID(),visit:randomUUID(),until:now+retention,floor:null};
      this.#people.set(player,p);
    }
    return p;
  }

  // Only for a verified recovery on the same game profile (#209).
  login(player) {
    const now = this.#now();
    this.#emit(this.#profile(player,now),now,'Login',null,{});
  }

  observe(player, result, opening, attempted) {
    const now = this.#now();
    if (result.error || result.changed) {
      const p = this.#people.get(player);
      if (p && now < p.until) {
        const action = attempted?.MoveAbility ? 'MoveAbility' : attempted?.Fuse ? 'Fuse' : null;
        this.#emit(p,now,result.changed ? 'TitleChanged' : 'Rejected',p.floor,{action});
      }
      return;
    }
    const {command,run,battle,options} = result;
    // A replay of the last response has a battle but no new Rust command.
    if (!command && !opening) return;
    const p = this.#profile(player,now);
    if (opening) p.visit = randomUUID();
    let kind = !command ? 'Open' : typeof command === 'string' ? command : Object.keys(command)[0];
    const data = {over:run.over,gold:run.gold,lives:run.lives,shop:run.floor};
    if (kind === 'Restart') p.run = randomUUID();
    const board = [team(run.team),team(run.bench)];
    if (kind === 'MoveAbility' && JSON.stringify(board) === p.layout) kind = 'Unchanged';
    if (command?.Buy || command?.BuyAndStack) {
      const slot = (command.Buy ?? command.BuyAndStack).offer;
      data.pick = p.offers?.[slot]?.[0];
    }
    if (battle) {
      data.fight = {a:team(battle.a),b:team(battle.b),winner:battle.winner,
        challenge:battle.challenge,crown:battle.crown};
    }
    if (command) {
      data.board = board;
      data.options = options;
      data.preview = !!run.fusion;
      if (!run.over && (battle || ['Start','Restart','Reroll'].includes(kind))) {
        data.offers = offers(run);
      }
    }
    p.floor = run.floor;
    p.layout = JSON.stringify(board);
    p.offers = offers(run);
    this.#emit(p,now,kind,battle?.floor ?? run.floor,data);
  }
}
