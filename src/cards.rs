use bevy::prelude::*;

/// The five philosophical colors of Arena of Ideas.
/// Regular cards belong to one color; combined cards smoothly blend two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardColor {
    /// Order, Light, Resolve — protection, shields, buffs, formation.
    Gold,
    /// Fury, Spark, Momentum — aggression, burst, tempo, reckless power.
    Crimson,
    /// Mind, Mirror, Precision — copying, disruption, timing, rule-bending.
    Cobalt,
    /// Growth, Wild, Abundance — scaling, summoning, multiplying, evolution.
    Emerald,
    /// Void, Pact, Entropy — death triggers, sacrifice, drain, decay.
    Violet,
}

impl CardColor {
    /// Deep archival print ink for the card's marbled outer border (linear RGBA).
    pub fn ink_linear(self) -> Vec4 {
        let c = match self {
            CardColor::Gold => Color::srgb(0.45, 0.34, 0.14),
            CardColor::Crimson => Color::srgb(0.46, 0.11, 0.12),
            CardColor::Cobalt => Color::srgb(0.11, 0.22, 0.42),
            CardColor::Emerald => Color::srgb(0.08, 0.31, 0.20),
            CardColor::Violet => Color::srgb(0.28, 0.11, 0.39),
        };
        let lin = c.to_linear();
        Vec4::new(lin.red, lin.green, lin.blue, 1.0)
    }

    /// Rich gem accent used for the mono-color divider emblem (linear RGBA).
    pub fn accent_linear(self) -> Vec4 {
        let c = match self {
            CardColor::Gold => Color::srgb(0.84, 0.66, 0.24),
            CardColor::Crimson => Color::srgb(0.82, 0.20, 0.18),
            CardColor::Cobalt => Color::srgb(0.22, 0.56, 0.88),
            CardColor::Emerald => Color::srgb(0.18, 0.68, 0.38),
            CardColor::Violet => Color::srgb(0.62, 0.26, 0.84),
        };
        let lin = c.to_linear();
        Vec4::new(lin.red, lin.green, lin.blue, 1.0)
    }

    pub fn index(self) -> f32 {
        match self {
            CardColor::Gold => 0.0,
            CardColor::Crimson => 1.0,
            CardColor::Cobalt => 2.0,
            CardColor::Emerald => 3.0,
            CardColor::Violet => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    One,
    Two,
    Three,
}

impl Tier {
    pub fn roman(self) -> &'static str {
        match self {
            Tier::One => "I",
            Tier::Two => "II",
            Tier::Three => "III",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CardDef {
    pub name: &'static str,
    pub tier: Tier,
    pub primary: CardColor,
    /// Present for combined dual-color cards.
    pub secondary: Option<CardColor>,
    /// Parent names shown on the divider for combined cards (e.g. "SPORE × HOLLOW").
    pub lineage: Option<&'static str>,
    pub idea_text: &'static str,
    pub pwr: u8,
    pub hp: u8,
    pub author: &'static str,
    pub shader_path: &'static str,
    pub paper_seed: f32,
}

impl CardDef {
    pub fn is_combined(&self) -> bool {
        self.secondary.is_some()
    }
}

/// Starter showcase on Milestone 0's Card Table:
/// all 5 base colors plus Blightbloom (the combined fusion of Spore × Hollow).
pub fn starter_cards() -> Vec<CardDef> {
    vec![
        CardDef {
            name: "Aegis",
            tier: Tier::One,
            primary: CardColor::Gold,
            secondary: None,
            lineage: None,
            idea_text: "The first hit I take each turn deals 0 damage.",
            pwr: 1,
            hp: 5,
            author: "by @maks",
            shader_path: "shaders/portraits/aegis.wgsl",
            paper_seed: 1.7,
        },
        CardDef {
            name: "Ember",
            tier: Tier::One,
            primary: CardColor::Crimson,
            secondary: None,
            lineage: None,
            idea_text: "Hits twice, but deals 1 damage to itself each time.",
            pwr: 3,
            hp: 2,
            author: "by @maks",
            shader_path: "shaders/portraits/ember.wgsl",
            paper_seed: 4.3,
        },
        CardDef {
            name: "Mirror",
            tier: Tier::Two,
            primary: CardColor::Cobalt,
            secondary: None,
            lineage: None,
            idea_text: "At the start of battle, copy the ability of the enemy across from me.",
            pwr: 2,
            hp: 4,
            author: "by @alex",
            shader_path: "shaders/portraits/mirror.wgsl",
            paper_seed: 7.9,
        },
        CardDef {
            name: "Spore",
            tier: Tier::One,
            primary: CardColor::Emerald,
            secondary: None,
            lineage: None,
            idea_text: "When I die, sprout a 1/1 Spore in my place.",
            pwr: 1,
            hp: 3,
            author: "by @kai",
            shader_path: "shaders/portraits/spore.wgsl",
            paper_seed: 11.2,
        },
        CardDef {
            name: "Hollow",
            tier: Tier::Two,
            primary: CardColor::Violet,
            secondary: None,
            lineage: None,
            idea_text: "Whenever any ally dies, I gain +2 Power.",
            pwr: 2,
            hp: 4,
            author: "by @vera",
            shader_path: "shaders/portraits/hollow.wgsl",
            paper_seed: 15.6,
        },
        CardDef {
            name: "Blightbloom",
            tier: Tier::Three,
            primary: CardColor::Emerald,
            secondary: Some(CardColor::Violet),
            lineage: Some("SPORE × HOLLOW"),
            idea_text: "When an ally dies, sprout a 2/2 Spore with its ability.",
            pwr: 2,
            hp: 5,
            author: "by @maks",
            shader_path: "shaders/portraits/blightbloom.wgsl",
            paper_seed: 19.4,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn roman_numerals_are_clean() {
        assert_eq!(Tier::One.roman(), "I");
        assert_eq!(Tier::Two.roman(), "II");
        assert_eq!(Tier::Three.roman(), "III");
    }

    #[test]
    fn starter_set_covers_all_five_colors_and_a_combined_card() {
        let cards = starter_cards();
        assert_eq!(cards.len(), 6);
        let single_colors: HashSet<CardColor> = cards
            .iter()
            .filter(|c| !c.is_combined())
            .map(|c| c.primary)
            .collect();
        assert_eq!(single_colors.len(), 5);
        assert!(cards.iter().any(|c| c.is_combined() && c.lineage.is_some()));
    }
}
