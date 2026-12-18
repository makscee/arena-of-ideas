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
