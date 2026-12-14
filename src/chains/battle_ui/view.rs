use super::*;
use Action::*;

fn badge(s: &mut Scene, a: Area, label: impl Into<String>, color: u32) {
    s.fill(a, INK);
    s.border(a, 2., color);
    s.center(a, label, 17., color);
}

fn names(t: &Timeline, side: Option<usize>) -> String {
    let mut list = Vec::new();
    for src in &t.auras {
        let owner = (!src.id.global()).then_some(src.at.side);
        if owner == side && !list.contains(&src.id.def().name) {
            list.push(src.id.def().name);
        }
    }
    if list.is_empty() {
        "none".into()
    } else {
        list.join(" · ")
    }
}

fn markers(s: &mut Scene, t: &Timeline, cursor: usize, side: usize) {
    let seen = &t.ticks[..cursor];
    let square_at = |cell| square(side == 1, cell);
    // Four-digit values add a second header row to the shared face.
    let board = t.at(cursor)[side].board;
    let marker_y = |cell: usize| {
        if board[cell].is_some_and(|c| c.value >= 1_000) {
            76.
        } else {
            49.
        }
    };
    let Some(tick) = seen.last() else {
        for cell in 0..12 {
            let Area(x, y, ..) = square_at(cell);
            let at = Target { side, cell };
            for (j, src) in t.auras.iter().filter(|a| a.at == at).enumerate() {
                let (kind, color) = if src.id.global() {
                    ("Both", GOLD)
                } else {
                    ("Aura", BLUE)
                };
                let label = if src.id == Id::Abundance {
                    format!("Abundance +{}", src.value)
                } else {
                    format!("{kind} · {}", src.id.def().name)
                };
                badge(
                    s,
                    Area(x + 4., y + 105. + 25. * j as f32, 190., 24.),
                    label,
                    color,
                );
            }
        }
        let Area(x, y, ..) = square_at(ENTRIES[0].0);
        badge(
            s,
            Area(x + 96., y + marker_y(ENTRIES[0].0), 96., 30.),
            if t.start[side].board[ENTRIES[0].0].is_some() {
                "Next"
            } else {
                "Empty"
            },
            GOLD,
        );
        return;
    };
    let start = seen
        .iter()
        .rposition(|step| step.chain != tick.chain)
        .map_or(0, |i| i + 1);
    for (j, step) in seen[start..].iter().enumerate() {
        if let Some(cell) = step.actors[side] {
            let Area(x, y, ..) = square_at(cell);
            let current = tick.actors[side] == Some(cell);
            badge(
                s,
                Area(x + 146., y + marker_y(cell), 44., 34.),
                format!("{}", j + 1),
                if current { GOLD } else { MUTED },
            );
        }
    }
    if let Some(cell) = tick.next[side] {
        let Area(x, y, ..) = square_at(cell);
        badge(
            s,
            Area(x + 110., y + marker_y(cell), 80., 34.),
            "Next",
            BLUE,
        );
    }
    for cell in 0..12 {
        let at = Target { side, cell };
        if tick.events.iter().any(|e| {
            e.target == Some(at) && !matches!(e.effect, Effect::Mana(_) | Effect::Charge(_))
        }) {
            let Area(x, y, ..) = square_at(cell);
            badge(
                s,
                Area(x + 35., y + 114., 128., 32.),
                format!("Target {}", coord(cell)),
                GREEN,
            );
        }
    }
}

fn header(s: &mut Scene, x: f32, name: &str, side: Side, i: usize, label: String) {
    let color = [BLUE, ROSE][i];
    s.title(Area(x, 2., 180., 50.), name, 38., color);
    s.fill(Area(x + 195., 12., 2., 28.), LINE);
    for (j, (value, name, tint)) in [
        (side.damage, "Hit", ROSE),
        (side.mana, "Mana", BLUE),
        (side.charge, "Charge", GOLD),
        (side.shield, "Shield", GREEN),
    ]
    .into_iter()
    .enumerate()
    {
        let left = x + 202. + j as f32 * 158.;
        s.diamond(left + 12., 26., 4., if value > 0 { tint } else { LINE });
        s.serif(
            Area(left + 24., 2., 128., 46.),
            format!("{value}  {name}"),
            if value > 999 { 16. } else { 20. },
            if value > 0 { tint } else { MUTED },
        );
    }
    s.fill(Area(x, 49., 834., 1.), 0x53432f);
    s.text(Area(x, 48., 628., 50.), label, 17., color);
}

fn route_label(t: &Timeline, cursor: usize, side: usize) -> String {
    let Some(tick) = t.ticks[..cursor].last() else {
        return "A2 enters first".into();
    };
    if tick.settlement() {
        let amount = tick.after[side].blocked - tick.before[side].blocked;
        return format!(
            "{} blocked  ·  {} Shield left",
            amount, tick.after[side].shield
        );
    }
    if tick.actors[side].is_none() {
        let entry = ENTRIES[tick.chain - 1].0;
        return if tick.before[side].board[entry].is_none() {
            format!("{} empty · no activation", coord(entry))
        } else {
            "Route complete · waiting".into()
        };
    }
    let next = tick.next[side].map_or_else(|| "end".into(), coord);
    format!("{}  →  {next}", log::actor(tick, side))
}

fn pair([a, b]: [u32; 2]) -> String {
    if a >= 1000 || b >= 1000 {
        format!("{a}–{b}")
    } else {
        format!("{a} – {b}")
    }
}

fn rail(s: &mut Scene, g: &Game, t: &Timeline) {
    let p = &g.playback;
    let seen = &t.ticks[..p.cursor];
    let tick = seen.last();
    let end = p.cursor == t.ticks.len();
    let state = t.at(p.cursor);
    let area = |y, h| Area(890., y, 140., h);
    s.rail();
    s.center(
        area(12., 32.),
        format!("ROUND {} / 8", g.run.round),
        17.,
        GOLD,
    );
    let (label, color) = if end {
        match state[0].score.cmp(&state[1].score) {
            std::cmp::Ordering::Greater => (
                if g.run.round == 8 {
                    "Crowned"
                } else {
                    "Victory"
                },
                GREEN,
            ),
            std::cmp::Ordering::Less => (
                if g.run.round == 8 {
                    "No crown"
                } else {
                    "Defeat"
                },
                ROSE,
            ),
            std::cmp::Ordering::Equal => ("Draw", GOLD),
        }
    } else if p.paused {
        ("Paused", TEXT)
    } else {
        ("Playing", TEXT)
    };
    s.title(area(48., 54.), label, 32., color);
    s.center(
        area(114., 31.),
        if end { "FINAL" } else { "SCORE" },
        17.,
        MUTED,
    );
    let totals = pair(state.map(|s| s.score));
    s.serif(
        area(145., 62.),
        &totals,
        match totals.chars().count() {
            0..=6 => 32.,
            7..=8 => 22.,
            _ => 17.,
        },
        TEXT,
    );
    s.divider(894., 218., 132.);
    s.center(area(232., 30.), "RAW HIT", 17., GOLD);
    let raw = pair(tick.map_or([0, 0], log::raw));
    let size = if raw.chars().count() > 8 { 17. } else { 22. };
    s.center(area(259., 41.), raw, size, TEXT);
    for (index, (entry, _)) in ENTRIES.iter().take(entry_count(g.run.round)).enumerate() {
        let y = 324. + index as f32 * 87.;
        let chain = index + 1;
        let result = seen
            .iter()
            .find(|step| step.chain == chain && step.settlement());
        let current = tick.map_or(1, |step| step.chain) == chain;
        let color = if current { GOLD } else { MUTED };
        s.border(
            area(y, 76.),
            if current { 2. } else { 1. },
            if current { color } else { LINE },
        );
        s.center(
            area(y + 4., 30.),
            format!("{}   ·   {}", chain, coord(*entry)),
            17.,
            color,
        );
        let line = if let Some(step) = result {
            pair(std::array::from_fn(|i| {
                step.after[i].score - step.before[i].score
            }))
        } else if current && tick.is_some() {
            "In progress".into()
        } else {
            "Pending".into()
        };
        s.center(area(y + 34., 33.), line, 18., TEXT);
    }
    if p.cursor == 0 {
        s.center(area(605., 32.), "GLOBALS", 17., GOLD);
        s.center(
            area(638., 112.),
            names(t, None).replace(" · ", "\n"),
            17.,
            TEXT,
        );
    } else if end {
        let [w, d, l] = g.run.record;
        s.center(area(596., 30.), "RECORD", 17., MUTED);
        s.center(area(628., 38.), format!("{w}W {d}D {l}L"), 18., TEXT);
        if let Some(play) = log::key_play(t) {
            s.button(
                area(680., 46.),
                "Key play",
                Battle(Control::KeyPlay),
                true,
                false,
            );
            let src = play.source;
            s.center(
                area(730., 48.),
                format!("{} {}", coord(src.at.cell), src.id.def().name),
                17.,
                GOLD,
            );
        }
    } else {
        s.center(area(610., 34.), format!("STEP {}", p.cursor), 18., TEXT);
        s.center(
            area(650., 42.),
            if tick.unwrap().settlement() {
                "Scored"
            } else {
                "Resolved"
            },
            18.,
            GREEN,
        );
    }
    s.button(area(794., 52.), "History", log::history(p), true, false);
    s.button(
        area(856., 52.),
        if p.cursor == 0 { "Sources" } else { "Details" },
        Battle(Control::Open(Panel::Details(0))),
        true,
        false,
    );
    s.button(
        area(918., 52.),
        "Original",
        Battle(Control::Open(Panel::Original)),
        true,
        false,
    );
}

fn controls(s: &mut Scene, g: &Game, t: &Timeline) {
    let p = &g.playback;
    let end = p.cursor == t.ticks.len();
    let area = |x, w| Area(x, 1014., w, 52.);
    let speed = format!("{}×", p.speed.factor());
    s.button(
        area(438., 110.),
        if p.paused { "Play" } else { "Pause" },
        Pause,
        !end,
        !p.paused,
    );
    s.button(area(558., 84.), &speed, Battle(Control::Speed), !end, false);
    s.button(area(652., 98.), "Back", Back, p.cursor > 0, false);
    s.button(area(760., 98.), "Step", Step, !end, false);
    s.button(area(868., 98.), "Skip", Skip, !end, false);
    s.button(
        area(976., 112.),
        "Review",
        Review,
        p.reached == t.ticks.len(),
        false,
    );
    if end && g.run.round == 8 {
        s.button(
            area(1098., 182.),
            "Replay Seed",
            Battle(Control::Restart(g.run.seed)),
            true,
            false,
        );
        s.button(
            area(1290., 192.),
            "New Run",
            Battle(Control::Restart(g.next_seed)),
            true,
            true,
        );
    } else {
        s.button(area(1098., 182.), "Start", Jump(0), p.cursor > 0, false);
        s.button(area(1290., 192.), "Continue", Continue, end, end);
    }
    for i in 0..2 {
        let x = if i == 0 { 34. } else { 1492. };
        if end
            && let Some(play) = log::key_play(t)
            && play.source.at.side == i
        {
            let src = play.source;
            let effect = match play.effect {
                Effect::Shield(n) => format!("+{n} Shield"),
                Effect::Damage(n) => format!("{n} damage"),
                _ => unreachable!(),
            };
            let chain = t.ticks[play.cursor - 1].chain;
            s.center(
                area(x, 394.),
                format!(
                    "Chain {chain}  ·  {} {}\n{effect}",
                    coord(src.at.cell),
                    src.id.def().name
                ),
                17.,
                GOLD,
            );
        } else {
            s.center(
                area(x, 394.),
                route_label(t, p.cursor, i),
                18.,
                [BLUE, ROSE][i],
            );
        }
    }
}

pub fn view(g: &Game, s: &mut Scene) {
    let t = g.run.battle.as_ref().unwrap();
    let p = &g.playback;
    let original = p.panel == Some(Panel::Original);
    let state = if original { t.initial } else { t.at(p.cursor) };
    let tick = t.ticks[..p.cursor].last();
    for (i, mut side) in state.into_iter().enumerate() {
        if !original && let Some(step) = tick {
            side.damage = log::raw(step)[i];
        }
        let x = square(i == 1, 0).0;
        let name = if i == 0 {
            "You"
        } else if g.run.round == 8 {
            "Champion"
        } else {
            "Rival"
        };
        let label = if original {
            "Before opening effects".into()
        } else if let Some(tick) = tick {
            log::summary(tick, i)
        } else {
            format!("Auras · {}", names(t, Some(i)))
        };
        header(s, x, name, side, i, label);
        board(
            s,
            i == 1,
            &side.board,
            if original {
                None
            } else {
                tick.and_then(|step| step.actors[i])
            },
            g.run.round,
        );
        if !original {
            markers(s, t, p.cursor, i);
        }
    }
    if original {
        s.center(Area(886., 405., 148., 130.), "Starting boards", 22., GOLD);
        s.button(Area(892., 560., 136., 56.), "Close", Close, true, true);
        return;
    }
    rail(s, g, t);
    controls(s, g, t);
    if let Some(panel) = p.panel {
        log::panel(s, t, p, panel);
    }
}
