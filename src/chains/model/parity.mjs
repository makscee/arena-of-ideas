// Independent oracle for the opt-in Rust parity test. No generated fixtures
// or edits to the mission's frozen engine are needed.
import { cards, duel, empty, fuse, make, shop } from '../../../balance/pool/engine.mjs'
import { offers, plans, run } from '../../../balance/pool/trial.mjs'
import { createHash } from 'node:crypto'
import { writeSync } from 'node:fs'

const emit = row => writeSync(1, JSON.stringify(row) + '\n')
const board = b => b.map(c => c && [c.fx, c.d, c.v])
function battle(a, b) {
  const ticks = []
  const end = duel(a, b, 3, false, ticks)
  return [
    ticks.map(t => [t.chain, t.cells, t.damage]),
    end.map(s => [s.mana, s.charge, s.shield, s.blocked, s.score,
      s.b.map((c, i) => c && s.v[i])]),
  ]
}

const shops = createHash('sha256')
for (let seed = 50001; seed <= 70000; seed++) {
  for (let r = 1; r <= 8; r++) {
    const row = [seed, r, offers(seed, r, 'rescue')]
    shops.update(JSON.stringify(row) + '\n')
    emit(row)
  }
}
emit(shops.digest('hex'))

for (const receiver in cards) for (const donor in cards) {
  const a = empty()
  a[4] = fuse(make(receiver), make(donor, 3))
  a[5] = make('Spark')
  a[0] = make('Well')
  a[3] = make('Guardian', 2)
  a[11] = make('Flint', 0)
  a[7] = make('Dynamo', 3)
  a[6] = make('Bolt', 3)
  const b = structuredClone(a)
  const income = shop(b, 'start')
  shop(b, 'end')
  emit([board(a), income, board(b), battle(a, b)])
}

const ghosts = createHash('sha256')
for (let seed = 71001; seed <= 71100; seed++) {
  for (const plan in plans) {
    run(seed, plan, 'rescue').forEach((b, i) => {
      const row = [seed, plan, i + 1, board(b)]
      ghosts.update(JSON.stringify(row) + '\n')
      emit(row)
    })
  }
}
emit(ghosts.digest('hex'))

for (let seed = 81001; seed <= 81600; seed++) {
  const finals = []
  for (const plan in plans) {
    const boards = run(seed, plan, 'rescue')
    emit(boards.map(board))
    for (const other of finals) emit(battle(boards[7], other))
    finals.push(boards[7])
  }
}
