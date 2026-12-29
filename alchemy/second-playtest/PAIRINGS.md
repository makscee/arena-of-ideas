# Does each hero work straight from the shop?

30 December 2026 · [Bat update at 80171ccd6](https://github.com/makscee/arena-of-ideas/blob/80171ccd6001a9b7ac8a82f9f234eeac252cb0ec/alchemy/second-playtest/frozen/second-90.json) · `e15f325906632cd3` · [All 90 results and the old Bat](pairings.csv) · [48 other legal starting arrows](arrows.csv)

**Only Bat changed.** The previous Bat heard Enemy Summoned and targeted the arrival. A fresh Treant starts at its own base HP. Returning units and units buffed before the reaction resolves can have extra HP. In 2,304 matched fights the old Bat activated in 1,191 and drained something in 294. Enemy Gains HP activated in 1,634 and drained something in 1,596. Pointing at the giver instead only worked in 1,405.

A 10/10 enemy receives 4 HP. Bat hears 4, adds 5, takes the 4 extra and passes 13 to a child ability. Without a child the enemy still loses those 4 HP. If the enemy starts at 6/10 and heals for 4, Bat hears the same 4, drains zero and passes 9. An arrival alone never triggers Bat. A single level change could not fix the old targeting problem.

## Where the trigger works against the ability

* **King** hears a neighbour getting Shield and breaks the giver's Shield. In all 213 fights where Break took anything, it stripped friendly Shield. His starting kit has nothing downstream to spend it. Switching to the recipient raised this to 281 friendly removals. A better hit rate here makes the basic problem worse. King has a clear job after fusion. Decide whether that justifies a harmful first fight.
* **Balista** uses Break after adjacent damage. Only 386 of the 3,554 hits that queued her response found any Shield on that target before impact. Of those, 145 spent the last point. There are two separate problems here. Damage rarely finds Shield, and sometimes uses it up. Break took anything in 181 fights. The only other legal starting arrow stripped allies in all 137 fights where it worked.
* **Gnat and Lilith** both have Adjacent Ally Deals Damage, Same Target, Siphon +4 and 3 power. Lilith enters two floors later with 12 HP instead of 10. For Gnat, 772 of 3,459 qualifying impacts saw extra HP before damage and 266 of those used it up. For Lilith, 763 of 2,941 saw extra HP and 279 used it up. Neither hero has another legal starting arrow. The only other exact trigger, arrow and ability repeat is Passer and Enhancer, whose levels differ by seven.
* **Apostate** reacts to enemy Shield and breaks the giver's Shield. The recipient can be a different unit. A shielded Treant and its unshielded summoner make this obvious. Changing only the arrow to Same Target took Shield in 1,202 fights instead of 751, out of the same 1,248 fights with an activation. Protector already has that pairing. The choice is between a distinct specialist and a second reliable Protector.
* **Crusader** rewards the killer of a dead enemy. When the killer was an enemy, Strength helped the wrong side in two fights. A dead or missing killer can also waste the reaction. Self worked in all 1,542 fights with an activation, compared with 1,245 with a friendly effect on Source. That changes who gets rewarded.

## Where the effect needs a second condition

16 of 90 starting abilities had no direct effect on the intended side on more than half of their casts. The table covers all 16. The threshold is a way to find cases to read, never an automatic cut. The percentage counts casts with a direct effect, including repeated casts within a fight.

| Ability | Heroes and share of casts with an effect | What to check in play |
|---|---|---|
| Break | Balista 8.5%, Apostate 47.7% | Look for Shield on the actual recipient after impact. |
| Siphon | Gnat 17.8%, Lilith 20.3%, Bloodthinner 22.0%, Leech 29.1% | A surviving attacker or strike target need not have overheal. Leech acts before impact, so at least the strike cannot consume its own fuel first. |
| Cleanse | Prepper 7.8%, Nurse 8.8%, Pathologist 9.7%, Mentalist 15.7% | An attacker, a survivor, a summoner or a healed unit may have nothing to cleanse. Pathologist cleans the summoner. Cleaning the arrival instead reduced the number of fights with a removal from 207 to 36. |
| Reanimate | Ruin 16.5%, Master 22.6%, Morbid 32.9% | HP, power and arrivals often precede the first eligible death. Changing arrows barely helped. Famine hears Ally Death and returned someone in 1,467 of 1,498 fights where it fired. |
| Rob | Addict 32.9%, Robber 40.1%, Rogue Bat 44.1% | Needs at least one bonus. A hit or strike on an unbuffed target transfers nothing. These can still be counters against rich targets. |

**Rarity and bad timing need different fixes.** Guardian fired in just 283 fights and added Shield in all 283. It needs a neighbour with a supplier. Prepper fired in 1,093 fights yet removed a debuff in only 101. Raising Cleanse's level cannot create a debuff. A hidden opponent also makes buying a narrow counter a gamble.

**A successful cast can still cost more than it gives.** Hag requires another ally alive to sacrifice after a death. She landed a hit in 1,263 fights, but that count gives no credit for the teammate lost. Henchman planted Bomb in 2,298 fights. In 1,156 a marked unit later exploded with another target present. A mark alone says little about the payoff.

## How to read and repeat the check

Each printed hero took a rotating slot on an existing team. Everyone else kept their build. Six independently grown towers × three floors (first offered, two floors later and floor 10) × 64 team pairs × both starting orders gave 2,304 fights per configuration. Within a tier the same teams, slots and seeds were reused. The old Bat row changes only the test hero's trigger on the same field. Every other legal shop arrow was tested separately. The test deliberately includes awkward teams and late placements of low-tier heroes. These figures describe opportunities in the sample. They are neither shop pick rates nor chances of winning.

* `fired` counts fights with an activation. `changed` counts fights with a nonzero effect on an allowed side. Damage must land, healing or removal must change a resource, and a summon or revival must actually enter. An empty converter can still pass a number after fusion. No test hero had that extension.
* `follow` counts fights with a later matching event for Bomb, Expose, Thorns or Plague. These are explosions with targets, a mark spent, returned damage or a Plague tick. Stacking can share credit. The Plague check omits corpse summons. For other abilities this repeats `changed`.
* `wrong_side` flags a change against the ability's stated preference. Break allows either side so `friendly_break` separately counts fights that stripped an ally. `fizzle` counts fights containing at least one failed resolution. One fight can have both successes and failures.
* `casts` and `empty_casts` count individual ability uses. For adjacent damage into Break or Siphon, `queued_hits`, `had_bonus` and `spent_bonus` count qualifying damage batches, those with a resource beforehand and those that consumed all of it. They include reactions that never got a turn.

Separately, 12 shopping bots played 256 starts on six new towers per version. The strongest general bot cleared 33.8% with the old Bat and 34.6% with this one. Lifeblood stayed ahead at 48.1% in the new build. Towers were regrown per version. Small differences cannot establish a balance improvement. The [earlier balance concerns](REVIEW.md) remain open.

Run from the repository root. Using zero starts below generates the same opponents without replaying the separate shopping study. Set starts to 256 and use the 12 policies in `study.py`'s MAIN for the shopping runs.

```sh
set -e
d=alchemy/second-playtest
r=target/printed
mkdir -p "$r"
git show 80171ccd6:"$d/frozen/second-90.json" > "$r/content.json"
cargo build --locked --release -p arena_alchemy --example pool_eval --example pool_printed
bin="${CARGO_TARGET_DIR:-target}/release/examples"
for i in 0 1 2 3 4 5; do
  "$bin/pool_eval" "$r/content.json" "$r/paired/$i" "$((1286400 + i))" 0 rollout
done
"$bin/pool_printed" "$r" > "$r/pairings.csv"
"$bin/pool_printed" "$r" --arrows > "$r/arrows.csv"
cmp "$r/pairings.csv" "$d/pairings.csv"
cmp "$r/arrows.csv" "$d/arrows.csv"
```
