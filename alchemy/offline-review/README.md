# Second playtest · offline review only

Maks approved preparing a separate review copy on 30 December 2026 ([games#213](https://github.com/makscee/games/issues/213)). The input is the archived second-90 single-file game at `9d9eab03383b5de725ef4eb592756a37b7ab533c`. Both deployed HTML files matched the corresponding staged pages by SHA-256, and all six deployed asset ETags matched the first 16 hex digits of their local SHA-256. The wrapper checks the offline file separately. It adds menu controls and a browser-only simulator. It changes no engine, roster, gallery, save format, release path or tower service.

## Try on m4

Use a fresh private browser window. The review folder holds just the two games in separate directories, the local server, instructions and a sample report.

```sh
cd /Users/admin/drafts/arena-213-review
node serve.mjs candidate 8923
# expect: candidate on 8923
# Open http://127.0.0.1:8923/ in the private window. Ctrl-C stops the server.
```

**Phone.** On a trusted private Wi-Fi network shared by m4 and the phone, use this instead. It serves only the candidate directory to that network. Disconnect the internet for an isolated test. No public hosting, tunnel or firewall change is needed.

```sh
cd /Users/admin/drafts/arena-213-review
ip=$(ipconfig getifaddr en0) && test -n "$ip" && (
  echo "Open http://$ip:8923/ on the phone in landscape"
  python3 -m http.server 8923 --bind "$ip" --directory candidate 2>/dev/null
)
# expect: one local address. Stop with Ctrl-C when finished.
```

1. Choose **Play without counting**. Drag an offer to the left, start battle, skip or watch, then continue. Reload. Floor two and the team survive. Top left → **Offline report** shows counting off. Discord works independently of the choice.
2. Close all private windows and start fresh. Choose **Count locally**, buy one offer and fight. Open the top-left menu and tap **Discord** once. The original guest invite opens in a new tab. Close it without joining. Offline, the destination may fail to load. Only the click counts.
3. In **Offline report** expect one visit, two shops, two sets of offers, one buy, one fight, one result and one invite click. Check the hero and result. **Retry last delivery** changes no count. **Restart run** → **Restart this run** adds one repeat and no return. **Revisit next day** reloads into a second visit and one return.
4. Choose **Simulate outage**, dismiss the menu and play. Counts stay fixed while saves advance. **Restore collector** resumes counting without backfill. **Advance 30 days** expires consent and clears the visit. The next prompt still shows anonymous totals. Choose **Count locally** again and check that **Actions on this visit** starts fresh.
5. Append `#seed=4954` to the address. The report says excluded. Drag Bolla by the ability, fight, then buy Keeper behind Bolla. Drag the owned Shield from above Keeper's trigger to its left arrow. With just these two allies, Bolla gets 4 Shield. This scripted result does not establish unaided discovery. First-run help awaits Maks's material for the wording and presentation under [AGENTS.md](../../AGENTS.md).
6. Remove the fragment, reload, choose **Stop counting**, stop the server. Repeat the same server command with `original` in place of `candidate`. Keep the same host, port and private window. Reload and play another floor. Switch back the same way. The same save resumes in both directions. Close all private windows to discard the test data.

## Reproduce from the review branch on m4

The archived input is a local build artifact. The wrapper rejects other bytes, even another build of the same source. The original in the review folder is an identical copy. Node 26 and Playwright 1.62.1 with Chromium were used for the checks.

```sh
test "$(scutil --get LocalHostName)" = m4 || exit 1
export PLAYWRIGHT=/Users/admin/projects/viqueue/node_modules/playwright
r=alchemy/offline-review
node "$r/build.mjs" /Users/admin/drafts/arena-213-review/original/index.html
node --test "$r/measure.test.mjs"
node "$r/example.mjs" > target/offline-review/example.json && diff -u "$r/example.json" target/offline-review/example.json
node "$r/check.mjs"
# expect: no example diff, desktop refusal, touch opt-in, rollback and existing save passed
```

## Interpretation for games#206 and games#208

- [measure.mjs](measure.mjs) exposes `observe(content, emit)` and `collector({storage, now, random, key})`. Events carry random visit and delivery IDs, a kind and optionally a floor, ordered offers, picked slot and hero, team with bench positions, trigger and ability tree, or outcome. The engine saves the result early. The observer waits for the recap or shop. A reload before the recap can leave a fight without a result.
- One local browser profile, one active tab. `visit` counts consenting opens, `firstVisit` the first per consent window, `returnDay` a new UTC day with another open, `repeatRun` restarts within the page. Divide `visitsWith/<action>` by visits for reach. `moveAvailable` and `fusionAvailable` count observed shop states with a legal action. A fusion attempt begins at preview. Only confirmation counts as fusion. A Discord click says nothing about joining or signing in.
- Unverified estimates for this build only. No account IDs, persistent visitor ID, cross-device matching or server-validated results. The visit ID, retry history and event detail live in memory until reload, withdrawal or 30-day expiry, whichever comes first. The browser stores anonymous counters, permission expiry and last UTC day. Expiry is enforced on access and checked every minute while active. A closed browser drops stale day markers on next use. The simulated clock is per tab.
- Query strings, fragments and embedded views are excluded. WebDriver has a separate fixture store. [example.mjs](example.mjs) projects the excluded phone gestures into an independent memory fixture to produce [example.json](example.json). [check.mjs](check.mjs) intercepts the external navigation before contact with Discord. No live collector or account flow exists here.
