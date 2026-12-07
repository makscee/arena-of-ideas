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
| **Gold** | **LOCKED (6/6)** | Order · Light · Resolve | `gilded_ash` | Crisp `2×2` `Dither` (`pitch 2.0–2.6`) | `Scatter` off on fine engravings · `split 0.09`, `bloom 0.14`, `dust 0.26` | Lone mounted rider before sunlit Camelot cliffs (`Knight`), dark intimate diagonal beam (`Squire`), smoky waist-up spear-wall (`Captain`), dusk-chiaroscuro engraved armored sentinel with banner & gothic heater shield (`Paladin`), glowing ward impact (`Shield`), brutalist iron bastion (`Armor`) |
| **Crimson** | **LOCKED (4/4)** | Fury · Spark · Momentum | `blood_wire` | Crisp `Dither` (`pitch 1.8`) / `Stipple` (`pitch 1.4`) | `scatter` off · `split 0.04–0.05`, `bloom 0.06–0.08`, `dust 0.20–0.22` | Lone kneeling bowman in dark crags (`Archer`), etched gothic fencer with crossed blades (`Dual Wielder`), chiaroscuro woodcut warrior raising blade (`Berserker`), rearing armored standard-bearer hoisting tattered banner amid battle smoke (`Bannerman`) |
| **Cobalt** | **LOCKED (5/5)** | Mind · Mirror · Precision | `cobalt_optic` | Crisp `2×2` `Dither` (`pitch 2.0–2.6`) | `Scatter` off on fine engravings · `split 0.10`, `bloom 0.15`, `dust 0.26` | Flooded hall + glowing mirror monolith twin (`Mimic`), mid-shot hooded eye-sigil conjurer (`Hexer`), pointed-hat scholar climbing stone bridge toward crosshair oculus (`Apprentice`), vaulted-hall bearded enchanter reading glowing grimoire beside orb & armillary (`Enchanter`), suspended obsidian crescent prism-eye ward (`Hex`) |
| **Emerald** | **6/7 (Dragon left)** | Growth · Wild · Abundance | `phosphor` | Crisp `2×2` `Dither` (`pitch 1.6–2.0`) | `Scatter` off on fine engravings · `split 0.03–0.10`, `bloom 0.05–0.16`, `dust 0.18–0.26` | Woodland sage beneath engraved canopy (`Druid`), living thorn-tree trunks (`Treant`), kneeling hunter with pack of five hounds (`Beastmaster`), coiled winged wyrm cradling cracked scaly egg (`Dragon Egg`), snarling wild wolf against rock and pines (`Wolf`), sharpened razor-spiked *Acanthus* barrier (`Thorns`) |
| **Violet** | **LOCKED (6/6)** | Void · Pact · Entropy | `abyssal_zine` | Crisp `Stipple` (`pitch 1.4–1.5`, `cut 0.02`, `weight 1.04`) | `Scatter` off on fine engravings · `split 0.08`, `bloom 0.14`, `dust 0.24` | Hooded skeletal bone-fiddler in shadowed hall (`Reaper`), hooded ritualist with grimoire & smoking chalice in vaulted dark spiral-stair chamber (`Cultist`), crowned sovereign in blazing crypt arch + rising hands (`Necromancer`), austere high-collared aristocrat raising chalice beneath vertical siphon thread (`Vampire`), rising weathered grave-mud skull + sword (`Skeleton`), splitting obsidian monolith (`Vengeance`) |

---

## 3. Dual-Color Fusions (10 Curated Pairs)

Fusions use Forge's **Dual-Ramp `FusionSeam`** (`grade.secondary_ramp` + vertical `seam_angle_deg: 0.0`, `Color 1 Left | Color 2 Right`, locked across both card chrome and portrait):
- **Primary color** governs the **subject architecture and base print mode**.
- **Secondary color** drives the **right half of the risograph ramp** across the vertical stepped `FusionSeam` and contributes the **signature distort or emitter**.
- Tier III / IV fusions earn heavier framing scale (`1.08–1.18`) and stronger bloom/contrast so they dominate the board at a glance.

---

## 4. Portrait Production Workflow

Follow [art/PORTRAIT_WORKFLOW.md](PORTRAIT_WORKFLOW.md) for the 3-stage **100% Authentic Print Funnel**:
1. **Broad Vibe Grid (6 Full-Frame Authentic Print Forge Cards):** Silently source verified PD/CC0 European dark-fantasy **crisp line-based monochrome prints** (Northern European woodcuts/engravings/etchings + Doré, Rembrandt, Pyle, Rethel, Rackham, Goya, Ridinger, Blossfeldt, Desprez, Bewick, Millais — banning Odilon Redon / soft smudgy charcoal portraits, floating frontal busts, bright un-anchored daylight washes under 35% dark shadow mass, magazine cutouts on black, Japanese ukiyo-e, and generic tonal oils), build 6 distinct full-frame figure-in-a-world chiaroscuro prints (3–4 0%-AI via Codex `gpt-6.2-sol` + 2–3 Faithful Single-Seed ChatGPT Edits via `bin/pics` on `m1`) + `art/refs/bank/` reuse, and present them rendered through Portrait Forge (`Col 1 = Dither` / `Col 2 = Stipple` / `--filter auras` for auras) with `Card` · `Raw B&W` · `Original Source` toggles.
2. **Optional Refinement (Never Frankenstein-Combine):** Skip straight to Stage 3 if a Stage 1 card already sings; otherwise run targeted darkroom/crop passes or a fresh 0%-AI print batch (never mash pieces from two different winners together).
3. **Depth Lock & Commit:** Depth Anything V2 (`depth-anything/Depth-Anything-V2-Small-hf`, `516×332` center-cropped) + `scripts/img_to_plate.py --mode scene --depth-map` + `forge_recipes.json` + `--filter <color>` and `--forge-zoom` verification.
