import { duel } from './engine.mjs'
import { run } from './trial.mjs'
const [arm = 'rescue', seed = '81001', p = 'Furnace', q = 'Trail'] =
  process.argv.slice(2)
const boards = [p, q].map((plan) => run(+seed, plan, arm)[7])
const trace = []
const sides = duel(...boards, 3, arm === 'old', trace)
const cell = (i) => (i < 0 ? '—' : 'ABCD'[i % 4] + (1 + Math.floor(i / 4)))
for (let j = 0; j < 2; j++) {
  console.log([p, q][j], sides[j].score)
  boards[j].forEach((c, i) => {
    if (c) console.log(cell(i), c.fx.join(' + '), c.v, '↑→↓←'[c.d])
  })
}
console.log('Chain | cells | running damage before Shield')
for (const t of trace)
  console.log(t.chain, t.cells.map(cell).join(' / '), t.damage.join(' / '))
