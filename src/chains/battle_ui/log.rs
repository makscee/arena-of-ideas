use super::*;
use std::cmp::Ordering;

pub(super) fn raw(tick: &Tick) -> [u32; 2] {
    if tick.settlement() {
        tick.before
    } else {
        tick.after
    }
    .map(|s| s.damage)
}

fn owner(side: usize) -> &'static str {
    ["Left", "Right"][side]
}

pub(super) fn event(e: &Event) -> String {
    use Effect::*;
    let source = e
        .source
        .map(|src| {
            let side = if src.at.side != e.side {
                owner(src.at.side).to_string() + " "
            } else {
                String::new()
            };
            format!("{side}{} {} ", coord(src.at.cell), src.id.def().name)
        })
        .unwrap_or_default();
    let target = e
        .target
        .map(|t| {
            let side = if t.side == e.side { "" } else { "opposing " };
            match e.effect {
                CopyValue(_) => format!(" from {}", coord(t.cell)),
                Mana(_) | Charge(_) => format!(" via {}", coord(t.cell)),
                _ => format!(" → {side}{}", coord(t.cell)),
            }
        })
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
        StealMana(n) => format!("stole {n} opposing Mana"),
        BreakShield(n) => format!("broke {n} opposing Shield"),
        Grow(n) => format!("+{n} V"),
        Temporary(n) => format!("+{n} V this chain"),
        Expire(n) => format!("−{n} temporary V"),
        CopyValue(n) => format!("copied V{n}"),
        SetValue(n) => format!("set V to {n}"),
        Double => "double firing V".into(),
        NotLast => "skipped · not last".into(),
        NotFirst => "skipped · not first".into(),
        NoTarget => match e.source.map(|s| s.id) {
            Some(Id::Curse) => "miss · no opposing actor",
            Some(Id::Squire) => "miss · no card above",
            Some(Id::Banner) => "miss · no neighbors",
            _ => "miss · no next card",
        }
        .into(),
        Block(n) => format!("blocked {n}"),
        Score(n) => format!("scored {n}"),
    };
    format!("{source}{text}{target}")
}

pub(super) fn actor(tick: &Tick, i: usize) -> String {
    if tick.settlement() {
        let blocked = tick.after[i].blocked - tick.before[i].blocked;
        let points = tick.after[i].score - tick.before[i].score;
        return format!(
            "Blocked {blocked} of {}   ·   +{points} score",
            tick.before[1 - i].damage
        );
    }
    match tick.actors[i] {
        Some(cell) => {
            let card = tick.before[i].board[cell].unwrap();
            format!("{} {}", coord(cell), card.id.def().name)
        }
        None => "Idle".into(),
    }
}

pub(super) fn summary(tick: &Tick, i: usize) -> String {
    if tick.settlement() {
        let entry = ENTRIES[tick.chain - 1].0;
        if tick.before[i].board[entry].is_none() {
            return format!("{} empty · {}", coord(entry), actor(tick, i));
        }
        return actor(tick, i);
    }
    let effects: Vec<_> = tick
        .events
        .iter()
        .filter(|e| e.side == i)
        .map(event)
        .collect();
    if effects.is_empty() {
        return if tick.actors[i].is_none() {
            "Idle · route ended".into()
        } else {
            format!("{} · no active effect", actor(tick, i))
        };
    }
    // Two short lines fit above the board without covering the D1 entry.
    let mut line = effects[0].clone();
    let mut first = None;
    for (index, effect) in effects.iter().enumerate().skip(1) {
        let next = format!("{line} · {effect}");
        if next.chars().count()
            <= if first.is_some() && index + 1 < effects.len() {
                38
            } else {
                54
            }
        {
            line = next;
        } else if let Some(first) = first {
            return format!("{first}\n{line}  +{} in Details", effects.len() - index);
        } else {
            first = Some(line);
            line = effect.clone();
        }
    }
    first.map_or_else(|| line.clone(), |first| format!("{first}\n{line}"))
}

pub(super) struct Play {
    pub cursor: usize,
    pub source: Source,
    pub effect: Effect,
}

// The last change into the final lead (or tie) is the decisive settlement.
// Prefer a Shield gain when blocking protected the margin. Shield is a pool,
// so show the gain itself, never attribute individual blocked points to a card.
pub(super) fn key_play(t: &Timeline) -> Option<Play> {
    let order = |state: Snapshot| state[0].score.cmp(&state[1].score);
    let result = order(t.end());
    let index = t
        .ticks
        .iter()
        .rposition(|tick| order(tick.before) != result)
        .or_else(|| {
            t.ticks
                .iter()
                .rposition(|tick| tick.settlement() && raw(tick) != [0, 0])
        })?;
    let tick = &t.ticks[index];
    let side = match result {
        Ordering::Greater => 0,
        Ordering::Less => 1,
        Ordering::Equal => usize::from(
            tick.before[0].score > tick.before[1].score
                || (tick.before[0].score == tick.before[1].score && tick.before[0].damage > 0),
        ),
    };
    let blocked = tick.after[side].blocked - tick.before[side].blocked;
    let lead = tick.after[0].score.abs_diff(tick.after[1].score);
    let earlier = &t.ticks[..index];
    if blocked > 0 && blocked >= lead {
        for (j, step) in earlier.iter().enumerate().rev() {
            if step.after[side].shield == 0 {
                break;
            }
            if let Some(e) = step
                .events
                .iter()
                .rev()
                .find(|e| e.side == side && matches!(e.effect, Effect::Shield(n) if n>0))
            {
                return Some(Play {
                    cursor: j + 1,
                    source: e.source?,
                    effect: e.effect,
                });
            }
        }
    }
    earlier
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, step)| step.chain == tick.chain)
        .flat_map(|(j, step)| step.events.iter().map(move |e| (j, e)))
        .filter_map(|(j, e)| match e.effect {
            Effect::Damage(n) if n > 0 && e.side == side => Some((
                n,
                Play {
                    cursor: j + 1,
                    source: e.source?,
                    effect: e.effect,
                },
            )),
            _ => None,
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, play)| play)
}

const PAGE: usize = 10;
pub(super) fn history(p: &Playback) -> Action {
    Action::Battle(Control::Open(Panel::History(p.cursor / PAGE)))
}

pub(super) fn details(t: &Timeline, cursor: usize) -> Vec<String> {
    let mut rows = vec![];
    if let Some(tick) = t.ticks[..cursor].last() {
        for (i, b) in tick.before.iter().enumerate() {
            let a = tick.after[i];
            rows.push(format!("{}    {}    ·    Mana {} → {}    Charge {} → {}    Shield {} → {}    Score {} → {}",
                owner(i),actor(tick,i),b.mana,a.mana,b.charge,a.charge,b.shield,a.shield,b.score,a.score));
        }
        for e in &tick.events {
            rows.push(format!("{}    {}", owner(e.side), event(e)));
        }
    } else {
        for src in &t.auras {
            let kind = if src.id.global() {
                "Both"
            } else {
                owner(src.at.side)
            };
            // Abundance fires before its own bonus. Weaver and Eclipse
            // take their first snapshot after every opening effect.
            let value = match src.id {
                Id::Weaver | Id::Eclipse => t.start[src.at.side].board[src.at.cell].unwrap().value,
                _ => src.value,
            };
            rows.push(format!(
                "{kind}    ·    {} {} {}    {}",
                owner(src.at.side),
                coord(src.at.cell),
                src.id.def().name,
                src.id.def().rule.replace('V', &value.to_string())
            ));
        }
        for e in &t.opening {
            if e.source.is_some_and(|s| s.id == Id::Abundance) {
                continue;
            }
            rows.push(format!("{}    {}", owner(e.side), event(e)));
        }
        if rows.is_empty() {
            rows.push("No auras, globals or opening effects".into());
        }
    }
    rows
}

pub(super) fn can_open(t: &Timeline, p: &Playback, a: Action) -> bool {
    let Action::Battle(Control::Open(panel)) = a else {
        return false;
    };
    match (p.panel, panel) {
        (None, Panel::Original) => true,
        (None | Some(Panel::History(_)), Panel::History(page)) => page <= p.reached / PAGE,
        (None | Some(Panel::Details(_)), Panel::Details(page)) => {
            page < details(t, p.cursor).len().div_ceil(PAGE)
        }
        _ => false,
    }
}

pub(super) fn panel(s: &mut Scene, t: &Timeline, p: &Playback, panel: Panel) {
    use Action::*;
    s.targets.clear();
    s.fill(Area(0., 1010., 1920., 70.), INK);
    s.center(
        Area(0., 1010., 1920., 70.),
        "Playback paused    ·    Esc to return",
        18.,
        MUTED,
    );
    let area = Area(294., 102., 1332., 876.);
    s.fill(area, INK);
    s.border(area, 2., GOLD);
    let (page, count, name, switch): (_, _, _, fn(usize) -> Panel) = match panel {
        Panel::History(page) => {
            let first = page * PAGE;
            for j in first..=(first + PAGE - 1).min(p.reached) {
                let y = 225. + (j - first) as f32 * 64.;
                s.button(
                    Area(332., y, 140., 52.),
                    &if j == 0 {
                        "Start".into()
                    } else {
                        format!("Step {j}")
                    },
                    Jump(j),
                    true,
                    j == p.cursor,
                );
                let label = if j > p.cursor {
                    "Previously seen · jump to recall".into()
                } else if j == 0 {
                    "Opening effects and entry cards".into()
                } else {
                    let tick = &t.ticks[j - 1];
                    format!(
                        "Chain {}    ·    {}    /    {}    ·    {} – {}",
                        tick.chain,
                        actor(tick, 0),
                        actor(tick, 1),
                        tick.after[0].score,
                        tick.after[1].score
                    )
                };
                s.text(Area(496., y, 1090., 52.), label, 19., TEXT);
            }
            (
                page,
                p.reached + 1,
                "History    /    Left     ·     Right     ·     Total",
                Panel::History,
            )
        }
        Panel::Details(page) => {
            let rows = details(t, p.cursor);
            for (j, row) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
                let y = 225. + j as f32 * 64.;
                s.fill(Area(332., y, 1256., 56.), PANEL);
                s.text(Area(350., y, 1220., 56.), row, 20., TEXT);
            }
            (
                page,
                rows.len(),
                if p.cursor == 0 {
                    "Opening    /    Sources and effects"
                } else {
                    "Details    /    Resolution order"
                },
                Panel::Details,
            )
        }
        Panel::Original => unreachable!(),
    };
    s.text(Area(332., 128., 940., 64.), name, 28., GOLD);
    s.button(Area(1418., 132., 170., 54.), "Close", Close, true, false);
    let pages = count.div_ceil(PAGE);
    s.center(
        Area(850., 886., 220., 56.),
        format!("{} / {pages}", page + 1),
        20.,
        MUTED,
    );
    for (x, label, next) in [
        (625., "Previous", page.checked_sub(1)),
        (1095., "Next", Some(page + 1).filter(|n| *n < pages)),
    ] {
        s.button(
            Area(x, 886., 200., 56.),
            label,
            Battle(Control::Open(switch(next.unwrap_or(page)))),
            next.is_some(),
            false,
        )
    }
}
