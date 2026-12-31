import {day} from './counts.mjs';

const hour = day/24;
const ratio = (count,denominator) => ({count,denominator});
const sum = (list,key) => list.reduce((n,x) => n+x[key],0);
const tally = (map,hero) => map[hero] = (map[hero] ?? 0)+1;

// Each worker holds one source, build and season. The report uses only the
// surviving detail window. Unknowns stay unavailable rather than becoming 0%.
export async function report(counts, cutoff = Date.now()) {
  const events = await counts.query('SELECT * FROM events WHERE at <= ? ORDER BY seq',cutoff);
  const people = new Map(), runs = new Map(), offered = {}, picked = {}, kinds = {};
  const moves = new Set(), fusions = new Set();
  const usedMove = new Set(), usedFusion = new Set();
  const rejected = {};
  for (const {at,person,run,visit,kind,data} of events) {
    tally(kinds,kind);
    const d = JSON.parse(data);
    if (kind === 'Rejected' && d.action) tally(rejected,d.action);
    if (['Rejected','TitleChanged','Login'].includes(kind)) continue;
    if (!people.has(person)) people.set(person,{days:new Set(),started:false});
    const p = people.get(person);
    if (kind === 'Open') {
      // Only the first reload after Restart belongs to that command.
      const r = runs.get(run);
      if (r?.reload) {
        r.visit = visit;
        r.last = at;
        r.reload = false;
      }
      continue; // Viewing a save alone isn't another play day.
    }
    if (!runs.has(run)) {
      runs.set(run,{run,start:at,last:at,visit,fights:0,over:false,reload:kind === 'Restart'});
      // A restart can outlive the original Start in the rolling window.
      if (kind === 'Start') p.started = true;
      if (kind === 'Restart') {
        if (p.battled) p.repeat = true;
        if (p.previous) {
          if (!p.previous.over) p.previous.restarted = true;
          if (p.previous.visit === visit) p.sameVisit = true;
        }
      }
    }
    const r = runs.get(run);
    // Each run contributes at most one return window, from its first
    // observed interruption to its next committed action in a new visit.
    if (r.visit !== visit && !r.pause) {
      r.pause = {at:r.last,gap:at-r.last};
    }
    r.last = at;
    r.visit = visit;
    r.floor = d.shop;
    r.over = d.over;
    p.previous = r;
    if (kind !== 'Start' && kind !== 'Restart') {
      r.reload = false;
      p.days.add(Math.floor(at/day));
    }
    if (d.options?.moves) moves.add(run);
    if (d.options?.fuse) fusions.add(run);
    if (kind === 'MoveAbility' && moves.has(run)) usedMove.add(run);
    if (kind === 'Seal' && fusions.has(run)) usedFusion.add(run);
    for (const offer of d.offers ?? []) if (offer) tally(offered,offer[0]);
    if (d.pick) { tally(picked,d.pick); if (p.started) p.bought = true; }
    if (d.fight) {
      r.fights++;
      if (p.bought) p.battled = true;
    }
  }

  const profiles = [...people.values()].filter(p => p.started);
  const n = predicate => profiles.filter(predicate).length;
  const bought = n(p=>p.bought), battled = n(p=>p.battled);
  const repeat = n(p=>p.repeat);
  const all = [...runs.values()];
  const unfinished = all.filter(r=>!r.over && !r.restarted);
  const pauses = all.flatMap(r=> r.pause ? [r.pause] :
    r.over || r.restarted ? [] : [{at:r.last,gap:Infinity}]);
  const returns = {};
  for (const [label,window] of [['1h',hour],['24h',day],['7d',7*day]]) {
    const eligible = pauses.filter(p=>cutoff-p.at>=window);
    returns[label] = ratio(eligible.filter(p=>p.gap<=window).length,eligible.length);
  }
  const action = k=>kinds[k] ?? 0;
  const {source,build,season} = events[0] ?? {};
  return {
    source,build,season,cutoff, population:'Unlinked guest estimates · disposable server fixtures',
    unavailable:['rendered load','local misses','gesture cancellations','visible time','invite clicks'],
    funnel:{
      firstShopServed:profiles.length,buy:ratio(bought,profiles.length),battle:ratio(battled,bought),
      repeatRun:ratio(repeat,battled),anotherPlayDay:ratio(n(p=>p.days.size>1),n(p=>p.days.size>0)),
      sameVisitRestart:n(p=>p.sameVisit)
    },
    runs:all.length,fights:sum(all,'fights'),unfinished:unfinished.length,returns,
    moves:{use:ratio(usedMove.size,moves.size),rejected:rejected.MoveAbility ?? 0,changed:action('MoveAbility'),unchanged:action('Unchanged')},
    fusion:{use:ratio(usedFusion.size,fusions.size),rejected:rejected.Fuse ?? 0,opened:action('Fuse'),rolledBack:action('Cancel'),sealed:action('Seal')},
    stacks:action('Stack')+action('BuyAndStack'),logins:action('Login'),offered,picked,kinds,
    lengths:all.map(r=>({run:r.run,elapsedMs:r.last-r.start,fights:r.fights,
      floor:r.floor,state:r.over ? 'finished' : r.restarted ? 'restarted' : 'unfinished'}))
  };
}

// A saved read-only question for an agent, with a reproducible text graph.
export async function winsByFloor(counts, cutoff = Date.now()) {
  const rows = await counts.query(`SELECT source,build,season,floor,count(*) AS fights,
      sum(json_extract(data,'$.fight.winner')='A') AS wins
    FROM events WHERE kind='StartFight' AND at<=?
    GROUP BY source,build,season,floor ORDER BY floor`,cutoff);
  return rows.map(r => [r.source,r.build,r.season,cutoff,'floor',r.floor,
    '█'.repeat(Math.round(20*r.wins/r.fights)),r.wins+'/'+r.fights].join(' ')).join('\n');
}
