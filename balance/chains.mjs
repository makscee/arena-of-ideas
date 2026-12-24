#!/usr/bin/env node
// Ability Chains balance, opening analysis, and legal 10-floor Tower seeding runner
// (`makscee/games#153`, `#162`). Delegates directly to the Rust `arena_core` engine
// so combat, fusion, stacking, uniform shop draws, and Tower rules have zero drift.
//
// Usage:
//   node balance/chains.mjs baseline [--runs 240] [--openings 400]
//   node balance/chains.mjs tune [--runs 200] [--openings 320]
//   node balance/chains.mjs sweep [--runs 160] [--openings 240]
//   node balance/chains.mjs seed --runs 320 --out game/assets/data/chains_seed_tower_10.json
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const args = process.argv.slice(2)
const cmd = args.length > 0 ? args : ['baseline']

const res = spawnSync(
  'cargo',
  ['run', '--release', '--locked', '-p', 'arena_core', '--bin', 'chains_balance', '--', ...cmd],
  {
    cwd: root,
    stdio: 'inherit',
    env: {
      ...process.env,
      CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || path.join(root, 'target'),
    },
  },
)

if (res.error) {
  console.error(res.error.message)
  process.exit(1)
}
process.exit(res.status ?? 1)
