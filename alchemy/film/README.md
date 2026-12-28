# Three runs to film

Run the search again from the repository root with the current content and tower.

```sh
CARGO_TARGET_DIR="$PWD/target" cargo run --release --locked -p arena_alchemy --bin film
```

The default search plays 960 seeds across seven committed strategies with five workers. An optional count after `--` expands the search. It keeps winning skilled-bot openings, then tries shorter continuations with up to 60 alternatives per shop and four histories carried forward. Every purchase, freeze, placement and fight uses the normal game state. Each script includes `StartFight` as its last action on every floor. Gold and enemy are the opening shop state. Lives are counted after combat. `total` is the story score, higher first.

```sh
CARGO_TARGET_DIR="$PWD/target" cargo test --locked -p arena_alchemy --bin film
```

The test replays each JSON file with `Run::act`, checks every field, follows the opening hero by ability key through both fusions, and verifies that the champion wins if that hero is removed. **★** marks a decision that flips a loss to a win. The test removes just that action and repeats the fight with the same opponent and seed. The time estimates allow 1.2 seconds per action including Fight, plus 2 seconds per battle and 0.5 seconds per trigger, capped at 14 seconds per battle. Actual mouse and animation timing can differ.

## [01 · Sacrifice](01.json) · seed 1234852 · about 2m 37s

**First pick for the film.** Prepper grows every time an enemy dies. On floor five, watch Vitality move to the left of Bone Cannon. Every HP spent on a shot now multiplies the HP that comes back. Fruiter turns that gain into a new Treant for the next shot.

| Floor | Result | Decision and payoff |
|---|---|---|
| 1 | Win | Stack two Preppers. Six power kills each front unit in one strike, and every kill adds five HP. |
| 2 | Loss | Reroll for Physician and put the healer in front. It survives the first two hits, giving the enemy Fighter time to grow from 2 power to 11. |
| 3 | Win ★ | Buy Fruiter and Gaffer, then **move Prepper to the front**. Gaffer's opening shot and Prepper's strike kill Physician. The HP gain wakes Fruiter, which sends in a 9 HP Treant. |
| 4 | Win ★ | Fuse Prepper into Gaffer and switch back to Enemy Death so Split Shot repeats. Add Detective and **buy Pit**. Pit gets a battle under its belt while the Treants hold the line. Freeze Sexton. |
| 5 | Win | Fuse Pit into the pair, keep Enemy Death and move Vitality left off Bone Cannon. Buy Sexton and stack Gardener onto Fruiter. The first shot spends Sexton's five HP. Vitality fires five times, adding 25 HP, and Fruiter grows a Treant. |
| 6 | Win ★ | Sell Physician, buy Surgeon and **send Sexton to the back**. It lives long enough to revive three allies, including Fruiter. A 49 HP Treant powers a 36 × 49 hit. |
| 7 | Win | Stack Planter onto Fruiter. Sexton keeps the team alive until turn six. Fruiter grows a 55 HP Treant, and Expose doubles the cannon's 16 × 55 to 1,760. |
| 8 | Win ★ | Stack Pit and Prepper, then **put the cannon first**. Enemy summons give the team plenty of targets. On turn four a 35 HP Treant powers a 368 × 35 shot for 12,880. |
| 9 | Loss | Trade Detective for Gardener to make more Treants. The enemy raises Skeletons with 50 and 90 HP. The cannon runs out of allies and a 240 HP Skeleton seals the loss. |
| 10 | Win ★ | Stack Booster, sell Surgeon and **lead with Coach**. Coach takes the opening blow. Turn two starts at 50 against 173 in HP plus Shield. The cannon spends Gardener's nine HP, gains 153 and wakes Fruiter. Its Treant has 115 HP left when the cannon spends it for the final 1,725 hit. |

## [02 · Plague](02.json) · seed 1235144 · about 1m 54s

**The easiest run to follow.** Watch who stands in front. The Injector needs one strike to turn an enemy into the team's next defender. Four fights depend on moving the right hero forward.

| Floor | Result | Decision and payoff |
|---|---|---|
| 1 | Loss | Buy Injector and put Prepper in front to buy time. The stacked Passer kills Prepper in one hit. Injector gets only one chance to infect it. |
| 2 | Win ★ | Reroll, stack Virus onto Injector and **move Injector first**. Its opening strike leaves nine Plague on the front enemy. A 9 HP Skeleton rises and takes the next two turns. |
| 3 | Win | Fuse Injector into Prepper and choose Strike. Buy Passer and Digger. Digger absorbs the first hit. Each strike now adds HP and infects the foe, and 20 Plague gets through the opposing shield. |
| 4 | Win | Fuse in Passer. Move Magic Missile to Plague's right side, stack Booster and freeze Injector. The missile hits a second enemy for 17 while Plague builds to 32 on the first. |
| 5 | Loss | Stack the saved Injector and a Prepper. The bigger hit still lands on a Treant. The enemy keeps replacing its front row, and a 66 hit ends the fight. |
| 6 | Win ★ | Stack Detective onto Digger but **let the fused unit lead**. Its 23 power kills the front enemy, its missile hits the back for 28, and the new Skeleton clears the rest. |
| 7 | Win ★ | Buy Booster and stack Caster. **Move Digger ahead again** to take the opening barrage. The survivor faces five enemies with just 20 HP, then raises a 32 HP Skeleton that wins the last three exchanges. |
| 8 | Win ★ | Stack Wizard and add Detective. **Put Injector first** so it strikes before it falls. Its 37 HP Skeleton inherits the fight, and Booster gives it another 23 HP. |
| 9 | Win | Add Battle Mage, sell Booster and buy Spore. The first kill now starts a second attack. Ricochet lands 38 hits on the next enemy, and the Skeleton finishes the third. |
| 10 | Win | Stack Famine and lead with Spore. Its opening damage wakes Detective. The champion starts turn two ahead 158 to 30 in HP plus Shield, but Expose doubles the 51 missile to 102. A 47 HP Skeleton and 90 Ricochet hits follow. |

## [03 · Grove](03.json) · seed 1235507 · about 1m 56s

**The clearest final comeback.** Planter makes a new front unit every time it strikes. Once Shield and Bone Cannon join the chain, that Treant can protect the team or become a 45-hit volley.

| Floor | Result | Decision and payoff |
|---|---|---|
| 1 | Win | Buy Injector and Planter. Three infections kill the enemy healer and raise a 6 HP Skeleton. Planter waits in the back and qualifies for fusion. |
| 2 | Loss | Reroll for Guardian and move Planter up. A 2 HP Treant buys a turn, but the enemy Keeper blocks the opening hits. Guardian has no friendly shield to react to yet. |
| 3 | Win ★ | Fuse Planter into Guardian, switch to Strike and move Shield left to protect the summoner. **Buy Ritualist** and freeze Spore. Each 4 HP Treant now powers a 3 × 4 shot. |
| 4 | Win | Fuse Ritualist into the pair and stack the frozen Spore. After Injector falls, Planter creates a 12 HP Treant, shields itself for 14, then fires 15 × 12 into the 38 HP enemy. |
| 5 | Win ★ | Stack both Pits and **move Planter forward**. Bone Cannon spends the weaker Injector for 27 × 4 damage. The 22 HP Treant stays alive to finish the fight. |
| 6 | Loss | Reroll and stack Protector and Spore. The 1,353 hit looks huge but lands on one summon. Six enemies are still standing at the start of the final turn. |
| 7 | Win | Reroll for another Spore and add Cursed. The opening bomb damages the whole enemy line. A 39 HP Treant takes over and finishes three smaller enemies. |
| 8 | Win ★ | **Buy Henchman** to punish summons. Henchman arms two enemies that explode, and the second Treant lives long enough to finish the fight. |
| 9 | Win ★ | Stack Planter and **buy Commander** for another body. By turn three only the fused hero remains. Its new 45 HP Treant becomes 53 × 45 damage. |
| 10 | Win | Stack Rat onto Injector, sell Cursed and buy Virus. The cannon spends Henchman first. On turn four Planter stands alone against four, down 37 to 189 in HP plus Shield. Each strike now grants 50 Shield and spends a fresh Treant for 2,385 damage. Four volleys win the tower. |
