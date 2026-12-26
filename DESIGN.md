# The First Battle

Would you root for a creature because it has one extra point of health?
Make the exchange worth watching again before introducing abilities or strategy.

For unit design, combat and progression, start with the
[rebuild decisions](#rebuild-decisions). The sandbox below is the first
playable slice.

## Authorship · 2026-12-18

[Maks places the dots. AI draws the lines.](AGENTS.md) Keep faithful ports
intact. Review returning units against the rebuild rules. For new designs and
changes, start from Maks’s own concrete example. Agents handle implementation
and verification.

## The walk · 2026-12-16

Open the browser preview or start the native app. Choose **Edit → Plain duel
→ Done** for this original test. Fight two creatures with
3 power and 3 health each. Both strike and both die. Change just one creature's
health to 4 and replay. It survives on 1. Run both cases on desktop and in a
cold browser after each stage. Swap sides to check for an accidental first hit.

## What decides the result

Rust resolves a strike from one snapshot of the front pair. Each deals its
power to the other, even if it dies in that exchange. Apply both losses before
removing either creature. Survivors keep their remaining health when the next
opponent steps up. Playback presents the result. Frame rate, animation settings,
pause and seeking cannot change it.

Bevy runs the same battle on native desktop and WebAssembly with WebGL2.
Start with a single real procedural shader on both. Check cold loading,
rendering and frame pacing before expanding the art. Each unit has an
invisible circular contact area. The art can extend past it, leave its
centre empty or consist of disconnected pieces. Use that same area to
locate the unit for stats and hover, whatever the art looks like.

## What a unit can look like

Build the visual from abstract pieces. A few straight marks orbiting an
empty centre make a complete unit. So does a jelly with a blinking eye.
Both use the same editor.

Start with flat, still geometry. A circle has a clean edge and a solid fill.
Its definition implies no face, rim, gloss, glow or movement. Add colour,
surface effects and motion where the composition calls for them. A single
mark can glow while its neighbours stay flat. Removing the effect restores
the original mark. A visible circle is a drawing choice.

## Build in order

1. **Foundation.** Start and replay the walk with two presets. Provide a
   playable preview and native launch instructions.
2. **Unit visuals.** [Visual Lab](VISUAL_LAB.md) opens the expression
   editor directly. Type, paste, or build by clicking functions and dragging
   numbers. The sandbox and lab share the shader renderer.
3. **Battlefield.** Two opposing horizontal teams of one to five float in
   black space. Adapt spacing and framing so the front pair always touches
   at the centre of the screen, even for uneven teams, stacked rows or a
   resize during the strike. Give each unit its own two corners. Place yellow
   power at the lower left and red health at the lower right, with a clear
   gap to the next unit's numbers. Reveal detail on hover. Leave out persistent names,
   scenery, frames, decorative panels and cards. Try duels and full teams
   with Maks before tuning the strike.
4. **The strike.** Tune anticipation, acceleration, simultaneous contact,
   hitstop, recoil, damage feedback, sound, death and the next arrival.
   Change timing, easing and weight during replay. Give the default strike
   more force. Let the front pair draw back, accelerate sharply into the
   centre, compress and hold for a beat, then recoil. The hit should still
   read with sound off, even when the front pair starts close together.
   Play Maks's original 2024 Arena strike (`insert_main.ogg`) once at
   contact for the pair. Keep the attack of the recording clear of the
   other cues. Maks accepted the strike with the settings below.
5. **Battle sandbox.** Arrange units, change stats, start, pause, replay,
   scrub, adjust speed, save and load setups, and hide controls. Try 1v1
   through 5v5 and send the 1 HP survivor into a second opponent. Maks
   accepts the complete build before it merges.

## Strike settings for the sandbox

Use the settings from Maks's final playtest for the opening battle.
Reset in Tune restores this strike while preserving the player's sound
and loop choices.

| Setting | Value | Easing |
| --- | ---: | --- |
| Weight | 1.45× | |
| Anticipation | 0.30 s | |
| Lunge | 0.12 s | Expo in |
| Hitstop | 0.20 s | |
| Recoil | 0.10 s | Expo out |
| Death | 0.50 s | |
| Step up | 0.10 s | Smooth |

Start with sound on at 0.75 and Loop checked. Wait for Start before
playing. Loop repeats the whole battle after the result, so the survivor
gets to face the next opponent before the teams reset.

### Battle animation · 2026-12-19

Maks wants battles to resemble Arena 1.8.2, with room to improve readability.
Keep the rebuild’s death animation because he prefers its recoil and ember
dissolve. The original red particles stay in the reference build. The animation
language can be simpler than the old one.

In a plain 3/3 mirror both units die together. At the default 0.50 s death
duration their badges start fading 0.15 s into the dissolve and finish at
0.36 s. With a reserve, its step starts at 0.375 s. Scrubbing back restores
the same poses without replaying the sounds. These timings describe playback
only. A unit at zero HP has already lost its After Strike reaction.

**Readability playtest · 2026-12-19.** Maks found the effect curves too fast
and the automatic paused Wave breakdown distracting. Keep the same picture
on pause. Show the details of a unit’s reactions on hover. In Missiles,
Caster announces Magic Missile while Hypnotist still has 2 HP. Weakness
and the missile land together. The opposing Caster responds in the next
wave. The cast lead and slower trails are playback experiments. Combat
still resolves each wave from one snapshot.

## Boundaries

Keep the preview separate from production. The sandbox leaves fusion,
shops, progression, the tower, accounts, multiplayer, backend, Steam
and a full player creation editor for another time. The old tabletop remains available
at `pre-rebuild-84`. The print tools and balance experiments stand alone.

## Expression editor · 2026-12-18

Maks builds a unit by manipulating functions in readable text. His first
walk starts with Circle, wraps it in Translate, gives x a sine of Time,
scales the amplitude, then wraps the result in Repeat and sets y to Index.
Add is a shortcut for combining independent visuals. Typing and picking
use the same fuzzy search. The [walkthrough](VISUAL_LAB.md) covers both mouse and keyboard. The presentation
is provisional. The Units menu loads editable 2024 expressions.
The owner supplies `UnitColor` independently of the expression text.

## Development milestones

Work in batches that Maks can judge in one session. Carry each through
implementation, comparison with the originals, fixes and retesting.
Keep going across individual units and routine technical decisions. When a
reference is missing or a creative choice belongs to Maks, isolate that
case, continue independent work and bundle the open questions. Preserve the
working editor. Revisit its design when a concrete editing task exposes a problem.

1. **Editable originals.** All 101 of 101 visuals from Arena 1.8.2
   (`aaa319acf`) are imported into the Units picker, including gradients,
   layered shapes, 2024 simplex FBM noise, seeded variation, curves and
   context-dependent expressions. Use the
   [import report](VISUAL_LAB.md#reproducing-the-import) to verify parity
   against the 2024 RON sources after any change.
2. **First battle with original units.** As soon as both chosen visuals
   are supported, use them in the updated duel. The full catalog can wait.
   Keep the gameplay plan and original art separate. Compare the action at
   normal speed, paused and on replay, including the hit and death states.
3. **Cause and effect.** Trace one complete chain from trigger through
   target to consequence in the same battle. Review the whole exchange
   with Maks before expanding to simultaneous chains. Use his references
   for any new visual cues.

## Rebuild decisions

Starting rules from Maks’s December 16, 2026 design discussion and its
“Arena of Ideas · Rebuild decisions” notes, recovered December 18
([games#100](https://github.com/makscee/games/issues/100)). The first
battle mission covered only the sandbox. These decisions also apply when
discussing features that the sandbox does not implement yet.

Start simple. Play one change at a time and revisit it when play shows what
we lose. A possible edge case belongs in a playtest before it becomes a rule.

### Strike and triggers

1. **The front pair strikes first.** Both hits use the same snapshot. Apply
   both losses, determine deaths and collect events before any ability fires.
   No Battle Start or Before Strike, even on selected strikes.
2. **After Strike** requires survival. This is the only strike trigger.
   A fighter that dies still deals its blow but earns no After Strike reaction.
   A separate death reaction is possible. There is no interchangeable
   version that also fires on the fatal blow.
3. **React to something that happened.** No automatic every-turn casts or
   periodic variants in the starting pool. The only exception is the enemy-only
   [starter Ghost](#local-tower-playtest). Count actual exchanges separately
   from turns. How an effect such as Doom counts down remains open.
4. **Test each selectable trigger against the others.** Hold target and
   effect fixed. Show an event where only A fires and another where only B
   fires. If either is impossible, the pair fails. For example, Any Death
   would always cover Ally Death. Different heroes may share a trigger.
   Fusion makes this comparison important because the player can swap parts.

**Fighter** gained Strength before striking in 1.8.2 (`aaa319acf`).
In the rebuild Fighter gains Strength on Self after surviving the strike.
The first hit uses starting power. Only a later hit can benefit from the
gain. See the [Tier 1 roster review](#tier-1-roster-review).

### Reactions and pacing

Resolve reactions in simultaneous waves. Every reaction in a wave sees the
same starting board. Apply their combined impact before checking deaths.
Consequences feed the next wave. Once reactions settle, close gaps and
continue with surviving health. Neither position nor animation gives priority.

**Check both orientations.** A fighter with at least 4 maximum HP survives
at 1 HP. Healing for 3 and taking 2 damage in the same wave leaves it at
2 HP on either side. A fighter killed by the strike never qualified for
After Strike. These numbers test resolution, without committing any hero.

Keep both strong fighters and elaborate chains viable. Grow numbers slowly
so one point matters. Root for another swing. Surviving several hits should
be unusual even late in a run. Watch whether changing power or position
changes the result and whether healing, shields or repeated summons reward
stalling. A long, earned chain should be easy to follow from the strike
through each unit’s contribution.

**Fatigue · 2026-12-19.** Return the 2024 end-of-turn fatigue rule
(`aaa319acf:assets/ron/_.global_settings.ron` `fatigue_start: 20` and
`aaa319acf:src/plugins/battle.rs:216`). At the end of any turn `turn > 20`
(1-indexed; Turn 21 is the first fatigue turn) where both sides still have at
least one living unit after the strike and its reaction waves settle, apply
`dmg = (turn - 20)²` (`1, 4, 9, 16, 25, …`) simultaneously to every living unit
on both sides. Fatigue passes through the standard damage path (`Shield`
absorbs it, `Expose` adds to it, `Petrify` triggers on `> 0` wounds) with no
unit attacker (`Caster` unassigned): `Damage Received`, `Death`, `Ally Death`
and `Enemy Death` still react in subsequent simultaneous waves, while
`Damage Dealt`, `Thorns` and `Target::Caster` do not attribute fatigue to a
unit, and fatigue deaths are not flagged as shared kills.

**Reason.** Quadratic fatigue ends 0-power deadlocks and linear shield/sustain
loops deterministically with exact 0% seat-swap asymmetry, without imposing a
minimum power of 1 (which would nullify Weakness against 1-power heroes) or
aborting battles early on an unchanged board. A 256-strike cutoff remains only
as an emergency guard.

- **Worked example — `Syren` 0-power standoff:** `Caster (1/1)` ahead of
  `Syren (1/2)` on both sides. On Turn 1 both Casters die, each Syren weakens
  the opposing Syren to `0/2`, and both step up. Turns 2–20 exchange 0-damage
  strikes. At the end of Turn 21 (`f = 1`), Fatigue deals `1` damage to both
  (`0/1` each). At the end of Turn 22 (`f = 2`), Fatigue deals `4` damage to
  both, killing both simultaneously for a Draw. If Left’s Syren starts at
  `1/6` (`0/6` vs `0/2`), Turn 21 leaves `0/5` vs `0/1` and Turn 22 kills Right
  while Left survives on `0/1` and wins.
- **Worked example — `Spore` `0/3` Treant mirror:** Two `Spore (1/5)` units
  trade on Turn 5 and each summons a `0/3` Treant with `Thorns 3`. Turns 6–20
  deal 0 strike damage. At the end of Turn 21 (`f = 1`), Fatigue deals `1`
  damage to both Treants (`0/2` each); `Thorns` does not retaliate because
  Fatigue has no unit attacker. At the end of Turn 22 (`f = 2`), Fatigue deals
  `4` damage to both, ending the mirror cleanly in a Draw.

**Reaction loops · 2026-12-20** ([games#142](https://github.com/makscee/games/issues/142)).
Block a reaction only when the same unit has already reacted on the path
that caused this event. A strike starts fresh. Striking, being targeted or
receiving damage does not spend a reaction. If A reacts and B answers, the
effect on A lands, but A cannot answer it again. The same applies to a
direct self-debuff, Thorns and summons. A shared death is one event with
all contributing paths. Fatigue starts a fresh set of reactions.

Keep separate events and [duplicate components](#fusion-and-tiers). In
**Missiles** (press **4**), Cursed falls and the right Prepper goes from
2 to 3 HP. The left Caster kills Hypnotist. The right Caster retaliates
and kills the left Caster. That death did not come from Prepper, so it
gains another HP and reaches **4** before the next strike. This preserves
the payoff for building a chain while stopping feedback loops. The earlier
web game's additional once-per-chain limit would have left it at 3.

**Open** — the full set of event triggers, limits on the size of a wave
and how to show simultaneous reactions. The engine's emergency caps are
safeguards, independent of the reaction rule.

### Summons

Start with up to five units per side in one line. Combat summons can take
the line beyond five. The target selector controls placement, including
after fusion. Use positions from the triggering event, before gaps close.

- Each target gets one summon immediately in front of it, on its own side.
  Self protects the summoner. Targeting an enemy gives the enemy the summon.
- A dying target leaves its position to the summon. For example, if the
  middle unit in a line of three dies, its replacement stays in the middle.
- Test multiple targets in one wave. A summon cannot lead back to the
  same summoner’s reaction on its own path. Ordering several summons at
  the same position remains open.

### Component balance

**Direction agreed December 18, 2026** ([games#101](https://github.com/makscee/games/issues/101)).
Review the pool together. Keep simple heroes. Give each unfused hero a job
in some team or matchup. Keep reasons to welcome an early-tier hero late
in a run.

- Keep triggers situational at every tier. Use short names such as
  **After Strike** and explain survival once in the rules. A higher tier cannot
  excuse a trigger that strictly covers another.
- Allow some direct upgrades in target coverage or effect strength at higher
  tiers. Consider how hard they are to obtain and fuse. Check whether a
  player still has a reason to choose the alternatives once they own both.
- Compare trigger frequency, target coverage and precision, effect strength
  and scaling, and the body’s power and health. Check the combinations that
  fusion makes possible as well as the original heroes.

### Triggers and targets

**Agreed** ([games#108](https://github.com/makscee/games/issues/108)).
Review the trigger and target pools together before assigning heroes or
balancing stats. Reuse a selector wherever its meaning holds. For each
pair, say which unit it selects, whether that unit can be missing or dying,
and when the event supplies no such role. Leave incompatible pairs legal.

**Before committing a fusion** ([games#110](https://github.com/makscee/games/issues/110)),
players need to recognize the target component by name and tell who each
trigger would select. A name tied to one example can make a valid pairing
look incompatible. Check whether a player can distinguish a change of
recipient from a pairing that has no target.

**Contextual selectors** ([games#111](https://github.com/makscee/games/issues/111),
[games#112](https://github.com/makscee/games/issues/112)). Keep two stable
names when swapping or combining triggers. **Trigger Target** selects the
unit the event happened to. **Caster** selects the unit that caused the
event. Resolve each role separately for each trigger so a player can see
who receives the effect before fusing.

| Event | Trigger Target | Caster |
|---|---|---|
| After Strike | Opponent just struck | Self |
| Death | Self | Killer |
| Ally Death | Fallen ally | Killer |
| Enemy Death | Fallen enemy | Killer |
| Ally Summon | Summoned ally | Summoner |
| Enemy Summon | Summoned enemy | Summoner |
| Damage Received | Self | Attacker |
| Damage Dealt | Victim | Self |
| Status Received | Self | Status source |

These mappings are agreed. See the [Tier 1 pool](#tier-1-pool) for the
opening selection. Later additions still need the
[trigger comparison](#strike-and-triggers).
Caster means the killer on all three death events. Remove Killer
from lists of separate fusion components.

- **After Strike** belongs to each surviving striker. If both A and B
  survive, A’s reaction has A as Caster and B as Trigger Target. B’s
  reaction reverses those roles. A fatal hit still lands, but the fallen
  striker gets no After Strike reaction.
- **Ally Death** can use Trigger Target to summon in the fallen ally’s
  position or Caster to retaliate against the killer. When a new unit
  appears, the summon event has its own pair of roles. In the 2024 game,
  Gaffer shot the summoned enemy and Ganger shot the summoner.
- **Open** — how to attribute a death when several sources deal lethal
  damage together. Position and playback order cannot decide it.

**Positional selectors** ([games#113](https://github.com/makscee/games/issues/113))
always skip dead units. Read the living lineup in order at the start of
each wave, even while gaps are visible. Front, last and adjacent positions
all follow this rule. If nobody qualifies, the selector finds no target.
Contextual selectors keep the identities from their event, including a
fallen unit’s position for [summons](#summons).

**Check a simultaneous replacement.** Fighter, Pleader and Apostate stand
in that order from the front. Fighter dies. In the same wave, Apostate
shields Front Ally and another reaction summons at the fallen ally’s
position via Trigger Target. Pleader gets the shield. The summon takes
Fighter’s place and is Front Ally for the next wave. Reversing the
animation order must give the same result.

**Random targeting** ([games#114](https://github.com/makscee/games/issues/114)).
Keep randomness in combat for the surprise and the chance to reach a unit
sheltered between the front and back. When reviewing the pool, check how
a player can threaten a support unit in the middle of a line of five.
Front Enemy and Last Enemy alone cannot reach it while both ends hold.

In 1.8.2, Rot’s Random Enemy could pick any one enemy. Vixen picked up to
two distinct enemies. Only the single-target version fits the Tier 1
limit. Random Enemy is available from Tier 1.

**Stat-based targeting** ([games#115](https://github.com/makscee/games/issues/115))
belongs in later tiers. Even a selector that picks just one unit by a
stat is outside Tier 1. It lets players aim at a specific threat regardless
of position. For example, with enemy health of 3, 5 and 2 from front to
back, Trimmer’s original Highest HP Enemy selector picks the middle unit.
Random Enemy can reach it but cannot guarantee the hit. The example
illustrates the selector only. Exact selectors, tie handling, heroes and
unlock floors remain open.

### Fusion and tiers

**Agreed December 18, 2026** ([games#102](https://github.com/makscee/games/issues/102)).
Keep the 2024 fusion choice. Of trigger, target and effect, combine exactly
one from both parents. Take one remaining component from each parent.
That gives six choices before accounting for identical parts. A player
cannot take both single components from the same parent.

**Provisional stat inheritance · 2026-12-19** ([games#131](https://github.com/makscee/games/issues/131)).
Start with the 2024 fusion stat rule from `aaa319acf:server/src/fused_unit.rs`:
a fused unit takes `max(power)` and `max(health)` of its parents, while keeping
the 2024 XP/level hooks (`add_xp`, `add_lvl`) available for future shop work.
Revisit stat inheritance after playtesting the fused battles.

**Effect source** ([games#123](https://github.com/makscee/games/issues/123)).
The same formula applies when both effects have the same name. Fusion
never compares their strengths. Combining effects keeps both copies at
their respective values. Otherwise the chosen parent supplies the effect.

For example, combine Syren’s and Cursed’s targets. Choosing Syren’s
Ally Death requires Cursed’s Weakness. Choosing Cursed’s Death requires
Syren’s Weakness. If the surviving front enemy kills an ally in the first
case, Front Enemy and Caster both select it. Cursed’s effect applies twice
because both selectors resolve. This works at any strength.

**Duplicates stack freely** ([games#106](https://github.com/makscee/games/issues/106)).
Keep both copies when combining identical components. Each matching
trigger fires, each selector applies separately and each copy of an effect
resolves. This lets a player specialize by collecting the same part again.

For example, Coach and Custodian both react to an ally summon and target
the summoned unit. Combining their triggers can apply Strength twice to
one new ally. Combining their selectors can also apply Strength twice.
Combining their effects gives the ally Strength and Shield. Count separate
applications when reviewing interactions, even if the stat totals match.

**Targeting** ([games#104](https://github.com/makscee/games/issues/104)).
Every hero supplies three meaningful, independently interchangeable parts.
The trigger determines when to act. The target selector alone chooses who
is affected. The effect determines what happens to those targets. Self is
a real selector. An empty target slot or an effect that picks its own
recipients breaks this rule.

Check the hero and the house ability it calls. Swap the selector while
holding the trigger and effect fixed. In 1.8.2 Battle Mage chose three
random enemies independently inside the effect. Adding a selector for two
enemies could run all three rolls twice. Inciter’s Betray chose the last
attacker’s neighbors inside the ability. Both need review. For summons,
the selector also controls [side and placement](#summons).

**Compatibility** ([games#105](https://github.com/makscee/games/issues/105)).
Allow players to combine parts even when a pairing can never produce a
useful result. Recognizing which combinations work is part of the strategy.
Selectors may depend on the event. When a selector finds no target, its
effect does nothing for that event. Keep the fusion legal.

For example, combine Ally Death and Enemy Summon with Caster and Magic
Missile. The death reaction targets the killer. The summon reaction
targets the summoner. Changing the selector to Trigger Target would
instead select the fallen ally and the summoned enemy. Finding a unit
does not guarantee that the effect will help the player.

**Fusion example.** In 1.8.2 (`aaa319acf`), at level one Vixen applied 2 Weakness
to two random enemies and Hag applied 1 to all enemies. Combining their
triggers lets the player take Hag’s reach and Vixen’s stronger effect.
A tradeoff visible on separate heroes can disappear in fusion. Check what
combinations become available each time a tier opens. The example uses
historical heroes and values. Their rebuild versions remain open.

Replace rarity with tiers. **Each tier has a starting floor**
([games#103](https://github.com/makscee/games/issues/103)). Units from
that tier can first appear in the shop on that floor of the player’s run.
Growing the shared tower lets players climb farther. It never makes a tier
available on an earlier floor. Review each new tier alongside the earlier
components it can combine with. The old rarity labels do not assign tiers.

### Tier 1 pool

**Agreed** ([games#116](https://github.com/makscee/games/issues/116),
[games#118](https://github.com/makscee/games/issues/118),
[games#119](https://github.com/makscee/games/issues/119)).

- **Triggers** — After Strike, Death, Ally Death, Enemy Death.
- **Targets** — Self, Trigger Target, Caster, Front Ally, Front Enemy, Random Enemy.
- **Effects** — Strength, Vitality, Shield, Magic Missile, Weakness, Expose,
  Decay, Amnesia.

The four triggers and six selectors give 24 pairings before choosing an
effect. Some point to the same unit in a particular situation. For example,
After Strike with Trigger Target keeps the opponent just struck. Front
Enemy can reach the next living opponent if the first one fell. Keep both
choices through fusion.

Enemy Death enters with Prepper. Compare After Strike and Enemy Death
with Self and Vitality held fixed. If both fronts survive, only After
Strike fires. If an ally kills an enemy while the owner waits behind
the front, only Enemy Death fires. A surviving striker that kills its
opponent can satisfy both. A friendly loss alone triggers neither.

**Stat bonuses** ([games#117](https://github.com/makscee/games/issues/117)).
Tier 1 offers Strength (increase power) and Vitality (increase HP) as
separate effects. Players can get both bonuses early by combining effects
in fusion. That fusion cannot also combine triggers or targets. Blessing
enters in a later tier and gives both bonuses in a single component.

At one charge each, Strength and Vitality together give the same stat
increase as one charge of Blessing. Keep the two effects distinct when
reviewing status interactions. In 1.8.2 the pair applied two statuses,
while Blessing applied one. This example does not set balance values.

**Single targets** ([games#107](https://github.com/makscee/games/issues/107)).
Each unfused hero affects at most one target per activation. Keep the
opening varied through trigger choices, who gets targeted and what the
effect does. Check that the opening offers different plans on its own.
Leave summon, damage and status reactions, last-position targeting,
multi-target selectors and stat-based targeting for later tiers.

Review the maximum reach of a selector. Vixen’s two random enemies and
Sanctifier’s adjacent allies can each reach two units, even if a particular
formation gives them only one. Neither original selector fits Tier 1.
The existing fusion rule still allows a player to combine two selectors.

### Tier 1 roster review

**Approved for the first balance pass** ([games#119](https://github.com/makscee/games/issues/119),
[games#120](https://github.com/makscee/games/issues/120),
[games#121](https://github.com/makscee/games/issues/121)). These nine
heroes cover all four triggers, six selectors and eight effects.

**First balance pass** ([games#124](https://github.com/makscee/games/issues/124)).
Use these base values per activation. The starting stats are provisional
([games#126](https://github.com/makscee/games/issues/126), December 19).
Maks delegated the first estimates so battle work can start. Give the
four After Strike heroes enough HP to survive 3 power. Cursed can die
against 3/3 and leave a living killer. Prepper can grow from the back.
Caster trades health for power and remains vulnerable to Decay.

| Hero | Power/HP | Trigger | Target | Effect |
|---|---|---|---|---|
| Fighter | 2/5 | After Strike | Self | Strength 1 (+1 power) |
| Prepper | 3/2 | Enemy Death | Self | Vitality 1 (+1 HP) |
| Syren | 3/3 | Ally Death | Front Enemy | Weakness 1 (−1 power) |
| Sensor | 2/4 | After Strike | Trigger Target | Expose 1 (+1 damage taken per hit) |
| Hypnotist | 3/4 | After Strike | Trigger Target | Amnesia 1 (remove one charge from each status, positive and negative) |
| Rot | 1/5 | After Strike | Random Enemy | Decay 1 (−1 HP) |
| Caster | 4/1 | Ally Death | Caster | Magic Missile (2 damage) |
| Apostate | 3/3 | Ally Death | Front Ally | Shield 1 (absorb 1 damage) |
| Cursed | 2/3 | Death | Caster | Weakness 2 (−2 power) |

**Playable sandbox** ([games#128](https://github.com/makscee/games/issues/128)).
Open on **All heroes** and choose **Start** to test all nine in a 5v5.
Maks wants to switch between complete battles without assembling teams
([games#129](https://github.com/makscee/games/issues/129)). Use the
[battle presets](README.md#try-the-nine-tier-1-heroes) to play a specific
interaction. Every preset fills even the inactive slots with heroes so
increasing team size keeps the battle playable.
Select a unit’s name in Edit to change its hero. The first row is the
front. Hover a unit to inspect its ability and active charges. Reroll
changes the seed. Save, import, replay and seeking keep it. **Reset teams**
restores All heroes. The original **Plain duel** is available in Edit.

Cursed falls to Hypnotist, leaving Hypnotist at 2 HP. In the first wave,
Cursed weakens Hypnotist, Caster’s missile kills it and the opposing
Prepper gains Vitality. That second death grants the left Prepper
Vitality in the next wave. Both sides advance after it settles. Labels
such as L2 refer to the original lineup slot throughout the exchange.

**Playtest assumptions only.** Damage uses the starting Shield and
Expose. Amnesia strips existing charges, including both buffs and debuffs.
New charges survive that wave. Decay changes HP directly. Power can reach
zero; end-of-turn [fatigue](#reactions-and-pacing) after Turn 20 resolves
0-power standoffs and sustain loops, with a safety cutoff of 256 strikes as an
emergency guard. When multiple owners share a kill the sandbox flags it and
leaves Caster unassigned. Other death reactions still run. Power limits and
shared attribution remain open. Keep these guards separate from approved rules
when adding heroes.

**Weakness.** Syren can react to several allied deaths. Cursed acts on
its own death, so test one extra point in place of its original five
charges. Each value belongs to the effect. Use the same
[fusion formula](#fusion-and-tiers) for both.

**Syren** ([games#120](https://github.com/makscee/games/issues/120))
originally weakened the opponent before striking. In the rebuild, when
an ally dies, Syren weakens the first living enemy. If a missile from the
back line kills the ally, the front enemy still takes Weakness. If both
fronts fall together, Syren targets the next living enemy. If the enemy
line is empty, the effect has no target.

**Prepper.** The original gave the front ally Vitality at Battle Start,
scaled by ally count. The new trigger and target replace that opening
cast. Drop the multiplier because Enemy Death can repeat while Prepper
waits behind the front. Two enemies falling while Prepper lives give it
+2 HP in total, regardless of how many allies remain.

**Starting scale** ([games#122](https://github.com/makscee/games/issues/122),
[games#125](https://github.com/makscee/games/issues/125)).
Use 3 power / 3 HP as the reference. For the first balance pass, give an
ordinary Tier 1 hero **5–7 total points of power plus HP**. Vary the total
and the split to suit the hero’s role and ability. Revisit these estimates
after playing with the abilities.

Equal totals leave both fresh fronts with the same HP after an unmodified
opening strike, so they survive or fall together. Varying totals gives
Cursed and Caster chances to retaliate against a living killer. For
example, 2/4 and 4/2 trade. Against 4/3 instead, the 2/4 falls and the
killer survives at 4/1.

**Opening test for Caster.** The surviving killer has at most the difference
between the starting totals left in HP. With 5–7 points, that is at most
2 HP. A lone Magic Missile therefore finishes any such killer. Check the
limit with 2/3 against 3/4. The 3/4 has 2 HP left when the missile hits.
This assumes a fresh pair, an unmodified strike and no other reactions
affecting survival. Later exchanges can play out differently.

Check survival and targeting separately. Against 3/3, a 3/3 trades, a
3/4 survives at 1 HP with its opponent dead, and a 2/4 leaves both units
at 1 HP. The last two qualify for After Strike. Only the last still has
a living opponent for Sensor’s Expose or Hypnotist’s Amnesia. Trigger
Target stays with the unit struck even when another enemy steps up.
Use these matchups to test proposed stats.

**Deferred balancing** ([games#127](https://github.com/makscee/games/issues/127)).
As new content arrives, use battle simulations to automate most balance
work and support stat adjustments during play. The first pass uses hand
estimates. When to apply updates and how to preserve replays remain open.

**Historical comparison** (`aaa319acf`, base stats only).
Seven heroes start at 1 power. Fighter and Rot start at 0. All four
After Strike heroes survive first contact against any of the nine.
Check whether an extra point of health can change who gets to activate.

Try Caster (1/1) ahead of Syren (1/2) on both sides. Both Casters die.
With one charge of Weakness per Syren and power allowed to reach zero,
both survivors become 0/2. Neither can cause the next death by striking.
A minimum power of 1 would also make Weakness ineffective against every
unbuffed hero at these numbers. End-of-turn
[fatigue](#reactions-and-pacing) after Turn 20 now resolves this standoff on
Turns 21–22 (1 damage, then 4 damage) while keeping 0 power legal. Power
limits remain open.

### Tier progression

**Provisional · 2026-12-19** ([games#131](https://github.com/makscee/games/issues/131)) —
explore five tiers using simulation-guided tiering and stat tuning alongside a
minimal-adjustment 2024 port. Port only 2024 heroes that fit the rebuild rules
directly (Bucket A) or with an obvious minimal adaptation (Bucket B, with every
change logged). Defer any hero requiring larger rework—internal target picking,
periodic timers, covering triggers or custom economy mechanics—to a separate
Bucket C list for Maks rather than rewriting it silently.

**Spore returns · 2026-12-20** ([games#142](https://github.com/makscee/games/issues/142)).
Maks chose to bring Spore back now that fatigue ends the Treant mirror.
In 1.8.2 the 1/1 Druid summoned a 0/3 Treant with Thorns 3 on BeforeDeath
without a selector. Use Death → Self → Summon Treant with the same token.
The Treant replaces Spore in its slot. Trial stats and tier assignments
are delegated for playtesting. Start Spore at 1/5 in Tier 2 (floor 3).
This brings the playable pool to 40 heroes across five tiers (9/9/8/7/7).

**Content review · 2026-12-21 (93-hero playtest pool, 8 held).** Maks reviewed
all 101 original 1.8.2 (`aaa319acf`) heroes and approved expanding the playable
pool from 40 to **93 heroes** (36 retain their components, 4 change, 53 added),
keeping **8 held** for later and preserving all 101 original hero and 17 house
sources in `game/assets/data/audit_2024.json` as historical evidence. The nine
Tier 1 heroes remain unchanged. Where these decisions conflict with earlier
December 16–18 rebuild rules, the December 21 decisions explicitly update them:

- **Four changes to the 40-hero baseline:** `Hag` (`Death · All Allies and
  Enemies · Weakness`), `Ruin` (`Death · All Allies and Enemies · Decay`),
  `Pathologist` (`Ally Death · Two Damaged Allies · Mend`), and `Leech`
  (`After Strike · Trigger Target · Siphon`). Moving `Leech` (and adding
  `Injector`) to `After Strike` lets fully shielded blows still drain or infect
  a living opponent and leaves `Damage Dealt` without a planned supplier.
- **Explicit exceptions to trigger coverage (updates *Strike and triggers* #4):**
  `First Ally Death` and `Every Third Ally Death` are narrower than `Ally Death`;
  `First Enemy Death` is narrower than `Enemy Death`; `Any Death` (excluding
  the owner's own death, as in 2024) covers both side-specific death triggers
  so `Scavenger` grows twice on a front-pair trade while surviving in reserve.
  All remain available in fusion. `First Ally Death` and `First Enemy Death`
  fire once per trigger copy; if the first qualifying wave has multiple deaths,
  pick one with seeded randomness keeping fallen unit and killer together (so
  `Harbinger` applies 5 Doom once even when two allies fall together).
  `Every Third Ally Death` counts individual losses including separate losses in
  one wave (`Sexton` replaces the 3rd, 6th, … fallen ally with a Guardian Angel).
  Continue testing all other selectable trigger pairs both ways with target and
  effect fixed.
- **Periodic turns (updates *Strike and triggers* #3):** Eight heroes (`Famine`,
  `Plague_Doctor`, `Surgeon`, `Bolla`, `Booster`, `Gardener`, `Gnat`, `Wizard`)
  use `Every 3 Turns`, firing for living units including reserves on turns 3, 6,
  9, … with no offset timer. Turn resolution order: (1) front-pair strike and
  reaction waves, (2) `Every 3 Turns` periodic casts and their reaction waves,
  (3) surviving old timed status charges (`Plague` and `Doom`) and their
  reaction waves, (4) starter Ghost growth, (5) Turn 21+ fatigue.
- **Timed statuses (`Plague` and `Doom`):** New `Plague` and `Doom` charges
  first tick on the following turn regardless of when they arrived. `Plague`
  (polarity −1) deals turn-end damage equal to eligible old charges; dying with
  any `Plague` summons one ordinary 1/4 `Skeleton` at the front of the opposite
  side. `Doom` (neutral, polarity 0) adds 5 charges additively (`4 + 5 = 9`) and
  remembers the casting side; expiring at 1 old charge kills the bearer directly
  and summons a 10/10 `Doomguard` at the front of the casting side. Earlier
  death yields no `Doomguard`. Cross-side front placement is an explicit
  exception to normal selector-driven summon placement.
  - *Worked example — Plague Doctor & Famine on Turn 3:* A 1 HP `Fighter` with 1
    old `Plague` survives Turn 3 if `Plague_Doctor` removes 1 `Plague` during
    Turn 3's `Every 3 Turns` step before statuses tick. `Famine`'s newly applied
    Turn 3 `Plague` first hurts at the end of Turn 4.
  - *Worked example — Doom timing:* `Harbinger` applies 5 `Doom` on Turn 3
    (new, no Turn 3 tick). It ticks down at the end of Turns 4 (`4`), 5 (`3`),
    6 (`2`), 7 (`1`), and expires at the end of Turn 8, killing the bearer and
    summoning a 10/10 `Doomguard` at the front of `Harbinger`'s side.
- **Selectors (removes `All Allies` and `All Enemies`):** Remove `All Allies`
  and `All Enemies` from the selectable pool so team-wide effects carry a real
  cost via `All Allies and Enemies` (including the owner when alive); keep
  `Lilith`'s `All Other Units` exclusion of herself. Add `Last Ally`, `Last
  Enemy`, `Both Fronts`, `Random Adjacent Ally`, `Two Damaged Allies` (up to 2
  distinct living wounded allies including owner), `Three Random Enemies
  (repeats)` (`Battle_Mage` draws 3 times with replacement so `A, A, B` applies
  twice to `A`), `Highest Max HP Enemy` (`Trimmer`: a wounded 2/8 beats a
  healthy 6/6), `Highest Power Enemy` (`Balancer`: current power), status-filter
  selectors (`Random Ally with Plague`, `Random Enemy with Expose/Weakness/Decay`,
  `Random Ally with Blessing`, `All Shielded Units`, `All Units with Vitality`).
- **Ritual and Full Copy:** Resolve at most one victim (`Ritual`) or one copied
  unit (`Full Copy`) per owner per wave: take the first listed eligible living
  target or first draw within a trigger firing, and break genuine simultaneous
  ties with seeded randomness while preserving other fused effects on all their
  targets. `Ritual` kills the living caster and victim directly and places one
  10/10 `Doomguard` on the victim's side at the victim's position. `Full Copy`
  reads the wave-start target's stats, wounds, level, active status charges
  (setting each `> 0` source status without clearing unrelated statuses, as in
  2024), and battle-local ability while preserving side, position, and stable
  slot identity; mutual copies see each other's pre-copy state.
- **Ability triggers (`Ally uses <Ability>`):** Eight heroes (`Digger`, `Wane`,
  `Wither`, `Divinity`, `Balista`, `Physician`, `Rod`, `Distractor`) react to
  an ally casting a matching named ability. Each matching allied cast creates
  one event per effect copy before target selection, even if no target exists
  (`Vixen` hitting two enemies triggers `Wane` once; two independent casts
  trigger it twice). Its `Caster` is the ability user and it has no `Trigger
  Target`. Status ticks are not new casts; the normal causal loop rule applies.
- **Specific effects and summon ties:** `Betray` (`Deceptor`, `Inciter`,
  `Mesmerist`) is an agreed exception to selector-only targeting: the selected
  unit deals its current power as damage to its own living adjacent allies.
  `Crusader` counts living enemies at wave start (`4` enemies → `4` Blessing per
  application, including after fusion). `Fungoid` keeps its 4-summon maximum
  per effect copy, sharing the fallen target's position like `Planter` and
  `Sexton`. When multiple summons (e.g. `Victim` and `Fungoid`) enter the same
  gap in one wave, resolve their ordering with seeded randomness.
- **Held for later (8 heroes):** `Guardian`, `King`, and `Keeper` stay out as a
  group; `Enhancer`, `Fruiter`, `Master`, and `Bloodthinner` await a concrete
  example of a team upgrade with an interchangeable fusion target; `Harvest`
  stays out with its one-time turn-5 timer and triple summon.
- **Playtest assumptions (distinct from approved rules):** Stats, tiers (Tiers
  2–5), and effect strengths for the 84 non-Tier-1 heroes are provisional and
  simulation-tuned for playtesting. Tied stat selectors, simultaneous third
  losses for `Sexton`, simultaneous opposing-side `Doom` applications, and
  competing `Ritual` claims on the same victim use seat-swap-symmetric seeded
  randomness until playtesting exposes a rule choice for Maks.

**Open** — the final tier count, unit assignments, stat inheritance and
effect scaling. The [local playtest](#local-tower-playtest) sets provisional
starting floors, shop odds, prices and fusion eligibility. Check shop timing
and duplicate availability before adding tier-specific fusion restrictions.

### The run

Fusion is central. The opening shop should suggest a plan and leave room
for unexpected interactions mid-run. The role of player creation remains open.

- One growing tower per season. Save the final board, reset the tower and
  change the pool between seasons. A mature run should take 30–60 minutes.
- One shop per floor. An ordinary loss costs one life. Advance after either
  result if still alive. No extra shop for losing.
- Players can climb or challenge a particular floor boss. A boss or champion
  challenge ends the run in one fight, win or lose. Victory claims the floor.
- Beat the champion on floor 20 and the exact winning team defends floor 21.
  No victory shop, mirror fight or extra preparation. The next challenger
  gets one more shop. That tradeoff preserves the team that earned the win.

Watch whether extra preparation against a known champion makes victory
routine, whether early bosses reward restarting and how long a mature climb
takes. Leave fixes for playtesting.

### Local tower playtest

**Maks, December 19, 2026.** Start a Run from the sandbox. Keep the 2024
Normal layout from `aaa319acf` with offers above the team, stats and battle
actions on the right, and Left / Result / Right in the fusion dialog.
Keep the next opponent hidden until battle. Only the Crown shows the
champion outside combat. One local season lasts while the app stays open.

- Start with four lives. Draws count as losses. Reaching floors 5, 10, 15
  and so on banks one recovery. Spend one on a later ordinary win below
  four lives. For example, lose on 4 with four lives, enter 5 with three
  lives and a recovery, win there and enter 6 with four lives.
- Use the 2024 income and slot curves with floor 1 as the opening shop.
  Start with 5 G and three offers. Add 1 to both every three floors, up
  to 7 G income and six offers. Keep unspent gold and frozen offers.
  Reroll freely with an empty team on floor 1. Start with two free rolls,
  gain one per floor and pay 1 G per extra roll. When the team has units,
  each new roll of slot one draws only from their houses.
- **Playtest prices and tiers.** Every hero costs 3 G and sells for 1 G.
  Tiers open on floors 1, 3, 5, 7 and 9 of this run. Give each eligible
  hero equal weight and draw with replacement. This lets 5 G buy a hero
  and stack a duplicate in the opening shop. The simulator also found
  that buying for team size and buying duplicates stayed competitive.
- Shop stacks cost 2 G. A team stack consumes the source instead. Each
  adds 1 XP. A single hero accepts its own duplicate. A fusion accepts
  a single from any parent house. Leveling spends the current level in
  XP and gives +1/+1. Fuse for free when each parent's level exceeds its
  base count. Two level-2 singles can fuse. Their two-base result needs
  level 3 to fuse again. Keep the original six choices and XP transfer.
  New buys go to the front. Only the first five units enter battle.
- **Starter Ghost exception.** Preserve the 2024 start with one, two and
  three Ghosts. Each starts at 0/1. After the strike and all reactions,
  each living Ghost gains +1/+1, including reserves. If Fighter kills
  the first Ghost, the second strikes next at 1/2. This keeps the original
  growing challenge without adding a turn trigger to the fusion pool.
  Ghost never appears in offers.
- The initial champion defends floor 3. A win there makes the submitted
  lineup champion on 4. A later climb uses the three starter encounters,
  then draws from previous teams submitted on that floor. Challenge a
  lower boss instead to claim its floor. Either challenge ends the run.
  Keep exact pre-combat stats, XP, fusion components and order.
- **No Boss Battle on starter Ghosts · 2026-12-22.** Starter Ghost floors
  (floors 1–3) have no claimable floor boss, matching 2024
  `aaa319acf:server/src/arena.rs::update_boss`. Only floor 3 acts as the
  initial `Final Battle` when `height == 3`; once floor 4 exists, floors
  1–3 are climb-only warmups and `Boss Battle` is available exclusively on
  real claimed floors (`4..height`).
- **Pre-seeded development tower · 2026-12-22.** Local Run mode boots into
  a Floor-20 tower embedded from `game/assets/data/seed_tower.json` (with
  an `Empty Tower` / `Seeded Tower` switch in the rail and Crown modal to
  start a fresh 3-Ghost tower). Regenerate after any balance or economy
  change with `cargo run --release --locked -p arena --bin seed_tower -- --height 20 --runs 280 --out game/assets/data/seed_tower.json`.
  Bots play full strength with no artificial skill handicapping across
  eight structural strategies (`Vanguard`, `Martyr`, `Swarm`, `Hexer`,
  `Affliction`, `Catalyst`, `HyperFuse`, `TempoPivot`) using live combat
  rollouts against the growing tower, printing per-strategy viability and
  hero coverage so balance or script gaps surface immediately.

**Economy experiment.** Run `cargo run --locked -p arena --bin shop_sim -- 256`
and repeat with `-- 512 10000` for fresh seeds. Compare 24 combinations
of price, unlock interval and weighting. One bot fills the line first,
the other prioritizes stacks. Both fuse when eligible, choose a random
legal recipe and continue through all 20 shops regardless of losses.
The selected economy gave the first bot 51.6% of points in the sweep and
52.6% on fresh seeds, counting ties and stalls as half for this comparison.
Median first fusion was floor 2 versus floor 5 at 4 G with the same unlocks.
The bots never sell, freeze or plan combos. Use these results to compare
drafts. Survival rates and final balance still need playtesting.

### Normal shop UI and unit cards · 2026-12-20

**Maks, December 20, 2026.** Approved the hybrid 2024/2025 Normal shop UI
and unit card presentation for local Run mode:

- **2024 layout and mechanics.** Offers sit above the team in right-to-left
  order so the Family Slot (offer 0) and Front (logical team slot 0) stay on
  the right. Desktop places run info, shop odds and battle actions in a right
  rail; phone collapses stats and battle actions into a compact top strip
  with horizontally swipeable offer and team rows anchored at the right.
  Offer slots stay fixed in place when bought (showing a dashed `Sold`
  placeholder). Reordering supports insertion drag with an arrow on desktop
  and explicit `← Back` / `Front →` controls inside Inspection for touch.
  Only the first five units fight (reserves are marked in red). Offering a
  shop stack when only one team unit matches stacks immediately; multiple
  matches prompt the player to pick the recipient.
- **2025 card framing and typography.** Use Merriweather headings, Sometype
  Mono body and bold labels, solid dark text backing (`#151515` shells,
  `#1A1A1A` titles, `#101010` ability blocks, `#080808` inspection cards)
  and priced buttons (`Buy 3g`, `Stack 2g`, `Sell +1g`, `Reroll`). Offers
  display full Trigger / Target / Effect rows with colored vertical bars
  and separate lines for repeated components; owned team cards stay compact
  and reveal full stats, XP, houses, fusibility, definitions and trigger →
  target mappings on hover peek (desktop) or tap/click inspection.
- **Composed portraits and 2024 multicolor fused names.** Portraits compose
  all parent animated shader visuals together with 2024 multicolor split
  names (`aaa319acf:src/plugins/unit.rs`), keeping corner stats (underlined
  gold PWR lower left, white/red HP lower right) and Arabic level upper left.
- **Colored Roman tiers I–V (display only).** Show each unit’s current tier
  (never legacy rarity) as an upper-right Roman numeral badge in Merriweather
  with a matching portrait ring and shop-odds color: `I` silver `#B0BEC5`,
  `II` green `#64DD17`, `III` blue `#0277BD`, `IV` purple `#AB47BC`, `V`
  orange `#F57C00`. Fused portraits use the highest parent tier on the ring
  and badge while inspection and fusion cards list each parent’s tier beside
  its house.
- **Fusion dialog and visibility.** Keep the 3-column Left / Result / Right
  fusion modal with aligned Trigger / Target / Effect selectors across all
  six legal combinations, Swap, Cancel, Accept, and live trigger → target
  resolution previews flagging legal no-ops. Opponents (including bosses)
  stay hidden until battle; only the Crown modal reveals the current
  champion outside combat.

### Battle readability, 2025 status/stat pills & hover cards · 2026-12-22

**Maks, December 22, 2026.** Improved in-battle readability and brought back
his Figma/2025 `TagWidget` two-tone pill design (`a57f4ea45:client/src/ui/widgets/tag.rs`)
for both battle statuses and unit card stats:

- **Resting-slot floating battle texts.** Anchor every battle floating text to
  its unit’s resting slot rank at spawn time rather than live strike lunge or
  recoil coordinates, so front-unit exchanges stay steady and separated.
- **Distinct bold visual categories.** Load `SometypeMono-Bold` across all
  battles (Sandbox and Run): damage and heal numbers render as large bold
  outlined arcade numbers (`-2`, `+2`) that snap in immediately on impact;
  status gains/losses render as solid-fill 2025 two-tone pills (`[Weakness | +2]`);
  ability casts render as understated dark-backed `cast Name` badges with a
  thin left accent strip so casts and status gains are never confused.
- **Under-unit 2-letter status bars.** Display every unit’s active battle
  statuses directly beneath its PWR/HP orbs using the 2025 two-tone pill
  (`St`, `Vi`, `Sh`, `Bl`, `Gr`, `Th`, `Si`, `We`, `Ex`, `De`, `Pe`, `So`,
  `Pl`, `Do` with stack counts on dark right cells), clearing orb stretch
  during hitstop and fading cleanly on death.
- **2025 stat pills on unit cards & battle hover cards.** Replace flat stat
  text in unit detail cards (Shop hover peek, Inspect, Fusion, and Battle)
  with 2025 `TagWidget` pills (`[Pwr | N]`, `[Hp | N]`, `[Lvl | N]`,
  `[Xp | x/y]`). Hovering a unit (or its status bar) during battle now opens
  the full unit inspection card beside the unit with live stats, active status
  pills, ability rows, effect + status definitions, and paused wave reaction
  details instead of placeholder corner text.

### Online Build 1 (`arena.makscee.ru`) · 2026-12-23

**Maks, December 23, 2026.** Approved the architecture and initial presentation
for the first shareable online web build hosted at `arena.makscee.ru`:

- **Guest-first with required username + Telegram login.** Players enter a
  chosen username before starting their first run (saved in an `HttpOnly`
  session cookie so reloads resume automatically). Linking or logging in with
  Telegram via `@arenaofideas_bot` deep-link confirmation (`t.me/arenaofideas_bot?start=<code>`
  with `[Yes]` / `[No]` in Telegram) protects the account and syncs runs across
  desktop and phone. Linking a guest session to an unlinked Telegram account
  preserves the active run and claimed floors.
- **Compact Lobby overlay.** Opening `arena.makscee.ru` displays an instant
  Lobby overlay styled in the approved 2025 dark/gold palette (`Merriweather`,
  `Sometype Mono`, `#090909` / `#151515` / `#FFB42C`) while the streaming WASM
  client loads in the background. It shows the live current Champion, Tower
  height, username entry / Play or Continue Run, Telegram login, and a 3-line
  How to Play; clicking Play unlocks Web Audio cleanly.
- **10-floor bot-seeded launch Tower.** Live launches with a 10-floor Tower
  (`game/assets/data/seed_tower_10.json`: Floors 1–3 starter Ghosts, Floors
  4–10 bot-seeded bosses and challengers) so early players can climb and claim
  Floor 11 right away while organically replacing bot bosses and challengers.
- **Online core features for Build 1.** Rust `arena_server` shares the exact
  `arena_core` engine with the WASM client (zero rules drift) backed by SQLite
  on `m1`: authoritative persistent Runs, shared Tower with owner names and
  defense counts, opponent names in battle, Recent Tower Activity feed in the
  Crown modal, and shareable deterministic Battle Replays at `/b/<id>`.
- **Hosted streaming delivery.** Keep single-file `play.html` for private
  sandboxed previews; serve `arena.makscee.ru` as streaming static assets
  (`WebAssembly.instantiateStreaming` + Caddy `zstd`/`gzip` + immutable
  caching), hiding dev-only controls (`Sandbox`, `Empty/Seeded Tower`) behind
  `?dev=1`. Live cutover on `arena.makscee.ru` waits for staging verification
  and Maks's explicit go.

## Ability Chains · 2026-12-24

**Maks, December 24, 2026** ([games#153](https://github.com/makscee/games/issues/153)).
Approved the Ability Chains gameplay overhaul for `makscee/arena-of-ideas` and
a clean one-time launch reset on `arena.makscee.ru` (no legacy run/replay
migration). Where rules below conflict with earlier December 16–23 sections,
this section governs the Ability Chains build.

### Player experience and rationale

A purchase should change what you hope to see next. Every unfused unit is
understandable and useful on its own, and putting two cards side by side lets
you imagine their fusion immediately. By rounds 4–5 an ordinary opening
suggests an engine with multiple ways to improve it: extend a chain, run
another engine alongside it, change how often it fires, or improve an ability's
level or team-wide upgrade. The system preserves spectacular earned
combinations while eliminating runaway repeats so players can trace a fight
step by step and want to try another build after losing.

**The Walk (verification baseline).** Open a reproducible test shop with a pair
and a compatible partner. Buy the third copy, preview both orders and retain a
casting condition with its body. Fuse `Magic Missile 4 -> Plague`. In battle an
ally dies to an enemy left with 2 HP. The missile hits that enemy, Plague takes
hold on impact and its lethal hit raises a friendly Skeleton. See the cause in
playback, reach the next shop, reload and replay the same fight. The fixture is
for verification only; normal shops have no guaranteed triple.

### Casting conditions and causal continuations

- **One casting condition binds trigger and targeting.** Each unfused unit
  carries exactly one casting condition (trigger + target selector as one unit)
  and one ability. A later tier may carry a strictly better condition. Keep
  strike first, survival required for After Strike, simultaneous reaction
  waves, and deterministic causal repeat protection. No automatic opening cast.
- **Independent body/condition and chain order on fusion.** Fusion retains one
  parent's casting condition together with that parent's **exact power and
  HP**, and independently chooses the order of the two intact ability chains
  (`A -> B` or `B -> A`). Being the triple does not dictate either choice.
- **Event-driven continuations (no pair-specific recipes).** Every ability
  declares the actual combat event that passes control to the next link in its
  chain and who participates on both sides, including delayed events and
  multiple hits:
  - Every landed hit continues, even when lethal or fully absorbed by Shield.
  - No hit (no legal target, or an ability whose condition produces no contact)
    means no impact continuation.
  - Resolve `Plague` infection on lethal contact in time for the target's death
    so the marked death immediately raises a friendly Skeleton.
  - Order matters: reversing `Magic Missile -> Plague` into `Plague -> Magic
    Missile` changes the handoff completely (`Plague` waits for its resulting
    Skeleton to strike).
  - A new strike can start a fresh chain. Causal repeat protection still blocks
    the same unit from reacting twice on the same causal path.

### The ten prototype abilities

Exact numerical tuning belongs in playtesting; unresolved content choices stay
visible in the 40-hero roster review ([games#156](https://github.com/makscee/games/issues/156)).
Keep 2024 hero identities and original portraits.

| Ability | Effect | Continuation event | Participants passed forward |
|---|---|---|---|
| **Magic Missile X** | Deals `X` damage on one hit. | Landed hit (including lethal or fully absorbed). | Attacker/caster side + struck target. |
| **Ricochet X** | Makes `X` separate 1-damage hits. | Each landed hit independently carries the chain. | Attacker/caster side + each hit target. |
| **Plague X** | Marks target; deals `X` per subsequent turn; marked death raises a friendly 1/4 `Skeleton`. | Delayed: when the raised `Skeleton` strikes. | Friendly `Skeleton` (carrier) + struck enemy. |
| **Shield X** | Grants `X` damage absorption. | Delayed: when Shield absorbs damage. | Shield bearer + the attacker whose damage was absorbed. |
| **Betray X** | Forces target to attack its own adjacent allies (`X` scaling/hits). | Each forced attack hit carries the chain. | Betrayer + struck neighbor. |
| **Swap X** | Displaces target through `X` positions. | Each actual position exchange hands off the chain. | Displaced unit + unit swapped with. |
| **Feast X** | Marks prey so the next ally striking it steals `X` HP. | Delayed: when an ally strikes the marked prey and steals HP. | Striking ally (takes over as carrier) + prey. |
| **Summon X** | Brings a `1/X` creature to the front. | Arrival of the summoned creature. | Summoned `1/X` creature (carrier) + summoner/front context. |
| **Bone Cannon X** | Sacrifices the friendly carrier of this branch (prioritizing the summon when it took over); fires one `X`-damage shard per remaining HP at distinct enemies. Never sacrifices an enemy or substitutes an unrelated ally when no carrier exists. | Each landed shard hit (plus sacrifice event for `Rebirth` to catch). | Sacrificed carrier + each struck enemy target. |
| **Rebirth X** | Returns its recipient once at `X` HP. Can catch the carrier just sacrificed earlier in the same chain. | Actual return to the battlefield (at most once per life). | Returned unit (carrier) + killer/source context. |

### Exact hero stacks and fusion · 2026-12-24

**Maks** ([games#165](https://github.com/makscee/games/issues/165)) wants
fewer shop decisions, a reason to look for one particular hero, and an
immediate payoff even when the player waits to fuse. This replaces color
matching and post-fusion XP in the first Ability Chains playtest.

- Each offer has **Buy 3g** or **Stack 2g**, plus Freeze. Buying a new hero
  changes every other copy in the shop to Stack immediately, even before a
  battle. Match the hero by name anywhere in the formation, including a
  reserve or a link whose original body was given up in fusion. One tap
  upgrades that link directly. There is no team stack or target picker.
- Every copy after the first grants exactly one ability level. Track each
  donor’s count through both chain orders. Keep the chosen body’s exact
  power, health and casting condition. Stacking leaves team upgrades alone.
- The gold **★ Unlock fusion** preview marks a purchase that takes this hero
  from two copies to three. It upgrades the ability and leaves a gold star
  on the unit. The player chooses when to fuse. A fourth or later copy still
  adds a level. It cannot earn another triple for that hero.
- Fusion spends one ready triple. Two ready parents keep one unspent triple.
  A second hero reaching three inside a chain can make it ready again.
  Keep colors unique across both chains. Choose the body with its condition
  independently of chain order. Two, three and four links still need at least
  four, seven and ten total copies.
- The first five slots fight. A new recruit goes to the front until those
  slots fill. Further recruits append to reserve without moving anyone.
  Show only occupied reserve slots. Reordering across the boundary changes
  who fights. A duplicate never needs a slot. A sixth active slot stays open
  for a future decision.

**Existing runs and replays.** Preserve saved levels, unspent readiness,
lineup order and single-unit copy counts. Older fusions recorded no counts
per donor, so each recorded link starts with one known copy. Old partial XP
round-trips without affecting levels. If an old lineup has multiple bodies
for a hero, the first in formation order receives the next stack. The
one-time launch reset does not apply. The new bot seed is for empty towers.

### Fielded team-wide upgrades

Some units both cast their ability and provide a team-wide upgrade for that
ability color (applying to standalone casts and inside chains).

- The upgrade stays active as long as its donor unit is fielded on the active
  team, including after fusion **even when the other parent's casting
  condition and body win**.
- Stacking a donor raises its ability level. Its team upgrade still applies once.
- Concrete upgrade effects and what changes for each donor are reviewed in
  [games#156](https://github.com/makscee/games/issues/156).

### Roster, shop economy, and Tower rules

- **Four tiers of `14 / 10 / 9 / 7` (40 units total).** All 10 abilities appear
  in Tier 1. Keep verification test fixtures strictly separate from production
  roster data.
- **Uniform shop draws (no hidden weighting).** Draw uniformly with
  replacement across all unlocked units for the current floor. **No color
  weighting, no family slot, and no free rerolls** (not even on floor 1
  opening). Keep prices, offer counts, income, tier unlock floors (starting
  from the paid economy and four tiers unlocking on floors `1 / 3 / 5 / 7`),
  and individual ability strengths as explicit tuning variables. Keep unrelated
  run rules (lives, recoveries on floors 5/10/15, freeze, sell, reorder).
- **Tower floors and clean online release:**
  - Face submitted player teams starting from **floor 1**. **No Ghosts** in
    normal play, seeding, or fallback.
  - Seed a fresh **10-floor Tower** with legal bot-built teams for initial
    availability.
  - Record and use player lineups on **floors 1 and 2** as well as higher
    floors.
  - **Climb only on floors 1–2; Boss challenges first eligible on floor 3.**
  - Preserve the growing summit, guest username login, Telegram deep-link
    login, and shareable `/b/<id>` battle replays.
  - Release uses a one-time clean reset of the live Arena game DB (accounts,
    sessions, codes, runs, battles, replays, results, activity, Tower records)
    while preserving deployment config, Telegram credentials, and unrelated
    services. Ordinary deploys never wipe data.

### Worked turns

1. **`Magic Missile 4 -> Plague 1` (the Walk · lethal contact):**
   - Left fields `Apostate (2/2)` ahead of fused `Caster+Famine (4/1, Ally
     Death -> Killer, Magic Missile 4 -> Plague 1)`. Right fields `Hypnotist
     (2/4)`.
   - **Strike:** `Apostate (2/2)` and `Hypnotist (2/4)` strike simultaneously.
     `Apostate` falls (`0 HP`); `Hypnotist` survives at `2 HP` as the killer.
   - **Wave 1:** `Caster+Famine`'s `Ally Death -> Killer` fires `Magic Missile
     4` at `Hypnotist (2 HP)`. The hit deals `4` lethal damage (`2 -> 0 HP`).
     Because every landed hit continues—even a lethal one—and `Plague` resolves
     on lethal contact in time for death, `Plague 1` infects `Hypnotist` before
     death processing completes.
   - **Death & Skeleton:** `Hypnotist` dies while marked with `Plague`, raising
     a friendly `1/4 Skeleton` at the front of Left's line. Playback labels the
     causal chain (`Ally died -> Magic Missile 4 -> Plague 1 on lethal impact
     -> Skeleton 1/4`), and Left wins.
2. **Reverse orientation `Plague 1 -> Magic Missile 4` (delayed Skeleton
   strike):**
   - Place Vixen behind Hypnotist and reverse the chain to
     `Plague 1 -> Magic Missile 4`.
   - **Strike & Wave 1:** `Apostate` dies to `Hypnotist (2 HP)`.
     `Caster+Famine` fires `Plague 1` at `Hypnotist`, marking it with `Plague
     1` and attaching the remaining link (`Magic Missile 4`) as a delayed
     continuation. **No missile fires in Wave 1** because `Plague`'s
     continuation event is the resulting Skeleton's strike, not initial
     application.
   - **Later death & strike:** When `Hypnotist` later dies (from Plague tick or
     combat), it raises a friendly `1/4 Skeleton` carrying `Magic Missile 4`.
     When that `Skeleton` subsequently strikes a surviving opponent, its strike
     starts a fresh chain continuation and fires `Magic Missile 4` at the
     opponent it struck.
3. **Absorbed contact vs no hit:**
   - If `Hypnotist` has `Shield 5` when `Magic Missile 4 -> Plague 1` hits it,
     `Shield` absorbs all `4` damage (`0` HP lost). Because the hit still
     landed, **both** continuations fire cleanly: `Magic Missile 4` passes
     control to `Plague 1` (infecting `Hypnotist`), and `Hypnotist`'s `Shield`
     continuation fires on absorption with `Hypnotist` (bearer) and
     `Caster+Famine` (attacker).
   - Conversely, if no enemy exists when `Ally Death -> Front Enemy` triggers
     `Magic Missile 4 -> Plague 1`, no hit lands, so `Plague 1` never triggers.
4. **Multi-hit and sacrifice/return (`Bone Cannon -> Rebirth` vs `Bone Cannon
   -> Summon`):**
   - `Bone Cannon 2 -> Rebirth 3` sacrifices its 3-HP friendly carrier, firing
     three 2-damage shards at distinct enemies; `Rebirth 3` catches that
     sacrificed carrier in the same chain and returns that one life **only
     once** at 3 HP.
   - `Bone Cannon 2 -> Summon 2` instead fires three shards and continues on
     each landed hit, summoning a `1/2` creature per landed shard hit.
5. **Exact copies in the verification shop (`?fixture=stack`).**
   Start with 20g and four heroes including Famine. Buy Caster for 3g.
   The other two Casters immediately show Stack 2g. Wizard also casts Magic
   Missile but stays Buy 3g. Stack once to raise Missile from 2 to 3. The last
   Caster now shows the gold star. Stack again to reach Missile 4 and unlock
   fusion. Caster remains 4/1 until the player chooses a body.
   Fuse with Famine, keeping Caster and ordering Missile before Plague.
   Buy Wizard to fill the fifth slot. Reroll once. Stack Caster to get
   **Missile 5 → Plague 1**, then Famine for **Missile 5 → Plague 2**.
   Buy Trickster into reserve and stack its duplicate. All five active
   heroes stay in order and the shop ends at 0g.
6. **Tower floors 1–3:**
   - On floors 1 and 2, only `Start Battle` (Climb) is available; opponents are
     drawn from submitted player/bot teams on that floor (never Ghosts), and
     the player's lineup is recorded into that floor's challenger pool.
   - Starting on floor 3, `Boss Battle` becomes eligible alongside `Climb`
     (with `Final Battle` on the summit floor).

### Approved playtest roster · 2026-12-24

Maks approved [all 40 heroes](CHAINS_ROSTER.md) for playtesting on
`mission-153` only ([games#156](https://github.com/makscee/games/issues/156)).
The roster keeps their original 2024 names and portraits. Floors 1, 3, 5 and 7
unlock 14, 10, 9 and 7 heroes respectively. All ten colors appear on floor 1
so a player can start collecting a triple in any color immediately.

Four heroes improve matching links while alive and fielded. Fruiter gives
Summons +1 HP from floor 3. Enhancer adds 1 Magic Missile damage from floor 5.
Master and Bloodthinner arrive on floor 7 and add 1 to Plague strength and
Feast HP theft respectively. Moving the first two upgrades earlier lets
players build around them before the last tier. Master carries the Plague
upgrade illustrated on Famine in the earlier example.

Keep Spore’s Death → Self. Spore → Ritualist summons a 1/2, then sacrifices
it for up to two one-damage shards. With Fruiter alive, the 1/3 can fuel
three shards. Reversing the links with the same condition leaves Bone Cannon
without a living carrier, so the Summon never fires.

### Opening balance and legal 10-floor seeding · 2026-12-24 (`makscee/games#162`)

Simulation across eight full-strength legal Ability Chains bot archetypes and
matched-seed ordinary openings (uniform draws with replacement, no guaranteed
triples, no family slot, no free rerolls) exposed a Floor 2–3 cliff under the
initial `5g` / `3–6` offer economy: investing `2g` in zero-immediate-power
copies left players 1–2 bodies short against a pure tempo opener (`40.4%` early
head-to-head, `33.0%` on Floor 3, `20.3%` dead before Floor 5).

Raising opening gold/income from `5g` to `6g` (keeping `max_income = 7g`,
`prices = 3g`, `stack = 2g`, `reroll = 1g`, `tier_floors = [1, 3, 5, 7]`) and
starting offers from `3` to `4` (scaling `4 / 5 / 6` on floors `1 / 4 / 7`,
reaching 6 offers when Tier 4 unlocks) eliminated the early copy-investment
penalty (`CopyInvestor vs TempoWide`: `51.7%` early H2H; `CombatEV vs
TempoWide`: `51.3%` early and `51.3%` late; `Die < F5` down to `10.2–12.4%`)
while putting visible fused build paths right on rounds 4–5 (mean triple `3.69`,
mean chosen fusion `3.87–4.02`, `98.8–99.2%` fused by Floor 5). Ten numerical
stat/strength buffs on underperforming outliers (`Keeper`, `Trickster`, `Leech`,
`Mesmerist`, `Hypnotist`, `Sexton`, `Henchman`, `Ganger`, `Fungoid`,
`Bloodthinner`) brought all 8 archetypes and all 10 abilities into Floor-10
winning runs (`40.5%–91.9%` presence across 37 F10 clears, `40/40` heroes in the
10-floor launch Tower `game/assets/data/chains_seed_tower_10.json`, zero Ghosts).
Reproduce with `node balance/chains.mjs baseline --runs 320 --openings 500`.

### Which older rules change (Dec 16–23 -> Ability Chains)

| Area | Earlier rule (Dec 16–23) | Ability Chains rule (Dec 24, 2026) |
|---|---|---|
| **Unit anatomy & fusion** | Separate Trigger, Target, Effect with 6-choice fusion (`-1/0/+1` permutations) allowing duplicate components. | One bound **Casting Condition** (trigger + target) and one ability per unfused unit. Fusion independently picks **one body+condition** and **one chain order** (`A -> B` or `B -> A`); no repeated ability color in a chain. |
| **Stat inheritance & leveling** | `max(power)/max(health)` on fusion; `+1/+1` per level-up from XP stacks. | Retain **exact power and HP** of the chosen body; no `+1/+1` growth on stack/level and no `max(parent)` stats. |
| **Stacking & triple** | Shop stacks granted XP and players could combine team units. | An exact duplicate always stacks for 2g. Each adds one ability level to its own link. Copy three unlocks fusion. |
| **Pool & tiers** | 93 heroes across 5 tiers (`1/3/5/7/9`) with Family Slot on offer 0 and 2+ free rerolls. | **40 new units across 4 tiers (`14/10/9/7`)** unlocking on `1/3/5/7`, all 10 abilities in Tier 1. Uniform draw with replacement; **no color weighting, no family slot, no free rerolls**. |
| **Team upgrades** | Held out (`Enhancer`, `Fruiter`, `Master`, `Bloodthinner`). | Supported as **fielded team-wide upgrades** that survive fusion (even if the other condition wins) and never transfer on stack consumption. |
| **Tower & Ghosts** | Starter Ghost warmups on floors 1–3 (climb-only); bosses start on floor 4; player teams recorded from floor 4+. | **No Ghosts** anywhere. Submitted player/bot teams from **floor 1**; record player teams on floors 1–2 too; climb-only on floors **1–2**; **Boss challenges first eligible on floor 3**. |
| **Online release** | Preserved/migrated existing online DB state. | One-time **clean reset** of live Arena game DB at release; no legacy playback or migration. |

### Playtest fixes & presentation · 2026-12-24

**Maks, December 24, 2026.** Direct feedback from playing the updated Ability Chains build:

- **Starting gold is 4g (one opening unit).** Floor 1 starts at `4g` (`prices = 3g`, `reroll = 1g`), so a player can recruit at most one unit on Floor 1 (with optional single reroll or `1g` saved) before income steps up to `6g`/`7g` on Floor 2+. `game/assets/data/chains_seed_tower_10.json` is regenerated under the `4g` opening so Floor 1 opponents are legal 1-unit teams.
- **Self-contained ability descriptions, no cross-ability references.** Abilities never mention other abilities in their text (e.g. `Bone Cannon` never mentions `Rebirth`; `Magic Missile` never mentions `Shield`); interactions are discovered through play.
- **Human-readable unit cards with color hierarchy.** Unit cards use natural trigger/target prose (omitting redundant `Self` targets such as `Death -> Self`, coloring triggers warm amber, targets sky blue, ability headers in their signature color, and numbers bright) and drop internal balance notes / legacy 2024 house labels from card bottoms.
- **Dedicated summon token units & side token hover cards.** `Summon` spawns a distinct `1/X Treant` token (faithful 2024 `treant.expr` visual, never reusing `Spore`'s visual), and `Plague` raises a distinct `1/4 Skeleton` token (faithful 2024 `skeleton.expr` visual, never reusing `Famine`'s visual). Hovering a unit that summons a token shows the token's own side unit card (live animated portrait, `1/X` or `1/4` stats) beside the unit card in both shop and battle.
- **Battle start pause & camera zoom-out from center.** Ability Chains battles open with a brief `intro_pause` (`0.90s` in `battle.json`) before Round 1's first strike windup while the battlefield camera smoothly eases out from `intro_zoom` (`1.34×`) centered on the front pair to `1.0×` framing.
  - *Worked timing:* At `t = 0.00s`, units stand at home while the camera starts at `1.34×` centered on the clash point. Over `0.00..0.90s`, zoom eases smoothly out to `1.00×`. At `t = 0.90s`, Round 1's `StrikeWindup` and windup audio begin; scrubbing back to `0.00s` reproduces the exact zoom-out deterministically.
- **Accurate Ability Chains tiers & full hover cards in battle.** Battle unit rings and hover cards use Ability Chains tiers (I–IV) and render full Ability Chains descriptions (condition, ability chain, upgrades, active statuses, paused wave reactions, and side summon token cards) instead of legacy 93-hero pool tiers or empty `FusedUnit` cards.
- **Shop polish: no hover scrollbar & live drag-and-drop reorder.** Hovering shop cards keeps layout geometry constant (no horizontal scrollbar appearing on hover), and dragging a team unit shifts neighboring slots live in place with a drop placeholder and floating unit preview instead of drawing a static arrow.

## Constellation study · 2026-12-25

**Decided for the study by Maks** ([games#166](https://github.com/makscee/games/issues/166)).
Right points to the other participant. An ability placed to the right of its
parent has its left side occupied. Putting Plague's death branch there
prevented a direct infection from leading to a Skeleton revival. Keep all
three Plague branches available on an otherwise empty rightward placement.

| From Plague | When | Recipient |
|---|---|---|
| ↑ | Plague deals damage | The infected unit |
| → | The resulting Skeleton strikes | The opponent it strikes |
| ↓ | That Skeleton dies | The fallen Skeleton |

**Worked example.** A lethal hit applies Plague in time for the marked
enemy's death to raise a friendly Skeleton. The hit itself deals no Plague
damage. The enemy's death raises the Skeleton and leaves ↓ waiting. A later
Skeleton strike can trigger →. With Revive on ↓, the Skeleton's own death
brings that Skeleton back. The marked enemy stays dead.

**Shield timing chosen by Maks** ([games#167](https://github.com/makscee/games/issues/167)).
One absorption can protect the bearer and punish the attacker. Keep these
two reactions together in the same wave.

| From Shield | When | Recipient |
|---|---|---|
| ↑ | Once on application | Shield bearer |
| → | Each time this Shield absorbs damage | Attacker |
| ↓ | Each time this Shield absorbs damage | Shield bearer |

**Worked example.** Grant an ally Shield 2. The ↑ branch fires once.
Two separate hits for 1 each give two ↓ reactions on that ally and one
→ reaction per hit against its attacker. A single hit for 2 gives one
reaction on each branch. The first point absorbed can trigger both
branches while the Shield is still intact.

**← Source chosen by Maks** ([games#168](https://github.com/makscee/games/issues/168)).
Where a node offers ←, follow the unit that caused that event. This keeps
the connection meaningful when the formation changes. A summon points
back to the summoner and a successful revival points back to the rescuer.

**Worked example.** Fighter, Archer and Priest stand in that order. Fighter
dies. Priest has Ally Death ↓ Revive ← Shield. When Fighter returns to the
front, Shield goes to Priest, who cast Revive. Archer’s position behind
Fighter has no bearing on the spell.

**Open.** The other directions across the library, repeat
limits and adoption of the graph in combat remain open. The live Ability
Chains rules above still govern play.

### Trigger shortlist · 2026-12-25

**Maks’s picks for the constellation study** ([games#169](https://github.com/makscee/games/issues/169)).
Keep four additions to the eight starting triggers. A player should be
able to see what happened and build a team that makes it happen again.
Use a short name where it helps recognition. Plain events such as Ally
Death can name themselves. Exact labels and House assignments remain open
except that Recovery belongs outside Vampires.

| Working name | Event to test |
|---|---|
| Displaced | This unit changes slots. Keep this as the only movement trigger from this round. |
| Shatter | An ally loses its last point of Shield. |
| Bloodletting | An enemy loses HP outside a strike. |
| Recovery | An ally regains HP. |

**Displaced** ([games#170](https://github.com/makscee/games/issues/170)).
Maks dropped the dead previous occupant branch because it was too hard
to predict. In the movement example, A, B and C stand in order from the
front. Swapping A and B pairs B with A and A with B. C stays put.
If A dies instead and the gap closes, B and C both move. B has no living
previous occupant to target. C can still target B. Multiple moves in one
wave and the timing of reactions to closing gaps remain open.

**Shatter example.** Shield 2 absorbs two separate hits for 1. Its own
absorption branches react twice. Shatter observes only the second hit.
One hit for 3 also breaks Shield 2, even though 1 damage gets through.

**Cuts from this pass.** Offering is covered by Ally Death. Outnumbered can
go a whole battle without firing. Drop the proposed Witches theme of
combining statuses and the Robots triggers that require interpreting chain
execution. The former needs too much setup and the latter is hard to read.
Avoid pure stat changes such as Strength in this library. Rob remains
uncertain because its value depends on the opponent bringing a status to steal.

### Shared triggers and status charges · 2026-12-25

**Maks’s direction for the study** ([games#170](https://github.com/makscee/games/issues/170)).
Keep all twelve triggers. Ordinary triggers such as After Strike are
available across Houses so units in one House can play differently.
Which triggers are exclusive remains open. Global availability has no
effect on who fires. After Strike still requires the striker to survive.

| Group | Triggers |
|---|---|
| Combat | After Strike, Hurt, Ally Hurt |
| Death | Death, Ally Death, Enemy Death |
| Summons | Ally Summoned, Enemy Summoned |
| Other events | Displaced, Shatter, Bloodletting, Recovery |

**Keep charges in the study.** What a charge buys depends on the status.

- **Shield** keeps point absorption for now. Each point stops one damage.
  Keep the absorption branches and Shatter timing above.
- **Expose** doubles damage for one hit per charge from each applying
  unit. Repeated applications by one unit extend duration. Different
  units multiply their effects on the same hit.
- **Curse** damages the bearer on its next ability activation. Stack
  damage. The exact scaling and interaction with Silence remain open.
- **Silence** prevents the next ability activation. How to count an
  activation in a branching graph remains open.

**Expose example.** On an unshielded target, A applies two charges and B
applies one. Three successive hits for 2 deal 8, 4 and 2. Both sources
spend a charge on the first hit. Only A remains for the second. Three
charges from A alone would deal 4, 4 and 4. Handling simultaneous hits,
the order with Shield and attribution after a change of carrier remain open.

Drop Dodge because moving a unit to avoid a hit is too complex. Drop the
proposed damage-reflecting Mirror status because it is too strong.

**Roster constraint for the study.** No unfused unit should start with
After Strike ↑ Shield. Repeated self-protection risks making Shield a
requirement for viable teams. The current Ability Chains build still has
Keeper with this combination. Its replacement and whether to constrain
fusion are open.

**Fusion check in the current build.** Keep Planter’s 2/4 body and
After Strike on self. Order Shield before Summon. Three Apostates and
one Planter cost 10 gold before rerolls. Against Zombie_Bat followed by
Wizard (seed 42), Planter survives the first strike at 1 HP. Shield 3
absorbs the second hit for 3 and Planter renews it. Tripling Planter
instead leaves Shield 1 and Planter dies on that second strike. This
checks access to self-protection in the linear build. The constellation
layout spends Shield’s ↓ on the incoming edge from the unit, so this
example does not establish the same follow-up summon in the study.

No change to the live roster, fusion or combat follows from this study.

### House abilities · 2026-12-25

**Maks’s decisions for the constellation study** ([games#171](https://github.com/makscee/games/issues/171)).
Each House has at most two abilities. A House can have just one.
Shared triggers still let units from the same House play differently.
Expose belongs to Assassins. Heal goes to a separate support House.
Which support House gets Heal and the remaining assignments are open.

**Silence timing chosen by Maks** ([games#172](https://github.com/makscee/games/issues/172)).
Offer both branches on the silenced unit, following Shield’s distinction
between granting a status and spending it.

| From Silence | When | Recipient |
|---|---|---|
| ↑ | Once on application | Silenced unit |
| ↓ | Each time a charge prevents an activation | Silenced unit |

**Worked example.** With Missile on ↑, the target takes the hit when
Silence lands. With Missile on ↓ instead, the hit waits until the target
tries to cast Heal and Silence stops it. If the target never tries to
cast, only the ↑ placement delivers a hit. What counts as one activation
in a branching graph remains open.

**Expose and Curse timing chosen by Maks** ([games#174](https://github.com/makscee/games/issues/174)).
Both follow Silence’s pattern. ↑ fires once on application. ↓ fires after
an amplified hit spends an Expose charge or after Curse deals its damage.
Both branches target the affected unit. Placement lets the player choose
which hit to amplify or whether to wait for a cast.

**Expose example.** An unshielded enemy survives both hits. With Expose 1
↑ Missile 1, the Missile spends the charge and deals 2. A later strike
for 3 brings the total to 5. With Missile on ↓, the strike deals 6 and
the Missile follows for 1, totaling 7. Reverse the hit sizes and ↑ wins
7 to 5. In the draft layout, ↓ also leaves Missile’s only exit ↑ occupied.

**Curse example.** Curse ↑ Missile hits on application even if the enemy
never casts. Curse ↓ Missile waits for the enemy to activate an ability
and take Curse damage. How Silence affects that activation remains open.

### First constellation playtest vocabulary · 2026-12-25

**Maks agreed to freeze the working vocabulary** ([games#173](https://github.com/makscee/games/issues/173)).
Use the [twelve triggers](#shared-triggers-and-status-charges--2026-12-25)
and these fifteen abilities for the first pass. Add another part when a
specific build we want cannot be expressed with these.

- Betray, Bomb, Bone Cannon, Curse, Expose
- Feast, Heal, Missile, Plague, Revive
- Shield, Silence, Swap, Thorns, Treant

The ten-House draft gives us a way to test variety. The
[House decisions](#house-abilities--2026-12-25) still apply. The split
of eight shared and four signature triggers is provisional.

Work through the remaining outputs, fusion choices, status ownership,
repeat protection and readable symbols before testing a roster of roughly
30–40 units. This sets the scope of the study. Individual units, balance
and adoption in the live game remain open.

### Constellation fusion · 2026-12-25

**Maks’s decision for the study** ([games#175](https://github.com/makscee/games/issues/175)).
Fusion combines two units into one constellation. Keep exactly one
starting trigger. The player can switch between the two parents’ triggers
while editing. Only the chosen trigger appears on the board. Confirmation
discards the other one. At the next fusion the choice is between the
surviving trigger and the new partner’s trigger.

Allow full reconstruction. Players can take apart either parent’s
branches and place ability circles one at a time. Show all unplaced
abilities in the inventory below the board. Clearing a circle returns
it to that inventory. Show a circle’s possible outputs on hover in the
inventory and keep them visible while it is on the board. Finish requires
one trigger and every ability from both units placed exactly once.

**Worked example.** Start with After Strike → Expose ↑ Missile and
Ally Hurt → Shield ↓ Heal. Choose Ally Hurt. Keep Shield and Heal,
then place Expose on Shield’s → and Missile on Expose’s ↑. A block
heals the bearer and exposes the attacker for the Missile. Clearing
Missile leaves three abilities placed and one in inventory, so the
player cannot finish yet. Replace it and confirm. Fusing this unit
with an Ally Death unit now offers Ally Hurt or Ally Death.
After Strike is gone.

**Open for interaction tests.** What happens to a partial arrangement
when switching triggers, how to return an entire branch and how to
signal placements that leave no room for a remaining ability. The live
Ability Chains build still uses its existing fusion rules.

### Reading constellations · 2026-12-25

**Maks’s direction for the study** ([games#176](https://github.com/makscee/games/issues/176)).
Name open outputs directly on their + signs. Players should be able
to see where an ability would go without hovering over each destination.
Show the inventory preview at the hovered circle itself. Support dragging
a circle to an output. Keep editor polish secondary to testing whether
players can read the finished build at battle size.

List statuses under the unit carrying them. Each shows the part of its
constellation that can still fire. Test this alongside the complete
constellation so the player can recognize the same branch in both places.

**Worked example.** Ally Hurt grants Shield 2 to the wounded ally. Shield
has ↑ Thorns, ↓ Heal and → Expose ↑ Missile. Thorns fires at once and
becomes a separate status under the ally. The Shield there still shows
↓ Heal and → Expose ↑ Missile. A hit for 1 leaves Shield 1 with both
responses available again. The ally lost no HP to that hit, so Thorns
does not retaliate. The support unit keeps its complete build.

**Open.** How much can fit under a unit, how to expand dense branches
and how to distinguish several applications. The study sets no new
limits on graph width or status count.

### Editing the review constellation · 2026-12-26

(Maks, via T3) In [the playable study](https://github.com/makscee/games/issues/179),
start the tree with a solid white diamond and a caption explaining the
trigger. Follow the thick white arrows to the first effects. Each circle
names its ability and amount in its House colour, then the recipient in
white. Later arrows name only the moment in the source ability’s colour.
For example, Shield’s ↑ says “at once” and its ↓ and → both say “on block”.
Expose 3 doubles the next three hits, spending one charge per hit.

Hover or tap for details beside a piece. Keep the path from the trigger
lit. Show unused directions on the trigger while more pieces can be placed.
Otherwise the trigger replays the firing order. Finishing the tree plays
it once. Effects on the same event light together.

Lift a piece to see dashed destinations and recipients. A shared cell has
a separate spot for each parent. A grey × marks a blocked direction and
turns red during inspection or dragging. Skip the direction back to the
parent. Hold the board still until release and move it only as needed.

A drop on another ability swaps them. A gold ring marks each piece that
would return to the shelf. An impossible swap explains why and leaves the
tree intact. Releasing a drag within 28 px of the press returns the piece
without an undo step. Measure from the finger or pointer before applying
the touch lift. Beyond that radius a drop away from a destination shelves
the whole branch. Both triggers keep a draft. Undo reverses one gesture
or one trigger switch.

For example, move Missile from the shelf onto Shield while Thorns and Heal
are attached. Missile keeps Thorns above it, but has no downward output.
Shield and Heal return to the shelf together. Let players try a legal placement
even when the remaining abilities cannot fit. Show the problem on the shelf
and keep Fuse unavailable until the build is complete.

### Reading the review battle · 2026-12-26

(Maks, via T3) In the [review fight](https://github.com/makscee/games/issues/179),
keep the ordinary strike, effects and sound at game speed. Leave time to
read each result between actions. Keep the whole constellation in place,
grey until it fires. On inspection, show when each arrow fires and who
receives the effect. Put damage and healing on the body of the unit hit.

Use the same House colour for a hero and its own ability, including
the trail, status and card. A fused unit keeps the host’s body colour
and the parent gradient on its frame. Triggers are neutral white diamonds.
Medics use teal to distinguish Heal from Missile. Witches use a lighter
violet to distinguish their effects from the Warlocks’ Bone and Bomb.

Both fronts deal damage when they strike. Show the result in the middle
of each unit. A status gain uses its House colour, icon and amount. After a
short hold it shrinks into the row below, where the remaining charges stay
visible. Show simultaneous results side by side, with the HP change first.
Light each ability when its trail leaves the caster and hold it steady
through the landing.

In the guided fight, Morbid and Redirector each lose 2 HP. Protector’s
Ally Hurt lights white, then Shield pink and Thorns orange. On the second
strike, Morbid’s Shield absorbs 2. A broken ring distinguishes the block
from a gain. Heal and Expose light together, then Missile fires. The
green +1 marks HP restored by the teal Heal ability. Redirector shows
−6 at full size, with Expose ×2 on its rim, before dissolving.

### Constellation combat · 2026-12-25

[Maks’s status and movement decisions](https://github.com/makscee/games/issues/177#issuecomment-8070759158)
and [hit order](https://github.com/makscee/games/issues/177#issuecomment-8070788123)
apply to the isolated playtest. These settle the corresponding open study
questions above.

- **Strike first.** Both fronts earn their blow before either lands. Two
  1/1 fighters trade, then deaths can trigger reactions. Neither gets After
  Strike. A surviving striker can react even if Shield absorbed the blow.
- **One wave, ordered hits.** Collect eligible reactions on the same board.
  Allies answering one wound hit front to back. Resolve each hit in order
  so a charge has one identifiable consumer. Combine healing and damage
  before checking deaths. A survivor on 1/4 receiving Heal 3 and taking 2
  in that wave ends on 2/4 on either side.
- **Expose on first hit.** With Expose 1 and no Shield, Missile 1 ahead of
  Missile 3 deals 2 + 3. Swap those allies and the same wave deals 6 + 1.
- **Oldest Shield first.** Apply Shield 1 with Heal, then Shield 1 with
  Missile. A hit for 1 triggers only Heal. A hit for 2 triggers both.
  Shatter waits for the last point across all applications. Keep the
  applications distinct even if the same unit granted both.
- **One activation per trigger.** Silence stops both branches together.
  Curse waits for the next successful trigger. An earlier Shield still
  answers a block while its caster is silenced.
- **Movement shares its cause.** When A falls and the gap closes, B and C
  react together. B has no living previous occupant, C can target B.
  A Swap by B cannot make either react again down this path. An independent
  event can still move them and earn new reactions.

**Hit and healing examples from Maks** ([games#177](https://github.com/makscee/games/issues/177#issuecomment-8071043414)).

- Expose doubles **before** Shield. Hit 1 becomes 2. Shield 1 absorbs
  one point, the bearer loses 1 HP and both applications are spent.
- Only Heal earns Recovery. Heal from 2 HP to 3 earns it. Stealing the
  same point through Feast leaves the thief on 3 without Recovery.
- A lethal Missile earns Ally Hurt and Bloodletting for surviving
  observers alongside the death reactions. The fallen unit cannot use
  Hurt. A branch needing that unit alive can miss.
- Hits of 1 then 2 kill a unit on 3 HP. Death → Missile goes to the second
  attacker. Both hits still contribute to repeat protection on that death.

**Worked example · seed 178** ([reaction loops](#reactions-and-pacing)).
Virus answers Ally Hurt by putting a Treant in front of the wounded ally
and applying Plague to the Treant. On the next turn that Plague still
damages the Treant. The tick continues the application that Virus caused,
so Virus cannot summon another Treant from its own tick. Another eligible
observer can answer it. A different caster’s Plague on that same Treant
keeps its own path. A new strike or fatigue can also earn Virus a response.

**Who delivered the hit · seed 177** ([Maks’s sacrifice and Betray decisions](https://github.com/makscee/games/issues/177#issuecomment-8072663471)).
A killer or attacker can be on either side. Keep the ability’s source and
the unit that actually hit the target separate.

- Spore dies and leaves a Treant. Pit sacrifices it with Bone Cannon.
  Pit is the killer, so its ally Caster fires a Missile at Pit for 2 and
  the opposing Guardian grants Pit Shield 2.
- Deceptor forces Physician to hit its own ally Passer. Deceptor owns
  Betray. Physician delivered the blow, so the surviving Passer fires
  its Missile at Physician.

**Three Thorns hits on a Treant** ([Maks’s HP-loss decision](https://github.com/makscee/games/issues/177#issuecomment-8072716021)).
A Treant with 1 HP left takes three ordered hits of 1 in a single wave.
All three land and fire contact effects. Only the first removes HP and
earns a wound. If Heal restores 1 in that wave, the first two hits remove
HP and the second kills. Apply this to Treant, Ally Hurt, Bloodletting,
Thorns, Plague and Curse. For example, on turn 4 of seed 203 the first
Thorns hit kills the Treant. Its two remaining hits cannot give Planter
two more Thorns through the Treant’s wound branch.

**Feast after strikes** ([Maks’s ruling](https://github.com/makscee/games/issues/177#issuecomment-8073355158)).
Resolve both strikes first. A surviving striker takes only HP still on
the marked prey. Spend eligible marks in application order. Only HP taken
increases the striker’s HP and maximum HP. A spent mark that takes nothing
causes no wound, gain or continuation. Feast never triggers Recovery.

- Seed 191, turn 6. Bat kills Hypnotist and survives at 1 HP. All three
  Feast 2 marks take zero. Bat stays at 1 HP and the strike earns the kill.
- With 3 HP left on the prey, those marks take 2, 1 and 0. Only the first
  two fire their branches.
- In a mutual exchange the fronts have 3 and 2 HP after striking. The
  first takes 2 then 0 with two Feast 3 marks. The second takes 1 with
  Feast 1. Neither can steal a gain from this wave. They finish at 4 and 1.

**A returned Treant · seed 182** ([reaction loops](#reactions-and-pacing)).
Sexton has Ally Death ↓ Treant ↓ Revive. On turn 5 a strike kills a
Treant and its Bomb kills a different ally. Sexton can answer both deaths.
The first Treant returns once, then Balista kills it again in the same
resolution. This second death depends on Sexton’s rescue, so it cannot
earn Sexton another summon. Other eligible observers can still respond.
A later strike or fatigue starts a fresh path.

**Fatigue on arrivals** ([Maks’s ruling](https://github.com/makscee/games/issues/177#issuecomment-8074699335)).
For the constellation playtest, the first fatigue hit of the turn starts
a fresh path. Let reactions and movement settle. Each surviving summon or
revived unit that arrived during that resolution now takes the same fatigue
damage once, together. Repeat for further arrivals. Ordinary survivors have
already taken their hit. A return starts a new life even on the same unit.
Each follow-up hit continues the path of its summon or return and has no
attacker. An independent observer can respond. The same summoner cannot
repeat on that path. This includes delayed summons. On seed 178,
Protector’s earlier Shield absorbs fatigue and creates a Treant. The
Treant’s fatigue hit cannot trigger that Protector’s Ally Hurt again.
Another observer can answer it. A later strike starts fresh.

On seed 177, Guardian with Planter kills Deceptor and keeps replacing
fallen enemy Treants. On turn 21 fatigue kills a 1 HP tree. Guardian
gains Shield 4 and replaces it. The replacement takes 1 from fatigue
and dies on Guardian’s path. Guardian wins on turn 21. Previously each
replacement escaped fatigue for the turn and the battle drew on turn 27.
With Victim’s Revive 3, the returned tree also takes 1, leaving 2 HP.
That fight ends on turn 22.

**Overlapping Heals** ([Maks’s ruling](https://github.com/makscee/games/issues/177#issuecomment-8074711513)).
Heals share the HP missing on each target at wave start, in queue order.
A hit in the same wave cannot increase that amount. Each Heal that restores
HP earns Recovery, including a partial Heal. Apply the combined healing
and damage before checking survival.

A Treant on 1/2 gets two Heal 1s and a hit for 1. Only the first Heal
restores HP and earns Recovery. The Treant ends on 1/2 whichever comes
first, the hit or the Heals. At 2/2 neither Heal works and it ends on 1/2.
At 1/4, Heal 1 then Heal 3 restore 1 and 2. Both earn Recovery. This keeps
Gardener’s Thorns and Nurse from earning two grants on seed 9000 for the
same missing point.

**Opposing reactions at equal rank** ([Maks’s ruling](https://github.com/makscee/games/issues/177#issuecomment-8075008648)).
Keep the front-to-back order within each side. Both reactions at the same
rank fire. Use the battle seed to order the opposing sources for that wave
and rank. This draw leaves random targeting alone. Compare the starting
lineups by their stats and ordered ability graphs so assigning new IDs to
the away team cannot give it priority.

Passer’s Hurt Missile and Ritualist’s After Strike sacrifice can both
claim Ritualist’s last HP. If the Missile gets there first, Caster targets
Passer. If the sacrifice gets there first, Caster’s target is already dead.
Both orders are possible across seeds. The same seed preserves the outcome
when the teams switch seats. This also applies when Planter summons while
Trickster swaps.

Exact copies have no distinguishing lineup after a recording reassigns
IDs. They still use the seeded tie-break. In a Spore, Pit, Physician,
Caster and Passer mirror, the two Pits can each sacrifice a Treant and
hit the other one. The first Pit can earn both kills. Either side can
win across seeds. With fixed fighter identities, swapping seats moves
the winner with its team. Reloading a recording repeats the same result.

**Feast paths · seed 9358** ([reaction rule](https://github.com/makscee/games/issues/142),
[example](https://github.com/makscee/games/issues/181#issuecomment-8075133185)).
Gnat grants Feast after Plague wounds Virus. The next strike spends that
mark. A positive theft is a wound, but still follows the mark’s original
path. It cannot grant the same Gnat another activation on that path.
Other observers can respond. Keep separate paths for separate marks and
keep the strike independent. The replay identifies both the strike and
the mark. With Virus, Nurse and Gnat on both sides, the two lines now
draw on turn 27.

### Accepted constellation playtest roster · 2026-12-26

(Maks, via T3) Adopt the 32 heroes and all flagged adaptations from
[`ae6894f8b`](https://github.com/makscee/arena-of-ideas/commit/ae6894f8b639162835612d62e8a369f2ee4ffad3)
for the isolated `mission-177` playtest ([games#186](https://github.com/makscee/games/issues/186)).
See the [tier sheet and comparisons](game/fixtures/constellation/ROSTER.md).
Keep the original names and portrait keys. The earlier 40-hero approval
applies only to Ability Chains.

| Tier | First floor | Heroes |
|---|---|---|
| 1 | 1 | Passer, Spore, Deceptor, Digger, Victim, Rose, Trickster, Bat, Cursed, Physician |
| 2 | 3 | Caster, Guardian, Planter, Ritualist, Syren, Injector, Morbid, Gnat |
| 3 | 5 | Protector, Nurse, Henchman, Pit, Vixen, Hypnotist, Balista, Gardener |
| 4 | 7 | Redirector, Sexton, Wizard, Detective, Virus, Mesmerist |

Ten starters give early copies a chance before Shield enters the shop.
Guardian needs a kill. Repeat protection arrives with counters on floor 5.
Keep Sexton’s rescues, Redirector’s swaps and Wizard’s reserve fire until
floor 7. At seed 177, Rose takes the wound and Passer behind her stays
quiet. Wizard can respond from the same spot. With Digger’s Expose 3,
Missile 1 hits Physician for 2.

Keep Bone Cannon at **2 damage per shard**, **4 at triple** for Ritualist
and Pit. In 128 fights against unfused teams, lowering just the triple
on Protector from 4 to 3 cut Ritualist’s turn-one wins from 63 to 22.
Against Physician ×3 on Digger it won only 28 at 4 and 20 at 3. That
comparison left both single-copy heroes unchanged. Keep their tested
strength and compare equal-cost opposition during playtesting.

### Ordinary desktop shop · 2026-12-26

(Maks, via T3, [games#190](https://github.com/makscee/games/issues/190))
“The starting few floors should just be about getting units and finding
the best synergy, then fusion should be a natural progression of that.”
On his first run, several offers felt like pieces waiting for one particular
partner. The first playtest keeps the roster, draws and prices fixed so we
can see what becomes interesting once the player can read the fight.

Keep the formation in sight while comparing offers. Show the trigger,
recipient and effect with the nodes. Let the player buy, freeze or move
someone directly. In seed 3, buy Victim, then Cursed and Passer. Moving
Cursed ahead of Passer lets the mark land before Passer kills the enemy.
The same three units turn a loss into a win.

Show the immediate benefit of the next copy and who gets it, even when
the ability has moved to another body. In seed 1, buy Rose, then three
Physicians for 3 + 2 + 2 gold. The last copy raises Heal to 3. Either
Rose or Physician can start the draft because Physician supplies the
triple. Only list partners that can actually open a draft. The player
can keep fighting with the two units separately.

### Frequent fusion · 2026-12-26

([games#193](https://github.com/makscee/games/issues/193)) Maks wants fusion
to be a frequent part of the shop, with a tiny limit, so players can
experiment with little commitment. These decisions are for the rework. The
current build keeps its rules until the rework reaches it.

- **Decided. Bodies add up.** The fused unit gets the power and health of
  both parents. Keeping one body made early fusion a loss. In a rough 3v3
  test on starters, three separate units won 56%. Fusing two of them won 33%
  with the best layout under the old rule and 91% with stats added.
  This replaces “the chosen body’s exact power and health”.
- **Decided. The same ability cannot appear twice.** Two units that share an
  ability cannot fuse. This stays as it was.
- **To test. One battle each.** A unit can fuse once it has fought. Copies
  then only raise the ability level. This would replace the three-copy
  requirement.

**Worked example.** Buy Passer (2/4) on floor 1 and Digger (1/5) on floor 2.
Both have fought by the floor 3 shop. Fuse them into a 3/9 unit with one
trigger, Missile and Expose. Caster cannot join later because it also
carries Missile.

**Open. A size limit.** With stats added, one giant unit is the strongest way
to field four heroes. Using random legal layouts from the first two tiers, it
beat four separate units 76% of the time, two pairs 79% and a three-plus-one
split 62%. The ban on repeated abilities slows this down without stopping it.
