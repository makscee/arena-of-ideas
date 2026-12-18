//! Battle clips sample parallel tracks at an absolute, normalized playhead.
//! The exchange owns elapsed time, tuning changes and edge-triggered sound.
use crate::playback::{Ease, FrontPose, HOME};
use bevy::prelude::Vec2;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
enum Binding {
    Recoil,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Curve {
    Fixed(Ease),
    Tuned(Binding),
}

fn linear() -> Curve {
    Curve::Fixed(Ease::Linear)
}
fn one() -> f32 {
    1.
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Track {
    from: f32,
    to: f32,
    #[serde(default)]
    start: f32,
    #[serde(default = "one")]
    duration: f32,
    #[serde(default = "linear")]
    ease: Curve,
}

impl Track {
    pub fn at(&self, time: f32) -> f32 {
        self.sample(time, Ease::Linear)
    }
    fn sample(&self, time: f32, recoil: Ease) -> f32 {
        let ease = match self.ease {
            Curve::Fixed(ease) => ease,
            Curve::Tuned(Binding::Recoil) => recoil,
        };
        let u = (time - self.start) / self.duration;
        self.from + (self.to - self.from) * ease.sample(u)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Death {
    recoil: Track,
    scale: Track,
    dissolve: Track,
    alpha: Track,
    stat_alpha: Track,
    stretch_x: Track,
    stretch_y: Track,
    rotation: Track,
    hide_at: f32,
}

static DEATH: LazyLock<Death> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/animations/death.json"))
        .expect("invalid built-in death clip")
});

pub fn death(time: f32, start: f32, facing: f32, weight: f32, recoil: Ease) -> FrontPose {
    let clip = &*DEATH;
    let sample = |track: &Track| track.sample(time, recoil);
    // The destination depends on the battlefield and the player's Tune settings.
    let knock = 1.0 + (HOME - 1.0) * (0.76 + 0.18 * weight.min(1.85));
    let alpha = sample(&clip.alpha);
    FrontPose {
        distance: start + (knock - start) * sample(&clip.recoil).clamp(0., 1.15),
        scale: sample(&clip.scale),
        dissolve: sample(&clip.dissolve),
        alpha,
        stat_alpha: sample(&clip.stat_alpha),
        stretch: Vec2::new(sample(&clip.stretch_x), sample(&clip.stretch_y)),
        rotation: facing * sample(&clip.rotation),
        visible: time < clip.hide_at && alpha > 0.005,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::RECOIL_EASES;

    #[test]
    fn death_matches_the_original_pose_in_both_scrub_directions() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-6, "{a} vs {b}");
        for ease in RECOIL_EASES {
            for weight in [0.3_f32, 1.45, 2.2] {
                for start in [1., 1.46] {
                    for facing in [-1., 1.] {
                        for i in (0..=1000).chain((0..1000).rev()) {
                            let u = i as f32 / 1000.;
                            let p = death(u, start, facing, weight, ease);
                            let knock = 1. + (HOME - 1.) * (0.76 + 0.18 * weight.min(1.85));
                            near(
                                p.distance,
                                start + (knock - start) * ease.sample(u).clamp(0., 1.15),
                            );
                            near(p.scale, 1. - 0.46 * u * u);
                            near(p.dissolve, u * u);
                            near(p.alpha, 1. - u * u * u);
                            near(p.stat_alpha, (1. - (u - 0.30) / 0.42).clamp(0., 1.));
                            near(p.stretch.x, 1. - 0.16 * u);
                            near(p.stretch.y, 1. + 0.14 * (1. - u));
                            near(p.rotation, -facing * 0.28 * u);
                            assert_eq!(p.visible, u < 0.995);
                        }
                    }
                }
            }
        }
    }
}
