//! The URL stores a position alongside the validated run, never the expanded report.
//! Only a pending fight may settle. A replay can change the view but not the run.
use super::{Host, Phase, Session, egui};
use arena_core::constellation::run::Action;

/// A plain Run checkpoint remains valid. A damaged playback prefix must not
/// silently replace the last save with a new run.
pub(super) fn split(save: &str) -> (Option<f32>, &str) {
    if let Some((at, run)) = save.strip_prefix("watch:").and_then(|s| s.split_once(':'))
        && let Ok(time) = at.parse::<f32>()
        && time.is_finite()
        && time >= 0.
    {
        (Some(time), run)
    } else {
        (None, save)
    }
}

impl Session {
    pub fn enter_ordinary_battle(&mut self, ctx: &egui::Context) -> bool {
        let Some(host) = self.ordinary.as_mut().filter(|h| h.viewing) else {
            return false;
        };
        host.entry_pointer = ctx.pointer_hover_pos();
        let record = host.run.last().expect("viewing requires a fight").clone();
        let replay = host.run.phase() != Phase::Battle;
        let time = host.playhead;
        self.open_record(&record, replay, None);
        if let Some((_, at)) = time {
            self.battle_time = at.min(self.battle.total_duration);
            self.run.beat = self.battle.moment_at(self.battle_time).beat_index;
            self.playing = false;
        }
        true
    }
}

impl Host {
    // At 960×600 the Climb button can be directly over a backliner.
    // Wait for a new hover so the shop click cannot pause the fight.
    pub fn can_hover(&mut self, pointer: Option<egui::Pos2>) -> bool {
        if self.entry_pointer != pointer {
            self.entry_pointer = None;
        }
        self.entry_pointer.is_none()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn checkpoint(&self) -> &str {
        &self.checkpoint
    }

    pub fn checkpoint_battle(&mut self, beat: usize, time: f32, playing: bool) {
        // Save once per beat during playback, and precisely when the player
        // pauses or seeks. Time zero and first contact are both beat zero.
        if let Some((last, at)) = self.playhead
            && (at == time || (playing && beat == last && time > at))
        {
            return;
        }
        if self.run.phase() == Phase::Battle {
            self.run.seek(beat).expect("beat from the same record");
        }
        self.playhead = Some((beat, time));
        self.checkpoint = format!("watch:{time}:{}", self.run.save());
    }

    pub fn exit_battle(&mut self) {
        self.playhead = None;
        if self.run.phase() == Phase::Battle {
            self.apply(Action::Settle);
        } else {
            self.viewing = false;
            self.checkpoint = self.run.save();
        }
    }
}
