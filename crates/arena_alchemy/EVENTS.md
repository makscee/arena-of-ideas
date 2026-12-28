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
