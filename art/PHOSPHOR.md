# Phosphor Open

Accepted as the 4×3 visual baseline on 14 December 2026. Use this for future mechanics sketches. The [game rules](../alchemy/GAME.md) govern play. The replay is a visual study with sample values, incomplete effect handling and illustrative tiers.

## Playable revision · games#70

Maks rejected the bright playback and the loss of the earlier card treatment and animation. For the playable 4×3 game, retain the information order here and use the Blackletter tabletop finish. This section supersedes the original study’s glow, dither, square corners, header flash and dashed grid.

- Keep dark paper, thin colored engraved frames, the original family ornaments and the same 48 licensed prints. The [bake script](../src/chains/render/prints.mjs) renders each at 388×248 from its source crop with continuous ink tones and edge shading. Keep the sky and shadows away from the rules.
- Use brass for focus, a darker warm header for activation and four quiet corners per slot. Show current hit, Mana, Charge and Shield in stable positions. Keep the first-card comparison independent of the rival.
- Animate the deal, pickup, landing, move, infusion, chain handoff, paired activation and score. Run these on the presentation clock. Seeking, review and skip must land on the same board, ignoring unfinished decoration.
- Compare the actual window recording with engine captures. Retain the original study below for provenance.

## What a player can read

A player should be able to trace a route, read the payoff and spot what to protect on either board without opening cards. The portrait helps people recognize a card they have seen before. The written rule teaches it on first sight.

```text
┌──────────────────────┐
│ 6    Blood Pact    ↓ │   Value • name • outgoing arrow
├──────────────────────┤
│                      │
│  full-width portrait │
│                      │
├───────── I ──────────┤   optional tier overlaps the seam
│ Deal 12 damage.      │
│ Permanently lose     │
│ 1 Value.             │
└──────────────────────┘
```

- **Header.** One uninterrupted dark field. Left and right each take 18% of the inner width. Center the name in [UnifrakturCook Bold](../assets/fonts/UnifrakturCook-Bold.ttf). Use Jersey 10 for the Value and a solid stepped ivory arrow in a fixed position inside the upper right. Only the arrow rotates. Keep the Value off the art.
- **Portrait.** Let the image reach both sides. A thin faction-colored keyline and tiny lit square corners define the silhouette. No faction strip, label, decorative waveform or isolated Value badge. If tiers exist, center a small dark outlined Roman numeral tab across the portrait/rules seam. Removing it recovers the top padding.
- **Rule.** Light neutral sans serif on near-black. Keep timing, targets, limits and persistent changes visible. Emphasize the important amount or target in faction color. Show resolved numbers. Keep bloom, dithering and scanlines away from body text.
- **Stress cases.** Check two-digit Values, long titles, two-effect Infusions, several copies and similar faction colors. The prototypes have no general solution yet for long translations, color-only faction recognition or two long rules. Test these before locking content limits. The earlier split portrait for Infuse is exploratory.

## Portrait recipe

The desired effect is a dark, faintly luminous screen displaying occult prints. Artists can supply photographs, drawings, graphic shapes or shader output. The shared finishing pass makes the set coherent without requiring one illustrator or generated art. The legacy print catalog can supply inputs. Preserve its [source claims](SOURCES.md).

| Faction | Shadow ink | Main ink and frame | Highlight |
| --- | --- | --- | --- |
| Solar | #AF582C | #FFCF76 | #FFF5CC |
| Crimson | #A31D48 | #FF7769 | #FFDEAC |
| Emerald | #137169 | #73EDB0 | #D8FFBC |
| Cobalt | #3643A5 | #78BCFF | #D4F4FF |
| Violet | #7238AD | #E5A1FF | #FFDBF5 |

These are reproducible study defaults. Tune the crop first. A single eye or hand survived reduction better than an evenly lit crowd.

1. Cover-crop around the subject. Downsample to 148 pixels wide and round height to match the art window. Use a dark background for transparency. Compute luminance as 0.25 R + 0.65 G + 0.10 B.
2. Let L and H be luminance percentiles 9 and 98.2. Let B be the mean of four axial samples two pixels away. For each luminance Y, compute `t = max(0, (Y - L + 0.48 * (Y - B)) / max(1, H - L))`.
3. Tile a 4×4 Bayer matrix with rows `0 8 2 10 / 12 4 14 6 / 3 11 1 9 / 15 7 13 5`. Choose `min(3, floor(3 * t^1.42 + (cell + 0.5) / 16))` from near-black #090911, shadow, main and highlight. Dense engravings may need a tighter crop and higher exponent.
4. Scale with nearest-neighbor sampling. Screen-blend a 4 px blurred copy at 28% opacity in battle, 35% in the card study. Darken one row in three with #06060B at 13%. Keep arrows and rules on a separate crisp layer.

## Battle at 1920 × 1080

| Region | Reference geometry and behavior |
| --- | --- |
| Boards | Player left, Champion right. Origins (34, 104) and (1052, 104). Each grid is 834 × 874 with four columns and three rows. Empty slots have quiet dashed outlines. |
| Cards | 198 × 278 with 14 px horizontal and 20 px vertical gaps. 2 px border, 42 px header, 194 × 124 portrait, 17 px rule text with about 20 px leading. Names about 26 px, Values 37 px. |
| Top | Player names, Champion identity, current damage and Shield on each side. Round centered. |
| Center | 152 px column for total scores, per-chain results and step progress. The three entries in the study are an example. Adapt to the chosen chain count. |
| Playback | Both current cards get a warm outline and light header with dark lettering. Small numbered marks record visit order on portraits. Keep prior steps quieter and all rules readable. The bottom strip pairs each side’s effect with shared playback controls. |

The full-size composition is the target. Individual side zoom, image upload and the comparison switches are study tools. No mobile layout decision follows from scaling a desktop preview into chat.

## Preserved references

The exact self-contained studies are archived locally under `~/Work/arena-design/phosphor-open/` on the design machine. Open them directly in a browser. Verify with `shasum -a 256 -c SHA256SUMS` in that directory. They include third-party reference crops of an eye, a hooded figure and a hand. Keep them out of the public distribution. A fresh clone contains this specification without those images.

- `duel.html` is the accepted battle composition. Use Play or Step, then inspect either side at the same step.
- `compact.html` opens on the accepted Open frame. Compact tests four across. Inset is an unused comparison.
- `phosphor.html` preserves the art experiment. Compare Source and Phosphor or try a local image across the five palettes. Ignore its earlier frame.
