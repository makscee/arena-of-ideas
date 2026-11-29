# Arena of Ideas (v6)

A fresh, intentional, card-first rebuild of **Arena of Ideas** in [Bevy](https://bevy.org).

Previous milestones are preserved in git history:
- `v4-final` — Rust / Bevy / SpacetimeDB
- `v5-final` — TypeScript / web-first battle kernel & mobile client

## Milestone 0: The Card Table

Before building a battle loop or meta-systems, v6 starts by settling the **Unit Card** itself as a tactile, collectible physical artifact with a live hot-reloading WGSL shader portrait.

See [DESIGN.md](DESIGN.md) for the settled card specification.

## Run

> **Build host (R6):** Always run Rust / Bevy builds and tests on **`m4`** (`ssh m4`), never on `m1`.

```sh
cargo run
```

For faster incremental rebuilds while iterating on Rust code:

```sh
cargo run --features fast-dev
```

## Controls

- **Hover** a card to tilt it in 3D and wake up its portrait shader
- **Drag** a card to pick it up and move it around the desk
- **Click** a card (or press **1–6**) to inspect it up close; **Click** empty desk or **Esc** to return
- **Edit** any file in `assets/shaders/portraits/*.wgsl` while the app is open to see the portrait hot-reload live
