//! Ability Chains stacking, triple eligibility, fusion, and XP carry (`makscee/games#153`, `#154`, `#158`).
use crate::chains::roster::{AbilityColor, CastingCondition, ChainHero, TeamUpgrade};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One ability link inside a unit's chain.
/// Retains exact level and XP progress through fusion.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AbilityLink {
    pub ability: AbilityColor,
    /// Current ability strength/level (e.g. `Magic Missile 2` starts at `level = 2, xp = 0`).
    pub level: u16,
    /// Progress toward the next level (`level + 1` costs `level` XP; excess carries).
    pub xp: u32,
    /// Donor hero name that contributed this link.
    pub donor_name: String,
}

impl AbilityLink {
    pub fn from_hero(hero: &ChainHero) -> Self {
        Self {
            ability: hero.ability,
            level: hero.strength,
            xp: 0,
            donor_name: hero.name.clone(),
        }
    }

    /// Add XP from a matching single of printed strength `gain`.
    /// Each level costs its current level in XP and excess carries cleanly.
    ///
    /// Example: `Magic Missile 2/0` + `5 XP` spends 2 (`3/3`), then spends 3 (`4/0`).
    pub fn add_xp(&mut self, gain: u32) {
        self.xp = self.xp.saturating_add(gain);
        while self.level > 0 && self.level < u16::MAX && self.xp >= u32::from(self.level) {
            self.xp -= u32::from(self.level);
            self.level = self.level.saturating_add(1);
        }
    }

    /// Remaining XP needed to reach the next ability level.
    pub fn xp_to_next_level(&self) -> u32 {
        u32::from(self.level).saturating_sub(self.xp)
    }

    pub fn format_short(&self) -> String {
        if self.xp > 0 {
            format!("{} {} ({}/{})", self.ability.name(), self.level, self.xp, self.level)
        } else {
            format!("{} {}", self.ability.name(), self.level)
        }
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
    /// For unfused singles: number of copies stacked toward a triple (`1`, `2`, or `3`).
    /// For fused units: `0` (triples are formed on unfused singles; each fusion consumes one).
    pub copies: u8,
    /// True when this unit holds a fresh triple eligibility ready to pay for one fusion
    /// (set at 3 copies on an unfused single; preserved only if two fresh triples fuse together,
    /// consuming one eligibility and retaining the second).
    pub triple_ready: bool,
    /// Printed strength of this unit if unfused (used when feeding it as `+X XP` into an existing fusion).
    pub printed_strength: u16,
    /// Fielded team-wide upgrades contributed by donors in this unit.
    /// Survive fusion even when the other parent's body/condition wins; never transferred on stack.
    #[serde(default)]
    pub upgrades: Vec<TeamUpgrade>,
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
            copies: 1,
            triple_ready: false,
            printed_strength: hero.strength,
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

    /// Copies still needed to complete a triple (`0` once triple-ready or already fused).
    pub fn copies_needed_for_triple(&self) -> u8 {
        if self.is_fused() || self.triple_ready {
            0
        } else {
            3u8.saturating_sub(self.copies)
        }
    }

    pub fn chain_label(&self) -> String {
        self.chain
            .iter()
            .map(AbilityLink::format_short)
            .collect::<Vec<_>>()
            .join(" -> ")
    }

    /// Whether a single hero of `source` can stack onto `self`:
    /// - Before fusion (`!self.is_fused()`): same ability color, `self.copies < 3`.
    ///   Each copy counts once irrespective of strength or name; NO XP, NO stat change, NO upgrade transfer.
    /// - After fusion (`self.is_fused()`): matching ability color inside `self.chain`.
    ///   Grants `+source.strength` XP to that color ONLY (no stat change, no upgrade transfer).
    pub fn can_accept_single_stack(&self, source: &ChainHero) -> bool {
        if self.is_fused() {
            self.has_color(source.ability)
        } else {
            self.single_color() == Some(source.ability) && self.copies < 3
        }
    }

    /// Stack an unfused copy (`source`) onto `self`.
    /// Never modifies PWR/HP, casting condition, or transfers `source.upgrade`.
    pub fn apply_single_stack(&mut self, source: &ChainHero) -> Result<(), String> {
        if !self.can_accept_single_stack(source) {
            return Err(format!(
                "Cannot stack {} ({}) onto {}",
                source.name,
                source.ability.name(),
                self.display_name()
            ));
        }
        if self.is_fused() {
            let link = self
                .chain
                .iter_mut()
                .find(|l| l.ability == source.ability)
                .expect("checked has_color");
            link.add_xp(u32::from(source.strength));
        } else {
            self.copies += 1;
            if self.copies >= 3 {
                self.copies = 3;
                self.triple_ready = true;
            }
        }
        Ok(())
    }

    /// Check whether `self` can accept an owned team single `source_unit` as a stack.
    /// Consuming a team single never transfers its upgrade or copies beyond 1 (single-copy rule).
    pub fn can_accept_team_stack(&self, source_unit: &ChainUnit) -> bool {
        if source_unit.is_fused() || source_unit.copies != 1 || source_unit.triple_ready {
            return false;
        }
        let Some(color) = source_unit.single_color() else {
            return false;
        };
        if self.is_fused() {
            self.has_color(color)
        } else {
            self.single_color() == Some(color) && self.copies < 3
        }
    }

    pub fn apply_team_stack(&mut self, source_unit: &ChainUnit) -> Result<(), String> {
        if !self.can_accept_team_stack(source_unit) {
            return Err(format!(
                "Cannot stack {} onto {}",
                source_unit.display_name(),
                self.display_name()
            ));
        }
        let color = source_unit.single_color().expect("unfused source");
        if self.is_fused() {
            let link = self
                .chain
                .iter_mut()
                .find(|l| l.ability == color)
                .expect("checked has_color");
            link.add_xp(u32::from(source_unit.printed_strength));
        } else {
            self.copies += 1;
            if self.copies >= 3 {
                self.copies = 3;
                self.triple_ready = true;
            }
        }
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
    /// chosen body, preserves both intact chains and link XP, and keeps all fielded upgrades.
    pub fn fuse(a: &Self, b: &Self, choice: ChainFusionChoice) -> Result<Self, String> {
        if a.chain.is_empty() || b.chain.is_empty() {
            return Err("Cannot fuse a unit with an empty ability chain".into());
        }
        if !(a.triple_ready || b.triple_ready) {
            return Err("Fusion requires a fresh triple (3 copies of one color)".into());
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
            copies: 0,
            // Each fusion consumes ONE fresh triple eligibility (if both parents were triples,
            // one is spent and the second eligibility remains banked for a further non-overlapping join).
            triple_ready: a.triple_ready && b.triple_ready,
            printed_strength: 0,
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
