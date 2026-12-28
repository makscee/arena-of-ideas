# The complete game, on screen

Shop round 4 and the battle look become one game on the crate `arena_alchemy`. Rules and content: `GAME.md`. This page is what the player sees and does. Judge every choice by one question: **what does a new player look at first, and do they know what they can do?**

## Flow
1. **Open the page, you are in the first shop.** No menu, no story. The first offer sways a little until something was bought: that is the whole tutorial. Continue a stored run if there is one.
2. **Shop** as in round 4. Gold is coins in lines of three, one line for each hero it can buy (M: "make it groups of 3 so it is obvious how many units I can buy"), spent by flying to the thing bought. **The bench** (M: "should appear next to regular slots only when team is filled") is extra slots in the same row, right behind the last of a full team, with the same rings, a touch smaller (M: "like extra slots, not displayed in another part of the screen"). The second one opens when the first is taken (**A**), and an offer let go anywhere on our side of a full team lands there (**A**). Whoever comes back takes the place of the nearest. With room in the team only a place that is taken stays. An offer you can't pay for is quietly dimmed. The offers stay after a purchase, the bought one leaves a gap.
3. **The next enemy stays hidden** until the fight starts. The fight button, the tower and `game.state()` say nothing about it.
4. **Fight.** Our team stays where it stands, the offers and the bench leave, the enemy walks in. **It can be followed at 1x all the way** (M, 2026-12-28: "only repeating chains should speed up and do it slowly"): one act at a time, always the same time for each step. Only a trigger that has fired before gets quicker, 10% each time and never past three times as fast (**A**), and each new turn it calms down again.
   - **A strike** has weight (M: "strike animation should be better, it was way more impactful in the past versions"): both pull back, throw themselves at each other, meet in the middle with a white flash, a wave and the first Arena’s strike sound, stick for a moment and are thrown back. The rank behind feels it. Timed near the settings Maks accepted on 17 December.
   - **The bar** under the board grows with the fight. The first time through it shows only what was seen, and not how much is left (M: "it spoils everything, it should be built as first view of battle progresses"). Skipping shows it all. It says whose act it is by colour, red ticks up for hits on them and down for hits on us, white heads for deaths, a number where each turn begins. Click or drag anywhere on what was seen. Beside it: a step back, pause, a step forward, skip, 1x / 2x. Keys: ← → step, space pauses, S speed.
   - **The number carries on** and says so: on every ability it reads "5+3" and then becomes "8", which the next ability starts from.
   - Hover shows the same card as in the shop.
5. **After the fight, why** (M: "I can't understand exactly why I lost"): win or loss, the last blow, the biggest hit, HP of both sides over the same time as the bar, and for every unit its damage, what it gave, how often it acted, how often no trigger was left for it, and when it fell. **A press on the HP graph sets every number to that moment** (M), and what the moment itself added stands beside it in white. "Watch from here" opens the fight there, "Whole fight" goes back to the full numbers. Inside a fight that was seen, "Stats" leads back. It waits for "Continue" (**A**). Then a win lifts the tower one floor, a loss breaks a heart, and the next offers fall in, under two seconds, any click skips.
6. **The tower**: ten small floors at one edge, where you are, the champion's crown on top. Quiet. Floors 5 and 10 carry a heart: a life banked there waits beside the lives and flies in with the next win.
7. **The end.** Out of lives: how high, the team, the biggest hit, one button. Champion beaten: the team climbs onto the tower as its new top. This is the moment of the whole run, make it feel like that.

## Hands
Everything by dragging. Along the ground reorders, into a constellation fuses or stacks, off to the coins sells. Stacking must look different from fusing before the drop: the ability that grows shows its new level, power and HP stay. Reroll and freeze one click each, freeze on the offer itself. A unit that has not fought yet can't fuse. A unit that may fuse wears two linked rings on its rim, and its card says "Can fuse" or "Can fuse after a fight" (M: "no indicator of tier and whether unit has been in battle and can be fused"). One that has its three abilities wears none. A roman numeral at the foot of every portrait is its tier, the highest one after a fusion, in the colours tiers had before: grey I, green II, blue III, violet IV (M: "roman numerals colored as in past version").
**What a trigger does to its number is written on it** (M: "if triggers have a multiplier it should be clearly shown"): ½ or ¼ in red, ×2 in green, nothing when it keeps it. Its card says of what: "damage ×¼". A trigger that depends on places rings whom it listens to while the pointer is on it: the units beside it, or the way to their front. The ropes follow a unit while it is dragged along the row.
Hover on a node names every side of it, free or taken. On a taken side the neighbour steps back and the word stands in its place (M: "there's no way to see current direction text on just hover"). Illegal drops push back and never lose anything. Keys: space (pause, or start the fight), R (reroll), F stays the speed readout.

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
