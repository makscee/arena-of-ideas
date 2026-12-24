# Ability Chains playtest roster

[Review for games#156](https://github.com/makscee/games/issues/156) · Maks approved all 40 for playtesting on `mission-153` on 2026-12-24.

All 101 heroes and 17 houses come from [Arena 1.8.2](https://github.com/makscee/arena-of-ideas/tree/aaa319acf/assets/ron).
The [historical audit](game/assets/data/audit_2024.json) preserves the raw triggers and effects.
Each name refers to the same entry in the [original portrait catalog](game/assets/visuals/catalog.rs).
Read the [Ability Chains rules](DESIGN.md#ability-chains--2026-12-24) for the ten handoffs.
The [approved roster data](game/assets/data/chains_roster.json) sets the starting values for playtesting.

## Reading the list

- The original column shows the house, body and level-one action in 2024. The new PWR/HP travels with the trigger and target. After Strike requires survival.
- The ability name is the color and X is printed strength. A dash means no team upgrade. Each donor adds its bonus to all matching casts, including its own and links in fusions, while alive and fielded. Fusion preserves the donor even when the other body wins. Consuming a copy for a stack loses its bonus.
- Each example uses the **first** hero's condition and body and follows the arrow for ability order. Either color can supply the triple. The two examples in a row are alternatives.
- Swap, Bone Cannon and Rebirth have no direct equivalents in the old houses. Their carriers keep a connection to disruption, sacrifice or a life saved.

## Two openings

**Keep Caster’s 4/1 and Ally Death → Killer.** An ally falls to a fighter left on 2 HP.
Caster → Famine hits for 2, infects on impact and immediately raises a friendly 1/4 Skeleton.
Famine → Caster only marks the enemy now. The missile waits for the resulting Skeleton to strike.

**Keep Spore’s Death → Self.** Spore → Ritualist produces a 1/2, sacrifices it and fires one 1-damage shard each at up to two enemies.
Reverse the order while keeping Spore. Bone Cannon has no living carrier, so neither link produces anything.

Each opening costs 10 gold before rerolls at the starting prices. Buy the anchor and partner for 3 each, then pay 2 per matching copy.
The scripted Walk has its own shop, stats and enemies.

## Tier 1 · floor 1

Name | Original 2024 | PWR/HP | Trigger → target | Color X | Fielded upgrade | Change or conflict | Standalone job | Fusion partners
---|---|---|---|---|---|---|---|---
Caster | Mages 1/1 · Ally dies → Magic Missile 2 at killer | 4/1 | Ally Death → Killer | Magic Missile 2 | — | Same retaliation | Finish the surviving killer from reserve. | Caster → Famine infects even on a kill. Caster → Spore calls a blocker on hit.
Wizard | Mages 1/1 · Turn end → Magic Missile 1 at random enemy | 2/4 | Enemy Death → Random Enemy | Magic Missile 1 | — | A kill on the enemy side replaces the timer | Reach a sheltered support. | Wizard → Zombie_Bat infects a random target. Wizard → Planter buys another body.
Vixen | Witches 1/3 · After strike → Weakness 2 on two random enemies | 1/4 | After Strike → Random Enemy | Ricochet 2 | — | Two hits replace two debuffs. Hits may repeat. | Break a thin shield and carry another ability on both hits. | Vixen → Famine infects per hit. Vixen → Bat marks each hit for later theft.
Famine | Death Knights 1/3 · Every fifth turn → Plague 3 on all enemies | 2/4 | After Strike → Opponent | Plague 1 | — | The rare timed sweep becomes a single Tier 1 mark. Master holds the upgrade in this list. | Infect a durable front and raise a Skeleton when it dies. | Famine → Caster fires on a Skeleton strike. Famine → Ritualist spends the surviving Skeleton as ammunition.
Zombie_Bat | Death Knights 3/1 · Ally dies → Plague 1 on killer | 3/3 | Ally Death → Killer | Plague 1 | — | Keeps the killer and plague. Ticks start next turn. | Punish the enemy that survived a trade. | Zombie_Bat → Vixen scatters hits on a Skeleton strike. Caster → Zombie_Bat raises on lethal impact.
Apostate | Paladins 1/2 · Ally dies → Shield 1 on front ally | 3/3 | Ally Death → Front Ally | Shield 1 | — | Same protection on the living front | Protect the next fighter after a loss. | Apostate → Caster shoots the attacker on absorption. Apostate → Bat marks that attacker.
Keeper | Paladins 1/3 · Shield 2 on self before alternating strikes, starting on the first | 2/4 | After Strike → Self | Shield 1 | — | Shields after surviving each strike. No opening protection. | Turn a narrow survival into another swing. | Keeper → Famine infects the attacker on absorption. Keeper → Vixen returns two hits.
Deceptor | Meta 1/1 · After strike → struck enemy attacks its neighbors | 1/5 | After Strike → Opponent | Betray 1 | — | Same forced attack. Needs a living neighbor. | Turn a powerful front against its support. | Deceptor → Famine infects the neighbor on contact. Deceptor → Caster adds a finishing hit.
Trickster | Rogues 1/2 · Before strike → Rob 1 on opponent | 2/5 | After Strike → Opponent | Swap 1 | — | Displaces the rival after contact instead of stealing a buff | Expose the second enemy when the front survives. | Trickster → Caster hits the replacement. Trickster → Bat marks it for the next strike.
Bat | Vampires 2/1 · Ally dies → Siphon 1 from killer | 3/3 | Ally Death → Killer | Feast 2 | — | The next allied striker takes 2 HP instead of Bat draining 1 immediately. | Set up a health steal against a surviving killer. | Bat → Caster fires after the steal. Bat → Vixen scatters hits after the steal.
Spore | Druids 1/1 · Before death → summon a 0/3 Treant with Thorns 3 | 2/3 | Death → Self | Summon 2 | — | Leaves a plain 1/2 at the front on death | Leave a blocker even after a mutual kill. | Spore → Ritualist spends the token for up to two shards. Spore → Keeper shields it.
Planter | Druids 2/2 · Battle start → summon a thorny 0/3 Treant | 2/4 | After Strike → Self | Summon 1 | — | A surviving strike plants one plain 1/1 at the front | Interpose a seedling before taking another blow. | Planter → Apostate shields each arrival. Planter → Victim gives it a second life.
Ritualist | Warlocks 2/2 · Battle start → sacrifice self and an adjacent ally for a Doomguard | 3/4 | After Strike → Self | Bone Cannon 1 | — | Only the living carrier dies. Shards replace the Doomguard. | Strike for 3, then spend any HP left on shards. Keep a reserve or risk losing the fight. | Ritualist → Victim returns once. Spore → Ritualist sacrifices the new creature.
Victim | Paladins 1/1 · Before death → summon a shielded 10/1 Guardian Angel | 3/2 | Death → Self | Rebirth 1 | — | Returns once at 1 HP instead of leaving an Angel | Earn a second three-power strike. | Victim → Spore adds a blocker on return. Ritualist → Victim catches the sacrifice.

## Tier 2 · floor 3

Name | Original 2024 | PWR/HP | Trigger → target | Color X | Fielded upgrade | Change or conflict | Standalone job | Fusion partners
---|---|---|---|---|---|---|---|---
Director | Mages 1/3 · Ally summoned → Magic Missile 4 at random enemy | 2/4 | Ally Summon → Random Enemy | Magic Missile 2 | — | Same summon response, half the damage | Convert friendly arrivals into backline pressure. | Director → Famine infects a random enemy on arrival. Keeper → Director shoots the attacker on absorption.
Battle_Mage | Mages 1/2 · After strike → three random Magic Missile 1 hits | 1/4 | After Strike → Last Enemy | Ricochet 2 | — | Two hits replace three. Aim the first at the back. | Threaten a protected support after surviving contact. | Battle_Mage → Zombie_Bat infects per hit. Battle_Mage → Bat prepares several steals.
Injector | Death Knights 1/3 · Deal damage → Plague 1 on victim | 2/4 | After Strike → Opponent | Plague 2 | — | Keep the Dec 21 survival rule. Even a shielded strike infects. Two charges replace one. | Stack infection quickly in a prolonged duel. | Injector → Wizard fires from a Skeleton. Caster → Injector infects the killer on impact.
Custodian | Paladins 2/2 · Ally summoned → Shield 3 on arrival | 3/3 | Ally Summon → Summoned Unit | Shield 2 | — | Same shield on the newcomer, trimmed from three to two | Make fragile tokens withstand a real blow. | Custodian → Caster retaliates on absorption. Spore → Custodian shields the new token.
Inciter | Meta 2/2 · Ally dies → killer attacks its neighbors | 3/3 | Ally Death → Killer | Betray 1 | — | Same revenge. A dead killer cannot attack. | Threaten reserves behind a lethal attacker. | Inciter → Caster hits each struck neighbor. Inciter → Famine infects them.
Redirector | Meta 2/2 · Ally dies → Amnesia 1 on killer | 3/4 | Enemy Death → Front Enemy | Swap 1 | — | Move the next front after a kill. The old Amnesia stripped statuses from an ally’s killer. | Expose the next reserve after a kill if another enemy remains. | Redirector → Caster hits the exchanged enemy. Redirector → Leech marks it.
Leech | Vampires 1/2 · Deal damage → Siphon 2 from victim | 2/4 | After Strike → Opponent | Feast 2 | — | Keep the Dec 21 survival rule. Even a shielded strike marks prey for the next allied strike. | Set up a two-HP steal against a sturdy opponent. | Leech → Caster fires after the steal. Leech → Ritualist spends the surviving striker, including stolen HP.
Fruiter | Druids 1/2 · Battle start → add 1 power and 1 HP to Treants | 2/4 | Enemy Summon → Self | Summon 1 | +1 HP per Summon, 1/2 → 1/3. Own creature is 1/2. | Counters a summon with its own. No extra power or Thorns. | Answer an invading creature with a friendly blocker. | Fruiter → Pit turns its 1/2 into two shards if two targets remain. Fruiter → Custodian shields the arrival.
Pit | Warlocks 1/1 · Receive a debuff → Ritual kills self and its source for a Doomguard | 2/4 | Damage Received → Self | Bone Cannon 1 | — | Survive damage and spend only self for shards | Punish small hits that leave several HP. | Pit → Victim catches the sacrifice. Spore → Pit fires up to two shards.
Pathologist | Medics 2/4 · Ally dies → Mend all living allies | 2/3 | Ally Death → Fallen Ally | Rebirth 1 | — | Saves the casualty once instead of healing survivors | Give a fallen heavy hitter another strike. | Pathologist → Spore screens the return. Pathologist → Ritualist spends the returned body.

## Tier 3 · floor 5

Name | Original 2024 | PWR/HP | Trigger → target | Color X | Fielded upgrade | Change or conflict | Standalone job | Fusion partners
---|---|---|---|---|---|---|---|---
Gaffer | Mages 1/3 · Enemy summoned → Magic Missile 2 at the summon | 3/4 | Enemy Summon → Summoned Unit | Magic Missile 3 | — | Same target. A fresh 1/4 Skeleton survives on 1 HP. | Kill small incoming blockers and soften larger ones. | Gaffer → Zombie_Bat can raise a friendly Skeleton. Keeper → Gaffer shoots on absorption.
Enhancer | Mages 0/1 · Battle start → add 1 damage to team Magic Missiles | 1/4 | Ally Death → Front Enemy | Magic Missile 1 | +1 damage per Magic Missile, 2 → 3. Own shot deals 2. | Casts too. Bonus depends on the living donor. | Shoot the next living front even after a trade. | Enhancer → Famine marks on hit. Keeper → Enhancer adds a boosted counter.
Virus | Death Knights 0/2 · Take damage → Plague 1 on attacker | 2/5 | Damage Received → Attacker | Plague 2 | — | Requires surviving the damage. Doubles the tick. | Infect ranged attackers through the front line. | Virus → Caster arms the Skeleton. Vixen → Virus marks several contacts.
Guardian | Paladins 1/2 · Every second turn → Shield 3 on a random unshielded ally | 2/4 | Enemy Death → Random Ally | Shield 1 | — | Drops the timer and unshielded filter. One point per kill limits repeated protection. | Protect a random survivor after a kill. | Guardian → Director fires when hit. Guardian → Virus infects the attacker.
Mesmerist | Meta 1/1 · Battle start → random enemy attacks its neighbors | 1/2 | Enemy Death → Random Enemy | Betray 1 | — | Needs an enemy loss before choosing a survivor | Exploit a powerful middle unit during cleanup. | Mesmerist → Virus infects on each forced hit. Mesmerist → Director shoots each victim.
Hypnotist | Meta 1/3 · After strike → Amnesia 1 on opponent | 2/5 | After Strike → Front Enemy | Swap 1 | — | Displace the living front instead of erasing charges on the original rival | Move the next front even when the struck rival died. | Hypnotist → Caster shoots the replacement. Hypnotist → Virus infects it.
Gnat | Vampires 1/1 · Turn end → Siphon 1 from random enemy | 3/4 | Ally Death → Random Enemy | Feast 2 | — | A loss marks random prey. The next allied striker drains it. | Prepare a steal against a sheltered reserve. | Gnat → Caster shoots after theft. Gnat → Pit sacrifices the surviving striker.
Sexton | Paladins 1/2 · Every third ally death → summon a shielded 10/1 Angel | 2/4 | Ally Death → Front Ally | Rebirth 2 | — | Protects the living successor on each loss instead of summoning every third loss | Let the next fighter return at 2 HP. A prior return uses up its chance. | Sexton → Spore screens a return. Pit → Sexton returns the sacrifice at 2 HP.
Henchman | Warlocks 1/4 · Battle start → Doom self, die five turns later for a Doomguard | 2/3 | Enemy Death → Self | Bone Cannon 1 | — | An enemy loss starts an immediate self-sacrifice for shards | Turn an enemy loss into up to three hits. Keep an ally behind it. | Henchman → Sexton returns once. Henchman → Virus infects per shard.

## Tier 4 · floor 7

Name | Original 2024 | PWR/HP | Trigger → target | Color X | Fielded upgrade | Change or conflict | Standalone job | Fusion partners
---|---|---|---|---|---|---|---|---
Ganger | Mages 1/3 · Enemy summoned → Magic Missile 2 at the summoner | 3/3 | Enemy Summon → Last Enemy | Magic Missile 3 | — | Hit the back line even if the original summoner died | Punish summoning teams by picking off their rearmost support. | Ganger → Famine can convert a lethal shot. Apostate → Ganger returns three on absorption.
Master | Death Knights 2/3 · Battle start → add 2 power and 2 HP to Skeletons | 1/3 | Ally Death → Killer | Plague 1 | +1 per Plague application, tick 1 → 2. Own cast applies 2. | Casts now. Boosts infection instead of Skeleton stats. | Infect a surviving killer while strengthening allied Plague. | Master → Director fires on a Skeleton strike. Caster → Master infects on impact.
Fungoid | Druids 1/2 · Ally dies → summon a thorny Treant, up to four | 1/4 | Damage Received → Self | Summon 2 | — | A wound on Fungoid grows a plain 1/2. Loses the four-cast limit. | Survive a small hit to put a blocker ahead of the team. | Fungoid → Ritualist spends two HP per arrival. Fungoid → Custodian protects the token.
Bloodthinner | Vampires 1/3 · Battle start → Siphon also grants power per HP drained | 2/4 | Enemy Death → Front Enemy | Feast 1 | +1 HP stolen per Feast mark, 1 → 2. Own mark steals 2. | Adds theft instead of power and marks prey itself | Set up a larger drain on the next front. | Bloodthinner → Director fires after theft. Bloodthinner → Pit sacrifices the surviving striker.
Balista | Paladins 0/1 · Turn end → damage all shielded enemies for 1 | 2/4 | Ally Death → Highest Power Enemy | Ricochet 2 | — | Loses the anti-shield sweep. First hit now aims at the strongest enemy after an ally falls. | Chip the main damage dealer from reserve. | Balista → Virus spreads stronger plague. Balista → Leech prepares steals.
Harvest | Druids 1/4 · Turn five → summon three thorny Treants once | 2/4 | Death → Self | Summon 3 | — | One 1/3 on death replaces three timed 0/3 Treants and their Thorns. | Leave a 1/3 screen after a trade. | Harvest → Pit fires up to three shards. Harvest → Custodian adds two absorption.
Doctor | Medics 1/3 · Battle start → Vitality 3 on all allies | 2/4 | Enemy Death → Front Ally | Rebirth 2 | — | Insures the living front after a kill instead of granting opening HP | Let the surviving front return once at 2 HP. | Doctor → Harvest protects the return. Pit → Doctor catches a sacrifice.

## The other 61 originals

Original names | Why held back
---|---
Absolver, Almsgiver, Crusader, Pleader, Priest, Sanctifier | Their Blessing gives both stats. Shield would lose their offensive half.
Addict, Robber, Rogue_Bat, Saboteur | Stealing positive statuses is central. Feast takes HP instead.
Alchemic_Bat, Equalizer, Hand, Trimmer | Petrify's percentage damage on the next wound has no counterpart.
Balancer, Cursed, Hag, Syren, Wane | They lower power. Replacing that with damage loses the core counterplay.
Battery, Lightning, Rod, Taser, Wire | Charge changes status counts. Rod needs an allied Charge cast to fire.
Bolla, Folla, Scavenger | Self-growth across both stats is absent.
Booster, Nurse, Pediatrician, Prepper | Vitality raises health. None rescues a casualty as directly as Pathologist.
Coach, Commander, Fighter, Fodder | These raise power, which none of the ten abilities grants.
Detective, Digger, Distractor, Sensor, Whistleblower | They amplify later hits through Expose. Ricochet would lose that setup.
Divinity | Needs an already blessed ally to improve.
Doppelganger, Mirror, Spy | Copying an entire unit would break the one-color premise.
Fertilizer, Gardener, Rose | Retaliatory Thorns would need two links, Shield and a counterattack.
Harbinger | A delayed Doom on a distant enemy needs a timer and a Doomguard.
King | Previously held. Stealing shields from both sides differs too much from granting Shield.
Lilith | The opening drain across all other units loses its defining reach with one prey.
Mentalist | A death that strips every status has no close single-target replacement.
Morbid, Rot, Ruin, Wither | Decay removes HP directly. Plague has closer original carriers.
Passer | Responding to a debuff requires a trigger outside the shared schema.
Physician, Surgeon | Both repair existing wounds. Rebirth needs a death.
Plague_Doctor | Cleanses a friendly infection. Giving it offensive Plague reverses its job.
Protector | The opening front shield would duplicate Apostate after the timing change.
Rat | The two-target opening infection needs both an opening cast and a second target.

## Opening checks and risks

In 10,000 normal shops on the initial rules (seeds 1–10,000), 9,159 showed a triple and another color by floor 4. A buyer acquired both in 7,270 runs by floor 4 and 9,295 by floor 5.
The buyer prioritized stacking owned colors, then the most repeated visible color, breaking ties in offer order. It bought up to five different bodies without rerolls, sales or freezes. It kept the triple instead of choosing a fusion.
These are purchase opportunities. They exclude losses and say nothing about which engine wins.

- **Choice of order.** Keeping Keeper's body, Shield → Plague infects an attacker on absorption. Leading with Plague would infect Keeper. A legal order can hurt.
- **Burst.** A narrow condition does little to limit a strong ability when the other body wins. Battle_Mage → Ganger now starts at two hits of up to 1 + 3 instead of three hits of up to 1 + 5. Shielding, a dead target or an empty line can reduce the damage.
- **Summons.** Two Planters behind trading fronts once replaced dying tokens until fatigue. Requiring a surviving strike ended this mirror in four rounds. Fungoid needs a wound and survives to cast. Its equivalent mirror lasted eleven rounds.
- **Upgrades.** Keep all four donors able to contribute from reserve. A fragile support is still exposed to Last Enemy. A paid stack can give a triple or XP but loses the donor's bonus.
- **Scope.** These are playtest estimates. Recheck multi-hit chains, crossed summon reactions and multiple donors on the integrated combat branch. The Slice 1 simulation can give different results when seats swap in a simultaneous wave. The combat slice has the reproduction.

## Independent reviews and changes

Neon and Opus independently checked the same 40 names, original actions, proposed bodies, conditions, strengths, upgrades and partners. The approved list incorporates the changes below.

- Both flagged high damage when the narrow condition is discarded. Reduced the printed missiles, spread shots, summons and sacrifices. Vixen keeps two hits so Ricochet differs from a missile, with 4 HP to expose it to Caster’s strike. Watch Vixen → Plague when testing drafted teams.
- Neon flagged the dead summoner problem. Ganger now hits Last Enemy on an enemy summon. Gaffer hits the newcomer. The sacrifice on Ritualist now needs a surviving strike, so it cannot fire automatically from reserve. Swap has bodies that can hold the front. It can still save a wounded enemy.
- Opus flagged the late arrival of every upgrade. Fruiter now opens on floor 3 and Enhancer on 5. Fungoid and Ganger moved to 7. Master improves Plague, replacing the illustrative Famine bonus in the fusion example. Two living Enhancers give +2 in the reference combat.
- Trimmed Guardian to Shield 1 per kill, tied Master to a surviving killer, lowered Mesmerist’s body and kept Injector and Leech on the previously agreed After Strike trigger. Redirector reacts to enemy deaths to give trades a different outcome.
- The example orders and their reverses describe the Slice 1 reference combat. A retained condition still selects its original target. No new automatic retargeting rule is proposed. All 80 listed examples reached a second link in at least one test fight. Two rows can recommend the same pairing.


## Slice 8 opening balance pass · 2026-12-24 (`makscee/games#162`)

Zero names, portraits, tiers, triggers, targets, ability colors, or fielded upgrades changed.
After 8-archetype Tower seeding and matched-seed opening experiments (`balance/chains.mjs`),
ten underperforming numerical outliers in `game/assets/data/chains_roster.json` received
targeted stat/strength adjustments to lift `Swap`, `Feast`, `Shield`, `Betray`, `Rebirth`,
`Bone Cannon`, and Tier-4 survivability:

- `Keeper` (T1 Shield): `Shield 1 -> 2` (kept `2/4`)
- `Trickster` (T1 Swap): `2/5 -> 3/5` (kept `Swap 1`)
- `Leech` (T2 Feast): `2/4 -> 2/5` (kept `Feast 2`)
- `Mesmerist` (T3 Betray): `1/2 -> 2/3` (kept `Betray 1`)
- `Hypnotist` (T3 Swap): `2/5 Swap 1 -> 3/5 Swap 2`
- `Sexton` (T3 Rebirth): `2/4 -> 3/4` (kept `Rebirth 2`)
- `Henchman` (T3 Bone Cannon): `2/3 Bone Cannon 1 -> 2/4 Bone Cannon 2`
- `Ganger` (T4 Magic Missile): `3/3 -> 3/4` (kept `Magic Missile 3`)
- `Fungoid` (T4 Summon): `1/4 -> 2/6` (kept `Summon 2`)
- `Bloodthinner` (T4 Feast): `2/4 Feast 1 -> 3/5 Feast 2` (own cast steals `3` with `+1` donor upgrade)

## Reverse orders in the reference combat

Keep the body named in each row. Change only the chain order. These outcomes can depend on who survives.

Reversed order and retained body | Result
---|---
Famine → Caster · keep Caster | The shot waits for a Skeleton strike.
Spore → Caster · keep Caster | The missile hits your new creature and can kill it.
Zombie_Bat → Wizard · keep Wizard | The shot waits for a Skeleton strike.
Planter → Wizard · keep Wizard | The missile hits your new creature and can kill it.
Famine → Vixen · keep Vixen | The volley waits for a Skeleton strike.
Bat → Vixen · keep Vixen | The volley waits for a successful steal.
Caster → Famine · keep Famine | An immediate shot infects on impact, even on a kill.
Ritualist → Famine · keep Famine | Sacrifice the caster. Each shard can infect an enemy.
Vixen → Zombie_Bat · keep Zombie_Bat | Each hit can infect, including lethal hits.
Zombie_Bat → Caster · keep Caster | The shot waits for a Skeleton strike.
Caster → Apostate · keep Apostate | The missile hits your own shield recipient first.
Bat → Apostate · keep Apostate | Mark your own ally as prey. An enemy can benefit.
Famine → Keeper · keep Keeper | Infect your own ally. Its death can give the enemy a Skeleton.
Vixen → Keeper · keep Keeper | The first hit can hurt your own fighter. Later hits can shield enemies.
Famine → Deceptor · keep Deceptor | The forced attack waits for a Skeleton strike.
Caster → Deceptor · keep Deceptor | Shoot the intended betrayer. It needs to survive to attack its neighbors.
Caster → Trickster · keep Trickster | Shoot the original target first. A lethal hit can prevent the exchange.
Bat → Trickster · keep Trickster | Wait for the steal before moving the prey.
Caster → Bat · keep Bat | An immediate shot only leaves a mark if the prey survives.
Vixen → Bat · keep Bat | Hit first and mark surviving targets for later steals.
Ritualist → Spore · keep Spore | The caster is dead. No living carrier can fire.
Keeper → Spore · keep Spore | A dead caster cannot take Shield. No creature arrives.
Apostate → Planter · keep Planter | Shield the caster. The creature arrives on absorption.
Victim → Planter · keep Planter | Arm the caster. The creature waits for the return.
Victim → Ritualist · keep Ritualist | Arm the caster and wait for its return before spending the returned body.
Spore → Victim · keep Victim | The new creature gets Rebirth. The original casualty stays down.
Famine → Director · keep Director | The shot waits for a Skeleton strike.
Director → Keeper · keep Keeper | The missile hits your own shield recipient first.
Zombie_Bat → Battle_Mage · keep Battle_Mage | The volley waits for a Skeleton strike.
Bat → Battle_Mage · keep Battle_Mage | The volley waits for a successful steal.
Wizard → Injector · keep Injector | An immediate shot infects on impact, even on a kill.
Injector → Caster · keep Caster | The shot waits for a Skeleton strike.
Caster → Custodian · keep Custodian | The missile hits your own shield recipient first.
Custodian → Spore · keep Spore | A dead caster cannot take Shield. No creature arrives.
Caster → Inciter · keep Inciter | Shoot the intended betrayer. It needs to survive to attack its neighbors.
Famine → Inciter · keep Inciter | The forced attack waits for a Skeleton strike.
Caster → Redirector · keep Redirector | Shoot the original target first. A lethal hit can prevent the exchange.
Leech → Redirector · keep Redirector | Wait for the steal before moving the prey.
Caster → Leech · keep Leech | An immediate shot only leaves a mark if the prey survives.
Ritualist → Leech · keep Leech | Sacrifice the caster and mark surviving shard targets.
Pit → Fruiter · keep Fruiter | Spend the caster itself. Each shard hit brings a creature.
Custodian → Fruiter · keep Fruiter | Shield the caster. The creature arrives on absorption.
Victim → Pit · keep Pit | Arm the caster and wait for its return before spending the returned body.
Pit → Spore · keep Spore | The caster is dead. No living carrier can fire.
Spore → Pathologist · keep Pathologist | The new creature gets Rebirth. The original casualty stays down.
Ritualist → Pathologist · keep Pathologist | Sacrifice Pathologist and return it once. The casualty stays down.
Zombie_Bat → Gaffer · keep Gaffer | The shot waits for a Skeleton strike.
Gaffer → Keeper · keep Keeper | The missile hits your own shield recipient first.
Famine → Enhancer · keep Enhancer | The shot waits for a Skeleton strike.
Enhancer → Keeper · keep Keeper | The missile hits your own shield recipient first.
Caster → Virus · keep Virus | An immediate shot infects on impact, even on a kill.
Virus → Vixen · keep Vixen | The volley waits for a Skeleton strike.
Director → Guardian · keep Guardian | The missile hits your own shield recipient first.
Virus → Guardian · keep Guardian | Infect your own ally. Its death can give the enemy a Skeleton.
Virus → Mesmerist · keep Mesmerist | The forced attack waits for a Skeleton strike.
Director → Mesmerist · keep Mesmerist | Shoot the intended betrayer. It needs to survive to attack its neighbors.
Caster → Hypnotist · keep Hypnotist | Shoot the original target first. A lethal hit can prevent the exchange.
Virus → Hypnotist · keep Hypnotist | The exchange waits for a Skeleton strike.
Caster → Gnat · keep Gnat | An immediate shot only leaves a mark if the prey survives.
Pit → Gnat · keep Gnat | Sacrifice the caster and mark surviving shard targets.
Spore → Sexton · keep Sexton | The creature gets the second life instead of the front fighter.
Sexton → Pit · keep Pit | Arm the caster and wait for its return before spending the returned body.
Sexton → Henchman · keep Henchman | Arm the caster and wait for its return before spending the returned body.
Virus → Henchman · keep Henchman | Self-targeting infects the caster and can give the enemy a Skeleton.
Famine → Ganger · keep Ganger | The shot waits for a Skeleton strike.
Ganger → Apostate · keep Apostate | The missile hits your own shield recipient first.
Director → Master · keep Master | An immediate shot infects on impact, even on a kill.
Master → Caster · keep Caster | The shot waits for a Skeleton strike.
Ritualist → Fungoid · keep Fungoid | Spend the caster itself. Each shard hit brings a creature.
Custodian → Fungoid · keep Fungoid | Shield the caster. The creature arrives on absorption.
Director → Bloodthinner · keep Bloodthinner | An immediate shot only leaves a mark if the prey survives.
Pit → Bloodthinner · keep Bloodthinner | Sacrifice the caster and mark surviving shard targets.
Virus → Balista · keep Balista | The volley waits for a Skeleton strike.
Leech → Balista · keep Balista | The volley waits for a successful steal.
Pit → Harvest · keep Harvest | The caster is dead. No living carrier can fire.
Custodian → Harvest · keep Harvest | A dead caster cannot take Shield. No creature arrives.
Harvest → Doctor · keep Doctor | The creature gets the second life instead of the front fighter.
Doctor → Pit · keep Pit | Arm the caster and wait for its return before spending the returned body.
