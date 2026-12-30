// Disposable, single-browser simulation. No transport. Project the shop onto
// game vocabulary before crossing the collector boundary. Never send a save,
// a seed, a URL, a hidden opponent, pointer coordinates or arbitrary text.
export function board(state, content) {
  const heroes = content.heroes.map(h => h.name);
  const known = (list, key) => Object.hasOwn(list, key) ? key : null;
  const team = [], offers = [];
  for (const {home, data} of state.units) {
    const match = /^(Row|Bench|Offer)\((\d)\)$/.exec(home);
    if (!match) continue;
    const slot = Number(match[2]);
    const names = data.looks.filter(n => heroes.includes(n));
    if (match[1] === 'Offer') {
      offers[slot] = names[0] ?? null;
      continue;
    }
    team.push({
      row:match[1], slot, names, trigger:known(content.triggers, data.trigger),
      nodes:data.nodes.map(n => ({
        ability:known(content.abilities, n.ability), level:Number(n.level),
        parent:Number(n.parent), dir:['U','L','R'].includes(n.dir) ? n.dir : null
      }))
    });
  }
  team.sort((a,b) => a.row.localeCompare(b.row) || a.slot - b.slot);
  return {floor:Number(state.floor), offers, team};
}

export function eligible({hash, search}, automated, embedded) {
  return !hash && !search && !automated && !embedded;
}

const dayMs = 86400000;
export function collector({storage, now, random, key}) {
  // IDs, detailed events and the retry ledger live in memory only. Persist
  // counters and the consent window's UTC days for same-browser returns.
  let id, events = [], last, offline = false;
  const read = () => JSON.parse(storage.getItem(key) || '{"counts":{}}');
  const write = data => storage.setItem(key, JSON.stringify(data));
  function forget() {
    id = last = undefined;
    events = [];
  }
  function status() {
    const data = read();
    if (data.until && now() >= data.until) {
      forget();
      write({counts:data.counts});
      return {counts:data.counts};
    }
    if (!data.until) forget();
    return data;
  }
  function allow(yes) {
    const {counts} = status();
    forget();
    write(yes ? {counts, until:now() + 30*dayMs} : {counts, declined:true});
  }
  function accept(event) {
    const data = status();
    if (!data.until || offline || !event || event.visit !== id ||
        events.some(e => e.id === event.id)) return false;
    const count = name => data.counts[name] = (data.counts[name] || 0) + 1;
    count(event.kind);
    if (event.kind === 'visit') {
      const day = Math.floor(now()/dayMs);
      if (data.day === undefined) count('firstVisit');
      else if (data.day < day) count('returnDay');
      data.day = day;
    }
    if (['shop','buy','fight','repeatRun','inviteClick','move','fusion'].includes(event.kind) &&
        !events.some(e => e.kind === event.kind)) count('visitsWith/' + event.kind);
    if (event.kind === 'result') count(event.outcome);
    if (event.kind === 'buy') count('picked/' + event.hero);
    if (event.kind === 'offers') for (const hero of event.offers) if (hero) count('offered/' + hero);
    if (event.kind === 'fight') count('floor/' + event.floor);
    write(data);
    events.push(event);
    return true;
  }
  function emit(kind, fields = {}) {
    if (!status().until || offline) return;
    if (!id) id = random();
    last = {visit:id, id:random(), kind, ...fields};
    return accept(last);
  }
  return {
    allow, status, emit, retry:() => accept(last),
    outage:value => { offline = value; },
    report:() => ({...status(), offline, events:events.slice()})
  };
}

// Read the engine's action counter once per change. A preview is reversible.
// A fight's saved result exists before the film, so wait for the recap.
export function observe(content, emit) {
  let previous, log, lastSave, fighting = false, result, moving = false;
  return function sample(s, saved) {
    const changed = log !== s.log;
    // Opting in midway must not replay the preceding action.
    const action = log !== undefined && changed && s.last?.[0];
    // Owned ability keys are numeric. The rival trigger is a tile keyed "r".
    const tile = /^Tile\("[^"]+", "\d+",/.test(s.held);
    if (tile && !moving) emit('moveAttempt');
    if (!tile && moving && action !== 'MoveAbility') emit('moveCancel');
    if (action === 'MoveAbility' && !moving) emit('moveAttempt');
    moving = tile;
    if (s.log === 0 && log !== undefined && (changed || (saved && saved !== lastSave))) {
      emit('repeatRun');
      previous = result = undefined;
      fighting = false;
    }
    log = s.log;
    lastSave = saved;
    if (previous && !fighting && (s.fighting || action === 'fight')) {
      emit('fight', previous);
      const outcome = JSON.parse(saved).path.at(-1);
      result = {floor:previous.floor, outcome:outcome === null ? 'draw' : outcome ? 'win' : 'loss'};
    }
    if (result && (s.done || !s.fighting)) {
      emit('result', result);
      result = undefined;
    }
    const arrived = fighting && !s.fighting || action === 'fight';
    fighting = s.fighting;
    if (fighting || (!changed && !arrived && previous)) return;
    const view = board(s, content);
    if (s.over) {
      if (arrived) emit('end', {floor:view.floor});
      previous = view;
      return;
    }
    if (!previous || arrived) emit('shop', view);
    if (action === 'open') return;
    if (s.legal.some(a => a.Fuse)) emit('fusionAvailable');
    if (s.legal.some(a => a.MoveAbility)) emit('moveAvailable');
    if (!previous || arrived || action === 'Reroll') emit('offers', view);
    if (action === 'Buy' || action === 'BuyAndStack') {
      const slot = previous.offers.findIndex((h,i) => h && !view.offers[i]);
      emit('buy', {...view, slot, hero:previous.offers[slot]});
    }
    if (action === 'Stack' || action === 'BuyAndStack') emit('stack', view);
    if (action === 'MoveAbility') {
      emit(JSON.stringify(previous.team) === JSON.stringify(view.team) ? 'moveCancel' : 'move', view);
    }
    const kind = {Fuse:'fusionAttempt', Cancel:'fusionCancel', Seal:'fusion', Reorder:'reorder',
      SwapTrigger:'swapTrigger', Sell:'sell'}[action];
    if (kind) emit(kind, view);
    previous = view;
  };
}
