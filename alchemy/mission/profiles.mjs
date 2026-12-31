// Disposable only. Delivery is a private channel controlled by the test
// operator. No browser assertion of a provider ID or approval is trusted.
import {randomBytes, randomInt} from 'node:crypto';

const nonce = () => randomBytes(24).toString('hex');
const methods = ['Discord','Email','Telegram'];
const invalid = {error:'Verification failed or expired. Start again.'};
const conflict = {error:'Different saves. Both are safe. Use a fresh browser at /recover.'};

export class Profiles {
  #sessions = new Map();
  #profiles = new Map();
  #owners = new Map();
  #pending = new Map();

  constructor(now = Date.now, deliver) {
    this.now = now;
    this.deliver = deliver;
  }

  player(token) { return this.#sessions.get(token); }

  #issue(token, player, setCookie) {
    this.#sessions.delete(token);
    this.#pending.delete(token);
    const fresh = nonce();
    this.#sessions.set(fresh, player);
    setCookie(fresh);
    return fresh;
  }

  guest(token, setCookie) {
    const player = this.#profiles.size + 1;
    this.#profiles.set(player, {name:'', linked:[]});
    this.#issue(token, player, setCookie);
    return player;
  }

  expire() {
    for (const [token,flow] of this.#pending) {
      if (this.now() >= flow.until) {
        this.#pending.delete(token);
        if (!this.player(token)) this.#sessions.delete(token);
      }
    }
  }

  handle(token, body, setCookie, onLogin) {
    const {op,player,method,slot,name,id,code} = body;
    const matches = (...keys) => Object.keys(body).length === keys.length + 2 &&
      keys.every(k => Object.hasOwn(body,k));
    const actual = this.player(token) ?? null;
    if (actual !== player) return player === null && actual ? conflict : invalid;
    const profile = this.#profiles.get(player);
    if (profile && op === 'read' && matches()) return profile;
    if (profile && op === 'name' && matches('name') && typeof name === 'string') {
      if (!/^[\p{L}\p{N} _-]{0,20}$/u.test(name)) {
        return {error:'Use up to 20 letters, numbers, spaces, underscores or hyphens.'};
      }
      profile.name = name.trim();
      return profile;
    }

    if (op === 'begin' && matches('method','slot') && methods.includes(method) &&
        ['A','B'].includes(slot) && this.deliver) {
      // A returning browser has no save yet. Bind the proof to that browser
      // before looking up an owner. Opening a shop invalidates the attempt.
      if (!profile) token = this.#issue(token, null, setCookie);
      const flow = {id:nonce(),method,identity:method+':'+slot,until:this.now()+300_000};
      this.#pending.set(token,flow);
      const message = {method,slot,purpose:profile ? 'link' : 'return',player};
      if (method === 'Email') {
        flow.code = String(randomInt(1_000_000)).padStart(6,'0');
        this.deliver({...message,code:flow.code});
      } else {
        this.deliver({...message,approve:()=>{ flow.approved = true; }});
      }
      return {id:flow.id};
    }

    const flow = this.#pending.get(token);
    if (!flow || flow.id !== id) return invalid;
    this.#pending.delete(token);
    if (!profile) this.#sessions.delete(token);
    if (op === 'cancel' && matches('id')) return {cancelled:true};
    if (op !== 'confirm' || this.now() >= flow.until) return invalid;
    if (flow.method === 'Email') {
      if (!matches('id','code') || code !== flow.code) return invalid;
    } else if (!matches('id') || !flow.approved) return invalid;

    const owner = this.#owners.get(flow.identity);
    if (profile) {
      if (owner === player) return profile;
      if (owner || profile.linked.includes(flow.method)) return conflict;
      this.#owners.set(flow.identity,player);
      profile.linked.push(flow.method);
      return profile;
    }
    if (!owner) return invalid;
    this.#issue(token,owner,setCookie);
    onLogin(owner);
    return {recovered:true};
  }
}
