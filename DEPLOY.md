# Arena deploy posture

**Stage:** `playtest` (private playtest, a few players at most — flip to `public` when accounts and the shared tower pool launch).

## Environments

| Env | URL | Host | Runtime | Who deploys |
|---|---|---|---|---|
| **Staging** | `https://arena-staging.makscee.ru/` | `m1` (`:8791`, `~/arena-staging`, `ru.makscee.arena-staging`) | `alchemy/serve.mjs` behind `mcow` Caddy | **Agents automatically** after every playable merge to `main` (low-risk) |
| **Live** | `https://arena.makscee.ru/` | `mcow` (`/srv/void/arena-live/site`) | Caddy `file_server` directly on `mcow` (Stage 1) → persistent backend + SQLite (Stage 2) | Promoted from verified staging via `alchemy/deploy.sh promote` |

## Rules

- **Single trunk (`main`).** Never deploy an unmerged branch to staging or live. `vs serve` keeps `spaces/games/code/arena-of-ideas` on `origin/main` across `m4` and `m1`.
- **Agents always deploy to staging first.** Any PR to `main` that changes the playable game ships to `https://arena-staging.makscee.ru/` (`Go live: bash alchemy/build.sh play host second-90 && bash alchemy/deploy.sh staging`).
- **Promote, don't rebuild, to go live.** `bash alchemy/deploy.sh promote` copies the exact verified staged files from `m1` to `mcow` in seconds, saves the prior live site in `/srv/void/arena-live/prev/`, and verifies every file hash against `https://arena.makscee.ru/`. `bash alchemy/deploy.sh rollback` restores `prev/` immediately.
- **Check what's running:** `bash alchemy/deploy.sh status` compares `/version.json` on staging and live.

## Stage 1 vs Stage 2

- **Stage 1 · `playtest` (current):** Static site, browser `localStorage` saves (versioned by save key), no server database. Staging deploys are **low-risk**; promoting staging to live is fast and disposable.
- **Stage 2 · `public` (future flip when accounts + shared tower pool launch):**
  - **Staging (`m1`)** stays low-risk and auto-deployed on merge to `main` (disposable DB).
  - **Live (`mcow`)** runs the persistent server backed by SQLite (WAL) on Docker volume `arena_data:/data` (daily restic backups to Tower) behind `arena.makscee.ru`.
  - **Live deploys become strict under R4:** additive schema migrations only, automatic pre-deploy SQLite `VACUUM INTO` snapshot before restart, and zero loss of player accounts, active runs, or tower pool on code deploys.
  - **Roster/balance changes** happen only through an explicit manual **Season Switch** (freezes holders, archives unfinished runs, carries accounts and old replays forward).
