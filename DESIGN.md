# Arena of Ideas v6 — Settled Design (Council R4)

Locked by the 4-round Council R4 for mission [games#16](https://github.com/makscee/games/issues/16).
Visual target: the full 16:9 board and a 1:1 detail slice (links on the mission card).

## Core Vision

Arena of Ideas begins with the **Unit Card** itself: a dark-fantasy `2×2` pixel-art ordered dot-dither card rendered bit-identically across Native Bevy and Browser WASM by the pure-Rust `arena_card_render` crate (`crates/arena_card_render/`), whose portrait is a declarative 6-stage procedural recipe (`assets/cards/recipes.json`) with live time modulation and whose text is the **idea**, written in the simplest, most human-readable way someone actually pitched it.

Both regular cards and combined dual-color cards are creative human/community designs (never automatic math-blending).

## Card Anatomy (5:7, `crates/arena_card_render/` + `src/card_ui.rs`)

Each card's static chrome (`640×896` RGBA8) is baked once into a cached `CachedUnitChrome` buffer (and re-baked only on stat, buff, copied-idea, or hot-reload changes). Only the `516×332` portrait aperture re-composites in-place for live animations and 3D tilt parallax, uploaded directly to `CardSurfaceMaterial` for directional studio tilt sheen and combat hit flash.

- **Stock & Chrome:** rounded SDF card silhouette with crisp `2×2` Bayer/checkerboard dot-dithered borders and per-color architectural ornament (`assets/cards/palettes.json`). Dual-color fusions use an arbitrary-angle `FusionSeam` (`0°..360°`) snapped to the `2×2` grid anchored at the portrait center, mirrored locally onto the Tier octagon with color-locked recessed origin nameplates (`MIMIC ◆ III ◆ NECROMANCER`).
- **Header band:** bold PT Serif **Name** on the left (auto-fitted); on the right, the **PWR sword-diamond** (amber diamond; gains an emerald `▲` halo ring when buffed in battle) and crimson **HP heater shield**.
- **Aperture (`516×332` @ `2×2` logical dot cells):** 6-stage procedural portrait pipeline (`Background → Base Forms (10 clean 2.5D SDF/calligraphic/botanical/orthographic/optical paradigms + 11 3D mesh archetypes) → Deformers → 10 Fill Shaders (BayerDots, Enamel, Engrave, SoftWax, RimVoid, …) → Mask-Aware Particles → Post-FX`) plus declarative Stage 7 `time_mods` (`sin`, `cos`, `sin01`, `pulse`, `linear`), hot-reloaded live from `assets/cards/recipes.json`. Every recipe is gated by `lint_recipe` and a 30fps temporal continuity test (`src/portraits.rs`).
- **Divider:** center **tier crest** (`I`, `II`, `III`) flanked by mono-color emblems or color-locked fusion parent plates. Never the words "Idea" or "Fusion".
- **Idea box:** adaptive PT Serif copy on warm archival parchment, legible at full and stacked lane scale.

### Rich text (`src/rich_text.rs` → `arena_card_render::text`)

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

## Portrait Forge v2 & Shared UI Grammar (Settled 2026-12-04)

Sole portrait engine for all 38 cards (20 base, 10 fusions, 3 tokens, 5 auras); legacy `assets/cards/recipes.json` / `portrait_v2.rs` is retired as cards migrate into `assets/cards/forge_recipes.json`. Visual direction is anchored to Maks's global Pinterest mood board (`https://pin.it/60k4a6Nm6`, distilled in `art/ART_DIRECTION.md`).

- **Signal chain (5 Core + Stackable Distort):** `Subject` (smooth-normal 3D `.glb` mesh via `mesh_path`, cutout 2.5D relief plate, **or** full-scene 2.5D atmospheric plate via `plate_path` + `scene_plate: true`, generated from concept art via `scripts/img_to_plate.py --mode scene`) → **`SurfaceBuf` prefix cache** → `World` (cached depth/tone backdrop: `EclipseSea`, `PhosphorDrift`, `Cathedral`, `Vortex`, `Void`) → `Light` (Lamp Orb key/rim, aggressive **Black Crush** into pitch black, `SoulEyes` / `GodRay` / `Blade` emitters) → `Distort[0..N]` (`FieldWarp`, `ScanTear`, `EchoCascade`, `Scatter`) → `Print` (full `516×332` graphic surfaces with zero cartoon outlines: `Stipple`, grainy `2×2` pixelated 4-tier Bayer `Dither`, `Halftone`, `TopoContour`, `Mezzotint`, `Filaments`) → `Grade` (2–3 tone risograph false-color ramps on pitch black, optional `FusionSeam` dual-ramp split for dual-color fusions, `ChromaSplit`, `Bloom`, `FilmDust`).
- **Style, never a formula (Gold 6/6 settled 2026-12-04):** Cards within a color share the same grainy `2×2` pixelated texture engine, risograph ramp, and anti-concrete restraint, while varying camera distance, light polarity (bright solar vs smoky mid-tone vs obsidian void), and composition per card mechanic. Units are shadowy mythic figures; Auras (`composite_aura_forge_into`, `forge_recipes.json` `auras`) are non-humanoid relics, wards, and monumental architecture.
- **Bit-identical Native + WASM:** `ForgeSession` (native Bevy) and `WasmForgeSession` (`wasm32`) run the exact same deterministic Rust chain, reusing cached `SurfaceBuf` and `WorldBuf` so 2.5D edits cost zero 3D work.
- **DAW-plugin UI & single-source tokens:** Color-grouped 38-card Forge Studio (`F` key, including Units, Fusions, Tokens, and Auras) with per-color starter patches, live `224×314` tabletop card preview, bespoke instrument controls (Lamp Orb, Brass Dials, visual mode/ramp swatches, bypass LEDs, `+ Distort` stacker), and headless contact-sheet renderer (`cargo run --bin portrait_sheet`). All obsidian/brass surfaces, inks, typography, chamfer geometry, and risograph ramps live once in `assets/ui_tokens.json` (`theme::UiTokens` for Bevy + `to_css_vars()` for Web Codex, Browser Forge, and Website).

## Pure Mode — 12-Round Run Spec (Settled, mission games#26)

Milestone 2 (Vertical Slice #1) builds **Pure Mode** on top of the walnut 5-lane tabletop (`makscee/games#26`).

### Strategic Framing *(superseded by Outworld Extraction below, 2026-12-07)*

- **Pure Mode (Vertical Slice #1, retired as a player-facing mode):** Standalone 12-round async auto-battler with shared shop and 3-copy Awaken. Its battle engine, 20 base cards + 10 curated fusions + 5 auras, `above`/`below` stacking, Tier Budget, and `AwokenSpec` upgrades carry straight into **Outworld Extraction**; its shop loop remains usable as an internal balance harness.
- **Outworld Extraction (Unified Game Loop, settled 2026-12-07, `makscee/games#35`):** Replaces the two-mode split with one cohesive disposable-card extraction loop (see section below).

### 1. Combat (5 Lanes + 10 Battle HP + Unlimited Stacking)

- **Strict 5-lane beats:** Deterministic left-to-right beats (`1 → 5`), with the first mover flipping each combat round.
- **Per-fight Battle HP & Run Lives:** Each side starts every fight at **10 Battle HP**; players have **3 Run Lives** across the 12-round run (a defeat costs 1 Run Life). Unopposed lanes strike the enemy's Battle HP directly — **no diagonal unit attacks**. A fight ends when either player hits **0 Battle HP** (with escalating anti-stall fatigue if needed).
- **Player-controlled lane stacking (`above` / `below`):** During prep, players freely stack cards in any of the 5 lanes with **no hard stack depth cap** (naturally balanced by Tier Budget and unopposed-lane Battle HP pressure).
  - Only the **top** card strikes and takes direct hits; every card **below** it stays protected and still triggers its idea. When the top card dies, the card directly below steps up immediately.
  - `◈` **Lane Auras** live on the lane and linger even on empty lanes.
  - **Upward card-header stack peeking (Milestone 1):** Buried cards (`below`) sit behind the front striker peeking **upward** (`PEEK = 32.0` in battle, `PEEK_PREP = 28.0` in prep) so up to 2 buried cards' real rendered **Name + PWR/HP header bands** remain visibly legible above the front card, with a clickable `+N more` fan chip positioned above the topmost peeking header and `◈` lane aura tabs tucked directly underneath the front card. Never flip stacks downward or replace buried headers with bottom text strips.
- **4 clean spatial directions:** Cards can reference `left`, `right`, `above`, `below` (plus `opposite enemy`, `my lane`, `ally`). No gimmicky lane-linking or wiring mechanics — spatial placement and beat order are the combo engine.

### 2. 12-Round Run Loop, Economy & 10-Card Hand

- **Run length:** 12 rounds (`Round 12` = Crown Fight vs. Today's Champion).
- **Gold economy (HS BG-style, starting at 4g):** Starts at `4g` on Round 1, climbing `+1g` per round up to `10g` (Rounds 7–12). **Buy** = `3g`, **Sell** = `1g`, **Reroll** = `1g`, **Freeze shop** = free.
- **10-card Hand (replaces tray):** Holds up to 10 cards. Cards drag freely between the Hand and any of the 5 lanes (above/below) during prep.
- **Automatic Shop Tier unlocks by round:** No manual shop level-up button — all gold goes into buying and rerolling. Tiers unlock automatically at **R1 (Tier I)**, **R3 (Tier II)**, **R6 (Tier III)**, **R9 (Tier IV)**, capped at the current card pool.
- **Round-scaling Tier Budget:** Caps the total Tier sum active on the board (`Tier I = 1★`, `Tier II = 2★`, `Tier III = 3★`, `Tier IV = 4★`), starting at **2★ on Round 1** and climbing **+1★ per round** to **12★ on Rounds 11–12**.

### 3. Awaken, Curated Fusions & Reward Picks

- **Awaken (3 copies → 1 Awoken card):**
  - Holding 3 non-Awoken copies of the same card across Hand and Board merges them into 1 **Awoken** card.
  - **Doubling upgrade:** Awakening doubles the card's key stats and effect numbers.
  - **Tier Budget compression:** An Awoken card keeps its **base Tier Budget cost** (e.g., Awoken Tier I still costs `1★`).
  - **Awakening Reward:** Awakening a Tier `T` card grants a **Reward Pick (Discover 1 of 3)** of Tier `T + 1` (capped at the available pool).
- **Curated Fusion (`Awoken + Awoken → Bespoke Dual-Color Card`):**
  - **Fusion Tier formula:** `max(parent_a.tier, parent_b.tier) + 1` (e.g., `I × I → II`, `I × II → III`, `II × II → III`).
  - **Fusion Reward:** Fusing into a Tier `F` card grants a **Reward Pick (Discover 1 of 3)** of Tier `F` (same tier as the fusion, capped at pool).
  - **Curated & community-expanded:** Only designed pairs fuse; holding an Awoken card highlights known fusion partners in the shop and hand. Dragging two Awoken cards with no recipe yet surfaces an **"Undiscovered pair — pitch this fusion!"** hook. Dual-color fusions are Fusion-only (never sold raw in the shop).

### 4. Async PvP, Daily Champion & Live Top-3 Contenders

- **Locked 24h Daily Champion:** Inspectable from Round 1 so players can plan counters across all 12 rounds (never switches mid-run).
- **Rounds 1–11:** Blind same-round async ghosts matching Round / Tier Budget (the next opponent's team is never shown before clicking Fight).
- **Round 12 Crown Fight:** Face Today's Champion.
- **Live Contenders & Top 3:** Beating Today's Champion enters your final board into today's Contender Pool and immediately simulates your live standing against existing contenders. Once Today's Champion has been beaten, the **Top 3 Contenders** for tomorrow's Crown are visible as a live dynamic bar to beat; a nightly tournament crowns tomorrow's Champion.

### 5. Pure Mode Starter Card Set & Seed Fusion Graph (`src/cards.rs`, slice #28)

Settled with Maks after a 4-round 3-provider council (`games#28`): **20 base cards** (4 per color across Tiers I–III: 8 Tier I, 7 Tier II, 5 Tier III — all 5 colors represented in every Shop Tier) + **10 curated dual-color fusions** (all 10 dual-color pairs across Tiers II–IV; every base card has 1 fusion partner, leaving 150 dual-color pairs open for community pitches) + **5 auras** (`◈ SHIELD`, `◈ THORNS`, `◈ HEX`, `✦ ARMOR`, `✦ VENGEANCE`). Placeholder portrait recipes for new cards/fusions/auras live in `assets/cards/recipes.json` for Maks to polish in Portrait Forge.

**Pure Mode Combat Rules & Glossary:**
- **Combat turns vs. shop rounds:** Cards use **turns** (`Start of turns 1–3`, `1/turn`); the run loop uses **Rounds 1–12**.
- **Shared lane coordinates & phase order:** Lane numbers `1 → 5` are shared across both sides (`left` = `i - 1`, `right` = `i + 1`). Every phase resolves strictly: lane `1 → 5` → first mover's side before the other side → `bottom → top` within each stack.
- **Start of battle sub-phases:** Sub-phase 0 resolves Copy/Steal (`Mimic`, `Awoken Mimic`, `Battle Mage`) before Sub-phase 1 setup effects, removing coin-flip asymmetry. Passives attached to an idea (`Awoken Captain`, `Awoken Druid`) travel with the idea when copied or stolen. `Start of turn 1` resolves after all Start-of-battle effects.
- **Unified strike pipeline:** Strike-attempt reactions (`Bannerman`, `Battle Mage`'s bound ally) → `◈ HEX` (−2 dmg, min 0) → `◈ THORNS` (retaliates on any incoming strike, even on empty lanes; attacker death cancels remaining strikes) → if unit present: 0-damage strikes spend no Shield and fire no block/Armor/unit-strike triggers; positive strikes hit `◈ SHIELD` → `✦ ARMOR` (`Runeguard` fires only when Armor reduces damage) → unit-strike (`Berserker`, `Doombringer`) & On-kill (`Awoken Berserker`, `Plague Drake`'s Dragon) → if lane empty: `Awoken Captain` reduces positive face strikes by 1 (min 1) → Battle HP damage.
- **Battle HP, non-strike cap & copy rules:** Battle HP starts at `10` (max `10`); lethal settles before queued healing. Combined non-strike Battle HP damage per team is capped at **4 per combat turn**. Non-strike damage to an absent opposite enemy fizzles. `Strikes N times` is an uncopyable combat trait. Mid-battle inherited/copied setup effects fire once immediately; `On death` + `When I step up` resolve before external death summons and before On-kill bonus strikes. Every `◈` lane aura records its owning side (`friendly` = placed by you).
- **Shop & Discover:** Unlocked shop tiers weight `T1:1 / T2:2 / T3:3`; Tier IV Discover offers 3 distinct Tier III base cards + `2g`.
- **Awoken rule:** Every base card has a handcrafted `AwokenSpec` with a real mechanical upgrade (never a pure stat stick) while keeping its base Tier Budget (`1★`/`2★`/`3★`).

**Engine hooks stored in `CardDef.abilities` / `AwokenSpec.abilities` for Slice 4 (`games#30`):**
- `OnShieldBlock`, `OnThornsHit`, `OnFriendlyLaneAuraFired`, `OnArmorReduce`, `OnKill`, `StartOfSpecificTurns` (`1` & `3`), `RechargeFriendlyAuras`, `ReduceEnemyFaceStrikes`, `ThornsUsesMyPwr`, `DestroyAboveAndEmpower` (actual ally destruction), `DestroySelf`, `StrikeAgain`, `Steal` (source silencing + Sub-phase 0), `OppositeEnemyBelow`, `OppositeAndRightEnemy`, `BoundLeftStrikeDamageOpposite`, `DamageEnemyPlayerPerDeadAlly`, and the global `4/turn` non-strike Battle HP cap.

---

## Outworld Extraction — Settled Vertical Slice Spec (2026-12-07, `makscee/games#35`) *(superseded by Core Autobattler Redesign below, 2026-12-09)*

Settled with Maks after cross-provider second opinions (Opus + Sol), a 2-round design grill, and AI image-gen UI/rarity concept verification. Replaces the two-mode Pure/Collection split with **one unified disposable-card extraction game** built directly on the existing 5-lane tabletop engine, `above`/`below` stacking, 20 base cards + 10 curated fusions + 5 auras, and Portrait Forge v2.

### 1. Core Loop (`Outpost → 10-Depth Route → Extract / Champion`)

- **Expedition HP (`20 HP`, carry-over):** Replaces Run Lives completely. Unopposed face damage bleeds across the entire run, making healing/drain cards true expedition survival resources. Hitting `0 HP` triggers an **Instant Wipe**.
- **Single Unified 10-Card Hand (no Bench / Loot Sack split):**
  - Depart the Outpost with up to **8 cards** (leaving empty slots = room to haul loot home).
  - **Placing cards onto the 5-lane board frees Hand space** during the run.
  - **Slot #1 = Safe Slot** (brass-locked): whichever single card sits unplayed in Slot #1 survives an Instant Wipe; deploying it onto the board puts it at risk.
- **3-Slot Aura Belt (separate from Hand):** Consumable Auras (`◈ SHIELD`, `◈ THORNS`, `◈ HEX`, `✦ ARMOR`, `✦ VENGEANCE`) last **1 fight** (burned on Fight).
- **Persistent Board + Rising Tier Budget (`3★ → 12★`):** `+1★` per depth across Depths `1–10`. Surviving units stay on the board between nodes; dead units are permanently destroyed.
- **Map Structure (Slay the Spire–style 10-depth chart, 9 fights + Depth 10 Champion):**
  - **Standard PvE Skirmish (100% Visible):** Color-themed squads built from existing cards, tokens, and auras (`~1★` below player budget) for targeted counter-farming.
  - **Elite PvE Warden (100% Visible, opt-in challenge):** Curated Fusion or True-card leader + combo (`0` to `+1★` above budget); grants a **guaranteed Aura** and counts as **2 fights** toward True.
  - **PvP Shadow (100% Hidden before Fight):** Same-depth player board snapshot (`PlayerBoardSnapshot`, local seeded pool of ~25 Shadows in Slice 1). Higher rarity odds + bonus Ink.
  - **Shrine / Campfire:** Optional `+6 HP` heal instead of fighting.
  - **Exit Gates (Depths `3`, `6`, `9`):** Safely bank every card currently on your Board + Hand into Stash.
  - **Outpost Champion (100% Visible, Depth 10):** Shared named player defense (3–5 seeded Champions in Slice 1) inspectable from the Outpost before departure—beating it is a fair, solvable counter-building puzzle; reaching it intact through hidden Shadows & Elites is the test.
- **Co-op (Phase 2, out of Slice 1):** Reuses the exact same 1-placement prep phase with players alternating 1 card at a time under a shared Tier Budget, each risking their own cards.

### 2. Card Progression, Rarity, Print Marks & Economy

- **Veteran Upgrade (`True / Reveal` — `Истинный / Раскрыть`):** No 3-copy merging. Surviving **3 fights** (Elites count as **2**) reveals a card's **True** form—reusing all 20 handcrafted `AwokenSpec` upgrades in `src/cards.rs`. Marked on the card with a `★` crest glyph (word used in tooltips and Beat Log, keeping titles compact).
- **Fusion (`2 True parents → 1 Fusion`):** Crafted at the Outpost by **dragging one True card directly onto its matching True partner in Stash** (matching partners highlight on drag; no dedicated Fusion Altar panel). Deterministic Rarity inheritance: **higher parent's Rarity, or `+1` tier if both parents match** (`Rare + Rare → Epic`, `Epic + Epic → Legendary`).
- **Deterministic WoW Rarity Tiers (Visualized via flanking `◆ I ◆` divider gems + Portrait Forge Craft Ladder):**
  - Card outer frames stay 100% locked to the 5-color grammar; Rarity reads via the **existing flanking diamond pips beside the Tier octagon (`◆ I ◆`)** in WoW colors + escalating Portrait Forge finish + subtle per-instance print seed variance:
    - **Common** (White/Grey pips): base stats · weathered matte border & dusty coarser dither.
    - **Rare** (Blue pips): **`+1` to the card's highest stat (ties → PWR)** · crisp dither & clean rim light.
    - **Epic** (Purple pips): **`+1 PWR / +1 HP`** · fine stipple & subtle velvety rim bloom.
    - **Legendary** (Orange pips): **`+1 PWR / +1 HP` + `+1` to primary idea number** (handcrafted bump on non-numeric cards) · dramatic god-rays, radiant bloom & gold-leaf print sheen.
- **Rarity Drop Odds (Common/Rare never `0%`, skewed toward Common; ~`0.8` expected Legendary sightings per 5 full runs):**
  - **Skirmish (Visible PvE):** `88% Common / 10.5% Rare / 1.45% Epic / 0.05% Legendary`
  - **Hidden PvP Shadow:** `66% Common / 26% Rare / 7.7% Epic / 0.3% Legendary` + bonus Ink
  - **Elite PvE (Visible):** `35% Common / 46% Rare / 18% Epic / 1.0% Legendary` + guaranteed Aura + `2` True ticks
  - **Outpost Champion (Depth 10):** `10% Common / 35% Rare / 52% Epic / 3.0% Legendary` + large Ink payout
- **Rare Print Marks (`mark: Option<CardMark>`, aura-independent):** A small % of dropped cards roll **1 crisp 1-word trait** (never tied to a specific Aura) making individual disposable cards truly irreplaceable, e.g. **Frugal** (`-1★` Tier Budget, min `1★`), **Leech** (`+1` Expedition HP on kill), **Sturdy** (survive lethal at `1 HP` once per battle), **Volatile** (on death: deal `1` damage to opposite enemy), **Honed** (`+1` direct face damage to enemy Expedition HP).
- **Economy (`Ink` — `Чернила`) & Recovery:** Salvage unwanted Stash cards → **Ink** → press Consumable Auras at the Outpost. Whenever Stash has `< 4` cards, a free plain `Common` **Recruit Kit** is always available so a wipe can never soft-lock progression.

### 3. Minimal Vertical-Slice UI (3 Quiet Views, Shared Bottom Tray)

Keep boards and Outpost calm, dark-walnut/obsidian, and sparse (zero decorative desk clutter like candles/keys/coins); let the cards and Portrait Forge craft carry the visual richness.

1. **Outpost Screen:** Stash grid (color/rarity filters, drag-to-fuse True pairs, Salvage → Ink) · Ink Aura shelf · 100% visible Outpost Champion preview + `Depart` · bottom 10-card Pack (Safe Slot #1) + 3-slot Aura Belt.
2. **Parchment Map Overlay:** Hand-inked archival parchment 10-depth route chart unfolding over the walnut tabletop between fights while Expedition HP, Depth/Tier Budget, 10-card Hand, and 3-slot Aura Belt stay visible.
3. **Battle Prep Tabletop:** Existing 5-lane walnut board with enemy top row visible (PvE/Elite) or `?` silhouettes (Hidden PvP Shadow), carry-over `20 HP` bar, Tier Budget counter, and the same bottom 10-card Hand + Safe Slot #1 + 3-slot Aura Belt.

---

## Core Autobattler Redesign — Queue Clash & Universal Grafting (Settled 2026-12-09, `makscee/games#43`)

Settled with Maks after a 3-round design grill to restore tight, engine-building autobattler depth with zero guardrails and maximum flexibility for community-pitched ideas. Retires Outworld Extraction as the player-facing mode and replaces 5-lane opposite-slot chess with a **5-slot Queue Clash lineup + Universal Grafting + Shop-Phase Engines + 12-Round Sprint to Today's Champion**, reusing 100% of existing Portrait Forge v2 assets (20 base cards, 10 curated fusions, 3 tokens, 5 auras) and the 16:9 3D walnut tabletop.

### 1. Board, Slots, Colors & Tabletop UI

- **Five Colors:** **`Solar`** *(renamed from Gold so **Golden** unambiguously names 3-copy Triples)*, **Crimson**, **Cobalt**, **Emerald**, **Violet**.
- **Prep Board (`5` slots, flat cap):** `Slot 1 (Front/Leftmost) → Slot 5 (Back/Rightmost)`. No Tier Budget math.
- **Combat Slot Expansion (`5 → 7`):** During battle, the lineup smoothly expands up to **7 combat slots** so summons (`Wolf`, `Dragon`, `Skeleton`) do not fizzle on a full 5-unit board.
- **Live 3D Top-Row Shop:** During Prep, the top row of the walnut table holds `3` Shop cards (Tier I), `4` (Tier II), or `5` (Tiers III–IV). Pressing **Fight** sweeps the Shop away and deals the Enemy onto that top row.
- **Today's Champion Slide-Down Overlay:** Inspectable from Round 1 via a top-edge crest/tab that slides down an overlay showing Today's Champion's 5 cards without replacing or hiding the live Shop.
- **8-Slot Fanned Hand:** Unified bottom holding tray for graft partners, Triples, and Champion counter-tech.

### 2. Combat (Simultaneous Front-vs-Front Queue Clash)

- **Horizontal Top-vs-Bottom Layout:** `Enemy 1–5` across top, `You 1–5` across bottom. **Slot 1** is always the vertical clash focal point (clean vertical collision animations; no cross-board lane-matching).
- **Victory Condition:** **Last Team Standing** (drop the per-battle `10 Battle HP` bar). Win = advance, Lose = `-1 Run Life`, Draw = `0 Lives lost`. Escalating anti-stall fatigue begins at Combat Turn 12 (`max(step, ceil(25% × maxHP × step))`, ignores Armor and strips 1 Shield charge per turn).
- **3-Step Combat Turn Cadence:**
  1. **`Start of battle`** (once, `Slot 1 → 5`).
  2. **`Start of turn`** (`Slot 1 → 5`): backline ranged shots, summons, and buffs act every turn from a shared pre-phase snapshot per slot (symmetrical across opposing seats before deaths clear) so Slots `2–5` stay active.
  3. **`Front Clash`** at Slot 1: `You Slot 1` and `Enemy Slot 1` strike each other **simultaneously**. Extra strikes (`Strikes twice` / `3 times`) resolve **simultaneously per strike index** across both eligible frontliners (one-way against non-extra-striking opponents; if strike 1 kills Enemy Slot 1, strike 2 spills onto the next unit sliding into Slot 1).
  4. **`Deaths & Slide`**: `On death` / `When ally dies` triggers resolve (`On death` summons spawn into the dying unit's slot; `Start of turn` Wolf rallies spawn behind the summoner up to the 7-slot combat cap); dead units clear and survivors slide left into Slot 1.

### 3. Single Card Type (Unit Cards) & Tucked Auras

- **Only Unit Cards appear in the Shop** (no separate Aura cards).
- **Tucked Auras:** `◈` Unit Auras tuck directly underneath their unit card (`◈ SHIELD` max 2 charges/unit, `◈ THORNS` = deals `2` damage back on *any* unblocked hit taken including ranged/ability hits, `◈ HEX` = `-2` dmg on next strike min 0, max 3 charges/unit for Thorns/Hex); `✦` Team Auras sit on the left flank (`✦ ARMOR` takes highest value, non-stacking, applies to Front Clash strikes only so ranged/Thorns/AoE/LifeSteal bypass Armor; `✦ VENGEANCE`).
- **Shop vs. Battle Persistence:** Stat buffs and `◈` Auras applied during the **Shop phase** persist permanently on the unit for the run; buffs and auras applied during **Battle** reset after combat.

### 4. Universal Grafting, Golden Triples & Level-2 True Fusions

- **Universal Grafting (Zero Guardrails, Zero Fusion Points):**
  - Drag Card `B` onto an ungrafted Host `A` (Hand → Board or Board → Board) to form **one unified dual-border card** (`0g` extra cost, **max 1 graft per unit**):
    - **Visual:** Keeps Host `A`'s portrait, splits outer frame via `FusionSeam` (`A` / `B` colors), shows `A ◆ Tier ◆ B` on the divider, and displays **both intact sentences** cleanly in the Idea box (grafted clause tinted in `B`'s color/indigo — no peeking second card behind it).
    - **Stats:** **Sum (`A + B`)**.
    - **Rule Evaluation:** Both intact ideas run on the same body (no trigger hijacking; zero phase fences or `1/turn` patches).
  - **Free Ungraft (`0g`, requires 1 open Hand slot):** Anytime in Prep, split Host `A` and Graft `B` back cleanly (`A` stays on board, `B` returns to Hand). Each remembers its own stats/auras; permanent shop buffs earned while grafted remain on Host `A`. Grafted cards never auto-pull into Triples; ungrafting resets the 1-battle Fusion charge. Selling a grafted card directly pays `2g`.
- **Golden Triples (3 Identical Ungrafted Base Copies):**
  - Holding 3 identical ungrafted copies across Hand + Board merges them into a **Golden (`★`)** card: **`2×` stats + `2×` idea numbers** (or `Strikes 3 times` for `Dual Wielder`) + a **free Tier+1 Discover (Pick 1 of 3)**, while keeping its **1 Graft slot open**.
- **True Fusion (Level-2 Evolution After Grafting):**
  - Grafting a curated/community resonant pair displays a dormant **Fusion Crest** on the divider.
  - After fighting **1 battle** together, the crest lights up in Prep; clicking it **irreversibly** 3D-flips into the bespoke Dual-Color Fusion:
    - Inherits `max(base_fusion_stats, grafted_stats)` plus **`+2/+2` per extra battle held grafted** (up to `+4/+4` at 3+ battles, giving genuine tempo-vs-greed tension against immediate evolution) plus permanent shop auras on Host `A`.
    - If **at least 1 parent was Golden**, the result becomes a **Golden True Fusion** (`2×` Fusion numbers).
    - Grants a **free Discover Pick** of the Fusion's tier.
    - **Opens 1 fresh Graft slot** on the True Fusion.

### 5. 12-Round Sprint Economy & Async PvP

- **Run Length & Lives:** **12 Rounds**, **3 Run Lives**. Units return intact after every fight. Round 12 allows at most **1 free Draw replay** per run; a second Round 12 Draw ends the run as a failed clear (prevents unbounded shop scaling).
- **Economy:** Gold climbs `4g → 10g` (`+1g/round`, capped at `10g` from Round 7). **Buy** `= 3g`, **Sell** `= 1g` (`2g` if grafted), **Reroll** `= 1g`, **Freeze** `= free`.
- **Auto-Tier Unlocks:** `R1: Tier I`, `R3: Tier II`, `R6: Tier III`, `R9: Tier IV` (no manual shop upgrade button).
- **Async PvP:** Rounds `1–11` face blind same-round async ghosts; **Round 12** faces **Today's Visible Champion**. Collection remains purely cosmetic / creator credit (never pay-to-win or disposable).

### 6. Re-authored Starter Card Set (20 Base Cards + 10 Curated True Fusions)

Reuses all existing Portrait Forge recipes (`assets/cards/forge_recipes.json`). Every color appears in Tiers I, II, and III (8 T1 / 7 T2 / 5 T3).

| Card | Color · Tier | PWR/HP | Idea |
|---|---|---|---|
| **Knight** | Solar · I | 2/4 | **Start of battle:** Add `◈ Shield ×1` to me. |
| **Squire** | Solar · I | 2/3 | **End of shop:** Give the ally ahead of me `+3 PWR` permanently. |
| **Captain** | Solar · II | 4/5 | **While I live:** Your team has `✦ Armor` (take 1 less damage from strikes, min 1; non-stacking). |
| **Paladin** | Solar · III | 5/3 | **Start of battle:** Add `◈ Shield ×1` to me. **While I live:** When any friendly `◈ Shield` breaks, give your front ally `+2 PWR`. |
| **Dual Wielder** | Crimson · I | 2/4 | **Strikes twice.** *(Extra strikes resolve simultaneously per strike index; spills to next enemy if front dies. Golden: Strikes 3 times.)* |
| **Archer** | Crimson · I | 2/3 | **Start of turn:** Deal `1` damage to the enemy front. |
| **Bannerman** | Crimson · II | 3/4 | **When the ally ahead of me strikes:** Give it `+2 PWR`. |
| **Berserker** | Crimson · III | 4/5 | **On strike:** Deal `3` damage to the enemy back unit. |
| **Hexer** | Cobalt · I | 2/5 | **Start of battle:** Add `◈ Hex ×2` *(Golden `×3`)* to the enemy front *(next strikes deal `-2` dmg, min 0)*. |
| **Mimic** | Cobalt · II | 1/2 | **Start of battle:** Copy the enemy front unit's ideas *(including grafted ideas)*. |
| **Apprentice** | Cobalt · II | 5/4 | **When the ally ahead of me dies:** Gain `+1/+1` *(Golden `+2/+2`, carried on the ability)* and inherit all of its ideas and `◈` Auras. |
| **Enchanter** | Cobalt · III | 4/4 | **End of shop:** Add `+1` charge to all `◈` Auras on me and adjacent allies *(if none can charge, gain `◈ Shield ×1`)*. |
| **Dragon Egg** | Emerald · I | 1/3 | **On death:** Summon a `5/5` Dragon here. |
| **Druid** | Emerald · I | 2/4 | **End of shop:** Add `◈ Thorns ×1` permanently to me and the ally ahead of me. |
| **Beastmaster** | Emerald · II | 3/4 | **Start of turn:** If you have no Wolf, summon a `4/2` Wolf behind me *(uses combat slots up to 7)*. |
| **Treant** | Emerald · III | 5/6 | **End of shop:** Give all allies `+1 PWR` permanently *(adjacent Grafted allies gain `+2 PWR` instead)*. |
| **Cultist** | Violet · I | 2/3 | **Start of battle:** If you have another ally, destroy myself *(requires living body per sacrifice)*; give all allies `+3/+2` and gain `+2 Gold` next shop. |
| **Reaper** | Violet · II | 3/4 | **While I live:** Your team has `✦ Vengeance` (when an ally dies, your allies gain `+1 PWR`). |
| **Necromancer** | Violet · II | 3/4 | **When a non-Skeleton ally dies:** Summon a `4/1` Skeleton in its place. |
| **Vampire** | Violet · III | 5/4 | **On strike:** Steal `2 HP` from my target *(on kill, permanently gain `+1 HP`)*. |

**Curated True Fusions (10):**

| Fusion | Tier · Colors | Pair | Base PWR/HP | Idea |
|---|---|---|---|---|
| **Vanguard** | II · Solar/Crimson | `Knight × Archer` | 4/3 | **Start of battle:** Add `◈ Shield ×2` to me. **When a `◈ Shield` breaks on me:** Deal half my PWR (rounded up; Golden: full PWR) to the enemy front. |
| **Thornblade** | II · Solar/Emerald | `Squire × Druid` | 8/7 | **End of shop:** Give me and the ally ahead `+4 PWR` and `◈ Thorns ×2` *(Golden `×3`)* permanently. |
| **Plague Drake** | II · Emerald/Violet | `Dragon Egg × Cultist` | 5/5 | **Start of battle:** Give all allies `+2/+1`. **On death:** Summon a `6/4` Dragon here that deals `3` to all enemies on entry. |
| **Lich** | III · Cobalt/Violet | `Mimic × Necromancer` | 6/5 | **When a non-Token enemy dies:** Summon a `2/2` Skeleton in front of me with that enemy's ideas. |
| **Pack Leader** | III · Emerald/Crimson | `Beastmaster × Dual Wielder` | 8/6 | **Strikes twice. Start of turn:** If you have no Wolf, summon a `5/2` Wolf behind me that also **Strikes twice**. |
| **Runeguard** | III · Solar/Cobalt | `Captain × Hexer` | 9/7 | **While I live:** Your team has `✦ Armor`. **Start of battle & turn:** Add `◈ Hex ×1` to the enemy front. |
| **Battle Mage** | III · Crimson/Cobalt | `Bannerman × Apprentice` | 4/3 | **Start of battle:** Copy the ally ahead's ideas. **When the ally ahead strikes:** Deal `2` damage to the enemy front. |
| **Soulwarden** | IV · Solar/Violet | `Paladin × Vampire` | 7/4 | **Start of battle:** Add `◈ Shield ×2` to me. **When any friendly `◈ Shield` breaks:** Steal `1 HP` from the enemy front and give your front ally `+2 PWR`. |
| **Doombringer** | IV · Crimson/Violet | `Berserker × Reaper` | 9/8 | **While I live:** Your team has `✦ Vengeance`. **On strike:** Deal `3` to the enemy back unit for each ally that died this battle. |
| **Grovekeeper** | IV · Cobalt/Emerald | `Enchanter × Treant` | 9/6 | **End of shop:** Add `+1` charge to all `◈` Auras on your board; give allies with an Aura `+3 PWR` and others `+1 PWR` permanently. |





