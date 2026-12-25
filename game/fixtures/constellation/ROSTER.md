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
| 2 | 3 | Caster, Guardian, Planter, Ritualist, Syren, Injector, Morbid, Gnat | First Shield needs a kill. Add repeat blockers, infection and sacrifice once openings exist. |
| 3 | 5 | Protector, Nurse, Henchman, Pit, Vixen, Hypnotist, Balista, Gardener | Repeated healing and protection unlock with their counters. Punish summons. |
| 4 | 7 | Redirector, Sexton, Wizard, Detective, Virus, Mesmerist | Reserve offense, repeated rescue, displacement and high-payoff infections and betrayals. |

Use the tier sheet for the exact body, role, direction, 2024 identity, adaptation, conflicts, counter and pairing. Every entry is provisional. The printed name is the original portrait key. House changes group two abilities at most. Keep common triggers shared and test the four new triggers without enforcing exclusivity. No inherited field bonuses.

## Changes to try

- In Tier sheet, choose Try on any portrait name. Each opens a seeded fight with an actual payoff. Contrast its chance of paying off in Results. Backline Hypnotist needs a living summoner to try again, so a good showcase is rare in the random sample. Balista and Gardener now appear alongside their enablers. Gnat appears with spell damage.
- Test both positions. Syren and Vixen deal less strike damage so their marks can matter. Cursed is easier to kill without trading away the target. Several specialists lost an HP or power. Virus now answers personal injuries, closer to its original role. Compare Pit, Spore, Virus against Planter, Wizard, Virus on seed 234.
- Sexton and Redirector now wait until floor 7. A fragile rescuer can still return multiple allies. Redirector has more HP to survive swapping to the front. Putting Treant on Displaced, Ally Death or Ally Hurt can still feed repeated summons. These are balance risks. Ally Hurt can answer lethal hits even if a healing branch has no living target.
- Check every Identity decision in Tier sheet. In particular, Spore and Planter no longer grow thorny trees by default. Nurse and Physician use Heal in place of Vitality. Feast marks for later theft. Redirector moves a body instead of erasing an effect.

## Reading the evidence

```sh
cargo run --locked -p arena_core --example roster > roster-report.json
cargo test --locked -p arena_core --lib constellation::roster
cargo test --locked -p arena_core --example roster
page=$(./scripts/arena-review roster --tier 2 --case same-effect --no-open)
node game/tests/roster.cjs "$page" /tmp/roster-shots
./scripts/arena-review walk
```

At each unlock floor, every 3v3 row gets the same 128 seeds (177–304) twice, once in front and once in back. Five other slots come from the unlocked pool. A hero skips its own duplicate on the same side. Paired probes keep the same partners and opponents across triggers and bodies. They can borrow a later hero for comparison.

- Same effect compares Missile 1 aimed at the attacker. The legal combo keeps the shooter and uses a triple Digger for Expose 3 ↑ Missile 1. Matched 2/4 isolates trigger value. Printed bodies test the price of safe repeats.
- Controls use the same 2/4 with Treant 1 on self, including fallen self for Death. These synthetic probes never enter a shop. A witness key A>B records one seed where A activated and B never did. Missing directions are review findings. Combat limits yield neither witnesses nor results.
- The 512 additional 5v5 setups ask which trigger can fire first. Each contrast records a seed and beat. Six focused exchanges test individual waves after an earlier hit. Sacrifice, arrival on either team, healing and a full block can trigger responses without another wound. These cases distinguish events. They do not prove equal strength.
- Each cast is one root event. Misses include dead targets and spent Revive attempts. First payoff counts an effect or a used status. Spending Curse on a dead caster without a hit does not count. Damage includes overkill and excludes normal strikes. A later Thorns hit counts for its donor. Only Heal enables Recovery.
- Shopping uses actual runs on the same seeds, with and without Shield offers skipped. Buy the cheapest affordable copy first, then new heroes. Take the first complete two-parent fusion, trying both roots. No further fusions, rerolls, freezes, sales or manual rearrangements. Carry gold. Draws cost a life. Only survivors reach later floors. At each opportunity replay against the same opponent and seed with the first Tier 1 body replaced by the first higher-tier reserve. Compare wins exclusive to each choice. This tests that swap, not an optimal policy.
- Fusion checks every unordered pair as a triple and a single. Two identical abilities are illegal. Among the others, some require switching roots. For example, Bone Cannon above After Strike cannot point down to Revive through the occupied root.
