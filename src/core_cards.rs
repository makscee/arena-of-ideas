//! Core Autobattler Card Catalog & Ability Vocabulary (`makscee/games#43`, Slice 1 `#44`).
//!
//! Pure-Rust, Bevy-free canonical data model for the 20 re-authored base cards (8 T1 / 7 T2 / 5 T3),
//! 10 curated Level-2 True Fusions (T2–T4), and 3 combat tokens (`Wolf`, `Dragon`, `Skeleton`),
//! matching `DESIGN.md` → *Core Autobattler Redesign — Queue Clash & Universal Grafting*.
//!
//! Clean interface shared by `core_combat`, `core_run`, Slice 2's full card tests, Slice 3's
//! unified Grafted Card renderer, and Slice 4's headless Monte Carlo simulation harness.

use serde::{Deserialize, Serialize};

use crate::cards::{CardColor, Tier, Token};

// ---------------------------------------------------------------------------
// Tucked Unit Auras (`◈`) & Team Flank Auras (`✦`)
// ---------------------------------------------------------------------------

/// `◈` Unit Auras that tuck directly underneath a unit card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitAuraKind {
    /// Blocks the next incoming hit/strike (1 charge).
    Shield,
    /// Deals 2 damage back on ANY unblocked hit taken, including ranged/ability hits (1 charge).
    Thorns,
    /// Attacker's next strike deals `-2` damage, min 0 (1 charge).
    Hex,
}

impl UnitAuraKind {
    pub const ALL: [Self; 3] = [Self::Shield, Self::Thorns, Self::Hex];

    pub fn name(self) -> &'static str {
        match self {
            Self::Shield => "SHIELD",
            Self::Thorns => "THORNS",
            Self::Hex => "HEX",
        }
    }

    pub fn recipe_id(self) -> &'static str {
        match self {
            Self::Shield => "shield",
            Self::Thorns => "thorns",
            Self::Hex => "hex",
        }
    }

    pub fn color(self) -> CardColor {
        match self {
            Self::Shield => CardColor::Solar,
            Self::Thorns => CardColor::Emerald,
            Self::Hex => CardColor::Cobalt,
        }
    }
}

/// Maximum charges for `◈ Shield` (2) and other `◈` Unit Auras (`Thorns`, `Hex`: 3) on one unit.
/// Prevents unbounded Shield walls from dragging Queue Clash fights into Turn 12+ fatigue stalls.
pub const MAX_SHIELD_CHARGES: u8 = 2;
pub const MAX_UNIT_AURA_CHARGES: u8 = 3;

/// Compact deterministic charge bag for a unit's `◈` Auras (used both for persistent shop auras
/// and live combat auras).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UnitAuras {
    pub shield: u8,
    pub thorns: u8,
    pub hex: u8,
}

impl UnitAuras {
    pub const ZERO: Self = Self {
        shield: 0,
        thorns: 0,
        hex: 0,
    };

    pub fn charges(&self, kind: UnitAuraKind) -> u8 {
        match kind {
            UnitAuraKind::Shield => self.shield,
            UnitAuraKind::Thorns => self.thorns,
            UnitAuraKind::Hex => self.hex,
        }
    }

    pub fn add(&mut self, kind: UnitAuraKind, amount: u8) {
        match kind {
            UnitAuraKind::Shield => {
                self.shield = self.shield.saturating_add(amount).min(MAX_SHIELD_CHARGES);
            }
            UnitAuraKind::Thorns => {
                self.thorns = self.thorns.saturating_add(amount).min(MAX_UNIT_AURA_CHARGES);
            }
            UnitAuraKind::Hex => {
                self.hex = self.hex.saturating_add(amount).min(MAX_UNIT_AURA_CHARGES);
            }
        }
    }

    pub fn consume(&mut self, kind: UnitAuraKind) -> bool {
        let slot = match kind {
            UnitAuraKind::Shield => &mut self.shield,
            UnitAuraKind::Thorns => &mut self.thorns,
            UnitAuraKind::Hex => &mut self.hex,
        };
        if *slot > 0 {
            *slot -= 1;
            true
        } else {
            false
        }
    }

    pub fn has_any(&self) -> bool {
        self.shield > 0 || self.thorns > 0 || self.hex > 0
    }

    pub fn total_charges(&self) -> u16 {
        u16::from(self.shield) + u16::from(self.thorns) + u16::from(self.hex)
    }

    /// Adds `+amount` to every `◈` Aura currently active on this unit (clamped to
    /// `MAX_SHIELD_CHARGES` / `MAX_UNIT_AURA_CHARGES`; returns how many aura kinds actually gained
    /// at least 1 charge so Enchanter falls back to Shield when all nearby auras are full).
    pub fn recharge_existing(&mut self, amount: u8) -> u8 {
        let mut count = 0;
        if self.shield > 0 && self.shield < MAX_SHIELD_CHARGES {
            self.shield = self.shield.saturating_add(amount).min(MAX_SHIELD_CHARGES);
            count += 1;
        }
        if self.thorns > 0 && self.thorns < MAX_UNIT_AURA_CHARGES {
            self.thorns = self.thorns.saturating_add(amount).min(MAX_UNIT_AURA_CHARGES);
            count += 1;
        }
        if self.hex > 0 && self.hex < MAX_UNIT_AURA_CHARGES {
            self.hex = self.hex.saturating_add(amount).min(MAX_UNIT_AURA_CHARGES);
            count += 1;
        }
        count
    }

    pub fn merge_from(&mut self, other: &Self) {
        self.shield = self.shield.saturating_add(other.shield).min(MAX_SHIELD_CHARGES);
        self.thorns = self.thorns.saturating_add(other.thorns).min(MAX_UNIT_AURA_CHARGES);
        self.hex = self.hex.saturating_add(other.hex).min(MAX_UNIT_AURA_CHARGES);
    }

    pub fn combined(a: Self, b: Self) -> Self {
        let mut out = a;
        out.merge_from(&b);
        out
    }

    pub fn entries(&self) -> Vec<(UnitAuraKind, u8)> {
        let mut out = Vec::new();
        if self.shield > 0 {
            out.push((UnitAuraKind::Shield, self.shield));
        }
        if self.thorns > 0 {
            out.push((UnitAuraKind::Thorns, self.thorns));
        }
        if self.hex > 0 {
            out.push((UnitAuraKind::Hex, self.hex));
        }
        out
    }
}

/// `✦` Team Auras shown on the left flank while their owning unit lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TeamAuraKind {
    /// Team takes `amount` less damage from hits (min 1).
    Armor,
    /// When an ally dies, living allies gain `+amount PWR`.
    Vengeance,
}

impl TeamAuraKind {
    pub const ALL: [Self; 2] = [Self::Armor, Self::Vengeance];

    pub fn name(self) -> &'static str {
        match self {
            Self::Armor => "ARMOR",
            Self::Vengeance => "VENGEANCE",
        }
    }

    pub fn recipe_id(self) -> &'static str {
        match self {
            Self::Armor => "armor",
            Self::Vengeance => "vengeance",
        }
    }

    pub fn color(self) -> CardColor {
        match self {
            Self::Armor => CardColor::Solar,
            Self::Vengeance => CardColor::Violet,
        }
    }
}

// ---------------------------------------------------------------------------
// Combat & Shop Ability Data Model (zero phase fences, zero 1/turn patches)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreToken {
    Wolf,
    Dragon,
    Skeleton,
}

impl CoreToken {
    pub const ALL: [Self; 3] = [Self::Wolf, Self::Dragon, Self::Skeleton];

    pub fn name(self) -> &'static str {
        match self {
            Self::Wolf => "Wolf",
            Self::Dragon => "Dragon",
            Self::Skeleton => "Skeleton",
        }
    }

    pub fn recipe_id(self) -> &'static str {
        match self {
            Self::Wolf => "wolf",
            Self::Dragon => "dragon",
            Self::Skeleton => "skeleton",
        }
    }

    pub fn color(self) -> CardColor {
        match self {
            Self::Wolf | Self::Dragon => CardColor::Emerald,
            Self::Skeleton => CardColor::Violet,
        }
    }

    pub fn to_legacy_token(self) -> Token {
        match self {
            Self::Wolf => Token::Wolf,
            Self::Dragon => Token::Dragon,
            Self::Skeleton => Token::Skeleton,
        }
    }
}

/// Pure-data combat abilities (run identically on single units, grafted bodies, Golden units,
/// copied/inherited units, and True Fusions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreAbility {
    /// Passive extra one-way strikes in Front Clash (`extra_strikes = 1` → Strikes twice,
    /// `extra_strikes = 2` → Strikes 3 times).
    ExtraStrikes { extra_strikes: u8 },

    /// Passive while alive: team gains `✦ Armor` (reduce incoming hit damage by `amount`, min 1).
    TeamArmor { amount: u8 },

    /// Passive while alive: team gains `✦ Vengeance` (when an ally dies, allies gain `+amount PWR`).
    TeamVengeance { amount: i32 },

    /// Start of battle (Sub-phase 0): copy the enemy front unit's ideas (including grafted ideas).
    StartOfBattleCopyEnemyFront,

    /// Start of battle (Sub-phase 0): copy the ally ahead's (`slot - 1`) ideas.
    StartOfBattleCopyAllyAhead,

    /// Start of battle: add `◈` Aura charges to self.
    StartOfBattleSelfAura { aura: UnitAuraKind, charges: u8 },

    /// Start of battle: add `◈` Aura charges to enemy front.
    StartOfBattleEnemyFrontAura { aura: UnitAuraKind, charges: u8 },

    /// Start of battle: destroy self, buff all other living allies `+pwr/+hp`, and grant
    /// `+next_shop_gold` bonus gold on the next shop phase (Cultist).
    StartOfBattleSacrificeBuffAllies {
        pwr: i32,
        hp: i32,
        next_shop_gold: u32,
    },

    /// Start of battle: give all allies `+pwr/+hp` (Plague Drake).
    StartOfBattleBuffAllAllies { pwr: i32, hp: i32 },

    /// Start of turn (`Slot 1 → N`): deal `damage` to enemy front (Archer).
    StartOfTurnDamageEnemyFront { damage: i32 },

    /// Start of turn (`Slot 1 → N`): add `◈` Aura charges to enemy front (Runeguard).
    StartOfTurnEnemyFrontAura { aura: UnitAuraKind, charges: u8 },

    /// Start of turn (`Slot 1 → N`): if no ally of `token` is on board, summon `count` tokens
    /// behind me (uses combat slots up to 7).
    StartOfTurnSummonInFront {
        token: CoreToken,
        pwr: i32,
        hp: i32,
        extra_strikes: u8,
    },

    /// When the ally ahead of me (`slot - 1`) strikes: give it `+pwr` (Bannerman).
    WhenAllyAheadStrikesBuffPwr { pwr: i32 },

    /// When the ally ahead of me (`slot - 1`) strikes: deal `damage` to enemy front (Battle Mage).
    WhenAllyAheadStrikesDamageEnemyFront { damage: i32 },

    /// On strike: deal `damage` to the enemy back unit (Berserker).
    OnStrikeDamageEnemyBack { damage: i32 },

    /// On strike: deal `per_dead_ally` damage to the enemy back unit for each ally that died this
    /// battle (Doombringer).
    OnStrikeDamageEnemyBackPerDeadAlly { per_dead_ally: i32 },

    /// On strike: steal `steal_hp` HP from my target; on kill, permanently gain `+perm_hp_on_kill`
    /// HP for the rest of the run (Vampire).
    OnStrikeStealHp {
        steal_hp: i32,
        perm_hp_on_kill: i32,
    },

    /// When a `◈ Shield` breaks on ME: deal `ceil(PWR * num / denom)` to enemy front (Vanguard:
    /// half PWR rounded up normal, full PWR Golden).
    OnMyShieldBreakDealMyPwr { num: i32, denom: i32 },

    /// While I live, when ANY friendly `◈ Shield` breaks: give your front ally `+pwr/+hp` (Paladin).
    OnFriendlyShieldBreakBuffFront { pwr: i32, hp: i32 },

    /// While I live, when ANY friendly `◈ Shield` breaks: steal `steal_hp` HP from enemy front
    /// and give your front ally `+pwr/+hp` (Soulwarden).
    OnFriendlyShieldBreakStealAndBuffFront {
        steal_hp: i32,
        pwr: i32,
        hp: i32,
    },

    /// On death: summon a token into the dying unit's slot (up to 7 combat slots); optionally deals
    /// `entry_aoe` damage to all enemies on entry (Dragon Egg, Plague Drake).
    OnDeathSummonHere {
        token: CoreToken,
        pwr: i32,
        hp: i32,
        entry_aoe: i32,
    },

    /// When the ally ahead of me (`slot - 1`) dies: gain `+pwr/+hp` and inherit all of its ideas
    /// and `◈` Auras (Apprentice).
    WhenAllyAheadDiesInherit { pwr: i32, hp: i32 },

    /// When a non-Skeleton ally dies: summon a Skeleton in its place (Necromancer).
    WhenNonSkeletonAllyDiesSummonHere {
        pwr: i32,
        hp: i32,
    },

    /// When an enemy dies: summon a Skeleton in front of me with that enemy's ideas (Lich).
    WhenEnemyDiesSummonWithIdeas {
        pwr: i32,
        hp: i32,
    },
}

impl CoreAbility {
    /// Returns the Golden (`★`) version of this ability (`2×` idea numbers; `Strikes twice` →
    /// `Strikes 3 times`).
    pub fn to_golden(&self) -> Self {
        match *self {
            Self::ExtraStrikes { extra_strikes } => Self::ExtraStrikes {
                // Strikes twice (extra=1) -> Strikes 3 times (extra=2)
                extra_strikes: extra_strikes.saturating_add(1),
            },
            Self::TeamArmor { amount } => Self::TeamArmor {
                amount: amount.saturating_mul(2),
            },
            Self::TeamVengeance { amount } => Self::TeamVengeance {
                amount: amount.saturating_mul(2),
            },
            Self::StartOfBattleCopyEnemyFront => Self::StartOfBattleCopyEnemyFront,
            Self::StartOfBattleCopyAllyAhead => Self::StartOfBattleCopyAllyAhead,
            Self::StartOfBattleSelfAura { aura, charges } => Self::StartOfBattleSelfAura {
                aura,
                charges: charges.saturating_mul(2),
            },
            Self::StartOfBattleEnemyFrontAura { aura, charges } => {
                Self::StartOfBattleEnemyFrontAura {
                    aura,
                    charges: charges.saturating_mul(2),
                }
            }
            Self::StartOfBattleSacrificeBuffAllies {
                pwr,
                hp,
                next_shop_gold,
            } => Self::StartOfBattleSacrificeBuffAllies {
                pwr: pwr * 2,
                hp: hp * 2,
                next_shop_gold: next_shop_gold * 2,
            },
            Self::StartOfBattleBuffAllAllies { pwr, hp } => Self::StartOfBattleBuffAllAllies {
                pwr: pwr * 2,
                hp: hp * 2,
            },
            Self::StartOfTurnDamageEnemyFront { damage } => Self::StartOfTurnDamageEnemyFront {
                damage: damage * 2,
            },
            Self::StartOfTurnEnemyFrontAura { aura, charges } => Self::StartOfTurnEnemyFrontAura {
                aura,
                charges: charges.saturating_mul(2),
            },
            Self::StartOfTurnSummonInFront {
                token,
                pwr,
                hp,
                extra_strikes,
            } => Self::StartOfTurnSummonInFront {
                token,
                pwr: pwr * 2,
                hp: hp * 2,
                extra_strikes: if extra_strikes > 0 {
                    extra_strikes.saturating_add(1)
                } else {
                    0
                },
            },
            Self::WhenAllyAheadStrikesBuffPwr { pwr } => {
                Self::WhenAllyAheadStrikesBuffPwr { pwr: pwr * 2 }
            }
            Self::WhenAllyAheadStrikesDamageEnemyFront { damage } => {
                Self::WhenAllyAheadStrikesDamageEnemyFront { damage: damage * 2 }
            }
            Self::OnStrikeDamageEnemyBack { damage } => {
                Self::OnStrikeDamageEnemyBack { damage: damage * 2 }
            }
            Self::OnStrikeDamageEnemyBackPerDeadAlly { per_dead_ally } => {
                Self::OnStrikeDamageEnemyBackPerDeadAlly {
                    per_dead_ally: per_dead_ally * 2,
                }
            }
            Self::OnStrikeStealHp {
                steal_hp,
                perm_hp_on_kill,
            } => Self::OnStrikeStealHp {
                steal_hp: steal_hp * 2,
                perm_hp_on_kill: perm_hp_on_kill * 2,
            },
            Self::OnMyShieldBreakDealMyPwr { num, denom } => Self::OnMyShieldBreakDealMyPwr {
                num: num * 2,
                denom,
            },
            Self::OnFriendlyShieldBreakBuffFront { pwr, hp } => {
                Self::OnFriendlyShieldBreakBuffFront {
                    pwr: pwr * 2,
                    hp: hp * 2,
                }
            }
            Self::OnFriendlyShieldBreakStealAndBuffFront { steal_hp, pwr, hp } => {
                Self::OnFriendlyShieldBreakStealAndBuffFront {
                    steal_hp: steal_hp * 2,
                    pwr: pwr * 2,
                    hp: hp * 2,
                }
            }
            Self::OnDeathSummonHere {
                token,
                pwr,
                hp,
                entry_aoe,
            } => Self::OnDeathSummonHere {
                token,
                pwr: pwr * 2,
                hp: hp * 2,
                entry_aoe: entry_aoe * 2,
            },
            Self::WhenAllyAheadDiesInherit { pwr, hp } => Self::WhenAllyAheadDiesInherit {
                pwr: pwr * 2,
                hp: hp * 2,
            },
            Self::WhenNonSkeletonAllyDiesSummonHere { pwr, hp } => {
                Self::WhenNonSkeletonAllyDiesSummonHere {
                    pwr: pwr * 2,
                    hp: hp * 2,
                }
            }
            Self::WhenEnemyDiesSummonWithIdeas { pwr, hp } => {
                Self::WhenEnemyDiesSummonWithIdeas {
                    pwr: pwr * 2,
                    hp: hp * 2,
                }
            }
        }
    }
}

/// End-of-shop permanent scaling hooks (evaluated left-to-right when Fight is pressed; permanent
/// buffs & shop auras persist on Host A for the rest of the run).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopAbility {
    /// Give the ally ahead (`slot - 1`) `+pwr/+hp` permanently (Squire).
    BuffAllyAhead { pwr: i32, hp: i32 },

    /// Add `◈` Aura permanently to me and the ally ahead (`slot - 1`) (Druid).
    AddAuraToMeAndAhead { aura: UnitAuraKind, charges: u8 },

    /// Give me and the ally ahead `+pwr/+hp` AND `◈` Aura permanently (Thornblade).
    BuffAndAuraMeAndAhead {
        pwr: i32,
        hp: i32,
        aura: UnitAuraKind,
        charges: u8,
    },

    /// Add `+charges` to all `◈` Auras on me and adjacent allies; if none exist on those slots,
    /// gain `fallback_aura × fallback_charges` on me (Enchanter).
    RechargeAdjacentOrGain {
        charges: u8,
        fallback_aura: UnitAuraKind,
        fallback_charges: u8,
    },

    /// Give all allies `+pwr/+0` permanently (adjacent Grafted allies gain `+pwr/+hp`) (Treant).
    BuffAllAlliesDoubleGrafted { pwr: i32, hp: i32 },

    /// Add `+charges` to all `◈` Auras on your board, give every ally with an Aura `+pwr/+hp`
    /// permanently, and give allies without an Aura `+non_aura_pwr/+0` permanently (Grovekeeper).
    RechargeBoardAndBuffAuraAllies {
        charges: u8,
        pwr: i32,
        hp: i32,
        non_aura_pwr: i32,
    },
}

impl ShopAbility {
    pub fn to_golden(&self) -> Self {
        match *self {
            Self::BuffAllyAhead { pwr, hp } => Self::BuffAllyAhead {
                pwr: pwr * 2,
                hp: hp * 2,
            },
            Self::AddAuraToMeAndAhead { aura, charges } => Self::AddAuraToMeAndAhead {
                aura,
                charges: charges.saturating_mul(2),
            },
            Self::BuffAndAuraMeAndAhead {
                pwr,
                hp,
                aura,
                charges,
            } => Self::BuffAndAuraMeAndAhead {
                pwr: pwr * 2,
                hp: hp * 2,
                aura,
                charges: charges.saturating_mul(2),
            },
            Self::RechargeAdjacentOrGain {
                charges,
                fallback_aura,
                fallback_charges,
            } => Self::RechargeAdjacentOrGain {
                charges: charges.saturating_mul(2),
                fallback_aura,
                fallback_charges: fallback_charges.saturating_mul(2),
            },
            Self::BuffAllAlliesDoubleGrafted { pwr, hp } => Self::BuffAllAlliesDoubleGrafted {
                pwr: pwr * 2,
                hp: hp * 2,
            },
            Self::RechargeBoardAndBuffAuraAllies {
                charges,
                pwr,
                hp,
                non_aura_pwr,
            } => Self::RechargeBoardAndBuffAuraAllies {
                charges: charges.saturating_mul(2),
                pwr: pwr * 2,
                hp: hp * 2,
                non_aura_pwr: non_aura_pwr * 2,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Core Card Definition & Curated True Fusion Table
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreCardDef {
    /// Stable lowercase slug matching `assets/cards/recipes.json` & `forge_recipes.json`.
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub primary: CardColor,
    pub secondary: Option<CardColor>,
    pub is_fusion: bool,
    /// For curated True Fusions: the resonant parent pair `(parent_a_id, parent_b_id)`.
    pub fusion_pair: Option<(String, String)>,
    pub base_pwr: i32,
    pub base_hp: i32,
    /// Rich-text markup matching `rich_text::parse` for rendering on cards & overlays.
    pub idea_text: String,
    /// Optional Golden (`★`) rich-text markup override.
    pub golden_idea_text: Option<String>,
    pub combat_abilities: Vec<CoreAbility>,
    pub shop_abilities: Vec<ShopAbility>,
    pub recipe_id: String,
    pub paper_seed_x10: i32,
}

impl CoreCardDef {
    pub fn tier_enum(&self) -> Tier {
        match self.tier {
            1 => Tier::One,
            2 => Tier::Two,
            3 => Tier::Three,
            _ => Tier::Four,
        }
    }

    pub fn stats(&self, golden: bool) -> (i32, i32) {
        if golden {
            (self.base_pwr * 2, self.base_hp * 2)
        } else {
            (self.base_pwr, self.base_hp)
        }
    }

    pub fn combat_abilities_for(&self, golden: bool) -> Vec<CoreAbility> {
        if golden {
            self.combat_abilities
                .iter()
                .map(CoreAbility::to_golden)
                .collect()
        } else {
            self.combat_abilities.clone()
        }
    }

    pub fn shop_abilities_for(&self, golden: bool) -> Vec<ShopAbility> {
        if golden {
            self.shop_abilities
                .iter()
                .map(ShopAbility::to_golden)
                .collect()
        } else {
            self.shop_abilities.clone()
        }
    }

    pub fn idea_text_for(&self, golden: bool) -> &str {
        if golden {
            self.golden_idea_text.as_deref().unwrap_or(&self.idea_text)
        } else {
            &self.idea_text
        }
    }
}

/// Complete Core Autobattler catalog (20 base cards + 10 curated True Fusions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreCatalog {
    pub cards: Vec<CoreCardDef>,
}

impl CoreCatalog {
    pub fn starter() -> Self {
        Self {
            cards: starter_core_cards(),
        }
    }

    pub fn card(&self, id: &str) -> Option<&CoreCardDef> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn base_cards(&self) -> impl Iterator<Item = &CoreCardDef> {
        self.cards.iter().filter(|c| !c.is_fusion)
    }

    pub fn fusion_cards(&self) -> impl Iterator<Item = &CoreCardDef> {
        self.cards.iter().filter(|c| c.is_fusion)
    }

    pub fn max_base_tier(&self) -> u8 {
        self.base_cards().map(|c| c.tier).max().unwrap_or(1)
    }

    /// Finds the curated Level-2 True Fusion unlocked by grafting `id_a` and `id_b` (order-independent).
    pub fn fusion_for_pair(&self, id_a: &str, id_b: &str) -> Option<&CoreCardDef> {
        self.fusion_cards().find(|f| {
            f.fusion_pair
                .as_ref()
                .is_some_and(|(pa, pb)| (pa == id_a && pb == id_b) || (pa == id_b && pb == id_a))
        })
    }

    /// Base Unit cards eligible for the Shop at `unlocked_tier` (Unit cards only; fusions excluded).
    pub fn shop_pool(&self, unlocked_tier: u8) -> Vec<&CoreCardDef> {
        let cap = unlocked_tier.min(self.max_base_tier());
        self.base_cards().filter(|c| c.tier <= cap).collect()
    }

    /// Non-fusion cards for a Discover Pick-1-of-3 at `target_tier` (clamped to available base tiers).
    pub fn discover_pool(&self, target_tier: u8) -> Vec<&CoreCardDef> {
        let tier = target_tier.clamp(1, self.max_base_tier());
        let mut exact: Vec<&CoreCardDef> = self.base_cards().filter(|c| c.tier == tier).collect();
        if exact.len() >= 3 {
            return exact;
        }
        let mut fallback: Vec<&CoreCardDef> = self
            .base_cards()
            .filter(|c| c.tier != tier)
            .collect();
        fallback.sort_by_key(|c| (c.tier.abs_diff(tier), c.id.as_str()));
        exact.extend(fallback);
        exact
    }
}

#[allow(clippy::too_many_arguments)]
fn base(
    id: &str,
    name: &str,
    tier: u8,
    primary: CardColor,
    base_pwr: i32,
    base_hp: i32,
    idea_text: &str,
    golden_idea_text: Option<&str>,
    combat_abilities: Vec<CoreAbility>,
    shop_abilities: Vec<ShopAbility>,
    paper_seed_x10: i32,
) -> CoreCardDef {
    CoreCardDef {
        id: id.to_string(),
        name: name.to_string(),
        tier,
        primary,
        secondary: None,
        is_fusion: false,
        fusion_pair: None,
        base_pwr,
        base_hp,
        idea_text: idea_text.to_string(),
        golden_idea_text: golden_idea_text.map(str::to_string),
        combat_abilities,
        shop_abilities,
        recipe_id: id.to_string(),
        paper_seed_x10,
    }
}

#[allow(clippy::too_many_arguments)]
fn fusion(
    id: &str,
    name: &str,
    tier: u8,
    primary: CardColor,
    secondary: CardColor,
    parent_a: &str,
    parent_b: &str,
    base_pwr: i32,
    base_hp: i32,
    idea_text: &str,
    golden_idea_text: Option<&str>,
    combat_abilities: Vec<CoreAbility>,
    shop_abilities: Vec<ShopAbility>,
    paper_seed_x10: i32,
) -> CoreCardDef {
    CoreCardDef {
        id: id.to_string(),
        name: name.to_string(),
        tier,
        primary,
        secondary: Some(secondary),
        is_fusion: true,
        fusion_pair: Some((parent_a.to_string(), parent_b.to_string())),
        base_pwr,
        base_hp,
        idea_text: idea_text.to_string(),
        golden_idea_text: golden_idea_text.map(str::to_string),
        combat_abilities,
        shop_abilities,
        recipe_id: id.to_string(),
        paper_seed_x10,
    }
}

/// The settled 20 base cards + 10 curated True Fusions from `DESIGN.md` (lines 295–331).
pub fn starter_core_cards() -> Vec<CoreCardDef> {
    use CardColor::*;
    use CoreAbility::*;
    use CoreToken::*;
    use ShopAbility::*;
    use UnitAuraKind::*;

    vec![
        // ---- SOLAR (4 base) ----
        base(
            "knight",
            "Knight",
            1,
            Solar,
            2,
            4,
            "[t:Start of battle:] Add [la:Shield ×1] to me.",
            Some("[t:Start of battle:] Add [la:Shield ×2] to me."),
            vec![StartOfBattleSelfAura {
                aura: Shield,
                charges: 1,
            }],
            vec![],
            17,
        ),
        base(
            "squire",
            "Squire",
            1,
            Solar,
            2,
            3,
            "[t:End of shop:] Give the ally ahead of me [p:+3 PWR] permanently.",
            Some("[t:End of shop:] Give the ally ahead of me [p:+6 PWR] permanently."),
            vec![],
            vec![BuffAllyAhead { pwr: 3, hp: 0 }],
            29,
        ),
        base(
            "captain",
            "Captain",
            2,
            Solar,
            4,
            5,
            "[t:While I live:] Your team has [ta:Armor] (take 1 less damage from strikes, min 1).",
            Some("[t:While I live:] Your team has [ta:Armor] (take 2 less damage from strikes, min 1)."),
            vec![TeamArmor { amount: 1 }],
            vec![],
            31,
        ),
        base(
            "paladin",
            "Paladin",
            3,
            Solar,
            5,
            3,
            "[t:Start of battle:] Add [la:Shield ×1] to me. [t:While I live:] When any friendly [la:Shield] breaks, give your front ally [p:+2 PWR].",
            Some("[t:Start of battle:] Add [la:Shield ×2] to me. [t:While I live:] When any friendly [la:Shield] breaks, give your front ally [p:+4 PWR]."),
            vec![
                StartOfBattleSelfAura {
                    aura: Shield,
                    charges: 1,
                },
                OnFriendlyShieldBreakBuffFront { pwr: 2, hp: 0 },
            ],
            vec![],
            44,
        ),
        // ---- CRIMSON (4 base) ----
        base(
            "dual_wielder",
            "Dual Wielder",
            1,
            Crimson,
            2,
            4,
            "[t:Strikes twice.]",
            Some("[t:Strikes 3 times.]"),
            vec![ExtraStrikes { extra_strikes: 1 }],
            vec![],
            53,
        ),
        base(
            "archer",
            "Archer",
            1,
            Crimson,
            2,
            3,
            "[t:Start of turn:] Deal [d:1 damage] to the enemy front.",
            Some("[t:Start of turn:] Deal [d:2 damage] to the enemy front."),
            vec![StartOfTurnDamageEnemyFront { damage: 1 }],
            vec![],
            62,
        ),
        base(
            "bannerman",
            "Bannerman",
            2,
            Crimson,
            3,
            4,
            "[t:When the ally ahead of me strikes:] Give it [p:+2 PWR].",
            Some("[t:When the ally ahead of me strikes:] Give it [p:+4 PWR]."),
            vec![WhenAllyAheadStrikesBuffPwr { pwr: 2 }],
            vec![],
            71,
        ),
        base(
            "berserker",
            "Berserker",
            3,
            Crimson,
            4,
            5,
            "[t:On strike:] Deal [d:3 damage] to the enemy back unit.",
            Some("[t:On strike:] Deal [d:6 damage] to the enemy back unit."),
            vec![OnStrikeDamageEnemyBack { damage: 3 }],
            vec![],
            84,
        ),
        // ---- COBALT (4 base) ----
        base(
            "hexer",
            "Hexer",
            1,
            Cobalt,
            2,
            5,
            "[t:Start of battle:] Add [la:Hex ×2] to the enemy front.",
            Some("[t:Start of battle:] Add [la:Hex ×3] to the enemy front."),
            vec![StartOfBattleEnemyFrontAura {
                aura: Hex,
                charges: 2,
            }],
            vec![],
            91,
        ),
        base(
            "mimic",
            "Mimic",
            2,
            Cobalt,
            1,
            2,
            "[t:Start of battle:] Copy the enemy front unit's ideas.",
            Some("[t:Start of battle:] Copy the enemy front unit's ideas."),
            vec![StartOfBattleCopyEnemyFront],
            vec![],
            103,
        ),
        base(
            "apprentice",
            "Apprentice",
            2,
            Cobalt,
            5,
            4,
            "[t:When the ally ahead of me dies:] Gain [p:+1/+1] and inherit all of its ideas and [la:Auras].",
            Some("[t:When the ally ahead of me dies:] Gain [p:+2/+2] and inherit all of its ideas and [la:Auras]."),
            vec![WhenAllyAheadDiesInherit { pwr: 1, hp: 1 }],
            vec![],
            114,
        ),
        base(
            "enchanter",
            "Enchanter",
            3,
            Cobalt,
            4,
            4,
            "[t:End of shop:] Add [p:+1] charge to all [la:Auras] on me and adjacent allies (if none can charge, gain [la:Shield ×1]).",
            Some("[t:End of shop:] Add [p:+2] charges to all [la:Auras] on me and adjacent allies (if none can charge, gain [la:Shield ×2])."),
            vec![],
            vec![RechargeAdjacentOrGain {
                charges: 1,
                fallback_aura: Shield,
                fallback_charges: 1,
            }],
            126,
        ),
        // ---- EMERALD (4 base) ----
        base(
            "dragon_egg",
            "Dragon Egg",
            1,
            Emerald,
            1,
            3,
            "[t:On death:] Summon a [p:5/5] Dragon here.",
            Some("[t:On death:] Summon a [p:10/10] Dragon here."),
            vec![OnDeathSummonHere {
                token: Dragon,
                pwr: 5,
                hp: 5,
                entry_aoe: 0,
            }],
            vec![],
            135,
        ),
        base(
            "druid",
            "Druid",
            1,
            Emerald,
            2,
            4,
            "[t:End of shop:] Add [la:Thorns ×1] permanently to me and the ally ahead of me.",
            Some("[t:End of shop:] Add [la:Thorns ×2] permanently to me and the ally ahead of me."),
            vec![],
            vec![AddAuraToMeAndAhead {
                aura: Thorns,
                charges: 1,
            }],
            142,
        ),
        base(
            "beastmaster",
            "Beastmaster",
            2,
            Emerald,
            3,
            4,
            "[t:Start of turn:] If you have no Wolf, summon a [p:4/2] Wolf behind me.",
            Some("[t:Start of turn:] If you have no Wolf, summon an [p:8/4] Wolf behind me."),
            vec![StartOfTurnSummonInFront {
                token: Wolf,
                pwr: 4,
                hp: 2,
                extra_strikes: 0,
            }],
            vec![],
            158,
        ),
        base(
            "treant",
            "Treant",
            3,
            Emerald,
            5,
            6,
            "[t:End of shop:] Give all allies [p:+1 PWR] permanently (adjacent Grafted allies gain [p:+2 PWR] instead).",
            Some("[t:End of shop:] Give all allies [p:+2 PWR] permanently (adjacent Grafted allies gain [p:+4 PWR] instead)."),
            vec![],
            vec![BuffAllAlliesDoubleGrafted { pwr: 1, hp: 0 }],
            167,
        ),
        // ---- VIOLET (4 base) ----
        base(
            "cultist",
            "Cultist",
            1,
            Violet,
            2,
            3,
            "[t:Start of battle:] If you have another ally, destroy myself; give all allies [p:+3/+2] and gain [p:+2 Gold] next shop.",
            Some("[t:Start of battle:] If you have another ally, destroy myself; give all allies [p:+6/+4] and gain [p:+4 Gold] next shop."),
            vec![StartOfBattleSacrificeBuffAllies {
                pwr: 3,
                hp: 2,
                next_shop_gold: 2,
            }],
            vec![],
            179,
        ),
        base(
            "reaper",
            "Reaper",
            2,
            Violet,
            3,
            4,
            "[t:While I live:] Your team has [ta:Vengeance] (when an ally dies, allies gain [p:+1 PWR]).",
            Some("[t:While I live:] Your team has [ta:Vengeance] (when an ally dies, allies gain [p:+2 PWR])."),
            vec![TeamVengeance { amount: 1 }],
            vec![],
            188,
        ),
        base(
            "necromancer",
            "Necromancer",
            2,
            Violet,
            3,
            4,
            "[t:When a non-Skeleton ally dies:] Summon a [p:4/1] Skeleton in its place.",
            Some("[t:When a non-Skeleton ally dies:] Summon an [p:8/2] Skeleton in its place."),
            vec![WhenNonSkeletonAllyDiesSummonHere { pwr: 4, hp: 1 }],
            vec![],
            195,
        ),
        base(
            "vampire",
            "Vampire",
            3,
            Violet,
            5,
            4,
            "[t:On strike:] Steal [d:2 HP] from my target (on kill, permanently gain [p:+1 HP]).",
            Some("[t:On strike:] Steal [d:4 HP] from my target (on kill, permanently gain [p:+2 HP])."),
            vec![OnStrikeStealHp {
                steal_hp: 2,
                perm_hp_on_kill: 1,
            }],
            vec![],
            204,
        ),
        // ---- 10 CURATED LEVEL-2 TRUE FUSIONS (T2–T4) ----
        fusion(
            "vanguard",
            "Vanguard",
            2,
            Solar,
            Crimson,
            "knight",
            "archer",
            4,
            3,
            "[t:Start of battle:] Add [la:Shield ×2] to me. [t:When a] [la:Shield] [t:breaks on me:] Deal half my PWR (rounded up) to the enemy front.",
            Some("[t:Start of battle:] Add [la:Shield ×2] to me. [t:When a] [la:Shield] [t:breaks on me:] Deal my PWR to the enemy front."),
            vec![
                StartOfBattleSelfAura {
                    aura: Shield,
                    charges: 2,
                },
                OnMyShieldBreakDealMyPwr { num: 1, denom: 2 },
            ],
            vec![],
            292,
        ),
        fusion(
            "thornblade",
            "Thornblade",
            2,
            Solar,
            Emerald,
            "squire",
            "druid",
            8,
            7,
            "[t:End of shop:] Give me and the ally ahead [p:+4 PWR] and [la:Thorns ×2] permanently.",
            Some("[t:End of shop:] Give me and the ally ahead [p:+8 PWR] and [la:Thorns ×3] permanently."),
            vec![],
            vec![BuffAndAuraMeAndAhead {
                pwr: 4,
                hp: 0,
                aura: Thorns,
                charges: 2,
            }],
            304,
        ),
        fusion(
            "plague_drake",
            "Plague Drake",
            2,
            Emerald,
            Violet,
            "dragon_egg",
            "cultist",
            5,
            5,
            "[t:Start of battle:] Give all allies [p:+2/+1]. [t:On death:] Summon a [p:6/4] Dragon here that deals [d:3] to all enemies.",
            Some("[t:Start of battle:] Give all allies [p:+4/+2]. [t:On death:] Summon a [p:12/8] Dragon here that deals [d:6] to all enemies."),
            vec![
                StartOfBattleBuffAllAllies { pwr: 2, hp: 1 },
                OnDeathSummonHere {
                    token: Dragon,
                    pwr: 6,
                    hp: 4,
                    entry_aoe: 3,
                },
            ],
            vec![],
            318,
        ),
        fusion(
            "lich",
            "Lich",
            3,
            Cobalt,
            Violet,
            "mimic",
            "necromancer",
            6,
            5,
            "[t:When a non-Token enemy dies:] Summon a [p:2/2] Skeleton in front of me with that enemy's ideas.",
            Some("[t:When a non-Token enemy dies:] Summon a [p:4/4] Skeleton in front of me with that enemy's ideas."),
            vec![WhenEnemyDiesSummonWithIdeas { pwr: 2, hp: 2 }],
            vec![],
            331,
        ),
        fusion(
            "pack_leader",
            "Pack Leader",
            3,
            Emerald,
            Crimson,
            "beastmaster",
            "dual_wielder",
            8,
            6,
            "[t:Strikes twice. Start of turn:] If you have no Wolf, summon a [p:5/2] Wolf behind me that also strikes twice.",
            Some("[t:Strikes 3 times. Start of turn:] If you have no Wolf, summon a [p:10/4] Wolf behind me that strikes 3 times."),
            vec![
                ExtraStrikes { extra_strikes: 1 },
                StartOfTurnSummonInFront {
                    token: Wolf,
                    pwr: 5,
                    hp: 2,
                    extra_strikes: 1,
                },
            ],
            vec![],
            340,
        ),
        fusion(
            "runeguard",
            "Runeguard",
            3,
            Solar,
            Cobalt,
            "captain",
            "hexer",
            9,
            7,
            "[t:While I live:] Your team has [ta:Armor]. [t:Start of battle & turn:] Add [la:Hex ×1] to the enemy front.",
            Some("[t:While I live:] Your team has [ta:Armor] (2). [t:Start of battle & turn:] Add [la:Hex ×2] to the enemy front."),
            vec![
                TeamArmor { amount: 1 },
                StartOfBattleEnemyFrontAura {
                    aura: Hex,
                    charges: 1,
                },
                StartOfTurnEnemyFrontAura {
                    aura: Hex,
                    charges: 1,
                },
            ],
            vec![],
            351,
        ),
        fusion(
            "battle_mage",
            "Battle Mage",
            3,
            Crimson,
            Cobalt,
            "bannerman",
            "apprentice",
            4,
            3,
            "[t:Start of battle:] Copy the ally ahead's ideas. [t:When the ally ahead strikes:] Deal [d:2 damage] to the enemy front.",
            Some("[t:Start of battle:] Copy the ally ahead's ideas. [t:When the ally ahead strikes:] Deal [d:4 damage] to the enemy front."),
            vec![
                StartOfBattleCopyAllyAhead,
                WhenAllyAheadStrikesDamageEnemyFront { damage: 2 },
            ],
            vec![],
            362,
        ),
        fusion(
            "soulwarden",
            "Soulwarden",
            4,
            Solar,
            Violet,
            "paladin",
            "vampire",
            7,
            4,
            "[t:Start of battle:] Add [la:Shield ×2] to me. [t:When any friendly] [la:Shield] [t:breaks:] Steal [d:1 HP] from the enemy front and give your front ally [p:+2 PWR].",
            Some("[t:Start of battle:] Add [la:Shield ×2] to me. [t:When any friendly] [la:Shield] [t:breaks:] Steal [d:2 HP] from the enemy front and give your front ally [p:+4 PWR]."),
            vec![
                StartOfBattleSelfAura {
                    aura: Shield,
                    charges: 2,
                },
                OnFriendlyShieldBreakStealAndBuffFront {
                    steal_hp: 1,
                    pwr: 2,
                    hp: 0,
                },
            ],
            vec![],
            375,
        ),
        fusion(
            "doombringer",
            "Doombringer",
            4,
            Crimson,
            Violet,
            "berserker",
            "reaper",
            9,
            8,
            "[t:While I live:] Your team has [ta:Vengeance]. [t:On strike:] Deal [d:3] to enemy back per ally that died this battle.",
            Some("[t:While I live:] Your team has [ta:Vengeance] (2). [t:On strike:] Deal [d:6] to enemy back per ally that died this battle."),
            vec![
                TeamVengeance { amount: 1 },
                OnStrikeDamageEnemyBackPerDeadAlly { per_dead_ally: 3 },
            ],
            vec![],
            388,
        ),
        fusion(
            "grovekeeper",
            "Grovekeeper",
            4,
            Cobalt,
            Emerald,
            "enchanter",
            "treant",
            9,
            6,
            "[t:End of shop:] Add [p:+1] charge to all [la:Auras] on your board; give allies with an Aura [p:+3 PWR] and others [p:+1 PWR] permanently.",
            Some("[t:End of shop:] Add [p:+2] charges to all [la:Auras] on your board; give allies with an Aura [p:+6 PWR] and others [p:+2 PWR] permanently."),
            vec![],
            vec![RechargeBoardAndBuffAuraAllies {
                charges: 1,
                pwr: 3,
                hp: 0,
                non_aura_pwr: 1,
            }],
            401,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    use super::*;

    #[test]
    fn catalog_matches_design_spec_20_base_cards_and_10_curated_fusions() {
        use CardColor::*;

        let cat = CoreCatalog::starter();
        let base: Vec<&CoreCardDef> = cat.base_cards().collect();
        let fusions: Vec<&CoreCardDef> = cat.fusion_cards().collect();
        assert_eq!(base.len(), 20, "must have exactly 20 re-authored base cards");
        assert_eq!(fusions.len(), 10, "must have exactly 10 curated True Fusions");

        // Tier distribution: 8 T1 / 7 T2 / 5 T3 base cards; 3 T2 / 4 T3 / 3 T4 fusions.
        assert_eq!(base.iter().filter(|c| c.tier == 1).count(), 8);
        assert_eq!(base.iter().filter(|c| c.tier == 2).count(), 7);
        assert_eq!(base.iter().filter(|c| c.tier == 3).count(), 5);
        assert_eq!(fusions.iter().filter(|c| c.tier == 2).count(), 3);
        assert_eq!(fusions.iter().filter(|c| c.tier == 3).count(), 4);
        assert_eq!(fusions.iter().filter(|c| c.tier == 4).count(), 3);

        // Every color has 4 base cards and appears in Tiers I, II, and III.
        for color in [Solar, Crimson, Cobalt, Emerald, Violet] {
            let of_color: Vec<&CoreCardDef> = base.iter().copied().filter(|c| c.primary == color).collect();
            assert_eq!(of_color.len(), 4, "{color:?} must have 4 base cards");
            for tier in 1..=3 {
                assert!(
                    of_color.iter().any(|c| c.tier == tier),
                    "{color:?} must be represented in Tier {tier}"
                );
            }
        }

        // Exact table check of all 20 base cards against DESIGN.md lines 295-316.
        let expected_base = [
            ("knight", "Knight", Solar, 1, 2, 4),
            ("squire", "Squire", Solar, 1, 2, 3),
            ("captain", "Captain", Solar, 2, 4, 5),
            ("paladin", "Paladin", Solar, 3, 5, 3),
            ("dual_wielder", "Dual Wielder", Crimson, 1, 2, 4),
            ("archer", "Archer", Crimson, 1, 2, 3),
            ("bannerman", "Bannerman", Crimson, 2, 3, 4),
            ("berserker", "Berserker", Crimson, 3, 4, 5),
            ("hexer", "Hexer", Cobalt, 1, 2, 5),
            ("mimic", "Mimic", Cobalt, 2, 1, 2),
            ("apprentice", "Apprentice", Cobalt, 2, 5, 4),
            ("enchanter", "Enchanter", Cobalt, 3, 4, 4),
            ("dragon_egg", "Dragon Egg", Emerald, 1, 1, 3),
            ("druid", "Druid", Emerald, 1, 2, 4),
            ("beastmaster", "Beastmaster", Emerald, 2, 3, 4),
            ("treant", "Treant", Emerald, 3, 5, 6),
            ("cultist", "Cultist", Violet, 1, 2, 3),
            ("reaper", "Reaper", Violet, 2, 3, 4),
            ("necromancer", "Necromancer", Violet, 2, 3, 4),
            ("vampire", "Vampire", Violet, 3, 5, 4),
        ];
        for (id, name, color, tier, pwr, hp) in expected_base {
            let def = cat.card(id).unwrap_or_else(|| panic!("missing base card {id}"));
            assert!(!def.is_fusion);
            assert_eq!(def.name, name);
            assert_eq!(def.primary, color);
            assert_eq!(def.secondary, None);
            assert_eq!(def.tier, tier);
            assert_eq!((def.base_pwr, def.base_hp), (pwr, hp));
            assert!(!crate::rich_text::parse(def.idea_text_for(false)).is_empty());
            assert!(!crate::rich_text::parse(def.idea_text_for(true)).is_empty());
        }

        // Exact table check of all 10 curated True Fusions against DESIGN.md lines 318-331.
        let expected_fusions = [
            ("vanguard", "Vanguard", 2, Solar, Crimson, "knight", "archer", 4, 3),
            ("thornblade", "Thornblade", 2, Solar, Emerald, "squire", "druid", 8, 7),
            ("plague_drake", "Plague Drake", 2, Emerald, Violet, "dragon_egg", "cultist", 5, 5),
            ("lich", "Lich", 3, Cobalt, Violet, "mimic", "necromancer", 6, 5),
            ("pack_leader", "Pack Leader", 3, Emerald, Crimson, "beastmaster", "dual_wielder", 8, 6),
            ("runeguard", "Runeguard", 3, Solar, Cobalt, "captain", "hexer", 9, 7),
            ("battle_mage", "Battle Mage", 3, Crimson, Cobalt, "bannerman", "apprentice", 4, 3),
            ("soulwarden", "Soulwarden", 4, Solar, Violet, "paladin", "vampire", 7, 4),
            ("doombringer", "Doombringer", 4, Crimson, Violet, "berserker", "reaper", 9, 8),
            ("grovekeeper", "Grovekeeper", 4, Cobalt, Emerald, "enchanter", "treant", 9, 6),
        ];
        let mut paired_bases = HashSet::new();
        for (id, name, tier, c1, c2, pa, pb, pwr, hp) in expected_fusions {
            let def = cat.card(id).unwrap_or_else(|| panic!("missing fusion {id}"));
            assert!(def.is_fusion);
            assert_eq!(def.name, name);
            assert_eq!(def.tier, tier);
            assert_eq!(def.primary, c1);
            assert_eq!(def.secondary, Some(c2));
            assert_eq!((def.base_pwr, def.base_hp), (pwr, hp));
            assert_eq!(cat.fusion_for_pair(pa, pb).map(|f| f.id.as_str()), Some(id));
            assert_eq!(cat.fusion_for_pair(pb, pa).map(|f| f.id.as_str()), Some(id));
            assert!(paired_bases.insert(pa), "base card {pa} used in multiple fusions");
            assert!(paired_bases.insert(pb), "base card {pb} used in multiple fusions");
            assert!(!crate::rich_text::parse(def.idea_text_for(false)).is_empty());
            assert!(!crate::rich_text::parse(def.idea_text_for(true)).is_empty());
        }
        assert_eq!(paired_bases.len(), 20, "all 20 base cards must belong to 1 curated fusion");
    }

    #[test]
    fn golden_forms_double_stats_and_idea_numbers_across_all_30_cards() {
        let cat = CoreCatalog::starter();
        for def in &cat.cards {
            assert_eq!(def.stats(true), (def.base_pwr * 2, def.base_hp * 2));
            assert_eq!(def.combat_abilities_for(true).len(), def.combat_abilities.len());
            assert_eq!(def.shop_abilities_for(true).len(), def.shop_abilities.len());
        }

        // Dual Wielder: Strikes twice (extra=1) -> Golden: Strikes 3 times (extra=2)
        let dw = cat.card("dual_wielder").unwrap();
        assert_eq!(
            dw.combat_abilities_for(true),
            vec![CoreAbility::ExtraStrikes { extra_strikes: 2 }]
        );

        // Pack Leader: Strikes twice + 5/2 Wolf (Strikes twice) -> Golden: Strikes 3 times + 10/4 Wolf (Strikes 3 times)
        let pl = cat.card("pack_leader").unwrap();
        assert_eq!(
            pl.combat_abilities_for(true),
            vec![
                CoreAbility::ExtraStrikes { extra_strikes: 2 },
                CoreAbility::StartOfTurnSummonInFront {
                    token: CoreToken::Wolf,
                    pwr: 10,
                    hp: 4,
                    extra_strikes: 2,
                },
            ]
        );
    }

    #[test]
    fn every_card_fusion_token_and_aura_maps_cleanly_to_portrait_forge_and_recipes() {
        let assets_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let forge_raw = std::fs::read_to_string(assets_root.join("cards/forge_recipes.json"))
            .expect("read assets/cards/forge_recipes.json");
        let forge_json: serde_json::Value =
            serde_json::from_str(&forge_raw).expect("parse forge_recipes.json");
        let forge_cards = forge_json["cards"].as_object().expect("forge cards object");
        let forge_auras = forge_json["auras"].as_object().expect("forge auras object");

        let recipes_raw = std::fs::read_to_string(assets_root.join("cards/recipes.json"))
            .expect("read assets/cards/recipes.json");
        let recipes_json: serde_json::Value =
            serde_json::from_str(&recipes_raw).expect("parse recipes.json");
        let rec_cards = recipes_json["cards"].as_object().expect("recipes cards object");
        let rec_auras = recipes_json["auras"].as_object().expect("recipes auras object");

        let cat = CoreCatalog::starter();

        // 1. Every one of the 20 base cards must exist in BOTH forge_recipes.json and recipes.json.
        for def in cat.base_cards() {
            assert!(
                forge_cards.contains_key(&def.recipe_id),
                "base card '{}' missing from assets/cards/forge_recipes.json",
                def.recipe_id
            );
            assert!(
                rec_cards.contains_key(&def.recipe_id),
                "base card '{}' missing from assets/cards/recipes.json",
                def.recipe_id
            );
        }

        // 2. Every one of the 10 True Fusions and 3 tokens must resolve in recipes.json (and
        //    existing Portrait Forge recipes like lich/wolf/skeleton must match forge_recipes.json).
        for def in cat.fusion_cards() {
            assert!(
                rec_cards.contains_key(&def.recipe_id),
                "fusion '{}' missing from assets/cards/recipes.json",
                def.recipe_id
            );
        }
        assert!(forge_cards.contains_key("lich"));
        for token in CoreToken::ALL {
            assert!(
                rec_cards.contains_key(token.recipe_id()),
                "token '{}' missing from assets/cards/recipes.json",
                token.recipe_id()
            );
        }
        assert!(forge_cards.contains_key("wolf"));
        assert!(forge_cards.contains_key("skeleton"));

        // 3. All 5 auras (3 Unit + 2 Team) must exist in BOTH forge_recipes.json and recipes.json.
        for ua in UnitAuraKind::ALL {
            assert!(
                forge_auras.contains_key(ua.recipe_id()),
                "unit aura '{}' missing from forge_recipes.json",
                ua.recipe_id()
            );
            assert!(
                rec_auras.contains_key(ua.recipe_id()),
                "unit aura '{}' missing from recipes.json",
                ua.recipe_id()
            );
        }
        for ta in TeamAuraKind::ALL {
            assert!(
                forge_auras.contains_key(ta.recipe_id()),
                "team aura '{}' missing from forge_recipes.json",
                ta.recipe_id()
            );
            assert!(
                rec_auras.contains_key(ta.recipe_id()),
                "team aura '{}' missing from recipes.json",
                ta.recipe_id()
            );
        }

        // 4. Every plate_path referenced by forge_recipes.json must exist on disk, and every
        //    forge card key must correspond to a known CoreCatalog card or CoreToken (zero orphans).
        let valid_ids: HashMap<&str, ()> = cat
            .cards
            .iter()
            .map(|c| (c.recipe_id.as_str(), ()))
            .chain(CoreToken::ALL.iter().map(|t| (t.recipe_id(), ())))
            .collect();
        for (id, entry) in forge_cards {
            assert!(
                valid_ids.contains_key(id.as_str()),
                "forge_recipes.json card '{id}' has no matching CoreCatalog card or CoreToken"
            );
            if let Some(plate) = entry["subject"]["plate_path"].as_str() {
                assert!(
                    assets_root.join(plate).is_file(),
                    "forge plate '{plate}' for '{id}' missing on disk"
                );
            }
        }
        for (id, entry) in forge_auras {
            if let Some(plate) = entry["subject"]["plate_path"].as_str() {
                assert!(
                    assets_root.join(plate).is_file(),
                    "forge aura plate '{plate}' for '{id}' missing on disk"
                );
            }
        }
    }
}
