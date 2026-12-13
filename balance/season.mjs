import { field, shop, start, stream } from './shop.mjs'
import { fight } from './combat.mjs'

export function settle(p, r, result) {
  p.lost = result < 0
  if (p.lost) p.lives--
  if (result > 0) p.wins++
  if (r < 10) return p.lives > 0
  p.attempts++
  if (result === 0) p.draws++
  p.clear = result > 0
  return !p.clear && p.lives > 0 && p.draws <= 1 && p.attempts < 3
}

// Produce independent baseline ghosts BEFORE running either focal arm.
// Pair shuffled survivors. An odd spare draws a bye. Sample from entering
// boards each round, so this round's result never selects its opponent.
export function archive(seed) {
  const rand = stream(seed, 11)
  let pool = Array.from({ length: 12 }, (_, i) =>
    start(stream(seed, 12, i)(2 ** 32), field[i % field.length]),
  )
  const ghosts = []
  for (let r = 1; r <= 10; r++) {
    for (let k = pool.length - 1; k > 0; k--) {
      const j = rand(k + 1)
      ;[pool[k], pool[j]] = [pool[j], pool[k]]
    }
    const entrants = pool.map((p) => ({ build: p.build, board: shop(p, r).board, wins: p.wins }))
    if (r === 10) {
      ghosts.push(entrants.sort((a, b) => b.wins - a.wins)[0])
      break
    }
    ghosts.push(entrants[rand(entrants.length)])
    for (let i = 0; i < pool.length; i += 2) {
      const res = i + 1 < pool.length ? fight(entrants[i].board, entrants[i + 1].board).outcome : 0
      settle(pool[i], r, res)
      if (pool[i + 1]) settle(pool[i + 1], r, -res)
    }
    pool = pool.filter((p) => p.lives)
  }
  return ghosts
}

export function play(seed, build, config, ghosts, trace = false) {
  const p = start(stream(seed, 13)(2 ** 32), build, config)
  const visits = []
  let r = 1,
    income = 0
  for (;;) {
    const ghost = ghosts[r - 1]
    const visit = shop(p, r, r === 10 ? ghost.board : undefined)
    const right = !!((seed + r) & 1)
    const [a, b] = right ? [ghost.board, visit.board] : [visit.board, ghost.board]
    const f = fight(a, b, config.pact, trace)
    const result = right ? -f.outcome : f.outcome
    const more = settle(p, r, result)
    visits.push({
      ...visit,
      ghost,
      right,
      result,
      lives: p.lives,
      steps: f.steps,
      flips: f.flips,
      capped: f.capped,
      guards: f.guards,
      log: f.log,
      hp: f.ps.map((x) => x.hp),
    })
    income += visit.income
    if (!more) break
    if (r < 10) r++
  }
  return { seed, build, visits, attempts: p.attempts, clear: p.clear, income }
}
