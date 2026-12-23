//! Faithful 2024 fusion model (`aaa319acf:server/src/fused_unit.rs` and `server/src/arena.rs`)
//! plus pre-fusion trigger→target resolution preview (`DESIGN.md` games#105, #106, #110, #123).
use crate::{
    duel::Creature,
    tier_one::{Effect, Hero, HeroPool, Target, Trigger},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Choice axis value matching 2024 `arena.rs::fuse_choose`:
/// `-1` = parent A, `0` = combine A+B, `+1` = parent B.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum FusionPick {
    ParentA = -1,
    Combine = 0,
    ParentB = 1,
}

impl FusionPick {
    pub const fn as_i8(self) -> i8 {
        match self {
            Self::ParentA => -1,
            Self::Combine => 0,
            Self::ParentB => 1,
        }
    }

    pub fn from_i8(value: i8) -> Result<Self, String> {
        match value {
            -1 => Ok(Self::ParentA),
            0 => Ok(Self::Combine),
            1 => Ok(Self::ParentB),
            other => Err(format!("invalid fusion pick {other}, expected -1, 0, or 1")),
        }
    }

    fn slot_index(self) -> usize {
        (self.as_i8() + 1) as usize
    }
}

/// One of the exact 6 legal 2024 fusion permutations:
/// `(trigger, target, effect) ∈ {-1, 0, +1}` with sum 0 and all three distinct.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct FusionChoice {
    pub trigger: FusionPick,
    pub target: FusionPick,
    pub effect: FusionPick,
}

impl FusionChoice {
    pub const ALL: [Self; 6] = [
        Self {
            trigger: FusionPick::Combine,
            target: FusionPick::ParentA,
            effect: FusionPick::ParentB,
        },
        Self {
            trigger: FusionPick::Combine,
            target: FusionPick::ParentB,
            effect: FusionPick::ParentA,
        },
        Self {
            trigger: FusionPick::ParentA,
            target: FusionPick::Combine,
            effect: FusionPick::ParentB,
        },
        Self {
            trigger: FusionPick::ParentB,
            target: FusionPick::Combine,
            effect: FusionPick::ParentA,
        },
        Self {
            trigger: FusionPick::ParentA,
            target: FusionPick::ParentB,
            effect: FusionPick::Combine,
        },
        Self {
            trigger: FusionPick::ParentB,
            target: FusionPick::ParentA,
            effect: FusionPick::Combine,
        },
    ];

    pub fn new(trigger: FusionPick, target: FusionPick, effect: FusionPick) -> Result<Self, String> {
        let sum = trigger.as_i8() + target.as_i8() + effect.as_i8();
        if sum != 0 || trigger == target || target == effect || trigger == effect {
            return Err("Choice condition failed".into());
        }
        Ok(Self {
            trigger,
            target,
            effect,
        })
    }

    pub fn from_i8(trigger: i8, target: i8, effect: i8) -> Result<Self, String> {
        Self::new(
            FusionPick::from_i8(trigger)?,
            FusionPick::from_i8(target)?,
            FusionPick::from_i8(effect)?,
        )
    }

    pub const fn as_i8(self) -> (i8, i8, i8) {
        (
            self.trigger.as_i8(),
            self.target.as_i8(),
            self.effect.as_i8(),
        )
    }
}

/// Structured pre-fusion resolution for one `(trigger, target)` pair (`games#110`).
/// Lets UI and tooling show who receives the effect before committing a fusion,
/// distinguishing a valid recipient change from a legal no-op (`games#105`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TriggerTargetMapping {
    pub trigger: Trigger,
    pub trigger_name: &'static str,
    pub target: Target,
    pub target_name: &'static str,
    pub recipient: &'static str,
    pub recipient_is_fallen: bool,
    pub has_live_effect: bool,
}

/// One of the 6 legal fusion outcomes with its resolved trigger→target preview.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FusionOption {
    pub choice: FusionChoice,
    pub unit: FusedUnit,
    pub mappings: Vec<TriggerTargetMapping>,
}

struct PreparedFusion {
    unit: FusedUnit,
    trigger_indices: [Vec<u32>; 3],
    target_indices: [Vec<u32>; 3],
    effect_indices: [Vec<u32>; 3],
    triggers: [Vec<Trigger>; 3],
    targets: [Vec<Target>; 3],
    effects: [Vec<Effect>; 3],
}

/// Multi-component unit faithfully following `aaa319acf:server/src/fused_unit.rs`.
///
/// Tracks `bases` (`A+B`), per-axis base-index vectors (`trigger_indices`, `target_indices`,
/// `effect_indices`), resolved component slices (preserving duplicate copies per `games#106`
/// and exact effect-source values per `games#123`), provisional 2024 `max(hp)/max(pwr)` stat
/// inheritance, and XP/level hooks for future shop work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FusedUnit {
    pub bases: Vec<String>,
    pub trigger_indices: Vec<u32>,
    pub target_indices: Vec<u32>,
    pub effect_indices: Vec<u32>,
    pub triggers: Vec<Trigger>,
    pub targets: Vec<Target>,
    pub effects: Vec<Effect>,
    pub hp: u16,
    pub pwr: u16,
    pub hp_mutation: i16,
    pub pwr_mutation: i16,
    pub lvl: u32,
    pub xp: u32,
}

impl FusedUnit {
    pub fn from_hero(hero: &Hero) -> Self {
        Self {
            bases: vec![hero.name.clone()],
            trigger_indices: vec![0],
            target_indices: vec![0],
            effect_indices: vec![0],
            triggers: vec![hero.trigger],
            targets: vec![hero.target],
            effects: vec![hero.effect],
            hp: hero.stats.health,
            pwr: hero.stats.power,
            hp_mutation: 0,
            pwr_mutation: 0,
            lvl: 1,
            xp: 0,
        }
    }

    /// Construct a custom single-base unit (for tests, tokens, or summons).
    pub fn custom(
        name: impl Into<String>,
        stats: Creature,
        triggers: Vec<Trigger>,
        targets: Vec<Target>,
        effects: Vec<Effect>,
    ) -> Self {
        Self {
            bases: vec![name.into()],
            trigger_indices: vec![0; triggers.len()],
            target_indices: vec![0; targets.len()],
            effect_indices: vec![0; effects.len()],
            triggers,
            targets,
            effects,
            hp: stats.health,
            pwr: stats.power,
            hp_mutation: 0,
            pwr_mutation: 0,
            lvl: 1,
            xp: 0,
        }
    }

    pub fn name(&self) -> String {
        self.bases.join("+")
    }

    pub fn primary_base(&self) -> &str {
        self.bases.first().map_or("", String::as_str)
    }

    pub fn is_fused(&self) -> bool {
        self.bases.len() > 1
    }

    pub fn is_single_base(&self) -> bool {
        self.bases.len() == 1
            && self.trigger_indices == [0]
            && self.target_indices == [0]
            && self.effect_indices == [0]
            && self.lvl == 1
            && self.xp == 0
    }

    pub fn stats(&self) -> Creature {
        Creature {
            power: self.pwr,
            health: self.hp,
        }
    }

    /// 2024 shop fusion eligibility gate (`lvl > bases.len()`).
    pub fn fusible(&self) -> bool {
        self.lvl > self.bases.len() as u32
    }

    pub fn can_fuse(a: &Self, b: &Self) -> bool {
        a.fusible() && b.fusible()
    }

    /// 2024 XP/level progression hooks preserved for future shop work.
    pub fn add_xp(&mut self, xp: u32) {
        self.xp += xp;
        while self.xp >= self.lvl {
            self.xp -= self.lvl;
            self.add_lvl();
        }
    }

    pub fn add_lvl(&mut self) {
        self.lvl += 1;
        self.pwr += 1;
        self.hp += 1;
    }

    pub fn total_xp(&self) -> u32 {
        self.lvl * self.lvl.saturating_sub(1) / 2 + self.xp
    }

    pub fn add_fuse_xp(&mut self, source: &Self) {
        self.add_xp(source.total_xp().saturating_sub(1));
    }

    /// Prepare the 3 candidate pools (`[ParentA, Combine, ParentB]`) per axis,
    /// matching `aaa319acf:server/src/fused_unit.rs::FusedUnit::fuse`.
    fn prepare_merge(a: &Self, b: &Self) -> PreparedFusion {
        let mut unit = a.clone();
        unit.bases.extend(b.bases.iter().cloned());
        // Provisional 2024 stat inheritance: max(hp) / max(pwr).
        unit.hp = a.hp.max(b.hp);
        unit.pwr = a.pwr.max(b.pwr);
        unit.add_fuse_xp(b);

        let offset = a.bases.len() as u32;

        let trigger_indices = [
            a.trigger_indices.clone(),
            a.trigger_indices
                .iter()
                .copied()
                .chain(b.trigger_indices.iter().map(|t| *t + offset))
                .collect(),
            b.trigger_indices.iter().map(|t| *t + offset).collect(),
        ];
        let target_indices = [
            a.target_indices.clone(),
            a.target_indices
                .iter()
                .copied()
                .chain(b.target_indices.iter().map(|t| *t + offset))
                .collect(),
            b.target_indices.iter().map(|t| *t + offset).collect(),
        ];
        let effect_indices = [
            a.effect_indices.clone(),
            a.effect_indices
                .iter()
                .copied()
                .chain(b.effect_indices.iter().map(|t| *t + offset))
                .collect(),
            b.effect_indices.iter().map(|t| *t + offset).collect(),
        ];

        let triggers = [
            a.triggers.clone(),
            a.triggers.iter().copied().chain(b.triggers.iter().copied()).collect(),
            b.triggers.clone(),
        ];
        let targets = [
            a.targets.clone(),
            a.targets.iter().copied().chain(b.targets.iter().copied()).collect(),
            b.targets.clone(),
        ];
        let effects = [
            a.effects.clone(),
            a.effects.iter().copied().chain(b.effects.iter().copied()).collect(),
            b.effects.clone(),
        ];

        PreparedFusion {
            unit,
            trigger_indices,
            target_indices,
            effect_indices,
            triggers,
            targets,
            effects,
        }
    }

    /// Faithful 2024 shop-gated fusion: requires `can_fuse(a, b)` (`lvl > bases.len()`).
    pub fn fuse_checked(a: &Self, b: &Self, choice: FusionChoice) -> Result<Self, String> {
        if !Self::can_fuse(a, b) {
            return Err(format!("{} and {} can not be fused", a.name(), b.name()));
        }
        Ok(Self::fuse_unrestricted(a, b, choice))
    }

    /// Sandbox / simulator fusion without requiring shop XP leveling.
    /// Applies the exact 2024 stat inheritance (`max(hp)/max(pwr)`) and 6-choice combiner.
    pub fn fuse_unrestricted(a: &Self, b: &Self, choice: FusionChoice) -> Self {
        let mut prepared = Self::prepare_merge(a, b);
        let ti = choice.trigger.slot_index();
        let ta = choice.target.slot_index();
        let ef = choice.effect.slot_index();

        prepared.unit.trigger_indices = prepared.trigger_indices[ti].clone();
        prepared.unit.target_indices = prepared.target_indices[ta].clone();
        prepared.unit.effect_indices = prepared.effect_indices[ef].clone();
        prepared.unit.triggers = prepared.triggers[ti].clone();
        prepared.unit.targets = prepared.targets[ta].clone();
        prepared.unit.effects = prepared.effects[ef].clone();
        prepared.unit
    }

    /// Generate all 6 legal fusion options with structured trigger→target resolution previews.
    pub fn fusion_options(a: &Self, b: &Self) -> [FusionOption; 6] {
        FusionChoice::ALL.map(|choice| {
            let unit = Self::fuse_unrestricted(a, b, choice);
            let mappings = unit.preview_mappings();
            FusionOption {
                choice,
                unit,
                mappings,
            }
        })
    }

    /// Resolve every `(trigger, target)` pair on this unit by name (`games#110`).
    pub fn preview_mappings(&self) -> Vec<TriggerTargetMapping> {
        let any_allows_dead = self.effects.iter().any(|e| e.allows_dead_target());
        let any_effect = !self.effects.is_empty();
        let mut out = Vec::with_capacity(self.triggers.len() * self.targets.len());
        for &trigger in &self.triggers {
            for &target in &self.targets {
                let (recipient, recipient_is_fallen, has_live_effect) =
                    match target.resolve_role(trigger) {
                        Some((role, is_fallen)) => {
                            (role, is_fallen, any_effect && (!is_fallen || any_allows_dead))
                        }
                        None => ("None", false, false),
                    };
                out.push(TriggerTargetMapping {
                    trigger,
                    trigger_name: trigger.name(),
                    target,
                    target_name: target.name(),
                    recipient,
                    recipient_is_fallen,
                    has_live_effect,
                });
            }
        }
        out
    }

    /// Reconstruct a `FusedUnit` strictly from validated base hero names in `pool`.
    pub fn from_recipe(
        pool: &HeroPool,
        bases: Vec<String>,
        trigger_indices: Vec<u32>,
        target_indices: Vec<u32>,
        effect_indices: Vec<u32>,
        lvl: u32,
        xp: u32,
    ) -> Result<Self, String> {
        if bases.is_empty() {
            return Err("fused unit must have at least one base hero".into());
        }
        let mut resolved_bases = Vec::with_capacity(bases.len());
        for name in &bases {
            let hero = pool
                .get(name)
                .ok_or_else(|| format!("unknown hero '{name}'"))?;
            resolved_bases.push(hero);
        }
        let check_idx = |indices: &[u32], axis: &str| -> Result<(), String> {
            if indices.is_empty() {
                return Err(format!("fused unit must have at least one {axis}"));
            }
            for &idx in indices {
                if (idx as usize) >= resolved_bases.len() {
                    return Err(format!(
                        "{axis} index {idx} out of range for {} bases",
                        resolved_bases.len()
                    ));
                }
            }
            Ok(())
        };
        check_idx(&trigger_indices, "trigger")?;
        check_idx(&target_indices, "target")?;
        check_idx(&effect_indices, "effect")?;

        let triggers = trigger_indices
            .iter()
            .map(|&i| resolved_bases[i as usize].trigger)
            .collect();
        let targets = target_indices
            .iter()
            .map(|&i| resolved_bases[i as usize].target)
            .collect();
        let effects = effect_indices
            .iter()
            .map(|&i| resolved_bases[i as usize].effect)
            .collect();
        let hp = resolved_bases
            .iter()
            .map(|h| h.stats.health)
            .max()
            .unwrap_or(1);
        let pwr = resolved_bases
            .iter()
            .map(|h| h.stats.power)
            .max()
            .unwrap_or(1);
        let lvl = lvl.max(1);
        let bonus = (lvl - 1) as u16;
        Ok(Self {
            bases,
            trigger_indices,
            target_indices,
            effect_indices,
            triggers,
            targets,
            effects,
            hp: hp.saturating_add(bonus),
            pwr: pwr.saturating_add(bonus),
            hp_mutation: 0,
            pwr_mutation: 0,
            lvl,
            xp,
        })
    }

    pub fn ability_summary(&self) -> String {
        let triggers = self
            .triggers
            .iter()
            .map(|t| t.name())
            .collect::<Vec<_>>()
            .join(" + ");
        let targets = self
            .targets
            .iter()
            .map(|t| t.name())
            .collect::<Vec<_>>()
            .join(" + ");
        let effects = self
            .effects
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" + ");
        format!("{triggers} · {targets} · {effects}")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FusedRecipe {
    bases: Vec<String>,
    triggers: Vec<u32>,
    targets: Vec<u32>,
    effects: Vec<u32>,
    #[serde(default = "default_lvl", skip_serializing_if = "is_default_lvl")]
    lvl: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    xp: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pwr: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hp: Option<u16>,
}

fn default_lvl() -> u32 {
    1
}
fn is_default_lvl(v: &u32) -> bool {
    *v <= 1
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireHero {
    Single(String),
    Fused(FusedRecipe),
}

// Setups store hero/fusion identities separately from editable stats and never
// accept arbitrary ability definitions from a pasted setup.
impl Serialize for FusedUnit {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.is_single_base() || (self.bases.len() == 1 && self.bases[0] == "Ghost") {
            serializer.serialize_str(&self.bases[0])
        } else {
            let recipe = FusedRecipe {
                bases: self.bases.clone(),
                triggers: self.trigger_indices.clone(),
                targets: self.target_indices.clone(),
                effects: self.effect_indices.clone(),
                lvl: self.lvl,
                xp: self.xp,
                pwr: Some(self.pwr),
                hp: Some(self.hp),
            };
            recipe.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for FusedUnit {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let pool = HeroPool::default_pool();
        match WireHero::deserialize(deserializer)? {
            WireHero::Single(name) if name == "Ghost" => Ok(FusedUnit::custom(
                "Ghost",
                Creature {
                    power: 0,
                    health: 1,
                },
                vec![],
                vec![],
                vec![],
            )),
            WireHero::Single(name) => pool
                .get(&name)
                .map(FusedUnit::from_hero)
                .ok_or_else(|| serde::de::Error::custom(format!("unknown hero '{name}'"))),
            WireHero::Fused(r) => {
                let mut fused = FusedUnit::from_recipe(
                    pool,
                    r.bases,
                    r.triggers,
                    r.targets,
                    r.effects,
                    r.lvl,
                    r.xp,
                )
                .map_err(serde::de::Error::custom)?;
                if let Some(pwr) = r.pwr {
                    fused.pwr = pwr;
                }
                if let Some(hp) = r.hp {
                    fused.hp = hp;
                }
                Ok(fused)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tier_one::hero;

    #[test]
    fn unequal_level_fusion_preserves_exact_stats_through_serde() {
        let mut syren = hero("Syren").to_fused();
        syren.add_lvl();
        syren.add_lvl(); // L3: 5/5
        let mut hyp = hero("Hypnotist").to_fused();
        hyp.add_lvl(); // L2: 4/5
        let fused = FusedUnit::fuse_checked(&syren, &hyp, FusionChoice::ALL[0]).unwrap();
        let json = serde_json::to_string(&fused).unwrap();
        let decoded: FusedUnit = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.pwr, fused.pwr);
        assert_eq!(decoded.hp, fused.hp);
        assert_eq!(decoded.lvl, fused.lvl);
        assert_eq!(decoded.xp, fused.xp);
        assert_eq!(decoded.stats(), fused.stats());
    }
}
