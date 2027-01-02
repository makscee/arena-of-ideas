# arena-of-ideas

The constellation game, a Rust/Bevy auto-battler in the browser. Start with [alchemy/README.md](alchemy/README.md) and [alchemy/GAME.md](alchemy/GAME.md).

## Before discussing or changing gameplay

- Read [GAME.md](alchemy/GAME.md) first. **M** marks a decision by Maks, **A** an agent choice Maks has not approved. An **M** is settled: no build, balance or test run changes it, also not "for now". If a proposal would change one, name it and get an explicit decision first. Silence is no approval.
- Record a new decision there in the same change, with Maks's words and the date.
- The next enemy stays hidden. A fusion needs two units that have both fought. A stack only raises the level. These were broken once by an agent, so check them after every change to the shop.
- After a change of numbers grow the enemy teams again ([README](alchemy/README.md#change-the-numbers)).
- **Deploy posture ([DEPLOY.md](DEPLOY.md)):** Always deploy playable changes on `main` straight to **staging** (`https://arena-staging.makscee.ru/` on `m1`) via `bash alchemy/build.sh play host second-90 && bash alchemy/deploy.sh staging`. Promote verified staging builds to **live** (`https://arena.makscee.ru/` on `mcow`) via `bash alchemy/deploy.sh promote`. Never deploy an unmerged branch.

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

## Pointers

- **Card portraits / art for a set of cards:** For new portrait work, apply the authorship rule above first. Then follow [art/PORTRAIT_WORKFLOW.md](art/PORTRAIT_WORKFLOW.md) step by step, check [art/SOURCES.md](art/SOURCES.md) **before sourcing** so no historical print is ever reused across two cards, and consult [art/ART_DIRECTION.md](art/ART_DIRECTION.md) for color grammars and Portrait Forge recipes. A faithful 2024 port keeps the original portrait and skips sourcing.
- **Adjusting the portrait method:** edit [art/PORTRAIT_WORKFLOW.md](art/PORTRAIT_WORKFLOW.md) directly (single source of truth) whenever Maks changes how a stage should work.
