> Round 2 changed some of this. Read `ROUND2.md` after it. Where they differ, round 2 wins.

# Mission: one shop video that makes you want to build

Make a 60 to 80 second gameplay video of the shop of an auto-battler, drawn by the real game engine. A player builds a team by dragging, then it fights. The game's designer will only watch the video and react to it. They judge with their eyes, so the video is the product and the code is throwaway.

**The point: the player builds the exact constellation that lights up in battle a moment later.** Building should feel like alchemy: simple dragging, hunting for a chain that breaks the game.

Watch the battle first, it is loved and it is the world your shop lives in: `/Users/admin/drafts/arena-experiments/03-battle/out/opus/r1.mp4`, then `r2.mp4` beside it. The newest look is already in this code: at rest the constellation keeps its real shape, and it straightens when triggered. The designer on it: "I like the dots behind and how they bent, how we see the constellation but that it straightens up when triggered".

## The game in six lines
- A unit is a **trigger** plus **abilities**. When its trigger happens, one number runs through its abilities and grows at each step.
- What one unit does can wake other units. That is the fun: chains and loops.
- Only the front unit strikes, so order in the row matters.
- In the shop you take 1 of 3 offers and then get three new ones. Rerolls are free and endless.
- **Fusing** two units adds their power and HP and joins their abilities into one constellation. It is the heart of the game.
- A fused unit has one active trigger. The others are kept beside it and can be swapped in.

## What matters, most important first
1. **Feel.** Picking up, carrying, snapping, fusing: every drag feels physical and good. A fusion is an event. Watching it, your hand should want to do it.
2. **Obvious.** At every moment you can tell what is in the hand, where it can go and what will happen if you let go. Rearranging and fusing must never be confused.
3. **Calm.** The designer called an earlier version overwhelming: it showed every possible arrow all the time. At rest, show only the units and their constellations. Possibilities appear when something is picked up or hovered, and leave again.
4. **Same world as the battle.** Same portraits, constellations, icons, colours, dots. When the fight starts nothing is swapped out: what you built is what lights up.
5. **Looks good.** Dark, glowing, precise. Use the screen. Everything readable at 1280x720, nothing overlapping or cut off.
6. **Few words.** Icons carry it. Hover text is a few short human words: `kit::when` and `kit::does` hold good lines, but they expect a number, and the shop has none, so shorten them. Never explain the interface on screen.

## Decided by the designer. Don't change these
- **Where you drop decides.** Drag along the ground = rearrange, the others slide aside to make room. Lift into another unit's constellation, up in the stars = fuse, the two reach for each other and show the joined shape before you let go. Same grab for both. As soon as a unit is picked up, the constellations that can take it show it. Offers work the same: to the ground to place, into a constellation to fuse at once.
- The unit you drop onto keeps its place and its active trigger. The other trigger sits small beside it. Dragging it onto the active one swaps them, and that is easy to see and do.
- **No chain numbers before the battle.** No forecast, no damage totals. Where the number will appear in battle, the trigger shows what the number will come from, "easy to intuit": power, HP, damage or Shield, in the same colours as the stats and the battle. Zero shows as an empty ring. In the fight, that mark turns into the real number.
- Power, HP and ability levels stay visible, small.
- Drag and drop, no extra screens, no menus, minimal. Hover inspects nearly everything.
- The battle's look and its rules. No invented heroes, abilities, names or mechanics. No unit names on screen. No prices or coins.

Everything else is open: layout, camera, how things are lit, how fusing looks, how links between units show, how the offers arrive, how the fight takes over.

## Film
- 1280x720, 60 fps, one continuous take with a visible cursor, no cuts. The cursor moves like a person: it speeds up, slows, lands a bit off, hesitates once or twice.
- Play the session in `lab/SESSION.md` in order. It is short on purpose. Give time to the first fusion, the ability that moves to a better spot, and the loop that closes. Rerolls are quick.
- **In one drag show the difference:** carry the unit along the ground so the row makes room, then lift it into the stars and fuse.
- End with the whole fight, drawn by the battle code that is already there. The fight takes about 13 seconds as it is. Its first number must be recognisably the thing you built.

## How to work
- Read `lab/SESSION.md`, `lab/EVENTS.md`, then `game/src/battle_lab/`. `shop.rs` is a crude starter: replace it, split it, add shaders or meshes. Extend `kit.rs` and `main.rs` if you need to. Change `film.rs` and `score.rs` only where the shop has to flow into the fight, because someone else owns the battle look.
- `./lab/build.sh` builds, `node lab/record.mjs` records video, tiled stills or one still (see its header).
- Everything depends only on the film time, so any frame can be drawn in any order. Keep where things are and how they react apart from the scripted cursor, because the next step is a version a real hand can drag.
- **Look at your own frames constantly**, as an art director would: tiled stills at 10 a second over each drag to judge motion, full-size stills to judge detail. Pause on any frame of a drag: is it clear what happens if you let go now?
- Expect to throw away your first idea. Do at least three full rounds of watch, criticise, improve before you hand in.
- Stay in your own checkout. Don't push, open PRs, or stop processes you didn't start. Others build on this machine: at most one build and one recording at a time. Use `/bin/ls` (plain `ls` can hang) and `ffmpeg -nostdin`. Don't start other agents.
