import {
  cards,
  added,
  entries,
  duel,
  shop,
  fuse,
  make,
  empty,
  has,
} from './engine.mjs'

// Every pilot has the same access to the shop and can fall back to direct damage.
export const plans = {
  Furnace: 'Dynamo Discharge Capacitor Echo Overheat Nova Flint Tribute',
  Spell: 'Bolt Scout Well Thief Storm Overdrive Weaver Pact',
  Rampart: 'Monument Guardian Barrier Reckless Pact Scout Breaker Sun_Mirror',
  Trail: 'Wildfire Vine Finale Fork Bridge Roots Axis Spark',
  Garden: 'Seed Orchard Ember Squire Alchemist Parasite Teacher Investor',
  Rally: 'Banner Vine Blacksmith Squire Equalizer Ember Eclipse Abundance',
  Space: 'Hollow Oak Reckless Breaker Ember Bridge Blacksmith Shunt',
  Engine: 'Well Discharge Barrier Weaver Reckless Pact Shunt Monument',
  Pressure: 'Spark Breaker Curse Thief Ember Finale Scout Flint',
  Pivot: 'Ember Spark Seed Blacksmith Banner Wildfire Breaker Squire',
}
for (const p in plans)
  plans[p] = plans[p].split(' ').map((n) => n.replace('_', ' '))
export const rand = (seed) => () =>
  (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
// Preserve random ranks when sliding a name between tiers.
const names = Object.keys(cards).filter(
  (n) => !['Abundance', 'Tribute'].includes(n),
)
names.splice(names.indexOf('Overheat') + 1, 0, 'Abundance')
names.push('Tribute')
const base = names.filter((n) => !added.has(n))
export const direct = 'Spark Ember Flint Scout Breaker Thief'.split(' ')
const growth = 'Seed Blacksmith Teacher Orchard Investor'.split(' ')
export const tier = (n, arm) =>
  ['four', 'spot', 'rescue'].includes(arm)
    ? cards[n].tier
    : Math.min(3, cards[n].tier)
export function offers(seed, r, arm) {
  // Stable per-name ranks across arms. A guaranteed slot displaces only the final offer.
  const roll = rand((Math.imul(seed, 79817) ^ Math.imul(r, 90281)) >>> 0)
  roll()
  roll()
  const key = Object.fromEntries(names.map((n) => [n, roll()]))
  const unlocked = (['old', 'tuned'].includes(arm) ? base : names).filter(
    (n) => tier(n, arm) <= 1 + Math.floor((r - 1) / 2),
  )
  const order = unlocked.sort((a, b) => key[a] - key[b])
  const o = order.slice(0, 6)
  if (
    !['old', 'tuned', 'raw'].includes(arm) &&
    (r === 1 || (r === 3 && arm === 'rescue')) &&
    !o.some((n) => direct.includes(n))
  )
    o[5] = order.find((n) => direct.includes(n))
  if (
    ['spot', 'rescue'].includes(arm) &&
    r === 7 &&
    !o.some((n) => cards[n].tier === 4)
  )
    o[5] = order.find((n) => cards[n].tier === 4)
  return o
}
const compact = (b) => b.map((c) => (c ? { ...c } : null))
const anchor = [4, 5, 3, 7, 11, 6, 10, 2, 1, 0, 9, 8]
// Choose the arrow on purchase, then it travels with the card.
const arrows = [2, 3, 3, 2, 1, 1, 0, 3, 0, 3, 0, 3]
const count = (b, n) => b.filter((c) => has(c, n)).length
function price(n, arm) {
  return tier(n, arm) >= 3 ? 4 : 3
}
const harvest =
  'Hollow Ember Squire Alchemist Breaker Blacksmith Spark Teacher'.split(' ')
function value(n, b, plan, r) {
  const wants = plan === 'Garden' && r > 4 ? harvest : plans[plan],
    rank = wants.indexOf(n)
  let x = rank < 0 ? 0 : 10 - rank * 0.55
  if (direct.includes(n)) x += 3
  if (['Banner', 'Wildfire', 'Guardian', 'Vine', 'Hollow'].includes(n)) x += 2
  if (growth.includes(n)) x += r <= 4 ? 3 : -2
  if (count(b, n)) x -= 5
  if (
    count(b, n) &&
    ['Axis', 'Pact', 'Echo', 'Overheat', 'Sun Mirror', 'Tribute'].includes(n)
  )
    return -99
  if (
    ['Well', 'Scout'].includes(n) &&
    ['Overdrive', 'Barrier', 'Bolt', 'Storm'].some((t) => count(b, t))
  )
    x += 4
  if (
    ['Flint', 'Dynamo'].includes(n) &&
    ['Discharge', 'Nova'].some((t) => count(b, t))
  )
    x += 5
  if (
    n === 'Axis' &&
    (count(b, 'Bridge') || count(b, 'Wildfire') || count(b, 'Finale'))
  )
    x += 6
  if (n === 'Tribute' && (count(b, 'Discharge') || count(b, 'Nova'))) x += 6
  if (
    n === 'Eclipse' &&
    (count(b, 'Ember') || count(b, 'Vine') || count(b, 'Banner'))
  )
    x += 5
  if (
    n === 'Discharge' &&
    !count(b, n) &&
    ['Dynamo', 'Flint', 'Weaver', 'Tribute', 'Sun Mirror'].some((t) =>
      count(b, t),
    )
  )
    x += 7
  if (
    n === 'Reckless' &&
    ['Guardian', 'Monument', 'Barrier', 'Oak'].some((t) => count(b, t))
  )
    x += 5
  if (n === 'Bolt' && (count(b, 'Scout') || count(b, 'Well'))) x += 4
  if (plan === 'Space' && n === 'Hollow' && !count(b, 'Hollow')) x += 3
  if (
    plan === 'Garden' &&
    target.includes(n) &&
    !b.some((c) => c?.fx.some((n) => target.includes(n)))
  )
    x += 8
  if (n === 'Alchemist' && count(b, 'Orchard')) x += 6
  if (n === 'Storm' && count(b, 'Pact')) x += 5
  if (
    plan === 'Engine' &&
    n === 'Barrier' &&
    !count(b, 'Well') &&
    !count(b, 'Pact')
  )
    x -= 7
  if (
    plan === 'Engine' &&
    ['Discharge', 'Weaver'].includes(n) &&
    r < 3 &&
    !count(b, 'Dynamo') &&
    !count(b, 'Flint')
  )
    x -= 7
  if (plan === 'Engine' && n === 'Weaver' && count(b, 'Barrier')) x += 10
  if (plan === 'Engine' && n === 'Pact' && count(b, 'Barrier')) x += 10
  if (plan === 'Engine' && n === 'Reckless' && !count(b, 'Discharge')) x += 4
  if (plan === 'Trail' && n === 'Sculptor' && count(b, 'Wildfire')) x += 4
  return x
}
const target =
  'Wildfire Ember Spark Breaker Thief Banner Vine Guardian Hollow Finale Scout Bolt Discharge'.split(
    ' ',
  )
function fuseBest(b, force) {
  let best = force ? -Infinity : 2.9,
    pair
  for (let i = 0; i < 12; i++)
    for (let j = 0; j < 12; j++) {
      if (i === j || b[i]?.fx.length !== 1 || b[j]?.fx.length !== 1) continue
      const a = b[i].fx[0],
        z = b[j].fx[0]
      const score =
        (target.includes(a) ? 2 : 0) +
        (['Seed', 'Squire', 'Investor', 'Teacher', 'Sculptor'].includes(z)
          ? 2
          : 0) +
        (a === z ? 2 : 0) +
        (target.includes(z) ? 1 : 0) -
        Math.abs(b[i].v - b[j].v) * 0.6 -
        (a === 'Teacher' || z === 'Teacher' ? 1 : 0)
      if (score > best) {
        best = score
        pair = [i, j]
      }
    }
  if (!pair) return false
  const [i, j] = pair
  b[i] = fuse(b[i], b[j])
  b[j] = null
  return true
}
function place(b, n, r, old) {
  const i = anchor.find((k) => !b[k])
  const d = arrows[i]
  b[i] = make(n, d, old)
  shop(b, 'buy', i, old)
}
function arrange(b, k, old, seed, steps, enemy = empty()) {
  const rng = rand(seed)
  function merit(board) {
    const [s, t] = duel(board, enemy, k, old)
    let x = s.score - t.score + 0.32 * s.shield + 0.08 * s.count
    for (let i = 0; i < 12; i++) {
      const c = board[i]
      if (!c) continue
      if (
        has(c, 'Blacksmith') &&
        board[i + 4]?.fx.some((n) => target.includes(n))
      )
        x += 2
      if (has(c, 'Orchard') && i < 8 && !board[i + 4]) x += 1.2
      if (has(c, 'Alchemist') && has(board[i - 8], 'Orchard') && !board[i - 4])
        x += 4
      if (has(c, 'Parasite') && has(board[i - 4], 'Seed')) x += 2
    }
    return x
  }
  let best = merit(b)
  for (let j = 0; j < steps; j++) {
    const i = anchor.filter((i) => b[i])[
      Math.floor(rng() * b.filter(Boolean).length)
    ]
    if (i == null) break
    const t = j < k ? entries[j] : Math.floor(rng() * 12)
    if (t === i) continue
    ;[b[i], b[t]] = [b[t], b[i]]
    const x = merit(b)
    if (x >= best) best = x
    else [b[i], b[t]] = [b[t], b[i]]
  }
  return b
}
export function run(seed, plan, arm, stats) {
  const old = arm === 'old',
    b = empty(),
    out = []
  let gold = 0
  for (let r = 1; r <= 8; r++) {
    gold += 6 + shop(b, 'start')
    const o = offers(seed, r, arm)
    let fused = false
    const k = Math.min(3, Math.ceil(r / 2))
    while (o.length) {
      const affordable = o.filter((n) => price(n, arm) <= gold)
      if (!affordable.length) break
      const n = affordable.sort(
        (a, z) => value(z, b, plan, r) - value(a, b, plan, r),
      )[0]
      if (value(n, b, plan, r) < 0) break
      if (plan === 'Space' && b.filter(Boolean).length >= 8 && !fused)
        fused = fuseBest(b, true)
      if (
        plan === 'Space' &&
        b.filter(Boolean).length >= 8 &&
        value(n, b, plan, r) < 6
      )
        break
      if (!b.includes(null) && !fused) fused = fuseBest(b, true)
      if (
        !b.includes(null) ||
        (plan === 'Space' && b.filter(Boolean).length >= 8)
      ) {
        const used = b
          .map((c, i) => [
            i,
            c
              ? c.fx.reduce((t, z) => t + value(z, b, plan, r), 0) + c.v
              : Infinity,
          ])
          .sort((a, z) => a[1] - z[1])
        if (used[0][1] >= value(n, b, plan, r)) break
        gold += shop(b, 'sell', used[0][0])
      }
      o.splice(o.indexOf(n), 1)
      place(b, n, r, old)
      gold -= price(n, arm)
      if (stats) stats[n] = (stats[n] ?? 0) + 1
    }
    if (plan === 'Garden') {
      const t = b.findIndex((c) => has(c, 'Teacher') && c.fx.length === 1)
      const sink = b.findIndex(
        (c, i) => i < 8 && c?.fx.some((z) => target.includes(z)),
      )
      if (t >= 0 && sink >= 0 && t !== sink + 4)
        [b[t], b[sink + 4]] = [b[sink + 4], b[t]]
      if (t >= 0 && sink >= 0) gold += shop(b, 'sell', sink + 4)
    }
    if (!fused && b.filter(Boolean).length >= 4) fuseBest(b, false)
    arrange(b, k, old, Math.imul(seed, 1099) + r, 10)
    if (r === 8) out.preEnd = compact(b)
    shop(b, 'end')
    out.push(compact(b))
    shop(b, 'after')
  }
  return out
}
export function prepare(b, enemy, seed, old) {
  const arranged = arrange(compact(b), 3, old, seed, 18, enemy)
  shop(arranged, 'end')
  return arranged
}
export const result = ([a, b]) =>
  a.score === b.score ? 0.5 : +(a.score > b.score)
