# First pool identity audit

[identities.csv](identities.csv) lists 101 candidates in [inventory](originals.csv)
order. Use the exact name, including underscores, to join an offer to its portrait.
Every row retains the 1.8.2 name and the pinned expression. The [mission](MISSION.md#restore-the-inputs)
identifies the two Git revisions and how to read a unit.

* **75 reused** keep their House, including all 11 Death Knights under the new
  name Death. This describes identity only. Offers can have different mechanics.
* **26 reassigned** are trial choices. Their reasons connect an old role, name
  or shape to a current House. Ability examples illustrate the fit. Builders
  still choose the actual ability, trigger and numbers.
* **No missing portraits or new identities.** There are 93 distinct expressions.
  Five groups share a drawing. Each member of a group wears a different colour.

| Shared expression | Houses in the same order |
|---|---|
| Absolver, Passer | Medics, Mages |
| Alchemic_Bat, Bat, Rogue_Bat | Warlocks, Vampires, Rogues |
| Balancer, Trimmer | Dragons, Vampires |
| Digger, Divinity, Wane, Wither | Rogues, Dragons, Vampires, Death |
| Doctor, Priest | Medics, Paladins |

Each House has enough candidates for at least four carriers per ability.
For example, the nine Warlocks can split four and five between Bone Cannon
and Bomb. The fourteen Rogues can divide four, five and five among three
abilities. Shop access and balance need actual pools and simulations.

## Repeat from the repo root

```sh
python3 alchemy/first-pool/identity_check.py
# Optional, repeat --pool for each v2 roster to check its names and colours.
python3 alchemy/first-pool/identity_check.py --pool target/first-pool/reference/content.json
# Needs NumPy, a native GPU adapter and the locked Cargo dependencies cached.
python3 alchemy/first-pool/identity_check.py --render target/first-pool/identities
cargo test --locked -p arena --bin alchemy
```

The first check verifies the inventory, current catalogue and expressions,
House assignments, ability names and colours, target labels and registered masks.
The [native probe](identity_render.rs) calls the game's tinted shader registry,
which compiles the original expressions. It supplies an idle quad and material
values to the battle fragment shader at radius 55. Each sample covers the
central 128 × 128 pixels. The three shader times are 1.35, 2.95 and 4.55.

Open `icons.svg` for the 18 masks at 64, 32 and 16 pixels. The two new drawings
and four existing trial letter labels are covered in [credits](../../game/src/alchemy/icons/CREDITS.md).
In `forms-0.svg` through `forms-2.svg`, each portrait is paired with the guest
that obscures it most. The percentage is the host's remaining share of its
original opacity, summed over all pixels and samples. For host alpha H and
guest alpha G, this is sum(H × (1 − G)) / sum(H). The sheets superimpose
settled layers. `pairs.csv` ranks all 9,210 ordered cross-House pairs.

## Browser checks for each finalist

The native samples showed Doctor and Priest sharing almost the entire outline
(4.9% of the host left in either order). Zombie_Bat left 5.6% over each other
bat. Master, Rat and Morbid went very faint during their cycles. Check these
in motion when included. Compare both layer orders after legal fusion and
check names, rings and attached abilities while the unit is still and moving.
The opacity measure alone cannot establish readability.

Rebuild the trial's gallery cast after roster or colour changes. Check the
shop and gallery for grey Robots, teal Medics and green Death. Compare
Break with Shield and Cleanse with Vitality at small size. Confirm that
the four existing trial labels (Grow, Rob, Siphon and Thorns) remain legible.
