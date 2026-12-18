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
