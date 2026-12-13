// Inputs are #63 card numbers. Negative = Golden, 0 = open slot, 51 = Skeleton.
// Only battle-local objects move, die or acquire upgrades.
export const skeleton = 51
const auras = new Set([5, 11, 23, 33, 34, 35, 37, 40, 45, 47, 49])
// Positive 49/33/23 are purely passive. Their Golden faces have instant text.
const uncopyable = new Set([34, 35, 40, 47, 48, 49, 33, 23, -34, -35, -40, -47, -48])
const sides = [0, 1]
const down = (c) => c && !c.up && !c.seal
const active = (c) => c?.up
const has = (p, id) => p.grid.some((c) => c?.up && c.id === id)
const face = (c) => (c.gold ? -c.id : c.id)
const token = (n, up = false) => ({
  id: Math.abs(n),
  gold: n < 0,
  up,
  stamp: 0,
  ward: false,
  seal: false,
  swapped: false,
  spent: 0,
  reset: new Set(),
})

function player(board) {
  return {
    grid: Array.from({ length: 9 }, (_, i) => (board[i] ? token(board[i]) : null)),
    hp: 30,
    shield: 0,
    mana: 0,
    weak: 0,
    poison: 0,
    hold: false,
    regen: 0,
    damage: 0,
    grave: [],
    last: 0,
    extra: 0,
    tree: 0,
    reflect: [],
  }
}

function intent() {
  return {
    hits: [],
    heal: 0,
    shield: 0,
    mana: 0,
    weak: 0,
    poison: 0,
    hold: false,
    regen: 0,
    rust: 0,
    halve: 0,
    mutual: 0,
    cleanse: [],
    consume: [],
    riposte: 0,
    destroy: [],
    hostile: [],
    resurrect: 0,
    raise: 0,
    replace: [],
    repeat: 0,
    swaps: [],
    ward: [],
    gates: [],
    spiral: [],
    seals: 0,
    jest: 0,
    returned: [],
  }
}

function ward(c) {
  if (!c?.ward) return false
  c.ward = false
  return true
}

function restore(p, other, amount) {
  if (!amount || p.hp <= 0) return 0
  const spring = has(p, 37)
  if (spring && p.grid.some((c) => c?.up && c.id === 37 && c.gold)) amount *= 2
  if (has(p, 11) || has(other, 11)) {
    p.hp = Math.max(0, p.hp - amount)
    return 0
  }
  const gain = spring ? amount : Math.min(amount, Math.max(0, 30 - p.hp))
  p.hp += gain
  return has(p, 23) ? gain : 0
}

// Reflections are deferred so both original volleys land before any return damage.
function hit(from, to, n, pierce, kind) {
  if (!n || !to.hp) return 0
  const blocked = pierce ? 0 : Math.min(n, to.shield)
  if (n - blocked >= to.hp) {
    const angel = to.grid.find((c) => c?.up && c.id === 34 && c.spent < 1 + Number(c.gold))
    if (angel) {
      angel.spent++
      to.tree += restore(to, from, 5)
      return 0
    }
  }
  to.shield -= blocked
  const dealt = Math.min(n - blocked, to.hp)
  from.damage += dealt
  to.hp -= dealt
  if (blocked && kind === 'direct' && has(to, 49)) to.reflect.push(blocked)
  return blocked
}

function volley(p, q, hits) {
  const doubled = has(p, 35) || q.grid.some((c) => c?.up && c.id === 35 && !c.gold)
  for (const [amount, pierce, ram] of hits) {
    if (!amount) continue
    let extra = ram
    do {
      const n = Math.max(0, amount * (doubled ? 2 : 1) - p.weak)
      p.weak = 0
      if (!hit(p, q, n, pierce, 'direct')) break
    } while (extra-- > 0)
  }
}

function poison(p, q) {
  if (p.poison) {
    hit(q, p, p.poison, !has(p, 45), 'poison')
    if (!p.hold && !has(q, 33)) p.poison >>= 1
    p.hold = false
  }
}

function returnDamage(ps) {
  for (const i of sides) {
    const p = ps[i]
    for (const n of p.reflect) hit(p, ps[1 - i], n, false, 'reflection')
    p.reflect.length = 0
  }
}

function trees(ps) {
  // A Tree hit can itself trigger Angel healing. Every such cycle spends a charge.
  while (ps.some((p) => p.tree)) {
    const amounts = ps.map((p) => p.tree)
    for (const p of ps) p.tree = 0
    for (const i of sides) volley(ps[i], ps[1 - i], [[amounts[i]]])
    returnDamage(ps)
  }
}

function revive(p, card) {
  const slot = p.grid.indexOf(null)
  const index = p.grave.lastIndexOf(card)
  if (index < 0 || slot < 0 || card.id === skeleton) return false
  p.grave.splice(index, 1)
  card.up = card.seal = card.ward = false
  p.grid[slot] = card
  return true
}

// Commit both casts from the same before-state. Nested copies only spend their
// own side's resources. Board changes and incoming debuffs wait for both casts.
function cast(ctx, side, source, slot, printed = face(source), path = new Set()) {
  const { ps, plans, old, pact } = ctx
  const p = ps[side],
    q = ps[1 - side],
    a = plans[side]
  const gold = printed < 0,
    id = Math.abs(printed)
  const v = (base, upgraded) => (gold ? upgraded : base)
  const deal = (n, pierce = false, ram = 0) => a.hits.push([n, pierce, ram])
  const pay = (cost, pool = 'mana') => {
    if (p[pool] < cost) return false
    p[pool] -= cost
    return true
  }
  const below = p.grid[slot + 3]
  const others = p.grid.filter((c) => active(c) && c !== source)
  const sacrifice = (c) => {
    if (!c || a.destroy.includes(c)) return false
    a.destroy.push(c)
    return true
  }
  const echo = (c, pos, n) => {
    if (path.has(c)) {
      ctx.guards++
      return
    }
    const seen = new Set(path).add(c)
    for (let k = 0; k < v(1, 2); k++) cast(ctx, side, c, pos, n, seen)
  }
  switch (id) {
    case 1:
      if (pay(v(5, 3), 'shield')) deal(v(11, 15))
      break
    case 2:
      a.shield += v(7, 12)
      if (gold && below) a.ward.push(below)
      break
    case 3:
      a.shield += v(3, 7)
      break
    case 4:
      a.cleanse.push(v(3, Infinity))
      break
    case 5:
      a.shield += v(4, 9)
      break
    case 6:
      if (below) a.ward.push(below)
      a.shield += v(0, 6)
      break
    case 7:
      if (pay(3, 'hp')) deal(v(pact, 14))
      break
    case 8:
      deal(v(5, 9), old[side] > old[1 - side])
      break
    case 9:
      deal(old[1 - side] <= v(10, 14) ? v(10, 14) : v(4, 8))
      break
    case 10:
      deal(Math.max(0, Math.min(30 - old[side], v(10, 16))))
      break
    case 11:
      deal(v(5, 10))
      break
    case 12:
      deal(v(3, 6))
      break
    case 13:
      if (below && !below.up && sacrifice(below)) {
        deal(v(8, 13))
        a.heal += v(0, 4)
      }
      break
    case 14:
      deal(v(3, 6))
      a.resurrect += v(1, 2)
      break
    case 15:
      a.raise += 2
      a.repeat += Number(gold)
      break
    case 16: {
      const count = p.grid.filter((c) => c?.id === skeleton && sacrifice(c)).length
      deal(v(4, 6) * count)
      a.heal += v(0, 2) * count
      break
    }
    case 17:
      for (const c of others) if (sacrifice(c)) a.replace.push(p.grid.indexOf(c))
      a.repeat += Number(gold)
      break
    case 18:
      a.poison += v(3, 5)
      a.hold ||= gold
      break
    case 19:
      a.weak += v(4, 6)
      a.heal += 2 + v(0, q.poison)
      break
    case 20:
      a.consume.push(gold)
      break
    case 21:
      a.heal += v(2, 5)
      a.regen += v(3, 5)
      break
    case 22:
      deal(2 + v(1, 2) * others.length)
      break
    case 23:
      a.heal += v(0, 5)
      break
    case 24:
      a.mana += v(2, 3) * p.grid.filter((c) => !c).length
      break
    case 25: {
      const c = p.grid[slot - 3]
      if (c?.up && pay(2)) echo(c, slot - 3, face(c))
      break
    }
    case 26: {
      const target = q.grid[slot] ?? q.grid.find(Boolean)
      if (target && pay(v(3, 2))) a.swaps.push({ source, target, gold })
      break
    }
    case 27:
      if (pay(4)) p.extra += v(2, 3)
      break
    case 28:
      deal(v(3, 4))
      if (pay(2)) for (let k = 0; k < v(2, 3); k++) deal(v(3, 4))
      break
    case 29:
      a.mana += others.length + v(0, ctx.previousUp[1 - side])
      break
    case 30:
      if (pay(3)) a.seals += v(1, 2)
      break
    case 31:
      a.halve++
      if (!gold) a.mutual++
      break
    case 32:
      deal(v(3, 4) * p.grave.length)
      if (gold) a.resurrect++
      break
    case 33:
      a.poison += v(0, 3)
      break
    case 34:
    case 35:
      break // passive only
    case 36:
      if (pay(6)) a.spiral.push({ source, others, gold })
      break
    case 37:
      a.heal += 6
      break
    case 38:
      a.gates.push(v(3, 5))
      break
    case 39:
      deal(v(5, 7), false, v(1, Infinity))
      break
    case 40:
      break
    case 41:
      if (sacrifice(below)) {
        const c = q.grid.find(down)
        if (c) a.hostile.push(c)
        else deal(6)
        a.raise += v(0, 2)
      }
      break
    case 42:
      if (gold || pay(2)) a.jest++
      break
    case 43:
      deal(v(6, 9))
      a.riposte += v(6, 9)
      break
    case 44:
      a.poison += v(2, 4)
      a.rust += v(1, 3)
      break
    case 45:
      a.shield += v(4, 8)
      break
    case 46:
      if (pay(3, 'hp')) {
        deal(v(6, 9))
        const targets = q.grid.filter((c) => active(c) && auras.has(c.id)).sort((x, y) => y.stamp - x.stamp)
        a.hostile.push(...targets.slice(0, v(1, 9)))
      }
      break
    case 47:
      break
    case 48:
      if (q.last && !uncopyable.has(q.last) && pay(2)) echo(source, slot, q.last)
      break
    case 49:
      a.shield += v(0, 6)
      break
    case 50: {
      const own = p.grid.findLast((c) => c && !c.up)
      if (sacrifice(own) && gold) a.returned.push(own)
      const target = q.grid.findLast((c) => c && !c.up)
      if (target) a.hostile.push(target)
      break
    }
    case skeleton:
      deal(2)
      break
    default:
      throw Error('Unknown face ' + printed)
  }
}

function protect(p, a, enemy) {
  for (const n of a.gates) {
    for (const c of p.grid) if (c) c.seal = false
    a.ward.push(...p.grid.filter(down).slice(0, n))
  }
  for (const c of a.ward) c.ward = true
  for (const c of p.grid.filter(down).slice(0, enemy.seals)) if (!ward(c)) c.seal = true
  for (let k = 0; k < enemy.jest; k++) {
    const first = p.grid.findIndex(down),
      last = p.grid.findLastIndex(down)
    if (first < last && !ward(p.grid[first]) && !ward(p.grid[last]))
      [p.grid[first], p.grid[last]] = [p.grid[last], p.grid[first]]
  }
  for (const c of enemy.hostile) if (!ward(c)) a.destroy.push(c)
}

function exchange(ctx) {
  const { ps, plans } = ctx
  const moves = plans.map((a, i) =>
    a.swaps.find(({ source, target, gold }) => {
      if (!ps[i].grid.includes(source) || !ps[1 - i].grid.includes(target)) return false
      if (source.swapped || target.swapped) {
        ctx.guards++
        return false
      }
      return gold || !ward(target)
    }),
  )
  const [x, y] = moves
  const mutual = x && y && x.source === y.target && y.source === x.target
  if (x && y && !mutual && (x.source === y.target || y.source === x.target)) {
    ctx.guards++
    return
  }
  for (const i of sides) {
    if (!moves[i]) continue
    const { source, target } = moves[i]
    const g = ps[i].grid,
      h = ps[1 - i].grid
    g[g.indexOf(source)] = target
    h[h.indexOf(target)] = source
    source.swapped = target.swapped = true
    target.up = !!mutual
    source.up = true
    if (mutual) break
  }
}

function boardEffects(ctx, actors) {
  const { ps, plans } = ctx
  const dying = [[], []],
    echoes = [[], []]
  for (const i of sides) protect(ps[i], plans[i], plans[1 - i])
  for (const i of sides) {
    const p = ps[i],
      a = plans[i]
    const choir = p.grid.filter((c) => c?.up && c.id === 40)
    p.grid.forEach((c, slot) => {
      if (!c || !a.destroy.includes(c)) return
      p.grid[slot] = null
      dying[i].push(c)
      if (c.id === 12) a.hits.push([c.gold ? 9 : 5])
      for (const singer of choir) {
        if (singer === c) continue
        echoes[i].push({ c, slot })
        if (singer.gold) echoes[i].push({ c, slot })
      }
    })
    for (const { source, others, gold } of a.spiral) {
      for (const c of others) {
        if (source.reset.has(c)) {
          ctx.guards++
          continue
        }
        source.reset.add(c)
        if (gold && c.id !== skeleton) c.gold = true
        c.up = false
      }
    }
  }
  exchange(ctx)
  for (const i of sides) {
    const a = plans[i],
      p = ps[i]
    for (const { c } of actors[i]) if (ward(c)) a.shield += 2
    const slots = a.replace.slice()
    for (let j = 0; j < 9 && a.raise; j++) {
      if (!p.grid[j] && !slots.includes(j)) {
        slots.push(j)
        a.raise--
      }
    }
    for (const slot of slots) {
      p.grid[slot] = token(skeleton, true)
      p.last = skeleton
      a.hits.push([2])
      ctx.flips++
    }
    for (let k = 0; k < a.repeat; k++) for (const c of p.grid) if (c?.id === skeleton) a.hits.push([2])
    for (let k = 0; k < a.resurrect; k++) {
      const c = p.grave.findLast((c) => c.id !== skeleton)
      if (!c || !revive(p, c)) break
    }
    // Newly summoned Skeletons flip immediately without an extra Poison tick.
    briars(ps[1 - i], plans[1 - i], slots.length)
  }
  return { dying, echoes }
}

function briars(p, a, count, exclude) {
  for (const c of p.grid)
    if (c?.up && c.id === 47 && c !== exclude) {
      a.poison += count
      if (c.gold) a.heal += count
    }
}

function resolve(ctx, actors, sweep) {
  if (++ctx.steps > 60) {
    ctx.capped = true
    return
  }
  const { ps } = ctx
  const plans = (ctx.plans = [intent(), intent()])
  ctx.old = ps.map((p) => p.hp)
  ctx.previousUp = ps.map((p) => p.grid.filter(active).length)
  const printed = actors.map((list) => list.map(({ c }) => face(c)))
  if (sweep)
    for (const i of sides) {
      const c = actors[i][0]?.c
      if (c) {
        c.up = true
        c.stamp = ctx.steps
        ctx.flips++
        briars(ps[1 - i], plans[1 - i], 1, actors[1 - i][0]?.c)
      }
    }
  for (const i of sides) actors[i].forEach(({ c, slot }, k) => cast(ctx, i, c, slot, printed[i][k]))
  if (sweep) for (const i of sides) if (printed[i].length) ps[i].last = printed[i][0]
  const { dying, echoes } = boardEffects(ctx, sweep ? actors : [[], []])
  for (const i of sides) {
    const p = ps[i],
      a = plans[i],
      enemy = plans[1 - i]
    for (let k = 0; k < a.mutual + enemy.halve; k++) p.hp = Math.ceil(p.hp / 2)
    for (const n of a.cleanse) {
      const removed = Math.min(n, p.poison),
        weak = Math.min(n - removed, p.weak)
      p.poison -= removed
      p.weak -= weak
      a.hits.push([(n === 3 ? 4 : 8) + removed + weak])
    }
    for (const pierce of enemy.consume) {
      enemy.hits.push([2 * p.poison, pierce])
      p.poison = 0
    }
    if (!p.poison) p.hold = false
    p.shield = Math.max(0, p.shield + a.shield - enemy.rust)
    p.mana = Math.max(0, p.mana + a.mana - enemy.rust)
    p.regen = Math.max(0, p.regen - enemy.rust)
    p.weak += enemy.weak
  }
  const incoming = plans.map((a) => a.hits.some(([n]) => n > 0))
  for (const i of sides) {
    const a = plans[i]
    if (a.riposte && incoming[1 - i]) a.hits.push([a.riposte])
    volley(ps[i], ps[1 - i], a.hits)
  }
  returnDamage(ps)
  for (const i of sides) {
    const p = ps[i],
      q = ps[1 - i],
      a = plans[i]
    p.tree += restore(p, q, a.heal)
    if (sweep && actors[i].length && p.regen && (p.hp < 30 || has(p, 37))) {
      p.regen--
      p.tree += restore(p, q, 2)
    }
    p.regen += a.regen
  }
  trees(ps)
  if (sweep) for (const i of sides) poison(ps[i], ps[1 - i])
  trees(ps)
  for (const i of sides) {
    ps[i].poison += plans[1 - i].poison
    ps[i].hold ||= plans[1 - i].hold
  }
  // Withhold the entire death batch until its Choir effects finish. A dying
  // Necromancer can retrieve older allies, never itself or another in this batch.
  if (echoes.some((list) => list.length)) resolve(ctx, echoes, false)
  for (const i of sides) {
    ps[i].grave.push(...dying[i])
    for (const c of plans[i].returned) revive(ps[i], c)
  }
}

export function fight(left, right, pact = 9, trace = false) {
  const ps = [player(left), player(right)]
  const ctx = { ps, pact, steps: 0, flips: 0, guards: 0, capped: false }
  const log = trace ? [] : undefined
  while (ps.every((p) => p.hp > 0) && !ctx.capped) {
    const slots = ps.map((p) => p.grid.findIndex(down))
    if (slots.every((n) => n < 0)) {
      for (const i of sides) poison(ps[i], ps[1 - i])
      trees(ps)
      break
    }
    const cancel = Math.min(ps[0].extra, ps[1].extra)
    for (const p of ps) p.extra -= cancel
    for (const i of sides)
      if (ps[i].extra && slots[i] >= 0) {
        ps[i].extra--
        slots[1 - i] = -1
        break
      }
    const actors = slots.map((slot, i) => (slot < 0 ? [] : [{ c: ps[i].grid[slot], slot }]))
    const pair = trace && actors.map((list) => (list.length ? face(list[0].c) : 0))
    resolve(ctx, actors, true)
    if (trace)
      log.push({
        pair,
        hp: ps.map((p) => p.hp),
        shield: ps.map((p) => p.shield),
        poison: ps.map((p) => p.poison),
        mana: ps.map((p) => p.mana),
      })
  }
  const [l, r] = ps
  const score = (p) => p.hp + (has(p, 5) ? p.shield : 0)
  const result = !l.hp || !r.hp ? l.hp - r.hp : score(l) - score(r) || l.damage - r.damage
  return {
    outcome: Math.sign(result),
    ps,
    steps: ctx.steps,
    flips: ctx.flips,
    guards: ctx.guards,
    capped: ctx.capped,
    log,
  }
}
