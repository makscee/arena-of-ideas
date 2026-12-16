# Visual lab · the expression is the editor

Keep both units in the live preview. Show one indented expression for the selected
side. A name owns everything indented beneath it. Click it and the matching branch
lights up, including repeated copies. Unrelated parts dim. The only tools shown
are the ones that fit here. No separate layer list, style controls, sliders or
text editor. In a duel, Left and Right live in the header. Tapping the preview
only dismisses the menu.

## Try it without typing

Use the abstract example with Orbit, Sparks and Halo. Keep Jelly, Ember, Bloom and
Marks available through the same picker.

Click Orbit → Source. Follow Repeat and go back. Expand this call replaces Orbit
in the expression with Repeat → Move → Turn → Tile. The image stays identical.
Drag 9 to 7, or tap 9 and press − twice. Choose Repeat → Save as…, tap count,
accept Orbit2. Only that branch becomes Orbit2(7). Undo brings the parts back and
keeps Orbit2 in the library. Redo. Choose Orbit2 → Wrap → Spin → Use. Choose Join
→ Add → Ring → Use. Replace Orbit2 with Orbit to recover the original nine bars.
No shared definition was touched.

## One menu

- **Wrap** feeds this part into a function. Spin around a group moves it together.
  Spin before Repeat turns each copy. An outer colour overrides inner colours
  until removed. **Swap wrapper** trades the outer operation while keeping the
  inside. **Unwrap** keeps its input, including the original number of a formula.
  On other expressions **Replace** changes the whole selected branch.
- **Add** draws both. Insert just after the selected sibling, append to a selected
  Join, or create a pair inside the enclosing operation. On numbers it adds
  values. Removing from a pair leaves the other part. After Use, Expand or Save
  the menu closes. A quiet line marks the changed branch until you tap the preview
  or choose a new target. For Add it marks the new part. For several compatible
  input slots the preview shows which slot receives the selection and lets you
  change it. Other inputs have defaults. Hide invalid choices. A full group can
  nest. Explain actual renderer limits in place.
- **Pick** by tapping any thumbnail. See the candidate in the full composition,
  switch as often as you like and press **Use** once. Back, Close, Escape or
  touching empty preview space discards the preview. No hover-only controls. If
  the result would be invisible, e.g. identical overlapping discs, show the
  proposed addition offset with an explicit editable Move. If Spin leaves a circle
  unchanged, show its axis in the preview and say so. No invisible auto-styling.
- **Numbers** own the whole gesture. Release under 4 px opens options. Vertical
  touch motion scrolls. Horizontal movement captures the scrub, hides the menu and
  shows the value above the pointer. A drag never selects text or opens a menu, even
  when it returns to the starting point. Shift for fine steps. Pull away vertically by 64
  px and release to cancel, or Escape. Interrupted gestures revert. One drag makes
  one Undo. Use the same typed range and step for tap, keypad and drag. Repeated +
  and − taps keep the sheet open. Counts are integers 1–24. The keypad shows the
  range and explains invalid input without changing the last good value. The game
  sends values to existing shader uniforms without rebuilding.
- **Depth** stays optional. A chevron beside a nested branch folds its display
  only. When the expression gets too deep to read, show the selected branch with
  its parent trail above. Tap an ancestor to zoom out. This is view state. Saving
  makes a function.

## Reuse without surprises

Source follows definitions read-only, one click per level with Back. Violet links
are recipes. Mint primitives end in a signature, explanation and example. Expand
substitutes one call in place with actual arguments, including formulas. Nested
calls remain named. Undo restores the link. Respect captured time and repeat index
scopes. Repeated occurrences of a supplied expression become separate local
copies. References to named functions retain their identity.

Save as… on any part opens a miniature of that branch. Tap values to expose them
as inputs. Tap a whole child to expose a shape input instead of its descendants.
External bindings become required inputs automatically. The signature updates
live. Accept a free suggested name with one click. The new call replaces the
branch with no visual change. Undo reverses that replacement without deleting a
saved asset.

A deliberate shared change lives behind Source → Edit definition. Bind the draft
preview to this call’s arguments, or defaults from the library. Show affected
uses, including nested uses, and offer Apply to N uses or Save as new here. Added
optional inputs use defaults on existing calls. Require Save as new if a change
breaks an input or a dependent. Cancel leaves all uses untouched. A compatible
change commits atomically and can be undone. Local expansion is always independent
of that flow.

## Scaling without more permanent controls

One picker for Add, Wrap and Replace, filtered by input and output. Shape, Number
and functions accepting a shape or number share a catalogue with signatures,
defaults, ranges and help. An exposed input inherits its original bounds, unit and
step. If multiple uses conflict, keep them separate. Choose a recent thumbnail
immediately or browse Mine, Shapes, Motion, Materials and Math. Mine starts with
Used here and recent items by type. Browse the rest by collection or name, with
optional search. A shape shows itself, a modifier acts on a standard asymmetric
mark, and math shows a small graph. Only render visible previews. Cache by
revision, dependencies and defaults. Library items offer Source before insertion,
with Rename, Duplicate and Delete there. Referenced items show their uses instead
of Delete. Delete hides an unused item and offers Undo. Retain the definition and
its dependencies while a composition, saved function or history entry refers to
it, including Redo. Restoring a historical call restores access to its definition.

User functions are expressions of other functions. The current game compiles the
composition into WGSL. A function need not own a shader. Engine primitives can
supply shader operations through the same signature. Future validated shader
primitives enter the same library. Keep shader implementation in the engine.
Stable IDs and revisioned dependencies preserve renames. Validate cycles, types
and rendering cost before replacing the last working picture. A future personal
library persists locally. In stage 2, saved functions last for the session.

## Check in the game

Use the real Bevy renderer on desktop and WebGL2. Verify each operation on
the selected branch, a sibling and the other unit. Compare the picture before
and after expansion, extraction and Undo at the same animation time. A local
edit must leave other calls intact. Test a shared edit separately.

Try a flat tile beside a glowing diamond, then add a ring and a disc. Keep
each part independently selectable. Keep flat geometry still and unlit,
preserve smooth glow through empty space and let a unit have zero or more
eyes. Check a narrow viewport and a mouse drag across neighbouring numbers.
Repeat the duel in [the mission walk](DESIGN.md).
