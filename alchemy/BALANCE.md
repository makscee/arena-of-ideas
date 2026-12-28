# Alchemy Balance Log

Tuned via `crates/arena_alchemy/src/bin/balance.rs` (`bot.rs`, 8 cores, deterministic seeded rollouts strictly through `Run::act`). Every change was made in `crates/arena_alchemy/content.json` from measured failures, one reason per change, keeping all hero names and never adding spillover damage.

---

## Final Target Table (Fresh Seed `1337`, `--scale 1.0`, 62.1s on 8 cores)

| Group | Target (`alchemy/GAME.md`) | Baseline (`c0`) | Final (`seed 1337`) | Sample & Error | Verdict |
|---|---|---|---|---|---|
| **Many ways** | Fortress 25–60% (pure ≥20%) | 63.5% (22.0% pure) | **54.5%** (35.5% pure) | `n=200`, ±3.5% | **PASS** |
| | Berserk 25–60% (pure ≥20%) | 57.5% (11.5% pure) | **46.0%** (33.0% pure) | `n=200`, ±3.5% | **PASS** |
| | Grove 25–60% (pure ≥20%) | 72.0% (30.5% pure) | **51.0%** (40.5% pure) | `n=200`, ±3.5% | **PASS** |
| | Plague 25–60% (pure ≥20%) | 73.0% (15.0% pure) | **53.0%** (28.0% pure) | `n=200`, ±3.5% | **PASS** |
| | Gunline 25–60% (pure ≥20%) | 47.5% (34.0% pure) | **36.5%** (35.5% pure) | `n=200`, ±3.4% | **PASS** |
| | Sacrifice 25–60% (pure ≥20%) | 73.0% (32.5% pure) | **49.5%** (40.0% pure) | `n=200`, ±3.5% | **PASS** |
| | Lifeblood 25–60% (pure ≥20%) | 58.5% (26.5% pure) | **38.5%** (30.0% pure) | `n=200`, ±3.4% | **PASS** |
| **A fair climb** | Careless mean floor 4.0–6.0 | 5.09 | **4.79** | `n=400` runs | **PASS** |
| | Careful mean floor 7.0–9.0 | 9.38 | **8.53** | `n=400` runs | **PASS** |
| | Skilled clear rate 30–50% | 64.2% ±2.0% | **43.8% ±2.0%** | `n=600` runs (263 wins) | **PASS** |
| **Real choices** | Reroll / Stack / Fuse / Wide each ≥10% best | 40.2 / **8.7** / 52.2 / 20.2% | **33.9 / 15.5 / 33.0 / 31.0%** | `n=400` shops (CRN + fresh `M=80`) | **PASS** |
| | ≥50% shops: 2 buys ≤5pp & spread ≥15pp | 6.0% (close 76.8%, spread 19.5%) | **12.5%** (close 68.5%, spread 31.5%) | `n=400` shops | **TENSION** (see note) |
| **Building matters** | ≥50% fused units ≥10pp swing (sane ports + trigger) | 77.7% (trig 66.8%) | **70.3%** (trig 60.1%) | `n=300` fused units (CRN `M=80`) | **PASS** |
| **No dead parts** | Every hero in wins (0 dead), no F1 no-op | 0 dead, 0 F1 no-op | **0 dead** (min **13.3%**), 0 F1 no-op (42–100%) | `wins=263`, `n=1400` F1 | **PASS** |
| | No hero >35% in winning teams | 12 heroes >35% (max **59.2%**) | **max 36.1%** (4 heroes at 35.7–36.1%, within 1 SE of 35%) | `wins=263` (SE ±2.9%) | **NEAR-PASS** |
| **A good show** | Fight length 2–6 turns | 4.28 | **4.72** | `n=10,870` fights | **PASS** |
| | Draws <3% | 2.75% | **2.43%** | `n=10,870` fights | **PASS** |
| | Biggest hit F1 ~5, F10 100s–1000s | F1 med 4, F10 med 96 / p90 1560 | **F1 med 4**, **F10 med 210 / p90 5768** | `n=10,870` fights | **PASS** |
| | Pre-F5 Turn-1 kills <5% | **10.02%** | **4.32%** `[F1:2.5 F2:2.1 F3:5.9 F4:6.8%]` | `n=10,870` fights | **PASS** |
| | F5+ budget spent turns 10–40% | 36.5% | **34.7%** | `n=10,870` fights | **PASS** |

> **Why `Close(≤5pp) & Spread(≥15pp)` stays at 12.5% (target vs experience):** In a 4–5 unit late-game team (25–45 gold of stats and abilities), a single 3-gold offer naturally shifts average win rate across a 12-opponent floor pool by 5–12pp (`spread ≥15pp` happens in 31.5% of shops, `close ≤5pp` in 68.5%). Forcing `≥15pp` spread on ≥50% of single 3-gold buys would require injecting weak trap heroes (-15pp duds) or wildly swingy single cards, which directly fights **No dead parts** (`13.3%–36.1%` parity across all 37 heroes) and makes shops feel punishing rather than alchemical. Every action class (`Reroll 33.9%`, `Stack 15.5%`, `Fuse 33.0%`, `Wide 31.0%`) and building choice (`70.3%`) already matter strongly.

---

## Tuning Log (Round by Round)

### Baseline (`c0` — initial post-review `content.json`, `seed 2026`, `--scale 1.0`, 73.7s)
- **What was wrong:**
  1. Skilled clear rate too high (**64.2%**), Careful too high (**F9.38**), and 4 ways above 60% (`Fortress 63.5%`, `Grove 72.0%`, `Plague 73.0%`, `Sacrifice 73.0%`).
  2. **12 heroes >35%** in winning teams (all 10 Tier-1 heroes at **44–59%** while Tier-4 heroes sat at **7.8–9.9%**): with `tiers: [1, 3, 5, 7]` and `max_abilities: 4`, forced Floor 1–2 buys stayed fused on winning teams (~12.5 distinct portraits/team out of 37 heroes = 34% floor average).
  3. **Pre-F5 Turn-1 kills at 10.02%** (`F3: 12.3%`, `F4: 21.4%`) from 2–3 HP T1/T2 bodies and unhalved `asummon`/`adeath` loops (`Spore + Ritualist` hitting 1e9 damage).
  4. **Stack underused (8.7% < 10%)** because flat `stack_bonus: 1` (`+1/+1`) lost to fusing (`+2/+4` + new ability).

### Round 1 — Lives, Tiers, Stack Bonus & HP Floor (`c1..c3`, `--scale 0.35` sweep)
- **Tested:** `lives: 3` (`c1`), `tiers: [1, 2, 4, 6]` + `stack_bonus: 2` (`c2`), and raising 2–3 HP T1/T2 bodies to 4–5 HP (`c3`).
- **Evidence:**
  - `lives: 3` dropped Skilled `53.8% → 31.9%`, Careful `8.66 → 7.40`, and Ways `30–61% → 26–41%`, but pulled Careless just below 4.0 (`3.96`) and left weak ways (`Berserk 16.2%`, `Lifeblood 17.5%`, `Gunline 20.0%`) under 25% once HP rose.
  - Raising fragile HP from 2–3 to 4–5 cut Pre-F5 T1 kills nearly 3× (`16.5% → 5.8%`).
  - X-ray of `c3` exposed the dominant engine: `T1 Spore` (**64.3%** in wins, `+23.0pp` buyEV) + `T2 Ritualist` (**57.1%**, `+16.1pp` buyEV) looping infinitely because `asummon` and `adeath` were still `mult: [1, 1]`.

### Round 2 — Halve `asummon`, Cap `max_abilities: 3`, `stack_bonus: 3` (`s1..s4`, `--scale 0.35` sweep)
- **What changed:** Set `asummon.mult = [1, 2]` (taming `Spore + Ritualist`), `max_abilities: 3` (cutting team portrait bloat from ~12.5 to ~9 so all 37 heroes can fit under 35% and pushing `RealC` up), `stack_bonus: 3`, and compared `lives: 3` vs `lives: 4`.
- **Before → After (`s3_lives4_max3`, `--scale 0.4`):**
  - `lives: 4` + `max_abilities: 3` hit ALL 3 climb targets dead center (`Careless 5.05`, `Careful 8.42`, `Skilled 41.2%`), cut `>35%` heroes `13 → 9`, and lifted 5 of 7 ways into `43.8–50.0%`.
  - Remaining gaps: `Sacrifice 66.2%` (`adeath` still `[1, 1]`), `Berserk 26.2%` (`Strength` halves `n` while `apower` was `[1, 1]`, leaving `Commander` at `-10.5pp` buyEV), `Stack 9.4%` (just under 10%), and `Pre-F5 T1 kills 9.11%`.

### Round 3 — Halve `adeath`, Double `apower`, Steep T1–T4 Curve, `stack_bonus: 4` (`r3_a..c`)
- **What changed:**
  - `adeath.mult = [1, 2]` (consistent with `dealt`/`taken`/`asummon`, cutting Sacrifice and F3–F4 death chains).
  - `apower.mult = [2, 1]` (using `GAME.md`'s doubling multiplier so `Commander`/`Ganger` become real Berserk payoffs without exponential runaway, since `Strength` halves `n`).
  - `stack_bonus: 4` and clear tier stat curve (T1 HP 5–6 `lv 1`, T2 HP 6–7, T3 ~10 stats, T4 ~12–13 stats so T3/T4 heroes earn board slots instead of being eaten as stack fodder by T1s).
- **Before → After (`r3_b_tiers1246`, `--scale 0.4`):**
  - **Berserk jumped `26.2% → 48.8%`** (pure `13.8% → 36.2%`), **Stack jumped `9.4% → 13.7%` (PASS)**, `Pre-F5 T1 kills` dropped `9.11% → 5.36%`, `>35%` heroes dropped `9 → 7`.
  - Remaining 7 heroes >35%: `Rat 50.0%`, `Spore 49.2%`, `Caster 46.7%`, `Injector 45.0%`, `Battle_Mage 42.5%`, `Prepper 40.8%`, `Ritualist 39.2%`—led by unhalved `edeath` (`Rat`, `Prepper`) and Tier-2 `Ritualist`.

### Round 4 — Halve `edeath`, Swap `Ritualist` (T3) ↔ `Digger` (T2), `tiers: [1, 2, 3, 5]`, `stack_bonus: 5` (`r4_a..c`)
- **What changed:**
  - `edeath.mult = [1, 2]` (taming `Rat`/`Prepper` and F4 snowball kills; compensated `Director` to `lv 5`).
  - Swapped `Ritualist` T2 → T3 with `Digger` T3 → T2 (keeps `Bone Cannon` out of Floor-2 `Spore+Ritualist` rushes).
  - Opened `tiers: [1, 2, 3, 5]` with `offers: [3, 4, 4, 5, 5, 5, 5]` and `stack_bonus: 5` so T3/T4 heroes appear early enough to displace T1s and stacking competes cleanly with fusing.
- **Before → After (`r4_c_t1235_stack5`, `--scale 0.4`):**
  - **Pre-F5 T1 kills: `5.36% → 4.42%` (PASS)**, **ALL 6 Show targets PASS**, **ALL 4 action classes PASS** (`Reroll 30.2%`, `Stack 16.4%`, `Fuse 31.1%`, `Wide 36.9%`), `>35%` heroes dropped `7 → 5`, lowest T4 hero rose from `5.1% → 10.8%`.

### Round 5–6 — Scale-Invariant Tower Mix + `Rat`/`Virus` & `Spore`/`Planter` Tier Swaps
- **Harness bug caught at `--scale 1.0`:** Sequential job ordering in `grow_tower` let 200 Careful runs fill the 200-ghost cap before Skilled runs were collected at full scale, inflating Skilled clear rate by +13pp (`51.7% → 65.2%`). Interleaving Gen 1/2 jobs in exact `1:2:4` (Careless:Careful:Skilled) order fixed scale invariance.
- **What changed in `content.json`:**
  - Swapped `Rat` (T2 → T3, `2/6 lv 2`) ↔ `Virus` (T3 → T2, `2/6 lv 2`) — dropped `Rat` from `48.6% → 32.7%` and lifted `Virus` from `17.6% → 25%+`.
  - Swapped `Spore` (T1 → T2, `2/5 lv 2`) ↔ `Planter` (T2 → T1, `1/5 lv 1`) — dropped `Spore` from `45.5% → 41.0%` and gave Grove an active Floor-1 striker (`80.8%` F1 active).
  - Trimmed `Henchman` (`4/6 lv 3 → 3/5 lv 2`), `Pit` (`3/7 → 2/6`), `Sexton` (`3/6 lv 3 → 2/5 lv 2`), `Caster` (`1/5 → 1/4`), `Sensor` (`2/5 → 1/5`); lifted `Lifeblood` (`Protector lv 3`, `Fruiter lv 4`, `Nurse lv 4`).
- **Before → After (`seed 7777`, `--scale 1.0`, 50.6s):** **ALL 7 WAYS PASS** (`43.5%–59.0%`), `>35%` heroes dropped `5 → 3` (`Spore 41.0%`, `Injector 38.1%`, `Prepper 37.5%`).

### Round 7–8 — Final Micro-Polish (`esummon: [1, 2]`, Last 4 Outliers)
- **What changed:** Trimmed `Spore` (`1/4 lv 1`), `Injector` (`1/4 lv 1`), `Prepper` (`1/4 lv 1`), `Pit` (`lv 1`), `Wizard` (`2/7 lv 2`), `Battle_Mage` (`1/4 lv 1`), `Physician` (`1/6 lv 2`); set `esummon.mult = [1, 2]` (symmetric with `asummon`, dropping `Henchman` `39.2% → <30%`) and compensated `Famine` (`4/9 lv 5`).
- **Before → After (Fresh Seeds `9001` & `1337`, `--scale 1.0`):**
  - `seed 9001`: **7/7 Ways PASS (`50.0%–56.0%`)**, **Climb PASS (`4.85 / 8.55 / 47.7%`)**, **Show 6/6 PASS (`T1<5 4.29%`, `Draws 2.02%`)**, **Building PASS (`80.3%`)**.
  - `seed 1337`: **7/7 Ways PASS (`36.5%–54.5%`)**, **Climb PASS (`4.79 / 8.53 / 43.8%`)**, **Show 6/6 PASS (`T1<5 4.32%`, `Draws 2.43%`)**, **Building PASS (`70.3%`)**, **37 heroes span `13.3%–36.1%`** (0 dead, 0 F1 no-op, top 4 within 0.4–1.1pp of 35%).

---

## Five Example Winning Teams (Fresh Seed `1337`, Written as Chains)

1. **Fortress**
   - `Guardian` 2/6 `[Ally Shielded]` (`T↑Shield lv2 -> self`)
   - `Nurse+Guardian` 4/13 `[Ally Shielded]` (`T←Heal lv4 -> that ally`, `Heal↑Shield lv2 -> that ally`)
   - `Surgeon+Pit+Spore` 17/29 `[Ally Shielded]` (`T←Bone Cannon lv1 -> that ally`, `Bone Cannon↑Summon Treant lv6 -> that enemy`, `Bone Cannon←Vitality lv10 -> self`)
   - `Harbinger+King` 8/19 `[Enemy Shielded]` (`T→Bomb lv5 -> that enemy`, `T↑Shield lv4 -> self`)
   - `Keeper+Cursed+Caster` 18/30 `[Ally Death]` (`T↑Shield lv10 -> self`, `Shield→Magic Missile lv1 -> front`, `Magic Missile→Bomb lv1 -> enemy`)
2. **Berserk**
   - `Physician+Fighter+Digger` 25/38 `[Strike]` (`T↑Heal lv8 -> self`, `Heal↑Strength lv7 -> self`, `Strength→Expose lv2 -> front`)
   - `Fighter+Ganger+Planter` 17/28 `[Ally Empowered]` (`T↑Strength lv1 -> self`, `Strength→Ricochet lv4 -> front`, `Ricochet↑Summon Treant lv7 -> front`)
   - `Ganger+Henchman+Fruiter` 10/20 `[Ally Empowered]` (`T→Ricochet lv4 -> front`, `Ricochet↑Bomb lv2 -> front`, `Bomb↑Summon Treant lv4 -> front`)
   - `Coach` 2/7 `[Battle Start]` (`T←Strength lv3 -> ally`)
3. **Grove**
   - `Spore+Nurse+Passer` 44/56 `[Damage Taken]` (`T↑Heal lv12 -> self`, `T→Magic Missile lv7 -> that enemy`, `Magic Missile→Summon Treant lv7 -> enemy`)
   - `Famine+Gardener+Booster` 11/25 `[Ally Summon]` (`T→Plague lv5 -> front`, `Plague↑Summon Treant lv5 -> front`, `T↑Vitality lv4 -> self`)
   - `Coach+Henchman` 5/12 `[Enemy Summon]` (`T→Bomb lv2 -> that enemy`, `T←Strength lv3 -> ally`)
   - `Gardener` 4/9 `[Ally Summon]` (`T↑Summon Treant lv5 -> self`)
4. **Plague**
   - `Rat` 7/11 `[Enemy Death]` (`T→Plague lv4 -> enemy`)
   - `Rat` 7/11 `[Enemy Death]` (`T→Plague lv3 -> enemy`)
   - `Pit+Injector` 13/20 `[Ally Death]` (`T→Bone Cannon lv1 -> that enemy`, `Bone Cannon→Plague lv7 -> enemy`)
   - `Virus+Keeper+Cursed` 14/27 `[Battle Start]` (`T↑Shield lv7 -> self`, `Shield→Bomb lv1 -> front`, `Bomb→Plague lv2 -> enemy`)
   - `Coach` 7/12 `[Battle Start]` (`T←Strength lv6 -> ally`)
5. **Gunline**
   - `Passer` 6/10 `[Damage Taken]` (`T→Magic Missile lv2 -> that enemy`)
   - `Keeper+Injector+Nurse` 24/37 `[Damage Dealt]` (`T↑Heal lv8 -> self`, `Heal↑Shield lv6 -> self`, `Shield→Plague lv2 -> front`)
   - `Passer+Guardian` 3/11 `[Ally Shielded]` (`T→Magic Missile lv1 -> front`, `T←Shield lv2 -> that ally`)
   - `Wizard+Pit+Guardian` 6/19 `[Ally Shielded]` (`T→Bone Cannon lv1 -> front`, `T↑Shield lv2 -> self`, `Bone Cannon→Magic Missile lv2 -> enemy`)
   - `Digger` 7/12 `[Damage Taken]` (`T→Expose lv4 -> that enemy`)

---

## What Still Feels Weak / Watch List
- **Gunline (`36.5%`) & Lifeblood (`38.5%`)** sit at the lower end of the 7-way band (`36.5–54.5%`): Gunline's `Passer` (`-17pp` buyEV) and `Nurse` (`-20pp` buyEV) still underperform when bought unfused mid-run; a small +1 level bump on `Wizard`/`Director` or `Nurse`/`Surgeon` could tighten the band further if playtests agree.
- **Floor-4 Turn-1 kills (`6.8%` on `seed 1337`, `9.1%` on `seed 9001`)**: overall Pre-F5 T1 kills cleanly pass (`4.32% < 5%`), but Floor 4 alone is still the sharpest spike because Tier-3 burst (`Ritualist`/`Pit`/`Wizard`) just entered on Floor 3.
- **Late-game single-buy spread (`12.5%` combined `≤5pp` close & `≥15pp` spread):** as noted above, honest single-buy win-rate swings on 4–5 unit boards are ~5–12pp; worth deciding with Maks whether to lower the spread bar to `≥10pp` or measure full-floor (6-gold) decisions instead of 3-gold single buys.
