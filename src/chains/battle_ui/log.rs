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

pub(super) fn owner(side: usize, round: u8) -> &'static str {
    if side == 0 {
        "You"
    } else if round == 8 {
        "Champion"
    } else {
        "Rival"
    }
}

pub(super) fn event(e: &Event, round: u8) -> String {
    use Effect::*;
    let source = e
        .source
        .map(|src| {
            let side = if src.at.side != e.side {
                owner(src.at.side, round).to_string() + " "
            } else {
                String::new()
            };
            format!("{side}{} {} ", coord(src.at.cell), src.id.def().name)
        })
        .unwrap_or_default();
    let target = e
        .target
        .map(|t| {
            let side = if t.side == e.side {
                String::new()
            } else {
                format!("{} ", owner(t.side, round))
            };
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
        StealMana(n) => format!("stole {n} {} Mana", owner(1 - e.side, round)),
        BreakShield(n) => format!("broke {n} {} Shield", owner(1 - e.side, round)),
        Grow(n) => format!("+{n} V"),
        Temporary(n) => format!("+{n} V this chain"),
        Expire(n) => format!("−{n} temporary V"),
        CopyValue(n) => format!("copied V{n}"),
        SetValue(n) => format!("set V to {n}"),
        Double => "double firing V".into(),
        NotLast => "skipped · not last".into(),
        NotFirst => "skipped · not first".into(),
        NoTarget => match e.source.map(|s| s.id) {
            Some(Id::Curse) => format!("miss · no {} actor", owner(1 - e.side, round)),
            Some(Id::Squire) => "miss · no card above".into(),
            Some(Id::Banner) => "miss · no neighbors".into(),
            _ => "miss · no next card".into(),
        },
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
            if let Some(donor) = card.donor {
                format!(
                    "{} {} + {}",
                    coord(cell),
                    card.id.def().name,
                    donor.def().name
                )
            } else {
                format!("{} {}", coord(cell), card.id.def().name)
            }
        }
        None => "Idle".into(),
    }
}

pub(super) fn summary(tick: &Tick, i: usize, round: u8) -> String {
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
        .map(|e| event(e, round))
        .collect();
    if effects.is_empty() {
        return if tick.actors[i].is_none() {
            "Idle · route ended".into()
        } else {
            format!("{} · no active effect", actor(tick, i))
        };
    }
    // Single or two crisp lines fitting cleanly under the header bar.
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

pub(super) struct ChainSummary {
    pub chain: usize,
    pub entry_cell: usize,
    pub raw_dmg: [u32; 2],
    pub blocked_by_opp: [u32; 2],
    pub scored: [u32; 2],
}

pub(super) fn chain_breakdown(t: &Timeline, round: u8) -> Vec<ChainSummary> {
    ENTRIES
        .iter()
        .take(entry_count(round))
        .enumerate()
        .map(|(idx, &(entry_cell, _))| {
            let chain = idx + 1;
            if let Some(step) = t
                .ticks
                .iter()
                .find(|tick| tick.chain == chain && tick.settlement())
            {
                let raw_dmg = raw(step);
                let blocked_by_opp = [
                    step.after[1].blocked - step.before[1].blocked,
                    step.after[0].blocked - step.before[0].blocked,
                ];
                let scored = [
                    step.after[0].score - step.before[0].score,
                    step.after[1].score - step.before[1].score,
                ];
                ChainSummary {
                    chain,
                    entry_cell,
                    raw_dmg,
                    blocked_by_opp,
                    scored,
                }
            } else {
                ChainSummary {
                    chain,
                    entry_cell,
                    raw_dmg: [0, 0],
                    blocked_by_opp: [0, 0],
                    scored: [0, 0],
                }
            }
        })
        .collect()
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
                .find(|e| e.side == side && matches!(e.effect, Effect::Shield(n) if n > 0))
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

pub(super) fn details(t: &Timeline, cursor: usize, round: u8) -> Vec<String> {
    let mut rows = vec![];
    if let Some(tick) = t.ticks[..cursor].last() {
        for (i, b) in tick.before.iter().enumerate() {
            let a = tick.after[i];
            rows.push(format!(
                "{}    {}    ·    Mana {} → {}    Charge {} → {}    Shield {} → {}    Score {} → {}",
                owner(i, round),
                actor(tick, i),
                b.mana,
                a.mana,
                b.charge,
                a.charge,
                b.shield,
                a.shield,
                b.score,
                a.score
            ));
        }
        for e in &tick.events {
            rows.push(format!("{}    {}", owner(e.side, round), event(e, round)));
        }
    } else {
        for src in &t.auras {
            let kind = if src.id.global() {
                "Both"
            } else {
                owner(src.at.side, round)
            };
            // Abundance fires before its own bonus. Weaver and Eclipse
            // take their first snapshot after every opening effect.
            let value = match src.id {
                Id::Weaver | Id::Eclipse => t.start[src.at.side].board[src.at.cell].unwrap().value,
                _ => src.value,
            };
            rows.push(format!(
                "{kind}    ·    {} {} {}    {}",
                owner(src.at.side, round),
                coord(src.at.cell),
                src.id.def().name,
                src.id.def().rule.replace('V', &value.to_string())
            ));
        }
        for e in &t.opening {
            if e.source.is_some_and(|s| s.id == Id::Abundance) {
                continue;
            }
            rows.push(format!("{}    {}", owner(e.side, round), event(e, round)));
        }
        if rows.is_empty() {
            rows.push("No auras, globals or opening effects".into());
        }
    }
    rows
}

pub(super) fn can_open(t: &Timeline, p: &Playback, a: Action, round: u8) -> bool {
    let Action::Battle(Control::Open(panel)) = a else {
        return false;
    };
    match (p.panel, panel) {
        (None | Some(Panel::Boards | Panel::Details(_) | Panel::History(_)), Panel::Original) => {
            true
        }
        (
            None | Some(Panel::Boards | Panel::Details(_) | Panel::History(_) | Panel::Original),
            Panel::History(page),
        ) => page <= p.reached / PAGE,
        (
            None | Some(Panel::Boards | Panel::Details(_) | Panel::History(_) | Panel::Original),
            Panel::Details(page),
        ) => page < details(t, p.cursor, round).len().div_ceil(PAGE),
        _ => false,
    }
}

pub(super) fn panel(s: &mut Scene, t: &Timeline, p: &Playback, panel: Panel, round: u8) {
    use Action::*;
    s.targets.clear();
    s.fill_alpha(Area(0., 0., DESIGN.x, DESIGN.y), INK, 0.72);
    s.fill(Area(0., 1012., 1920., 68.), INK);
    s.center(
        Area(0., 1012., 1920., 68.),
        "Playback paused    ·    Esc to return",
        18.,
        MUTED,
    );
    let area = Area(264., 96., 1392., 886.);
    s.fill(area, INK);
    s.border(area, 2., GOLD);

    // Unified header tabs: Details | History | Starting Boards + Close
    let is_details = matches!(panel, Panel::Details(_));
    let is_history = matches!(panel, Panel::History(_));
    s.button(
        Area(302., 122., 164., 48.),
        if p.cursor == 0 { "Sources" } else { "Details" },
        Battle(Control::Open(Panel::Details(0))),
        true,
        is_details,
    );
    s.button(
        Area(478., 122., 164., 48.),
        "History",
        history(p),
        true,
        is_history,
    );
    s.button(
        Area(654., 122., 212., 48.),
        "Starting Boards",
        Battle(Control::Open(Panel::Original)),
        true,
        false,
    );
    s.button(Area(1468., 122., 150., 48.), "Close", Close, true, false);
    s.fill(Area(302., 182., 1316., 1.5), 0x5a4932);

    let opp = owner(1, round);
    let (page, count, subtitle, switch): (_, _, String, fn(usize) -> Panel) = match panel {
        Panel::History(page) => {
            let first = page * PAGE;
            for j in first..=(first + PAGE - 1).min(p.reached) {
                let y = 236. + (j - first) as f32 * 62.;
                s.button(
                    Area(302., y, 138., 50.),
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
                        "Chain {}    ·    You: {}    /    {opp}: {}    ·    Score {} – {}",
                        tick.chain,
                        actor(tick, 0),
                        actor(tick, 1),
                        tick.after[0].score,
                        tick.after[1].score
                    )
                };
                s.text(Area(462., y, 1156., 50.), label, 18., TEXT);
            }
            (
                page,
                p.reached + 1,
                format!("History    /    You  ·  {opp}  ·  Total Score"),
                Panel::History,
            )
        }
        Panel::Details(page) => {
            let rows = details(t, p.cursor, round);
            for (j, row) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
                let y = 236. + j as f32 * 62.;
                s.fill(Area(302., y, 1316., 54.), PANEL);
                s.text(Area(320., y, 1280., 54.), row, 19., TEXT);
            }
            (
                page,
                rows.len(),
                if p.cursor == 0 {
                    "Opening    /    Sources and effects".into()
                } else {
                    format!("Step {}    /    Resolution order (You & {opp})", p.cursor)
                },
                Panel::Details,
            )
        }
        Panel::Original | Panel::Boards | Panel::Inspect { .. } => unreachable!(),
    };
    s.text(Area(302., 190., 1280., 38.), subtitle, 20., GOLD);

    let pages = count.div_ceil(PAGE);
    s.center(
        Area(850., 894., 220., 52.),
        format!("{} / {pages}", page + 1),
        19.,
        MUTED,
    );
    for (x, label, next) in [
        (630., "Previous", page.checked_sub(1)),
        (1090., "Next", Some(page + 1).filter(|n| *n < pages)),
    ] {
        s.button(
            Area(x, 894., 196., 52.),
            label,
            Battle(Control::Open(switch(next.unwrap_or(page)))),
            next.is_some(),
            false,
        );
    }
}
