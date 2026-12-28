# The log of a fight

What `fight(…, Log::Full)` returns, and what the screens draw. Print one with `cargo run -p arena_alchemy --bin alchemy -- play --seed 10`.

Each battle has `units` (trigger, nodes, and `spots`: each node's grid position with the trigger at 0,0) and `events` in order. Every event has:
- `turn`, `round` (chains, then a slam, is one round), `budget` = triggers left out of 10
- `after`: every unit's state right after it: alive, rank (0 is the front), p power, hp, max, sh shield, expose, plague, bomb
- `queue`: unit ids still waiting to act, in order
- `cause`: index of the event that made it happen. Follow it back to explain anything.

Amount and count: `a` × `c`. The total is their product.

| type | meaning | extra fields |
|---|---|---|
| begin, turn, end | battle starts, turn starts, battle over | end: winner A, B or draw |
| strike | a front unit strikes. Its damage waits for the slam | unit, target, a |
| queue | a unit was woken and waits | unit, trigger, a, c, cause, `that`: whom its "that" sides mean, when there is one |
| trigger | a waiting unit acts, spending 1 budget | unit, trigger, a, c, cause |
| node | one ability fires | unit, node, parent (-1 is the trigger), ability, level, from {a,c}, a, c, targets, sacrifice?, fizzle? |
| done | that unit's chain finished | unit |
| spent | the budget ran out, waiting units lose their turn | dropped |
| slam | all waiting damage lands together | hits: unit, total, soak (taken by shield), lost (taken by HP), parts [{src, node, a, c}] |
| death | a unit dies | unit, killer?, cause |
| bomb | a bomb on a dead unit goes off. Its damage waits for the next slam | unit, n, targets |

`targets` on a node: `{unit, a, c, damage, exposed}` for damage (it waits for the slam, `exposed` means it was doubled), or `{unit, shield | heal | vitality | strength | plague | bomb | expose | summon: n}`, which happens at once. A branch gives the full number to each side. `parts.node` is a node index, or "strike", "bomb" or "plague". HP can go below 0 on a kill: show 0.

## Reading position

Use the slam’s `after` ranks, before the death events remove anyone. For
a sacrifice use the Bone Cannon node’s ranks. Deaths in one slam share the
same ranks. A dead listener does not queue.

- `dealt` counts allied neighbours’ hits on foes. `that` is the last foe hit by a neighbour.
- `ehurt` counts hits by anyone except the listener on the opposing front unit, if it survives the slam. `that` is that unit.
- Both queue at most once per slam. Add blocked and unblocked damage before applying the multiplier. Plague and fatigue wake neither.
- `adeath` counts a neighbour’s death unless the listener sacrificed it.
- `edeath` uses the last part of the killing hit. Its source must be the listener or a neighbour. Sacrifice, bomb, plague and fatigue have no killer.

## Balance experiments

`reaction` in the content selects a comparison. The shared budget resets every turn. `triggers_per_turn` counts actual activations. `spent` on a fight means at least one turn reached zero.

- `normal` lets each qualifying slam wake a unit. `first` lets each Damage Dealt unit react to the first qualifying slam each turn. `strikes` counts only allies' ordinary strikes.
- `half` halves a unit's trigger input on repeats that turn, rounding up. Queue shows the original input, trigger and node show the reduced input. Ability levels still add in full.
- `rising` charges a unit 1, 2, 3… points for successive activations that turn. `budget` is points remaining. Skip an unaffordable activation and continue down the queue.
- `split` reserves half the points for each side. `budget` is the sum left. Once a side is out, its queued units are skipped.
- `unit_triggers_per_turn` separately limits activations per unit. Zero leaves them unlimited.
