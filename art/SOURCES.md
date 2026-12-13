# Portrait Source Registry (Deduplication Ledger)

**MANDATORY:** Every thread sourcing prints for a card MUST read this file **before** downloading or selecting any historical print. **Never reuse a print already claimed by a shipped card** — every card across rosters must come from a distinct historical artwork. Whenever a new portrait (or banked plate) merges in Stage 3, update this table in the same PR.

---

## Claimed portraits

| Card | Color / Kind | Method | Historical Source (DO NOT REUSE) | PR |
|---|---|---|---|---|
| `knight` | Gold · Base | 0%-AI | **Gustave Doré** — *Idylls of the King* Plate 3 (*King Arthur before Camelot*, 1867, `Idylls_of_the_King_3.jpg`) | #899 |
| `squire` | Gold · Base | Legacy Forge | Early Forge plate (pre-authentic-print pipeline) | #884 |
| `captain` | Gold · Base | Legacy Forge | Early Forge plate (pre-authentic-print pipeline) | #884 |
| `paladin` | Gold · Base | Darkroom Dusk + Single-Seed | **Albrecht Dürer** — *Saint George Standing* (engraving, c. 1502–1503, MET DP815528; depth-relit chiaroscuro dusk pass) | #902 / v3.7 |
| `shield` | Gold · Lane Aura | Legacy Forge | Early Forge plate | #884 |
| `armor` | Gold · Team Aura | Legacy Forge | Early Forge plate | #884 |
| `archer` | Crimson · Base | Single-Seed | **Gustave Doré** — *Inferno Canto XII* (wood-engraving, 1861) | #896 |
| `dual_wielder` | Crimson · Base | Single-Seed | **Jacques Callot** — *Les Caprices* solo fencer (etching, c. 1617) | #896 |
| `bannerman` | Crimson · Base | Single-Seed | **Gustave Doré** — *The Fight of Antioch* (*History of the Crusades*, 1877) | #897 |
| `berserker` | Crimson · Base | 0%-AI | **Ugo da Carpi** — *David and Goliath* (chiaroscuro woodcut, MET DP865257) | #896 |
| `hexer` | Cobalt · Base | 0%-AI | **Rembrandt van Rijn** — *Faust in His Study* (*A Scholar in His Study*, c. 1652, MET DP814791) | #895 |
| `mimic` | Cobalt · Base | Legacy Forge | Early Forge plate | #886 |
| `apprentice` | Cobalt · Base | Legacy Forge | Early Forge plate | #886 |
| `enchanter` | Cobalt · Base | Single-Seed | **Howard Pyle** — *The Enchanter Merlin* (*The Story of King Arthur and His Knights*, pen-and-ink woodcut illustration, 1903) | v3.7 |
| `hex` | Cobalt · Lane Aura | Legacy Forge | Early Forge plate | #886 |
| `druid` | Emerald · Base | 0%-AI | **Gustave Doré** — *Merlin and Vivien* (*Idylls of the King*, 1868/1899) | #894 |
| `treant` | Emerald · Base | 0%-AI | **Gustave Doré** — *Inferno Canto XIII* (Wood of the Suicides / thorn trees, 1861) | #895 |
| `beastmaster` | Emerald · Base | 0%-AI | **Albrecht Dürer** — *Saint Eustace* (engraving, c. 1501, MET DP815412) | #897 |
| `dragon_egg` | Emerald · Base | Single-Seed | **Matthäus Merian** — *Atalanta Fugiens Emblem XIV* (coiled winged dragon, 1618) | #897 |
| `wolf` | Emerald · Token | 0%-AI | **Johann Elias Ridinger** — *Der Wolf* (copper engraving, 18th c.) | #898 |
| `thorns` | Emerald · Lane Aura | Single-Seed | **Karl Blossfeldt** — *Acanthus mollis* (photogravure, *Urformen der Kunst*, 1928) | #898 |
| `cultist` | Violet · Base | Single-Seed | **Rembrandt van Rijn** — *Saint Jerome in a Dark Chamber* (etching, 1642, MET DP814595) | #902 |
| `reaper` | Violet · Base | 0%-AI | **Alfred Rethel** — *Der Tod als Erwürger* (*Death as Strangler*, wood-engraving, 1851, Cleveland 1939.620) | #899 |
| `pale_rider` | Violet · 50 | Print crop, shadows lifted | **Gustave Doré** — [*Death on the Pale Horse*](https://commons.wikimedia.org/wiki/File:Gustave_Dore_-_Death_on_the_Pale_Horse_resized.png) (public domain, 1865 per Commons, 1866 in the bank). From `dore_pale_horse.png`, no generative edits. | [games#64](https://github.com/makscee/games/issues/64) |
| `necromancer` | Violet · Base | Legacy Forge | Early Forge plate | #885 |
| `vampire` | Violet · Base | Legacy Forge *(locked — Maks loves it)* | Early Forge plate (keep untouched) | #891 |
| `skeleton` | Violet · Token | Legacy Forge | Early Forge plate | #885 |
| `vengeance` | Violet · Team Aura | Legacy Forge | Early Forge plate | #885 |
| `lich` | Violet+Cobalt · Fusion | 0%-AI | **Odilon Redon** — *La Mort: Mon ironie dépasse toutes les autres!* (*Tentation de Saint Antoine*, lithograph, 1889) | #894 |

---

## Banked Unused Plates (`art/refs/bank/` — Available to Claim)

Once a banked plate is shipped onto a card, move its entry up to **Claimed portraits** and remove it from `art/refs/bank/` (or mark it claimed).

| Bank File | Historical Source | Suggested Fit |
|---|---|---|
| `beardsley_disc_caster.png` | **Aubrey Beardsley** — *The Peacock Skirt* / monochrome ink plate | Cobalt / Violet / Fusion |
| `clarke_ligeia_halo.png` | **Harry Clarke** — *Ligeia* (Poe *Tales of Mystery and Imagination*, 1919) | Violet / Soulwarden / Fusion |
| `clarke_masked_conjurer.png` | **Harry Clarke** — masked figure ink plate (*Faust* / Poe) | Cobalt / Runeguard / Battle Mage |
| `kittelsen_moss_colossus.png` | **Theodor Kittelsen** — *Skogtroll* (1906) | Grovekeeper / Emerald Fusion |
| `kittelsen_pesta_stairs.png` | **Theodor Kittelsen** — *Pesta on the Stairs* (1894–1896) | Plague Drake / Cultist / Violet |
| `rethel_death_bell.png` | **Alfred Rethel** — *Der Tod als Freund* (1851, Cleveland CC0) | Lich / Doombringer / Soulwarden |
| `woodcut_wild_sage.png` | **16th-c. Woodcut** — *Wild Man* (MET DP849298) *(note: has old sunburst halo — strip halo if reused)* | Grovekeeper / Thornblade |
