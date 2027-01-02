# Second playtest review

29 December 2026. **Hold public release.** The build reviewed here used roster `97fa8b0c2e130079`. The public release used as the control uses `b466ccaca3042598`. This review covers the [frozen revision](frozen/reserve-90.json), its two packaged games and their shared tower. See [opening checks](OPENINGS.md) for the later Bolla change. [How to reproduce](README.md) · [Original criteria](MISSION.md)

## What changes in play

I retraced the missed purchase from two directions. In the first release the same drop could leave either four gold or one. The release used the previous drag direction near the purchase boundary. The new build spends three on both routes, starting at five and leaving two. An invalid drop spends nothing. The coins show the proposed debit while holding the unit. Gold resets every visit, up to ten. The first bench unit fills a vacancy, including during fusion. Cancel restores both rows. A bench unit gains no fight credit for waiting.

In seed 7 I followed Bolla and Fungoid through the first five shops. Gold reset from two to six, then one to seven. After both participants fought, the walk changed trigger and moved an ability. The shop said Self, the paused fight named Bolla and showed Grow receiving four and adding one. The two packages each matched the native fight across 12 actions and 248 events. This seed was deliberately chosen for a legal working chain.

Incoming values have a separate number treatment. The reach tag identifies who can cause the reaction. The target label follows the actual chain, including repeated Same and fixed Source. A conditional recipient stays conditional. A dangerous friendly target is marked and remains legal. A controlled Break example and a Rust client test verify 7 + 5 + 2 = 14. The release walk exercised Grow. An ability pointing at Source after Battle Start can still have no source. The UI explains the missing source.

The other player-facing changes are the two sliding menus, separate remembered sound and music levels, in-game gallery, guarded restart and an empty-field wave with an existing sound. Restart retains the champions. The six [replacement icons](../../game/src/alchemy/icons/CREDITS.md) cover Break, Cleanse, Grow, Rob, Siphon and Thorns. Thirty masks were compared across the shipped renderer and gallery. Portrait orientation still makes the fixed board small. Mobile checks used Chromium emulation.

## What a player can actually build

The 90 original identities retain their portraits and Houses. All 11 Houses, 18 abilities and 12 triggers are present. Floors 1, 3, 5 and 7 add 25, 33, 23 and 9 offers. All starters can do something on their own. Allied responses first appear on floor three. Every hero appeared on a winning team and had a useful effect or donor role in a clear. Physician led at 153 of 438 wins.

* Bat, Gnat and Lilith can point Siphon up and attach Vitality on the left for Self. Bloodthinner and Leech can use a host such as Surgeon. Gnat and Lilith share that printed kit across two tiers. Passer and Enhancer also repeat Strike with Magic Missile at different strengths. These give another chance to find the route. No two offers share the same complete kit, tier and numbers.
* Crusader, Fruiter and Victim give three different Houses an Enemy Death trigger. Famine, Hag, Gaffer, Sanctifier and Rat hear a death anywhere on their own team. The event keeps full effective max HP. No trigger multipliers were added.
* Guardian turns a nearby shield into more Shield. King can take it into a chain using Break. Protector and Apostate respond to shields on enemies. A player can redirect a gift deliberately to set up a theft.
* The engine exercised all 7,306 ordered two-hero fusions. There were 176,804 reachable layouts across the available choices. Of 3,653 unordered pairs, 24 had no layout with both effects aimed at their usual side under either trigger. One example pairs Almsgiver with Ritualist. Intentional cross-side targeting stays legal. Usual-side alignment remains a diagnostic. It cannot prove a recipient survives or a conditional event happens.

## Discovery and deliberate construction

A free shopper chooses without knowing the enemy. A specialist shops for a particular interaction through floor seven. Both must afford the pieces and win enough fights to continue. Only actions that actually changed combat count. The two columns measure different questions.

| Interaction | Free starts in the old 90 | Free starts in the revision | Specialist in revision |
|---|---:|---:|---:|
| Treant receives Thorns | 264 | 164 | 924 |
| Break feeds damage | 130 | 110 | 392 |
| Adjacent Break feeds damage | 0 | 3 | 509 |
| Siphon feeds self Vitality | 13 | 28 | 343 |
| Grow wakes HP and power responses | 26 | 22 | 615 |
| Revived ally sacrificed for a hit | 176 | 207 | 675 |
| Reanimate followed by Shield | 38 | 11 | 556 |

Each column has 1,536 starts per row. The specialist has separate cohorts for each plan. In particular its Shield harvest requires a self-giver, a neighbour with Break and a shot. The free comparison includes the whole run. Replays and rematches do not increase the start count.

**The hardest gap is discovery.** A deliberate enemy Shield gift into a theft and hit worked in 565 specialist starts and zero free starts. Rob followed by Siphon with both working was also absent from free play. Adjacent Shield fell from 178 to 78 starts. Shield waking a neighbour to give more Shield fell from 178 to 42. The broader Fortress pattern appeared in 45 of 1,536 free starts (2.93%). Siphon into a fork rose from 85 to 103. Cleanse cleared Plague in 154, Bomb in 50, Expose in 96 and Siphoned Out in 27 free starts. Of those 27, 23 included an enemy Siphon and four had only friendly Siphon. Counter timing matters. A specialist buying Cleanse alone got the Siphon removal in only 9 of 6,144 starts. None of seven matched opportunities recovered after skipping the original supplier. A separate larger check on fields 1258100–1258105 found 23 actual successes in 24,576 starts and one recovery in 16 matched opportunities. It establishes a legal alternative and a very low chance of finding it.

## What the simulations found

The first frozen version had 28.2% free clears and 3.5% draws. It moved HP listeners so late that only 87 of 1,536 starts could afford one by floor five. Following review, the revision brought Booster and Rose into tier two, reduced tier-two crowding and restored additional suppliers. The revised pool reached 634 affordable starts, compared with 676 under unchanged offers on the new rules. Grow waking both responses improved from 23 to 615 specialist successes. Relative to unchanged offers, early opportunities still fell for Ricochet, Bomb, Reanimate, Treant, Thorns, Shield, Ally Death, Adjacent Power and Enemy Summoned.

The reserve run had 29 blind policies, six independent towers and 256 starts per policy on each tower. That is 44,544 climbs. Estimates below use 95% t intervals over the six tower means. Intervals describe field variation. The point estimate determines the published gate.

| Strategy | Clears / 1,536 | Rate | Interval |
|---|---:|---:|---:|
| Free | 438 | 28.5% | 26.8–30.3% |
| Fortress | 313 | 20.4% | 16.9–23.9% |
| Berserk | 401 | 26.1% | 21.6–30.7% |
| Grove | 312 | 20.3% | 16.9–23.7% |
| Plague | 492 | 32.0% | 27.4–36.6% |
| Gunline | 300 | 19.5% | 17.7–21.3% |
| Sacrifice | 367 | 23.9% | 21.9–25.9% |
| Lifeblood | 674 | 43.9% | 39.5–48.3% |

The free target starts at 30%. Committed targets start at 25%. Lifeblood beat free play by over ten percentage points on five of six towers, exceeding the dominance limit. The earlier Enemy Death package cleared 34.2%, with no such leads. Ally Death cleared 37.8%, with two leads. Only stats cleared 0.4%, one giant 1.9%, no fusion 0.1% and no stacking 23.4%.

Ordered skill held on every field. The simple and careful bots reached floors 5.84 and 7.77 on average. A useful allied reaction appeared by floor four in 66.6% of starts and by five in 82.7%. Fights averaged 5.72 turns with 2.81% draws. Early one-turn finishes were 1.14%. The budget ran out on 14.84% of late turns. The median biggest hit grew from 6 to 124.5. Of 890 final-floor fights, 33 hit the thousands or higher. One replay reached the existing billion-point ceiling in both initiatives.

Across six separate shared-opponent fields with missed floors scored as zero, the revision gained 5.96 points by floor five. The late differences of −1.85 and −1.03 points at floors eight and ten had intervals spanning zero. Restricting the comparison to runs where both shoppers reached the checkpoint, the revision trailed unchanged offers on the same rules by about 2.8 points each time (52.5% vs 55.3% on eight and 52.8% vs 55.6% on ten). An exact opening-ability stack was affordable on visits two through five in 1,112 of 1,536 starts. Of 1,011 starts missing the donor on visit two, 587 found it by five.

**Rewiring missed its target.** Of 2,614 fused sets, 1,163 changed win chance by at least ten points after selecting an alternative on one enemy panel and checking it on another. Of these, 160 improved and 1,003 got worse. The result is 44.5% against 50%. Unrestricted edits reached 72.8% but include obvious mistakes. Restricting the denominator to active pairs would hide 357 idle comparisons plus other exclusions. Fusion, going wide, rerolls and stacks each mattered, with best shares of 29.4%, 27.8%, 21.6% and 16.7%.

## Decision

Neon accepted this build for private playtesting and rejected public release. The first question for friends is whether they discover a second useful plan on their own. Watch what they buy after their first fusion, which way they aim it, and whether they can explain the battle. In particular, watch for the first time someone chooses a Shield neighbour or Treant and later finds a reason to keep it.

Before release, the next roster pass should keep early HP listeners accessible while reducing the advantage of early Vitality teams. Test earlier suppliers for Shield pairs, Treant with Thorns, Ricochet and Reanimate. Check which fused layouts leave abilities idle, then freeze a new candidate and measure it on fresh fields. These are recommendations. The private roster remains frozen.

No change to full-value triggers, the ten-action budget, fusion eligibility or the acceptance targets was made to improve a result.
