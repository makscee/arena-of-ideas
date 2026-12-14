# Trial contract

These are playtest defaults for [the faces](cards.md). The earlier three left starts, expiring Shield and HP rules do not apply here.

## Shop and investment

Eight shops, +6 gold each, carry gold. Six different names drawn uniformly from unlocked tiers each round, with safeguards in the [guide](README.md). In shops 1, 3 and 7 only, if no qualifying card appears, replace slot six with a random eligible name. I and II cost 3, III and IV cost 4. Sell any card for 1. No refresh in this test. Move cards freely in the shop. Choose one cardinal arrow on purchase. It stays attached, even through movement. Generated Seeds point right.

1. In reading order, Orchards fill an empty square immediately below once. Then resolve the remaining Shop start effects in reading order. An absent target does nothing. Shop start effects acquired this shop wait until the next shop. Steal takes up to the stated Value. Eat removes the card permanently and adds its Value to the consumer. Only a successful consumption pays the fixed 3 gold.
2. Place purchases in vacant cells. Resolve Buy there. Resolve Sell before removal. Above and below are immediate. All shop changes and After battle growth persist. Gold never scales with V. An unqualified +1 changes Value.
3. Infuse once per shop, free. Pick two unfused cards, including duplicates. Keep the receiver's name, cell and arrow. Append the donor's effect, vacate its cell, and average **both** Values, rounding down. No Buy or Sell triggers. Keep original timings, with receiver first at equal timing within the same phase. Both use the shared Value. Shop end fires after all player actions.
4. Battle uses a copy. Apply After battle once per effect to the original board, even on unvisited cards. No battle destruction.

## Route and score

Columns A–D, rows 1–3. Enter A2 from the left, D1 from above, D3 from below, in order as unlocked. A missing entry loses that chain. Follow arrows one square. Edges, gaps and repeats stop the branch. Neighbors share an edge. A gap on the board counts as empty, off-board space never does.

Resolve one activation per side per tick. Opposite means the enemy card on that tick. Queue the printed direction, then straight on Fork or Axis, then weaker neighbors on Roots (including Overdrive in its V) in clockwise order from up. Bridge skips gaps along rays. Keep the first arrival at each square. Process in queue order, one visit per card across all branches, fresh visits next chain. First and Last refer to the whole chain. Next is the next pending activation, possibly on another branch. Wildfire counts earlier activations on your side, rounded up in pairs (0, 1, 1, 2, 2…).

- Buffs start at zero. Mana, Charge, Shield and ordinary battle Value changes carry between chains. Values have a floor of zero. Charge has no automatic payoff. Unaffordable costs skip just that effect, even inside Infuse. Bolt spends half rounded up, minimum 1 Mana. A full-pool spend takes the whole pool, even zero. Capacitor adds the smaller of V or current Charge. Echo refunds 1 per full pair of Charge in each spend. Refunds never trigger Overheat. Stealing isn't spending.
- Aura means your board, Global means both. They work off-route. Show both aura lists and a shared global list before the first tick. Squire copies the original Value above, then sum Abundance once. Snapshot Weaver and Eclipse at each chain start, adding copies. Apply one stacking rule throughout. Add bonuses that use V. Fixed auras of the same name apply just once, including global duplicates. Sun Mirror and Pact convert one for one. Tribute includes its own activation. After firing effects occur once per visit. Eclipse can strengthen its next chain by firing itself.
- Lock routes and simultaneous Curse amounts first. Apply both curses before other effects. Use that activation's resulting V for both fused lines. Resolve local effects in order, then simultaneous theft and Shield breaking against the resulting pools. Overdrive multiplies the next firing's Value for that chain. Equalizer replaces underlying Values and clears Banner and Vine bonuses in its column. Remove remaining temporary bonuses at chain end.
- Sum each chain's damage, then block it with opposing Shield one for one. Only actual blocks feed Sun Mirror. Excess Shield carries. Highest cumulative unblocked damage wins. Equal scores draw.
