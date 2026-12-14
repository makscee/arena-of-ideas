//! The same 198 × 278 Open face for offers, previews, owned cards and playback.
use super::*;

pub(super) const RULE_SIZE: f32 = 17.;

#[derive(Clone, Copy)]
pub struct ChainCardFace {
    pub card: Card,
    pub active: bool,
    pub offer: bool,
}

impl ChainCardFace {
    pub fn draw(self, scene: &mut Scene, area: Area) {
        let Area(x, y, w, _) = area;
        let c = self.card;
        let accent = ink(c.id);
        let ivory = if self.active { INK } else { 0xfff7e6 };
        scene.fill(area, 0x0c0b13);
        scene.border(area, 2., accent);
        let tall = c.value >= 1_000;
        let header = if tall { 70. } else { 42. };
        scene.fill(
            Area(x + 2., y + 2., 194., header),
            if self.active { GOLD } else { INK },
        );
        if self.active {
            scene.border(area.inset(-4.), 4., GOLD);
        }
        for px in [x - 1., x + 193.] {
            for py in [y - 1., y + 273.] {
                scene.fill(Area(px, py, 6., 6.), TEXT)
            }
        }

        // A very large chain bonus gets its own header row, never a clipped digit.
        let (field, size) = match c.value {
            0..=99 => (Area(x + 2., y + 2., 35., 42.), 37.),
            100..=999 => (Area(x + 2., y + 2., 35., 42.), 25.),
            _ => (Area(x + 2., y + 39., 194., 31.), 27.),
        };
        scene.items.push((
            field,
            Item::Text(
                if tall {
                    format!("V {}", c.value)
                } else {
                    c.value.to_string()
                },
                size,
                if self.active { INK } else { accent },
                true,
                Type::Value,
            ),
        ));
        scene.title(
            Area(x + 37., y + 2., 124., 42.),
            c.id.def().name,
            if c.id == Id::SunMirror { 24. } else { 26. },
            ivory,
        );
        if !self.offer {
            arrow(scene, x + 178.5, y + 23., c.dir, ivory);
        }

        scene.items.push((
            Area(x + 2., y + 2. + header, 194., 166. - header),
            Item::Portrait(c.id),
        ));
        scene.fill(Area(x + 2., y + 166.5, 194., 1.5), accent);
        let tab = Area(x + 78., y + 157., 42., 21.);
        scene.fill(tab, 0x0c0b13);
        scene.border(tab, 1.5, accent);
        scene.center(
            tab,
            ["", "I", "II", "III", "IV"][c.id.def().tier as usize],
            14.,
            TEXT,
        );

        let line = |top, height| Area(x + 10., y + top, w - 20., height);
        if let Some(donor) = c.donor {
            let mark = Area(x + 8., y + header + 8., 64., 22.);
            scene.fill(mark, GOLD);
            scene.center(mark, "FUSED", 14., INK);
            scene
                .items
                .push((line(179., 46.), Item::Rule(c.id, c.value)));
            scene.fill(line(225., 2.), 0x595568);
            scene
                .items
                .push((line(228., 46.), Item::Rule(donor, c.value)));
        } else {
            scene
                .items
                .push((line(179., 92.), Item::Rule(c.id, c.value)));
        }
    }
}

// One stepped arrow, reflected or transposed about the center of the right cell.
fn arrow(scene: &mut Scene, x: f32, y: f32, dir: Direction, ink: u32) {
    for (offset, width, height) in [
        (-13., 14., 6.),
        (1., 3., 20.),
        (4., 3., 16.),
        (7., 3., 11.),
        (10., 3., 6.),
    ] {
        let offset = if matches!(dir, Direction::Left | Direction::Up) {
            -offset - width
        } else {
            offset
        };
        scene.fill(
            match dir {
                Direction::Left | Direction::Right => {
                    Area(x + offset, y - height / 2., width, height)
                }
                Direction::Up | Direction::Down => Area(x - height / 2., y + offset, height, width),
            },
            ink,
        );
    }
}

// Preserve the canonical clauses. "V" can also refer to another card. Never
// substitute in "Value" or show this card's number as the target's Value.
pub(super) fn rule(id: Id, value: u32) -> Vec<(String, u32)> {
    let source = id.def().rule;
    let mut text = match id {
        // These effects name another card’s Value, or a fixed cost in Value.
        Id::Alchemist | Id::Squire | Id::Overdrive | Id::Parasite => source.to_owned(),
        // Keep the full number in the second header row for extreme bonuses.
        _ if value >= 10_000 => source.to_owned(),
        _ => source
            .replace("twice V", &(value * 2).to_string())
            .replace('V', &value.to_string()),
    };
    // Separate cost from payoff. Keep short targets together at the right edge.
    let before = match id {
        Id::Sculptor => "clockwise",
        Id::Oak | Id::Hollow => "per empty",
        Id::Monument => "per neighbor",
        Id::Banner => "this chain",
        Id::Abundance => "have",
        Id::SunMirror => "for damage",
        Id::Squire => "Copy",
        Id::Eclipse => "gain",
        Id::Axis => "also",
        Id::Pact => "for Shield",
        Id::Overheat => "Charge",
        Id::Weaver => "per Mana",
        Id::Wildfire => "prior",
        Id::Orchard => "Plant",
        Id::Shunt => "for 2",
        Id::Echo => "per 2",
        Id::Tribute => "per ally",
        _ => "",
    };
    if before.is_empty() {
        text = text.replace(". ", ".\n");
    } else {
        text = text.replace(&format!(" {before}"), &format!("\n{before}"));
    }
    let mut spans: Vec<(String, u32)> = Vec::new();
    for word in text.split_inclusive([' ', '\n']) {
        let key = word.trim_end_matches([' ', '\n', '.', ',', ':']);
        let focus = key.contains(|c: char| c.is_ascii_digit())
            || key.contains('½')
            || key.ends_with('V')
            || matches!(
                key,
                "Charge" | "Mana" | "Shield" | "straight" | "gaps" | "weaker" | "clockwise"
            );
        let color = if focus { ink(id) } else { TEXT };
        if let Some((part, prev)) = spans.last_mut()
            && *prev == color
        {
            part.push_str(word);
        } else {
            spans.push((word.to_owned(), color));
        }
    }
    spans
}
