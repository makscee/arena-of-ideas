# arena_alchemy

```sh
cargo run -p arena_alchemy --bin alchemy -- play --seed 10
# buy 0, buy 1, fight, fuse 1 0, swap, seal (one command per line)
cargo run -p arena_alchemy --release --bin alchemy -- bench
cargo test -p arena_alchemy
```

All modules are re-exported. Teams are front-first `Vec<Unit>`. Places, offers
and node indices start at zero, floors at one. Use `--file PATH` for a script.
`actions` lists numbered choices. JSON actions work too.

- `Content::default()` embeds content.json. Use `Content::load(json)?` for overrides.
- `make(&c, id, c.hero("Fighter").unwrap())` creates a Unit. Unique u32 ids become
  permanent node keys. Use `u.view(&c)`, `u.without(&c, key)?.open(&c)` and
  `u.move_ability(&c, key, Place::Arrow { from: None, dir: Side::Up })?`
  (None means trigger), or `Place::Before(key)`. Team hints come from `links(&c, &team)`.
- `can_fuse(&c, &base, &drop)`, `fuse(&c, &base, &drop, base.trigger)?`, `stack(&c, &base, &drop)?`.
- `fight(&c, &team, &foes, seed, Log::Full)` returns a Fight. `Log::Result` skips
  snapshots, units and strings. Stats follow A, then B, then summons in creation order.
  Direct damage includes blocked hits and overkill. Bomb and Plague have no source.
  Biggest hit counts one entire damage packet, excluding fatigue.
- `Tower::placeholder(&c)` generates the configured floor count. `Tower::load(&c, json)?`
  accepts recorded teams. `Run::new(&c, &tower, seed)`, `run.legal_actions(&c)`,
  `run.act(&c, &tower, action)?` (returns an optional fight), or
  `run.act_with_log(&c, &tower, action, Log::Result)?`. Replay against the same
  content and starting tower. After winning, call `tower.promote(&c, &run, strategy)?`
  and serialize the updated tower for the next run.

## Readings

- The reviewed hero table has **37** rows (10/10/10/7), including Gardener.
  The handoff counted 36. All table rows are in the data.
- Both fusion inputs need a battle. The new combination starts at zero battles.
  A stack retains eligibility. During fusion only its own moves, swap, seal and
  cancel are available. Freeze holds through rerolls and thaws on the next floor.
  An empty team forfeits, so running out of gold never strands the player.
  The run ends after the final floor even on a loss with lives left.
- The seed's low bit chooses first side for ties. Swap teams and flip that bit
  to mirror a fight. Only Battle Start itself acts before strikes. Its damage
  waits for the first slam and its queued reactions precede Strike reactions.
  For example, a 1-power unit with Battle Start → Strength 3 strikes for 3.
- Read `c.triggers[&t].r#where` and `.mult`. `Where::Near` checks the source
  of an effect or the victim of Ally Death. `Front` checks the enemy victim.
  `Kill` checks whether the final hit came from the listener or its neighbour.
  `Any` adds no position check. Use front-first row order for `links` too.
- Taken adds the hits on a survivor. Dealt adds neighbours' hits on foes.
  Enemy Hurt adds everyone else's hits on the front foe, even if it dies.
  All three include blocked damage. Each queues once per qualifying slam
  and scales the sum once, rounding up. The last qualifying hit sets the
  reference. A missing reference
  falls back to a random target as in the lab. Split's missing second target
  fizzles. Heal's left output picks the other ally missing most HP, front first
  on ties, or self when alone. Strength halves each repetition before summing.
- New bodies wake summon reactions. Excess summons grow the newest living
  summon, including revived units, waking HP and power reactions instead.
  A full row without a summon has no growth target. Reanimate spends the last
  eligible body and raises max HP if needed. A Skeleton has a separate
  `summon` event caused by the death, so the snapshot shows when it joins.
  Plague precedes fatigue, which rounds up and caps at 100%.

## Differential test

`node tests/generate.cjs` from this directory regenerates 2,048 seeded Node
fixtures. Each line stores a matchup, event count and two checksums of the
entire key-sorted JSON event array, including every snapshot. Rust runs the
lab settings against this file offline. To inspect a mismatch, set
`ALCHEMY_DIFF` to an output path during the test and compare with
`node tests/generate.cjs SEED`.
