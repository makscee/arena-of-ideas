# Constellation review

This fixture runs only in the Arena package's opt-in `arena-review` binary.
Use the normal Arena web prerequisites (Rust with wasm32-unknown-unknown,
matching wasm-bindgen CLI, Python 3 and a WebGL2 browser). From the repository root,
choose one command. Each opens a fresh self-contained HTML page.

| Command | Seed 177 starting state |
|---|---|
| `./scripts/arena-review shop --case shield-counter` | 2 gold, two Passers, Missile 2, two prepared units |
| `./scripts/arena-review fusion --case shield-counter` | Purchased, Hurt selected, triple available |
| `./scripts/arena-review battle --case shield-counter --beat wound` | Morbid and Redirector each lose 2 HP |
| `./scripts/arena-review battle --case shield-counter --beat shield` | Ally Hurt gives Morbid Shield 3 |
| `./scripts/arena-review battle --case shield-counter --beat grant` | Morbid gains Thorns 3 |
| `./scripts/arena-review battle --case shield-counter --beat absorb` | Shield absorbs 2 and Redirector drops to 1 HP |
| `./scripts/arena-review battle --case shield-counter --beat block` | Heal 1 and Expose 3 land together |
| `./scripts/arena-review battle --case shield-counter --beat impact` | Expose doubles Missile 3 to 6, killing Redirector |
| `./scripts/arena-review battle --case crowd` | Paused at time zero with both five-unit teams at full HP |
| `./scripts/arena-review scale --case shield-counter` | Full build, square 132, 96 and 66 px wells, 30/22/18/15 px size strip and status fragments, with words and colour switches |
| `./scripts/arena-review reset` | Fresh first shop, also available via Reset in Shop, Team, Scale and Battle |

Use `--no-open` to print the page path without opening a browser. Reload the current
URL to restore its checkpoint. The URL fragment holds the draft, purchases, beat,
screen and replay identity. No credentials, account, ordinary save or server are used.
Returning to the original link starts fresh. A restored fight is paused.
Pause or seek before reloading to keep the exact moment, including a Missile
in flight. During playback the checkpoint follows beat boundaries.

Stack the third copy, choose Fuse and switch to Protector’s Ally Hurt. Keep
Shield with Thorns above and Heal below. Drag Expose to the block output
right of Shield. Place Missile above Expose to fire at once. Fuse and Fight.
Morbid survives with 3 HP, Shield 1 and Thorns 3. Other complete builds
can be edited or replaced with the guided build on Team.

- Follow the white diamond and its first arrows. The other arrows tell you
  when a branch fires. Each circle names its recipient. Expose 3 doubles
  the next three hits. In this fight the first one kills Redirector.
- Hover or tap a piece for details beside it. A × marks a blocked direction
  except the one back to its parent. Inspect the diamond for free directions
  or to replay the firing order when no more starts are available. Completing
  the tree plays it once. Rules reads the entire build.
- Drag a circle to see dashed spots. On touch the circle sits 64 px above
  your finger. Aim at one of two spots above Expose to choose the parent.
  The spot from Thorns fires on hit. The spot from Expose fires at once.
- Drop on another ability to swap. Gold rings show which children would
  return to the shelf. A red × on the held piece means the swap cannot
  work and release changes nothing. Bring your finger or pointer back
  within 28 px of the press to cancel a drag without adding an undo step.
  Drop elsewhere to shelve a whole branch or double-click its root.
  You can also select a piece and then its destination. Use Tab and Enter
  to pick and place, or Delete to shelve.
- Escape, right-click, pointer cancellation, a second touch or leaving the
  window cancels a drag. Undo reverses a whole edit, including a trigger
  switch. Each parent keeps a separate draft. Cancel preserves the purchase.
- The core accepts a legal placement even if the remaining abilities cannot
  all fit. Inspect a marked shelf circle for “no place left”. Undo or move
  a branch to make room. Fuse requires all five abilities.
- Tune edits the active review profile. Copy JSON exports the full document,
  including battle and sound settings. Its defaults live in
  `game/src/constellation/review.json`. Reset in Tune restores those defaults.
  The arena outside this review ignores the profile.

At 1× the recorded fight uses normal game motion with a short hold after
each strike and each wave. Tune adjusts both holds independently, along with badge size and the times for pop, hold and drop. M toggles
sound. Hover or tap a unit or status to inspect it. Click to keep a card open,
select a node for its effect, or open Rules for the whole tree. Esc closes it.
The page simulates the roster fight on load. The timeline samples the same
report on each replay, even after the next shop upgrades Missile.

## Fusion scenarios

Open any of the following from the repository root. Reload the page to reset.
These sessions run in memory and ignore existing checkpoints. Confirm simulates
the exact graph and shows the resulting diagram and beat count. The guided shop
above keeps its single recorded battle.

- `./scripts/arena-review fusion --case links` starts with Digger and Passer
  on Hurt at seed 177. Select Protector, add Expose to Shield’s right and
  put Missile above Expose. Expect six beats. Start again and place Missile
  to the right of Thorns instead. Expect eight beats, with no Missile hit.
  The two spots occupy the same square but have different parents.
- `./scripts/arena-review fusion --case rescue` opens seed 372 on floor 3
  after the third Victim purchase. Hurt cannot supply a corpse for Revive.
  Clear it, try an invalid placement, then switch to Death. Keep Revive
  below Death and put Heal to its right on the killer. Confirm and choose
  Fuse with Planter. Place Treant left of Revive on the rescuer. Expect
  22 and 24 beats. Each floor uses the ordinary purchases and reloads the
  settled run before continuing.
- `./scripts/arena-review fusion --case twins` gives Passer ×3 and Digger
  the same Hurt trigger. Place Expose above Missile, switch to Digger, put
  Missile above Expose and switch back. Each body keeps its own draft.

Tap or lift a piece for named destinations. A red × rejects an incompatible
recipient. A legal placement can still leave no room for the rest. Move a
branch or switch bodies before confirming. The guided example order comes
from a sample fight. In ordinary drafts, follow the conditions in Rules.
A branch only fires if its event happens and has a valid target.

In an ordinary shop both parents keep their drafts while the editor is open.
Cancel closes it without spending the triple. Only Fuse changes the team.

With Playwright installed, run the focused canvas checks on the three pages
and the full seed 177 walk.

```sh
for scene in links rescue twins; do ./scripts/arena-review fusion --case "$scene" --no-open; done
node game/tests/constellation_fusion.cjs "${CARGO_TARGET_DIR:-target}/arena-review"
./scripts/arena-review walk
```

On a busy shared GPU, use `ARENA_WALK_SERIAL=1 ./scripts/arena-review walk`
to run the same eight cases one at a time.

## Replay the two fights

Both fights use seed 177, with lineups listed front to back. The finished
Protector combines Protector ×3, Rose ×3, Nurse ×1, Digger ×3 and Passer ×3.
It has 2 power and 3 HP. No statuses are present before the opening strike.

- `./scripts/arena-review battle --case shield-counter --beat wound` opens
  paused on contact. Morbid ×1 (2/4) stands ahead of the finished Protector
  against Redirector ×1 (2/5). Contact leaves Morbid at 2 HP and Redirector
  at 3. Reset returns to the first shop. Reopen the command for contact.
- `./scripts/arena-review battle --case crowd` opens paused before contact.
  Your team is Balista ×1 (3/3), Caster ×3 (3/2), Wizard ×2 (2/3), the
  finished Protector and Physician ×2 (2/3). The enemy has Nurse ×1 (2/3),
  Digger ×2 (1/5), Gardener ×1 (2/4), Wizard ×3 (2/3) and Caster ×2 (3/2).
  Reset restores this formation at time zero. Protector and Physician survive.

Replay or Space runs the current fight from the beginning. P pauses and
resumes. Use the bracket keys or the Beat buttons to step. Each number
below counts distinct units with an open constellation. A plain strike
or a gap closing alone opens none. A trigger can light even if its target
has died. The bearer opens the fragment for a block or retaliation.

| Fight | Turn | Open constellations in beat order |
|---|---|---|
| Shield counter | 1 | 1, 1, 1 (contact, Shield, Thorns) |
| Shield counter | 2 | 1, 1, 1 (block, Heal and Expose together, Missile) |
| Crowd | 1 | 0, 4, 3, 0 (strike, two reactions, close gaps) |
| Crowd | 2 | 0, 3, 2, 2, 0 (strike, three reactions, close gaps) |
| Crowd | 3 | 1, 2, 0 (block, retaliation and trigger, close gaps) |

An HP badge sums the wave’s HP changes on one unit, including overkill.
Inspect that unit to read the individual hits in report order. Each grant
has its own badge and row. A grant lost on the same landing appears spent
until the unit dissolves. Narrow lanes show the icon and charges. Tap the
row for the full name and remaining branch.

With Node and Playwright Chromium available, `./scripts/arena-review walk` runs the
desktop (960×600 and 1280×760 with reduced motion), phone (390×720 at 1× and 2×, 375×667, 320×568),
both fights, keyboard-only and mid-wave pause checks in parallel through real mouse, touch
and keyboard input. The walk checks previews against committed drafts, blocked
ports, both shared spots, single-piece previews, small slips, branch returns,
rejected swaps, swaps that shelve children, cancellation and impossible drafts.
The native `seeded_editor_geometry` test checks 160 legal trees and a five-column
chain at each of three sizes. Names stay closest to their own circles and each
line of arrow text stays within 12 px of its shaft. Scale leaves
a dashed well empty when its graph would require circles below 15 px. Resting
diagrams under battle units can use circles down to 8 px in diameter. If a
tree still cannot fit, its trigger opens the full diagram on tap or hover.
Each press is sent once, and
the walk waits for the review build's input and frame counters before it asserts
the exact state. It fails on text that leaves its panel or meets other text, a
circle or a control, on dropped graph connections, or on filled circles that do
not match the visible wave. Add `--shots DIR` for PNGs and a phone WebM. For a 2× check
use the browser's `--force-device-scale-factor`. Emulated density reports the
wrong canvas size. The temporary server binds only to loopback and exits with the test.
For the real-time rotation check, run the walk once to build the pages, then
run `node game/tests/constellation_walk.cjs "${CARGO_TARGET_DIR:-target}/arena-review" DIR --landscape`.
It replays both fights at 568×320 and 720×390 and rotates during inspection
and while holding a Fusion piece.

To add a roster case, register a tier/case in `scripts/arena-review` and handle its
slug in the review entry. Unregistered combinations fail rather than opening a shop.

## Data contract

- `study.json` holds the Library 04 placement vocabulary and cases in portable
  data. Outputs map U/R/D/L to [moment, recipient, side, life]. A token such as
  R1expose means place Expose right of node 1. Number nodes in input order,
  starting at trigger 0. These indices are local to the reader. The 35 examples,
  30 single-use placements, 11 rejections and three/five-column scale examples
  describe geometry and roles only.
- `shield-counter.json` v1 remains a core test fixture. The review builds
  Protector ×3 with Rose ×3 and Nurse ×1, then Digger ×3 with Passer ×2.
  Buying the third Passer upgrades Missile to 3. The guided fusion is
  `wound R0shield U1thorn D1heal R1expose U4shot`. The page runs
  `combat::simulate` with Morbid in front of Protector against Redirector.
  Checkpoint version 3 separates this six-beat fight from earlier saves.
- `arena_core::constellation` contains the shared serializable views. Within a
  replay, use IDs across edits and playback. Graph nodes are parent-first.
  Status.root and remaining reference the source graph. Event.cause links across
  waves. Each consumed application records its own status ID, charges and damage
  absorbed separately from HP change. Shield spends two charges on the second strike. Expose doubles the last hit.
  Change the fixture version or replay ID when replacing the recording.

## Guided and ordinary games

The guided shop fixes two parents and the next offer so the Shield
interaction is always available. Its next shop tests replay after a stack.
Use the ordinary shop below for a full tower. Each climb uses the active five,
validates both teams and plays the generated report. The reserve stays in
the shop. The two pages use separate checkpoints.

Icons and their credits come from `game/assets/icons/constellation`. Unit cards and the battle use the game's live spirit renderer.

Existing game modes, languages and saves remain unchanged.

## Shared renderer

Run `./scripts/arena-review scale` to compare the Shield example with three
and five columns. Turn Colour off. Tap the large diagram or any well to
inspect, select a node, then open Rules. At five columns, 66 and 96 px
cannot hold 15 px circles and arrows. These wells open the same full tree.
At 15 px the small licensed mask occupies a 10.8 px square before transparent
padding. Use inspection to identify small glyphs. Credits scrolls through
all 27 assets, including authors, licences, source links and edits.

`./scripts/arena-review scale --case houses` compares Heal with Missile
and Curse with Bomb in a placement example. Change columns to see both
pairs again. The sizes and status strip still uses the Shield example.
Both commands open a fresh three-column view. Reopen to reset.

Inside the opt-in binary, use these interfaces in `game/src/constellation`.

- Pass a valid, parent-first core Graph to `graph::GraphSpec::full` or
  `::compact`. Set active, armed, spent and quiet_edges by NodeId. Pass the
  spec to `graph::paint_graph` with the UI, probe, asset cache and rectangle.
  `layout_graph` gives the same centers by NodeId in logical pixels before
  paint. Reserve a cast's full footprint before filtering to firing nodes.
  Keep the original coordinates and omit links to hidden parents.
- Fusion uses `graph::grid::Grid::editor_with_inventory` with the draft,
  candidate slots and ability keys. Pass the result to `graph::tree::paint`.
  Its View supplies drag positions, open and blocked ports and focus.
  `captions::words` and `recipient` supply timing and the inherited target.
  `read::describe_lines_with_effects` reads the build or a remaining branch.
  The guided editor's simulated preview is specific to its two parents.
- Resolve each Status against its source graph with
  `graph::status_fragment_graph(full, status, spent)`. The returned graph
  belongs to the bearer. Keep the original StatusId, source and bearer on
  the application. Filter active nodes by the grant or consumption's
  StatusId before setting the fragment spec. Two grants can share a root.
  Use one `card::Application` per entry and select by ID.
  The chip row scrolls horizontally. Only visible chips are painted.
- Supply `card::Card` with the title, ink, optional current (power, HP),
  subtitle, graph spec, applications, current ID, optional ended text and
  desktop flag. Use the actual actor and target from the replay for the
  subtitle. Pass UI, probe, assets, a persistent `card::Inspection` and
  bounds to `paint`. Handle Close or Inspect(id) in the host and clear the
  inspection state on a new subject. Set status_root for a fragment.
- Use `arena_core::constellation::roster::Entry::tint()` for both the
  host's shader and its uniform on either team. `roster::ability_house`
  supplies each donor effect's own House. `theme::key_color` also handles
  neutral triggers. Use `key_ink` for text on dark backgrounds.

## Run records

Each page starts paused before the first strike. Tap Beat > to step, an acting
graph for its cause, a body for its whole graph, or a status for that application.
Swipe the application tabs to see more. Tap Log by the time bar (or press L)
for the current wave in event order. Select a row to inspect the source.
When summons grow either line beyond five, tap the rank range next to
Beat > to pause and cycle through groups of five. Resume, step or seek
returns to the front. Reset rewinds to the initial formation. Reload
restores the saved beat paused.

| Command | Seed | Focus |
|---|---|---|
| `./scripts/arena-review battle --case record-shield-counter` | 177 | Both blows, Shield spends 2, Missile deals 6 for 1 HP |
| `./scripts/arena-review battle --case record-crowd` | 177 | Five per side, simultaneous actors and closing ranks |
| `./scripts/arena-review battle --case record-sources` | 177 | Trickster carries Expose and two Shields that lead to Heal and Missile |
| `./scripts/arena-review battle --case record-summon` | 177 | Treant, retaliation and sacrifice |
| `./scripts/arena-review battle --case record-return` | 177 | Revive, displacement and Balista on both sides |
| `./scripts/arena-review battle --case record-effects` | 177 | Prevention, Swap, Plague and Skeleton |
| `./scripts/arena-review battle --case record-dense` | 9358 | Virus, Nurse and Gnat mirror, theft and fatigue |
| `./scripts/arena-review battle --case record-historical` | 208 | Historical roster study, 179 beats with repeated summons |

The last case uses its own historical pool on load. The other seven are
built with the current roster. None changes the ordinary shop or its save.

Recording pages use Reset to return to time zero. An ordinary fight starts
automatically. Use Settle to apply its result once, including if you skip the
animation. Replay from the shop opens the last fight with its original teams.
Back returns to the current shop.

## Ordinary shop

Run `./scripts/arena-review run --seed 372` for a fresh local tower with
4 gold. The seed changes the real draws, never the rules. Offers start on
the right. On desktop, hover to compare, click to keep a card open, or
use Tab and Enter. Buy or Stack below the offer. Freeze keeps it through
rerolls until you buy or unfreeze it. Drag a teammate to preview the new
order, then release to move it. On touch, tap a card for its controls.
Rules reads the same graph. Stack shows the **result** on the recipient, including
the donor's new amount. On the team, select an ability to see which hero
upgrades it. Move a unit with Back or Front in its card. The first five
fight. Use the row arrows for more offers or reserves.

Reload the current tab to restore committed actions. A running fight resumes
paused at its last saved beat. Pause or seek to save that exact moment.
An unconfirmed draft is discarded. Reset → Start fresh resets the tower.
New run after a loss keeps the tower. A damaged checkpoint stays untouched
until an explicit fresh start. The guided shop uses a different URL fragment.

For a reproducible pair of fusions, buy these slots counted from the right.
Choose Climb and watch each fight. Pause, step with the Beat buttons and
open Log to check the hits. At the end look for Victory, Defeat or Draw.
Choose Settle and reload after each floor.

1. Physician (1). Leave 1 gold.
2. Spore (1), Victim (2). Leave 1 gold.
3. Victim (3, 4), Planter (1). Inspect Physician, choose Fuse, then Victim.
   Revive cannot fit on Hurt, even after Clear. Switch to Death and put Heal to the right
   toward the killer. Fuse. Leave 0 gold.
4. Planter (1, 2), Bat (3). Fuse Victim with Planter and put Treant left
   of Revive on the rescuer. Leave 0 gold.

Expect 1, 7, 22 and 24 beats. Shop 05 has one life and Bat, Spore and Victim.
Victim keeps Death with Revive 3, Heal 1 and Treant 3. Replay returns to
the same shop without settling twice. To check reserves, open
`./scripts/arena-review run --seed 1` and buy every affordable offer from
right to left, climbing each floor. After buying on floor 5 move Nurse
from reserve to the field and reload.

With Playwright and its Chromium installed, run the ordinary canvas check
from the repository root before the guided walk.

```sh
node game/tests/constellation_shop.cjs "$(./scripts/arena-review run --seed 372 --no-open)" \
  "$TMPDIR/ordinary-shots" "$(./scripts/arena-review shop --no-open)" \
  "$(./scripts/arena-review run --seed 1 --no-open)"
./scripts/arena-review walk
```
