# Ability Chains · Bots & Opening Balance (`makscee/games#162`)

Reproducible analysis of ordinary random openings, early copy-investment safety,
10-ability engine diversity, and legal 10-floor Tower seeding using the live
Rust `arena_core::chains` engine (`production_roster()`, 40 heroes, zero Ghosts).

## Reproducing the results

```sh
# Tuned production 10-floor seed + 500-seed opening analysis
node balance/chains.mjs baseline --runs 320 --openings 500

# Side-by-side comparison of economy & roster arms (B0 baseline -> B5 tuned)
node balance/chains.mjs tune --runs 200 --openings 320

# Regenerate the legal 10-floor launch Tower seed JSON
node balance/chains.mjs seed --runs 320 --out game/assets/data/chains_seed_tower_10.json
```

## 1. Why the initial `5g / 3–6 offers` economy punished copy investment

Under the initial defaults (`starting_gold = 5`, `base_income = 5..7`,
`base_offers = 3..6`, `buy = 3g`, `stack = 2g`, `reroll = 1g`, `tier_floors = [1, 3, 5, 7]`):

- A pure tempo opener (`TempoWide`, never buying 0-power pre-fusion stacks before
  filling 5 slots) saves `2g` on Floor 1, buys 2 bodies on Floor 2 (`7g -> 3` units),
  and reaches **5 units on Floor 3**.
- A player investing `2g` per copy toward a triple (`CopyInvestor`) fell to 2–3 units
  on Floor 3, losing **`33.0%`** head-to-head on Floor 3 (`40.4%` across F1–F4) and
  dying before Floor 5 in **`20.3%`** of runs (vs `14.1%` for `TempoWide`).
- Lowering `stack_price` to `1g` alone (`A3`/`A4`) did **not** fix the Floor-3 cliff
  (`24.4%–24.6%` H2H on F3) because spending `2g` on two 1g copies still dropped the
  player from 5 bodies to 3–4 bodies on Floor 3.

## 2. Tuned economy (`6g / 6–7 income`, `4–6 offers`) — Baseline vs Tuned

Raising opening gold/income from `5g` to `6g` (keeping `max_income = 7g`, `buy = 3g`,
`stack = 2g`, `reroll = 1g`, `tier_floors = [1, 3, 5, 7]`) and starting offers from `3`
to `4` (scaling `4 / 5 / 6` on floors `1 / 4 / 7`, reaching 6 offers right when Tier 4
unlocks) gives `18g` across Floors 1–3 (`15g` for 5 bodies + `3g` headroom for copies
or rerolls) without inflating late-game gold.

| Metric (matched seeds, uniform draws, no free rerolls) | Baseline (`5g, 3–6 off`, n=320) | Tuned (`6g/6–7, 4–6 off + roster`, n=500) |
|---|---:|---:|
| Median floor 3 copies **seen** in offers (`CopyInvestor`) | `4.0` | **`3.0`** |
| Mean floor **acquired triple** (`CopyInvestor` / `CombatEV` / `TempoWide`) | `4.09 / 4.21 / 4.38` | **`3.69 / 3.78 / 3.79`** |
| Mean floor **possible fusion** (`CopyInvestor` / `CombatEV` / `TempoWide`) | `4.09 / 4.22 / 4.38` | **`3.69 / 3.78 / 3.79`** |
| Mean floor **chosen fusion** (`CopyInvestor` / `CombatEV` / `TempoWide`) | `4.39 / 4.57 / 4.62` | **`3.87 / 4.02 / 4.07`** |
| Chosen fusion by **Floor 4** (`CopyInvestor` / `CombatEV` / `TempoWide`) | `55.3% / 43.4% / 40.6%` | **`94.0% / 88.4% / 80.2%`** |
| Chosen fusion by **Floor 5** (`CopyInvestor` / `CombatEV` / `TempoWide`) | `88.4% / 79.4% / 78.4%` | **`98.8% / 99.2% / 95.6%`** |
| `CopyInvestor vs TempoWide` Early H2H (Floors 1–4) | `40.4%` (F3: `33.0%`) | **`51.7%`** (F2: `54.0%`, F3: `52.5%`) |
| `CombatEV vs TempoWide` Early / Late H2H | `44.4% / 48.4%` | **`51.3% / 51.3%`** |
| `GreedyTriple vs TempoWide` Early H2H (reckless 1–2 body greed) | `28.6%` | **`32.5%`** (still punished!) |
| Early death before Floor 5 (`CopyInvestor` / `CombatEV` / `TempoWide`) | `20.3% / 19.4% / 14.1%` | **`12.4% / 10.2% / 8.4%`** |
| Mean lives entering Floor 5 (`CopyInvestor` / `CombatEV` / `TempoWide`) | `1.77 / 1.84 / 1.96` | **`1.99 / 2.05 / 2.02`** |

**Tradeoff noted:** Reckless `GreedyTriple` (skipping bodies on Floor 1–2 to force a
Floor 3.2 triple) is still appropriately punished (`32.5%` early H2H, `29.8%` dead
before Floor 5), while disciplined copy investment (`CopyInvestor` and `CombatEV`) no
longer forces early losses and lands chosen fusions cleanly around Rounds 4–5.

## 3. Targeted numerical roster tuning (10 outliers, zero identity changes)

Aggregating 1,280 baseline runs (~9,500 fights) showed `Swap` (`26.6%` of F10 winners)
and `Betray` (`38.7%`) trailing `Magic Missile` (`93.9%`) and `Plague` (`82.0%`), with
ten specific understatted heroes below 41% fight win rate:

- `Keeper` (T1 Shield): `Shield 1 -> 2`
- `Trickster` (T1 Swap): `2/5 -> 3/5`
- `Leech` (T2 Feast): `2/4 -> 2/5`
- `Mesmerist` (T3 Betray): `1/2 -> 2/3`
- `Hypnotist` (T3 Swap): `2/5 Swap 1 -> 3/5 Swap 2`
- `Sexton` (T3 Rebirth): `2/4 -> 3/4`
- `Henchman` (T3 Bone Cannon): `2/3 Bone Cannon 1 -> 2/4 Bone Cannon 2`
- `Ganger` (T4 Magic Missile): `3/3 -> 3/4`
- `Fungoid` (T4 Summon): `1/4 -> 2/6`
- `Bloodthinner` (T4 Feast): `2/4 Feast 1 -> 3/5 Feast 2`

## 4. Engine diversity & legal 10-floor launch Tower (`chains_seed_tower_10.json`)

Generated strictly from **320 legal `ChainRun` bot runs** across all **8 archetypes**
(`2,403` fights, `0` stalls, zero Ghosts, floors 1–2 climb-only, bosses on floors 3–10,
validated by `ChainTowerSeed::validate_launch_10()`):

- **8/8 archetypes cleared Floor 10**: `ShieldCounter` (`15.0%`), `VolleyCarry` (`15.0%`),
  `FlexTempo` (`15.0%`), `LethalPlague` (`12.5%`), `RebirthLoop` (`12.5%`),
  `Disruptor` (`12.5%`), `SummonCannon` (`7.5%`), `FeastBruiser` (`2.5%`).
- **10/10 abilities on Floor-10 winners (`n=37`) & F8+ (`n=170`)**:
  `Magic Missile` (`91.9%` / `94.7%`), `Summon` (`83.8%` / `81.8%`), `Ricochet`
  (`75.7%` / `55.3%`), `Plague` (`70.3%` / `76.5%`), `Shield` (`70.3%` / `74.7%`),
  `Feast` (`67.6%` / `67.6%`), `Bone Cannon` (`54.1%` / `51.2%`), `Betray`
  (`48.6%` / `47.1%`), `Swap` (`43.2%` / `54.1%`), `Rebirth` (`40.5%` / `46.5%`).
- **40/40 heroes (100% roster coverage)** appear in `game/assets/data/chains_seed_tower_10.json`.
- **15+ distinct winning fused chains** (no single recipe exceeds `3/37` clears):
  `BC->Su`, `Bt->Pl`, `MM->Su`, `Pl->MM`, `Sw->MM`, `BC->MM->Bt`, `BC->Rb`, `Bt->MM`,
  `Fe->MM`, `MM->Pl`, `MM->Sh`, `Pl->Fe`, `Rc->MM`, `Sh->MM`, `Sh->Pl`.
