pub mod aura;
pub mod badges;
pub mod bevy_bridge;
pub mod deform;
pub mod forge;
pub mod frame;
pub mod mesh;
pub mod portrait;
pub mod portrait_v2;
pub mod recipe;
pub mod schema;
pub mod seam;
pub mod surface;
pub mod text;
pub mod theme;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Cached unit card handle in WASM: bakes static chrome ONCE, then updates ONLY the 516x332
/// portrait layer on tilt/hover (< 15ms per frame in browser!).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmCachedUnitCard {
    cached: frame::CachedUnitChrome,
    card: schema::UnitCardSpec,
    scene: schema::PortraitScene,
    pal: schema::PaletteFile,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmCachedUnitCard {
    #[wasm_bindgen(constructor)]
    pub fn new(
        card_json: &str,
        portrait_json: &str,
        palette_json: &str,
        bold_font: &[u8],
        regular_font: &[u8],
        symbols_font: &[u8],
        seam_mode: i32,
        seed: f32,
    ) -> Result<WasmCachedUnitCard, JsValue> {
        let card: schema::UnitCardSpec = serde_json::from_str(card_json)
            .map_err(|e| JsValue::from_str(&format!("card_json: {e}")))?;
        let scene: schema::PortraitScene = serde_json::from_str(portrait_json)
            .map_err(|e| JsValue::from_str(&format!("portrait_json: {e}")))?;
        if let Err(errs) = schema::lint_scene(&scene) {
            return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
        }
        let pal: schema::PaletteFile = serde_json::from_str(palette_json)
            .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
        let fonts = text::FontPack::from_bytes(bold_font, regular_font, symbols_font)
            .map_err(|e| JsValue::from_str(&e))?;
        let sm = if seam_mode < 0 { None } else { Some(seam_mode as u8) };
        let cached = frame::bake_unit_chrome_cached(&card, &scene, &pal, &fonts, sm, seed);
        Ok(WasmCachedUnitCard { cached, card, scene, pal })
    }

    pub fn render_frame(&self, tilt_x: f32, tilt_y: f32, hover_energy: f32) -> Vec<u8> {
        frame::composite_unit_portrait(&self.cached, &self.card, &self.scene, &self.pal, [tilt_x, tilt_y], hover_energy).rgba
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn render_unit_wasm(
    card_json: &str,
    portrait_json: &str,
    palette_json: &str,
    bold_font: &[u8],
    regular_font: &[u8],
    symbols_font: &[u8],
    seam_mode: i32,
    seed: f32,
    tilt_x: f32,
    tilt_y: f32,
    hover_energy: f32,
) -> Result<Vec<u8>, JsValue> {
    let card: schema::UnitCardSpec = serde_json::from_str(card_json)
        .map_err(|e| JsValue::from_str(&format!("card_json: {e}")))?;
    let scene: schema::PortraitScene = serde_json::from_str(portrait_json)
        .map_err(|e| JsValue::from_str(&format!("portrait_json: {e}")))?;
    if let Err(errs) = schema::lint_scene(&scene) {
        return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
    }
    let pal: schema::PaletteFile = serde_json::from_str(palette_json)
        .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
    let fonts = text::FontPack::from_bytes(bold_font, regular_font, symbols_font)
        .map_err(|e| JsValue::from_str(&e))?;
    let sm = if seam_mode < 0 { None } else { Some(seam_mode as u8) };
    let out = frame::render_unit_card(&card, &scene, &pal, &fonts, sm, seed, [tilt_x, tilt_y], hover_energy);
    Ok(out.rgba)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn render_aura_wasm(
    aura_json: &str,
    portrait_json: &str,
    palette_json: &str,
    bold_font: &[u8],
    regular_font: &[u8],
    symbols_font: &[u8],
    seed: f32,
    tilt_x: f32,
    tilt_y: f32,
    hover_energy: f32,
) -> Result<Vec<u8>, JsValue> {
    let aura: schema::AuraCardSpec = serde_json::from_str(aura_json)
        .map_err(|e| JsValue::from_str(&format!("aura_json: {e}")))?;
    let scene: schema::PortraitScene = serde_json::from_str(portrait_json)
        .map_err(|e| JsValue::from_str(&format!("portrait_json: {e}")))?;
    if let Err(errs) = schema::lint_scene(&scene) {
        return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
    }
    let pal: schema::PaletteFile = serde_json::from_str(palette_json)
        .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
    let fonts = text::FontPack::from_bytes(bold_font, regular_font, symbols_font)
        .map_err(|e| JsValue::from_str(&e))?;
    let out = aura::render_aura_card(&aura, &scene, &pal, &fonts, seed, [tilt_x, tilt_y], hover_energy);
    Ok(out.rgba)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn lint_portrait_wasm(portrait_json: &str) -> String {
    match serde_json::from_str::<schema::PortraitScene>(portrait_json) {
        Err(e) => format!("ERR: {e}"),
        Ok(s) => match schema::lint_scene(&s) {
            Ok(()) => "OK".to_string(),
            Err(errs) => format!("ERR: {}", errs.join("; ")),
        },
    }
}

/// ============================================================================
/// 6-STAGE PORTRAIT CONSTRUCTOR WASM API (Live Interactive Browser Editor!)
/// ============================================================================

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn render_portrait_v2_wasm(
    recipe_json: &str,
    palette_json: &str,
    color_id: &str,
    w: usize,
    h: usize,
    tilt_x: f32,
    tilt_y: f32,
    max_stage: u8,
) -> Result<Vec<u8>, JsValue> {
    let rec: recipe::PortraitRecipe = serde_json::from_str(recipe_json)
        .map_err(|e| JsValue::from_str(&format!("recipe_json: {e}")))?;
    if let Err(errs) = recipe::lint_recipe(&rec) {
        return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
    }
    let pal: schema::PaletteFile = serde_json::from_str(palette_json)
        .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
    let cp = pal.colors.get(color_id)
        .ok_or_else(|| JsValue::from_str(&format!("unknown color '{color_id}'")))?;
    let rgb = portrait_v2::render_portrait_v2(&rec, w.clamp(64, 1024), h.clamp(64, 1024), cp, [tilt_x, tilt_y], max_stage);
    Ok(portrait_v2::rgb_to_rgba8(&rgb))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn render_card_v2_wasm(
    card_json: &str,
    recipe_json: &str,
    palette_json: &str,
    bold_font: &[u8],
    regular_font: &[u8],
    symbols_font: &[u8],
    tilt_x: f32,
    tilt_y: f32,
) -> Result<Vec<u8>, JsValue> {
    let card: schema::UnitCardSpec = serde_json::from_str(card_json)
        .map_err(|e| JsValue::from_str(&format!("card_json: {e}")))?;
    let rec: recipe::PortraitRecipe = serde_json::from_str(recipe_json)
        .map_err(|e| JsValue::from_str(&format!("recipe_json: {e}")))?;
    if let Err(errs) = recipe::lint_recipe(&rec) {
        return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
    }
    let pal: schema::PaletteFile = serde_json::from_str(palette_json)
        .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
    let fonts = text::FontPack::from_bytes(bold_font, regular_font, symbols_font)
        .map_err(|e| JsValue::from_str(&e))?;
    frame::render_unit_card_recipe(&card, &rec, &pal, &fonts, [tilt_x, tilt_y])
        .map_err(|e| JsValue::from_str(&e))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn lint_recipe_wasm(recipe_json: &str) -> String {
    match serde_json::from_str::<recipe::PortraitRecipe>(recipe_json) {
        Err(e) => format!("ERR: {e}"),
        Ok(r) => match recipe::lint_recipe(&r) {
            Ok(()) => "OK".to_string(),
            Err(errs) => format!("ERR: {}", errs.join("; ")),
        },
    }
}

/// ============================================================================
/// FULL CACHED INTERACTIVE BROWSER CARD STUDIO (`WasmCardStudio`)
/// Holds fonts & palettes ONCE in WASM memory, bakes Unit / Fusion / Aura chrome
/// on metadata change, and renders live animated 640x896 cards at 30-60 FPS!
/// ============================================================================

#[cfg(target_arch = "wasm32")]
enum CachedStudioCard {
    None,
    Unit(frame::CachedUnitChrome, schema::UnitCardSpec),
    Aura(aura::CachedAuraChrome, schema::AuraCardSpec),
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmCardStudio {
    pal: schema::PaletteFile,
    bold_bytes: Vec<u8>,
    reg_bytes: Vec<u8>,
    sym_bytes: Vec<u8>,
    active: CachedStudioCard,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmCardStudio {
    #[wasm_bindgen(constructor)]
    pub fn new(
        palette_json: &str,
        bold_font: &[u8],
        regular_font: &[u8],
        symbols_font: &[u8],
    ) -> Result<WasmCardStudio, JsValue> {
        let pal: schema::PaletteFile = serde_json::from_str(palette_json)
            .map_err(|e| JsValue::from_str(&format!("palette_json: {e}")))?;
        // Validate fonts once up front
        let _ = text::FontPack::from_bytes(bold_font, regular_font, symbols_font)
            .map_err(|e| JsValue::from_str(&e))?;
        Ok(WasmCardStudio {
            pal,
            bold_bytes: bold_font.to_vec(),
            reg_bytes: regular_font.to_vec(),
            sym_bytes: symbols_font.to_vec(),
            active: CachedStudioCard::None,
        })
    }

    pub fn set_unit_card(&mut self, card_json: &str, seam_mode: i32, seed: f32) -> Result<(), JsValue> {
        let angle = match seam_mode {
            1 => 28.0,
            2 => 90.0,
            _ => 0.0,
        };
        self.set_unit_card_angle(card_json, angle, 12.0, seed)
    }

    pub fn set_unit_card_angle(
        &mut self,
        card_json: &str,
        angle_deg: f32,
        jag_amp: f32,
        seed: f32,
    ) -> Result<(), JsValue> {
        let card: schema::UnitCardSpec = serde_json::from_str(card_json)
            .map_err(|e| JsValue::from_str(&format!("card_json: {e}")))?;
        if !self.pal.colors.contains_key(&card.color) {
            return Err(JsValue::from_str(&format!("unknown color '{}'", card.color)));
        }
        if let Some(c2) = card.secondary.as_deref() {
            if !c2.is_empty() && !self.pal.colors.contains_key(c2) {
                return Err(JsValue::from_str(&format!("unknown secondary color '{c2}'")));
            }
        }
        let fonts = text::FontPack::from_bytes(&self.bold_bytes, &self.reg_bytes, &self.sym_bytes)
            .map_err(|e| JsValue::from_str(&e))?;
        let dummy = schema::PortraitScene {
            camera: Default::default(),
            composition: Default::default(),
            fill: 0.70,
            wire_primary: false,
            parts: Vec::new(),
            effects: Vec::new(),
        };
        let spec = seam::FusionSplitSpec {
            angle_deg,
            jag_amp,
            step_px: 16.0,
            seed: ((seed + card.seed_offset) * 100.0) as u32,
        };
        let cached = frame::bake_unit_chrome_angle(&card, &dummy, &self.pal, &fonts, spec, seed);
        self.active = CachedStudioCard::Unit(cached, card);
        Ok(())
    }

    pub fn set_aura_card(&mut self, aura_json: &str, seed: f32) -> Result<(), JsValue> {
        let aura: schema::AuraCardSpec = serde_json::from_str(aura_json)
            .map_err(|e| JsValue::from_str(&format!("aura_json: {e}")))?;
        if !self.pal.colors.contains_key(&aura.color) {
            return Err(JsValue::from_str(&format!("unknown aura color '{}'", aura.color)));
        }
        let fonts = text::FontPack::from_bytes(&self.bold_bytes, &self.reg_bytes, &self.sym_bytes)
            .map_err(|e| JsValue::from_str(&e))?;
        let cached = aura::bake_aura_chrome_cached(&aura, &self.pal, &fonts, seed);
        self.active = CachedStudioCard::Aura(cached, aura);
        Ok(())
    }

    /// Renders ONLY the portrait and composites it into the cached 640x896 card chrome!
    pub fn render_card_frame(
        &self,
        recipe_json: &str,
        tilt_x: f32,
        tilt_y: f32,
        time_s: f32,
    ) -> Result<Vec<u8>, JsValue> {
        let rec: recipe::PortraitRecipe = serde_json::from_str(recipe_json)
            .map_err(|e| JsValue::from_str(&format!("recipe_json: {e}")))?;
        if let Err(errs) = recipe::lint_recipe(&rec) {
            return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
        }
        match &self.active {
            CachedStudioCard::None => Err(JsValue::from_str("call set_unit_card or set_aura_card first")),
            CachedStudioCard::Unit(cached, card) => {
                frame::composite_unit_recipe(cached, card, &rec, &self.pal, [tilt_x, tilt_y], time_s)
                    .map_err(|e| JsValue::from_str(&e))
            }
            CachedStudioCard::Aura(cached, aura) => {
                aura::composite_aura_recipe(cached, aura, &rec, &self.pal, [tilt_x, tilt_y], time_s)
                    .map_err(|e| JsValue::from_str(&e))
            }
        }
    }

    /// Renders any intermediate stage (1..=6) of a portrait (mono or arbitrary-angle dual-color fusion!)
    pub fn render_portrait_stage(
        &self,
        recipe_json: &str,
        color1: &str,
        color2: &str,
        seam_angle_deg: f32,
        seam_jag: f32,
        w: usize,
        h: usize,
        tilt_x: f32,
        tilt_y: f32,
        time_s: f32,
        max_stage: u8,
    ) -> Result<Vec<u8>, JsValue> {
        let rec: recipe::PortraitRecipe = serde_json::from_str(recipe_json)
            .map_err(|e| JsValue::from_str(&format!("recipe_json: {e}")))?;
        if let Err(errs) = recipe::lint_recipe(&rec) {
            return Err(JsValue::from_str(&format!("lint failed: {}", errs.join("; "))));
        }
        let cp1 = self.pal.colors.get(color1)
            .ok_or_else(|| JsValue::from_str(&format!("unknown color '{color1}'")))?;
        let cp2 = if color2.is_empty() {
            None
        } else {
            Some(self.pal.colors.get(color2).ok_or_else(|| JsValue::from_str(&format!("unknown color '{color2}'")))?)
        };
        let spec = seam::FusionSplitSpec {
            angle_deg: seam_angle_deg,
            jag_amp: seam_jag,
            step_px: 16.0,
            seed: rec.seed,
        };
        let rgb = portrait_v2::render_portrait_v2_seam(
            &rec, w.clamp(64, 1024), h.clamp(64, 1024), cp1, cp2, spec, [tilt_x, tilt_y], time_s, max_stage,
        );
        Ok(portrait_v2::rgb_to_rgba8(&rgb))
    }
}

/// ============================================================================
/// PORTRAIT FORGE v2 WASM SESSION (5 Core + Stackable Distort, 3D + World cached)
/// ============================================================================

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmForgeSession {
    session: forge::ForgeSession,
    active_chain: Option<forge::ForgeChain>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmForgeSession {
    #[wasm_bindgen(constructor)]
    pub fn new(ui_tokens_json: Option<String>) -> Result<WasmForgeSession, JsValue> {
        let tokens = match ui_tokens_json {
            Some(ref s) if !s.trim().is_empty() => theme::UiTokens::from_json(s)
                .map_err(|e| JsValue::from_str(&format!("ui_tokens_json: {e}")))?,
            _ => theme::UiTokens::load_default(),
        };
        Ok(WasmForgeSession {
            session: forge::ForgeSession::new(tokens),
            active_chain: None,
        })
    }

    pub fn portrait_width(&self) -> u32 {
        forge::FORGE_W as u32
    }

    pub fn portrait_height(&self) -> u32 {
        forge::FORGE_H as u32
    }

    pub fn set_relief_plate_png(&mut self, png_bytes: &[u8]) -> Result<(), JsValue> {
        let plate = forge::ForgeReliefPlate::from_png_bytes(png_bytes)
            .map_err(|e| JsValue::from_str(&format!("relief plate png: {e}")))?;
        self.session.set_relief_plate(plate);
        Ok(())
    }

    pub fn clear_relief_plate(&mut self) {
        self.session.clear_custom_mesh();
    }

    pub fn set_chain(&mut self, chain_json: &str) -> Result<(), JsValue> {
        let chain: forge::ForgeChain = serde_json::from_str(chain_json)
            .map_err(|e| JsValue::from_str(&format!("chain_json: {e}")))?;
        self.active_chain = Some(chain);
        Ok(())
    }

    pub fn render_tilted(&mut self, tilt_x: f32, tilt_y: f32) -> Result<Vec<u8>, JsValue> {
        let chain = self
            .active_chain
            .as_ref()
            .ok_or_else(|| JsValue::from_str("call set_chain first"))?;
        let (rgba, _stats) = self.session.render_inspect_tilted_rgba(chain, [tilt_x, tilt_y], 0.0);
        Ok(rgba.to_vec())
    }

    pub fn reaper_patches_json(&self) -> String {
        serde_json::to_string(&forge::reaper_patches()).unwrap_or_else(|_| "[]".into())
    }

    pub fn css_vars(&self, active_ramp_id: Option<String>) -> String {
        theme::UiTokens::load_default().to_css_vars(active_ramp_id.as_deref())
    }

    pub fn render_chain(&mut self, chain_json: &str, time_s: f32, inspect_normals: bool) -> Result<Vec<u8>, JsValue> {
        let chain: forge::ForgeChain = serde_json::from_str(chain_json)
            .map_err(|e| JsValue::from_str(&format!("chain_json: {e}")))?;
        if inspect_normals {
            Ok(self.session.render_normals_rgba(&chain, time_s).to_vec())
        } else {
            Ok(self.session.render_rgba(&chain, time_s).0.to_vec())
        }
    }
}
