use crate::{
    audio::Cue,
    duel::{Creature, Outcome, Pair, resolve},
};
use bevy::prelude::*;
use std::f32::consts::PI;

pub const HOME: f32 = 2.15;
const LOOP_PAUSE: f32 = 0.55;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
pub enum Action {
    Equal,
    Boost,
    Swap,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

pub const LUNGE_EASES: [Ease; 5] = [
    Ease::Linear,
    Ease::QuadIn,
    Ease::CubicIn,
    Ease::ExpoIn,
    Ease::BackIn,
];

pub const RECOIL_EASES: [Ease; 5] = [
    Ease::Linear,
    Ease::QuadOut,
    Ease::CubicOut,
    Ease::ExpoOut,
    Ease::BackOut,
];

pub const ADVANCE_EASES: [Ease; 3] = [Ease::QuadOut, Ease::CubicInOut, Ease::BackOut];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikePreset {
    Crisp,
    Heavy,
    Snappy,
}

impl StrikePreset {
    pub const ALL: [Self; 3] = [Self::Crisp, Self::Heavy, Self::Snappy];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crisp => "Crisp",
            Self::Heavy => "Heavy",
            Self::Snappy => "Snappy",
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct StrikeTuning {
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
    pub loop_replay: bool,
    pub muted: bool,
    pub volume: f32,
    pub open: bool,
}

impl Default for StrikeTuning {
    fn default() -> Self {
        Self::from_preset(StrikePreset::Crisp)
    }
}

impl StrikeTuning {
    pub fn from_preset(preset: StrikePreset) -> Self {
        match preset {
            StrikePreset::Crisp => Self {
                weight: 1.0,
                anticipation: 0.24,
                lunge: 0.17,
                hitstop: 0.11,
                recoil: 0.34,
                death: 0.42,
                advance: 0.34,
                lunge_ease: Ease::CubicIn,
                recoil_ease: Ease::ExpoOut,
                advance_ease: Ease::CubicInOut,
                loop_replay: false,
                muted: false,
                volume: 0.75,
                open: false,
            },
            StrikePreset::Heavy => Self {
                weight: 1.8,
                anticipation: 0.36,
                lunge: 0.22,
                hitstop: 0.17,
                recoil: 0.48,
                death: 0.56,
                advance: 0.44,
                lunge_ease: Ease::ExpoIn,
                recoil_ease: Ease::CubicOut,
                advance_ease: Ease::CubicInOut,
                loop_replay: false,
                muted: false,
                volume: 0.75,
                open: false,
            },
            StrikePreset::Snappy => Self {
                weight: 0.55,
                anticipation: 0.12,
                lunge: 0.10,
                hitstop: 0.05,
                recoil: 0.22,
                death: 0.28,
                advance: 0.24,
                lunge_ease: Ease::QuadIn,
                recoil_ease: Ease::BackOut,
                advance_ease: Ease::BackOut,
                loop_replay: false,
                muted: false,
                volume: 0.75,
                open: false,
            },
        }
    }

    pub fn apply_preset(&mut self, preset: StrikePreset) {
        let target = Self::from_preset(preset);
        self.weight = target.weight;
        self.anticipation = target.anticipation;
        self.lunge = target.lunge;
        self.hitstop = target.hitstop;
        self.recoil = target.recoil;
        self.death = target.death;
        self.advance = target.advance;
        self.lunge_ease = target.lunge_ease;
        self.recoil_ease = target.recoil_ease;
        self.advance_ease = target.advance_ease;
    }

    pub fn active_preset(&self) -> Option<StrikePreset> {
        StrikePreset::ALL.into_iter().find(|&p| {
            let ref_t = Self::from_preset(p);
            (self.weight - ref_t.weight).abs() < 0.005
                && (self.anticipation - ref_t.anticipation).abs() < 0.005
                && (self.lunge - ref_t.lunge).abs() < 0.005
                && (self.hitstop - ref_t.hitstop).abs() < 0.005
                && (self.recoil - ref_t.recoil).abs() < 0.005
                && (self.death - ref_t.death).abs() < 0.005
                && (self.advance - ref_t.advance).abs() < 0.005
                && self.lunge_ease == ref_t.lunge_ease
                && self.recoil_ease == ref_t.recoil_ease
                && self.advance_ease == ref_t.advance_ease
        })
    }

    pub fn contact_time(&self) -> f32 {
        self.anticipation.max(0.01) + self.lunge.max(0.01)
    }

    pub fn hitstop_end(&self) -> f32 {
        self.contact_time() + self.hitstop.max(0.0)
    }

    pub fn pullback(&self) -> f32 {
        0.20 + 0.14 * self.weight.clamp(0.3, 2.2)
    }

    pub fn advance_start(&self) -> f32 {
        // Dying unit stats finish fading at 0.72 * death, so reserves start at 0.75 * death.
        self.hitstop_end() + self.death.max(0.05) * 0.75
    }

    pub fn end_time(&self, outcome: &Outcome) -> f32 {
        let any_fell = outcome.fell[0] || outcome.fell[1];
        let any_survived = !outcome.fell[0] || !outcome.fell[1];
        let post = match (any_survived, any_fell) {
            (true, true) => self.recoil.max(self.death),
            (false, true) => self.death,
            (true, false) => self.recoil,
            (false, false) => 0.1,
        }
        .max(0.05);
        let base_end = self.hitstop_end() + post;
        if outcome.stepped_up[0] || outcome.stepped_up[1] {
            base_end.max(self.advance_start() + self.advance.max(0.05))
        } else {
            base_end
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Anticipation,
    Lunge,
    Hitstop,
    RecoilDeath,
    StepUp,
    Settled,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Anticipation => "Anticipation",
            Self::Lunge => "Lunge",
            Self::Hitstop => "Hitstop",
            Self::RecoilDeath => "Recoil & Death",
            Self::StepUp => "Next unit up",
            Self::Settled => "Settled",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FrontPose {
    pub distance: f32,
    pub scale: f32,
    pub stretch: Vec2,
    pub flash: f32,
    pub dissolve: f32,
    pub survive_pulse: f32,
    pub alpha: f32,
    pub stat_alpha: f32,
    pub hp_punch: f32,
    pub jitter_y: f32,
    pub visible: bool,
}

impl Default for FrontPose {
    fn default() -> Self {
        Self {
            distance: HOME,
            scale: 1.0,
            stretch: Vec2::ONE,
            flash: 0.0,
            dissolve: 0.0,
            survive_pulse: 0.0,
            alpha: 1.0,
            stat_alpha: 1.0,
            hp_punch: 0.0,
            jitter_y: 0.0,
            visible: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ReservePose {
    pub step_progress: f32,
    pub hop: f32,
    pub promoted: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ImpactFx {
    pub active: bool,
    pub flash_progress: f32,
    pub in_hitstop: bool,
    pub damage: [u16; 2],
    pub damage_progress: f32,
    pub fell: [bool; 2],
    pub weight: f32,
}

#[derive(Resource)]
pub struct Duel {
    initial: Pair,
    exchange: Option<Exchange>,
    pub played: bool,
    loop_wait: f32,
}

struct Exchange {
    outcome: Outcome,
    elapsed: f32,
    impact_fired: bool,
    death_fired: bool,
    survive_fired: bool,
    advance_fired: bool,
}

impl Default for Duel {
    fn default() -> Self {
        Self {
            initial: [Creature {
                power: 3,
                health: 3,
            }; 2],
            exchange: None,
            played: false,
            loop_wait: 0.0,
        }
    }
}

impl Duel {
    pub fn reset_preview(&mut self) {
        self.exchange = None;
        self.loop_wait = 0.0;
    }

    pub fn boosted(&self) -> bool {
        self.initial[0].health != self.initial[1].health
    }

    pub fn running(&self, tuning: &StrikeTuning) -> bool {
        self.exchange
            .as_ref()
            .is_some_and(|e| e.elapsed < tuning.end_time(&e.outcome))
    }

    pub fn phase(&self, tuning: &StrikeTuning) -> Phase {
        let Some(e) = &self.exchange else {
            return Phase::Ready;
        };
        let end = tuning.end_time(&e.outcome);
        if e.elapsed >= end {
            return Phase::Settled;
        }
        if e.elapsed < tuning.anticipation.max(0.01) {
            Phase::Anticipation
        } else if e.elapsed < tuning.contact_time() {
            Phase::Lunge
        } else if e.elapsed < tuning.hitstop_end() {
            Phase::Hitstop
        } else if (e.outcome.stepped_up[0] || e.outcome.stepped_up[1])
            && e.elapsed >= tuning.advance_start()
        {
            Phase::StepUp
        } else {
            Phase::RecoilDeath
        }
    }

    pub fn apply(
        &mut self,
        action: Action,
        counts: [usize; 2],
        tuning: &StrikeTuning,
    ) -> Option<Cue> {
        if self.running(tuning) {
            return None;
        }
        match action {
            Action::Play => return self.replay_now(counts),
            Action::Equal => self.initial = Self::default().initial,
            Action::Boost if !self.boosted() => self.initial[0].health += 1,
            Action::Swap if self.boosted() => self.initial.reverse(),
            _ => return None,
        }
        self.reset_preview();
        None
    }

    pub fn replay_now(&mut self, counts: [usize; 2]) -> Option<Cue> {
        self.played = true;
        self.loop_wait = 0.0;
        self.exchange = Some(Exchange {
            outcome: resolve(self.initial, counts),
            elapsed: 0.0,
            impact_fired: false,
            death_fired: false,
            survive_fired: false,
            advance_fired: false,
        });
        Some(Cue::Windup)
    }

    pub fn advance(&mut self, dt: f32, tuning: &StrikeTuning, counts: [usize; 2]) -> Vec<Cue> {
        let dt = dt.max(0.0);
        let mut cues = Vec::new();
        let Some(e) = &mut self.exchange else {
            return cues;
        };
        let contact = tuning.contact_time();
        let hitstop_end = tuning.hitstop_end();
        let advance_start = tuning.advance_start();
        let survive_cue_at = hitstop_end + tuning.recoil.max(0.05) * 0.62;
        let end = tuning.end_time(&e.outcome);

        if e.elapsed < end {
            e.elapsed = (e.elapsed + dt).min(end);
            if !e.impact_fired && e.elapsed >= contact {
                e.impact_fired = true;
                let any_survived = !e.outcome.fell[0] || !e.outcome.fell[1];
                cues.push(Cue::Impact {
                    survived: any_survived,
                });
            }
            if !e.death_fired
                && e.elapsed >= hitstop_end
                && (e.outcome.fell[0] || e.outcome.fell[1])
            {
                e.death_fired = true;
                cues.push(Cue::Death {
                    double: e.outcome.fell[0] && e.outcome.fell[1],
                });
            }
            let one_survivor = e.outcome.fell[0] != e.outcome.fell[1];
            if !e.survive_fired && one_survivor && e.elapsed >= survive_cue_at {
                e.survive_fired = true;
                cues.push(Cue::Survive);
            }
            if !e.advance_fired
                && (e.outcome.stepped_up[0] || e.outcome.stepped_up[1])
                && e.elapsed >= advance_start
            {
                e.advance_fired = true;
                cues.push(Cue::StepUp);
            }
            self.loop_wait = 0.0;
        } else if tuning.loop_replay {
            self.loop_wait += dt;
            if self.loop_wait >= LOOP_PAUSE
                && let Some(cue) = self.replay_now(counts)
            {
                cues.push(cue);
            }
        }
        cues
    }

    pub fn visible(&self, tuning: &StrikeTuning) -> Pair {
        match &self.exchange {
            Some(e) if e.elapsed >= tuning.contact_time() => e.outcome.after,
            _ => self.initial,
        }
    }

    pub fn title(&self, tuning: &StrikeTuning) -> String {
        match &self.exchange {
            None => String::new(),
            Some(_) if self.running(tuning) => String::new(),
            Some(e) => {
                let stepped = e.outcome.stepped_up;
                match e.outcome.after.map(|c| c.health) {
                    [0, 0] if stepped[0] && stepped[1] => "Both fall · next pair steps up".into(),
                    [0, 0] if stepped[0] || stepped[1] => {
                        "Both fall · next reserve steps up".into()
                    }
                    [0, 0] => "Both fall".into(),
                    [hp, 0] if stepped[1] => {
                        format!("Left survives on {hp} HP · next opponent steps up")
                    }
                    [hp, 0] => format!("Left survives on {hp} HP"),
                    [0, hp] if stepped[0] => {
                        format!("Right survives on {hp} HP · next opponent steps up")
                    }
                    [0, hp] => format!("Right survives on {hp} HP"),
                    _ => "Both survive".into(),
                }
            }
        }
    }

    pub fn front_pose(&self, side: usize, tuning: &StrikeTuning) -> FrontPose {
        let Some(e) = &self.exchange else {
            return FrontPose::default();
        };
        let w = tuning.weight.clamp(0.3, 2.2);
        let anti = tuning.anticipation.max(0.01);
        let lunge = tuning.lunge.max(0.01);
        let contact = anti + lunge;
        let hitstop = tuning.hitstop.max(0.0);
        let hitstop_end = contact + hitstop;
        let pullback = tuning.pullback();

        // Phase 1: Anticipation (pull back & coil)
        if e.elapsed < anti {
            let u = (e.elapsed / anti).clamp(0.0, 1.0);
            let coil = Ease::CubicOut.sample(u);
            let distance = HOME + pullback * coil;
            let squash = (0.09 + 0.08 * w).min(0.24) * coil;
            let sx = 1.0 - squash;
            let sy = 1.0 / sx;
            return FrontPose {
                distance,
                stretch: Vec2::new(sx, sy),
                ..FrontPose::default()
            };
        }

        // Phase 2: Acceleration / Lunge into exact contact
        if e.elapsed < contact {
            let u = ((e.elapsed - anti) / lunge).clamp(0.0, 1.0);
            let eased = tuning.lunge_ease.sample(u);
            let start = HOME + pullback;
            // Clamp pullback excursion from BackIn so reserves & edges always stay clear.
            let distance = (start + (1.0 - start) * eased).clamp(1.0001, HOME + 0.65);
            // Smooth transition from anticipation squash into peak lunge stretch.
            let stretch_env = (u * PI).sin();
            let stretch_amt = (0.08 + 0.08 * w).min(0.24) * stretch_env;
            let coil_rem = (1.0 - u * 2.5).max(0.0) * (0.09 + 0.08 * w).min(0.24);
            let sx = (1.0 + stretch_amt - coil_rem).clamp(0.76, 1.28);
            let sy = 1.0 / sx;
            return FrontPose {
                distance,
                stretch: Vec2::new(sx, sy),
                ..FrontPose::default()
            };
        }

        let post_t = e.elapsed - contact;
        let hp_punch = (1.0 - post_t / 0.28).clamp(0.0, 1.0);

        // Phase 3: Simultaneous Contact + Hitstop freeze frame
        if e.elapsed < hitstop_end {
            let h_u = if hitstop > 0.001 {
                ((e.elapsed - contact) / hitstop).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let impact_squash = (0.11 + 0.08 * w).min(0.25) * (1.0 - 0.35 * h_u);
            let sx = 1.0 - impact_squash;
            let sy = 1.0 / sx;
            let flash = (1.0 - 0.55 * h_u).clamp(0.0, 1.0);
            // Perpendicular micro-tremor keeps contact distance exact at 2 * radius.
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let jitter_y = (h_u * PI * 7.0).sin() * (1.0 - h_u) * 0.045 * w.min(1.8) * sign;
            return FrontPose {
                distance: 1.0,
                scale: 1.0,
                stretch: Vec2::new(sx, sy),
                flash,
                dissolve: 0.0,
                survive_pulse: 0.0,
                alpha: 1.0,
                stat_alpha: 1.0,
                hp_punch,
                jitter_y,
                visible: true,
            };
        }

        // Phase 4: Recoil (survivor) or Knockback + Dissolve (fallen)
        let after_hitstop = e.elapsed - hitstop_end;
        let fell = e.outcome.fell[side];
        let flash = (0.45 * (1.0 - after_hitstop / 0.14)).clamp(0.0, 1.0);

        if fell {
            let death_dur = tuning.death.max(0.05);
            let u = (after_hitstop / death_dur).clamp(0.0, 1.0);
            let recoil_k = tuning.recoil_ease.sample(u).clamp(0.0, 1.12);
            let knock = 1.0 + (HOME - 1.0) * (0.68 + 0.18 * w.min(1.8));
            let distance = 1.0 + (knock - 1.0) * recoil_k;
            let scale = (1.0 - 0.42 * u * u).max(0.0);
            let dissolve = Ease::QuadIn.sample(u);
            let alpha = (1.0 - Ease::CubicIn.sample(u)).clamp(0.0, 1.0);
            // Keep 0 HP readable through 30% of death, then fade out cleanly by 72%
            // before any reserve begins stepping into the front slot at 75%.
            let stat_alpha = if u < 0.30 {
                1.0
            } else {
                (1.0 - (u - 0.30) / 0.42).clamp(0.0, 1.0)
            };
            let visible = u < 0.995 && alpha > 0.005;
            let sx = (1.0 - 0.12 * u).clamp(0.82, 1.15);
            let sy = 1.0 + 0.10 * (1.0 - u);
            FrontPose {
                distance,
                scale,
                stretch: Vec2::new(sx, sy),
                flash,
                dissolve,
                survive_pulse: 0.0,
                alpha,
                stat_alpha,
                hp_punch: hp_punch * stat_alpha,
                jitter_y: 0.0,
                visible,
            }
        } else {
            let recoil_dur = tuning.recoil.max(0.05);
            let u = (after_hitstop / recoil_dur).clamp(0.0, 1.0);
            let k = tuning.recoil_ease.sample(u);
            let distance = (1.0 + (HOME - 1.0) * k).clamp(1.0, HOME + 0.35);
            // Subtle settle squash as the survivor plants back at home.
            let settle = ((u - 0.55) / 0.45).clamp(0.0, 1.0);
            let settle_wave = (settle * PI).sin() * (0.06 + 0.04 * w.min(1.8));
            let sx = 1.0 + settle_wave;
            let sy = 1.0 / sx;
            // Resilient pulse for a 1 HP survivor settling back home.
            let survive_pulse = if e.outcome.after[side].health == 1 {
                let p = ((after_hitstop - recoil_dur * 0.45) / 0.42).clamp(0.0, 1.0);
                (p * PI).sin()
            } else {
                0.0
            };
            FrontPose {
                distance,
                scale: 1.0,
                stretch: Vec2::new(sx, sy),
                flash,
                dissolve: 0.0,
                survive_pulse,
                alpha: 1.0,
                stat_alpha: 1.0,
                hp_punch,
                jitter_y: 0.0,
                visible: true,
            }
        }
    }

    pub fn reserve_pose(&self, side: usize, tuning: &StrikeTuning) -> ReservePose {
        let Some(e) = &self.exchange else {
            return ReservePose::default();
        };
        if !e.outcome.stepped_up[side] {
            return ReservePose::default();
        }
        let start = tuning.advance_start();
        if e.elapsed < start {
            return ReservePose::default();
        }
        let dur = tuning.advance.max(0.05);
        let u = ((e.elapsed - start) / dur).clamp(0.0, 1.0);
        let step_progress = tuning.advance_ease.sample(u);
        let hop = (u * PI).sin();
        ReservePose {
            step_progress,
            hop,
            promoted: u >= 0.5,
        }
    }

    pub fn impact_fx(&self, tuning: &StrikeTuning) -> ImpactFx {
        let Some(e) = &self.exchange else {
            return ImpactFx::default();
        };
        let contact = tuning.contact_time();
        if e.elapsed < contact {
            return ImpactFx::default();
        }
        let since = e.elapsed - contact;
        let flash_dur = tuning.hitstop.max(0.0) + 0.22;
        let dmg_dur = 0.46;
        ImpactFx {
            active: since < flash_dur.max(dmg_dur),
            flash_progress: (since / flash_dur).clamp(0.0, 1.0),
            in_hitstop: e.elapsed < tuning.hitstop_end(),
            damage: e.outcome.damage,
            damage_progress: (since / dmg_dur).clamp(0.0, 1.0),
            fell: e.outcome.fell,
            weight: tuning.weight.clamp(0.3, 2.2),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_stats_update_at_contact_and_replay_starts_fresh() {
        let tuning = StrikeTuning::default();
        let mut duel = Duel::default();
        assert_eq!(duel.apply(Action::Play, [1, 1], &tuning), Some(Cue::Windup));
        let half = tuning.contact_time() * 0.5;
        duel.advance(half, &tuning, [1, 1]);
        assert_eq!(duel.visible(&tuning), duel.initial);
        duel.apply(Action::Boost, [1, 1], &tuning);
        assert!(!duel.boosted());
        let cues = duel.advance(tuning.contact_time() - half + 0.001, &tuning, [1, 1]);
        assert!(cues.contains(&Cue::Impact { survived: false }));
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 0]);
        duel.advance(tuning.hitstop * 0.5, &tuning, [1, 1]);
        for side in 0..2 {
            let pose = duel.front_pose(side, &tuning);
            assert_eq!(pose.distance, 1.0);
            assert_eq!(pose.scale, 1.0);
            assert!(pose.flash > 0.0);
        }
        duel.advance(5.0, &tuning, [1, 1]);
        assert!(!duel.running(&tuning));
        duel.apply(Action::Play, [1, 1], &tuning);
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [3, 3]);
    }

    #[test]
    fn skipping_contact_frames_and_swapping_sides() {
        let tuning = StrikeTuning::default();
        let mut duel = Duel::default();
        duel.apply(Action::Boost, [1, 1], &tuning);
        for expected in [[1, 0], [0, 1]] {
            duel.apply(Action::Play, [1, 1], &tuning);
            duel.advance(10.0, &tuning, [1, 1]);
            assert_eq!(duel.visible(&tuning).map(|c| c.health), expected);
            duel.apply(Action::Swap, [1, 1], &tuning);
        }
        duel.apply(Action::Equal, [1, 1], &tuning);
        assert_eq!(duel.visible(&tuning), Duel::default().initial);
    }

    #[test]
    fn outcome_is_deterministic_across_frame_rates_and_live_tuning_changes() {
        for boost in [false, true] {
            let expected = if boost { [1, 0] } else { [0, 0] };
            for dt in [1.0 / 240.0, 1.0 / 60.0, 1.0 / 12.0, 10.0] {
                for preset in StrikePreset::ALL {
                    let mut tuning = StrikeTuning::from_preset(preset);
                    let mut duel = Duel::default();
                    if boost {
                        duel.apply(Action::Boost, [2, 4], &tuning);
                    }
                    duel.apply(Action::Play, [2, 4], &tuning);
                    let mut t = 0.0;
                    while duel.running(&tuning) && t < 15.0 {
                        // Mutate timing, weight, and easing live mid-strike.
                        if t > 0.25 {
                            tuning.weight = 1.9;
                            tuning.hitstop = 0.22;
                            tuning.recoil_ease = Ease::BackOut;
                        }
                        duel.advance(dt, &tuning, [2, 4]);
                        t += dt;
                    }
                    assert_eq!(duel.visible(&tuning).map(|c| c.health), expected);
                }
            }
        }
    }

    #[test]
    fn reserve_steps_up_only_for_fallen_sides_and_emits_audio_cues() {
        let tuning = StrikeTuning::default();
        // 1 HP survivor on left vs fallen right in 2v4 -> only right steps up.
        let mut duel = Duel::default();
        duel.apply(Action::Boost, [2, 4], &tuning);
        let mut cues = vec![];
        if let Some(c) = duel.apply(Action::Play, [2, 4], &tuning) {
            cues.push(c);
        }
        for _ in 0..200 {
            cues.extend(duel.advance(0.01, &tuning, [2, 4]));
        }
        assert!(cues.contains(&Cue::Windup));
        assert!(cues.contains(&Cue::Impact { survived: true }));
        assert!(cues.contains(&Cue::Death { double: false }));
        assert!(cues.contains(&Cue::Survive));
        assert!(cues.contains(&Cue::StepUp));
        assert_eq!(duel.reserve_pose(0, &tuning).step_progress, 0.0);
        assert!((duel.reserve_pose(1, &tuning).step_progress - 1.0).abs() < 0.001);
        assert!(duel.front_pose(0, &tuning).visible);
        assert!(!duel.front_pose(1, &tuning).visible);

        // Equal 3/3 vs 3/3 in 2v4 -> both fall and both sides step up.
        let mut eq = Duel::default();
        let mut eq_cues = vec![];
        if let Some(c) = eq.apply(Action::Play, [2, 4], &tuning) {
            eq_cues.push(c);
        }
        for _ in 0..200 {
            eq_cues.extend(eq.advance(0.01, &tuning, [2, 4]));
        }
        assert!(eq_cues.contains(&Cue::Death { double: true }));
        assert!(eq_cues.contains(&Cue::StepUp));
        assert!(!eq_cues.contains(&Cue::Survive));
        assert!((eq.reserve_pose(0, &tuning).step_progress - 1.0).abs() < 0.001);
        assert!((eq.reserve_pose(1, &tuning).step_progress - 1.0).abs() < 0.001);
    }

    #[test]
    fn every_easing_starts_at_zero_and_ends_at_one() {
        for ease in [
            Ease::Linear,
            Ease::QuadIn,
            Ease::CubicIn,
            Ease::ExpoIn,
            Ease::BackIn,
            Ease::QuadOut,
            Ease::CubicOut,
            Ease::ExpoOut,
            Ease::BackOut,
            Ease::CubicInOut,
        ] {
            assert_eq!(ease.sample(0.0), 0.0, "{ease:?}");
            assert_eq!(ease.sample(1.0), 1.0, "{ease:?}");
            for i in 1..100 {
                let v = ease.sample(i as f32 / 100.0);
                assert!(v.is_finite());
            }
        }
    }
}
