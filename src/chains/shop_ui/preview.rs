use super::*;

/// Previews are independent of the drawn ghost, even in round eight.
pub(super) struct Preview {
    pub shop: Shop,
    pub timeline: Timeline,
    pub command: Option<Command>,
}
impl Preview {
    pub fn new(g: &Game, hover: Option<Action>) -> Self {
        let r = run(g);
        let cmd = match (g.choice, hover) {
            (Choice::Owned(a), Some(Action::Cell(b))) if a != b => Some(Command::Move(a, b)),
            (Choice::Owned(a), Some(Action::Sell)) if g.shop_ui.drag.is_none() => {
                Some(Command::Sell(a))
            }
            (Choice::Offer(slot), Some(Action::Cell(at))) => Some(Command::Buy {
                slot,
                at,
                dir: Direction::Right,
            }),
            _ => pending(g.choice),
        };
        if let Some(command) = cmd
            && let Some((shop, timeline)) = r.preview(command)
        {
            return Self {
                shop,
                timeline,
                command: Some(command),
            };
        }
        let shop = r.shop.clone();
        let timeline = duel([shop.fight_board().unwrap(), [None; 12]], r.round);
        Self {
            shop,
            timeline,
            command: None,
        }
    }

    pub fn visits(&self, k: usize) -> Vec<usize> {
        self.timeline
            .ticks
            .iter()
            .filter(|t| t.chain == k)
            .filter_map(|t| t.actors[0])
            .collect()
    }
    pub fn route(&self, k: usize) -> String {
        let visits = self.visits(k);
        let Some(&last) = visits.last() else {
            return format!("{} empty", coord(ENTRIES[k - 1].0));
        };
        let card = self.shop.board[last].unwrap();
        let mut next = card.dir.step(last);
        while let Some(cell) = next
            && card.has(Id::Bridge)
            && self.shop.board[cell].is_none()
        {
            next = card.dir.step(cell);
        }
        let stop = match next {
            None => "edge".into(),
            Some(cell) if self.shop.board[cell].is_none() => format!("gap {}", coord(cell)),
            Some(cell) => format!("repeat {}", coord(cell)),
        };
        let order = visits.into_iter().map(coord).collect::<Vec<_>>().join(" ");
        format!("{order}  ·  {stop}")
    }
    pub fn skipped(&self) -> Vec<String> {
        self.timeline
            .opening
            .iter()
            .map(|e| (0, e))
            .chain(
                self.timeline
                    .ticks
                    .iter()
                    .flat_map(|t| t.events.iter().map(move |e| (t.chain, e))),
            )
            .filter_map(|(k, e)| {
                let src = e.source?;
                let why = match e.effect {
                    Effect::MissingMana(n) => format!("needs {n} Mana"),
                    Effect::MissingCharge(n) => format!("needs {n} Charge"),
                    Effect::NotFirst => "not first".into(),
                    Effect::NotLast => "not last".into(),
                    Effect::NoTarget => match src.id {
                        Id::Curse => "no opposite",
                        Id::Squire => "nothing above",
                        Id::Banner => "no neighbors",
                        _ => "no next card",
                    }
                    .into(),
                    _ => return None,
                };
                let chain = if k == 0 {
                    "Start".into()
                } else {
                    format!("#{k}")
                };
                Some(format!(
                    "{chain}   {} {} skipped · {why}",
                    coord(src.at.cell),
                    src.id.def().name
                ))
            })
            .collect()
    }
    pub fn growth(&self) -> Vec<String> {
        self.shop
            .board
            .iter()
            .zip(self.timeline.initial[0].board)
            .enumerate()
            .filter_map(|(i, (now, then))| {
                let (now, then) = ((*now)?, then?);
                (now.value != then.value)
                    .then(|| format!("{} V{} → {}", coord(i), now.value, then.value))
            })
            .collect()
    }
    pub fn effect(&self, g: &Game) -> String {
        let r = run(g);
        let before = &r.shop.board;
        let above = |at: usize| {
            if let Some(i) = at.checked_sub(4)
                && before[i] != self.shop.board[i]
                && let Some(c) = self.shop.board[i]
            {
                return format!("  ·  {} now V{} {}", coord(i), c.value, c.dir.arrow());
            }
            String::new()
        };
        match self.command {
            Some(Command::Move(a, b)) => format!(
                "{} {} → {}   ·   free",
                if before[b].is_some() { "Swap" } else { "Move" },
                coord(a),
                coord(b)
            ),
            Some(Command::Sell(a)) => format!("Sell {}   ·   +1g{}", coord(a), above(a)),
            Some(Command::Buy { at, dir, .. }) => format!(
                "{} {}   ·   {}g → {}g{}",
                coord(at),
                dir.arrow(),
                r.shop.gold,
                self.shop.gold,
                above(at)
            ),
            Some(Command::Infuse { receiver, donor }) => {
                let c = self.shop.board[receiver].unwrap();
                format!(
                    "Keep {} {}   ·   V{}   ·   Free {}",
                    coord(receiver),
                    c.dir.arrow(),
                    c.value,
                    coord(donor)
                )
            }
            _ => format!(
                "{}   ·   {} chain{}",
                if r.round == 8 {
                    "Crown fight"
                } else {
                    "Your build"
                },
                entry_count(r.round),
                if r.round < 3 { "" } else { "s" }
            ),
        }
    }
}

pub(super) fn draw(g: &Game, s: &mut Scene, p: &Preview) {
    let r = run(g);
    let end = p.timeline.end()[0];
    let row = |y| Area(1070., y, 592., 32.);
    s.panel(Area(1052., 700., 622., 278.));
    if g.choice == Choice::Idle
        && r.shop.board.iter().all(Option::is_none)
        && let Some(Action::Offer(slot)) = g.focus.or(g.shop_ui.hover)
        && let Some(id) = r.shop.offers[slot]
        && let Some((shop, timeline)) = r.preview(Command::Buy {
            slot,
            at: 4,
            dir: Direction::Right,
        })
    {
        // A sample, never a purchase. Keep the actual board and monetary balance untouched.
        let sample = Preview {
            shop,
            timeline,
            command: None,
        };
        let result = sample.timeline.end()[0];
        s.title(
            Area(1064., 717., 596., 55.),
            format!("{} at A2", id.def().name),
            32.,
            ink(id),
        );
        s.serif(
            Area(1064., 775., 596., 36.),
            "First card alone   ·   Empty rival",
            18.,
            MUTED,
        );
        s.serif(
            Area(1064., 819., 596., 48.),
            format!(
                "{} damage     {} Mana     {} Charge     {} Shield",
                result.score, result.mana, result.charge, result.shield
            ),
            21.,
            TEXT,
        );
        s.divider(1080., 885., 566.);
        let missed = sample.skipped();
        s.serif(
            Area(1068., 900., 590., 54.),
            missed.first().map_or(
                "Try another offer to compare. No gold spent.",
                String::as_str,
            ),
            18.,
            if missed.is_empty() { MUTED } else { ROSE },
        );
        return;
    }
    s.text(row(712.), p.effect(g), 20., GOLD);
    s.text(
        row(750.),
        "After shop effects   ·   Against an empty board",
        18.,
        MUTED,
    );
    s.text(
        row(782.),
        format!(
            "{} damage    {} Mana    {} Charge    {} Shield",
            end.score, end.mana, end.charge, end.shield
        ),
        18.,
        GREEN,
    );
    for k in 1..=entry_count(r.round) {
        s.text(
            row(820. + (k - 1) as f32 * 32.),
            format!("#{k}    {}", p.route(k)),
            17.,
            TEXT,
        );
    }
    s.divider(1070., 920., 586.);
    let focus = match p.command {
        Some(Command::Buy { at, .. }) => Some(at),
        Some(Command::Infuse { receiver, .. }) => Some(receiver),
        Some(Command::Move(_, b)) => Some(b),
        _ => None,
    };
    let skips = p.skipped();
    let growth = p.growth();
    if let Some(at) = focus
        && !p.timeline.ticks.iter().any(|t| t.actors[0] == Some(at))
    {
        s.text(
            row(928.),
            format!("{} off route  ·  No activation here", coord(at)),
            17.,
            ROSE,
        );
    } else if let Some(first) = skips.first() {
        let more = if skips.len() > 1 {
            format!("  +{}", skips.len() - 1)
        } else {
            String::new()
        };
        s.text(row(928.), format!("{first}{more}"), 17., ROSE);
    } else if let Some(first) = growth.first() {
        s.text(
            row(928.),
            format!("Blacksmith at shop end   ·   {first}"),
            17.,
            BLUE,
        );
    } else {
        s.text(
            row(928.),
            if g.shop_ui.practice.is_some() {
                "Exit copy to return to your original shop."
            } else if r.round == 8 {
                "Fight locks your board against the Champion."
            } else {
                "Fight reveals the rival and locks your changes."
            },
            17.,
            MUTED,
        );
    }
}

pub(super) fn markers(s: &mut Scene, p: &Preview, round: u8) {
    for k in 1..=entry_count(round) {
        for (i, cell) in p.visits(k).into_iter().enumerate() {
            let a = square(false, cell);
            let tag = Area(a.0 + 9. + 59. * (k - 1) as f32, a.1 + 117., 53., 29.);
            s.fill(tag, INK);
            s.border(tag, 1., BLUE);
            s.center(tag, format!("{k}.{}", i + 1), 17., TEXT);
        }
    }
}
