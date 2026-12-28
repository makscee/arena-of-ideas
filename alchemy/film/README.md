# Three runs to film

**Start with [Grove](02.json).** Passer loses the opening duel. In the last shop,
the player sells Henchman and puts a second Gardener in that slot. Omit just
that purchase and the same five-turn win becomes a loss. The winning team
ends with seven survivors.

These are selected highlights. The player shops against samples, then starts
the fight to reveal the opponent. The editor keeps completed fights with
readable action and a comeback. In each final fight the opening hero's fusion
activates all three abilities and lands the last kill with an ability.
Removing that fusion loses the fight.

| Film | Seed | Estimated time | Final turns | Largest player hit | Decisions that reverse a loss |
|---|---:|---:|---:|---:|---|
| [01 · Sacrifice](01.json) | 1247158 | 2m 19.1s | 7 | 112,166 | F2 Injector, F4 Commander |
| [02 · Grove](02.json) | 1245027 | 2m 33.5s | 5 | 2,388 | F2 Gaffer, F5 Wizard, F7 move Gaffer first, F8 Gardener, F9 Henchman, F10 Gardener |
| [03 · Fortress](03.json) | 1246082 | 2m 03.3s | 5 | 159,480 | F2 Gaffer, F6 Physician |

Each listed decision is checked by omitting only that buy or reorder with the
same opponent and fight seed. Hits count all repetitions in one damage packet.
All three peaks occur on floor 10.

## 01 · Four stacks after a defeat

Digger and Injector fight together on floor 2. Fuse them on 3, switch triggers
and raise Expose with a second Digger. Battle_Mage joins on 5 and absorbs the
pair on 6. On floor 9, move Ricochet after Expose. The enemy still wins with
seven survivors. Keep the whole team for the last fight. Reroll and stack
Virus, Surgeon, Injector and Rat. Plague rises from level 14 to 24.
On turn seven Ricochet hits for 2 × 56,083.

## 02 · Two different missile casters

Fuse Passer into Protector on 4, then fuse that pair into Detective on 5.
The frozen Passer adds a missile level for two gold. On 8, Wizard absorbs
Spore and Gardener joins the back row. Gardener fights once before joining
Gaffer on 9. On 10, move Expose after Magic Missile, stack two Detectives
and buy another Gardener. Watch Wizard land the 2,388 hit on turn five.
Passer's fusion gets the final kill.

## 03 · From a drawn duel to a cannon

Injector draws on floor 1. Put Gaffer first on 2 and freeze another Injector.
On 3, fuse the veterans, switch to Strike and stack the reserved copy.
Buy Pit on 5. On 6, fuse Pit into the pair, switch to Ally Death and put
Physician first. On 7, move Bone Cannon ahead of Plague and Split Shot.
By 9, Director has raised Split Shot from level 6 to 30. In the last shop,
replace Ritualist with Surgeon and send Guardian to the front. On turn five
the cannon hits for 443 × 360. Two allies survive.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1247158 1245027 1246082
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

To search again, replace the seed list and its flag with a seed count and
worker count. The tool writes all three files only when three strategies qualify.
