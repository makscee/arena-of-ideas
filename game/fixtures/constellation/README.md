# Shield counter · internal baseline

This fixture runs only in the Arena package's opt-in `arena-review` binary.
Use the normal Arena web prerequisites (Rust with wasm32-unknown-unknown,
matching wasm-bindgen CLI, Python 3 and a WebGL2 browser). From the repository root,
choose one command. Each opens a fresh self-contained HTML page.

| Command | Seed 177 starting state |
|---|---|
| `./scripts/arena-review shop --case shield-counter` | 2 gold, two copies, Missile 1, two prepared units |
| `./scripts/arena-review fusion --case shield-counter` | Purchased, After Strike selected, triple available |
| `./scripts/arena-review battle --case shield-counter --beat block` | Paused after Shield absorbs 1, before Missile |
| `./scripts/arena-review reset` | Fresh first shop, also available via Reset in every screen |

Use `--no-open` to print the page path without opening a browser. Reload the current
URL to restore its checkpoint. The URL fragment holds the draft, purchases, beat,
screen and replay identity. No credentials, account, ordinary save or server are used.
Returning to the original link starts fresh. A restored fight is paused.

Stack, fuse, switch to Ally Hurt. Keep Shield with Thorns above and Heal below.
Drag Expose to Attacker or tap the two in turn. Put Missile on On apply above
Expose. Confirm, fight, pause, step and inspect Shield and Thorns. After impact
replay, visit the next shop, reload and replay again. The attacker has 2 HP,
the front ally has 3 HP, Shield 1 and Thorns 1. No kill or win is implied.

With Node and Playwright Chromium available, `./scripts/arena-review walk` runs the
desktop and phone checks through real pointer inputs. Add `--shots DIR` for PNGs
and a phone WebM. The temporary server binds only to loopback and exits with the test.
To add a roster case, register a tier/case in `scripts/arena-review` and handle its
slug in the review entry. Unregistered combinations fail rather than opening a shop.

## Data contract

- `study.json` holds the Library 04 placement vocabulary and cases in portable
  data. Outputs map U/R/D/L to [moment, recipient, side, life]. A token such as
  R1expose means place Expose right of node 1. Number nodes in input order,
  starting at trigger 0. These indices are local to the reader. The 35 examples,
  30 single-use placements, 11 rejections and three/five-column scale examples
  describe geometry and roles only.
- `shield-counter.json` v1 supplies the fixed offer, donor, target build and four
  recorded beats. Amounts are examples independent of copy levels and balance.
  Its full graph is `wound R0shield U1thorn D1heal R1expose U4shot`.
  Unit instances 1/2/3/4 are support, front ally, attacker and After Strike donor.
- `arena_core::constellation` contains the shared serializable views. Within a
  replay, use IDs across edits and playback. Graph nodes are parent-first.
  Status.root and remaining reference the source graph. Event.cause links across
  waves. Each consumed application records its own status ID, charges and damage
  absorbed separately from HP change. Applications 11 and 13 spend on events 4 and 7.
  Change the fixture version or replay ID when replacing the recording.

## Replacement owners

| Temporary behavior behind the switch | Mission slice |
|---|---|
| One guided graph, a draft retained on switch, donor and triple flags | 3 rules, 7 editor |
| Recorded wave snapshots and fixed four-beat timing | 4 combat, 8 battle and replay |
| Initials in circles and fixed study layouts | 2 direction, 5 licensed icons, 6 renderer |
| Prepared units and example amounts | 9 roster |
| URL checkpoint, fixed offers, direct advance after impact, no tower | 10 run and persistence, 11 shop surfaces |
| Standalone entry and remaining fixture wiring | 12 integration |

Existing game modes, languages and saves remain unchanged. Baseline captures
come from this game build. They are for internal comparison before design review.
