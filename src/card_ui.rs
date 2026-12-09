use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use arena_card_render::aura::{
    CachedAuraChrome, bake_aura_chrome_cached, composite_aura_forge_into, composite_aura_recipe,
};
use arena_card_render::badges::{
    H, W, apply_structural_clip, mix3, sd_box, sd_chamfer_box, sd_octagon,
};
use arena_card_render::portrait::bayer;
use arena_card_render::forge::{
    ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession, apply_rarity_to_forge_chain,
};
use arena_card_render::frame::{
    CachedUnitChrome, bake_unit_chrome_cached, composite_unit_forge_into,
    composite_unit_recipe_into,
};
use arena_card_render::recipe::{PortraitRecipe, lint_recipe};
use arena_card_render::schema::{
    AuraCardSpec, CardRarity, PaletteFile, PortraitScene, RichRun, UnitCardSpec,
};
use arena_card_render::text::{FontPack, draw_outlined_centered};
use arena_card_render::theme::UiTokens;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

use crate::{
    cards::{AuraDef, AuraKind, CardColor, CardDef},
    core_cards::CoreCardDef,
    outworld::{CardInstance, CardMark, Rarity, legendary_idea_note},
    rich_text::{self, Style},
};

/// Visual print metadata passed from `CardInstance` into `CardArtEngine` / `UnitCardSpec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CardPrintStyle {
    pub rarity: Rarity,
    pub is_true: bool,
    pub mark: Option<CardMark>,
    pub print_seed: u64,
}

impl Default for CardPrintStyle {
    fn default() -> Self {
        Self {
            rarity: Rarity::Common,
            is_true: false,
            mark: None,
            print_seed: 0,
        }
    }
}

impl CardPrintStyle {
    pub fn from_instance(card: &CardInstance) -> Self {
        Self {
            rarity: card.rarity,
            is_true: card.is_true,
            mark: card.mark,
            print_seed: card.print_seed,
        }
    }
}

pub fn to_render_rarity(rarity: Rarity) -> CardRarity {
    match rarity {
        Rarity::Common => CardRarity::Common,
        Rarity::Rare => CardRarity::Rare,
        Rarity::Epic => CardRarity::Epic,
        Rarity::Legendary => CardRarity::Legendary,
    }
}

pub const CARD_TEX_W: u32 = W as u32;
pub const CARD_TEX_H: u32 = H as u32;

#[derive(Resource, Clone)]
pub struct CardFonts {
    pub serif_regular: Handle<Font>,
    pub serif_bold: Handle<Font>,
    /// DejaVu Sans Bold: the `◈ ✦ ◆ ◇ ▲ ↺` glyphs PT Serif lacks.
    pub symbols: Handle<Font>,
}

impl CardFonts {
    /// Bevy 0.18 resolves a face by family + weight, so bold faces must ask for bold.
    pub fn font(&self, face: &Handle<Font>, size: f32) -> TextFont {
        let weight = if *face == self.serif_regular {
            FontWeight::NORMAL
        } else {
            FontWeight::BOLD
        };
        TextFont {
            font: face.clone(),
            font_size: size,
            weight,
            ..default()
        }
    }
}

/// An idea a card took from another: shown in cobalt-indigo with where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedIdea {
    /// The source card's copy (rich-text markup).
    pub text: String,
    pub from: String,
    /// Inherited by a summon (`Inherited from …`) rather than copied (`Copied from …`).
    pub inherited: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecipeCatalog {
    pub cards: HashMap<String, PortraitRecipe>,
    #[serde(default)]
    #[allow(dead_code)] // validated by portraits::tests and ready for full-card aura rendering
    pub auras: HashMap<String, PortraitRecipe>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForgeCatalog {
    #[serde(default)]
    pub cards: HashMap<String, ForgeChain>,
    #[serde(default)]
    pub auras: HashMap<String, ForgeChain>,
}

/// Cached CPU card face backed by `arena_card_render` — bakes chrome once and composites
/// only the 516×332 portrait window directly into the Bevy `Image` buffer on animation/tilt.
pub struct RenderedCardFace {
    pub image: Handle<Image>,
    pub chrome: CachedUnitChrome,
    pub spec: UnitCardSpec,
    pub recipe: PortraitRecipe,
    pub forge_chain: Option<ForgeChain>,
    pub forge_session: Option<ForgeSession>,
    pub last_render_t: f32,
}

/// Shared fonts, palettes, and portrait recipes for rendering every Unit, Fusion, and Aura card
/// identically across Native Bevy and Browser WASM, with live JSON hot-reload.
#[derive(Resource)]
pub struct CardArtEngine {
    pub palettes: PaletteFile,
    pub catalog: RecipeCatalog,
    pub forge_catalog: ForgeCatalog,
    pub ui_tokens: UiTokens,
    bold_bytes: Vec<u8>,
    reg_bytes: Vec<u8>,
    sym_bytes: Vec<u8>,
    assets_root: PathBuf,
    recipes_mtime: Option<SystemTime>,
    palettes_mtime: Option<SystemTime>,
    forge_mtime: Option<SystemTime>,
    reload_timer: f32,
    pub reload_generation: u64,
}

fn find_assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/recipes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

fn dummy_scene(recipe: &PortraitRecipe) -> PortraitScene {
    PortraitScene {
        camera: recipe.form.camera,
        composition: Default::default(),
        fill: 0.70,
        wire_primary: false,
        parts: Vec::new(),
        effects: Vec::new(),
    }
}

/// Increments the first ASCII decimal integer inside `s` by `1`, returning `(prefix, bumped, suffix)`.
fn bump_first_int(s: &str) -> Option<(String, String, String)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let val: u32 = s[start..i].parse().ok()?;
            return Some((
                s[..start].to_string(),
                (val + 1).to_string(),
                s[i..].to_string(),
            ));
        }
        i += 1;
    }
    None
}

/// Increments a summon stat pair `A/B` -> `(A+1)/(B+1)` (e.g. `1/1` -> `2/2`, `3/2` -> `4/3`).
fn bump_stat_pair(s: &str) -> Option<(String, String, String)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let a_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let a_end = i;
            if i < bytes.len() && bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                let b_start = i + 1;
                i = b_start;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let a: u32 = s[a_start..a_end].parse().ok()?;
                let b: u32 = s[b_start..i].parse().ok()?;
                return Some((
                    s[..a_start].to_string(),
                    format!("{}/{}", a + 1, b + 1),
                    s[i..].to_string(),
                ));
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Increments a signed buff pair `+A/+B` (highest stat +1, ties -> PWR) matching `apply_legendary_idea_bump`.
fn bump_buff_pair(s: &str) -> Option<(String, String, String)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 4 < bytes.len() {
        if bytes[i] == b'+' && bytes[i + 1].is_ascii_digit() {
            let start = i;
            i += 1;
            let a_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let a_end = i;
            if i + 2 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'+' && bytes[i + 2].is_ascii_digit() {
                let b_start = i + 2;
                i = b_start;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let a: u32 = s[a_start..a_end].parse().ok()?;
                let b: u32 = s[b_start..i].parse().ok()?;
                let (na, nb) = if a >= b { (a + 1, b) } else { (a, b + 1) };
                return Some((
                    s[..start].to_string(),
                    format!("+{na}/+{nb}"),
                    s[i..].to_string(),
                ));
            }
        } else {
            i += 1;
        }
    }
    None
}

fn split_with_legendary_highlight(
    base: &RichRun,
    prefix: String,
    bumped: String,
    suffix: String,
    out: &mut Vec<RichRun>,
) {
    if !prefix.is_empty() {
        out.push(RichRun {
            t: prefix,
            style: base.style.clone(),
            color: base.color.clone(),
        });
    }
    out.push(RichRun {
        t: bumped,
        style: "legendary".to_string(),
        color: base.color.clone(),
    });
    if !suffix.is_empty() {
        out.push(RichRun {
            t: suffix,
            style: base.style.clone(),
            color: base.color.clone(),
        });
    }
}

/// Applies the visual Legendary `+1` primary idea number override/patch directly onto the
/// card's rendered `RichRun` list, highlighting the bumped number in burnished gold on parchment
/// (or appending a compact `✦ <note>` patch line for non-numeric cards like Captain/Mimic/Reaper).
fn apply_legendary_runs(def: &CardDef, runs: Vec<RichRun>) -> Vec<RichRun> {
    let mut patched = false;
    let mut out = Vec::with_capacity(runs.len() + 3);

    for run in runs {
        if patched {
            out.push(run);
            continue;
        }
        // 1. Dual Wielder: "Strikes twice." -> "Strikes 3 times." (True: "3" -> "4")
        if def.name == "Dual Wielder" {
            if let Some(pos) = run.t.find("twice") {
                let prefix = run.t[..pos].to_string();
                let suffix = run.t[pos + "twice".len()..].to_string();
                split_with_legendary_highlight(&run, prefix, "3 times".to_string(), suffix, &mut out);
                patched = true;
                continue;
            }
            if let Some((p, b, s)) = bump_first_int(&run.t) {
                split_with_legendary_highlight(&run, p, b, s, &mut out);
                patched = true;
                continue;
            }
        }
        // 2. Lane aura charge bump (`◈ SHIELD ×2` -> `×3`, `◈ THORNS ×2` -> `×3`, `◈ HEX ×1` -> `×2`)
        // Keep `×N` together as one atomic highlighted token so `×` and `N` never wrap across lines!
        if run.style == "aura"
            && let Some(mul_pos) = run.t.find('×')
        {
            let after = &run.t[mul_pos + '×'.len_utf8()..];
            if let Some((p, b, s)) = bump_first_int(after) {
                let prefix = run.t[..mul_pos].to_string();
                let bumped = format!("×{p}{b}");
                split_with_legendary_highlight(&run, prefix, bumped, s, &mut out);
                patched = true;
                continue;
            }
        }
        // 3. Damage / Steal / Face-reduction numeric bump
        if run.style == "damage"
            && matches!(
                def.name,
                "Archer" | "Battle Mage" | "Berserker" | "Vampire" | "Runeguard" | "Doombringer"
            )
            && let Some((p, b, s)) = bump_first_int(&run.t)
        {
            split_with_legendary_highlight(&run, p, b, s, &mut out);
            patched = true;
            continue;
        }
        // 4. Buff numeric bump (`+1/+2` -> `+1/+3`, `+1 PWR` -> `+2 PWR`)
        if run.style == "power"
            && matches!(def.name, "Squire" | "Bannerman" | "Treant" | "Cultist")
        {
            if let Some((p, b, s)) = bump_buff_pair(&run.t) {
                split_with_legendary_highlight(&run, p, b, s, &mut out);
                patched = true;
                continue;
            }
            if let Some((p, b, s)) = bump_first_int(&run.t) {
                split_with_legendary_highlight(&run, p, b, s, &mut out);
                patched = true;
                continue;
            }
        }
        // 5. Summon token stats (`1/1 Wolf` -> `2/2`, `3/2 Dragon` -> `4/3`, `2/2 Skeleton` -> `3/3`)
        if matches!(
            def.name,
            "Lich" | "Necromancer" | "Beastmaster" | "Pack Leader" | "Dragon Egg" | "Plague Drake"
        ) && let Some((p, b, s)) = bump_stat_pair(&run.t)
        {
            split_with_legendary_highlight(&run, p, b, s, &mut out);
            patched = true;
            continue;
        }
        // 6. Apprentice True (`up to 2 gained` -> `up to 3 gained`) / Doombringer (`max N`)
        if matches!(def.name, "Apprentice" | "Doombringer")
            && (run.t.contains("up to ") || run.t.contains("max "))
            && let Some((p, b, s)) = bump_first_int(&run.t)
        {
            split_with_legendary_highlight(&run, p, b, s, &mut out);
            patched = true;
            continue;
        }
        out.push(run);
    }

    // Non-numeric cards (Captain, Mimic, Reaper, base Apprentice): clean compact gold patch line
    if !patched {
        let note = legendary_idea_note(def.name);
        out.push(RichRun {
            t: format!("\n✦ {note}"),
            style: "legendary".to_string(),
            color: Some("solar".to_string()),
        });
    }
    out
}

/// Returns the plain-text rule line for a card accounting for `is_true` (`AwokenSpec`) and
/// `Rarity::Legendary` primary idea bumps, matching the rendered card face verbatim.
pub fn plain_card_rule_for(def: &CardDef, is_true: bool, rarity: Rarity) -> String {
    to_rich_runs(def, is_true, rarity, None)
        .into_iter()
        .map(|r| r.t.replace('\u{00A0}', " "))
        .collect::<Vec<_>>()
        .join("")
}

fn to_rich_runs(
    def: &CardDef,
    is_true: bool,
    rarity: Rarity,
    copied: Option<&CopiedIdea>,
) -> Vec<RichRun> {
    let source = copied.map_or_else(|| def.idea_text_for(is_true), |c| c.text.as_str());
    let parsed = rich_text::parse(source);
    let mut out = Vec::with_capacity(parsed.len() + 2);
    for r in parsed {
        let style = if copied.is_some() {
            "copied"
        } else {
            match r.style {
                Style::Plain => "plain",
                Style::Trigger => "bold",
                Style::Damage => "damage",
                Style::Power => "power",
                Style::LaneAura | Style::TeamAura => "aura",
                Style::Copied => "copied",
            }
        };
        let t = match r.style.glyph() {
            Some(g) => format!("{g}\u{00A0}{}", r.text),
            None => r.text,
        };
        out.push(RichRun {
            t,
            style: style.to_string(),
            color: Some(def.primary.id().to_string()),
        });
    }
    if copied.is_none() && rarity == Rarity::Legendary {
        out = apply_legendary_runs(def, out);
    }
    if let Some(c) = copied {
        let how = if c.inherited {
            "Inherited from"
        } else {
            "Copied from"
        };
        out.push(RichRun {
            t: format!("\n↳\u{00A0}{how} {}", c.from),
            style: "copied".to_string(),
            color: None,
        });
    }
    out
}

fn build_unit_spec(
    def: &CardDef,
    pwr: i32,
    hp: i32,
    pwr_buffed: bool,
    style: CardPrintStyle,
    copied: Option<&CopiedIdea>,
) -> UnitCardSpec {
    let lineage = def.lineage.and_then(|l| {
        let (a, b) = l.split_once(" × ")?;
        Some([a.to_string(), b.to_string()])
    });
    let seam_angle_deg = if def.is_combined() {
        Some(def.seam_angle_deg.unwrap_or(0.0))
    } else {
        None
    };
    let name = if style.is_true {
        format!("★ {}", def.name)
    } else {
        def.name.to_string()
    };
    let idea = to_rich_runs(def, style.is_true, style.rarity, copied);
    let legendary_note = (style.rarity == Rarity::Legendary)
        .then(|| legendary_idea_note(def.name).to_string());
    UnitCardSpec {
        id: def.recipe_id.to_string(),
        name,
        color: def.primary.id().to_string(),
        secondary: def.secondary.map(|c| c.id().to_string()),
        lineage,
        tier: def.tier.roman().to_string(),
        pwr: pwr.clamp(0, 99) as u8,
        hp: hp.clamp(0, 99) as u8,
        pwr_buffed,
        author: Some(def.author.to_string()),
        portrait: def.recipe_id.to_string(),
        seed_offset: def.paper_seed,
        default_seam: 0,
        seam_angle_deg,
        rarity: to_render_rarity(style.rarity),
        is_true: style.is_true && copied.is_none(),
        is_golden: false,
        fusion_crest_ready: None,
        fusion_target: None,
        footer_label: None,
        mark: style.mark.map(|m| m.label().to_string()),
        print_seed: style.print_seed,
        legendary_note,
        idea,
    }
}

impl CardArtEngine {
    pub fn load_default() -> Self {
        let root = find_assets_root();
        let pal_path = root.join("cards/palettes.json");
        let rec_path = root.join("cards/recipes.json");
        let forge_path = root.join("cards/forge_recipes.json");
        let tokens_path = root.join("ui_tokens.json");
        let palettes: PaletteFile = serde_json::from_str(
            &std::fs::read_to_string(&pal_path).expect("read assets/cards/palettes.json"),
        )
        .expect("parse assets/cards/palettes.json");
        let catalog: RecipeCatalog = serde_json::from_str(
            &std::fs::read_to_string(&rec_path).expect("read assets/cards/recipes.json"),
        )
        .expect("parse assets/cards/recipes.json");
        let forge_catalog: ForgeCatalog = std::fs::read_to_string(&forge_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let ui_tokens: UiTokens = std::fs::read_to_string(&tokens_path)
            .ok()
            .and_then(|s| UiTokens::from_json(&s).ok())
            .unwrap_or_else(UiTokens::load_default);
        let bold_bytes =
            std::fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("read PTSerif-Bold.ttf");
        let reg_bytes = std::fs::read(root.join("fonts/PTSerif-Regular.ttf"))
            .expect("read PTSerif-Regular.ttf");
        let sym_bytes = std::fs::read(root.join("fonts/DejaVuSans-Bold.ttf"))
            .expect("read DejaVuSans-Bold.ttf");
        // Validate fonts once up front.
        FontPack::from_bytes(&bold_bytes, &reg_bytes, &sym_bytes).expect("valid font pack");

        Self {
            palettes,
            catalog,
            forge_catalog,
            ui_tokens,
            bold_bytes,
            reg_bytes,
            sym_bytes,
            recipes_mtime: mtime(&rec_path),
            palettes_mtime: mtime(&pal_path),
            forge_mtime: mtime(&forge_path),
            assets_root: root,
            reload_timer: 0.0,
            reload_generation: 0,
        }
    }

    pub fn make_forge_session(&self, chain: &ForgeChain) -> ForgeSession {
        let mut session = ForgeSession::new(self.ui_tokens.clone());
        if let Some(rel) = chain.subject.mesh_path.as_deref() {
            let p = self.assets_root.join(rel);
            if let Ok(bytes) = std::fs::read(&p)
                && let Ok(mesh) = ForgeMesh::from_glb_bytes(&bytes)
            {
                session.set_custom_mesh(mesh);
                return session;
            }
        }
        if let Some(rel) = chain.subject.plate_path.as_deref() {
            let p = self.assets_root.join(rel);
            if let Ok(bytes) = std::fs::read(&p)
                && let Ok(plate) = ForgeReliefPlate::from_png_bytes(&bytes)
            {
                session.set_relief_plate(plate);
            }
        }
        session
    }

    /// Probes `assets/models/<id>.glb` then `assets/plates/<id>.png` for an existing subject asset.
    pub fn discover_subject_paths(&self, recipe_id: &str) -> (Option<String>, Option<String>) {
        let glb_rel = format!("models/{recipe_id}.glb");
        if self.assets_root.join(&glb_rel).is_file() {
            return (Some(glb_rel), None);
        }
        let plate_rel = format!("plates/{recipe_id}.png");
        if self.assets_root.join(&plate_rel).is_file() {
            return (None, Some(plate_rel));
        }
        (None, None)
    }

    pub fn forge_saved_count(&self) -> usize {
        self.forge_catalog.cards.len() + self.forge_catalog.auras.len()
    }

    pub fn forge_chain_for(&self, recipe_id: &str) -> Option<ForgeChain> {
        self.forge_catalog.cards.get(recipe_id).cloned()
    }

    pub fn forge_aura_chain_for(&self, aura_id: &str) -> Option<ForgeChain> {
        self.forge_catalog.auras.get(aura_id).cloned()
    }

    /// Updates a card's Forge chain in memory and triggers live board refresh.
    pub fn set_forge_chain_live(&mut self, recipe_id: &str, chain: ForgeChain) {
        self.forge_catalog.cards.insert(recipe_id.to_string(), chain);
        self.reload_generation += 1;
    }

    /// Updates an aura's Forge chain in memory and triggers live refresh.
    pub fn set_forge_aura_live(&mut self, aura_id: &str, chain: ForgeChain) {
        self.forge_catalog.auras.insert(aura_id.to_string(), chain);
        self.reload_generation += 1;
    }

    /// Saves `assets/cards/forge_recipes.json` to disk and updates live cards on the board.
    pub fn save_forge_chain(&mut self, recipe_id: &str, chain: ForgeChain) -> Result<PathBuf, String> {
        self.forge_catalog.cards.insert(recipe_id.to_string(), chain);
        self.write_forge_catalog()
    }

    /// Saves an aura's Forge chain to `assets/cards/forge_recipes.json`.
    pub fn save_forge_aura(&mut self, aura_id: &str, chain: ForgeChain) -> Result<PathBuf, String> {
        self.forge_catalog.auras.insert(aura_id.to_string(), chain);
        self.write_forge_catalog()
    }

    fn write_forge_catalog(&mut self) -> Result<PathBuf, String> {
        let path = self.assets_root.join("cards/forge_recipes.json");
        let json = serde_json::to_string_pretty(&self.forge_catalog)
            .map_err(|e| format!("serialize forge_recipes.json: {e}"))?;
        std::fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
        self.forge_mtime = mtime(&path);
        self.reload_generation += 1;
        Ok(path)
    }

    /// Bakes a preview card's chrome once for the In-Game Forge card slot.
    pub fn bake_preview_chrome(&self, def: &CardDef) -> CachedUnitChrome {
        let recipe = self.recipe_for(def.recipe_id);
        let spec = build_unit_spec(
            def,
            def.pwr as i32,
            def.hp as i32,
            false,
            CardPrintStyle::default(),
            None,
        );
        let fonts = self.fonts();
        bake_unit_chrome_cached(
            &spec,
            &dummy_scene(&recipe),
            &self.palettes,
            &fonts,
            None,
            recipe.seed as f32 * 0.01,
        )
    }

    /// Bakes an Aura card's chrome once for the In-Game Forge preview slot.
    pub fn bake_aura_preview_chrome(&self, def: &AuraDef) -> CachedAuraChrome {
        let id = def.name.to_lowercase();
        let (glyph, scope, badge, subline) = match def.kind {
            AuraKind::Lane => ("◈", "LANE AURA", "×2", "USES 1 CHARGE · STACKS"),
            AuraKind::Team => ("✦", "TEAM AURA", "✦", "TEAM-WIDE"),
        };
        let idea = rich_text::parse(def.text)
            .into_iter()
            .map(|r| RichRun {
                t: r.text,
                style: match r.style {
                    Style::Plain => "plain",
                    Style::Trigger => "bold",
                    Style::Damage => "damage",
                    Style::Power => "power",
                    Style::LaneAura | Style::TeamAura => "aura",
                    Style::Copied => "copied",
                }
                .to_string(),
                color: Some(def.color.id().to_string()),
            })
            .collect();
        let spec = AuraCardSpec {
            id: id.clone(),
            name: def.name.to_uppercase(),
            glyph: glyph.to_string(),
            scope: scope.to_string(),
            badge: badge.to_string(),
            color: def.color.id().to_string(),
            portrait: id,
            seed_offset: 0.0,
            subline: Some(subline.to_string()),
            idea,
        };
        let fonts = self.fonts();
        bake_aura_chrome_cached(&spec, &self.palettes, &fonts, 0.0)
    }

    fn render_forge_tilted(
        session: &mut ForgeSession,
        base: &ForgeChain,
        tilt: [f32; 2],
        time_s: f32,
    ) -> Vec<u8> {
        let _ = time_s;
        session.render_tilted_rgba(base, tilt, 0.0).0.to_vec()
    }

    fn fonts(&self) -> FontPack<'_> {
        FontPack::from_bytes(&self.bold_bytes, &self.reg_bytes, &self.sym_bytes)
            .expect("fonts validated at load")
    }

    pub fn recipe_for(&self, recipe_id: &str) -> PortraitRecipe {
        self.catalog
            .cards
            .get(recipe_id)
            .or_else(|| self.catalog.cards.values().next())
            .expect("recipe catalog is non-empty")
            .clone()
    }

    /// Procedural 640×896 archival dark-brass card back matching the 2×2 Bayer dot-dither aesthetic.
    pub fn spawn_card_back(&self, images: &mut Assets<Image>) -> Handle<Image> {
        let mut img = vec![[0.0f32; 3]; W * H];
        let bg_dark = [16.0f32, 13.0, 12.0];
        let bg_mid = [34.0f32, 26.0, 21.0];
        let brass_lo = [128.0f32, 98.0, 56.0];
        let brass_hi = [224.0f32, 186.0, 114.0];
        let black = [9.0f32, 8.0, 10.0];

        for y in 0..H {
            let fy = y as f32;
            for x in 0..W {
                let fx = x as f32;
                let idx = y * W + x;
                let bv = bayer(x / 2, y / 2);
                let chk = (((x / 2) + (y / 2)) & 1) == 0;
                let lit = (fx - 320.0) + (fy - 448.0) < 0.0;

                let d_outer = sd_chamfer_box(fx - 320.0, fy - 448.0, 286.0, 412.0, 34.0);
                let d_mid = sd_chamfer_box(fx - 320.0, fy - 448.0, 272.0, 398.0, 28.0);
                let d_inner = sd_chamfer_box(fx - 320.0, fy - 448.0, 254.0, 380.0, 22.0);

                let mut col = bg_dark;
                if d_outer < 0.0 && d_mid > 0.0 {
                    col = if bv < 0.48 { brass_hi } else { brass_lo };
                    if d_outer.abs() < 1.8 {
                        col = if lit { brass_hi } else { brass_lo };
                    }
                } else if d_mid <= 0.0 && d_mid > -3.5 {
                    col = black;
                } else if d_mid <= -3.5 && d_inner > 0.0 {
                    col = if chk { brass_lo } else { bg_mid };
                } else if d_inner <= 0.0 {
                    // Subtle archival diamond lattice inside the card back
                    let dx = (fx - 320.0).abs();
                    let dy = (fy - 448.0).abs();
                    let lattice = ((dx + dy) as i32 % 36 == 0) || ((dx - dy).abs() as i32 % 36 == 0);
                    let radial = (1.0 - ((dx / 280.0).powi(2) + (dy / 400.0).powi(2)).sqrt()).clamp(0.0, 1.0);
                    col = if radial * 0.55 > bv { bg_mid } else { bg_dark };
                    if lattice {
                        col = mix3(col, brass_lo, 0.28);
                    }
                    // Concentric diamond & octagon crest at center
                    let d_oct = sd_octagon(fx - 320.0, fy - 448.0, 112.0);
                    let d_oct_in = sd_octagon(fx - 320.0, fy - 448.0, 88.0);
                    let d_diam = (dx + dy * 0.85) - 62.0;
                    if d_oct.abs() < 3.0 || d_oct_in.abs() < 2.2 {
                        col = if bv < 0.65 { brass_hi } else { brass_lo };
                    } else if d_oct < 0.0 && d_oct_in > 0.0 {
                        col = if chk { mix3(bg_mid, brass_lo, 0.45) } else { bg_dark };
                    }
                    if d_diam < 0.0 {
                        col = if d_diam > -4.0 {
                            brass_hi
                        } else if bv < 0.45 {
                            brass_lo
                        } else {
                            bg_mid
                        };
                    }
                }
                img[idx] = col;
            }
        }

        let mut rgba = apply_structural_clip(&img, black);
        let fonts = self.fonts();
        draw_outlined_centered(
            &mut rgba,
            &fonts.symbols,
            "◆",
            320.0,
            452.0,
            56.0,
            [236, 202, 128],
            [10, 9, 12],
            3,
        );
        images.add(Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ))
    }

    /// Procedural 640×896 sealed foil Booster Pack (crimped metallic top/bottom seals, embossed crest).
    pub fn spawn_booster_pack(&self, images: &mut Assets<Image>, pack_num: u8) -> Handle<Image> {
        let mut img = vec![[0.0f32; 3]; W * H];
        let foil_dark = [22.0f32, 18.0, 15.0];
        let foil_mid = [52.0f32, 39.0, 27.0];
        let brass_lo = [146.0f32, 112.0, 62.0];
        let brass_hi = [238.0f32, 198.0, 118.0];
        let glow = [252.0f32, 224.0, 154.0];
        let black = [10.0f32, 8.0, 9.0];

        for y in 0..H {
            let fy = y as f32;
            for x in 0..W {
                let fx = x as f32;
                let idx = y * W + x;
                let bv = bayer(x / 2, y / 2);

                let d_pack = sd_box(fx - 320.0, fy - 448.0, 294.0, 424.0);
                if d_pack > 0.0 {
                    img[idx] = black;
                    continue;
                }

                // Crimped foil top & bottom seams
                let in_crimp = !(96..=800).contains(&y);
                if in_crimp {
                    let ridge = ((x / 10) & 1) == 0;
                    let seam_line = (92..=96).contains(&y) || (800..=804).contains(&y);
                    let col = if seam_line {
                        black
                    } else if ridge {
                        if bv < 0.55 { brass_hi } else { brass_lo }
                    } else {
                        mix3(foil_mid, brass_lo, 0.35)
                    };
                    img[idx] = col;
                    continue;
                }

                // Metallic diagonal foil sheen band across pack body
                let dx = fx - 320.0;
                let dy = fy - 448.0;
                let sheen = (1.0 - (((dx * 0.65 + dy * 0.45) / 210.0).abs())).clamp(0.0, 1.0);
                let radial = (1.0 - ((dx / 300.0).powi(2) + (dy / 360.0).powi(2)).sqrt()).clamp(0.0, 1.0);
                let mut col = if (radial * 0.65 + sheen * 0.45) > bv {
                    foil_mid
                } else {
                    foil_dark
                };

                // Double gilded inner border frame
                let d_frame = sd_chamfer_box(dx, dy, 260.0, 322.0, 26.0);
                if d_frame.abs() < 3.5 {
                    col = if bv < 0.65 { brass_hi } else { brass_lo };
                }
                let d_frame2 = sd_chamfer_box(dx, dy, 244.0, 306.0, 20.0);
                if d_frame2.abs() < 1.8 {
                    col = brass_lo;
                }

                // Embossed wax/brass seal medallion in upper center
                let d_med = sd_octagon(dx, fy - 330.0, 108.0);
                let d_med_in = sd_octagon(dx, fy - 330.0, 84.0);
                if d_med < 0.0 {
                    if d_med > -4.0 || d_med_in.abs() < 2.5 {
                        col = glow;
                    } else if d_med_in > 0.0 {
                        col = if bv < 0.52 { brass_hi } else { brass_lo };
                    } else {
                        col = if bv < 0.32 { foil_mid } else { [15.0, 12.0, 11.0] };
                    }
                }

                // Subtle bottom banner band
                let d_band = sd_chamfer_box(dx, fy - 664.0, 218.0, 44.0, 12.0);
                if d_band < 0.0 {
                    col = if d_band > -2.5 {
                        brass_hi
                    } else {
                        [14.0, 11.0, 10.0]
                    };
                }

                img[idx] = col;
            }
        }

        let mut rgba = apply_structural_clip(&img, black);
        let fonts = self.fonts();
        let numeral = match pack_num {
            1 => "I",
            2 => "II",
            3 => "III",
            _ => "◆",
        };
        draw_outlined_centered(
            &mut rgba,
            &fonts.bold,
            numeral,
            320.0,
            334.0,
            74.0,
            [248, 214, 138],
            [10, 9, 12],
            4,
        );
        draw_outlined_centered(
            &mut rgba,
            &fonts.bold,
            "STARTER PACK",
            320.0,
            516.0,
            46.0,
            [242, 224, 186],
            [10, 9, 12],
            3,
        );
        draw_outlined_centered(
            &mut rgba,
            &fonts.regular,
            "4 UNITS  ·  1 AURA",
            320.0,
            572.0,
            26.0,
            [214, 182, 118],
            [10, 9, 12],
            2,
        );
        draw_outlined_centered(
            &mut rgba,
            &fonts.bold,
            "CLICK TO OPEN",
            320.0,
            666.0,
            24.0,
            [240, 206, 134],
            [10, 9, 12],
            2,
        );
        images.add(Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ))
    }

    /// Bakes a full 640×896 bottom-titled Aura card (chrome + Portrait Forge v2 art) into a Bevy `Image`.
    pub fn spawn_aura_face(
        &self,
        images: &mut Assets<Image>,
        def: &AuraDef,
        charges: Option<u32>,
    ) -> Handle<Image> {
        let id = def.name.to_lowercase();
        let (glyph, scope, badge, subline) = match def.kind {
            AuraKind::Lane => (
                "◈",
                "LANE AURA",
                format!("×{}", charges.unwrap_or(2)),
                "USES 1 CHARGE · PERSISTS",
            ),
            AuraKind::Team => match charges {
                Some(n) => (
                    "✦",
                    "TEAM AURA",
                    format!("×{n}"),
                    "TEAM-WIDE · USES 1 CHARGE",
                ),
                None => ("✦", "TEAM AURA", "✦".to_string(), "TEAM-WIDE"),
            },
        };
        let idea = rich_text::parse(def.text)
            .into_iter()
            .map(|r| RichRun {
                t: r.text,
                style: match r.style {
                    Style::Plain => "plain",
                    Style::Trigger => "bold",
                    Style::Damage => "damage",
                    Style::Power => "power",
                    Style::LaneAura | Style::TeamAura => "aura",
                    Style::Copied => "copied",
                }
                .to_string(),
                color: Some(def.color.id().to_string()),
            })
            .collect();
        let spec = AuraCardSpec {
            id: id.clone(),
            name: def.name.to_uppercase(),
            glyph: glyph.to_string(),
            scope: scope.to_string(),
            badge,
            color: def.color.id().to_string(),
            portrait: id.clone(),
            seed_offset: 0.0,
            subline: Some(subline.to_string()),
            idea,
        };
        let fonts = self.fonts();
        let chrome = bake_aura_chrome_cached(&spec, &self.palettes, &fonts, 0.0);
        let mut rgba = chrome.base_rgba.clone();
        if let Some(chain) = self.forge_aura_chain_for(&id) {
            let mut session = self.make_forge_session(&chain);
            let portrait = Self::render_forge_tilted(&mut session, &chain, [0.0, 0.0], 0.0);
            let _ = composite_aura_forge_into(&mut rgba, &chrome, &portrait);
        } else if let Some(recipe) = self.catalog.auras.get(&id)
            && let Ok(baked) =
                composite_aura_recipe(&chrome, &spec, recipe, &self.palettes, [0.0, 0.0], 0.0)
        {
            rgba = baked;
        }
        images.add(Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ))
    }

    /// Bakes a card's 640×896 chrome + initial portrait into a new Bevy `Image` with full
    /// Outworld Rarity, True crest, Print Mark seal, and deterministic `print_seed` craft ladder.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_face_styled(
        &self,
        images: &mut Assets<Image>,
        def: &CardDef,
        pwr: i32,
        hp: i32,
        pwr_buffed: bool,
        style: CardPrintStyle,
        copied: Option<&CopiedIdea>,
    ) -> RenderedCardFace {
        let recipe = self.recipe_for(def.recipe_id);
        let spec = build_unit_spec(def, pwr, hp, pwr_buffed, style, copied);
        let fonts = self.fonts();
        let chrome = bake_unit_chrome_cached(
            &spec,
            &dummy_scene(&recipe),
            &self.palettes,
            &fonts,
            None,
            recipe.seed as f32 * 0.01,
        );
        let mut rgba = chrome.base_rgba.clone();
        let forge_chain = self
            .forge_chain_for(def.recipe_id)
            .map(|c| apply_rarity_to_forge_chain(&c, spec.rarity, spec.print_seed));
        let mut forge_session = forge_chain.as_ref().map(|c| self.make_forge_session(c));
        if let (Some(chain), Some(session)) = (forge_chain.as_ref(), forge_session.as_mut()) {
            let portrait = Self::render_forge_tilted(session, chain, [0.0, 0.0], 0.0);
            let _ = composite_unit_forge_into(&mut rgba, &chrome, &portrait);
        } else {
            let _ = composite_unit_recipe_into(
                &mut rgba,
                &chrome,
                &spec,
                &recipe,
                &self.palettes,
                [0.0, 0.0],
                0.0,
            );
        }
        let image = Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        let handle = images.add(image);
        RenderedCardFace {
            image: handle,
            chrome,
            spec,
            recipe,
            forge_chain,
            forge_session,
            last_render_t: 0.0,
        }
    }

    /// Bakes a `CardInstance`'s 640×896 face with effective stats, Rarity, True crest,
    /// Print Mark seal, and Legendary primary-number patch.
    #[allow(dead_code)] // public CardInstance helper used by tests and downstream UI slices
    pub fn spawn_face_for_instance(
        &self,
        images: &mut Assets<Image>,
        def: &CardDef,
        card: &CardInstance,
    ) -> RenderedCardFace {
        let (pwr, hp) = card.effective_stats(def);
        self.spawn_face_styled(
            images,
            def,
            pwr,
            hp,
            false,
            CardPrintStyle::from_instance(card),
            None,
        )
    }

    /// Bakes a card's 640×896 chrome + initial portrait into a new Bevy `Image`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_face(
        &self,
        images: &mut Assets<Image>,
        def: &CardDef,
        pwr: i32,
        hp: i32,
        pwr_buffed: bool,
        awoken: bool,
        copied: Option<&CopiedIdea>,
    ) -> RenderedCardFace {
        let style = CardPrintStyle {
            is_true: awoken,
            ..Default::default()
        };
        self.spawn_face_styled(images, def, pwr, hp, pwr_buffed, style, copied)
    }

    /// Re-bakes chrome when stats, buffs, copied idea, or hot-reloaded recipes change.
    #[allow(clippy::too_many_arguments)]
    pub fn rebake_face(
        &self,
        face: &mut RenderedCardFace,
        images: &mut Assets<Image>,
        def: &CardDef,
        pwr: i32,
        hp: i32,
        pwr_buffed: bool,
        awoken: bool,
        copied: Option<&CopiedIdea>,
        tilt: [f32; 2],
        time_s: f32,
    ) {
        let style = CardPrintStyle {
            rarity: match face.spec.rarity {
                CardRarity::Common => Rarity::Common,
                CardRarity::Rare => Rarity::Rare,
                CardRarity::Epic => Rarity::Epic,
                CardRarity::Legendary => Rarity::Legendary,
            },
            is_true: awoken,
            mark: face.spec.mark.as_deref().and_then(|s| match s {
                "FRUGAL" => Some(CardMark::Frugal),
                "LEECH" => Some(CardMark::Leech),
                "STURDY" => Some(CardMark::Sturdy),
                "VOLATILE" => Some(CardMark::Volatile),
                "HONED" => Some(CardMark::Honed),
                _ => None,
            }),
            print_seed: face.spec.print_seed,
        };
        face.recipe = self.recipe_for(def.recipe_id);
        face.spec = build_unit_spec(def, pwr, hp, pwr_buffed, style, copied);
        face.forge_chain = self
            .forge_chain_for(def.recipe_id)
            .map(|c| apply_rarity_to_forge_chain(&c, face.spec.rarity, face.spec.print_seed));
        if let Some(chain) = face.forge_chain.as_ref() {
            let needs_new = face.forge_session.is_none()
                || chain.subject.mesh_path.is_some()
                || chain.subject.plate_path.is_some();
            if needs_new {
                face.forge_session = Some(self.make_forge_session(chain));
            }
        } else {
            face.forge_session = None;
        }
        let fonts = self.fonts();
        face.chrome = bake_unit_chrome_cached(
            &face.spec,
            &dummy_scene(&face.recipe),
            &self.palettes,
            &fonts,
            None,
            face.recipe.seed as f32 * 0.01,
        );
        if let Some(img) = images.get_mut(&face.image)
            && let Some(data) = img.data.as_mut()
            && data.len() == face.chrome.base_rgba.len()
        {
            data.copy_from_slice(&face.chrome.base_rgba);
            if let (Some(chain), Some(session)) =
                (face.forge_chain.as_ref(), face.forge_session.as_mut())
            {
                let portrait = Self::render_forge_tilted(session, chain, tilt, time_s);
                let _ = composite_unit_forge_into(data, &face.chrome, &portrait);
            } else {
                let _ = composite_unit_recipe_into(
                    data,
                    &face.chrome,
                    &face.spec,
                    &face.recipe,
                    &self.palettes,
                    tilt,
                    time_s,
                );
            }
            face.last_render_t = time_s;
        }
    }

    /// Fast zero-allocation portrait-only refresh for live animation & 3D tilt parallax.
    pub fn refresh_portrait(
        &self,
        face: &mut RenderedCardFace,
        images: &mut Assets<Image>,
        tilt: [f32; 2],
        time_s: f32,
    ) {
        if let Some(img) = images.get_mut(&face.image)
            && let Some(data) = img.data.as_mut()
        {
            if let (Some(chain), Some(session)) =
                (face.forge_chain.as_ref(), face.forge_session.as_mut())
            {
                let portrait = Self::render_forge_tilted(session, chain, tilt, time_s);
                let _ = composite_unit_forge_into(data, &face.chrome, &portrait);
            } else {
                let _ = composite_unit_recipe_into(
                    data,
                    &face.chrome,
                    &face.spec,
                    &face.recipe,
                    &self.palettes,
                    tilt,
                    time_s,
                );
            }
            face.last_render_t = time_s;
        }
    }

    /// Bakes a 640×896 Core Autobattler card face (base unit, Golden `★`, unified dual-border
    /// Grafted Card `A ◆ Tier ◆ B` with Host A's portrait + both intact sentences, or Level-2 True
    /// Fusion) into a new Bevy `Image`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_core_card_face(
        &self,
        images: &mut Assets<Image>,
        host: &CoreCardDef,
        graft: Option<(&CoreCardDef, bool)>,
        pwr: i32,
        hp: i32,
        golden: bool,
        fusion_crest: Option<(bool, &str)>,
    ) -> Handle<Image> {
        let mut idea = Vec::new();
        let push_markup = |src: &str, color_id: &str, grafted: bool, out: &mut Vec<RichRun>| {
            for r in rich_text::parse(src) {
                let style = if grafted {
                    match r.style {
                        Style::Trigger | Style::Power | Style::LaneAura | Style::TeamAura => {
                            "grafted_bold"
                        }
                        _ => "grafted",
                    }
                } else {
                    match r.style {
                        Style::Plain => "plain",
                        Style::Trigger => "bold",
                        Style::Damage => "damage",
                        Style::Power => "power",
                        Style::LaneAura | Style::TeamAura => "aura",
                        Style::Copied => "copied",
                    }
                };
                let t = match r.style.glyph() {
                    Some(g) => format!("{g}\u{00A0}{}", r.text),
                    None => r.text,
                };
                out.push(RichRun {
                    t,
                    style: style.to_string(),
                    color: Some(color_id.to_string()),
                });
            }
        };

        push_markup(host.idea_text_for(golden), host.primary.id(), false, &mut idea);
        if let Some((gdef, g_golden)) = graft {
            idea.push(RichRun {
                t: "\n".to_string(),
                style: "grafted".to_string(),
                color: Some(gdef.primary.id().to_string()),
            });
            push_markup(
                gdef.idea_text_for(g_golden),
                gdef.primary.id(),
                true,
                &mut idea,
            );
        }

        let (secondary, lineage, seam_angle_deg) = if let Some((gdef, _)) = graft {
            (
                Some(gdef.primary.id().to_string()),
                Some([host.name.to_uppercase(), gdef.name.to_uppercase()]),
                Some(24.0),
            )
        } else if let Some((pa, pb)) = &host.fusion_pair {
            (
                host.secondary.map(|c| c.id().to_string()),
                Some([
                    pa.replace('_', " ").to_uppercase(),
                    pb.replace('_', " ").to_uppercase(),
                ]),
                Some(18.0),
            )
        } else {
            (host.secondary.map(|c| c.id().to_string()), None, None)
        };

        let name = if golden {
            format!("★ {}", host.name)
        } else {
            host.name.clone()
        };
        let rarity = if golden {
            CardRarity::Legendary
        } else if host.is_fusion {
            CardRarity::Epic
        } else {
            CardRarity::Common
        };
        let footer_label = if golden && host.is_fusion {
            Some("★ GOLDEN FUSION".to_string())
        } else if golden {
            Some("★ GOLDEN".to_string())
        } else if host.is_fusion {
            Some("★ TRUE FUSION".to_string())
        } else {
            None
        };
        let base_sum_pwr = host.stats(golden).0 + graft.map_or(0, |(gd, gg)| gd.stats(gg).0);

        let recipe = self.recipe_for(&host.recipe_id);
        let spec = UnitCardSpec {
            id: host.recipe_id.clone(),
            name,
            color: host.primary.id().to_string(),
            secondary,
            lineage,
            tier: host.tier_enum().roman().to_string(),
            pwr: pwr.clamp(0, 99) as u8,
            hp: hp.clamp(0, 99) as u8,
            pwr_buffed: pwr > base_sum_pwr,
            author: Some("by @maks".to_string()),
            portrait: host.recipe_id.clone(),
            seed_offset: host.paper_seed_x10 as f32 * 0.1,
            default_seam: 0,
            seam_angle_deg,
            rarity,
            is_true: false,
            is_golden: golden,
            fusion_crest_ready: fusion_crest.map(|(r, _)| r),
            fusion_target: fusion_crest.map(|(_, tgt)| tgt.to_string()),
            footer_label,
            mark: None,
            print_seed: (host.paper_seed_x10.unsigned_abs() as u64).wrapping_mul(31),
            legendary_note: None,
            idea,
        };

        let fonts = self.fonts();
        let chrome = bake_unit_chrome_cached(
            &spec,
            &dummy_scene(&recipe),
            &self.palettes,
            &fonts,
            None,
            recipe.seed as f32 * 0.01,
        );
        let mut rgba = chrome.base_rgba.clone();
        if let Some(chain) = self
            .forge_chain_for(&host.recipe_id)
            .map(|c| apply_rarity_to_forge_chain(&c, spec.rarity, spec.print_seed))
        {
            let mut session = self.make_forge_session(&chain);
            let portrait = Self::render_forge_tilted(&mut session, &chain, [0.0, 0.0], 0.0);
            let _ = composite_unit_forge_into(&mut rgba, &chrome, &portrait);
        } else {
            let _ = composite_unit_recipe_into(
                &mut rgba,
                &chrome,
                &spec,
                &recipe,
                &self.palettes,
                [0.0, 0.0],
                0.0,
            );
        }
        images.add(Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ))
    }

    /// Bakes a 640×896 Core Autobattler combat token face (`Wolf`, `Dragon`, `Skeleton`).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_core_token_face(
        &self,
        images: &mut Assets<Image>,
        recipe_id: &str,
        name: &str,
        color: CardColor,
        pwr: i32,
        hp: i32,
        note: &str,
    ) -> Handle<Image> {
        let recipe = self.recipe_for(recipe_id);
        let idea = if note.is_empty() {
            Vec::new()
        } else {
            rich_text::parse(note)
                .into_iter()
                .map(|r| {
                    let style = match r.style {
                        Style::Plain => "plain",
                        Style::Trigger => "bold",
                        Style::Damage => "damage",
                        Style::Power => "power",
                        Style::LaneAura | Style::TeamAura => "aura",
                        Style::Copied => "copied",
                    };
                    let t = match r.style.glyph() {
                        Some(g) => format!("{g}\u{00A0}{}", r.text),
                        None => r.text,
                    };
                    RichRun {
                        t,
                        style: style.to_string(),
                        color: Some(color.id().to_string()),
                    }
                })
                .collect()
        };
        let spec = UnitCardSpec {
            id: recipe_id.to_string(),
            name: name.to_string(),
            color: color.id().to_string(),
            secondary: None,
            lineage: None,
            tier: "I".to_string(),
            pwr: pwr.clamp(0, 99) as u8,
            hp: hp.clamp(0, 99) as u8,
            pwr_buffed: false,
            author: Some("Token".to_string()),
            portrait: recipe_id.to_string(),
            seed_offset: 12.5,
            default_seam: 0,
            seam_angle_deg: None,
            rarity: CardRarity::Common,
            is_true: false,
            is_golden: false,
            fusion_crest_ready: None,
            fusion_target: None,
            footer_label: None,
            mark: None,
            print_seed: 0,
            legendary_note: None,
            idea,
        };
        let fonts = self.fonts();
        let chrome = bake_unit_chrome_cached(
            &spec,
            &dummy_scene(&recipe),
            &self.palettes,
            &fonts,
            None,
            recipe.seed as f32 * 0.01,
        );
        let mut rgba = chrome.base_rgba.clone();
        if let Some(chain) = self.forge_chain_for(recipe_id) {
            let mut session = self.make_forge_session(&chain);
            let portrait = Self::render_forge_tilted(&mut session, &chain, [0.0, 0.0], 0.0);
            let _ = composite_unit_forge_into(&mut rgba, &chrome, &portrait);
        } else {
            let _ = composite_unit_recipe_into(
                &mut rgba,
                &chrome,
                &spec,
                &recipe,
                &self.palettes,
                [0.0, 0.0],
                0.0,
            );
        }
        images.add(Image::new(
            Extent3d {
                width: CARD_TEX_W,
                height: CARD_TEX_H,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ))
    }

    /// Checks `assets/cards/{recipes,palettes,forge_recipes}.json` every 0.4s for live hot-reload.
    pub fn poll_hot_reload(&mut self, dt: f32) -> bool {
        self.reload_timer += dt;
        if self.reload_timer < 0.4 {
            return false;
        }
        self.reload_timer = 0.0;
        let rec_path = self.assets_root.join("cards/recipes.json");
        let pal_path = self.assets_root.join("cards/palettes.json");
        let forge_path = self.assets_root.join("cards/forge_recipes.json");
        let rm = mtime(&rec_path);
        let pm = mtime(&pal_path);
        let fm = mtime(&forge_path);
        if rm == self.recipes_mtime && pm == self.palettes_mtime && fm == self.forge_mtime {
            return false;
        }
        self.recipes_mtime = rm;
        self.palettes_mtime = pm;
        self.forge_mtime = fm;
        let mut changed = false;
        if let Ok(raw) = std::fs::read_to_string(&pal_path)
            && let Ok(parsed) = serde_json::from_str::<PaletteFile>(&raw)
        {
            self.palettes = parsed;
            changed = true;
        }
        if let Ok(raw) = std::fs::read_to_string(&rec_path)
            && let Ok(parsed) = serde_json::from_str::<RecipeCatalog>(&raw)
        {
            let all_ok = parsed.cards.values().all(|r| lint_recipe(r).is_ok());
            if all_ok {
                self.catalog = parsed;
                changed = true;
            }
        }
        if let Ok(raw) = std::fs::read_to_string(&forge_path)
            && let Ok(parsed) = serde_json::from_str::<ForgeCatalog>(&raw)
        {
            self.forge_catalog = parsed;
            changed = true;
        }
        if changed {
            self.reload_generation += 1;
        }
        changed
    }
}
