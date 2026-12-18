#[cfg(test)]
use crate::duel::battle;
use crate::{
    audio::Cue,
    duel::{Creature, Outcome, Pair, Round, Teams, opening},
};
use arena::tier_one::{self, Board, Effect, Slot, Wave};
use bevy::prelude::*;
use std::f32::consts::PI;

pub const HOME: f32 = 2.15;
const LOOP_PAUSE: f32 = 1.6;
const INTERVAL: f32 = 0.42;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
pub enum Action {
    Equal,
    Boost,
    Swap,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

pub const LUNGE_EASES: [Ease; 6] = [
    Ease::QuartOut,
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

pub const ADVANCE_EASES: [Ease; 4] = [
    Ease::QuartOut,
    Ease::QuadOut,
    Ease::CubicInOut,
    Ease::BackOut,
];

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
            Self::QuartOut => 1. - (1. - t).powi(4),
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
    Original,
    Crisp,
    Heavy,
    Snappy,
}

impl StrikePreset {
    pub const ALL: [Self; 4] = [Self::Original, Self::Crisp, Self::Heavy, Self::Snappy];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "2024",
            Self::Crisp => "Crisp",
            Self::Heavy => "Heavy",
            Self::Snappy => "Snappy",
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    #[serde(skip)]
    pub open: bool,
}

impl Default for StrikeTuning {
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
            muted: false,
            volume: 0.75,
            loop_replay: true,
            open: false,
        }
    }
}

impl StrikeTuning {
    pub fn from_preset(preset: StrikePreset) -> Self {
        match preset {
            StrikePreset::Original => Self {
                anticipation: 0.,
                lunge: 0.2,
                lunge_ease: Ease::QuartOut,
                advance: 0.2,
                advance_ease: Ease::QuartOut,
                ..Self::default()
            },
            StrikePreset::Crisp => Self {
                weight: 1.0,
                anticipation: 0.22,
                lunge: 0.12,
                hitstop: 0.12,
                recoil: 0.32,
                death: 0.40,
                advance: 0.30,
                lunge_ease: Ease::ExpoIn,
                recoil_ease: Ease::ExpoOut,
                advance_ease: Ease::CubicInOut,
                loop_replay: false,
                muted: false,
                volume: 0.75,
                open: false,
            },
            StrikePreset::Heavy => Self {
                weight: 1.85,
                anticipation: 0.38,
                lunge: 0.18,
                hitstop: 0.19,
                recoil: 0.48,
                death: 0.56,
                advance: 0.44,
                lunge_ease: Ease::BackIn,
                recoil_ease: Ease::CubicOut,
                advance_ease: Ease::CubicInOut,
                loop_replay: false,
                muted: false,
                volume: 0.75,
                open: false,
            },
            StrikePreset::Snappy => Self {
                weight: 0.60,
                anticipation: 0.10,
                lunge: 0.08,
                hitstop: 0.06,
                recoil: 0.20,
                death: 0.26,
                advance: 0.22,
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
        self.apply_strike(Self::from_preset(preset));
    }

    pub fn apply_strike(&mut self, target: Self) {
        *self = Self {
            muted: self.muted,
            volume: self.volume,
            loop_replay: self.loop_replay,
            open: self.open,
            ..target
        };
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
        self.anticipation + self.lunge.max(0.01)
    }

    pub fn hitstop_end(&self) -> f32 {
        self.contact_time() + self.hitstop.max(0.0)
    }

    pub fn pullback(&self) -> f32 {
        (0.42 + 0.16 * self.weight.clamp(0.3, 2.2)).min(0.72)
    }

    fn post_duration(&self, outcome: &Outcome) -> f32 {
        let any_fell = outcome.fell[0] || outcome.fell[1];
        let any_survived = !outcome.fell[0] || !outcome.fell[1];
        match (any_survived, any_fell) {
            (true, true) => self.recoil.max(self.death),
            (false, true) => self.death,
            (true, false) => self.recoil,
            (false, false) => 0.1,
        }
        .max(0.05)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Anticipation,
    Lunge,
    Hitstop,
    Reactions,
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
            Self::Reactions => "Reactions",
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
    pub rotation: f32,
    pub lunge_trail: f32,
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
            rotation: 0.0,
            lunge_trail: 0.0,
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
    #[cfg(test)]
    pub fell: [bool; 2],
    pub weight: f32,
    pub shake_y: f32,
}

#[derive(Resource)]
pub struct Duel {
    pub teams: Teams,
    pub seed: u32,
    rounds: Vec<Round>,
    index: usize,
    exchange: Option<Exchange>,
    pub played: bool,
    pub paused: bool,
    pub speed: f32,
    wait: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Anticipation,
    Lunge,
    Hitstop,
    Reactions,
    Post,
    Settled,
}

const REACTION_DISTANCE: f32 = 1.46;
// Relative to the impact, negative age means the caster is announcing the ability.
pub const CAST_LEAD: f32 = 0.30;
pub const WAVE_SECONDS: f32 = CAST_LEAD + 0.85;

fn reaction_time(round: &Round) -> f32 {
    round.waves.len() as f32 * WAVE_SECONDS
}

struct Exchange {
    struck_down: [bool; 2],
    reaction_time: f32,
    outcome: Outcome,
    stage: Stage,
    stage_u: f32,
    recoil_u: f32,
    death_u: f32,
    advance_u: f32,
    flash_u: f32,
    ring_u: f32,
    dmg_u: f32,
    hp_punch_u: f32,
}

// Store phase and fraction so live timing edits never put the clock back
// before contact. Seeking and normal play sample the very same pose.
impl StrikeTuning {
    fn duration(&self, outcome: &Outcome) -> f32 {
        self.hitstop_end() + self.post_length(outcome)
    }

    fn post_length(&self, outcome: &Outcome) -> f32 {
        let duration = self.post_duration(outcome);
        if outcome.stepped_up.contains(&true) {
            duration.max(self.death * 0.75 + self.advance)
        } else {
            duration
        }
    }
}

impl Exchange {
    fn elapsed(&self, t: &StrikeTuning) -> f32 {
        match self.stage {
            Stage::Anticipation => self.stage_u * t.anticipation,
            Stage::Lunge => t.anticipation + self.stage_u * t.lunge,
            Stage::Hitstop => t.contact_time() + self.stage_u * t.hitstop,
            Stage::Reactions => t.hitstop_end() + self.stage_u * self.reaction_time,
            Stage::Post => {
                // A preset can change the relative lengths of overlapping
                // recoil, dissolve and promotion. Never retreat a channel
                // that has already played (or fire its support cue twice).
                let mut post = self.stage_u * t.post_length(&self.outcome);
                if self.outcome.fell.contains(&false) {
                    post = post.max(self.recoil_u * t.recoil);
                }
                if self.outcome.fell.contains(&true) {
                    post = post.max(self.death_u * t.death);
                }
                if self.outcome.stepped_up.contains(&true) && self.death_u >= 0.75 {
                    post = post.max(0.75 * t.death + self.advance_u * t.advance);
                }
                t.hitstop_end() + self.reaction_time + post
            }
            Stage::Settled => t.duration(&self.outcome) + self.reaction_time,
        }
    }

    fn sample(round: &Round, time: f32, t: &StrikeTuning) -> Self {
        let outcome = round.outcome;
        let reaction_time = reaction_time(round);
        let since_hit = time - t.contact_time();
        let since_stop = time - t.hitstop_end();
        let post = since_stop - reaction_time;
        let post_dur = t.post_duration(&outcome);
        let total_post = t.hitstop + post_dur;
        let progress = |elapsed: f32, length: f32| (elapsed / length).clamp(0., 1.);
        let (stage, stage_u) = if time < t.anticipation {
            (Stage::Anticipation, time / t.anticipation)
        } else if since_hit < 0. {
            (Stage::Lunge, (time - t.anticipation) / t.lunge)
        } else if since_stop < 0. {
            (Stage::Hitstop, since_hit / t.hitstop)
        } else if post < 0. {
            (Stage::Reactions, since_stop / reaction_time)
        } else if time < t.duration(&outcome) + reaction_time {
            (Stage::Post, post / t.post_length(&outcome))
        } else {
            (Stage::Settled, 1.)
        };
        Self {
            struck_down: [0, 1].map(|s| round.struck[s][round.front[s]].stats().health == 0),
            reaction_time,
            outcome,
            stage,
            stage_u,
            recoil_u: progress(post, t.recoil),
            death_u: progress(post, t.death),
            advance_u: progress(post - 0.75 * t.death, t.advance),
            flash_u: progress(post, 0.14_f32.min(post_dur * 0.50).max(0.02)),
            ring_u: progress(
                since_hit,
                (t.hitstop + 0.22).min(total_post * 0.90).max(0.04),
            ),
            dmg_u: progress(since_hit, 0.44_f32.min(total_post * 0.88).max(0.04)),
            hp_punch_u: progress(since_hit, 0.26_f32.min(total_post * 0.72).max(0.04)),
        }
    }

    fn contacted(&self) -> bool {
        matches!(
            self.stage,
            Stage::Hitstop | Stage::Reactions | Stage::Post | Stage::Settled
        )
    }

    fn cues_since(&self, prev: &Self, cues: &mut Vec<Cue>, round: &Round, t: &StrikeTuning) {
        let fell = self.outcome.fell;
        if self.contacted() && !prev.contacted() {
            cues.push(Cue::Impact {
                survived: self.struck_down.contains(&false),
            });
            if t.anticipation == 0. && self.outcome.damage != [0, 0] {
                cues.push(Cue::Pain);
            }
        }
        // One voice per kind per wave. Seeking never traverses these edges.
        let range = prev.elapsed(t)..self.elapsed(t);
        for (i, wave) in round.waves.iter().enumerate() {
            let at = t.hitstop_end() + i as f32 * WAVE_SECONDS + CAST_LEAD;
            if range.start < at && at <= range.end {
                if wave
                    .reactions
                    .iter()
                    .any(|r| round.wave_damage(i, r.target) > 0)
                {
                    cues.push(Cue::Pain);
                }
                if wave
                    .reactions
                    .iter()
                    .any(|r| !matches!(r.effect, Effect::MagicMissile(_)))
                {
                    cues.push(Cue::Status);
                }
            }
        }
        if matches!(self.stage, Stage::Post | Stage::Settled)
            && !matches!(prev.stage, Stage::Post | Stage::Settled)
            && fell.contains(&true)
        {
            cues.push(Cue::Death {
                double: fell == [true, true],
            });
        }
        if fell[0] != fell[1] && prev.recoil_u < 0.62 && self.recoil_u >= 0.62 {
            cues.push(Cue::Survive);
        }
        if self.outcome.stepped_up.contains(&true) && prev.death_u < 0.75 && self.death_u >= 0.75 {
            cues.push(Cue::StepUp);
        }
    }
}

impl Default for Duel {
    fn default() -> Self {
        Self {
            teams: opening(),
            seed: 0,
            rounds: Vec::new(),
            index: 0,
            exchange: None,
            played: false,
            paused: false,
            speed: 1.,
            wait: 0.,
        }
    }
}

impl Duel {
    pub fn reset_preview(&mut self) {
        self.exchange = None;
        self.rounds.clear();
        self.index = 0;
        self.wait = 0.;
        self.paused = false;
    }

    pub fn front(&self, side: usize) -> usize {
        self.rounds
            .get(self.index)
            .map_or(0, |round| round.front[side])
    }

    pub fn running(&self, _tuning: &StrikeTuning) -> bool {
        self.exchange
            .as_ref()
            .is_some_and(|e| self.index + 1 < self.rounds.len() || e.stage != Stage::Settled)
    }

    pub fn active(&self, tuning: &StrikeTuning) -> bool {
        self.exchange.is_some() && (self.running(tuning) || tuning.loop_replay)
    }

    pub fn phase(&self, _tuning: &StrikeTuning) -> Phase {
        let Some(e) = &self.exchange else {
            return Phase::Ready;
        };
        match e.stage {
            Stage::Anticipation => Phase::Anticipation,
            Stage::Lunge => Phase::Lunge,
            Stage::Hitstop => Phase::Hitstop,
            Stage::Reactions => Phase::Reactions,
            Stage::Post => {
                if (e.outcome.stepped_up[0] || e.outcome.stepped_up[1]) && e.death_u >= 0.75 {
                    Phase::StepUp
                } else {
                    Phase::RecoilDeath
                }
            }
            Stage::Settled => Phase::Settled,
        }
    }

    pub fn apply(
        &mut self,
        action: Action,
        counts: [usize; 2],
        tuning: &StrikeTuning,
    ) -> Option<Cue> {
        if self.running(tuning) && action != Action::Play {
            return None;
        }
        match action {
            Action::Play => return self.replay_now(counts),
            Action::Equal | Action::Boost => {
                for side in 0..2 {
                    self.teams[side][0].stats = Creature {
                        power: 3,
                        health: if action == Action::Boost && side == 0 {
                            4
                        } else {
                            3
                        },
                    };
                }
            }
            Action::Swap => {
                let [left, right] = &mut self.teams;
                std::mem::swap(&mut left[0].stats, &mut right[0].stats);
            }
        }
        self.reset_preview();
        None
    }

    fn prepare(&mut self, counts: [usize; 2]) {
        self.played = true;
        self.rounds = tier_one::simulate(&self.teams, counts, self.seed);
        self.index = 0;
        self.wait = 0.;
    }

    pub fn replay_now(&mut self, counts: [usize; 2]) -> Option<Cue> {
        self.prepare(counts);
        self.paused = false;
        self.exchange = Some(Exchange::sample(
            &self.rounds[0],
            0.,
            &StrikeTuning::default(),
        ));
        Some(Cue::Windup)
    }

    pub fn advance(&mut self, dt: f32, t: &StrikeTuning, counts: [usize; 2]) -> Vec<Cue> {
        let mut cues = Vec::new();
        if self.paused || self.exchange.is_none() {
            return cues;
        }
        if !self.running(t) {
            // Hold the verdict in wall time, even at double speed.
            if t.loop_replay {
                self.wait += dt;
                if self.wait >= LOOP_PAUSE {
                    cues.extend(self.replay_now(counts));
                }
            } else {
                self.wait = 0.;
            }
            return cues;
        }
        let mut remaining = dt * self.speed;
        // Repeated subtraction can leave playback just shy of the verdict
        // when advancing to the exact end of the displayed timeline.
        let (position, total) = self.position(t);
        let reaches_end = remaining >= total - position;
        while remaining > 0. {
            let prev = self.exchange.as_ref().unwrap();
            let duration = t.duration(&prev.outcome) + prev.reaction_time;
            let elapsed = if reaches_end && self.index + 1 == self.rounds.len() {
                duration
            } else {
                prev.elapsed(t) + remaining
            };
            let next = Exchange::sample(&self.rounds[self.index], elapsed, t);
            next.cues_since(prev, &mut cues, &self.rounds[self.index], t);
            self.exchange = Some(next);
            if elapsed < duration || self.index + 1 == self.rounds.len() {
                break;
            }
            self.wait += elapsed - duration;
            if self.wait < INTERVAL {
                break;
            }
            remaining = self.wait - INTERVAL;
            self.wait = 0.;
            self.index += 1;
            self.exchange = Some(Exchange::sample(&self.rounds[self.index], 0., t));
            cues.push(Cue::Windup);
        }
        cues
    }

    pub fn position(&self, t: &StrikeTuning) -> (f32, f32) {
        let mut time = 0.;
        let mut total = 0.;
        for (i, round) in self.rounds.iter().enumerate() {
            if i == self.index
                && let Some(exchange) = &self.exchange
            {
                time = total + exchange.elapsed(t);
                if i + 1 < self.rounds.len() {
                    time += self.wait;
                }
            }
            total += t.duration(&round.outcome) + reaction_time(round);
            if i + 1 < self.rounds.len() {
                total += INTERVAL;
            }
        }
        (time, total)
    }

    pub fn seek(&mut self, fraction: f32, t: &StrikeTuning, counts: [usize; 2]) {
        if self.rounds.is_empty() {
            self.prepare(counts);
        }
        self.paused = true;
        // A single ulp at contact changes HP. Use the displayed length and
        // subtract each duration then its interval in advance() order.
        let (_, total) = self.position(t);
        let mut time = fraction.clamp(0., 1.) * total;
        for (i, round) in self.rounds.iter().enumerate() {
            let duration = t.duration(&round.outcome) + reaction_time(round);
            let last = i + 1 == self.rounds.len();
            let after = time - duration;
            if last || after < INTERVAL {
                self.index = i;
                self.wait = if last { 0. } else { after.max(0.) };
                if last && fraction >= 1. {
                    time = duration;
                }
                self.exchange = Some(Exchange::sample(round, time, t));
                break;
            }
            time = after - INTERVAL;
        }
    }

    pub fn wave(&self) -> Option<(usize, &Wave, f32)> {
        let e = self
            .exchange
            .as_ref()
            .filter(|e| e.stage == Stage::Reactions)?;
        let waves = &self.rounds[self.index].waves;
        let elapsed = e.stage_u * e.reaction_time;
        let i = ((elapsed / WAVE_SECONDS) as usize).min(waves.len() - 1);
        Some((i, &waves[i], elapsed - i as f32 * WAVE_SECONDS - CAST_LEAD))
    }

    pub fn recent_waves(&self, t: &StrikeTuning) -> impl Iterator<Item = (usize, &Wave, f32)> {
        self.exchange
            .iter()
            .filter(|e| matches!(e.stage, Stage::Reactions | Stage::Post))
            .flat_map(move |e| {
                let elapsed = e.elapsed(t) - t.hitstop_end();
                self.rounds[self.index]
                    .waves
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(move |(i, w)| {
                        let age = elapsed - i as f32 * WAVE_SECONDS;
                        (age >= 0. && age < 2. * WAVE_SECONDS).then_some((i, w, age - CAST_LEAD))
                    })
            })
    }

    pub fn wave_damage(&self, i: usize, target: Slot) -> u16 {
        self.rounds[self.index].wave_damage(i, target)
    }

    pub fn strike_fx(&self, t: &StrikeTuning) -> Option<(f32, [u16; 2])> {
        let e = self
            .exchange
            .as_ref()
            .filter(|e| e.contacted() && e.stage != Stage::Settled)?;
        Some(((e.elapsed(t) - t.contact_time()).max(0.), e.outcome.damage))
    }

    fn snapshot(&self) -> Option<&Board> {
        let e = self.exchange.as_ref()?;
        let r = &self.rounds[self.index];
        Some(match e.stage {
            Stage::Anticipation | Stage::Lunge => &r.before,
            Stage::Hitstop => &r.struck,
            Stage::Reactions => {
                let (i, wave, age) = self.wave()?;
                if age >= 0. {
                    &wave.after
                } else if i == 0 {
                    &r.struck
                } else {
                    &r.waves[i - 1].after
                }
            }
            Stage::Post | Stage::Settled => r.after(),
        })
    }

    // Keep the defeated front for its dissolve. A reserve that dies in a
    // wave retains its space until every reaction in the exchange settles.
    pub fn slots(&self, side: usize, count: usize) -> impl Iterator<Item = usize> + '_ {
        let front = self.front(side);
        (front..count).filter(move |&i| {
            let Some(e) = &self.exchange else { return true };
            let r = &self.rounds[self.index];
            let board = if matches!(e.stage, Stage::Post | Stage::Settled) {
                r.after()
            } else {
                &r.before
            };
            i == front || board[side][i].stats().health > 0
        })
    }

    pub fn state(&self, side: usize, index: usize) -> Option<tier_one::State> {
        self.snapshot().map(|b| b[side][index])
    }

    pub fn visible(&self, _tuning: &StrikeTuning) -> Pair {
        [0, 1].map(|s| {
            self.state(s, self.front(s))
                .map_or(self.teams[s][0].stats, |u| u.stats())
        })
    }

    fn label(&self, Slot(s, i): Slot) -> String {
        let name = self.teams[s][i].hero.map_or("Plain", |h| h.name);
        format!("{}{} {name}", ["L", "R"][s], i + 1)
    }

    pub fn reaction_detail(&self, unit: Slot) -> Option<String> {
        let (_, wave, _) = self.wave()?;
        let mut lines = vec![];
        for r in &wave.reactions {
            if unit != r.owner && unit != r.target {
                continue;
            }
            let target = if r.owner == r.target {
                "Self".to_string()
            } else {
                self.label(r.target)
            };
            lines.push(format!(
                "{}  ·  {} on {}",
                self.label(r.owner),
                r.effect,
                target
            ));
        }
        if lines.is_empty() {
            return None;
        }
        if wave.shared_kill {
            lines.push("Shared kill · no single Caster".into());
        }
        Some(lines.join("\n"))
    }

    pub fn title(&self, _tuning: &StrikeTuning) -> String {
        let Some(e) = self.exchange.as_ref().filter(|e| e.stage == Stage::Settled) else {
            return String::new();
        };
        if self.rounds[self.index].stalled {
            return "Battle stopped · no winner".into();
        }
        match e.outcome.after.map(|c| c.health) {
            [0, 0] if self.index + 1 < self.rounds.len() => String::new(),
            [0, 0] if e.outcome.stepped_up[0] => "Left wins".into(),
            [0, 0] if e.outcome.stepped_up[1] => "Right wins".into(),
            [0, 0] => "Both fall · Draw".into(),
            [hp, 0] => format!("Left survives on {hp} HP"),
            [0, hp] => format!("Right survives on {hp} HP"),
            _ => String::new(),
        }
    }

    pub fn front_pose(&self, side: usize, tuning: &StrikeTuning) -> FrontPose {
        let Some(e) = &self.exchange else {
            return FrontPose::default();
        };
        let w = tuning.weight.clamp(0.3, 2.2);
        let pullback = tuning.pullback();
        let facing = if side == 0 { 1.0 } else { -1.0 };

        match e.stage {
            Stage::Lunge if tuning.anticipation == 0. => FrontPose {
                distance: HOME + (1. - HOME) * tuning.lunge_ease.sample(e.stage_u),
                ..Default::default()
            },
            Stage::Hitstop if tuning.anticipation == 0. => FrontPose {
                distance: 1.,
                hp_punch: 1. - e.hp_punch_u,
                ..Default::default()
            },
            Stage::Anticipation => {
                let u = e.stage_u.clamp(0.0, 1.0);
                let coil = Ease::CubicOut.sample(u);
                let distance = HOME + pullback * coil;
                let squash = (0.14 + 0.09 * w).min(0.28) * coil;
                let sx = 1.0 - squash;
                let sy = 1.0 / sx;
                let rotation = -facing * (0.13 + 0.06 * w).min(0.24) * coil;
                FrontPose {
                    distance,
                    scale: 1.0 + 0.05 * coil,
                    stretch: Vec2::new(sx, sy),
                    rotation,
                    ..FrontPose::default()
                }
            }
            Stage::Lunge => {
                let u = e.stage_u.clamp(0.0, 1.0);
                let eased = tuning.lunge_ease.sample(u);
                let start = HOME + pullback;
                // Clamp pullback excursion from BackIn so reserves & edges always stay clear.
                let distance = (start + (1.0 - start) * eased).clamp(1.0001, HOME + 0.78);
                let stretch_env = (u * PI).sin();
                let stretch_amt = (0.15 + 0.09 * w).min(0.30) * stretch_env;
                let coil_rem = (1.0 - u * 2.8).max(0.0) * (0.14 + 0.09 * w).min(0.28);
                let sx = (1.0 + stretch_amt - coil_rem).clamp(0.72, 1.34);
                let sy = 1.0 / sx;
                let rotation = facing * (0.11 * stretch_env - 0.14 * (1.0 - u * 2.5).max(0.0));
                let lunge_trail = ((u - 0.28) / 0.72).clamp(0.0, 1.0);
                FrontPose {
                    distance,
                    stretch: Vec2::new(sx, sy),
                    rotation,
                    lunge_trail,
                    ..FrontPose::default()
                }
            }
            Stage::Reactions => FrontPose {
                // Separate the two inside stat badges while reactions are visible.
                distance: 1.
                    + (REACTION_DISTANCE - 1.)
                        * Ease::CubicOut.sample((e.stage_u * e.reaction_time / 0.12).min(1.)),
                ..FrontPose::default()
            },
            Stage::Hitstop => {
                let h_u = e.stage_u.clamp(0.0, 1.0);
                let impact_squash = (0.19 + 0.09 * w).min(0.33) * (1.0 - 0.25 * h_u);
                let sx = 1.0 - impact_squash;
                let sy = 1.0 / sx;
                let flash = (1.0 - 0.45 * h_u).clamp(0.0, 1.0);
                let jitter_y =
                    (h_u * PI * 9.0).sin() * (1.0 - 0.6 * h_u) * 0.065 * w.min(1.9) * facing;
                FrontPose {
                    distance: 1.0,
                    scale: 1.0,
                    stretch: Vec2::new(sx, sy),
                    rotation: 0.0,
                    lunge_trail: 0.0,
                    flash,
                    dissolve: 0.0,
                    survive_pulse: 0.0,
                    alpha: 1.0,
                    stat_alpha: 1.0,
                    hp_punch: (1.0 - e.hp_punch_u).clamp(0.0, 1.0),
                    jitter_y,
                    visible: true,
                }
            }
            Stage::Post => {
                let start = if e.reaction_time > 0. {
                    REACTION_DISTANCE
                } else {
                    1.
                };
                let fell = e.outcome.fell[side];
                let flash = if e.reaction_time > 0. || tuning.anticipation == 0. {
                    0.
                } else {
                    (0.52 * (1.0 - e.flash_u)).clamp(0.0, 1.0)
                };
                let hp_punch = (1.0 - e.hp_punch_u).clamp(0.0, 1.0);
                if fell {
                    let mut pose =
                        crate::animation::death(e.death_u, start, facing, w, tuning.recoil_ease);
                    pose.flash = flash;
                    pose.hp_punch = hp_punch * pose.stat_alpha;
                    pose
                } else {
                    let u = e.recoil_u.clamp(0.0, 1.0);
                    let k = tuning.recoil_ease.sample(u);
                    // Distinct snap-back recoil kick past HOME before planting firmly at rest.
                    let kick = (0.14 + 0.10 * w).min(0.32) * (u * PI).sin() * (1.0 - u);
                    let distance = (start + (HOME - start) * k + kick).clamp(1.0, HOME + 0.40);
                    let launch_stretch = (1.0 - u * 3.0).max(0.0) * (0.14 + 0.06 * w).min(0.24);
                    let settle = ((u - 0.50) / 0.50).clamp(0.0, 1.0);
                    let settle_wave = (settle * PI).sin() * (0.09 + 0.05 * w.min(1.85));
                    let sx = (1.0 + settle_wave - launch_stretch).clamp(0.76, 1.24);
                    let sy = 1.0 / sx;
                    let rotation = -facing * 0.12 * (u * PI).sin() * (1.0 - u);
                    // Smooth 1 HP resilience pulse that always finishes to 0.0 at recoil_u == 1.0.
                    let survive_pulse = if e.outcome.after[side].health == 1 && u < 1.0 {
                        let p = ((u - 0.38) / 0.62).clamp(0.0, 1.0);
                        (p * PI).sin()
                    } else {
                        0.0
                    };
                    FrontPose {
                        distance,
                        scale: 1.0,
                        stretch: Vec2::new(sx, sy),
                        rotation,
                        lunge_trail: 0.0,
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
            Stage::Settled => {
                if e.outcome.fell[side] {
                    FrontPose {
                        distance: HOME,
                        scale: 0.0,
                        stretch: Vec2::ONE,
                        rotation: 0.0,
                        lunge_trail: 0.0,
                        flash: 0.0,
                        dissolve: 1.0,
                        survive_pulse: 0.0,
                        alpha: 0.0,
                        stat_alpha: 0.0,
                        hp_punch: 0.0,
                        jitter_y: 0.0,
                        visible: false,
                    }
                } else {
                    FrontPose::default()
                }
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
        match e.stage {
            Stage::Settled => ReservePose {
                step_progress: 1.0,
                hop: 0.0,
                promoted: true,
            },
            Stage::Post if e.death_u >= 0.75 => {
                let u = e.advance_u.clamp(0.0, 1.0);
                ReservePose {
                    step_progress: tuning.advance_ease.sample(u),
                    hop: (u * PI).sin(),
                    promoted: u >= 0.5,
                }
            }
            _ => ReservePose::default(),
        }
    }

    pub fn impact_fx(&self, tuning: &StrikeTuning) -> ImpactFx {
        let Some(e) = &self.exchange else {
            return ImpactFx::default();
        };
        let w = tuning.weight.clamp(0.3, 2.2);
        let shake_y = |u: f32| {
            let decay = (1.0 - (u * 1.45).min(1.0)).powi(2);
            (u * PI * 11.0).sin() * decay * (2.6 + 2.4 * w)
        };
        match e.stage {
            Stage::Hitstop => ImpactFx {
                active: true,
                flash_progress: e.ring_u,
                in_hitstop: true,
                #[cfg(test)]
                fell: e.struck_down,
                weight: w,
                shake_y: shake_y(e.ring_u),
            },
            Stage::Post if e.ring_u < 1.0 || e.dmg_u < 1.0 => ImpactFx {
                active: true,
                flash_progress: e.ring_u,
                in_hitstop: false,
                #[cfg(test)]
                fell: e.struck_down,
                weight: w,
                shake_y: shake_y(e.ring_u),
            },
            _ => ImpactFx::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::CAPACITY;

    #[test]
    fn opening_and_reset_match_the_accepted_strike() {
        let mut t = StrikeTuning::default();
        assert_eq!(
            [
                t.weight,
                t.anticipation,
                t.lunge,
                t.hitstop,
                t.recoil,
                t.death,
                t.advance,
                t.volume
            ],
            [1.45, 0.30, 0.12, 0.20, 0.10, 0.50, 0.10, 0.75]
        );
        assert_eq!(
            [t.lunge_ease, t.recoil_ease, t.advance_ease],
            [Ease::ExpoIn, Ease::ExpoOut, Ease::CubicInOut]
        );
        assert!(t.loop_replay && !t.muted);
        let mut duel = Duel::default();
        assert!(duel.advance(12., &t, [1, 1]).is_empty());
        assert_eq!(duel.phase(&t), Phase::Ready);
        t.muted = true;
        t.volume = 0.25;
        t.loop_replay = false;
        t.open = true;
        let expected = t;
        t.apply_preset(StrikePreset::Heavy);
        t.apply_strike(StrikeTuning::default());
        assert_eq!(t, expected);
    }

    #[test]
    fn seek_matches_direct_playback_at_first_contact_in_one_vs_three() {
        let t = StrikeTuning::default();
        let counts = [1, 3];
        let mut d = Duel::default();
        d.teams[0][0].stats.power = 9;
        d.teams[0][0].stats.health = 9;
        d.replay_now(counts);
        let length = d.position(&t).1;
        d.advance(0.1 * length, &t, counts);
        let phase = d.phase(&t);
        let before = d.visible(&t);
        assert_eq!(before.map(|c| c.health), [9, 3]);

        d.reset_preview();
        d.seek(0.1, &t, counts);
        assert_eq!(d.phase(&t), phase);
        assert_eq!(d.visible(&t), before);
        assert!(d.advance(1., &t, counts).is_empty());
        d.paused = false;
        let cues = d.advance(0.01, &t, counts);
        assert_eq!(d.visible(&t).map(|c| c.health), [6, 0]);
        assert_eq!(
            cues.iter()
                .filter(|c| matches!(c, Cue::Impact { .. }))
                .count(),
            1
        );
        assert!(d.advance(0.01, &t, counts).is_empty());
    }

    #[test]
    fn seek_matches_each_lineup_through_the_final_verdict() {
        let t = StrikeTuning::default();
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let counts = [left, right];
                let mut d = Duel::default();
                d.teams[0][0].stats = Creature {
                    power: 1,
                    health: 6,
                };
                d.teams[1][0].stats = Creature {
                    power: 1,
                    health: 6,
                };
                for step in 0..=50 {
                    let fraction = step as f32 / 50.;
                    d.replay_now(counts);
                    d.advance(fraction * d.position(&t).1, &t, counts);
                    let direct = (d.index, d.phase(&t), d.visible(&t));
                    d.seek(fraction, &t, counts);
                    assert_eq!(
                        direct,
                        (d.index, d.phase(&t), d.visible(&t)),
                        "{counts:?} at {fraction}"
                    );
                }
            }
        }
    }

    #[test]
    fn silent_seeking_restores_fronts_stats_and_cue_boundaries() {
        let t = StrikeTuning::default();
        let mut d = Duel::default();
        let counts = [1, 2];
        d.apply(Action::Boost, counts, &t);
        d.replay_now(counts);
        let total = d.position(&t).1;
        let second = t.duration(&d.rounds[0].outcome) + INTERVAL;
        for (start, hp, after, rank) in [
            (0., [4, 3], [1, 0], 0),
            (second, [1, 3], [0, 0], 1),
            (0., [4, 3], [1, 0], 0),
        ] {
            for delta in [0.01, -0.01] {
                d.seek((start + t.contact_time() + delta) / total, &t, counts);
                assert_eq!(d.front(1), rank);
                assert_eq!(
                    d.visible(&t).map(|c| c.health),
                    if delta < 0. { hp } else { after }
                );
                let position = d.position(&t);
                assert!(d.advance(5., &t, counts).is_empty());
                assert_eq!(d.position(&t), position);
                d.paused = false;
                assert_eq!(
                    d.advance(0.02, &t, counts)
                        .iter()
                        .filter(|c| matches!(c, Cue::Impact { .. }))
                        .count(),
                    usize::from(delta < 0.)
                );
            }
        }
        d.seek(1., &t, counts);
        assert_eq!(d.title(&t), "Both fall · Draw");
        d.reset_preview();
        d.teams[0][0].stats.health = 3;
        d.replay_now(counts);
        d.advance(3., &t, counts);
        assert_eq!(d.title(&t), "Right wins");
    }

    #[test]
    fn loop_repeats_only_after_last_hit_and_verdict_at_every_speed() {
        let t = StrikeTuning::default();
        for speed in [0.25, 0.5, 1., 2.] {
            let mut d = Duel { speed, ..default() };
            d.teams[0][0].stats.health = 4;
            d.replay_now([1, 2]);
            let mut hits = 0;
            for _ in 0..1500 {
                let cues = d.advance(0.01, &t, [1, 2]);
                hits += cues
                    .iter()
                    .filter(|c| matches!(c, Cue::Impact { .. }))
                    .count();
                if !d.running(&t) {
                    break;
                }
            }
            assert_eq!(hits, 2);
            assert_eq!(d.title(&t), "Both fall · Draw");
            assert!(d.advance(1.5, &t, [1, 2]).is_empty());
            assert_eq!(d.advance(0.2, &t, [1, 2]), [Cue::Windup]);
            assert_eq!(d.visible(&t).map(|c| c.health), [4, 3]);
        }
    }

    #[test]
    fn both_stats_update_at_contact_and_replay_starts_fresh() {
        let tuning = StrikeTuning::default();
        let mut duel = Duel::default();
        assert_eq!(duel.apply(Action::Play, [1, 1], &tuning), Some(Cue::Windup));
        let half = tuning.contact_time() * 0.5;
        duel.advance(half, &tuning, [1, 1]);
        assert_eq!(duel.visible(&tuning), opening().map(|team| team[0].stats));
        duel.apply(Action::Boost, [1, 1], &tuning);
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [3, 3]);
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
        assert_eq!(duel.visible(&tuning), opening().map(|team| team[0].stats));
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
                        duel.apply(Action::Boost, [1, 1], &tuning);
                    }
                    duel.apply(Action::Play, [1, 1], &tuning);
                    let mut t = 0.0;
                    while duel.running(&tuning) && t < 15.0 {
                        // Mutate timing, weight, and easing live mid-strike.
                        if t > 0.25 {
                            tuning.weight = 1.9;
                            tuning.hitstop = 0.22;
                            tuning.recoil_ease = Ease::BackOut;
                        }
                        duel.advance(dt, &tuning, [1, 1]);
                        t += dt;
                    }
                    assert_eq!(duel.visible(&tuning).map(|c| c.health), expected);
                }
            }
        }
    }

    #[test]
    fn all_lineups_play_identically_across_live_edits_and_frame_rates() {
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let counts = [left, right];
                let rounds = battle(&opening(), counts);
                for dt in [1. / 120., 1. / 12., 10.] {
                    let mut d = Duel::default();
                    let mut t = StrikeTuning::from_preset(StrikePreset::Heavy);
                    d.replay_now(counts);
                    let mut hits = 0;
                    let mut steps = 0;
                    for frame in 0..5000 {
                        if !d.running(&t) {
                            break;
                        }
                        if frame % 17 == 0 {
                            t.apply_preset(StrikePreset::ALL[(frame / 17) % 3]);
                        }
                        for cue in d.advance(dt, &t, counts) {
                            match cue {
                                Cue::Impact { .. } => hits += 1,
                                Cue::StepUp => steps += 1,
                                _ => {}
                            }
                        }
                    }
                    assert!(!d.running(&t));
                    assert_eq!(hits, rounds.len());
                    assert_eq!(
                        steps,
                        rounds
                            .iter()
                            .filter(|r| r.outcome.stepped_up.contains(&true))
                            .count()
                    );
                    assert_eq!(d.visible(&t), rounds.last().unwrap().outcome.after);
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
        for _ in 0..120 {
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
        for _ in 0..120 {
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

    #[test]
    fn preset_and_slider_changes_never_rewind_or_replay_without_loop() {
        // Case 1a: With Loop OFF, 1v1 -> +1 HP -> Swap -> Snappy -> Replay now -> Settled -> Heavy.
        let mut tuning = StrikeTuning::from_preset(StrikePreset::Snappy);
        tuning.loop_replay = false;
        let mut duel = Duel::default();
        duel.apply(Action::Boost, [1, 1], &tuning);
        duel.apply(Action::Swap, [1, 1], &tuning);
        let mut cues = vec![];
        if let Some(c) = duel.replay_now([1, 1]) {
            cues.push(c);
        }
        for _ in 0..120 {
            cues.extend(duel.advance(0.01, &tuning, [1, 1]));
        }
        assert_eq!(duel.phase(&tuning), Phase::Settled);
        assert!(!duel.running(&tuning));
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 1]);
        assert!(!duel.front_pose(0, &tuning).visible);
        assert!(duel.front_pose(1, &tuning).visible);
        let cue_count = cues.len();

        // Switch to Heavy and lengthen sliders without pressing Replay.
        tuning.apply_preset(StrikePreset::Heavy);
        tuning.anticipation = 0.60;
        tuning.lunge = 0.50;
        tuning.hitstop = 0.30;
        assert_eq!(duel.phase(&tuning), Phase::Settled);
        assert!(!duel.running(&tuning));
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 1]);
        assert!(!duel.front_pose(0, &tuning).visible);
        assert!(duel.front_pose(1, &tuning).visible);
        for _ in 0..200 {
            cues.extend(duel.advance(0.01, &tuning, [1, 1]));
            assert_eq!(duel.phase(&tuning), Phase::Settled);
            assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 1]);
            assert!(!duel.front_pose(0, &tuning).visible);
        }
        assert_eq!(cues.len(), cue_count, "no unrequested cues after Settled");

        // Case 1b: 2v4 settled -> switching to Heavy never retreats promoted reserves.
        let mut t2 = StrikeTuning::from_preset(StrikePreset::Snappy);
        let mut d2 = Duel::default();
        d2.apply(Action::Boost, [2, 4], &t2);
        d2.replay_now([2, 4]);
        for _ in 0..75 {
            d2.advance(0.01, &t2, [2, 4]);
        }
        assert_eq!(d2.phase(&t2), Phase::Settled);
        assert!((d2.reserve_pose(1, &t2).step_progress - 1.0).abs() < 0.001);
        t2.apply_preset(StrikePreset::Heavy);
        assert_eq!(d2.phase(&t2), Phase::Settled);
        assert!(!d2.front_pose(1, &t2).visible);
        assert!((d2.reserve_pose(1, &t2).step_progress - 1.0).abs() < 0.001);

        // Case 1c: Switch to Heavy at 0.21s into Snappy (just after Snappy contact at 0.18s).
        let mut t3 = StrikeTuning::from_preset(StrikePreset::Snappy);
        let mut d3 = Duel::default();
        d3.apply(Action::Boost, [1, 1], &t3);
        d3.apply(Action::Swap, [1, 1], &t3);
        let mut c3 = vec![];
        if let Some(c) = d3.replay_now([1, 1]) {
            c3.push(c);
        }
        for _ in 0..21 {
            c3.extend(d3.advance(0.01, &t3, [1, 1]));
        }
        assert_eq!(d3.visible(&t3).map(|c| c.health), [0, 1]);
        t3.apply_preset(StrikePreset::Heavy);
        assert_eq!(
            d3.visible(&t3).map(|c| c.health),
            [0, 1],
            "HP must not rewind after contact when switching to Heavy"
        );
        assert!(
            !matches!(d3.phase(&t3), Phase::Anticipation | Phase::Lunge),
            "phase must not rewind before contact: {:?}",
            d3.phase(&t3)
        );
        for _ in 0..250 {
            c3.extend(d3.advance(0.01, &t3, [1, 1]));
            assert_eq!(d3.visible(&t3).map(|c| c.health), [0, 1]);
        }
        assert_eq!(d3.phase(&t3), Phase::Settled);
        assert_eq!(
            c3,
            vec![
                Cue::Windup,
                Cue::Impact { survived: true },
                Cue::Death { double: false },
                Cue::Survive,
            ],
            "exact single ordered set of cues per exchange"
        );
    }

    #[test]
    fn live_slider_tweaks_and_loop_replays_stay_monotonic_with_fresh_cues() {
        let mut tuning = StrikeTuning::from_preset(StrikePreset::Crisp);
        tuning.loop_replay = true;
        let mut duel = Duel::default();
        duel.apply(Action::Boost, [1, 1], &tuning);
        let mut cues = vec![];
        if let Some(c) = duel.replay_now([1, 1]) {
            cues.push(c);
        }
        let mut seen_contact = false;
        let mut loops_started = 1;
        for step in 0..600 {
            if step == 15 {
                tuning.anticipation = 0.45;
            }
            if step == 55 {
                tuning.hitstop = 0.0;
                tuning.recoil = 0.18;
            }
            if step == 90 {
                tuning.death = 0.50;
                tuning.advance = 0.20;
            }
            let emitted = duel.advance(0.01, &tuning, [1, 1]);
            if emitted.contains(&Cue::Windup) {
                loops_started += 1;
                seen_contact = false;
            }
            if duel.visible(&tuning).map(|c| c.health) == [1, 0] {
                seen_contact = true;
            } else if seen_contact {
                panic!("HP rewound without a loop restart at step {step}");
            }
            cues.extend(emitted);
        }
        assert!(loops_started >= 2, "Loop ON should replay cleanly");
        let windups = cues.iter().filter(|c| **c == Cue::Windup).count();
        let impacts = cues
            .iter()
            .filter(|c| **c == Cue::Impact { survived: true })
            .count();
        assert!(windups >= 2 && impacts >= 1);
    }

    #[test]
    fn settled_state_clears_all_transient_effects_across_all_presets_and_min_timings() {
        let min_tuning = StrikeTuning {
            weight: 0.3,
            anticipation: 0.04,
            lunge: 0.05,
            hitstop: 0.0,
            recoil: 0.10,
            death: 0.12,
            advance: 0.10,
            loop_replay: false,
            ..StrikeTuning::default()
        };
        let configs = [
            ("Crisp", StrikeTuning::from_preset(StrikePreset::Crisp)),
            ("Heavy", StrikeTuning::from_preset(StrikePreset::Heavy)),
            ("Snappy", StrikeTuning::from_preset(StrikePreset::Snappy)),
            ("Min", min_tuning),
        ];
        for (name, tuning) in configs {
            for counts in [[1, 1], [2, 4]] {
                for mode in 0..3 {
                    let mut duel = Duel::default();
                    if mode >= 1 {
                        duel.apply(Action::Boost, counts, &tuning);
                    }
                    if mode == 2 {
                        duel.apply(Action::Swap, counts, &tuning);
                    }
                    duel.replay_now(counts);
                    for _ in 0..1500 {
                        duel.advance(0.01, &tuning, counts);
                    }
                    assert_eq!(
                        duel.phase(&tuning),
                        Phase::Settled,
                        "{name} {counts:?} mode={mode} did not settle"
                    );
                    // Wait several seconds after settlement.
                    for _ in 0..300 {
                        assert!(duel.advance(0.01, &tuning, counts).is_empty());
                    }
                    let fx = duel.impact_fx(&tuning);
                    assert!(
                        !fx.active,
                        "{name} {counts:?} mode={mode}: impact_fx stayed active at Settled"
                    );
                    for side in 0..2 {
                        let fp = duel.front_pose(side, &tuning);
                        assert_eq!(
                            fp.flash, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: flash not cleared"
                        );
                        assert_eq!(
                            fp.survive_pulse, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: survive_pulse={}",
                            fp.survive_pulse
                        );
                        assert_eq!(
                            fp.hp_punch, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: hp_punch not cleared"
                        );
                        assert_eq!(
                            fp.stretch,
                            Vec2::ONE,
                            "{name} {counts:?} mode={mode} side={side}: stretch not restored"
                        );
                        assert_eq!(
                            fp.jitter_y, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: jitter not cleared"
                        );
                        assert_eq!(
                            fp.rotation, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: rotation not cleared"
                        );
                        assert_eq!(
                            fp.lunge_trail, 0.0,
                            "{name} {counts:?} mode={mode} side={side}: lunge_trail not cleared"
                        );
                    }
                    assert_eq!(
                        fx.shake_y, 0.0,
                        "{name} {counts:?} mode={mode}: shake_y not cleared"
                    );
                }
            }
        }
    }
}
