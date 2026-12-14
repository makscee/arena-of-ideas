# Arena of Ideas · Local Chains

The [4×3 mission](https://github.com/makscee/games/issues/70) uses [Phosphor Open](art/PHOSPHOR.md), [48 cards](balance/pool/cards.md) and [eight rounds](balance/pool/rules.md). Start with a purchase, predict the route and read the actual result. The opponent is hidden until Fight except for the pinned Champion. The round-eight verdict decides the crown independently of the record. A draw stays a draw.

## One run and one timeline

- `src/chains/model` owns the seeded offers, shop transitions and combat. Six gold arrives each round and unused gold carries over. One free Infuse per shop keeps the receiver’s square, name and arrow. Both effects use the rounded-down mean Value in receiver-first order. Undo restores one shop command including triggers.
- Three entries open in rounds 1, 3 and 5. Each side can visit a cell once per chain. A paired tick resolves both actors. Shield blocks damage at chain end. Mana, Charge and remaining Shield carry between chains. Battle changes expire before the next shop.
- `shop_ui` previews on a copy against an empty board. `battle_ui` reads the sealed fight at one cursor. Review, history and Skip never reroll. The journal stores accepted actions, seed, build and checksums locally. The legacy game, saved formats and online pool remain separate.

## Comparing pilots

The same ten policies build 1,000 legal histories from seeds 71001–71100. Independent seeded draws select a matching round without looking at purchases. The [current pilots](#round-four-passed-narrowly) preserve the original rescue comparison below. In the first round Pivot ranked Breaker first and favored Sculptor over Wildfire. Wildfire remains available. This tests a flexible growth plan against Shield while preserving every card and price. Only the simulator and parity tests request the original Pivot priorities.

```sh
node --test balance/pool/pool.test.mjs
cargo test --lib chains -- --include-ignored
cargo test --test chain_balance -- --include-ignored
d=$(mktemp -d)
cargo run --bin chain_sim -- --trial --save "$d/base.json" > "$d/trial.json"
cargo run --bin chain_sim -- --reference --against "$d/base.json" > "$d/first-round.json"
```

Each report separates 27,000 final-board duels from 48,000 campaign fights. Fixed opponents isolate player decisions. Regenerated histories measure both sides together. The original snapshots in `balance/pool` describe the design trial. For the frozen validation comparison add `--holdout` to both simulator commands and use a new directory.

Pivot fell from 64.25% to 54.79% on development. The candidate spans 42.99–55.66% on development and 42.98–57.49% on validation. Two limits were missed. Rampart leads every matchup in both blocks, and 6 of 100 validation openings lose under every legal play against a limit of 5. These are pilot results. They do not measure human play or enjoyment.

### Round two stopped on development

The four approved purchase trials against `016418260` all missed the rule against leading every matchup. The playable pilots stay frozen. No second-round validation was run. The two original blocks are closed to tuning.

| Purpose | Campaigns and final boards | Exhaustive first fights | Opening shops |
|---|---|---|---|
| Development | 210001–210600 | 210001–210100 | 220001–240000 |
| Sealed validation | 310001–310600 | 310001–310100 | 320001–340000 |

| First-shop and midgame changes | Forced losses per 100 | Final spread (points) | Ahead in all nine |
|---|---:|---:|---|
| Reference | 10 | 10.76 | Trail |
| Rampart prioritizes its first Sun Mirror in shops 3–6 | 10 | 9.56 | Trail |
| Engine prioritizes its first Breaker | 10 | 10.88 | Trail |
| All pilots prefer Seed, Orchard, Well or Dynamo for the first buy | 2 | 14.42 | Rampart |
| Opening plus Sun Mirror | 2 | 13.16 | Rampart |

Sun Mirror narrowed the spread. Engine’s result against Rampart fell from 46.75% to 45.92%, so the combination excludes that change. The opening preference gave up immediate damage for growth or resources. It also raised opening 0–0 fights from 560 to 1,061 of 6,000. On 210057 all 33,409 legal boards drew. On 210056 and 210075 even the best play still lost 2–3.

In the combination, Rampart scored 57.06% overall and led Trail at 52.25%. Post-opening stalls were 950/42,000. Blind Champion wins were 3,722/6,000. Scouting gained 2.75 points per 100 fights (seed-clustered 95% interval 2.20–3.30). All cards sold and all 20,000 shop checks passed. These are development results only.

Reproduce the paired reports with the same frozen reference. The simulator adjusts only offer rankings and replays purchases against the original shop. Fixed opponents isolate player changes. The [mission limits](https://github.com/makscee/games/issues/70) apply to regenerated histories.

```sh
d=$(mktemp -d)
cargo run --bin chain_sim -- --fresh --save "$d/base.json" > "$d/reference.json"
for arm in rampart shield opening combined; do
  cargo run --bin chain_sim -- --fresh --experiment "$arm" --against "$d/base.json" > "$d/$arm.json"
done
cargo run --bin chain_sim -- --opening 210044 --experiment combined
cargo run --bin chain_sim -- --trace 210349 Rampart --experiment combined
```

### Round three stopped after validation

Both trials changed only how Engine ranks its ten blind placement attempts from shop three, when a second chain can use leftover Shield. The reference values each unused Shield at 0.32 points in this ranking. Battle scoring, purchases, opening placement, scouting effort, offers and rival selection stay fixed. The experiments run only in the simulator.

| Block | Shield weight | Engine vs Trail | Engine vs Pivot | Ahead in all nine | Forced losses per 100 | Scoreless starts per 6,000 |
|---|---:|---:|---:|---|---:|---:|
| Development, reference | 0.32 | 49.25% | 48.75% | Trail | 4 | 567 |
| Development, reserve | 1.00 | 52.42% | 52.17% | Engine | 4 | 567 |
| Development, balance | 0.50 | 51.17% | 49.42% | None | 4 | 567 |
| Validation, reference | 0.32 | 44.67% | 45.08% | Trail | 8 | 587 |
| Validation, balance | 0.50 | 46.67% | 46.50% | Trail | 8 | 587 |

Full weight moved the sweep to Engine. Half weight accounts for Shield that never blocks a hit. It passed development. [Trial two and all limits were frozen](https://github.com/makscee/games/issues/77#issuecomment-7711040093) before one paired validation. Trail still led all nine on validation, closest against Pivot at 51.50%. Engine gained 0.98 points overall on validation, with a seed-clustered 95% interval from −0.44 to +2.41. The change did not establish a reliable improvement.

The validation opening limit was five forced losses per 100. Neither trial changes the first fight. On validation, 77 shops allowed a win, 15 allowed at best a draw and 8 forced a loss. On development those counts were 71, 25 and 4. All 20,000 shop checks in each block passed. Scouting gained 2.40 points per 100 validation fights (95% interval 1.91–2.89). No retry, acceptance or change to the playable pilots.

Development used 410001–410600 and shops 420001–440000. Validation used 510001–510600 and shops 520001–540000. Each opening search used the first 100 actual opponents. All blocks are closed to tuning. Reproduce the development reports from the same reference below. The single validation pair used `--holdout` on the reference and balance commands with a separate snapshot.

```sh
d=$(mktemp -d)
cargo run --bin chain_sim -- --round-three --save "$d/base.json" > "$d/reference.json"
for arm in reserve balance; do
  cargo run --bin chain_sim -- --round-three --experiment "$arm" --against "$d/base.json" > "$d/$arm.json"
done
cargo run --bin chain_sim -- --opening 410002
cargo run --bin chain_sim -- --trace 410354 Rally
```

### Round four passed narrowly

After [four trials](https://github.com/makscee/games/issues/70#issuecomment-7712006336), [twelve more were approved](https://github.com/makscee/games/issues/77#issuecomment-7712088447) on the same development sample. [Trial 12, Shatter, was frozen](https://github.com/makscee/games/issues/77#issuecomment-7712234101) before one paired validation. Both blocks passed the [mission limits](https://github.com/makscee/games/issues/70). The playable pilots use that version. No change to cards, mechanics, offers, draw, placement budget or scoring.

| Sample | Can win / draw at best / forced loss per 100 | Scoreless starts per 6,000 | Leads all nine | Spread in points |
|---|---:|---:|---|---:|
| Development, prior pilots | 70 / 22 / 8 | 588 | None | 8.82 |
| Development, Shatter | 77 / 20 / 3 | 624 | None | 10.02 |
| Validation, prior pilots | 82 / 16 / 2 | 678 | Rampart | 12.06 |
| Validation, Shatter | 85 / 13 / 2 | 702 | None | 12.53 |

Validation passed on a tie. Rampart and Pivot split their 600 points equally. Pressure's result against Rampart improved from 43.83% to 48.50%, a paired gain of 4.67 points (seed-clustered 95% interval 0.59–8.75). It did not repeat the 50.50% development lead. The change did not establish a reliable counter cycle. On development, only 829 of 2,000 bootstrap resamples of 600 whole seeds avoided a sweep. That exploratory measure helped compare trials. It cannot predict a pass on new seeds.

- After buying Spark, Ember or Scout in shop one, favor Seed, Orchard or Blacksmith. Space and Rampart keep their defensive choices. Without that investment, Garden, Pivot and Pressure save 3g for shop two after the hit. Spell avoids a second basic hit without Scout. On 71078 Pressure saved after Spark, then bought three cards.
- Starting in shop three, Rampart, Engine and Space value Shield up to their own practice damage at one point per unit. They keep the usual 0.32 credit above it. Pressure favors Breaker even over Spark, including duplicates. From shop three its blind placement also counts potential Shield removal.
- Pivot favors its first Wildfire with Ember after shop one, or with Breaker and at least four occupied squares. The offer itself stays unchanged.

On 610393, Pressure swapped Scout + Ember at A2 with Breaker + Discharge at B1. Rampart blocked just five damage instead of eleven. The second chain drew level at 8–8 and the third turned a 10–10 draw into a 13–10 win. The same change against Trail cut damage from 23 to 20. On 610005, Engine put Monument at B2 and Orchard at B3. Reversing them let Ember fire sooner against Trail but cost 44 blocks and turned a 37–26 win into a 58–80 loss.

The first 100 actual draws per block covered 3,655,348 and 3,558,004 distinct legal openings. A simpler check buys A2 → B2 → and optionally infuses B2 into A2. It groups scoring practice routes by damage, Shield, Mana and Charge. In 96 shops per block there were at least two such payoffs. This ignores future growth and cannot measure whether players spot the routes. Shatter offered straight wins on 77 and 84 draws. At least one pilot won on 61 and 73. On 610030 the rival moved Scout under Blacksmith, leaving A2 empty. On 610059 only 220 of 44,545 boards won. No pilot found that win.

Both blocks passed all 20,000 shop checks and bought all 48 cards. Shatter had 715 and 720 post-opening scoreless fights of 42,000, with 3,783 and 3,614 blind Champion wins of 6,000. Scouting gained 2.63 points per 100 on development (95% interval 2.12–3.15) and 2.30 on validation (1.78–2.82).

Development used 610001–610600 and shops 620001–640000. Validation used 710001–710600 and shops 720001–740000. Both are closed to tuning. Reproduce development below. The unqualified trace uses live pilots. Shatter checks all 1,000 live histories against the frozen experiment. Each row of `seed_half_points_upper_triangle` holds 45 outcomes in row order above the diagonal, in half-point units.

```sh
d=$(mktemp -d)
cargo run --bin chain_sim -- --round-four --save "$d/base.json" > "$d/reference.json"
for arm in growth bank guard follow breach kindle pierce sapling siege tinder sprout shatter forge temper rooted direct; do
  cargo run --bin chain_sim -- --round-four --experiment "$arm" --against "$d/base.json" > "$d/$arm.json"
done
cargo run --bin chain_sim -- --opening 610059
cargo run --bin chain_sim -- --trace 610393 Pressure
```

# Legacy 3×3 tabletop and card renderer

Locked by the 4-round Council R4 for mission [games#16](https://github.com/makscee/games/issues/16).
Visual target: the full 16:9 board and a 1:1 detail slice (links on the mission card).

## Reading a battle

The simulator resolves a simultaneous exchange once. Playback keeps the last committed snapshot and presents its successor’s events one at a time in trace order. A cue identifies the source and destination before impact. Shield loss precedes HP loss, then the changed values remain visible before the next cue. Animation order never grants initiative.

`src/grid_tabletop/action.rs` owns the temporary picture. Seeking discards it. History, inspection and review use the recorded battle, and only continuing a live result settles the run. Keep the verdict focused on the outcome, cost and next action. Put the explanation in review and the rules in the guide.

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

## 3×3 Flip-Reveal Chain Grid Spec (Settled 2026-12-12, `makscee/games#50`)

Settled with Maks after playtesting the HTML prototype (`proto-chain-grid`, `835f9061f`) and running a 5-round 3-provider Council (Neon `9.5`, Opus `8.8`, Sol `8.6`). Replaces *Core Autobattler Redesign — Queue Clash & Universal Grafting*.

### 1. Non-Negotiable Premise & Player-Settled Constraints

1. **Game made by players:** Flood the pool with player-pitched RPG ideas and drop weak ones rapidly without breaking balance, maintaining pairwise recipes, or blocking on custom art.
2. **Async PvP:** Blind same-round async ghosts (Rounds 1–7) + **Today's Visible Champion** (Round 8, inspectable from Round 1 for surgical mirror-slot counter-building).
3. **Zero unit `PWR` / `HP`:** No combat stat sticks. Cards are triggers/engines on a **3×3 mirrored grid** with no artificial board card cap.
4. **True face-down mystery & colored backs:** Every card starts **completely face-down** in battle — **no name, art, level, Golden foil, or text visible before reveal** on either side. Face-down backs show **only** color border/sigil plus `Ward` halo or `Sealed` chains.
5. **One-time top-left sweep where flips drive engines:** Uncover one card per presentation beat from top-left (`0 → 8`). Battle ends on `0 HP` KO or when neither side has an unsealed `FaceDown` card left. **No "Max Reveals" stat or pips on cards.**
6. **Stacking (`Lv.1 → Lv.2 → Golden`):** `Lv.2` (2 copies) is a **pure investment** (zero extra combat stats). A 3rd copy **instantly collapses into `Golden`** (Golden foil + upgraded baseline + bespoke feature unlock). Never called "Awakened".
7. **Shop-phase cards:** Cards on your 3×3 grid may act at `Start of Shop` using a closed set of 5 bounded levers.
8. **Progressive art ("Earn Your Portrait"):** Existing Portrait Forge v2 recipes (`assets/cards/forge_recipes.json`) are reused automatically; any card without a recipe renders with an intentional geometric color-sigil plate and earns bespoke art once it proves fun.

### 2. Core Combat Rules (Atomic 6-Phase Seat-Independent Resolution Contract)

- **Mirrored 3×3 Grid (`0..8`: `TL, TM, TR, ML, CENTER, MR, BL, BM, BR`):** Your grid runs left→right; Enemy's grid mirrors horizontally across the center so `Opposite` (same slot index) sits directly across the desk. Fixed neighbor order everywhere: **`Above → Left → Right → Below`**.
- **Glossary & Hostile Action:** All committed effects bind to `PairSnapshot` controller. An action is **hostile** only when `source.snapshot_controller != target.snapshot_controller` and primitive is `Seal`, `Destroy`, or `SwapOpposite`. Friendly `Destroy` (`Soul Furnace`, `Blood Altar`) ignores `Ward` and never springs a friendly `Mirror Trap`. Battle is a copy; only Shop-phase effects persist.
- **Vitals, Halving Poison & Reflect:** Both players start at **`25 HP`**, **`0 Shield`**, **`0 Poison`**. Damage hits Shield first; overflow reduces HP (0 HP Lock prevents Phase 4 heal after hitting 0 HP in Phase 3). Poison caps at **`max 8`** with numeric partial cleanse (`surviving_old = max(0, old - cleansed)`), halving decay (`decayed = surviving_old - ceil(surviving_old / 2)` unless `SkipNextPoisonDecay`), non-ticking cleanse on Echo/Trap/idle pairs, and 1 simultaneous end-of-cascade final tick. `Reflect` (`Thorn Wall`) consumes on the next single raw pre-Shield hit `≥ 6` (`ceil(raw/2)` or `raw`; never re-reflects).
- **Atomic 6-Phase Commit (`simulate(A, B)` mirrored == `simulate(B, A)`, `0%` delta):**
  - Pre-Phase-1: Expand `CopyRevealedOpposite` against `PairSnapshot`; classify sprung `FaceDown` `Mirror Trap`s and cancel their normal `OnReveal` before Phase 1.
  - **Phase 1 (Self-Setup):** `CleansePoison` → `GainShield`, `GrantWard`, `GrantReflect`.
  - **Phase 2 (Hostile Board & Traps):** `(2a)` Sprung Trap flip → `(2b) BreakWard` → `(2c) Ward` check → `(2d) Destroy` → `(2e) Seal + StealWard` → `(2f) SwapOpposite` (surviving unsealed only) → `(2g) RehideTrapOnce`.
  - **Phase 3 (Shield, Damage, Reflect & Self-Debit):** `(3a) StripShield / StealShield` → `(3b)` Simultaneous Damage & Reflect → `(3c) SpendHalfShield` (post-defense debit).
  - **Phase 4 (Healing):** Simultaneous `Heal` if `!hit_zero`.
  - **Phase 5 (Poison):** Simultaneous tick/cleanse, halving decay, `TransferPoison`, merge `new_poison` (cap `8`).
  - **Phase 6 (Board/Queue & KO):** `SummonToken` (`FaceDown`), `Resurrect` (`FaceDown`), `FlipFaceDown`, `ImmediateReveal`, `SetNextEcho` (non-stacking; Echo always runs Base `OnReveal`), KO check.
- **Queues, Flip Guard & 60-Beat Cap:** Priority 1 = `War Horn` Echoes (Base-only, non-ticking Poison); Priority 2 = `Clockmaker` Rewinds (FIFO, ticks Poison); Priority 3 = top-left sweep. Any `(source_uid, target_uid)` flips/rewinds at most once per battle. Unconditional `60`-frame cap preserves already-queued Echoes, resolves frozen `FaceDown` cards directly, then runs 1 final Poison tick. Two-sided pairs emit `Preview` (Frame 1, committed HP unchanged) then `Commit` (Frame 2).

### 3. Economy, Stacking, Provenance & 8-Round Run

- **8-Round Structure:** Rounds `1–7` face blind same-round async ghosts and always advance (`Loss = -1` of `3` Lives + `+1g` catch-up next Shop; `Draw = 0` Lives, `0` catch-up; `0` Lives = immediate Run Defeat). **Round 8 (Today's Visible Champion)** has a hard max of **`3` total attempts** (bounded by Lives and **at most `1` Draw replay**); retries open a Counter-Tune Shop (`6g` retry stipend + carryover + `+1g` on loss + fresh Start-of-Shop pass); any non-winning 3rd attempt ends as **Failed Clear**.
- **Gold & Caps:** Base `R1: 6g`, `R2: 7g`, `R3: 8g`, `R4: 9g`, `R5–R8: 10g` (`6g` R8 retry). Buy `3g`, Reroll `1g`, Freeze `free`, Sell `2g × copies` (`2g / 4g / 6g`). Carryover `max 3g`; combined Shop-card bonus gold capped at **`+3g/visit`**.
- **Start-of-Shop Pass:** Runs once in slot order `0 → 8` over initial Grid identities (never Bench) after scheduled gold arrives.
- **Finite Bag & Provenance:** `4` slots (`R1–R2`, `100% T1`), `5` slots (`R3–R5`: `40/60`, `R6–R8`: `20/35/45`), SplitMix64 RNG. Bag holds `9` T1 / `7` T2 / `6` T3 copies. `Apprentice` returns own `bag_copies` as `Apprentice` and outputs `synthetic` (`bag_copies = 0`) copies; `Soul Crucible` returns destroyed `bag_copies` and Golden Crucible pulls `1` real bag copy (`T1–T2` only); selling returns ONLY `bag_copies`.
- **Stacking & 3/4-Copy Collapse:** Manual `Lv.2` (`0` extra stats). Instant 3-copy `Golden` collapse into participating slot priority: (1) manual drop slot, (2) target above for Golden `Soul Crucible`, (3) card above for `Apprentice`, (4) lowest Grid slot (Grid before Bench). 4-copy `Lv.2 Apprentice` copying `Lv.2` above places `Golden` above and leaves `1` spare `Lv.1` (`synthetic`) in `Apprentice`'s slot. 2-slot Reserve Bench under Shop.

### 4. Starter Card Roster (27 Cards + `Skeleton` Token — Closed AST, ≤ 3 Lines PT Serif 13.5px)

| # | Card | Tier · Color | Art | Base Printed Copy | Golden Printed Copy |
|---|---|---|---|---|---|
| 1 | **Sun Idol** | I · Solar | `knight` | +5 Shield. In Center: +9 Shield instead. | +10 Shield. In Center: +15 Shield & heal half Shield. |
| 2 | **Purifier** | I · Solar | `paladin` | Cleanse Poison. +4 Shield (+1/Poison) & deal 2 dmg. | Cleanse Poison. +8 Shield (+2/Poison), send half & 5 dmg. |
| 3 | **Tax Shrine** *(Shop)* | I · Solar | `squire` | Shop: +1g per empty adj (max 2). Reveal: +5 Shield. | Shop: +2g per empty adj & Ward left. Reveal: +10 Shield. |
| 4 | **Pyromancer** | I · Crimson | `archer` | Deal 4 dmg. From a Corner: deal 6 instead. | Deal 9 dmg. From a Corner: deal 13 instead & gain Ward. |
| 5 | **Cinder** | I · Crimson | *(sigil)* | Deal 4 dmg. On Pair 1: deal 6 instead. | Deal 8 dmg. On Pair 1: deal 12 instead & +5 Shield. |
| 6 | **Vampire** | I · Violet | `vampire` | Deal 2 & heal 2. Against 0 Shield: 3 & 3 instead. | Steal 4 Shield; deal 5 & heal 5 (0 Shield: 7 & 6 instead). |
| 7 | **Venom Vial** | I · Emerald | `druid` | Apply 3 Poison to the enemy. | Apply 6 Poison; enemy's next tick skips decay. |
| 8 | **Hermit** | I · Emerald | `treant` | Deal 3 dmg (+1 per empty adj slot). | Deal 7 dmg (+2 dmg & +2 Shield per empty adj). |
| 9 | **Mirror Trap** | I · Cobalt | `hexer` | Face-down: block hostile & deal 7. Reveal: +5 Shield & 2 dmg. | Block hostile & deal 12, re-hide once. Reveal: +9 Shield & 5 dmg. |
| 10 | **Bastion** | II · Solar | `captain` | +5 Shield. Give adjacent allies Ward. | +11 Shield. Give your Row & Column Ward. |
| 11 | **Unbinder** | II · Solar | *(sigil)* | Flip card above face-down. +2 Shield. | Flip up to 2 Revealed adj cards face-down. +6 Shield. |
| 12 | **War Horn** | II · Crimson | `bannerman` | Next Reveal triggers twice (base echo). +3 Shield. | Next Reveal triggers twice (base echo). +8 Shield & Ward. |
| 13 | **Blood Altar** | II · Crimson | `berserker` | Destroy card below → deal 6 dmg & heal 2. | Destroy below → deal 12, heal 4 & flip above down. |
| 14 | **Necromancer** | II · Violet | `necromancer` | Deal 6 dmg; summon Skeletons (2 dmg) in empty adj slots. | Deal 9 dmg; summon Warded Skeletons (3 dmg) in empty adj. |
| 15 | **Soul Crucible** *(Shop)* | II · Violet | `cultist` | Shop: Destroy below → +3g. Reveal: deal 5 dmg. | Shop: Destroy below → +3g, +1 copy above. Reveal: 9 dmg. |
| 16 | **Plague Rat** | II · Emerald | `wolf` | 1st Reveal: Swap opposite (face-down). Else: +1 Poison self. | 1st: Swap opposite (pierces Ward), +1 Poison. Else: +3 self. |
| 17 | **Thorn Wall** | II · Emerald | `beastmaster` | +3 Shield, cleanse 2 Poison, Reflect ½ (6+ hit). | +8 Shield, cleanse all Poison, Reflect Full (6+ hit). |
| 18 | **Witch** | II · Cobalt | *(sigil)* | Seal opposite card & +4 Shield (if Revealed, deal 6 dmg). | Pierces Ward; Seal opposite, steal Ward & +7 Shield (else 10). |
| 19 | **Apprentice** *(Shop)* | II · Cobalt | `apprentice` | Shop: Become copy of card above. Reveal: deal 1 dmg. | Shop: Become Golden copy of card above. Reveal: deal 4 dmg. |
| 20 | **Aegis Pulse** | III · Solar | *(sigil)* | Deal dmg = Shield (max 12), then lose half Shield. | +4 Shield; deal dmg = Shield (max 18), keep Shield. |
| 21 | **Clockmaker** | III · Crimson | `dual_wielder` | Re-flip card left & Reveal it after this pair. | Re-flip all adjacent cards & Reveal after this pair. |
| 22 | **Soul Furnace** | III · Violet | `reaper` | Deal 5 dmg. Destroy up to 3 Skeletons → +4 dmg each. | Deal 8 dmg. Destroy up to 4 Skeletons → +5 & heal 2 each. |
| 23 | **Lich** | III · Violet | `lich` | +5 Shield & 3 dmg. Resurrect last destroyed card adj. | +10 Shield & 6 dmg. Resurrect up to 3 destroyed cards. |
| 24 | **Alchemist** | III · Emerald | `enchanter` | Double enemy Poison (max +6; if 0, apply 3). | Double enemy Poison (max +8; if 0, 5) & deal 6 dmg. |
| 25 | **Assassin** | III · Cobalt | *(sigil)* | Destroy opposite card & deal 5 dmg (empty: 8). | Destroy opposite card & deal 9 (empty: 14). |
| 26 | **Mimic** | III · Cobalt | `mimic` | Copy Revealed opposite effect (else deal 6 dmg). | Copy Revealed opposite base effect twice (else 10 dmg). |
| 27 | **Inquisitor** | III · Cobalt | *(sigil)* | Deal 4 dmg; strip 4 Shield, break column Wards, Seal opposite. | Deal 7 dmg; strip all Shield, break column Wards, Seal 2. |

**Token:** **Skeleton** (`skeleton`, non-shop, `no_resurrect`) — *Spawns face-down. Deal 2 dmg (Golden Necromancer: 3 dmg + Ward). Once revealed, stays on board as a body.*

### 5. Closed AST, `lint_card`, Pool Versioning & 1920×1080 Tabletop

- **Closed AST (`src/grid_cards.rs`):** 2 tags (`no_copy`, `no_resurrect`), 2 flags (`pierces_ward`, `cancels_hostile_action`), 3 triggers, 10 conditions + `Not`, 2 player targets, 14 slot targets, 7 scalars, 1 expansion (`CopyRevealedOpposite`), 24 combat primitives pinned to Phases 1–6, and 5 Shop primitives. Zero card-name exceptions.
- **`lint_card` (`src/grid_lint.rs`):** Enforces lossless AST round-trip, static tier budget, real PT Serif `13.5px` glyph-wrap (`≤ 3` lines on `184×258` Shop & `198×278` Grid), allowed glossary (`dmg`, `adj`, `1st`; conditional replacements say `instead`), Portrait Forge recipe or sigil fallback, and per-card executable Golden comparison fixtures.
- **Pool Versioning & Async PvP (`src/async_pvp/`):** Runs pin `(pool_version, champion_id)` at Round 1; rollover applies only to new runs; retired card definitions live permanently in immutable `card_archive`. Rounds `1–7` match strictly within `pool_version`; fresh rotations (`< 20` player ghosts) auto-seed compatible ghosts deterministically from the 6 archetype bots.
- **1920×1080 Tabletop (`src/grid_tabletop.rs`):** Top Header (`1860×52`), Main Stage (`700 + 15 + 430 + 15 + 700 = 1860×950`) with Left Your 3×3 Grid (`198×278`), Center Vitals + Active Beat + Pending Queue + Controls + Log + Card Inspector (`430×410`), Right Mirrored Enemy 3×3 or `3+2` Shop (`184×258`) + `2` Bench (`166×232`) + drag-only Sell Drop Banner, and Bottom Full-Width Rewind Scrubber (`1860×52`).

### 6. Settled Battle Playback & Blind Encounter Rules (`makscee/games#56`)

- **Blind Encounters (Rounds 1–7) & True Face-Down Mystery:** Rounds `1–7` remain completely blind until `Fight` (no pre-fight enemy backs, no pre-fight tells, no fixed rivals, no discovery recognition, no replaying with edited cards or sandbox retries). In battle, every unrevealed card shows only its colored back, `Ward` halo, and `Seal` chains; clicking or inspecting an unrevealed card never leaks its identity. Playback inspects only the immutable `BattleTrace` of the current fight.
- **Auto-Start, Controls, Skip & Single Settlement:** Clicking `Fight` enters an opening look (`Frame 0`) and starts playback automatically. Players keep Play/Pause (`Space`/`P`), `1×`/`2×` Speed (`S`), Back (`←`), Step (`→`), Timeline Scrub, and `Skip` (`K`/`End`). `Skip` always lands on the **Verdict** without settling yet; `Continue` settles the fight into run state **exactly once** (`battle_settled` guard).
- **Distinct Anticipation, Simultaneous Resolution & Consequences:** Two-sided pairs reveal **both** active cards simultaneously (`FrameKind::Preview`, uncommitted vitals, amber pending intent badges — zero false first mover) before committing (`FrameKind::Commit`, both active cards visible together alongside resolved beams, impact labels, and vital deltas). Upcoming active slots show a subtle `NEXT` (`NEXT · ECHO` / `NEXT · REWIND`) position tag without revealing card identity. Adaptive pacing keeps simple beats quick (`~0.82s`) and gives traps, interruptions, reflects, echoes, rewinds, and large swings room (`1.40s–1.65s`).
- **Hold-to-Recall Own Original Lineup:** Holding `R` / `Tab` (or the `Hold: Lineup (R)` button) opens a separate read-only pre-fight snapshot of your own starting `3×3` lineup (`snapshot_player_lineup`) without altering the live grid — never leaking a transferred opponent card (e.g., `Plague Rat` swap), hidden enemy identity, or future battle state.
- **Truthful Engine Events & Playback-First Inspection (`src/grid_combat.rs`, `src/battle_playback.rs`):** Beams and captions read strictly from structured `ResolvedEvent`s emitted during Phases 1–6 and Final Poison (never reconstructed from every printed clause): source, actual targets (respecting `revealed`), why blocked or changed (`WardConsumed`, `MirrorTrap`, `SourceDestroyedOrSealed`), simultaneous destroy/seal vs already-committed actions, exact Shield absorption / HP overflow, healing KO-lock / max-HP cap, Poison ticks/caps, summons/resurrections, failed targets, and echo/rewind causes. Recent Beats and the Full Battle Chronicle accumulate deterministically in plain human language through the cursor, rewind cleanly, and hide future beats (future timeline ticks stay neutral). During playback, the Inspector prioritizes actual resolved effects over shop values, shows both active cards on the current exchange, and clicking either Vitals panel shows its exact Shield sources ledger.
- **Explicit Verdict & Decisive Exchange:** Every finished or skipped fight displays an explicit Win/Loss/Draw verdict, exact reason (KO, final-poison KO, remaining HP, HP-damage tiebreak, or exact tie), life & gold consequence, next action, and one factual Decisive Exchange with a direct `Jump to Beat` button (never invented counterfactuals).

### §7 Blackletter Tabletop & UI Contract (Settled 2026-12-13, makscee/games#57)

The [approved Blackletter study](https://s.makscee.ru/3nRiO6oTGJHl/arena-battle-log.html) sets the visual direction. This section supersedes earlier layout and navigation details. Keep §6’s blind encounters, immutable battle trace and single settlement.

- **Table and print.** Fit the entire 16:9 table against a lightly noisy ink-blue starfield. Use warm ivory type and fine brass lines. Cards have a 240:298 aspect and 640×796 textures. Give the portrait roughly half the face, followed by an UnifrakturCook name strip and up to four lines of color-accented PT Serif Bold on black. Both OFL licenses ship in `assets/fonts/`. Mirror the family ornaments around the name. Solar has sunbursts, Crimson thorns, Emerald ferns, Cobalt sprays and Violet wings.
- **Card state.** Put the Roman tier at upper left and three copy dots at upper right. Two copies show stacked edges. Three merge into Golden with three filled dots, upgraded rules, a gilt frame and name, subtle sheen and unchanged portrait colors. Omit diamonds and crowns. A printed back shows only family color, Ward halo and Seal chains. Hide identity, portrait, tier, copies and Golden status from inspection until revealed.
- **Shop (42.1% | 15.8% | 42.1%).** Your 3×3 board, round/lives/gold and Fight, then the Merchant with up to 3+2 offers. Buy, move, swap, stack, inspect and sell on the board. No reserve placement. Freeze the whole shop with the button or Shift+F. Reroll clears freeze. F opens Portrait Forge.
- **Battle (39% | 22% | 39%).** Mirror the grids around the centered Astrolabe. Show pending intent before resolved effects, ✧ for vacancies, — for a waiting side and a label for each re-flip or echo. Keep the space above Play free of counters and progress dots. Pause, speed, step, back, skip and hold-to-recall work on this fight. The Battle Log (`.book`) overlays the board with newest reached reveals first. Selecting a row restores that moment and pauses. Skip opens Verdict. Only Continue settles, once.
- **Data and ownership.** Scale both HP bars against combat’s `MAX_HP`. The current 25 HP will follow the rules owner’s change to 30. `VitalsView` reads positive entries only. Buffs support Shield, Regeneration, Mana and existing Reflect. Debuffs support Poison and Weakness. Each icon has a count, tooltip and inspectable history through the cursor. Expand `+N` for the whole group. Unimplemented counters stay hidden. The separate card and rules rework owns balance, mechanics, catalog, plates and Forge recipes. The UI consumes these through the existing adapters with the sigil fallback.

Run `cargo run -- --blackletter-walk DIR --window 1920x1080` for the shop through Continue. Repeat with `--blackletter-showcase` for edge cases and at `1280x720` for both. The showcase spells out Mirror Trap’s base rule to exercise four lines. Only the last two views use synthetic status counts.

## 4×3 directional chains and Infuse (2026-12-14, [games#67](https://github.com/makscee/games/issues/67))

This is the agreed direction for the next prototype. The playable build still uses the 3×3 sweep described above. See the [starter set handoff](STARTER_SET.md) for the planning brief, open questions and draft cards.

### Building the board

Use four columns and three rows. Each card starts with a simple effect and an arrow. Shop effects can change where arrows point. A card with a scalable effect has one **Value** that other cards can change. Growth persists across shops. Buying, selling, opening a shop and ending a shop can all trigger effects. Players can invest in a card for its future use, including its economic effects.

**Shop economy**. Gold payouts never scale with Value. Infusing a card with a high-Value partner must not multiply its income. Cards can still support the economy. For example, a card could generate another card that the player can keep or sell for a fixed price.

**Infuse** combines two cards in one square, freeing the other square. The fused card keeps both effects. For two numbered cards, both effects use the same new Value, `(A + B) / 2`. For example, combine a Value 8 Spark that deals damage with a Value 2 Guard that grants Shield. The result deals 5 damage and gains 5 Shield when it fires. The freed square can break an existing route or make room for a new one.

### Resolving a battle

1. Both players start a chain at the left edge of the top row, then the middle row, then the bottom row. A card fires and passes activation along its arrows.
2. An empty square, the edge, or a card already activated in this chain ends that branch. Branches share the same record of activations. Two paths reaching one card fire it once. It can fire again in the next chain.
3. For each chain, score each side’s unblocked damage against the opposing Shield for that chain. Excess Shield expires. Add the three scores. Higher total wins, with no HP cutoff. For example, an attack of 10, 18, 3 against Shield of 0, 12, 0 scores 19.

Keep ordinary opponents hidden before combat and the Champion visible. Players can defend by disrupting enemy routes and protecting their own, as well as by timing Shield. Omit population statistics.

### Open design questions

- Which arrows survive Infuse? Keeping both could make branching too easy. Keeping one leaves the question of how players create forks.
- How should rules that need no number interact with Infuse and effects that read or modify Value?
- How should the game handle a half point when two Values have an odd sum?

### Phosphor Open · visual baseline (14 December 2026, [games#69](https://github.com/makscee/games/issues/69))

Use **Phosphor** for the portrait treatment and **Open** for the frame. This is the visual target for the 4×3 game. It supersedes earlier layout and portrait constraints for this design. The existing Bevy game and its historical art workflow remain unchanged.

Reading both builds takes priority. Each card shows Value, its blackletter name and a bright outgoing arrow on one line, a full-width dithered portrait, and the complete effect in plain type. Faction color ties those parts together. A tier, if used, sits on the seam. At 16:9, put both 4×3 boards side by side and keep the active chain, scores and current effects visible. See the [visual specification](art/PHOSPHOR.md) for measurements, colors, rendering and the preserved studies.

**Reopen chain entry in the next discussion.** Three left-edge starts above are the earlier proposal. A single redirect at each can funnel all three into one route too easily. Explore different entry positions and starting with one chain, adding more over the run. Neither the schedule nor the example replay settles this.

Aim for roughly 80% building your own engine and 20% reading and responding to other builds. This is a design intention, not a balance formula. General protection should help against unknown opponents. The visible Champion should give players a reason to adapt one purchase or placement at a time. Continue with the [mechanics and starter set handoff](STARTER_SET.md).
