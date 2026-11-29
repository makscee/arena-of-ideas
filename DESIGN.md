# Arena of Ideas v6 — Settled Design (Council R4)

Locked by the 4-round Council R4 for mission [games#16](https://github.com/makscee/games/issues/16).
Visual target: the full 16:9 board and a 1:1 detail slice (links on the mission card).

## Core Vision

Arena of Ideas begins with the **Unit Card** itself: a physical archival-print card whose portrait is a live, unconstrained **WGSL shader** and whose text is the **idea**, written in the simplest, most human-readable way someone actually pitched it.

Both regular cards and combined dual-color cards are creative human/community designs (never automatic math-blending).

## Card Anatomy (5:7, `card_frame.wgsl` + `card_ui.rs`)

The face renders once into a 640×896 texture (offscreen Bevy UI over the frame shader) and is re-rendered only when a stat changes.

- **Stock:** rounded SDF outer card, marbled ink in one color, or two colors flowing left → right on fusions (warm antique gilt Gold on Aegis).
- **Frame:** beveled, directional double antique-brass rail, lit from the top-left lamp; the rail breaks at the bottom centre for the creator credit (`by @handle`).
- **Header band:** bold serif **Name** on the left; on the right, enlarged and spaced, the **PWR sword-diamond** (amber diamond, sword behind it with the pommel turned down-left, away from HP) and the crimson **HP heater shield**. A buffed PWR gets an emerald `▲` halo ring (arrives with the engine's buffs).
- **Aperture:** deeply recessed, chamfered window for the live WGSL portrait (`uv`, `time`, `tilt`, `energy`); the inner walls are shaded by the lamp (top and left in shadow) and the portrait quad sits behind the face for real parallax.
- **Divider:** a brass ribbon with the **tier crest** (`I`, `II`, `III`) at its centre. Mono-color cards flank it with two small gem diamonds in their color; fusions put the parents either side: `SPORE [III] HOLLOW`. Never the words "Idea" or "Fusion".
- **Idea box:** generous serif copy, legible at board scale.

### Rich text (native Bevy `TextSpan`)

Card copy is authored in a small markup (`src/rich_text.rs`) and rendered as spans:

| Markup | Looks like |
|---|---|
| `[t:On strike:]` | bold dark trigger |
| `[d:1 damage]` | burnt-ember damage (distinct from HP crimson) |
| `[p:+2 PWR]` | amber bold power, never broken across lines |
| `[la:Shield ×1]` | `◈ SHIELD ×1`, lane aura: card-colored bold uppercase at 0.85em |
| `[ta:Hollow Oath]` | `✦ HOLLOW OATH`, team aura, same treatment |
| `[c:↳ Inherited from Ember]` | unified cobalt-indigo ink for copied or inherited lines |

Glyph and name are joined by a narrow no-break space. No underlines, no strikethrough, no OpenType small-caps. Destinations are explicit (`to my lane`, `to your team`). PT Serif lacks the marks, so they come from DejaVu Sans Bold.

## The Board (16:9, `layout.rs`, `board.rs`, `hud.rs`)

One 1920×1080 design space: the 3D camera's FOV and the UI scale follow the window, so every lane sits at its design pixel at any size (letterboxed when the window isn't 16:9).

- **Lanes:** 5 × 2 (Enemy top, You bottom), 224×314 each, 318px symmetric gutters, 41px between lanes.
- **Desk:** dark walnut with long horizontal grain under a warm top-centre lamp; a brass midline with a centre diamond between the rows.
- **Sockets:** every lane is a solid recessed groove with corner L-brackets (no dashed borders); empty ones read `LANE n · EMPTY`. A socket glows brass while a carried card is over it.
- **Contact shadows** sit behind each card on the desk, so resting bottom aura tabs stay vivid.
- **Left gutter, Team Flank:** `ENEMY · TEAM AURAS` and `YOU · TEAM AURAS`, with collapsed `✦` parchment banners that lift and expand on hover or trigger.
- **Right gutter:** lives per side (`3 / 3 Lives ◆◆◆`) and one Battle Beat Log (round, lane, the current strike with its damage and HP change, then the recent beats).
- **Bottom dock:** Fight / Pause / Step / 1×–2× Speed / Reset. The gold button is what Space does next.

## Battle Rules

- **Board:** in prep, drag 1 unit per lane (up to 5).
- **Stacked units (summons only, peeking top):** summons drop on **top** of a lane's stack. Only the top unit strikes and absorbs direct hits; every buried unit still triggers its ability. Show up to 2 buried headers plus an unambiguous `+N more` cap (click the stack to fan it), so extreme or infinite combos never break the UI.
- **Lane auras (`◈`, tucked bottom):** live on the lane and linger on empty lanes. Up to 2 vivid tabs plus a separate bounded `+N auras` cap. On hover or trigger they pop out with a solid brass tether in the lane gutter and spend charges in archival serif (`1 → 0`, spent charges dim).
- **Team auras (`✦`, left flank):** affect the whole row; collapsed banners at rest, lifting and expanding on hover or trigger.
- **Cadence:** Start of Battle → alternating left→right lane beats (`You 1 → Enemy 1 → You 2 …`), the first mover flips each round → the active top unit strikes the opposite lane, or the nearest living enemy (ties go left), one way → death and ally-death triggers → escalating anti-stall fatigue after Round 8 (or any 0-damage round).
- **After the fight:** teams return intact; losing costs a run life.

## What is live

| Part | Slice |
|---|---|
| R4 card anatomy, rich text, 16:9 board, dock, Beat Log, lives, drag → Fight → Reset walk on a stub engine (`walk.rs`: plain PWR/HP strikes on the cadence above) | 1 |
| Foundation cards Maks picks and tunes | 2 |
| Headless engine `src/battle.rs`: stacks, auras, triggers, idea copy, fatigue, a `BattleEvent` trace (off the board until slice 4) | 3 |
| Stacks and auras on the board, team aura banners, choreography | 4 |
| Presets, heavy-stack stress, Retina captures, 60 FPS | 5 |

## The Five Colors (Fluid Philosophical Pie)

Each color represents a mindset, visual mood, and loose mechanical pull, never a rigid one-ability house. Keywords can cross colors when an idea earns it. Regular cards have **1 color**; combined cards smoothly blend **2 colors** across the outer border.

1. **Gold** — *Order, Light, Resolve* (protection, shields, buffs, formation)
2. **Crimson** — *Fury, Spark, Momentum* (aggression, burst, tempo, reckless power)
3. **Cobalt** — *Mind, Mirror, Precision* (copying, disruption, timing, rule-bending)
4. **Emerald** — *Growth, Wild, Abundance* (scaling, summoning, multiplying, evolution)
5. **Violet** — *Void, Pact, Entropy* (death triggers, sacrifice, drain, decay, power at a price)
