//! Per-unit, beat-driven, deterministic seekable battle choreography timeline.
//! Compiles pure combat `Round`s + `StrikeSpec` + `BattleConfig` into explicit
//! named beats, per-unit animation tracks (for both fronts and reserves),
//! ability curves, rich text events, and edge-triggered audio cues.
use crate::{
    director::{
        BattleConfig, COLOR_AMNESIA, COLOR_BETRAY, COLOR_BLESSING, COLOR_CHARGE, COLOR_DECAY,
        COLOR_DOOM, COLOR_EXPOSE, COLOR_FATIGUE, COLOR_FULL_COPY, COLOR_GROWTH, COLOR_HEAL,
        COLOR_PETRIFY, COLOR_PLAGUE, COLOR_ROB, COLOR_SHIELD, COLOR_SIPHON, COLOR_SIPHONED_OUT,
        COLOR_STRENGTH, COLOR_SUMMON, COLOR_THORNS, COLOR_VITALITY, COLOR_WEAKNESS, effect_srgb,
    },
    duel::Teams,
    fusion::FusedUnit,
    tier_one::{self, Board, Effect, Round, Slot, Status},
};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub const HOME: f32 = 2.15;
pub const ROUND_INTERVAL: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ease {
    Linear,
    QuadIn,
    CubicIn,
    ExpoIn,
    BackIn,
    QuadOut,
    CubicOut,
    ExpoOut,
    BackOut,
    CubicInOut,
    QuartOut,
}

impl Ease {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::QuadIn => "Quad in",
            Self::CubicIn => "Cubic in",
            Self::ExpoIn => "Expo in",
            Self::BackIn => "Back in",
            Self::QuadOut => "Quad out",
            Self::CubicOut => "Cubic out",
            Self::ExpoOut => "Expo out",
            Self::BackOut => "Back out",
            Self::CubicInOut => "Smooth",
            Self::QuartOut => "Quart out",
        }
    }

    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Linear => t,
            Self::QuartOut => 1.0 - (1.0 - t).powi(4),
            Self::QuadIn => t * t,
            Self::CubicIn => t * t * t,
            Self::ExpoIn => 2.0_f32.powf(10.0 * (t - 1.0)),
            Self::BackIn => {
                const C1: f32 = 1.4;
                const C3: f32 = C1 + 1.0;
                C3 * t * t * t - C1 * t * t
            }
            Self::QuadOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::CubicOut => 1.0 - (1.0 - t).powi(3),
            Self::ExpoOut => 1.0 - 2.0_f32.powf(-10.0 * t),
            Self::BackOut => {
                const C1: f32 = 1.35;
                const C3: f32 = C1 + 1.0;
                1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
            }
            Self::CubicInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                }
            }
        }
    }
}

/// Pure strike timing parameters decoupled from Bevy resources.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeSpec {
    pub weight: f32,
    pub anticipation: f32,
    pub lunge: f32,
    pub hitstop: f32,
    pub recoil: f32,
    pub death: f32,
    pub advance: f32,
    pub lunge_ease: Ease,
    pub recoil_ease: Ease,
    pub advance_ease: Ease,
}

impl Default for StrikeSpec {
    fn default() -> Self {
        Self {
            weight: 1.45,
            anticipation: 0.30,
            lunge: 0.12,
            hitstop: 0.20,
            recoil: 0.10,
            death: 0.50,
            advance: 0.10,
            lunge_ease: Ease::ExpoIn,
            recoil_ease: Ease::ExpoOut,
            advance_ease: Ease::CubicInOut,
        }
    }
}

impl StrikeSpec {
    pub fn contact_time(&self) -> f32 {
        self.anticipation + self.lunge.max(0.01)
    }

    pub fn hitstop_end(&self) -> f32 {
        self.contact_time() + self.hitstop.max(0.0)
    }

    pub fn pullback(&self) -> f32 {
        (0.42 + 0.16 * self.weight.clamp(0.3, 2.2)).min(0.72)
    }

    pub fn is_2024(&self) -> bool {
        self.anticipation <= 0.0001
    }

    pub fn post_duration(&self, fell: [bool; 2]) -> f32 {
        let any_fell = fell[0] || fell[1];
        let any_survived = !fell[0] || !fell[1];
        match (any_survived, any_fell) {
            (true, true) => self.recoil.max(self.death),
            (false, true) => self.death,
            (true, false) => self.recoil,
            (false, false) => 0.1,
        }
        .max(0.05)
    }

    pub fn post_length(&self, fell: [bool; 2], stepped_up: [bool; 2]) -> f32 {
        let dur = self.post_duration(fell);
        if stepped_up.contains(&true) {
            dur.max(self.death * 0.75 + self.advance)
        } else {
            dur
        }
    }
}

/// Death clip loaded from `game/assets/animations/death.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeathTrack {
    from: f32,
    to: f32,
    #[serde(default)]
    start: f32,
    #[serde(default = "default_one")]
    duration: f32,
    #[serde(default = "default_curve")]
    ease: DeathCurve,
}

#[derive(Deserialize)]
enum DeathBinding {
    Recoil,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DeathCurve {
    Fixed(Ease),
    Tuned(DeathBinding),
}

fn default_one() -> f32 {
    1.0
}
fn default_curve() -> DeathCurve {
    DeathCurve::Fixed(Ease::Linear)
}

impl DeathTrack {
    fn sample(&self, time: f32, recoil: Ease) -> f32 {
        let ease = match self.ease {
            DeathCurve::Fixed(e) => e,
            DeathCurve::Tuned(DeathBinding::Recoil) => recoil,
        };
        let u = (time - self.start) / self.duration;
        self.from + (self.to - self.from) * ease.sample(u)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeathClip {
    recoil: DeathTrack,
    scale: DeathTrack,
    dissolve: DeathTrack,
    alpha: DeathTrack,
    stat_alpha: DeathTrack,
    stretch_x: DeathTrack,
    stretch_y: DeathTrack,
    rotation: DeathTrack,
    hide_at: f32,
}

static DEATH_CLIP: std::sync::LazyLock<DeathClip> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../game/assets/animations/death.json"))
        .expect("invalid built-in death.json")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum BeatKind {
    StrikeWindup,
    StrikeContact,
    StrikeRecoil,
    WaveCast { wave: usize },
    WaveFlight { wave: usize },
    WaveImpact { wave: usize },
    StatusTick,
    Fatigue { level: u16 },
    DeathDissolve,
    StepUp,
    Interval,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Beat {
    pub index: usize,
    pub round: usize,
    pub kind: BeatKind,
    pub label: String,
    pub start: f32,
    pub end: f32,
    pub focus: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TimelineCue {
    Windup,
    Impact { survived: bool },
    Absorb,
    RemoteAttack,
    FaceHit,
    Pain,
    Buff,
    StatusAdd,
    StatusRemove,
    Merge,
    Death { double: bool },
    Survive,
    StepUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CurveStyle {
    StrikeDamage,
    Missile,
    Status,
    ChainHandoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ScheduledCurve {
    pub round: usize,
    pub wave: Option<usize>,
    pub style: CurveStyle,
    pub from: Slot,
    pub to: Slot,
    pub color: [u8; 3],
    pub launch_t: f32,
    pub impact_t: f32,
    pub end_t: f32,
    /// Per-lane arch offset (in contact radii) so simultaneous multi-effect beams
    /// between the same pair fan out into distinct parallel arcs instead of overlapping.
    pub arch_offset: f32,
    /// Subtle thickness scale when multiple beams share one pair in the same wave.
    pub width_scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ActiveCurve {
    pub style: CurveStyle,
    pub from: Slot,
    pub to: Slot,
    pub color: [u8; 3],
    pub arch: f32,
    /// `0..=1` along Bezier where the ribbon starts.
    pub tail_u: f32,
    /// `0..=1` along Bezier where the ribbon head reaches.
    pub head_u: f32,
    pub width: f32,
    pub alpha: f32,
    pub aa: f32,
    pub core_width: f32,
    pub core_alpha: f32,
    pub core_aa: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum TextKind {
    UseAbility {
        name: String,
        color: [u8; 3],
    },
    Damage {
        amount: u16,
    },
    Fatigue {
        level: u16,
        amount: u16,
    },
    Heal {
        amount: u16,
    },
    StatusDelta {
        name: &'static str,
        delta: i32,
        total: u16,
        count: u16,
        color: [u8; 3],
    },
    AmnesiaClear {
        stripped: u16,
    },
    EffectNoop {
        name: &'static str,
        color: [u8; 3],
    },
    Summon {
        name: String,
        power: u16,
        health: u16,
        color: [u8; 3],
    },
    /// Crisp Ability Chains causal badge showing WHY a chain link fired (without `"cast "` prefix).
    ChainLink {
        cause: String,
        badge: Option<String>,
        color: [u8; 3],
    },
    /// Distinct Shield absorption indicator (replaces mute grey `0` on fully-shielded hits).
    Absorbed {
        amount: u16,
        direct: u16,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScheduledText {
    pub slot: Slot,
    pub spawn_t: f32,
    pub kind: TextKind,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ActiveText {
    pub slot: Slot,
    pub spawn_t: f32,
    pub age: f32,
    pub kind: TextKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnitSpawn {
    pub(crate) slot: Slot,
    pub(crate) spawn_t: f32,
    pub(crate) spawn_end: f32,
    pub(crate) rank: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnitRevival {
    pub(crate) slot: Slot,
    pub(crate) revive_t: f32,
    pub(crate) revive_end: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnitDeath {
    pub(crate) slot: Slot,
    /// Moment HP first dropped to 0 (if different from dissolve_start, unit holds dying breath).
    pub(crate) fatal_t: f32,
    pub(crate) dissolve_start: f32,
    pub(crate) dissolve_end: f32,
    /// For front-line strike deaths, recoil outward from this start distance (1.0 or HOME).
    pub(crate) front_start: Option<f32>,
    /// Rank the unit occupied while dissolving.
    pub(crate) rank: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RankSlide {
    pub(crate) slot: Slot,
    pub(crate) start_t: f32,
    pub(crate) end_t: f32,
    pub(crate) from_rank: f32,
    pub(crate) to_rank: f32,
    pub(crate) hop: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnitPulse {
    pub(crate) slot: Slot,
    pub(crate) start_t: f32,
    pub(crate) end_t: f32,
    pub(crate) color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnitStatPunch {
    pub(crate) slot: Slot,
    pub(crate) start_t: f32,
    pub(crate) duration: f32,
    pub(crate) is_hp: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoardTransition {
    pub(crate) t: f32,
    pub(crate) round: usize,
    pub(crate) wave: Option<usize>,
    pub(crate) board: Board,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct IdentityTransition {
    pub(crate) t: f32,
    pub(crate) slot: Slot,
    pub(crate) hero: Option<FusedUnit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrikeWindow {
    pub(crate) round: usize,
    pub(crate) front: [usize; 2],
    pub(crate) start_t: f32,
    pub(crate) contact_t: f32,
    pub(crate) hitstop_end: f32,
    pub(crate) recoil_end: f32,
    /// True if this round has zero waves (preserves exact plain-duel feel).
    pub(crate) plain_duel: bool,
    pub(crate) fell_on_strike: [bool; 2],
    pub(crate) survived_on_1_hp: [bool; 2],
    /// Rank-0 recoil distance after hitstop in plain duel.
    pub(crate) post_end: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitSample {
    pub slot: Slot,
    pub visible: bool,
    pub alive: bool,
    pub rank: f32,
    /// When `Some(d)`, unit is a front striker positioned at `d` contact radii from center.
    pub front_distance: Option<f32>,
    pub hop: f32,
    pub scale: f32,
    pub stretch: [f32; 2],
    pub rotation: f32,
    pub lunge_trail: f32,
    pub flash: f32,
    /// `0.0` inactive, `(0..=1]` progress of 2024 expanding white pain halo.
    pub pain_flash: f32,
    /// `0.0` inactive, `(0..=1]` progress of 2024 expanding colored buff ring.
    pub buff_ring: f32,
    /// `0..=1` intensity of colored cast-announcement rim glow.
    pub cast_glow: f32,
    pub accent_color: [u8; 3],
    pub dissolve: f32,
    pub survive_pulse: f32,
    pub alpha: f32,
    pub stat_alpha: f32,
    pub hp_punch: f32,
    pub pwr_punch: f32,
    pub jitter_y: f32,
    pub state: tier_one::State,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrikeImpactSample {
    pub active: bool,
    pub flash_progress: f32,
    pub in_hitstop: bool,
    pub weight: f32,
    pub shake_y: f32,
}

#[derive(Clone, Debug)]
pub struct BattleTimeline {
    pub counts: [usize; 2],
    /// Peak simultaneous visible units per side across the entire battle (may exceed 5 with summons).
    pub max_counts: [usize; 2],
    /// Total stable slot IDs per side (initial units + combat summons).
    pub total_slots: [usize; 2],
    pub total: f32,
    pub strike: StrikeSpec,
    pub cfg: BattleConfig,
    pub beats: Vec<Beat>,
    pub curves: Vec<ScheduledCurve>,
    pub texts: Vec<ScheduledText>,
    pub cues: Vec<(f32, TimelineCue)>,
    /// Timestamps parallel to `ChainBattleLog::causal_trace` for clickable log seeking.
    pub causal_event_times: Vec<f32>,
    pub(crate) strikes: Vec<StrikeWindow>,
    pub(crate) spawns: Vec<UnitSpawn>,
    pub(crate) revivals: Vec<UnitRevival>,
    pub(crate) deaths: Vec<UnitDeath>,
    pub(crate) slides: Vec<RankSlide>,
    pub(crate) pains: Vec<UnitPulse>,
    pub(crate) buffs: Vec<UnitPulse>,
    pub(crate) casts: Vec<UnitPulse>,
    pub(crate) punches: Vec<UnitStatPunch>,
    pub(crate) boards: Vec<BoardTransition>,
    pub(crate) identities: Vec<IdentityTransition>,
    pub(crate) initial_heroes: [Vec<Option<FusedUnit>>; 2],
    pub(crate) initial_board: Board,
    pub(crate) stalled: bool,
    pub(crate) final_board: Board,
}

pub(crate) fn living_ranks(board: &Board) -> [Vec<Option<usize>>; 2] {
    [board.living_ranks(0), board.living_ranks(1)]
}

pub(crate) fn ensure_slot_vecs<T: Clone>(vecs: &mut [Vec<T>; 2], board: &Board, fill: T) {
    for side in 0..2 {
        if vecs[side].len() < board[side].len() {
            vecs[side].resize(board[side].len(), fill.clone());
        }
    }
}

fn has_dying_reaction(wave: &tier_one::Wave, slot: Slot) -> bool {
    wave.fatigue_level.is_none()
        && !wave.turn_end_tick
        && wave.reactions.iter().any(|r| r.owner == slot)
}

fn status_entries(status: Status) -> [(&'static str, u16, [u8; 3]); 14] {
    [
        ("Strength", status.strength, COLOR_STRENGTH),
        ("Weakness", status.weakness, COLOR_WEAKNESS),
        ("Vitality", status.vitality, COLOR_VITALITY),
        ("Decay", status.decay, COLOR_DECAY),
        ("Shield", status.shield, COLOR_SHIELD),
        ("Expose", status.expose, COLOR_EXPOSE),
        ("Blessing", status.blessing, COLOR_BLESSING),
        ("Growth", status.growth, COLOR_GROWTH),
        ("Thorns", status.thorns, COLOR_THORNS),
        ("Petrify", status.petrify, COLOR_PETRIFY),
        ("Siphon HP", status.siphon_hp, COLOR_SIPHON),
        ("Siphoned Out", status.siphoned_out, COLOR_SIPHONED_OUT),
        ("Plague", status.plague, COLOR_PLAGUE),
        ("Doom", status.doom, COLOR_DOOM),
    ]
}

fn positive_status_entries(status: Status) -> [(&'static str, u16, [u8; 3]); 7] {
    [
        ("Strength", status.strength, COLOR_STRENGTH),
        ("Vitality", status.vitality, COLOR_VITALITY),
        ("Shield", status.shield, COLOR_SHIELD),
        ("Blessing", status.blessing, COLOR_BLESSING),
        ("Growth", status.growth, COLOR_GROWTH),
        ("Thorns", status.thorns, COLOR_THORNS),
        ("Siphon HP", status.siphon_hp, COLOR_SIPHON),
    ]
}

pub(crate) fn push_beat(
    beats: &mut Vec<Beat>,
    round: usize,
    kind: BeatKind,
    label: impl Into<String>,
    start: f32,
    end: f32,
    focus_frac: f32,
) {
    if end <= start + 1e-5 {
        return;
    }
    let index = beats.len();
    beats.push(Beat {
        index,
        round,
        kind,
        label: label.into(),
        start,
        end,
        focus: start + (end - start) * focus_frac.clamp(0.0, 1.0),
    });
}

impl BattleTimeline {
    pub fn compile(
        teams: &Teams,
        counts: [usize; 2],
        rounds: &[Round],
        strike: StrikeSpec,
        cfg: BattleConfig,
    ) -> Self {
        let mut beats = Vec::new();
        let mut curves = Vec::new();
        let mut texts = Vec::new();
        let mut cues = Vec::new();
        let mut strikes = Vec::new();
        let mut spawns: Vec<UnitSpawn> = Vec::new();
        let mut deaths: Vec<UnitDeath> = Vec::new();
        let mut slides: Vec<RankSlide> = Vec::new();
        let mut pains = Vec::new();
        let mut buffs = Vec::new();
        let mut casts = Vec::new();
        let mut punches = Vec::new();
        let mut boards = Vec::new();
        let mut identities: Vec<IdentityTransition> = Vec::new();
        let initial_heroes: [Vec<Option<FusedUnit>>; 2] = std::array::from_fn(|s| {
            teams[s]
                .iter()
                .take(counts[s])
                .map(|u| u.hero.clone())
                .collect()
        });
        let mut max_counts = counts;
        let mut total_slots = counts;

        let initial_board = rounds
            .first()
            .map_or_else(Board::default, |r| r.before.clone());
        let final_board = rounds
            .last()
            .map_or_else(|| initial_board.clone(), |r| r.after().clone());
        let stalled = rounds.last().is_some_and(|r| r.stalled);

        // Track each slot's current visual rank across rounds.
        let mut current_ranks = living_ranks(&initial_board);
        // Track slots that have already been scheduled for death dissolve.
        let mut dissolved: [Vec<bool>; 2] = [
            vec![false; initial_board[0].len()],
            vec![false; initial_board[1].len()],
        ];
        // Track slots that dropped to 0 HP (awaiting dissolve).
        let mut fatal_at: [Vec<Option<f32>>; 2] = [
            vec![None; initial_board[0].len()],
            vec![None; initial_board[1].len()],
        ];

        let mut cursor = 0.0_f32;

        for (r_idx, round) in rounds.iter().enumerate() {
            ensure_slot_vecs(&mut dissolved, &round.before, false);
            ensure_slot_vecs(&mut fatal_at, &round.before, None);
            ensure_slot_vecs(&mut current_ranks, &round.before, None);

            let start_t = cursor;
            boards.push(BoardTransition {
                t: start_t,
                round: r_idx,
                wave: None,
                board: round.before.clone(),
            });
            cues.push((start_t, TimelineCue::Windup));

            let contact_t = start_t + strike.contact_time();
            let hitstop_end = start_t + strike.hitstop_end();

            push_beat(
                &mut beats,
                r_idx,
                BeatKind::StrikeWindup,
                format!("R{} · Strike windup", r_idx + 1),
                start_t,
                contact_t,
                0.70,
            );
            if strike.hitstop > 0.001 {
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::StrikeContact,
                    format!("R{} · Strike impact", r_idx + 1),
                    contact_t,
                    hitstop_end,
                    0.35,
                );
            }

            // Contact updates board to `round.struck` simultaneously.
            boards.push(BoardTransition {
                t: contact_t,
                round: r_idx,
                wave: None,
                board: round.struck.clone(),
            });

            let fell_on_strike =
                [0, 1].map(|s| round.struck[s][round.front[s]].stats().health == 0);
            let survived_on_1_hp = [0, 1].map(|s| {
                !fell_on_strike[s] && round.struck[s][round.front[s]].stats().health == 1
            });

            cues.push((
                contact_t,
                TimelineCue::Impact {
                    survived: fell_on_strike.contains(&false),
                },
            ));
            if strike.is_2024() && round.outcome.damage != [0, 0] {
                cues.push((contact_t, TimelineCue::Pain));
            }
            let strike_absorbed = (0..2).any(|s| {
                let id = round.front[s];
                round.before[s][id].status.shield > round.struck[s][id].status.shield
            });
            if strike_absorbed {
                // Slight offset keeps insert_main.ogg's attack transient completely clean.
                cues.push((contact_t + 0.04, TimelineCue::Absorb));
            }

            for side in 0..2 {
                let target = Slot(side, round.front[side]);
                let attacker = Slot(1 - side, round.front[1 - side]);
                let dmg = round.outcome.damage[side];
                texts.push(ScheduledText {
                    slot: target,
                    spawn_t: contact_t,
                    kind: TextKind::Damage { amount: dmg },
                });
                punches.push(UnitStatPunch {
                    slot: target,
                    start_t: contact_t,
                    duration: 0.26,
                    is_hp: true,
                });
                if dmg > 0 {
                    // Only fire 2024 damage slash & white pain disc in 2024 strike mode
                    // so Heavy mode's clash blade + shockwaves never pile into grey soup.
                    if strike.is_2024() {
                        curves.push(ScheduledCurve {
                            round: r_idx,
                            wave: None,
                            style: CurveStyle::StrikeDamage,
                            from: attacker,
                            to: target,
                            color: [255, 255, 255],
                            launch_t: contact_t,
                            impact_t: contact_t,
                            end_t: contact_t + cfg.curves.damage_duration,
                            arch_offset: 0.0,
                            width_scale: 1.0,
                        });
                        pains.push(UnitPulse {
                            slot: target,
                            start_t: contact_t,
                            end_t: contact_t + cfg.units.pain_duration,
                            color: [255, 255, 255],
                        });
                    }
                }
                if fell_on_strike[side] {
                    fatal_at[side][round.front[side]] = Some(contact_t);
                }
            }

            if round.waves.is_empty() {
                // Plain duel / zero-wave round: preserve exact accepted opening strike timings!
                let post_len = strike.post_length(fell_on_strike, round.outcome.stepped_up);
                let post_end = hitstop_end + post_len;

                strikes.push(StrikeWindow {
                    round: r_idx,
                    front: round.front,
                    start_t,
                    contact_t,
                    hitstop_end,
                    recoil_end: hitstop_end + strike.recoil,
                    plain_duel: true,
                    fell_on_strike,
                    survived_on_1_hp,
                    post_end,
                });

                let any_fell = fell_on_strike.contains(&true);
                if any_fell {
                    cues.push((
                        hitstop_end,
                        TimelineCue::Death {
                            double: fell_on_strike == [true, true],
                        },
                    ));
                    for side in 0..2 {
                        if fell_on_strike[side] {
                            let s = Slot(side, round.front[side]);
                            dissolved[side][s.1] = true;
                            deaths.push(UnitDeath {
                                slot: s,
                                fatal_t: contact_t,
                                dissolve_start: hitstop_end,
                                dissolve_end: hitstop_end + strike.death,
                                front_start: Some(1.0),
                                rank: 0.0,
                            });
                        }
                    }
                    let death_beat_end = if round.outcome.stepped_up.contains(&true) {
                        hitstop_end + 0.75 * strike.death
                    } else {
                        (hitstop_end + strike.death).min(post_end)
                    };
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::DeathDissolve,
                        format!("R{} · Death", r_idx + 1),
                        hitstop_end,
                        death_beat_end,
                        0.45,
                    );
                } else {
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::StrikeRecoil,
                        format!("R{} · Recoil", r_idx + 1),
                        hitstop_end,
                        post_end,
                        0.50,
                    );
                }

                if fell_on_strike[0] != fell_on_strike[1] {
                    cues.push((hitstop_end + 0.62 * strike.recoil, TimelineCue::Survive));
                }

                // Reserves slide forward at 0.75 * death in plain duel.
                if round.outcome.stepped_up.contains(&true) {
                    let step_start = hitstop_end + 0.75 * strike.death;
                    let step_end = step_start + strike.advance;
                    cues.push((step_start, TimelineCue::StepUp));
                    let next_ranks = living_ranks(round.after());
                    for side in 0..2 {
                        for (slot, &next_r) in next_ranks[side].iter().enumerate() {
                            if let (Some(from_r), Some(to_r)) = (
                                current_ranks[side].get(slot).copied().flatten(),
                                next_r,
                            ) && from_r != to_r
                            {
                                slides.push(RankSlide {
                                    slot: Slot(side, slot),
                                    start_t: step_start,
                                    end_t: step_end,
                                    from_rank: from_r as f32,
                                    to_rank: to_r as f32,
                                    hop: true,
                                });
                            }
                        }
                    }
                    current_ranks = next_ranks;
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::StepUp,
                        format!("R{} · Step up", r_idx + 1),
                        step_start,
                        step_end,
                        0.50,
                    );
                }

                cursor = post_end;
            } else {
                // Multi-wave reaction round!
                // 1. Cleanly return front pair to HOME slots after hitstop.
                let recoil_dur = cfg.wave.recoil_before_waves;
                let recoil_end = hitstop_end + recoil_dur;

                strikes.push(StrikeWindow {
                    round: r_idx,
                    front: round.front,
                    start_t,
                    contact_t,
                    hitstop_end,
                    recoil_end,
                    plain_duel: false,
                    fell_on_strike,
                    survived_on_1_hp,
                    post_end: recoil_end,
                });

                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::StrikeRecoil,
                    format!("R{} · Return to slots", r_idx + 1),
                    hitstop_end,
                    recoil_end,
                    0.50,
                );
                cursor = recoil_end;

                // 2. If a front unit died on Strike AND has NO Death reaction in Wave 0,
                //    dissolve it RIGHT NOW before Wave 0 fires so AllyDeath/EnemyDeath
                //    visually follows the actual death!
                let immediate_strike_deaths: Vec<Slot> = (0..2)
                    .filter_map(|side| {
                        let s = Slot(side, round.front[side]);
                        (fell_on_strike[side]
                            && !dissolved[side][s.1]
                            && !has_dying_reaction(&round.waves[0], s))
                        .then_some(s)
                    })
                    .collect();

                if !immediate_strike_deaths.is_empty() {
                    let d_start = cursor;
                    let d_end = d_start + strike.death;
                    cues.push((
                        d_start,
                        TimelineCue::Death {
                            double: immediate_strike_deaths.len() >= 2,
                        },
                    ));
                    for s in &immediate_strike_deaths {
                        dissolved[s.0][s.1] = true;
                        deaths.push(UnitDeath {
                            slot: *s,
                            fatal_t: fatal_at[s.0][s.1].unwrap_or(contact_t),
                            dissolve_start: d_start,
                            dissolve_end: d_end,
                            front_start: None,
                            rank: current_ranks[s.0][s.1].unwrap_or(0) as f32,
                        });
                    }
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::DeathDissolve,
                        format!("R{} · Strike death", r_idx + 1),
                        d_start,
                        d_end,
                        0.45,
                    );
                    cursor = d_end + cfg.wave.after_death_gap;
                }

                // 3. Process each simultaneous reaction wave cleanly:
                //    WaveCast -> WaveFlight -> WaveImpact -> DeathDissolve (for newly fallen!)
                for (w_idx, wave) in round.waves.iter().enumerate() {
                    let prev_board = if w_idx == 0 {
                        &round.struck
                    } else {
                        &round.waves[w_idx - 1].after
                    };

                    let (impact_t, wave_end) = if let Some(level) = wave.fatigue_level {
                        // Simultaneous end-of-turn arena fatigue pulse (no fake cast/buff ring).
                        let lead = (cfg.wave.cast_lead * 0.65).max(0.08);
                        let impact_t = cursor + lead;
                        let wave_end = impact_t + cfg.wave.impact_hold;
                        let dmg = level.saturating_mul(level);
                        let focus_frac =
                            ((impact_t + cfg.wave.impact_hold * 0.35) - cursor) / (wave_end - cursor);

                        push_beat(
                            &mut beats,
                            r_idx,
                            BeatKind::Fatigue { level },
                            format!("R{} · Fatigue {} (-{})", r_idx + 1, level, dmg),
                            cursor,
                            wave_end,
                            focus_frac,
                        );

                        ensure_slot_vecs(&mut dissolved, &wave.after, false);
                        ensure_slot_vecs(&mut fatal_at, &wave.after, None);
                        ensure_slot_vecs(&mut current_ranks, &wave.after, None);
                        for side in 0..2 {
                            total_slots[side] = total_slots[side].max(wave.after[side].len());
                            let living_n = wave.after.living(side).count();
                            max_counts[side] = max_counts[side].max(living_n);
                        }
                        boards.push(BoardTransition {
                            t: impact_t,
                            round: r_idx,
                            wave: Some(w_idx),
                            board: wave.after.clone(),
                        });

                        let mut any_absorb = false;
                        let mut any_face_hit = false;
                        for r in &wave.reactions {
                            let prev_shield = prev_board[r.target.0][r.target.1].status.shield;
                            let after_shield = wave.after[r.target.0][r.target.1].status.shield;
                            if prev_shield > after_shield {
                                any_absorb = true;
                            }
                            let actual_dmg = round.wave_damage(w_idx, r.target);
                            texts.push(ScheduledText {
                                slot: r.target,
                                spawn_t: impact_t,
                                kind: TextKind::Fatigue {
                                    level,
                                    amount: actual_dmg,
                                },
                            });
                            punches.push(UnitStatPunch {
                                slot: r.target,
                                start_t: impact_t,
                                duration: 0.28,
                                is_hp: true,
                            });
                            if actual_dmg > 0 {
                                any_face_hit = true;
                                pains.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.pain_duration,
                                    color: COLOR_FATIGUE,
                                });
                            }
                        }
                        if any_absorb {
                            cues.push((impact_t, TimelineCue::Absorb));
                        }
                        if any_face_hit {
                            cues.push((impact_t, TimelineCue::FaceHit));
                            cues.push((impact_t, TimelineCue::Pain));
                        }

                        (impact_t, wave_end)
                    } else if wave.turn_end_tick {
                        // Simultaneous end-of-turn Plague / Doom status tick pulse.
                        let lead = (cfg.wave.cast_lead * 0.65).max(0.08);
                        let impact_t = cursor + lead;
                        let wave_end = impact_t + cfg.wave.impact_hold;
                        let focus_frac =
                            ((impact_t + cfg.wave.impact_hold * 0.35) - cursor) / (wave_end - cursor);

                        push_beat(
                            &mut beats,
                            r_idx,
                            BeatKind::StatusTick,
                            format!("R{} · Status tick", r_idx + 1),
                            cursor,
                            wave_end,
                            focus_frac,
                        );

                        ensure_slot_vecs(&mut dissolved, &wave.after, false);
                        ensure_slot_vecs(&mut fatal_at, &wave.after, None);
                        ensure_slot_vecs(&mut current_ranks, &wave.after, None);
                        for side in 0..2 {
                            total_slots[side] = total_slots[side].max(wave.after[side].len());
                            let living_n = wave.after.living(side).count();
                            max_counts[side] = max_counts[side].max(living_n);
                        }
                        boards.push(BoardTransition {
                            t: impact_t,
                            round: r_idx,
                            wave: Some(w_idx),
                            board: wave.after.clone(),
                        });

                        let mut any_absorb = false;
                        let mut any_face_hit = false;
                        let mut any_status_remove = false;
                        let mut any_summon = !wave.summoned.is_empty();
                        for r in &wave.reactions {
                            match r.effect {
                                Effect::PlagueTick(_) => {
                                    let prev_shield = prev_board[r.target.0][r.target.1].status.shield;
                                    let after_shield = wave.after[r.target.0][r.target.1].status.shield;
                                    if prev_shield > after_shield {
                                        any_absorb = true;
                                    }
                                    let actual_dmg = round.wave_damage(w_idx, r.target);
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::Damage { amount: actual_dmg },
                                    });
                                    punches.push(UnitStatPunch {
                                        slot: r.target,
                                        start_t: impact_t,
                                        duration: 0.28,
                                        is_hp: true,
                                    });
                                    if actual_dmg > 0 {
                                        any_face_hit = true;
                                        pains.push(UnitPulse {
                                            slot: r.target,
                                            start_t: impact_t,
                                            end_t: impact_t + cfg.units.pain_duration,
                                            color: COLOR_PLAGUE,
                                        });
                                    }
                                }
                                Effect::DoomTick => {
                                    any_status_remove = true;
                                    let rem = wave.after[r.target.0][r.target.1].status.doom;
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::StatusDelta {
                                            name: "Doom",
                                            delta: -1,
                                            total: rem,
                                            count: 1,
                                            color: COLOR_DOOM,
                                        },
                                    });
                                }
                                Effect::DoomExpire => {
                                    any_face_hit = true;
                                    any_summon = true;
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::UseAbility {
                                            name: "Doom".into(),
                                            color: COLOR_DOOM,
                                        },
                                    });
                                    pains.push(UnitPulse {
                                        slot: r.target,
                                        start_t: impact_t,
                                        end_t: impact_t + cfg.units.pain_duration,
                                        color: COLOR_DOOM,
                                    });
                                }
                                _ => {}
                            }
                        }

                        if !wave.summoned.is_empty() {
                            let next_ranks = living_ranks(&wave.after);
                            let shift_end = impact_t + 0.24_f32.min(cfg.wave.impact_hold);
                            for sum in &wave.summoned {
                                let rank = next_ranks[sum.slot.0]
                                    .get(sum.slot.1)
                                    .copied()
                                    .flatten()
                                    .unwrap_or(0) as f32;
                                spawns.push(UnitSpawn {
                                    slot: sum.slot,
                                    spawn_t: impact_t,
                                    spawn_end: shift_end,
                                    rank,
                                });
                                identities.push(IdentityTransition {
                                    t: impact_t,
                                    slot: sum.slot,
                                    hero: sum.unit.hero.clone(),
                                });
                                let st = sum.unit.stats;
                                let name = sum
                                    .unit
                                    .hero
                                    .as_ref()
                                    .map_or_else(|| "Summon".to_string(), |h| h.name());
                                let sum_color = match name.as_str() {
                                    "Guardian Angel" => COLOR_SHIELD,
                                    "Treant" => COLOR_THORNS,
                                    "Skeleton" => COLOR_PLAGUE,
                                    "Doomguard" => COLOR_DOOM,
                                    _ => COLOR_SUMMON,
                                };
                                texts.push(ScheduledText {
                                    slot: sum.slot,
                                    spawn_t: impact_t,
                                    kind: TextKind::Summon {
                                        name,
                                        power: st.power,
                                        health: st.health,
                                        color: sum_color,
                                    },
                                });
                                buffs.push(UnitPulse {
                                    slot: sum.slot,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.buff_duration,
                                    color: sum_color,
                                });
                            }
                            for side in 0..2 {
                                for (slot_id, &next_r) in next_ranks[side].iter().enumerate() {
                                    let was_summoned = wave
                                        .summoned
                                        .iter()
                                        .any(|s| s.slot == Slot(side, slot_id));
                                    if was_summoned {
                                        current_ranks[side][slot_id] = next_r;
                                        continue;
                                    }
                                    if let (Some(from_r), Some(to_r)) = (
                                        current_ranks[side].get(slot_id).copied().flatten(),
                                        next_r,
                                    ) && from_r != to_r
                                    {
                                        slides.push(RankSlide {
                                            slot: Slot(side, slot_id),
                                            start_t: impact_t,
                                            end_t: shift_end,
                                            from_rank: from_r as f32,
                                            to_rank: to_r as f32,
                                            hop: false,
                                        });
                                        current_ranks[side][slot_id] = Some(to_r);
                                    }
                                }
                            }
                        }

                        if any_absorb {
                            cues.push((impact_t, TimelineCue::Absorb));
                        }
                        if any_face_hit {
                            cues.push((impact_t, TimelineCue::FaceHit));
                            cues.push((impact_t, TimelineCue::Pain));
                        }
                        if any_status_remove {
                            cues.push((impact_t, TimelineCue::StatusRemove));
                        }
                        if any_summon {
                            cues.push((impact_t, TimelineCue::Merge));
                        }

                        (impact_t, wave_end)
                    } else {
                    let has_projectile = wave.reactions.iter().any(|r| r.owner != r.target);
                    let cast_start = cursor;
                    let flight_start = cast_start + cfg.wave.cast_lead;
                    let travel_dur = if has_projectile {
                        cfg.wave.travel
                    } else {
                        (cfg.wave.travel * 0.55).max(0.12)
                    };
                    let impact_t = flight_start + travel_dur;
                    let wave_end = impact_t + cfg.wave.impact_hold;

                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveCast { wave: w_idx },
                        format!("R{} · Wave {} cast", r_idx + 1, w_idx + 1),
                        cast_start,
                        flight_start,
                        0.60,
                    );
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveFlight { wave: w_idx },
                        format!("R{} · Wave {} flight", r_idx + 1, w_idx + 1),
                        flight_start,
                        impact_t,
                        0.55,
                    );
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveImpact { wave: w_idx },
                        format!("R{} · Wave {} impact", r_idx + 1, w_idx + 1),
                        impact_t,
                        wave_end,
                        0.30,
                    );

                    // Board transitions AT impact_t — never during cast or flight!
                    ensure_slot_vecs(&mut dissolved, &wave.after, false);
                    ensure_slot_vecs(&mut fatal_at, &wave.after, None);
                    ensure_slot_vecs(&mut current_ranks, &wave.after, None);
                    for side in 0..2 {
                        total_slots[side] = total_slots[side].max(wave.after[side].len());
                        let living_n = wave.after.living(side).count();
                        max_counts[side] = max_counts[side].max(living_n);
                    }
                    boards.push(BoardTransition {
                        t: impact_t,
                        round: r_idx,
                        wave: Some(w_idx),
                        board: wave.after.clone(),
                    });

                    // Schedule cast cues, curves, self-buffs, and impact reactions.
                    let mut any_remote_attack = false;
                    let mut any_face_hit = false;
                    let mut any_absorb = false;
                    let mut any_pain = false;
                    let mut any_buff = false;
                    let mut any_debuff = false;
                    let mut any_status_remove = false;
                    let mut any_summon = false;
                    let mut missile_targets_emitted = Vec::new();
                    let mut heal_targets_emitted = Vec::new();
                    let mut amnesia_targets_emitted = Vec::new();
                    let mut charge_targets_emitted = Vec::new();
                    let mut rob_pairs_emitted = Vec::new();

                    // Group cast announcements per owner so multi-effect fused units
                    // emit one crisp label (`use Strength + Vitality` or `use Weakness ×2`).
                    type CastEntry = (&'static str, u16, [u8; 3]);
                    type StatusDeltaRow = (Slot, &'static str, i32, u16, u16, [u8; 3]);
                    let mut owner_casts: Vec<(Slot, Vec<CastEntry>)> = Vec::new();
                    // Collect status deltas per `(target, effect_name)` so duplicate triggers
                    // combine into one clean line with explicit hit count (`Weakness +4 ×2 (6)`).
                    let mut status_deltas: Vec<StatusDeltaRow> = Vec::new();
                    // Track per-slot buff ring stagger so simultaneous multi-buffs stay distinct.
                    let mut buff_ring_count: Vec<(Slot, usize)> = Vec::new();
                    let mut next_buff_delay = |slot: Slot| -> f32 {
                        if let Some((_, count)) =
                            buff_ring_count.iter_mut().find(|(s, _)| *s == slot)
                        {
                            let idx = *count;
                            *count += 1;
                            (idx as f32 * 0.16).min(0.32)
                        } else {
                            buff_ring_count.push((slot, 1));
                            0.0
                        }
                    };
                    let mut wave_curves: Vec<ScheduledCurve> = Vec::new();

                    for r in &wave.reactions {
                        let color = effect_srgb(r.effect);
                        let (eff_name, n) = r.effect.parts();

                        if let Some((_, list)) =
                            owner_casts.iter_mut().find(|(owner, _)| *owner == r.owner)
                        {
                            if let Some((_, count, _)) =
                                list.iter_mut().find(|(name, _, _)| *name == eff_name)
                            {
                                *count += 1;
                            } else {
                                list.push((eff_name, 1, color));
                            }
                        } else {
                            owner_casts.push((r.owner, vec![(eff_name, 1, color)]));
                        }

                        let is_damage_hit = matches!(
                            r.effect,
                            Effect::MagicMissile(_)
                                | Effect::ThornsRetaliation(_)
                                | Effect::LevelDamage(_)
                                | Effect::PowerDamage
                        );
                        let is_amnesia = matches!(r.effect, Effect::Amnesia(_));
                        let is_charge = matches!(r.effect, Effect::Charge(_));
                        let is_mend = matches!(r.effect, Effect::Mend(_));
                        let is_siphon = matches!(r.effect, Effect::Siphon(_));
                        let is_rob = matches!(r.effect, Effect::Rob(_));
                        let is_remove_plague = matches!(r.effect, Effect::RemovePlague(_));
                        let is_full_copy = r.effect == Effect::FullCopy;
                        let is_ritual = r.effect == Effect::Ritual;
                        let is_betray = r.effect == Effect::Betray;
                        let is_summon = r.effect.is_summon();

                        if is_damage_hit {
                            any_remote_attack = true;
                        }

                        if r.owner != r.target {
                            let tail_wipe = if is_damage_hit {
                                cfg.curves.missile_tail_wipe
                            } else {
                                cfg.curves.status_tail_wipe
                            };
                            wave_curves.push(ScheduledCurve {
                                round: r_idx,
                                wave: Some(w_idx),
                                style: if is_damage_hit {
                                    CurveStyle::Missile
                                } else {
                                    CurveStyle::Status
                                },
                                from: r.owner,
                                to: r.target,
                                color,
                                launch_t: flight_start,
                                impact_t,
                                end_t: impact_t + tail_wipe,
                                arch_offset: 0.0,
                                width_scale: 1.0,
                            });
                        } else {
                            // Self-buff / self-cast plays expanding 2024 pleasure-style ring!
                            let delay = next_buff_delay(r.target);
                            buffs.push(UnitPulse {
                                slot: r.target,
                                start_t: flight_start + delay,
                                end_t: flight_start + delay + cfg.units.buff_duration,
                                color: if is_mend { COLOR_HEAL } else { color },
                            });
                        }

                        // Impact feedback at `impact_t`
                        if is_damage_hit {
                            if !missile_targets_emitted.contains(&r.target) {
                                missile_targets_emitted.push(r.target);
                                let prev_shield = prev_board[r.target.0][r.target.1].status.shield;
                                let after_shield = wave.after[r.target.0][r.target.1].status.shield;
                                if prev_shield > after_shield {
                                    any_absorb = true;
                                }
                                let actual_dmg = round.wave_damage(w_idx, r.target);
                                texts.push(ScheduledText {
                                    slot: r.target,
                                    spawn_t: impact_t,
                                    kind: TextKind::Damage { amount: actual_dmg },
                                });
                                punches.push(UnitStatPunch {
                                    slot: r.target,
                                    start_t: impact_t,
                                    duration: 0.28,
                                    is_hp: true,
                                });
                                if actual_dmg > 0 {
                                    any_face_hit = true;
                                    pains.push(UnitPulse {
                                        slot: r.target,
                                        start_t: impact_t,
                                        end_t: impact_t + cfg.units.pain_duration,
                                        color: [255, 255, 255],
                                    });
                                }
                            }
                        } else if is_mend {
                            any_buff = true;
                            if !heal_targets_emitted.contains(&r.target) {
                                heal_targets_emitted.push(r.target);
                                let amount = round.wave_heal(w_idx, r.target);
                                if amount > 0 {
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::Heal { amount },
                                    });
                                    punches.push(UnitStatPunch {
                                        slot: r.target,
                                        start_t: impact_t,
                                        duration: 0.28,
                                        is_hp: true,
                                    });
                                }
                                if r.owner != r.target {
                                    let delay = next_buff_delay(r.target);
                                    buffs.push(UnitPulse {
                                        slot: r.target,
                                        start_t: impact_t + delay,
                                        end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                        color: COLOR_HEAL,
                                    });
                                }
                            }
                        } else if is_amnesia {
                            any_status_remove = true;
                            if !amnesia_targets_emitted.contains(&r.target) {
                                amnesia_targets_emitted.push(r.target);
                                let strip_amount: u16 = wave
                                    .reactions
                                    .iter()
                                    .filter(|other| other.target == r.target)
                                    .filter_map(|other| match other.effect {
                                        Effect::Amnesia(k) => Some(k),
                                        _ => None,
                                    })
                                    .sum();
                                let old_s = prev_board[r.target.0][r.target.1].status;
                                let new_s = wave.after[r.target.0][r.target.1].status;
                                let mut total_stripped = 0u16;
                                for ((sname, old_v, scol), (_, new_v, _)) in
                                    status_entries(old_s).into_iter().zip(status_entries(new_s))
                                {
                                    let diff = old_v.min(strip_amount);
                                    if diff > 0 {
                                        total_stripped += diff;
                                        texts.push(ScheduledText {
                                            slot: r.target,
                                            spawn_t: impact_t,
                                            kind: TextKind::StatusDelta {
                                                name: sname,
                                                delta: -(diff as i32),
                                                total: new_v,
                                                count: 1,
                                                color: scol,
                                            },
                                        });
                                    }
                                }
                                if total_stripped == 0 {
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::AmnesiaClear { stripped: 0 },
                                    });
                                }
                                let delay = next_buff_delay(r.target);
                                buffs.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t + delay,
                                    end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                    color: COLOR_AMNESIA,
                                });
                            }
                        } else if is_charge {
                            any_buff = true;
                            if !charge_targets_emitted.contains(&r.target) {
                                charge_targets_emitted.push(r.target);
                                let boost_amount: u16 = wave
                                    .reactions
                                    .iter()
                                    .filter(|other| other.target == r.target)
                                    .filter_map(|other| match other.effect {
                                        Effect::Charge(k) => Some(k),
                                        _ => None,
                                    })
                                    .sum();
                                let old_s = prev_board[r.target.0][r.target.1].status;
                                let new_s = wave.after[r.target.0][r.target.1].status;
                                let mut total_boosted = 0u16;
                                for ((sname, old_v, scol), (_, new_v, _)) in
                                    status_entries(old_s).into_iter().zip(status_entries(new_s))
                                {
                                    if old_v > 0 && boost_amount > 0 {
                                        total_boosted += boost_amount;
                                        texts.push(ScheduledText {
                                            slot: r.target,
                                            spawn_t: impact_t,
                                            kind: TextKind::StatusDelta {
                                                name: sname,
                                                delta: boost_amount as i32,
                                                total: new_v,
                                                count: 1,
                                                color: scol,
                                            },
                                        });
                                    }
                                }
                                if total_boosted == 0 {
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::EffectNoop {
                                            name: "Charge",
                                            color: COLOR_CHARGE,
                                        },
                                    });
                                }
                                if r.owner != r.target {
                                    let delay = next_buff_delay(r.target);
                                    buffs.push(UnitPulse {
                                        slot: r.target,
                                        start_t: impact_t + delay,
                                        end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                        color: COLOR_CHARGE,
                                    });
                                }
                            }
                        } else if is_siphon {
                            let drained = prev_board[r.target.0][r.target.1]
                                .stats()
                                .health
                                .min(n);
                            if drained > 0 {
                                any_debuff = true;
                                any_pain = true;
                                let target_total =
                                    wave.after[r.target.0][r.target.1].status.siphoned_out;
                                if let Some(entry) = status_deltas.iter_mut().find(|(s, name, _, _, _, _)| {
                                    *s == r.target && *name == "Siphoned Out"
                                }) {
                                    entry.2 += drained as i32;
                                    entry.3 = target_total;
                                    entry.4 += 1;
                                } else {
                                    status_deltas.push((
                                        r.target,
                                        "Siphoned Out",
                                        drained as i32,
                                        target_total,
                                        1,
                                        COLOR_SIPHONED_OUT,
                                    ));
                                }
                                pains.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.pain_duration,
                                    color: [255, 255, 255],
                                });
                                punches.push(UnitStatPunch {
                                    slot: r.target,
                                    start_t: impact_t,
                                    duration: 0.28,
                                    is_hp: true,
                                });
                                if prev_board.is_alive(r.owner) {
                                    any_buff = true;
                                    let owner_total =
                                        wave.after[r.owner.0][r.owner.1].status.siphon_hp;
                                    if let Some(entry) = status_deltas.iter_mut().find(|(s, name, _, _, _, _)| {
                                        *s == r.owner && *name == "Siphon HP"
                                    }) {
                                        entry.2 += drained as i32;
                                        entry.3 = owner_total;
                                        entry.4 += 1;
                                    } else {
                                        status_deltas.push((
                                            r.owner,
                                            "Siphon HP",
                                            drained as i32,
                                            owner_total,
                                            1,
                                            COLOR_SIPHON,
                                        ));
                                    }
                                    let delay = next_buff_delay(r.owner);
                                    buffs.push(UnitPulse {
                                        slot: r.owner,
                                        start_t: impact_t + delay,
                                        end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                        color: COLOR_SIPHON,
                                    });
                                    punches.push(UnitStatPunch {
                                        slot: r.owner,
                                        start_t: impact_t,
                                        duration: 0.28,
                                        is_hp: true,
                                    });
                                }
                            }
                        } else if is_rob {
                            if !rob_pairs_emitted.contains(&(r.owner, r.target)) {
                                rob_pairs_emitted.push((r.owner, r.target));
                                let rob_amount: u16 = wave
                                    .reactions
                                    .iter()
                                    .filter(|other| {
                                        other.owner == r.owner && other.target == r.target
                                    })
                                    .filter_map(|other| match other.effect {
                                        Effect::Rob(k) => Some(k),
                                        _ => None,
                                    })
                                    .sum();
                                let old_t = prev_board[r.target.0][r.target.1].status;
                                let new_t = wave.after[r.target.0][r.target.1].status;
                                let new_o = wave.after[r.owner.0][r.owner.1].status;
                                let mut any_stolen = false;
                                if r.owner != r.target && rob_amount > 0 {
                                    for (((sname, old_v, scol), (_, nt_v, _)), (_, no_v, _)) in
                                        positive_status_entries(old_t)
                                            .into_iter()
                                            .zip(positive_status_entries(new_t))
                                            .zip(positive_status_entries(new_o))
                                    {
                                        let stolen = old_v.min(rob_amount);
                                        if stolen > 0 {
                                            any_stolen = true;
                                            texts.push(ScheduledText {
                                                slot: r.target,
                                                spawn_t: impact_t,
                                                kind: TextKind::StatusDelta {
                                                    name: sname,
                                                    delta: -(stolen as i32),
                                                    total: nt_v,
                                                    count: 1,
                                                    color: scol,
                                                },
                                            });
                                            if prev_board.is_alive(r.owner) {
                                                texts.push(ScheduledText {
                                                    slot: r.owner,
                                                    spawn_t: impact_t,
                                                    kind: TextKind::StatusDelta {
                                                        name: sname,
                                                        delta: stolen as i32,
                                                        total: no_v,
                                                        count: 1,
                                                        color: scol,
                                                    },
                                                });
                                            }
                                        }
                                    }
                                }
                                if any_stolen {
                                    any_status_remove = true;
                                    if prev_board.is_alive(r.owner) {
                                        any_buff = true;
                                        let delay = next_buff_delay(r.owner);
                                        buffs.push(UnitPulse {
                                            slot: r.owner,
                                            start_t: impact_t + delay,
                                            end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                            color: COLOR_ROB,
                                        });
                                    }
                                } else {
                                    any_status_remove = true;
                                    texts.push(ScheduledText {
                                        slot: r.target,
                                        spawn_t: impact_t,
                                        kind: TextKind::EffectNoop {
                                            name: "Rob",
                                            color: COLOR_ROB,
                                        },
                                    });
                                }
                            }
                        } else if is_remove_plague {
                            let old_p = prev_board[r.target.0][r.target.1].status.plague;
                            let new_p = wave.after[r.target.0][r.target.1].status.plague;
                            let removed = old_p.min(n);
                            if removed > 0 {
                                any_status_remove = true;
                                texts.push(ScheduledText {
                                    slot: r.target,
                                    spawn_t: impact_t,
                                    kind: TextKind::StatusDelta {
                                        name: "Plague",
                                        delta: -(removed as i32),
                                        total: new_p,
                                        count: 1,
                                        color: COLOR_PLAGUE,
                                    },
                                });
                            } else {
                                any_status_remove = true;
                                texts.push(ScheduledText {
                                    slot: r.target,
                                    spawn_t: impact_t,
                                    kind: TextKind::EffectNoop {
                                        name: "Cleanse Plague",
                                        color: COLOR_PLAGUE,
                                    },
                                });
                            }
                            let delay = next_buff_delay(r.target);
                            buffs.push(UnitPulse {
                                slot: r.target,
                                start_t: impact_t + delay,
                                end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                color: COLOR_PLAGUE,
                            });
                        } else if is_full_copy {
                            any_buff = true;
                            let delay = next_buff_delay(r.owner);
                            buffs.push(UnitPulse {
                                slot: r.owner,
                                start_t: impact_t + delay,
                                end_t: impact_t + delay + cfg.units.buff_duration,
                                color: COLOR_FULL_COPY,
                            });
                            punches.push(UnitStatPunch {
                                slot: r.owner,
                                start_t: impact_t,
                                duration: 0.28,
                                is_hp: true,
                            });
                            punches.push(UnitStatPunch {
                                slot: r.owner,
                                start_t: impact_t,
                                duration: 0.28,
                                is_hp: false,
                            });
                        } else if is_ritual {
                            any_pain = true;
                            any_summon = true;
                            for victim in [r.owner, r.target] {
                                pains.push(UnitPulse {
                                    slot: victim,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.pain_duration,
                                    color: COLOR_DOOM,
                                });
                            }
                        } else if is_betray {
                            any_debuff = true;
                            texts.push(ScheduledText {
                                slot: r.target,
                                spawn_t: impact_t,
                                kind: TextKind::UseAbility {
                                    name: "Betray".into(),
                                    color: COLOR_BETRAY,
                                },
                            });
                            // Emit damage feedback on each living adjacent ally hit by Betray.
                            let side = r.target.0;
                            let order = &prev_board.order[side];
                            if let Some(pos) = order.iter().position(|&id| id == r.target.1) {
                                let prev_nb = order[..pos]
                                    .iter()
                                    .rev()
                                    .copied()
                                    .map(|id| Slot(side, id))
                                    .find(|&s| prev_board.is_alive(s));
                                let next_nb = order[pos + 1..]
                                    .iter()
                                    .copied()
                                    .map(|id| Slot(side, id))
                                    .find(|&s| prev_board.is_alive(s));
                                for nb in prev_nb.into_iter().chain(next_nb) {
                                    if !missile_targets_emitted.contains(&nb) {
                                        missile_targets_emitted.push(nb);
                                        let actual_dmg = round.wave_damage(w_idx, nb);
                                        if prev_board[nb.0][nb.1].status.shield
                                            > wave.after[nb.0][nb.1].status.shield
                                        {
                                            any_absorb = true;
                                        }
                                        texts.push(ScheduledText {
                                            slot: nb,
                                            spawn_t: impact_t,
                                            kind: TextKind::Damage { amount: actual_dmg },
                                        });
                                        punches.push(UnitStatPunch {
                                            slot: nb,
                                            start_t: impact_t,
                                            duration: 0.28,
                                            is_hp: true,
                                        });
                                        if actual_dmg > 0 {
                                            any_face_hit = true;
                                            pains.push(UnitPulse {
                                                slot: nb,
                                                start_t: impact_t,
                                                end_t: impact_t + cfg.units.pain_duration,
                                                color: [255, 255, 255],
                                            });
                                        }
                                    }
                                }
                            }
                        } else if is_summon {
                            any_summon = true;
                            if r.owner != r.target && r.effect != Effect::SummonSkeleton {
                                let delay = next_buff_delay(r.target);
                                buffs.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t + delay,
                                    end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                    color,
                                });
                            }
                        } else {
                            let is_positive = matches!(
                                r.effect,
                                Effect::Strength(_)
                                    | Effect::Vitality(_)
                                    | Effect::Shield(_)
                                    | Effect::Blessing(_)
                                    | Effect::BlessingPerLivingEnemy(_)
                                    | Effect::Growth(_)
                                    | Effect::Thorns(_)
                            );
                            if is_positive {
                                any_buff = true;
                            } else {
                                any_debuff = true;
                            }
                            let new_st = wave.after[r.target.0][r.target.1].status;
                            let delta_amt = match r.effect {
                                Effect::BlessingPerLivingEnemy(k) => {
                                    k.saturating_mul(prev_board.living(1 - r.owner.0).count() as u16)
                                }
                                _ => n,
                            };
                            let total = match r.effect {
                                Effect::Strength(_) => new_st.strength,
                                Effect::Weakness(_) => new_st.weakness,
                                Effect::Vitality(_) => new_st.vitality,
                                Effect::Decay(_) => new_st.decay,
                                Effect::Shield(_) => new_st.shield,
                                Effect::Expose(_) => new_st.expose,
                                Effect::Blessing(_) | Effect::BlessingPerLivingEnemy(_) => {
                                    new_st.blessing
                                }
                                Effect::Growth(_) => new_st.growth,
                                Effect::Thorns(_) => new_st.thorns,
                                Effect::Petrify(_) => new_st.petrify,
                                Effect::Plague(_) => new_st.plague,
                                Effect::Doom(_) => new_st.doom,
                                _ => 0,
                            };
                            if let Some(entry) = status_deltas
                                .iter_mut()
                                .find(|(s, name, _, _, _, _)| *s == r.target && *name == eff_name)
                            {
                                entry.2 += delta_amt as i32;
                                entry.3 = total;
                                entry.4 += 1;
                            } else {
                                status_deltas.push((
                                    r.target,
                                    eff_name,
                                    delta_amt as i32,
                                    total,
                                    1,
                                    color,
                                ));
                            }
                            if r.owner != r.target {
                                let delay = next_buff_delay(r.target);
                                buffs.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t + delay,
                                    end_t: impact_t + delay + cfg.units.buff_duration * 0.85,
                                    color,
                                });
                            }
                            if matches!(
                                r.effect,
                                Effect::Vitality(_)
                                    | Effect::Decay(_)
                                    | Effect::Blessing(_)
                                    | Effect::BlessingPerLivingEnemy(_)
                                    | Effect::Growth(_)
                            ) {
                                punches.push(UnitStatPunch {
                                    slot: r.target,
                                    start_t: impact_t,
                                    duration: 0.28,
                                    is_hp: true,
                                });
                            }
                            if matches!(
                                r.effect,
                                Effect::Strength(_)
                                    | Effect::Weakness(_)
                                    | Effect::Blessing(_)
                                    | Effect::BlessingPerLivingEnemy(_)
                                    | Effect::Growth(_)
                            ) {
                                punches.push(UnitStatPunch {
                                    slot: r.target,
                                    start_t: impact_t,
                                    duration: 0.28,
                                    is_hp: false,
                                });
                            }
                            if matches!(r.effect, Effect::Decay(_)) {
                                any_pain = true;
                                pains.push(UnitPulse {
                                    slot: r.target,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.pain_duration,
                                    color: [255, 255, 255],
                                });
                            }
                        }
                    }

                    // Emit consolidated cast announcements + cast rim glow per caster.
                    for (owner, list) in owner_casts {
                        let label = list
                            .iter()
                            .map(|(name, count, _)| {
                                if *count > 1 {
                                    format!("{name} ×{count}")
                                } else {
                                    (*name).to_string()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" + ");
                        let color = list[0].2;
                        texts.push(ScheduledText {
                            slot: owner,
                            spawn_t: cast_start,
                            kind: TextKind::UseAbility { name: label, color },
                        });
                        casts.push(UnitPulse {
                            slot: owner,
                            start_t: cast_start,
                            end_t: impact_t,
                            color,
                        });
                    }

                    // Emit consolidated status deltas per target/status.
                    for (slot, name, delta, total, count, color) in status_deltas {
                        texts.push(ScheduledText {
                            slot,
                            spawn_t: impact_t,
                            kind: TextKind::StatusDelta {
                                name,
                                delta,
                                total,
                                count,
                                color,
                            },
                        });
                    }

                    // Fan out simultaneous wave curves sharing the same unordered endpoint pair
                    // so multi-effect and opposing beams arch cleanly without colliding.
                    let mut pair_groups: Vec<((Slot, Slot), Vec<usize>)> = Vec::new();
                    for (idx, sc) in wave_curves.iter().enumerate() {
                        let key = if sc.from <= sc.to {
                            (sc.from, sc.to)
                        } else {
                            (sc.to, sc.from)
                        };
                        if let Some((_, indices)) =
                            pair_groups.iter_mut().find(|(k, _)| *k == key)
                        {
                            indices.push(idx);
                        } else {
                            pair_groups.push((key, vec![idx]));
                        }
                    }
                    for (_, indices) in pair_groups {
                        let k = indices.len();
                        if k > 1 {
                            let width_scale = (1.0 - 0.08 * (k.min(4) - 1) as f32).max(0.72);
                            for (lane, idx) in indices.into_iter().enumerate() {
                                let spread = lane as f32 - 0.5 * (k - 1) as f32;
                                wave_curves[idx].arch_offset = spread * 0.68;
                                wave_curves[idx].width_scale = width_scale;
                            }
                        }
                    }
                    curves.extend(wave_curves);

                    // Record FullCopy battle-local identity transitions at impact_t so seeking
                    // forward or backward always shows the truthful hero visual and ability.
                    for tr in &wave.transformed {
                        identities.push(IdentityTransition {
                            t: impact_t,
                            slot: tr.slot,
                            hero: tr.unit.hero.clone(),
                        });
                    }

                    // Schedule combat summon pop-ins and smooth rank shifts for displaced allies!
                    if !wave.summoned.is_empty() {
                        let next_ranks = living_ranks(&wave.after);
                        let shift_end = impact_t + 0.24_f32.min(cfg.wave.impact_hold);
                        for sum in &wave.summoned {
                            let rank = next_ranks[sum.slot.0]
                                .get(sum.slot.1)
                                .copied()
                                .flatten()
                                .unwrap_or(0) as f32;
                            spawns.push(UnitSpawn {
                                slot: sum.slot,
                                spawn_t: impact_t,
                                spawn_end: shift_end,
                                rank,
                            });
                            identities.push(IdentityTransition {
                                t: impact_t,
                                slot: sum.slot,
                                hero: sum.unit.hero.clone(),
                            });
                            let st = sum.unit.stats;
                            let name = sum
                                .unit
                                .hero
                                .as_ref()
                                .map_or_else(|| "Summon".to_string(), |h| h.name());
                            let sum_color = match name.as_str() {
                                "Guardian Angel" => COLOR_SHIELD,
                                "Treant" => COLOR_THORNS,
                                "Skeleton" => COLOR_PLAGUE,
                                "Doomguard" => COLOR_DOOM,
                                _ => COLOR_SUMMON,
                            };
                            texts.push(ScheduledText {
                                slot: sum.slot,
                                spawn_t: impact_t,
                                kind: TextKind::Summon {
                                    name,
                                    power: st.power,
                                    health: st.health,
                                    color: sum_color,
                                },
                            });
                            buffs.push(UnitPulse {
                                slot: sum.slot,
                                start_t: impact_t,
                                end_t: impact_t + cfg.units.buff_duration,
                                color: sum_color,
                            });
                        }
                        for side in 0..2 {
                            for (slot_id, &next_r) in next_ranks[side].iter().enumerate() {
                                let was_summoned = wave
                                    .summoned
                                    .iter()
                                    .any(|s| s.slot == Slot(side, slot_id));
                                if was_summoned {
                                    current_ranks[side][slot_id] = next_r;
                                    continue;
                                }
                                if let (Some(from_r), Some(to_r)) = (
                                    current_ranks[side].get(slot_id).copied().flatten(),
                                    next_r,
                                ) && from_r != to_r
                                {
                                    slides.push(RankSlide {
                                        slot: Slot(side, slot_id),
                                        start_t: impact_t,
                                        end_t: shift_end,
                                        from_rank: from_r as f32,
                                        to_rank: to_r as f32,
                                        hop: false,
                                    });
                                    current_ranks[side][slot_id] = Some(to_r);
                                }
                            }
                        }
                    }

                    if any_remote_attack {
                        cues.push((flight_start, TimelineCue::RemoteAttack));
                    }
                    if any_absorb {
                        cues.push((impact_t, TimelineCue::Absorb));
                    }
                    if any_face_hit {
                        cues.push((impact_t, TimelineCue::FaceHit));
                    }
                    if any_pain {
                        cues.push((impact_t, TimelineCue::Pain));
                    }
                    if any_buff {
                        cues.push((impact_t, TimelineCue::Buff));
                    }
                    if any_debuff {
                        cues.push((impact_t, TimelineCue::StatusAdd));
                    }
                    if any_status_remove {
                        cues.push((impact_t, TimelineCue::StatusRemove));
                    }
                    if any_summon {
                        cues.push((impact_t, TimelineCue::Merge));
                    }

                    (impact_t, wave_end)
                    };

                    // Mark any units newly killed in this wave.
                    for side in 0..2 {
                        for (slot, unit) in wave.after[side].iter().enumerate() {
                            let was_alive = prev_board[side]
                                .get(slot)
                                .is_some_and(|u| u.stats().health > 0);
                            let now_dead = unit.stats().health == 0;
                            if was_alive && now_dead {
                                fatal_at[side][slot] = Some(impact_t);
                            }
                        }
                    }

                    cursor = wave_end;

                    // Dissolve EVERY currently dead unit (front OR reserve!) that hasn't
                    // dissolved yet AND doesn't need to hold its dying breath for a `Death`
                    // reaction in the next wave!
                    let next_wave = round.waves.get(w_idx + 1);
                    let mut wave_dissolves = Vec::new();
                    for side in 0..2 {
                        for slot in 0..wave.after[side].len() {
                            let s = Slot(side, slot);
                            if wave.after[side][slot].stats().health == 0
                                && !dissolved[side][slot]
                                && fatal_at[side][slot].is_some()
                                && next_wave.is_none_or(|nw| !has_dying_reaction(nw, s))
                            {
                                wave_dissolves.push(s);
                            }
                        }
                    }

                    if !wave_dissolves.is_empty() {
                        let d_start = cursor;
                        let d_end = d_start + strike.death;
                        cues.push((
                            d_start,
                            TimelineCue::Death {
                                double: wave_dissolves.len() >= 2,
                            },
                        ));
                        for s in &wave_dissolves {
                            dissolved[s.0][s.1] = true;
                            deaths.push(UnitDeath {
                                slot: *s,
                                fatal_t: fatal_at[s.0][s.1].unwrap_or(impact_t),
                                dissolve_start: d_start,
                                dissolve_end: d_end,
                                front_start: None,
                                rank: current_ranks[s.0][s.1].unwrap_or(0) as f32,
                            });
                        }
                        push_beat(
                            &mut beats,
                            r_idx,
                            BeatKind::DeathDissolve,
                            if wave.fatigue_level.is_some() {
                                format!("R{} · Fatigue death", r_idx + 1)
                            } else {
                                format!("R{} · Wave {} death", r_idx + 1, w_idx + 1)
                            },
                            d_start,
                            d_end,
                            0.45,
                        );
                        cursor = d_end;
                        if next_wave.is_some() {
                            cursor += cfg.wave.after_death_gap;
                        }
                    }
                }

                // 4. Close gaps smoothly AFTER all corpses have dissolved!
                let next_ranks = living_ranks(round.after());
                let mut any_slide = false;
                let step_dur = cfg.wave.compaction.max(strike.advance);
                let step_start = cursor;
                let step_end = step_start + step_dur;

                for side in 0..2 {
                    for (slot, &next_r) in next_ranks[side].iter().enumerate() {
                        if let (Some(from_r), Some(to_r)) = (
                            current_ranks[side].get(slot).copied().flatten(),
                            next_r,
                        ) && from_r != to_r
                        {
                            any_slide = true;
                            slides.push(RankSlide {
                                slot: Slot(side, slot),
                                start_t: step_start,
                                end_t: step_end,
                                from_rank: from_r as f32,
                                to_rank: to_r as f32,
                                hop: true,
                            });
                        }
                    }
                }
                if any_slide {
                    cues.push((step_start, TimelineCue::StepUp));
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::StepUp,
                        format!("R{} · Close gaps", r_idx + 1),
                        step_start,
                        step_end,
                        0.50,
                    );
                    current_ranks = next_ranks;
                    cursor = step_end;
                }
            }

            if r_idx + 1 < rounds.len() {
                let next_t = cursor + ROUND_INTERVAL;
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::Interval,
                    format!("R{} -> R{}", r_idx + 1, r_idx + 2),
                    cursor,
                    next_t,
                    0.50,
                );
                cursor = next_t;
            }
        }

        // Keep cues stably sorted by timestamp.
        cues.sort_by(|a, b| a.0.total_cmp(&b.0));

        Self {
            counts,
            max_counts,
            total_slots,
            total: cursor,
            strike,
            cfg,
            beats,
            curves,
            texts,
            cues,
            causal_event_times: Vec::new(),
            strikes,
            spawns,
            revivals: Vec::new(),
            deaths,
            slides,
            pains,
            buffs,
            casts,
            punches,
            boards,
            identities,
            initial_heroes,
            initial_board,
            stalled,
            final_board,
        }
    }

    /// Resolve a slot's active `FusedUnit` identity at timestamp `t` (supports both
    /// initial units, `FullCopy` battle-local transformations, and combat summons).
    pub fn hero_at(&self, slot @ Slot(side, idx): Slot, t: f32) -> Option<&FusedUnit> {
        let mut active = self
            .initial_heroes
            .get(side)
            .and_then(|team| team.get(idx))
            .and_then(|opt| opt.as_ref());
        for tr in &self.identities {
            if tr.t > t + 1e-6 {
                break;
            }
            if tr.slot == slot {
                active = tr.hero.as_ref();
            }
        }
        active
    }

    pub fn board_at(&self, t: f32) -> &Board {
        let mut active = &self.initial_board;
        for tr in &self.boards {
            if t >= tr.t - 1e-6 {
                active = &tr.board;
            } else {
                break;
            }
        }
        active
    }

    pub fn active_round_and_wave(&self, t: f32) -> (usize, Option<usize>) {
        if let Some(beat) = self.beat_at(t) {
            let wave = match beat.kind {
                BeatKind::WaveCast { wave }
                | BeatKind::WaveFlight { wave }
                | BeatKind::WaveImpact { wave } => Some(wave),
                _ => None,
            };
            return (beat.round, wave);
        }
        (self.strikes.len().saturating_sub(1), None)
    }

    pub fn beat_at(&self, t: f32) -> Option<&Beat> {
        self.beats
            .iter()
            .find(|b| t >= b.start - 1e-6 && t < b.end - 1e-6)
            .or_else(|| self.beats.last().filter(|_| t >= self.total - 1e-5))
    }

    pub fn next_beat_time(&self, t: f32) -> f32 {
        for beat in &self.beats {
            if beat.focus > t + 0.015 {
                return beat.focus;
            }
        }
        self.total
    }

    pub fn prev_beat_time(&self, t: f32) -> f32 {
        for beat in self.beats.iter().rev() {
            if beat.focus < t - 0.015 {
                return beat.focus;
            }
        }
        0.0
    }

    pub fn cues_in(&self, prev_t: f32, next_t: f32) -> Vec<TimelineCue> {
        if next_t <= prev_t {
            return Vec::new();
        }
        self.cues
            .iter()
            .filter(|(t, _)| *t > prev_t && *t <= next_t)
            .map(|(_, c)| *c)
            .collect()
    }

    pub fn sample_impact(&self, t: f32) -> StrikeImpactSample {
        let w = self.strike.weight.clamp(0.3, 2.2);
        let shake_y = |u: f32| {
            let decay = (1.0 - (u * 1.45).min(1.0)).powi(2);
            (u * PI * 11.0).sin() * decay * (2.6 + 2.4 * w)
        };
        for sw in &self.strikes {
            if t < sw.contact_t || t > sw.post_end {
                continue;
            }
            let since_hit = t - sw.contact_t;
            let post_dur = if sw.plain_duel {
                self.strike.post_duration(sw.fell_on_strike)
            } else {
                self.cfg.wave.recoil_before_waves
            };
            let total_post = self.strike.hitstop + post_dur;
            let ring_len = (self.strike.hitstop + 0.22).min(total_post * 0.90).max(0.04);
            let ring_u = (since_hit / ring_len).clamp(0.0, 1.0);
            let in_hitstop = t < sw.hitstop_end;
            if in_hitstop || ring_u < 1.0 {
                return StrikeImpactSample {
                    active: true,
                    flash_progress: ring_u,
                    in_hitstop,
                    weight: w,
                    shake_y: shake_y(ring_u),
                };
            }
        }
        StrikeImpactSample::default()
    }

    pub fn sample_unit(&self, side: usize, slot_idx: usize, t: f32) -> UnitSample {
        let slot = Slot(side, slot_idx);
        let board = self.board_at(t);
        let Some(state) = board[side].get(slot_idx).copied() else {
            return UnitSample {
                slot,
                visible: false,
                alive: false,
                rank: slot_idx as f32,
                front_distance: None,
                hop: 0.0,
                scale: 0.0,
                stretch: [1.0, 1.0],
                rotation: 0.0,
                lunge_trail: 0.0,
                flash: 0.0,
                pain_flash: 0.0,
                buff_ring: 0.0,
                cast_glow: 0.0,
                accent_color: [255, 255, 255],
                dissolve: 1.0,
                survive_pulse: 0.0,
                alpha: 0.0,
                stat_alpha: 0.0,
                hp_punch: 0.0,
                pwr_punch: 0.0,
                jitter_y: 0.0,
                state: tier_one::State::default(),
            };
        };
        let alive = state.stats().health > 0;
        let facing = if side == 0 { 1.0 } else { -1.0 };
        let w = self.strike.weight.clamp(0.3, 2.2);

        // 0. Check summon spawn record (summoned units stay hidden before spawn_t and pop in cleanly).
        let spawn = self.spawns.iter().find(|sp| sp.slot == slot).copied();
        if let Some(sp) = spawn
            && t < sp.spawn_t - 1e-6
        {
            return UnitSample {
                slot,
                visible: false,
                alive: false,
                rank: sp.rank,
                front_distance: None,
                hop: 0.0,
                scale: 0.0,
                stretch: [1.0, 1.0],
                rotation: 0.0,
                lunge_trail: 0.0,
                flash: 0.0,
                pain_flash: 0.0,
                buff_ring: 0.0,
                cast_glow: 0.0,
                accent_color: [255, 255, 255],
                dissolve: 0.0,
                survive_pulse: 0.0,
                alpha: 0.0,
                stat_alpha: 0.0,
                hp_punch: 0.0,
                pwr_punch: 0.0,
                jitter_y: 0.0,
                state,
            };
        }

        // 1. Base rank + smooth rank slide
        let mut rank = spawn.map_or(slot_idx as f32, |sp| sp.rank);
        let mut hop = 0.0_f32;
        for slide in &self.slides {
            if slide.slot != slot {
                continue;
            }
            if t >= slide.end_t {
                rank = slide.to_rank;
            } else if t >= slide.start_t {
                let u = ((t - slide.start_t) / (slide.end_t - slide.start_t).max(0.001))
                    .clamp(0.0, 1.0);
                let k = self.strike.advance_ease.sample(u);
                rank = slide.from_rank + (slide.to_rank - slide.from_rank) * k;
                if slide.hop {
                    hop = (u * PI).sin();
                }
            }
        }

        // 2. Check death & Rebirth revival records for this unit (applies to BOTH front AND reserve units!)
        let active_revival = self
            .revivals
            .iter()
            .rev()
            .find(|r| r.slot == slot && t >= r.revive_t - 1e-6)
            .copied();
        let death = self
            .deaths
            .iter()
            .rev()
            .find(|d| d.slot == slot && t >= d.fatal_t - 1e-6)
            .copied()
            .filter(|d| active_revival.is_none_or(|r| r.revive_t < d.fatal_t - 1e-6));
        if let Some(d) = death
            && t >= d.dissolve_end
        {
            return UnitSample {
                slot,
                visible: false,
                alive: false,
                rank: d.rank,
                front_distance: None,
                hop: 0.0,
                scale: 0.0,
                stretch: [1.0, 1.0],
                rotation: 0.0,
                lunge_trail: 0.0,
                flash: 0.0,
                pain_flash: 0.0,
                buff_ring: 0.0,
                cast_glow: 0.0,
                accent_color: [255, 255, 255],
                dissolve: 1.0,
                survive_pulse: 0.0,
                alpha: 0.0,
                stat_alpha: 0.0,
                hp_punch: 0.0,
                pwr_punch: 0.0,
                jitter_y: 0.0,
                state,
            };
        }

        let mut front_distance = None;
        let mut scale = 1.0_f32;
        let mut stretch = [1.0_f32, 1.0];
        let mut rotation = 0.0_f32;
        let mut lunge_trail = 0.0_f32;
        let mut flash = 0.0_f32;
        let mut dissolve = 0.0_f32;
        let mut survive_pulse = 0.0_f32;
        let mut alpha = 1.0_f32;
        let mut stat_alpha = 1.0_f32;
        let mut jitter_y = 0.0_f32;
        let mut visible = true;

        if let Some(sp) = spawn
            && t < sp.spawn_end
        {
            let u = ((t - sp.spawn_t) / (sp.spawn_end - sp.spawn_t).max(0.001)).clamp(0.0, 1.0);
            scale *= 0.20 + 0.80 * Ease::BackOut.sample(u);
            alpha *= Ease::QuadOut.sample(u);
            stat_alpha *= Ease::QuadOut.sample(u);
        }
        if let Some(rv) = active_revival
            && t < rv.revive_end
        {
            let u = ((t - rv.revive_t) / (rv.revive_end - rv.revive_t).max(0.001)).clamp(0.0, 1.0);
            scale *= 0.35 + 0.65 * Ease::BackOut.sample(u);
            alpha *= Ease::QuadOut.sample(u);
            stat_alpha *= Ease::QuadOut.sample(u);
            survive_pulse = survive_pulse.max((u * PI).sin());
        }

        // 3. Active strike window if this unit is the front striker in the current round
        for sw in &self.strikes {
            if sw.front[side] != slot_idx || t < sw.start_t || t > sw.post_end {
                continue;
            }
            let pullback = self.strike.pullback();
            let local = t - sw.start_t;
            if t < sw.contact_t {
                if self.strike.is_2024() {
                    let u = (local / self.strike.lunge.max(0.01)).clamp(0.0, 1.0);
                    front_distance = Some(HOME + (1.0 - HOME) * self.strike.lunge_ease.sample(u));
                } else if local < self.strike.anticipation {
                    let u = (local / self.strike.anticipation).clamp(0.0, 1.0);
                    let coil = Ease::CubicOut.sample(u);
                    front_distance = Some(HOME + pullback * coil);
                    let squash = (0.14 + 0.09 * w).min(0.28) * coil;
                    let sx = 1.0 - squash;
                    scale = 1.0 + 0.05 * coil;
                    stretch = [sx, 1.0 / sx];
                    rotation = -facing * (0.13 + 0.06 * w).min(0.24) * coil;
                } else {
                    let u = ((local - self.strike.anticipation) / self.strike.lunge.max(0.01))
                        .clamp(0.0, 1.0);
                    let eased = self.strike.lunge_ease.sample(u);
                    let start = HOME + pullback;
                    front_distance =
                        Some((start + (1.0 - start) * eased).clamp(1.0001, HOME + 0.78));
                    let stretch_env = (u * PI).sin();
                    let stretch_amt = (0.15 + 0.09 * w).min(0.30) * stretch_env;
                    let coil_rem = (1.0 - u * 2.8).max(0.0) * (0.14 + 0.09 * w).min(0.28);
                    let sx = (1.0 + stretch_amt - coil_rem).clamp(0.72, 1.34);
                    stretch = [sx, 1.0 / sx];
                    rotation =
                        facing * (0.11 * stretch_env - 0.14 * (1.0 - u * 2.5).max(0.0));
                    lunge_trail = ((u - 0.28) / 0.72).clamp(0.0, 1.0);
                }
            } else if t < sw.hitstop_end {
                front_distance = Some(1.0);
                if !self.strike.is_2024() {
                    let h_u = ((t - sw.contact_t) / self.strike.hitstop.max(0.001)).clamp(0.0, 1.0);
                    let impact_squash = (0.19 + 0.09 * w).min(0.33) * (1.0 - 0.25 * h_u);
                    let sx = 1.0 - impact_squash;
                    stretch = [sx, 1.0 / sx];
                    flash = (1.0 - 0.45 * h_u).clamp(0.0, 1.0);
                    jitter_y =
                        (h_u * PI * 9.0).sin() * (1.0 - 0.6 * h_u) * 0.065 * w.min(1.9) * facing;
                }
            } else if sw.plain_duel && sw.fell_on_strike[side] {
                // Handled by death block below!
            } else {
                // Recoil smoothly back to HOME slot (either plain-duel survivor or pre-wave return)
                let recoil_dur = if sw.plain_duel {
                    self.strike.recoil.max(0.01)
                } else {
                    (sw.recoil_end - sw.hitstop_end).max(0.01)
                };
                let u = ((t - sw.hitstop_end) / recoil_dur).clamp(0.0, 1.0);
                let k = self.strike.recoil_ease.sample(u);
                let kick = if self.strike.is_2024() {
                    0.0
                } else {
                    (0.14 + 0.10 * w).min(0.32) * (u * PI).sin() * (1.0 - u)
                };
                front_distance = Some((1.0 + (HOME - 1.0) * k + kick).clamp(1.0, HOME + 0.40));
                if !self.strike.is_2024() {
                    let launch_stretch = (1.0 - u * 3.0).max(0.0) * (0.14 + 0.06 * w).min(0.24);
                    let settle = ((u - 0.50) / 0.50).clamp(0.0, 1.0);
                    let settle_wave = (settle * PI).sin() * (0.09 + 0.05 * w.min(1.85));
                    let sx = (1.0 + settle_wave - launch_stretch).clamp(0.76, 1.24);
                    stretch = [sx, 1.0 / sx];
                    rotation = -facing * 0.12 * (u * PI).sin() * (1.0 - u);
                    let flash_len = 0.14_f32.min(recoil_dur * 0.5).max(0.02);
                    let flash_u = ((t - sw.hitstop_end) / flash_len).clamp(0.0, 1.0);
                    flash = (0.52 * (1.0 - flash_u)).clamp(0.0, 1.0);
                }
                if sw.plain_duel && sw.survived_on_1_hp[side] && u < 1.0 {
                    let p = ((u - 0.38) / 0.62).clamp(0.0, 1.0);
                    survive_pulse = (p * PI).sin();
                }
            }
        }

        // 4. Death dissolve (works identically for front units AND reserves!)
        if let Some(d) = death {
            if t >= d.dissolve_start {
                let u = ((t - d.dissolve_start) / (d.dissolve_end - d.dissolve_start).max(0.01))
                    .clamp(0.0, 1.0);
                let clip = &*DEATH_CLIP;
                let sample = |tr: &DeathTrack| tr.sample(u, self.strike.recoil_ease);
                if let Some(start_dist) = d.front_start {
                    let knock = 1.0 + (HOME - 1.0) * (0.76 + 0.18 * w.min(1.85));
                    front_distance =
                        Some(start_dist + (knock - start_dist) * sample(&clip.recoil).clamp(0.0, 1.15));
                } else {
                    rank = d.rank;
                }
                scale = sample(&clip.scale);
                dissolve = sample(&clip.dissolve);
                alpha = sample(&clip.alpha);
                stat_alpha = sample(&clip.stat_alpha);
                stretch = [sample(&clip.stretch_x), sample(&clip.stretch_y)];
                rotation = facing * sample(&clip.rotation);
                visible = u < clip.hide_at && alpha > 0.005;
            } else if t >= d.fatal_t {
                // Holding dying breath for an imminent Death trigger (e.g. Cursed before Wave 0)
                alpha = self.cfg.units.dying_alpha;
            }
        }

        // 5. Per-unit Pain bounce (`Scale = 1.0 + pain_scale * (1 - u)^2`) & expanding white flash
        let mut pain_flash = 0.0_f32;
        for p in &self.pains {
            if p.slot == slot && t >= p.start_t && t < p.end_t {
                let u = ((t - p.start_t) / (p.end_t - p.start_t).max(0.001)).clamp(0.0, 1.0);
                let pain = 1.0 - u;
                scale *= 1.0 + self.cfg.units.pain_scale * pain * pain;
                pain_flash = pain_flash.max(u.max(0.001));
            }
        }

        // 6. Per-unit Cast glow & pulse
        let mut cast_glow = 0.0_f32;
        let mut accent_color = [255, 255, 255];
        for c in &self.casts {
            if c.slot == slot && t >= c.start_t && t < c.end_t {
                let u = ((t - c.start_t) / (c.end_t - c.start_t).max(0.001)).clamp(0.0, 1.0);
                let env = (u * PI).sin().powf(0.65);
                if env > cast_glow {
                    cast_glow = env;
                    accent_color = c.color;
                }
                scale *= 1.0 + self.cfg.units.cast_scale * (u * PI).sin();
            }
        }

        // 7. Per-unit Self-Buff / Status-arrival ring (2024 pleasure.vfx-style expanding halo)
        let mut buff_ring = 0.0_f32;
        for b in &self.buffs {
            if b.slot == slot && t >= b.start_t && t < b.end_t {
                let u = ((t - b.start_t) / (b.end_t - b.start_t).max(0.001)).clamp(0.0, 1.0);
                buff_ring = u.max(0.001);
                accent_color = b.color;
            }
        }

        // 8. Per-unit HP / PWR badge punches
        let mut hp_punch = 0.0_f32;
        let mut pwr_punch = 0.0_f32;
        for p in &self.punches {
            if p.slot == slot && t >= p.start_t && t < p.start_t + p.duration {
                let rem = 1.0 - ((t - p.start_t) / p.duration).clamp(0.0, 1.0);
                if p.is_hp {
                    hp_punch = hp_punch.max(rem);
                } else {
                    pwr_punch = pwr_punch.max(rem);
                }
            }
        }

        UnitSample {
            slot,
            visible,
            alive,
            rank,
            front_distance,
            hop,
            scale,
            stretch,
            rotation,
            lunge_trail,
            flash,
            pain_flash,
            buff_ring,
            cast_glow,
            accent_color,
            dissolve,
            survive_pulse,
            alpha,
            stat_alpha,
            hp_punch: hp_punch * stat_alpha,
            pwr_punch: pwr_punch * stat_alpha,
            jitter_y,
            state,
        }
    }

    pub fn sample_curves(&self, t: f32) -> Vec<ActiveCurve> {
        let mut out = Vec::new();
        let c = &self.cfg.curves;
        for sc in &self.curves {
            if t < sc.launch_t || t >= sc.end_t {
                continue;
            }
            match sc.style {
                CurveStyle::StrikeDamage => {
                    let dur = (sc.end_t - sc.launch_t).max(0.01);
                    let u = ((t - sc.launch_t) / dur).clamp(0.0, 1.0);
                    let width = c.damage_thickness * (1.0 + 2.0 * Ease::QuartOut.sample(u));
                    let alpha = 0.45 * (1.0 - Ease::QuartOut.sample(u));
                    let flash = if t - sc.launch_t < 0.05 { 1.0 } else { 0.0 };
                    out.push(ActiveCurve {
                        style: sc.style,
                        from: sc.from,
                        to: sc.to,
                        color: sc.color,
                        arch: c.damage_arch,
                        tail_u: 0.0,
                        head_u: 1.0,
                        width: width * 3.0,
                        alpha: alpha.max(flash * 0.9),
                        aa: 0.5,
                        core_width: c.damage_thickness * 1.4,
                        core_alpha: flash,
                        core_aa: 0.25,
                    });
                }
                CurveStyle::Missile | CurveStyle::Status | CurveStyle::ChainHandoff => {
                    let is_missile = sc.style == CurveStyle::Missile;
                    let is_handoff = sc.style == CurveStyle::ChainHandoff;
                    let (base_arch, base_w, core_ratio, aa, core_aa) = if is_missile {
                        (
                            c.missile_arch,
                            c.missile_thickness,
                            c.missile_core_ratio,
                            c.missile_aa,
                            c.missile_core_aa,
                        )
                    } else if is_handoff {
                        (
                            c.handoff_arch,
                            c.handoff_thickness,
                            c.handoff_core_ratio,
                            c.missile_aa,
                            c.missile_core_aa,
                        )
                    } else {
                        (
                            c.status_arch,
                            c.status_thickness,
                            c.status_core_ratio,
                            c.status_aa,
                            c.status_core_aa,
                        )
                    };
                    let arch = (base_arch + sc.arch_offset).max(0.28);
                    let scaled_w = base_w * sc.width_scale;
                    if t < sc.impact_t {
                        // Flight phase: head races from caster -> target!
                        let f = ((t - sc.launch_t) / (sc.impact_t - sc.launch_t).max(0.001))
                            .clamp(0.0, 1.0);
                        let head_u = Ease::CubicOut.sample(f);
                        let tail_u = (((f - 0.28) / 0.72).clamp(0.0, 1.0)) * 0.32;
                        let swell = 0.70 + 0.30 * f;
                        out.push(ActiveCurve {
                            style: sc.style,
                            from: sc.from,
                            to: sc.to,
                            color: sc.color,
                            arch,
                            tail_u,
                            head_u,
                            width: scaled_w * 3.6 * swell,
                            alpha: 0.96,
                            aa,
                            core_width: scaled_w * 3.6 * core_ratio * swell,
                            core_alpha: 0.95,
                            core_aa,
                        });
                    } else {
                        // Post-impact whip wipe: tail snaps into target as width tapers to 0!
                        let w = ((t - sc.impact_t) / (sc.end_t - sc.impact_t).max(0.001))
                            .clamp(0.0, 1.0);
                        let tail_u = 0.32 + 0.68 * Ease::QuadOut.sample(w);
                        let fade = (1.0 - w).max(0.0);
                        let core_alpha = if is_missile {
                            if w < 0.38 { (1.0 - w / 0.38) * 0.95 } else { 0.0 }
                        } else {
                            fade * 0.85
                        };
                        out.push(ActiveCurve {
                            style: sc.style,
                            from: sc.from,
                            to: sc.to,
                            color: sc.color,
                            arch,
                            tail_u,
                            head_u: 1.0,
                            width: scaled_w * 3.6 * fade,
                            alpha: 0.92 * fade.sqrt(),
                            aa,
                            core_width: scaled_w * 3.6 * core_ratio * (0.8 + 0.4 * fade),
                            core_alpha,
                            core_aa,
                        });
                    }
                }
            }
        }
        out
    }

    pub fn sample_texts(&self, t: f32) -> Vec<ActiveText> {
        let lifetime = self.cfg.text.lifetime;
        self.texts
            .iter()
            .filter_map(|item| {
                let age = t - item.spawn_t;
                (age >= 0.0 && age < lifetime).then(|| ActiveText {
                    slot: item.slot,
                    spawn_t: item.spawn_t,
                    age,
                    kind: item.kind.clone(),
                })
            })
            .collect()
    }

    /// Verdict string once the timeline reaches `t >= total`.
    pub fn verdict(&self) -> String {
        if self.stalled {
            return "Battle stopped · no winner".into();
        }
        let left = self
            .final_board
            .living(0)
            .next()
            .map(|s| self.final_board[0][s.1].stats().health);
        let right = self
            .final_board
            .living(1)
            .next()
            .map(|s| self.final_board[1][s.1].stats().health);
        match (left, right) {
            (None, None) => "Both fall · Draw".into(),
            (Some(hp), None) => {
                let survivors = self.final_board.living(0).count();
                if survivors == 1 && self.counts[0] == 1 {
                    format!("Left survives on {hp} HP")
                } else {
                    "Left wins".into()
                }
            }
            (None, Some(hp)) => {
                let survivors = self.final_board.living(1).count();
                if survivors == 1 && self.counts[1] == 1 {
                    format!("Right survives on {hp} HP")
                } else {
                    "Right wins".into()
                }
            }
            (Some(_), Some(_)) => String::new(),
        }
    }

    /// Automated choreography & readability invariant checker (runs in CLI & tests!).
    pub fn check_invariants(&self, rounds: &[Round]) -> Vec<String> {
        let mut errors = Vec::new();
        if self.total <= 0.0 && !rounds.is_empty() {
            errors.push("Non-empty battle produced zero duration".into());
            return errors;
        }

        // 1. Beats must be monotonic and cover the battle cleanly.
        for pair in self.beats.windows(2) {
            if pair[1].start + 1e-4 < pair[0].end {
                errors.push(format!(
                    "Overlapping beats: {} ({:.3}..{:.3}) and {} ({:.3}..{:.3})",
                    pair[0].label, pair[0].start, pair[0].end, pair[1].label, pair[1].start, pair[1].end
                ));
            }
        }

        // 2. Every unit that ends the battle dead MUST have a real final dissolve track!
        for side in 0..2 {
            for slot in 0..self.final_board[side].len() {
                if self.final_board[side][slot].stats().health == 0 {
                    let death = self.deaths.iter().rev().find(|d| d.slot == Slot(side, slot));
                    match death {
                        None => errors.push(format!(
                            "Dead unit {}{} has no dissolve animation (teleports out!)",
                            ["L", "R"][side],
                            slot + 1
                        )),
                        Some(d) => {
                            let mid = 0.5 * (d.dissolve_start + d.dissolve_end);
                            let sample = self.sample_unit(side, slot, mid);
                            if !(sample.dissolve > 0.05 && sample.dissolve < 0.95 && sample.visible)
                            {
                                errors.push(format!(
                                    "Dead unit {}{} mid-dissolve sample invalid: dissolve={:.2}, visible={}",
                                    ["L", "R"][side],
                                    slot + 1,
                                    sample.dissolve,
                                    sample.visible
                                ));
                            }
                            let end = self.sample_unit(side, slot, d.dissolve_end + 0.001);
                            if end.visible {
                                errors.push(format!(
                                    "Dead unit {}{} remained visible after dissolve_end",
                                    ["L", "R"][side],
                                    slot + 1
                                ));
                            }
                        }
                    }
                }
            }
        }

        // 3. In multi-wave rounds, no surviving unit slides onto a corpse's rank while it is still dissolving.
        for slide in &self.slides {
            // Check whether this slide belongs to a multi-wave round.
            let in_plain = self.strikes.iter().any(|sw| {
                sw.plain_duel && slide.start_t >= sw.hitstop_end && slide.start_t <= sw.post_end
            });
            if in_plain {
                continue;
            }
            for d in &self.deaths {
                if d.slot.0 == slide.slot.0
                    && d.dissolve_end > slide.start_t + 1e-4
                    && d.dissolve_start < slide.end_t
                {
                    errors.push(format!(
                        "Unit {}{} slides ({:.3}..{:.3}) while corpse {}{} is still dissolving ({:.3}..{:.3})",
                        ["L", "R"][slide.slot.0],
                        slide.slot.1 + 1,
                        slide.start_t,
                        slide.end_t,
                        ["L", "R"][d.slot.0],
                        d.slot.1 + 1,
                        d.dissolve_start,
                        d.dissolve_end
                    ));
                }
            }
        }

        // 4. Every wave/handoff curve must fly BEFORE impact (head_u < 1.0 mid-flight, head_u == 1.0 at impact)
        //    and HP/stats must NOT drop before impact_t!
        for sc in &self.curves {
            if matches!(
                sc.style,
                CurveStyle::Missile | CurveStyle::Status | CurveStyle::ChainHandoff
            ) {
                if sc.impact_t <= sc.launch_t {
                    errors.push(format!(
                        "Curve {:?} from {:?} to {:?} has zero flight time",
                        sc.style, sc.from, sc.to
                    ));
                } else {
                    let mid = 0.5 * (sc.launch_t + sc.impact_t);
                    let active = self.sample_curves(mid);
                    let found = active.iter().find(|c| {
                        c.from == sc.from && c.to == sc.to && c.style == sc.style
                    });
                    match found {
                        None => errors.push(format!(
                            "Curve {:?} missing mid-flight at {:.3}s",
                            sc.style, mid
                        )),
                        Some(c) if c.head_u <= 0.05 || c.head_u >= 0.99 => errors.push(format!(
                            "Curve {:?} bad mid-flight head_u={:.2} at {:.3}s",
                            sc.style, c.head_u, mid
                        )),
                        _ => {}
                    }
                }
            }
        }

        // 5. No lingering 0-HP ghosts during StepUp or Interval beats.
        for beat in &self.beats {
            if matches!(beat.kind, BeatKind::StepUp | BeatKind::Interval) {
                let sample_t = beat.focus;
                let board_len = [
                    self.board_at(sample_t)[0].len(),
                    self.board_at(sample_t)[1].len(),
                ];
                for side in 0..2 {
                    for slot in 0..board_len[side] {
                        let u = self.sample_unit(side, slot, sample_t);
                        if u.visible && !u.alive && u.dissolve == 0.0 {
                            errors.push(format!(
                                "Undissolved 0-HP ghost {}{} visible during '{}' at {:.3}s",
                                ["L", "R"][side],
                                slot + 1,
                                beat.label,
                                sample_t
                            ));
                        }
                    }
                }
            }
        }

        // 6. Forward & backward seek symmetry check at 40 sample points (board, identities, unit poses, curves, texts).
        let steps = 40;
        let forward: Vec<Board> = (0..=steps)
            .map(|i| self.board_at(self.total * i as f32 / steps as f32).clone())
            .collect();
        let forward_ids: Vec<Vec<(Slot, Option<String>)>> = (0..=steps)
            .map(|i| {
                let t = self.total * i as f32 / steps as f32;
                (0..2)
                    .flat_map(|s| {
                        (0..self.total_slots[s]).map(move |idx| {
                            let slot = Slot(s, idx);
                            (slot, self.hero_at(slot, t).map(FusedUnit::name))
                        })
                    })
                    .collect()
            })
            .collect();
        let forward_units: Vec<Vec<UnitSample>> = (0..=steps)
            .map(|i| {
                let t = self.total * i as f32 / steps as f32;
                (0..2)
                    .flat_map(|s| (0..self.total_slots[s]).map(move |idx| self.sample_unit(s, idx, t)))
                    .collect()
            })
            .collect();
        let forward_curves: Vec<Vec<ActiveCurve>> = (0..=steps)
            .map(|i| self.sample_curves(self.total * i as f32 / steps as f32))
            .collect();
        let forward_texts: Vec<Vec<ActiveText>> = (0..=steps)
            .map(|i| self.sample_texts(self.total * i as f32 / steps as f32))
            .collect();
        for i in (0..=steps).rev() {
            let t = self.total * i as f32 / steps as f32;
            if self.board_at(t) != &forward[i] {
                errors.push(format!("Board mismatch on backward seek at {t:.3}s"));
                break;
            }
            let back_ids: Vec<(Slot, Option<String>)> = (0..2)
                .flat_map(|s| {
                    (0..self.total_slots[s]).map(move |idx| {
                        let slot = Slot(s, idx);
                        (slot, self.hero_at(slot, t).map(FusedUnit::name))
                    })
                })
                .collect();
            if back_ids != forward_ids[i] {
                errors.push(format!("Unit identity mismatch on backward seek at {t:.3}s"));
                break;
            }
            let back_units: Vec<UnitSample> = (0..2)
                .flat_map(|s| (0..self.total_slots[s]).map(move |idx| self.sample_unit(s, idx, t)))
                .collect();
            if back_units != forward_units[i] {
                errors.push(format!("UnitSample mismatch on backward seek at {t:.3}s"));
                break;
            }
            if self.sample_curves(t) != forward_curves[i] {
                errors.push(format!("ActiveCurve mismatch on backward seek at {t:.3}s"));
                break;
            }
            if self.sample_texts(t) != forward_texts[i] {
                errors.push(format!("ActiveText mismatch on backward seek at {t:.3}s"));
                break;
            }
        }

        // 7. Simultaneous multi-effect beams sharing the same endpoint pair must fan out
        //    into distinct arches so twin reactions never collapse onto one curve.
        for beat in &self.beats {
            if matches!(beat.kind, BeatKind::WaveFlight { .. }) {
                let active = self.sample_curves(beat.focus);
                for i in 0..active.len() {
                    for j in (i + 1)..active.len() {
                        let a = active[i];
                        let b = active[j];
                        let same_pair =
                            (a.from == b.from && a.to == b.to) || (a.from == b.to && a.to == b.from);
                        if same_pair && (a.arch - b.arch).abs() < 0.25 {
                            errors.push(format!(
                                "Overlapping multi-effect curves on {:?}<->{:?} during '{}' (arch {:.2} vs {:.2})",
                                a.from, a.to, beat.label, a.arch, b.arch
                            ));
                        }
                    }
                }
            }
        }

        // 8. Combat summons must have explicit spawn tracks and expand `max_counts` / `total_slots`.
        for round in rounds {
            for wave in &round.waves {
                for side in 0..2 {
                    let living_n = wave.after.living(side).count();
                    if self.max_counts[side] < living_n {
                        errors.push(format!(
                            "Side {side} peak living count {living_n} exceeds timeline max_counts {}",
                            self.max_counts[side]
                        ));
                    }
                    if self.total_slots[side] < wave.after[side].len() {
                        errors.push(format!(
                            "Side {side} board len {} exceeds timeline total_slots {}",
                            wave.after[side].len(),
                            self.total_slots[side]
                        ));
                    }
                }
                for sum in &wave.summoned {
                    match self.spawns.iter().find(|sp| sp.slot == sum.slot) {
                        None => errors.push(format!(
                            "Summoned unit {:?} missing UnitSpawn track",
                            sum.slot
                        )),
                        Some(sp) => {
                            let before = self.sample_unit(sum.slot.0, sum.slot.1, (sp.spawn_t - 0.02).max(0.0));
                            if sp.spawn_t > 0.02 && before.visible {
                                errors.push(format!(
                                    "Summoned unit {:?} visible before spawn_t {:.3}s",
                                    sum.slot, sp.spawn_t
                                ));
                            }
                            let at = self.sample_unit(sum.slot.0, sum.slot.1, sp.spawn_t + 0.02);
                            if !at.visible {
                                errors.push(format!(
                                    "Summoned unit {:?} invisible right after spawn_t {:.3}s",
                                    sum.slot, sp.spawn_t
                                ));
                            }
                        }
                    }
                }
            }
        }

        errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::opening;
    use crate::tier_one::*;

    fn make_teams(sides: [&[&str]; 2]) -> (Teams, [usize; 2]) {
        let mut teams = opening();
        for (row, names) in teams.iter_mut().zip(sides) {
            for (unit, &name) in row.iter_mut().zip(names) {
                let h = hero(name);
                unit.hero = Some(h.to_fused());
                unit.stats = h.stats;
            }
        }
        (teams, sides.map(|s| s.len()))
    }

    #[test]
    fn missiles_dissolves_every_casualty_including_reserve_caster_before_step_up() {
        let (teams, counts) = make_teams([
            &["Cursed", "Caster", "Prepper"],
            &["Hypnotist", "Caster", "Prepper"],
        ]);
        let rounds = simulate(&teams, counts, 0);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "invariants failed: {errs:#?}");

        // Wave 0 cast precedes Wave 0 impact; Hypnotist still has 2 HP during cast & flight!
        let w0_cast = tl
            .beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveCast { wave: 0 })
            .unwrap();
        let w0_flight = tl
            .beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveFlight { wave: 0 })
            .unwrap();
        let w0_impact = tl
            .beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveImpact { wave: 0 })
            .unwrap();
        assert_eq!(tl.sample_unit(1, 0, w0_cast.focus).state.stats().health, 2);
        assert_eq!(
            tl.sample_unit(1, 0, w0_flight.focus).state.stats().health,
            2
        );
        assert_eq!(
            tl.sample_unit(1, 0, w0_impact.focus).state.stats().health,
            0
        );

        // Left reserve Caster (Slot(0, 1)) MUST play its own ember dissolve right after Wave 1!
        let caster_death = tl
            .deaths
            .iter()
            .find(|d| d.slot == Slot(0, 1))
            .expect("reserve Caster must dissolve");
        let w2_cast = tl
            .beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveCast { wave: 2 })
            .unwrap();
        assert!(
            caster_death.dissolve_end <= w2_cast.start + 1e-4,
            "reserve Caster must finish dissolving before Wave 2"
        );
    }

    #[test]
    fn back_line_rot_dissolves_middle_reserve_and_slides_apostate() {
        let (teams, counts) = make_teams([&["Rot", "Prepper"], &["Fighter", "Caster", "Apostate"]]);
        let rounds = simulate(&teams, counts, 512);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "invariants failed: {errs:#?}");
        // Middle reserve Caster (Slot(1, 1)) dissolves; Apostate (Slot(1, 2)) slides from rank 2 -> 1.
        assert!(tl.deaths.iter().any(|d| d.slot == Slot(1, 1)));
        assert!(
            tl.slides
                .iter()
                .any(|s| s.slot == Slot(1, 2) && (s.from_rank - 2.0).abs() < 0.01 && (s.to_rank - 1.0).abs() < 0.01)
        );
    }

    #[test]
    fn amnesia_emits_status_remove_cue_and_stripped_status_text() {
        let (teams, counts) = make_teams([&["Syren", "Hypnotist"], &["Cursed", "Fighter"]]);
        let rounds = simulate(&teams, counts, 0);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "invariants failed: {errs:#?}");
        assert!(
            tl.cues
                .iter()
                .any(|(_, c)| *c == TimelineCue::StatusRemove),
            "Amnesia must emit StatusRemove cue"
        );
    }

    #[test]
    fn fusion_multi_effect_beams_fan_out_and_shields_emit_absorb_cue() {
        let preset = crate::director::PRESETS[6]; // Fusion preset
        let teams = preset.teams();
        let counts = preset.counts();
        let rounds = simulate(&teams, counts, preset.seed);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "fusion invariants failed: {errs:#?}");

        // Wave 0 flight has Syren+Cursed (L2) firing 2 Weakness curves at Fighter+Prepper (R1)
        // and they MUST have distinct arches!
        let w0_flight = tl
            .beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveFlight { wave: 0 })
            .unwrap();
        let twin: Vec<ActiveCurve> = tl
            .sample_curves(w0_flight.focus)
            .into_iter()
            .filter(|c| c.from == Slot(0, 1) && c.to == Slot(1, 0))
            .collect();
        assert_eq!(twin.len(), 2, "expected twin Weakness beams from Syren+Cursed");
        assert!(
            (twin[0].arch - twin[1].arch).abs() >= 0.50,
            "twin beams must fan out cleanly: {:?}",
            twin
        );

        // Shields preset triggers Shield absorption -> Absorb cue!
        let shields = crate::director::PRESETS[2];
        let s_teams = shields.teams();
        let s_counts = shields.counts();
        let s_rounds = simulate(&s_teams, s_counts, shields.seed);
        let s_tl = BattleTimeline::compile(
            &s_teams,
            s_counts,
            &s_rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        assert!(
            s_tl.cues.iter().any(|(_, c)| *c == TimelineCue::Absorb),
            "Shield damage absorption must emit TimelineCue::Absorb"
        );
    }

    #[test]
    fn combat_summons_expand_beyond_five_with_spawn_tracks_and_merge_cue() {
        use crate::duel::{Creature, Unit};
        use crate::fusion::FusedUnit;
        let summoner = FusedUnit::custom(
            "Summoner",
            Creature {
                power: 2,
                health: 5,
            },
            vec![tier_one::Trigger::AfterStrike],
            vec![Target::Owner, Target::FrontAlly],
            vec![Effect::Summon {
                power: 2,
                health: 2,
            }],
        );
        let teams: Teams = [
            vec![
                Unit::from_fused(0, summoner),
                Unit::from_hero(1, hero("Fighter")),
                Unit::from_hero(2, hero("Apostate")),
                Unit::from_hero(3, hero("Syren")),
                Unit::from_hero(4, hero("Prepper")),
            ],
            vec![
                Unit::from_hero(0, hero("Hypnotist")),
                Unit::from_hero(1, hero("Sensor")),
                Unit::from_hero(2, hero("Apostate")),
                Unit::from_hero(3, hero("Caster")),
                Unit::from_hero(4, hero("Prepper")),
            ],
        ];
        let counts = [5, 5];
        let rounds = simulate(&teams, counts, 0);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "summon-7v5 invariants failed: {errs:#?}");
        assert!(tl.max_counts[0] >= 7, "Left should grow to 7 units: {:?}", tl.max_counts);
        assert!(tl.total_slots[0] >= 7);
        assert!(tl.cues.iter().any(|(_, c)| *c == TimelineCue::Merge));
    }

    #[test]
    fn tier2_effects_emit_heal_summon_thorns_and_pass_all_invariants() {
        use crate::duel::{Creature, Unit};
        use crate::fusion::FusedUnit;
        use crate::tier_one::{Target, Trigger};

        let spore = FusedUnit::custom(
            "Spore",
            Creature { power: 1, health: 1 },
            vec![Trigger::Death],
            vec![Target::Owner],
            vec![Effect::SummonTreant(3)],
        );
        let pathologist = FusedUnit::custom(
            "Pathologist",
            Creature { power: 2, health: 5 },
            vec![Trigger::AllyDeath],
            vec![Target::TwoDamagedAllies],
            vec![Effect::Mend(0)],
        );
        let victim = FusedUnit::custom(
            "Victim",
            Creature { power: 1, health: 1 },
            vec![Trigger::Death],
            vec![Target::Owner],
            vec![Effect::SummonGuardianAngel(1)],
        );
        let hand = FusedUnit::custom(
            "Hand",
            Creature { power: 2, health: 5 },
            vec![Trigger::AfterStrike],
            vec![Target::TriggerTarget],
            vec![Effect::Petrify(1)],
        );
        let leech = FusedUnit::custom(
            "Leech",
            Creature { power: 2, health: 4 },
            vec![Trigger::DamageDealt],
            vec![Target::TriggerTarget],
            vec![Effect::Siphon(2)],
        );
        let teams: Teams = [
            vec![
                Unit::from_fused(0, spore),
                Unit::from_fused(1, victim),
                Unit::from_fused(2, pathologist.clone()),
            ],
            vec![
                Unit::from_fused(0, hand),
                Unit::from_fused(1, leech),
            ],
        ];
        let counts = [3, 2];
        let rounds = simulate(&teams, counts, 0);
        let tl = BattleTimeline::compile(
            &teams,
            counts,
            &rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        let errs = tl.check_invariants(&rounds);
        assert!(errs.is_empty(), "tier2 timeline invariants failed: {errs:#?}");
        assert!(
            tl.texts
                .iter()
                .any(|t| matches!(t.kind, TextKind::Summon { ref name, .. } if name == "Treant")),
            "expected Treant summon label"
        );
        assert!(
            tl.texts.iter().any(|t| matches!(
                t.kind,
                TextKind::UseAbility { ref name, .. } if name.contains("Thorns")
            )),
            "expected Treant Thorns retaliation cast label"
        );
        // Verify TwoDamagedAllies Mend emits a Heal label when an ally (or owner) has wounds.
        // Pathologist takes 1 strike wound from Rot; Rot's Decay kills reserve Caster in Wave 0;
        // Wave 1 Pathologist triggers AllyDeath -> TwoDamagedAllies -> Mend on itself!
        let heal_teams: Teams = [
            vec![
                Unit::from_fused(0, pathologist),
                Unit::from_hero(1, hero("Caster")),
            ],
            vec![Unit::from_hero(0, hero("Rot"))],
        ];
        let heal_rounds = simulate(&heal_teams, [2, 1], 512);
        let heal_tl = BattleTimeline::compile(
            &heal_teams,
            [2, 1],
            &heal_rounds,
            StrikeSpec::default(),
            BattleConfig::default(),
        );
        assert!(heal_tl.check_invariants(&heal_rounds).is_empty());
        assert!(
            heal_tl
                .texts
                .iter()
                .any(|t| matches!(t.kind, TextKind::Heal { amount } if amount > 0)),
            "expected Mend heal label on wounded ally"
        );
    }
}
