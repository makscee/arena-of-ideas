# How much to trust a simulated shop

## A supplementary question before scoring the eight new arrivals

Four simulated futures separated better and worse offers of the same
hero in the original 37. The top half beat the bottom half by 3.23 points
of three-fight win rate. Yet buying whenever those futures preferred it
lost 0.21 points against a fixed answer per hero. Predictions made with
the two separate halves of those draws correlated only 0.12. We saw
these results, including the second original shopper, before designing
this follow-up. Neither is independent evidence for the follow-up.

**Hypothesis.** A forecast can help spot an exception to the usual buy
or pass decision if we discount its errors. Test one weight, shared by
all heroes. No additional fights, no new shop search, no tuning per hero
and no change to the original decision test.

For each hero take its usual value B, the average of buying minus passing
in its first four development fields. That value is already locked in
the original question file. For each of 8,880 other offers of the original
37 in the ordinary shopper, F is the four-future prediction of the same
difference, and Y is its value on separate opponents. Use one weight w
minimizing squared error when predicting Y with B + w(F − B). Clip w to
the interval from zero to one. No intercept or alternative model. Training
may only use the original 37 and the ordinary shopper. Freeze that one
number before reading any test results for the proposed additions.

For each new hero use **its own** B from its four development fields, then
the frozen weight and the four fresh forecasts already specified in the
[forecast study](../DECISIONS.md). Buy if the weighted estimate exceeds
zero. Pass on a tie. Save one answer per offered hero and row in each of
the six evaluation fields for both shoppers. No knowledge of the actual
enemy or next draw goes into a prediction. These shoppers can still
change the rest of their plans.

The primary comparison is against following B alone on the eight **new**
heroes, in percentage points on the next three fights. Require the lower
end of each shopper's paired 95% Student interval above zero to claim
a gain. Also check how much of that gain survives subtracting the same
purchase choices made with a silent body. Require both intervals on that
contrast above zero too before attributing a gain to the mechanics.
Use equal weight for each of 40 offers per hero per field, each hero
and each field. Fields are the six units of uncertainty. Report the
change in buying frequency, number of switches, costs on disagreements,
comparison with a matched rival and with trusting F alone. Show both
positive and negative hero results. Do not select or refit based on any
of these comparisons. This is a test of what information the present
shop contains. A player would not have these simulations.

Run `bash "$Z/reproduce.sh" "$D" "$O" 1 weight` after the original and
new forecast studies. `learn` consumes only the original library. `decide`
uses the new library's assigned values from development and the new
forecasts, without reading any evaluation outcomes. `score` checks all
prior decisions and the three disjoint sets of opponents again.
