use super::*;
use std::collections::VecDeque;

/// Distinct accent tint per board entry chain (Chain 1 Gold, Chain 2 Blue, Chain 3 Green).
pub(super) fn chain_color(chain: usize) -> u32 {
    match chain {
        1 => GOLD,
        2 => BLUE,
        _ => GREEN,
    }
}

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
            (Choice::Owned(a), Some(Action::Sell)) => Some(Command::Sell(a)),
            (Choice::Offer(slot), Some(Action::Cell(at))) => Some(Command::Buy { slot, at }),
            (Choice::Receiver(receiver), Some(Action::Cell(donor)))
                if receiver != donor && plain(&r.shop, donor) =>
            {
                Some(Command::Infuse { receiver, donor })
            }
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
        Self::baseline(r)
    }

    pub fn baseline(r: &Run) -> Self {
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

    pub fn visited_mask(&self, round: u8) -> [bool; 12] {
        let mut mask = [false; 12];
        for k in 1..=entry_count(round) {
            for cell in self.visits(k) {
                mask[cell] = true;
            }
        }
        mask
    }

    /// Model-faithful directed edges `(from, to, arched)` for chain `k`, supporting
    /// `Fork` branches, `Axis` first-card pass-through, and `Bridge` jumps over gaps.
    #[cfg(test)]
    pub fn edges(&self, k: usize) -> Vec<(usize, usize, bool)> {
        chain_edges(&self.timeline.initial[0].board, k)
    }

    #[cfg(test)]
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

    #[cfg(test)]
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
                let why = skip_reason(src.id, e.effect)?;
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

    /// Zero-jargon skip notices (no `#1` or `A2` coordinate prefixes) for the live forecast pill.
    pub fn short_skips(&self) -> Vec<String> {
        self.timeline
            .opening
            .iter()
            .chain(self.timeline.ticks.iter().flat_map(|t| t.events.iter()))
            .filter_map(|e| {
                let src = e.source?;
                let why = skip_reason(src.id, e.effect)?;
                Some(format!("{} {why}", src.id.def().name))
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

    #[cfg(test)]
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
            Some(Command::Buy { at, .. }) => {
                let dir = self.shop.board[at].unwrap().dir;
                format!(
                    "{} {}   ·   {}g → {}g{}",
                    coord(at),
                    dir.arrow(),
                    r.shop.gold,
                    self.shop.gold,
                    above(at)
                )
            }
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

fn skip_reason(id: Id, effect: Effect) -> Option<String> {
    Some(match effect {
        Effect::MissingMana(n) => format!("needs {n} Mana"),
        Effect::MissingCharge(n) => format!("needs {n} Charge"),
        Effect::NotFirst => "must be first".into(),
        Effect::NotLast => "must be last".into(),
        Effect::NoTarget => match id {
            Id::Curse => "no opposite",
            Id::Squire => "nothing above",
            Id::Banner => "no neighbors",
            _ => "no next card",
        }
        .into(),
        _ => return None,
    })
}

pub(super) fn chain_edges(board: &Board, k: usize) -> Vec<(usize, usize, bool)> {
    let Some(&(entry_cell, entry_dir)) = ENTRIES.get(k - 1) else {
        return Vec::new();
    };
    if board[entry_cell].is_none() {
        return Vec::new();
    }
    let axis = board.iter().flatten().any(|c| c.has(Id::Axis));
    let mut queued = [false; 12];
    let mut queue = VecDeque::new();
    queued[entry_cell] = true;
    queue.push_back((entry_cell, entry_dir));
    let mut edges = Vec::new();
    let mut visits = 0usize;
    while let Some((i, incoming)) = queue.pop_front() {
        let Some(c) = board[i] else { continue };
        let straight = c.has(Id::Fork) || (axis && visits == 0);
        let dirs: [Option<Direction>; 2] = [
            Some(c.dir),
            (straight && incoming != c.dir).then_some(incoming),
        ];
        for d in dirs.into_iter().flatten() {
            let mut pos = i;
            let mut steps = 0usize;
            while let Some(j) = d.step(pos) {
                steps += 1;
                if board[j].is_some() {
                    if !queued[j] {
                        queued[j] = true;
                        queue.push_back((j, d));
                        edges.push((i, j, steps > 1));
                    }
                    break;
                }
                if !c.has(Id::Bridge) {
                    break;
                }
                pos = j;
            }
        }
        visits += 1;
    }
    edges
}

/// Draws glowing directional chain-flow connectors between linked cards on `right` board.
/// Uses edge-straddling anchor points so portraits stay completely clear of connector clutter.
pub(super) fn draw_connectors(s: &mut Scene, board: &Board, round: u8, right: bool) {
    for k in 1..=entry_count(round) {
        let col = chain_color(k);
        let (entry_cell, _) = ENTRIES[k - 1];
        if board[entry_cell].is_some() {
            let a = square(right, entry_cell);
            let c = a.center();
            let (from, to) = match k {
                1 => (Vec2::new(a.0 - 28., c.y), Vec2::new(a.0 + 12., c.y)),
                2 => (Vec2::new(c.x, a.1 - 28.), Vec2::new(c.x, a.1 + 10.)),
                _ => (
                    Vec2::new(c.x, a.1 + a.3 + 28.),
                    Vec2::new(c.x, a.1 + a.3 - 10.),
                ),
            };
            s.board_connector(from, to, col, 0.9, false, k as u8);
        }
        for (from_cell, to_cell, arched) in chain_edges(board, k) {
            let a = square(right, from_cell);
            let b = square(right, to_cell);
            let delta = b.center() - a.center();
            let (from_pt, to_pt) = if delta.x.abs() >= delta.y.abs() {
                let sign = delta.x.signum();
                (
                    a.center() + Vec2::new(sign * 84., 0.),
                    b.center() - Vec2::new(sign * 84., 0.),
                )
            } else {
                let sign = delta.y.signum();
                (
                    a.center() + Vec2::new(0., sign * 130.),
                    b.center() - Vec2::new(0., sign * 130.),
                )
            };
            s.board_connector(from_pt, to_pt, col, 0.85, arched, k as u8);
        }
    }
}

/// Compact, zero-jargon live yield forecast strip (`Hit · Shield · Mana · Charge` + concise pill).
pub(super) fn draw_forecast(
    g: &Game,
    s: &mut Scene,
    p: &Preview,
    base: &Preview,
    area: Area,
) {
    let r = run(g);
    s.panel(area);

    // When the board is completely empty and the player hovers an offer, show a clean solo preview.
    let solo = if g.choice == Choice::Idle
        && r.shop.board.iter().all(Option::is_none)
        && let Some(Action::Offer(slot)) = g.shop_ui.hover.or(g.focus)
        && let Some(offer) = r.shop.offers[slot]
        && let Some((shop, timeline)) = r.preview(Command::Buy { slot, at: 4 })
    {
        Some((
            offer.id,
            Preview {
                shop,
                timeline,
                command: None,
            },
        ))
    } else {
        None
    };

    let active = solo.as_ref().map_or(p, |(_, sp)| sp);
    let end = active.timeline.end()[0];
    let base_end = base.timeline.end()[0];
    let show_delta = p.command.is_some() && solo.is_none();

    let stats = [
        ("Hit", end.score, base_end.score, GOLD),
        ("Shield", end.shield, base_end.shield, BLUE),
        ("Mana", end.mana, base_end.mana, 0x8de2ff),
        ("Charge", end.charge, base_end.charge, GREEN),
    ];
    let pad = 16.;
    let gap = 12.;
    let cell_w = (area.2 - pad * 2. - gap * 3.) / 4.;
    let stat_h = 66.;
    let stat_y = area.1 + 12.;

    for (idx, (label, val, old, col)) in stats.into_iter().enumerate() {
        let x = area.0 + pad + idx as f32 * (cell_w + gap);
        let box_a = Area(x, stat_y, cell_w, stat_h);
        s.fill_alpha(box_a, 0x070a15, 0.85);
        s.border(box_a, 1., 0x2a3048);
        s.serif(Area(x + 12., stat_y + 6., cell_w - 24., 22.), label, 15., MUTED);
        let diff = val as i64 - old as i64;
        if show_delta && diff != 0 {
            let sign = if diff > 0 { "+" } else { "" };
            let dcol = if diff > 0 { GREEN } else { ROSE };
            s.serif(
                Area(x + 6., stat_y + 28., cell_w * 0.52, 34.),
                val.to_string(),
                26.,
                col,
            );
            s.serif(
                Area(x + cell_w * 0.50, stat_y + 31., cell_w * 0.46, 30.),
                format!("{sign}{diff}"),
                19.,
                dcol,
            );
        } else {
            s.serif(
                Area(x, stat_y + 28., cell_w, 34.),
                val.to_string(),
                26.,
                if val > 0 { col } else { MUTED },
            );
        }
    }

    // Concise status pill cleanly BELOW the forecast strip ONLY when something needs attention.
    let pill_y = area.1 + area.3 + 8.;
    let pill_h = 34.;
    let focus_cell = match p.command {
        Some(Command::Buy { at, .. }) => Some(at),
        Some(Command::Infuse { receiver, .. }) => Some(receiver),
        Some(Command::Move(_, b)) => Some(b),
        _ => None,
    };
    let skips = active.short_skips();
    let growth = active.growth();

    let pill: Option<(String, u32, u32)> = if let Some((id, _)) = &solo {
        if let Some(first) = skips.first() {
            Some((format!("Solo {}  ·  {first}", id.def().name), 0x2b1318, ROSE))
        } else {
            Some((format!("Solo preview  ·  {}", id.def().name), 0x161c2e, GOLD))
        }
    } else if let Some(at) = focus_cell
        && let Some(card) = p.shop.board[at]
        && !p.visited_mask(r.round)[at]
        && !card.lines().any(|id| id.aura() || id.global())
    {
        Some(("Off-route  ·  card won't activate".into(), 0x2b1318, ROSE))
    } else if let Some(first) = skips.first() {
        let extra = if skips.len() > 1 {
            format!("  +{} more", skips.len() - 1)
        } else {
            String::new()
        };
        Some((format!("Skips: {first}{extra}"), 0x2b1318, ROSE))
    } else if !growth.is_empty() {
        Some(("Shop end  ·  Blacksmith +1 V".into(), 0x111d2e, BLUE))
    } else {
        None
    };

    if let Some((msg, bg, fg)) = pill {
        let pill_a = Area(area.0, pill_y, area.2, pill_h);
        s.fill_alpha(pill_a, bg, 0.92);
        s.border(pill_a, 1.5, fg);
        s.serif(pill_a, msg, 17., fg);
    }
}
