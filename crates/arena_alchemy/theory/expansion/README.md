# A private expansion trial

Maks asked on 29 December 2026 to run all six phases overnight. The approved
game still loads the same 37 offers and tower. Only the private build receives
a proposal. The main measurement plan is in [DECISIONS.md](../DECISIONS.md).

## What comes from the author

The authoring inputs are the original Arena 1.8.2 units, Houses, portraits
and scenarios in git object `aaa319acf7fc1eed930d97959b9982d439a948b6`.
[provenance.csv](provenance.csv) records the source path, event, target and
verb for every candidate. Rebuild the table with `python3 provenance.py`.
The original ability offset in that file belongs to the 2024 level system.
[screen.json](screen.json) contains the initial **experimental** numbers.

This is a study of adding those ideas to the constellation game. It uses
today's ability definitions and trigger rules.

- Ally Death listens to a neighbour. Ally Summon hears a different summoner
  anywhere. Expose uses level, and the current Plague raises a Skeleton.
- **Thorns** uses the simulator's existing retaliation once per opposing
  attacker per batch of hits. Thorns never answer Thorns.
- **Rob** and **Siphon** use the already implemented experiments from
  `6213d9209`. Rob takes up to n from the largest of added Shield, power
  and max HP. It hits if none exists. The 2024 Rogues took positive
  statuses. This trial also protects the original stats of summoned bodies.
  Siphon hits for n and adds n to the caster's HP, keeping surplus as
  overheal. Only surplus wakes Ally Healed. In 2024 it drained a capped
  amount directly. These are explicit assay interpretations, no changes
  to an approved live hero.
- **Blessing** and **Grow** both grant power and max HP, keeping the wound.
  HP and power are applied together and heard once each, in that order.
  Every repeat adds the same amount, rounded up after conversion. No
  conversion changes the number inherited by the next node. Identical
  outcomes for Pleader and Folla at equal stats are a useful check on
  false novelty from different names and colours.
- Scavenger hears any other death on either team. Distractor hears an ally
  using Rob, including the fallback hit. Both source events are in the
  archived units. Like Battle Start they enter with 0 and add levels.
  Neither grants an extra activation. These new trigger mappings, the
  conversion, stats, levels, tiers and available child arrows are trial
  choices. No timed cast, extra attack, change to movement or extra budget.
- No names, portraits or extra ability concepts were generated. Leech was set aside
  because its 2024 listener hears **its own** damage while Damage Dealt
  today means a neighbour. Apostate wants the allied front, while the
  current Ally Death arrow goes to a random ally.

## Cheap screen, followed by real shops

Run the following from the repository root with a dedicated target
directory. `D/fields` contains the four development panels of the
37-hero study. `O` is an empty working directory.

```sh
T=crates/arena_alchemy/theory
Z=$T/expansion
cargo build --locked --release -p arena_alchemy --bin balance --bin alchemy \
  --example calibrate --example probe --example choice --example coverage \
  --example duels --example answers --example yardstick
python3 "$Z/provenance.py" | diff - "$Z/provenance.csv"
python3 "$T/assess.py" "$Z/screen.json" "$O/validate" --mode validate --separate
python3 "$Z/tune.py" run "$O/calibration" --fields "$D/fields" --blocks 0 1 2 3 --boards 24
python3 "$Z/tune.py" summarize "$O/calibration"
python3 "$Z/trials.py" screen "$O/selection" --calibration "$O/calibration" --jobs 2
python3 "$Z/trials.py" compare "$O/selection" --fields "$D/fields" --jobs 2
```

[calibrate.rs](../../examples/calibrate.rs) replaces the same seat on up
to 24 recorded teams at tier entry, next floor and floor nine. It picks
a position on five practice opponents and scores against up to ten
different opponents, with both initiatives. Also score the same position
with a silent trigger. All comparisons use common draws. This answers
a limited question about standalone battle utility in existing formations.
It cannot value a fusion, shopping, a new partner or the lost offer.

[tune.py](tune.py) enumerates legal bodies and levels for each candidate,
also testing four conversion rates for the two paired buffs. The tuning
loss compares win rate with the median current piece of the tier, weights
entry, next floor and floor nine at 38%, 32% and 30%, and penalizes low
activation and draw-heavy or ineffective outcomes. [trials.py](trials.py)
holds tiers and shared House rates fixed for the initial comparison.
A supplier absent from the whole field cannot be repaired with stats.
Distractor keeps its initial body until Rob can actually be present.

Each of the 13 solos, the starting and tuned sets and ten combinations
then gets independently grown opponents and full shopping bots. The same
three development seeds compare conditions. Select on these runs only.
Use fresh results from the larger intake to judge the selected proposal.
Never count different stats, single-seat repeats or paired initiative as
independent libraries. The 2024 cards are hypotheses, and every trial
number remains subject to playtesting.

## Follow-up after the first development field

The initial calibration put Saboteur's Rob near 100% activation. In real
late battles his original Battle Start mostly hit a bare target. The
first field also showed that an Ally Summon listener bought during a win
can be sold, stacked, or have a different trigger by floor nine. A
purchase and an endgame slot are different observations.

[components.rs](../../examples/components.rs) and [components.py](components.py)
separate the component of interest from the rest of the action. Reuse
the ninth-floor formation, opponents, initiative and random draws from
the common-field test. Verify every unmodified score against the simpler
yardstick executable before interpreting the log. Change only team A.

| Control | What the difference measures |
|---|---|
| Rob always makes its fallback hit | Value of stealing over the available hit. The arrow, level, colour, chain and Ally Uses Rob stay intact. |
| Only actual theft wakes Distractor | How much it relies on fallback hits. |
| Siphon only hits | The return from healing and overheal, including what they wake. |
| Thorns never returns damage | Whether the buff matters after it lands. |
| Ignore deaths of summoned units | How much Any Death draws from Treants and Skeletons. Original heroes returning via Reanimate still count. |
| Keep just HP or just power | The marginal effect of the other half of the same buff, including its listeners. These effects overlap. |

A change in either direction is a changed victory, with draws and losses
both worth zero. Show gains and losses separately. The conditional rate
uses only surviving formations carrying the component. The contribution
per start also counts every missing formation as zero. A large gain
on a rare complete combination can coexist with a small contribution per
start. The temporary controls cannot be set in game data.

[routes.py](routes.py) counts an independent clear when no Treant or Plague
resolved and Ally Summon never fired in the last three battles. This is
a strict description of late actions. It cannot say whether a summon was
needed earlier or an enemy supplied a useful death. Also grade boards
without any of those two abilities or the trigger *equipped* against a
common field. Track purchases, ninth-floor appearances on climbs that
later win, activity, and activity under a different seal separately.
A stack contributes levels to the recipient and does not keep a portrait.
Counts on a unit that reacquired the same trigger are counted as the same
kind of trigger. The purchase assay traces original components separately.

The second screen includes removals of Saboteur, Custodian or both, two
different replacements for Saboteur at fixed pool size, growth at one
quarter with the other numbers selected again, and a Holy comparison.
See `refinements` in [trials.py](trials.py). Use the same three seeds and
a separate directory for this exploratory screen. Compare the repeated
current roster byte for byte. Do not rank on the best observed clear rate.
Look for a route away from the earlier concentration, genuine contributions
from the new mechanics, opposition from multiple distinct teams and a
readable path to the important pairs. Treat tiny differences between
three sets of opponents as uncertain. Prefer one of the two equivalent
growth starters. Preserve a new mechanic for a playtest only when its
costs can be described and tested. Keep the final comparison separate.

```sh
cargo build --locked --release -p arena_alchemy --example components \
 --example casebook --example context_swaps
python3 "$Z/trials.py" screen --refine "$O/refinements" --calibration "$O/calibration" --jobs 2
python3 "$Z/trials.py" compare "$O/refinements" --fields "$D/fields" --jobs 2
for folder in "$O/selection" "$O/refinements" ; do
  cases=$(python3 -c 'import json,sys; print(*(r["case"] for r in json.load(open(sys.argv[1]))["libraries"]))' "$folder/pool/index.json")
  python3 "$Z/routes.py" "$folder/pool" "$folder/compare" "$folder/routes" --cases $cases --blocks 0 1 2
  python3 "$Z/components.py" "$folder/pool" "$folder/compare" "$D/fields" "$folder/diagnosis" \
      --cases $cases --blocks 0 1 2 --compute
done
python3 "$Z/swaps.py" "$D/pool/current" "$D/fields" "$O/swaps/current" --compute
```

See [SWAPS.md](SWAPS.md) for what makes a change of fusion preference count.
The comparison with sales and a retained body belongs in the shopping
assay. Neither rematch scores how much fun a person has discovering it.

After two development fields the theft component of Rob showed little
net gain over always hitting. The optional `trim` stage removes the
Rogue Bat offer from `health`, `health7` and `half`. Their seven remaining
offers, in the same order, are `thin`, `thin7` and `thinHalf`. These
measure the cost of spending a shop slot on that piece. The bodies,
opponents, tiers available in each draw and resulting purchases can
change. Only the controlled replay isolates the effect of taking a
resource. These three retrospective comparisons are exploratory.
Run `bash "$Z/reproduce.sh" "$D" "$O" 2 trim`.

[THEFT.md](THEFT.md) asks if the theft component of Rob helps against
a particular sort of opponent or in a particular setup.
[STACKS.md](STACKS.md) tests where to put the same upgrade by comparing
two legal destinations in one shop. [CONTINUITY.md](CONTINUITY.md)
also describes a re-training check for familiar offers.

See [SHORTLIST.md](SHORTLIST.md) for the reasoning about which set to
play. To inspect the comparison without specifying a roster, run
`python3 "$Z/shortlist.py" "$O"`. The `shortlist` stage additionally
verifies the chosen overlay and saves its digest. For a different
submission, run `intake` directly. The generic assessment does not
require a particular development screen.

The [independent calibration check](TRANSFER.md) asks how often a fixed-tier
search transfers to real shops with opponents grown from scratch. Use the
optional `transfer` stage with its own training and shopping fields.

The [counter rematches](../REPLIES.md) separate a team's active listener
from the actions originally sold on those heroes. The comparison keeps
all nominees, even if they failed their original confirmation.

## Run the whole study

[reproduce.sh](reproduce.sh) accepts the original study directory, a new
output directory, a positive number of workers and the stages to execute.
Keep a single checkout and a dedicated target directory. The long stages
can take hours. The private roster starts only after the proposal has
been selected on the development fields. For another authored addition,
set `PROPOSAL` to a validated overlay and use the intake stage directly.

```sh
Z=crates/arena_alchemy/theory/expansion
bash "$Z/reproduce.sh" "$D" "$O" 3 build tune screen refine carry trim inherited sources solos shortlist
bash "$Z/reproduce.sh" "$D" "$O" 3 intake audit limits replies alternatives foresight weight continuity refresh stacks theft recruit
bash "$Z/reproduce.sh" "$D" "$O" 1 roses opening first-rows contested order spend paired without shield rose-tier growth market
bash "$Z/reproduce.sh" "$D" "$O" 3 tower balance simple bookmarks play
```

- [Do different teams beat different enemies?](MATCHUPS.md) ignores ability names and tests the actual spread of matchups. The optional `matchups` stage needs NumPy and a complete intake.
- [Three gold](SPEND.md) uses the first affordable choice between two distinct recruits partway through a real shop. It compares reading the team with knowing only the two names.
- [The same two recruits](PAIRED.md) uses real equal-budget shops to ask a player whether a different team changes their choice. It replays every matched board on six other fields. Run `paired` after `spend`.
- [Listener order](ORDER.md) checks whether swapping two listeners behind the front can improve a team against unknown opponents. The private examples include one plain pair and one fused pair.
- [The tenth action](LAST_SLOT.md) replays two distinct actors already in line for the same final action, including opponents.
- **Market** repeats [the earlier shop test](../DECISIONS.md#the-cost-of-the-same-shop-slot) for every colour in the expanded pool. When comparing with the original, remember that each library uses its own fixed opponents and a colour can gain new members. Read the comparison within each library first.
- [Grow and its listeners](GROW.md) separates the two stat increases from the messages they generate. Run `growth` after `audit` for the paired rematches and forty separately grown towers.
- [How much to trust a simulated shop](WEIGHT.md) tests one weight learned on the original 37 against the eight new arrivals. Run `weight` after both sets of forecasts.
- [Rose as a first purchase or later reinforcement](ROSE.md) keeps the other bodies fixed through a bounded numerical search and separate whole-pool comparisons on new input seeds.
- [Strike and Shield](SHIELD.md) separates how often two parts are assembled from how they do afterwards. Use `shield` after `without` to try three different prints of Custodian and isolate its level donations on unchanged teams.
- [Winning without the usual pairing](REFUSAL.md) checks whether the teams declining both Treant and Plague also used Strike with Shield. The `alternatives` stage records the formation on floor nine and actual use on floors eight to ten.
- [Leaving one offer out](WITHOUT.md) repeats the whole game without each of the eight selected offers. It separately tests passing Rose in the first shop and declining her for a complete climb. The `without` stage uses the `intake` and `alternatives` results.
- [The first two floors](FIRST_ROWS.md) separate additions from familiar matchups, stacks and mirrors. The first shop comparison holds gold spent fixed.
- [Opening draws](OPENING.md) separates the first floor from later fights and tests four other Rose settings in development only.
- **Screen and refine** use separate seeds from the final intake. The
  solo stage uses a short test on every candidate. Only the complete
  proposal gets full confirmation. Interpret differences across solos as
  exploratory. For full individual trials use `assess.py --mode full
  --separate` as described in [DECISIONS.md](../DECISIONS.md).
- **[Carry and inherited](INHERITED.md)** test whether two identical
  first activations have different effects after fusion. The carry
  screen grows its own opponents. The inherited stage needs all three
  screens with completed comparison fields.
- **[Sources and alternatives](DEATHS.md)** separate growth on regular
  deaths, support for your own summons and answers to opposing summons.
  Repeat the climb while deliberately declining the two most common
  suppliers. Check every action against the ordinary shop.
- **[Continuity](CONTINUITY.md)** replays buying decisions for the original
  37 against the selected roster and four equally large pools of familiar
  offers. It checks access separately from the value of making a decision.
- **[Limits](../LIMITS.md)** replay every winner for its final board, check
  the game targets and keep track of changes since the original library.
  [limits.json](limits.json) fixes the provisional review margins for this
  trial. No margin is a game rule or an automatic acceptance decision.
  [Purchase origins](../LIMITS.md#find-the-purchases-behind-a-pair)
  separate a surviving ability from the trigger and levels it used.
  The [late response test](../RESPONSE.md) measures both sides' actual
  activations, reverses initiative and retests the winners against common
  opponents.
- **Foresight** uses the first 40 independent eligible shops per new hero
  from each frozen test field. Both shoppers provide initial rows. Each
  forecast sees only a sanitized copy, a fresh planner and opponents from
  a different tower. Compare its four simulated futures with the original
  previously hidden continuation. Use the same rule and economic controls
  fitted during intake. A new combination of candidates needs a new test.
- **Tower and balance** use the actual uninstrumented content, independently
  regrown enemies and equal report seeds. No tower result changes the
  shared activation budget, visibility, fusion or stacking rules.
- **Simple** plays the existing forced strategies, including no fusions,
  no stacks, just stats and a fixed pair. Screen all pairs on twenty
  separate starts each and retest the best twelve on the same 300 starts
  as free play. Scoring uses each library’s independent playable tower.
- **Bookmarks** capture real shops, moments before fusion and prepared teams
  on the newly grown tower. The first qualifying state wins each slot. No
  selector sees a future fight or the hidden opponent. [casebook.rs](../../examples/casebook.rs)
  replays the whole action prefix and rejects an inconsistent save.
  [book.py](book.py) plays each initial-row decision against separate
  opponents using 24 matched continuations. Scores describe that one shop.
  The actual hidden encounter can go either way. Fights and fusions in the
  bookmarks are situations to try and have no inferred shopping scores.
  Additional [trigger-choice examples](SEALS.md) deliberately seek a
  switch on practice panels and check it on ten further panels. These
  examples use the actual saved shop and both possible seal actions.
- **Play** requires the usual WASM target, matching wasm-bindgen, Playwright
  and ffmpeg. It writes only to the trial directory. Walkthrough links use
  `play.html#seed=SEED&try=KEY` with the values from `index.json`. These links
  cannot overwrite a climb. Normal play on the trial page has a separate
  save key. The gallery carries its own game renderer and portrait sheet.
  When the two pages are distributed separately, set `ALCHEMY_TRIAL` and
  pass the private play URL to `python3 alchemy/gallery/build.py` to point
  its Play button there. Verify the resulting link and viewer with
  `node alchemy/trial.mjs --gallery --isolated --play-url="$URL"`.
  The code only supports portraits present in the game and previously
  implemented icons. Never promote generated test IDs
  or a simulated tower with probes to the player-facing library.
- **Open the examples.** The same play stage produces
  `playtest/out/decisions.html`. Pick an option to see the three-floor
  scores, later clears, alternative bodies and the moves in the first
  continuation. The comparison uses the same hidden draws within each
  pair. Small differences in one position are weak evidence. Enlarge the
  screenshot or follow the game link to play either choice. Scores and
  screenshots stay local to the page. Links starting with `#lab-` followed
  by a key select a situation. When sharing the files separately use
  `python3 "$Z/playbook.py" "$P" "$P/out/decisions.html" --play "$GAME_URL"`.
  For a longer report embed `playbook.fragment(playbook.entries(P, url))`
  and run `ALCHEMY_TRIAL="$P" node alchemy/check_playbook.mjs PAGE.html`.
  It visits every decision and verifies screenshots, links and choices at
  three screen widths.
