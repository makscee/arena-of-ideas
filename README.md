# Arena of Ideas (v6)

A fresh, intentional, card-first rebuild of **Arena of Ideas** in [Bevy](https://bevy.org).

Previous milestones are preserved in git history:
- `v4-final` — Rust / Bevy / SpacetimeDB
- `v5-final` — TypeScript / web-first battle kernel & mobile client

## The tabletop

Build a 3×3 formation, stack three copies for a Golden card and face the opposing board in mirrored reveal order. Press **H** for the guide, glossary, settings and a practice battle that leaves the run untouched.

## Run

> **Build host (R6):** Always run Rust / Bevy builds and tests on **`m4`** (`ssh m4`), never on `m1`.

```sh
CARGO_TARGET_DIR=~/Work/cache/arena-target cargo run
```

For faster incremental rebuilds while iterating on Rust code, add `--features fast-dev`.

## Card Codex

Press **B** or choose **Codex** in the shop. The Codex opens on playable cards. Press **/** to search by name or rule. The design gallery also includes cards outside the playable pool.

Click a print to zoom, then move across it to tilt the portrait. Click the exposed rear card or press **G** to swap Base and Golden. Use **←** and **→** to browse and **Esc** to return. You can also right-click an offer or owned card, or click a revealed battle card.

## Controls

- Select an offer to preview placements or drag it to the board. Right-click for details. **R** rerolls, **Shift+F** freezes the shop and **C** previews the Champion.
- **Enter** starts a battle. **Space** pauses or resumes. **→** advances one effect and **←** returns to the preceding snapshot. **S** changes speed and **K** skips to the result.
- Hold **R** or **Tab** during battle to recall both starting formations. **L** opens the history. Select a number to jump or a row for details.
- **F9** opens the portrait forge. **F12** saves a screenshot.

## Playback checks

On m4, run the workspace tests and capture a staged exchange in a temporary directory.

```sh
cargo test --workspace
shots=$(mktemp -d)
cargo run --bin arena-of-ideas -- --action-walk "$shots"
# expect action_walk_ok and numbered exchange frames alongside guide, placement and verdict captures
```
