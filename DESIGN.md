# The First Battle

Would you root for a creature because it has one extra point of health?
Make the exchange worth watching again before introducing abilities or strategy.

## Authorship · 2026-12-18

[Maks places the dots. AI draws the lines.](AGENTS.md) Keep his 2024 work
intact when porting it. For new designs and changes, start from his own
concrete example. Agents handle implementation and verification.

## The walk · 2026-12-16

Open the browser preview or start the native app. Fight two creatures with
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

## Boundaries

Keep the preview separate from production. Leave abilities, fusion, shops,
progression, the tower, accounts, multiplayer, backend, Steam and a full
player creation editor for another time. The old tabletop remains available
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

1. **Editable originals.** The first batch covers 33 of 101 visuals. Use
   the [import report](VISUAL_LAB.md#reproducing-the-import) to group the rest
   by shared functions. Next come gradients and layered shapes, then noise,
   seeded variation, curves and context-dependent expressions. Rerun the
   entire catalog after each change. Keep unsupported entries out of the
   picker until the original behavior can be reproduced.
2. **First battle with original units.** As soon as both chosen visuals
   are supported, use them in the updated duel. The full catalog can wait.
   Keep the gameplay plan and original art separate. Compare the action at
   normal speed, paused and on replay, including the hit and death states.
3. **Cause and effect.** Trace one complete chain from trigger through
   target to consequence in the same battle. Review the whole exchange
   with Maks before expanding to simultaneous chains. Use his references
   for any new visual cues.
