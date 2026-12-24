//! Data-driven battle presentation config and 2024 house/ability color table.
//! Embedded for WASM/opaque-origin builds and hot-reloaded from disk on desktop.
use crate::tier_one::Effect;
use serde::{Deserialize, Serialize};

pub const DEFAULT_BATTLE_JSON: &str = include_str!("../../../game/assets/animations/battle.json");

/// Exact 2024 house colors from `aaa319acf:assets/ron/houses/*.house.ron`.
pub const COLOR_STRENGTH: [u8; 3] = [0xB8, 0x61, 0x25]; // Warriors #B86125
pub const COLOR_VITALITY: [u8; 3] = [0x42, 0xA5, 0xF5]; // Medics #42A5F5
pub const COLOR_WEAKNESS: [u8; 3] = [0x67, 0x3A, 0xB7]; // Witches #673AB7
pub const COLOR_EXPOSE: [u8; 3] = [0xFF, 0xD6, 0x00]; // Rogues #FFD600
pub const COLOR_AMNESIA: [u8; 3] = [0xEA, 0x80, 0xFC]; // Meta #EA80FC
pub const COLOR_DECAY: [u8; 3] = [0x65, 0x8D, 0x1B]; // Death Knights #658D1B
pub const COLOR_MAGIC_MISSILE: [u8; 3] = [0x1E, 0x88, 0xE5]; // Mages #1E88E5
pub const COLOR_SHIELD: [u8; 3] = [0xF0, 0x62, 0x92]; // Paladins #F06292
pub const COLOR_BLESSING: [u8; 3] = [0xFF, 0xF1, 0x76]; // Holy #FFF176
pub const COLOR_GROWTH: [u8; 3] = [0xDC, 0x44, 0x05]; // Dragons #DC4405
pub const COLOR_THORNS: [u8; 3] = [0xEF, 0x6C, 0x00]; // Druids #EF6C00
pub const COLOR_PETRIFY: [u8; 3] = [0xFF, 0xAB, 0x00]; // Alchemists #FFAB00
pub const COLOR_SIPHON: [u8; 3] = [0xBA, 0x00, 0x2F]; // Vampires #BA002F
pub const COLOR_SIPHONED_OUT: [u8; 3] = [0x8E, 0x14, 0x37]; // Deeper Vampires crimson
pub const COLOR_CHARGE: [u8; 3] = [0x00, 0xB0, 0x8B]; // Robots #00B08B
pub const COLOR_ROB: [u8; 3] = [0xFF, 0xD6, 0x00]; // Rogues #FFD600
pub const COLOR_PLAGUE: [u8; 3] = [0x8B, 0xC3, 0x4A]; // Death Knights Plague bright toxic green
pub const COLOR_DOOM: [u8; 3] = [0x7B, 0x1F, 0xA2]; // Warlocks #7B1FA2
pub const COLOR_FULL_COPY: [u8; 3] = [0xF5, 0xF5, 0xF5]; // Shifters #F5F5F5
pub const COLOR_BETRAY: [u8; 3] = [0xEA, 0x80, 0xFC]; // Meta #EA80FC
pub const COLOR_DAMAGE: [u8; 3] = [0xFF, 0x3D, 0x00]; // #FF3D00
pub const COLOR_HEAL: [u8; 3] = [0x64, 0xDD, 0x17]; // pleasure.vfx #64DD17
pub const COLOR_SUMMON: [u8; 3] = [0x80, 0xDE, 0xEA]; // soft cyan summon cue
pub const COLOR_FATIGUE: [u8; 3] = [0xE5, 0x39, 0x35]; // deep ember crimson fatigue cue
pub const COLOR_FEAST: [u8; 3] = [0xE8, 0x54, 0x4B]; // Ability Chains Feast prey crimson
pub const COLOR_REBIRTH: [u8; 3] = [0xFF, 0xB2, 0x6B]; // Ability Chains Rebirth warm amber
pub const COLOR_SWAP: [u8; 3] = [0xB3, 0x8A, 0xFF]; // Ability Chains Swap violet
pub const COLOR_BONE_CANNON: [u8; 3] = [0xE6, 0xD7, 0xB8]; // Ability Chains Bone Cannon ivory

pub fn effect_srgb(effect: Effect) -> [u8; 3] {
    match effect {
        Effect::Strength(_) => COLOR_STRENGTH,
        Effect::Vitality(_) | Effect::Mend(_) => COLOR_VITALITY,
        Effect::Weakness(_) => COLOR_WEAKNESS,
        Effect::Expose(_) => COLOR_EXPOSE,
        Effect::Amnesia(_) | Effect::Betray => COLOR_BETRAY,
        Effect::Decay(_) => COLOR_DECAY,
        Effect::MagicMissile(_) => COLOR_MAGIC_MISSILE,
        Effect::Shield(_) | Effect::SummonGuardianAngel(_) | Effect::LevelDamage(_) => COLOR_SHIELD,
        Effect::Blessing(_) | Effect::BlessingPerLivingEnemy(_) => COLOR_BLESSING,
        Effect::Growth(_) => COLOR_GROWTH,
        Effect::Thorns(_)
        | Effect::ThornsRetaliation(_)
        | Effect::SummonTreant(_)
        | Effect::SummonTreantCapped { .. } => COLOR_THORNS,
        Effect::Petrify(_) => COLOR_PETRIFY,
        Effect::Siphon(_) => COLOR_SIPHON,
        Effect::Charge(_) | Effect::PowerDamage => COLOR_CHARGE,
        Effect::Rob(_) => COLOR_ROB,
        Effect::Plague(_)
        | Effect::PlagueTick(_)
        | Effect::RemovePlague(_)
        | Effect::SummonSkeleton => COLOR_PLAGUE,
        Effect::Doom(_) | Effect::DoomTick | Effect::DoomExpire | Effect::Ritual => COLOR_DOOM,
        Effect::FullCopy => COLOR_FULL_COPY,
        Effect::Summon { .. } => COLOR_SUMMON,
        Effect::Fatigue(_) => COLOR_FATIGUE,
    }
}

pub fn srgb_to_linear([r, g, b]: [u8; 3]) -> [f32; 3] {
    let ch = |v: u8| {
        let x = v as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    [ch(r), ch(g), ch(b)]
}

/// Lift darker house colors (like Witches #673AB7) slightly for dark-background text readability
/// while keeping hue faithful to the 2024 palette.
pub fn text_srgb([r, g, b]: [u8; 3]) -> [u8; 3] {
    let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    let boost = if luma < 120.0 {
        ((120.0 - luma) / 120.0 * 0.42).clamp(0.0, 0.42)
    } else {
        0.12
    };
    let lift = |c: u8| (c as f32 + (255.0 - c as f32) * boost).round() as u8;
    [lift(r), lift(g), lift(b)]
}

fn default_chain_link_step() -> f32 {
    0.18
}

fn default_intro_pause() -> f32 {
    0.90
}

fn default_intro_zoom() -> f32 {
    1.34
}

fn default_handoff_arch() -> f32 {
    1.25
}

fn default_handoff_thickness() -> f32 {
    1.75
}

fn default_handoff_core_ratio() -> f32 {
    0.42
}

fn default_handoff_tail_wipe() -> f32 {
    0.40
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveTiming {
    pub cast_lead: f32,
    pub travel: f32,
    pub impact_hold: f32,
    pub after_death_gap: f32,
    pub recoil_before_waves: f32,
    pub compaction: f32,
    #[serde(default = "default_chain_link_step")]
    pub chain_link_step: f32,
    #[serde(default = "default_intro_pause")]
    pub intro_pause: f32,
    #[serde(default = "default_intro_zoom")]
    pub intro_zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurveLook {
    pub missile_arch: f32,
    pub missile_thickness: f32,
    pub missile_core_ratio: f32,
    pub missile_aa: f32,
    pub missile_core_aa: f32,
    pub missile_tail_wipe: f32,
    pub status_arch: f32,
    pub status_thickness: f32,
    pub status_core_ratio: f32,
    pub status_aa: f32,
    pub status_core_aa: f32,
    pub status_tail_wipe: f32,
    pub damage_arch: f32,
    pub damage_thickness: f32,
    pub damage_duration: f32,
    #[serde(default = "default_handoff_arch")]
    pub handoff_arch: f32,
    #[serde(default = "default_handoff_thickness")]
    pub handoff_thickness: f32,
    #[serde(default = "default_handoff_core_ratio")]
    pub handoff_core_ratio: f32,
    #[serde(default = "default_handoff_tail_wipe")]
    pub handoff_tail_wipe: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitFeedback {
    pub pain_duration: f32,
    pub pain_scale: f32,
    pub pain_flash_alpha: f32,
    pub pain_flash_radius: f32,
    pub buff_duration: f32,
    pub buff_ring_radius: f32,
    pub cast_scale: f32,
    pub dying_alpha: f32,
    pub status_ring_alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextLook {
    pub lifetime: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub dead_alpha: f32,
    pub font_scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleConfig {
    pub wave: WaveTiming,
    pub curves: CurveLook,
    pub units: UnitFeedback,
    pub text: TextLook,
}

impl Default for BattleConfig {
    fn default() -> Self {
        Self::from_json(DEFAULT_BATTLE_JSON).expect("built-in battle.json must be valid")
    }
}

impl BattleConfig {
    pub fn from_json(src: &str) -> Result<Self, serde_json::Error> {
        let mut cfg: Self = serde_json::from_str(src)?;
        cfg.clamp();
        Ok(cfg)
    }

    pub fn to_pretty_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("BattleConfig serializes")
    }

    pub fn clamp(&mut self) {
        self.wave.cast_lead = self.wave.cast_lead.clamp(0.05, 1.0);
        self.wave.travel = self.wave.travel.clamp(0.05, 1.0);
        self.wave.impact_hold = self.wave.impact_hold.clamp(0.05, 1.2);
        self.wave.after_death_gap = self.wave.after_death_gap.clamp(0.0, 0.6);
        self.wave.recoil_before_waves = self.wave.recoil_before_waves.clamp(0.04, 0.5);
        self.wave.compaction = self.wave.compaction.clamp(0.05, 0.6);
        self.wave.chain_link_step = self.wave.chain_link_step.clamp(0.06, 0.45);

        self.curves.missile_arch = self.curves.missile_arch.clamp(0.1, 3.5);
        self.curves.missile_thickness = self.curves.missile_thickness.clamp(0.4, 4.0);
        self.curves.missile_core_ratio = self.curves.missile_core_ratio.clamp(0.0, 0.8);
        self.curves.missile_aa = self.curves.missile_aa.clamp(0.05, 0.95);
        self.curves.missile_core_aa = self.curves.missile_core_aa.clamp(0.05, 0.95);
        self.curves.missile_tail_wipe = self.curves.missile_tail_wipe.clamp(0.08, 1.2);
        self.curves.status_arch = self.curves.status_arch.clamp(0.2, 4.0);
        self.curves.status_thickness = self.curves.status_thickness.clamp(0.4, 4.5);
        self.curves.status_core_ratio = self.curves.status_core_ratio.clamp(0.0, 0.8);
        self.curves.status_aa = self.curves.status_aa.clamp(0.05, 0.95);
        self.curves.status_core_aa = self.curves.status_core_aa.clamp(0.05, 0.95);
        self.curves.status_tail_wipe = self.curves.status_tail_wipe.clamp(0.08, 1.2);
        self.curves.damage_arch = self.curves.damage_arch.clamp(0.2, 2.5);
        self.curves.damage_thickness = self.curves.damage_thickness.clamp(0.4, 4.0);
        self.curves.damage_duration = self.curves.damage_duration.clamp(0.1, 0.8);
        self.curves.handoff_arch = self.curves.handoff_arch.clamp(0.2, 3.5);
        self.curves.handoff_thickness = self.curves.handoff_thickness.clamp(0.4, 4.0);
        self.curves.handoff_core_ratio = self.curves.handoff_core_ratio.clamp(0.0, 0.8);
        self.curves.handoff_tail_wipe = self.curves.handoff_tail_wipe.clamp(0.08, 1.2);

        self.units.pain_duration = self.units.pain_duration.clamp(0.1, 0.8);
        self.units.pain_scale = self.units.pain_scale.clamp(0.0, 0.45);
        self.units.pain_flash_alpha = self.units.pain_flash_alpha.clamp(0.0, 1.0);
        self.units.pain_flash_radius = self.units.pain_flash_radius.clamp(1.0, 1.8);
        self.units.buff_duration = self.units.buff_duration.clamp(0.15, 1.2);
        self.units.buff_ring_radius = self.units.buff_ring_radius.clamp(1.05, 2.0);
        self.units.cast_scale = self.units.cast_scale.clamp(0.0, 0.30);
        self.units.dying_alpha = self.units.dying_alpha.clamp(0.25, 1.0);
        self.units.status_ring_alpha = self.units.status_ring_alpha.clamp(0.0, 1.0);

        self.text.lifetime = self.text.lifetime.clamp(0.8, 6.0);
        self.text.fade_in = self.text.fade_in.clamp(0.05, 0.6);
        self.text.fade_out = self.text.fade_out.clamp(0.1, 1.2);
        self.text.dead_alpha = self.text.dead_alpha.clamp(0.15, 1.0);
        self.text.font_scale = self.text.font_scale.clamp(0.22, 0.52);
    }

    pub fn wave_total(&self) -> f32 {
        self.wave.cast_lead + self.wave.travel + self.wave.impact_hold
    }
}

/// One unit slot in a canonical battle preset (either an unfused hero or a 2024 fusion).
#[derive(Clone, Copy, Debug)]
pub enum PresetUnit {
    Hero(&'static str),
    Fused {
        a: &'static str,
        b: &'static str,
        choice: crate::fusion::FusionChoice,
    },
}

impl PresetUnit {
    pub fn instantiate(self) -> crate::fusion::FusedUnit {
        let pool = crate::tier_one::HeroPool::default_pool();
        match self {
            Self::Hero(name) => pool
                .instantiate(name)
                .unwrap_or_else(|| panic!("preset references unknown hero '{name}'")),
            Self::Fused { a, b, choice } => pool
                .fuse(a, b, choice)
                .unwrap_or_else(|e| panic!("invalid preset fusion {a}+{b}: {e}")),
        }
    }

    pub fn display_name(self) -> String {
        match self {
            Self::Hero(name) => name.to_string(),
            Self::Fused { a, b, .. } => format!("{a}+{b}"),
        }
    }

    fn single_name(self) -> Option<&'static str> {
        match self {
            Self::Hero(name) => Some(name),
            Self::Fused { .. } => None,
        }
    }
}

/// Shared canonical battle presets used by the sandbox UI, CLI inspector, and filmstrip tooling.
#[derive(Clone, Copy, Debug)]
pub struct BattlePreset {
    pub slug: &'static str,
    pub name: &'static str,
    pub sides: [&'static [PresetUnit]; 2],
    pub seed: u32,
}

const fn h(name: &'static str) -> PresetUnit {
    PresetUnit::Hero(name)
}

pub const PRESETS: [BattlePreset; 12] = {
    use crate::fusion::{FusionChoice, FusionPick};
    [
        BattlePreset {
            slug: "all-heroes",
            name: "All heroes",
            sides: [
                &[h("Cursed"), h("Caster"), h("Fighter"), h("Rot"), h("Prepper")],
                &[
                    h("Hypnotist"),
                    h("Sensor"),
                    h("Apostate"),
                    h("Syren"),
                    h("Prepper"),
                ],
            ],
            seed: 0,
        },
        BattlePreset {
            slug: "duel",
            name: "Duel",
            sides: [&[h("Fighter")], &[h("Sensor")]],
            seed: 0,
        },
        BattlePreset {
            slug: "shields",
            name: "Shields",
            sides: [
                &[h("Syren"), h("Fighter"), h("Apostate")],
                &[h("Apostate"), h("Sensor"), h("Syren")],
            ],
            seed: 0,
        },
        BattlePreset {
            slug: "missiles",
            name: "Missiles",
            sides: [
                &[h("Cursed"), h("Caster"), h("Prepper")],
                &[h("Hypnotist"), h("Caster"), h("Prepper")],
            ],
            seed: 0,
        },
        BattlePreset {
            slug: "back-line",
            name: "Back line",
            sides: [
                &[h("Rot"), h("Prepper")],
                &[h("Fighter"), h("Caster"), h("Apostate")],
            ],
            seed: 512,
        },
        BattlePreset {
            slug: "amnesia",
            name: "Amnesia",
            sides: [
                &[h("Syren"), h("Hypnotist")],
                &[h("Cursed"), h("Fighter")],
            ],
            seed: 0,
        },
        BattlePreset {
            slug: "fusion",
            name: "Fusion",
            sides: [
                &[
                    h("Cursed"),
                    PresetUnit::Fused {
                        a: "Syren",
                        b: "Cursed",
                        choice: FusionChoice {
                            trigger: FusionPick::ParentA,
                            target: FusionPick::Combine,
                            effect: FusionPick::ParentB,
                        },
                    },
                    h("Caster"),
                ],
                &[
                    PresetUnit::Fused {
                        a: "Fighter",
                        b: "Prepper",
                        choice: FusionChoice {
                            trigger: FusionPick::ParentA,
                            target: FusionPick::ParentB,
                            effect: FusionPick::Combine,
                        },
                    },
                    h("Apostate"),
                    h("Sensor"),
                ],
            ],
            seed: 0,
        },
        BattlePreset {
            slug: "summons",
            name: "Summons",
            sides: [
                &[
                    h("Victim"),
                    h("Custodian"),
                    h("Almsgiver"),
                    h("Director"),
                ],
                &[
                    h("Gaffer"),
                    h("Ganger"),
                    h("Victim"),
                    h("Coach"),
                ],
            ],
            seed: 7,
        },
        BattlePreset {
            slug: "multi-target",
            name: "Multi-target",
            sides: [
                &[
                    h("Rose"),
                    h("Sanctifier"),
                    h("Pathologist"),
                    h("Absolver"),
                    h("Passer"),
                ],
                &[
                    h("Vixen"),
                    h("Hag"),
                    h("Ruin"),
                    h("Leech"),
                    h("Mentalist"),
                ],
            ],
            seed: 11,
        },
        BattlePreset {
            slug: "tier2-fusions",
            name: "Tier 2+ fuse",
            sides: [
                &[
                    PresetUnit::Fused {
                        a: "Folla",
                        b: "Taser",
                        choice: FusionChoice {
                            trigger: FusionPick::ParentA,
                            target: FusionPick::ParentB,
                            effect: FusionPick::Combine,
                        },
                    },
                    PresetUnit::Fused {
                        a: "Victim",
                        b: "Sanctifier",
                        choice: FusionChoice {
                            trigger: FusionPick::Combine,
                            target: FusionPick::ParentA,
                            effect: FusionPick::ParentA,
                        },
                    },
                    PresetUnit::Fused {
                        a: "Morbid",
                        b: "Director",
                        choice: FusionChoice {
                            trigger: FusionPick::Combine,
                            target: FusionPick::ParentB,
                            effect: FusionPick::ParentB,
                        },
                    },
                    h("Pediatrician"),
                ],
                &[
                    PresetUnit::Fused {
                        a: "Hand",
                        b: "Vixen",
                        choice: FusionChoice {
                            trigger: FusionPick::ParentA,
                            target: FusionPick::ParentB,
                            effect: FusionPick::Combine,
                        },
                    },
                    PresetUnit::Fused {
                        a: "Trickster",
                        b: "Leech",
                        choice: FusionChoice {
                            trigger: FusionPick::Combine,
                            target: FusionPick::ParentB,
                            effect: FusionPick::ParentA,
                        },
                    },
                    PresetUnit::Fused {
                        a: "Alchemic_Bat",
                        b: "Hag",
                        choice: FusionChoice {
                            trigger: FusionPick::Combine,
                            target: FusionPick::ParentB,
                            effect: FusionPick::ParentA,
                        },
                    },
                    PresetUnit::Fused {
                        a: "Taser",
                        b: "Fodder",
                        choice: FusionChoice {
                            trigger: FusionPick::ParentA,
                            target: FusionPick::ParentB,
                            effect: FusionPick::Combine,
                        },
                    },
                ],
            ],
            seed: 19,
        },
        BattlePreset {
            slug: "timed-statuses",
            name: "Plague & Doom",
            sides: [
                &[
                    h("Injector"),
                    h("Rat"),
                    h("Plague_Doctor"),
                    h("Harbinger"),
                    h("Famine"),
                ],
                &[
                    h("Virus"),
                    h("Planter"),
                    h("Zombie_Bat"),
                    h("Fungoid"),
                    h("Sexton"),
                ],
            ],
            seed: 23,
        },
        BattlePreset {
            slug: "copy-ritual",
            name: "Copy & Ritual",
            sides: [
                &[
                    h("Spy"),
                    h("Mirror"),
                    h("Pit"),
                    h("Deceptor"),
                    h("Battle_Mage"),
                ],
                &[
                    h("Doppelganger"),
                    h("Ritualist"),
                    h("Scavenger"),
                    h("Balista"),
                    h("Rod"),
                ],
            ],
            seed: 29,
        },
    ]
};

impl BattlePreset {
    pub fn counts(self) -> [usize; 2] {
        self.sides.map(|s| s.len())
    }

    pub fn teams(self) -> crate::duel::Teams {
        let mut teams = crate::duel::opening();
        let roster = crate::tier_one::roster();
        for (row, specs) in teams.iter_mut().zip(self.sides) {
            let mut instantiated: Vec<crate::fusion::FusedUnit> =
                specs.iter().map(|s| s.instantiate()).collect();
            for hero in roster {
                if instantiated.len() >= row.len() {
                    break;
                }
                if !specs
                    .iter()
                    .any(|s| s.single_name() == Some(hero.name.as_str()))
                {
                    instantiated.push(hero.to_fused());
                }
            }
            for (unit, fused) in row.iter_mut().zip(instantiated) {
                unit.stats = fused.stats();
                unit.hero = Some(fused);
            }
        }
        teams
    }
}
