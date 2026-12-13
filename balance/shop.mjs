import { cards, colors, tiers, tier } from './roster.mjs'
import { fight } from './combat.mjs'

export const baseline = { pact: 9, stock: 6, income: true }
export const variants = {
  baseline,
  pact8: { ...baseline, pact: 8 },
  iv3: { ...baseline, stock: 3 },
  noTax: { ...baseline, income: false },
}
export const field = ['Flex', ...colors]
export const builds = [...field, 'Spacing']
export const school = (build) => (build === 'Spacing' ? 'Cobalt' : build)

// A separate deterministic stream per seat/round/attempt/roll. Extra rolls in
// one arm cannot advance the other arm's next shop or its opponent schedule.
export function stream(...keys) {
  let state = 0x811c9dc5
  for (const k of keys) state = Math.imul(state ^ k, 0x01000193)
  return (n) => {
    state = (state + 0x9e3779b9) | 0
    let x = Math.imul(state ^ (state >>> 16), 0x21f0aaad)
    x = Math.imul(x ^ (x >>> 15), 0x735a2d97)
    return Math.floor((((x ^ (x >>> 15)) >>> 0) * n) / 4294967296)
  }
}

export function start(seed, build, config = baseline) {
  return {
    seed,
    build,
    config,
    bag: tier.map((t) => (t === null ? 0 : [9, 7, 6, config.stock][t])),
    grid: Array(9).fill(null),
    offers: [],
    frozen: false,
    lives: 4,
    gold: 0,
    attempts: 0,
    draws: 0,
    wins: 0,
    lost: false,
    clear: false,
  }
}

function draw(p, t, rand) {
  const total = tiers[t].reduce((n, id) => n + p.bag[id], 0)
  let pick = rand(total)
  for (const id of tiers[t])
    if ((pick -= p.bag[id]) < 0) {
      p.bag[id]--
      return id
    }
  throw Error('Empty tier')
}

export function roll(p, round, rand, keep = false) {
  if (!keep) {
    for (const id of p.offers) if (id) p.bag[id]++
    p.offers = []
  }
  const slots = round < 3 ? 4 : round < 7 ? 5 : 6
  for (let k = 0; k < slots; k++) {
    if (p.offers[k]) continue
    const n = rand(100)
    const t = k === 5 ? 3 : round < 3 ? 0 : round < 6 ? +(n >= 40) : n < 20 ? 0 : n < 55 ? 1 : 2
    p.offers[k] = draw(p, t, rand)
  }
  return p.offers.slice()
}

const owned = (p, id) => p.grid.filter((c) => c?.id === id && c.copies < 3)
const copies = (list) => list.reduce((s, c) => s + c.copies, 0)
const number = (c) => (!c ? 0 : c.copies === 3 ? -c.id : c.id)
export const board = (p) => p.grid.map(number)

function add(p, id, slot, visit) {
  const group = owned(p, id)
  if (copies(group) === 2) {
    for (const c of group) p.grid[p.grid.indexOf(c)] = null
    p.grid[slot] = { id, copies: 3 }
    visit.triples.push(id)
  } else if (p.grid[slot]) p.grid[slot].copies++
  else p.grid[slot] = { id, copies: 1 }
}

export function openingPass(p, visit) {
  const initial = p.grid.map(number)
  initial.forEach((face, i) => {
    if (!face || number(p.grid[i]) !== face) return
    if (Math.abs(face) === 3 && p.config.income) visit.income = Math.min(3, visit.income + (face < 0 ? 2 : 1))
    if (Math.abs(face) !== 6) return
    const c = p.grid[i + 3]
    if (c && c.copies < 3 && tier[c.id] <= +(face < 0) && p.bag[c.id]) {
      p.bag[c.id]--
      add(p, c.id, i + 3, visit)
      visit.patron.push(c.id)
    }
  })
  p.gold += visit.income
}

// Fixed priors across experiments. No outcome fitting. Color specialists give
// their school a premium but still buy enablers and strong off-color cards.
const strength = [
  0, 5, 6, 4, 6, 6, 3, 7, 6, 6, 5, 6, 4, 6, 5, 5, 4, 5, 6, 6, 4, 5, 6, 5, 3, 4, 5, 5, 5, 3, 5, 4, 4, 4, 9, 7,
  6, 9, 5, 7, 5, 6, 4, 8, 6, 5, 7, 8, 5, 5, 6,
]
const setup = [47, 33, 49, 34, 40, 23, 37, 35, 38, 5, 45, 2, 24, 29, 27, 30, 18, 20, 7, 43, 11, 15, 16]
const finisher = [10, 9, 22, 32, 17, 36]
const consumers = [25, 26, 27, 28, 30, 36, 42, 48]
function value(p, id, r) {
  const has = (...ids) => p.grid.some((c) => c && ids.includes(c.id))
  let v = strength[id] + 0.6 * tier[id] + (cards[id].color === school(p.build) ? 3 : 0)
  if (id === 3 && r < 6) v += p.build === 'Solar' ? 4 : 2
  if (id === 6 && r < 8) v += 2
  if (consumers.includes(id) && id !== 28 && !has(24, 29)) v -= 2
  if ([24, 29].includes(id) && (school(p.build) === 'Cobalt' || has(...consumers))) v += 3
  if (id === 1 && has(2, 3, 5, 45)) v += 3
  if ([33, 20].includes(id) && has(18, 44, 47)) v += 3
  if ([16, 17].includes(id) && has(15)) v += 4
  if ([13, 41, 50].includes(id) && has(12, 40)) v += 2
  if (id === 23 && has(21, 19, 37)) v += 3
  return v
}

function position(p, c) {
  const id = c.id
  if ([6, 13, 41].includes(id)) return -40
  if (id === 12) return 50
  if (id === 29) return -1
  if (id === 24 && p.grid.every(Boolean)) return 8
  if (p.build === 'Crimson' && [7, 43, 8, 11].includes(id)) return -35
  if (p.build === 'Solar' && [49, 5, 2].includes(id)) return -35
  if (p.build === 'Violet' && id === 40) return -45
  if (p.build === 'Emerald' && [33, 47].includes(id)) return -45
  if (p.build === 'Cobalt' && [24, 27].includes(id)) return -35
  if (setup.includes(id)) return setup.indexOf(id) - 25
  if (finisher.includes(id)) return 10 + finisher.indexOf(id)
  return 0
}

export function place(p, champion) {
  const lineup = p.grid.filter(Boolean).sort((a, b) => position(p, a) - position(p, b))
  while (lineup.length < 9) lineup.push(null)
  for (let i = 0; i < 6; i++) {
    const id = lineup[i]?.id
    if (![6, 13, 41].includes(id)) continue
    const target = lineup.findIndex(
      (c, k) =>
        k > i && c && (id === 6 ? c.copies < 3 && tier[c.id] <= +(lineup[i].copies === 3) : c.id === 12),
    )
    if (target >= 0) [lineup[i + 3], lineup[target]] = [lineup[target], lineup[i + 3]]
  }
  if (p.build === 'Spacing') {
    // Spend Stargazer Mana up front. Hold Archivist and its spenders for
    // mid-board, once at least three other cards have revealed.
    const stars = lineup.filter((c) => c?.id === 24)
    const books = lineup.filter((c) => c?.id === 29)
    const spells = lineup.filter((c) => consumers.includes(c?.id))
    const other = lineup.filter((c) => c && ![24, 29, ...consumers].includes(c.id))
    const ordered = [
      ...stars,
      ...other.splice(0, Math.max(0, 3 - stars.length)),
      ...books,
      ...spells,
      ...other,
    ]
    lineup.fill(null).splice(0, ordered.length, ...ordered)
  }
  p.grid = lineup
  // Only the visible champion allows a look ahead. Try two alternative orders.
  if (champion) {
    let best = -2
    for (const grid of [lineup, lineup.slice().reverse(), lineup.slice(3).concat(lineup.slice(0, 3))]) {
      const result = fight(grid.map(number), champion, p.config.pact).outcome
      if (result > best) {
        p.grid = grid
        best = result
      }
      if (best === 1) break
    }
  }
}

function choice(p, r) {
  const reserveSpace =
    p.build === 'Spacing' && p.grid.some((c) => c?.id === 24) && p.grid.filter(Boolean).length >= 7
  const free = reserveSpace ? -1 : p.grid.indexOf(null)
  let worst = -1,
    cost = Infinity
  if (free < 0)
    p.grid.forEach((c, k) => {
      if (!c) return
      const v = value(p, c.id, r) + (c.copies === 3 ? 5 : c.copies - 1)
      if (v < cost) {
        cost = v
        worst = k
      }
    })
  let best
  p.offers.forEach((id, index) => {
    if (!id) return
    const same = owned(p, id),
      n = copies(same)
    const stack = n === 2 || (n && free < 0)
    const slot = stack ? p.grid.indexOf(same[0]) : free >= 0 ? free : worst
    const sell = !stack && free < 0
    const rating = value(p, id, r) + (n === 2 ? 6 : n ? 1.5 : 0)
    if (sell && rating <= cost + 0.25) return
    if (!best || rating > best.rating) best = { id, index, slot, sell, rating }
  })
  return best
}

export function shop(p, r, champion) {
  const v = { round: r, rolls: [], buys: [], sold: [], triples: [], income: 0, patron: [] }
  const refresh = (keep) => v.rolls.push(roll(p, r, stream(p.seed, r, p.attempts, v.rolls.length), keep))
  p.gold = Math.min(3, p.gold) + (p.attempts ? 6 : Math.min(r + 5, 10)) + Number(p.lost)
  refresh(p.frozen)
  openingPass(p, v)
  const budget = { Flex: 1, Solar: 0, Crimson: 1, Violet: 2, Emerald: 2, Cobalt: 3, Spacing: 3 }[p.build]
  for (;;) {
    const buy = choice(p, r)
    const refund = buy?.sell ? 2 * p.grid[buy.slot].copies : 0
    if (p.gold >= 4 && v.rolls.length <= budget && (!buy || buy.rating < 6.5)) {
      p.gold--
      refresh(false)
      continue
    }
    if (!buy || p.gold + refund < 3) {
      p.frozen = !!buy && buy.rating >= 8
      break
    }
    const { id, index, slot, sell } = buy
    if (sell) {
      const old = p.grid[slot]
      v.sold.push(number(old))
      p.bag[old.id] += old.copies
      p.grid[slot] = null
    }
    p.gold += refund - 3
    p.offers[index] = 0
    v.buys.push(id)
    add(p, id, slot, v)
  }
  place(p, champion)
  return { ...v, frozen: p.frozen, gold: p.gold, board: board(p) }
}
