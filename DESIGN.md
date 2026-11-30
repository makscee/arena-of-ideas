# Arena of Ideas v6 — Settled Design (Council R4)

Locked by the 4-round Council R4 for mission [games#16](https://github.com/makscee/games/issues/16).
Visual target: the full 16:9 board and a 1:1 detail slice (links on the mission card).

## Core Vision

Arena of Ideas begins with the **Unit Card** itself: a physical archival-print card whose portrait is a live, unconstrained **WGSL shader** and whose text is the **idea**, written in the simplest, most human-readable way someone actually pitched it.

Both regular cards and combined dual-color cards are creative human/community designs (never automatic math-blending).

## Card Anatomy (5:7, `card_frame.wgsl` + `card_ui.rs`)

The face renders once into a 640×896 texture (offscreen Bevy UI over the frame shader) and is re-rendered only when a stat changes.

- **Stock:** rounded SDF outer card, marbled ink in one color, or two colors flowing left → right on fusions (warm antique gilt Gold on Knight).
- **Frame:** beveled, directional double antique-brass rail, lit from the top-left lamp; the rail breaks at the bottom centre for the creator credit (`by @handle`).
- **Header band:** bold serif **Name** on the left; on the right, enlarged and spaced, the **PWR sword-diamond** (amber diamond, sword behind it with the pommel turned down-left, away from HP) and the crimson **HP heater shield**. A buffed PWR gets an emerald `▲` halo ring (arrives with the engine's buffs).
- **Aperture:** deeply recessed, chamfered window for the live WGSL portrait (`uv`, `time`, `tilt`, `energy`); the inner walls are shaded by the lamp (top and left in shadow) and the portrait quad sits behind the face for real parallax.
- **Divider:** a brass ribbon with the **tier crest** (`I`, `II`, `III`) at its centre. Mono-color cards flank it with two small gem diamonds in their color; fusions put the parents either side: `MIMIC [III] NECROMANCER`. Never the words "Idea" or "Fusion".
- **Idea box:** generous serif copy, legible at board scale.

### Rich text (native Bevy `TextSpan`)

Card copy is authored in a small markup (`src/rich_text.rs`) and rendered as spans:

| Markup | Looks like |
|---|---|
| `[t:On strike:]` | bold dark trigger |
| `[d:1 damage]` | burnt-ember damage (distinct from HP crimson) |
| `[p:+2 PWR]` | amber bold power, never broken across lines |
| `[la:Shield ×1]` | `◈ SHIELD ×1`, lane aura: card-colored bold uppercase at 0.85em |
| `[ta:Vengeance]` | `✦ VENGEANCE`, team aura, same treatment |
| `[c:↳ Inherited from Knight]` | unified cobalt-indigo ink for copied or inherited lines |

Glyph and name are joined by a narrow no-break space. No underlines, no strikethrough, no OpenType small-caps. Destinations are explicit (`to my lane`, `to your team`). PT Serif lacks the marks, so they come from DejaVu Sans Bold.

## The Board (16:9, `layout.rs`, `board.rs`, `hud.rs`, `aura_ui.rs`)

One 1920×1080 design space: the 3D camera's FOV and the UI scale follow the window, so every lane sits at its design pixel at any size (letterboxed when the window isn't 16:9).

- **Lanes:** 5 × 2 (Enemy top, You bottom), 224×314 each, 318px symmetric gutters, 41px between lanes.
- **Desk:** dark walnut with long horizontal grain under a warm top-centre lamp; a brass midline with a centre diamond between the rows.
- **Sockets:** every lane is a solid recessed groove with corner L-brackets (no dashed borders); empty ones read `LANE n · EMPTY`. A socket glows brass while a carried card is over it.
- **Contact shadows** sit behind each card on the desk, so resting bottom aura tabs stay vivid.
- **Left gutter, Team Flank:** `ENEMY · TEAM AURAS` and `YOU · TEAM AURAS`, with collapsed `✦` parchment banners that lift and expand on hover or trigger.
- **Right gutter:** lives per side (`3 / 3 Lives ◆◆◆`), one Battle Beat Log (round, who and what fired, what it did, then the three beats before it), and an Encounter Presets panel (`1–4`: Standard, Vanguard, Pack & Crypt, Heavy Stack stress test).
- **Playback (`replay.rs`):** Fight runs the engine once; its trace plays back beat by beat (each round start, strike, idea that fires, fatigue). A strike tilts and lunges the striker, draws a lance between the stacks (ember on a hit, brass when an aura stopped it, with a deflection ring and a `−n` chip). An idea lifts and glows its card; summons drop onto their stack; a copied idea re-renders in cobalt-indigo with `↳ Copied from …` or `Inherited from …`; buffed PWR gets an emerald halo.
- **Bottom dock:** Fight / Pause / Step / 1×–2× Speed / Reset. The gold button is what Space does next.

## Battle Rules

- **Board:** in prep, drag 1 unit per lane (up to 5).
- **Stacked units (summons only):** a summon goes **in front of** the units already in its lane. Only the front unit strikes and takes hits; every unit behind it still uses its idea. Show up to 2 covered headers plus an unambiguous `+N more` cap (click the stack to fan it), so extreme or infinite combos never break the UI.
- **Lane auras (`◈`, tucked bottom):** live on the lane and linger on empty lanes. Up to 2 vivid tabs plus a separate bounded `+N auras` cap. On hover or trigger they pop out with a solid brass tether in the lane gutter and spend charges in archival serif (`1 → 0`, spent charges dim).
- **Team auras (`✦`, left flank):** affect the whole row; collapsed banners at rest, lifting and expanding on hover or trigger.
- **Cadence:** Start of Battle → alternating left→right lane beats (`You 1 → Enemy 1 → You 2 …`), the first mover flips each round → the front unit strikes the opposite lane, or the nearest living enemy (ties go left), one way → death and ally-death triggers → escalating anti-stall fatigue after Round 8 (or any 0-damage round).
- **After the fight:** teams return intact; losing costs a run life.

## What is live

| Part | Slice |
|---|---|
| R4 card anatomy, rich text, 16:9 board, dock, Beat Log, lives, drag → Fight → Reset walk | 1 |
| The 12 foundation cards (below) as `CardDef`s with their aura defs and copy, 15 hot-reloading WGSL portraits (12 cards and 3 tokens), the tray of 12 and an enemy lineup on the walk's table; `CardDef::unit_spec()` hands each card to the engine | 2 |
| Headless engine `src/battle.rs`: stacks, auras, triggers, idea copy, fatigue, a `BattleEvent` trace | 3 |
| The engine on the board (the stub is gone): stacks with buried headers, `+N more` and a fan, lane-aura tabs and pop-outs with tethers, Team Flank banners, beat choreography and the Beat Log; the engine gaps below closed | 4 |
| Quick encounter presets (`Standard`, `Vanguard`, `Pack & Crypt`, `Heavy Stack` stress test exercising `+N more` and `+N auras` live), clickable `+N more` and hoverable `+N auras` pop-outs, Retina m4 captures, 60 FPS check | 5 |

## Foundation cards (`src/cards.rs`, slice 2)

Plain archetypes a Super Auto Pets or Hearthstone player reads at a glance, picked after a 3-provider council and Maks's "Build all 12". Words on cards: **ally** = another of your units; **opposite enemy** = the front enemy in the same lane; **in front of me** = the summon covers me in my lane, fights for me, and I keep my idea.

| Card | Tier · color | PWR/HP | Idea | Teaches |
|---|---|---|---|---|
| Knight | I Gold | 1/2 | Start of battle: Add ◈ SHIELD ×2 to my lane. | lane aura |
| Captain | II Gold | 1/4 | Start of battle: Add ✦ ARMOR to your team while I live. | team aura |
| Reaper | II Violet | 1/3 | Start of battle: Add ✦ VENGEANCE to your team. | team aura, ally death |
| Beastmaster | II Emerald | 1/2 | Start of rounds 1–3: Summon a 1/1 Wolf in front of me. | summon in front, covered unit's idea |
| Dragon Egg | I Emerald | 0/2 | On death: Summon a 3/2 Dragon in my lane. | on death |
| Necromancer | II Violet | 2/3 | When an ally dies (once per round): Summon a 1/1 Skeleton in its lane. | ally death |
| Mimic | II Cobalt | 2/3 | Start of battle: Copy the opposite enemy's idea. | idea copy |
| Apprentice | II Cobalt | 2/4 | When an ally with an idea dies: Copy its idea, replacing mine. | idea mutation |
| Dual Wielder | I Crimson | 2/2 | Strikes twice. | multi-strike |
| Archer | I Crimson | 2/2 | Start of battle: Deal 1 damage to the opposite enemy. | tempo |
| Lich | III Cobalt/Violet (MIMIC × NECROMANCER) | 2/3 | When an enemy dies (once per round): Summon a 1/1 Skeleton in front of me with its idea. | fusion: copy + death |
| Pack Leader | III Emerald/Crimson (BEASTMASTER × DUAL WIELDER) | 1/3 | Start of rounds 1–3: Summon a 1/1 Wolf in front of me. It strikes twice. | fusion: summon + multi-strike |

Tokens have no idea: Wolf 1/1, Dragon 3/2, Skeleton 1/1 (a Lich's Skeleton shows the copied line in indigo).

Auras:
- **◈ SHIELD** (lane): blocks the next strike on a unit in this lane; uses 1 charge.
- **✦ ARMOR** (team): strikes on your units deal 1 less damage (min 1).
- **✦ VENGEANCE** (team): when one of your units dies (once per round), your units gain +1 PWR.

Rulings:
- Start of battle resolves in lane order, yours first, and shares round 1's once-per-round limit; a copied Start of battle idea fires at once.
- A dying unit's own On death resolves before ally-death and enemy-death ideas.
- Only printed ideas can be copied: never a token's, and never a copy idea (Mimic, Apprentice, Lich). With nothing copyable, Lich summons a plain Skeleton and Mimic or Apprentice keep their own idea. This, once-per-round limits and the 3-round summon window are what close every loop.
- Team auras last the battle unless the card says "while I live". SHIELD applies before ARMOR; both affect strikes only (Archer's damage goes through).
- Two Necromancers each raise their own Skeleton (each once per round). Same-name team auras don't stack: a second Captain adds an owner, and ARMOR lasts while either lives.

Every card plays exactly as printed: slice 4 closed the engine gaps (round windows and once-per-round limits, enemy-death triggers, summoning into an ally's lane and in front of me, copy that replaces, printed-only copies, "while I live" team auras, ARMOR's min 1), each with an engine test in `src/battle/tests.rs`.

## The Five Colors (Fluid Philosophical Pie)

Each color represents a mindset, visual mood, and loose mechanical pull, never a rigid one-ability house. Keywords can cross colors when an idea earns it. Regular cards have **1 color**; combined cards smoothly blend **2 colors** across the outer border.

1. **Gold** — *Order, Light, Resolve* (protection, shields, buffs, formation)
2. **Crimson** — *Fury, Spark, Momentum* (aggression, burst, tempo, reckless power)
3. **Cobalt** — *Mind, Mirror, Precision* (copying, disruption, timing, rule-bending)
4. **Emerald** — *Growth, Wild, Abundance* (scaling, summoning, multiplying, evolution)
5. **Violet** — *Void, Pact, Entropy* (death triggers, sacrifice, drain, decay, power at a price)
