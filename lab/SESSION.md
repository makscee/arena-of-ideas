# Session data

`kit::session()` is one recorded shop session, `kit::fight()` the fight it leads to (events in `EVENTS.md`). Made by `/Users/admin/drafts/arena-experiments/04-shop/kit/session.cjs`. `node` that file with `show` for a readable log. Don't edit the JSON by hand.

Each step has a `kind`, what the hand does, and `state`: everything right after it.

| step | kind | what happens |
|---|---|---|
| 0 | deal | three offers arrive, the row is empty |
| 1 | hover | the trigger of s1: it starts from zero |
| 2, 3 | place, deal | s1 goes to the ground. The other two offers leave, three new ones come |
| 4, 5 | reroll | quick |
| 6, 7 | place, deal | s2 is dropped in front of s1, which makes room |
| 8 | slide | s1 goes along the ground to the front |
| 9, 10 | place, deal | s3 goes to the back of the ground |
| 11 | fuse | s3 is lifted into the constellation of s1. This is the drag that first moves along the ground, then up |
| 12 | swap | s1 now acts when it strikes, so its number starts from its power |
| 13 | reroll | quick |
| 14, 15 | fuse, deal | s4 goes from the offers straight into s1 |
| 16 | hover | the ability from s4: the next hit is doubled, but it sits last, so nothing comes after it |
| 17 | move | that ability is pulled out and pushed in front of the hit |
| 18 | place | s5 goes to the back |
| 19 | hover | its trigger: s2 wakes s5, and s5 wakes s2. A loop |
| 20 | fight | the enemies take the place of the offers |

- `team`: front unit first. On screen your team stands left and faces right, as in battle.
- `spots`: each ability's grid position, the trigger is at 0,0 and Y grows downward. `side`: whom an ability touches, `us` or `foe`. `open`: the free places around a unit.
- `source`: what the trigger's number starts as: `power`, `hp`, `shield`, `damage`, or null for zero.
- `key` of an ability never changes, so you can follow it through fusing and moving.
- `links`: which ability wakes which unit. `maybe` means only sometimes.
- `held` on step 17: the unit while that ability is in the hand, and every place it could go.
- `same`: shop id to fight id. s1 is A1, and so on.

The fight: one strike hits for 47, then s2 and s5 wake each other three times (49, 51, 53) and both enemies die in the first turn.
