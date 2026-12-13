//! Card Art Engine for the 3×3 Flip-Reveal Chain Grid (`makscee/games#50` §6, Slice 3 `#53`).
//!
//! Renders zero-stat `640×796` card faces via `arena_card_render::grid` (reusing Portrait Forge v2
//! recipes from `assets/cards/forge_recipes.json` automatically and falling back to high-craft
//! geometric color-sigil plates), plus true hidden colored risograph card backs showing ONLY
//! color border/sigil, `Ward` halo, and `Sealed` chains.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use arena_card_render::badges::{H, W, downscale_rgba};
use arena_card_render::forge::{
    FORGE_H, FORGE_W, ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession,
};
use arena_card_render::frame::{CachedUnitChrome, composite_unit_forge_into};
use arena_card_render::grid::{
    GridCardSpec, bake_grid_chrome_cached, render_grid_card_back, render_sigil_plate,
};
use arena_card_render::schema::{PaletteFile, RichRun};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

use crate::grid_cards::{GridCardDef, GridColor};

pub const CARD_TEX_W: u32 = W as u32;
pub const CARD_TEX_H: u32 = H as u32;

/// Immutable render key for caching `640×796` 3×3 Grid card face textures.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GridCardRenderKey {
    pub id: String,
    pub copies: u8,
    pub warded: bool,
    pub sealed: bool,
}

impl GridCardRenderKey {
    pub fn new(id: impl Into<String>, copies: u8, warded: bool, sealed: bool) -> Self {
        Self {
            id: id.into(),
            copies: copies.clamp(1, 3),
            warded,
            sealed,
        }
    }
}

/// Builds the zero-stat [`GridCardSpec`] directly from a frozen [`GridCardDef`].
pub fn build_grid_card_spec(
    def: &GridCardDef,
    copies: u8,
    warded: bool,
    sealed: bool,
) -> GridCardSpec {
    let copies = copies.clamp(1, 3);
    let golden = copies >= 3;
    let print_seed = def
        .id
        .bytes()
        .fold(17u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64));
    GridCardSpec {
        id: def.id.clone(),
        name: def.name.clone(),
        color: def.color.id().to_string(),
        tier: if def.is_token {
            "T".to_string()
        } else {
            def.tier.roman().to_string()
        },
        copies,
        golden,
        warded,
        sealed,
        is_shop_card: def.is_shop_card,
        seed_offset: (def.id.len() as f32) * 1.37,
        print_seed,
        author: Some("3×3 Chain Grid".to_string()),
        idea: vec![RichRun {
            t: def.printed_copy(golden).to_string(),
            style: "plain".to_string(),
            color: Some(def.color.id().to_string()),
        }],
    }
}

#[derive(Resource, Clone)]
pub struct CardFonts {
    pub blackletter: Handle<Font>,
    pub serif_regular: Handle<Font>,
    pub serif_bold: Handle<Font>,
    /// DejaVu Sans Bold: the `◈ ✦ ◆ ◇ ▲ ▼ ◀ ▶ → ★ ♥` glyphs PT Serif lacks.
    pub symbols: Handle<Font>,
}

impl CardFonts {
    /// Bevy 0.18 resolves a face by family + weight, so bold faces must ask for bold.
    pub fn font(&self, face: &Handle<Font>, size: f32) -> TextFont {
        let weight =
            if *face == self.blackletter || *face == self.serif_bold || *face == self.symbols {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            };
        TextFont {
            font: face.clone(),
            font_size: size,
            weight,
            ..default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForgeCatalog {
    #[serde(default)]
    pub cards: HashMap<String, ForgeChain>,
    #[serde(default)]
    pub auras: HashMap<String, ForgeChain>,
}

/// Shared fonts, palettes, and Portrait Forge recipes for rendering cards identically across
/// the 3×3 Tabletop, Portrait Forge, and CLI tools.
#[derive(Resource)]
pub struct CardArtEngine {
    pub palettes: PaletteFile,
    pub forge_catalog: ForgeCatalog,
    pub ui_tokens: UiTokens,
    bold_bytes: Vec<u8>,
    reg_bytes: Vec<u8>,
    sym_bytes: Vec<u8>,
    thumbnails: HashMap<String, Handle<Image>>,
    assets_root: PathBuf,
    pub reload_generation: u64,
}

fn find_assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/palettes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

impl CardArtEngine {
    pub fn load_default() -> Self {
        let root = find_assets_root();
        let pal_path = root.join("cards/palettes.json");
        let forge_path = root.join("cards/forge_recipes.json");
        let tokens_path = root.join("ui_tokens.json");
        let palettes: PaletteFile = serde_json::from_str(
            &std::fs::read_to_string(&pal_path).expect("read assets/cards/palettes.json"),
        )
        .expect("parse assets/cards/palettes.json");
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
            forge_catalog,
            ui_tokens,
            bold_bytes,
            reg_bytes,
            sym_bytes,
            thumbnails: HashMap::new(),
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
        self.forge_catalog.cards.len()
    }

    pub fn forge_chain_for(&self, recipe_id: &str) -> Option<ForgeChain> {
        self.forge_catalog.cards.get(recipe_id).cloned()
    }

    pub fn set_forge_chain_live(&mut self, recipe_id: &str, chain: ForgeChain) {
        self.thumbnails.clear();
        self.forge_catalog
            .cards
            .insert(recipe_id.to_string(), chain);
        self.reload_generation += 1;
    }

    pub fn save_forge_chain(
        &mut self,
        recipe_id: &str,
        chain: ForgeChain,
    ) -> Result<PathBuf, String> {
        self.thumbnails.clear();
        self.forge_catalog
            .cards
            .insert(recipe_id.to_string(), chain);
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

    /// Bakes zero-stat preview chrome for Portrait Forge (`forge_ui.rs`).
    pub fn bake_preview_chrome(&self, def: &GridCardDef) -> CachedUnitChrome {
        let spec = build_grid_card_spec(def, 1, false, false);
        let fonts = self.fonts();
        bake_grid_chrome_cached(&spec, &self.palettes, &fonts, 0.0)
    }

    fn portrait(&self, def: &GridCardDef) -> Vec<u8> {
        // Neither the Forge recipe nor the sigil is graded by copy count.
        let recipes = &self.forge_catalog.cards;
        if let Some(chain) = def
            .portrait_recipe
            .as_deref()
            .and_then(|key| recipes.get(key))
            .or_else(|| recipes.get(&def.id))
        {
            return self
                .make_forge_session(chain)
                .render_tilted_rgba(chain, [0., 0.], 0.)
                .0
                .to_vec();
        }
        render_sigil_plate(
            def.color.id(),
            false,
            def.id.len() as f32 * 1.37,
            &self.palettes,
        )
    }

    /// Cached 96px square center crop for revealed Battle Log entries.
    #[allow(dead_code)] // Called by the following Battle Log slice.
    pub fn portrait_thumbnail(
        &mut self,
        images: &mut Assets<Image>,
        def: &GridCardDef,
    ) -> Handle<Image> {
        if let Some(image) = self.thumbnails.get(&def.id) {
            return image.clone();
        }
        let plate = self.portrait(def);
        let mut crop = Vec::with_capacity(FORGE_H * FORGE_H * 4);
        let left = (FORGE_W - FORGE_H) / 2 * 4;
        for row in plate.chunks_exact(FORGE_W * 4) {
            crop.extend_from_slice(&row[left..left + FORGE_H * 4]);
        }
        let image = images.add(Image::new(
            Extent3d {
                width: 96,
                height: 96,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            downscale_rgba(&crop, FORGE_H, FORGE_H, 96, 96),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
        self.thumbnails.insert(def.id.clone(), image.clone());
        image
    }

    pub fn fonts(&self) -> FontPack<'_> {
        FontPack::from_bytes(&self.bold_bytes, &self.reg_bytes, &self.sym_bytes)
            .expect("fonts validated at load")
    }

    /// Bakes a zero-stat `640×796` 3×3 Chain Grid card face directly from [`GridCardDef`].
    /// Automatically renders Portrait Forge v2 recipes from `assets/cards/forge_recipes.json`
    /// when available, or falls back to a color-specific geometric sigil plate.
    pub fn render_grid_card_face_rgba(
        &self,
        def: &GridCardDef,
        copies: u8,
        warded: bool,
        sealed: bool,
    ) -> Vec<u8> {
        let spec = build_grid_card_spec(def, copies, warded, sealed);
        let fonts = self.fonts();
        let chrome = bake_grid_chrome_cached(&spec, &self.palettes, &fonts, 0.0);
        let mut rgba = chrome.base_rgba.clone();
        composite_unit_forge_into(&mut rgba, &chrome, &self.portrait(def))
            .expect("grid and Forge dimensions");
        rgba
    }

    pub fn spawn_grid_card_face(
        &self,
        images: &mut Assets<Image>,
        def: &GridCardDef,
        copies: u8,
        warded: bool,
        sealed: bool,
    ) -> Handle<Image> {
        let rgba = self.render_grid_card_face_rgba(def, copies, warded, sealed);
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

    /// Procedural `640×796` colored risograph card back showing **ONLY** color border/sigil plus
    /// optional `Ward` halo or `Sealed` chains — zero name, art, level, Golden foil, or text.
    pub fn spawn_grid_card_back(
        &self,
        images: &mut Assets<Image>,
        color: GridColor,
        warded: bool,
        sealed: bool,
    ) -> Handle<Image> {
        let fonts = self.fonts();
        let rgba = render_grid_card_back(color.id(), warded, sealed, &self.palettes, &fonts);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_cards::GridCatalog;

    #[test]
    fn golden_uses_upgraded_copy_and_identical_forge_or_sigil_pixels() {
        let engine = CardArtEngine::load_default();
        let catalog = GridCatalog::starter();
        for forged in [true, false] {
            let def = catalog
                .cards
                .iter()
                .find(|def| {
                    def.portrait_recipe.is_some() == forged
                        && (forged || !engine.forge_catalog.cards.contains_key(&def.id))
                })
                .unwrap();
            let base = engine.render_grid_card_face_rgba(def, 1, false, false);
            let gold = engine.render_grid_card_face_rgba(def, 3, false, false);
            for y in 110..380 {
                let row = (y * W + 90) * 4..(y * W + 550) * 4;
                assert_eq!(base[row.clone()], gold[row], "portrait changed at y={y}");
            }
            assert_eq!(
                build_grid_card_spec(def, 3, false, false).idea[0].t,
                def.printed_copy(true)
            );
            assert_ne!(
                &base[510 * W * 4..600 * W * 4],
                &gold[510 * W * 4..600 * W * 4]
            );
        }
    }

    #[test]
    fn thumbnails_reuse_handles_until_a_forge_edit() {
        let mut engine = CardArtEngine::load_default();
        let catalog = GridCatalog::starter();
        let def = catalog
            .cards
            .iter()
            .find(|def| def.portrait_recipe.is_some())
            .unwrap();
        let mut images = Assets::default();
        let thumb = engine.portrait_thumbnail(&mut images, def);
        assert_eq!(images.get(&thumb).unwrap().size(), UVec2::splat(96));
        assert_eq!(thumb, engine.portrait_thumbnail(&mut images, def));
        let key = def.portrait_recipe.as_deref().unwrap();
        engine.set_forge_chain_live(key, engine.forge_chain_for(key).unwrap());
        assert_ne!(thumb, engine.portrait_thumbnail(&mut images, def));
    }
}
