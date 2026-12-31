# Shared tower rehearsal

Run Arena work on **m4**. Start in an isolated Arena checkout with the Rust toolchain from [the game README](../README.md), wasm-bindgen 0.2.130, Python, Node 26 and Playwright with Chromium. Set PLAYWRIGHT to the absolute package directory if Node cannot resolve it. Concurrent mission checkouts need separate CARGO_TARGET_DIR paths. The combined command uses its own cache in the calling checkout under `target/guest-combined` so it cannot pick up the first roster’s WebAssembly binary.

```sh
test "$(scutil --get LocalHostName)" = m4
export CARGO_TARGET_DIR="$PWD/target"
cargo test --locked -p arena_alchemy
cargo test --locked -p arena --bin alchemy --bin visual_lab
bash alchemy/mission/combined.sh
bash alchemy/mission/walk.sh
# expect: each walk ends with Floor 6 OK
```

The mission alone uses the frozen first 90. The combined command fetches draft #1105 and checks its head against the #201 deployment at `9d9eab03383b5de725ef4eb592756a37b7ab533c`. It merges **committed HEAD** and the pin in memory with Git, extracts that tree to a temporary directory, runs the same walk with the second 90 and removes the directory. No commit, checkout change or push. Report drift or a merge conflict to #203. To run another check there, pass the command and its arguments, for example `bash alchemy/mission/combined.sh cargo test --locked -p arena_alchemy`.

## Try by hand

```sh
bash alchemy/mission/build.sh
node alchemy/mission/server.mjs
# expect: a disposable loopback address. Ctrl-C discards the arena and counts.
```

Open that address in landscape. **Holders** lists the current bosses and champion. Expand a team to see stats and ability connections. Fight climbs on 1–2. From 3 choose **Climb** or **Challenge boss**. At the summit only a challenge is available. If another guest takes that title while the choice is open, try to confirm. The new choice keeps the same offers, team, gold and hearts. A challenge ends the run even on a draw. The exact starting lineup of a crown winner defends one floor higher. The previous champion remains the boss below.

The tests play both races on the server and drop a response in a touch browser. Open `target/guest-test/out/crown.html` to see the board after two crown wins. **Replay defense** shows the fight for the crown on 11. The winner now holds 12. It runs offline.

For the short return walk use `node alchemy/mission/server.mjs --walk`. Drag only the leftmost offer to the front of the team once per floor on 1–5. Fight on every floor including 6. Close the tab after taking 6. Repeat in a second browser profile. Reopen in the first profile. Choose **Replay defense**, **Swap first two**, **Rerun**, **Reset**, then **Start again**. The second guest still holds 6. The walk also writes a standalone local replay to `target/guest-test/out/defense.html`.

## Guest recovery

Play immediately. **My save** offers a private nickname and optional recovery. A nickname alone cannot restore access. Clearing browser data loses an unlinked guest, whose team defends until beaten or the season ends. The holder list continues to show guest numbers. Neither a name nor an identity enters a game message.

1. Run the loopback server above in an interactive terminal. Choose **My save**, then **Discord** with test identity A. Approve the numbered request in the server terminal and press **Confirm** in the game. This simulates the provider's approval without joining Discord. **Cancel** discards the attempt and keeps the shop.
2. **Email** uses a fresh six-digit code. Open the private simulated mailbox file named in the terminal. **Telegram** uses the same approval step as Discord. Each proof works once within five minutes and only in the requesting browser. A wrong or early submission needs a fresh proof.
3. In a separate browser profile on the same host, open the printed address with `/recover` appended **before** starting a guest. Verify any linked method again. Check the same shop and **My stats**. Recovery refuses to overwrite an existing browser save. Trying to link A from a rival guest also preserves both saves.
4. Close with Ctrl-C to discard all fixtures. The two test identities per method represent separate disposable accounts. No real mail, bot, provider configuration, invitations or external callbacks. The terminal handles one pending provider approval at a time.

`node alchemy/mission/recovery.mjs` after building exercises separate phone and laptop browser contexts. It writes the offline walkthrough to `target/guest-test/out/recovery.html`. The two devices share a loopback server. This rehearsal has no durable accounts.

## Visual Lab

Choose **Visual Lab** on the guest bar or open `/visual-lab` directly without a session. The standalone file is `target/guest-test/out/visual-lab.html`. It includes the [original editor](https://github.com/makscee/arena-of-ideas/blob/2b2a644a/VISUAL_LAB.md), both independent sides and all 101 original expressions. These are the 2024 visuals and stats, separate from the playable 90. No game state, saved drafts or analytics. Copy before closing.

- Pause, then drag the time to about 1.57 seconds. On Rose, drag 0.1 in the angle or use **Edit text** to change it to 0.2 and **Apply**. The outlines spread. An unfinished expression leaves the last good drawing visible.
- **Copy** takes the entire draft. If clipboard access is unavailable, use your device’s Copy command on the selection. **Undo** restores the last edit. **Reset** on an edited unit restores its original expression.
- The top selector reopens local drafts. The editor’s unit menu starts from the original, as in the old Units menu. Switch to **Right** to edit Fighter independently. Close the tab to return to the same guest run.

## Boundaries for later slices

- The HTTP transport and Rust example have only disposable memory. Omitting `--walk` uses random server seeds. Both modes are test-only. The walk fixes the server draws and the final fight at 6. The ordinary rehearsal starts with ten floors from field 853000. Climbs prefer the last 40 eligible guest lineups on that floor, with a one-in-four chance of a seeded opponent as in the old tower. Above 10 the seed fallback comes from floor 10. Durable accounts, history, season changes and the full editor belong to later slices.
- The guest page sends shop commands and a revision. The server applies the Rust rules. Ordinary opponents and RNG stay server-side until battle. The browser runs the film from the committed teams and fight seed. The local game at `/local` retains its own save key. Seeded and tuned links go there. Clearing the guest cookie loses access. The title still defends. Each server process is a separate disposable season.
- Guest writes carry the current public guest number and shop revision. The private cookie determines access. Fights from 3 carry the displayed floor, title version and challenge decision. A changed version returns a fresh board without committing. Only the last accepted write can be retried against its original revision. The server keeps immutable ordered starts, result, seed, rules version, engine source digest and roster fingerprint for every fight in memory.
- For #206 the server derives test counts from confirmed tower play. The rehearsal no longer asks for analytics permission or accepts browser events. The offline playtest, Visual Lab and replays send no measurement. No live collection or external account integration.

## My stats

Open **My stats** on the guest bar, then **This season** or **Career**. Runs count at the first saved shop and each committed restart. Best floor is the highest reached. Wins, draws and hero records refer to fights you initiated. Each hero on the field counts once per fight, including both parts of a fusion. The bench stays out. Winning a challenge earns a title. A defense is another player's challenge against your title. A draw holds it. Ordinary matchmaking and fighting your own team add no defenses.

The rehearsal has one season per process. The two tabs agree until a season changes. After the walk, open `target/guest-test/out/my-stats.html` for the same panel using two disposable seasons. Switch tabs to compare three fights with nine. This preview contains no sessions or network requests.

- **#209** · The cookie authenticates `POST /guest/stats` with the current public player number as a stale-tab check. It cannot select another guest. A verified return gives the new session the original player number before Records or Counts sees it. Only a confirmed return calls `counts.login(player)`. Linking never creates a login event. The private `POST /guest/profile` accepts a method and disposable slot, never a provider assertion from the client.
- **#210** · Reading the scorecard never sends a game command. Keep private summaries out of game snapshots, replay payloads and shared links. Local views and edits never commit.
- **#208 and #212** · Direct invite clicks, rendered loads, local misses, gesture cancellations and hidden time are unavailable. Do not equate any of these to zero. A server rejection, unchanged placement, accepted move, fusion rollback and seal are separate. Reload can itself roll back a preview.

## Disposable research reports

Rust attaches a canonical command only when a revision is committed, including a new guest's initial state. Node removes this metadata from responses. Repeated deliveries have no second command. The private scorecard lives with the save in memory independently of the reporting worker. No writes go to live systems. A stalled worker can lose measurements after 1,024 queued events. `counts.report()` shows submitted and lost counts. A worker failure leaves gameplay and the private record available.

One worker per arena holds an isolated in-memory SQLite database. Walk and ordinary tower fixtures have distinct source labels. All traffic here, including scripts, is test traffic. There is no real-player population to mix with offline estimates. Bots and seeds cannot be certified as real people by this harness.

- The local, read-only `counts.query(sql, ...params)` accepts SELECTs with bound parameters. It has no HTTP route. `events` holds source, build, season, server time in milliseconds, random person/run/visit keys, sequence, action kind, floor and a JSON projection. No guest number, account name, public battle key, IP, seed, credentials or arbitrary request fields. Exact arrangements can still identify rare fights. Keep rows inside the authorized environment.
- `data.board` contains ordered field and bench. Each unit contains hero names, trigger and ability tuples (ability, level, parent, direction). `data.fight` contains both ordered starts and the result. `offers` records each dealt shop or reroll, including carried frozen offers flagged as frozen. Picks are taken from the previous offer slot. Action gaps measure elapsed server time including idle periods.
- `report(counts, cutoff)` in `report.mjs` returns the retained window. Only a retained initial shop starts the funnel. A restart after expiry never counts as a new guest. Another play day requires committed play on two UTC dates. A visit starts at initial bootstrap or reopening the page. A restart is a new run. An open without action does not earn a play day. Count the first interruption followed by play on the same run in another visit, or the last checkpoint of an unfinished run. The first page open after a restart is treated as its automatic reload. Subsequent visits can count as returns even before the first purchase. Only checkpoints old enough for each 1h, 24h or 7d window enter that denominator. Silence never implies a loss.
- Each event expires after 30 days, swept every minute and before queries. The server discards the associated pseudonym mapping at the end of its 30-day window. `totals` retains only source/build/season counts by action, outcome and fielded hero. Private summaries survive expiry. Closing the process discards everything in this rehearsal.

To reproduce a graph of attacking wins by floor after building, run `node alchemy/mission/measure.mjs`. Its saved SQL is in `winsByFloor`. The output includes the cutoff, build, season, fixture source and counts. Forty copies of the same six-floor walk exercise storage, **not balance**. The benchmark uses a temporary on-disk database and removes it. It reports page growth per run including indexes, p95 transaction time inside the worker and end-to-end burst time including queueing. It excludes the game's own saves and replays, backups and production concurrency.
