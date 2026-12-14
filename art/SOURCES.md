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

## Phosphor Open · [games#73](https://github.com/makscee/games/issues/73)

These 48 claims include two continuations from the pool above, **Sun Mirror** and **Alchemist**. Every other work is new to Arena. None of the five bank works or the reference-study images is used. **Rights for all rows are public domain.** The book numbers link to the US public-domain records at Project Gutenberg. Where no artist is named the credit is to the book, not an attribution of the engraving. Alchemist retains the Wellcome scan and its existing rights record.

The reduced whole prints are in [refs/chains](refs/chains). No generative edits. The last column gives the crop center x/y and width as percentages of the stored reference, then the Phosphor exponent (negative means reverse the ink first). The crop is constrained to the source edges. Run `node src/chains/render/prints.mjs` with FFmpeg on PATH to regenerate the 388×248 engravings, family frames and table. The #70 revision uses the same sources and crop instructions. The exponent is blended with the print’s midtone correction, with named adjustments for bright paper. The trim comes from the earlier Blackletter ornament atlas. The dark fields of scientific line diagrams are intentional.

Jersey 10 Regular ([Soft Type](https://github.com/google/fonts/tree/main/ofl/jersey10)) and Barlow Semi Condensed Medium ([Barlow](https://github.com/google/fonts/tree/main/ofl/barlowsemicondensed)) are unmodified. Their SIL Open Font Licenses are beside the fonts in [assets/chains](../assets/chains). Titles retain the existing UnifrakturCook Bold.

| Chain ID | Print | Book / rights | Crop and exponent |
|---|---|---|---|
| `Spark` | [Positive electric spark, p. 96 (period photograph)](https://www.gutenberg.org/cache/epub/42245/images/illo_096.jpg) | [Camille Flammarion, Thunder and Lightning](https://www.gutenberg.org/ebooks/42245) | 52 52 82 .83 |
| `Dynamo` | [Wallace machine, fig. 275](https://www.gutenberg.org/cache/epub/52709/images/i_275.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 45 51 84 -1.6 |
| `Discharge` | [St. Elmo’s fire, fig. 291](https://www.gutenberg.org/cache/epub/52709/images/i_291.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 48 52 82 1.26 |
| `Guardian` | [Italian warriors, fig. 50](https://www.gutenberg.org/cache/epub/73559/images/i_p058.jpg) | [Paul Lacroix, Military and Religious Life in the Middle Ages](https://www.gutenberg.org/ebooks/73559) | 45 45 45 1.94 |
| `Blacksmith` | [Forge](https://www.gutenberg.org/cache/epub/69841/images/illus074.jpg) | [The Boy’s Book of Trades](https://www.gutenberg.org/ebooks/69841) | 45 58 66 2.9 |
| `Wildfire` | [Birth of a volcano](https://www.gutenberg.org/cache/epub/52709/images/i_623.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 52 43 90 1.9 |
| `Well` | [Jesus and the woman of Samaria at the well](https://www.gutenberg.org/cache/epub/8710/images/078.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 51 74 77 1.24 |
| `Bolt` | [Three fireballs over Paris](https://www.gutenberg.org/cache/epub/42245/images/illo_072.jpg) | [Camille Flammarion, Thunder and Lightning](https://www.gutenberg.org/ebooks/42245) | 48 45 94 1.3 |
| `Seed` | [Germinating acorn](https://www.gutenberg.org/cache/epub/33757/images/fig036_039.jpg) | [Asa Gray, The Elements of Botany](https://www.gutenberg.org/ebooks/33757) | 75 24 48 -.82 |
| `Orchard` | [The Sun-hero guards the apples of the sun](https://www.gutenberg.org/cache/epub/28314/images/0267.png) | [H. J. Ford, The Yellow Fairy Book](https://www.gutenberg.org/ebooks/28314) | 62 34 68 2.25 |
| `Monument` | [Tower of Babel](https://www.gutenberg.org/cache/epub/8710/images/006.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 47 41 96 1.5 |
| `Sculptor` | [Masons at work](https://www.gutenberg.org/cache/epub/69841/images/illus008.jpg) | [The Boy’s Book of Trades](https://www.gutenberg.org/ebooks/69841) | 29 60 58 3.2 |
| `Ember` | [Sulphur furnace](https://www.gutenberg.org/cache/epub/52709/images/i_379.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 44 57 74 2.1 |
| `Vine` | [Virginia creeper](https://www.gutenberg.org/cache/epub/33757/images/fig093_094.jpg) | [Asa Gray, The Elements of Botany](https://www.gutenberg.org/ebooks/33757) | 36 55 60 -.7 |
| `Curse` | [Noah cursing Ham](https://www.gutenberg.org/cache/epub/8710/images/005.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 66 44 57 1.7 |
| `Banner` | [Herald carrying the banners, fig. 131](https://www.gutenberg.org/cache/epub/73559/images/i_p164.jpg) | [Paul Lacroix, Military and Religious Life in the Middle Ages](https://www.gutenberg.org/ebooks/73559) | 49 30 88 -.95 |
| `Oak` | [The British oak](https://www.gutenberg.org/cache/epub/41175/images/pg_158.png) | [Robert Tyas, Woodland Gleanings](https://www.gutenberg.org/ebooks/41175) | 50 55 96 1.73 |
| `Teacher` | [Preacher before a congregation, plate 13](https://www.gutenberg.org/cache/epub/58808/images/plate13.jpg) | [David Deuchar after Hans Holbein, The Dances of Death](https://www.gutenberg.org/ebooks/58808) | 64 29 63 1.64 |
| `Barrier` | [Fortified gate of Aigues-Mortes, fig. 19](https://www.gutenberg.org/cache/epub/73559/images/i_p017.jpg) | [Paul Lacroix, Military and Religious Life in the Middle Ages](https://www.gutenberg.org/ebooks/73559) | 50 45 96 2.1 |
| `Nova` | [Spiral nebula](https://www.gutenberg.org/cache/epub/25267/images/fig24.jpg) | [Camille Flammarion, Astronomy for Amateurs](https://www.gutenberg.org/ebooks/25267) | 52 48 91 1.25 |
| `Scout` | [Isaiah overlooking the hills](https://www.gutenberg.org/cache/epub/8710/images/044.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 50 38 78 1.36 |
| `Flint` | [Meteorite](https://www.gutenberg.org/cache/epub/25267/images/fig59.jpg) | [Camille Flammarion, Astronomy for Amateurs](https://www.gutenberg.org/ebooks/25267) | 48 51 84 .96 |
| `Overdrive` | [Elijah’s ascent in a chariot of fire](https://www.gutenberg.org/cache/epub/8710/images/041.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 66 24 68 1.38 |
| `Reckless` | [The Swiss soldier, plate 28](https://www.gutenberg.org/cache/epub/58808/images/plate28.jpg) | [David Deuchar after Hans Holbein, The Dances of Death](https://www.gutenberg.org/ebooks/58808) | 52 39 80 1.6 |
| `SunMirror` | [Burning mirror](https://www.gutenberg.org/cache/epub/65114/images/i124.jpg) | [Fulgence Marion, The Wonders of Optics](https://www.gutenberg.org/ebooks/65114) | 42 51 78 2.2 |
| `Fork` | [Forked fissure in the earth](https://www.gutenberg.org/cache/epub/52709/images/i_624.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 48 63 72 2.15 |
| `Bridge` | [Bridge of Lamentano, fig. 29](https://www.gutenberg.org/cache/epub/73559/images/i_p033.jpg) | [Paul Lacroix, Military and Religious Life in the Middle Ages](https://www.gutenberg.org/ebooks/73559) | 52 48 69 2.2 |
| `Squire` | [Arming a knight, fig. 119](https://www.gutenberg.org/cache/epub/73559/images/i_p143.jpg) | [Paul Lacroix, Military and Religious Life in the Middle Ages](https://www.gutenberg.org/ebooks/73559) | 76 35 48 -.92 |
| `Thief` | [Prince Saphir steals the horse and harness](https://www.gutenberg.org/cache/epub/28314/images/0088.png) | [H. J. Ford, The Yellow Fairy Book](https://www.gutenberg.org/ebooks/28314) | 54 40 79 1.85 |
| `Breaker` | [Samson slaying the lion](https://www.gutenberg.org/cache/epub/8710/images/025.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 55 57 63 1.53 |
| `Equalizer` | [Scales and weights](https://www.gutenberg.org/cache/epub/69841/images/illus209.jpg) | [The Boy’s Book of Trades](https://www.gutenberg.org/ebooks/69841) | 47 48 64 -1.24 |
| `Investor` | [The merchant, plate 32](https://www.gutenberg.org/cache/epub/58808/images/plate32.jpg) | [David Deuchar after Hans Holbein, The Dances of Death](https://www.gutenberg.org/ebooks/58808) | 47 43 83 1.7 |
| `Parasite` | [Gerardia feeding on blueberry roots](https://www.gutenberg.org/cache/epub/33757/images/fig089.jpg) | [Asa Gray, The Elements of Botany](https://www.gutenberg.org/ebooks/33757) | 44 47 54 -.96 |
| `Weaver` | [Spinning by hand](https://www.gutenberg.org/cache/epub/69841/images/illus166.jpg) | [The Boy’s Book of Trades](https://www.gutenberg.org/ebooks/69841) | 47 50 79 2.8 |
| `Capacitor` | [Leyden jar, fig. 215](https://www.gutenberg.org/cache/epub/52709/images/i_209.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 50 35 93 -1.6 |
| `Finale` | [Figures ascending above the clouds](https://www.gutenberg.org/cache/epub/8800/images/14-77.jpg) | [Gustave Doré, The Divine Comedy](https://www.gutenberg.org/ebooks/8800) | 48 40 83 1.12 |
| `Hollow` | [The Salcey oak](https://www.gutenberg.org/cache/epub/41074/images/img25.jpg) | [W. A. Folkard after Gilbert, Ruins and Old Trees](https://www.gutenberg.org/ebooks/41074) | 53 44 66 3.2 |
| `Shunt` | [Recomposition of light by a concave mirror](https://www.gutenberg.org/cache/epub/65114/images/i087.jpg) | [Fulgence Marion, The Wonders of Optics](https://www.gutenberg.org/ebooks/65114) | 50 50 65 1.32 |
| `Alchemist` | [An alchemist and his assistants](https://commons.wikimedia.org/wiki/File:An_alchemist_with_his_assistants_in_his_laboratory._Engravin_Wellcome_V0025541.jpg) | Jacques-Philippe Le Bas after David Teniers, Wellcome V0025541 | 56 51 66 1.44 |
| `Overheat` | [Eruption of Vesuvius](https://www.gutenberg.org/cache/epub/52709/images/i_622.jpg) | [Gaston Tissandier, Popular Scientific Recreations](https://www.gutenberg.org/ebooks/52709) | 49 46 97 1.75 |
| `Pact` | [The cardinal, plate 6](https://www.gutenberg.org/cache/epub/58808/images/plate6.jpg) | [David Deuchar after Hans Holbein, The Dances of Death](https://www.gutenberg.org/ebooks/58808) | 49 41 82 1.9 |
| `Echo` | [Wizard dance](https://www.gutenberg.org/cache/epub/65114/images/i198.jpg) | [Fulgence Marion, The Wonders of Optics](https://www.gutenberg.org/ebooks/65114) | 57 44 79 1.39 |
| `Roots` | [The comb grows into a forest](https://www.gutenberg.org/cache/epub/28314/images/0273.png) | [H. J. Ford, The Yellow Fairy Book](https://www.gutenberg.org/ebooks/28314) | 30 45 53 1.49 |
| `Storm` | [Shipwreck](https://www.gutenberg.org/cache/epub/8710/images/099.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 56 48 94 1.53 |
| `Tribute` | [Jesus and the tribute money](https://www.gutenberg.org/cache/epub/8710/images/070.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 51 42 68 1.6 |
| `Abundance` | [Ruth and Boaz in the harvest field](https://www.gutenberg.org/cache/epub/8710/images/029.jpg) | [Gustave Doré, The Doré Bible Gallery](https://www.gutenberg.org/ebooks/8710) | 54 62 91 1.58 |
| `Eclipse` | [Total solar eclipse](https://www.gutenberg.org/cache/epub/25267/images/fig78.jpg) | [Camille Flammarion, Astronomy for Amateurs](https://www.gutenberg.org/ebooks/25267) | 46 20 57 1.65 |
| `Axis` | [The celestial rose](https://www.gutenberg.org/cache/epub/8800/images/31-1.jpg) | [Gustave Doré, The Divine Comedy](https://www.gutenberg.org/ebooks/8800) | 48 49 96 1.73 |
