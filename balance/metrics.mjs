import { fight } from './combat.mjs'
import { cards, colors, tier } from './roster.mjs'
import { builds, field as opponents, school, stream } from './shop.mjs'

const keyed = (keys, make) => Object.fromEntries(keys.map((k) => [k, make()]))
const bins = (n) => Array(n).fill(0)
const rate = (a, b) => (b ? +((100 * a) / b).toFixed(3) : null)
const record = () => ({ offers: 0, picks: 0, earlyWDL: bins(3), lateWDL: bins(3) })
const probe = () => ({ early: bins(3), late: bins(3) })
const names = cards.slice(1).map((c) => c.name)

export function metrics() {
  return {
    runs: 0,
    entering: bins(10),
    surviving: bins(10),
    fights: 0,
    draws: 0,
    attempts: 0,
    attemptsPerRun: bins(4),
    clears: 0,
    long: 0,
    maxSteps: 0,
    maxFlips: 0,
    capped: 0,
    guarded: 0,
    rolls: 0,
    rerolls: 0,
    frozen: 0,
    distinctPerRoll: bins(7),
    income: 0,
    runsWithIVTriple: 0,
    triplesByTier: bins(4),
    firstGolden: bins(11),
    distinctIVPerRun: bins(6),
    byCard: keyed(names, record),
    byColor: keyed(colors, record),
    removal: keyed(names, probe),
    byBuild: keyed(builds, () => ({
      runs: 0,
      reached: 0,
      clears: 0,
      income: 0,
      buys: 0,
      schoolPicks: 0,
      rerolls: 0,
      attempts: 0,
      earlyWDL: bins(3),
      lateWDL: bins(3),
      vs: keyed(opponents, () => bins(3)),
    })),
    examples: {},
    counters: { sanctuary: { target: bins(3), other: bins(3) }, moon: { target: bins(3), other: bins(3) } },
  }
}

export function counters(m, seed, ghosts, config, replay) {
  for (let r = 6; r < 10; r++) {
    // Fixed challenger versus the exact same unseen field. Change just
    // slot one, then stratify by whether the counter has a target.
    for (const [key, base, swap, targets] of [
      ['sanctuary', 2, 45, [18, 33, 44, 47]],
      ['moon', 8, 11, [19, 21, 23, 34, 37, 47]],
    ]) {
      const ghost = ghosts[r - 1]
      const ids = ghost.board.map(Math.abs)
      const group = targets.some((id) => ids.includes(id)) ? 'target' : 'other'
      const row = m.counters[key][group]

      const score = (id) => fight([id, 43, 7, 2, 39, 9, 10, 22, 8], ghost.board, config.pact).outcome
      const before = score(base),
        after = score(swap)
      const diff = after - before
      if (replay) replay.push({ round: r, key, group, ghost: ghost.board, base, swap, before, after })
      row[0]++
      row[1] += diff
      row[2] += +(diff !== 0)
      if (diff > 0 && group === 'target') m.examples[key] ??= { seed, round: r }
    }
  }
}

export function observe(m, run, config) {
  const { seed, build, attempts, clear, visits, income } = run
  const b = m.byBuild[build]
  m.runs++
  b.runs++
  m.attempts += attempts
  b.attempts += attempts
  m.attemptsPerRun[attempts]++
  b.reached += +(attempts > 0)
  m.clears += +clear
  b.clears += +clear
  m.income += income
  b.income += income
  m.runsWithIVTriple += +run.visits.some((v) => v.triples.some((id) => tier[id] === 3))
  m.firstGolden[visits.find((v) => v.triples.length)?.round ?? 0]++
  const iv = new Set()
  for (const [k, v] of visits.entries()) {
    const { round: r, result, ghost, board } = v
    const sample = { seed, build, round: r, visit: k + 1 }
    const period = r <= 2 ? 'early' : 'late',
      field = period + 'WDL'
    if (r < 10 || k === 9) m.entering[r - 1]++
    if (r < 10 ? v.lives > 0 : result === 1) m.surviving[r - 1]++
    m.fights++
    if (!result) m.draws++
    if (v.steps > m.maxSteps) {
      m.maxSteps = v.steps
      m.examples.longest = sample
    }
    m.maxFlips = Math.max(m.maxFlips, v.flips)
    if (v.steps >= 15) m.long++
    if (v.capped) {
      m.capped++
      m.examples.cap ??= sample
    }
    if (v.guards) {
      m.guarded++
      m.examples.guard ??= sample
    }
    if (v.frozen) m.frozen++
    m.rolls += v.rolls.length
    m.rerolls += v.rolls.length - 1
    b.rerolls += v.rolls.length - 1
    for (const row of v.rolls) {
      m.distinctPerRoll[new Set(row).size]++
      for (const id of row) {
        const c = cards[id]
        m.byCard[c.name].offers++
        m.byColor[c.color].offers++
        if (tier[id] === 3) iv.add(id)
      }
    }
    for (const id of v.buys) {
      const c = cards[id]
      m.byCard[c.name].picks++
      m.byColor[c.color].picks++
      b.buys++
      b.schoolPicks += +(c.color === school(build))
    }
    for (const id of v.triples) {
      m.triplesByTier[tier[id]]++
      if (tier[id] === 3) m.examples.ivTriple ??= sample
    }
    b[field][1 - result]++
    b.vs[ghost.build][1 - result]++
    const ids = new Set(board.filter(Boolean).map(Math.abs))
    for (const id of ids) m.byCard[cards[id].name][field][1 - result]++
    for (const color of new Set([...ids].map((id) => cards[id].color))) m.byColor[color][field][1 - result]++

    // One random occupied slot per fight. Keep the hole and all other slots
    // fixed. This measures immediate marginal contribution including layout,
    // never a buy recommendation or the value of future shop effects.
    const slots = board.flatMap((id, i) => (id ? [i] : []))
    if (!slots.length) continue
    const slot = slots[stream(seed, 17, k)(slots.length)]
    const without = board.slice()
    without[slot] = 0
    const other = v.right
      ? -fight(ghost.board, without, config.pact).outcome
      : fight(without, ghost.board, config.pact).outcome
    const counts = m.removal[cards[Math.abs(board[slot])].name][period]
    counts[0]++
    counts[1] += result - other
    counts[2] += +(result !== other)
  }
  m.distinctIVPerRun[iv.size]++
}

export function finalize(m) {
  for (const rec of [...Object.values(m.byCard), ...Object.values(m.byColor)])
    rec.pickedPct = rate(rec.picks, rec.offers)
  for (const rec of [...Object.values(m.removal), ...Object.values(m.counters)])
    for (const row of Object.values(rec)) row[1] = rate(row[1], 2 * row[0])
  m.reachPct = rate(m.entering[9], m.runs)
  m.clearPct = rate(m.clears, m.runs)
  m.drawPct = rate(m.draws, m.fights)
  return m
}

export function interval(values) {
  const n = values.length
  const mean = values.reduce((s, x) => s + x, 0) / n
  const variance = values.reduce((s, x) => s + (x - mean) ** 2, 0) / (n - 1)
  const half = 1.96 * Math.sqrt(variance / n)
  return [mean, mean - half, mean + half].map((x) => +(100 * x).toFixed(3))
}

const outcomes = {
  reach: (run) => +(run.attempts > 0),
  clear: (run) => +run.clear,
  opening: (run) => (run.visits[0].result + 1) / 2,
  ivTriple: (run) => +run.visits.some((v) => v.triples.some((id) => tier[id] === 3)),
}
export function pairs() {
  return {
    all: keyed(Object.keys(outcomes), () => []),
    byBuild: keyed(builds, () => []),
    clearGains: 0,
    clearLosses: 0,
    examples: {},
  }
}
export function paired(p, ref, runs) {
  for (const [name, fn] of Object.entries(outcomes)) {
    const deltas = runs.map((run, i) => fn(run) - fn(ref[i]))
    p.all[name].push(deltas.reduce((s, x) => s + x, 0) / runs.length)
    deltas.forEach((delta, i) => {
      const { seed, build } = runs[i]
      if (name === 'clear') {
        p.byBuild[build].push(delta)
        p.clearGains += +(delta > 0)
        p.clearLosses += +(delta < 0)
      }
      if (delta) p.examples[name + (delta > 0 ? 'Gain' : 'Loss')] ??= { seed, build }
    })
  }
}
export function summarize(p) {
  for (const group of [p.all, p.byBuild]) for (const [k, v] of Object.entries(group)) group[k] = interval(v)
  return p
}
