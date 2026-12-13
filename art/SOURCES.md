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
| `mimic` (retired, reserved) | Cobalt · Base | Legacy Forge | Early Forge plate | #886 |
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
| `necromancer` (retired, reserved) | Violet · Base | Legacy Forge | Early Forge plate | #885 |
| `vampire` | Violet · Base | Legacy Forge *(locked — Maks loves it)* | Early Forge plate (keep untouched) | #891 |
| `skeleton` | Violet · Token | Legacy Forge | Early Forge plate | #885 |
| `vengeance` | Violet · Team Aura | Legacy Forge | Early Forge plate | #885 |
| `lich` (retired, reserved) | Violet+Cobalt · Fusion | 0%-AI | **Odilon Redon** — *La Mort: Mon ironie dépasse toutes les autres!* (*Tentation de Saint Antoine*, lithograph, 1889) | #894 |

## Approved pool • [games#64](https://github.com/makscee/games/issues/64)

All 50 rows of [portraits.json](portraits.json) are claims. Check both this section and the earlier table before sourcing. The manifest has the exact source links, rights, crop notes and exceptions. Two retained prints and Pale Rider also appear above. The earlier Lich, Mimic and Necromancer entries stay reserved. Skeleton remains a separate legacy token with no recorded source.

Bellkeeper, Blight and Pale Rider claim the bank files `rethel_death_bell.png`, `kittelsen_pesta_stairs.png` and `dore_pale_horse.png`, now in `refs/`. The first two use full scans of those works for new framing.

| # | ID | Print |
|---|---|---|
| 01 | `divine_judgment` | Gustave Doré • The Doré Bible Gallery / Destruction of Sennacherib’s Host |
| 02 | `bellkeeper` | Alfred Rethel • Death as a Friend |
| 03 | `tax_shrine` | Gustave Doré • The Doré Bible Gallery / The Widow’s Mite |
| 04 | `purifier` | Gustave Doré • The Doré Bible Gallery / Paul at Ephesus |
| 05 | `the_citadel` | Gustave Doré • Viviane / The battlements, plate III |
| 06 | `royal_patron` | Gustave Doré • The Doré Bible Gallery / Solomon |
| 07 | `blood_pact` | Eugène Delacroix • Faust / Faust and Mephistopheles, plate 6 |
| 08 | `duelist` | H. J. Ford • The Red Romance Book / Rodrigo brings home the head of Gomez |
| 09 | `executioner` | Hendrik Goudt • The Beheading of Saint John the Baptist |
| 10 | `berserker` | Ugo da Carpi • David and Goliath |
| 11 | `blood_moon` | Camille Flammarion, illustrator uncredited • Astronomy for Amateurs / The Full Moon Slowly Rises |
| 12 | `martyr` | Gustave Doré • The Doré Bible Gallery / The Martyrdom of St Stephen |
| 13 | `blood_altar` | Giovanni David • Sacrifice |
| 14 | `necromancer` | Gustave Doré • The Doré Bible Gallery / The Vision of Ezekiel |
| 15 | `bonecaller` | David Deuchar after Hans Holbein • The Dances of Death / The Old Man |
| 16 | `soul_furnace` | Gustave Doré • The Doré Bible Gallery / The Fiery Furnace |
| 17 | `lich` | David Deuchar after Hans Holbein • The Dances of Death / The Old Woman |
| 18 | `venom_vial` | David Deuchar after Hans Holbein • The Dances of Death / The Physician |
| 19 | `mandrake` | Eleanour Sinclair Rohde, facsimile • The Old English Herbals / Mandrake from a Saxon Herbal, Sloane 1975, f. 49a |
| 20 | `alchemist` | Jacques-Philippe Le Bas after David Teniers • An alchemist and his assistants |
| 21 | `druid` | Gustave Doré • Viviane / Merlin and Vivien, plate VII |
| 22 | `ancient_oak` | Gustave Doré • The Divine Comedy / The dark wood, Inferno I |
| 23 | `world_tree` | Friedrich Wilhelm Heine • The Ash Yggdrasil |
| 24 | `stargazer` | F. Marion, illustrator uncredited • The Wonders of Optics / The Astronomical Telescope |
| 25 | `illusionist` | F. Marion, illustrator uncredited • The Wonders of Optics / Magic Lantern |
| 26 | `trickster` | Hans Sebald Beham • The Lady of Death Masquerading as a Fool |
| 27 | `archmage` | Giovanni Battista Tiepolo • Scherzi di Fantasia / Magician Pointing Out a Burning Head to Two Youths |
| 28 | `arcane_bolts` | Camille Flammarion, illustrator uncredited • Astronomy for Amateurs / Explosion of a Fire-Ball above Madrid |
| 29 | `archivist` | Rembrandt van Rijn • Etchings / Jan Six |
| 30 | `witch` | Eugène Delacroix • Macbeth Consulting the Witches |
| 31 | `reckoning` | Gustave Doré • The Doré Bible Gallery / The Death of Samson |
| 32 | `banshee` | H. J. Ford • The Yellow Fairy Book / The Nixy of the Mill-Pond |
| 33 | `blight` | Theodor Kittelsen • Pesta on the Stairs |
| 34 | `guardian_angel` | Gustave Doré • The Doré Bible Gallery / The Angel at the Sepulchre |
| 35 | `ragnarok` | Friedrich Wilhelm Heine after Engelhard • Surtr and the flaming sword |
| 36 | `time_spiral` | Tobias Stimmer • Strasbourg Clock |
| 37 | `eternal_spring` | Gustave Doré • The Divine Comedy / The stream in the earthly paradise, Purgatorio XXVIII |
| 38 | `gatekeeper` | Gustave Doré • The Divine Comedy / The angel at the gate, Purgatorio IX |
| 39 | `battering_ram` | Jacob Abbott, illustrator uncredited • Richard I / The Battering-Ram |
| 40 | `death_choir` | Hans Holbein the Younger, cut by Hans Lützelburger • Skeletons Making Music |
| 41 | `grave_pact` | Gustave Doré • The Divine Comedy / The burning tomb, Inferno X |
| 42 | `jester` | William Merritt Chase • The Jester |
| 43 | `riposte` | Eugène Delacroix • Faust / Duel of Faust and Valentine, plate 12 |
| 44 | `rustcap` | W. Hamilton Gibson • Our Edible Toadstools and Mushrooms / Mushroom cluster, p. 337 |
| 45 | `sanctuary` | Paul Lacroix, illustrator uncredited • Military and Religious Life in the Middle Ages / Abbey church at Vézelay |
| 46 | `hellfire` | Gustave Doré • The Doré Bible Gallery / Elijah destroying the messengers |
| 47 | `briar_queen` | H. J. Ford • The Red Romance Book / Ogier the Dane meets Morgane le Fay |
| 48 | `mimic` | F. Marion, illustrator uncredited • The Wonders of Optics / The mirror |
| 49 | `sun_mirror` | F. Marion, illustrator uncredited • The Wonders of Optics / Burning Mirror |
| 50 | `pale_rider` | Gustave Doré • Death on the Pale Horse |

---

## Banked Unused Plates (`art/refs/bank/` — Available to Claim)

Once a banked plate is shipped onto a card, move its entry up to **Claimed portraits** and remove it from `art/refs/bank/` (or mark it claimed).

| Bank File | Historical Source | Suggested Fit |
|---|---|---|
| `beardsley_disc_caster.png` | **Aubrey Beardsley** — *The Peacock Skirt* / monochrome ink plate | Cobalt / Violet / Fusion |
| `clarke_ligeia_halo.png` | **Harry Clarke** — *Ligeia* (Poe *Tales of Mystery and Imagination*, 1919) | Violet / Soulwarden / Fusion |
| `clarke_masked_conjurer.png` | **Harry Clarke** — masked figure ink plate (*Faust* / Poe) | Cobalt / Runeguard / Battle Mage |
| `kittelsen_moss_colossus.png` | **Theodor Kittelsen** — *Skogtroll* (1906) | Grovekeeper / Emerald Fusion |
| `woodcut_wild_sage.png` | **16th-c. Woodcut** — *Wild Man* (MET DP849298) *(note: has old sunburst halo — strip halo if reused)* | Grovekeeper / Thornblade |
