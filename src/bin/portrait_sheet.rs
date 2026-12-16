//! Headless Portrait Forge Contact-Sheet & Variant Explorer CLI (`makscee/games#53`).
//!
//! Renders real zero-stat `640×896` 3×3 Chain Grid cards bit-identically via `arena_card_render`
//! (reusing Portrait Forge v2 recipes or geometric sigil fallback plates) and colored card backs.
//!
//! Usage:
//!   cargo run --bin portrait_sheet -- --card sun_idol --out /tmp/sun_idol_sheet.png
//!   cargo run --bin portrait_sheet -- --filter all --out /tmp/all_sheet.png
//!   cargo run --bin portrait_sheet -- --filter backs --out /tmp/backs_sheet.png

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{
    ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession, PrintMode, color_starter_chain,
};
use arena_card_render::frame::composite_unit_forge_into;
use arena_card_render::grid::{
    GridCardSpec, bake_grid_chrome_cached, render_grid_card_back, render_sigil_plate,
};
use arena_card_render::schema::{PaletteFile, RichRun};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use serde::Deserialize;

use arena_print_tools::grid_cards::{GridCardDef, GridCatalog, GridColor};

#[derive(Debug, Default, Deserialize)]
struct ForgeCatalog {
    #[serde(default)]
    cards: HashMap<String, ForgeChain>,
}

fn assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/palettes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn build_spec(def: &GridCardDef, golden: bool) -> GridCardSpec {
    let copies = if golden { 3 } else { 1 };
    GridCardSpec {
        id: def.id.clone(),
        name: def.name.clone(),
        color: def.color.id().into(),
        tier: if def.is_token {
            "T".into()
        } else {
            def.tier.roman().into()
        },
        copies,
        golden,
        warded: false,
        sealed: false,
        is_shop_card: def.is_shop_card,
        seed_offset: (def.id.len() as f32) * 1.37,
        print_seed: def
            .id
            .bytes()
            .fold(17u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64)),
        author: Some("3×3 Chain Grid".into()),
        idea: vec![RichRun {
            t: def.printed_copy(golden).into(),
            style: "plain".into(),
            color: Some(def.color.id().into()),
        }],
    }
}

fn resize_rgba_box(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut out = vec![0u8; dw * dh * 4];
    let rx = sw as f32 / dw as f32;
    let ry = sh as f32 / dh as f32;
    for y in 0..dh {
        let y0 = (y as f32 * ry).floor() as usize;
        let y1 = (((y + 1) as f32 * ry).ceil() as usize).clamp(y0 + 1, sh);
        for x in 0..dw {
            let x0 = (x as f32 * rx).floor() as usize;
            let x1 = (((x + 1) as f32 * rx).ceil() as usize).clamp(x0 + 1, sw);
            let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let o = (sy * sw + sx) * 4;
                    r += src[o] as u32;
                    g += src[o + 1] as u32;
                    b += src[o + 2] as u32;
                    a += src[o + 3] as u32;
                    n += 1;
                }
            }
            let n = n.max(1);
            let o = (y * dw + x) * 4;
            out[o] = (r / n) as u8;
            out[o + 1] = (g / n) as u8;
            out[o + 2] = (b / n) as u8;
            out[o + 3] = (a / n) as u8;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn blit_rgba(
    dst: &mut [u8],
    dw: usize,
    dh: usize,
    src: &[u8],
    sw: usize,
    sh: usize,
    ox: usize,
    oy: usize,
) {
    for y in 0..sh {
        let dy = oy + y;
        if dy >= dh {
            break;
        }
        for x in 0..sw {
            let dx = ox + x;
            if dx >= dw {
                break;
            }
            let so = (y * sw + x) * 4;
            let a = src[so + 3] as f32 / 255.0;
            if a <= 0.001 {
                continue;
            }
            let doff = (dy * dw + dx) * 4;
            for c in 0..3 {
                dst[doff + c] =
                    (src[so + c] as f32 * a + dst[doff + c] as f32 * (1.0 - a)).round() as u8;
            }
            dst[doff + 3] = 255;
        }
    }
}

fn write_png(path: &Path, w: usize, h: usize, rgba: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create output dir");
    }
    let file = std::fs::File::create(path).expect("create output PNG");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("write PNG header")
        .write_image_data(rgba)
        .expect("write PNG data");
}

fn load_session(
    tokens: &UiTokens,
    root: &Path,
    chain: &ForgeChain,
    plate_override: Option<&Path>,
    mesh_override: Option<&Path>,
) -> ForgeSession {
    let mut session = ForgeSession::new(tokens.clone());
    if let Some(mp) = mesh_override {
        let bytes = std::fs::read(mp).unwrap_or_else(|e| panic!("read mesh {}: {e}", mp.display()));
        let mesh = ForgeMesh::from_glb_bytes(&bytes).expect("parse override GLB");
        session.set_custom_mesh(mesh);
        return session;
    }
    if let Some(pp) = plate_override {
        let bytes =
            std::fs::read(pp).unwrap_or_else(|e| panic!("read plate {}: {e}", pp.display()));
        let plate = ForgeReliefPlate::from_png_bytes(&bytes).expect("parse override plate PNG");
        session.set_relief_plate(plate);
        return session;
    }
    if let Some(rel) = chain.subject.mesh_path.as_deref()
        && let Ok(bytes) = std::fs::read(root.join(rel))
        && let Ok(mesh) = ForgeMesh::from_glb_bytes(&bytes)
    {
        session.set_custom_mesh(mesh);
        return session;
    }
    if let Some(rel) = chain.subject.plate_path.as_deref()
        && let Ok(bytes) = std::fs::read(root.join(rel))
        && let Ok(plate) = ForgeReliefPlate::from_png_bytes(&bytes)
    {
        session.set_relief_plate(plate);
    }
    session
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut filter = String::from("all");
    let mut single_card: Option<String> = None;
    let mut plate_override: Option<PathBuf> = None;
    let mut mesh_override: Option<PathBuf> = None;
    let mut golden = false;
    let mut out_path = PathBuf::from("portrait_sheet.png");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--filter" if i + 1 < args.len() => {
                filter = args[i + 1].to_lowercase();
                i += 2;
            }
            "--card" if i + 1 < args.len() => {
                single_card = Some(args[i + 1].to_lowercase());
                i += 2;
            }
            "--plate" if i + 1 < args.len() => {
                plate_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--mesh" if i + 1 < args.len() => {
                mesh_override = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--golden" => {
                golden = true;
                i += 1;
            }
            "--out" if i + 1 < args.len() => {
                out_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            _ => i += 1,
        }
    }

    let root = assets_root();
    let palettes: PaletteFile = serde_json::from_str(
        &std::fs::read_to_string(root.join("cards/palettes.json")).expect("read palettes.json"),
    )
    .expect("parse palettes.json");
    let forge_cat: ForgeCatalog = std::fs::read_to_string(root.join("cards/forge_recipes.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let tokens: UiTokens = std::fs::read_to_string(root.join("ui_tokens.json"))
        .ok()
        .and_then(|s| UiTokens::from_json(&s).ok())
        .unwrap_or_else(UiTokens::load_default);
    let bold = std::fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("read bold font");
    let reg = std::fs::read(root.join("fonts/PTSerif-Regular.ttf")).expect("read reg font");
    let sym = std::fs::read(root.join("fonts/DejaVuSans-Bold.ttf")).expect("read sym font");
    let fonts = FontPack::from_bytes(&bold, &reg, &sym).expect("load fonts");

    let catalog = GridCatalog::starter();

    // MODE 1: Single-card 6-print-mode variant explorer (top row 320x448, bottom row 198x278 Grid)
    if let Some(card_id) = single_card {
        let def = catalog
            .cards
            .iter()
            .find(|c| {
                c.id == card_id
                    || c.name.to_lowercase() == card_id
                    || c.portrait_recipe.as_deref() == Some(card_id.as_str())
            })
            .unwrap_or_else(|| panic!("unknown grid card '{card_id}'"));
        let spec = build_spec(def, golden);
        let chrome = bake_grid_chrome_cached(&spec, &palettes, &fonts, 0.0);
        let recipe_key = def.portrait_recipe.as_deref().unwrap_or(def.id.as_str());
        let base = forge_cat
            .cards
            .get(recipe_key)
            .cloned()
            .unwrap_or_else(|| color_starter_chain(def.color.id(), None, None));

        let variants: Vec<(&str, PrintMode)> = vec![
            ("Mezzotint", PrintMode::Mezzotint),
            ("1-Bit Dither", PrintMode::Dither),
            ("Stipple", PrintMode::Stipple),
            ("Halftone", PrintMode::Halftone),
            ("Contour", PrintMode::Contour),
            ("Filaments", PrintMode::Filaments),
        ];

        let mut session = load_session(
            &tokens,
            &root,
            &base,
            plate_override.as_deref(),
            mesh_override.as_deref(),
        );
        let (big_w, big_h) = (320usize, 448usize);
        let (tbl_w, tbl_h) = (198usize, 278usize);
        let pad = 18usize;
        let cols = variants.len();
        let sheet_w = cols * big_w + (cols + 1) * pad;
        let sheet_h = pad + big_h + pad + tbl_h + pad;
        let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
        for px in sheet.chunks_exact_mut(4) {
            px.copy_from_slice(&[20, 17, 15, 255]);
        }

        for (idx, (label, mode)) in variants.iter().enumerate() {
            let mut chain = base.clone();
            chain.print.mode = *mode;
            let (portrait, _) = session.render_rgba(&chain, 0.0);
            let mut card_rgba = chrome.base_rgba.clone();
            let _ = composite_unit_forge_into(&mut card_rgba, &chrome, portrait);

            let big = resize_rgba_box(&card_rgba, CARD_W, CARD_H, big_w, big_h);
            let tbl = resize_rgba_box(&card_rgba, CARD_W, CARD_H, tbl_w, tbl_h);

            let x_big = pad + idx * (big_w + pad);
            let x_tbl = x_big + (big_w - tbl_w) / 2;
            blit_rgba(&mut sheet, sheet_w, sheet_h, &big, big_w, big_h, x_big, pad);
            blit_rgba(
                &mut sheet,
                sheet_w,
                sheet_h,
                &tbl,
                tbl_w,
                tbl_h,
                x_tbl,
                pad + big_h + pad,
            );
            println!("  [{}/{}] {} — {label}", idx + 1, cols, def.name);
        }
        write_png(&out_path, sheet_w, sheet_h, &sheet);
        println!(
            "Saved {} ({}×{}, 6 variants + 198×278 tabletop row)",
            out_path.display(),
            sheet_w,
            sheet_h
        );
        return;
    }

    // MODE 2: Colored Risograph Card Backs sheet (5 colors × Normal / Ward / Sealed / Ward+Sealed)
    if filter == "backs" {
        let colors = [
            GridColor::Solar,
            GridColor::Crimson,
            GridColor::Cobalt,
            GridColor::Emerald,
            GridColor::Violet,
        ];
        let states = [(false, false), (true, false), (false, true), (true, true)];
        let (cw, ch, pad) = (198usize, 278usize, 16usize);
        let cols = colors.len();
        let rows = states.len();
        let sheet_w = cols * cw + (cols + 1) * pad;
        let sheet_h = rows * ch + (rows + 1) * pad;
        let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
        for px in sheet.chunks_exact_mut(4) {
            px.copy_from_slice(&[20, 17, 15, 255]);
        }
        for (r, &(warded, sealed)) in states.iter().enumerate() {
            for (c, &col) in colors.iter().enumerate() {
                let back = render_grid_card_back(col.id(), warded, sealed, &palettes, &fonts);
                let small = resize_rgba_box(&back, CARD_W, CARD_H, cw, ch);
                blit_rgba(
                    &mut sheet,
                    sheet_w,
                    sheet_h,
                    &small,
                    cw,
                    ch,
                    pad + c * (cw + pad),
                    pad + r * (ch + pad),
                );
            }
        }
        write_png(&out_path, sheet_w, sheet_h, &sheet);
        println!(
            "Saved {} (20 colored backs, {}×{})",
            out_path.display(),
            sheet_w,
            sheet_h
        );
        return;
    }

    // MODE 3: Color family or full 28-card roster contact sheet (at real 198×278 Grid scale)
    let selected: Vec<&GridCardDef> = catalog
        .cards
        .iter()
        .filter(|c| match filter.as_str() {
            "all" => true,
            "solar" | "gold" => !c.is_token && c.color == GridColor::Solar,
            "crimson" => !c.is_token && c.color == GridColor::Crimson,
            "cobalt" => !c.is_token && c.color == GridColor::Cobalt,
            "emerald" => !c.is_token && c.color == GridColor::Emerald,
            "violet" => !c.is_token && c.color == GridColor::Violet,
            "tokens" => c.is_token,
            "sigils" => c.portrait_recipe.is_none(),
            _ => true,
        })
        .collect();

    let total = selected.len();
    let cols = if total <= 6 { total.max(1) } else { 5 };
    let rows = total.div_ceil(cols);
    let (cw, ch, pad) = (198usize, 278usize, 16usize);
    let sheet_w = cols * cw + (cols + 1) * pad;
    let sheet_h = rows * ch + (rows + 1) * pad;
    let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
    for px in sheet.chunks_exact_mut(4) {
        px.copy_from_slice(&[20, 17, 15, 255]);
    }

    for (slot, def) in selected.iter().enumerate() {
        let spec = build_spec(def, golden);
        let chrome = bake_grid_chrome_cached(&spec, &palettes, &fonts, 0.0);
        let mut card_rgba = chrome.base_rgba.clone();
        let recipe_key = def.portrait_recipe.as_deref().or(Some(def.id.as_str()));
        if let Some(chain) = recipe_key.and_then(|k| forge_cat.cards.get(k)) {
            let mut session = load_session(&tokens, &root, chain, None, None);
            let (portrait, _) = session.render_rgba(chain, 0.0);
            let _ = composite_unit_forge_into(&mut card_rgba, &chrome, portrait);
        } else {
            let plate = render_sigil_plate(def.color.id(), golden, spec.seed_offset, &palettes);
            let _ = composite_unit_forge_into(&mut card_rgba, &chrome, &plate);
        }
        let small = resize_rgba_box(&card_rgba, CARD_W, CARD_H, cw, ch);
        let r = slot / cols;
        let c = slot % cols;
        blit_rgba(
            &mut sheet,
            sheet_w,
            sheet_h,
            &small,
            cw,
            ch,
            pad + c * (cw + pad),
            pad + r * (ch + pad),
        );
    }

    write_png(&out_path, sheet_w, sheet_h, &sheet);
    println!(
        "Saved {} ({} cards, {}×{} tabletop contact sheet)",
        out_path.display(),
        total,
        sheet_w,
        sheet_h
    );
}
