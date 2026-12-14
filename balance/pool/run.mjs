import { cards, duel, empty, make, added } from './engine.mjs'
import { offers, run, plans, prepare, result } from './trial.mjs'
const N = Number(process.argv[2] || 600)
const start = Number(process.env.FIRST_SEED || 81001)
const policies = Object.keys(plans)
const avg = (a) => a.reduce((x, y) => x + y, 0) / a.length
const pct = (a) => +(100 * avg(a)).toFixed(1)
const q = (xs, f) =>
  xs.slice().sort((a, b) => a - b)[Math.floor((xs.length - 1) * f)]
function opening(arm) {
  // For each pair, try both orders in A2 -> B2. A route is identified by its
  // first scoring card, so six different fillers before Wildfire count only once.
  const old = arm === 'old',
    paths = {}
  for (const a in cards)
    for (const b in cards) {
      if (
        a === b ||
        cards[a].tier !== 1 ||
        cards[b].tier !== 1 ||
        (['old', 'tuned'].includes(arm) && (added.has(a) || added.has(b)))
      )
        continue
      const board = empty()
      board[4] = make(a, 1, old)
      board[5] = make(b, 1, old)
      const trace = []
      duel(board, empty(), 1, old, trace)
      const i = trace.find((t) => t.damage[0] > 0)?.cells[0]
      if (i != null) paths[a + '|' + b] = board[i].fx[0]
    }
  const tally = [0, 0, 0]
  for (let seed = 50001; seed <= 70000; seed++) {
    const o = offers(seed, 1, arm)
    const options = new Set()
    for (const a of o)
      for (const b of o) {
        const first = paths[a + '|' + b]
        if (first) options.add(first)
      }
    tally[Math.min(2, options.size)]++
  }
  return tally
}
function bench(arm) {
  const old = arm === 'old',
    wins = policies.map(() => []),
    scores = [],
    prep = [],
    blind = [],
    first = [],
    buys = {},
    exposure = [],
    final = [],
    change = []
  let mirrors = 0,
    ties = 0,
    peak = 0,
    replay = null
  const movement = [],
    second = [],
    hits = {},
    matched = [],
    impacts = {},
    retention = {}
  for (let seed = start; seed < start + N; seed++) {
    const runs = policies.map((p) => run(seed, p, arm, buys))
    const champ = runs[seed % runs.length][7]
    exposure.push(
      [5, 6, 7, 8].some((r) =>
        offers(seed, r, arm).some((n) => cards[n].tier === 4),
      ),
    )
    for (let i = 0; i < runs.length; i++) {
      const b = runs[i][7]
      second.push(
        duel(runs[i][2], empty(), 2, old)[0].score >
          duel(runs[i][2], empty(), 1, old)[0].score,
      )
      const core = plans[policies[i]].slice(0, 4)
      retention[policies[i]] ??= []
      retention[policies[i]].push(
        core.filter((n) => b.some((c) => c?.fx.includes(n))).length >= 2,
      )
      if (arm === 'rescue') {
        const opp = runs[(i + 1) % runs.length][7]
        const base = result(duel(b, opp))
        for (const n of new Set(b.flatMap((c) => c?.fx ?? []))) {
          const muted = b.map((c) =>
            c && c.fx.includes(n)
              ? { ...c, fx: c.fx.filter((z) => z !== n) }
              : c,
          )
          const swing = base - result(duel(muted, opp))
          ;(impacts[n] ??= []).push(swing)
        }
      }
      for (const name of new Set(b.flatMap((c) => c?.fx ?? [])))
        hits[name] = (hits[name] ?? 0) + 1
      first.push(duel(runs[i][0], empty(), 1, old)[0].score > 0)
      final.push(b.some((c) => c?.fx.some((n) => cards[n].tier === 4)))
      for (let j = 0; j < i; j++) {
        const opp = runs[j][7]
        const d = duel(b, opp, 3, old),
          x = result(d)
        scores.push(...d.map((s) => s.score))
        wins[i].push(x)
        wins[j].push(1 - x)
        if (x === 0.5) ties++
        if (Math.max(d[0].score, d[1].score) > peak) {
          peak = Math.max(d[0].score, d[1].score)
          replay = [seed, policies[i], policies[j]]
        }
        if (seed < start + 10) {
          const rev = duel(opp, b, 3, old)
          if (rev[1].score !== d[0].score || rev[0].score !== d[1].score)
            throw Error('seat')
          mirrors++
        }
      }
      if (i === seed % runs.length) continue
      // Same number of move attempts. The control can't see the Champion.
      const vs = prepare(runs[i].preEnd, champ, seed * 3109 + i, old)
      const un = prepare(runs[i].preEnd, empty(), seed * 3109 + i, old)
      const x = result(duel(vs, champ, 3, old)),
        y = result(duel(un, champ, 3, old))
      movement.push(x !== y)
      blind.push(y)
      prep.push(x)
      change.push(x - y)
    }
  }
  for (let i = 0; i < change.length; i += 9)
    matched.push(avg(change.slice(i, i + 9)))
  const se = Math.sqrt(
    avg(matched.map((x) => (x - avg(change)) ** 2)) / (N - 1),
  )
  return {
    arm,
    start,
    N,
    opening: opening(arm),
    positive: pct(first),
    second: pct(second),
    q: [0.5, 0.95, 1].map((f) => q(scores, f)),
    win: Object.fromEntries(wins.map((a, i) => [policies[i], pct(a)])),
    blind: pct(blind),
    prepared: pct(prep),
    delta: pct(change),
    ci95: [-1, 1].map((z) => +(100 * (avg(change) + z * 1.96 * se)).toFixed(1)),
    changed: pct(movement),
    draw: +((100 * ties) / (45 * N)).toFixed(1),
    replay,
    lateOffer: pct(exposure),
    lateUse: pct(final),
    mirrors,
    core: Object.fromEntries(policies.map((p) => [p, pct(retention[p])])),
    effects: Object.fromEntries(
      Object.entries(impacts).map(([n, a]) => [n, pct(a)]),
    ),
    missing: Object.keys(cards).filter(
      (n) => !buys[n] && !(['old', 'tuned'].includes(arm) && added.has(n)),
    ),
    buys,
    hits,
  }
}
for (const arm of process.argv.slice(3).length
  ? process.argv.slice(3)
  : ['old', 'tuned', 'raw', 'three', 'four', 'spot', 'rescue'])
  console.log(JSON.stringify(bench(arm)))
