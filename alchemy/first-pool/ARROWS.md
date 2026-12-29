# First pool · v2 targeting

[Rules template](rules.json) · [Maks’s decisions](../GAME.md#following-a-target-through-a-chain-m-2026-12-29) · [Trial assumptions](DECISIONS.md)

**M** marks the target set Maks approved. **A** marks trial choices. All compass assignments are A. A dash means no attachment. A printed arrow that points back into an occupied spot is unavailable there. The table shows every printed arrow, including ones hidden in a particular arrangement.

For each row read the event or action independently. **I** am the listener. My team also has **Spore**, the **Treant**, **Rose** and **Fighter**. The enemy front is **Rat**, backed by **Pit** and **Gnat**. The example random draws are Rose and Gnat. For the ability rows assume Spore caused my activation by shielding the Treant. Previous actions on the branch have already selected the target shown in that row. Source still means Spore.

| Trigger or ability | Event or action | Up | Right | Left |
|---|---|---|---|---|
| M Battle Start | Fight opens | Self → I | Random Enemy → Gnat | Random Ally → Rose |
| A Strike | I strike Rat | Self → I | Same → Rat | — |
| A Adjacent Ally Deals Damage | Neighbour Fighter hits Pit | Same → Pit | — | Source → Fighter |
| A Damage Taken | I survive Pit’s hit | Self → I | Source → Pit | — |
| M Ally Summoned | Spore summons Treant | Same → Treant | Source → Spore | — |
| M Enemy Summoned | Pit summons a Skeleton | Same → Skeleton | Source → Pit | — |
| M Adjacent Ally Death | Pit kills my neighbour | Self → I | Source → Pit | Random Ally → Rose |
| M Enemy Death | Fighter kills Pit | Self → I | Source → Fighter | — |
| M Adjacent Ally Gains Shield | Spore shields neighbouring Treant | Self → I | Source → Spore | Same → Treant |
| M Enemy Gains Shield | Pit shields Rat | Same → Rat | Source → Pit | — |
| M Ally Gains HP | Spore heals Rose | Same → Rose | Source → Spore | — |
| M Adjacent Ally Gains Power | Spore strengthens neighbouring Treant | Self → I | Source → Spore | Same → Treant |
| A Magic Missile | Hit Pit | Same → Pit | Random Enemy → Gnat | — |
| M Split Shot | Hit Pit first, then Rat | Same → Pit | — | — |
| A Ricochet | Hit Pit first, then bounce | Same → Pit | Random Enemy → Gnat | Self → I |
| A Expose | Mark Pit | Same → Pit | Random Enemy → Gnat | — |
| A Rob | Steal Pit’s bonuses | Same → Pit | — | Self → I |
| A Shield | Shield Fighter | Same → Fighter | Front → Rat | Random Ally → Rose |
| A Break | Take the Treant’s Shield | Same → Treant | Front → Rat | Self → I |
| A Strength | Strengthen Fighter | Same → Fighter | Front → Rat | Random Ally → Rose |
| M Vitality | Heal Fighter, then add HP | Same → Fighter | — | Random Ally → Rose |
| A Cleanse | Remove debuffs from Fighter | Same → Fighter | Source → Spore | Random Ally → Rose |
| A Grow | Add HP and power to Fighter | Same → Fighter | Front → Rat | Random Ally → Rose |
| A Siphon | Drain Pit’s extra HP | Same → Pit | Front → Rat | Self → I |
| A Summon Treant | Summon a second Treant in front | Same → new Treant | Front → Rat | Self → I |
| A Thorns | Protect the Treant | Same → Treant | Source → Spore | Random Ally → Rose |
| A Bone Cannon | Sacrifice Rose and shoot Pit | Same → Pit | Random Enemy → Gnat | Self → I |
| A Bomb | Mark the Treant | Same → Treant | Source → Spore | — |
| A Plague | Infect Pit | Same → Pit | Random Enemy → Gnat | Self → I |
| A Reanimate | Bring Fighter back at the rear | Same → revived Fighter | Front → Rat | Self → I |

## Worked arrangements

- **An actual fork.** Now view the fight from the other side. Spore gives a new Treant 9 Shield. My Paladin hears Enemy Gains Shield for 9. Put level 1 Bomb on the trigger’s Up. It marks the Treant for 10. Level 2 Break on Bomb’s Up takes the 9 Shield and passes 21. Level 3 Magic Missile on Bomb’s Right hits Spore for 13. All three cells are distinct. If Spore has fallen, the Missile branch stops. Break still fires. On the allied side, Adjacent Ally Gains Shield would offer Same on Left, blocking a Bomb’s Right because it points into the trigger.
- **Two hits.** If Rat hits me for 7 and Pit for 2 in one batch, Damage Taken hears 9 with Pit as Source, including any blocked part. For Adjacent Ally Deals Damage assume my neighbours Fighter and Rose hit Rat for 7 and Pit for 2 respectively. I hear 9, with Rose as Source and Pit as Same. A dead Pit leaves that branch unavailable. Maks confirmed this grouping and both endpoints on 29 December.
- **Converted values.** Starting at 20 Shield, the Treant gains 10. Level 2 Break on Left takes 30 and passes 42 to each attached child. After Siphon has 8 including its level, taking 12 from Pit gives 20 to both Up and Left when Siphon sits above the trigger. A level 1 Missile on Up hits Pit for 21. A level 2 Vitality on Left gives me 22 HP.
- **Summons and shots.** Treant and Reanimate summon on my side regardless of the incoming side. Their Up follows the new ally. Bone Cannon uses the incoming target for the shot, independently of its youngest other ally. At 15 it sacrifices Rose at 20/50 and hits Pit once for 35. A level 4 Missile on Up hits Pit once for 39. With no sacrifice the branch stops (M). Grow 5 gives 3 HP and 2 power. Ricochet 9 deals 5, 3, 2, 1 to four distinct targets if available. Split Shot 9 hits two for 5 each. Grow and Ricochet rounding are M. Split Shot rounding remains A. Each passes the unsplit value once to each attached child.

## Offers, builds and files

**A · Starter check.** Use ordinary friendly gifts and hostile hits to classify initial arrows. Same is hostile on Strike, Dealt, Enemy Summoned and Enemy Gains Shield. Source is hostile on Taken, Adjacent Ally Death, Enemy Summoned and Enemy Gains Shield. Other event endpoints normally point to allies. Source can change sides in real combat. Battle Start has no Source. Strike’s Source is the striker. Only Paladins start with a Shield trigger. Break may consume either side’s Shield. Treant and Reanimate use their own summon target. Avoid starting Reanimate on Battle Start when there is normally no fallen ally. A starting offer must suit its target. Rewiring can intentionally help or harm either side. A fused unit can keep a Shield trigger when it retains the Paladin ability.

**Old conflicts.** Under Enemy Death, Rat’s Plague and Director’s Split Shot would be aimed at allies. Under Enemy Gains Shield, Protector’s Shield would help the opposing side. Nurse’s and Detective’s Enemy Hurt trigger is absent. None of those old combinations pass the v2 starter check.

**Files.** Fill only the heroes array in the template. The empty template is not itself playable. Load generated rosters with `Content::load_trial`. The client can use `unit.repeated_by_in(content, index)`. V2 returns no repeat. Write a tower with `tower.trial_json(content)` and read it with `Tower::load`. Its `rules_version` and `fingerprint` must match. The v2 fingerprint is FNV-1a 64 in 16 lowercase hex digits over compact UTF-8 JSON with recursively sorted keys and original array order, including all rules and offers. It identifies a roster for replay and does not authenticate a file.
