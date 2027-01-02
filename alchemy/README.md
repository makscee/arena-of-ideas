# Arena, the constellation game

One page with the whole game in it: ten floors, a shop and a fight on each. The rules are Rust (`crates/arena_alchemy`), the screens are Rust too (`game/src/alchemy`). Everything here builds, plays, films and measures it.

The standard build uses the 37-hero roster. To try the separate 90- and 72-hero pools, follow the [local playtest instructions](first-pool/RUN.md) and see the [simulation results](first-pool/REPORT.md). Each trial has its own tower, game save and gallery.

## Build
Needs Rust with `wasm32-unknown-unknown`, `wasm-bindgen` and Python. Set `CARGO_TARGET_DIR` first if you share a machine.
```sh
alchemy/build.sh            # alchemy/out/index.html: two minutes the first time, seconds after
alchemy/build.sh play       # alchemy/out/play.html: optimized, the one to give away, a few minutes
alchemy/build.sh data play  # only new numbers and words into the last build, a second
alchemy/build.sh play host  # stage the original 37-hero site for local comparison
alchemy/build.sh play host weave-90  # stage the 90-hero release and its gallery
node alchemy/first-pool/site.mjs     # test the staged 90 and save isolation
node alchemy/serve.mjs alchemy/out/host 8931   # that site on this machine
```
The 90-hero site also needs the [portrait and browser tools](first-pool/RUN.md#short-route-to-the-playable-pages). It regrows the playing tower from field 853000. Both site commands replace `alchemy/out/host`. Private trial directories cannot be used as release inputs. The site gallery is `heroes.html`.

**Current playtest ([DEPLOY.md](../DEPLOY.md)).** Build from `main` with `second-90`, deploy to **staging** (`m1`, `https://arena-staging.makscee.ru/`), verify, and promote to **live** (`mcow`, `https://arena.makscee.ru/`) when ready:

```sh
bash alchemy/build.sh play host second-90
bash alchemy/deploy.sh staging    # deploy to https://arena-staging.makscee.ru/ (m1)
bash alchemy/deploy.sh promote    # promote verified staging -> https://arena.makscee.ru/ (mcow)
bash alchemy/deploy.sh status     # compare staging vs live /version.json
```

## Play

**[Puzzles](puzzles/README.md)** are in the second playtest game menu after Play, or at `#puzzles`. Buy and arrange the available pieces against a visible practice opponent. Each puzzle has one winning setup. The full list shows your remaining count.
On the second playtest title, select a floor to inspect its team. Play or Space starts or resumes your run. Gallery and Settings also work before Play. Scripted links such as `#seed=7` or `#hold` open the shop directly.

Open the page. It keeps the run, also after closing. Drag to buy, order, fuse and sell. **Space** fights or pauses, **R** rerolls, **M** mutes, **F** shows the speed. `#seed=7` starts a certain run.

When fusing, inspect the combined abilities first. Swap the trigger if there are two different ones. Tap **×** to put both units back or **✓** to keep the fusion. Matching triggers still give you this choice. Stacking a matching ability happens immediately.

## Look at every hero, try other numbers
The gallery (`/heroes` on the site) shows all heroes as the shop shows them, by tier, House, trigger or ability, with filters, sorting and who wakes whom. Every number, trigger, direction and ability can be changed there, and the rules too. **Play with these** opens the game with the changes (`#tune=…`, a run of its own). **Copy for the chat** writes them down for an agent, who puts them into `content.json`. Nothing changes for other players.
The heroes are drawn by the game itself in a frame (`index.html#show`). Only the large portrait beside the numbers is a small film of the game's own: `node alchemy/cast.mjs` makes it again after a hero or a colour changed.

## Change the numbers
- Heroes, costs, levels, lines: `crates/arena_alchemy/content.json`. Words only a screen needs, and colours: `game/src/alchemy/ui.json` (this one is compiled in).
- `alchemy/build.sh data` shows new content at once. Stored runs from other numbers start over.
- After a change of balance grow the enemies again and look at the report:
```sh
cargo run --release -p arena_alchemy --bin balance -- tower --seed 1337 --keep 60 --out crates/arena_alchemy/tower.json
cargo run --release -p arena_alchemy --bin balance -- report
```
- Written runs in `film/` belong to the numbers they were found on. `cargo run --release -p arena_alchemy --bin film` finds new ones.

## Film
Needs Node, Playwright (where Node finds it, or `PLAYWRIGHT=…/node_modules/playwright`) and ffmpeg. The clock is held, so a slow machine makes the same film.
```sh
P=alchemy/out/play.html
node alchemy/perform.mjs alchemy/film/03.json run.json --page=$P --brisk=2,3,4,7,8,9
node alchemy/record.mjs run.json full.mp4 --page=$P --mb=115 --short=short.mp4 --floors=1,5,6,10 --short-mb=57
```
`perform` plays a written run with a hand at human speed and stops if anything goes differently than written. `record` films it with its sound, whole and cut to some floors.

## Check
| | |
|---|---|
| `node alchemy/play.mjs 21` | a bot plays a whole run with the mouse; `faults` has to stay empty |
| `node alchemy/check.mjs $P` | the pointer taken away, a second finger, saves in long runs, in a fight and on a full storage, 40 champions; ends with `all well` |
| `node alchemy/browsers.mjs $P zen` or `chrome` | frames a second in a real browser, hidden |
| `node alchemy/browsers.mjs $P zen late.json` | the same on the fullest table, from `node alchemy/late.mjs $P > late.json` |
| `node alchemy/loud.mjs 31` | loudness of every shop, fight and the biggest hit; `--ten` for ten triggers in a row |
| `node alchemy/gallery/check.mjs` | the gallery's "wakes" against the rules, changes, and whether they reach the game |
| `node alchemy/gallery/look.mjs` | pictures of the gallery at three sizes |
| `cargo test --locked -p arena_alchemy` | the rules |
| `cargo test --locked -p arena --bin alchemy` | the hand, the crown, the tower, a stored run, and how long the fights take |

## Read more
[GAME.md](GAME.md) the rules and why, [SCREENS.md](SCREENS.md) what the player sees, [BALANCE.md](BALANCE.md) how the numbers were found, [film/README.md](film/README.md) the runs to film, [EVENTS.md](../crates/arena_alchemy/EVENTS.md) the log of a fight.
