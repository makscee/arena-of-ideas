# Portrait Art Workflow (Click-on-Feel Funnel)

Guide Maks through a fast, visual 3-stage funnel to build soulful 2.5D Portrait Forge plates grounded in public-domain graphic prints (woodcuts, engravings, lithographs, mezzotints). Keep every intermediate file in scratch until Stage 3 so the repo stays clean.

Consult [art/ART_DIRECTION.md](ART_DIRECTION.md) for each color's locked print mode, risograph ramp, and composition range.

---

## Core Principles (Learned the Hard Way)

1. **Never make Maks pick raw museum paintings first.** Judging uncropped, unstyled museum JPEGs forces him to imagine the collage, crop, light anchor, and Portrait Forge print pass in his head — look at `art/refs/zine_mimic.png` (an ordinary woodcut face that only works *after* mirroring, inverting, and slicing across a white slit). Source prints silently and jump straight to **real Portrait Forge card previews**.
2. **1–3 cards in parallel (independent tabs, never shared raw galleries).** Each card gets its own silent print search, its own Opus subagent (0% AI Zine & Print cuts running fully concurrently across cards), and 2 print-seeded hybrids in one sequential `bin/pics` queue on `m1` (~2 min for 1 card, ~4 min for 2, ~6 min for 3). Present multi-card runs in one **tabbed** `html_render` view (one tab per card, 6 Forge cards each) so cards never block one another — ship winners immediately and only iterate misses.
3. **Graphic prints over generic oil paintings.** Almost every winning plate comes from **high-contrast monochrome print traditions** (15th–16th c. woodcuts & engravings; 19th/early-20th c. Symbolist & decadent ink/litho/mezzotint plates) that already speak Portrait Forge's dither/stipple language. Ban generic tonal color oil paintings by default (allow an oil painting only for extreme pitch-black tenebrism like Georges de La Tour or Caspar David Friedrich).
4. **Never Frankenstein-combine winners.** When Maks likes two Stage 1 cards (e.g., `"2 and 6 look very good"`), **do not** graft elements from one onto the other (putting #2's arch behind #6 or #6's prop onto #2 makes both feel awkward and overworked) unless Maks explicitly asks to fuse specific pieces. If a Stage 1 card already sings, ship it straight to Stage 3; if he wants another click round, generate **fresh, self-contained takes** in that vibe.

---

## Stage 1 — Broad Vibe Grid (6 Real Forge Cards, 1 Card at a Time)

The agent silently sources verified public-domain / CC0 graphic prints and immediately builds **6 distinct card previews** rendered through real Portrait Forge so Maks can click purely on gut feel.

### 1. Silent Print Sourcing (Zero Raw Gallery Shown)
- Read `src/cards.rs` for tier, stats, and ability text (let the mechanic inspire visual metaphors — e.g. Vampire's life-steal → chalice + vertical drain thread; Mimic → mirrored inverted face).
- **Never search Wikimedia Commons with literal fantasy-RPG nouns** (`"vampire"`, `"cultist"`, `"necromancer"`), which return cartoons, winged Lucifer/Satan paintings, and movie posters. Search by **print medium + artist canon + visual silhouette/metaphor**:
  - **15th–16th c. woodcuts & broadsides (best for Crude Zine):** Albrecht Dürer, Hans Holbein (*Dance of Death*), Michael Wolgemut (*Nuremberg Chronicle*), Lucas Cranach, Martin Schongauer, Hans Baldung Grien, medieval tarot/alchemical/emblem plates.
  - **19th–early-20th c. dark Symbolist & decadent prints (goldmine for Violet / Cobalt / Crimson):** **Harry Clarke** (1919 Poe / 1925 *Faust* ink plates, PD), **Odilon Redon** (*Noirs* charcoal lithographs, MET CC0), **Aubrey Beardsley**, **Gustave Doré** (*The Raven*, *Inferno* — skip winged *Paradise Lost* Satans), **Francisco Goya** (*Los Caprichos* / *Disparates* aquatints), **Giovanni Battista Piranesi** (*Carceri*), **John Martin** (mezzotints), **Alfred Kubin**, **Félicien Rops**.
  - Use `search_web` when needed to map a card archetype to exact museum titles/categories (MET Open Access, Rijksmuseum, Art Institute of Chicago, Cleveland Museum of Art, Wikimedia Commons).
- **Visual vet gate:** Inspect every fetched print on a private contact sheet before building. Drop museum frames, low-res files, non-PD licenses, and off-theme anatomy (zero winged demons/angels for non-winged units).

### 2. Build 6 Distinct Directions in Parallel (`1032×664`, exact `516:332` monochrome)
Span **3 complementary craft lanes** and **varied camera distances** (close-up face · waist-up · graphic silhouette · distant architectural scene) in one grid:
- **2–3 Crude Zine / Cut-Paper Cuts (0% AI)** — Delegate to **Claude Opus 5.5** (`delegate_task` on an active Claude provider, `effort: high`) using [scripts/collage_lib.py](../scripts/collage_lib.py) and `art/refs/zine_knight.png`, `art/refs/zine_necromancer.png`, `art/refs/zine_mimic.png` as the visual bar:
  - Lift stark ink off light paper via `tight_cut()` + `levels()`, back with `contour_outline()`, roughen edges with `scissor()`, ground lower edges with dry-bristle `brush()` + `spatter()`, and use photocopy moves (mirror/invert, clones, double-lined `pointed_arch()`, torn moon discs, hatched/woodcut wedge rays).
  - Remove all printed page margins, borders, captions, and mismatched props cleanly.
- **1–2 Dark Print / Symbolist Scenes (0% AI)** — Delegate to **Claude Opus 5.5** for restrained, atmospheric framing of an authentic lithograph/engraving (e.g., Odilon Redon charcoal or Doré plate) paired with at most one stark graphic light anchor (crescent, moon disc, lancet slit) without over-collaging.
- **2 Print-Seeded Hybrids (`bin/pics`)** — Essential for fantasy-only archetypes (Vampire, Mimic, Hexer, Vengeance) that have no literal museum painting. Seed ChatGPT directly with 1–2 of the downloaded PD prints so it inherits authentic 19th-century engraving/lithograph/woodcut grain instead of smooth digital CGI:
  ```bash
  PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics \
    "<prompt>" -o <out.png> <source_print_1.jpg> [<source_print_2.jpg>]
  ```
  - Always set `PICS_URL=http://m1.twin-pogona.ts.net:8798` (or `http://100.101.0.1:8798`) so `curl` matches `NO_PROXY` on `m4`.
  - `pics` serializes behind a lock on `m1`: run its 2 prompts **sequentially** (`&&`) in one background shell command while Opus delegates run in parallel. Only fall back to built-in `image-generator` if `m1:8798` is unreachable.

### 3. Render Through Real Portrait Forge & Present One Click-on-Feel Grid
- Pack fast with heuristic depth (`python3 scripts/img_to_plate.py <raw> <plate.png> --mode scene`) and render via `portrait_sheet --card <id> --plate <plate.png> --out <sheet.png>`.
- Extract the card's **locked color print column** (`1-Bit Dither`, `Stipple`, or `Halftone` — see `ART_DIRECTION.md`) at both full Card (`320×448`) and Tabletop (`224×314`) sizes, plus the `516×332` Raw B&W plate.
- Present via `html_preview` (check desktop `728px` + mobile `390px`) → `html_render`:
  - Numbered 6-card grid (`#1..#6`) — or **one tab per card** for a 2–3 card parallel run — with `Card` · `Tabletop` · `Raw B&W` toggle (keep all `<img>` tags in the DOM via CSS so `html_render` inlines every image), optional `Compare Current` toggle, and tap-`#N` favorite markers.
  - **No 1px inner scroll traps:** Always set `html, body { overflow: hidden; }` and pass `height` generously (`max(desktopHeight, mobileHeight) + 24`, capped at `2000`) so the iframe never develops a 1px vertical scrollbar that hijacks T3 chat scrolling.
  - **No custom JS zoom modals:** T3 Code natively zooms any `<img>` on click; custom lightboxes cause double-zoom.
  - **No clipboard Copy buttons:** sandboxed iframes block clipboard writes.
  - Check badge/button contrast in dark mode before calling `html_render`.
- **Bank promising unused plates:** If Maks calls out an unused plate as cool for another card, save its monochrome raw plate under `art/refs/bank/` so it isn't lost in scratch.
- Ask Maks for his gut picks (e.g., `"6"`, `"2 and 6"`, or `"none, go weirder / more architectural"`).

**Done when:** Maks picks a winner (go straight to **Stage 3**) OR picks 1–2 vibes to explore further (**Stage 2**).

---

## Stage 2 — Optional Refinement Round (Skip if Stage 1 Already Hits)

Run **only** if Maks wants another click round before locking — never force Stage 2 on a Stage 1 card that already sings.

- **Stay clean and self-contained — never Frankenstein-combine elements** from two different winners unless Maks explicitly asks to merge specific parts (e.g., `"put 2's face with 6's chalice"`).
- Good Stage 2 moves:
  - **Fresh self-contained variations in the winning vibe/lane** (4–6 new takes with different poses, camera distances, or light polarities inside the same print tradition).
  - **Faithful Darkroom Glaze (`~25–35%` via `bin/pics`)** on a 0%-AI cutout/collage that Maks wants atmospherically unified — strictly lock the original figure's face, pose, and historical linework; only heal cut seams and add subtle mist/rim-light. Skip >60% re-renders.
  - **Targeted single-axis fix** (e.g., tighter crop, cleaner background, swap one prop, or adjust contrast for tabletop `224×314` readability).
- Render all candidates through real Portrait Forge and show the same clean `html_render` grid (no custom JS zoom modal).

**Done when:** Maks picks the winning plate.

---

## Stage 3 — Depth Lock, Recipe Polish & Commit

Run only on the approved winner:

1. **Generate a 2.5D card-tilt depth map** using Depth Anything V2 (`depth-anything/Depth-Anything-V2-Small-hf`, cached locally in `~/.cache/huggingface/hub` — run via `uv run --with torch --with transformers --with pillow --with numpy`, center-cropped to `516×332` matching `img_to_plate.py`'s crop). Visually inspect the depth map for spikes, flat planes, or inverted halos. (For layered 0%-AI zine collages, a hand-authored layered depth map from Opus works equally well.)
2. **Pack the final plate in a clean worktree off `origin/main`** (keep live checkouts on `main`):
   ```bash
   python3 scripts/img_to_plate.py <winner_raw.png> assets/plates/<id>.png --mode scene --depth-map <depth.png>
   ```
3. **Tune `assets/cards/forge_recipes.json`** for the card (`light.lx/ly` aimed at the plate's actual focal light, `crush`, `rim`, `bloom`, and distortion — keep `echo_cascade` off or subtle on detailed engravings).
4. **Verify the full color set:**
   - Render the color contact sheet: `portrait_sheet --filter <color> --out /tmp/<color>_sheet.png` and inspect visually so the new card matches the visual weight and silhouette clarity of its color peers.
   - Inspect live Bevy 3D card tilt (`cargo run --bin arena-of-ideas -- --forge-zoom`) when tuning depth or lighting.
   - Run tests (`cargo test`), record public-domain / CC0 source credits in the PR description, and ship.

**Done when:** The card renders crisply alongside its color set with clean 2.5D tilt depth, tests pass, and the PR is ready/merged.

---

## Tuning Log (Living Adjustments)

Edit this section directly as Maks refines the method across sets:
- **2026-12-06 (v1, Knight + Paladin trial):** `Knight B` (Dürer *St George* + Burgkmair siege + ~35–40% glaze) proved keeping fidelity to the original engraving beats heavy AI re-renders; `Paladin` proved zero duplicate/mismatched props and disabling wide `echo_cascade` on fine engravings; standardized on `PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics`.
- **2026-12-06 (v1.1, tactile zine parity):** Extracted [scripts/collage_lib.py](../scripts/collage_lib.py) + `art/refs/zine_*.png` so new threads replicate torn-paper/photocopy zine craft without falling back to sterile vectors.
- **2026-12-06 (v1.2, lookup fix):** Dropped blind Wikimedia fantasy-keyword scraping (Lucifer/winged demons/cartoons) and forced per-card backdrop stitching.
- **2026-12-06 (v2, Click-on-Feel Funnel — Vampire trial):** Eliminated the raw-painting Stage 1 gallery completely — agent now sources graphic prints silently (woodcuts + Symbolist/decadent prints like Harry Clarke, Odilon Redon, Beardsley, Doré; banning generic oil paintings) and opens directly with 6 rendered Portrait Forge cards (1 card at a time) across Zine, Dark Print, and Print-Seeded Hybrid lanes. Made Stage 2 optional and banned Frankenstein-combining two winners (original Stage 1 #6 beat every mashup). Removed custom JS zoom modals from `html_render` grids because T3 Code natively zooms images on click.
- **2026-12-06 (v2.1, 3-color parallel tabbed run — Berserker · Treant · Hexer):** Validated 3-card parallel Stage 1 (3 concurrent Opus delegates + 1 sequential 6-image `bin/pics` queue, ~6 min total, 3/3 shipped directly from Stage 1); added `art/refs/bank/` for saving cool unused plates; fixed T3 iframe 1px scroll hijack by requiring `html, body { overflow: hidden; }` and generous `height` covering mobile `contentHeight`.
