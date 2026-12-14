pub(super) mod walk;
use super::{
    app::{Action, Game, Playback},
    model::*,
    render::*,
};
pub fn accept(g: &mut Game, a: Action) -> bool {
    use Action::*;
    let n = g.run.battle.as_ref().unwrap().ticks.len();
    let p = &mut g.playback;
    match a {
        Continue if p.cursor == n => {
            if !g.run.accept(Command::Continue) {
                return false;
            }
            *p = Playback::default();
        }
        Pause if p.cursor < n => p.paused = !p.paused,
        Step | Advance if p.cursor < n && (a == Step || !p.paused) => {
            p.cursor += 1;
            p.paused = a == Step || p.cursor == n;
        }
        Back if p.cursor > 0 => {
            p.cursor -= 1;
            p.paused = true
        }
        Jump(j) if j <= p.reached => {
            p.cursor = j;
            p.paused = true
        }
        Skip => {
            p.cursor = n;
            p.paused = true
        }
        Review if p.reached == n => {
            p.cursor = 0;
            p.paused = true
        }
        _ => return false,
    }
    p.reached = p.reached.max(p.cursor);
    true
}
fn event(e: &Event) -> String {
    use Effect::*;
    let source = e
        .source
        .map(|src| format!("{} ", src.id.def().name))
        .unwrap_or_default();
    let text = match e.effect {
        Mana(n) => format!("+{n} Mana"),
        Charge(n) => format!("+{n} Charge"),
        Shield(n) => format!("+{n} Shield"),
        Damage(n) => format!("{n} damage"),
        SpendMana(n) => format!("−{n} Mana"),
        Curse(n) => format!("−{n} V"),
        MissingMana(n) => format!("skipped · needs {n} Mana"),
        MissingCharge(n) => format!("skipped · needs {n} Charge"),
        SpendCharge(n) => format!("−{n} Charge"),
        SpendShield(n) => format!("−{n} Shield"),
        StealMana(n) => format!("stole {n} Mana"),
        BreakShield(n) => format!("broke {n} Shield"),
        Grow(n) => format!("+{n} V"),
        Temporary(n) => format!("+{n} V this chain"),
        Expire(n) => format!("−{n} temporary V"),
        CopyValue(n) => format!("copied V{n}"),
        SetValue(n) => format!("set V to {n}"),
        Double => "double next V".into(),
        NotLast => "skipped · not last".into(),
        NotFirst => "skipped · not first".into(),
        NoTarget => "no target".into(),
        Block(n) => format!("Blocked {n}"),
        Score(n) => format!("Scored {n}"),
    };
    format!("{source}{text}")
}
pub fn view(g: &Game, s: &mut Scene) {
    use Action::*;
    let t = g.run.battle.as_ref().unwrap();
    let p = &g.playback;
    s.fill(Area(884., 0., 152., 987.), PANEL);
    let state = t.at(p.cursor);
    let tick = p.cursor.checked_sub(1).map(|i| &t.ticks[i]);
    let n = t.ticks.len();
    let end = p.cursor == n;
    for (i, side) in state.iter().enumerate() {
        let x = square(i == 1, 0).0;
        s.text(
            Area(x, 4., 340., 56.),
            if i == 0 {
                "YOUR BOARD"
            } else if g.run.round == 8 {
                "CHAMPION"
            } else {
                "RIVAL"
            },
            25.,
            TEXT,
        );
        s.text(
            Area(x + 335., 4., 500., 56.),
            format!(
                "{} Mana   ·   {} Charge   ·   {} Shield",
                side.mana, side.charge, side.shield
            ),
            19.,
            BLUE,
        );
        let actor = tick.and_then(|t| t.actors[i]);
        board(s, i == 1, &side.board, actor, g.run.round);
        let log = if let Some(tick) = tick {
            let events = tick
                .events
                .iter()
                .filter(|e| e.side == i)
                .map(event)
                .collect::<Vec<_>>();
            if events.is_empty() {
                if actor.is_some() {
                    "No battle effect"
                } else {
                    "Idle"
                }
                .into()
            } else {
                events.join("   ·   ")
            }
        } else {
            "Ready   ·   A2 enters first".into()
        };
        s.text(
            Area(x, 55., 628., 42.),
            log,
            16.,
            if actor.is_some() { GOLD } else { MUTED },
        );
    }

    let area = |y| Area(888., y, 144., 52.);
    s.center(area(30.), format!("ROUND {}", g.run.round), 18., MUTED);
    s.center(area(116.), "SCORE", 16., GOLD);
    s.center(
        area(169.),
        format!("{} – {}", state[0].score, state[1].score),
        32.,
        TEXT,
    );
    let result = if end {
        match state[0].score.cmp(&state[1].score) {
            std::cmp::Ordering::Greater => "Victory",
            std::cmp::Ordering::Less => "Defeat",
            _ => "Draw",
        }
    } else if p.paused {
        "Paused"
    } else {
        "Playing"
    };
    s.title(area(242.), result, 32., GREEN);
    s.center(area(323.), "CHAIN HIT", 16., MUTED);
    s.center(
        area(368.),
        format!("{} – {}", state[0].damage, state[1].damage),
        24.,
        TEXT,
    );
    s.center(area(465.), "HISTORY", 16., GOLD);
    for j in (p.reached.saturating_sub(6))..=p.reached {
        let label = if j == 0 {
            "Start".into()
        } else if t.ticks[j - 1].settlement() {
            format!("{j}  Score")
        } else {
            format!("{j}  Tick")
        };
        s.button(
            Area(
                896.,
                530. + (j - p.reached.saturating_sub(6)) as f32 * 54.,
                128.,
                46.,
            ),
            &label,
            Jump(j),
            true,
            p.cursor == j,
        );
    }
    s.center(area(914.), format!("{} / {n}", p.cursor), 18., MUTED);
    for (i, (name, a, on)) in [
        (if p.paused { "Play" } else { "Pause" }, Pause, !end),
        ("Step", Step, !end),
        ("Back", Back, p.cursor > 0),
        ("Skip", Skip, !end),
        ("Review", Review, p.reached == n),
        ("Continue", Continue, end && g.run.round < 8),
    ]
    .iter()
    .enumerate()
    {
        s.button(
            Area(465. + i as f32 * 167., 1011., 155., 54.),
            name,
            *a,
            *on,
            *a == Continue,
        );
    }
}
