# Tier review · seed 177

This is a candidate for the isolated playtest. Nothing in this lab opts a shop into the pool.
Use the [walk prerequisites](README.md) with Node and Playwright installed.

```sh
./scripts/arena-review roster --tier 2 --case same-effect
```

The same offline page works on desktop and phone. Reset or reload starts again.
The tier selects the initial sheet and comparison pool. Matchup allows later units at every tier.

1. Step twice. Rose takes the wound and Passer stays quiet behind her. Switch to Ally Hurt, fuse Digger and step three times. Wizard marks Physician with Expose 3 and Missile hits for 2. At the front, Passer answers a personal wound and Wizard needs another ally to be hurt. Try printed bodies.
2. Run Heal and Recovery, Shield and Shatter, Treant and Bone Cannon, Treant repeat and Shield after a kill. Check the first useful turn and the surviving targets. The Treant repeat spends a triple on Caster, keeping Ally Death and putting Missile 4 on Treant’s wound output.
3. Try a unit from each tier. Results compares the cumulative pool on each unlock floor. Select a damage peak to open the actual lineup. Scroll tables sideways for repeat, damage and survival.

## Compact sheet

| Tier | Floor | Candidates | Why here |
|---|---|---|---|
| 1 | 1 | Passer, Spore, Deceptor, Digger, Victim, Rose, Trickster, Bat, Cursed, Physician | Ten exact-copy paths. Trades, disruption, sustain and delayed damage before Shield. |
| 2 | 3 | Caster, Guardian, Planter, Ritualist, Syren, Redirector, Injector, Morbid | First Shield needs a kill. Add repeat blockers, infection and sacrifice once openings exist. |
| 3 | 5 | Protector, Nurse, Sexton, Henchman, Pit, Vixen, Hypnotist, Gnat | Repeating rescue and protection create targets for specialists. More counters to tokens. |
| 4 | 7 | Wizard, Detective, Virus, Balista, Gardener, Mesmerist | Reserve offense on allied wounds and high-payoff responses to Shield, Heal and summons. |

Use the tier sheet for the exact body, role, direction, 2024 identity, adaptation, conflicts, counter and pairing. Every entry is provisional. The printed name is the original portrait key. House changes group two abilities at most. Keep common triggers shared and test the four new triggers without enforcing exclusivity. No inherited field bonuses.

## Reading the evidence

```sh
cargo run --locked -p arena_core --example roster > roster-report.json
cargo test --locked -p arena_core --lib constellation::roster -- --nocapture
page=$(./scripts/arena-review roster --tier 2 --case same-effect --no-open)
node game/tests/roster.cjs "$page" /tmp/roster-shots
./scripts/arena-review walk
```

The report runs 128 distinct seeds, 177–304, at each floor. In 3v3 the focus alternates between first and last. The other five slots come from a shuffled unlocked pool. The paired trials keep all five fixed, excluding the focus and its donors from its allies. Each single-hero trial skips its own duplicate. These are formation probes, separate from the costed shop paths.

- Same effect compares Missile 1 aimed at the attacker. The legal combo keeps the shooter and uses a triple Digger for Expose 3 ↑ Missile 1. Matched 2/4 isolates trigger value. Printed bodies test the price of safe repeats.
- The controlled Treant comparison uses the same 2/4 with Treant 1 on self, including fallen self for Death. These synthetic probes are never offers. A witness key A>B records one seed where A activated and B never did. Missing directions are review findings, not proof of dominance. Combat limits yield neither witnesses nor results.
- Each cast is one root event. Misses include a dead target or a legal action with no effect event. First payoff uses the first non-grant effect or status use. Source and application determine ownership, even if a different actor hits. Damage includes overkill and excludes normal strikes. A later Thorns hit counts for its donor. Only Heal enables Recovery.
- Shopping uses the run's economy and uniform draw stream. Left skips Shield, right allows all. Left starts at seed 177 and right at 305, advancing both together through seven floors. Buy exact copies first, then new heroes. Take the first complete two-parent fusion, trying both roots. No further fusions, rerolls, freezes, sales or manual rearrangements. Carry gold. Advancing regardless of losses samples access without survivor bias. Keeping a T1 donor measures availability, not optimal strategy.
- Watch repeat summons and Bomb. At seed 286, Injector and Syren ahead of Bat ×3 fused with Planter (Ally Death ↑ Treant 1 and → Feast 4) against Balista, Henchman and Digger can hit the simulation limit. The legal_loop_probe test exercises this separately. The lab never awards a win for a limit.
