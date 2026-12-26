//! Arrow vocabulary is shared between the full board and a firing wave.
use super::{
    rules,
    theme::{self, Probe},
};
use arena_core::constellation::Direction;
use bevy_egui::egui::{Align2, Pos2, Ui, vec2};

pub fn words(key: &str, dir: Direction) -> (&'static str, &'static str) {
    let port = rules::port_spec(key, dir).expect("a placed edge has a port");
    let when = match key {
        "wound" => "another ally loses HP",
        "hurt" => "loses HP",
        "strike" => "after strike",
        "shatter" => "Shield breaks",
        "falls" => "ally dies",
        "recovery" => "ally heals",
        "move" => "on move",
        "thorn" if dir == Direction::Down => "on HP loss",
        _ => {
            let label = rules::edge_caption_lines(key, dir).0;
            if label.is_empty() {
                &port.moment
            } else {
                label
            }
        }
    };
    let who = match port.recipient.as_str() {
        "the hurt ally" => "that ally",
        "the shield bearer" => "bearer",
        "the attacker who hurt the ally" | "the attacker who broke the Shield" => "attacker",
        "the opponent just struck" => "opponent",
        "the living previous occupant" => "previous occupant",
        other => other.trim_start_matches("the "),
    };
    (when, who)
}

fn wrapped(text: &str, columns: usize) -> String {
    let mut lines = String::new();
    let mut n = 0;
    for word in text.split_whitespace() {
        if n > 0 && n + 1 + word.len() > columns {
            lines.push('\n');
            n = 0;
        }
        if n > 0 {
            lines.push(' ');
            n += 1;
        }
        lines.push_str(word);
        n += word.len();
    }
    lines
}

pub struct Label<'a> {
    pub key: &'a str,
    pub dir: Direction,
    pub from: Pos2,
    pub to: Pos2,
    pub size: f32,
    pub radius: f32,
    pub pitch: f32,
    pub leftmost: bool,
}
impl Label<'_> {
    pub fn paint(&self, ui: &Ui, probe: &mut Probe) {
        let (when, who) = words(self.key, self.dir);
        let who = format!("to {who}");
        let mid = self.from.lerp(self.to, 0.5);
        let em = self.size * 0.59;
        let (a, b, align1, align2, columns) = if self.from.x == self.to.x {
            // Leave room for the name below the middle circle and the
            // recipient's touch target. Tight rows use the outer node's side.
            let down = self.dir == Direction::Down;
            let rise = (self.from.y - self.to.y).abs();
            let compact = rise < theme::tokens::caption_compact_rise();
            let far = if down {
                self.from.y.max(self.to.y)
            } else {
                self.from.y.min(self.to.y)
            };
            let y = if compact {
                far + (mid.y - far) * 0.16
            } else if down {
                mid.y + theme::tokens::caption_below()
            } else {
                mid.y - theme::tokens::caption_above()
            };
            let dx = if compact || (down && rise < theme::tokens::caption_down_rise()) {
                self.radius + theme::tokens::caption_outer_gap()
            } else {
                theme::tokens::caption_inner_gap()
            };
            let at = Pos2::new(
                mid.x + if self.leftmost { dx } else { -dx },
                y - theme::tokens::well_inset(),
            );
            (
                at,
                at,
                if self.leftmost {
                    Align2::LEFT_BOTTOM
                } else {
                    Align2::RIGHT_BOTTOM
                },
                if self.leftmost {
                    Align2::LEFT_TOP
                } else {
                    Align2::RIGHT_TOP
                },
                ((self.pitch - dx - self.radius - theme::tokens::caption_end_gap()) / em).floor()
                    as usize,
            )
        } else {
            let padding = vec2(0., theme::tokens::caption_text_inset());
            (
                mid - padding,
                mid + padding,
                Align2::CENTER_BOTTOM,
                Align2::CENTER_TOP,
                ((self.pitch
                    - self.radius * 2_f32
                    - if self.pitch >= theme::tokens::caption_wide_pitch() {
                        theme::tokens::caption_inner_gap()
                    } else {
                        theme::tokens::caption_wrap_gap()
                    })
                    / em)
                    .floor() as usize,
            )
        };
        theme::paint_text(
            ui,
            probe,
            a,
            align1,
            wrapped(when, columns),
            theme::font_bold(self.size),
            theme::event_ink(),
        );
        theme::paint_text(
            ui,
            probe,
            b,
            align2,
            wrapped(&who, columns),
            theme::font_regular(self.size),
            theme::recipient_ink(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_recipient_stays_between_the_touch_targets() {
        use bevy_egui::egui::{CentralPanel, Context, RawInput, Rect, Vec2, pos2};

        let ctx = Context::default();
        let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
        for (pitch, radius, size) in [(92., 15., 11.), (116., 19., 11.), (149., 22., 13.)] {
            let from = pos2(50., 100.);
            let to = from + vec2(pitch, 0.);
            let _ = ctx.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let mut probe = Probe::default();
                    Label {
                        key: "move",
                        dir: Direction::Right,
                        from,
                        to,
                        size,
                        radius,
                        pitch,
                        leftmost: true,
                    }
                    .paint(ui, &mut probe);
                    assert_eq!(probe.text_rects.len(), 2);
                    assert_eq!(
                        probe.text_rects[1].0.replace('\n', " "),
                        "to previous occupant"
                    );
                    for (word, x, y, x1, y1, ..) in probe.text_rects {
                        let text = Rect::from_min_max(pos2(x, y), pos2(x1, y1));
                        for p in [from, to] {
                            let target = Rect::from_center_size(
                                p,
                                Vec2::splat(theme::touch_size().max(radius * 2.)),
                            );
                            assert!(
                                !text.intersects(target),
                                "{word} touches {p:?} at pitch {pitch}"
                            );
                        }
                    }
                });
            });
        }
    }

    #[test]
    fn long_recipients_wrap_on_word_boundaries() {
        let (_, who) = words("move", Direction::Right);
        assert_eq!(wrapped(who, 9), "previous\noccupant");
        assert_eq!(
            words("wound", Direction::Right),
            ("another ally loses HP", "that ally")
        );
    }
}
