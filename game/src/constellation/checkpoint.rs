//! A paused clock can be between cast and impact, even on beat zero.
use super::Session;

/// A plain Run checkpoint remains valid. A damaged playback prefix must not
/// silently replace the last save with a new run.
pub fn split(save: &str) -> (Option<f32>, &str) {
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

pub fn watch(time: f32, save: &str) -> String {
    format!("watch:{time}:{save}")
}

impl Session {
    pub fn pause_at(&mut self, time: f32) {
        self.battle_time = time.min(self.battle.total_duration);
        self.run.beat = self.battle.moment_at(self.battle_time).beat_index;
        self.playing = false;
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn guided_checkpoint(&self) -> String {
        if self.fusion_review.is_some() {
            return String::new();
        }
        // Reset on a recording opens the untouched formation. Keep URL
        // changes at beat boundaries while running and save exact pauses.
        if (self.record_case || self.f.crowd)
            && (self.battle_time == 0.
                || (self.playing && !self.battle.landed(0, self.battle_time)))
        {
            return String::new();
        }
        let save = self.run.save(&self.f);
        if self.run.screen == super::Screen::Battle && !self.playing {
            watch(self.battle_time, &save)
        } else {
            save
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_flight_and_windup_do_not_land_on_reload() {
        for scene in ["wound", "record-shield-counter", "crowd", "record-crowd"] {
            let mut s = Session::new(scene, "");
            for time in [0.22, 7.88] {
                s.pause_at(time);
                let before = s.battle.moment_at(time);
                let saved = s.guided_checkpoint();
                let restored = Session::new(scene, &saved);
                assert!(!restored.playing);
                assert_eq!(restored.battle_time, time);
                let after = restored.battle.moment_at(restored.battle_time);
                assert_eq!(before.hp, after.hp);
                assert_eq!(before.statuses, after.statuses);
                assert_eq!(before.active, after.active);
                assert_eq!(restored.guided_checkpoint(), saved);
                if scene == "wound" && time == 7.88 {
                    assert_eq!(after.hp.last().unwrap().1, 1);
                    assert_eq!(Session::new("crowd", &saved).battle_time, 0.);
                }
            }
        }
    }
}
