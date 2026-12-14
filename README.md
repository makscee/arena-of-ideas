# Arena of Ideas (v6)

A fresh, intentional, card-first rebuild of **Arena of Ideas** in [Bevy](https://bevy.org).

Previous milestones are preserved in git history:
- `v4-final` — Rust / Bevy / SpacetimeDB
- `v5-final` — TypeScript / web-first battle kernel & mobile client

## The tabletop

Build a route across a 4×3 board. Buy up to two cards from six with your first 6 gold. Save any unspent gold for the next shop. Each card points to the next square. Your first chain enters at A2 from the left. D1 opens in round 3 and D3 in round 5. Try to win the eighth fight against the Champion. The other seven fights count toward your record, and you always play all eight.

## Run

> **Build host (R6):** Always run Rust / Bevy builds and tests on **`m4`** (`ssh m4`), never on `m1`.

```sh
CARGO_TARGET_DIR=~/Work/cache/arena-target cargo run
```

For faster incremental rebuilds while iterating on Rust code, add `--features fast-dev`.

## Try a chain

```sh
cargo run --bin arena-of-ideas -- --seed 28
```

1. Press **P** to see the Champion, then **Esc**. Your next ordinary rival stays hidden.
2. Select Well and click A2, or drag it there. Choose **→** and press **Enter** to buy. Put Bolt at B2. Press **I**, pick Well then Bolt and compare with **R**. Well first gives 2 Mana and Bolt spends 1 for 3 damage. Reversing leaves A2 empty, so neither effect fires. Move that reversed fusion to A2 and Bolt skips before Well leaves 2 Mana.
3. Cancel, then Infuse Bolt into Well. Confirm to free B2. **U** undoes a shop action until you fight. Click an owned card and another square to move or swap.
4. Fight. **Space** pauses. Step through Oak blocking all 3 damage and Scout scoring 1. Review the same battle or continue with 6 gold and your V2 fusion.

Use **G** for the guide, **C** for the searchable Codex and Practice to try changes on a copy. [Read the rules](balance/pool/rules.md) or [compare builds](balance/pool/README.md). Replay Seed repeats the offers and rivals. New Run rolls another seed. [Compare the live pilots and their playtest results](DESIGN.md#round-four-passed-narrowly).

### Reproduce a session

```sh
d=$(mktemp -d)
cargo run --bin arena-of-ideas -- --chain-walk "$d/shots" | tee "$d/walk.log"
cargo run --bin arena-of-ideas -- --replay-log "$(awk '/^Playtest log:/{print $3}' "$d/walk.log")"
```

Use the printed temporary log with the same build. Replay checks accepted commands and timeline checksums. The walk uses seed 28. The optional `--chains` flag still works.

## Legacy 3×3 tabletop

Run `cargo run --bin arena-of-ideas -- --legacy` for the previous formation game, Golden cards and F9 Forge. The remaining controls and campaign experiments apply to this mode. Its six capture commands still select it automatically.

### Local campaigns

Choose **8, 10 or 12** in the opening shop before buying. The default is 10. New runs draw fresh seeds. Use Replay seed to try another approach to the same start. To reproduce a particular game, run `cargo run --bin arena-of-ideas -- --legacy --seed 197 --rounds 10`. The online pool stays at eight rounds.

Scout the Champion before committing to a build. Point at a destination with a purchase selected to preview replacement and net cost. Drop on an occupied space to sell and replace in one move, or onto a matching card to stack. Undo reverses the replacement. Battle highlight pauses on a decisive event.

Tier IV opens in round 7 with two distinct offers, then at least one per fresh shop while stock and unfrozen slots allow. Paid rerolls have ordinary odds. The playable versions of Guardian Angel, Ragnarok, Death Choir, Eternal Spring and Time Spiral use the tabletop reveal rules. See the in-play Codex for their effects and Golden upgrades.

### Comparing campaign lengths

Reproduce the [campaign report](CAMPAIGN.md) on the build host with Python 3 and Rust.

```sh
cargo test --workspace
cargo run --bin arena_sim -- --campaign 600 7 > run-7.csv
cargo run --bin arena_sim -- --campaign 600 8 > run-8.csv
python3 scripts/campaign_report.py run-7.csv run-8.csv > CAMPAIGN.md
```

The last argument sets the unlock round for the experiment. Each file covers seeds 1–600 across six strategies and three lengths. Bots can reposition, sell and reroll. They play without a bench or freezing and can scout the Champion. The Champion scales with length, so these compare complete routes. Consecutive rows record visits, including retries. Reach and clear use all starts, counting each campaign once. Other Champion metrics use the first visit only. Golden IV means at least one Golden Tier IV on that board. Each named card counts once per entrant, so field rates overlap. A roster change means IDs or Golden status changed, excluding movement and progress to a second copy. Skipping the shop keeps the incoming formation against the identical opponent. A changed win/draw/loss can be good or bad. Intervals use a normal approximation with a cluster-robust standard error across seeds.

Ten rounds gives four Tier IV shops and keeps more final shops active than twelve. Twelve gives more time for Golden upgrades. Opening losses cost a heart in roughly one in six trials. PoisonControl leads ShieldAegis by 14 points in default clears. These bot associations may reflect purchase policy and survivor selection. They do not measure enjoyment or isolate a card's strength.

### Card Codex

Press **B** or choose **Codex** in the shop. The Codex opens on playable cards. Press **/** to search by name or rule. The design gallery also includes cards outside the playable pool.

Click a print to zoom, then move across it to tilt the portrait. Click the exposed rear card or press **G** to swap Base and Golden. Use **←** and **→** to browse and **Esc** to return. You can also right-click an offer or owned card, or click a revealed battle card.

### Controls

- Select an offer to preview placements or drag it to the board. Right-click for details. **R** rerolls, **Shift+F** freezes the shop and **C** previews the Champion.
- **Enter** starts a battle. **Space** pauses or resumes. **→** advances one effect and **←** returns to the preceding snapshot. **S** changes speed and **K** skips to the result.
- Hold **R** or **Tab** during battle to recall both starting formations. **L** opens the history. Select a number to jump or a row for details.
- **F9** opens the portrait forge. **F12** saves a screenshot.

### Playback checks

On m4, run the workspace tests and capture a staged exchange in a temporary directory.

```sh
cargo test --workspace
shots=$(mktemp -d)
cargo run --bin arena-of-ideas -- --action-walk "$shots"
# expect action_walk_ok and numbered exchange frames alongside guide, placement and verdict captures
```
