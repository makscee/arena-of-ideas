// The face sheet is the roster. Baseline uses equivalent short aliases for the old names.
import { readFileSync } from 'node:fs'
export const cards = Object.fromEntries(
  readFileSync(new URL('cards.md', import.meta.url), 'utf8')
    .split('\n')
    .filter((l) => /^\| [1-4] /.test(l))
    .map((l) => {
      const [, tier, color, name, v, text] = l.split('|').map((s) => s.trim())
      return [name, { name, tier: +tier, color, v: +v, text }]
    }),
)
export const added = new Set(
  'Scout Flint Finale Hollow Shunt Roots Storm Axis Tribute'.split(' '),
)
export const entries = [4, 3, 11]
export const dirs = [-4, 1, 4, -1]
export const step = (i, d) =>
  (d === 1 && i % 4 === 3) || (d === 3 && i % 4 === 0) ? -1 : i + dirs[d]
export const near = Array.from({ length: 12 }, (_, i) =>
  dirs.map((_, d) => step(i, d)).filter((j) => j >= 0 && j < 12),
)
export const make = (name, d = 1, old = false) => ({
  fx: [name],
  d,
  v:
    old && ['Oak', 'Spark', 'Bolt', 'Well', 'Weaver'].includes(name)
      ? 1
      : cards[name].v,
})
export function fuse(a, b) {
  if (a.fx.length + b.fx.length !== 2) throw Error('Only two plain cards')
  return { fx: [...a.fx, ...b.fx], v: Math.floor((a.v + b.v) / 2), d: a.d }
}
export const empty = () => Array(12).fill(null)
export const has = (c, n) => c?.fx.includes(n)
export function shop(b, phase, pos = 0, old = false) {
  let gold = 0
  if (phase === 'buy' && has(b[pos], 'Sculptor') && b[pos - 4]) {
    b[pos - 4].d = (b[pos - 4].d + 1) % 4
    if (!old) b[pos - 4].v++
  }
  if (phase === 'sell' && b[pos]) {
    for (const n of b[pos].fx) if (n === 'Teacher' && b[pos - 4]) b[pos - 4].v++
    b[pos] = null
    return 1
  }
  if (phase === 'start') {
    for (let i = 0; i < 8; i++)
      if (has(b[i], 'Orchard') && !b[i + 4]) b[i + 4] = make('Seed')
    for (let i = 0; i < 12; i++)
      for (const n of b[i]?.fx ?? []) {
        const above = b[i - 4]
        if (n === 'Investor') gold++
        if (n === 'Parasite' && above) {
          const take = Math.min(2, above.v)
          b[i].v += take
          above.v -= take
        }
        if (n === 'Alchemist' && above) {
          b[i].v += above.v
          b[i - 4] = null
          gold += 3
        }
      }
  }
  if (phase === 'end' || phase === 'after')
    for (let i = 0; i < 12; i++)
      for (const n of b[i]?.fx ?? []) {
        if (phase === 'end' && n === 'Blacksmith' && b[i + 4]) b[i + 4].v++
        if (phase === 'after' && n === 'Seed') b[i].v++
      }
  return gold
}
function side(b) {
  const v = b.map((c) => c?.v ?? 0)
  const aura = {}
  b.forEach((c, i) => {
    if (!c) return
    if (has(c, 'Squire') && b[i - 4]) v[i] = b[i - 4].v
    for (const n of c.fx) (aura[n] ??= []).push(i)
  })
  return {
    b,
    v,
    aura,
    score: 0,
    shield: 0,
    charge: 0,
    mana: 0,
    count: 0,
    blocked: 0,
  }
}
const sum = (s, n) => s.aura[n]?.reduce((t, i) => t + s.v[i], 0) ?? 0
function pop(s) {
  while (s.q.length) {
    const [i, d] = s.q.shift()
    if (s.b[i] && !(s.seen & (1 << i))) return [i, d]
  }
  return [-1, 0]
}
function visit(s, i, d) {
  const card = s.b[i],
    targets = []
  function add(j, dir) {
    if (s.b[j] && !(s.seen & (1 << j)) && !targets.some((t) => t[0] === j))
      targets.push([j, dir])
  }
  function ray(dir) {
    let j = step(i, dir)
    if (has(card, 'Bridge'))
      while (j >= 0 && j < 12 && !s.b[j]) j = step(j, dir)
    add(j, dir)
  }
  s.seen |= 1 << i
  ray(card.d)
  if (has(card, 'Fork') || (s.axis && !s.prior)) ray(d)
  if (has(card, 'Roots'))
    for (let k = 0; k < 4; k++) {
      const j = step(i, k)
      if (s.v[j] < s.v[i] * s.mult[i]) add(j, k)
    }
  // Breadth first. If two branches converge, the earlier pending visit wins.
  for (const t of targets) if (!s.q.some((p) => p[0] === t[0])) s.q.push(t)
  return [s.v[i] * s.mult[i], s.q[0]?.[0]]
}
function gain(s, x) {
  s.charge += x * s.heat
}
function guard(s, x) {
  s.shield += x
  if (s.aura.Pact) s.mana += x
}
function spend(s, x) {
  if (s.mana < x || !x) return false
  s.mana -= x
  gain(s, x * s.weave)
  return true
}
function burn(s, x) {
  if (s.charge < x) return false
  s.charge -= x
  if (s.aura.Echo) s.charge += Math.floor(x / 2)
  return true
}
function fire(s, i, v, next, old) {
  const hit = (x) => (s.damage += x)
  const space = () => near[i].filter((j) => !s.b[j]).length
  for (const n of s.b[i].fx)
    switch (n) {
      case 'Spark':
        hit(v)
        break
      case 'Dynamo':
        gain(s, v)
        break
      case 'Discharge':
        hit(s.charge)
        burn(s, s.charge)
        break
      case 'Guardian':
        guard(s, v)
        break
      case 'Wildfire':
        hit(v * (old ? s.prior : Math.ceil(s.prior / 2)))
        break
      case 'Well':
        s.mana += v
        break
      case 'Bolt': {
        const x = Math.ceil(s.mana / 2)
        if (spend(s, x)) hit(x + v)
        break
      }
      case 'Monument':
        guard(s, v * (near[i].length - space()))
        break
      case 'Ember':
        hit(v)
        s.v[i]++
        break
      case 'Vine':
        if (next != null) {
          s.v[next] += v
          if (!old) s.temp[next] += v
        }
        break
      case 'Banner':
        for (const j of near[i])
          if (s.b[j]) {
            s.v[j] += v
            if (!old) s.temp[j] += v
          }
        break
      case 'Oak':
        guard(s, v * space())
        break
      case 'Barrier':
        if (spend(s, 3)) guard(s, 2 * v)
        break
      case 'Nova':
        if (burn(s, v)) hit(2 * v)
        break
      case 'Scout':
        if (!s.prior) {
          hit(v)
          s.mana++
        }
        break
      case 'Flint':
        hit(1)
        gain(s, v)
        break
      case 'Overdrive':
        if (next != null && spend(s, 2)) s.mult[next] *= 2
        break
      case 'Reckless':
        hit(s.shield + (old ? 0 : v))
        s.shield = 0
        break
      case 'Thief':
        hit(v)
        s.steal += v
        break
      case 'Breaker':
        s.breaks += v
        hit(v)
        break
      case 'Equalizer':
        for (let j = i % 4; j < 12; j += 4)
          if (s.b[j]) {
            s.v[j] = v
            s.temp[j] = 0
          }
        break
      case 'Capacitor':
        gain(s, old ? s.charge : Math.min(v, s.charge))
        break
      case 'Finale':
        if (next == null) hit(2 * v)
        break
      case 'Hollow':
        hit(v * (1 + space()))
        break
      case 'Shunt': {
        const x = Math.min(v, s.charge)
        burn(s, x)
        guard(s, 2 * x)
        break
      }
      case 'Storm': {
        const x = s.mana
        if (spend(s, x)) hit(2 * x)
        break
      }
    }
  s.prior++
  s.count++
  s.v[i] += s.eclipse
  if (s.aura.Tribute) gain(s, 1)
}
export function duel(a, b = empty(), chains = 3, old = false, trace = null) {
  const ss = [side(a), side(b)]
  const abundance = sum(ss[0], 'Abundance') + sum(ss[1], 'Abundance')
  for (const s of ss) {
    s.axis = ss.some((t) => t.aura.Axis)
    s.heat = ss.some((t) => t.aura.Overheat) ? 2 : 1
    s.v = s.v.map((x) => x + abundance)
  }
  for (let k = 0; k < chains; k++) {
    const eclipse = sum(ss[0], 'Eclipse') + sum(ss[1], 'Eclipse')
    for (const s of ss) {
      s.weave = sum(s, 'Weaver')
      s.eclipse = eclipse
      s.q = [[entries[k], [1, 2, 0][k]]]
      s.seen = s.prior = s.damage = 0
      s.temp = Array(12).fill(0)
      s.mult = Array(12).fill(1)
    }
    for (;;) {
      const pair = ss.map((s) => pop(s))
      if (pair[0][0] < 0 && pair[1][0] < 0) break
      const acts = ss.map((s, p) => {
        const [i, d] = pair[p]
        s.steal = s.breaks = 0
        if (i < 0) return null
        const [v, next] = visit(s, i, d)
        return {
          i,
          next,
          curse: v * s.b[i].fx.filter((n) => n === 'Curse').length,
        }
      })
      // Lock the outgoing curses before applying either one.
      for (let p = 0; p < 2; p++) {
        const act = acts[p]
        if (!act) continue
        const { i, next } = act,
          s = ss[p]
        s.v[i] = Math.max(0, s.v[i] - (acts[1 - p]?.curse ?? 0))
        fire(s, i, s.v[i] * s.mult[i], next, old)
      }
      const net =
        Math.min(ss[0].steal, ss[1].mana) - Math.min(ss[1].steal, ss[0].mana)
      ss[0].mana += net
      ss[1].mana -= net
      for (let p = 0; p < 2; p++)
        ss[p].shield = Math.max(0, ss[p].shield - ss[1 - p].breaks)
      if (trace)
        trace.push({
          chain: k + 1,
          cells: pair.map((t) => t[0]),
          damage: ss.map((s) => s.damage),
        })
    }
    for (let p = 0; p < 2; p++) {
      const s = ss[p],
        o = ss[1 - p]
      for (let j = 0; j < 12; j++) s.v[j] = Math.max(0, s.v[j] - s.temp[j])
      const blocked = Math.min(s.damage, o.shield)
      s.score += s.damage - blocked
      o.shield -= blocked
      o.blocked += blocked
      if (o.aura['Sun Mirror']) gain(o, blocked)
    }
  }
  return ss
}
