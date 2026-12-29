# Which trigger would you keep?

These examples let a player try a narrow question in the actual game. Can
moving two allies change which trigger you should keep on a third unit?

For frequency estimates use [SWAPS.md](SWAPS.md). This search deliberately
looks for unusually strong examples. Many states in one climb are similar.
The count of configurations includes those repeats and is not a sample size
for statistical inference.

## Choose a saved shop

1. Save visible states from the candidate climb with `casebook trace`. Every
   saved opponent must be empty. Use floors 3–9 with four or more units on
   the board. Consider every legal directed fusion on the active row where
   both units have fought and the trigger names differ.
2. Run the game's actual fusion, optional trigger switch and seal commands.
   Discard cases where automatic wiring or anything besides the trigger
   differs between the two resulting teams.
3. At each trigger choice, also try swapping the same two adjacent allies.
   Keep the front and fused position fixed. One ally in this swap must be
   next to the fused unit. Use the ordinary reorder command and verify the
   resulting team, including all stats, levels and arrows.
4. For each of the four boards, fight the same opponents on that floor from
   two independent discovery towers, practice and test from block 0. Pair
   the random seed for each enemy and try both starting sides. A win is
   one, a draw or loss zero. These are one-fight trials, with no later
   shopping or automatic changes to the board.
5. The better trigger must switch when the allies move. Require the same
   pattern in both towers, with at least five percentage points of
   difference each way in each tower. Rank by the weakest of these four
   margins. Break ties in trace and enumeration order.
6. Retain at most one case in each group. The fused unit contains an
   addition, only an ally contains an addition, or the whole team is from
   the original library. Save the choice and input fingerprints before
   opening the check towers. An empty set is a valid result.

## Check the choice

Replay the fixed actions with [seals.rs](../../examples/seals.rs) on the ten
additional check towers. No discovery tower may appear in that set, and all
ten must differ. With 48 opponents per floor this gives 960 battles per
board. Verify the exact team, triggers and node data against the chosen
state. Use differences averaged over towers and show approximate 95%
Student intervals over tower means. Require the predicted effect to reach
five points on each board layout, with both initiatives individually
favouring the predicted trigger on average. This is a practical threshold,
not a significance test. Report any miss without choosing a replacement.

`seals.py pick` freezes `seals/selected.json`. `book.py pick` adds those
pre-fusion states to the private game links. `seals.py verify` writes
`seals/scores.json` without altering the links. The player can seal either
trigger, then move the two allies. The actual enemy remains hidden. Their
single battle can differ from either average.

Run the `bookmarks` stage of [reproduce.sh](reproduce.sh) after preparing the
playable tower and proposal panels. Test the links with [trial.mjs](../../../../alchemy/trial.mjs)
to check that the visible client produces all four exact teams.

## Explain a confirmed reversal

After confirmation, `seal_effects` replays each saved shop and all four
boards on the same panels. It must reproduce every win count separately
by initiative, board and panel. On each board count the battles in which
the chosen listener fires, the logged cause of its first action, and how
often it first acted on the event that brought it back to life.

A second replay keeps the fused unit but turns off its listener. A third
keeps it intact and bypasses each individual allied ability in turn. The
number and target can still pass to children. In each comparison `saved`
means only the live version won, and `lost` means only the altered one
won. A skipped effect can change targeting, initiative within the queue,
survival or later random draws. Always show the live counts first.

The playbook can use this file to explain a return or a neighbouring
killer. It reports a killer only when its share of first activations per
fight changes by at least 25 percentage points across layouts. These
are post-selection explanations of particular games. They are separate
from the original test of whether the direction reversed.

## Check the player's actual fight separately

The saved shop has **one** enemy, while a panel contains many enemies.
Run this check only after confirming the examples. The play stage does
this automatically. To check the saved choices without rebuilding the game,
use the same release executables, study directory and browser dependencies
as [the reproduction script](reproduce.sh).

```bash
P="$O/playtest"
seal_effects --saved "$P/content.json" "$P/seals/chosen.jsonl" \
  "$P/seals/check.jsonl" "$P/tower.json" > "$O/saved-seals.jsonl"
ALCHEMY_TRIAL="$P" node alchemy/trial.mjs --verify-seals="$O/saved-seals.jsonl" \
  seal-original seal-new seal-ally
```

The native check reconstructs the hidden encounter by playing the purchases
from the seed. It verifies the masked shop, the two identical teams apart
from their trigger, the reorder and the effect that first activated the
fused unit. `ownReturn` means the first activation followed that very unit's
own revival. The private page must form the same units through pointer input
and reach the same floor, lives and end state for every combination. Keep
the answer file outside the game.

In the 29 December build only Ally Summon with Sexton second wins the saved
floor-five fight. Spore fires three times, first on its own return. With
Coach second that trigger stays silent. The other two examples each have
a layout where both choices win the saved encounter. One fight cannot
measure how often the better choice changes across hidden opponents.
