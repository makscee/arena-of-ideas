# The first debuff reactions

30 December 2026 · [Game decisions](../GAME.md#roster-and-debuffs-m-2026-12-30) · [90 heroes at the time](https://github.com/makscee/arena-of-ideas/blob/b42e90e0169b5b2e8ad31d2d56f8e190e4535464/alchemy/second-playtest/frozen/second-90.json) · [Matched fights](debuffs.csv)

This build keeps all 90 identities, 11 Houses and 18 abilities. The two new triggers bring the count to 15. Of 59 offers that changed since the [Bat update](PAIRINGS.md), 27 changed their trigger, target or ability, 10 others changed tiers and 22 changed only their numbers. Keeper and Harvest can appear on floor one. All eleven Houses now have a tier four offer. King still hears an adjacent ally gain Shield. He uses Break +5 on himself and needs a follow-up ability to spend the value.

## Try it in three shops

[Play seed 4954](https://arena.makscee.ru/#seed=4954). Buy only Bolla from the first slot, fight, put Keeper behind Bolla on floor two, fight, then take Nurse from the second slot on floor three. Keep that order and start the fight. On the first turn of the rebuilt tower Bolla gets 10 Plague. Nurse uses 10 + 3 and clears all 10. The original debuff release had 7 Plague in this fight. A seeded game leaves your regular run alone.

## What happens when Virus gives King 6 Plague?

Every listener keeps the original 6, even if Nurse acts first. Same Target is King and Source is Virus.

| Hero | First floor | Trigger | Starting action |
| --- | ---: | --- | --- |
| Nurse · Medics | 3 | Ally Gains Debuff | Cleanse +3 on King removes up to 9 of each debuff. |
| Director · Mages | 7 | Ally Gains Debuff | Magic Missile +6 hits Virus for 12. |
| Equalizer · Robots | 7 | Enemy Gains Debuff | On Virus’s team, Ricochet +6 starts at King with value 12. |

A listener can be the recipient. The unit applying a debuff cannot wake itself. Source can be friendly when an ally applied the debuff. Adding to a stack supplies just the increase. Plague ticks, Bomb explosions and consuming Expose supply nothing. Siphon reports the living extra HP it suppressed. Clearing that suppression restores HP, which can wake Bat. The shared ten activations still limit the loop.

## What the simulations say

The other 87 heroes match the proposed revision exactly. To isolate the three choices above, each unfused hero replaced the same team member in 2,304 paired fights. The comparisons use the HP triggers in the proposal, **not the former live kits**. The [columns](PAIRINGS.md) count fights with an effect on an intended side. A fight can include many casts.

| Hero | Proposed HP trigger | Debuff trigger | Interpretation |
| --- | ---: | ---: | --- |
| Nurse | 299 | 1,441 | Cleanse meets a debuff directly. 3,619 of her 3,939 casts removed something. |
| Director | 1,734 | 1,707 | Similar reach, now punishes the caster who marked an ally. In five fights he hit his own side. |
| Equalizer | 1,729 | 1,428 | Fewer chances to hit, in exchange for letting a teammate set up a shot. |

The geometry check found 7,306 legal ordered pairings. For 28 unordered pairs, neither choice of trigger can aim both abilities at their preferred side. These are allowed choices. The check cannot decide whether a sacrifice is useful.

Twelve shopping policies played 128 starts each on six independently regrown towers, 9,216 climbs in all. All 90 heroes appeared on winning teams. The Lifeblood policy cleared 44.8% and the strongest general policy cleared 32.9%. Lifeblood exceeded the old ten-point margin on four towers. That remains an open balance concern for the friends’ playtest. These rates describe bots and do not establish human win rates.

## Reproduce the paired fights

Use the repository root. Each field contributes 64 pairs with both initiative orders on the hero’s first floor, two floors later and floor ten. Zero shop starts generates just the teams. To repeat the shopping runs use 128 starts and the twelve policies in `study.py`’s `MAIN`. The shipped tower uses seed 853000 and content `7f1d0819859b14d7`.

```sh
set -e
d=alchemy/second-playtest
r=target/debuff-replay
mkdir -p "$r"
git show b42e90e01:"$d/frozen/second-90.json" > "$r/content.json"
cargo test --locked -p arena_alchemy --test debuffs
cargo build --locked --release -p arena_alchemy --example pool_eval --example pool_printed
bin="${CARGO_TARGET_DIR:-target}/release/examples"
for i in 0 1 2 3 4 5; do
  "$bin/pool_eval" "$r/content.json" "$r/paired/$i" "$((1397000 + i))" 0 rollout
done
"$bin/pool_printed" "$r" --debuffs > "$r/compared.csv"
cmp "$r/compared.csv" "$d/debuffs.csv"
```
