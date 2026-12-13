import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fight } from './combat.mjs'
import { colors, tiers, packet } from './roster.mjs'
import { opening } from './opening.mjs'

function check(a, b) {
  const x = fight(a, b, 9, true),
    y = fight(b, a, 9, true)
  assert(x.outcome === -y.outcome)
  assert.deepEqual(x.ps, y.ps.reverse())
  assert.equal(x.capped, false)
  return x
}
const left = (a, b = []) => check(a, b).ps[0]
const hp = (a, b = []) => check(a, b).ps.map((p) => p.hp)

test('catalog, every face and the one Skeleton, mirrored and self-play', () => {
  assert.deepEqual(
    tiers.map((t) => t.length),
    [10, 20, 15, 5],
  )
  for (const color of colors) assert.equal(packet.cards.filter((c) => c.color === color).length, 10)
  for (let n = 1; n <= 51; n++)
    for (const id of n === 51 ? [n] : [n, -n]) {
      const a = [24, 2, id, 12, 15, 7, 18, 28]
      check(a, [19, 3, 41, 12, 15, 9, 10, 20])
      assert.equal(check(a, a).outcome, 0)
    }
  assert.deepEqual(hp([51]), [30, 28])
})

test('10,000 directed games each, including all mirrors and 715 weighted shops', () => {
  const base = opening(9),
    eight = opening(8)
  assert.deepEqual(base.doublePactWDL, [94, 1, 5])
  assert.deepEqual(eight.doublePactWDL, [84, 1, 15])
  assert.deepEqual([base.vsSelectedPct, base.shopsSelectingPactPct], [93.768, 34.888])
  assert.deepEqual([eight.vsSelectedPct, eight.shopsSelectingPactPct], [69.124, 31.122])
  assert.deepEqual(eight.bestVsSelected, [2, 8])
})

test('payment in full, lethal self-cost still attacks, Weakness only once', () => {
  assert.equal(left([3, 1]).shield, 3)
  assert.deepEqual(hp([2, 1]), [30, 19])
  assert.deepEqual(hp([28]), [30, 27])
  assert.deepEqual(hp([24, 28], [24, 19]), [30, 26])
  assert.deepEqual(hp([24, 24, 24, 7], [7, 7, 7]), [0, 12])
  assert.deepEqual(hp([24, 24, 7], [-7, -7]), [2, 24])
})

test('Ward consumes hostile Seal, Destroy and Swap, pays once otherwise', () => {
  assert.equal(left([6, 0, 0, 12]).shield, 2)
  assert.equal(left([6, 13, 0, 0, 12]).grave.length, 1)
  assert.equal(left([24, 6, 0, 0, 12], [24, 30]).shield, 0)
  assert.equal(left([24, 6, 0, 0, 12], [24, 30]).grid[4].up, true)
  assert.equal(left([6, 0, 0, 12], [41, 0, 0, 12]).grid[3].up, true)
  assert.equal(left([6, 0, 0, 12], [24, 0, 0, 26]).grid[3].id, 12)
  assert.equal(left([6, 0, 0, 12], [24, 0, 0, -26]).grid[3].id, 26)
  assert.equal(left([24, 24, 12, 8], [24, 30]).grid[2].seal, true)
  assert.equal(left([24, 24, 12, 38], [24, 30]).grid[2].up, true)
  assert.equal(left([6, 0, 0, 12, 8], [-42]).grid[3].id, 12)
  assert.deepEqual(hp([38, 13, 0, 0, 12]), [30, 17])
})

test('Tricksters trade once including fallback, both simultaneous costs commit', () => {
  const duel = check([24, 26], [24, 26])
  assert.equal(duel.steps, 2)
  assert(duel.ps.every((p) => p.mana === 11 && p.grid[1].swapped))
  assert.equal(left([24, 26], [7]).grid[1].id, 7)
  assert.deepEqual(hp([24, 26], [7]), [18, 18])
})

test('Death Choir, dying Necromancer, On Destroy and exhausted slots', () => {
  const p = left([40, 13, 13, 0, 12, 14])
  assert.equal(p.grave.length, 1)
  assert.equal(p.grave[0].id, 14)
  assert.equal(p.grid[3].id, 12)
  assert.deepEqual(hp([-40, 13, 0, 0, 12]), [30, 11])
  assert.equal(left([15, 16, 14]).grave.length, 2)
  assert.deepEqual(hp([15, -16]), [30, 14])
  assert.deepEqual(hp([12, -17]), [30, 18])
})

test('Spiral retains identity, Skeleton damage and spent charges, never mutates input', () => {
  const a = [24, 15, -36]
  const p = left(a)
  assert.deepEqual(a, [24, 15, -36])
  assert(p.grid[1].gold)
  assert(p.grid.filter((c) => c?.id === 51).every((c) => !c.gold))
  assert.equal(left([24, 34, 24, 36], [-7, -7, -7, 24]).grid[1].spent, 1)
  const loop = check([24, 36, 36], [2, 2])
  assert(loop.guards > 0)
  assert(loop.steps < 20)
})

test('Archmages cancel matching durations, Mimic uses previous completed face', () => {
  const x = check([24, 27, 8, 7], [24, -27, 8, 7])
  assert.deepEqual(
    x.log.map((row) => row.pair),
    [
      [24, 24],
      [27, -27],
      [0, 8],
      [8, 7],
      [7, 0],
    ],
  )
  assert.deepEqual(hp([24, 48], [7, 2]), [18, 25])
  assert.equal(left([24, 48], [34, 7]).mana, 14)
})

test('Angel blocks lethal hits including Poison, Moon inverts the separate heal', () => {
  assert.deepEqual(hp([34, 24, 24], [-7, -7, 7]), [7, 21])
  assert.deepEqual(hp([34, 24, 24], [-7, -7, 11]), [0, 24])
  assert.equal(left([34, 24, 24], [-7, -7, 18]).hp, 7)
  assert.deepEqual(hp([37], [11]), [19, 30])
  assert.deepEqual(hp([23, -37]), [42, 18])
  assert.deepEqual(hp([23, 21], [7]), [23, 25])
})

test('Mirror and Ram, simultaneous Ripostes, cleanse before consume, Poison timing', () => {
  const x = check([49, 24, -39], [49, -2, 24])
  assert.deepEqual(
    x.ps.map((p) => p.hp),
    [18, 21],
  )
  assert.deepEqual(hp([43], [43]), [18, 18])
  assert.deepEqual(hp([24, 4], [18, 20]), [30, 23])
  assert.deepEqual(hp([-18, 24, 24, 24]), [30, 17])
  assert.deepEqual(hp([45], [18]), [30, 30])
  assert.deepEqual(hp([45, 24], [18, -20]), [24, 30])
  assert.deepEqual(hp([47], [15]), [26, 28])
})

test('Citadel counts once, knockout wins, removal deactivates an aura', () => {
  assert.equal(check([5, 5], [-37]).outcome, -1)
  assert.equal(check([5, 5], [37]).outcome, 1)
  assert.equal(check([5, -2, 24, 24], [-33, -18, -18, -18]).outcome, -1)
  assert.equal(left([5, 2], [24, 46]).grid[0], null)
  assert.equal(left([5, 45], [24, 46]).grid[0].id, 5)
  assert.deepEqual(hp([35, 7], [46, 24]), [21, 18])
})

test('mixed Golden boards preserve seat symmetry across targeting conflicts', () => {
  let state = 63
  const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0)
  const board = () =>
    Array.from({ length: 9 }, () => {
      const n = (next() >>> 8) % 55
      return n > 50 ? 0 : next() & 16 ? n : -n
    })
  for (let k = 0; k < 2000; k++) {
    const a = board(),
      b = board()
    try {
      check(a, b)
    } catch (e) {
      console.log({ k, a, b })
      throw e
    }
  }
})

test('Golden rules stay fixed across Pact trials, even with repeated effects', () => {
  assert.deepEqual(fight([-7], [8], 9), fight([-7], [8], 8))
  assert.deepEqual(hp([24, -7, 0, 0, -25]), [21, 0])
  assert.deepEqual(hp([24, -48], [-7]), [10, 0])
  assert.deepEqual(hp([24, 48], [49]), [30, 30])
  assert.equal(left([24, 48], [-49]).shield, 6)
})

test('Golden Gatekeeper, Blight, Witch, Jester and Rustcap', () => {
  assert.equal(left([-38, 24, 24, 24, 24, 24, 24]).shield, 10)
  assert.deepEqual(hp([-33, 24, 24]), [30, 21])
  const p = left([24, 24, 12, 8], [24, -30])
  assert(p.grid[2].seal && p.grid[3].seal)
  assert.equal(left([24, 8, 7], [-42]).grid[1].id, 7)
  const stripped = left([24, 21, 2], [24, 24, -44])
  assert.deepEqual([stripped.mana, stripped.regen, stripped.shield], [9, 0, 4])
})

test('Golden Pale Rider brings back its own ally and Banshee counts before revival', () => {
  assert.deepEqual(hp([-50, 12], [24, 8]), [30, 22])
  assert.deepEqual(hp([13, -32, 0, 12]), [30, 10])
  assert.deepEqual(hp([2, -1]), [30, 15])
  assert.deepEqual(hp([-28]), [30, 26])
  assert.deepEqual(hp([24, -28]), [30, 14])
})
