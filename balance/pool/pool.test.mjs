import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, added, shop, make, duel, empty, fuse } from './engine.mjs'
import { offers, run, plans } from './trial.mjs'
const row = (...names) => {
  const b = empty()
  names.forEach((n, j) => (b[4 + j] = typeof n === 'string' ? make(n) : n))
  return b
}
const play = (b, k = 1) => duel(b, empty(), k)[0]
test('roster, compact faces and every ordered Infuse pair', () => {
  const names = Object.keys(cards)
  assert.equal(names.length, 48)
  assert.equal(names.length - added.size, 39)
  for (const a of names) {
    assert.ok(
      a.length <= 10 && cards[a].text.length <= 39 && cards[a].v >= 1,
      a,
    )
    for (const z of names) {
      const pair = fuse(make(a), make(z, 3))
      assert.equal(pair.d, 1)
      assert.equal(pair.v, Math.floor((cards[a].v + cards[z].v) / 2))
      assert.throws(() => fuse(pair, make(a)))
      const b = row(pair, 'Spark')
      b[0] = make('Well')
      b[3] = make('Guardian', 2)
      b[11] = make('Flint', 0)
      b[7] = make('Dynamo', 3)
      b[6] = make('Bolt', 3)
      const c = structuredClone(b)
      shop(c, 'start')
      shop(c, 'end')
      const d = duel(b, c),
        r = duel(c, b)
      for (let i = 0; i < 2; i++) {
        assert.equal(d[i].score, r[1 - i].score)
        for (const x of [
          d[i].charge,
          d[i].shield,
          d[i].mana,
          d[i].score,
          ...d[i].v,
        ])
          assert.ok(Number.isSafeInteger(x) && x >= 0)
        assert.ok(d[i].count <= 36)
      }
    }
  }
})
test('overlapping branches share visits, first means first in chain', () => {
  const b = row(make('Fork', 0), 'Spark')
  b[0] = make('Ember')
  b[1] = make('Scout', 2)
  b[5].d = 0
  assert.equal(play(b).count, 4)
  assert.equal(play(b).score, 3)
  assert.equal(play(row(make('Bridge'), null, null, 'Spark')).score, 2)
  assert.equal(play(row(make('Spark', 3), null, null, 'Spark')).score, 2)
  assert.equal(play(row(null, 'Ember')).score, 0)
})
test('Mana skips only its effect. Pact, Barrier and Weaver interact once', () => {
  const b = row('Well', 'Well', 'Barrier', 'Bolt')
  b[0] = make('Pact')
  b[1] = make('Weaver')
  const s = play(b)
  assert.deepEqual([s.mana, s.shield, s.charge, s.score], [2, 4, 12, 5])
  assert.equal(play(row('Barrier', 'Bolt', 'Spark')).score, 2)
  assert.equal(play(row(fuse(make('Bolt'), make('Well')))).score, 0)
  assert.equal(play(row(fuse(make('Well'), make('Bolt')))).score, 3)
})
test('Charge waits, refunds do not trigger Overheat, Nova skips on shortage', () => {
  const b = row('Dynamo', 'Discharge')
  b[0] = make('Overheat')
  b[1] = make('Echo')
  assert.equal(play(b).score, 6)
  assert.equal(play(b).charge, 3)
  assert.equal(play(row('Flint', 'Nova')).score, 1)
  assert.equal(play(row('Dynamo', 'Capacitor', 'Discharge')).score, 5)
  assert.equal(play(row('Dynamo', 'Capacitor', 'Discharge'), 3).charge, 0)
})
test('opposite by activation, empty chain, break and block timing', () => {
  const b = row('Curse', 'Spark'),
    enemy = row('Spark', 'Guardian')
  const [a, z] = duel(b, enemy, 1)
  assert.deepEqual([a.score, z.score], [0, 1])
  assert.equal(duel(row('Breaker'), row('Guardian'), 1)[0].score, 2)
  const m = row('Guardian')
  m[1] = make('Sun Mirror')
  const [s] = duel(m, row('Spark'), 1)
  assert.equal(s.charge, 2)
  assert.equal(s.shield, 0)
})
test('battle growth resets, Shield carries and chain bonuses expire', () => {
  const b = row('Banner', 'Ember')
  b[3] = make('Guardian', 2)
  b[11] = make('Reckless')
  const s = play(b, 3)
  assert.deepEqual([s.score, s.v[5], b[5].v], [6, 2, 1])
  assert.equal(play(b, 3).score, 6)
  b[0] = make('Eclipse')
  assert.equal(play(b, 3).v[5], 3)
})
test('one Orchard output, fixed sale, consumed only once, no income scaling', () => {
  const b = empty()
  b[0] = make('Orchard')
  b[8] = make('Alchemist')
  b[8].v = 100
  assert.equal(shop(b, 'start'), 3)
  assert.equal(b[8].v, 101)
  assert.equal(b[4], null)
  b[8] = make('Parasite')
  assert.equal(shop(b, 'start'), 0)
  assert.equal(b[8].v, 2)
  assert.equal(b[4].v, 0)
  shop(b, 'after')
  assert.equal(b[4].v, 1)
  b[8] = make('Teacher')
  assert.equal(shop(b, 'sell', 8), 1)
  assert.equal(b[4].v, 2)
  assert.equal(shop(b, 'sell', 8), 0)
})
test('matched tier arms, repeatable shops, every plan playable', () => {
  for (let seed = 1; seed < 100; seed++)
    for (let r = 1; r <= 8; r++) {
      const o = offers(seed, r, 'spot')
      assert.equal(new Set(o).size, 6)
      if (r <= 4) assert.deepEqual(o, offers(seed, r, 'three'))
      if (r < 7) assert.ok(o.every((n) => cards[n].tier < 4))
      if (r === 7) assert.ok(o.some((n) => cards[n].tier === 4))
    }
  for (const p in plans)
    assert.deepEqual(run(12, p, 'spot'), run(12, p, 'spot'))
})
test('the first purchase changes the same second shop', () => {
  assert.equal(play(row('Scout', 'Bolt')).score, 4)
  assert.equal(play(row('Flint', 'Discharge')).score, 2)
  assert.equal(play(row('Flint', 'Bolt')).score, 1)
  assert.equal(play(row('Scout', 'Discharge')).score, 1)
})
test('routing, global and conversion limits', () => {
  const b = row(make('Spark', 0), 'Spark')
  b[0] = make('Finale')
  b[3] = make('Axis')
  const [a, z] = duel(b, row(make('Ember', 0), 'Flint'), 1)
  assert.equal(a.score, 4)
  assert.equal(z.score, 2)
  const c = row('Dynamo', 'Shunt', 'Reckless')
  assert.equal(play(c).score, 6)
  assert.equal(play(c).charge, 1)
})
test('two entries, shared snapshots, off-route Weaver', () => {
  const b = row(
    fuse(make('Weaver'), make('Scout')),
    'Bolt',
    fuse(make('Eclipse', 2), make('Spark')),
  )
  b[3] = make('Well', 2)
  b[7] = make('Bolt', 3)
  const s = play(b, 2)
  assert.deepEqual(
    [s.score, s.mana, s.charge, s.v[4], s.v[6]],
    [10, 1, 3, 2, 4],
  )
})
test('Blacksmith opening, round two ends with no carry', () => {
  for (const [first, second, score] of [
    ['Scout', 'Bolt', 6],
    ['Flint', 'Discharge', 4],
    ['Flint', 'Nova', 5],
  ]) {
    const b = row(first)
    b[0] = make('Blacksmith')
    shop(b, 'end')
    play(b)
    b[5] = make(second)
    b[6] = make('Guardian')
    shop(b, 'end')
    const s = play(b)
    assert.deepEqual([s.score, s.shield], [score, 2])
  }
})
test('Roots reads Overdrive before selecting weaker neighbors', () => {
  const b = row('Well', 'Overdrive', make('Roots', 1))
  b[2] = make('Dynamo')
  assert.equal(play(b).charge, 3)
  b[4] = null
  assert.equal(play(b).charge, 0)
})
test('Sculptor buys one clockwise turn and a permanent point', () => {
  const b = row(make('Spark', 3))
  b[8] = make('Sculptor')
  shop(b, 'buy', 8)
  assert.deepEqual([b[4].v, b[4].d], [3, 0])
})
test('the third shop offers an immediate scorer, seventh offers a global', () => {
  for (let seed = 1; seed < 500; seed++) {
    assert.ok(
      offers(seed, 3, 'rescue').some((n) =>
        ['Breaker', 'Thief', 'Ember', 'Scout', 'Spark', 'Flint'].includes(n),
      ),
    )
    assert.ok(
      offers(seed, 7, 'rescue').some(
        (n) => cards[n].tier === 4 && cards[n].text.startsWith('Global:'),
      ),
    )
  }
})
test('a late Thief cannot undo Bolt, an early Thief can', () => {
  const b = row('Well', 'Bolt', 'Spark')
  const thief = make('Thief')
  thief.v = 2
  assert.equal(duel(row('Scout', thief), b, 1)[1].score, 5)
  assert.equal(duel(row(thief, 'Scout'), b, 1)[1].score, 2)
})
