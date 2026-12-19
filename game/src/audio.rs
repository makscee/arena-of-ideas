//! Strike and battle reaction audio shared identically between desktop (rodio)
//! and WebGL2 (Web Audio). Maks's original 2024 Arena recordings (`insert_main.ogg`,
//! `debuff.ogg`, `insert_wrong.ogg`, `insert_start.ogg`, `undo.ogg`, `buff.ogg`,
//! `remote_attack.ogg`, `absorb.ogg`, `face_hit.ogg`, `merge.ogg`) are decoded in
//! pure Rust via `lewton` so both platforms play identical stereo PCM with zero
//! codec mismatch, voice choking on rapid replay/loop, and strict gating behind user input.

use bevy::prelude::Resource;
use std::f32::consts::TAU;
use std::io::Cursor;
use std::sync::OnceLock;

pub const SYNTH_RATE: u32 = 44_100;

const STRIKE_OGG: &[u8] = include_bytes!("../assets/sfx/insert_main.ogg");
const DEATH_OGG: &[u8] = include_bytes!("../assets/sfx/debuff.ogg");
const PAIN_OGG: &[u8] = include_bytes!("../assets/sfx/insert_wrong.ogg");
const STATUS_OGG: &[u8] = include_bytes!("../assets/sfx/insert_start.ogg");
const UNDO_OGG: &[u8] = include_bytes!("../assets/sfx/undo.ogg");
const BUFF_OGG: &[u8] = include_bytes!("../assets/sfx/buff.ogg");
const REMOTE_ATTACK_OGG: &[u8] = include_bytes!("../assets/sfx/remote_attack.ogg");
const ABSORB_OGG: &[u8] = include_bytes!("../assets/sfx/absorb.ogg");
const FACE_HIT_OGG: &[u8] = include_bytes!("../assets/sfx/face_hit.ogg");
const MERGE_OGG: &[u8] = include_bytes!("../assets/sfx/merge.ogg");

/// Headroom-safe relative gains so the primary strike (`insert_main.ogg`) keeps its
/// full attack and character while reaction cues stay subordinate and never clip unity.
pub const STRIKE_GAIN: f32 = 0.90;
pub const DEATH_SINGLE_GAIN: f32 = 0.45;
pub const DEATH_DOUBLE_GAIN: f32 = 0.54;
pub const PAIN_GAIN: f32 = 0.30;
pub const STATUS_GAIN: f32 = 0.30;
pub const STATUS_REMOVE_GAIN: f32 = 0.30;
pub const BUFF_GAIN: f32 = 0.28;
pub const REMOTE_ATTACK_GAIN: f32 = 0.28;
pub const ABSORB_GAIN: f32 = 0.20;
pub const FACE_HIT_GAIN: f32 = 0.32;
pub const MERGE_GAIN: f32 = 0.30;
pub const WINDUP_GAIN: f32 = 0.20;
pub const SURVIVE_GAIN: f32 = 0.24;
pub const STEP_UP_GAIN: f32 = 0.26;

#[derive(Clone, Debug)]
pub struct StereoClip {
    pub sample_rate: u32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl StereoClip {
    #[cfg(test)]
    pub fn peak(&self) -> f32 {
        self.left
            .iter()
            .chain(self.right.iter())
            .fold(0.0_f32, |m, s| m.max(s.abs()))
    }

    #[cfg(test)]
    pub fn rms(&self) -> f32 {
        let n = (self.left.len() + self.right.len()).max(1) as f32;
        let sum: f32 = self
            .left
            .iter()
            .chain(self.right.iter())
            .map(|s| s * s)
            .sum();
        (sum / n).sqrt()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn interleaved(&self) -> Vec<f32> {
        let len = self.left.len().min(self.right.len());
        let mut out = Vec::with_capacity(len * 2);
        for i in 0..len {
            out.push(self.left[i]);
            out.push(self.right[i]);
        }
        out
    }
}

fn decode_ogg_stereo(bytes: &[u8]) -> StereoClip {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes))
        .expect("embedded Ogg Vorbis asset must decode cleanly");
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let channels = reader.ident_hdr.audio_channels;
    let mut left = Vec::new();
    let mut right = Vec::new();
    while let Some(pkt) = reader
        .read_dec_packet_generic::<Vec<Vec<f32>>>()
        .expect("embedded Ogg Vorbis packet must decode cleanly")
    {
        if pkt.is_empty() {
            continue;
        }
        if channels == 1 || pkt.len() == 1 {
            left.extend_from_slice(&pkt[0]);
            right.extend_from_slice(&pkt[0]);
        } else {
            left.extend_from_slice(&pkt[0]);
            right.extend_from_slice(&pkt[1]);
        }
    }
    StereoClip {
        sample_rate,
        left,
        right,
    }
}

pub fn strike_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(STRIKE_OGG))
}

pub fn death_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(DEATH_OGG))
}

pub fn pain_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(PAIN_OGG))
}

pub fn status_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(STATUS_OGG))
}

pub fn status_remove_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(UNDO_OGG))
}

pub fn buff_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(BUFF_OGG))
}

pub fn remote_attack_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(REMOTE_ATTACK_OGG))
}

pub fn absorb_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(ABSORB_OGG))
}

pub fn face_hit_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(FACE_HIT_OGG))
}

pub fn merge_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(MERGE_OGG))
}

#[cfg(not(target_arch = "wasm32"))]
const VOICE_SLOTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceSlot {
    Strike = 0,
    Windup = 1,
    Death = 2,
    Support = 3,
    Pain = 4,
    Status = 5,
    StatusRemove = 6,
    Buff = 7,
    RemoteAttack = 8,
    Absorb = 9,
    FaceHit = 10,
    Merge = 11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Pain,
    Status,
    StatusRemove,
    Buff,
    RemoteAttack,
    Absorb,
    FaceHit,
    Merge,
    Windup,
    Impact { survived: bool },
    Death { double: bool },
    Survive,
    StepUp,
}

impl Cue {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pain => "pain",
            Self::Status => "status",
            Self::StatusRemove => "status_remove",
            Self::Buff => "buff",
            Self::RemoteAttack => "remote_attack",
            Self::Absorb => "absorb",
            Self::FaceHit => "face_hit",
            Self::Merge => "merge",
            Self::Windup => "windup",
            Self::Impact { survived: true } => "impact_survive",
            Self::Impact { survived: false } => "impact_fall",
            Self::Death { double: true } => "death_double",
            Self::Death { double: false } => "death_single",
            Self::Survive => "survive",
            Self::StepUp => "step_up",
        }
    }

    pub fn slot(self) -> VoiceSlot {
        match self {
            Self::Impact { .. } => VoiceSlot::Strike,
            Self::Pain => VoiceSlot::Pain,
            Self::Status => VoiceSlot::Status,
            Self::StatusRemove => VoiceSlot::StatusRemove,
            Self::Buff => VoiceSlot::Buff,
            Self::RemoteAttack => VoiceSlot::RemoteAttack,
            Self::Absorb => VoiceSlot::Absorb,
            Self::FaceHit => VoiceSlot::FaceHit,
            Self::Merge => VoiceSlot::Merge,
            Self::Windup => VoiceSlot::Windup,
            Self::Death { .. } => VoiceSlot::Death,
            Self::Survive | Self::StepUp => VoiceSlot::Support,
        }
    }

    /// Natural 1.0x pitch & speed at neutral weight (1.0); subtle response when tuned.
    pub fn playback_rate(self, weight: f32) -> f32 {
        let w = weight.clamp(0.3, 2.2);
        match self {
            Self::Impact { .. } => {
                if (w - 1.0).abs() < 0.01 {
                    1.0
                } else {
                    (1.0 / w.powf(0.14)).clamp(0.86, 1.14)
                }
            }
            Self::Death { double } => {
                let base = if double { 0.96 } else { 1.0 };
                (base / w.powf(0.10)).clamp(0.84, 1.14)
            }
            _ => 1.0,
        }
    }

    pub fn relative_gain(self) -> f32 {
        match self {
            Self::Impact { .. } => STRIKE_GAIN,
            Self::Death { double: true } => DEATH_DOUBLE_GAIN,
            Self::Death { double: false } => DEATH_SINGLE_GAIN,
            Self::Pain => PAIN_GAIN,
            Self::Status => STATUS_GAIN,
            Self::StatusRemove => STATUS_REMOVE_GAIN,
            Self::Buff => BUFF_GAIN,
            Self::RemoteAttack => REMOTE_ATTACK_GAIN,
            Self::Absorb => ABSORB_GAIN,
            Self::FaceHit => FACE_HIT_GAIN,
            Self::Merge => MERGE_GAIN,
            Self::Windup => WINDUP_GAIN,
            Self::Survive => SURVIVE_GAIN,
            Self::StepUp => STEP_UP_GAIN,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
enum NativeCmd {
    Play {
        slot: usize,
        samples: Vec<f32>,
        sample_rate: u32,
        volume: f32,
        rate: f32,
    },
    StopSlot(usize),
    StopAll,
}

#[derive(Resource, Default)]
pub struct AudioEngine {
    unlocked: bool,
    cues_played: usize,
    #[cfg(not(target_arch = "wasm32"))]
    native: Option<std::sync::mpsc::Sender<NativeCmd>>,
}

impl AudioEngine {
    pub fn unlock(&mut self) {
        if self.unlocked {
            return;
        }
        self.unlocked = true;
        // Pre-decode embedded stereo recordings on first user gesture so impact onset is instant.
        let _ = strike_clip();
        let _ = death_clip();
        let _ = pain_clip();
        let _ = status_clip();
        let _ = status_remove_clip();
        let _ = buff_clip();
        let _ = remote_attack_clip();
        let _ = absorb_clip();
        let _ = face_hit_clip();
        let _ = merge_clip();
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

    /// Silence all active voices (used on Mute so long tails stop immediately).
    pub fn stop_all(&mut self) {
        #[cfg(target_arch = "wasm32")]
        web_stop_audio(-1);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(tx) = &self.native {
            let _ = tx.send(NativeCmd::StopAll);
        }
    }

    /// Choke a prior exchange's strike/death tails when a fresh replay starts.
    pub fn stop_for_replay(&mut self) {
        self.stop_all();
    }

    pub fn play(&mut self, cue: Cue, weight: f32, muted: bool, volume: f32) {
        let master = volume.clamp(0.0, 1.0);
        if !self.unlocked || muted || master <= 0.001 {
            return;
        }
        // Clear any lingering windup breath right at contact so insert_main.ogg's attack is spotless.
        if matches!(cue, Cue::Impact { .. }) {
            self.stop_slot(VoiceSlot::Windup);
        }
        let gain = (master * cue.relative_gain()).clamp(0.0, 1.0);
        let rate = cue.playback_rate(weight);
        let slot = cue.slot();
        self.cues_played += 1;

        match cue {
            Cue::Pain => self.dispatch_clip(slot, pain_clip(), gain, rate, cue.name()),
            Cue::Status => self.dispatch_clip(slot, status_clip(), gain, rate, cue.name()),
            Cue::StatusRemove => {
                self.dispatch_clip(slot, status_remove_clip(), gain, rate, cue.name())
            }
            Cue::Buff => self.dispatch_clip(slot, buff_clip(), gain, rate, cue.name()),
            Cue::RemoteAttack => {
                self.dispatch_clip(slot, remote_attack_clip(), gain, rate, cue.name())
            }
            Cue::Absorb => self.dispatch_clip(slot, absorb_clip(), gain, rate, cue.name()),
            Cue::FaceHit => self.dispatch_clip(slot, face_hit_clip(), gain, rate, cue.name()),
            Cue::Merge => self.dispatch_clip(slot, merge_clip(), gain, rate, cue.name()),
            Cue::Impact { .. } => self.dispatch_clip(slot, strike_clip(), gain, rate, cue.name()),
            Cue::Death { .. } => self.dispatch_clip(slot, death_clip(), gain, rate, cue.name()),
            Cue::Windup | Cue::Survive | Cue::StepUp => {
                let clip = synthesize_support(cue, weight, SYNTH_RATE);
                self.dispatch_clip(slot, &clip, gain, rate, cue.name());
            }
        }
    }

    fn stop_slot(&mut self, slot: VoiceSlot) {
        #[cfg(target_arch = "wasm32")]
        web_stop_audio(slot as i32);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(tx) = &self.native {
            let _ = tx.send(NativeCmd::StopSlot(slot as usize));
        }
    }

    fn dispatch_clip(
        &mut self,
        slot: VoiceSlot,
        clip: &StereoClip,
        volume: f32,
        rate: f32,
        cue_name: &str,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            web_play_stereo(
                &clip.left,
                &clip.right,
                clip.sample_rate,
                volume,
                rate,
                slot as i32,
                cue_name,
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = cue_name;
            self.play_native(
                slot as usize,
                clip.interleaved(),
                clip.sample_rate,
                volume,
                rate,
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn play_native(
        &mut self,
        slot: usize,
        samples: Vec<f32>,
        sample_rate: u32,
        volume: f32,
        rate: f32,
    ) {
        let tx = self.native.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<NativeCmd>();
            let _ = std::thread::Builder::new()
                .name("arena-audio".into())
                .spawn(move || {
                    use rodio::{OutputStream, Sink, Source, buffer::SamplesBuffer};
                    let Ok((_stream, handle)) = OutputStream::try_default() else {
                        while rx.recv().is_ok() {}
                        return;
                    };
                    let mut sinks: [Option<Sink>; VOICE_SLOTS] = Default::default();
                    while let Ok(cmd) = rx.recv() {
                        match cmd {
                            NativeCmd::StopAll => {
                                for sink in sinks.iter_mut() {
                                    if let Some(s) = sink.take() {
                                        s.stop();
                                    }
                                }
                            }
                            NativeCmd::StopSlot(idx) => {
                                if let Some(s) = sinks.get_mut(idx).and_then(Option::take) {
                                    s.stop();
                                }
                            }
                            NativeCmd::Play {
                                slot,
                                samples,
                                sample_rate,
                                volume,
                                rate,
                            } => {
                                if let Some(prev) = sinks.get_mut(slot).and_then(Option::take) {
                                    prev.stop();
                                }
                                if let Ok(sink) = Sink::try_new(&handle) {
                                    let source = SamplesBuffer::new(2, sample_rate, samples)
                                        .speed(rate)
                                        .amplify(volume);
                                    sink.append(source);
                                    if let Some(slot_ref) = sinks.get_mut(slot) {
                                        *slot_ref = Some(sink);
                                    }
                                }
                            }
                        }
                    }
                });
            tx
        });
        let _ = tx.send(NativeCmd::Play {
            slot,
            samples,
            sample_rate,
            volume,
            rate,
        });
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaUnlockAudio)]
    fn web_unlock_audio();

    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaStopAudio)]
    fn web_stop_audio(slot: i32);

    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaPlayStereo)]
    fn web_play_stereo(
        left: &[f32],
        right: &[f32],
        sample_rate: u32,
        volume: f32,
        rate: f32,
        slot: i32,
        cue: &str,
    );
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

/// Subordinate supporting cues (windup tension, 1 HP survival harmonic, step-up settle).
/// Primary strike impact and death always use Maks's original stereo Ogg recordings.
pub fn synthesize_support(cue: Cue, weight: f32, sample_rate: u32) -> StereoClip {
    let w = weight.clamp(0.3, 2.2);
    let sr = sample_rate as f32;
    let mut noise = Noise::new(match cue {
        Cue::Windup => 0x1A2B_3C4D,
        Cue::Survive => 0xD4E5_F607,
        Cue::StepUp => 0x2468_ACE1,
        _ => 0x1357_9BDF,
    });

    let mono = match cue {
        Cue::Windup => {
            let dur = 0.13 + 0.05 * w;
            let len = (dur * sr) as usize;
            let mut out = Vec::with_capacity(len);
            let mut phase = 0.0_f32;
            let mut lp = 0.0_f32;
            for i in 0..len {
                let t = i as f32 / sr;
                let u = t / dur;
                let env = (u * std::f32::consts::PI).sin().powf(1.3);
                let freq = (66.0 + 72.0 * u * u) / w.powf(0.20);
                phase += TAU * freq / sr;
                let cutoff = (160.0 + 420.0 * u * u) / w.powf(0.18);
                let alpha = (TAU * cutoff / sr).clamp(0.01, 0.45);
                lp += alpha * (noise.next() - lp);
                out.push(((phase.sin() * 0.22 + lp * 0.34) * env).clamp(-0.9, 0.9));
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
                out.push(((p1.sin() * 0.32 + p2.sin() * 0.18) * env).clamp(-0.9, 0.9));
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
                let thump = phase.sin() * (-t / 0.045).exp() * 0.38;
                lp += 0.08 * (noise.next() - lp);
                let air = lp * (u * std::f32::consts::PI).sin() * 0.14;
                out.push(((thump + air) * attack * (1.0 - u)).clamp(-0.9, 0.9));
            }
            out
        }
        _ => vec![0.0; 16],
    };
    StereoClip {
        sample_rate,
        left: mono.clone(),
        right: mono,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_strike_and_death_decode_as_clean_stereo_with_immediate_onset() {
        let strike = strike_clip();
        assert_eq!(strike.sample_rate, 44_100);
        assert_eq!(strike.left.len(), strike.right.len());
        assert!(strike.left.len() > 60_000, "expected ~1.55s strike tail");
        assert!(strike.left.iter().all(|s| s.is_finite()));
        assert!(strike.right.iter().all(|s| s.is_finite()));
        // Preserves true stereo (channels differ) and clean headroom below unity.
        assert_ne!(strike.left, strike.right, "strike must preserve stereo");
        let strike_peak = strike.peak();
        assert!(
            strike_peak > 0.70 && strike_peak < 0.98,
            "unexpected strike peak: {strike_peak}"
        );
        // Strong onset right at the start of the recording (< 2 ms).
        let onset = strike
            .left
            .iter()
            .zip(&strike.right)
            .position(|(l, r)| l.abs().max(r.abs()) > 0.05)
            .expect("missing strike onset");
        assert!(onset < 88, "strike onset delayed: {onset} frames");

        // Natural pitch & speed at neutral weight (1.0).
        assert_eq!(Cue::Impact { survived: false }.playback_rate(1.0), 1.0);
        assert_eq!(Cue::Impact { survived: true }.playback_rate(1.0), 1.0);

        let death = death_clip();
        assert_eq!(death.sample_rate, 48_000);
        assert_eq!(death.left.len(), death.right.len());
        assert!(death.left.len() > 30_000);
        assert!(death.peak() > 0.20 && death.peak() < 0.95);
        // Death stays subordinate to the strike recording.
        assert!(
            death.rms() * DEATH_DOUBLE_GAIN < strike.rms() * STRIKE_GAIN * 0.5,
            "death cue must stay subordinate to strike"
        );
    }

    #[test]
    fn worst_case_mix_headroom_stays_below_unity_at_full_volume() {
        let strike_max = strike_clip().peak() * STRIKE_GAIN;
        let death_max = death_clip().peak() * DEATH_DOUBLE_GAIN;
        let survive_max = synthesize_support(Cue::Survive, 1.0, SYNTH_RATE).peak() * SURVIVE_GAIN;
        let step_max = synthesize_support(Cue::StepUp, 1.0, SYNTH_RATE).peak() * STEP_UP_GAIN;
        // Strike + Death can overlap in the tail; combined worst-case peak must not clip.
        assert!(
            strike_max + death_max < 0.99,
            "strike+death headroom exceeded: {}",
            strike_max + death_max
        );
        // Late tail overlap with Survive or StepUp stays well below unity.
        assert!(strike_max * 0.4 + death_max + survive_max + step_max < 0.95);
    }

    #[test]
    fn ported_2024_battle_sfx_decode_cleanly_and_preserve_headroom() {
        let strike = strike_clip();
        let clips = [
            ("pain", pain_clip(), PAIN_GAIN),
            ("status", status_clip(), STATUS_GAIN),
            ("status_remove", status_remove_clip(), STATUS_REMOVE_GAIN),
            ("buff", buff_clip(), BUFF_GAIN),
            ("remote_attack", remote_attack_clip(), REMOTE_ATTACK_GAIN),
            ("absorb", absorb_clip(), ABSORB_GAIN),
            ("face_hit", face_hit_clip(), FACE_HIT_GAIN),
            ("merge", merge_clip(), MERGE_GAIN),
        ];
        for (name, clip, gain) in clips {
            assert!(clip.sample_rate >= 44_100, "{name} sample_rate too low");
            assert_eq!(clip.left.len(), clip.right.len(), "{name} channel mismatch");
            assert!(clip.left.len() > 2_000, "{name} unexpectedly short");
            assert!(
                clip.left.iter().chain(&clip.right).all(|s| s.is_finite()),
                "{name} contains non-finite samples"
            );
            let peak = clip.peak();
            assert!(peak > 0.05 && peak <= 1.05, "{name} unexpected peak {peak}");
            assert!(
                clip.rms() * gain < strike.rms() * STRIKE_GAIN * 0.75,
                "{name} must stay subordinate to insert_main.ogg"
            );
        }
        // Simultaneous wave impact mix (face_hit + buff + status + absorb) stays below unity.
        let wave_mix = face_hit_clip().peak() * FACE_HIT_GAIN
            + buff_clip().peak() * BUFF_GAIN
            + status_clip().peak() * STATUS_GAIN
            + absorb_clip().peak() * ABSORB_GAIN;
        assert!(wave_mix < 0.99, "simultaneous wave SFX mix clips: {wave_mix}");
    }

    #[test]
    fn supporting_cues_are_finite_and_audio_waits_for_user_input() {
        for cue in [Cue::Windup, Cue::Survive, Cue::StepUp] {
            let light = synthesize_support(cue, 0.6, SYNTH_RATE);
            let heavy = synthesize_support(cue, 1.85, SYNTH_RATE);
            assert!(light.left.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            assert!(heavy.left.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            assert!(light.peak() > 0.05 && heavy.peak() > 0.05);
            assert_ne!(light.left, heavy.left);
        }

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
