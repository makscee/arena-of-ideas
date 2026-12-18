# Visual Lab

Choose **Visual lab** in the sandbox or press **F4**. Left and Right keep
independent expression drafts while the app runs. **Duel** or **F4** restores
the battle. Copy any expression you want to keep before quitting.

1. Choose **Circle**, click its name, then **Wrap → Translate**. Wrap the first
   zero in **sin**, replace its argument with **Time**, and wrap **sin** in
   **Multiply**. Drag the multiplier horizontally. Shift slows it down and
   Command speeds it up.
2. Wrap **Translate** in **Repeat**. Replace the second coordinate with
   **Index**. Use **Add → Rect** on Repeat. Copies share an orientation and
   Index starts at zero. One translation unit is 28 drawing points.
3. **Example** loads the version with a phase offset. Hover over **sin** to
   inspect the result for each copy. Click its opening parenthesis to fold it.
   Click the folded name to reopen. Turn on Hints and click through the
   arguments. The labels stay visible. Hover over vec2 for live coordinate
   pairs by copy. Drag a value across the next argument and back. The text
   stays unselected and one Undo restores the previous value.
4. Click Circle, type `rc` and press Enter. Rect replaces Circle. The picker opens beside the selection. Arrow keys
   navigate suggestions, Escape dismisses them and Tab selects the next
   numeric literal. Undo returns to earlier drafts. An unfinished expression
   leaves the last successful drawing on screen.

### Hero gallery and original units

Click **Gallery** in Visual Lab (or press **G** from the sandbox) to browse all
101 original 2024 heroes live in a scrollable grid, each rendered in its 2024
rarity circle with lower-left power (`#FBC02D`) and lower-right health
(`#FF3D00`) badges. Filter by hero name, house, rarity, or edited status, pause
or play animations in sync, and click any hero tile (or press Enter after
searching) to open it in the expression editor. Edits persist per hero in memory
while the app runs, update the hero's live gallery tile, and can be restored to
the original 2024 source with **Reset**.

For keyboard-only switching inside the editor, open **Units**, type part of a
name, move with ↑ or ↓ and press Enter, or click a row. The selected name
becomes the menu button. Selecting a unit replaces the active draft and owner in
one undoable step. Loading an original from **Units** starts from its source.

The current set covers all 101 originals from Arena 1.8.2 (`aaa319acf`).
Try Guardian for moving circles, Hand for rotation and offset, Bolla for
overlapping transparent fills, Balista and Plague_Doctor for linear and
radial gradients, Distractor and Harbinger for layered visuals, Absolver
and Addict for 2024 simplex FBM noise, Virus and Rat for seeded variation,
and Cursed, Hag or Syren for cubic Bezier curves.
`Disk`, `Rectangle`, `Square`, `Shift` and `Polar` use the original units
(one contact radius). Polar takes an angle in radians and a distance.
`Stroke` and `Fill` retain mesh padding and per-copy opacity.
`LinearGradient` and `RadialGradient` mix `UnitColor` and `Rgba(r, g, b, a)`
stops in linear color space, `Fbm` applies the original `noisy_bevy`
simplex warp inside the unwarped mesh clip, `Curve` draws the original
30-segment Bezier ribbon, and `even`, `eq`, `If`, `floor` and `rand`
cover the remaining 2024 math and seeded variation expressions.

### Rose and Fighter from 2024

Select **Rose** to load [the editable expression](game/assets/visuals/rose.expr)
on the selected side. Undo restores the previous draft. Pause and seek to
zero to see all seven outlines coincide. Near 1.57 seconds the last copy
turns 0.6 radians. Drag the 0.1 in the angle to change the spread, or the
7 in Repeat to change the number of copies. Undo each change.

The source is the 2024 `assets/ron/heroes/rose.unit.ron` representation.
`Square(1.13)` uses its full side length in contact radii. `Outline` uses
the original line thickness and zero-padding clip from `sdf_shape.wgsl`.
`Rotate` takes radians and `Time` supplies playhead seconds.

Select **Fighter** to load [its expression](game/assets/visuals/fighter.expr).
The seven squares follow the offsets from `assets/ron/heroes/fighter.unit.ron`.
The two coordinates expand the original unit vector into cosine and sine.
Dividing by 0.28 converts contact radii to Translate units.

`Color(shape, UnitColor)` reads the current owner's color. Hover over
`UnitColor` to see its hex value. Copy Rose's text, load Fighter, select
all and paste. The squares now rotate in Fighter's Warriors color (#B86125).
Undo twice to restore Rose with her Druids color (#EF6C00). These values
come from `assets/ron/houses/warriors.house.ron` and `druids.house.ron`.
Clear and Example reset the owner to the selected side's default unit.

### Keyboard walkthrough

Press **F4** in the sandbox to open the expression editor and focus the
source. F4 returns to the sandbox. With an empty draft, type `cir` and
press Enter. Use **Cmd+Enter** (Ctrl+Enter on Linux and Windows) or **F6** at the caret to open actions. Press
the same shortcut again to move outward one expression at a time.

1. Choose Wrap with ↓ and Enter. Type `tr` and press Enter for Translate.
2. On the selected x value use F6, W, `sin`, Enter. Type `tm` and Enter to
   put Time in the new argument.
3. Press F6 twice to reach sin, then W, `mul`, Enter. Expect `2.0 * sin(Time)`.
4. Press F6 three times to reach Translate, then W, `rpt`, Enter.
   Tab from the amplitude to y. Type `idx` and Enter.
5. Press F6 three times to reach Repeat. Use A, `rc`, Enter to add Rect.
   The three copies move together at different heights.

In the keyboard action menu R replaces, W wraps and A adds a shape.
Up and down navigate, Enter accepts, and Escape returns to the source.
Clicking a token still lets you type over it immediately.

### Reproducing the import

With repository history available, run `python3 game/import_visuals.py`.
It reads the original hero and house files from Arena 1.8.2 at commit
`aaa319acf`, compares the generated files, and reports the first unsupported
feature for every skipped unit. No game installation or checkout switch is needed.
Use `--write` to regenerate the catalog and supported expressions. This
overwrites generated files. The two initial ports, Rose and Fighter, keep
their existing source. Run `cargo test --locked -p arena` to exercise the
picker, owner changes, undo, compilation before and after formatting,
and `naga` WGSL validation across all 101 units.
