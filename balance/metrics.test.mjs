import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
const run = (...args) =>
  JSON.parse(execFileSync(process.execPath, [fileURLToPath(new URL('./run.mjs', import.meta.url)), ...args]))

test('paired CLI and independent reruns agree, all denominators reconcile', () => {
  const { stats, comparison } = run('all', '12')
  const paired = run('pact8', '12')
  assert.deepEqual(stats.pact8, paired.stats.pact8)
  assert.deepEqual(comparison.pact8, paired.comparison.pact8)
  for (const [id, m] of Object.entries(stats)) {
    const sum = (values) => values.reduce((a, b) => a + b, 0)
    assert.equal(m.runs, 84)
    assert.equal(m.fights, sum(m.entering.slice(0, 9)) + m.attempts)
    assert.equal(m.rolls, m.fights + m.rerolls)
    assert.equal(m.entering[9], m.runs - m.attemptsPerRun[0])
    assert.equal(sum(m.firstGolden), m.runs)
    assert.equal(sum(m.distinctPerRoll), m.rolls)
    assert.equal(m.capped, 0)
    assert.deepEqual(m.surviving, [...m.entering.slice(1), m.clears])
    if (id !== 'baseline')
      assert.equal(comparison[id].clearGains - comparison[id].clearLosses, m.clears - stats.baseline.clears)
  }
  assert.equal(stats.noTax.income, 0)
})

test('named replay exposes the two actual opening results and fixed matchup', () => {
  const { baseline, pact8 } = run('pact8', '6', 'Flex', '--json')
  const a = baseline.visits[0],
    b = pact8.visits[0]
  assert.deepEqual(a.board, b.board)
  assert.deepEqual(a.ghost, b.ghost)
  assert.deepEqual([a.result, b.result], [1, -1])
})
