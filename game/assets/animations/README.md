# Battle clips

Edit the JSON and rebuild the game. The desktop and web builds embed the same
clip. Each track interpolates from `from` to `to` over a fraction of the
clip. Tracks run together. The default start is 0, duration is 1 and easing
is linear. Values hold before and after the active interval. Use a positive
duration. Fixed easing names come from `Ease` in playback.rs. `Recoil` uses
the curve selected in Tune.

For example, the death clip's stat opacity holds at 1 for the first 30%,
fades for 42%, then holds at 0. The whole clip stretches with Tune → Death.
The renderer samples the pose at the current time, including on backward
seeks. The exchange still schedules sound, the reserve's step and combat
events. The shader draws the embers from the dissolve track.

## Hit and ability effects

The six tracks in `impact.json` share a normalized clock. Their source is Arena 1.8.2 at `aaa319acf`, under
`assets/ron/vfxs/{damage,pain,apply_status,magic_missile}.vfx.ron`.
The original missile object lived longer, but its width reaches zero at
0.30 seconds. Keep that timing for the damage flash. For abilities the
same envelope plays over 0.65 s, including the white core and taper.
The renderer samples the cubic and moving taper from
`src/components/material/mod.rs` in screen space, using the current unit
radius. Self effects use local text without a path. Unlike the 2024 action
queue, every cast in a wave starts on the same frame.
