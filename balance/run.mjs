import { builds, variants } from './shop.mjs'
import { archive, play } from './season.mjs'
import { metrics, counters, observe, finalize, pairs, paired, summarize } from './metrics.mjs'
import { cards } from './roster.mjs'
import { opening } from './opening.mjs'

const [arm = 'pact8', count = '2000', policy] = process.argv.slice(2)
const n = Number(count)
const list = Object.keys(variants)
if (
  !Number.isSafeInteger(n) ||
  n < 1 ||
  n > 0xffffffff ||
  (!policy && n < 2) ||
  (policy && !builds.includes(policy)) ||
  !['all', ...list.slice(1)].includes(arm)
)
  throw Error('node balance/run.mjs pact8|iv3|noTax|all [seedCount | seed build]')

const arms = arm === 'all' ? list : ['baseline', arm]
const make = (keys, fn) => Object.fromEntries(keys.map((k) => [k, fn()]))
if (policy) {
  const ghosts = archive(n)
  const replay = Object.fromEntries(arms.map((id) => [id, play(n, policy, variants[id], ghosts, true)]))
  for (const id of arms) {
    replay[id].counters = []
    counters(metrics(), n, ghosts, variants[id], replay[id].counters)
  }
  if (process.argv.includes('--json')) console.log(JSON.stringify(replay, null, 2))
  else
    for (const [id, run] of Object.entries(replay)) {
      const name = (n) => (n === 0 ? '·' : (n < 0 ? '★' : '') + (cards[Math.abs(n)]?.name ?? 'Skeleton'))
      console.log(id, policy, 'seed', n, run.clear ? 'CLEAR' : 'OUT')
      for (const v of run.visits) {
        const me = Number(v.right),
          foe = 1 - me
        const result = ['loss', 'draw', 'win'][1 + v.result]
        const order = v.log.map((row) => name(row.pair[me]) + ' / ' + name(row.pair[foe]))
        console.log(
          'R' + v.round,
          result,
          v.hp[me] + '–' + v.hp[foe],
          'HP,',
          v.lives,
          v.lives === 1 ? 'life,' : 'lives,',
          v.income + 'g from Shrine',
        )
        console.log('  ' + order.join(' → '))
      }
    }
} else {
  const stats = make(arms, metrics),
    comparison = make(arms.slice(1), pairs)
  const openings = { baseline: opening(9), pact8: opening(8) }
  for (let seed = 1; seed <= n; seed++) {
    const ghosts = archive(seed)
    let ref
    for (const id of arms) {
      counters(stats[id], seed, ghosts, variants[id])
      const runs = builds.map((build) => play(seed, build, variants[id], ghosts))
      for (const run of runs) observe(stats[id], run, variants[id])
      if (ref) paired(comparison[id], ref, runs)
      else ref = runs
    }
  }
  for (const p of Object.values(comparison)) summarize(p)
  for (const m of Object.values(stats)) finalize(m)
  // Keep numeric vectors on one line in the checked-in, diffable result.
  const json = JSON.stringify({ seeds: n, openings, comparison, stats }, null, 2)
  console.log(json.replace(/\[[\d.,\snull-]+\]/g, (row) => JSON.stringify(JSON.parse(row))))
}
