# Portrait art workflow

## Directional chains · games#70

The 48 directional cards use the source claims in [SOURCES.md](SOURCES.md) and the [playable revision](PHOSPHOR.md) of the tabletop study. Rebuild with `node src/chains/render/prints.mjs` from the repository root using Node and FFmpeg. Inspect a full shop and a crowded battle at native scale and in the recorded window. Keep engraved midtones, the original trim and animation through UI migrations. Bright paper, a blanket glow or motion lost in a rewrite are regressions. Do not edit the older 3×3 recipe set for these cards.

## Approved 50-card pool · one print per card

For [games#64](https://github.com/makscee/games/issues/64), this section supersedes the six-option stages below. Maks kept Berserker and Pale Rider, rejected the first Time Spiral concept and chose the Strasbourg clock with winding stairs. Both parts of the name have to read in the art. The longer process below remains available for an individual redesign.

1. Match the number, stable ID and color in [portraits.json](portraits.json) to [the copy sheet](../balance/cards.json). Read [SOURCES.md](SOURCES.md) and check the bank first. Compare the artwork itself, since two scans of one engraving count as one claim. Retain proven same-card prints. Move claimed bank files out of the bank and record any retired sources.
2. Work by color. Choose one strong public-domain or CC0 print per subject. Try a period visual metaphor for a hard spell. Check the actual ink at 152 px before widening the search. If the image fails, change framing or source. Show a small comparison when changing the method. Ask before a generative edit or a fully generated scene. Never run a blanket edit pass.
3. Preserve the environment, hatching and a clear focal light. Aim for 35–55% deep shadow. Check the smaller center crop under the tier tab. Save a reduced whole-print reference in `art/refs/roster/<id>.jpg`, and record the full source URL, rights and edits. The crop notation is width × height, offsets from top left in the working scan, black and white levels, then gamma. A negative reverses the ink before leveling.
4. Pack the 516×332 monochrome image and depth map with `scripts/img_to_plate.py --mode scene --depth-map DEPTH.png INPUT.png assets/plates/ID.png`. Register the matching ID in `assets/cards/forge_recipes.json`. Follow [the color recipes](ART_DIRECTION.md). Use one scene for every copy count. Never send an ID or portrait into the back renderer.
5. Inspect the sheet and both faces in the gallery, then sample the actual shop and battle at 1920×1080 and 1280×720. Record any temporary display substitutions separately from gameplay. Keep rule and balance changes out of portrait work.

### What shipped in the pool

- Two retained prints (Berserker and Druid), three bank claims (Bellkeeper, Blight and Pale Rider), 45 newly sourced crops. The 23 starting card recipes included one token. Five aura recipes were separate. Five of eight bank files remain available. The [claim table](SOURCES.md) includes the old reserved works.
- No generated scene or generative image edit appears in this set. An early masked hourglass test was discarded. Depth Anything V2 Small estimated relief for the new plates, including both new bank crops, Pale Rider and the clock. It did not draw the visible ink. The two retained plates and Skeleton are unchanged. Skeleton has no known original scan and no separate Golden face.
- The manifest records individual exceptions, including Mandrake’s herbal facsimile, Rustcap’s negative, the symbolic spells and the retired Lich fusion. Blood Altar uses the approved Violet ink even in the older starter pool, where its rules still say Crimson. The art catalog does not enroll new units in the game.

### Rebuild the gallery

Run from the repository root with Rust and Python 3 with Pillow installed. This reads the committed plates and previews without fetching museum files or running a depth model.

```sh
cargo test --locked --test portrait_roster
python3 scripts/portrait_gallery.py /tmp/arena-prints
# expect: 50 unique scenes, 50 Golden pairs, Skeleton and 5 backs
# open /tmp/arena-prints/arena-portraits.html and /tmp/arena-prints/contact.jpg
```

The local Blackletter renderer produces all 101 faces before the script compresses previews. The sheet uses 152 px cards. The gallery also offers 163, 228 and 244 px, the two shop and two battle sizes across those displays. Choose any card to see the print, plate and both faces, then select an image to enlarge it.

## Individual redesigns

Guide Maks through a fast, visual 3-stage funnel to build soulful 2.5D Portrait Forge plates grounded in authentic European dark-fantasy public-domain **line-based graphic prints** (woodcuts, engravings, etchings, wood-engravings) — mixing **0%-AI full-frame prints** with **Faithful Single-Seed ChatGPT Edits (`bin/pics`)**. Keep every intermediate file in scratch until Stage 3 so the repo stays clean.

Consult [art/ART_DIRECTION.md](ART_DIRECTION.md) for each color's locked print mode, risograph ramp, and composition range.

---

## Core Principles (Learned the Hard Way)

1. **Authentic historical prints first + Faithful Single-Seed ChatGPT Edits.** Multi-reference "new scene" AI prompts drift into generic CGI fantasy and lose the print's soul. Stage 1 mixes **0%-AI full-frame atmospheric prints** with **Faithful Single-Seed ChatGPT Edits** (`bin/pics` on ONE pre-cropped 16:10 print framed as a direct antique-medium edit that locks original line weight, pose, and hatching — zero modern CGI, zero sunbursts). Never pass 2 prints + a brand-new scene prompt, and **never paste magazine-style cutouts with white scissor edges onto flat black backgrounds**.
2. **Crisp European line-print canon + figure-in-a-world + dark chiaroscuro floor (35–55% shadow).** Every card shares one cohesive medieval/gothic/Nordic engraved-folio world built from **inked linework** (engravings, etchings, wood-engravings, woodcuts) showing a **3/4 or full-body figure inside a real shadowed world** (arches, halls, crags, woods, ruins). **Ban Odilon Redon and all soft smudgy charcoal lithographs**, **ban floating frontal busts or macro face close-ups**, **ban bright daylight paper washes** (every plate must anchor **35–55% deep dark shadow mass** — if an authentic engraving is bright daylight, darkroom shadow-anchor or dusk-restore its sky/backdrop before shipping), and ban Japanese ukiyo-e, classical nude mythology, and generic tonal oils.
3. **Never make Maks pick raw museum files first — show Forge cards alongside their Original Source.** Source prints silently and jump straight to real Portrait Forge card previews with a clean `Card` · `Raw B&W` · `Original Source` switcher so Maks can judge both the finished card AND how faithfully it honors the real print.
4. **Preserve atmospheric print background detail — with a 35–55% dark shadow floor.** Do not crush Doré, Kittelsen, Rembrandt, or wood-engraving backgrounds into flat featureless black voids, AND do not leave bright 75–80% daylight paper washes flooding the frame (which hijack tabletop focus like a selected/foil state). Keep mid-tone woodland, architecture, storm clouds, and crosshatching texture breathing inside 35–55% deep shadow while one focal light anchor drives card readability.
5. **1–3 cards in parallel on Codex (`gpt-6.2-sol`) + base-before-fusion bank reuse.** Run 1 **Codex (`gpt-6.2-sol`, `reasoningEffort: high`)** delegate per card concurrently in one tabbed `html_render` view — **never run Claude Opus on `antigravity` / `antigravity-agents`**, which has tiny third-party quota limits. Process base cards and tokens before their dependent Fusions so strong runner-ups bank into `art/refs/bank/` and fill fusion/future card tiles at zero extra cost.
6. **Never Frankenstein-combine winners.** When Maks likes two Stage 1 cards, **do not** graft pieces from one onto the other unless he explicitly asks. Ship a hit straight to Stage 3, or do a clean single-axis refinement (e.g., lifting background detail, tightening crop, swapping light polarity).
7. **Dual-color Fusions always use a clean `0°` vertical split** (`Color 1 Left | Color 2 Right`) across both card chrome and Portrait Forge's `FusionSeam`.

---

## Stage 1 — Broad Vibe Grid (6 Real Forge Cards per Tab: 3× 0%-AI + 3× Single-Seed)

The agent silently sources verified public-domain / CC0 European dark-fantasy graphic prints (plus relevant plates from `art/refs/bank/`) and builds **6 distinct card previews** rendered through real Portrait Forge (**3× 0%-AI full-frame prints** via Codex + **3× Faithful Single-Seed ChatGPT Edits** via `bin/pics` on `m1`, or `4+2` when a card already has abundant exact-match prints).

### 1. Silent Print Sourcing (Zero Raw Gallery Shown)
- **Deduplicate FIRST — read [art/SOURCES.md](SOURCES.md) before searching.** **NEVER reuse any historical print already claimed by a shipped card** (e.g. Dürer *Saint Eustace* is already `Beastmaster`, Rembrandt *Faust* is already `Hexer`, Doré *Camelot* is already `Knight`). Every card in the 38-card roster must have a unique source artwork.
- Read `src/cards.rs` for tier, stats, and ability text (let the mechanic inspire visual metaphors).
- Check `art/refs/bank/` first — if a banked plate naturally fits the card (especially Fusions), slot it in as Tile `#1` (`Bank Reuse`) along with its original source print.
- **Never search Wikimedia Commons with literal fantasy-RPG nouns** (`"vampire"`, `"cultist"`, `"necromancer"`), which return cartoons, winged Lucifer/Satan paintings, and movie posters. Search by **print medium + European dark-fantasy artist canon + silhouette/metaphor**:
  - **15th–17th c. Northern European woodcuts, engravings & etchings (best for crisp ink silhouettes):** Albrecht Dürer *(darken daylight skies/hills to chiaroscuro)*, Hans Holbein (*Dance of Death*), Michael Wolgemut (*Nuremberg Chronicle*), Lucas Cranach, Martin Schongauer, Hans Baldung Grien, Hans Burgkmair, Albrecht Altdorfer, Jost Amman, Jacques Callot, Rembrandt, Ferdinand Bol, G. B. Castiglione, Matthäus Merian.
  - **18th–early-20th c. Gothic / Romantic / Nordic monochrome line prints (goldmine for atmospheric dark chiaroscuro):** **Gustave Doré** (*Inferno*, *Idylls of the King*, *Orlando Furioso*, *The Raven*, *Ancient Mariner*, *Bible* — skip winged *Paradise Lost* Satans), **Alfred Rethel** (*Totentanz*), **Howard Pyle** (medieval woodcut ink), **Arthur Rackham** (monochrome ink/silhouettes), **Francisco Goya** (*Los Caprichos* / *Disparates* aquatints), **Giovanni Battista Piranesi** (*Carceri*), **Louis Jean Desprez**, **Thomas Bewick**, **John Everett Millais**, **Theodor Kittelsen** (*Skogtroll*, *Pesta* — crisp dark compositions only), **Johann Elias Ridinger**, **Alfred Kubin**, **Ivan Bilibin**, **Karl Blossfeldt** (botanical auras).
  - **Banned sources & framings:** **Odilon Redon** and all soft/smudgy charcoal lithographs or velvety portrait fog, **floating frontal busts / macro face close-ups** without a real world, **bright un-anchored daylight paper washes** (<35% dark shadow mass), Japanese ukiyo-e / woodblocks (Hokusai, Kuniyoshi, Yoshitoshi), generic tonal color oil paintings, classical nude mythology, winged angels/demons for non-winged units.
- **Visual vet gate:** Inspect every fetched print on a private contact sheet before building. Drop museum frames, low-res files, non-PD licenses, and off-vibe subjects that would look awkward as a dark-fantasy game card.
- **Wikimedia fetching guardrails:** Use the Wikimedia Commons API with `filetype:bitmap` (explicitly skip `.djvu`, `.pdf`, `.svg`, `.gif`), a descriptive custom `User-Agent` (generic `Mozilla/5.0` gets throttled), `0.5s` pacing between API queries, and `max_workers=2` with 429/503 backoff. Do **not** call `collectionapi.metmuseum.org` (returns HTTP `410 Gone`) — query MET CC0 prints via Wikimedia Commons using `"MET"` alongside the artist/work.

### 2. Build 6 Distinct Full-Frame Atmospheric Print Directions in Parallel (`1032×664`, exact `516:332` monochrome)
Delegate 1 **Codex (`gpt-6.2-sol`, `providerInstanceId: "codex"`, `reasoningEffort: "high"`)** per card in parallel to build the **3× 0%-AI plates (`plate_1..3.png`)**, while simultaneously running the **3× Faithful Single-Seed ChatGPT Edits (`pics_4..6.png`)** sequentially on `m1` in the background (**never** delegate Opus on `antigravity` — tiny third-party quota; keep sourcing tight at ~8–15 vetted prints per card so Stage 1 stays fast!). Span **varied camera distances, light polarities, and print mediums** across the 6 full-frame tiles:
- **3–4 Pure 0%-AI Full-Frame Atmospheric Prints (`plate_1..3.png`)** — Faithfully frame authentic line-based engravings, etchings, wood-engravings, or dark aquatints (Doré, Rembrandt, Rethel, Pyle, Rackham, Goya, Dürer, Desprez, Burgkmair, Ridinger, Blossfeldt — **never** Odilon Redon soft charcoal portraits). **Preserve rich full-frame background engraving detail while maintaining a 35–55% deep shadow floor** (forest canopy, vaulted arches, storm clouds, crosshatching — never crush the background to flat pure black, never leave an 80%-white daylight wash, and **never cut a figure out with white scissor borders onto a black void**).
- **2–3 Faithful Single-Seed ChatGPT Edits (`pics_4..6.png` → normalized `1032×664` `L` `plate_4..6.png`)** — Use when an authentic historical print ALREADY genuinely depicts the card's hero/archetype and benefits from a minimal surgical edit (e.g., swapping a sword for a war-banner, placing an egg inside an existing coiled dragon, removing a tiny secondary figure, or seamlessly extending empty side margins to 16:10 in matching burin/woodcut lines).
  - **Command (always sequential with `&&`, ~40–50s/image — `m1` has one worker):**
    ```bash
    PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics "<prompt>" -o <out.png> <single_seed.png>
    ```
  - **Seed prep:** Crop ONE vetted print to a clean subject with **full unclipped headroom**, scale height to `664` inside a `1032×664` grayscale canvas, and pad narrow sides with neutral edge-sampled color (never stretch/squish, never pass 2 prints, never feed a busy multi-figure tangle).
  - **Prompt template:** Start with `"MINIMAL / DIRECT [ERA & MEDIUM] RESTORATION EDIT of this exact [artist/subject] print. Lock the exact [subject, pose, line thickness, burin/woodcut hatching]. Edit ONLY: (1) remove borders/text and seamlessly extend blank side margins full-bleed 16:10 in identical [medium]; (2) [at most one surgical prop/backdrop edit]. Strictly authentic antique monochrome [medium] — ZERO modern CGI, ZERO digital shading, ZERO color, ZERO sunburst halos, ZERO extra figures, ZERO text or borders."`
  - **Hard boundary:** **NEVER swap the original print's main character or animal for an unrelated subject** (e.g., replacing a child or boar-hunter with a wolf Beastmaster). If the print doesn't already depict the right hero/creature, drop it and source a better print.
- **RETIRED / BANNED — Crude Zine magazine cutouts on black:** Do NOT use `tight_cut()` + `contour_outline()` + `scissor()` to paste white-rimmed character cutouts onto flat dark/black backgrounds. They read like crudely snipped magazine stickers rather than cohesive antique prints.
- **Single-unit cards = ONE hero subject.** Never use 2-person fencing diagrams or multi-character duels for solo unit cards (`Archer`, `Dual Wielder`, `Berserker`) unless one lone fighter clearly dominates.
- **Keep Portrait Forge sharp on fine engravings.** Avoid heavy `bloom` (>0.15), wide `split` (>0.10), or heavy `scatter` on crisp woodcuts/engravings — they blur the ink lines into mud. Default crisp Stage 1 Forge settings: Crimson `dither pitch 1.8 / split 0.05 / bloom 0.06 / scatter off`; Emerald `dither pitch 1.8–2.0 / split 0.08–0.10 / bloom 0.12–0.16 / scatter off`; sharp Auras `pitch 1.6 / split 0.03 / bloom 0.05 / scatter off`.
- Remove all printed page margins, borders, captions, artist signatures, and competing background figures cleanly. Keep clean unclipped headroom!

### 3. Render Through Real Portrait Forge & Present One Click-on-Feel Grid
- Pack fast with heuristic depth (`PYTHONDONTWRITEBYTECODE=1 python3 scripts/img_to_plate.py <raw> <plate.png> --mode scene`) and render via `./target/release/portrait_sheet`:
  - **Units & Tokens:** `portrait_sheet --card <id> --plate <plate.png> --out <sheet.png>` (use a scratch `forge_env` for cards without `forge_recipes.json` entries yet so `scene_plate: true` and `0°` vertical fusion splits render cleanly). The sheet has 6 columns (`pad=18`, `320×448` top row): `Col 0 = Mezzotint`, **`Col 1 = 1-Bit Dither` (`x=356..676`)**, **`Col 2 = Stipple` (`x=694..1014`)**, `Col 3 = Halftone`. Always crop the card's **locked color print column** (`Col 1` for Dither, `Col 2` for Stipple — do NOT accidentally crop Col 0 Mezzotint!).
  - **Auras (`shield`, `armor`, `thorns`, `hex`, `vengeance`):** Live under `"auras"` in `forge_recipes.json`; `--card <aura>` panics — instead drop the packed plate at `forge_env/assets/plates/<aura>.png`, run `portrait_sheet --filter auras --out <auras.png>`, and crop the aura's column.
- Export `card_N.jpg`, `516×332` `raw_N.jpg`, and `516×332` `src_N.jpg` (the exact original PD source print for each tile — **always preserve aspect ratio** via `thumbnail((504, 320))` centered on a dark matte; NEVER `.resize((516, 332))` directly, which squishes portrait prints!).
- Present via `html_preview` (check desktop `728px` + mobile `390px`) → `html_render`:
  - Numbered 6-card grid (`#1..#6`) — or **one tab per card** for a 2–3 card parallel run — with **`Card` · `Raw B&W` · `Original Source`** toggle (NO `Tabletop` view; keep all `<img>` tags in the DOM via CSS so `html_render` inlines every image).
  - Display the exact original artist & work credit under each tile.
  - **No fake interactive pick/favorite buttons:** sandboxed `html_render` iframes cannot send selections back to the agent; Maks replies in chat with his picks.
  - **No 1px inner scroll traps:** Always set `html, body { overflow: hidden; }` and pass `height` generously (`max(desktopHeight, mobileHeight) + 24`, capped at `2000`) so the iframe never develops a 1px vertical scrollbar that hijacks T3 chat scrolling.
  - **No custom JS zoom modals:** T3 Code natively zooms any `<img>` on click; custom lightboxes cause double-zoom.
  - **No clipboard Copy buttons:** sandboxed iframes block clipboard writes.
  - Check badge/button contrast in dark mode before calling `html_render`.
- **Bank promising unused plates:** Whenever Maks calls out an unused plate as reusable for another card, save its monochrome raw plate under `art/refs/bank/` (plus note its PD source).

**Done when:** Maks picks a winner (go straight to **Stage 3**) OR asks for targeted tweaks / fresh prints (**Stage 2**).

---

## Stage 2 — Optional Refinement Round (Skip if Stage 1 Already Hits)

Run **only** if Maks wants tweaks before locking — never force Stage 2 on a Stage 1 card that already sings.

- **Stay clean and self-contained — never Frankenstein-combine elements** from two different winners unless Maks explicitly asks.
- Good Stage 2 moves:
  - **Targeted single-axis darkroom passes** (e.g., 3–4 brightness/background-detail passes on a Doré engraving, tighter/wider crop, moving a light anchor, or adjusting contrast for dither readability).
  - **Fresh 0%-AI real-print batch** if the sourced prints missed the dark-fantasy vibe.
- Render all candidates through real Portrait Forge and show the same clean `Card` · `Raw B&W` · `Original Source` `html_render` grid.

**Done when:** Maks picks the winning plate.

---

## Stage 3 — Depth Lock, Recipe Polish & Commit

Run only on the approved winner:

1. **Generate a 2.5D card-tilt depth map** using Depth Anything V2 (`depth-anything/Depth-Anything-V2-Small-hf`, cached locally in `~/.cache/huggingface/hub` — run via `uv run --with torch --with transformers --with pillow --with numpy`, center-cropped to `516×332` matching `img_to_plate.py`'s crop). Visually inspect the depth map for spikes, flat planes, or inverted halos. (For layered 0%-AI zine collages, a hand-authored layered depth map from Opus works equally well.)
2. **Pack the final plate in a clean worktree off `origin/main`** (keep live checkouts on `main`):
   ```bash
   python3 scripts/img_to_plate.py <winner_raw.png> assets/plates/<id>.png --mode scene --depth-map <depth.png>
   ```
3. **Tune `assets/cards/forge_recipes.json`** for the card (`light.lx/ly` aimed at the plate's actual focal light, `crush`, `rim`, `bloom`, and distortion — keep `echo_cascade` off or subtle on detailed engravings; for Fusions always set `seam_angle_deg: 0.0`).
4. **Verify the full color set:**
   - Render the color contact sheet: `portrait_sheet --filter <color> --out /tmp/<color>_sheet.png` and inspect visually so the new card matches the visual weight and silhouette clarity of its color peers.
   - Inspect live Bevy 3D card tilt (`cargo run --bin arena-of-ideas -- --forge-zoom`) when tuning depth or lighting.
   - Run tests with the shared Cargo cache (`CARGO_TARGET_DIR="$HOME/Work/cache/arena-target" cargo test` — ~30s instead of ~5m), **update [art/SOURCES.md](SOURCES.md)** with the winning card's exact artist + work (and any newly banked plates), record public-domain / CC0 source credits in the PR description, merge, and refresh `https://arena.makscee.ru/codex/` via `./scripts/codex-deploy.sh` from clean `main` when publishing live previews.

**Done when:** The card renders crisply alongside its color set with clean 2.5D tilt depth, tests pass, and the PR is ready/merged.

---

## Tuning Log (Living Adjustments)

Edit this section directly as Maks refines the method across sets:
- **2026-12-06 (v1, Knight + Paladin trial):** `Knight B` (Dürer *St George* + Burgkmair siege + ~35–40% glaze) proved keeping fidelity to the original engraving beats heavy AI re-renders; `Paladin` proved zero duplicate/mismatched props and disabling wide `echo_cascade` on fine engravings.
- **2026-12-06 (v1.1, tactile zine parity):** Extracted [scripts/collage_lib.py](../scripts/collage_lib.py) + `art/refs/zine_*.png` so new threads replicate torn-paper/photocopy zine craft without falling back to sterile vectors.
- **2026-12-06 (v1.2, lookup fix):** Dropped blind Wikimedia fantasy-keyword scraping (Lucifer/winged demons/cartoons) and forced per-card backdrop stitching.
- **2026-12-06 (v2, Click-on-Feel Funnel — Vampire trial):** Eliminated the raw-painting Stage 1 gallery and opened directly with 6 rendered Portrait Forge cards. Made Stage 2 optional and banned Frankenstein-combining two winners. Removed custom JS zoom modals from `html_render` grids because T3 Code natively zooms images on click.
- **2026-12-06 (v2.1, 3-color parallel tabbed run — Berserker · Treant · Hexer):** Validated 3-card parallel Stage 1; added `art/refs/bank/` for saving reusable plates; fixed T3 iframe 1px scroll hijack (`html, body { overflow: hidden; }` + generous `height`).
- **2026-12-06 (v3.0, 100% Authentic Dark-Fantasy Print Method — Archer · Druid · Lich audit):** Adding the `Original Source` toggle revealed that `bin/pics` "print-seeded hybrids" still looked straight AI-generated (including earlier `Berserker`) — **retired AI hybrids from Stage 1 completely** (now 100% 0%-AI real prints). Banned Japanese ukiyo-e (Hokusai/Kuniyoshi) as too specific for the dark-fantasy vibe; locked strictly to European medieval/gothic/Nordic/Symbolist prints. Required preserving rich engraving background detail instead of crushing backgrounds to flat black. Removed `Tabletop` view and fake tap-to-mark favorite buttons from `html_render` grids; standardized `Card` · `Raw B&W` · `Original Source`. Locked all Dual-Color Fusions to a clean `0°` vertical split across frame chrome and Portrait Forge.
- **2026-12-06 (v3.1, 6-card Opus vs Sol audit — Treant #5 & Hexer #2 locked):** Banned overused "circles with rays" / sunburst halos behind characters; required ONE solo hero subject on single-unit cards (no 2-person fencing diagrams); lowered Forge `bloom`/`split`/`scatter` on sharp woodcuts so fine linework doesn't blur; documented the **Faithful Single-Seed ChatGPT Edit** protocol (1 pre-cropped historical print + direct-edit linework-lock prompt) to test keeping authentic print DNA when editing weapons/backdrops.
- **2026-12-06 (v3.2, Crimson trio locked — Archer #A2 · Dual Wielder #D2 · Berserker #6C):** Validated the **Faithful Single-Seed ChatGPT Edit** method (Doré *Inferno XII* → `Archer`, Callot *Les Caprices* → `Dual Wielder` both read as authentic antique prints, zero AI vibe) alongside 0%-AI `Berserker` (Ugo da Carpi woodcut in crisp Stipple, `bloom 0.08`, `split 0.04`, `scatter` off). Enforced aspect-ratio preservation (`thumbnail()` on matte) for `Original Source` previews so portrait sources never squish, and clean un-clipped headroom on pre-cropped seeds.
- **2026-12-07 (v3.3, Bannerman #6 · Beastmaster #2 · Dragon Egg #5 locked):** Tightened the **Faithful Single-Seed ChatGPT Edit** boundary after Maks flagged `Beastmaster #4/#6` for swapping out the original print's main person/animal: **the historical source itself must genuinely fit the card's archetype**; never use Single-Seed Edits to replace the main character or beast with an unrelated subject — restrict edits strictly to minimal prop/backdrop additions (like swapping a sword for a war-banner on Doré's *Antioch* knight or placing an egg inside Merian's coiled dragon) and seamless margin extensions.
- **2026-12-07 (v3.4, Cultist #2 · Reaper #3 · Knight [ex-Paladin #1] locked; retire magazine cutouts & switch delegates to Codex):** Maks rejected Crude Zine white-rimmed cutouts on flat black backgrounds (`Reaper #5/#6`, `Paladin #4–#6`) as looking crudely cut out of a magazine — **retired the Crude Zine cut-paper-on-black lane completely**; Stage 1 is now 100% full-frame atmospheric European prints (`Dark Print` 0%-AI + 1–2 Faithful Single-Seed ChatGPT Edits via `bin/pics`). Banned running Opus on `antigravity` (tiny third-party quota) and switched Stage 1 parallel delegates to **Codex (`gpt-6.2-sol`)** for faster turnarounds and higher limits, utilizing ChatGPT (`bin/pics`) more actively for targeted antique-medium edits. Banked `kittelsen_pesta_stairs.png`, `rethel_death_bell.png`, and `dore_pale_horse.png`.
- **2026-12-07 (v3.5, operational parity for fresh threads):** Removed leftover "6 distinct 0%-AI" header contradictions; documented the exact `PICS_URL=http://m1.twin-pogona.ts.net:8798 ~/Work/void-board/bin/pics` sequential invocation, `1032×664` edge-padded seed prep, and `"MINIMAL / DIRECT [ERA & MEDIUM] RESTORATION EDIT"` prompt template; added Wikimedia `filetype:bitmap` / polite-UA / no-MET-API (`410`) sourcing rules, exact `portrait_sheet` column indices (`Col 1 = Dither`, `Col 2 = Stipple`, `--filter auras` for auras), `CARGO_TARGET_DIR=~/Work/cache/arena-target`, and `./scripts/codex-deploy.sh` live codex refresh.
- **2026-12-07 (v3.6, mandatory source deduplication registry):** Created [art/SOURCES.md](SOURCES.md) listing every shipped card's historical source print + all banked plates, and wired it as a mandatory check in `AGENTS.md` and Stage 1 §1 / Stage 3 after a fresh thread collided on Dürer's *Saint Eustace* (already `Beastmaster`) for `Paladin` and PR #899 duplicated Rembrandt's *Faust* (already `Hexer`) onto `Cultist`.
- **2026-12-07 (v3.7, crisp linework + figure-in-a-world + 35–55% dark shadow floor):** Style-cohesion audit flagged `Paladin` (daylight 1502 copperplate with only 4.7% dark pixels) and the two Odilon Redon charcoal close-ups (`Enchanter`, `Lich`) as breaking the deck's engraved dark-fantasy folio look. Locked three guardrails for all future cards: (1) crisp European linework prints only — **banned Odilon Redon / soft smudgy charcoal lithographs** and retired the 3 unused Redons from `art/refs/bank/`; (2) **figure-in-a-world framing** (full or 3/4 figure in shadowed environment; no floating frontal busts or macro faces); (3) **35–55% dark chiaroscuro shadow floor** (no bright daylight paper washes — depth-guided darkroom dusk pass fixed `Paladin`, and Howard Pyle's *The Enchanter Merlin* replaced Redon on `Enchanter`).
