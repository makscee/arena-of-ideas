import {randomBytes} from 'node:crypto';

// Only fields used by the film and editor cross the public boundary. Unit and
// node keys are local to the lineup. Neither is a player or account number.
function lineup(team) {
  return team.map(({id, looks, p, hp, trigger, nodes, battles}) => ({
    id, looks:[...looks], p, hp, trigger, battles,
    nodes:nodes.map(({key, ability, level, parent, dir}) => ({key, ability, level, parent, dir}))
  }));
}

export function publicFight({floor, a, b, seed, winner, engine, rules, content}) {
  return {floor, a:lineup(a), b:lineup(b), seed, winner, engine, rules, content};
}

// A season keeps one self-contained player (including its original Wasm and
// roster) for all its fights. Never resolve an old record against today's file.
export function player(template) {
  const marker = '/* RECORDED_FIGHT */null';
  const [before, after] = template.split(marker);
  const versions = JSON.parse(template.match(/const versions = (\{.*\});/)[1]);
  if (!after) throw Error('Missing replay slot');
  function check(record) {
    if (Object.keys(versions).some(k => record[k] !== versions[k])) throw Error('Wrong replay build');
  }
  function render(record) {
    check(record);
    return before + JSON.stringify(publicFight(record)).replaceAll('<','\\u003c') + after;
  }
  render.check = check;
  return render;
}

export class History {
  #links = new Map();
  #rows = new Map();
  #ids = new Set();

  // Called in commit order, also when the first response never reached the
  // client. A retried fight has the same ID within its season.
  record(battle, render, season) {
    const key = season+':'+battle.id;
    if (this.#ids.has(key)) return;
    this.#ids.add(key);
    const link = '/replay/'+randomBytes(18).toString('hex');
    const fight = publicFight(battle);
    this.#links.set(link, () => render(fight));
    const {attacker, defender, challenge, crown, floor, winner} = battle;
    for (const guest of new Set([attacker, defender])) {
      if (!guest) continue;
      if (!this.#rows.has(guest)) this.#rows.set(guest, []);
      this.#rows.get(guest).push({season, attacker, defender, challenge, crown, floor, winner, link,
        left:fight.a.map(u=>u.looks.join('+')), right:fight.b.map(u=>u.looks.join('+'))});
    }
  }

  forGuest(guest) { return (this.#rows.get(guest) ?? []).toReversed(); }
  open(link) { return this.#links.get(link)?.(); }
}
