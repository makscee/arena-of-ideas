//! Render from the approved copy sheet without adding cards to the gameplay pool.
//! Run via scripts/portrait_gallery.py from the repository root.
use arena_card_render::{
    badges::{H, W},
    forge::{ForgeChain, ForgeReliefPlate, ForgeSession},
    frame::composite_unit_forge_into,
    grid::{GridCardSpec, bake_grid_chrome_cached, render_grid_card_back},
    schema::PaletteFile,
    text::FontPack,
};
use serde_json::Value;
use std::{fs, path::Path};

fn save(dir: &Path, name: &str, data: &[u8]) {
    let file = fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(file, W as u32, H as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header().unwrap().write_image_data(data).unwrap();
}

fn main() {
    let out = std::env::args_os().nth(1).expect("output directory");
    let dir = Path::new(&out);
    let read = |file: &str| fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let pal: PaletteFile = serde_json::from_slice(&read("assets/cards/palettes.json")).unwrap();
    let bold = read("assets/fonts/PTSerif-Bold.ttf");
    let reg = read("assets/fonts/PTSerif-Regular.ttf");
    let sym = read("assets/fonts/DejaVuSans-Bold.ttf");
    let fonts = FontPack::from_bytes(&bold, &reg, &sym).unwrap();
    let catalog: Value = serde_json::from_slice(&read("assets/cards/forge_recipes.json")).unwrap();
    let cards: Vec<GridCardSpec> =
        serde_json::from_slice(&read(dir.join("faces.json").to_str().unwrap())).unwrap();
    let mut base = Vec::new();
    let mut session = ForgeSession::default();
    for spec in cards {
        let id = &spec.id;
        let chain: ForgeChain = serde_json::from_value(catalog["cards"][id].clone()).unwrap();
        let plate = read(&format!("assets/plates/{id}.png"));
        session.set_relief_plate(ForgeReliefPlate::from_png_bytes(&plate).unwrap());
        let art = session.render_tilted_rgba(&chain, [0., 0.], 0.).0;
        let chrome = bake_grid_chrome_cached(&spec, &pal, &fonts, 0.);
        assert!(!chrome.text_overflow, "{id} overflows");
        let mut rgba = chrome.base_rgba.clone();
        composite_unit_forge_into(&mut rgba, &chrome, art).unwrap();
        let variant = if spec.golden { "golden" } else { "base" };
        save(dir, &format!("{id}-{variant}"), &rgba);
        if spec.golden {
            assert!(rgba != base, "{id} has no Golden treatment");
            // Compare actual composites below the tabs, inside the Blackletter aperture.
            for y in 110..370 {
                let row = (y * W + 80) * 4..(y * W + 560) * 4;
                assert!(
                    base[row.clone()] == rgba[row],
                    "{id} changes portrait at row {y}"
                );
            }
        } else {
            base = rgba;
        }
    }
    for color in ["solar", "crimson", "violet", "emerald", "cobalt"] {
        let back = render_grid_card_back(color, false, false, &pal, &fonts);
        save(dir, &format!("{color}-back"), &back);
    }
}
