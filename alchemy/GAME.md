# Arena, the constellation game

The whole game in one page: shop, fight, run, content, bots. Maks asked for a complete build, a real gameplay video and a balance made for how it plays (makscee/games#193, 2026-12-28). **M** marks Maks's decisions. **A** marks agent choices: they are in the game, Maks has not approved them. An **M** never changes without asking.

## What it should feel like (M)
You are an alchemist. You see a part, imagine the chain it could join, and build towards it. In the fight one number runs through your chain and grows. Breaking the game is allowed, and any broken build can be beaten. Simple to do, deep to think about. Few words, icons and numbers.

## Second playtest title (M, 2027-01-02)

Maks via T3, “пусть герои падают сверху при выборе как в магазине”, “кнопка галерея должна быть между play и settings”, “настройки надо поменять попапом в центре экрана с затемнением фона”. He approved the playable version with “good, ship it, full send”.

Show the champion on the interactive field. Selecting a ladder row drops that team into place for inspection. Keep both corner buttons hidden until Play starts or resumes the run. Use the same gear on the title and in the game. The centered settings panel supersedes the earlier slide-out.

**A** · In the static playtest the eight highest floors from floor 3 up use their first recorded teams with Guest labels. These examples are independent of opponent selection. Inspecting a team does not choose a fight or change the saved run.

## Second playtest (M, 2026-12-29)

Maks, via T3, after playing the released 90. These changes supersede the corresponding earlier rules for this build.

- “Gold should not be preserver between rounds, and it should be 5-6-7-...-10”. Floor 1 starts at 5. Reset to 6, 7, 8, 9 and then 10 every shop. Selling gives one for this visit. Frozen offers still carry over. Mark the coins that a successful drop will spend during the drag.
- “it should not be possible to leave anyone on bench if there are free slots”. **A** · The first waiting unit joins the rear immediately, even during fusion. Cancel restores the original order on both rows. Only the units entering a fight earn battle credit.
- “change adjacent ally death to just ally death”. Listen for another ally dying anywhere. Keep Self, Source (killer) and Random Ally. The full effective max HP, the fixed Source and the ban on self-wake still apply.
- “we should show the final target on hover”. Distinguish allied and enemy targets, including inherited ones, and the incoming value from the trigger name. Separate a known unit from a random or conditional outcome.
- “sound and music sliders” in a slide-out at top right. “Unit gallery” and “restart run” in a slide-out at top left. “clicks on the empty field send a wave to the dots” using the existing sound library. Use Game-icons.net for missing icons.

[Second playtest mission](second-playtest/MISSION.md) · **A** · Candidate assignments, balance and presentation remain subject to testing.

### Cancelling a fusion (M, 2026-12-30)

Maks, via T3, “there should be a button to cancel fusion, I just added plague with no way to target anything but my allies, which broken my team”.

**A** · Keep the preview open even when both triggers match. The cross restores the shop as it was before the drop, including changes to the bench and any edits made during the preview. The check confirms the fusion. The player can still deliberately target an ally. This does not undo a confirmed fusion or a stack.

### Bolla (M, 2026-12-30)

Maks, via T3, “2 power, 10 HP, Grow +4. Opens at 4/12. Smaller stack bonus.” Use these numbers in the private 90. Battle Start supplies zero and Grow adds two power and two HP. A second Bolla stacked onto the first adds four levels, keeping the first unit's base stats and trigger. Folla keeps Damage Taken and Grow +3.

### Draws (M, 2026-12-30)

Maks, via T3, “Yes, on every floor. Advance without healing. Still beat the champion to win.” A draw keeps every heart and leaves banked lives for the next win. It counts as a fight for each participant. A draw at the top ends the run without adding a champion. Earlier builds and their recorded studies still charge a life for a draw.

### Bat and enemy HP (M, 2026-12-30)

Maks, via T3, “I feel like it should trigger by enemy getting hp, otherwise it's too hard to project value, it has no business getting triggered by a summon”. Bat keeps Siphon +5, aimed at the enemy gaining HP. Enemy Gains HP mirrors Ally Gains HP and uses the same event, full value, Same Target and Source. This adds a thirteenth trigger. A new body entering the fight is not an HP gain.

An enemy goes from 8/10 to 14/14. Bat hears 6, adds 5 and drains the 4 available above starting HP. The next ability receives 15. A heal from 4/10 to 10/10 also gives the trigger 6 but leaves no overheal to drain.

### Adjacent Ally Deals Damage (M, 2026-12-30)

Maks, via T3, “it shouldn't fail because the allies did do damage” and “Always hit a random enemy.” This replaces the earlier Same Target arrow on this trigger. Up chooses a random living enemy when the ability resolves, even if the last enemy hit survived. Left remains Source, the last allied attacker. Keep the full damage from adjacent allies in the batch, including killing blows. Only the first arrow changes. A child on Same Target still follows its parent’s first target.

If Bolla strikes for 4 and kills the front enemy, Saboteur still has 4 + 6 to use. Split Shot hits a random survivor for 5 and a second distinct survivor for 5 if available. The same arrow applies to Caster, Lightning, Whistleblower, Cursed, Rot, Harbinger and custom fusions.

### Roster and debuffs (M, 2026-12-30)

Maks, via T3, approved the [revised 90](second-playtest/frozen/second-90.json). “I think it's ok to have a "bad" hero to allow otherwise impossible combinations” and “variety is good and we will balance it from actual play eventually between seasons”. Keep King's Adjacent Ally Gains Shield → Break pairing. Only Paladins have this trigger and they cannot fuse with one another. King can spend his own protection, and needs another ability to use the value.

Maks chose “Both an ally and an enemy version, like HP” and “Nurse cleanses the recipient. Give a second House a retaliation against Source too.”

- **Ally Gains Debuff** hears the entire friendly row including the listener. **Enemy Gains Debuff** hears the other row. A unit's own ability still cannot wake it directly.
- Each fresh addition of Plague, Bomb, Expose or Siphoned Out supplies its full actual increase once. Applying 6 Plague to a unit with 4 gives each listener 6. A tick, detonation, consumed mark, removal or zero drain adds nothing. Siphon contributes only the living excess HP suppressed. Removing Siphoned Out still counts as gaining HP.
- Same Target is the unit that got the debuff. Source is the unit that applied it. Listeners keep the amount even if Cleanse resolves first. If Virus gives King 6 Plague, Nurse's +3 Cleanse uses 9 on King. A +6 missile aimed at Source uses 12 on Virus.

**A · Carriers.** Nurse is available on floor three. Director carries the return shot and Equalizer starts Ricochet +6 on a newly debuffed enemy from floor seven. Keep their existing levels, stats and Houses. The other 87 offers match the approved proposal. [Examples and checks](second-playtest/DEBUFFS.md)

### Playtest delivery (M, 2026-12-30)

Maks, via T3, “you can deploy the game, not just run it locally, at this stage you should always deploy it right away”. Deploy playable updates to the Arena site as part of the change and check the game and gallery there.

## Foundation for the next playable build (M, 2026-12-29)

Maks approved the first ten pillars together (via T3, “sounds good, I agree”) and answered “yes” to the eleventh on removable modifiers and effective max HP at death. He wants to invite players to break the game “not only by playing but with their ideas as well”. These decisions take precedence over the earlier experiments and the current build where they differ.

1. A unit has one trigger and up to three abilities, each a different colour.
2. Each qualifying trigger gets the full value of the event. Maks answered “yes” to giving up a trigger to preserve full value. Drop trigger multipliers, including halves and quarters.
3. One number travels down the chain. Each ability adds its level. Each branch gets the whole number once, even after an ability that hits several targets.
4. Triggers observe events. Abilities change things. Maks answered “yes” to triggers always being observers. If a unit with 20 Shield gains 10, each listener gets 10 and the unit keeps 30. Taking Shield would be an ability.
5. Trigger reach uses Self, Adjacent, Front and Any. Leave Opposite out (“agree, it is too hard to predict and track”).
6. A unit cannot directly wake itself through its own abilities (“for sure”). It can still target itself. If another unit gives it Shield, it can react by shielding itself. That second Shield can wake other units.
7. Both teams share ten activations per turn. Units can keep waking one another while there are activations left.
8. Team order determines relationships. Ability placement determines targeting.
9. Fusion combines abilities and keeps one trigger. Stacking increases only the matching ability's level.
10. Houses specialize. Players discover strategies by combining them.
11. In battle, stat changes are removable modifiers. Damage adds wounds and healing removes them. Death triggers use the unit's effective max HP with all active modifiers applied.

### Targeting and seasons (M, 2026-12-29)

- **Targets.** “front and random should be kept, as well as self, same target, and source”. Maks answered “yes” to directly targeting the summoner, healer or Shield giver through Source. When A shields B, Source points to A and Same Target to B. When A summons a Treant, Source points to A and Same Target to the Treant.
- **HP and Split Shot.** Maks said “definitely remove this one” about Most Hurt Ally and “agree” to both changes. Vitality keeps Same Target and Random Ally, the outputs agreed for both Heal and Vitality before combining them. Split Shot still hits two units. Remove its Second Target output. Same Target continues on the first unit.
- **Predictable triggers.** “we can't make every trigger unique in that sense, because they would be harder to intuitively plan with”. Triggers should share a few familiar arrangements of targets. Maks is comfortable with a few exceptions (“2-3 exceptions should be fine”).
- **Ability outputs.** “we should make them mostly similar but weaker abilities could have way better outputs, this would give reasons to take any ability”. A useful choice of targets for the next ability can be a reason to take a piece.
- **Break.** For the ability Maks described that “takes all the shield from target and turns into value”, he chose “add for sure”. Add the Shield actually taken to the incoming value along with the ability's level. If a target goes from 20 to 30 Shield, the trigger sees 10. Level 2 Break takes all 30 and passes 42 to the next ability. The trigger alone takes nothing.
- **Seasons.** Leave room to answer a dominant strategy with new content. Maks gave the example of “punishing any summons heavily if summons become best current strategy” and recalled that seasons “kept it alive”.

### Following a target through a chain (M, 2026-12-29)

Maks replied “agree with all the above” and “yes” to each of the three questions about Source, missing targets and Reanimate.

- **Source stays fixed** for the whole activation, across every fork. It points to whoever caused the event that woke this unit. Same Target follows the preceding action on that branch. If Spore shields a Treant and a listener puts Bomb on the Treant, the next ability can still reach Spore through Source. Each newly awakened unit has its own Source.
- **An unavailable target stops only that branch.** Skip the ability and everything hanging from it. The other branches continue. Never silently substitute a different unit. A death without a living killer leaves the Source branch unavailable.
- **Keep Reanimate** in the first pool in its current form. It brings the last fallen ally back at the rear, once per unit per fight. The revived ally can wake on its return because another unit brought it back. Dead units stay out of the general targeting vocabulary.

These are the agreed outputs for the next build. An output is an available place to attach an ability. Source can also appear further down the chain.

| Trigger | Outputs |
|---|---|
| Battle Start | Self, Random Ally, Random Enemy |
| Team-wide Summon, Shield, HP or power gain | Source, Same Target |
| Adjacent Ally Death | Self, Source (killer), Random Ally |
| Enemy Death | Self, Source (killer) |
| Any Death, if included | Source (killer) |

### Trigger choices for the first playtest (M, 2026-12-29)

- **Damage.** Maks answered “agree” to removing Front Enemy Takes Damage (Enemy Hurt) from the initial build. Keep Adjacent Ally Deals Damage.
- **Resources.** Maks answered “agree” to keeping all four resource triggers, keeping both Shield triggers exclusive to Paladins and using adjacency by default for allied Shield and power gains. Check whether the **recipient** is next to the listener when the gain happens. The giver can be anywhere. Enemy Shield and allied HP gain keep their team-wide reach.
- **Summons.** Maks answered “agree” to keeping both Ally Summoned and Enemy Summoned. Each hears the whole relevant team and gets the summon's full HP.
- **Deaths.** Maks answered “agree” to using “the fallen unit's max HP universally” and to “Enemy Death would simply hear an enemy dying”. All death triggers get the fallen unit's full effective max HP at death, including buffs and debuffs. Enemy Death no longer requires a kill by this unit or a neighbour. The rule against waking yourself through your own abilities still applies. The killer determines Source only. If there is no living killer, other branches still work.

**Incoming damage.** On separating reactions by attacker, Maks said “this would make displaying incoming damage more complex or lossy, last attacker is very simple in that sense”. His preference keeps the current grouping. When damage lands together, a survivor with Damage Taken reacts once to its full incoming total, including blocked damage. The last contributing hit sets Source. If A hits for 7 and B adds 2, the trigger gets 9 once with B as Source. The same final hit identifies the killer if the target dies.

**Open for discussion.** The seasonal roster remains open. Maks suggested a separate colour for both teams and “anyone gains Shield” with only that unit as the target. Agreeing on outputs does not add a card to the roster.

### Ability values and Houses (M, 2026-12-29)

- **Pass the full value by default.** On whether Split Shot should pass the whole number, Maks said “I feel like it should passing full value, it is simple to understand, we need to have a very convincing reason to do otherwise”. With 10 coming in, Split Shot at level 2 hits two units for 6 each and passes 12 to each following ability. A survivor hit only by that shot starts Damage Taken at 6. The split belongs to the effect. Each branch still carries the full 12.
- **Grow.** “this one should split the value between hp and pwr”. At 12, add 6 HP and 6 power and pass 12. HP gets an odd point.
- **Damage across Houses.** Maks wants to be able to fuse different damaging shots because keeping all of them together “kills variety”. Keep one ability per colour. In the [current gallery](gallery/about.json), Magic Missile, Split Shot and Ricochet are all Mages. For the next build they belong to Mages, Rogues and Robots respectively. The current gallery also places Plague in Death Knights, as in 2024, Bone Cannon and Bomb in Warlocks, and Heal and Vitality in Medics.

### Choosing abilities for the first playtest (M, 2026-12-29)

- **Strength** gives the full number as power. Maks answered “yes” to “I'd change Strength to give full power.” At 12, Strength adds 12 power and Grow adds 6 HP and 6 power. Both pass 12.
- **Three shots.** On allowing all three shots on one unit, Maks said “I think so” and “there should be a very specific reason to choose one over another, and split shot vs. magic missile doesn't provide that depth”. Aim for three different colours for Magic Missile, Split Shot and Ricochet. Split Shot in Warriors “doesn't quite match thematically”. Maks said “Rogues fit Split Shot better, even though they already have 2 abilities each is quite different”. Split Shot joins Expose and Rob in Rogues. A unit can carry only one of these three.
- **Ricochet (Robots).** Maks answered “yes” to starting at half damage, having suggested it “could lose half dmg on each jump”. At 16 the hits are 8, 4, 2 and 1 on four different enemies. Each following branch receives 16 once.
- **Bone Cannon (Warlocks).** Sacrifice the youngest other living ally. Maks said “bone cannon should target the youngest ally, so player doesn't have to think what "weakest" means”. Add that ally's remaining HP to the value, fire one shot for the total and pass that total on once. At 15 including the cannon's level, sacrificing an ally at 20/50 gives a 35 damage shot. A level 4 Magic Missile attached to it fires once for 39. Separately, an eligible death trigger gets 50, the fallen ally's effective max HP.
- **Youngest** means the last ally to enter the fight who is still alive, excluding the cannon’s owner. Maks chose “Surgeon. The team enters front to back, so I can choose by dragging.” In the opening order Fighter, cannon, Surgeon, the cannon takes Surgeon even if Fighter was bought last. Each summon or returning ally becomes youngest on entry, wherever it lands. If it dies, use the most recent other survivor.
- **Vitality.** “overheal is good but there must be a way to stack hp”. Maks replied “okay agree” to combining Heal and Vitality and “yes” to naming the combined ability Vitality. Restore missing HP first. Excess becomes overheal, a removable bonus to max HP. At 6/10, gaining 8 leaves the unit at 14/14. Another 8 brings it to 22/22.
- **Rob.** On Shield alone, “it can't depend on other house being in the game”. Maks answered “yes” to the original Rob stealing several bonuses simultaneously. Steal up to the ability's value from each bonus and give the stolen bonuses to the caster. At 8 against 12 Shield, 5 extra power and 20 unspent extra HP, take 8 Shield, 5 power and 8 HP. The chain passes 8 onward.
- **Siphon.** “it can't depend on summons only, it is the job of trigger”. Maks answered “agree” to taking the full remaining extra HP and “ok agree” to taking zero from a unit that started at 10 HP, grew to 30/30 and is now at 5/30. Only current HP above starting HP is available. At 22/30 with 10 starting HP, Siphon takes 12. With 8 arriving including its level, Maks chose “Pass 20 and let the player attach Vitality”. Siphon grants no automatic HP to its caster.
- **Removable HP debuff.** Maks said “it should take it via a debuff as well, just like additional hp works, so you can possibly remove that debuff to get more hp”. Siphon leaves the original HP bonus in place and applies a negative HP modifier. Removing that modifier gives the HP back.
- **Ally Gains HP.** Maks answered “yes” to removing Siphon's debuff activating Ally Gains HP. Each eligible listener gets the HP actually restored. If A removes the debuff from B, Source points to A and Same Target to B. The usual rule against waking yourself through your own abilities applies.

**Worked example.** The unit at 22/30 has 8 wounds. Siphon's −12 HP modifier leaves it at 10/18. After taking 4 more damage it has 12 wounds and sits at 6/18. Removing the modifier leaves those wounds intact, bringing it to 18/30. Ally Gains HP receives 12. If the unit dies with the debuff active, death triggers receive 18. If it dies after removal, they receive 30, assuming no further stat changes.

**Available bonuses and chain values (M, 2026-12-29).** Maks replied “agree with all” to the shared availability rule for Rob and Siphon, moving Ricochet to Robots and adding the sacrificed HP to Bone Cannon's value. This retires the old rule that repeated every ability following either shot.

**Order matters.** Rob can only take bonuses still available after losses and debuffs. Rob and Siphon both count only current HP above starting HP. Against a unit with 10 starting HP now at 30/30, Rob 8 followed by Siphon transfers 8 HP and adds 12 to the chain. In reverse order Siphon adds 20 and Rob finds 0 HP to steal.

### Houses for the first playtest (2026-12-29)

**M · Death.** Maks chose “Death, with Plague, as you suggested”. Death replaces the Death Knights name for this build. Reanimate moves from Paladins to Death. A unit can now use Reanimate followed by Shield on the returning ally. Plague and Reanimate need separate units.

**M · Names.** Maks said “call new abilities Cleanse and Break”.

**M · Paladins.** Maks chose “Yes, give Paladins both abilities”. Shield gives protection. Break takes all Shield from the target and adds it to the chain. They need separate units. Both Shield triggers remain exclusive to Paladins. If an enemy with 20 Shield shields itself for 8, Enemy Shielded gets 8 and both Source and Same Target point to that enemy. Level 2 Break removes all 28 and passes 38.

**M · Druids.** Maks chose “Keep Thorns in Druids and let players assemble the pair”. Summon Treant and Thorns share a colour. A second unit can hear Ally Summoned and put Thorns on the new Treant through Same Target.

**M · Medics.** Maks chose “Give Medics that second role in the first playtest” and answered “yes” to removing up to the ability's value from each debuff independently. A Medic can carry Vitality or Cleanse. At 8, Cleanse reduces Plague from 12 to 4, clears Bomb 5 and Expose 2, and reduces Siphoned Out from 20 to 12. The ally regains 8 HP, so each eligible Ally Gains HP listener gets 8. Cleanse passes 8 onward.

**Working roster.** 11 Houses and 18 abilities. The final column illustrates choices a player can make with the rules above. It adds no trigger restrictions or hero assignments.

| House | Abilities | What a player can build |
|---|---|---|
| Mages | Magic Missile | Concentrate a whole chain on one target. |
| Rogues | Expose, Rob, Split Shot | Choose between setting up a hit, stealing bonuses and hitting two targets. |
| Robots | Ricochet | Pick off several fragile enemies with the same shot. |
| Paladins | Shield, Break | Leave protection in place or spend it on another effect. Strip an enemy's Shield before the next hit. |
| Warriors | Strength | Give power to the front unit so each Strike starts bigger. |
| Medics | Vitality, Cleanse | Heal wounds and build up HP, or remove Siphon to restore suppressed HP. Both can wake Ally Gains HP. |
| Dragons | Grow | Let one recipient wake both HP and power listeners. |
| Vampires | Siphon | Convert extra HP into damage, healing or both through a fork. |
| Druids | Summon Treant, Thorns | Grow a front line and punish enemies for attacking it. |
| Warlocks | Bone Cannon, Bomb | Choose who dies for an immediate shot or put a delayed explosion on an enemy. |
| Death | Plague, Reanimate | Turn an infected enemy into a Skeleton or bring back a fallen ally. |

**A · Before assigning heroes.** The old offers need a target check. Enemy Death now points to Self or the killer. When an ally kills an enemy, the old Rat and Director would have to aim Plague or Split Shot at their own side. Protector's old Shield would help the enemy in the example above. Nurse and Detective use the removed Enemy Hurt trigger. No hero changes are implied by this review.

### First pool rulings (M, 2026-12-29)

Maks chose these worked examples via T3.

- **Adjacent Ally Deals Damage.** Two neighbours hit X for 7 and Y for 2 at once. “Once for 9. Source is the last attacker and Same Target is Y. If Y died, that branch stops.” The [30 December decision](#adjacent-ally-deals-damage-m-2026-12-30) replaces the upward arrow only.
- **Adjacent gains.** A distant unit gives a neighbour Shield or power. “Yes, offer Self, Source and Same Target for both adjacent triggers.”
- **Bone Cannon.** The incoming arrow aims the shot. A unit alone with 5 incoming, level 3 Bone Cannon and level 2 Missile has nobody to give up. “Keep the sacrifice required. Neither shot fires.”
- **Odd values.** “Give Grow’s odd point to HP. Ricochet hits 8, 4, 2, 1, stopping after 1.” Thus Grow 1 gives 1 HP and no power. Ricochet 15 rounds each half up and visits each enemy at most once.

### First pool mission (M, 2026-12-29)

Maks gave the following direction via T3.

> I think making this into actual content should be done automatically by agents through similar experiments. We need to provide enough accessibility for strategies, variety and balance, We've settled on all the pieces, now the actual content pool can be created automatically. We need way more heroes, names and visuals can be taken from original game, if there are obvious gaps they can be filled by agents. We need to create a healthy pool for initial game and verify it through simulations.
> I want you to prepare a mission for this to hand it off to a new thread. It should also consult Neon at every point that makes sense.

For this pool, agents may assemble and tune heroes, reuse original names and visuals and fill obvious gaps. The approved rules and pieces above still govern. The [mission brief](first-pool/MISSION.md) separates those decisions from proposed experiments and playtest targets.

### First pool release (M, 2026-12-29)

After the private study, Maks requested a public PR to main with the pool and all 97 earlier research commits. On [#1104](https://github.com/makscee/arena-of-ideas/pull/1104) he said “merge and deploy”. **A** · Host the recommended 90 and its matching tower. Keep 72 as the offline fallback and 37 as the default local build. Separate the new game's saves and gallery settings so the upgrade needs no data deletion.

### Content experiments, 2026-12-28

**M** on authoring content (Maks, via T3) — “players can come up with more and more houses, triggers and abilities, that are unique and weird and interesting.” A House is “Good at one thing”. “Keep what works”. A strategy “can be built piece by piece”. Leave room for “loops that go brr”.

**M** on forks — “fork works same as now, just no split of value”. For adjacent Shield the neighbour is “The one who gets it”. Where something can be taken from an existing unit, “Only what was added”. The word for extra HP is “overheal”.

**Earlier experiment** — “if one unit gains shield, and 2 adjacent listen to it's shield, they can take the shields at the same time, each getting full value”. The [study](../crates/arena_alchemy/theory/README.md) tested removing resources. The foundation above keeps the full value for both listeners and leaves the Shield in place.

**Research brief, 2026-12-28 (Maks, via T3)** — “test weird ideas for houses abilities and triggers as well, find what rules and limitations allow for bigger variety and deeper strategy possibilities”. Consult Neon. These are instructions for offline experiments. None of their outcomes is a new rule or an approved card.

**Next study, 2026-12-29 (Maks, via T3)** — “create a process that would test any potential new house/trigger/ability before entering it into the game so that the pool stays interesting and doesn't degrade over time”. “good, go” on testing this process and measuring the existing 37 heroes first. Only the simulator changes in those two phases.

**Expanded study, 2026-12-29 (Maks, via T3)** — “run the experiment overnight through all the phases”, then “stop the experiment for now”. The current 37 remain the default. The private test pool and its numbers are proposals.

## A unit (M)
One **trigger**, then **abilities** hanging off it and off each other. Power and HP. A colour per ability, so per hero.
- An ability sits on a **side** of its parent. The side decides whom it touches.
- **Fuse** two units that share no colour: power and HP add up, portraits combine, all abilities are kept, one of the two triggers is picked before the seal.
- A unit holds one ability per colour, at most **three** abilities (`max_abilities`, M, 2026-12-29).
- Abilities can be moved at any time.
- **Stack** (M: "any stacking is just increasing the level of ability"): drop a unit onto one that has the same ability. That ability gains the dropped unit's levels, and nothing else: no power, no HP (M, 2026-12-28: "+5 for stacking is too much"). Only single-ability units can be stacked onto another. Straight from the shop is fine.
- **Both units must have fought at least once before they fuse** (M, 2026-12-28: "fusing should never be allowed straight from the shop, both units should be in at least one battle"). An offer can never fuse.

## Sides (A, on Maks's "direction is mostly a suggestion")
Same place, same idea, so it can be learnt: **up** stays (this unit, or the same target), **right** goes to them, **left** goes to ours. **Down is gone.** Three sides at most.

**Current build only.** The tables below describe the playable 37. They preserve the old trigger values, outputs and targeting behaviour for reference. The foundation above governs the next build.

| Trigger | When, and the number | Up | Right | Left |
|---|---|---|---|---|
| Battle Start `start` | the fight begins, 0 | self | front foe | random ally |
| Strike `strike` | it strikes, **all** its power (M: "strike trigger should not have been balanced down") | self | the foe it struck | – |
| Damage Dealt `dealt` | **a neighbour's** damage lands on them, **a quarter** of it, blocked part included | self | the foe hit | random ally |
| Enemy Hurt `ehurt` | **their front unit** is hit by anyone but this unit, and lives, **a quarter** of the hits | self | that foe | random ally |
| Damage Taken `taken` | it is hit and lives, **half** the hit, blocked part included (M liked "a block can start an answer") | self | the attacker | – |
| Ally Summon `asummon` | another unit summons for us, **all** its HP | self | front foe | the new ally |
| Enemy Summon `esummon` | they summon, **a quarter** of its HP | self | the new foe | random ally |
| Ally Death `adeath` | **a neighbour** dies, **half** its max HP | self | the killer | random ally |
| Enemy Death `edeath` | **this unit or a neighbour** kills a foe, **all** of the last hit | self | random foe | random ally |
| Ally Shielded `ashield` | another unit shields one of ours, **all** the Shield. Paladins only | self | front foe | that ally |
| Ally Healed `ahp` | another unit gives one of ours HP, **all** of it | self | front foe | that ally |
| Ally Empowered `apower` | another unit gives one of ours power, **all** of it | self | front foe | that ally |
| Enemy Shielded `eshield` | a foe gains Shield, **all** the Shield. Paladins only | self | that foe | random ally |

**Earlier tuning, superseded 2026-12-29.** Maks had suggested “a multiplier on triggers [...] frequent triggers halving the value”. The current build rounds fractions up (`mult`). Earlier versions tried Ally Empowered at ×3, which made power out of power. The next build uses full event value throughout.

**A trigger can belong to a House** (M, 2026-12-28: "shield triggers should not be used by heroes of other than Paladins, the House that has shield should be the one that has that trigger, and the trigger should have that color too"). `colour` in the data: only heroes of that colour have it, and it wears the colour everywhere. So far the two shield triggers. A fused unit can still pick it from its Paladin.

**Triggers that listen to a part of the field** (M, 2026-12-28, “remake many triggers to be more specialized”). The current build uses `where` with `any`, `near` (the units right before and behind this one), `front` (their first unit) and `kill` (this unit or a neighbour struck the last blow). A neighbour is counted on the field at that moment, so an ally that dies or joins changes who is next to whom. Which triggers got which, and Enemy Hurt with its name, are **A**. Enemy Hurt wants the front unit alive (**A**). Without that two of them kept each other going and won 84% against mixed teams. The opposite unit fired 0.2 times a fight, because most hits land in front. Damage Dealt listens to neighbours in place of its old once-a-turn limit. Bone Cannon's own victim does not wake the unit that gave it up. The current screens show the multiplier on the trigger itself. See [BALANCE.md](BALANCE.md) for the numbers.

Maks approved the last four names on 2026-12-28.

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

Plague's Skeleton is the real game's rule (2024), lost in the experiment. Bomb is Maks's note of 27 December. A unit touched by a "same" side on an enemy keeps hitting that enemy, on an ally keeps helping it.

## The number (M)
For the next build, add the ability's level to the incoming value. Add any amount the ability explicitly converts into value. Each connected branch receives the result once. A later trigger can still wake the unit again within the shared turn budget. Nothing goes past 1e9.

**Current build only, superseded 2026-12-29.** The playable 37 still use `a × c`. Ricochet moves `a` into the repeat count `c`. Bone Cannon multiplies `c` by the HP sacrificed.

## A turn (M)
1. Turn 1 only: Battle Start triggers queue, front to back, sides alternating, and act before anyone strikes.
2. Both front units strike with the power they have now. Strike triggers queue.
3. Queued units act one at a time. Each costs **1 of 10 triggers, shared by both teams**. What they do can queue more units on both sides.
4. The queue is empty or the budget is spent: all waiting damage lands together. Shield soaks first.
5. Deaths, then hurt, dealt and death triggers queue. Back to 3 while there is budget.
6. End of turn: Plague lands. It wakes only death triggers, with what is left of the budget.
- **A, fatigue:** from turn 7, every unit loses 5% of its max HP at the end of the turn, then 10%, 15% and so on. Shield does not help. It wakes nobody but death triggers. Every fight ends.
- Up to 7 units on a side. A summon with no room makes the newest summoned ally bigger instead by the same power and HP.
- In the current build, Random Ally selects another ally or this unit when it is alone.
- For simulation only, off in the game: `unit_triggers_per_turn`. Maks wants loops, the shared budget is the one guardrail.
- Exactly the event log of `crates/arena_alchemy/EVENTS.md`, plus `fatigue`.

## The run (M: tower, floors, lives; numbers are A until tuned)
- Climb a tower of 10 floors. One shop, then one fight per floor against a team that a real run left on that floor. Advance after a win, draw or loss while lives and floors remain.
- 4 lives. Only a defeat costs one. At 0 the run is over. Reaching floor 5 and floor 10 banks a life. The next win gives a lost one back, never more than 4 (M).
- Floor 10 is the champion. Beat it and **your team becomes the champion of floor 11** for the next run (kept in the browser when it allows storage).
- **Shop:** 4 gold on floor 1, enough for one hero (M), then 6, 6 and 7 a floor. Unspent gold stays. A hero costs 3, a stack straight from the shop 2 (M). Reroll 1. Sell 1. Freeze is free. 3 offers, 4 from floor 2, 5 from floor 4 (A). Five places in the team. **A bench** (M: "kinda want to have a couple bench slots") of two slots (**A**), there only while the team is full (M: "bench should appear next to regular slots only when team is filled") or while someone sits on it. The second slot opens when the first is taken (**A**): whoever waits there is ours, can be bought there, stacked, fused, rebuilt and sold, but does not fight, so it does not earn the fight it needs before it can fuse. The same offers stay after a purchase, the bought one leaves a gap.
- Tiers open on floors 1, 3, 5 and 7 (M). Every open hero is equally likely.
- **The next enemy stays hidden** until the fight starts, on every floor (M, 2026-12-28: "previewing next enemy breaks gameplay significantly"). Nothing in the shop hints at it. **A:** the champion is hidden too.

## Heroes
37, with existing names and portraits only (M). Stats, triggers, sides, abilities and levels are **A**, tuned as `BALANCE.md` tells. They live in `crates/arena_alchemy/content.json`. The gallery shows them all, by tier, with who wakes whom: `/heroes` on the site, or `alchemy/out/gallery.html`.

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
- **Real choices:** rerolling, stacking, fusing and going wide each are the best move often enough to matter (none under 10%).
- **No dull way to win:** one giant, only big numbers, never fusing, never stacking and one pair by heart all do clearly worse than free play.
- **Building matters:** moving abilities or picking the other trigger changes win chance by 10 points or more in at least half of the fused units.
- **No dead parts:** every hero appears in winning teams, no hero is in more than 35% of them. No first-floor hero does nothing.
- **A fair climb:** a careless bot reaches floor 4 to 6, a careful one floor 7 to 9, a skilled one clears 30 to 50%.
- **A good show:** fights last 2 to 6 turns, under 3% draws. The biggest hit grows from about 5 on floor 1 to hundreds by floor 10, sometimes thousands. Before floor 5 fewer than 5% of fights end on turn 1. From floor 5 the budget runs out in 10 to 40% of the turns, so competing for it is real.

If a target needs it, change numbers first, then heroes, then what an ability does. Keep Maks's names. Never add damage that spills over to the next enemy.

## Code
- `crates/arena_alchemy`: all rules in plain Rust, no engine: `content` (data in `content.json`), `unit` (building), `fight`, `run`, `tower`, `bot`. Integers only, one seeded generator, same seed same result everywhere.
- `game/src/alchemy`: the screens. They call the crate directly. No JavaScript rules.
- All words in one file. Names and lines about half of the lab's length.

## First public season · [mission 203](https://github.com/makscee/games/issues/203) (M, 2026-12-30)

Maks, via T3. These decisions apply to the shared game. The existing local game and its saves remain separate.

- “basically our first goal is to have a game people want to come back to”
- “Play and claim as a guest. Naming and linking stay optional.” “Discord first, email code as fallback, and restore Telegram.”
- “Just invite people into Discord for now.”
- “Have Keeper protect Bolla.” This is the first-run test at local seed 4954.
- “champions and bosses are the exception, they are always visible” including their teams. Ordinary opponents remain hidden until commitment. If the holder changes, “Keep my shop and team. Show the change and let me choose again.”
- “Everyone can experiment locally and copy their work.”
- “The run is archived at 8. Past fights still replay. Start fresh in the new season.”
- “★ Approve v3 and start nine strict tasks. One final PR. No live changes or #1105 merge.”

The [approved split](https://github.com/makscee/games/issues/203#issuecomment-8229221638) keeps the 90, shop and combat. Clearing guest storage loses unlinked access. Holders defend until beaten or season end. Each crown win adds a floor defended by the winning team. Start shared runs on the server. Keep tests, experiments and imported saves outside real play and counts. Originally, count only consenting visits with first-party random IDs (superseded for the rehearsal below). After 30 days keep anonymous totals only.

**Shared tower (M, approved v3, 2026-12-30)** · Ten seeded floors. Player teams enter on floor 1. Climb only on 1–2. From 3 below the summit, climb or challenge. A challenge ends the run regardless of the result. Only a win takes the title. The winning lineup on 10 defends 11. The winning lineup on 11 defends 12. The board shows current floor holders only.

**Separate playtest (M, 2026-12-30)** · “★ Prepare the separate update for review only.” [Games #213](https://github.com/makscee/games/issues/213) owns that work.

**Build host (M, 2026-12-30)** · “the work should be done on m4, it should be available for picking up cards now, make sure the following threads that do work and specifically compile the game work on m4 and not m1”

**First run (M, 2026-12-30)** · The [original Discord invitation](https://github.com/makscee/arena-of-ideas/blob/aaa319acf7fc1eed930d97959b9982d439a948b6/src/plugins/title.rs#L56-L62) is independent of signing in.

**History and replays (M, approved v3, 2026-12-30)** · “Edit the full starting setup and rerun from the start.” Share a fight anyone can watch and try without signing in. Keep both lineups in order, the seed, result and matching rules, engine and content. Local changes never affect progress, titles, the original fight or measurement.

**Local replay editor (M, 2026-12-31)** · “it should allow editing any part of the battle by tap, we should have a common way of displaying a list of options” and “editor should allow breaking the rules of the game, like adding more than 3 abilities to a unit or placing same color abilities”. Maks approved the branching prototype with “actual constellation with editing directions of each ability”. These choices apply only to local starting positions.

**Work order (M, 2026-12-30)** · “★ Start #210 replay editor and #208 phone prep now. Keep recovery after analytics.”

**Proposal (A)** · The early playtest could include measurement, a Discord invitation and help if ready. A release needs separate approval.

## Private records and measurement rehearsal (M, 2026-12-31)

Maks, via T3 on games #206, for disposable fixtures only. “Include a private My stats view with runs, best floor, fight record, titles, defenses and hero records.” This season and career summaries stay with the profile. “Approve server-only measurement and the 30-day detail limit.” No analytics prompt. “Use Rust, Node and SQLite on one host. Measure write delays and storage before scaling.” No live collection or deployment.

**A** · Credit a hero once per attacking fight in which it was fielded, including its part in a fusion. Keep title defenses separate from attacking fights. A draw holds the title. Record server transitions without inferring local gestures or time spent looking at the screen.

## Practice and board Help (M, 2026-12-31)

Maks, via T3 on [#208](https://github.com/makscee/games/issues/208), “★ Approve the six challenges and current-board Help for implementation.” The approved design uses Pearl, Flint and Slate only in practice. Buy, Formation, Targeting, Stacking, Fusion and Chains are independent puzzles. Check each off after the move achieves its goal. Keep completion on the device, separate from the run. Help points at the current board on request. No release.

The two fusion partners have both fought and share Battle Start. Keep both abilities and one trigger. In Chains, Shield +4 before Strength +2 gives 4 Shield and 6 power. Reordering gives 2 power and 6 Shield. Practice ends at the relevant event. Leave the regular roster, economy, opponents and tower alone.

## Puzzle battles (M, 2027-01-02)

Maks, via T3 on [#216](https://github.com/makscee/games/issues/216), “Give only the pieces needed. The player has to arrange them to win.” “Every puzzle must have just one winning final arrangement.” “Show the fixed puzzle enemy from the start.” These battles supersede the opening-event exercises in the second playtest. Ordinary tower opponents stay hidden.

“It has to be untied from concrete heroes, but abilities should be used.” “Players should see the full list of puzzles and how much they haven't completed.” Cover each ability and discovered interactions, especially surprising ones. “We will rebalance things and some puzzles may stop working, so we need an automatic way to verify them.”

**First puzzle (M)** · “it should be just buying 2 units from the shop and placing them in one working order, maybe death trigger should be on one of the units that shoots the enemy, make enemy have 10 hp and both units on the left only 1 attack, but death trigger fires for 8 damage”.

**A** · The front unit is 1/4. The 1/5 behind it has Ally Death → Magic Missile +4 at the killer. Against 4/10, the front unit trades its life for one damage. Its 4 max HP supplies the other four points of the shot. The survivor strikes for the final point and keeps 1 HP. The reverse order and either solo unit lose.

**A** · Use the game menu and device-local progress. The opening, ability and interaction shops let players buy and rearrange fixed pieces. The four guided lessons restrict edits to the relevant shop move. Use one fixed combat seed. Check every allowed final setup including incomplete purchases. All alternatives must lose outright. The initial interaction list follows the 25 existing [combat checks](second-playtest/seek.md#success-criteria). [Adding and checking puzzles](puzzles/README.md).

### Native puzzle battles (M, 2027-01-02)

Maks, via T3 on [#217](https://github.com/makscee/games/issues/217), “build actual puzzles menu that would fit the current style of the game, all puzzles should run actual shop, completing should mark the puzzle and bring back the puzzle menu
puzzles should have a button on title screen, and make sure there's a way to get back to title screen from anywhere
form a mission for this, let Neon review and approve everything on certain stages”.

“★ Approve all three stages and start”. First play the opening battle through the real shop, then open all 48 battles, then extend the return to Title across the game. Keep the tower separate and resume it on Play.
