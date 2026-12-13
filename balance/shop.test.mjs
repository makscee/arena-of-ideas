import { test } from 'node:test'
import assert from 'node:assert/strict'
import { builds, start, roll, openingPass, place, shop, stream, variants } from './shop.mjs'
import { archive, play, settle } from './season.mjs'
import { tier } from './roster.mjs'

function checkBag(p) {
  for (let id = 1; id <= 50; id++) {
    const units = p.grid.reduce((n, c) => n + (c?.id === id ? c.copies : 0), 0)
    assert(p.bag[id] >= 0)
    assert.equal(
      p.bag[id] + p.offers.filter((n) => n === id).length + units,
      [9, 7, 6, p.config.stock][tier[id]],
    )
  }
}

test('return offers, hold whole shop across expansion, reroll Tier IV slot too', () => {
  const p = start(1, 'Flex'),
    rand = stream(5)
  const six = roll(p, 6, rand)
  const seven = roll(p, 7, rand, true)
  assert.deepEqual(seven.slice(0, 5), six)
  assert.equal(tier[seven[5]], 3)
  assert.deepEqual(roll(p, 8, rand, true), seven)
  assert.notDeepEqual(roll(p, 8, rand), seven)
  checkBag(p)
})

test('Patron consumes real stock, merges, checks tier and cap, no synthetic copy', () => {
  const p = start(1, 'Solar')
  p.grid = [6, -6, -3, 3, 43, -3, 3, 43, 0].map((n) =>
    n ? { id: Math.abs(n), copies: n < 0 ? 3 : 1 } : null,
  )
  for (const c of p.grid) if (c) p.bag[c.id] -= c.copies
  const visit = { income: 0, triples: [], patron: [] }
  openingPass(p, visit)
  assert.deepEqual(visit.triples, [3, 43])
  assert.equal(p.gold, 3)
  checkBag(p)
  p.grid[1].copies = 1
  p.grid[4].copies = 1
  p.bag[3] = 0
  p.grid[3].copies = 1
  openingPass(p, visit)
  assert.deepEqual(visit.patron, [3, 43])
})

test('finite stock through stack, sell, freeze and reroll for each policy', () => {
  let sold = 0,
    frozen = 0,
    rerolls = 0
  for (const config of Object.values(variants))
    for (const build of builds) {
      const p = start(63, build, config)
      for (let r = 1; r <= 10; r++) {
        const v = shop(p, r)
        assert(p.gold >= 0)
        checkBag(p)
        sold += v.sold.length
        frozen += +p.frozen
        rerolls += v.rolls.length - 1
        for (const row of v.rolls) {
          assert.equal(row.length, r < 3 ? 4 : r < 7 ? 5 : 6)
          assert.equal(row.filter((n) => tier[n] === 3).length, +(r >= 7))
        }
      }
    }
  assert(sold && frozen && rerolls)
})

test('four lives, champion loss stipend, one draw replay and three attempts', () => {
  const p = start(42, 'Flex')
  for (let i = 1; i <= 4; i++) assert.equal(settle(p, i, -1), i < 4)
  const q = start(5, 'Flex')
  assert(settle(q, 10, 0))
  assert(!settle(q, 10, 0))
  const z = start(2, 'Solar')
  assert(settle(z, 10, -1))
  const visit = shop(z, 10, [])
  assert.equal(visit.gold + visit.buys.length * 3, 7)
  assert(settle(z, 10, -1))
  assert(!settle(z, 10, 1))
  assert(z.clear)
})

test('seed replay is identical, opponent inputs immutable and fixed across arms', () => {
  for (let seed = 1; seed <= 10; seed++) {
    const ghosts = archive(seed)
    assert.equal(ghosts.length, 10)
    const a = play(seed, 'Flex', variants.baseline, ghosts, true)
    assert.deepEqual(a, play(seed, 'Flex', variants.baseline, archive(seed), true))
    const b = play(seed, 'Flex', variants.pact8, ghosts, true)
    for (const v of [...a.visits, ...b.visits]) assert.equal(v.ghost, ghosts[v.round - 1])
    assert.deepEqual(ghosts, archive(seed))
  }
})

test('Spacing keeps exactly one copy of each card when a sacrifice target leaves a hole', () => {
  const p = start(1, 'Spacing')
  p.grid[0] = { id: 13, copies: 1 }
  p.grid[1] = { id: 12, copies: 1 }
  p.bag[13]--
  p.bag[12]--
  place(p)
  checkBag(p)
})
