import assert from 'node:assert/strict'
import { tiers } from './roster.mjs'
import { fight } from './combat.mjs'

const ids = tiers[0]
const pairs = ids.flatMap((a) => ids.map((b) => [a, b]))

// Enumerate multisets in sorted order. Multiply by distinct permutations at
// the leaf to recover the probability of drawing this shop without replacement.
function shops(prefix = [], start = 0, probability = 1, permutations = 1) {
  if (prefix.length === 4) {
    const choices = pairs.flatMap(([a, b], k) =>
      prefix.includes(a) && prefix.indexOf(b) >= 0 && (a !== b || prefix.indexOf(a) !== prefix.lastIndexOf(b))
        ? [k]
        : [],
    )
    return [{ choices, weight: probability * permutations }]
  }
  const out = []
  for (let j = start; j < ids.length; j++) {
    const count = prefix.filter((n) => n === ids[j]).length
    out.push(
      ...shops(
        [...prefix, ids[j]],
        j,
        (probability * (9 - count)) / (90 - prefix.length),
        (permutations * (prefix.length + 1)) / (count + 1),
      ),
    )
  }
  return out
}

export function opening(pact) {
  const matrix = pairs.map((a) => pairs.map((b) => fight(a, b, pact).outcome))
  matrix.forEach((row, i) => row.forEach((x, j) => assert(x === -matrix[j][i])))
  const offers = shops()
  assert.equal(offers.length, 715)
  assert(Math.abs(offers.reduce((s, x) => s + x.weight, 0) - 1) < 1e-10)
  const scores = (dist) => matrix.map((row) => row.reduce((sum, x, i) => sum + ((1 + x) * dist[i]) / 2, 0))
  const first = scores(pairs.map(([a, b]) => (a === b ? 8 : 9) / 890))
  const chosen = Array(100).fill(0)
  for (const { choices, weight } of offers) {
    const best = Math.max(...choices.map((k) => first[k]))
    const tied = choices.filter((k) => best - first[k] < 1e-10)
    for (const k of tied) chosen[k] += weight / tied.length
  }
  const selected = scores(chosen)
  const k = pairs.findIndex(([a, b]) => a === 7 && b === 7)
  const pct = (n) => +(n * 100).toFixed(3)
  return {
    shops: offers.length,
    orderedMatchups: 10000,
    doublePactWDL: [1, 0, -1].map((x) => matrix[k].filter((y) => y === x).length),
    vsSelectedPct: pct(selected[k]),
    shopsSelectingPactPct: pct(chosen.reduce((s, w, i) => s + (pairs[i].includes(7) ? w : 0), 0)),
    bestVsSelected: pairs[selected.indexOf(Math.max(...selected))],
  }
}
