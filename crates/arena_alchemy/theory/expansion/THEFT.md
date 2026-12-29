# When would a thief prefer the fallback hit?

The first two development fields showed a small net gain over always
hitting for the Rob mechanic. A specific defence may still matter.
This is a supplementary question after seeing the aggregate. Use the
current definition of Rob and the existing hit-only control. No new
target rules, budget, timing or conversion. An enemy is never revealed
in the shop.

## Separate population, setup and execution

* Take each ninth-floor team with a Rob node. Face each independent
  check opponent twice, switching initiative with a shared seed.
  Compare intact Rob to replacing all of team A's thefts with their
  usual fallback hits. Both teams otherwise keep everything. A draw
  and a loss both score zero. Check totals against the existing
  component comparison. Use the original reference enemies for the
  main question and the regrown proposal opponents for replication.
* **Population.** Before the comparison, use a separate practice
  panel to mark opponents that give themselves Shield in at least
  half of fights. Include all opposing units. Tag additions to power
  and maximum HP separately. Match strength using thirds of the
  practice win-rate scale. Within each third compare frequent and
  infrequent users. Weight the difference by the smaller group's
  size. Average within each field, then across fields. The main
  diagnostic is the difference of the *theft over hit* advantage
  between Shield groups. A win against a shield team is insufficient.
  The other two tags are descriptive. No hero passes an admission
  check here.
* **Setup.** Keep separate boards where an original Ally Death
  listener still holds Rob, a Battle Start listener does, and those
  using another trigger. Also compare boards with a teammate positioned
  to hear a transfer, without checking which event actually happened.
  Use these as discovery examples. The playtest remains blind.
* **Execution.** Record the first successful transfer on a board in a
  fight. Before that moment, intact and hit-only paths agree. Distinguish
  the resource and whether less than half of the incoming total could
  be stolen. No event is discarded from the overall score. Require
  exactly matching winners whenever there was no successful theft.
  Record gains, setbacks and the first example of each. These
  subgroups describe the first divergence. A player cannot choose to
  hit instead of steal, and later steals could also affect the result.

One deck's action rate can affect many opponents. Treat only fields
as independent for 95% intervals. Distinguish win changes from gains
per climb including those with no Rob. Use the development and full
assessment panels separately. The opponent tally need not match
the number of times a point of Shield survives until the thief acts.

Run `bash "$Z/reproduce.sh" "$D" "$O" 1 theft` after the development
screens and `audit`. Each raw file contains foe tags and outcomes
for the matching initiatives. A group with fewer than six fields or
insufficient overlap is descriptive only.
