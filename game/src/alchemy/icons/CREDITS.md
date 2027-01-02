# Icons

Those from [Game-icons.net](https://game-icons.net) are used under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), cut out, centred and turned into 128 × 128 masks. The game also has its own drawings (`afatigue`, `aricochet`, `asplit`, `astrength`, `avitality`, `tahp`, `tapower`, `tstart`).

| File | Icon | By |
|---|---|---|
| `abomb` | [Fire bomb](https://game-icons.net/1x1/lorc/fire-bomb.html) | Lorc |
| `abone` | [Cannon](https://game-icons.net/1x1/lorc/cannon.html) | Lorc |
| [`abreak`](abreak.svg) | [Cracked shield](https://game-icons.net/1x1/lorc/cracked-shield.html) | Lorc |
| [`acleanse`](acleanse.svg) | [Droplets](https://game-icons.net/1x1/lorc/droplets.html) | Lorc |
| `aexpose` | [Eye target](https://game-icons.net/1x1/delapouite/eye-target.html) | Delapouite |
| [`agrow`](agrow.svg) | [Growth](https://game-icons.net/1x1/delapouite/growth.html) | Delapouite |
| `aheal`, `tehp` | [Health normal](https://game-icons.net/1x1/sbed/health-normal.html) | sbed |
| `aplague` | [Biohazard](https://game-icons.net/1x1/lorc/biohazard.html) | Lorc |
| `areanimate` | [Ankh](https://game-icons.net/1x1/lorc/ankh.html) | Lorc |
| [`arob`](arob.svg) | [Domino mask](https://game-icons.net/1x1/lorc/domino-mask.html) | Lorc |
| `ashield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `ashot` | [Rocket](https://game-icons.net/1x1/lorc/rocket.html) | Lorc |
| [`asiphon`](asiphon.svg) | [Heart drop](https://game-icons.net/1x1/lorc/heart-drop.html) | Lorc |
| [`athorns`](athorns.svg) | [Crown of thorns](https://game-icons.net/1x1/lorc/crown-of-thorns.html) | Lorc |
| `atreant` | [Pine tree](https://game-icons.net/1x1/lorc/pine-tree.html) | Lorc |
| [`tadebuff`](tadebuff.svg) | [Cursed star](https://game-icons.net/1x1/lorc/cursed-star.html) | Lorc |
| [`tedebuff`](tedebuff.svg) | [Star skull](https://game-icons.net/1x1/lorc/star-skull.html) | Lorc |
| `tadeath` | [Tombstone](https://game-icons.net/1x1/sbed/tombstone.html) | sbed |
| `tashield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `tasummon` | [Open gate](https://game-icons.net/1x1/delapouite/open-gate.html) | Delapouite |
| `tdealt` | [Drop](https://game-icons.net/1x1/lorc/drop.html) | Lorc |
| `tedeath` | [Battle axe](https://game-icons.net/1x1/lorc/battle-axe.html) | Lorc |
| `teshield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `tesummon` | [Dragon head](https://game-icons.net/1x1/lorc/dragon-head.html) | Lorc |
| `tstrike` | [Crossed swords](https://game-icons.net/1x1/lorc/crossed-swords.html) | Lorc |
| `ttaken`, `tehurt` | [Claw slashes](https://game-icons.net/1x1/lorc/claw-slashes.html) | Lorc |

## Rebuild the second-playtest icons

The linked SVGs use the original paths from the [white on transparent archive](https://game-icons.net/archives/ffffff/transparent/game-icons.net.svg.zip).
Their padded view boxes match the other tiles. From this directory, run librsvg
and FFmpeg to regenerate the raw 128 × 128 alpha masks.

```sh
for icon in abreak acleanse agrow arob asiphon athorns tadebuff tedebuff; do
  rsvg-convert "$icon.svg" | ffmpeg -v error -i pipe:0 -vf alphaextract -pix_fmt gray -f rawvideo pipe:1 > "$icon.alpha"
done
```

## Private expansion labels

Only `ablessing`, `tanydeath` and `tarob` still use Sometype Mono Bold.
The historical [labels.py](../../../../crates/arena_alchemy/theory/expansion/labels.py)
also overwrites four released masks with trial abbreviations. After reproducing
that experiment, rerun the loop above to restore the released icons.
