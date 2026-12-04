# Arena of Ideas — Portrait Art Direction (Mood Board Bible)

- **Global mood board:** `https://pin.it/60k4a6Nm6` (Maks's `cards` board)
- **Sole portrait engine:** Portrait Forge v2 (`crates/arena_card_render/src/forge.rs`, `assets/cards/forge_recipes.json`). Legacy `assets/cards/recipes.json` / `portrait_v2.rs` is being retired as all 38 portraits move to Forge.
- **Subject pipelines (both supported):**
  1. **3D `.glb` mesh** (`assets/models/<id>.glb` → `subject.mesh_path`): best for hero units/creatures where true 3D camera orbit and strong tabletop tilt parallax shine.
  2. **2.5D relief plate** (`assets/plates/<id>.png` → `subject.plate_path`, built from any concept image via `scripts/img_to_plate.py`): fast 2-second iteration, exact 2D composition fidelity, relightable via Lamp Orb + subtle 2.5D parallax; ideal for Auras, abstract cards, and rapid style exploration.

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
| **Cobalt** | *Pending* | Mind · Mirror · Precision | `cobalt_optic` | Grainy `Dither` / `Contour` | `FieldWarp` or `EchoCascade` | Architectural portals, mirrored geometry, optical uncanny stillness |
| **Emerald** | *Pending* | Growth · Wild · Abundance | `phosphor` | Grainy `Dither` / `Stipple` | `Scatter` | Organic mist, beasts/roots/spores emerging from nocturnal pine-black |
| **Violet** | *Reaper anchor* | Void · Pact · Entropy | `abyssal_zine` *(or `eclipse_burn`)* | `Stipple` / Grainy `Dither` | `Scatter` | Hooded/skeletal apparitions dissolving into pitch void + eclipse rim |

---

## 3. Dual-Color Fusions (10 Curated Pairs)

Fusions use Forge's **Dual-Ramp `FusionSeam`** (`grade.secondary_ramp` + card's `seam_angle_deg`):
- **Primary color** governs the **subject architecture and base print mode**.
- **Secondary color** drives the **second half of the risograph ramp** across the stepped `FusionSeam` and contributes the **signature distort or emitter**.
- Tier III / IV fusions earn heavier framing scale (`1.08–1.18`) and stronger bloom/contrast so they dominate the board at a glance.

---

## 4. Concept Image Generation Prompt Template (Forge-Ready)

When generating 2D concept portraits (either for direct 2.5D relief plate conversion via `scripts/img_to_plate.py` or as input to Image-to-3D `.glb` generation):

> **Base Prompt Shell:**
> `Stark dark-fantasy sculptural bust / central icon of [SUBJECT], [POSE & SILHOUETTE], centered with generous empty space on a pure flat pitch-black (#000000) background. Dramatic single-source chiaroscuro rim lighting from upper-right, deep carved stone / weathered iron / hooded cloth volume, faceless or visored, zero text, zero UI, zero frame, zero busy background clutter. Aesthetic of vintage dungeon-synth zine, Vermis, high-contrast woodcut engraving and monochrome sculpture.`

- Keep the background **pure black (`#000000`)** so `img_to_plate.py` (and Image-to-3D tools) extract a razor-clean silhouette mask without halo artifacts.
- Keep the concept **monochrome or neutral sculpted grey/ivory** — Forge's `Grade` stage applies the exact risograph color ramp so every card matches `assets/ui_tokens.json` with zero hue drift.
- After generating 3–4 candidates per card:
  1. Convert winner to a 2.5D relief plate (`python3 scripts/img_to_plate.py concept.png assets/plates/<id>.png`) **or** convert to `.glb` (`assets/models/<id>.glb`).
  2. Open Portrait Forge (`F`), click the card's **Color Starter** preset, sculpt Lamp Orb / Crush / Print / Distort, and hit **Save JSON**.
  3. Inspect the whole color family side-by-side via `cargo run --bin portrait_sheet -- --color <color>`.
