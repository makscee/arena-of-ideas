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

## Phone check and newcomer handoff

After building the rehearsal, run `node alchemy/mission/phone.mjs` on m4. The scripted check uses Chromium touch emulation with disposable storage. It intercepts the Discord navigation before it can leave the browser. A passing run verifies the gestures and game state only.

For a separate discovery test, open `target/guest-test/out/keeper.html` on a landscape phone. The file reopens a local, seeded shop after both purchases. Reload to reset. Give a newcomer only this goal before play.

> Have Keeper protect Bolla.

Let them think aloud. Do not demonstrate the gesture, show the approval film or point out the icons. Before the fight, record which unit they expect to benefit. After the fight, record what they saw and how they checked it. Note a missed prediction as unknown if they started the fight before giving one. Keep the result anonymous and separate from automation. If they needed coaching, record where they stopped.

For the observer, success means independently moving Keeper’s owned Shield, predicting Bolla and noticing the gain of 4 Shield. The pinned second 90 offers Keeper immediately on floor two at seed 4954. The earlier 90 needs four paid rerolls there. Both use the same local game rules as their respective rosters. The separate level-only stacking check uses seed 10.

## Visual Lab

Choose **Visual Lab** on the guest bar or open `/visual-lab` directly without a session. The standalone file is `target/guest-test/out/visual-lab.html`. It includes the [original editor](https://github.com/makscee/arena-of-ideas/blob/2b2a644a/VISUAL_LAB.md), both independent sides and all 101 original expressions. These are the 2024 visuals and stats, separate from the playable 90. No game state, saved drafts or analytics. Copy before closing.

- Pause, then drag the time to about 1.57 seconds. On Rose, drag 0.1 in the angle or use **Edit text** to change it to 0.2 and **Apply**. The outlines spread. An unfinished expression leaves the last good drawing visible.
- **Copy** takes the entire draft. If clipboard access is unavailable, use your device’s Copy command on the selection. **Undo** restores the last edit. **Reset** on an edited unit restores its original expression.
- The top selector reopens local drafts. The editor’s unit menu starts from the original, as in the old Units menu. Switch to **Right** to edit Fighter independently. Close the tab to return to the same guest run.

## Boundaries for later slices

- The HTTP transport and Rust example have only disposable memory. Omitting `--walk` uses random server seeds. Both modes are test-only. The walk fixes the server draws and the final fight at 6. The ordinary rehearsal starts with ten floors from field 853000. Climbs prefer the last 40 eligible guest lineups on that floor, with a one-in-four chance of a seeded opponent as in the old tower. Above 10 the seed fallback comes from floor 10. Accounts, durable history, season changes and the full editor belong to later slices.
- The guest page sends shop commands and a revision. The server applies the Rust rules. Ordinary opponents and RNG stay server-side until battle. The browser runs the film from the committed teams and fight seed. The local game at `/local` retains its own save key. Seeded and tuned links go there. Clearing the guest cookie loses access. The title still defends. Each server process is a separate disposable season.
- Guest writes carry the current public guest number and shop revision. The private cookie determines access. Fights from 3 carry the displayed floor, title version and challenge decision. A changed version returns a fresh board without committing. Only the last accepted write can be retried against its original revision. The server keeps immutable ordered starts, result, seed, rules version, engine source digest and roster fingerprint for every fight in memory.
- The optional first-party counter accepts only a random ID and a stage. Each count uses the preceding stage as denominator, starting with consenting loads. A visitor advances once per stage. After 30 days only aggregate counts survive. The test process prints estimates from its own sink. No production endpoint, analytics release, player data or account integration.
