# Icons

Those from [Game-icons.net](https://game-icons.net) are used under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), cut out, centred and turned into 128 × 128 masks. The game also has its own drawings (`afatigue`, `aricochet`, `asplit`, `astrength`, `avitality`, `tahp`, `tapower`, `tstart`).

| File | Icon | By |
|---|---|---|
| `abomb` | [Fire bomb](https://game-icons.net/1x1/lorc/fire-bomb.html) | Lorc |
| `abone` | [Cannon](https://game-icons.net/1x1/lorc/cannon.html) | Lorc |
| `aexpose` | [Eye target](https://game-icons.net/1x1/delapouite/eye-target.html) | Delapouite |
| `aheal` | [Health normal](https://game-icons.net/1x1/sbed/health-normal.html) | sbed |
| `aplague` | [Biohazard](https://game-icons.net/1x1/lorc/biohazard.html) | Lorc |
| `areanimate` | [Ankh](https://game-icons.net/1x1/lorc/ankh.html) | Lorc |
| `ashield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `ashot` | [Rocket](https://game-icons.net/1x1/lorc/rocket.html) | Lorc |
| `atreant` | [Pine tree](https://game-icons.net/1x1/lorc/pine-tree.html) | Lorc |
| `tadeath` | [Tombstone](https://game-icons.net/1x1/sbed/tombstone.html) | sbed |
| `tashield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `tasummon` | [Open gate](https://game-icons.net/1x1/delapouite/open-gate.html) | Delapouite |
| `tdealt` | [Drop](https://game-icons.net/1x1/lorc/drop.html) | Lorc |
| `tedeath` | [Battle axe](https://game-icons.net/1x1/lorc/battle-axe.html) | Lorc |
| `teshield` | [Shield](https://game-icons.net/1x1/sbed/shield.html) | sbed |
| `tesummon` | [Dragon head](https://game-icons.net/1x1/lorc/dragon-head.html) | Lorc |
| `tstrike` | [Crossed swords](https://game-icons.net/1x1/lorc/crossed-swords.html) | Lorc |
| `ttaken`, `tehurt` | [Claw slashes](https://game-icons.net/1x1/lorc/claw-slashes.html) | Lorc |

## Private expansion labels

The seven trial files `athorns`, `arob`, `asiphon`, `ablessing`, `agrow`,
`tanydeath` and `tarob` are temporary type labels from the game's own
Sometype Mono Bold. [labels.py](../../../../crates/arena_alchemy/theory/expansion/labels.py)
prints the masks. The original hero portraits still come from the game.

## First pool

Codex drew [Break](abreak.svg) and [Cleanse](acleanse.svg) for Arena. Rebuild
their raw 128 × 128 alpha masks from this directory with librsvg and FFmpeg.

```sh
for icon in abreak acleanse; do
  rsvg-convert "$icon.svg" | ffmpeg -v error -i pipe:0 -vf alphaextract -pix_fmt gray -f rawvideo pipe:1 > "$icon.alpha"
done
```
