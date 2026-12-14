# Arena of Ideas · Starter set handoff

> **Current design trial** — Start with [the 48-card pool](balance/pool/README.md), [card faces](balance/pool/cards.md) and [trial results](balance/pool/trials.md). The earlier brainstorm below is retained for comparison.


Saved 14 December 2026 · [games#68](https://github.com/makscee/games/issues/68)

## Start a fresh thread

> Read the final 4×3 section of DESIGN.md and this handoff. Keep the [Phosphor Open visual baseline](art/PHOSPHOR.md). Brainstorm mechanics and the smallest interesting opening pool with me. Start by comparing entry positions and chain progression. Show how two different first purchases change the second shop, the route and a response to one visible Champion. Keep this a design discussion. Leave tiers open.

Aim for about 80% building and 20% responding to opponents. Test whether a generally useful defensive choice can become a specific answer to the Champion over several shops. Avoid making scouting a separate chore.

No roster, costs, entry schedule or balance numbers have been approved. The visual replay is illustrative.

## What we are trying to fix

The current game is playable, but Maks rarely feels excited about a purchase, attached to an individual card or eager to see a chain resolve. Too many cards have an obvious best square or simply shift the same HP total. A good early purchase should change what a later offer means. A player should be able to explain a clever choice, anticipate a payoff, lose to a counter and imagine a different build for the next run.

Players should eventually be able to pitch simple cards that interact with many existing cards. Favor effects that work across colors and invite discoveries without a catalog of special pair recipes. A player should have reasons to rearrange even a full board. Defense against other players must matter.

## What carries forward

The final section of [DESIGN.md](DESIGN.md) is authoritative. Earlier sections describe previous versions. The playable Rust 3×3 game and the separate 50 designs in [the older JS trial](balance/README.md) use different rules. Neither supplies balance results for this prototype.

- **Four columns, three rows.** The earlier three left-edge starts make it easy to funnel every chain into one route. Test entries from different positions and a single opening chain that expands over rounds. Cards fire and follow mutable arrows. An empty square, board edge or already activated card ends that branch. Branches share the visited set. Each card gets at most one activation per chain and can fire again in the next chain.
- **Scoring.** In each chain, each side scores its damage that gets through the opposing Shield. Unused Shield expires. Highest total across the chains wins. No HP cutoff. Defense can also protect, disrupt or redirect routes. Regular opponents stay hidden before combat. The Champion is visible. Skip population statistics.
- **Growth and shopping.** Permanent investment can change a card or its place in a route. Buy, sell and shop boundaries can trigger effects. Value is the shared scalable number. Gold payouts never scale with Value. Generating a card to keep or sell is an option. Avoid recreating a Value-to-gold exchange through the number of sellable cards.
- **Infuse.** Two cards become one, freeing a cell. Keep both effects. Two numbered cards share the mean Value, `(A + B) / 2`. Spark 8 and Guard 2 become 5 damage and 5 Shield. The old Graft idea that discards one effect was explicitly corrected.

## What remains open

- **Tiers.** Maks wants to defer the decision. Compare the same cards offered freely, introduced in stages, or with an early card that suggests a plan. Separate timing of access from raw strength. Show how each changes a real opening.
- **Arrows.** Consider keeping the destination arrow and making branching an effect, versus inheriting both arrows. The concern is getting two effects, another route and a free square in a single move. Arrow distribution, rotation, branch order and how a chain enters a vacant first square need tests.
- **Value.** Qualitative effects may have no number or carry a Value that only other effects use. Rounding odd sums, minimum Value, timing of temporary changes and ordering of fused effects remain open.
- **Fusion and growth.** A two-effect limit, one Fusion per shop, identical cards doubling an effect, replacing Golden and restrictions on re-fusing were suggestions. Decide how purchases, transformation, copying and resurrection preserve the once-per-chain limit. A repeated effect could bypass that limit even when arrow traversal terminates.
- **Match and shop.** Simultaneous timing, ties, economy, prices, generated card eligibility, starting offers, campaign length and exact counterplay need design work. Do not silently import the old game's numbers.

## Suggested first planning pass

1. Ask independent agents to solve the same opening design problem. Each should bring a small opening shop, two credible purchases, a second shop that changes the choice and a plausible opposing board. Let them propose replacements for weak ideas.
2. Compare the sets blind on immediate appeal, distinct follow-up plans, routing choices, growth, interaction, recovery from missing a piece and readability. Look for an opening that always wins, an offer nobody wants, a single mandatory connector, or a combo that pays for itself forever.
3. Show Maks a few short choices. Include the card text, a tiny board with arrows, the tempting move, its cost and how an opponent can punish it. Ask which moments he would want to play. Keep the spreadsheet work with the agents.
4. After the picks, map each favorite to several partners and counters. Check what happens when two unrelated favorites are infused. Later, compare matched offers and opponents under different access rules. Track whether early cards stay relevant, rerouting changes outcomes and intended interactions actually happen. Distinguish hand examples from measured trials. Bot wins alone cannot establish enjoyment.

## Draft pool from the brainstorm

These 50 pitches belong to the discussion. Names, Values, effects, and even the size of the set are provisional. V below is the proposed starting Value. An effect can ignore V. Each color is a loose philosophy and cards may cross those boundaries.

### Solar · Order, formation and protection

| Card | V | Draft effect |
| --- | ---: | --- |
| Guardian | 4 | Gain V Shield. |
| Blacksmith | 1 | At shop end, permanently give the card below +1 Value. |
| Bastion | 3 | Neighbors cannot lose Value. |
| Sun Mirror | 3 | Reflect up to V damage blocked by your Shield this chain. |
| Sanctuary | 2 | Carry unused Shield into the next chain. |
| Monument | 2 | Gain V Shield per occupied neighboring square. |
| Squire | 2 | At battle start, copy the Value of the card above. |
| Equalizer | 4 | Set every card in this column to V for this battle. |
| Paladin | 3 | Deal V damage. Gain V Shield if your chain ends here. |
| Treasury | 2 | At shop start, create one Coin below if the square is empty. |

### Crimson · Ambition, speed and risks

| Card | V | Draft effect |
| --- | ---: | --- |
| Spark | 4 | Deal V damage. |
| Ember | 2 | Permanently gain 1 Value after activating in all three chains. |
| Wildfire | 2 | Deal V damage per card already activated in this chain. |
| Overdrive | 3 | Double the next card’s Value this chain. |
| Blood Pact | 6 | Deal twice V damage. Permanently lose 1 Value. |
| Berserker | 3 | Double your Value for the battle whenever you lose a clash. |
| Duelist | 3 | Deal V damage. Ignore Shield if first in the chain. |
| Recklessness | 3 | Destroy your Shield. Deal that much damage. |
| Frenzy | 2 | Also activate the neighbor with the lowest Value. |
| Last Word | 5 | Deal V damage and end this branch. |

### Emerald · Life, cultivation and space

| Card | V | Draft effect |
| --- | ---: | --- |
| Orchard | 2 | At shop start, grow a Seed in the empty square below. |
| Seed | 1 | After surviving a battle, permanently gain 1 Value. |
| Vine | 1 | The first time a neighbor grows each shop, grow by 1. |
| Mushroom | 2 | After battle, create a Spore in an empty neighboring square. |
| Ancient Oak | 3 | Gain V Shield per empty neighboring square. |
| Roots | 3 | Also activate neighbors with lower Value. |
| Bloom | 2 | Give all neighbors +V Value this chain. |
| World Tree | 3 | Permanently gain 1 Value when you sell a neighboring card. |
| Caterpillar | 1 | At shop start, grow by 1. At Value 5, become a Butterfly. |
| Butterfly | 5 | Your arrows skip empty spaces. |

### Cobalt · Knowledge, routes and disruption

| Card | V | Draft effect |
| --- | ---: | --- |
| Fork | 2 | Also continue in the direction the chain arrived from. |
| Bridge | 3 | Your outgoing arrows skip empty spaces. |
| Sculptor | 2 | On buy, rotate the card above clockwise. |
| Mirror | 3 | Use the opposite card’s Value this battle. |
| Inverter | 2 | Reverse the opposite card’s arrow this chain. |
| Saboteur | 3 | Disable the opposite card’s outgoing arrows this chain. |
| Exchange | 2 | On buy, exchange the Values of the left and right neighbors. |
| Archivist | 3 | Copy the first enemy effect activated this chain. |
| Portal | 2 | Continue from the opposite edge when reaching an edge. |
| Illusionist | 3 | Count as a neighbor of every other card in this row. |

### Violet · Sacrifice, inheritance and decay

| Card | V | Draft effect |
| --- | ---: | --- |
| Martyr | 4 | When destroyed, deal V damage. |
| Blood Altar | 3 | Destroy the card below. Deal V damage if successful. |
| Phoenix | 3 | Return after being destroyed once per battle. |
| Gravedigger | 2 | Permanently grow by 1 after a battle in which a neighbor died. |
| Parasite | 1 | At shop start, steal 1 permanent Value from the card above. |
| Necromancer | 2 | Restore the last destroyed ally to its original square if empty. |
| Banshee | 3 | Deal V damage per ally destroyed this battle. |
| Devourer | 2 | At shop end, consume the card to the left and inherit half its Value. |
| Curse | 2 | Reduce the opposite card’s Value by V this battle. |
| Death Choir | 3 | Destroyed allies perform their activation effects. |

## Keep these examples for discussion

- **Orchard and Blood Altar.** Sell a Seed, grow it, use it for Infuse or sacrifice it in combat. A proposed distinction is that battle destruction resets while shop consumption is permanent. A Seed that returns after battle still occupies its square when the next shop opens. Check this timing before promising repeated income.
- **Generated cards.** Proposed fixed sale price of 1 gold. A Coin could give a small Shield benefit and a Spore could deal damage without reproducing. One proposed safeguard is that newly generated cards skip the current opening pass. With an Orchard needing an empty square immediately below, each three-cell column can yield at most one Seed per opening. The four-Seed ceiling applies only to this layout and rule.
- **Roots and World Tree.** Growing the source unlocks new routes. Growing a neighbor can make it too strong to receive the activation.
- **Fork and Bridge.** A turning chain can continue straight too and cross gaps. Check converging branches and whether Bridge duplicates Butterfly.
- **Sanctuary and Recklessness.** Save Shield across chains, then convert it to damage. Opponents can disrupt the route or strip Shield first.
- **Blood Pact and Ember.** Check the arithmetic. Losing 1 per activation and growing by 1 after all three is a net loss of 2. This combination needs another source of growth to sustain itself.
- **Economic alternatives.** One discounted purchase, a free reroll, choosing a basic card or replacing an offer can affect the shop without a direct gold payout. Check whether selling or copying them can create an infinite cycle.
