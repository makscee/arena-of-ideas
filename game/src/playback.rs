//! Seekable battle playback resource built on `arena::timeline::BattleTimeline`.
//! Preserves exact plain-duel feel, silent scrubbing, live tuning monotonicity,
//! and per-unit beat-driven choreography for all multi-wave battles.
#[cfg(test)]
use crate::duel::{CAPACITY, Pair, battle};
use crate::{
    audio::Cue,
    duel::{Creature, Teams, opening},
};
pub use arena::timeline::Ease;
#[cfg(test)]
pub use arena::timeline::{HOME, ROUND_INTERVAL as INTERVAL};
use arena::{
    director::BattleConfig,
    tier_one::{self, Round, Slot, Wave},
    timeline::{
        ActiveCurve, ActiveText, BattleTimeline, Beat, BeatKind, StrikeImpactSample, StrikeSpec,
        TimelineCue, UnitSample,
    },
};
use bevy::prelude::*;

const LOOP_PAUSE: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
pub enum Action {
    Equal,
    Boost,
    Swap,
    Play,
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

fn default_music_volume() -> f32 {
    0.35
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
    #[serde(default)]
    pub music_muted: bool,
    #[serde(default = "default_music_volume")]
    pub music_volume: f32,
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
            music_muted: false,
            music_volume: default_music_volume(),
            loop_replay: true,
            open: false,
        }
    }
}

impl StrikeTuning {
    pub fn spec(&self) -> StrikeSpec {
        StrikeSpec {
            weight: self.weight,
            anticipation: self.anticipation,
            lunge: self.lunge,
            hitstop: self.hitstop,
            recoil: self.recoil,
            death: self.death,
            advance: self.advance,
            lunge_ease: self.lunge_ease,
            recoil_ease: self.recoil_ease,
            advance_ease: self.advance_ease,
        }
    }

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
                ..Self::default()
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
                ..Self::default()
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
                ..Self::default()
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
            music_muted: self.music_muted,
            music_volume: self.music_volume,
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

    #[cfg(test)]
    pub fn contact_time(&self) -> f32 {
        self.spec().contact_time()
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

fn map_cue(cue: TimelineCue) -> Cue {
    match cue {
        TimelineCue::Windup => Cue::Windup,
        TimelineCue::Impact { survived } => Cue::Impact { survived },
        TimelineCue::Absorb => Cue::Absorb,
        TimelineCue::RemoteAttack => Cue::RemoteAttack,
        TimelineCue::FaceHit => Cue::FaceHit,
        TimelineCue::Pain => Cue::Pain,
        TimelineCue::Buff => Cue::Buff,
        TimelineCue::StatusAdd => Cue::Status,
        TimelineCue::StatusRemove => Cue::StatusRemove,
        TimelineCue::Merge => Cue::Merge,
        TimelineCue::Death { double } => Cue::Death { double },
        TimelineCue::Survive => Cue::Survive,
        TimelineCue::StepUp => Cue::StepUp,
    }
}

#[derive(Resource)]
pub struct Duel {
    pub teams: Teams,
    pub seed: u32,
    pub config: BattleConfig,
    rounds: Vec<Round>,
    timeline: Option<BattleTimeline>,
    chain_battle: Option<([Vec<arena::chains::ChainUnit>; 2], arena::chains::ChainBattleLog)>,
    pub causal_trace: Vec<arena::chains::CausalEventRecord>,
    counts: [usize; 2],
    time: f32,
    settled: bool,
    pub played: bool,
    pub paused: bool,
    pub speed: f32,
    wait: f32,
    pub inspect_overlay: bool,
    pub director_tab: bool,
}

impl Default for Duel {
    fn default() -> Self {
        Self {
            teams: opening(),
            seed: 0,
            config: BattleConfig::default(),
            rounds: Vec::new(),
            timeline: None,
            chain_battle: None,
            causal_trace: Vec::new(),
            counts: [1, 1],
            time: 0.0,
            settled: false,
            played: false,
            paused: false,
            speed: 1.0,
            wait: 0.0,
            inspect_overlay: false,
            director_tab: false,
        }
    }
}

impl Duel {
    pub fn reset_preview(&mut self) {
        self.timeline = None;
        self.rounds.clear();
        self.chain_battle = None;
        self.causal_trace.clear();
        self.time = 0.0;
        self.settled = false;
        self.wait = 0.0;
        self.paused = false;
    }

    /// Recompile the timeline when StrikeTuning or BattleConfig changes mid-flight,
    /// preserving the current beat & relative progress so live tweaks never rewind HP
    /// or re-trigger settled battles.
    pub fn sync_timeline(&mut self, tuning: &StrikeTuning) {
        let spec = tuning.spec();
        let Some(old) = self.timeline.as_ref() else {
            return;
        };
        if old.strike == spec && old.cfg == self.config {
            return;
        }
        let was_settled = self.settled || self.time >= old.total - 1e-5;
        let old_beat = old.beat_at(self.time).map(|b| {
            let span = (b.end - b.start).max(1e-5);
            let u = ((self.time - b.start) / span).clamp(0.0, 1.0);
            (b.round, b.kind, u)
        });
        let old_frac = if old.total > 0.0 {
            (self.time / old.total).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let new_tl = if let Some((ref ct, ref log)) = self.chain_battle {
            arena::chains::compile_chain_timeline(ct, log, spec, self.config).2
        } else {
            BattleTimeline::compile(&self.teams, self.counts, &self.rounds, spec, self.config)
        };

        if was_settled {
            self.time = new_tl.total;
            self.settled = true;
        } else if let Some((round, kind, u)) = old_beat {
            if let Some(nb) = new_tl
                .beats
                .iter()
                .find(|b| b.round == round && b.kind == kind)
            {
                self.time = nb.start + (nb.end - nb.start) * u;
            } else {
                // Fallback: stay in the same round without rewinding before contact.
                self.time = old_frac * new_tl.total;
            }
            self.settled = self.time >= new_tl.total - 1e-5;
        } else {
            self.time = old_frac * new_tl.total;
            self.settled = self.time >= new_tl.total - 1e-5;
        }
        self.timeline = Some(new_tl);
    }

    fn effective_timeline(&self, tuning: &StrikeTuning) -> Option<std::borrow::Cow<'_, BattleTimeline>> {
        let tl = self.timeline.as_ref()?;
        let spec = tuning.spec();
        if tl.strike == spec && tl.cfg == self.config {
            Some(std::borrow::Cow::Borrowed(tl))
        } else if let Some((ref ct, ref log)) = self.chain_battle {
            Some(std::borrow::Cow::Owned(
                arena::chains::compile_chain_timeline(ct, log, spec, self.config).2,
            ))
        } else {
            Some(std::borrow::Cow::Owned(BattleTimeline::compile(
                &self.teams,
                self.counts,
                &self.rounds,
                spec,
                self.config,
            )))
        }
    }

    fn effective_time(&self, tuning: &StrikeTuning, tl: &BattleTimeline) -> f32 {
        if self.settled {
            return tl.total;
        }
        let Some(stored) = self.timeline.as_ref() else {
            return 0.0;
        };
        if stored.strike == tuning.spec() && stored.cfg == self.config {
            return self.time.clamp(0.0, tl.total);
        }
        // Map stored beat monotonically into the recompiled timeline without mutating self.
        if self.time >= stored.total - 1e-5 {
            return tl.total;
        }
        if let Some(ob) = stored.beat_at(self.time) {
            let u = ((self.time - ob.start) / (ob.end - ob.start).max(1e-5)).clamp(0.0, 1.0);
            if let Some(nb) = tl
                .beats
                .iter()
                .find(|b| b.round == ob.round && b.kind == ob.kind)
            {
                return nb.start + (nb.end - nb.start) * u;
            }
        }
        let frac = if stored.total > 0.0 {
            (self.time / stored.total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        frac * tl.total
    }

    pub fn result(&self) -> Option<arena::run::ResultKind> {
        self.rounds.last().filter(|_| self.settled).map(arena::run::ResultKind::from_round)
    }

    pub fn running(&self, _tuning: &StrikeTuning) -> bool {
        self.timeline.is_some() && !self.settled
    }

    pub fn active(&self, tuning: &StrikeTuning) -> bool {
        self.timeline.is_some() && (self.running(tuning) || tuning.loop_replay)
    }

    pub fn phase(&self, tuning: &StrikeTuning) -> Phase {
        let Some(tl) = self.effective_timeline(tuning) else {
            return Phase::Ready;
        };
        let t = self.effective_time(tuning, &tl);
        if self.settled || t >= tl.total - 1e-5 {
            return Phase::Settled;
        }
        let Some(beat) = tl.beat_at(t) else {
            return Phase::Settled;
        };
        match beat.kind {
            BeatKind::StrikeWindup => {
                if t - beat.start < tuning.anticipation {
                    Phase::Anticipation
                } else {
                    Phase::Lunge
                }
            }
            BeatKind::StrikeContact => Phase::Hitstop,
            BeatKind::WaveCast { .. }
            | BeatKind::WaveFlight { .. }
            | BeatKind::WaveImpact { .. }
            | BeatKind::StatusTick
            | BeatKind::Fatigue { .. } => Phase::Reactions,
            BeatKind::StrikeRecoil | BeatKind::DeathDissolve => Phase::RecoilDeath,
            BeatKind::StepUp => Phase::StepUp,
            BeatKind::Interval => Phase::Settled,
        }
    }

    pub fn current_beat(&self, tuning: &StrikeTuning) -> Option<Beat> {
        let tl = self.effective_timeline(tuning)?;
        let t = self.effective_time(tuning, &tl);
        tl.beat_at(t).cloned()
    }

    pub fn beats(&self, tuning: &StrikeTuning) -> Vec<Beat> {
        self.effective_timeline(tuning)
            .map(|tl| tl.beats.clone())
            .unwrap_or_default()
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
            Action::Play => return self.replay_with_tuning(counts, tuning),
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

    fn prepare(&mut self, counts: [usize; 2], tuning: &StrikeTuning) {
        self.played = true;
        self.counts = counts;
        self.chain_battle = None;
        self.causal_trace.clear();
        self.rounds = tier_one::simulate(&self.teams, counts, self.seed);
        self.timeline = Some(BattleTimeline::compile(
            &self.teams,
            counts,
            &self.rounds,
            tuning.spec(),
            self.config,
        ));
        self.time = 0.0;
        self.settled = self.rounds.is_empty();
        self.wait = 0.0;
    }

    /// Play a deterministic Ability Chains battle through the native Bevy GPU timeline
    /// with full causal annotations and replay support (`makscee/games#154`, `#160`).
    pub fn play_chains_battle(
        &mut self,
        teams: &[Vec<arena::chains::ChainUnit>; 2],
        seed: u32,
        tuning: &StrikeTuning,
    ) -> Option<Cue> {
        let log = arena::chains::simulate_chains(teams, seed);
        let (render_teams, rounds, timeline, _report) =
            arena::chains::compile_chain_timeline(teams, &log, tuning.spec(), self.config);
        self.played = true;
        self.seed = seed;
        self.counts = [render_teams[0].len(), render_teams[1].len()];
        self.teams = render_teams;
        self.rounds = rounds;
        self.causal_trace = log.causal_trace.clone();
        self.chain_battle = Some((teams.clone(), log));
        self.timeline = Some(timeline);
        self.time = 0.0;
        self.settled = self.rounds.is_empty();
        self.wait = 0.0;
        self.paused = false;
        (self.config.wave.intro_pause <= 0.001).then_some(Cue::Windup)
    }

    pub fn is_chains_battle(&self) -> bool {
        self.chain_battle.is_some()
    }

    /// Deterministic battle-start camera zoom factor (starts zoomed in on center and eases
    /// smoothly back to `1.0` over `config.wave.intro_pause`).
    pub fn camera_zoom(&self, tuning: &StrikeTuning) -> f32 {
        if self.timeline.is_none() || self.chain_battle.is_none() {
            return 1.0;
        }
        let intro = self.config.wave.intro_pause;
        let start_zoom = self.config.wave.intro_zoom.clamp(1.0, 2.0);
        if intro <= 0.001 || start_zoom <= 1.001 {
            return 1.0;
        }
        let (now, _) = self.position(tuning);
        let u = (now / intro).clamp(0.0, 1.0);
        let eased = Ease::CubicOut.sample(u);
        1.0 + (start_zoom - 1.0) * (1.0 - eased)
    }

    pub fn chain_unit_at(&self, slot: Slot) -> Option<&arena::chains::ChainUnit> {
        let (teams, _) = self.chain_battle.as_ref()?;
        teams.get(slot.0)?.get(slot.1)
    }

    pub fn chain_unit_tier_at(&self, slot: Slot) -> Option<u8> {
        self.chain_unit_at(slot).map(|u| u.tier)
    }

    pub fn chain_summon_at(
        &self,
        slot: Slot,
    ) -> Option<&arena::chains::combat::ChainSummonRecord> {
        let (_, log) = self.chain_battle.as_ref()?;
        for r in &log.rounds {
            for w in &r.waves {
                if let Some(sum) = w.summons.iter().find(|s| s.slot == slot) {
                    return Some(sum);
                }
            }
        }
        None
    }

    pub fn chain_side_upgrades(
        &self,
        side: usize,
        tuning: &StrikeTuning,
    ) -> Vec<(String, arena::chains::TeamUpgrade)> {
        let Some((teams, _)) = self.chain_battle.as_ref() else {
            return Vec::new();
        };
        let tl_opt = self.effective_timeline(tuning);
        let board = tl_opt.as_ref().map(|tl| {
            let t = self.effective_time(tuning, tl);
            tl.board_at(t)
        });
        let mut out = Vec::new();
        for (idx, u) in teams[side].iter().enumerate() {
            let alive = board
                .as_ref()
                .and_then(|b| b[side].get(idx))
                .is_none_or(|st| st.stats().health > 0);
            if alive {
                for up in &u.upgrades {
                    out.push((u.display_name(), up.clone()));
                }
            }
        }
        out
    }

    /// Load a canonical Ability Chains showcase preset by slug for headless/filmstrip inspection.
    #[allow(dead_code)]
    pub fn load_chain_preset(&mut self, slug: &str, tuning: &StrikeTuning) -> Option<[usize; 2]> {
        let (teams, seed) = arena::chains::build_chain_preset(slug)?;
        let _ = self.play_chains_battle(&teams, seed, tuning);
        self.paused = true;
        Some(self.counts)
    }

    pub fn causal_event_times(&self, tuning: &StrikeTuning) -> Vec<f32> {
        self.effective_timeline(tuning)
            .map(|tl| tl.causal_event_times.clone())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub fn replay_now(&mut self, counts: [usize; 2]) -> Option<Cue> {
        self.replay_with_tuning(counts, &StrikeTuning::default())
    }

    pub fn replay_with_tuning(&mut self, counts: [usize; 2], tuning: &StrikeTuning) -> Option<Cue> {
        if let Some((ref ct, ref log)) = self.chain_battle {
            let (render_teams, rounds, timeline, _report) =
                arena::chains::compile_chain_timeline(ct, log, tuning.spec(), self.config);
            self.counts = [render_teams[0].len(), render_teams[1].len()];
            self.teams = render_teams;
            self.rounds = rounds;
            self.timeline = Some(timeline);
            self.time = 0.0;
            self.settled = self.rounds.is_empty();
            self.wait = 0.0;
            self.paused = false;
            return (self.config.wave.intro_pause <= 0.001).then_some(Cue::Windup);
        }
        self.prepare(counts, tuning);
        self.paused = false;
        Some(Cue::Windup)
    }

    pub fn advance(&mut self, dt: f32, t: &StrikeTuning, counts: [usize; 2]) -> Vec<Cue> {
        let mut cues = Vec::new();
        if self.paused || self.timeline.is_none() {
            return cues;
        }
        self.sync_timeline(t);
        if self.settled {
            if t.loop_replay {
                self.wait += dt;
                if self.wait >= LOOP_PAUSE {
                    cues.extend(self.replay_with_tuning(counts, t));
                }
            } else {
                self.wait = 0.0;
            }
            return cues;
        }
        let tl = self.timeline.as_ref().unwrap();
        let prev = self.time;
        let next = (prev + dt * self.speed).min(tl.total);
        for c in tl.cues_in(prev, next) {
            cues.push(map_cue(c));
        }
        self.time = next;
        if self.time >= tl.total - 1e-6 {
            self.time = tl.total;
            self.settled = true;
        }
        cues
    }

    pub fn position(&self, t: &StrikeTuning) -> (f32, f32) {
        let Some(tl) = self.effective_timeline(t) else {
            return (0.0, 0.0);
        };
        (self.effective_time(t, &tl), tl.total)
    }

    pub fn seek(&mut self, fraction: f32, t: &StrikeTuning, counts: [usize; 2]) {
        if self.timeline.is_none() {
            self.prepare(counts, t);
        } else {
            self.sync_timeline(t);
        }
        self.paused = true;
        let total = self.timeline.as_ref().map_or(0.0, |tl| tl.total);
        let frac = fraction.clamp(0.0, 1.0);
        self.time = frac * total;
        self.settled = frac >= 1.0 || self.time >= total - 1e-6;
        if self.settled {
            self.time = total;
        }
        self.wait = 0.0;
    }

    pub fn seek_time(&mut self, seconds: f32, t: &StrikeTuning, counts: [usize; 2]) {
        if self.timeline.is_none() {
            self.prepare(counts, t);
        } else {
            self.sync_timeline(t);
        }
        self.paused = true;
        let total = self.timeline.as_ref().map_or(0.0, |tl| tl.total);
        self.time = seconds.clamp(0.0, total);
        self.settled = self.time >= total - 1e-6;
        if self.settled {
            self.time = total;
        }
        self.wait = 0.0;
    }

    pub fn step_frame(&mut self, delta_frames: i32, t: &StrikeTuning, counts: [usize; 2]) {
        if self.timeline.is_none() {
            self.prepare(counts, t);
        } else {
            self.sync_timeline(t);
        }
        let target = self.time + (delta_frames as f32) / 30.0;
        self.seek_time(target, t, counts);
    }

    pub fn step_beat(&mut self, forward: bool, t: &StrikeTuning, counts: [usize; 2]) {
        if self.timeline.is_none() {
            self.prepare(counts, t);
        } else {
            self.sync_timeline(t);
        }
        let target = {
            let tl = self.timeline.as_ref().unwrap();
            if forward {
                tl.next_beat_time(self.time)
            } else {
                tl.prev_beat_time(self.time)
            }
        };
        self.seek_time(target, t, counts);
    }

    pub fn unit_sample(&self, side: usize, slot_idx: usize, counts: [usize; 2], tuning: &StrikeTuning) -> UnitSample {
        if let Some(tl) = self.effective_timeline(tuning) {
            let t = self.effective_time(tuning, &tl);
            return tl.sample_unit(side, slot_idx, t);
        }
        // Pre-start rest preview
        let visible = slot_idx < counts[side];
        let stats = self.teams[side]
            .get(slot_idx)
            .map_or(Creature { power: 0, health: 0 }, |u| u.stats);
        let mut state = tier_one::State::default();
        if visible {
            state = tier_one::State::from_stats(stats);
        }
        UnitSample {
            slot: Slot(side, slot_idx),
            visible,
            alive: visible && stats.health > 0,
            rank: slot_idx as f32,
            front_distance: None,
            hop: 0.0,
            scale: 1.0,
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
            alpha: if visible { 1.0 } else { 0.0 },
            stat_alpha: if visible { 1.0 } else { 0.0 },
            hp_punch: 0.0,
            pwr_punch: 0.0,
            jitter_y: 0.0,
            state,
        }
    }

    pub fn unit_rank_at(&self, slot @ Slot(side, idx): Slot, at_time: f32, tuning: &StrikeTuning) -> f32 {
        if let Some(tl) = self.effective_timeline(tuning) {
            return tl.sample_unit(side, idx, at_time.clamp(0.0, tl.total)).rank;
        }
        slot.1 as f32
    }

    pub fn active_curves(&self, tuning: &StrikeTuning) -> Vec<ActiveCurve> {
        let Some(tl) = self.effective_timeline(tuning) else {
            return Vec::new();
        };
        let t = self.effective_time(tuning, &tl);
        if self.settled || t >= tl.total - 1e-5 {
            return Vec::new();
        }
        tl.sample_curves(t)
    }

    pub fn active_texts(&self, tuning: &StrikeTuning) -> Vec<ActiveText> {
        let Some(tl) = self.effective_timeline(tuning) else {
            return Vec::new();
        };
        let t = self.effective_time(tuning, &tl);
        if self.settled || t >= tl.total - 1e-5 {
            return Vec::new();
        }
        tl.sample_texts(t)
    }

    pub fn impact_fx(&self, tuning: &StrikeTuning) -> StrikeImpactSample {
        let Some(tl) = self.effective_timeline(tuning) else {
            return StrikeImpactSample::default();
        };
        let t = self.effective_time(tuning, &tl);
        if self.settled || t >= tl.total - 1e-5 {
            return StrikeImpactSample::default();
        }
        tl.sample_impact(t)
    }

    pub fn front(&self, side: usize) -> usize {
        let Some(tl) = self.timeline.as_ref() else {
            return 0;
        };
        let (r_idx, _) = tl.active_round_and_wave(self.time);
        self.rounds.get(r_idx).map_or(0, |r| r.front[side])
    }

    /// Peak simultaneous visible counts per side across the compiled battle
    /// (expands smoothly beyond 5 when combat summons enter the lineup).
    pub fn display_counts(&self, fallback: [usize; 2], tuning: &StrikeTuning) -> [usize; 2] {
        self.effective_timeline(tuning).map_or(fallback, |tl| {
            [
                tl.max_counts[0].max(fallback[0]),
                tl.max_counts[1].max(fallback[1]),
            ]
        })
    }

    /// Total stable slot IDs on a side (initial units plus any combat summons).
    pub fn slot_count(&self, side: usize, fallback: usize, tuning: &StrikeTuning) -> usize {
        self.effective_timeline(tuning)
            .map_or(fallback, |tl| tl.total_slots[side].max(fallback))
    }

    #[cfg(test)]
    pub fn state(&self, side: usize, index: usize, tuning: &StrikeTuning) -> Option<tier_one::State> {
        let tl = self.effective_timeline(tuning)?;
        let t = self.effective_time(tuning, &tl);
        tl.board_at(t)[side].get(index).copied()
    }

    #[cfg(test)]
    pub fn visible(&self, tuning: &StrikeTuning) -> Pair {
        let Some(tl) = self.effective_timeline(tuning) else {
            return [0, 1].map(|s| self.teams[s][0].stats);
        };
        let t = self.effective_time(tuning, &tl);
        let (r_idx, _) = tl.active_round_and_wave(t);
        let front = self.rounds.get(r_idx).map_or([0, 0], |r| r.front);
        let board = tl.board_at(t);
        [0, 1].map(|s| board[s][front[s]].stats())
    }

    pub fn active_wave(&self, tuning: &StrikeTuning) -> Option<(usize, &Wave)> {
        let tl = self.timeline.as_ref()?;
        let t = self.effective_time(tuning, tl);
        let (r_idx, wave_opt) = tl.active_round_and_wave(t);
        let w_idx = wave_opt?;
        let wave = self.rounds.get(r_idx)?.waves.get(w_idx)?;
        Some((w_idx, wave))
    }

    /// Resolve the active `FusedUnit` identity for `slot` at the current playback time
    /// (updates cleanly across `FullCopy` transformations and combat summons, even when scrubbing).
    pub fn unit_hero_at(
        &self,
        slot @ Slot(side, idx): Slot,
        tuning: &StrikeTuning,
    ) -> Option<arena::fusion::FusedUnit> {
        if let Some(tl) = self.effective_timeline(tuning) {
            let t = self.effective_time(tuning, &tl);
            return tl.hero_at(slot, t).cloned();
        }
        self.teams[side].get(idx).and_then(|u| u.hero.clone())
    }

    pub fn summon_name(&self, slot: Slot) -> Option<&str> {
        for round in &self.rounds {
            for wave in &round.waves {
                if let Some(sum) = wave.summoned.iter().find(|s| s.slot == slot) {
                    return sum.unit.hero.as_ref().map(|h| h.primary_base());
                }
            }
        }
        None
    }

    fn label(&self, slot @ Slot(s, i): Slot, tuning: &StrikeTuning) -> String {
        let name = if let Some(hero) = self.unit_hero_at(slot, tuning) {
            hero.name()
        } else if i >= self.counts[s] && self.timeline.is_some() {
            self.summon_name(slot).unwrap_or("Summon").to_string()
        } else {
            "Plain".to_string()
        };
        format!("{}{} {name}", ["L", "R"][s], i + 1)
    }

    pub fn reaction_detail(&self, unit: Slot, tuning: &StrikeTuning) -> Option<String> {
        if let Some((_, ref log)) = self.chain_battle {
            let tl = self.effective_timeline(tuning)?;
            let t = self.effective_time(tuning, &tl);
            let (r_idx, wave_opt) = tl.active_round_and_wave(t);
            let w_idx = wave_opt?;
            let wave = log.rounds.get(r_idx)?.waves.get(w_idx)?;
            let mut lines = Vec::new();
            for ev in &wave.events {
                if unit != ev.owner && unit != ev.source && unit != ev.target {
                    continue;
                }
                let mut tags = Vec::new();
                if ev.lethal_contact {
                    tags.push("LETHAL");
                }
                if ev.absorbed_contact {
                    tags.push("SHIELDED");
                }
                if ev.delayed {
                    tags.push("DELAYED");
                }
                if ev.raised_skeleton.is_some() {
                    tags.push("SKELETON 1/4");
                }
                let suffix = if tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", tags.join(" · "))
                };
                lines.push(format!("{}{}", ev.cause_summary, suffix));
            }
            return (!lines.is_empty()).then(|| lines.join("\n"));
        }
        let (_, wave) = self.active_wave(tuning)?;
        let mut lines = vec![];
        for r in &wave.reactions {
            if unit != r.owner && unit != r.target {
                continue;
            }
            let target = if r.owner == r.target {
                "Self".to_string()
            } else {
                self.label(r.target, tuning)
            };
            lines.push(format!(
                "{}  ·  {} on {}",
                self.label(r.owner, tuning),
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

    pub fn title(&self, tuning: &StrikeTuning) -> String {
        let Some(tl) = self.effective_timeline(tuning) else {
            return String::new();
        };
        let t = self.effective_time(tuning, &tl);
        if !self.settled && t < tl.total - 1e-5 {
            return String::new();
        }
        tl.verdict()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn silent_seeking_restores_fronts_stats_and_cue_boundaries() {
        let t = StrikeTuning::default();
        let mut d = Duel::default();
        let counts = [1, 2];
        d.apply(Action::Boost, counts, &t);
        d.replay_with_tuning(counts, &t);
        let total = d.position(&t).1;
        let first_dur = t.spec().hitstop_end()
            + t.spec().post_length([false, true], [false, true]);
        let second = first_dur + INTERVAL;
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
                    d.replay_with_tuning(counts, &t);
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
    fn preset_and_slider_changes_never_rewind_or_replay_without_loop() {
        let mut tuning = StrikeTuning::from_preset(StrikePreset::Snappy);
        tuning.loop_replay = false;
        let mut duel = Duel::default();
        duel.apply(Action::Boost, [1, 1], &tuning);
        duel.apply(Action::Swap, [1, 1], &tuning);
        let mut cues = vec![];
        if let Some(c) = duel.replay_with_tuning([1, 1], &tuning) {
            cues.push(c);
        }
        for _ in 0..120 {
            cues.extend(duel.advance(0.01, &tuning, [1, 1]));
        }
        assert_eq!(duel.phase(&tuning), Phase::Settled);
        assert!(!duel.running(&tuning));
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 1]);
        let cue_count = cues.len();

        tuning.apply_preset(StrikePreset::Heavy);
        tuning.anticipation = 0.60;
        tuning.lunge = 0.50;
        tuning.hitstop = 0.30;
        assert_eq!(duel.phase(&tuning), Phase::Settled);
        assert!(!duel.running(&tuning));
        assert_eq!(duel.visible(&tuning).map(|c| c.health), [0, 1]);
        for _ in 0..200 {
            cues.extend(duel.advance(0.01, &tuning, [1, 1]));
            assert_eq!(duel.phase(&tuning), Phase::Settled);
        }
        assert_eq!(cues.len(), cue_count);
    }

    #[test]
    fn beat_and_frame_stepping_stay_silent_and_monotonic() {
        let t = StrikeTuning::default();
        let mut d = Duel::default();
        d.apply(Action::Boost, [1, 2], &t);
        d.replay_with_tuning([1, 2], &t);
        d.seek_time(0.0, &t, [1, 2]);
        let beats = d.beats(&t);
        assert!(beats.len() >= 4);
        let mut prev = 0.0;
        for _ in 0..beats.len() {
            d.step_beat(true, &t, [1, 2]);
            let (now, _) = d.position(&t);
            assert!(now >= prev);
            prev = now;
        }
        assert!(d.advance(1.0, &t, [1, 2]).is_empty(), "stepped battle stays paused");
        d.step_frame(-1, &t, [1, 2]);
        assert!(d.position(&t).0 < prev);
    }

    #[test]
    fn chains_battle_replay_and_seek_preserve_causality_and_determinism() {
        let tuning = StrikeTuning {
            loop_replay: false,
            ..StrikeTuning::default()
        };
        let mut duel = Duel::default();
        let counts = duel
            .load_chain_preset("walk-lethal-plague", &tuning)
            .expect("walk preset loads");
        let total = duel.position(&tuning).1;
        assert!(total > 0.5);
        let trace_before = duel.causal_trace.clone();
        assert!(!trace_before.is_empty());

        // Forward and backward seek across 24 points must match bit-for-bit.
        let mut forward_hp = Vec::new();
        for i in 0..=24 {
            duel.seek(i as f32 / 24.0, &tuning, counts);
            forward_hp.push(duel.unit_sample(1, 0, counts, &tuning).state.stats().health);
        }
        for i in (0..=24).rev() {
            duel.seek(i as f32 / 24.0, &tuning, counts);
            assert_eq!(
                duel.unit_sample(1, 0, counts, &tuning).state.stats().health,
                forward_hp[i]
            );
        }

        // Calling replay_with_tuning preserves the Ability Chains battle (never falls back to legacy tier_one).
        duel.replay_with_tuning(counts, &tuning);
        assert_eq!(duel.causal_trace, trace_before);
        while duel.running(&tuning) {
            duel.advance(1.0 / 30.0, &tuning, counts);
        }
        assert_eq!(duel.result(), Some(arena::run::ResultKind::Win));
    }
}
