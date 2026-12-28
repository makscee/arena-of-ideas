# Shop, round 3: directions you can read, and a table that feels quick

Maks played round 2 (`5088d4146`) and likes it very much. Keep its look, physics, ropes, fusion and seal. Two things to fix.

## 1. Directions (the main point)

Maks: "there is no easy way to understand what the ability and trigger nodes offer in terms of direction, there's no way to inspect what each direction would provide. For player it is very important to understand possible placements to find the optimal strategy." And: "it has to be very easy to understand how they work and what is available."

How it works in the rules (`lab/rules/engine.js`, `io`): a trigger or ability offers up to four sides. Whatever is put on a side acts on the target that side gives. So a node is worth something for what it opens, not only for what it does. Today that is hidden: small arrows, a symbol without words, only for free sides, and "that enemy" where the rules say "the attacker".

A player must be able to do all of this without being told how:
- **At rest**, see for every node, shop units included, which sides it opens and whether each reaches ours or theirs.
- **Inspect** a trigger or an ability and read every side it offers in plain words, next to that side: "the attacker", "the same target", "a random ally". Taken sides and sides blocked by a neighbour are shown too, and look different from open ones. Sides it does not have are visibly absent.
- **Know whom the words mean**: the units a side can reach light up. "Random" looks different from "exactly this one".
- **Compare all places** while an ability is in the hand: every place it can go shows at once what this ability would do there. The nearest one is the loudest.
- **See what comes along**: "the same target" is passed on. If moving a node changes whom the abilities behind it reach, show that before the drop.
- **Judge a fusion before the drop**: what the other unit's nodes would open here. After it, both triggers can be compared by their sides, not only by name.

The words come from the rules, exact, from one place. Do not shorten them into something vaguer. Sizes: readable at 1280x720 without leaning in; the current cards and marks are too small.

Bring **three different ways** to do this in the same playable page, switched with the keys 1, 2 and 3 at any moment, with a small label of which one is on. Different ideas, not three sizes of one. For example: words on the open places around the node; lines from every open place to the real units at once; an enlarged map of the node on hover. Your own ideas are welcome. Say which one you would pick.

With five full units it must still be calm at rest. Detail comes on hover and drag.

## 2. The cursor and the speed

Maks: the cursor "doesn't use the system cursor", "doesn't feel as snappy, guess the whole game is not that snappy".

- Keep the drawn cursor in play (Maks: "I didn't mind the cursor itself, no reason to switch to system one"). The slowness behind it is the problem, felt on the laptop's own display.
- What is held sits exactly under the cursor from the first frame. Springs are for what follows, never for the held thing itself. Hover, press and drop answer in the same frame. Check every eased value and delay between an input and its first visible answer.
- Measured facts are just below. Test in a real window the size of a Retina screen, not only 1280x720. Your round 2 test was at 1280x720.

### Measured on m4 with your round 2 page (headless Chromium, Metal)

- **Large Retina windows drop to about 30 fps after two purchases.** 1920x1080 @2x: 60 fps at the start, 31 after two buys, and it stays there through a fight and back in the shop. 1440x810 @2x held 60 through two fights. 2560x1440 @1x is fast (about 2 ms a frame), so it is the scale factor (`labScale`), not the pixel count: 2.7 is fine, 3 is not.
- **Cause, from a CPU profile at 1920 @2x:** about 22 ms a frame in `texSubImage2D` and 5 ms in `ab_glyph` outline drawing. That fits egui's font atlas: `epaint` `fonts.rs` `begin_pass` rebuilds the atlas when `fill_ratio() > 0.8`, and with this many text sizes one frame fills it again, so it rebuilds every frame. The profile is measured, the atlas explanation is read from the source: confirm it. Likely fix: a small fixed set of text sizes, and animated text scaled as a mesh instead of laid out at a new size each frame.
- **The build is not the problem.** opt-level 3 without debug assertions gave the same times as the current `lab` profile.
- The first seconds have one stall of about 0.5 s.
- `canvas.width` read 1920 in a 1920 @2x window. Check that the picture is drawn at the real pixels and is not upscaled.
- **On the laptop's own size the frame rate is not the problem.** Zen (Maks's default browser, Firefox-based) and Chrome, hidden, about 1200 to 1440 wide @2x: both 60 fps with 2 units and with 5 fused units and 12 links, also while dragging and fighting. Script time per frame is 5 to 7 ms in Zen, 3 to 5 in Chrome. `node lab/perf/browsers.mjs PAGE zen|chrome [TEAM]`. So look for the slow feeling in delay and in timing: frames between input and picture, and every wait, ease, settle and arrival the player sits through (hover, card, grab, buy, new offers, fusion, seal, back from a fight). List them with their lengths and cut the ones that hold the player back.
- Not measured: the delay from a mouse move to the picture. The drawn cursor can only move when a frame is done, so it trails the system one even at 60 fps. Measure it for a held unit, before and after.

## Keep in mind, not now

Next stage merges shop and battle into a real playable game. Maks noticed that abilities changed what they do ("like bomb and plague") and that descriptions do not match how the game works. Do not fix that now, and do not add to it: keep words and behaviour in data, not in drawing code.

## Hand in

`out/opus/play3.html` (the name must start with `play`), a film `r3.mp4` of the three ways on the same units, one after another, and `r3.png`. Give frame times before and after at 1280x720, 1728x972 @2x and 2560x1440 @2x. Commit on `exp-shop-opus`, do not push.
