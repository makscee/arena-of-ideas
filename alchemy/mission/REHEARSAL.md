# Combined season rehearsal · 31 December 2026

**Keep this build isolated.** The current 90 clears the free-play target, but misses five balance checks. A process restart still loses the shared game. The rehearsal accepts automated clients and repeated recovery requests. We have no evidence yet of unaided discovery or real returns.

[Games #212](https://github.com/makscee/games/issues/212) tested the eight merged slices at `47ca4ef9c` on m4, based on main `047addb17`. The mission uses the first 90 (`b466ccaca3042598`). The temporary overlay adds [draft #1105 at 9d9eab033](https://github.com/makscee/arena-of-ideas/tree/9d9eab03383b5de725ef4eb592756a37b7ab533c) and uses the second 90 (`f2d589f189341ef5`). The rehearsal used disposable data only. It changed no gameplay and shipped nothing. [Approved scope](https://github.com/makscee/games/issues/203#issuecomment-8229221638) and [server-only decision](https://github.com/makscee/games/issues/203#issuecomment-8239328230).

## Play and return

Chromium on m4, desktop mouse and keyboard plus **844 × 390 touch emulation**. No physical phone, Safari or separate laptop. Native tests passed on both builds (204 and 233 including four guest tests each), plus 16 Node tests apiece. Devices and tomorrow's play are separate browser contexts and a controlled clock. All identities and proof deliveries are disposable.

- At local seed 4954, dragging the offer by its ability bought Bolla. Keeper behind Bolla could not fuse until both fought. Moving Keeper’s owned Shield to the ally socket targeted only Bolla and the fight trace gave Bolla **+4 Shield**. The first 90 needed four rerolls for Keeper. A stack changed only the level. All six practice puzzles passed, including failure, retry and fusion cancellation. These scripted gestures cannot establish whether a newcomer would find the move or predict the target.
- The guest shop hid ordinary opponents and showed the boss teams. Floors 1–2 refused challenges. A draw or loss ended a challenge without a title. Two guests traded floor 6 in the shortened walk. After the research worker stopped, the second claim, return, replay, local edit, reset and restart still worked. Losing the cookie left the defense in place.
- An unnamed guest played three fights. Cancellation and a failed cancellation request preserved the shop. Discord, email and Telegram linked to one save. A simulated confirmed Discord return on desktop the next day and a retried fourth fight yielded one profile, two UTC play days, four fights and one login. A different desktop guest bought by mouse and resumed after reload. A conflicting link left both saves intact.
- A manual switch froze holders and archived an unfinished run at 8. The recovered guest started at 1 on a different tower. Stale writes failed even at the same revision. The two builds recorded 10 and 3 fights separately, 13 in career. Both fights numbered 1 still opened anonymously with their own teams, seed, content, rules and engine after research expiry. Editing and resetting reproduced the originals.
- New disposable local saves made with the 37 and both 90s retained their exact bytes through both guest seasons at one origin. Each reopened and accepted another reroll. This checks current readers and save keys. No real historical player files were imported.

## What was measured

The first shop served is the earliest observable step. An unlinked browser is an **estimate**. Rust commits count validated play in a fixture. No earlier playtest estimates were imported. The report tests cover the purchase, battle, repeat and return denominators, offers, picks, stacks, move and fusion opportunities, rejections, commits, lineups, wiring, outcomes and run lengths. Opening a page alone does not earn another play day.

**Unavailable** · Rendered loads, direct invite clicks, local misses, gesture cancellations, visible time and hidden time. The original Discord navigation was intercepted before leaving Chromium. It sent no referrer and changed neither private records nor events. Linking gave zero logins. Only the confirmed return counted. No analytics prompt, browser event submission or real sign-in was observed.

- Chosen seeds went local. Imported runs, entropy and seed fields were refused. There is no real-player stream. Scripts and explicit bot traffic generated fixture rows only. A fixture label separates these data from live play but cannot identify humans or exclude automation inside a future public population.
- Replay views, editing either team, removing Nurse on the second 90, rerunning, Visual Lab preview/undo/reset/copy and practice left the private record and research events unchanged. The public roster and original result survived. The local editor also cleared and rebuilt both sides, changed stats, triggers, levels, targets, branches and seed, and allowed repeated colours. Wrong-profile stats and history reads failed. Public replay fields matched the projection. No private nickname, recovery code, provider or sign-in details appeared in the inspected game, replay or research data. Distinctive lineups can still single out a battle.
- At 30 days both seasons lost detailed research rows. Aggregate counters, private records, holdings, history and editable replays remained available in the running process.

## Limits and restore

Each of three timed samples per build opened 64 loopback sessions concurrently. Each bought once and submitted a fight twice in parallel. All 256 requests completed, with 64 fights and 192 research writes, zero loss per sample. Times include client queueing on a busy build host. These are bursts, with no WAN, TLS or sustained capacity estimate.

| Range across three samples | First 90 | Second 90 |
|---|---:|---:|
| HTTP burst, ms | 211–247 | 331–470 |
| Request p95, ms | 173–195 | 169–348 |
| Slowest request, ms | 187–214 | 183–405 |
| In-memory transaction p95, ms | 0.074–0.088 | 0.085–0.095 |
| Disk transaction p95, ms | 0.84–0.92 | 1.00–1.77 |
| Disk burst through drain, ms | 265–296 | 327–422 |

Separate disk measurement used 40 copies of the six-floor trajectory. Each run added about 10.0–10.1 kB including indexes, excluding game saves, replay storage and backups. Results vary with load. During compilation a separate second-90 sample reached 712 ms request p95 and another disk sample reached 3.42 ms transaction p95.

- Two independent HTTP sessions challenged simultaneously on 3, 10 and 11. Both discarded response bodies and retried. Each race produced one committed win. The exact winning teams defended 3, 11 and 12. The stale shop kept offers, team, gold, hearts and revision. Repeating the stale choice records another title-change response. The first harness used a battle ID from another run and got 409. It now reads the displayed title version.
- Wrong origin returned 403. The body check parsed 4,096 ASCII characters and refused 4,097 with 413. It measures decoded string length. **All 16 simultaneous simulated email requests issued proofs** with no observed throttle. No link resulted. A synchronous queue test dropped 76 of 1,100 events at the 1,024 limit, then accepted the next event after drain.
- SQLite `VACUUM INTO` produced a consistent copy. With the writer closed, integrity and all 480 rows plus 13 or 15 aggregate counters matched. A separate saved test script replayed into a fresh Rust process reproduced every turn, floor 6 holder, fight and rebuilt scorecard. **No full server restore exists.** The rehearsal server stores no durable game journal, links, sessions or archive. These checks cannot restore an interrupted server, preserve public URLs or prove a recovery time.

## Current balance against the pinned review

The [December 29 review](https://github.com/makscee/arena-of-ideas/blob/9d9eab03383b5de725ef4eb592756a37b7ab533c/alchemy/second-playtest/REVIEW.md) measured `97fa8b0c2e130079`. The current 90 includes the Bolla, draw, targeting and debuff changes. The structural check found 11 Houses, 18 abilities and 15 triggers. Tiers add 25, 31, 21 and 13 offers. All 25 openers operated alone. Of 7,306 ordered fusions and 179,696 layouts, 28 unordered pairs lacked a layout aiming both abilities at their usual sides. This is diagnostic. Intentional cross-side targeting remains legal.

The first field uses the actual generated tower file at 853000, with 192, 192, 192, 192, 184, 165, 149, 143, 133 and 121 teams before titles are set aside. Five more fields use 853001–5. Blind shoppers follow the pinned simulator’s ten-floor routes, without changing guest opponents or crown growth. The separate HTTP races cover that behavior. These 29 policies × 256 starts × 6 fields give 44,544 climbs. Intervals use the review’s 95% t calculation across field means. These are descriptive reruns on new opponents, without an unchanged-roster paired control or a new release qualification.

| Strategy | Review | Tower 853000 / 256 | Six fields / 1,536 | Clear rate | Interval |
|---|---:|---:|---:|---:|---:|
| Free | 28.5% | 89 | 529 | 34.4% | 30.1–38.8% |
| Fortress | 20.4% | 70 | 437 | 28.5% | 26.0–30.9% |
| Berserk | 26.1% | 83 | 477 | 31.1% | 27.6–34.5% |
| Grove | 20.3% | 66 | 374 | **24.3%** | 21.1–27.6% |
| Plague | 32.0% | 87 | 515 | 33.5% | 28.7–38.4% |
| Gunline | 19.5% | 79 | 482 | 31.4% | 29.5–33.3% |
| Sacrifice | 23.9% | 64 | 399 | 26.0% | 21.2–30.8% |
| Lifeblood | 43.9% | 107 | 625 | 40.7% | 37.0–44.4% |

**Five misses** against the unchanged targets.

1. Grove missed 25% on the point estimate. Free cleared its 30–50% range. Lifeblood beat free by over ten points on one field, below the four-field dominance limit. Enemy Death and Ally Death cleared 33.9% and 34.7%. Stats alone, one giant, no fusion and no stacking cleared 0.8%, 5.2%, 0.1% and 20.7%.
2. Simple reached 6.63 floors against 4–6. Careful reached 8.08. Simple, careful and free clear rates stayed ordered on all six fields.
3. Rod appeared in 203/529 free clears (38.4%, limit 35%). Keeper appeared in 192 and Bolla in 182. All 90 contributed or donated in at least one clear.
4. Draws reached 613/13,623 free fights (4.5%, target below 3%). Mean turns 4.72, early one-turn finishes 3.29%, late budget exhaustion 21.2%. Median largest hit grew from 6 to 116. Of 987 final fights, 17 reached thousands, peaking at 27,869,976.
5. The first 64 free starts per field yielded 2,676 fused sets. Testing alternatives on separate opponents from the selection panel gave 1,182 swings of at least ten points (44.2%, target 50%, review 44.5%). 115 improved and 1,067 worsened. The denominator retains 277 inactive comparisons. Unrestricted edits reached 69.3%. Best-action shares passed 10% for fusion (30.7%), width (28.4%), reroll (20.3%) and stack (17.4%).

### Access

Each column has 1,536 starts per row. Free play counts actual interactions across the run. Each specialist pursued its own goal through floor 7. Rematches and skipped suppliers add no starts. These figures measure what bots found.

| Effective interaction | Free | Specialist |
|---|---:|---:|
| Treant gets Thorns | 150 | 1,102 |
| Break feeds damage | 37 | 537 |
| Adjacent Break feeds damage | 1 | 184 |
| Siphon feeds self Vitality | 11 | 870 |
| Grow wakes HP and power responses | 50 | 1,036 |
| Revived ally sacrificed for damage | 120 | 305 |
| Reanimate followed by Shield | 14 | 431 |
| Give the enemy Shield, steal it and hit | 0 | 697 |
| Rob then Siphon both work | 1 | 252 |

Cleanse removed Plague, Bomb, Expose and Siphoned Out in 220, 186, 171 and 34 free starts. The 25-plan specialist pass included 21 Cleanse–Siphon successes. This sample excludes the review’s extended rare-event repeat. HP listeners were affordable by five in 496 starts. Allied reactions appeared by four in 65.9% and by five in 82.6%. A matching opener stack was affordable on visits 2–5 in 1,078 starts. Of 1,037 missing the offer on visit two, 579 recovered by five.

## Repeat on m4

Use a clean committed slice with the [mission prerequisites](README.md). The balance command needs the pinned overlay. It keeps logs in a fresh study directory under target. Inspect `season/geometry.json`, `season/fields/{report,outcomes,edits}.json` and the per-field effects and seek summaries. For timing ranges, repeat `node alchemy/mission/limits.mjs` and `node alchemy/mission/measure.mjs` three times after each build.

```sh
set -e
test "$(hostname -s)" = m4
export PLAYWRIGHT="$HOME/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright"
export CARGO_BUILD_JOBS=2 RUSTC_WRAPPER=
mkdir -p target
export ARENA_STUDY="$(mktemp -d "$PWD/target/recheck.XXXXXX")"
bash alchemy/mission/combined.sh bash -ec '
  bash alchemy/mission/build.sh
  bash alchemy/second-playtest/build-study.sh
  python3 -u alchemy/mission/recheck.py
'
# expect: f2d589f189341ef5, four field misses and a 44.17% verified wiring result
bash alchemy/mission/rehearse.sh
# expect: both rosters, three saves, archive at 8, then Floor 6 OK on the mission build
```
