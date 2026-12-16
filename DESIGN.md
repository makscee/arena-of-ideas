# The First Battle

Would you root for a creature because it has one extra point of health?
Make the exchange worth watching again before introducing abilities or strategy.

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
rendering and frame pacing before expanding the art. Keep a creature's
circular contact boundary independent of its visible shape.

## Build in order

1. **Foundation.** Start and replay the walk with two presets. Provide a
   playable preview and native launch instructions.
2. **Living creatures.** Try several animated forms. Scrub a number directly
   in an expression and see the creature change without recompiling on drag.
   Replace a number with an expression, wrap a shape, name the composition,
   expose inputs and reuse it. Editing a definition changes all its calls.
   Expand a call to edit its shared definition, including the starter creatures.
   For example, open Jelly and change how its bell pulses or how its arms move.
   Eyes are optional parts of a composition. A plain circle has no face.
   Try moving an eye, adding a second one and removing both.

   Ask Maks whether the creatures feel distinct at rest and whether he can
   reshape them directly. The duel here only demonstrates the two outcomes.
   Judge the impact of the strike in stage 4.
3. **Battlefield.** Two opposing horizontal teams of one to five float in
   black space. Adapt spacing and framing. Put yellow power and red health
   around each creature. Reveal detail on hover. Leave out persistent names,
   scenery, frames, decorative panels and cards. Try duels and full teams
   with Maks before tuning the strike.
4. **The strike.** Tune anticipation, acceleration, simultaneous contact,
   hitstop, recoil, damage feedback, sound, death and the next arrival.
   Change timing, easing and weight during replay. Repeat with Maks until
   the hit reads clearly and the survivor feels worth cheering for.
5. **Battle sandbox.** Arrange units, change stats, start, pause, replay,
   scrub, adjust speed, save and load setups, and hide controls. Try 1v1
   through 5v5 and send the 1 HP survivor into a second opponent. Maks
   accepts the complete build before it merges.

## Boundaries

Keep the preview separate from production. Leave abilities, fusion, shops,
progression, the tower, accounts, multiplayer, backend, Steam and a full
player creation editor for another time. The old tabletop remains available
at `pre-rebuild-84`. The print tools and balance experiments stand alone.
