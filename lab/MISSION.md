# Mission: one battle video worth watching twice

Make a 50 to 75 second gameplay video of an auto-battler fight, drawn by the real game engine. The game's designer will only watch the video and react to it. They judge with their eyes, so the video is the product and the code is throwaway.

## The game in five lines
- A unit is a **trigger** plus **abilities**. When its trigger happens, one number runs through its abilities, growing at each step.
- What one unit does wakes other units, on both teams. That is the fun: chains you didn't fully see coming.
- Repeats are a multiplier: `4 × 29`, resolved at once, never 29 separate hits.
- All chains run first, then **all damage lands at once: the slam**. Hurt and dying units can then wake more units, and it goes round again.
- Both teams share 10 triggers per turn. When they are spent, the turn ends.

## What matters, most important first
1. **Feel.** The number grows, tension builds, the slam pays off. A huge chain must feel outrageous next to a small one.
2. **Learnable.** A newcomer won't get everything on first sight, and that's fine. The same thing must always look the same way, so that after a few fights you read it without thinking. You should always sense who acts, what woke them, and where the number went.
3. **Inspectable.** The video must show the player pausing mid-chain and hovering to see everything: a unit, an ability, a number, where it came from. Show it with a visible cursor, at least twice, on different things. Make this feel good too.
4. **Looks good.** Dark, glowing, precise. Keep the unit portraits. The starting look has tiny icons lost in empty black: use the screen.
5. **Few words.** Icons and numbers carry the fight. No sentences during play. The hover text is short and human. The designer found earlier text "overcomplicated", so aim for a third of what you'd normally write. `kit::when` and `kit::does` hold good short lines. Use those or shorter. Never explain the interface on screen.

## Open and fixed
**Everything about presentation is open:** layout, camera, timing, effects, how the number travels, whether nodes sit above units or somewhere better, what is dimmed. Things the designer has liked so far, as a starting point and not a rule: nodes near their unit, numbers beside nodes, units faded until queued and lit when acting, the budget like 3/10 in the middle.

**Fixed:** what happens in the fights. Every number on screen must match the battle data. Don't invent mechanics, names or events. No unit names on screen.

**Leave out:** sound, shop, phone layout, menus, logos, title cards with slogans.

## Film
- 1280x720, 60 fps, one continuous film: battle 1, then 2, then 3. A plain cut or short transition between them.
- Battle 1 teaches the rhythm slowly. Battle 2 is a back-and-forth with interruptions. Battle 3 breaks the game.
- Repeated or trivial moments get faster. Big moments get time. Vary the pace.
- It ends on battle 3's finish.

## How to work
- Read `lab/EVENTS.md`, then `game/src/battle_lab/`. Replace `film.rs` freely, split it if you like, add shaders or meshes. Extend `kit.rs` and `main.rs` when you need to. Reuse anything in `game/src`.
- `./lab/build.sh` builds (first time about 3 minutes, then seconds). `node lab/record.mjs` records video, tiled stills or one still. See its header.
- Everything must depend only on the film time, so any frame can be drawn in any order.
- **Look at your own frames constantly**, as an art director would: tiled stills over a chain at 10 frames a second to judge motion, full-size stills to judge detail. Numbers must be readable at 1280x720 and never overlap or leave the screen, including battle 3 with 6 units a side and numbers in the thousands.
- Expect to throw away your first idea. Do at least three full rounds of watch, criticise, improve before you hand in.
- Stay in your own checkout. Don't push, open PRs, or stop processes you didn't start. Other builders share this machine: at most one build and one recording at a time. Use `/bin/ls` (plain `ls` can hang) and `ffmpeg -nostdin`.
