# Arena, the constellation game

The whole game in one page: shop, fight, run, content, bots. Maks asked for a complete build, a real gameplay video and a balance made for how it plays (makscee/games#193, 2026-12-28). This page is what gets built. **M** marks Maks's decisions, **A** marks tonight's agent choices, which Maks has not seen.

## What it should feel like (M)
You are an alchemist. You see a part, imagine the chain it could join, and build towards it. In the fight one number runs through your chain and grows. Breaking the game is allowed, and any broken build can be beaten. Simple to do, deep to think about. Few words, icons and numbers.

## A unit (M)
One **trigger**, then **abilities** hanging off it and off each other. Power and HP. A colour per ability, so per hero.
- An ability sits on a **side** of its parent. The side decides whom it touches.
- **Fuse** two units that share no colour: power and HP add up, portraits combine, all abilities are kept, one of the two triggers is picked before the seal.
- A unit holds one ability per colour. **A:** at most **four** abilities (`max_abilities`), so what goes into a unit is a choice and it stays readable.
- Abilities can be moved at any time.
- **Stack** (M: "any stacking is just increasing the level of ability"): drop a unit onto one that has the same ability. That ability gains the dropped unit's levels. **A:** it also gains a flat +1/+1. Only single-ability units can be stacked onto another.
- **A unit must have fought once before it can fuse** (Maks's candidate rule, `fuse_needs_battle`, on). Both units. Stacking from the shop is fine. In the review a single unit fused on floor 1 beat two units 78% to 15%, so without this there is no decision.

## Sides (A, on Maks's "direction is mostly a suggestion")
Same place, same idea, so it can be learnt: **up** stays (this unit, or the same target), **right** goes to them, **left** goes to ours. **Down is gone.** Three sides at most.

| Trigger | When, and the number | Up | Right | Left |
|---|---|---|---|---|
| Battle Start `start` | the fight begins, 0 | self | front foe | random ally |
| Strike `strike` | it strikes, its power | self | the foe it struck | – |
| Damage Dealt `dealt` | another ally's damage lands on them, **half** of it | self | the foe hit | random ally |
| Damage Taken `taken` | it is hit and lives, **half** the hit, blocked part included (M liked "a block can start an answer") | self | the attacker | – |
| Ally Summon `asummon` | another unit summons for us, the HP | self | front foe | the new ally |
| Enemy Summon `esummon` | they summon, the HP | self | the new foe | random ally |
| Ally Death `adeath` | another ally dies, its max HP | self | the killer | random ally |
| Enemy Death `edeath` | a foe dies, the last hit | self | random foe | random ally |
| Ally Shielded `ashield` | another unit shields one of ours, the Shield | self | front foe | that ally |
| Ally Healed `ahp` | another unit gives one of ours HP, that HP | self | front foe | that ally |
| Ally Empowered `apower` | another unit gives one of ours power, that power | self | front foe | that ally |
| Enemy Shielded `eshield` | a foe gains Shield, the Shield | self | that foe | random ally |

**Half** is Maks's idea: "a multiplier on triggers [...] frequent triggers halving the value". It is a number in the data (`mult`), as is a double. Half always rounds up.

The last four names are **A**. Maks has not picked names yet.

| Ability | Colour | What it does with the number n | Up | Right | Left |
|---|---|---|---|---|---|
| Magic Missile `shot` | blue | hit for n | same | random foe | – |
| Ricochet `ricochet` | blue | n hits of 1. The next ability repeats n times | same | random foe | self |
| Split Shot `split` | blue | half of n to the target and to one more | same | the second target | – |
| Shield `shield` | pink | blocks n damage | same | front foe | random ally |
| Reanimate `reanimate` | pink | the last fallen ally returns at the back with n HP, each unit once a fight | that ally | front foe | self |
| Summon Treant `treant` | orange | a Treant with half n power and n HP joins at the front | the Treant | front foe | self |
| Expose `expose` | yellow | the next hit is doubled, once per level | same | random foe | – |
| Heal `heal` | teal | restores n HP | same | – | the most hurt ally |
| Vitality `vitality` | teal | +n max HP | same | – | random ally |
| Bone Cannon `bone` | purple | gives up the weakest other ally, hits a foe for n, once per HP it had | the foe hit | random foe | self |
| Bomb `bomb` | purple | on death, hits all its allies for n | same | random foe | – |
| Plague `plague` | green | n damage every turn, Shield does not help. When it dies infected, a **Skeleton** with half n power and n HP rises at the front of the other team | same | random foe | self |
| Strength `strength` | brown | + half n power | same | front foe | random ally |

Plague's Skeleton is the real game's rule (2024 and `DESIGN.md`), lost in the experiment. Bomb is Maks's note of 27 December. A unit touched by a "same" side on an enemy keeps hitting that enemy, on an ally keeps helping it.

## The number (M)
`a × c`. Every ability adds its level to `a`. Ricochet moves `a` into `c`. Bone Cannon multiplies `c` by the HP given up. A branch copies the whole number to each side. Nothing goes past 1e9.

## A turn (M)
1. Turn 1 only: Battle Start triggers queue, front to back, sides alternating, and act before anyone strikes.
2. Both front units strike with the power they have now. Strike triggers queue.
3. Queued units act one at a time. Each costs **1 of 10 triggers, shared by both teams**. What they do can queue more units on both sides.
4. The queue is empty or the budget is spent: all waiting damage lands together. Shield soaks first.
5. Deaths, then hurt, dealt and death triggers queue. Back to 3 while there is budget.
6. End of turn: Plague lands. It wakes only death triggers, with what is left of the budget.
- **A, fatigue:** from turn 8, every unit loses 10% of its max HP at the end of the turn, then 20%, 30% and so on. Shield does not help. It wakes nobody but death triggers. Every fight ends.
- Up to 7 units on a side. A summon with no room makes the newest summoned ally bigger instead by the same power and HP.
- "Random ally" is another ally, or this unit when it is alone.
- For simulation only, off in the game: `unit_triggers_per_turn`. Maks wants loops, the shared budget is the one guardrail.
-  Exactly the event log of `lab/EVENTS.md`, plus `fatigue`.

## The run (M: tower, floors, lives; numbers are A until tuned)
- Climb a tower of 10 floors. One shop, then one fight per floor against a team that a real run left on that floor. Go up after a win or a loss.
- 4 lives. A loss or a draw costs one. At 0 the run is over.
- Floor 10 is the champion. Beat it and **your team becomes the champion of floor 11** for the next run (kept in the browser when it allows storage).
- **Shop:** 6 gold a floor, unspent gold stays. A hero costs 3. Reroll 1. Sell 1. Freeze is free. 3 offers, 4 from floor 4, 5 from floor 7. Five places in the team. The same offers stay after a purchase, the bought one leaves a gap.
- Tiers open on floors 1, 3, 5 and 7. Every open hero is equally likely.
- Before the fight you see the enemy team. **A:** you see it in the shop too, on demand, so placing and ordering are real decisions.

## Heroes (existing names and portraits only; stats and levels are a first guess to tune)
| T | Hero | P/HP | Trigger | Side | Ability | Lv |
|---|---|---|---|---|---|---|
| 1 | Fighter | 2/5 | strike | up | strength | 1 |
| 1 | Keeper | 1/5 | start | up | shield | 2 |
| 1 | Passer | 2/4 | taken | right | shot | 1 |
| 1 | Caster | 3/2 | adeath | right | shot | 2 |
| 1 | Sensor | 2/4 | strike | right | expose | 1 |
| 1 | Prepper | 3/3 | edeath | up | vitality | 2 |
| 1 | Spore | 2/2 | adeath | up | treant | 2 |
| 1 | Injector | 2/3 | strike | right | plague | 1 |
| 1 | Physician | 1/5 | taken | up | heal | 2 |
| 1 | Cursed | 2/3 | start | right | bomb | 2 |
| 2 | Battle_Mage | 2/4 | dealt | right | ricochet | 1 |
| 2 | Gaffer | 2/4 | start | right | split | 2 |
| 2 | Guardian | 2/4 | ashield | up | shield | 2 |
| 2 | Planter | 2/4 | strike | up | treant | 2 |
| 2 | Coach | 2/4 | start | left | strength | 2 |
| 2 | Nurse | 2/4 | dealt | left | heal | 2 |
| 2 | Protector | 2/5 | ahp | left | shield | 2 |
| 2 | Ritualist | 3/3 | asummon | right | bone | 1 |
| 2 | Rat | 2/3 | edeath | right | plague | 2 |
| 2 | Fodder | 1/3 | adeath | up | strength | 3 |
| 3 | Digger | 2/4 | taken | right | expose | 2 |
| 3 | Sexton | 2/3 | adeath | up | reanimate | 3 |
| 3 | Wizard | 2/4 | ashield | right | shot | 2 |
| 3 | Booster | 2/4 | asummon | left | vitality | 3 |
| 3 | Commander | 3/3 | apower | left | strength | 2 |
| 3 | Detective | 2/4 | dealt | right | expose | 2 |
| 3 | Virus | 2/5 | taken | right | plague | 2 |
| 3 | Henchman | 3/3 | esummon | right | bomb | 3 |
| 3 | Fruiter | 2/4 | ahp | up | treant | 2 |
| 3 | Pit | 3/4 | adeath | right | bone | 2 |
| 4 | Ganger | 3/4 | apower | right | ricochet | 2 |
| 4 | Director | 3/4 | edeath | right | split | 3 |
| 4 | Gardener | 3/4 | asummon | up | treant | 4 |
| 4 | King | 3/5 | dealt | left | shield | 3 |
| 4 | Surgeon | 2/5 | ashield | left | vitality | 3 |
| 4 | Harbinger | 3/4 | eshield | right | bomb | 4 |
| 4 | Famine | 3/4 | esummon | right | plague | 3 |

## Ways to win that must all work
Each should be visible from its first part, have a payoff that feels different, and a weakness.
1. **Fortress**: Shield wakes Ally Shielded, which shields or shoots. Falls to Plague, Bomb and slow growth being out-raced.
2. **Berserk**: one unit collects Strength. Falls to chaff, Expose and a quick kill.
3. **Grove**: Treants and Ally Summon. Falls to Bomb, Enemy Summon and splash.
4. **Plague**: infect, let them die, raise Skeletons, feed the summons. Beats Fortress. Falls to burst before it adds up.
5. **Gunline**: Missile, Expose, Ricochet and Damage Dealt. Falls to Shield and to going first.
6. **Sacrifice**: Ally Death, Bone Cannon, Reanimate. Falls to being out-paced early.
7. **Lifeblood**: Heal and Vitality wake Ally Healed, big bodies. Falls to Expose and Plague.

## What good balance means here
Balance serves the decisions, not equality. Targets, measured by simulation on fresh seeds:
- **Many ways:** each of the seven ways wins runs. A skilled bot that commits to one clears the tower 25 to 60% of the time. No way above 60%.
- **Real choices:** in at least half of the shops two different buys are within 5 points of win chance, while the best and the worst are at least 15 apart. Rerolling, stacking, fusing and going wide each are the best move often enough to matter (none under 10%).
- **Building matters:** moving abilities or picking the other trigger changes win chance by 10 points or more in at least half of the fused units.
- **No dead parts:** every hero appears in winning teams, no hero is in more than 35% of them. No first-floor hero does nothing.
- **A fair climb:** a careless bot reaches floor 4 to 6, a careful one floor 7 to 9, a skilled one clears 30 to 50%.
- **A good show:** fights last 2 to 6 turns, under 3% draws. The biggest hit grows from about 5 on floor 1 to hundreds by floor 10, sometimes thousands. Before floor 5 fewer than 5% of fights end on turn 1. From floor 5 the budget runs out in 10 to 40% of the turns, so competing for it is real.

If a target needs it, change numbers first, then heroes, then what an ability does. Keep Maks's names. Never add damage that spills over to the next enemy.

## Code
- `crates/arena_alchemy`: all rules in plain Rust, no engine: `content` (data in `content.json`), `unit` (building), `fight`, `run`, `tower`, `bot`. Integers only, one seeded generator, same seed same result everywhere.
- `game/src/alchemy`: the screens. They call the crate directly. No JavaScript rules.
- All words in one file. Names and lines about half of the lab's length.
