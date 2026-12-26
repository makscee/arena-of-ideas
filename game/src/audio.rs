//! Strike, battle reaction, shop UI, and background music audio shared between
//! desktop (rodio) and WebGL2 (Web Audio / HTMLAudioElement).
//! Maks's original 2024 Arena SFX recordings are decoded in pure Rust via `lewton`
//! so both platforms play identical stereo PCM with zero codec mismatch, per-slot
//! voice choking, and strict gating behind user input. Background music streams
//! shuffled tracks from `game/assets/music/game theme 1..9.ogg`.

use arena_core::timeline::TimelineCue;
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
const REMOTE_ATTACK_OGG: &[u8] = include_bytes!("../assets/sfx/remote_attack.ogg");
const ABSORB_OGG: &[u8] = include_bytes!("../assets/sfx/absorb.ogg");
const FACE_HIT_OGG: &[u8] = include_bytes!("../assets/sfx/face_hit.ogg");
const MERGE_OGG: &[u8] = include_bytes!("../assets/sfx/merge.ogg");
const CLICK_OGG: &[u8] = include_bytes!("../assets/sfx/click.ogg");
const COIN_OGG: &[u8] = include_bytes!("../assets/sfx/coin.ogg");
const LEVEL_UP_OGG: &[u8] = include_bytes!("../assets/sfx/level_up.ogg");
const FIELD_OPEN_OGG: &[u8] = include_bytes!("../assets/sfx/field_open.ogg");
const FIELD_COMPLETE_OGG: &[u8] = include_bytes!("../assets/sfx/field_complete.ogg");
const FIELD_CLOSE_OGG: &[u8] = include_bytes!("../assets/sfx/field_close.ogg");
const LOSE_GAME_OGG: &[u8] = include_bytes!("../assets/sfx/lose_game.ogg");
const WIN_GAME_OGG: &[u8] = include_bytes!("../assets/sfx/win_game.ogg");
const START_GAME_OGG: &[u8] = include_bytes!("../assets/sfx/start_game.ogg");
const MOVE_LEFT_OGG: &[u8] = include_bytes!("../assets/sfx/move_attached_left_1.ogg");
const MOVE_RIGHT_OGG: &[u8] = include_bytes!("../assets/sfx/move_attached_right_1.ogg");
const ROTATE_LEFT_OGG: &[u8] = include_bytes!("../assets/sfx/move_attached_rotate_left_1.ogg");
const ROTATE_RIGHT_OGG: &[u8] = include_bytes!("../assets/sfx/move_attached_rotate_right_1.ogg");
const FREEZE_OGG: &[u8] = include_bytes!("../assets/sfx/shape_sides_close.ogg");
const UNFREEZE_OGG: &[u8] = include_bytes!("../assets/sfx/shape_sides_open.ogg");

/// Headroom-safe relative gains so the primary strike (`insert_main.ogg`) keeps its
/// full attack, reaction/UI SFX stay crisp and clearly above the music bed, and
/// simultaneous wave mixes never clip unity.
pub const STRIKE_GAIN: f32 = 0.90;
pub const DEATH_SINGLE_GAIN: f32 = 0.45;
pub const DEATH_DOUBLE_GAIN: f32 = 0.54;
pub const PAIN_GAIN: f32 = 0.85;
pub const STATUS_GAIN: f32 = 0.65;
pub const STATUS_REMOVE_GAIN: f32 = 0.78;
pub const BUFF_GAIN: f32 = 0.72;
pub const REMOTE_ATTACK_GAIN: f32 = 0.60;
pub const ABSORB_GAIN: f32 = 0.55;
pub const FACE_HIT_GAIN: f32 = 0.62;
pub const MERGE_GAIN: f32 = 0.62;
pub const CLICK_GAIN: f32 = 0.65;
pub const COIN_GAIN: f32 = 0.65;
pub const SELL_GAIN: f32 = 0.60;
pub const LEVEL_UP_GAIN: f32 = 0.72;
pub const REROLL_GAIN: f32 = 0.78;
pub const FREEZE_GAIN: f32 = 2.00;
pub const MOVE_GAIN: f32 = 0.85;
pub const AXIS_TOGGLE_GAIN: f32 = 1.15;
pub const BATTLE_START_GAIN: f32 = 1.90;
pub const START_RUN_GAIN: f32 = 0.62;
pub const VICTORY_GAIN: f32 = 1.90;
pub const WIN_GAME_GAIN: f32 = 0.75;
pub const DEFEAT_GAIN: f32 = 0.62;
pub const DRAW_GAIN: f32 = 1.90;
pub const WINDUP_GAIN: f32 = 0.22;
pub const SURVIVE_GAIN: f32 = 0.28;
pub const STEP_UP_GAIN: f32 = 0.30;

/// Per-track RMS trims (`target_rms = 0.032` at slider 1.0) so all 9 music themes
/// sit at the same gentle background bed (~12 dB under SFX at default `music_volume = 0.35`).
pub const MUSIC_TRACK_TRIMS: [f32; 9] = [
    0.317, // game theme 1.ogg (raw rms 0.1009)
    0.252, // game theme 2.ogg (raw rms 0.1268)
    0.444, // game theme 3.ogg (raw rms 0.0720)
    0.352, // game theme 4.ogg (raw rms 0.0910)
    0.214, // game theme 5.ogg (raw rms 0.1492)
    0.205, // game theme 6.ogg (raw rms 0.1561)
    0.163, // game theme 7.ogg (raw rms 0.1964)
    0.246, // game theme 8.ogg (raw rms 0.1302)
    0.302, // game theme 9.ogg (raw rms 0.1058)
];

pub fn music_track_trim(path: &std::path::Path) -> f32 {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let idx = stem
        .rsplit_once(' ')
        .and_then(|(_, n)| n.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1));
    idx.and_then(|i| MUSIC_TRACK_TRIMS.get(i).copied())
        .unwrap_or(0.25)
}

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

/// Positive stat gain uses the 2024 warm Duamo synth (`insert_start.ogg`),
/// matching 2024 Arena's `audio_status_add` instead of the brighter 2022 chime.
pub fn buff_clip() -> &'static StereoClip {
    status_clip()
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

pub fn click_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(CLICK_OGG))
}

pub fn coin_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(COIN_OGG))
}

pub fn level_up_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(LEVEL_UP_OGG))
}

pub fn field_open_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(FIELD_OPEN_OGG))
}

pub fn field_complete_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(FIELD_COMPLETE_OGG))
}

pub fn field_close_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(FIELD_CLOSE_OGG))
}

pub fn lose_game_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(LOSE_GAME_OGG))
}

pub fn win_game_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(WIN_GAME_OGG))
}

pub fn start_game_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(START_GAME_OGG))
}

pub fn move_left_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(MOVE_LEFT_OGG))
}

pub fn move_right_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(MOVE_RIGHT_OGG))
}

pub fn rotate_left_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(ROTATE_LEFT_OGG))
}

pub fn rotate_right_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(ROTATE_RIGHT_OGG))
}

pub fn freeze_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(FREEZE_OGG))
}

pub fn unfreeze_clip() -> &'static StereoClip {
    static CLIP: OnceLock<StereoClip> = OnceLock::new();
    CLIP.get_or_init(|| decode_ogg_stereo(UNFREEZE_OGG))
}

#[cfg(not(target_arch = "wasm32"))]
const VOICE_SLOTS: usize = 15;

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
    Ui = 12,
    Shop = 13,
    Jingle = 14,
}

const BATTLE_SLOTS: [VoiceSlot; 12] = [
    VoiceSlot::Strike,
    VoiceSlot::Windup,
    VoiceSlot::Death,
    VoiceSlot::Support,
    VoiceSlot::Pain,
    VoiceSlot::Status,
    VoiceSlot::StatusRemove,
    VoiceSlot::Buff,
    VoiceSlot::RemoteAttack,
    VoiceSlot::Absorb,
    VoiceSlot::FaceHit,
    VoiceSlot::Merge,
];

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
    LevelUp,
    Click,
    Coin,
    Sell,
    Reroll,
    Freeze,
    Unfreeze,
    MoveLeft,
    MoveRight,
    AxisToggle,
    BattleStart,
    StartRun,
    Victory,
    WinGame,
    Defeat,
    Draw,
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
            Self::LevelUp => "level_up",
            Self::Click => "click",
            Self::Coin => "coin",
            Self::Sell => "sell",
            Self::Reroll => "reroll",
            Self::Freeze => "freeze",
            Self::Unfreeze => "unfreeze",
            Self::MoveLeft => "move_left",
            Self::MoveRight => "move_right",
            Self::AxisToggle => "axis_toggle",
            Self::BattleStart => "battle_start",
            Self::StartRun => "start_run",
            Self::Victory => "victory",
            Self::WinGame => "win_game",
            Self::Defeat => "defeat",
            Self::Draw => "draw",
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
            Self::Click
            | Self::Freeze
            | Self::Unfreeze
            | Self::MoveLeft
            | Self::MoveRight
            | Self::AxisToggle => VoiceSlot::Ui,
            Self::Coin | Self::Sell | Self::Reroll => VoiceSlot::Shop,
            Self::LevelUp
            | Self::BattleStart
            | Self::StartRun
            | Self::Victory
            | Self::WinGame
            | Self::Defeat
            | Self::Draw => VoiceSlot::Jingle,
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
            // Positive stats gain sits cleanly at 1.0x; debuffs drop slightly darker while sharing the synth voice.
            Self::Status => 0.88,
            Self::Sell => 0.88,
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
            Self::LevelUp => LEVEL_UP_GAIN,
            Self::Click => CLICK_GAIN,
            Self::Coin => COIN_GAIN,
            Self::Sell => SELL_GAIN,
            Self::Reroll => REROLL_GAIN,
            Self::Freeze | Self::Unfreeze => FREEZE_GAIN,
            Self::MoveLeft | Self::MoveRight => MOVE_GAIN,
            Self::AxisToggle => AXIS_TOGGLE_GAIN,
            Self::BattleStart => BATTLE_START_GAIN,
            Self::StartRun => START_RUN_GAIN,
            Self::Victory => VICTORY_GAIN,
            Self::WinGame => WIN_GAME_GAIN,
            Self::Defeat => DEFEAT_GAIN,
            Self::Draw => DRAW_GAIN,
            Self::Windup => WINDUP_GAIN,
            Self::Survive => SURVIVE_GAIN,
            Self::StepUp => STEP_UP_GAIN,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn discover_music_tracks() -> Vec<std::path::PathBuf> {
    let candidates = [
        std::path::PathBuf::from("game/assets/music"),
        std::path::PathBuf::from("assets/music"),
        std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/music")),
    ];
    for dir in candidates {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut tracks: Vec<std::path::PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("ogg"))
            })
            .collect();
        if !tracks.is_empty() {
            tracks.sort();
            return tracks;
        }
    }
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
struct OggStreamingSource {
    reader: lewton::inside_ogg::OggStreamReader<std::io::BufReader<std::fs::File>>,
    sample_rate: u32,
    channels: u16,
    buf: std::collections::VecDeque<f32>,
    eof: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl OggStreamingSource {
    fn open(path: &std::path::Path) -> Option<Self> {
        let file = std::fs::File::open(path).ok()?;
        let reader =
            lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(file)).ok()?;
        let sample_rate = reader.ident_hdr.audio_sample_rate;
        let channels = reader.ident_hdr.audio_channels.max(1) as u16;
        Some(Self {
            reader,
            sample_rate,
            channels,
            buf: std::collections::VecDeque::with_capacity(8192),
            eof: false,
        })
    }

    fn refill(&mut self) {
        while self.buf.is_empty() && !self.eof {
            match self.reader.read_dec_packet_generic::<Vec<Vec<f32>>>() {
                Ok(Some(pkt)) => {
                    if pkt.is_empty() || pkt[0].is_empty() {
                        continue;
                    }
                    if self.channels == 1 || pkt.len() == 1 {
                        for &s in &pkt[0] {
                            self.buf.push_back(s);
                            self.buf.push_back(s);
                        }
                    } else {
                        for (&l, &r) in pkt[0].iter().zip(&pkt[1]) {
                            self.buf.push_back(l);
                            self.buf.push_back(r);
                        }
                    }
                }
                Ok(None) | Err(_) => {
                    self.eof = true;
                }
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Iterator for OggStreamingSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.buf.is_empty() {
            self.refill();
        }
        self.buf.pop_front()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl rodio::Source for OggStreamingSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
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
    StopSlots(&'static [VoiceSlot]),
    StopAllSfx,
    SyncMusic {
        active: bool,
        volume: f32,
    },
}

#[derive(Resource, Default)]
pub struct AudioEngine {
    unlocked: bool,
    cues_played: usize,
    last_music: Option<(bool, u8)>,
    #[cfg(not(target_arch = "wasm32"))]
    native: Option<std::sync::mpsc::Sender<NativeCmd>>,
}

impl AudioEngine {
    pub fn unlock(&mut self) {
        if self.unlocked {
            return;
        }
        self.unlocked = true;
        // Pre-decode core battle/UI stereo recordings on first user gesture so onset is instant.
        let _ = strike_clip();
        let _ = death_clip();
        let _ = pain_clip();
        let _ = status_clip();
        let _ = status_remove_clip();
        let _ = remote_attack_clip();
        let _ = absorb_clip();
        let _ = face_hit_clip();
        let _ = merge_clip();
        let _ = click_clip();
        let _ = coin_clip();
        #[cfg(target_arch = "wasm32")]
        web_unlock_audio();
    }

    pub fn unlocked(&self) -> bool {
        self.unlocked
    }

    pub fn cues_played(&self) -> usize {
        self.cues_played
    }

    /// Silence all active SFX voices (background music is controlled separately via `sync_music`).
    pub fn stop_all(&mut self) {
        #[cfg(target_arch = "wasm32")]
        web_stop_audio(-1);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(tx) = &self.native {
            let _ = tx.send(NativeCmd::StopAllSfx);
        }
    }

    /// Choke a prior exchange's battle tails when a fresh replay starts, without cutting
    /// start-battle jingles (`field_open.ogg`) or background music.
    pub fn stop_for_replay(&mut self) {
        #[cfg(target_arch = "wasm32")]
        for slot in BATTLE_SLOTS {
            web_stop_audio(slot as i32);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(tx) = &self.native {
            let _ = tx.send(NativeCmd::StopSlots(&BATTLE_SLOTS));
        }
    }

    /// Keep shuffled 2024 background music (`game theme 1..9.ogg`) synced with mute & volume.
    pub fn sync_music(
        &mut self,
        muted: bool,
        music_muted: bool,
        master_volume: f32,
        music_volume: f32,
        force_poll: bool,
    ) {
        if !self.unlocked {
            return;
        }
        let active = !muted && !music_muted;
        let effective = if active {
            (master_volume.clamp(0.0, 1.0) * music_volume.clamp(0.0, 1.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let key = (active && effective > 0.001, (effective * 100.0).round() as u8);
        if !force_poll && self.last_music == Some(key) {
            return;
        }
        self.last_music = Some(key);

        #[cfg(target_arch = "wasm32")]
        web_update_music(key.0, effective);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let tx = self.ensure_native();
            let _ = tx.send(NativeCmd::SyncMusic {
                active: key.0,
                volume: effective,
            });
        }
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
        let gain = (master * cue.relative_gain()).clamp(0.0, 2.5);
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
            Cue::LevelUp => self.dispatch_clip(slot, level_up_clip(), gain, rate, cue.name()),
            Cue::Click => self.dispatch_clip(slot, click_clip(), gain, rate, cue.name()),
            Cue::Coin | Cue::Sell => self.dispatch_clip(slot, coin_clip(), gain, rate, cue.name()),
            Cue::Reroll => self.dispatch_clip(slot, rotate_left_clip(), gain, rate, cue.name()),
            Cue::Freeze => self.dispatch_clip(slot, freeze_clip(), gain, rate, cue.name()),
            Cue::Unfreeze => self.dispatch_clip(slot, unfreeze_clip(), gain, rate, cue.name()),
            Cue::MoveLeft => self.dispatch_clip(slot, move_left_clip(), gain, rate, cue.name()),
            Cue::MoveRight => self.dispatch_clip(slot, move_right_clip(), gain, rate, cue.name()),
            Cue::AxisToggle => {
                self.dispatch_clip(slot, rotate_right_clip(), gain, rate, cue.name())
            }
            Cue::BattleStart => {
                self.dispatch_clip(slot, field_open_clip(), gain, rate, cue.name())
            }
            Cue::StartRun => self.dispatch_clip(slot, start_game_clip(), gain, rate, cue.name()),
            Cue::Victory => self.dispatch_clip(slot, field_complete_clip(), gain, rate, cue.name()),
            Cue::WinGame => self.dispatch_clip(slot, win_game_clip(), gain, rate, cue.name()),
            Cue::Defeat => self.dispatch_clip(slot, lose_game_clip(), gain, rate, cue.name()),
            Cue::Draw => self.dispatch_clip(slot, field_close_clip(), gain, rate, cue.name()),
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
    fn ensure_native(&mut self) -> &std::sync::mpsc::Sender<NativeCmd> {
        self.native.get_or_insert_with(|| {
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
                    let mut playlist = discover_music_tracks();
                    // Fisher-Yates shuffle seeded by system clock (matches 2024 shuffled bg playlist).
                    if playlist.len() > 1 {
                        let mut seed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0x9E37_79B9_u64, |d| d.as_nanos() as u64)
                            | 1;
                        for i in (1..playlist.len()).rev() {
                            seed ^= seed << 13;
                            seed ^= seed >> 7;
                            seed ^= seed << 17;
                            let j = (seed as usize) % (i + 1);
                            playlist.swap(i, j);
                        }
                    }
                    let mut bg_cur: usize = 0;
                    let mut current_track_trim: f32 = 0.25;
                    let mut music_sink: Option<Sink> = None;

                    while let Ok(cmd) = rx.recv() {
                        match cmd {
                            NativeCmd::StopAllSfx => {
                                for sink in sinks.iter_mut() {
                                    if let Some(s) = sink.take() {
                                        s.stop();
                                    }
                                }
                            }
                            NativeCmd::StopSlots(list) => {
                                for &slot in list {
                                    if let Some(s) =
                                        sinks.get_mut(slot as usize).and_then(Option::take)
                                    {
                                        s.stop();
                                    }
                                }
                            }
                            NativeCmd::StopSlot(idx) => {
                                if let Some(s) = sinks.get_mut(idx).and_then(Option::take) {
                                    s.stop();
                                }
                            }
                            NativeCmd::SyncMusic { active, volume } => {
                                if !active || volume <= 0.001 {
                                    if let Some(sink) = &music_sink {
                                        sink.pause();
                                    }
                                    continue;
                                }
                                let needs_track = music_sink.as_ref().is_none_or(Sink::empty);
                                if needs_track && !playlist.is_empty() {
                                    let path = &playlist[bg_cur % playlist.len()];
                                    bg_cur = (bg_cur + 1) % playlist.len();
                                    let trim = music_track_trim(path);
                                    if let Some(src) = OggStreamingSource::open(path) {
                                        if let Some(old) = music_sink.take() {
                                            old.stop();
                                        }
                                        if let Ok(sink) = Sink::try_new(&handle) {
                                            current_track_trim = trim;
                                            sink.set_volume((volume * trim).clamp(0.0, 1.0));
                                            sink.append(src);
                                            sink.play();
                                            music_sink = Some(sink);
                                        }
                                    }
                                } else if let Some(sink) = &music_sink {
                                    sink.set_volume((volume * current_track_trim).clamp(0.0, 1.0));
                                    sink.play();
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
        })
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
        let tx = self.ensure_native();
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

    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = globalThis, js_name = arenaUpdateMusic)]
    fn web_update_music(active: bool, volume: f32);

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
/// Primary strike, battle reactions, and shop/run actions always use Maks's original 2024 recordings.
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

pub fn map_cue(cue: TimelineCue) -> Cue {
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
        assert_ne!(strike.left, strike.right, "strike must preserve stereo");
        let strike_peak = strike.peak();
        assert!(
            strike_peak > 0.70 && strike_peak < 0.98,
            "unexpected strike peak: {strike_peak}"
        );
        let onset = strike
            .left
            .iter()
            .zip(&strike.right)
            .position(|(l, r)| l.abs().max(r.abs()) > 0.05)
            .expect("missing strike onset");
        assert!(onset < 88, "strike onset delayed: {onset} frames");

        assert_eq!(Cue::Impact { survived: false }.playback_rate(1.0), 1.0);
        assert_eq!(Cue::Impact { survived: true }.playback_rate(1.0), 1.0);

        let death = death_clip();
        assert_eq!(death.sample_rate, 48_000);
        assert_eq!(death.left.len(), death.right.len());
        assert!(death.left.len() > 30_000);
        assert!(death.peak() > 0.20 && death.peak() < 0.95);
        assert!(
            death.rms() * DEATH_DOUBLE_GAIN < strike.rms() * STRIKE_GAIN * 0.5,
            "death cue must stay subordinate to strike"
        );
    }

    #[test]
    fn stats_gain_uses_warm_2024_synth_and_all_2024_sfx_decode_cleanly() {
        // Stats gain (Buff) uses the 2024 Duamo warm synth (`insert_start.ogg`, 44.1 kHz).
        assert_eq!(buff_clip().sample_rate, 44_100);
        assert_eq!(buff_clip().left, status_clip().left);
        assert_eq!(Cue::Buff.playback_rate(1.0), 1.0);
        assert!(Cue::Status.playback_rate(1.0) < Cue::Buff.playback_rate(1.0));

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
            ("click", click_clip(), CLICK_GAIN),
            ("coin", coin_clip(), COIN_GAIN),
            ("level_up", level_up_clip(), LEVEL_UP_GAIN),
            ("field_open", field_open_clip(), BATTLE_START_GAIN),
            ("field_complete", field_complete_clip(), VICTORY_GAIN),
            ("field_close", field_close_clip(), DRAW_GAIN),
            ("lose_game", lose_game_clip(), DEFEAT_GAIN),
            ("win_game", win_game_clip(), WIN_GAME_GAIN),
            ("start_game", start_game_clip(), START_RUN_GAIN),
            ("move_left", move_left_clip(), MOVE_GAIN),
            ("move_right", move_right_clip(), MOVE_GAIN),
            ("rotate_left", rotate_left_clip(), REROLL_GAIN),
            ("rotate_right", rotate_right_clip(), AXIS_TOGGLE_GAIN),
            ("freeze", freeze_clip(), FREEZE_GAIN),
            ("unfreeze", unfreeze_clip(), FREEZE_GAIN),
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
            assert!(peak > 0.03 && peak <= 1.05, "{name} unexpected peak {peak}");
            assert!(
                peak * gain < 0.85,
                "{name} scaled peak {} risks clipping",
                peak * gain
            );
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
    fn background_music_tracks_are_present_streamable_and_stay_under_sfx() {
        let tracks = discover_music_tracks();
        assert_eq!(tracks.len(), 9, "expected all 9 original 2024 music themes");
        let mut src = OggStreamingSource::open(&tracks[0]).expect("open first music track");
        let sample_chunk: Vec<f32> = src.by_ref().take(2048).collect();
        assert_eq!(sample_chunk.len(), 2048);
        assert!(sample_chunk.iter().all(|s| s.is_finite()));

        // At default music_volume (0.35), leveled music RMS (~0.0112) sits >8 dB below SFX (~0.032+).
        let default_music_rms = 0.032 * 0.35;
        for (name, clip, gain) in [
            ("buff", buff_clip(), BUFF_GAIN),
            ("pain", pain_clip(), PAIN_GAIN),
            ("coin", coin_clip(), COIN_GAIN),
            ("face_hit", face_hit_clip(), FACE_HIT_GAIN),
            ("battle_start", field_open_clip(), BATTLE_START_GAIN),
            ("freeze", freeze_clip(), FREEZE_GAIN),
        ] {
            let sfx_rms = clip.rms() * gain;
            assert!(
                sfx_rms > default_music_rms * 2.4,
                "{name} SFX RMS ({sfx_rms:.4}) must sit clearly above default music bed ({default_music_rms:.4})"
            );
        }
    }

    #[test]
    fn worst_case_mix_headroom_stays_below_unity_at_full_volume() {
        let strike_max = strike_clip().peak() * STRIKE_GAIN;
        let death_max = death_clip().peak() * DEATH_DOUBLE_GAIN;
        let survive_max = synthesize_support(Cue::Survive, 1.0, SYNTH_RATE).peak() * SURVIVE_GAIN;
        let step_max = synthesize_support(Cue::StepUp, 1.0, SYNTH_RATE).peak() * STEP_UP_GAIN;
        assert!(
            strike_max + death_max < 0.99,
            "strike+death headroom exceeded: {}",
            strike_max + death_max
        );
        assert!(strike_max * 0.4 + death_max + survive_max + step_max < 0.95);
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
