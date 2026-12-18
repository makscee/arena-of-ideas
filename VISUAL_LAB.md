# Visual lab · edit the code you see

Keep both units in the live drawing. Left and Right choose the source. Use one
always-editable expression with one contextual strip underneath. Type, paste,
select and copy plain text. Click to build without knowing the syntax. Both
paths edit the same document. No mode switch.

## Try it in the game

Start with an abstract mark on the left and Jelly on the right. Include these
calls in the catalogue and keep Ember, Bloom and Marks available.

```text
Join(
  Orbit(9, 84),
  Sparks(9),
  Halo(38 + 8 * sin(3.0 * t))
)
```

- Click sin to see its value and what it does to the radius. Drag 3.0 across
  neighbouring labels and down by 100 px. Type 7. The 7 replaces the changed
  number. Undo twice to recover the original. Paste
  `Turn(30 * sin(3.0 * t), Tile(90, 12))`. The rectangle turns. Remove the last
  parenthesis and repair it. The drawing survives the unfinished edit.
- Reset. Click Orbit → Replace → Rosette → Halo → Rosette → Back.
  Rosette(9, 84) stays in the code and its menu opens. Undo once for Orbit.
  Repeat with Cancel. Orbit returns immediately and Redo still restores Rosette.
- Click Orbit → Source. Follow Repeat and go back. Expand opens only this call
  into Repeat → Move → Turn → Tile. The image stays identical. Tap 9, then −
  twice. Save Repeat as Orbit2 exposing count. Only this branch becomes
  Orbit2(7). Undo returns the parts and keeps the asset. Redo. Wrap Orbit2
  in Spin and Add a Ring to Join. Only the seven bars turn. The original Orbit
  still defaults to nine. Replacing Orbit2 with Orbit carries over seven.
- Click Sparks → Wrap. Preview each of the five named colours and custom
  RGB. All nine diamonds stay visible. Use Coral. Check the rendered colour,
  Undo, then use the handle to move Sparks before Orbit.

## One source document

Preserve the exact text of each draft alongside its last valid tree, source
spans, stable function IDs and uniform bindings. Print legacy trees once.
Parse the catalogue's public argument order and units. For example, Tile takes
full sizes in drawing points. Resolve calls before lowering them to the
renderer. Support sin, cos, t, i, ordinary + - * /, unary signs, parentheses
and existing aliases including Time() and Sine. Time is in seconds. The
zero-based i belongs to the nearest repeat or fan. Preserve formula syntax,
spacing, signs and line breaks in untouched text.

Use the same commands and history on desktop and WebGL2. Check selection,
IME, clipboard, keyboard shortcuts, scrolling and scrubbing in the actual game
early. On desktop use the laid-out text for token hits. In a browser keep the
text input and syntax display aligned through wrapping and scroll. Isolate
editor input from duel shortcuts. Keep drafts on side switches.

Format explicitly. Indent nested calls and align closing parentheses. Keep
short calls on one line. Wrap at commas or operators with a continuation indent.
Mark the active span and both matching delimiters, including during keyboard
navigation. Tab indents or accepts a highlighted completion. Enter inherits
indentation. Keep the caret by the same token through Format. Preserve folding
and navigation for deep expressions as view state. Structural edits highlight
the changed branch without selecting text for overwrite.

On incomplete input keep the exact draft, caret and last good drawing. Disable
structural actions on stale spans. Keep a tolerant argument hint and offer
compatible completions. After a short pause mark the first fault or unmatched
opener and show the error inside the strip without shifting the drawing.
Restoring valid code is undoable. Ignore obsolete shader builds. Change
numeric literals through uniforms without recompiling. Group typing runs,
numeric gestures and structural edits into separate Undo steps.

## Inspect and edit

Click a function to place the caret and see its signature, description,
result and actions together. Typing immediately edits the source and dismisses
actions. F6 or Cmd/Ctrl+. reaches the actions. Escape returns focus to text.
Mint names are primitives. Underlined violet names are compositions, including
the ones shipped with the game. Keep these distinctions in the code, source
view and picker.

Dim unrelated branches and highlight the selected copies during inspection.
Keep that focus until another selection, ×, Escape or a tap in the drawing.
Return to full contrast for editing, scrubbing, preview or commit. Keep the
stage pinned. Show an isolated swatch for a shape. For a formula show the
live value, enclosing argument and unit, including during tuning. Show a
two-second sampled trace and approximate range using enough decimals to
distinguish the endpoints. Suppress misleading traces for fast motion.
Pause freezes drawing and values together. Drag the clock to seek, tap to
restart. For i-dependent results let the user step through copies and mark
the selected index. A transient domain error marks and skips the affected
part while time and the other parts continue. Resume when valid.

Keep action positions fixed. Reserve space for the description. Leave
unavailable slots empty. Keep the number buttons still when a trace appears.

| Row | First | Second | Third |
| --- | --- | --- | --- |
| Edit | Wrap | Replace | Add |
| Reuse | Source | Expand | Save as… |
| Part | Unwrap | Remove | Type on touch |

For literals put −, +, Fine on touch and Type value above edit actions.
A number can use + Sine or a formula picker when its constraints allow it.
On phones keep the side selectors, Undo, Redo and Duel accessible. Put Format,
Reset and help in overflow. A first tap inspects without raising a hidden
keyboard. A second tap, ordinary text or Type summons it. With the keyboard
open, compact the drawing and show the active line above a signature and result.

## Replace in place

A tap immediately changes the code and drawing. **Back keeps the latest
replacement and opens its function menu.** Put **Cancel** next to Back.
Cancel or Escape restores the original text, caret, scroll and prior undo/redo
history. Clicking elsewhere or editing keeps the replacement. No Use button.
Compare candidates against the original call so trying a shorter signature
never loses inputs for a later choice. A visit with no change adds no history.
All choices in a visit make one undoable edit. Subsequent typing is a new edit.

Filter to the output type required here. Rank exact input matches first, then
calls accepting all arguments with different names, then partial matches, then
other valid results. Within groups prefer more matching names and fewer changes.
Treat saved and built-in calls alike. Keep the list in place while comparing.
Match compatible names first, preserve as many legal arguments as possible,
then prefer the same position. Use an input only once. Check whole counts,
ranges and types. Preserve nested shapes, formulas and their grouping. Only
replace the function name for identical signatures. Fill missing slots from
defaults. Show what is kept, remapped, added or dropped. Validate before
changing the source. Never silently clamp inputs to force a match.

- sin → cos keeps `3.0 * t`. Halo → Ring keeps the radius formula and
  supplies width 4. Rosette is a composition with Orbit's count and radius
  inputs, for example `Repeat(count, Move(radius, 0, Diamond(48, 23)))`.
- Spin → Turn keeps the speed value as angle when legal and keeps the
  nested shape. A negative angle cannot become a negative Repeat count.
  `Tile(50, 9)` can become `Orbit(9, 50)` by assigning the legal count first.

## Other operations

Wrap feeds this branch into a compatible function. Unwrap keeps the input.
Preview Wrap and Add in context before Use. Back or Escape discards these
uncommitted previews. Offer compatible slots when several fit. Keep Gold, Mint,
Coral, Rose, White and custom Color together with swatches. An outer colour
overrides inner colours until removed. Offset inserts Move(x, y, part).

Add draws both. Insert after a sibling, append to Join or make a pair within
the enclosing operation. Removing from a pair leaves the other part. Offset
overlapping additions with an explicit editable Move. Show a rotation axis
when a symmetric shape looks unchanged. Mark the new part after insertion.

Only the active call's gutter handle starts reordering within Join. Drag it to
labelled valid insertion lines. Distinguish duplicate names by ordinal.
Allow a margin past the gutter and scroll near the edge. Release off a target
to leave the code unchanged. Tap the handle or press Enter on it for the same
positions, including when lines coincide. No duplicate Move action.

## Numbers

A tap selects the literal for overtyping and opens the stepper. Give small
touch targets about 14 px of tolerance, choosing the nearest token. A vertical
swipe scrolls before capture. Latch a horizontal drag after 4 px. Ignore
vertical drift from then on. Show the value above the pointer, clamp to bounds
and keep the last valid edit. Never select adjacent text. Returning to the start
opens nothing. Escape or interruption restores the starting value.

Shift-drag selects text. Alt/Option refines future increments without jumping.
The touch Fine toggle gives tenths of a step for taps and scrubs. Hide it for
integer counts (1–24). Keep the stepper open for repeated taps. Share bounds
and steps with keypad entry and explain invalid values. After stepping or
scrubbing focus the new literal and select it for typing without raising the
touch keyboard.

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

## Expression prototype

From Visual lab choose **Expression prototype**. This experiment has a
separate scratch expression for the current session. **‹ Visual Lab** restores
the regular drawing. Copy the expression before quitting if you want to keep it.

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

### Keyboard walkthrough

Press **F4** in the sandbox to open the expression editor and focus the
source. F4 returns to the sandbox. With an empty draft, type `cir` and
press Enter. Use **F6** or **Cmd+.** at the caret to open actions. Press
F6 again to move outward one expression at a time.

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
