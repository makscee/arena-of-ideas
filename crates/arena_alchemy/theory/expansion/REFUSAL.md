# When I skip Treant and Plague, do I just switch to Strike and Shield?

The [refusal test](DEATHS.md) and [pairing test](SHIELD.md) used different
shoppers, towers and seeds. A gain in one test and a concentration in the
other do not establish whether the same teams account for both.

This is a descriptive follow-up after the two results. Keep their comparison
rules intact. Replay the former test using the identical climbing seeds,
offer order, policies, hidden opponents and scoring enemies. Preserve all
outcomes and choices already recorded. At the ninth fight, record whether
an allied unit has both Strike and Shield. Also observe whether an allied
Strike triggered a Shield resolution on the same actor at least once on
floors 8 to 10. Reset the actor list each fight. A fizzle does not count.

The focus is **tower clears per start without the pairing equipped at
floor nine**, when passing every Treant and Plague offer. Compare the trial
with the original and the tier-matched copies. Count all starts, including
those that never reach nine. The complementary count is clears per start
with the pairing equipped. Together they must recover the original clear
rate on every field. Check the same split by actual activations, and show
the stricter count excluding either sign of the pairing. Repeat the table
for unrestricted shopping for context.

Use the same 192 starts in each of six original fields. Average four copies
within each field before comparing estimates. Intervals describe paired
field differences, with no adjustment for multiple checks. This is a
description of which teams won. No one refused Shield or Strike. A team
may use either separately or use them together early. The test cannot
predict the result of removing a third ability or establish how many
strategies the game supports. It has no role in selecting or admitting
this trial.

The `alternatives` stage of [reproduce.sh](reproduce.sh) writes the counts
in `intake/avoid/fields.csv` and the comparisons in `intake/avoid/effects.csv`.
`pairClear` and `otherClear` split by equipment. `actedClear` and
`inactiveClear` split by resolution. `neitherClear` excludes both.
To compare a previous export with a new one, use
`python3 crates/arena_alchemy/theory/expansion/verify_refusal.py OLD NEW`
with the two `avoid` folders.
