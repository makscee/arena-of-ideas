use super::{choreography::*, *};
use Action::*;

fn aura_names(t: &Timeline, side: Option<usize>) -> Vec<&'static str> {
    let mut list = Vec::new();
    for src in &t.auras {
        let owner = (!src.id.global()).then_some(src.at.side);
        if owner == side && !list.contains(&src.id.def().name) {
            list.push(src.id.def().name);
        }
    }
    list
}

fn pair([a, b]: [u32; 2]) -> String {
    if a >= 1000 || b >= 1000 {
        format!("{a}–{b}")
    } else {
        format!("{a} – {b}")
    }
}

fn draw_battle_board(
    s: &mut Scene,
    side: usize,
    b: &Board,
    active: Option<usize>,
    round: u8,
    active_chain: usize,
    clickable: bool,
) {
    let right = side == 1;
    let active_entry = ENTRIES[active_chain.saturating_sub(1).min(2)].0;
    for (cell, card) in b.iter().enumerate() {
        let a = square(right, cell);
        if let Some(card) = card {
            ChainCardFace {
                card: *card,
                active: active == Some(cell),
                offer: false,
            }
            .draw(s, a);
            if clickable {
                s.targets.push((a, Battle(Control::Inspect(side, cell))));
            }
        } else {
            let is_entry = cell == active_entry
                || cell == 4
                || (round >= 3 && cell == 3)
                || (round >= 5 && cell == 11);
            // Strip A1-D3 coordinate clutter on battle empty slots.
            slot(s, a, "", is_entry);
        }
    }

    // Balanced, crisp entry arrows on BOTH boards (never cramped against the center spine).
    let x = square(right, 0).0;
    let entry1_color = if active_chain == 1 { GOLD } else { 0x9b8254 };
    let arrow_x = if right { 1027. } else { 8. };
    s.center(Area(arrow_x, 524., 24., 34.), "→", 24., entry1_color);

    // Entry 2 (D1, open Round 3+)
    if round >= 3 {
        let col = if active_chain == 2 { GOLD } else { 0x9b8254 };
        s.center(Area(x + 636., 74., 198., 28.), "↓", 22., col);
    } else {
        s.center(Area(x + 636., 76., 198., 24.), "↓  R3", 14., 0x6f7086);
    }

    // Entry 3 (D3, open Round 5+)
    if round >= 5 {
        let col = if active_chain == 3 { GOLD } else { 0x9b8254 };
        s.center(Area(x + 636., 978., 198., 24.), "↑", 20., col);
    }
}

fn draw_header_pill(
    s: &mut Scene,
    area: Area,
    value: u32,
    label: &str,
    tint: u32,
    pulse: f32,
    shatter: bool,
) {
    let active_rim = if shatter {
        AMBER
    } else if pulse > 0.05 || value > 0 {
        tint
    } else {
        0x34384e
    };
    let bg = if shatter {
        0x2e1510
    } else if pulse > 0.15 {
        0x192038
    } else {
        0x0b1020
    };
    s.fill_alpha(area, bg, 0.92);
    s.border(
        area,
        if pulse > 0.05 || shatter { 2.5 } else { 1.2 },
        active_rim,
    );
    let text = format!("{value} {label}");
    let size = if text.chars().count() > 13 {
        14.
    } else if text.chars().count() > 11 {
        15.5
    } else {
        17.
    };
    s.serif(
        area,
        text,
        size,
        if shatter {
            AMBER
        } else if value > 0 || pulse > 0.05 {
            tint
        } else {
            MUTED
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn header(
    s: &mut Scene,
    t: &Timeline,
    side_idx: usize,
    name: &str,
    side: Side,
    chain_dmg: u32,
    pulse: &HudPulse,
    caption: String,
    round: u8,
) {
    let x = square(side_idx == 1, 0).0;
    let color = [BLUE, ROSE][side_idx];
    s.title(Area(x, 4., 162., 48.), name, 34., color);

    draw_header_pill(
        s,
        header_pill(side_idx, 0),
        chain_dmg,
        "Chain Dmg",
        EMBER,
        pulse.damage[side_idx],
        false,
    );
    draw_header_pill(
        s,
        header_pill(side_idx, 1),
        side.shield,
        "Shield",
        GREEN,
        pulse.shield[side_idx],
        pulse.shield_shatter[side_idx],
    );
    draw_header_pill(
        s,
        header_pill(side_idx, 2),
        side.mana,
        "Mana",
        BLUE,
        pulse.mana[side_idx],
        false,
    );
    draw_header_pill(
        s,
        header_pill(side_idx, 3),
        side.charge,
        "Charge",
        GOLD,
        pulse.charge[side_idx],
        false,
    );

    s.fill(Area(x, 54., 834., 1.), 0x53432f);

    let auras = aura_names(t, Some(side_idx));
    let caption_w = if !auras.is_empty() { 458. } else { 626. };
    let _ = round;
    s.text(Area(x, 56., caption_w, 42.), caption, 16., color);

    // Clean header aura pill (replaces card-portrait sticky notes).
    if !auras.is_empty() {
        let pill = Area(x + 464., 60., 166., 32.);
        s.fill_alpha(pill, 0x0d1428, 0.94);
        s.border(pill, 1.5, GOLD);
        s.serif(pill, format!("Aura: {}", auras.join(" · ")), 14., GOLD);
    }
}

fn verdict_label(state: Snapshot, round: u8) -> (&'static str, u32) {
    match state[0].score.cmp(&state[1].score) {
        std::cmp::Ordering::Greater => (if round == 8 { "Crowned" } else { "Victory" }, GREEN),
        std::cmp::Ordering::Less => (if round == 8 { "No Crown" } else { "Defeat" }, ROSE),
        std::cmp::Ordering::Equal => ("Draw", GOLD),
    }
}

fn spine(s: &mut Scene, g: &Game, t: &Timeline, staged: &StagedView) {
    let p = &g.playback;
    let seen = &t.ticks[..p.cursor];
    let tick = seen.last();
    let end = p.cursor == t.ticks.len();
    let state = staged.display;

    // Symmetrical center spine (x = 894..1026, width 132, exact center 960).
    for x in [894., 1026.] {
        s.fill(Area(x, 16., 1., 958.), 0x453e34);
        for y in [16., 974.] {
            s.diamond(x, y, 3.5, 0xb58a50);
        }
    }
    s.divider(904., 6., 112.);

    let area = |y, h| Area(898., y, 124., h);
    s.center(
        area(12., 28.),
        format!("ROUND {} / 8", g.run.round),
        15.,
        GOLD,
    );

    let (status_label, status_col) = if end {
        verdict_label(t.end(), g.run.round)
    } else if p.paused {
        ("Paused", TEXT)
    } else {
        ("Playing", TEXT)
    };
    s.title(area(40., 46.), status_label, 28., status_col);

    // TOTAL SCORE plaque — clearly separated & visually elevated above Chain Damage.
    let score_box = Area(900., 94., 120., 112.);
    let score_hot = staged.pulse.score[0].max(staged.pulse.score[1]) > 0.05;
    s.fill_alpha(score_box, if score_hot { 0x221a0d } else { 0x0c1121 }, 0.94);
    s.border(
        score_box,
        if score_hot { 2.5 } else { 1.5 },
        if score_hot { GOLD_BRIGHT } else { 0x7c6238 },
    );
    s.center(
        Area(900., 98., 120., 24.),
        if end { "FINAL SCORE" } else { "TOTAL SCORE" },
        13.5,
        GOLD,
    );
    let totals = pair(state.map(|side| side.score));
    s.serif(
        Area(900., 122., 120., 54.),
        &totals,
        match totals.chars().count() {
            0..=6 => 30.,
            7..=8 => 22.,
            _ => 17.,
        },
        TEXT,
    );
    s.serif(Area(904., 178., 54., 22.), "You", 13., BLUE);
    s.serif(
        Area(962., 178., 54., 22.),
        if g.run.round == 8 { "Chmp" } else { "Rival" },
        13.,
        ROSE,
    );

    // CHAIN DMG clash plaque — current chain's queued attack pool.
    let dmg_box = Area(900., 218., 120., 84.);
    let dmg_hot = staged.pulse.damage[0].max(staged.pulse.damage[1]) > 0.05;
    s.fill_alpha(dmg_box, 0x130d16, 0.90);
    s.border(
        dmg_box,
        if dmg_hot { 2.0 } else { 1.2 },
        if dmg_hot { EMBER } else { 0x5c3638 },
    );
    s.center(Area(900., 222., 120., 22.), "CHAIN DMG", 13.5, EMBER);
    let raw_str = pair(staged.chain_dmg);
    s.serif(
        Area(900., 244., 120., 34.),
        &raw_str,
        if raw_str.chars().count() > 8 {
            16.
        } else {
            21.
        },
        TEXT,
    );
    let sub_tag = match staged.pulse.settlement_phase {
        Some(SettlementStage::ShieldClash) => ("Shield clash", CYAN),
        Some(SettlementStage::ScoreStrike) => ("Scoring", GOLD_BRIGHT),
        Some(SettlementStage::Resolved) => ("Settled", GREEN),
        None => ("Queued", MUTED),
    };
    s.center(Area(900., 278., 120., 20.), sub_tag.0, 12.5, sub_tag.1);

    // Per-chain breakdown boxes.
    for (index, (entry, _)) in ENTRIES.iter().take(entry_count(g.run.round)).enumerate() {
        let y = 316. + index as f32 * 84.;
        let chain = index + 1;
        let result = seen
            .iter()
            .find(|step| step.chain == chain && step.settlement());
        let current = tick.map_or(1, |step| step.chain) == chain;
        let box_area = Area(900., y, 120., 74.);
        s.fill_alpha(box_area, 0x0b1020, 0.86);
        s.border(
            box_area,
            if current { 2. } else { 1. },
            if current { GOLD } else { LINE },
        );
        s.center(
            Area(900., y + 6., 120., 26.),
            format!("Chain {chain} · {}", coord(*entry)),
            14.,
            if current { GOLD } else { MUTED },
        );
        let (line, col) = if let Some(step) = result {
            (
                pair(std::array::from_fn(|i| {
                    step.after[i].score - step.before[i].score
                })),
                TEXT,
            )
        } else if current && tick.is_some() {
            ("Active".into(), GOLD)
        } else {
            ("Pending".into(), MUTED)
        };
        s.serif(Area(900., y + 36., 120., 30.), line, 17., col);
    }

    // Global auras cleanly displayed in center spine (never on cards).
    let globals = aura_names(t, None);
    let mut info_y = 576.;
    if !globals.is_empty() {
        let h = (32. + globals.len() as f32 * 24.).min(130.);
        let gbox = Area(900., info_y, 120., h);
        s.fill_alpha(gbox, 0x16120b, 0.92);
        s.border(gbox, 1.5, GOLD);
        s.center(Area(900., info_y + 4., 120., 24.), "GLOBAL", 13.5, GOLD);
        s.center(
            Area(902., info_y + 28., 116., h - 30.),
            globals.join("\n"),
            14.5,
            TEXT,
        );
        info_y += h + 14.;
    }

    // Step indicator / End record & Key Play shortcut when inspecting boards.
    if end {
        let [w, d, l] = g.run.record;
        s.center(area(info_y, 26.), "RECORD", 14., MUTED);
        s.serif(
            area(info_y + 26., 32.),
            format!("{w}W {d}D {l}L"),
            17.,
            TEXT,
        );
        if let Some(play) = log::key_play(t) {
            let btn_y = (info_y + 72.).min(840.);
            s.button(
                Area(900., btn_y, 120., 44.),
                "Key Play",
                Battle(Control::KeyPlay),
                true,
                false,
            );
            s.center(
                Area(898., btn_y + 48., 124., 40.),
                format!(
                    "{}\n{}",
                    coord(play.source.at.cell),
                    play.source.id.def().name
                ),
                14.,
                GOLD,
            );
        }
    } else if p.cursor == 0 {
        s.center(area(info_y, 28.), "OPENING", 15., GOLD);
        s.center(area(info_y + 28., 30.), "A2 opens", 14.5, MUTED);
    } else {
        s.center(area(info_y, 28.), format!("STEP {}", p.cursor), 16., TEXT);
        let (badge_txt, badge_col) = if tick.unwrap().settlement() {
            ("Settled", GREEN)
        } else {
            ("Resolved", GOLD)
        };
        s.center(area(info_y + 30., 28.), badge_txt, 15., badge_col);
    }
}

fn scrubber(s: &mut Scene, t: &Timeline, p: &Playback, x: f32, w: f32) {
    let track = Area(x, 1012., w, 46.);
    s.fill_alpha(track, 0x0b0f1e, 0.94);
    s.border(track, 1.2, 0x3b4059);

    let end_reached = p.reached == t.ticks.len();
    let key_cursor = end_reached
        .then(|| log::key_play(t).map(|kp| kp.cursor))
        .flatten();

    // Build visible list of reached step indices, guaranteeing each segment >= 40px wide
    // even in dense 25+ tick Round 8 battles.
    let total_reached = p.reached + 1;
    let max_visible = ((w - 12.) / 44.).floor().max(4.) as usize;
    let steps: Vec<usize> = if total_reached <= max_visible {
        (0..=p.reached).collect()
    } else {
        let mut set = Vec::with_capacity(max_visible);
        set.push(0);
        let inner_slots = max_visible.saturating_sub(2);
        let half = inner_slots / 2;
        let mut start = p.cursor.saturating_sub(half).max(1);
        let mut stop = (start + inner_slots - 1).min(p.reached.saturating_sub(1));
        if stop + 1 - start < inner_slots {
            start = stop.saturating_add(1).saturating_sub(inner_slots).max(1);
        }
        stop = stop.min(p.reached.saturating_sub(1));
        for j in start..=stop {
            set.push(j);
        }
        if let Some(kc) = key_cursor
            && kc > 0
            && kc < p.reached
            && !set.contains(&kc)
            && set.len() >= 3
        {
            let replace_idx = if kc < p.cursor { 1 } else { set.len() - 1 };
            if set[replace_idx] != p.cursor {
                set[replace_idx] = kc;
                set.sort_unstable();
            }
        }
        if !set.contains(&p.reached) {
            set.push(p.reached);
        }
        set
    };

    let pad = 6.;
    let gap = 4.;
    let count = steps.len();
    let max_seg_w = 84.;
    let avail = w - pad * 2. - gap * (count.saturating_sub(1)) as f32;
    let seg_w = (avail / count as f32).clamp(38., max_seg_w);
    let start_x = x + pad;

    for (idx, &j) in steps.iter().enumerate() {
        let sx = start_x + idx as f32 * (seg_w + gap);
        let seg = Area(sx, 1016., seg_w, 38.);
        let is_current = j == p.cursor;
        let is_key = key_cursor == Some(j);
        let is_settle = j > 0 && t.ticks[j - 1].settlement();

        let (bg, rim, fg) = if is_current {
            (0x462e14, GOLD_BRIGHT, 0xffe4aa)
        } else if is_key {
            (0x282010, GOLD, GOLD_BRIGHT)
        } else if is_settle {
            (0x13242b, CYAN, CYAN)
        } else {
            (0x13192c, 0x4b5370, TEXT)
        };

        s.fill_alpha(seg, bg, 0.96);
        s.border(seg, if is_current || is_key { 2.0 } else { 1.2 }, rim);

        let label = if j == 0 {
            "Start".to_string()
        } else if is_settle {
            format!("C{}", t.ticks[j - 1].chain)
        } else if is_key {
            format!("★{j}")
        } else {
            format!("{j}")
        };
        if label.contains('★') {
            s.center(seg, label, 15., fg);
        } else {
            s.serif(seg, label, if seg_w < 48. { 14. } else { 15.5 }, fg);
        }
        s.targets.push((seg, Jump(j)));
    }

    // Subtle hint in unused right space of the scrubber track.
    let used_right = start_x + count as f32 * (seg_w + gap);
    let rem_w = (x + w - 10.) - used_right;
    if rem_w >= 150. {
        let hint = if end_reached {
            if key_cursor.is_some() {
                "Click any step  ·  ★ Key Play"
            } else {
                "Click any step to scrub"
            }
        } else {
            "Timeline  ·  click reached steps"
        };
        s.text(
            Area(used_right + 10., 1016., rem_w - 10., 38.),
            hint,
            14.5,
            MUTED,
        );
    }
}

fn transport_bar(s: &mut Scene, g: &Game, t: &Timeline) {
    let p = &g.playback;
    let end = p.cursor == t.ticks.len();
    s.fill_alpha(Area(24., 1004., 1872., 62.), 0x070a15, 0.92);
    s.border(Area(24., 1004., 1872., 62.), 1.2, 0x3a342c);

    let btn = |x, w| Area(x, 1012., w, 46.);
    let scrubber_x = if !end {
        let speed = format!("{}×", p.speed.factor());
        s.button(
            btn(34., 106.),
            if p.paused { "Play" } else { "Pause" },
            Pause,
            true,
            !p.paused,
        );
        s.button(btn(148., 92.), "Step", Step, true, false);
        s.button(btn(248., 78.), &speed, Battle(Control::Speed), true, false);
        s.button(btn(334., 92.), "Skip", Skip, true, false);
        444.
    } else if g.run.round == 8 {
        s.button(
            btn(34., 112.),
            "Verdict",
            Battle(Control::ShowVerdict),
            true,
            false,
        );
        s.button(btn(154., 100.), "Replay", Review, true, false);
        s.button(
            btn(262., 146.),
            "Replay Seed",
            Battle(Control::Restart(g.run.seed)),
            true,
            false,
        );
        s.button(
            btn(416., 130.),
            "New Run",
            Battle(Control::Restart(g.next_seed)),
            true,
            true,
        );
        564.
    } else {
        s.button(
            btn(34., 112.),
            "Verdict",
            Battle(Control::ShowVerdict),
            true,
            false,
        );
        s.button(btn(154., 100.), "Replay", Review, true, false);
        s.button(btn(262., 148.), "Continue", Continue, true, true);
        428.
    };

    // Compact corner Details button (houses Details, History & Starting Boards).
    let details_x = 1744.;
    s.button(
        btn(details_x, 142.),
        if p.cursor == 0 { "Sources" } else { "Details" },
        Battle(Control::Open(Panel::Details(0))),
        true,
        false,
    );

    scrubber(s, t, p, scrubber_x, (details_x - 16.) - scrubber_x);
}

fn inspect_overlay(
    s: &mut Scene,
    t: &Timeline,
    state: Snapshot,
    p: &Playback,
    round: u8,
    side: usize,
    cell: usize,
) {
    let Some(card) = state[side].board[cell] else {
        return;
    };
    s.targets.clear();

    let owner_name = log::owner(side, round);
    let title = if let Some(donor) = card.donor {
        format!("{} + {}", card.id.def().name, donor.def().name)
    } else {
        card.id.def().name.to_string()
    };
    let caption = format!(
        "{owner_name}  ·  {title}  ·  V{}  {}",
        card.value,
        card.dir.arrow()
    );
    let tick = t.ticks[..p.cursor].last();
    let role_note = if tick.is_some_and(|tk| tk.actors[side] == Some(cell)) {
        "Active this tick"
    } else if card.lines().any(|id| id.global()) {
        "Global aura"
    } else if card.lines().any(|id| id.aura()) {
        "Side aura"
    } else {
        "Click anywhere or press Esc to close"
    };
    let note = if role_note.starts_with("Click") {
        format!("{}  ·  {role_note}", coord(cell))
    } else {
        format!(
            "{}  ·  {role_note}  ·  Click anywhere or Esc to close",
            coord(cell)
        )
    };

    s.set_zoom_card(ZoomCard {
        card,
        caption: Some(caption),
        note: Some(note),
        center: None,
        scale: Some(1.88),
    });

    // Push crisp Close button FIRST so focus highlight outlines only the button,
    // then full-stage inset target SECOND so clicking anywhere dismisses 3D inspect.
    s.button(
        Area(864., 944., 192., 42.),
        "Close  (Esc)",
        Close,
        true,
        false,
    );
    s.targets.push((Area(24., 24., 1872., 1032.), Close));
}

fn verdict_overlay(s: &mut Scene, g: &Game, t: &Timeline) {
    s.targets.clear();
    s.fill_alpha(Area(0., 0., DESIGN.x, DESIGN.y), INK, 0.85);

    // Top border aligns cleanly below the center spine's status header (`y = 92`),
    // framing the Verdict cleanly without slicing FINAL SCORE behind the top rim.
    let card = Area(490., 92., 940., 756.);
    s.fill(card, 0x090d1b);
    s.border(card, 2.5, GOLD);
    s.border(card.inset(6.), 1., 0x6b5330);

    let end_state = t.end();
    let (title, title_col) = verdict_label(end_state, g.run.round);
    let opp = log::owner(1, g.run.round);

    s.center(
        Area(520., 114., 880., 28.),
        format!("ROUND {} / 8  ·  BATTLE VERDICT", g.run.round),
        16.,
        GOLD,
    );
    s.title(Area(520., 144., 880., 74.), title, 56., title_col);
    s.divider(570., 224., 780.);

    // Final Total Score hero banner
    let score_banner = Area(540., 242., 840., 92.);
    s.fill_alpha(score_banner, 0x101629, 0.94);
    s.border(score_banner, 1.5, 0x5c4a31);
    s.serif(Area(560., 252., 240., 40.), "You", 24., BLUE);
    s.serif(
        Area(800., 248., 320., 52.),
        pair(end_state.map(|side| side.score)),
        42.,
        TEXT,
    );
    s.serif(Area(1120., 252., 240., 40.), opp, 24., ROSE);
    let [w, d, l] = g.run.record;
    s.center(
        Area(540., 302., 840., 28.),
        format!("FINAL TOTAL SCORE    ·    RUN RECORD  {w}W  {d}D  {l}L"),
        14.5,
        MUTED,
    );

    // Per-chain breakdown
    s.text(Area(540., 350., 840., 28.), "CHAIN BREAKDOWN", 15., GOLD);
    let chains = log::chain_breakdown(t, g.run.round);
    for (idx, c) in chains.iter().enumerate() {
        let y = 382. + idx as f32 * 56.;
        let row = Area(540., y, 840., 48.);
        s.fill_alpha(row, PANEL, 0.94);
        s.border(row, 1., 0x3b415c);
        s.serif(
            Area(554., y, 134., 48.),
            format!("Chain {} · {}", c.chain, coord(c.entry_cell)),
            16.,
            GOLD,
        );
        let you_txt = format!(
            "You: {} dmg ({} blk) → +{}",
            c.raw_dmg[0], c.blocked_by_opp[0], c.scored[0]
        );
        let opp_txt = format!(
            "{opp}: {} dmg ({} blk) → +{}",
            c.raw_dmg[1], c.blocked_by_opp[1], c.scored[1]
        );
        s.text(Area(696., y, 336., 48.), you_txt, 15.5, BLUE);
        s.text(Area(1040., y, 332., 48.), opp_txt, 15.5, ROSE);
    }

    // Decisive Key Play highlight + direct jump button
    let kp_y = 564.;
    if let Some(play) = log::key_play(t) {
        let kp_box = Area(540., kp_y, 840., 76.);
        s.fill_alpha(kp_box, 0x18130c, 0.94);
        s.border(kp_box, 1.5, GOLD);
        let src = play.source;
        let who = log::owner(src.at.side, g.run.round);
        let effect = match play.effect {
            Effect::Shield(n) => format!("+{n} Shield"),
            Effect::Damage(n) => format!("{n} Chain Damage"),
            _ => String::new(),
        };
        let chain = t.ticks[play.cursor - 1].chain;
        s.text(
            Area(560., kp_y + 8., 600., 28.),
            format!("KEY PLAY  ·  CHAIN {chain}"),
            14.,
            GOLD,
        );
        s.text(
            Area(560., kp_y + 34., 600., 34.),
            format!(
                "{who} {} {}  ({effect})",
                coord(src.at.cell),
                src.id.def().name
            ),
            19.,
            TEXT,
        );
        s.button(
            Area(1184., kp_y + 14., 178., 48.),
            "Jump to Play",
            Battle(Control::KeyPlay),
            true,
            false,
        );
    } else {
        s.center(
            Area(540., kp_y + 18., 840., 40.),
            "No decisive play recorded",
            16.,
            MUTED,
        );
    }

    // Action row: Inspect Boards | Details | Primary CTA (Continue / Replay Seed + New Run)
    let act_y = 674.;
    s.button(
        Area(540., act_y, 186., 54.),
        "Inspect Boards",
        Battle(Control::Open(Panel::Boards)),
        true,
        false,
    );
    s.button(
        Area(742., act_y, 146., 54.),
        "Details",
        Battle(Control::Open(Panel::Details(0))),
        true,
        false,
    );
    if g.run.round == 8 {
        s.button(
            Area(994., act_y, 184., 54.),
            "Replay Seed",
            Battle(Control::Restart(g.run.seed)),
            true,
            false,
        );
        s.button(
            Area(1194., act_y, 186., 54.),
            "New Run",
            Battle(Control::Restart(g.next_seed)),
            true,
            true,
        );
    } else {
        s.button(
            Area(1148., act_y, 232., 54.),
            "Continue",
            Continue,
            true,
            true,
        );
    }

    s.center(
        Area(540., 762., 840., 36.),
        "Press Esc or Inspect Boards to examine cards & settlement beams",
        15.,
        MUTED,
    );
}

pub fn view(g: &Game, s: &mut Scene) {
    let t = g.run.battle.as_ref().unwrap();
    let p = &g.playback;
    let end = p.cursor == t.ticks.len();
    let original = p.panel == Some(Panel::Original);
    let show_verdict = end && p.panel.is_none();

    let staged = if original {
        StagedView {
            display: t.initial,
            chain_dmg: [0, 0],
            pulse: HudPulse::default(),
        }
    } else {
        choreography::stage(g, t, s)
    };

    let tick = t.ticks[..p.cursor].last();
    let active_chain = tick.map_or(1, |step| step.chain);
    let clickable_cards =
        !original && !show_verdict && matches!(p.panel, None | Some(Panel::Boards));

    for (i, side) in staged.display.into_iter().enumerate() {
        let name = log::owner(i, g.run.round);
        let caption = if original {
            "Before opening effects".into()
        } else if let Some(tick) = tick {
            log::summary(tick, i, g.run.round)
        } else {
            "A2 enters first".into()
        };
        header(
            s,
            t,
            i,
            name,
            side,
            staged.chain_dmg[i],
            &staged.pulse,
            caption,
            g.run.round,
        );
        draw_battle_board(
            s,
            i,
            &side.board,
            if original {
                None
            } else {
                tick.and_then(|step| step.actors[i])
            },
            g.run.round,
            active_chain,
            clickable_cards,
        );
    }

    if original {
        s.center(Area(886., 348., 148., 96.), "Starting\nboards", 22., GOLD);
        s.button(Area(898., 590., 124., 52.), "Close", Close, true, true);
        return;
    }

    spine(s, g, t, &staged);
    transport_bar(s, g, t);

    match p.panel {
        Some(Panel::Inspect { side, cell, .. }) => {
            s.beams.clear();
            s.deltas.clear();
            inspect_overlay(s, t, staged.display, p, g.run.round, side, cell);
        }
        Some(panel @ (Panel::Details(_) | Panel::History(_))) => {
            s.beams.clear();
            s.deltas.clear();
            log::panel(s, t, p, panel, g.run.round);
        }
        Some(Panel::Boards) | Some(Panel::Original) => {}
        None if show_verdict => {
            s.beams.clear();
            s.deltas.clear();
            verdict_overlay(s, g, t);
        }
        None => {}
    }
}
