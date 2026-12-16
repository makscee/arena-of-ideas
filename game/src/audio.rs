//! Procedural strike audio shared identically between desktop and WebGL2.
//! Audio never plays before user input; every cue is synthesized in Rust PCM
//! and played via rodio on desktop or Web Audio API in the browser.

use bevy::prelude::Resource;
use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Windup,
    Impact { survived: bool },
    Death { double: bool },
    Survive,
    StepUp,
}

impl Cue {
    #[cfg(target_arch = "wasm32")]
    pub fn name(self) -> &'static str {
        match self {
            Self::Windup => "windup",
            Self::Impact { survived: true } => "impact_survive",
            Self::Impact { survived: false } => "impact_fall",
            Self::Death { double: true } => "death_double",
            Self::Death { double: false } => "death_single",
            Self::Survive => "survive",
            Self::StepUp => "step_up",
        }
    }
}

#[derive(Resource, Default)]
pub struct AudioEngine {
    unlocked: bool,
    cues_played: usize,
    #[cfg(not(target_arch = "wasm32"))]
    native: Option<std::sync::mpsc::Sender<(Vec<f32>, f32)>>,
}

impl AudioEngine {
    pub fn unlock(&mut self) {
        if self.unlocked {
            return;
        }
        self.unlocked = true;
        #[cfg(target_arch = "wasm32")]
        web_unlock_audio();
    }

    pub fn unlocked(&self) -> bool {
        self.unlocked
    }

    #[cfg(test)]
    pub fn cues_played(&self) -> usize {
        self.cues_played
    }

    pub fn play(&mut self, cue: Cue, weight: f32, muted: bool, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        if !self.unlocked || muted || volume <= 0.001 {
            return;
        }
        let samples = synthesize(cue, weight, SAMPLE_RATE);
        self.cues_played += 1;
        #[cfg(target_arch = "wasm32")]
        {
            web_play_pcm(&samples, SAMPLE_RATE, volume, cue.name());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.play_native(samples, volume);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn play_native(&mut self, samples: Vec<f32>, volume: f32) {
        let tx = self.native.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<(Vec<f32>, f32)>();
            let _ = std::thread::Builder::new()
                .name("arena-audio".into())
                .spawn(move || {
                    use rodio::{OutputStream, Source, buffer::SamplesBuffer};
                    let Ok((_stream, handle)) = OutputStream::try_default() else {
                        // Headless environments may have no audio device; drain silently.
                        while rx.recv().is_ok() {}
                        return;
                    };
                    while let Ok((pcm, vol)) = rx.recv() {
                        let source = SamplesBuffer::new(1, SAMPLE_RATE, pcm).amplify(vol);
                        let _ = handle.play_raw(source);
                    }
                });
            tx
        });
        let _ = tx.send((samples, volume));
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaUnlockAudio)]
    fn web_unlock_audio();

    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaPlayPcm)]
    fn web_play_pcm(samples: &[f32], sample_rate: u32, volume: f32, cue: &str);
}

struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Deterministic procedural PCM synthesis for a strike cue.
/// Weight (0.3..=2.2) shifts pitch, resonance, and decay body.
pub fn synthesize(cue: Cue, weight: f32, sample_rate: u32) -> Vec<f32> {
    let w = weight.clamp(0.3, 2.2);
    let sr = sample_rate as f32;
    let mut noise = Noise::new(match cue {
        Cue::Windup => 0x1A2B_3C4D,
        Cue::Impact { survived } => 0x5E6F_7081 ^ (survived as u32),
        Cue::Death { double } => 0x91A2_B3C5 ^ (double as u32),
        Cue::Survive => 0xD4E5_F607,
        Cue::StepUp => 0x2468_ACE1,
    });

    match cue {
        Cue::Windup => {
            let dur = 0.13 + 0.06 * w;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut phase = 0.0_f32;
            let mut lp = 0.0_f32;
            for i in 0..len {
                let t = i as f32 / sr;
                let u = t / dur;
                let env = (u * std::f32::consts::PI).sin().powf(1.3);
                let freq = (68.0 + 78.0 * u * u) / w.powf(0.22);
                phase += TAU * freq / sr;
                let cutoff = (170.0 + 460.0 * u * u) / w.powf(0.18);
                let alpha = (TAU * cutoff / sr).clamp(0.01, 0.45);
                lp += alpha * (noise.next() - lp);
                let sample = (phase.sin() * 0.14 + lp * 0.24) * env;
                out.push(sample.clamp(-0.95, 0.95));
            }
            out
        }
        Cue::Impact { survived } => {
            let dur = 0.24 + 0.11 * w;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut sub_phase = 0.0_f32;
            let mut mid_phase = 0.0_f32;
            let mut ring_a = 0.0_f32;
            let mut ring_b = 0.0_f32;
            let mut lp = 0.0_f32;
            let sub_hi = 185.0 / w.powf(0.32);
            let sub_lo = 43.0 / w.powf(0.24);
            let body_tau = 0.065 + 0.055 * w;
            let crack_cut = (2600.0 / w.powf(0.45)).clamp(900.0, 4200.0);
            let crack_alpha = (TAU * crack_cut / sr).clamp(0.04, 0.72);
            for i in 0..len {
                let t = i as f32 / sr;
                let attack = (t / 0.0018).min(1.0);
                let tail = ((dur - t) / 0.018).clamp(0.0, 1.0);
                let sub_freq = sub_lo + (sub_hi - sub_lo) * (-t / 0.032).exp();
                sub_phase += TAU * sub_freq / sr;
                let sub = sub_phase.sin() * (-t / body_tau).exp() * (0.62 + 0.14 * w.min(1.5));

                let mid_freq = (540.0 / w.powf(0.28)) * (-t / 0.022).exp() + 125.0;
                mid_phase += TAU * mid_freq / sr;
                let mid = mid_phase.sin() * (-t / 0.028).exp() * 0.34;

                lp += crack_alpha * (noise.next() - lp);
                let crack = lp * (-t / (0.018 + 0.008 * w)).exp() * 0.56;

                let mut s = (sub + mid + crack) * attack;
                if survived {
                    ring_a += TAU * (620.0 / w.powf(0.12)) / sr;
                    ring_b += TAU * (930.0 / w.powf(0.12)) / sr;
                    let ring_env = ((t - 0.006).max(0.0) / 0.012).min(1.0) * (-t / 0.15).exp();
                    s += (ring_a.sin() * 0.11 + ring_b.sin() * 0.06) * ring_env;
                }
                let saturated = (s * 1.35).tanh() * 0.88 * tail;
                out.push(saturated.clamp(-0.98, 0.98));
            }
            out
        }
        Cue::Death { double } => {
            let dur = if double { 0.38 } else { 0.31 } + 0.05 * w;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut p1 = 0.0_f32;
            let mut p2 = 0.0_f32;
            let mut lp = 0.0_f32;
            for i in 0..len {
                let t = i as f32 / sr;
                let u = t / dur;
                let attack = (t / 0.006).min(1.0);
                let decay = (-t / (0.11 + 0.03 * w)).exp() * (1.0 - u).powf(0.7);
                let f1 = (280.0 / w.powf(0.22)) * (1.0 - 0.68 * u);
                p1 += TAU * f1 / sr;
                let mut voice = p1.sin() * 0.26;
                if double {
                    let f2 = (218.0 / w.powf(0.22)) * (1.0 - 0.65 * u);
                    p2 += TAU * f2 / sr;
                    voice += p2.sin() * 0.21;
                }
                let cutoff = 1100.0 * (1.0 - 0.72 * u) + 180.0;
                let alpha = (TAU * cutoff / sr).clamp(0.02, 0.5);
                lp += alpha * (noise.next() - lp);
                let shimmer = lp * 0.34 * (-t / 0.13).exp();
                out.push(((voice + shimmer) * attack * decay).clamp(-0.95, 0.95));
            }
            out
        }
        Cue::Survive => {
            let dur = 0.28;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut p1 = 0.0_f32;
            let mut p2 = 0.0_f32;
            for i in 0..len {
                let t = i as f32 / sr;
                let u = t / dur;
                let attack = (t / 0.018).min(1.0);
                let env = attack * (-t / 0.12).exp() * (1.0 - u);
                let f1 = 392.0 / w.powf(0.08);
                let f2 = f1 * 1.5;
                p1 += TAU * f1 / sr;
                p2 += TAU * f2 / sr;
                let sample = (p1.sin() * 0.24 + p2.sin() * 0.14) * env;
                out.push(sample.clamp(-0.95, 0.95));
            }
            out
        }
        Cue::StepUp => {
            let dur = 0.14 + 0.03 * w;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut phase = 0.0_f32;
            let mut lp = 0.0_f32;
            for i in 0..len {
                let t = i as f32 / sr;
                let u = t / dur;
                let attack = (t / 0.004).min(1.0);
                let freq = (132.0 - 66.0 * u) / w.powf(0.2);
                phase += TAU * freq / sr;
                let thump = phase.sin() * (-t / 0.045).exp() * 0.28;
                lp += 0.08 * (noise.next() - lp);
                let air = lp * (u * std::f32::consts::PI).sin() * 0.11;
                out.push(((thump + air) * attack * (1.0 - u)).clamp(-0.95, 0.95));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_cues_are_finite_non_silent_and_respond_to_weight() {
        let cues = [
            Cue::Windup,
            Cue::Impact { survived: false },
            Cue::Impact { survived: true },
            Cue::Death { double: false },
            Cue::Death { double: true },
            Cue::Survive,
            Cue::StepUp,
        ];
        for cue in cues {
            let light = synthesize(cue, 0.55, SAMPLE_RATE);
            let heavy = synthesize(cue, 1.8, SAMPLE_RATE);
            assert!(!light.is_empty() && !heavy.is_empty());
            assert!(light.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            assert!(heavy.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            let peak_light = light.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            let peak_heavy = heavy.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak_light > 0.04, "{cue:?} light too quiet: {peak_light}");
            assert!(peak_heavy > 0.04, "{cue:?} heavy too quiet: {peak_heavy}");
            assert_ne!(light, heavy, "{cue:?} should vary with weight");
        }
    }

    #[test]
    fn audio_stays_silent_before_user_input_and_when_muted() {
        let mut engine = AudioEngine::default();
        assert!(!engine.unlocked());
        engine.play(Cue::Impact { survived: false }, 1.0, false, 0.8);
        assert_eq!(engine.cues_played(), 0);
        engine.unlock();
        assert!(engine.unlocked());
        engine.play(Cue::Impact { survived: false }, 1.0, true, 0.8);
        assert_eq!(engine.cues_played(), 0);
        engine.play(Cue::Impact { survived: false }, 1.0, false, 0.0);
        assert_eq!(engine.cues_played(), 0);
    }
}
