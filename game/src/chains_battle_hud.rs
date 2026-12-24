//! Dedicated Ability Chains battle & replay HUD (`makscee/games#160`):
//! - Beat-marked deterministic seekbar with forward/backward scrubbing and speed control
//! - Frame (`-1f`/`+1f`) and Beat (`< Beat`/`Beat >`) stepping + keyboard shortcuts
//! - Time-synced clickable Causal Chain Log highlighting WHY each link fired right now
//!   without overlapping desktop (`960x600`) or phone (`390x720`) battlefield units.
use crate::{
    audio::AudioEngine,
    field::Lineup,
    playback::{Duel, StrikeTuning},
    run_ui::{font_bold, font_type, track_control},
};
use arena::{
    chains::{combat::ContinuationKind, tower::ChainFight},
    run::ResultKind,
    timeline::BeatKind,
};
use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, Id, Key, Order, RichText, ScrollArea, Stroke, pos2, vec2,
};

const BG_PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
const BG_BAR: Color32 = Color32::from_rgba_premultiplied(0x10, 0x10, 0x12, 234);
const LINE: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
const INK: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE2);
const SUB: Color32 = Color32::from_rgb(0xAA, 0xA6, 0xA4);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xB4, 0x2C);
const MINT: Color32 = Color32::from_rgb(0x70, 0xE2, 0xCF);
const GOOD: Color32 = Color32::from_rgb(0x7C, 0xDF, 0x8A);
const DANGER: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x7A);

pub struct ChainsBattleHudMeta<'a> {
    pub battle_id: &'a str,
    pub floor: u32,
    pub fight_kind: ChainFight,
    pub left_name: &'a str,
    pub right_name: &'a str,
    pub is_replay: bool,
    pub has_active_run: bool,
    pub lives: u32,
    pub recoveries: u32,
    pub busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainsBattleHudAction {
    None,
    CopyLink,
    ExitReplay,
    Finish,
}

fn rgb32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn hud_btn(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text_color: Color32,
    compact: bool,
) -> egui::Response {
    let font_sz = if compact { 11.0 } else { 12.0 };
    let min_sz = if compact { vec2(44.0, 26.0) } else { vec2(54.0, 28.0) };
    let btn = egui::Button::new(RichText::new(label).font(font_bold(font_sz)).color(text_color))
        .fill(fill)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(5))
        .min_size(min_sz);
    track_control(label, ui.add(btn))
}

fn causal_badges(ev: &arena::chains::CausalEventRecord) -> Vec<&'static str> {
    let mut badges = Vec::new();
    if ev.lethal_contact {
        badges.push("[LETHAL]");
    }
    if ev.absorbed_contact {
        badges.push("[ABSORBED]");
    }
    if ev.delayed {
        badges.push("[DELAYED]");
    }
    if ev.raised_skeleton.is_some() {
        badges.push("[SKELETON 1/4]");
    }
    match ev.continuation {
        Some(ContinuationKind::SwapExchange) => badges.push("[SWAP]"),
        Some(ContinuationKind::FeastStolen { .. }) => badges.push("[FEAST]"),
        Some(ContinuationKind::BoneCannonSacrifice { .. }) => badges.push("[SACRIFICE]"),
        Some(ContinuationKind::RebirthReturned { .. }) if !ev.delayed => badges.push("[REVIVED]"),
        _ => {}
    }
    badges
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ctx: &egui::Context,
    duel: &mut Duel,
    lineup: &Lineup,
    tuning: &StrikeTuning,
    audio: &mut AudioEngine,
    meta: Option<ChainsBattleHudMeta<'_>>,
    log_open: &mut Option<bool>,
) -> ChainsBattleHudAction {
    let screen = ctx.content_rect();
    let compact = screen.width() < 640.0;
    let mut action = ChainsBattleHudAction::None;

    // Keyboard playback & scrubbing shortcuts when not typing in a field.
    if !ctx.wants_keyboard_input() {
        let (replay_key, pause_key, prev_frame, next_frame, prev_beat, next_beat, hud_key) =
            ctx.input(|i| {
                (
                    i.key_pressed(Key::Space),
                    i.key_pressed(Key::P),
                    i.key_pressed(Key::Comma),
                    i.key_pressed(Key::Period),
                    i.key_pressed(Key::OpenBracket),
                    i.key_pressed(Key::CloseBracket),
                    i.key_pressed(Key::I),
                )
            });
        if replay_key {
            audio.stop_for_replay();
            duel.seek(0.0, tuning, lineup.0);
            duel.paused = false;
        }
        if pause_key {
            duel.paused = !duel.paused;
        }
        if prev_frame {
            audio.stop_all();
            duel.step_frame(-1, tuning, lineup.0);
        }
        if next_frame {
            audio.stop_all();
            duel.step_frame(1, tuning, lineup.0);
        }
        if prev_beat {
            audio.stop_all();
            duel.step_beat(false, tuning, lineup.0);
        }
        if next_beat {
            audio.stop_all();
            duel.step_beat(true, tuning, lineup.0);
        }
        if hud_key {
            duel.inspect_overlay = !duel.inspect_overlay;
        }
    }

    let show_log = *log_open.get_or_insert(!compact);
    let (now, total) = duel.position(tuning);
    let current_beat = duel.current_beat(tuning);
    let trace_len = duel.causal_trace.len();
    let settled_outcome = duel.result();
    let is_ended = total > 0.0 && now >= total - 0.01 && settled_outcome.is_some();
    let battle_key = meta.as_ref().map(|m| m.battle_id).unwrap_or("sandbox");

    // 1. Compact top bar: matchup header + playback/step controls + Finish / Back to Shop
    let topbar_bottom = egui::Area::new(Id::new("chains_battle_topbar"))
        .order(Order::Foreground)
        .fixed_pos(pos2(8.0, 8.0))
        .show(ctx, |ui| {
            let max_w = (screen.width() - 16.0).max(240.0);
            egui::Frame::NONE
                .fill(BG_BAR)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_max_width(max_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                        if let Some(ref m) = meta {
                            let mode_tag = if m.is_replay {
                                "REPLAY"
                            } else {
                                match m.fight_kind {
                                    ChainFight::Boss => "BOSS",
                                    ChainFight::Champion => "FINAL",
                                    ChainFight::Climb => "BATTLE",
                                }
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{mode_tag} · F{} · {} vs {}",
                                    m.floor, m.left_name, m.right_name
                                ))
                                .font(font_bold(if compact { 11.5 } else { 12.5 }))
                                .color(GOLD),
                            );
                        }
                        let pause_lbl = if is_ended {
                            "Ended"
                        } else if duel.paused {
                            "Resume"
                        } else {
                            "Pause"
                        };
                        if hud_btn(ui, pause_lbl, BG_PANEL, if is_ended { SUB } else { INK }, compact).clicked() {
                            if is_ended {
                                audio.stop_for_replay();
                                duel.seek(0.0, tuning, lineup.0);
                                duel.paused = false;
                            } else {
                                duel.paused = !duel.paused;
                            }
                        }
                        if hud_btn(ui, "Replay", BG_PANEL, INK, compact).clicked() {
                            audio.stop_for_replay();
                            duel.seek(0.0, tuning, lineup.0);
                            duel.paused = false;
                        }
                        let speed_lbl = if duel.speed < 0.75 {
                            "0.5x"
                        } else if duel.speed > 1.5 {
                            "2x"
                        } else {
                            "1x"
                        };
                        if hud_btn(ui, speed_lbl, BG_PANEL, MINT, compact).clicked() {
                            duel.speed = if duel.speed < 0.75 {
                                1.0
                            } else if duel.speed < 1.5 {
                                2.0
                            } else {
                                0.5
                            };
                        }
                        if hud_btn(ui, "< Beat", BG_PANEL, SUB, compact).clicked() {
                            audio.stop_all();
                            duel.step_beat(false, tuning, lineup.0);
                        }
                        if hud_btn(ui, "Beat >", BG_PANEL, SUB, compact).clicked() {
                            audio.stop_all();
                            duel.step_beat(true, tuning, lineup.0);
                        }
                        if trace_len > 0 {
                            let log_lbl = if show_log {
                                format!("Hide Log ({trace_len})")
                            } else {
                                format!("Log ({trace_len})")
                            };
                            if hud_btn(
                                ui,
                                &log_lbl,
                                if show_log {
                                    Color32::from_rgb(0x1E, 0x26, 0x30)
                                } else {
                                    BG_PANEL
                                },
                                if show_log { MINT } else { SUB },
                                compact,
                            )
                            .clicked()
                            {
                                *log_open = Some(!show_log);
                            }
                        }
                        if let Some(ref m) = meta {
                            if hud_btn(ui, "Copy Link", BG_PANEL, GOLD, compact).clicked() {
                                action = ChainsBattleHudAction::CopyLink;
                            }
                            if m.is_replay {
                                let exit_lbl = if m.has_active_run {
                                    "Back to Shop"
                                } else {
                                    "Back to Lobby"
                                };
                                if hud_btn(
                                    ui,
                                    exit_lbl,
                                    Color32::from_rgb(0x28, 0x21, 0x13),
                                    GOLD,
                                    compact,
                                )
                                .clicked()
                                {
                                    action = ChainsBattleHudAction::ExitReplay;
                                }
                            } else if settled_outcome.is_some()
                                && hud_btn(
                                    ui,
                                    "Finish",
                                    Color32::from_rgb(0x28, 0x21, 0x13),
                                    GOLD,
                                    compact,
                                )
                                .clicked()
                                && !m.busy
                            {
                                action = ChainsBattleHudAction::Finish;
                            }
                        }
                    });
                    // Dedicated settled outcome + consequence banner inside top bar (never overlapped by log)
                    if let (Some(outcome), Some(m)) = (settled_outcome, meta.as_ref()) {
                        let (outcome_text, outcome_col) = if m.is_replay {
                            match outcome {
                                ResultKind::Win => (format!("Winner: {}", m.left_name), GOOD),
                                ResultKind::Loss => (format!("Winner: {}", m.right_name), DANGER),
                                ResultKind::Draw | ResultKind::Stalled => {
                                    ("Draw · Both fall".to_owned(), GOLD)
                                }
                            }
                        } else {
                            match (m.fight_kind, outcome) {
                                (ChainFight::Champion, ResultKind::Win) => (
                                    format!(
                                        "★ You won ({}) -> Claimed Crown on Floor {}!",
                                        m.left_name,
                                        m.floor + 1
                                    ),
                                    GOLD,
                                ),
                                (ChainFight::Boss, ResultKind::Win) => (
                                    format!(
                                        "★ You won ({}) -> Claimed Floor {} Boss! (Run ends)",
                                        m.left_name, m.floor
                                    ),
                                    GOOD,
                                ),
                                (ChainFight::Boss | ChainFight::Champion, ResultKind::Loss) => (
                                    format!(
                                        "You lost ({} defended Floor {}) -> Run ends",
                                        m.right_name, m.floor
                                    ),
                                    DANGER,
                                ),
                                (
                                    ChainFight::Boss | ChainFight::Champion,
                                    ResultKind::Draw | ResultKind::Stalled,
                                ) => (
                                    format!(
                                        "Draw ({} holds Floor {}) -> Run ends",
                                        m.right_name, m.floor
                                    ),
                                    DANGER,
                                ),
                                (ChainFight::Climb, ResultKind::Win) => (
                                    format!("You won ({}) -> Advance to Floor {}", m.left_name, m.floor + 1),
                                    GOOD,
                                ),
                                (ChainFight::Climb, ResultKind::Draw | ResultKind::Stalled) => {
                                    if m.lives <= 1 && m.recoveries == 0 {
                                        (
                                            "Draw (counts as loss) -> Out of lives · Run ends".to_owned(),
                                            DANGER,
                                        )
                                    } else if m.lives <= 1 {
                                        (
                                            format!(
                                                "Draw (counts as loss) -> Recovery used · Floor {}",
                                                m.floor + 1
                                            ),
                                            GOLD,
                                        )
                                    } else {
                                        (
                                            format!(
                                                "Draw (counts as loss) -> -1 life, Floor {}",
                                                m.floor + 1
                                            ),
                                            GOLD,
                                        )
                                    }
                                }
                                (ChainFight::Climb, ResultKind::Loss) => {
                                    if m.lives <= 1 && m.recoveries == 0 {
                                        (
                                            format!(
                                                "You lost ({} won) -> Out of lives · Run ends",
                                                m.right_name
                                            ),
                                            DANGER,
                                        )
                                    } else if m.lives <= 1 {
                                        (
                                            format!(
                                                "You lost ({} won) -> Recovery used · Floor {}",
                                                m.right_name,
                                                m.floor + 1
                                            ),
                                            DANGER,
                                        )
                                    } else {
                                        (
                                            format!(
                                                "You lost ({} won) -> -1 life, Floor {}",
                                                m.right_name,
                                                m.floor + 1
                                            ),
                                            DANGER,
                                        )
                                    }
                                }
                            }
                        };
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(outcome_text)
                                .font(font_bold(if compact { 11.0 } else { 12.0 }))
                                .color(outcome_col),
                        );
                    }
                });
        })
        .response
        .rect
        .bottom();

    // 2. Time-synced clickable Causal Chain Log (tucked cleanly above bottom seekbar,
    //    default-collapsed on phone so it never covers stacked units unless opened).
    let show_log_now = log_open.unwrap_or(!compact);
    if show_log_now && trace_len > 0 {
        let panel_w = (screen.width() - 20.0).min(if compact { 366.0 } else { 760.0 });
        let max_scroll_h = if compact { 82.0 } else { 74.0 };
        let y_pos = if compact {
            // On phone, open below the measured top bar (incl. outcome banner) so controls & verdict stay clear.
            topbar_bottom + 6.0
        } else {
            (screen.height() - max_scroll_h - 86.0).max(topbar_bottom + 6.0)
        };
        let mut seek_target: Option<f32> = None;
        let event_times = duel.causal_event_times(tuning);
        let selected_id = Id::new(("chains_log_selected", battle_key));
        let auto_id = Id::new(("chains_log_auto_idx", battle_key));
        let mut selected_idx: Option<usize> = ctx.data(|d| d.get_temp(selected_id));
        let last_auto_idx: Option<usize> = ctx.data(|d| d.get_temp(auto_id));
        let mut jump_to_now = false;

        // First active event at the current playback time (for auto-follow and `Now` jump).
        let current_active_idx = duel.causal_trace.iter().enumerate().position(|(i, ev)| {
            let ev_t = event_times.get(i).copied().unwrap_or(0.0);
            (now - ev_t).abs() <= 0.35
                || current_beat.as_ref().is_some_and(|b| {
                    b.round == ev.round
                        && matches!(
                            b.kind,
                            BeatKind::WaveCast { wave }
                                | BeatKind::WaveFlight { wave }
                                | BeatKind::WaveImpact { wave }
                                if wave == ev.wave
                        )
                })
        });
        let should_auto_scroll =
            !duel.paused && current_active_idx.is_some() && current_active_idx != last_auto_idx;

        egui::Area::new(Id::new("chains_causal_log"))
            .order(Order::Foreground)
            .fixed_pos(pos2((screen.width() - panel_w) * 0.5, y_pos))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(BG_BAR)
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(panel_w - 16.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Causal Chain Log")
                                    .font(font_bold(11.5))
                                    .color(GOLD),
                            );
                            ui.label(
                                RichText::new("(click any link to seek)")
                                    .font(font_type(10.5))
                                    .color(SUB),
                            );
                            if current_active_idx.is_some()
                                && ui
                                    .small_button(RichText::new("Now").font(font_bold(10.0)).color(MINT))
                                    .clicked()
                            {
                                jump_to_now = true;
                                selected_idx = current_active_idx;
                            }
                        });
                        ScrollArea::vertical()
                            .id_salt(("chains_causal_log_scroll", battle_key))
                            .max_height(max_scroll_h)
                            .show(ui, |ui| {
                                for (i, ev) in duel.causal_trace.iter().enumerate() {
                                    let ev_t = event_times.get(i).copied().unwrap_or(0.0);
                                    let is_future = ev_t > now + 0.03;
                                    let is_active = (now - ev_t).abs() <= 0.35
                                        || current_beat.as_ref().is_some_and(|b| {
                                            b.round == ev.round
                                                && matches!(
                                                    b.kind,
                                                    BeatKind::WaveCast { wave }
                                                        | BeatKind::WaveFlight { wave }
                                                        | BeatKind::WaveImpact { wave }
                                                        if wave == ev.wave
                                                )
                                        });
                                    let is_selected = selected_idx == Some(i);
                                    let side_tag = match meta.as_ref() {
                                        Some(m) if !m.is_replay => {
                                            if ev.owner.0 == 0 { "[You]" } else { "[Foe]" }
                                        }
                                        _ => {
                                            if ev.owner.0 == 0 { "[L]" } else { "[R]" }
                                        }
                                    };
                                    let badges = causal_badges(ev);
                                    let suffix = if badges.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" {}", badges.join(" "))
                                    };
                                    let prefix = if is_selected {
                                        "▶"
                                    } else if is_active {
                                        ">"
                                    } else {
                                        " "
                                    };
                                    let base_col = rgb32(ev.ability.srgb());
                                    let col = if is_selected {
                                        GOLD
                                    } else if is_future {
                                        with_alpha(base_col, 0.48)
                                    } else {
                                        base_col
                                    };
                                    let text = format!(
                                        "{prefix} {}. {side_tag} {}{}",
                                        i + 1,
                                        ev.cause_summary,
                                        suffix
                                    );
                                    let resp = ui.selectable_label(
                                        is_selected || is_active,
                                        RichText::new(text)
                                            .font(if is_selected || is_active {
                                                font_bold(11.0)
                                            } else {
                                                font_type(11.0)
                                            })
                                            .color(col),
                                    );
                                    if (should_auto_scroll || jump_to_now)
                                        && current_active_idx == Some(i)
                                    {
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    if resp.clicked() {
                                        selected_idx = Some(i);
                                        seek_target = Some(ev_t);
                                    }
                                }
                            });
                    });
            });

        ctx.data_mut(|d| {
            if let Some(sel) = selected_idx {
                d.insert_temp(selected_id, sel);
            }
            if should_auto_scroll
                && let Some(idx) = current_active_idx
            {
                d.insert_temp(auto_id, idx);
            }
        });

        if let Some(t) = seek_target {
            audio.stop_all();
            duel.seek_time(t, tuning, lineup.0);
        }
    }

    // 3. Bottom beat-marked seekbar (fits inside standard Controls::seek_top clearance!)
    let bar_w = (screen.width() - 24.0).min(if compact { 366.0 } else { 760.0 });
    egui::Area::new(Id::new("chains_battle_seekbar"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, [0.0, -8.0])
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(BG_BAR)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.set_width(bar_w - 20.0);
                    let beat_caption = current_beat
                        .as_ref()
                        .map(|b| b.label.as_str())
                        .unwrap_or("Ready");
                    ui.horizontal(|ui| {
                        let time_str = if total > 0.0 {
                            format!("{now:.2}/{total:.2}s")
                        } else {
                            "0.00s".into()
                        };
                        ui.label(RichText::new(time_str).font(font_bold(11.0)).color(MINT));
                        ui.label(
                            RichText::new(beat_caption)
                                .font(font_type(11.0))
                                .color(INK),
                        );
                    });
                    let frac = if total > 0.0 {
                        (now / total).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (rect, response) = ui.allocate_exact_size(
                        vec2((bar_w - 24.0).max(120.0), 18.0),
                        egui::Sense::click_and_drag(),
                    );
                    let y = rect.center().y;
                    let dot = pos2(rect.left() + rect.width() * frac, y);
                    ui.painter().line_segment(
                        [rect.left_center(), rect.right_center()],
                        (3.0, Color32::from_gray(64)),
                    );
                    if total > 0.0 {
                        for beat in duel.beats(tuning) {
                            let x0 = rect.left() + rect.width() * (beat.start / total).clamp(0.0, 1.0);
                            let x1 = rect.left() + rect.width() * (beat.end / total).clamp(0.0, 1.0);
                            let col = match beat.kind {
                                BeatKind::StrikeWindup
                                | BeatKind::StrikeContact
                                | BeatKind::StrikeRecoil => {
                                    Color32::from_rgba_unmultiplied(255, 209, 127, 150)
                                }
                                BeatKind::WaveCast { .. }
                                | BeatKind::WaveFlight { .. }
                                | BeatKind::WaveImpact { .. } => {
                                    Color32::from_rgba_unmultiplied(96, 186, 255, 165)
                                }
                                BeatKind::StatusTick => {
                                    Color32::from_rgba_unmultiplied(139, 195, 74, 175)
                                }
                                BeatKind::Fatigue { .. } => {
                                    Color32::from_rgba_unmultiplied(229, 57, 53, 195)
                                }
                                BeatKind::DeathDissolve => {
                                    Color32::from_rgba_unmultiplied(255, 108, 88, 185)
                                }
                                BeatKind::StepUp => {
                                    Color32::from_rgba_unmultiplied(112, 226, 207, 145)
                                }
                                BeatKind::Interval => {
                                    Color32::from_rgba_unmultiplied(80, 86, 96, 95)
                                }
                            };
                            ui.painter().line_segment(
                                [pos2(x0, y - 5.5), pos2(x1.max(x0 + 1.5), y - 5.5)],
                                (2.5, col),
                            );
                        }
                    }
                    ui.painter()
                        .line_segment([rect.left_center(), dot], (3.0, MINT));
                    ui.painter().circle_filled(
                        dot,
                        if response.hovered() { 6.5 } else { 4.8 },
                        MINT,
                    );
                    if (response.clicked() || response.dragged())
                        && let Some(p) = response.interact_pointer_pos()
                    {
                        audio.stop_all();
                        let next_frac = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                        duel.seek(next_frac, tuning, lineup.0);
                    }
                });
        });

    action
}
