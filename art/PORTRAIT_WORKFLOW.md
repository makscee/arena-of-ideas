# Portrait Art Workflow (Batch-First)

Guide Maks through 4 stages to build a cohesive set of 2.5D Portrait Forge plates grounded in real public-domain museum paintings and engravings. Keep every intermediate file in scratch until Stage 4 so the repo stays clean.

Consult [art/ART_DIRECTION.md](ART_DIRECTION.md) for each color's locked print mode, risograph ramp, and composition range.

---

## Batch Sizing (Faster & More Cohesive)

Work on a **set of 3–6 cards at once** (e.g., an entire color's units + aura, or a themed Fusion batch) instead of one card at a time:
- One shared painting gallery establishes a unified artistic vocabulary across the set.
- Silhouettes, camera distances, and light polarities are planned together so cards in the same color read as distinct characters in one world.
- Stage 2 collages run in parallel; Stage 3 ChatGPT passes run sequentially in one queued batch.

---

## Stage 1 — Shared Painting & Cutout Gallery

1. **Scope the set:** Name the cards in the batch (read `src/cards.rs` for tier, stats, and ability text) and sketch each card's distinct silhouette/prop need (e.g., mounted vs. standing, sword vs. bow vs. relic — match the card's actual theme).
2. **Pull 12–16 public-domain / CC0 works** (or a focused 6–8 pull when refining one card) — **never search Wikimedia Commons with literal fantasy-RPG words** (`"vampire"`, `"cultist"`, `"necromancer"`), which return cartoons, winged demons, Lucifer, and movie posters instead of real museum art:
   - **Discover by visual archetype via web search first (`search_web`):** Translate each card into what real 1500–1920 art actually depicts (e.g., for *Vampire*: pale gaunt aristocrat in black velvet/cloak, nocturnal silhouette — El Greco, Whistler, Sargent, Titian, Spilliaert, Grimshaw; for *Cultist*: candlelit hooded ascetic/penitent — Georges de La Tour, Zurbarán; for *Reaper*: Doré, Rethel, Holbein), then fetch exact verified PD/CC0 titles from Wikimedia Commons categories or museum open-access archives (AIC, Rijksmuseum, Cleveland, Prado).
   - Deliberately mix **stark black-on-white woodcuts/ink** (lifts cleanly via `tight_cut()` for the **Crude Zine** lane) and **tonal oil paintings & tenebrist etchings** (for the **Faithful Cutout + Darkroom Glaze** lane).
   - **Prefer self-contained atmospheric scenes over separate per-card backdrops:** Don't force a separate backdrop pick for every card when camera angles and lighting won't match. Keep standalone mood landscapes (e.g., Friedrich's *Abbey in the Oakwood*) as atmosphere anchors rather than bolted-on backgrounds.
   - **Strict subject-fit gate (zero padding):** Visually vet every candidate on a contact sheet before showing Maks. Drop museum frames, low-res files, non-PD licenses, and **any off-theme anatomy or trope** (zero winged angels/demons/Lucifer for non-winged units, zero goofy cartoons, zero bright sunlit crowds). Never pad a gallery to hit a count — 6–8 dead-on paintings beat 16 padded ones. Tag each card (`Woodcut` / `Engraving` / `Ink` / `Oil`).
3. **Present one inline gallery** (`html_preview` → `html_render`):
   - Numbered grid (`1..N`) with an **Original / Chiaroscuro B&W** toggle and click-to-zoom.
   - Keep both `<img>` views in the DOM (toggled via CSS) so `html_render` inlines every image; omit clipboard Copy buttons (sandboxed iframes block clipboard writes).
   - Ask Maks to reply with picks per card (e.g., `berserker: 2, 7; archer: 4, 9`) plus any quick vibe or prop notes.

**Done when:** Maks has selected 1–3 source works per card (or requested a replacement batch for any card that missed).

---

## Stage 2 — Vibe-Steering Collages (0% AI, Two Lanes)

Before spending AI generations, build fast handmade `1032×664` (exact `516:332` ratio) pure-monochrome collages from Maks's picked paintings to lock framing, silhouettes, and vibe across the set.

- **Who builds collages:** Delegate visual compositing to **Claude Opus 5.5** (`delegate_task` on an active Claude provider, `effort: high`) — run cards in parallel.
- **Offer two handmade lanes** on the first 1–2 anchor cards of a new set (or when Maks wants to steer tone) so he can choose where the set sits on the spectrum:
  1. **Faithful Cutout (preserved painting):** Keep the original museum figure/engraving's pose, anatomy, and authentic linework intact; pair with a second picked architectural/landscape plate, one stark geometric light anchor (sun disc, beam, horizon slit), and chiaroscuro vignette.
  2. **Crude Zine / Caricature (tactile cut-paper):** Build directly with [scripts/collage_lib.py](../scripts/collage_lib.py) and inspect the visual bar in `art/refs/zine_knight.png`, `art/refs/zine_necromancer.png`, and `art/refs/zine_mimic.png` first:
     - Lift stark woodcuts off white paper with `tight_cut()` + `levels()` (keep the woodcut paper bright rather than muddy grey) and back them with `contour_outline()`.
     - Give every cutout and geometric anchor rough torn edges via `scissor()`, bury lower edges with dry-bristle `brush()` strokes and `spatter()`, and prefer organic `gouge_rays()` / `hatched_sunburst()` / `pointed_arch()` over ruler-straight vectors.
     - Use photocopy/zine moves where they fit the card's mechanic: mirroring & tone-inverting a print across a blinding slit (`zine_mimic.png`), cloning & flipping flanking woodcuts (`zine_necromancer.png`), and authoring a matching layered depth map alongside the collage for crisp 2.5D card tilt.
- **Visual consistency bar:**
  - Every prop must belong naturally to the figure — choose a source work that already holds the needed weapon/relic, or cleanly remove any replaced weapon so no duplicate or randomly stapled props appear.
  - Keep pure monochrome (black, charcoal, white; zero color tint, borders, or text).
- **Render through real Portrait Forge before showing Maks:**
  - Pack fast with heuristic depth: `python3 scripts/img_to_plate.py <raw> <plate.png> --mode scene`
  - Render real card sheets: `cargo run --bin portrait_sheet -- --card <id> --plate <plate.png> --out <sheet.png>`
  - Inspect the color's actual print column (`1-Bit Dither`, `Stipple`, or `Halftone`) at **both** `320×448` and `224×314` tabletop scale. Watch for recipe distortion traps (e.g., wide `echo_cascade` drift smears fine engravings — render a no-echo check when needed).
- **Present one batch strip** (`html_preview` → `html_render`) with `Card`, `Tabletop Scale`, and `Raw B&W Plate` tabs + click-to-zoom.

**Done when:** Maks approves the lane and composition for each card in the batch (fixing any missing prop or pose mismatch here before Stage 3).

---

## Stage 3 — ChatGPT Darkroom Finalization (`bin/pics`, Optional per Card)

Polish approved Stage 2 collages into cohesive dark-fantasy plates while **preserving the soul, pose, and authentic craft of the original museum paintings**.

- **When to skip Stage 3 (0% AI ship):** A **Crude Zine** plate that already sings in Portrait Forge (like `art/refs/zine_mimic.png` or `art/refs/zine_necromancer.png`) can go straight from Stage 2 to Stage 4 with its layered depth map — glazing can smooth away the torn-paper / photocopy charm. Run Stage 3 on **Faithful Cutout** plates, mixed-source collages, or any zine plate Maks wants atmospherically unified.

- **Primary image engine:** `~/Work/void-board/bin/pics` (runs on Maks's ChatGPT subscription on `m1`, zero browser login needed, up to 4 reference images, ~1 min per image):
  ```bash
  PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics \
    "<prompt>" -o <out.png> <collage_raw.png> <source_painting.jpg>
  ```
  - Always set `PICS_URL=http://m1.twin-pogona.ts.net:8798` (or `http://100.101.0.1:8798`) so `curl` matches `NO_PROXY` on `m4` and bypasses the proxy.
  - `pics` serializes requests behind a lock on `m1`; run batch prompts **sequentially** in one background shell command (`&&`) rather than firing parallel `curl` calls.
  - Only fall back to built-in `image-generator` if `m1:8798` is unreachable.
- **Preserve the original painting (2 faithful glaze tiers — avoid heavy AI re-imagination):**
  - **Light Darkroom Glaze (~25–35%):** Strictly lock the original painting/collage's exact pose, face/helm, proportions, and historical engraving or brush texture. Only heal cut seams, add subtle atmospheric fog/light wrap, and lift crisp specular rim-lights so fine detail survives `2×2` dither.
  - **Medium Atmospheric Glaze (~45–55%):** Preserve the exact figure, silhouette, and historical print/painting DNA from the collage and original reference while deepening chiaroscuro shadow, smoke, and background depth. Prompt explicitly for authentic 16th–19th c. engraving/oil chiaroscuro rather than smooth digital CGI.
  - Skip >65% re-imagination passes unless Maks asks for one — heavy re-renders erase the museum artwork's soul and look generically AI-generated.
- **Pack & present the full batch comparison** (all cards in the set together: `Collage` · `Light Glaze` · `Medium Glaze`, with `Card` / `Tabletop Scale` / `Raw B&W Plate` toggles + click-to-zoom) so Maks judges both individual craft and set cohesion in one pass.

**Done when:** Maks picks the winning plate for every card in the batch (or calls targeted fixes on individual cards).

---

## Stage 4 — Depth Lock, Recipe Polish & Commit

Run only on approved Stage 3 winners:

1. **Generate 2.5D card-tilt depth maps** using Depth Anything V2 (`depth-anything/Depth-Anything-V2-Small-hf`, center-cropped to `516×332` matching `img_to_plate.py`'s crop). Visually inspect every depth map for spikes, flat planes, or inverted halos.
2. **Pack final plates into the repo** (in a worktree off `origin/main` — keep the live checkout clean):
   ```bash
   python3 scripts/img_to_plate.py <winner_raw.png> assets/plates/<id>.png --mode scene --depth-map <depth.png>
   ```
3. **Tune `assets/cards/forge_recipes.json`** per card (lighting `lx/ly`, `crush`, `rim`, `bloom`, and distortion — keep `echo_cascade` off or subtle on detailed engravings).
4. **Verify the full color set:**
   - Render tabletop sheet: `cargo run --bin portrait_sheet -- --filter <color> --out /tmp/<color>_sheet.png`
   - Inspect live Bevy 3D card tilt (`cargo run --bin arena-of-ideas -- --forge-zoom`) when tuning depth or lighting.
   - Record public-domain / CC0 artwork credits in the PR description (or `art/SOURCES.md`).

**Done when:** All cards in the batch render crisply together on the color contact sheet with clean 2.5D tilt depth, tests pass, and the PR is ready/merged.

---

## Tuning Log (Living Adjustments)

Edit this section directly as Maks refines the method across sets:
- **2026-12-06 (v1, from Knight + Paladin trial):** Settled on 4-stage batch flow; `Knight B` (Dürer *St George* + Burgkmair siege + ~35–40% glaze) proved that keeping maximum fidelity to the original engraving beats heavy AI re-renders; `Paladin` proved zero mismatched/duplicate props and disabling wide `echo_cascade` on detailed engravings; standardized on `PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics` (ChatGPT) as primary finalizer.
- **2026-12-06 (v1.1, tactile zine parity):** Extracted [scripts/collage_lib.py](../scripts/collage_lib.py) (`scissor`, `brush`, `tight_cut`, `spatter`, `gouge_rays`, `hatched_sunburst`, `pointed_arch`) + `art/refs/zine_*.png` so new threads replicate the original torn-paper/photocopy zine craft without falling back to sterile vectors; split Stage 1 pulls into woodcuts vs. oil paintings; made Stage 3 glaze optional per card.
- **2026-12-06 (v1.2, Stage 1 lookup overhaul — Violet trial):** Replaced blind Wikimedia Commons fantasy-keyword queries (which returned Lucifer, winged demons, and cartoons) with web-search-first visual archetype discovery + exact museum title/category fetches; dropped mandatory per-card backdrop stitching (mismatched angles) in favor of self-contained atmospheric scenes; made the off-theme rejection gate strict with zero gallery padding.
