# arena-of-ideas

Rust/Bevy auto-battler. See [DESIGN.md](DESIGN.md) for the current game.

## Before discussing or changing gameplay

Read [Rebuild decisions](DESIGN.md#rebuild-decisions) first, including for
shortlists, examples and reviews. The sandbox implements only part of the
design. The 2024 source establishes a hero’s identity and original behavior.
The rebuild rules govern what the hero can do now.

- **Strike first.** After Strike requires survival. No Battle Start, Before
  Strike or automatic turn casts. Check selectable triggers in both directions
  with the same target and effect. Resolve reactions in simultaneous waves.
- Review [triggers and targets](DESIGN.md#triggers-and-targets) together,
  then [component balance](DESIGN.md#component-balance) across the pool
  before recommending a roster. Group simple units together. Use a worked
  exchange when a choice affects play. Distinguish each returning unit’s
  original behavior from what fits today. If the original
  conflicts, point out the conflict and leave the adaptation open for Maks.
  A visual import says nothing about gameplay approval.
- Keep accepted, deferred and open decisions distinct. Record Maks’s decisions
  in DESIGN.md in the same change, with the reason and a worked example where
  timing matters. If a proposal would change a rule, name it and get his
  explicit decision first. Check earlier records before asking him to recall
  anything. Never treat silence or an agent’s example as approval.

## Maks places the dots. AI draws the lines.

Maks wants to recognize his own hand in Arena, including the awkward bits.
Before proposing a design, generating options or implementing creative work,
identify what came from him and which decisions are still open.

- **Faithful 2024 ports.** Use Maks’s original card layouts, effects,
  portraits and names as they were. The original itself is enough. Find the
  actual asset, build, recording or source first. If missing, ask for it.
  Don’t substitute a later remake or quietly polish away a quirk.
- **Creating or changing something.** Words alone are insufficient. Wait for
  something concrete Maks made or marked up that shows the new part. A rough
  sketch, a Figma frame, arrows on a screenshot, a timing demo or a worked
  example of a turn can be enough. Reuse what he already supplied. Ask only
  for the missing part, before showing your own solution. Until then, help
  him reason through the problem or learn a technique. Leave the first draft
  to him.
- **Making content.** The idea comes directly from a human. Automate the work
  of turning it into game data, code and tests. Use judgment where the
  author left room for it. If two readings change how a unit plays, show
  the difference in one concrete battle and get the author’s choice before
  encoding it. Never silently invent a missing ability, name or visual.
- **Engineering.** Implement established decisions, fix defects and handle
  routine technical work directly. A sketch is unnecessary for a bug fix
  that restores known behavior. Keep any creative choices it exposes separate.

## Reviewing the visual editor

Keep the working editor available. Treat its current design as provisional.
Never infer approval from fatigue or silence.

When revisiting it, start with one thing Maks wants to make. A recording of
where he gets stuck or a marked-up frame can isolate the part to rethink.
Apply the rule above to that part. Avoid a speculative redesign of the rest.

Once Maks has established the interaction, carry it through a complete
editing session before asking for feedback. Exercise related cases together,
including pointer and keyboard transitions, hints, folding, undo and the live
preview. Fix rough edges within that direction independently. A first working
example is an internal milestone.

Own the checks. Run the relevant [Visual Lab walkthrough](VISUAL_LAB.md),
compare against the reference, fix reproducible defects in scope and retest
before handing it back. Say which checks you could not run. Bundle the result into one short task, such as
“make the orbit look twice as dense.” Ask where the editor got in the way.
One observation is enough for the agent to investigate related cases. Don’t
send Maks through repeated rounds of hunting for small issues.

## Pointers

- **The constellation game (shop, fusion, runs):** a separate game beside the rebuild. Start with [alchemy/README.md](alchemy/README.md) and [alchemy/GAME.md](alchemy/GAME.md), where **M** marks Maks’s decisions and **A** agent choices. The rebuild rules above don’t apply to it.
- **Battle visuals, pacing & VFX:** Read [BATTLE_TOOLING.md](BATTLE_TOOLING.md). Edit `game/assets/animations/battle.json` (hot-reloaded on desktop), verify choreography invariants with `cargo run --locked -p arena --bin battle_inspect -- --check`, and inspect desktop + phone contact sheets via `node scripts/battle_filmstrip.mjs` before handing off.
- **Card portraits / art for a set of cards:** For new portrait work, apply the authorship rule above first. Then follow [art/PORTRAIT_WORKFLOW.md](art/PORTRAIT_WORKFLOW.md) step by step, check [art/SOURCES.md](art/SOURCES.md) **before sourcing** so no historical print is ever reused across two cards, and consult [art/ART_DIRECTION.md](art/ART_DIRECTION.md) for color grammars and Portrait Forge recipes. A faithful 2024 port keeps the original portrait and skips sourcing.
- **Adjusting the portrait method:** edit [art/PORTRAIT_WORKFLOW.md](art/PORTRAIT_WORKFLOW.md) directly (single source of truth) whenever Maks changes how a stage should work.
