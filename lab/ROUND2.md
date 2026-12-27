# Round 2: your shop, made real

The designer watched all three films and picked yours: "okay the opus one looks really nice", "the physics feel of it was awesome, I really liked the Opus variant in general", "the rope lines on chains look awesome". Keep the weight, the bending dots, the taut thread, the whirl, the calm, the arrangement. This round fixes what they named and turns the film's table into one a real hand can play.

`lab/MISSION.md` still holds, except where this page differs.

## What the designer said, and what it means

1. **Trigger: pick once, at the fusion, then it is final.** "you pick once then commit, so no need to make the visual have them all stacked". No spare triggers afterwards, nothing orbiting, no swap later. Suggested, open to better: the whirl ends with both triggers standing side by side and everything else holding its breath. Hovering one shows the unit as it would be with it, ropes included. A click takes it, the other burns away.
2. **Abilities can be reordered always.** Any ability, any unit in the row, any time, to any free arrow or in front of another ability.
3. **Directions must be readable.** "it's kinda hard to see what the direction will do, each direction is a different target or even per node, some directions are not possible in certain nodes, it should be easy to read this or at least see possible directions". Every trigger and ability has its own arrows, each reaching someone: itself, an ally, the front enemy, a random enemy and so on (`arrows` and `who` in the rules).
   - At rest: a quiet hint of which directions exist, and whom each used link reaches. An earlier version drew every arrow loudly all the time and was "overwhelming", so whisper.
   - While an ability is in the hand, or a node is hovered: every possible place clearly says whom it would touch, and impossible directions show nothing.
   - At the place you are about to drop it, show it in the world: a line to that very portrait, or towards the enemy side, aimed at one or scattered over many for a random target. A still frame of any drag should answer "if I let go here, whom does it hit?"
   - Same target, same mark, everywhere: shop and hover. Few marks, learnable.
4. **Ropes never disappear because of order.** In r1 they vanished after the first reorder. Every link in `links` has a rope as long as it is true, softly at rest, brighter when touched. They must hold up with many connections: loops, both ways between two units, across several units, several into one trigger, five units in the row. Tell apart who wakes whom. `maybe` links look less certain.
5. **Fusing combines the portraits.** The game already does this: it draws the parents' portraits on top of each other inside one ring (`FusionLayer` in `game/src/main.rs`, one Spirit layer per hero, only the top one draws the frame). Use `looks`, each layer in its own hero's colour. Let the ring carry all the unit's `colors`. The fused portrait must also be in the preview, the whirl and the fight. This is the moment of the film: two beings become one.
6. **Only different colours fuse.** A unit's colour is its hero's house, and its abilities have the same colour. While a unit is in the hand, only constellations that can take it invite it, clearly (the gold rings in Astra's film `04-shop/out/astra/r1.mp4` at 21 s read better than your thin dashes). Two that share a colour push each other away like equal magnets. That fits your physics.

Also: carried units covered their neighbours before the row made room. The start button used the Strike icon, so give it its own. In the first fusion the held portrait crowded the target.

## The rules are live now

`lab/rules/shop.js` replaces the recorded session. `node lab/rules/test.js show` tests it and prints the new story. Bundle `engine.js`, `battle.js`, `shop.js` and `session.js` into the page and call them from Rust as JSON strings (`rules.call`). Plain units go in and out: `looks` (host first), `colors`, `source`, `nodes` with `who` and `side`, `spots`, and `arrows` (every direction of every node: `who`, `side`, `child` if used, `free`).

`make, canFuse, fuse(a, b, trigger), without(unit, key), move(unit, key, {from,dir} or {before}), links(team), deal(seed), foes(level, seed), battle(team, foes, seed)`. `battle` returns what `kit::fight()` used to load, plus `looks`.

Portrait colours: take each hero's own colour as `kit::look_rgb` does, and add the missing heroes (Fighter, Fodder: 184,97,37. Physician, Nurse: teal. Cursed, Ritualist, Pit: purple. Sexton: pink). An ability has its hero's colour. If brown and orange are hard to tell apart, say so in your reply, don't invent new colours.

## Hand in two things from the same table

**A. The film**, 65 to 85 seconds, `/Users/admin/drafts/arena-experiments/04-shop/out/opus/r2.mp4` and `r2.png`. The scripted hand plays the live rules with the deals of `session.js`:
1. Hover the Caster's trigger or ability and its directions. Take it.
2. One or two quick rerolls. The Guardian goes in front: two ropes, a loop. Slide the Caster to the front, the ropes follow.
3. Pull the Guardian's Shield around its trigger: enemy side, itself, ally. Leave it on the ally. This teaches directions, so give it room.
4. The Detective goes to the back, then along the ground and up into the Caster. Both triggers: hover the wrong one and the ropes fall slack, take the right one. Portraits join.
5. Expose sits after the hit. Move it in front. The hit now reaches a random enemy, so pull it straight up: same target.
6. A blue unit over the blue constellation: pushed away. Let go, it returns.
7. The Injector goes to the front, the Fighter fuses into it straight from the offers, Strike is picked.
8. The fight: 4, 14, 34, 74, 154, the last one on the tenth trigger. The loop they built doubles every time. It must feel like it.

**B. The same table with a real mouse**: the page with `#play` in its address. Real pointer, `deal(seed)` offers, endless rerolls, up to five units (shrink things as the battle does), every rule above, any order of actions, nothing from the script. Start runs a real battle against `foes(level, seed)`, a click skips it, then back to the shop with the same team, one level up on a win. Hovering works everywhere. Nothing may get stuck: letting go outside the window, grabbing during a whirl, dropping on nothing, clicking fast. Drive it with a real Playwright mouse through at least 200 random actions and fix what breaks. It must hold 60 fps on this machine. It has to be one self-contained HTML file. Copy it to `/Users/admin/drafts/arena-experiments/04-shop/out/opus/play.html`.

Do A first, but build the table so that B is the same code.

Also hand in `ropes.png`: 12 stills of random full teams with many links, as proof for point 4. And look at them.

## Working
Merge `exp-shop-kit` into your branch first. Three rounds of watch, criticise, improve, at 10 frames a second over every drag. Compare with r1: if the feel got worse somewhere, go back. Commit on `exp-shop-opus`, don't push, don't start other agents. When something slow can be split into independent parts, run them side by side, but only one build and one recording at a time.

Reply in under 250 words: how each of the six points now works, film times, what is still weak, what the random mouse run found, the commit.
