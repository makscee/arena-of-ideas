# Arena of Ideas — Portrait Art Direction (Mood Board Bible)

- **Global mood board:** `https://pin.it/60k4a6Nm6` (Maks's `cards` board)
- **Sole portrait engine:** Portrait Forge v2 (`crates/arena_card_render/src/forge.rs`, `assets/cards/forge_recipes.json`). Legacy `assets/cards/recipes.json` / `portrait_v2.rs` is being retired as all 38 portraits move to Forge.
- **Subject pipelines (both supported):**
  1. **3D `.glb` mesh** (`assets/models/<id>.glb` → `subject.mesh_path`): best for hero units/creatures where true 3D camera orbit and strong tabletop tilt parallax shine.
  2. **2.5D relief plate** (`assets/plates/<id>.png` → `subject.plate_path`, built from any concept image via `scripts/img_to_plate.py`): fast 2-second iteration, exact 2D composition fidelity, relightable via Lamp Orb + subtle 2.5D parallax; ideal for Auras, abstract cards, and rapid style exploration.

---

## 1. Global Vibe (Every Card Shares This World)

Distilled directly from Maks's Pinterest board:

1. **Monumental silhouette on pitch black.** One bold central figure, statue, relic, or colossal architectural icon surrounded by generous negative space. Must read at `224×314` tabletop scale in 0.3 seconds.
2. **Stark geometric focal light.** Pair figures with high-contrast graphic light geometry: an eclipse disc/crescent, a blinding starburst flare, a glowing rectangular doorway/portal, or a looming vertical monolith.
3. **Mythic, uncanny, faceless — never glossy fantasy.** Subjects are hooded, visored, stone-carved, masked, or backlit into pure shadow. Avoid anime faces, painted skin pores, and glossy AAA concept-art rendering.
4. **Tactile lo-fi print & old-computer occult.** Every portrait finishes through Forge's Black Crush + Print (`Stipple`, `Dither`, `Halftone`, `Contour`, `Mezzotint`, `Filaments`) + 2–3 ink Risograph Grade. Raw pixels should feel like risograph zines, 1-bit Macintosh / dungeon-synth woodcuts, and haunted CRT plates.

---

## 2. The Five Color Grammars

Each color is a distinct **print & craft tradition** inside the same global world (not the same portrait tinted 5 hues):

| Color | Philosophical Pull | Mood-Board Anchors | Default Ramp | Default Print | Default World | Default Distort | Silhouette & Lighting Rule |
|---|---|---|---|---|---|---|---|
| **Gold** | Order · Light · Resolve | Sunburst sword, stone angel & medallion, solar-masked sentinel, parchment dungeon | `gilded_ash` | `Mezzotint` (or `Dither`) | `Cathedral` | *(none / subtle)* | Symmetrical, monumental, tall relics & visored guardians; blazing top/back starburst (`Godray`); clean dignity |
| **Crimson** | Fury · Spark · Momentum | Vermilion biomechanical sigil, bleeding red fortress, exile silhouette, vortex chasm | `blood_wire` *(or `vermilion_cut`)* | `Halftone` (or `Mezzotint`) | `Vortex` (or `EclipseSea`) | `ScanTear` or `EchoCascade` | Aggressive diagonals, sharp weapons/horns, jagged kinetic silhouettes; harsh side rim light |
| **Cobalt** | Mind · Mirror · Precision | Brutalist dithered tower, starfield doorway, blue chasm citadel, optical eye-gate | `cobalt_optic` | `Contour` (or `Dither`) | `Cathedral` (or `Void`) | `FieldWarp` (subtle) or `EchoCascade` | Architectural, mirrored, refracted geometry & portals; crisp line precision, cool rim edge |
| **Emerald** | Growth · Wild · Abundance | Winged figure in phosphor terminal halo, radial organic vortex, nocturnal mossy canyon | `phosphor` | `Filaments` (or `Stipple`) | `PhosphorDrift` | `Scatter` (soft) | Dense organic silhouettes, roots/antlers/spores/beasts emerging from deep pine-black |
| **Violet** | Void · Pact · Entropy | Crowned silhouette under rose eclipse, hooded lunar watcher, reaching hands, violet graveyard | `abyssal_zine` *(or `eclipse_burn`)* | `Stipple` (or `Dither`) | `EclipseSea` | `Scatter` | Hooded/skeletal/spectral figures; aggressive Black Crush into pitch void + glowing eyes/eclipse rim |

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
