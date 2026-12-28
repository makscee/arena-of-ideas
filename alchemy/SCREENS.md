# The complete game, on screen

Shop round 4 and the battle look become one game on the crate `arena_alchemy`. Rules and content: `GAME.md`. This page is what the player sees and does. Judge every choice by one question: **what does a new player look at first, and do they know what they can do?**

## Flow
1. **Open the page, you are in the first shop.** No menu, no story. The first offer sways a little until something was bought: that is the whole tutorial. Continue a stored run if there is one.
2. **Shop** as in round 4. Gold is a row of coins, spent by flying to the thing bought. An offer you can't pay for is quietly dimmed. The offers stay after a purchase, the bought one leaves a gap.
3. **The next enemy stays hidden** until the fight starts. The fight button, the tower and `game.state()` say nothing about it.
4. **Fight.** Our team stays where it stands, the offers leave, the enemy walks in. Same battle look, pause on click or space, hover for the same card as in the shop, a speed switch 1x / 2x, skip. A chain between units shown in the shop must be recognisable when it runs in the fight: same rope, same colour, same nodes.
5. **Result** in the same place, no dialog: a win lifts the tower one floor, a loss breaks a heart, then the next offers fall in. Under two seconds, any click skips.
6. **The tower**: ten small floors at one edge, where you are, the champion's crown on top. Quiet. Floors 5 and 10 carry a heart: a life banked there waits beside the lives and flies in with the next win.
7. **The end.** Out of lives: how high, the team, the biggest hit, one button. Champion beaten: the team climbs onto the tower as its new top. This is the moment of the whole run, make it feel like that.

## Hands
Everything by dragging. Along the ground reorders, into a constellation fuses or stacks, off to the coins sells. Stacking must look different from fusing before the drop: the ability that grows shows its new level, power and HP stay. Reroll and freeze one click each, freeze on the offer itself. A unit that has not fought yet can't fuse. Show that on the unit itself, quietly and without words (for example its ring is still open and closes after the first fight), so the player learns it by looking. The same for a unit that already has its three abilities. Illegal drops push back and never lose anything. Keys: space (pause, or start the fight), R (reroll), F stays the speed readout.

## Quiet
The word and line budget of round 4 holds everywhere. New words on all these screens together: "Win", "Loss", "Floor 7", "New run" and numbers. An icon, a place or a motion says the rest. One accent at a time. Our side teal, theirs violet, gold only for "you can do this now".
- Orange and brown must be told apart at a glance. Strength may take another colour.
- Heroes have names (GAME.md). They show on the unit's card only.
- Skeleton and Treant have their own portraits.

## Feel
Snappy first: any input answers in the same frame, nothing the player already knows makes them wait. Then weight: buying, fusing, stacking, sealing, a level going up, a new record hit, losing a heart, beating the champion each have their own small moment, and bigger things are bigger. Sound: use the files in `game/assets/sfx` and `game/assets/music`, only where they fit, with a mute key M. No sound is better than a wrong one.

## Must work
- 1280x720 up to a full Retina laptop window at 60 frames, in Zen (Firefox) and Chrome. One self-contained `play.html`, also inside a sandboxed page (no storage: keep going without it).
- 5 of ours, 5 offers, 14 units in a fight, eight abilities on a unit, numbers up to 1e9.
- **Two ways to drive it, for tests and for film**, both through the real mouse handling: a script of pointer events, and `game.state()` as JSON (gold, offers, team, places on screen of every unit, node and button, what is legal). With a fixed time step a script gives the same frames every time, so a played run can be filmed at 60 fps offline: `node alchemy/record.mjs run.json out.mp4`.

## Where
`game/src/alchemy`, its own binary. The experiments it grew from are on the branch `exp-shop-opus`. The gallery of heroes is `alchemy/gallery`.
