# Verify a release candidate against the native engine

From the repository root, run these checks on the two artifacts being considered for release. They use the existing Playwright setup, Chromium and Cargo. The host argument is the directory containing the split site. The other argument is a self-contained HTML file.

```sh
export PLAYWRIGHT=/tmp/a188/node_modules/playwright
node alchemy/second-playtest/walk.mjs alchemy/out/host --gallery
node alchemy/second-playtest/walk.mjs target/second-playtest/site/second-90/out/play.html --gallery --touch
```

The first command uses a desktop mouse. The second uses Chromium's touch emulation with an 844 × 390 viewport at device pixel ratio 3. Add `--short` to stop after the third fight. Omit `--gallery` only when testing an early build that lacks the embedded gallery. The v1/v2 entry point remains `alchemy/first-pool/walk.sh`.

Each invocation prints a new directory under `target/second/walk`. Set `WALK_OUTPUT` to change the parent directory. The script reads the content and tower from the supplied artifact, runs `pool_walk` on those exact bytes and opens the artifact at the selected seed. The test clock is held while real pointer events go through the stage. Before fusion it closes the page and opens a fresh page with the game's own saved checkpoint. Persistent storage across ordinary visits has separate checks in `isolation.mjs`.

## Review the evidence

1. Check `report.json` for `complete`, the build identifier, fingerprint, seed, gold before and after each action, and battle event count. Compare the desktop and touch fingerprints, seeds and event counts for the same release. `native.json` holds the reference run and every fight. The script compares the entire saved run after each action and the complete event trace of each fight.
2. Open `buy-1.png`, `second-shop.png` and `stack.png`. Three highlighted coins should leave two, the next shop should show six, and stacking should cost two. The walk attempts a fusion before the second hero fights and checks that the saved run stays unchanged.
3. Compare `resumed.png`, `fusion.png`, `placement.png` and `inspection.png`. The two heroes have now both fought. The player chooses the other trigger, moves an ability under its parent and seals the fusion. The placement and inspection cards must both identify the final recipient of Same and its side. Their JSON files include all rendered text and layout diagnostics.
4. Check the target and arithmetic in `report.json` under `chain` against `native.json`. The test checks the actual hit recipient and propagated value. Inspect `battle.png` and, when available, `battle-card.png`. The latter samples the paused film near the activation. Animation may combine several events in one step. The actual sample time is `filmTime`.
5. With `--gallery`, review `audio.png` and `gallery.png`. The game must resume with the same save and the gallery must carry the same roster. A failed walk leaves the last completed actions in `report.json` and attempts to save `failure.png`.

The native search deliberately chooses a seed that demonstrates a legal stack, an earned fusion and a working inherited target. Its success establishes reproducibility for that route. Use the separate blind shopping study to estimate how often people can find it.
