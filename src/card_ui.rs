//! Card Art Engine & Slice 1 `GridCardView` Shim (`makscee/games#51`).
//!
//! Preserves `CardArtEngine`, `CardFonts`, `RecipeCatalog`, `ForgeCatalog`, and Portrait Forge
//! preview chrome helpers for `src/forge_ui.rs` & `src/portraits.rs`, while providing a clean
//! `GridCardView` shim for the 3×3 Chain Grid tabletop walk until Slice 3 overhauls card rendering.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use arena_card_render::aura::{CachedAuraChrome, bake_aura_chrome_cached};
use arena_card_render::badges::{
    H, W, apply_structural_clip, mix3, sd_chamfer_box, sd_octagon,
};
use arena_card_render::forge::{
    ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession, apply_rarity_to_forge_chain,
};
use arena_card_render::frame::{
    CachedUnitChrome, bake_unit_chrome_cached, composite_unit_forge_into,
};
use arena_card_render::portrait::bayer;
use arena_card_render::recipe::PortraitRecipe;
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
    cards::{AuraDef, AuraKind, CardDef},
    grid_cards::{GridCardDef, GridColor},
    rich_text::{self, Style},
};

pub const CARD_TEX_W: u32 = W as u32;
pub const CARD_TEX_H: u32 = H as u32;

/// Slice 1 temporary view shim bridging [`GridCardDef`] into `CardArtEngine` for `--grid-walk`
/// until Slice 3 overhauls `arena_card_render` & `card_ui.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GridCardView {
    pub id: String,
    pub name: String,
    pub color: GridColor,
    pub tier_roman: String,
    pub copies: u8,
    pub golden: bool,
    pub warded: bool,
    pub sealed: bool,
    pub portrait_recipe: Option<String>,
    pub copy_text: String,
}

impl GridCardView {
    pub fn from_def(def: &GridCardDef, copies: u8, warded: bool, sealed: bool) -> Self {
        let golden = copies >= 3;
        Self {
            id: def.id.clone(),
            name: def.name.clone(),
            color: def.color,
            tier_roman: if def.is_token {
                "T".to_string()
            } else {
                def.tier.roman().to_string()
            },
            copies: copies.clamp(1, 3),
            golden,
            warded,
            sealed,
            portrait_recipe: def.portrait_recipe.clone(),
            copy_text: def.printed_copy(golden).to_string(),
        }
    }
}

#[derive(Resource, Clone)]
pub struct CardFonts {
    pub serif_regular: Handle<Font>,
    pub serif_bold: Handle<Font>,
    /// DejaVu Sans Bold: the `◈ ✦ ◆ ◇ ▲ ↺ ★` glyphs PT Serif lacks.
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

#[derive(Debug, Clone, Deserialize)]
pub struct RecipeCatalog {
    pub cards: HashMap<String, PortraitRecipe>,
    #[serde(default)]
    #[allow(dead_code)] // validated by portraits::tests
    pub auras: HashMap<String, PortraitRecipe>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForgeCatalog {
    #[serde(default)]
    pub cards: HashMap<String, ForgeChain>,
    #[serde(default)]
    pub auras: HashMap<String, ForgeChain>,
}

/// Shared fonts, palettes, and portrait recipes for rendering cards identically across
/// Native Bevy and Portrait Forge.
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
    pub reload_generation: u64,
}

fn find_assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/recipes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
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

fn build_legacy_preview_spec(def: &CardDef) -> UnitCardSpec {
    let idea = rich_text::parse(def.idea_text_for(false))
        .into_iter()
        .map(|r| RichRun {
            t: match r.style.glyph() {
                Some(g) => format!("{g}\u{00A0}{}", r.text),
                None => r.text,
            },
            style: match r.style {
                Style::Plain => "plain",
                Style::Trigger => "bold",
                Style::Damage => "damage",
                Style::Power => "power",
                Style::LaneAura | Style::TeamAura => "aura",
                Style::Copied => "copied",
            }
            .to_string(),
            color: Some(def.primary.id().to_string()),
        })
        .collect();
    UnitCardSpec {
        id: def.recipe_id.to_string(),
        name: def.name.to_string(),
        color: def.primary.id().to_string(),
        secondary: def.secondary.map(|c| c.id().to_string()),
        lineage: None,
        tier: def.tier.roman().to_string(),
        pwr: def.pwr,
        hp: def.hp,
        pwr_buffed: false,
        author: Some(def.author.to_string()),
        portrait: def.recipe_id.to_string(),
        seed_offset: def.paper_seed,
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
    }
}

/// Renders a clean 516×332 geometric color-sigil portrait plate for cards without a Forge recipe.
fn render_sigil_plate(color: GridColor, golden: bool) -> Vec<u8> {
    const PW: usize = 516;
    const PH: usize = 332;
    let [ar, ag, ab] = color.accent_srgb();
    let accent = [ar * 255.0, ag * 255.0, ab * 255.0];
    let hi = if golden {
        [248.0, 214.0, 128.0]
    } else {
        mix3(accent, [246.0, 238.0, 224.0], 0.45)
    };
    let dark = mix3(accent, [14.0, 12.0, 15.0], 0.84);
    let mid = mix3(accent, [24.0, 20.0, 22.0], 0.62);

    let mut rgba = vec![0u8; PW * PH * 4];
    let cx = PW as f32 * 0.5;
    let cy = PH as f32 * 0.5;
    for y in 0..PH {
        let fy = y as f32;
        for x in 0..PW {
            let fx = x as f32;
            let dx = fx - cx;
            let dy = fy - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let diam = dx.abs() * 0.85 + dy.abs();
            let bv = bayer(x / 2, y / 2);
            let radial = (1.0 - r / 240.0).clamp(0.0, 1.0);
            let mut col = if radial * 0.65 > bv { mid } else { dark };
            // Concentric geometric sigil rings + diamond
            if (r - 118.0).abs() < 2.6 || (r - 82.0).abs() < 2.0 {
                col = if bv < 0.7 { hi } else { accent };
            } else if (diam - 94.0).abs() < 3.0 || (diam - 52.0).abs() < 2.2 {
                col = hi;
            } else if diam < 50.0 {
                col = if bv < 0.55 { accent } else { mid };
            }
            let o = (y * PW + x) * 4;
            rgba[o] = col[0].clamp(0.0, 255.0) as u8;
            rgba[o + 1] = col[1].clamp(0.0, 255.0) as u8;
            rgba[o + 2] = col[2].clamp(0.0, 255.0) as u8;
            rgba[o + 3] = 255;
        }
    }
    rgba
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
        FontPack::from_bytes(&bold_bytes, &reg_bytes, &sym_bytes).expect("valid font pack");

        Self {
            palettes,
            catalog,
            forge_catalog,
            ui_tokens,
            bold_bytes,
            reg_bytes,
            sym_bytes,
            assets_root: root,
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

    pub fn set_forge_chain_live(&mut self, recipe_id: &str, chain: ForgeChain) {
        self.forge_catalog.cards.insert(recipe_id.to_string(), chain);
        self.reload_generation += 1;
    }

    pub fn set_forge_aura_live(&mut self, aura_id: &str, chain: ForgeChain) {
        self.forge_catalog.auras.insert(aura_id.to_string(), chain);
        self.reload_generation += 1;
    }

    pub fn save_forge_chain(&mut self, recipe_id: &str, chain: ForgeChain) -> Result<PathBuf, String> {
        self.forge_catalog.cards.insert(recipe_id.to_string(), chain);
        self.write_forge_catalog()
    }

    pub fn save_forge_aura(&mut self, aura_id: &str, chain: ForgeChain) -> Result<PathBuf, String> {
        self.forge_catalog.auras.insert(aura_id.to_string(), chain);
        self.write_forge_catalog()
    }

    fn write_forge_catalog(&mut self) -> Result<PathBuf, String> {
        let path = self.assets_root.join("cards/forge_recipes.json");
        let json = serde_json::to_string_pretty(&self.forge_catalog)
            .map_err(|e| format!("serialize forge_recipes.json: {e}"))?;
        std::fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
        self.reload_generation += 1;
        Ok(path)
    }

    pub fn bake_preview_chrome(&self, def: &CardDef) -> CachedUnitChrome {
        let recipe = self.recipe_for(def.recipe_id);
        let spec = build_legacy_preview_spec(def);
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
    ) -> Vec<u8> {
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

    /// Bakes a 640×896 3×3 Chain Grid card face via the temporary [`GridCardView`] shim.
    /// Reuses existing Portrait Forge v2 recipes automatically, falling back to an intentional
    /// geometric color-sigil plate when `portrait_recipe` is `None`.
    pub fn spawn_grid_card_face(
        &self,
        images: &mut Assets<Image>,
        view: &GridCardView,
    ) -> Handle<Image> {
        let level_badge = match view.copies {
            1 => "◆",
            2 => "◆◆",
            _ => "★",
        };
        let display_name = format!("{} {}", level_badge, view.name);
        let footer_label = match view.copies {
            3.. => Some("★ GOLDEN".to_string()),
            2 => Some("◆◆ LV.2 (2/3)".to_string()),
            _ => None,
        };
        let rarity = if view.golden {
            CardRarity::Legendary
        } else {
            CardRarity::Common
        };
        let idea = vec![RichRun {
            t: view.copy_text.clone(),
            style: "plain".to_string(),
            color: Some(view.color.id().to_string()),
        }];

        let recipe_key = view.portrait_recipe.as_deref().unwrap_or("knight");
        let recipe = self.recipe_for(recipe_key);
        let spec = UnitCardSpec {
            id: view.id.clone(),
            name: display_name,
            color: view.color.id().to_string(),
            secondary: None,
            lineage: None,
            tier: view.tier_roman.clone(),
            pwr: 0,
            hp: 0,
            pwr_buffed: false,
            author: Some("3×3 Grid".to_string()),
            portrait: recipe_key.to_string(),
            seed_offset: (view.id.len() as f32) * 1.37,
            default_seam: 0,
            seam_angle_deg: None,
            rarity,
            is_true: false,
            is_golden: view.golden,
            fusion_crest_ready: None,
            fusion_target: None,
            footer_label,
            mark: if view.warded {
                Some("WARD".to_string())
            } else if view.sealed {
                Some("SEALED".to_string())
            } else {
                None
            },
            print_seed: view
                .id
                .bytes()
                .fold(17u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64)),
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
            spec.seed_offset,
        );
        let mut rgba = chrome.base_rgba.clone();

        if let Some(key) = view.portrait_recipe.as_deref()
            && let Some(chain) = self
                .forge_chain_for(key)
                .map(|c| apply_rarity_to_forge_chain(&c, spec.rarity, spec.print_seed))
        {
            let mut session = self.make_forge_session(&chain);
            let portrait = Self::render_forge_tilted(&mut session, &chain, [0.0, 0.0]);
            let _ = composite_unit_forge_into(&mut rgba, &chrome, &portrait);
        } else {
            let plate = render_sigil_plate(view.color, view.golden);
            let _ = composite_unit_forge_into(&mut rgba, &chrome, &plate);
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

    /// Procedural 640×896 colored card back showing **ONLY** color border/sigil plus optional
    /// `Ward` halo or `Sealed` chains — zero name, art, level, Golden foil, or text before reveal.
    pub fn spawn_grid_card_back(
        &self,
        images: &mut Assets<Image>,
        color: GridColor,
        warded: bool,
        sealed: bool,
    ) -> Handle<Image> {
        let mut img = vec![[0.0f32; 3]; W * H];
        let [ar, ag, ab] = color.accent_srgb();
        let accent = [ar * 255.0, ag * 255.0, ab * 255.0];
        let accent_hi = mix3(accent, [250.0, 244.0, 232.0], 0.42);
        let accent_lo = mix3(accent, [18.0, 15.0, 17.0], 0.52);
        let bg_dark = mix3(accent, [14.0, 12.0, 14.0], 0.86);
        let bg_mid = mix3(accent, [26.0, 22.0, 24.0], 0.72);
        let ward_glow = [250.0, 222.0, 130.0];
        let iron = [165.0, 172.0, 184.0];
        let black = [9.0f32, 8.0, 10.0];

        for y in 0..H {
            let fy = y as f32;
            for x in 0..W {
                let fx = x as f32;
                let idx = y * W + x;
                let bv = bayer(x / 2, y / 2);
                let chk = (((x / 2) + (y / 2)) & 1) == 0;
                let lit = (fx - 320.0) + (fy - 448.0) < 0.0;

                let dx_s = fx - 320.0;
                let dy_s = fy - 448.0;
                let d_outer = sd_chamfer_box(dx_s, dy_s, 286.0, 412.0, 34.0);
                let d_mid = sd_chamfer_box(dx_s, dy_s, 268.0, 394.0, 28.0);
                let d_inner = sd_chamfer_box(dx_s, dy_s, 250.0, 376.0, 22.0);

                let mut col = bg_dark;
                if d_outer < 0.0 && d_mid > 0.0 {
                    col = if bv < 0.55 { accent_hi } else { accent };
                    if d_outer.abs() < 2.2 {
                        col = if lit { accent_hi } else { accent_lo };
                    }
                } else if d_mid <= 0.0 && d_mid > -3.5 {
                    col = black;
                } else if d_mid <= -3.5 && d_inner > 0.0 {
                    col = if chk { accent_lo } else { bg_mid };
                } else if d_inner <= 0.0 {
                    let dx = dx_s.abs();
                    let dy = dy_s.abs();
                    let lattice = ((dx + dy) as i32 % 40 == 0) || ((dx - dy).abs() as i32 % 40 == 0);
                    let radial = (1.0 - ((dx / 280.0).powi(2) + (dy / 400.0).powi(2)).sqrt()).clamp(0.0, 1.0);
                    col = if radial * 0.62 > bv { bg_mid } else { bg_dark };
                    if lattice {
                        col = mix3(col, accent_lo, 0.34);
                    }
                    let d_oct = sd_octagon(dx_s, dy_s, 118.0);
                    let d_oct_in = sd_octagon(dx_s, dy_s, 92.0);
                    let d_diam = (dx + dy * 0.85) - 64.0;
                    if d_oct.abs() < 3.4 || d_oct_in.abs() < 2.2 {
                        col = if bv < 0.65 { accent_hi } else { accent };
                    } else if d_oct < 0.0 && d_oct_in > 0.0 {
                        col = if chk { mix3(bg_mid, accent, 0.42) } else { bg_dark };
                    }
                    if d_diam < 0.0 {
                        col = if d_diam > -4.5 {
                            accent_hi
                        } else if bv < 0.48 {
                            accent
                        } else {
                            bg_mid
                        };
                    }
                    // Optional Ward halo ring
                    if warded {
                        let r = (dx_s * dx_s + dy_s * dy_s).sqrt();
                        if (r - 156.0).abs() < 7.0 {
                            col = if bv < 0.72 { ward_glow } else { accent_hi };
                        }
                    }
                    // Optional Sealed iron cross-chains
                    if sealed {
                        let diag1 = (dx_s * 0.85 - dy_s * 0.55).abs();
                        let diag2 = (dx_s * 0.85 + dy_s * 0.55).abs();
                        if diag1 < 12.0 || diag2 < 12.0 {
                            let link = (((fx + fy) as i32 / 14) & 1) == 0;
                            col = if link { iron } else { [54.0, 58.0, 66.0] };
                        }
                    }
                }
                img[idx] = col;
            }
        }

        let mut rgba = apply_structural_clip(&img, black);
        let fonts = self.fonts();
        let glyph = match color {
            GridColor::Solar => "✦",
            GridColor::Crimson => "▲",
            GridColor::Cobalt => "◈",
            GridColor::Emerald => "◆",
            GridColor::Violet => "◇",
        };
        draw_outlined_centered(
            &mut rgba,
            &fonts.symbols,
            glyph,
            320.0,
            452.0,
            64.0,
            [
                accent_hi[0].clamp(0.0, 255.0) as u8,
                accent_hi[1].clamp(0.0, 255.0) as u8,
                accent_hi[2].clamp(0.0, 255.0) as u8,
            ],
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
}
