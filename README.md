# Arena of Ideas (v6)

A fresh, intentional, card-first rebuild of **Arena of Ideas** in [Bevy](https://bevy.org).

Previous milestones are preserved in git history:
- `v4-final` — Rust / Bevy / SpacetimeDB
- `v5-final` — TypeScript / web-first battle kernel & mobile client

## Milestone 1: The 5-Lane Tabletop

A 16:9 walnut table with 5 lanes per side: set your lanes in prep, then watch the fight play out beat by beat. Cards and the battle engine are placeholders for now (see [DESIGN.md](DESIGN.md), *What is live*).

## Run

> **Build host (R6):** Always run Rust / Bevy builds and tests on **`m4`** (`ssh m4`), never on `m1`.

```sh
CARGO_TARGET_DIR=~/Work/cache/arena-target cargo run
```

For faster incremental rebuilds while iterating on Rust code, add `--features fast-dev`.

## Card Codex

Press **B** or choose **Codex** in the shop. **Collection** shows the 50 approved designs and Skeleton. **In play** shows the current 27 playable cards and Skeleton with their battle text. The [web codex](https://arena.makscee.ru/codex/) has the same two views.

Click a print to zoom, then move across it to tilt the portrait. Click the exposed rear card or press **G** to swap Base and Golden. Use **←** and **→** to browse and **Esc** to return. You can also right-click an offer or owned card, or click a revealed battle card.

## Controls

- **Drag** a card from the tray (between the rows) into one of your lanes; drop on a filled lane to swap, anywhere else to send it back
- **Fight** or **Space** starts the battle; **Space** pauses, **→** steps one beat, **1×/2× Speed** in the dock
- **Reset** or **R** returns to prep with your lineup intact
- **Click** a card to inspect it up close; **Click** again or **Esc** to put it back
- **Edit** any file in `assets/shaders/portraits/*.wgsl` while the app is open to see the portrait hot-reload live
- **F12** saves a screenshot

Scripted captures (no mouse needed): `cargo run -- --screenshot out.png [--walk N] [--reset] [--drag hold|swap|inspect]`.
