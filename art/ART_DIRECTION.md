# Arena of Ideas — Portrait Art Direction (Mood Board Bible)

- **Global mood board:** `https://pin.it/60k4a6Nm6` (Maks's `cards` board)
- **Sole portrait engine:** Portrait Forge v2 (`crates/arena_card_render/src/forge.rs`, `assets/cards/forge_recipes.json`). Legacy `assets/cards/recipes.json` / `portrait_v2.rs` is being retired as all 38 portraits move to Forge.
- **Subject pipeline (settled in PR #884):** Full-scene **2.5D POM relief plates** (`assets/plates/<id>.png`, `scene_plate: true`, built via `scripts/img_to_plate.py --mode scene`) — exact 2D dark-fantasy composition fidelity, relightable via Lamp Orb + cliff-clamped 2.5D parallax. 2-layer diorama cutouts and 3D `.glb` hero meshes are retired.

---

## 1. Global Vibe (Every Card Shares This World)

Distilled directly from Maks's Pinterest board:

1. **Minimal, mysterious, anti-concrete silhouettes inside a real world.** Never isolate sterile busts on empty black, and never draw glossy, literal, concrete fantasy armor with buckles and bricks. Leave detail to shadow, glare, fog, and artifacts so the player's imagination completes the myth. Must read at `224×314` tabletop scale in 0.2 seconds.
2. **Style, never a formula.** Cards within one color share the same **texture engine, risograph ink ramp, and mysterious restraint**, while **varying camera distance, light polarity (bright solar vs smoky mid-tone vs obsidian void), and composition** to match each card's mechanic. Units are shadowy mythic figures; Auras are non-humanoid relics, wards, and monumental architecture.
3. **Stark geometric focal light.** Pair forms with high-contrast graphic light anchors: an eclipse ring/disc, a blinding vertical shaft or starburst flare, a glowing sanctuary doorway, or diagonal dusk shafts.
4. **Chunky grainy pixelated print & haunted artifacts.** Every portrait finishes through Portrait Forge v2's **full-scene 2.5D plate (`scene_plate: true`) + Edge Scatter / Echo / ScanTear + grainy `2×2` pixelated Bayer `Dither` (or `Stipple`) + 2–3 ink Risograph Grade (`split`, `bloom`, `dust`)** — harmonizing pixel-for-pixel with the `2×2` dithered card chrome.

---

## 2. The Five Color Grammars

Each color is a distinct **print & craft tradition** inside the same global world (not the same portrait tinted 5 hues):

| Color | Status | Philosophical Pull | Default Ramp | Default Print | Distort & Grade | Composition Range (Style, Not Formula) |
|---|---|---|---|---|---|---|
| **Gold** | **LOCKED (6/6)** | Order · Light · Resolve | `gilded_ash` | Grainy `2×2` `Dither` (`pitch 2.6`) | `Scatter` (+ subtle `Echo` on Tier III) · `split 0.28`, `bloom 0.22–0.38`, `dust 0.36` | Mix of bright solar silhouette (`Knight`), dark intimate diagonal beam (`Squire`), smoky waist-up spear-wall (`Captain`), obsidian vertical light beam (`Paladin`), glowing ward impact (`Shield`), brutalist iron bastion (`Armor`) |
| **Crimson** | *Next* | Fury · Spark · Momentum | `blood_wire` *(or `vermilion_cut`)* | Grainy `Dither` / `Halftone` | `ScanTear` or `EchoCascade` | Aggressive diagonals, kinetic streaks, brutalist red haze, sharp silhouettes |
| **Cobalt** | **LOCKED (5/5)** | Mind · Mirror · Precision | `cobalt_optic` | Grainy `2×2` `Dither` (`pitch 2.6`, `cut 0.01`, `weight 1.04`) | `Scatter` (`spread 0.08`) · `split 0.26`, `bloom 0.30–0.34`, `dust 0.32` | Flooded hall + glowing mirror monolith twin (`Mimic`), mid-shot hooded eye-sigil conjurer (`Hexer`), pointed-hat scholar climbing stone bridge toward crosshair oculus (`Apprentice`), low-angle levitating crowned sovereign linking floating ward-obelisks (`Enchanter`), suspended obsidian crescent prism-eye ward (`Hex`) |
| **Emerald** | *Pending* | Growth · Wild · Abundance | `phosphor` | Grainy `Dither` / `Stipple` | `Scatter` | Organic mist, beasts/roots/spores emerging from nocturnal pine-black |
| **Violet** | **LOCKED (6/6)** | Void · Pact · Entropy | `abyssal_zine` | `Stipple` (`pitch 1.5`, `cut 0.04`, `weight 1.08`) | `Scatter` · `split 0.18`, `bloom 0.34–0.38`, `dust 0.32` | Waist-up shrouded scythe + diagonal moonbeam (`Reaper`), hunched cavern dagger-altar flare (`Cultist`), crowned sovereign in blazing crypt arch + rising hands (`Necromancer`), gothic spire + full-moon aristocrat (`Vampire`), rising weathered grave-mud skull + sword (`Skeleton`), splitting obsidian monolith (`Vengeance`) |

---

## 3. Dual-Color Fusions (10 Curated Pairs)

Fusions use Forge's **Dual-Ramp `FusionSeam`** (`grade.secondary_ramp` + card's `seam_angle_deg`):
- **Primary color** governs the **subject architecture and base print mode**.
- **Secondary color** drives the **second half of the risograph ramp** across the stepped `FusionSeam` and contributes the **signature distort or emitter**.
- Tier III / IV fusions earn heavier framing scale (`1.08–1.18`) and stronger bloom/contrast so they dominate the board at a glance.

---

## 4. Concept Image Generation & Two-Stage Plate Pipeline (Forge-Ready)

1. **Concept generation (monochrome full-scene compositions):**
   - Generate landscape 3:2 monochrome chiaroscuro dark-fantasy scenes in real environments (minimal anti-concrete silhouettes, stark geometric focal light, zero text/UI/borders/sterile busts).
   - Keep concepts **monochrome** (pitch black, smoky charcoal midtones, stark white focal light) so Forge's `Grade` stage applies the exact risograph ramp from `assets/ui_tokens.json` with zero hue drift.
2. **Stage 1 — Concept & Style Approval (NO neural depth maps yet):**
   - Pack candidate concepts fast with heuristic depth only: `python3 scripts/img_to_plate.py concept.jpg out.png --mode scene` (omit `--depth-map`).
   - Render side-by-side tabletop contact sheets through Portrait Forge and get Maks's approval on compositions, print mode, and ramp **before** generating depth maps.
3. **Stage 2 — In-Game Lock (Depth Anything V2 on approved winners only):**
   - Run Depth Anything V2 (`depth-anything/Depth-Anything-V2-Small-hf`, center-cropped to `516×332` to match `img_to_plate.py`'s crop) **only on approved winners** and inspect the depth maps for spikes or inverted halos.
   - Pack final `assets/plates/<id>.png` with `python3 scripts/img_to_plate.py concept.jpg assets/plates/<id>.png --mode scene --depth-map depth.png` (cliff-clamped sculptural normals).
   - Wire `assets/cards/forge_recipes.json`, verify side-by-side via `cargo run --bin portrait_sheet -- --filter <color>`, and inspect live in 3D Bevy (`cargo run --bin arena-of-ideas -- --forge-zoom`).
