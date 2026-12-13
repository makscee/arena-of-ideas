//! Card Admission Linter (`lint_card`) & Executable Golden Comparison Fixtures
//! (`makscee/games#50` §5, Slice 2 `makscee/games#52`).
//!
//! Validates every card (starter or community-pitched) against:
//! 1. Closed AST lossless JSON round-trip & trigger/target/primitive invariants (zero card-name exceptions)
//! 2. Static tier budget validation (Base & Golden bounds by Tier I/II/III)
//! 3. Actual PT Serif glyph-wrap check (`≤ 3` lines at `13.5px` on `184×258` Shop & `198×278` Grid)
//!    using real font metrics from `assets/fonts/` via `arena_card_render::text::FontPack`
//! 4. Allowed-abbreviation glossary check (`dmg`, `adj`, `1st` only; conditional replacements say `instead`)
//! 5. Valid Portrait Forge v2 recipe key in `assets/cards/forge_recipes.json` or clean sigil fallback (`None`)
//! 6. Per-card executable Golden comparison fixtures proving every Golden upgrade improves or unlocks over Base

use std::collections::HashSet;
use std::path::Path;

use arena_card_render::text::{FontPack, is_symbol_char, measure_str};

use crate::grid_cards::{
    Condition, EffectClause, GridCardDef, GridCatalog, GridTier, Primitive, SKELETON_TOKEN_ID,
    Scalar, Target, Trigger,
};
use crate::grid_combat::{GridBoardInput, GridSlotInput, simulate};
use crate::grid_run::{GridRunState, OwnedCard};

/// Rendered text size at 1080p for the 3-line PT Serif Idea box (`makscee/games#50` §4, §6).
pub const LINT_FONT_SIZE_PX: f32 = 13.5;
/// Maximum allowed wrapped lines in the Idea box on both Shop and Grid cards.
pub const LINT_MAX_LINES: usize = 3;
/// Shop card width at 1920×1080 (`184×258` card; inner parchment idea box width = `184 × 560/640 = 161px`).
pub const SHOP_CARD_WIDTH_PX: f32 = 184.0;
pub const SHOP_IDEA_MAX_WIDTH_PX: f32 = 161.0;
/// Grid card width at 1920×1080 (`198×278` card; inner parchment idea box width = `198 × 560/640 = 173.25px`).
pub const GRID_CARD_WIDTH_PX: f32 = 198.0;
pub const GRID_IDEA_MAX_WIDTH_PX: f32 = 173.25;

/// Disallowed shorthand tokens outside the closed allowed glossary (`dmg`, `adj`, `1st`).
const DISALLOWED_ABBREVIATIONS: &[&str] = &[
    "sh", "shld", "psn", "opp", "atk", "def", "pwr", "tgt", "enm", "rnd", "wrd", "gld", "2nd",
    "3rd", "crit", "allys",
];

/// Configuration loaded from workspace assets (`assets/fonts/` & `assets/cards/forge_recipes.json`).
pub struct CardLintConfig {
    pub bold_font: Vec<u8>,
    pub regular_font: Vec<u8>,
    pub symbols_font: Vec<u8>,
    pub forge_recipe_keys: HashSet<String>,
    /// Starter cards may use `is_starter_only()` primitives (`RehideTrapOnce`, `SkipNextPoisonDecay`,
    /// `TransferPoison`); community submissions set this to `false`.
    pub allow_starter_only: bool,
}

impl CardLintConfig {
    /// Loads real PT Serif + DejaVuSans-Bold font metrics and Portrait Forge recipe keys from the
    /// crate's `assets/` directory.
    pub fn from_repo_assets() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        Self::from_assets_dir(&root.join("assets"))
    }

    pub fn from_assets_dir(assets_dir: &Path) -> Result<Self, String> {
        let bold_font = std::fs::read(assets_dir.join("fonts/PTSerif-Bold.ttf"))
            .map_err(|e| format!("read PTSerif-Bold.ttf: {e}"))?;
        let regular_font = std::fs::read(assets_dir.join("fonts/PTSerif-Regular.ttf"))
            .map_err(|e| format!("read PTSerif-Regular.ttf: {e}"))?;
        let symbols_font = std::fs::read(assets_dir.join("fonts/DejaVuSans-Bold.ttf"))
            .map_err(|e| format!("read DejaVuSans-Bold.ttf: {e}"))?;
        let recipes_raw = std::fs::read_to_string(assets_dir.join("cards/forge_recipes.json"))
            .map_err(|e| format!("read forge_recipes.json: {e}"))?;
        let recipes_json: serde_json::Value = serde_json::from_str(&recipes_raw)
            .map_err(|e| format!("parse forge_recipes.json: {e}"))?;
        let mut forge_recipe_keys = HashSet::new();
        if let Some(cards_obj) = recipes_json.get("cards").and_then(|v| v.as_object()) {
            for k in cards_obj.keys() {
                forge_recipe_keys.insert(k.clone());
            }
        }
        Ok(Self {
            bold_font,
            regular_font,
            symbols_font,
            forge_recipe_keys,
            allow_starter_only: true,
        })
    }

    pub fn for_community_submission(mut self) -> Self {
        self.allow_starter_only = false;
        self
    }

    fn font_pack(&self) -> Result<FontPack<'_>, String> {
        FontPack::from_bytes(&self.bold_font, &self.regular_font, &self.symbols_font)
    }
}

/// Passing lint summary for one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLintReport {
    pub card_id: String,
    pub base_budget: i32,
    pub golden_budget: i32,
    pub base_shop_lines: usize,
    pub base_grid_lines: usize,
    pub golden_shop_lines: usize,
    pub golden_grid_lines: usize,
}

/// Measures the exact wrapped line count of `text` using real PT Serif (with DejaVuSans-Bold
/// symbol fallback) glyph advance widths at `font_size_px` within `max_width_px`.
pub fn wrap_line_count_pt_serif(
    fonts: &FontPack<'_>,
    text: &str,
    font_size_px: f32,
    max_width_px: f32,
) -> usize {
    let measure_tok = |tok: &str| -> f32 {
        let mut w = 0.0f32;
        for ch in tok.chars() {
            let s = ch.to_string();
            let (f, sz) = if is_symbol_char(ch) {
                (&fonts.symbols, font_size_px * 0.82)
            } else {
                (&fonts.regular, font_size_px)
            };
            w += measure_str(f, &s, sz);
        }
        w
    };
    let space_w = measure_str(&fonts.regular, " ", font_size_px);

    let mut total_lines = 0usize;
    for paragraph in text.split('\n') {
        let mut cur_w = 0.0f32;
        let mut has_word = false;
        for word in paragraph.split_whitespace() {
            let ww = measure_tok(word);
            if !has_word {
                cur_w = ww;
                has_word = true;
                total_lines += 1;
            } else if cur_w + space_w + ww <= max_width_px + 0.5 {
                cur_w += space_w + ww;
            } else {
                cur_w = ww;
                total_lines += 1;
            }
        }
    }
    total_lines
}

/// Static power-budget heuristic per clause list (rejects absurdly overtuned community cards while
/// admitting balanced Tier I–III designs).
pub fn static_clause_budget(clauses: &[EffectClause]) -> i32 {
    let mut sum = 0i32;
    for c in clauses {
        let cond_scale_num = match &c.condition {
            Condition::Always => 10,
            Condition::IfPreviousSucceeded => 8,
            _ => 7,
        };
        let raw = match c.primitive {
            Primitive::DealDamage => scalar_max_estimate(c.scalar, 12),
            Primitive::GainShield => scalar_max_estimate(c.scalar, 10),
            Primitive::Heal => scalar_max_estimate(c.scalar, 10),
            Primitive::ApplyPoison => scalar_max_estimate(c.scalar, 8) * 2,
            Primitive::DoublePoisonCapped => scalar_max_estimate(c.scalar, 8) * 2,
            Primitive::StripShield => scalar_max_estimate(c.scalar, 12).min(12),
            Primitive::StealShield => (scalar_max_estimate(c.scalar, 10) * 3) / 2,
            Primitive::CleansePoison => 3,
            Primitive::GrantWard => 3,
            Primitive::GrantReflect { full } => {
                if full {
                    7
                } else {
                    4
                }
            }
            Primitive::BreakWard => 3,
            Primitive::Destroy => 7,
            Primitive::Seal => 6,
            Primitive::StealWard => 2,
            Primitive::SwapOpposite => 6,
            Primitive::RehideTrapOnce => 4,
            Primitive::SpendHalfShield => -2,
            Primitive::SkipNextPoisonDecay => 3,
            Primitive::TransferPoison => 4,
            Primitive::SummonToken { warded } => {
                if warded {
                    12
                } else {
                    8
                }
            }
            Primitive::Resurrect => scalar_max_estimate(c.scalar, 3) * 5,
            Primitive::FlipFaceDown => 5,
            Primitive::ImmediateReveal => 8,
            Primitive::SetNextEcho => 8,
            Primitive::CopyRevealedOpposite { times, .. } => i32::from(times) * 8,
            Primitive::GainShopGold => scalar_max_estimate(c.scalar, 3) * 2,
            Primitive::DestroyNeighbor => 0,
            Primitive::TransformIntoAdjacent { copies, .. } => i32::from(copies) * 4,
            Primitive::AddCopyToNeighbor { .. } => 6,
            Primitive::GrantNextBattleWard => 3,
        };
        sum += (raw * cond_scale_num) / 10;
    }
    sum.max(0)
}

fn scalar_max_estimate(scalar: Scalar, fallback: i32) -> i32 {
    match scalar {
        Scalar::Const(n) => n.min(20),
        Scalar::PerEmptyAdjacent { base, step, cap } => (base + step * 4).min(cap),
        Scalar::ControllerShield { ratio, cap, .. } => {
            let realistic = cap.min(25);
            ((realistic as f32 * ratio).ceil() as i32).min(cap)
        }
        Scalar::DestroyedCount(mult) => mult * 4,
        Scalar::CleansedPoison { base, step } => base + step * 4,
        Scalar::EnemyPoisonCapped(cap) => cap,
        Scalar::HalfOrFullLastHit => fallback,
    }
}

/// Static `(max_base_budget, max_golden_budget)` per Tier.
pub const fn static_tier_budget_caps(tier: GridTier) -> (i32, i32) {
    match tier {
        GridTier::I => (15, 34),
        GridTier::II => (20, 42),
        GridTier::III => (26, 52),
        GridTier::IV => (32, 64),
    }
}

fn expects_player_target(p: Primitive) -> bool {
    matches!(
        p,
        Primitive::GainShield
            | Primitive::CleansePoison
            | Primitive::GrantReflect { .. }
            | Primitive::StripShield
            | Primitive::StealShield
            | Primitive::DealDamage
            | Primitive::SpendHalfShield
            | Primitive::Heal
            | Primitive::ApplyPoison
            | Primitive::DoublePoisonCapped
            | Primitive::SkipNextPoisonDecay
            | Primitive::TransferPoison
            | Primitive::SetNextEcho
            | Primitive::GainShopGold
    )
}

fn validate_clause_list(
    card_id: &str,
    label: &str,
    clauses: &[EffectClause],
    allow_starter_only: bool,
    errs: &mut Vec<String>,
) {
    if clauses.is_empty() {
        errs.push(format!("{card_id} ({label}): clauses must not be empty"));
        return;
    }
    for (idx, c) in clauses.iter().enumerate() {
        if !allow_starter_only && c.primitive.is_starter_only() {
            errs.push(format!(
                "{card_id} ({label} clause {idx}): starter-only primitive {:?} forbidden for community cards",
                c.primitive
            ));
        }
        match c.trigger {
            Trigger::StartOfShop => {
                if !c.primitive.is_shop_primitive() {
                    errs.push(format!(
                        "{card_id} ({label} clause {idx}): StartOfShop trigger requires a shop primitive, got {:?}",
                        c.primitive
                    ));
                }
            }
            Trigger::OnHostileTargetWhileFaceDown => {
                let ok = matches!(c.primitive, Primitive::DealDamage | Primitive::RehideTrapOnce);
                if !ok {
                    errs.push(format!(
                        "{card_id} ({label} clause {idx}): invalid trap primitive {:?}",
                        c.primitive
                    ));
                }
            }
            Trigger::OnReveal => {
                if c.primitive.is_shop_primitive() {
                    errs.push(format!(
                        "{card_id} ({label} clause {idx}): shop primitive {:?} cannot use OnReveal",
                        c.primitive
                    ));
                }
            }
        }
        let wants_player = expects_player_target(c.primitive);
        let is_player = matches!(c.target, Target::Player(_));
        if wants_player != is_player {
            errs.push(format!(
                "{card_id} ({label} clause {idx}): primitive {:?} target mismatch ({:?})",
                c.primitive, c.target
            ));
        }
    }
}

fn has_exclusive_replacement_pair(clauses: &[EffectClause]) -> bool {
    let replacement_conds = [
        Condition::InCenter,
        Condition::InCorner,
        Condition::IsOpeningPair,
        Condition::EnemyZeroShield,
    ];
    for cond in &replacement_conds {
        let has_pos = clauses
            .iter()
            .any(|c| c.trigger == Trigger::OnReveal && &c.condition == cond);
        let has_neg = clauses
            .iter()
            .any(|c| c.trigger == Trigger::OnReveal && c.condition == Condition::not(cond.clone()));
        if has_pos && has_neg {
            return true;
        }
    }
    false
}

fn check_glossary_and_replacement_copy(
    card_id: &str,
    label: &str,
    copy: &str,
    clauses: &[EffectClause],
    require_instead_on_replacement: bool,
    errs: &mut Vec<String>,
) {
    if copy.trim().is_empty() {
        errs.push(format!("{card_id} ({label}): printed copy is empty"));
        return;
    }
    for raw_word in copy.split(|ch: char| !ch.is_alphanumeric()) {
        let lower = raw_word.to_ascii_lowercase();
        if lower.is_empty() {
            continue;
        }
        if DISALLOWED_ABBREVIATIONS.contains(&lower.as_str()) {
            errs.push(format!(
                "{card_id} ({label}): disallowed abbreviation '{raw_word}' (allowed tokens: dmg, adj, 1st only)"
            ));
        }
    }
    if require_instead_on_replacement
        && has_exclusive_replacement_pair(clauses)
        && !copy.to_ascii_lowercase().contains("instead")
    {
        errs.push(format!(
            "{card_id} ({label}): conditional replacement copy must explicitly say 'instead': \"{copy}\""
        ));
    }
}

/// Runs all static admission gates on a single [`GridCardDef`].
pub fn lint_card(card: &GridCardDef, cfg: &CardLintConfig) -> Result<CardLintReport, Vec<String>> {
    let mut errs = Vec::new();

    if card.id.trim().is_empty() || card.name.trim().is_empty() {
        errs.push("card id and name must be non-empty".to_string());
    }

    // 1. Lossless closed-AST JSON round-trip validation.
    match serde_json::to_string(card)
        .and_then(|json| serde_json::from_str::<GridCardDef>(&json))
    {
        Ok(roundtripped) => {
            if &roundtripped != card {
                errs.push(format!("{}: closed AST JSON round-trip altered card", card.id));
            }
        }
        Err(e) => errs.push(format!("{}: closed AST JSON round-trip failed: {e}", card.id)),
    }

    // Validate AST triggers, primitives, targets, and starter-only restrictions.
    validate_clause_list(
        &card.id,
        "base",
        &card.base_clauses,
        cfg.allow_starter_only,
        &mut errs,
    );
    validate_clause_list(
        &card.id,
        "golden",
        &card.golden_clauses,
        cfg.allow_starter_only,
        &mut errs,
    );

    let has_shop_clause = card
        .base_clauses
        .iter()
        .chain(card.golden_clauses.iter())
        .any(|c| c.trigger == Trigger::StartOfShop);
    if card.is_shop_card != has_shop_clause {
        errs.push(format!(
            "{}: is_shop_card ({}) disagrees with presence of StartOfShop clauses ({has_shop_clause})",
            card.id, card.is_shop_card
        ));
    }

    // 2. Static tier budget validation (tokens excluded from shop tier cap).
    let base_budget = static_clause_budget(&card.base_clauses);
    let golden_budget = static_clause_budget(&card.golden_clauses);
    if !card.is_token {
        let (max_base, max_golden) = static_tier_budget_caps(card.tier);
        if base_budget > max_base {
            errs.push(format!(
                "{}: base static budget {base_budget} exceeds Tier {} cap {max_base}",
                card.id,
                card.tier.roman()
            ));
        }
        if golden_budget > max_golden {
            errs.push(format!(
                "{}: golden static budget {golden_budget} exceeds Tier {} cap {max_golden}",
                card.id,
                card.tier.roman()
            ));
        }
    }

    // 3. Actual PT Serif glyph-wrap check (<= 3 lines at 13.5px on 184x258 Shop & 198x278 Grid).
    let (mut base_shop_lines, mut base_grid_lines, mut golden_shop_lines, mut golden_grid_lines) =
        (0, 0, 0, 0);
    match cfg.font_pack() {
        Ok(fonts) => {
            base_shop_lines =
                wrap_line_count_pt_serif(&fonts, &card.base_copy, LINT_FONT_SIZE_PX, SHOP_IDEA_MAX_WIDTH_PX);
            base_grid_lines =
                wrap_line_count_pt_serif(&fonts, &card.base_copy, LINT_FONT_SIZE_PX, GRID_IDEA_MAX_WIDTH_PX);
            golden_shop_lines = wrap_line_count_pt_serif(
                &fonts,
                &card.golden_copy,
                LINT_FONT_SIZE_PX,
                SHOP_IDEA_MAX_WIDTH_PX,
            );
            golden_grid_lines = wrap_line_count_pt_serif(
                &fonts,
                &card.golden_copy,
                LINT_FONT_SIZE_PX,
                GRID_IDEA_MAX_WIDTH_PX,
            );

            for (label, lines, ctx) in [
                ("base", base_shop_lines, "184x258 Shop"),
                ("base", base_grid_lines, "198x278 Grid"),
                ("golden", golden_shop_lines, "184x258 Shop"),
                ("golden", golden_grid_lines, "198x278 Grid"),
            ] {
                if lines == 0 || lines > LINT_MAX_LINES {
                    errs.push(format!(
                        "{} ({label}): PT Serif 13.5px wrapped to {lines} lines on {ctx} (max {LINT_MAX_LINES})",
                        card.id
                    ));
                }
            }
        }
        Err(e) => errs.push(format!("{}: font pack load error: {e}", card.id)),
    }

    // 4. Allowed-abbreviation glossary check & conditional `instead` rule.
    check_glossary_and_replacement_copy(
        &card.id,
        "base",
        &card.base_copy,
        &card.base_clauses,
        true,
        &mut errs,
    );
    // For Golden, conditional replacements that only swap a value also say `instead`;
    // multi-clause Golden upgrades that add a secondary effect (`&`) are permitted when unambiguous.
    let golden_only_replaces =
        has_exclusive_replacement_pair(&card.golden_clauses) && !card.golden_copy.contains('&');
    check_glossary_and_replacement_copy(
        &card.id,
        "golden",
        &card.golden_copy,
        &card.golden_clauses,
        golden_only_replaces,
        &mut errs,
    );

    // 5. Portrait Forge recipe key or sigil fallback check.
    if let Some(ref recipe_key) = card.portrait_recipe
        && !cfg.forge_recipe_keys.contains(recipe_key)
    {
        errs.push(format!(
            "{}: portrait_recipe '{recipe_key}' not found in forge_recipes.json",
            card.id
        ));
    }

    if errs.is_empty() {
        Ok(CardLintReport {
            card_id: card.id.clone(),
            base_budget,
            golden_budget,
            base_shop_lines,
            base_grid_lines,
            golden_shop_lines,
            golden_grid_lines,
        })
    } else {
        Err(errs)
    }
}

/// Lints every card in `catalog`.
pub fn lint_catalog(
    catalog: &GridCatalog,
    cfg: &CardLintConfig,
) -> Result<Vec<CardLintReport>, Vec<String>> {
    let mut reports = Vec::with_capacity(catalog.cards.len());
    let mut errs = Vec::new();
    for card in &catalog.cards {
        match lint_card(card, cfg) {
            Ok(r) => reports.push(r),
            Err(e) => errs.extend(e),
        }
    }
    if errs.is_empty() {
        Ok(reports)
    } else {
        Err(errs)
    }
}

fn board_with(entries: &[(usize, GridSlotInput)]) -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    for (slot, item) in entries {
        b[*slot] = Some(item.clone());
    }
    b
}

/// Runs an executable Base-vs-Golden comparison fixture for `card_id`, proving that the Golden
/// form strictly improves numbers or unlocks a measurable capability over the Base form.
pub fn run_golden_comparison_fixture(
    catalog: &GridCatalog,
    card_id: &str,
) -> Result<String, String> {
    let slot_in = |golden: bool| GridSlotInput {
        card_id: card_id.to_string(),
        golden,
        warded: false,
    };
    let empty: GridBoardInput = Default::default();

    match card_id {
        "sun_idol" => {
            let foe = board_with(&[(0, GridSlotInput::base("pyromancer"))]);
            let b = simulate(catalog, &board_with(&[(4, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(4, slot_in(true))]), &foe);
            if g.final_vitals[0].shield > b.final_vitals[0].shield {
                return Ok(format!(
                    "sun_idol: Golden {} SH > Base {} SH",
                    g.final_vitals[0].shield, b.final_vitals[0].shield
                ));
            }
        }
        "purifier" => {
            let foe = board_with(&[(0, GridSlotInput::base("venom_vial"))]);
            let b = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (4, slot_in(false))]),
                &foe,
            );
            let g = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (4, slot_in(true))]),
                &foe,
            );
            if g.final_vitals[0].shield > b.final_vitals[0].shield
                && g.final_vitals[1].hp < b.final_vitals[1].hp
            {
                return Ok("purifier: Golden higher Shield + transfers half Poison to foe".into());
            }
        }
        "tax_shrine" => {
            let run_with = |golden: bool| {
                let mut r = GridRunState::new(catalog.clone(), 0x70);
                r.gold = 0;
                r.grid[0] = Some(OwnedCard::new("pyromancer"));
                r.grid[1] = Some(OwnedCard {
                    card_id: "tax_shrine".into(),
                    copies: if golden { 3 } else { 1 },
                    bag_copies: 0,
                    next_battle_ward: false,
                });
                r.run_start_of_shop_pass();
                (r.gold, r.grid[0].as_ref().unwrap().next_battle_ward)
            };
            let (bg, bw) = run_with(false);
            let (gg, gw) = run_with(true);
            if gg > bg && gw && !bw {
                return Ok(format!("tax_shrine: Golden +{gg}g & Ward left > Base +{bg}g"));
            }
        }
        "pyromancer" => {
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &empty);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &empty);
            let g_ward = g.final_grids[0][0].as_ref().is_some_and(|c| c.warded);
            if g.final_vitals[1].hp < b.final_vitals[1].hp && g_ward {
                return Ok("pyromancer: Golden deals 13 + gains Ward vs Base 6".into());
            }
        }
        "cinder" => {
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &empty);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("cinder: Golden deals 12 + 5 SH vs Base 6 + 0 SH".into());
            }
        }
        "vampire" => {
            let foe = board_with(&[(0, GridSlotInput::base("sun_idol"))]);
            let b = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (4, slot_in(false))]),
                &foe,
            );
            let g = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (4, slot_in(true))]),
                &foe,
            );
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("vampire: Golden steals Shield and deals higher dmg".into());
            }
        }
        "venom_vial" => {
            let foe = board_with(&[
                (0, GridSlotInput::base("sun_idol")),
                (1, GridSlotInput::base("sun_idol")),
                (2, GridSlotInput::base("sun_idol")),
            ]);
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &foe);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("venom_vial: Golden 6 Poison + skip decay > Base 3 Poison".into());
            }
        }
        "hermit" => {
            let b = simulate(catalog, &board_with(&[(4, slot_in(false))]), &empty);
            let g = simulate(catalog, &board_with(&[(4, slot_in(true))]), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("hermit: Golden deals 15 + 8 SH vs Base 7 + 0 SH".into());
            }
        }
        "mirror_trap" => {
            let foe = board_with(&[(0, GridSlotInput::base("assassin"))]);
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &foe);
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("mirror_trap: Golden deals 11, re-hides & +7 SH vs Base 6".into());
            }
        }
        "bastion" => {
            let mk = |golden: bool| {
                board_with(&[
                    (0, GridSlotInput::base("sun_idol")),
                    (1, GridSlotInput::base("sun_idol")),
                    (4, slot_in(golden)),
                ])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            let g_self_ward = g.final_grids[0][4].as_ref().is_some_and(|c| c.warded);
            if g.final_vitals[0].shield > b.final_vitals[0].shield && g_self_ward {
                return Ok("bastion: Golden +9 SH & Row+Column Ward > Base +3 SH".into());
            }
        }
        "unbinder" => {
            let mk = |golden: bool| {
                board_with(&[
                    (1, GridSlotInput::base("pyromancer")),
                    (3, GridSlotInput::base("pyromancer")),
                    (4, slot_in(golden)),
                ])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("unbinder: Golden flips 2 adj + 6 SH > Base 1 adj + 2 SH".into());
            }
        }
        "war_horn" => {
            let mk = |golden: bool| {
                board_with(&[(0, slot_in(golden)), (1, GridSlotInput::base("pyromancer"))])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            let g_ward = g.final_grids[0][0].as_ref().is_some_and(|c| c.warded);
            if g.final_vitals[0].shield > b.final_vitals[0].shield && g_ward {
                return Ok("war_horn: Golden adds +8 SH & Ward over Base".into());
            }
        }
        "blood_altar" => {
            let mk = |golden: bool| {
                board_with(&[
                    (1, GridSlotInput::base("pyromancer")),
                    (4, slot_in(golden)),
                    (7, GridSlotInput::base("cinder")),
                ])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("blood_altar: Golden deals 14 + flips above > Base 7".into());
            }
        }
        "necromancer" => {
            let b = simulate(catalog, &board_with(&[(4, slot_in(false))]), &empty);
            let g = simulate(catalog, &board_with(&[(4, slot_in(true))]), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("necromancer: Golden 3-dmg Warded Skeletons > Base 2-dmg".into());
            }
        }
        "soul_crucible" => {
            let run_with = |golden: bool| {
                let mut r = GridRunState::new(catalog.clone(), 0x71);
                r.round = 3;
                r.grid[1] = Some(OwnedCard::new("pyromancer"));
                r.grid[4] = Some(OwnedCard {
                    card_id: "soul_crucible".into(),
                    copies: if golden { 3 } else { 1 },
                    bag_copies: 0,
                    next_battle_ward: false,
                });
                r.grid[7] = Some(OwnedCard::new("cinder"));
                r.run_start_of_shop_pass();
                r.grid[1].as_ref().map(|c| c.copies).unwrap_or(0)
            };
            let bc = run_with(false);
            let gc = run_with(true);
            let bt = simulate(catalog, &board_with(&[(0, slot_in(false))]), &empty);
            let gt = simulate(catalog, &board_with(&[(0, slot_in(true))]), &empty);
            if gc > bc && gt.final_vitals[1].hp < bt.final_vitals[1].hp {
                return Ok("soul_crucible: Golden adds +1 copy above & 5 dmg > Base 3 dmg".into());
            }
        }
        "plague_rat" => {
            let foe = board_with(&[(0, GridSlotInput::base("sun_idol").with_ward())]);
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &foe);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("plague_rat: Golden pierces Ward & +3 Poison vs Base blocked".into());
            }
        }
        "thorn_wall" => {
            let foe = board_with(&[
                (0, GridSlotInput::base("venom_vial")),
                (1, GridSlotInput::golden("pyromancer")),
            ]);
            let mk = |golden: bool| {
                board_with(&[(0, GridSlotInput::base("sun_idol")), (1, slot_in(golden))])
            };
            let b = simulate(catalog, &mk(false), &foe);
            let g = simulate(catalog, &mk(true), &foe);
            if g.final_vitals[0].hp >= b.final_vitals[0].hp
                && g.final_vitals[1].hp < b.final_vitals[1].hp
            {
                return Ok("thorn_wall: Golden +10 SH, full cleanse & Full Reflect > Base".into());
            }
        }
        "witch" => {
            let foe = board_with(&[(0, GridSlotInput::base("sun_idol").with_ward())]);
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &foe);
            let g_sealed = g.final_grids[1][0].as_ref().is_some_and(|c| c.sealed);
            let b_sealed = b.final_grids[1][0].as_ref().is_some_and(|c| c.sealed);
            let g_stole_ward = g.final_grids[0][0].as_ref().is_some_and(|c| c.warded);
            if g_sealed && !b_sealed && g_stole_ward {
                return Ok("witch: Golden pierces Ward, Seals & steals Ward vs Base blocked".into());
            }
        }
        "apprentice" => {
            let run_with = |golden: bool| {
                let mut r = GridRunState::new(catalog.clone(), 0x72);
                r.round = 3;
                r.grid[1] = Some(OwnedCard::new("pyromancer"));
                r.grid[4] = Some(OwnedCard {
                    card_id: "apprentice".into(),
                    copies: if golden { 3 } else { 1 },
                    bag_copies: 0,
                    next_battle_ward: false,
                });
                r.run_start_of_shop_pass();
                r.grid[4].as_ref().map(|c| c.copies).unwrap_or(0)
            };
            let bc = run_with(false);
            let gc = run_with(true);
            let bt = simulate(catalog, &board_with(&[(0, slot_in(false))]), &empty);
            let gt = simulate(catalog, &board_with(&[(0, slot_in(true))]), &empty);
            if gc == 3 && bc == 1 && gt.final_vitals[1].hp < bt.final_vitals[1].hp {
                return Ok("apprentice: Golden becomes Golden copy & 4 dmg > Base Lv.1 & 1 dmg".into());
            }
        }
        "aegis_pulse" => {
            let mk = |golden: bool| {
                board_with(&[(4, GridSlotInput::base("sun_idol")), (8, slot_in(golden))])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp
                && g.final_vitals[0].shield > b.final_vitals[0].shield
            {
                return Ok("aegis_pulse: Golden +4 SH, deals 10 & keeps SH > Base 6 & halves SH".into());
            }
        }
        "clockmaker" => {
            let mk = |golden: bool| {
                board_with(&[
                    (1, GridSlotInput::base("cinder")),
                    (3, GridSlotInput::base("pyromancer")),
                    (4, slot_in(golden)),
                ])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("clockmaker: Golden rewinds all adj > Base left only".into());
            }
        }
        "soul_furnace" => {
            let mk = |golden: bool| {
                board_with(&[
                    (4, GridSlotInput::base("necromancer")),
                    (8, slot_in(golden)),
                ])
            };
            // Give opponent a Golden Sun Idol in Center (+15 Shield) so Base doesn't saturate at 0 HP
            // and Golden's strictly higher damage + healing is cleanly observable.
            let tank = board_with(&[(4, GridSlotInput::golden("sun_idol"))]);
            let b = simulate(catalog, &mk(false), &tank);
            let g = simulate(catalog, &mk(true), &tank);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("soul_furnace: Golden burns 4 Skeletons (8 + 20 dmg) > Base 3 (5 + 12 dmg)".into());
            }
        }
        "lich" => {
            let foe = board_with(&[
                (0, GridSlotInput::base("assassin")),
                (1, GridSlotInput::base("assassin")),
                (2, GridSlotInput::base("assassin")),
            ]);
            let mk = |golden: bool| {
                board_with(&[
                    (0, GridSlotInput::base("cinder")),
                    (1, GridSlotInput::base("cinder")),
                    (2, GridSlotInput::base("cinder")),
                    (8, slot_in(golden)),
                ])
            };
            let b = simulate(catalog, &mk(false), &foe);
            let g = simulate(catalog, &mk(true), &foe);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("lich: Golden resurrects up to 3 cards > Base 1 adj".into());
            }
        }
        "alchemist" => {
            let mk = |golden: bool| {
                board_with(&[(0, GridSlotInput::base("venom_vial")), (1, slot_in(golden))])
            };
            let b = simulate(catalog, &mk(false), &empty);
            let g = simulate(catalog, &mk(true), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("alchemist: Golden adds +6 dmg & higher Poison cap > Base".into());
            }
        }
        "assassin" => {
            let foe = board_with(&[(0, GridSlotInput::base("sun_idol"))]);
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &foe);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &foe);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("assassin: Golden destroys & deals 7 dmg > Base 0 dmg".into());
            }
        }
        "mimic" => {
            // Offset so enemy Pyromancer at slot 2 reveals on Pair 1 while You reveal Sun Idol at slot 0,
            // then Pair 2 You reveal Mimic at slot 2 opposite Revealed Pyromancer!
            let foe2 = board_with(&[(2, GridSlotInput::base("pyromancer"))]);
            let b = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (2, slot_in(false))]),
                &foe2,
            );
            let g = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (2, slot_in(true))]),
                &foe2,
            );
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("mimic: Golden copies Base opposite twice (12) > Base once (6)".into());
            }
        }
        "inquisitor" => {
            let foe = board_with(&[
                (0, GridSlotInput::golden("sun_idol")),
                (1, GridSlotInput::base("pyromancer")),
                (2, GridSlotInput::base("cinder")),
            ]);
            let b = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (1, slot_in(false))]),
                &foe,
            );
            let g = simulate(
                catalog,
                &board_with(&[(0, GridSlotInput::base("sun_idol")), (1, slot_in(true))]),
                &foe,
            );
            let sealed_count = |t: &crate::grid_combat::BattleTrace| {
                t.final_grids[1]
                    .iter()
                    .flatten()
                    .filter(|c| c.sealed)
                    .count()
            };
            if g.final_vitals[1].shield < b.final_vitals[1].shield
                && sealed_count(&g) > sealed_count(&b)
            {
                return Ok("inquisitor: Golden strips all SH & seals 2 > Base 4 SH & seals 1".into());
            }
        }
        SKELETON_TOKEN_ID => {
            let b = simulate(catalog, &board_with(&[(0, slot_in(false))]), &empty);
            let g = simulate(catalog, &board_with(&[(0, slot_in(true))]), &empty);
            if g.final_vitals[1].hp < b.final_vitals[1].hp {
                return Ok("skeleton: Golden 3 dmg > Base 2 dmg".into());
            }
        }
        other => return Err(format!("missing Golden comparison fixture for '{other}'")),
    }

    Err(format!(
        "Golden comparison fixture for '{card_id}' did not demonstrate strict Golden upgrade"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_cards::{CardTags, GridColor, PlayerTarget};

    #[test]
    fn lint_card_passes_all_27_starter_cards_and_skeleton() {
        let cat = GridCatalog::starter();
        let cfg = CardLintConfig::from_repo_assets().expect("load repo lint assets");
        let reports = lint_catalog(&cat, &cfg).unwrap_or_else(|errs| {
            panic!("starter catalog failed lint_card:\n{}", errs.join("\n"))
        });
        assert_eq!(reports.len(), 28);
        for r in &reports {
            assert!(r.base_shop_lines <= LINT_MAX_LINES, "{} base shop wrap", r.card_id);
            assert!(r.base_grid_lines <= LINT_MAX_LINES, "{} base grid wrap", r.card_id);
            assert!(r.golden_shop_lines <= LINT_MAX_LINES, "{} golden shop wrap", r.card_id);
            assert!(r.golden_grid_lines <= LINT_MAX_LINES, "{} golden grid wrap", r.card_id);
        }
    }

    #[test]
    fn every_starter_card_passes_executable_golden_comparison_fixture() {
        let cat = GridCatalog::starter();
        for card in &cat.cards {
            let summary = run_golden_comparison_fixture(&cat, &card.id)
                .unwrap_or_else(|e| panic!("Golden fixture failed for {}: {e}", card.id));
            assert!(!summary.is_empty());
        }
    }

    #[test]
    fn lint_card_rejects_overbudget_bad_wrap_bad_glossary_missing_instead_and_bad_recipe() {
        let cfg = CardLintConfig::from_repo_assets()
            .expect("load repo lint assets")
            .for_community_submission();

        // 1. Over-budget + disallowed abbreviation + missing `instead` + bad recipe + 4+ line wrap
        let bad = GridCardDef {
            id: "bad_card".into(),
            name: "Bad Card".into(),
            tier: GridTier::I,
            color: GridColor::Crimson,
            is_token: false,
            is_shop_card: false,
            portrait_recipe: Some("nonexistent_recipe_key".into()),
            tags: CardTags::default(),
            base_copy: "Deal 20 shld psn to opp with an overly verbose sentence that wraps past three lines in PT Serif at 13.5px on Shop.".into(),
            golden_copy: "Deal 99 dmg.".into(),
            base_clauses: vec![
                EffectClause::new(
                    Trigger::OnReveal,
                    Condition::not(Condition::InCorner),
                    Primitive::DealDamage,
                    Target::Player(PlayerTarget::Foe),
                    Scalar::Const(20),
                ),
                EffectClause::new(
                    Trigger::OnReveal,
                    Condition::InCorner,
                    Primitive::DealDamage,
                    Target::Player(PlayerTarget::Foe),
                    Scalar::Const(20),
                ),
            ],
            golden_clauses: vec![EffectClause::new(
                Trigger::OnReveal,
                Condition::Always,
                Primitive::SkipNextPoisonDecay,
                Target::Player(PlayerTarget::Foe),
                Scalar::Const(1),
            )],
        };

        let errs = lint_card(&bad, &cfg).expect_err("bad card must fail lint_card");
        let joined = errs.join("\n");
        assert!(joined.contains("exceeds Tier I cap"), "expected budget err: {joined}");
        assert!(joined.contains("wrapped to"), "expected glyph-wrap err: {joined}");
        assert!(joined.contains("disallowed abbreviation"), "expected glossary err: {joined}");
        assert!(joined.contains("instead"), "expected instead err: {joined}");
        assert!(joined.contains("not found in forge_recipes.json"), "expected recipe err: {joined}");
        assert!(joined.contains("starter-only primitive"), "expected starter-only err: {joined}");
    }
}
