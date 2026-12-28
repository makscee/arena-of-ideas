# arena_alchemy

All modules re-exported at the crate root. Teams are `Vec<Unit>`, front first.
Team, offer and node indices start at zero. Floors start at one.
`Content::default()` embeds content.json. Use `Content::load(json)?` for overrides.

- `make(&c, id, c.hero("Fighter").unwrap())` → Unit. Unique u32 ids become permanent node keys.
  `u.view(&c)`, `u.without(&c, key)?.open(&c)`, `u.move_ability(&c, key, Place::Arrow { from: None, dir: Side::Up })?`
  (None = trigger), `Place::Before(key)`, `links(&c, &team)`.
- `can_fuse(&c, &base, &drop)`, `fuse(&c, &base, &drop, base.trigger)?`, `stack(&c, &base, &drop)?`.
- `fight(&c, &team, &foes, seed, Log::Full)` → Fight. `Log::Result` omits units and events.
  `winner` is Winner::A/B/Draw. Stats are in A then B order, including summons afterwards.
  `event.kind` is EventKind, serialized inline. Event ids are strings A1, B1, At1, etc.
- Run API (being implemented): `Tower::default()`, `Tower::load(&c, json)?`,
  `Run::new(&c, &tower, seed)`, `run.legal_actions(&c)`,
  `run.act(&c, &tower, action)?` → Option<Fight>, `run.act_with_log(&c, &tower, action, Log::Result)?`.
  `run.opponent.team` is visible in the shop. See src/run.rs for Actions.
