# Battle clips and presentation config

Two JSON files define battle animation and presentation, embedded identically in
desktop and WebGL2 builds:

- `death.json` — normalized tracks for the rebuild's ember-dissolve death animation
  (recoil, scale, dissolve, alpha, stat fade, stretch, rotation). Stretches with
  **Tune → Strike → Death**, and applies uniformly to **both front and reserve**
  casualties when they die.
- `battle.json` — live-tunable battle choreography & VFX parameters:
  - `wave`: `cast_lead`, `travel`, `impact_hold`, `after_death_gap`,
    `recoil_before_waves`, `compaction`
  - `curves`: 2024 GPU `curve.wgsl` Bezier arch, thickness, white core ratio,
    smoothstep `aa`, and post-impact tail wipe for Magic Missile, Status, and
    Strike Damage
  - `units`: 2024 `pain.vfx` duration/scale/flash, `pleasure.vfx` self-buff ring,
    cast pulse, dying-breath alpha, and `status.rep.ron` concentric status rings
  - `text`: 2024 `TextColumn` lifetime, fade-in/out, dead-unit alpha, and font scale

On native desktop, editing `game/assets/animations/battle.json` hot-reloads live
without recompiling. You can also tune every parameter in **Tune → Director** and
click **Copy JSON** to save it back.

See [BATTLE_TOOLING.md](../../../BATTLE_TOOLING.md) for the full iteration workflow,
CLI invariant checker, and automated beat filmstrip generator.
