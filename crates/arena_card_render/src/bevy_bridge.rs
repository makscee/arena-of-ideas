//! Drop-in Bevy 0.18 integration bridge (`Assets<Image>` upload & hot-reload contract).
//!
//! Because `arena_card_render` renders deterministic 640x896 `Rgba8UnormSrgb` pixels directly in
//! pure Rust, Bevy 0.18 consumes the exact same bytes via:
//! ```rust,ignore
//! let payload = BevyCardTexture::from_unit(&card, &scene, &pal, &fonts, None, 4.2, [0.0, 0.0], 0.0);
//! let image = Image::new(
//!     Extent3d { width: payload.width, height: payload.height, depth_or_array_layers: 1 },
//!     TextureDimension::D2,
//!     payload.rgba,
//!     TextureFormat::Rgba8UnormSrgb,
//!     RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
//! );
//! let handle = images.add(image);
//! ```
//! On hover/tilt, Bevy either tilts the 3D quad in `card_surface.wgsl` (0ms CPU cost!) OR calls
//! `composite_unit_portrait(&cached_chrome, ...)` to refresh ONLY the 516x332 portrait pixels
//! (< 8ms native / < 15ms WASM) and copies them into `image.data`.
//! On `AssetEvent::Modified` for `portraits.json` or `palettes.json`, re-run `bake_unit_chrome_cached`
//! + `composite_unit_portrait` and write into the existing `Assets<Image>` handle for instant hot-reload.

use crate::aura::render_aura_card;
use crate::badges::{UNIT_H as H, W};
use crate::frame::render_unit_card;
use crate::schema::{AuraCardSpec, PaletteFile, PortraitScene, UnitCardSpec};
use crate::text::FontPack;

pub struct BevyCardTexture {
    pub width: u32,
    pub height: u32,
    pub format: &'static str,
    pub rgba: Vec<u8>,
}

impl BevyCardTexture {
    #[allow(clippy::too_many_arguments)]
    pub fn from_unit(
        card: &UnitCardSpec,
        scene: &PortraitScene,
        pal: &PaletteFile,
        fonts: &FontPack,
        seam_mode: Option<u8>,
        seed: f32,
        tilt: [f32; 2],
        hover_energy: f32,
    ) -> Self {
        let out = render_unit_card(card, scene, pal, fonts, seam_mode, seed, tilt, hover_energy);
        Self { width: W as u32, height: H as u32, format: "Rgba8UnormSrgb", rgba: out.rgba }
    }

    pub fn from_aura(
        aura: &AuraCardSpec,
        scene: &PortraitScene,
        pal: &PaletteFile,
        fonts: &FontPack,
        seed: f32,
        tilt: [f32; 2],
        hover_energy: f32,
    ) -> Self {
        let out = render_aura_card(aura, scene, pal, fonts, seed, tilt, hover_energy);
        Self { width: W as u32, height: H as u32, format: "Rgba8UnormSrgb", rgba: out.rgba }
    }
}
