//! Ability Chains stacking, triple eligibility, fusion, and donor levels (`makscee/games#153`, `#154`, `#158`).
use crate::chains::roster::{AbilityColor, CastingCondition, ChainHero, TeamUpgrade};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One ability link inside a unit's chain.
/// Copies follow the donor, even when chain order or the retained body changes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AbilityLink {
    pub ability: AbilityColor,
    pub level: u16,
    #[serde(default = "one_copy")]
    pub copies: u16,
    /// Round-trip partial progress in older saves without applying XP to new purchases.
    #[serde(default, rename = "xp", skip_serializing_if = "Option::is_none")]
    pub legacy_xp: Option<u32>,
    /// Donor hero name that contributed this link.
    pub donor_name: String,
}

fn one_copy() -> u16 {
    1
}

impl AbilityLink {
    pub fn from_hero(hero: &ChainHero) -> Self {
        Self {
            ability: hero.ability,
            level: hero.strength,
            copies: 1,
            legacy_xp: None,
            donor_name: hero.name.clone(),
        }
    }

    pub fn format_short(&self) -> String {
        format!("{} {}", self.ability.name(), self.level)
    }
}

/// Which parent's casting condition + exact PWR/HP body to keep on fusion.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyChoice {
    Left,
    Right,
}

/// Which order to concatenate the two intact ability chains.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainOrder {
    LeftThenRight,
    RightThenLeft,
}

/// Independent fusion choices: body+condition retention and chain order.
/// Being the triple does NOT dictate either choice.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct ChainFusionChoice {
    pub keep_body: BodyChoice,
    pub chain_order: ChainOrder,
}

impl ChainFusionChoice {
    pub const ALL: [Self; 4] = [
        Self {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::LeftThenRight,
        },
        Self {
            keep_body: BodyChoice::Left,
            chain_order: ChainOrder::RightThenLeft,
        },
        Self {
            keep_body: BodyChoice::Right,
            chain_order: ChainOrder::LeftThenRight,
        },
        Self {
            keep_body: BodyChoice::Right,
            chain_order: ChainOrder::RightThenLeft,
        },
    ];
}

/// Preview of one chain ordering (with its resulting unit and causal explanation).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OrderPreview {
    pub order: ChainOrder,
    pub chain_label: String,
    pub explanation: String,
    pub unit: ChainUnit,
}

/// Complete pre-commit fusion preview showing retained body+condition and both chain orders.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainFusionPreview {
    pub left_name: String,
    pub right_name: String,
    pub keep_body: BodyChoice,
    pub retained_body_label: String,
    pub retained_condition: CastingCondition,
    pub retained_power: u16,
    pub retained_health: u16,
    pub retained_upgrades: Vec<TeamUpgrade>,
    pub left_then_right: OrderPreview,
    pub right_then_left: OrderPreview,
}

/// A unit on the shop team or battlefield under Ability Chains rules.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedUnit")]
pub struct ChainUnit {
    /// Original donor hero names (also used for composed 2024 portraits).
    pub bases: Vec<String>,
    /// Exact 2024 portrait visual names to compose.
    pub portraits: Vec<String>,
    /// Highest tier among donors (display badge only).
    pub tier: u8,
    /// Exact power retained from the chosen body (no automatic +1/+1 or max-parent stats).
    pub power: u16,
    /// Exact health retained from the chosen body.
    pub health: u16,
    /// One casting condition binding trigger and targeting.
    pub condition: CastingCondition,
    /// Ordered intact ability chain (unique [`AbilityColor`] per link).
    pub chain: Vec<AbilityLink>,
    /// One unspent triple. A fusion spends one, retaining the other if both were ready.
    pub triple_ready: bool,
    /// Fielded team-wide upgrades contributed by donors in this unit.
    /// Survive fusion even when the other parent's body/condition wins; never transferred on stack.
    #[serde(default)]
    pub upgrades: Vec<TeamUpgrade>,
}

// Earlier saves only recorded copies on singles. Keep their progress and the exact
// historical battle strength. Fused saves retain readiness but lack donor counts.
#[derive(Deserialize)]
struct SavedUnit {
    bases: Vec<String>,
    portraits: Vec<String>,
    tier: u8,
    power: u16,
    health: u16,
    condition: CastingCondition,
    chain: Vec<AbilityLink>,
    #[serde(default)]
    copies: u16,
    triple_ready: bool,
    #[serde(default)]
    upgrades: Vec<TeamUpgrade>,
}

impl From<SavedUnit> for ChainUnit {
    fn from(mut saved: SavedUnit) -> Self {
        if let [link] = saved.chain.as_mut_slice() {
            link.copies = link.copies.max(saved.copies);
        }
        Self {
            bases: saved.bases,
            portraits: saved.portraits,
            tier: saved.tier,
            power: saved.power,
            health: saved.health,
            condition: saved.condition,
            chain: saved.chain,
            triple_ready: saved.triple_ready,
            upgrades: saved.upgrades,
        }
    }
}

impl ChainUnit {
    pub fn from_hero(hero: &ChainHero) -> Self {
        Self {
            bases: vec![hero.name.clone()],
            portraits: vec![hero.portrait.clone()],
            tier: hero.tier,
            power: hero.power,
            health: hero.health,
            condition: hero.condition,
            chain: vec![AbilityLink::from_hero(hero)],
            triple_ready: false,
            upgrades: hero.upgrade.clone().into_iter().collect(),
        }
    }

    pub fn display_name(&self) -> String {
        self.bases.join("+")
    }

    pub fn primary_portrait(&self) -> &str {
        self.portraits.first().map_or("Caster", String::as_str)
    }

    pub fn is_fused(&self) -> bool {
        self.chain.len() > 1
    }

    /// Single ability color of an unfused unit.
    pub fn single_color(&self) -> Option<AbilityColor> {
        if self.chain.len() == 1 {
            Some(self.chain[0].ability)
        } else {
            None
        }
    }

    pub fn has_color(&self, color: AbilityColor) -> bool {
        self.chain.iter().any(|l| l.ability == color)
    }

    pub fn chain_label(&self) -> String {
        self.chain
            .iter()
            .map(AbilityLink::format_short)
            .collect::<Vec<_>>()
            .join(" -> ")
    }

    pub fn donor(&self, hero: &ChainHero) -> Option<&AbilityLink> {
        self.chain.iter().find(|link| link.donor_name == hero.name)
    }

    pub fn apply_single_stack(&mut self, hero: &ChainHero) -> Result<(), String> {
        let link = self.chain.iter_mut().find(|link| link.donor_name == hero.name)
            .ok_or_else(|| format!("No matching donor for {}", hero.name))?;
        let copies = link.copies.checked_add(1).ok_or("Copy limit reached")?;
        link.level = link.level.checked_add(1).ok_or("Level limit reached")?;
        link.copies = copies;
        // Only crossing 2 -> 3 grants eligibility. Later copies cannot restore a spent triple.
        self.triple_ready |= copies == 3;
        Ok(())
    }

    /// True if `a` and `b` can fuse:
    /// 1. Both units have non-empty chains.
    /// 2. At least one parent holds a fresh triple eligibility (`triple_ready`).
    /// 3. All ability colors across both chains are strictly unique (no overlap or repeat).
    pub fn can_fuse(a: &Self, b: &Self) -> bool {
        if a.chain.is_empty() || b.chain.is_empty() || !(a.triple_ready || b.triple_ready) {
            return false;
        }
        let mut seen = HashSet::with_capacity(a.chain.len() + b.chain.len());
        a.chain
            .iter()
            .chain(b.chain.iter())
            .all(|l| seen.insert(l.ability))
    }

    /// Fuse two units with an explicit body/condition choice and chain order choice.
    /// Consumes the eligibility of one fresh triple, retains exact PWR/HP and condition of the
    /// chosen body, preserves both intact chains and donor progress, and keeps all fielded upgrades.
    pub fn fuse(a: &Self, b: &Self, choice: ChainFusionChoice) -> Result<Self, String> {
        if a.chain.is_empty() || b.chain.is_empty() {
            return Err("Cannot fuse a unit with an empty ability chain".into());
        }
        if !(a.triple_ready || b.triple_ready) {
            return Err("Fusion requires a fresh triple (3 copies of the same hero)".into());
        }
        let mut seen = HashSet::with_capacity(a.chain.len() + b.chain.len());
        if !a
            .chain
            .iter()
            .chain(b.chain.iter())
            .all(|l| seen.insert(l.ability))
        {
            return Err("Cannot fuse units with an overlapping or repeated ability color".into());
        }

        let body_parent = match choice.keep_body {
            BodyChoice::Left => a,
            BodyChoice::Right => b,
        };
        let (first, second) = match choice.chain_order {
            ChainOrder::LeftThenRight => (a, b),
            ChainOrder::RightThenLeft => (b, a),
        };

        let mut bases = first.bases.clone();
        bases.extend(second.bases.iter().cloned());

        let mut portraits = first.portraits.clone();
        portraits.extend(second.portraits.iter().cloned());

        let mut chain = first.chain.clone();
        chain.extend(second.chain.iter().cloned());

        // Fielded upgrades survive fusion from BOTH parents even when the other condition wins.
        let mut upgrades = Vec::new();
        let mut seen_ids = HashSet::new();
        for up in a.upgrades.iter().chain(b.upgrades.iter()) {
            if seen_ids.insert(up.id.clone()) {
                upgrades.push(up.clone());
            }
        }

        Ok(Self {
            bases,
            portraits,
            tier: a.tier.max(b.tier),
            power: body_parent.power,
            health: body_parent.health,
            condition: body_parent.condition,
            chain,
            // Each fusion consumes ONE fresh triple eligibility (if both parents were triples,
            // one is spent and the second eligibility remains banked for a further non-overlapping join).
            triple_ready: a.triple_ready && b.triple_ready,
            upgrades,
        })
    }

    /// Preview all four independent `(body, chain_order)` alternatives as `[LeftBody, RightBody]`.
    pub fn preview_both_bodies(a: &Self, b: &Self) -> Result<[ChainFusionPreview; 2], String> {
        Ok([
            Self::preview_fusion(a, b, BodyChoice::Left)?,
            Self::preview_fusion(a, b, BodyChoice::Right)?,
        ])
    }

    /// Preview both chain orderings for a given body/condition retention choice.
    pub fn preview_fusion(a: &Self, b: &Self, keep_body: BodyChoice) -> Result<ChainFusionPreview, String> {
        let ltr_unit = Self::fuse(
            a,
            b,
            ChainFusionChoice {
                keep_body,
                chain_order: ChainOrder::LeftThenRight,
            },
        )?;
        let rtl_unit = Self::fuse(
            a,
            b,
            ChainFusionChoice {
                keep_body,
                chain_order: ChainOrder::RightThenLeft,
            },
        )?;
        let body_parent = match keep_body {
            BodyChoice::Left => a,
            BodyChoice::Right => b,
        };
        let explain = |u: &ChainUnit| -> String {
            let mut parts = Vec::new();
            parts.push(format!("When {}: ", u.condition.label()));
            for (i, link) in u.chain.iter().enumerate() {
                if i == 0 {
                    parts.push(format!("cast {}", link.format_short()));
                } else {
                    let prev = u.chain[i - 1].ability;
                    parts.push(format!("; {} -> {}", prev.continuation_summary(), link.format_short()));
                }
            }
            parts.concat()
        };

        Ok(ChainFusionPreview {
            left_name: a.display_name(),
            right_name: b.display_name(),
            keep_body,
            retained_body_label: format!(
                "{} ({}/{})",
                body_parent.display_name(),
                body_parent.power,
                body_parent.health
            ),
            retained_condition: body_parent.condition,
            retained_power: body_parent.power,
            retained_health: body_parent.health,
            retained_upgrades: ltr_unit.upgrades.clone(),
            left_then_right: OrderPreview {
                order: ChainOrder::LeftThenRight,
                chain_label: ltr_unit.chain_label(),
                explanation: explain(&ltr_unit),
                unit: ltr_unit,
            },
            right_then_left: OrderPreview {
                order: ChainOrder::RightThenLeft,
                chain_label: rtl_unit.chain_label(),
                explanation: explain(&rtl_unit),
                unit: rtl_unit,
            },
        })
    }
}
