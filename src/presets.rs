//! Quick playtest encounter presets (mission games#16, slice 5).
//!
//! Preset 0 (`Standard`) matches the walk's default table: empty your lanes and `ENEMY_TEAM`
//! across from them. Presets 1–2 showcase pure foundation-card matchups. Preset 3 (`Heavy Stack`)
//! stress-tests the live tabletop with deep unit stacks (`+N more`) and four distinct lane auras
//! (`+N auras`) plus a full Team Flank, all run through the real deterministic battle engine.

use crate::{
    battle::{
        AuraHook, AuraSpec, AuraWhen, Effect, Inherit, LanePlace, SummonAt, Team, TeamPlace,
        Trigger, UnitSpec,
    },
    cards::{CardColor, Token, aura_named, token_spec},
    layout::LANES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKind {
    Standard,
    Vanguard,
    PackAndCrypt,
    HeavyStack,
}

#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub kind: PresetKind,
    /// CLI slug (`--preset standard|vanguard|pack|stress`).
    pub slug: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    /// Brief note shown in the Beat Log during Prep.
    pub prep_note: &'static str,
    /// Cards placed into your lanes on load (empty = clear lanes back to the tray).
    pub you: [Option<&'static str>; LANES],
    /// Enemy lineup placed into enemy lanes on load.
    pub enemy: [Option<&'static str>; LANES],
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        kind: PresetKind::Standard,
        slug: "standard",
        name: "Standard",
        subtitle: "Walk lineup · drag your own",
        prep_note: "Drag cards from the tray into your five lanes, then Fight.",
        you: [None, None, None, None, None],
        enemy: [
            Some("Dual Wielder"),
            Some("Lich"),
            Some("Necromancer"),
            Some("Knight"),
            None,
        ],
    },
    Preset {
        kind: PresetKind::Vanguard,
        slug: "vanguard",
        name: "Vanguard",
        subtitle: "Shields, Armor & Vengeance",
        prep_note: "Shields, Team Flank banners, Mimic copy & Archer tempo. Press Fight or tweak lanes.",
        you: [
            Some("Knight"),
            Some("Captain"),
            Some("Reaper"),
            Some("Mimic"),
            Some("Archer"),
        ],
        enemy: [
            Some("Dual Wielder"),
            Some("Lich"),
            Some("Necromancer"),
            Some("Knight"),
            Some("Captain"),
        ],
    },
    Preset {
        kind: PresetKind::PackAndCrypt,
        slug: "pack",
        name: "Pack & Crypt",
        subtitle: "Summons, Lich & Egg hatch",
        prep_note: "Wolf stacks, Dragon Egg hatch, Apprentice inheritance & Lich crypt summons.",
        you: [
            Some("Beastmaster"),
            Some("Pack Leader"),
            Some("Dragon Egg"),
            Some("Necromancer"),
            Some("Apprentice"),
        ],
        enemy: [
            Some("Knight"),
            Some("Lich"),
            Some("Beastmaster"),
            Some("Dual Wielder"),
            Some("Necromancer"),
        ],
    },
    Preset {
        kind: PresetKind::HeavyStack,
        slug: "stress",
        name: "Heavy Stack",
        subtitle: "Stress · +N more & +N auras",
        prep_note: "Stress test: 5+ unit stacks (+N more), 4 lane auras (+N auras) & full Team Flank.",
        you: [
            Some("Pack Leader"),
            Some("Knight"),
            Some("Beastmaster"),
            Some("Captain"),
            Some("Reaper"),
        ],
        enemy: [
            Some("Knight"),
            Some("Lich"),
            Some("Necromancer"),
            Some("Pack Leader"),
            Some("Captain"),
        ],
    },
];

pub fn preset_by_slug(slug: &str) -> Option<usize> {
    let s = slug.trim().to_ascii_lowercase();
    PRESETS.iter().position(|p| {
        p.slug == s
            || p.name.to_ascii_lowercase() == s
            || (s == "heavy" && p.kind == PresetKind::HeavyStack)
            || (s == "swarm" && p.kind == PresetKind::PackAndCrypt)
    })
}

/// Display metadata for any aura shown in the UI: foundation auras first, then stress auras.
#[derive(Debug, Clone, Copy)]
pub struct AuraVisual {
    pub color: CardColor,
    pub text: &'static str,
}

pub fn aura_visual(name: &str) -> Option<AuraVisual> {
    if let Some(def) = aura_named(name) {
        return Some(AuraVisual {
            color: def.color,
            text: def.text,
        });
    }
    Some(match name {
        "Ward" => AuraVisual {
            color: CardColor::Cobalt,
            text: "Strikes on this lane deal [d:1 less damage] (min 1). Uses 1 charge.",
        },
        "Thorns" => AuraVisual {
            color: CardColor::Emerald,
            text: "Attackers striking this lane take [d:1 damage] back. Uses 1 charge.",
        },
        "Fury" => AuraVisual {
            color: CardColor::Crimson,
            text: "Strikes from this lane deal [p:+1 PWR]. Uses 1 charge.",
        },
        "Rally" => AuraVisual {
            color: CardColor::Emerald,
            text: "[t:Start of round:] your units gain [p:+1 PWR]. Uses 1 charge.",
        },
        _ => return None,
    })
}

fn lane_aura(name: &str, charges: u32, hook: AuraHook) -> Effect {
    Effect::AddLaneAura {
        aura: AuraSpec::new(name, Some(charges), vec![hook]),
        place: LanePlace::Mine,
    }
}

fn stress_lane_auras(spec: UnitSpec, include_shield: bool) -> UnitSpec {
    let mut s = spec;
    if include_shield {
        s = s.with(
            Trigger::StartOfBattle,
            lane_aura("Shield", 3, AuraHook::Absorb),
        );
    }
    s.with(
        Trigger::StartOfBattle,
        lane_aura("Ward", 2, AuraHook::Reduce { by: 1, min: 1 }),
    )
    .with(
        Trigger::StartOfBattle,
        lane_aura("Thorns", 2, AuraHook::Thorns(1)),
    )
    .with(
        Trigger::StartOfBattle,
        lane_aura("Fury", 2, AuraHook::Empower(1)),
    )
}

fn extra_summon(token: Token, strikes_twice: bool) -> Effect {
    Effect::Summon {
        unit: Box::new(token_spec(token, strikes_twice)),
        inherit: Inherit::No,
        at: SummonAt::MyLane,
    }
}

/// Applies encounter-level engine modifiers for stress presets (a no-op for standard matchups).
/// Keeps the 12 foundation `CardDef`s untouched while exercising `+N more` (5+ deep stacks)
/// and `+N auras` (4 distinct lane auras + 3 team auras) through the real battle engine.
pub fn apply_encounter_modifiers(preset_idx: usize, teams: &mut [Team; 2]) {
    let Some(preset) = PRESETS.get(preset_idx) else {
        return;
    };
    if preset.kind != PresetKind::HeavyStack {
        return;
    }

    // You lane 1 (Pack Leader): 3 extra Wolves at Start of Battle (+1 at Round 1 = 5-deep stack,
    // `+2 more`) AND 4 distinct lane auras (`+2 auras`) — 8 total lines (within `MAX_LINES`).
    if let Some(u) = teams[0][0].take() {
        let u = u
            .with(Trigger::StartOfBattle, extra_summon(Token::Wolf, true))
            .with(Trigger::StartOfBattle, extra_summon(Token::Wolf, true))
            .with(Trigger::StartOfBattle, extra_summon(Token::Wolf, true));
        teams[0][0] = Some(stress_lane_auras(u, true));
    }

    // You lane 2 (Knight already adds Shield ×2): add Ward, Thorns, Fury → 4 lane auras (`+2 auras`).
    if let Some(u) = teams[0][1].take() {
        teams[0][1] = Some(stress_lane_auras(u, false));
    }

    // You lane 3 (Beastmaster): adds a 3rd Team Flank aura (`Rally ×3`) so all 3 flank slots fill.
    if let Some(u) = teams[0][2].take() {
        teams[0][2] = Some(u.with(
            Trigger::StartOfBattle,
            Effect::AddTeamAura {
                aura: AuraSpec::new(
                    "Rally",
                    Some(3),
                    vec![AuraHook::Rally {
                        when: AuraWhen::StartOfRound,
                        pwr: 1,
                        hp: 0,
                    }],
                ),
                place: TeamPlace::Mine,
            },
        ));
    }

    // Enemy lane 1 (Knight already adds Shield ×2): add Ward, Thorns, Fury → 4 lane auras (`+2 auras`).
    if let Some(u) = teams[1][0].take() {
        teams[1][0] = Some(stress_lane_auras(u, false));
    }

    // Enemy lane 2 (Lich): 3 extra Skeletons at Start of Battle → 4-deep stack (`+1 more`,
    // growing as Lich raises more Skeletons) so the Enemy top-margin cap is exercised too.
    if let Some(u) = teams[1][1].take() {
        teams[1][1] = Some(
            u.with(Trigger::StartOfBattle, extra_summon(Token::Skeleton, false))
                .with(Trigger::StartOfBattle, extra_summon(Token::Skeleton, false))
                .with(Trigger::StartOfBattle, extra_summon(Token::Skeleton, false)),
        );
    }
}

/// Runs a preset's default matchup directly through the headless engine (used by tests).
#[cfg(test)]
pub fn run_preset_battle(preset_idx: usize) -> crate::battle::Battle {
    use crate::cards::foundation_cards;
    let defs = foundation_cards();
    let find = |name: &str| {
        defs.iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("preset references unknown card {name}"))
            .unit_spec()
    };
    let p = &PRESETS[preset_idx];
    let you: Team = if p.you.iter().all(|s| s.is_none()) {
        std::array::from_fn(|i| Some(defs[i].unit_spec()))
    } else {
        p.you.map(|n| n.map(find))
    };
    let enemy: Team = p.enemy.map(|n| n.map(find));
    let mut teams = [you, enemy];
    apply_encounter_modifiers(preset_idx, &mut teams);
    crate::battle::fight(&teams[0], &teams[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{self, AuraScope, Side};
    use crate::cards::{ENEMY_TEAM, foundation_cards};
    use crate::replay::{Table, beats};

    #[test]
    fn standard_preset_matches_the_walk_enemy_team() {
        let defs = foundation_cards();
        let expected: [Option<&str>; LANES] = ENEMY_TEAM.map(|i| i.map(|idx| defs[idx].name));
        assert_eq!(PRESETS[0].enemy, expected);
        assert!(PRESETS[0].you.iter().all(|s| s.is_none()));
    }

    #[test]
    fn every_preset_references_real_cards_and_finishes() {
        for (i, p) in PRESETS.iter().enumerate() {
            assert_eq!(preset_by_slug(p.slug), Some(i));
            let b = run_preset_battle(i);
            assert!(b.rounds <= battle::MAX_ROUNDS, "{} exceeded max rounds", p.name);
            assert!(!b.events.is_empty());
        }
    }

    #[test]
    fn heavy_stack_preset_exercises_both_unit_stack_and_aura_caps() {
        let idx = preset_by_slug("stress").unwrap();
        let b = run_preset_battle(idx);
        let bs = beats(&b.events);
        let mut t = Table::new(&b.events);

        let mut max_you_stack = 0usize;
        let mut max_enemy_stack = 0usize;
        let mut max_you_lane_auras = 0usize;
        let mut max_enemy_lane_auras = 0usize;
        let mut max_you_team_auras = 0usize;

        for beat in &bs {
            t.purge_spent();
            for e in &b.events[beat.range.clone()] {
                t.apply(e);
            }
            for lane in 0..LANES {
                max_you_stack = max_you_stack.max(t.stack(Side::You, lane).len());
                max_enemy_stack = max_enemy_stack.max(t.stack(Side::Enemy, lane).len());
                max_you_lane_auras = max_you_lane_auras
                    .max(t.auras(AuraScope::Lane { side: Side::You, lane }).len());
                max_enemy_lane_auras = max_enemy_lane_auras
                    .max(t.auras(AuraScope::Lane { side: Side::Enemy, lane }).len());
            }
            max_you_team_auras = max_you_team_auras
                .max(t.auras(AuraScope::Team { side: Side::You }).len());
        }

        // Top + 2 buried = 3 visible -> depth >= 5 guarantees `+2 more` on You, >= 4 (`+1 more`) on Enemy.
        assert!(max_you_stack >= 5, "you stack depth {max_you_stack}");
        assert!(max_enemy_stack >= 4, "enemy stack depth {max_enemy_stack}");
        // 2 visible tabs -> 4 distinct lane auras guarantees `+2 auras` on both sides.
        assert!(max_you_lane_auras >= 4, "you lane auras {max_you_lane_auras}");
        assert!(max_enemy_lane_auras >= 4, "enemy lane auras {max_enemy_lane_auras}");
        // Full Team Flank: Armor, Vengeance, Rally.
        assert!(max_you_team_auras >= 3, "you team auras {max_you_team_auras}");
    }

    #[test]
    fn every_stress_aura_has_visual_metadata() {
        for name in ["Shield", "Armor", "Vengeance", "Ward", "Thorns", "Fury", "Rally"] {
            let v = aura_visual(name).unwrap_or_else(|| panic!("missing visual for {name}"));
            assert!(!crate::rich_text::plain_text(v.text).contains('['), "{name}");
        }
    }
}
