use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use arena_card_render::aura::{CachedAuraChrome, bake_aura_chrome_cached};
use arena_card_render::badges::{H, W};
use arena_card_render::forge::{ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession};
use arena_card_render::frame::{
    CachedUnitChrome, bake_unit_chrome_cached, composite_unit_forge_into,
    composite_unit_recipe_into,
};
use arena_card_render::recipe::{PortraitRecipe, lint_recipe};
use arena_card_render::schema::{AuraCardSpec, PaletteFile, PortraitScene, RichRun, UnitCardSpec};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

use crate::{
    cards::{AuraDef, AuraKind, CardDef},
    rich_text::{self, Style},
};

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
#[derive(Debug, Clone)]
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

fn to_rich_runs(def: &CardDef, awoken: bool, copied: Option<&CopiedIdea>) -> Vec<RichRun> {
    let source = copied.map_or_else(|| def.idea_text_for(awoken), |c| c.text.as_str());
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
    awoken: bool,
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
    let name = if awoken {
        format!("★ {}", def.name)
    } else {
        def.name.to_string()
    };
    let mut idea = to_rich_runs(def, awoken, copied);
    if awoken && copied.is_none() {
        idea.push(RichRun {
            t: format!("\n★ AWOKEN · {}★ tier cost", def.tier.num()),
            style: "power".to_string(),
            color: Some("gold".to_string()),
        });
    }
    UnitCardSpec {
        id: def.recipe_id.to_string(),
        name,
        color: def.primary.id().to_string(),
        secondary: def.secondary.map(|c| c.id().to_string()),
        lineage,
        tier: def.tier.roman().to_string(),
        pwr: pwr.clamp(0, 99) as u8,
        hp: hp.clamp(0, 99) as u8,
        pwr_buffed: pwr_buffed || awoken,
        author: Some(def.author.to_string()),
        portrait: def.recipe_id.to_string(),
        seed_offset: def.paper_seed,
        default_seam: 0,
        seam_angle_deg,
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
        if let Some(rel) = chain.subject.bg_plate_path.as_deref() {
            let p = self.assets_root.join(rel);
            if let Ok(bytes) = std::fs::read(&p)
                && let Ok(bg) = ForgeReliefPlate::from_png_bytes(&bytes)
            {
                session.set_bg_plate(bg);
            }
        }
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

    pub fn has_asset_file(&self, rel: &str) -> bool {
        self.assets_root.join(rel).is_file()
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
        let spec = build_unit_spec(def, def.pwr as i32, def.hp as i32, false, false, None);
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
        // Real 3D diorama parallax + dynamic Lamp Orb sheen on card hover/inspect tilt.
        // Quantized cleanly so resting cards hit the cached 3D SurfaceBuf at ~1ms.
        let mut chain = base.clone();
        let (yaw_gain, pitch_gain) = if base.subject.scene_plate || base.subject.fg_cutout {
            (26.0, 18.0)
        } else if base.subject.mesh_path.is_some() {
            (32.0, 20.0)
        } else {
            (18.0, 13.0)
        };
        let ty = (tilt[0] * yaw_gain).clamp(-30.0, 30.0);
        let tp = (tilt[1] * pitch_gain).clamp(-22.0, 22.0);
        if ty.abs() > 0.20 || tp.abs() > 0.20 {
            chain.subject.yaw += (ty * 2.0).round() * 0.5;
            chain.subject.pitch += (tp * 2.0).round() * 0.5;
            // Sweep Lamp Orb subtly with card tilt so rim & relief speculars glide across 3D depth
            chain.light.lx = (chain.light.lx + tilt[0] * 0.36).clamp(-1.05, 1.05);
            chain.light.ly = (chain.light.ly - tilt[1] * 0.28).clamp(-1.05, 1.05);
        }
        let _ = time_s;
        session.render_rgba(&chain, 0.0).0.to_vec()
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
        let recipe = self.recipe_for(def.recipe_id);
        let spec = build_unit_spec(def, pwr, hp, pwr_buffed, awoken, copied);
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
        let forge_chain = self.forge_chain_for(def.recipe_id);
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
        face.recipe = self.recipe_for(def.recipe_id);
        face.forge_chain = self.forge_chain_for(def.recipe_id);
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
        face.spec = build_unit_spec(def, pwr, hp, pwr_buffed, awoken, copied);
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
