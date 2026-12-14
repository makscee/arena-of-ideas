# Arena of Ideas (v6)

An eight-round card game built in [Bevy](https://bevy.org). The 4×3 board is the only playable mode.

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

For a winnable opening, run `cargo run --bin arena-of-ideas -- --seed 610082`. Put Well at A2 pointing right and Bolt at B2. Infuse Bolt into Well to win 3–1. Try Scout at A2 pointing right and Bolt at B2 without Infuse for a 4–1 win.

### Learn how Shield works

The walkthrough uses a forced first loss. You keep your cards and go on to shop two.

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

## Portrait Forge

Run `cargo run --bin portrait_forge` to edit portrait recipes independently. Press **Z** to preview a 3D card and **Esc** to return. Save edits before closing the editor with **Esc**.

The online service and [campaign simulations](CAMPAIGN.md) still use the earlier grid data model. Their results describe that ruleset. Use `chain_sim` for current [balance experiments](DESIGN.md#comparing-pilots).
