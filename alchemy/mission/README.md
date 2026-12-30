# Floor 6 rehearsal

Run Arena work on **m4**. Start in an isolated Arena checkout with the Rust toolchain from [the game README](../README.md), wasm-bindgen 0.2.130, Python, Node 26 and Playwright with Chromium. Set PLAYWRIGHT to the absolute package directory if Node cannot resolve it. Concurrent mission checkouts need separate CARGO_TARGET_DIR paths. The combined command uses its own cache in the calling checkout under `target/guest-combined` so it cannot pick up the first roster’s WebAssembly binary.

```sh
test "$(scutil --get LocalHostName)" = m4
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
node alchemy/mission/server.mjs --walk
# expect: a disposable loopback address. Ctrl-C discards the arena and counts.
```

Open that address in landscape. Drag only the leftmost offer to the front of the team once per floor on 1–5. Fight on every floor including 6. Close the tab after taking 6. Repeat in a second browser profile. Reopen in the first profile. Choose **Replay defense**, **Swap first two**, **Rerun**, **Reset**, then **Start again**. The second guest still holds 6. The walk also writes a standalone local replay to `target/guest-test/out/defense.html`.

## Visual Lab

Choose **Visual Lab** on the guest bar or open `/visual-lab` directly without a session. The standalone file is `target/guest-test/out/visual-lab.html`. It includes the [original editor](https://github.com/makscee/arena-of-ideas/blob/2b2a644a/VISUAL_LAB.md), both independent sides and all 101 original expressions. These are the 2024 visuals and stats, separate from the playable 90. No game state, saved drafts or analytics. Copy before closing.

- Pause, then drag the time to about 1.57 seconds. On Rose, drag 0.1 in the angle or use **Edit text** to change it to 0.2 and **Apply**. The outlines spread. An unfinished expression leaves the last good drawing visible.
- **Copy** takes the entire draft. If clipboard access is unavailable, use your device’s Copy command on the selection. **Undo** restores the last edit. **Reset** on an edited unit restores its original expression.
- The top selector reopens local drafts. The editor’s unit menu starts from the original, as in the old Units menu. Switch to **Right** to edit Fighter independently. Close the tab to return to the same guest run.

## Boundaries for later slices

- The HTTP transport and Rust example have only disposable memory. Omitting `--walk` uses random server seeds. Both modes are test-only. The short tower uses the existing 853000 field through floor 6, with a single visible boss there. Full tower rules, races, accounts, durable history and the full editor are later slices.
- The guest page sends shop commands and a revision. The server applies the Rust rules. Ordinary opponents and RNG stay server-side until battle. The browser runs the film from the committed teams and fight seed. The local game at `/local` retains its own save key. Seeded and tuned links go there. Clearing the guest cookie loses access.
- The optional first-party counter accepts only a random ID and a stage. Each count uses the preceding stage as denominator, starting with consenting loads. A visitor advances once per stage. After 30 days only aggregate counts survive. The test process prints estimates from its own sink. No production endpoint, analytics release, player data or account integration.
