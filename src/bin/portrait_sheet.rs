//! Headless Portrait Forge Contact-Sheet & Variant Explorer CLI.
//!
//! Renders real `640×896` Arena of Ideas cards bit-identically via `arena_card_render`
//! (no Bevy window required) for fast side-by-side art direction and tabletop readability checks.
//!
//! Usage:
//!   # Render a 6-variant Forge exploration sheet for one card from a 2.5D relief plate or .glb:
//!   cargo run --bin portrait_sheet -- --card knight --plate assets/plates/knight.png --out /tmp/knight_sheet.png
//!   cargo run --bin portrait_sheet -- --card reaper --out /tmp/reaper_sheet.png
//!
//!   # Render a color family or full roster contact sheet (top: half-res 320x448, bottom: real tabletop 224x314):
//!   cargo run --bin portrait_sheet -- --filter gold --out /tmp/gold_sheet.png
//!   cargo run --bin portrait_sheet -- --filter all --out /tmp/all_sheet.png

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use arena_card_render::aura::{
    bake_aura_chrome_cached, composite_aura_forge_into, composite_aura_recipe,
};
use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{
    ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession, PrintMode, color_starter_chain,
};
use arena_card_render::frame::{
    bake_unit_chrome_cached, composite_unit_forge_into, composite_unit_recipe_into,
};
use arena_card_render::recipe::PortraitRecipe;
use arena_card_render::schema::{AuraCardSpec, PaletteFile, PortraitScene, RichRun, UnitCardSpec};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use serde::Deserialize;

use arena_of_ideas::cards::{
    AURAS, AuraDef, AuraKind, CardColor, CardDef, TOKENS, starter_cards, token_card,
};
use arena_of_ideas::rich_text::{self, Style};

#[derive(Debug, Default, Deserialize)]
struct RecipeCatalog {
    #[serde(default)]
    cards: HashMap<String, PortraitRecipe>,
    #[serde(default)]
    auras: HashMap<String, PortraitRecipe>,
}

#[derive(Debug, Default, Deserialize)]
struct ForgeCatalog {
    #[serde(default)]
    cards: HashMap<String, ForgeChain>,
    #[serde(default)]
    auras: HashMap<String, ForgeChain>,
}

fn assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/palettes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn to_rich_runs(def: &CardDef) -> Vec<RichRun> {
    let parsed = rich_text::parse(def.idea_text);
    let mut out = Vec::with_capacity(parsed.len());
    for r in parsed {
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
        out.push(RichRun {
            t,
            style: style.into(),
            color: Some(def.primary.id().into()),
        });
    }
    out
}

fn build_spec(def: &CardDef) -> UnitCardSpec {
    let lineage = def.lineage.and_then(|s| {
        let mut it = s.split(" × ");
        Some([it.next()?.to_string(), it.next()?.to_string()])
    });
    UnitCardSpec {
        id: def.recipe_id.into(),
        name: def.name.into(),
        color: def.primary.id().into(),
        secondary: def.secondary.map(|c| c.id().into()),
        lineage,
        tier: def.tier.roman().into(),
        pwr: def.pwr,
        hp: def.hp,
        pwr_buffed: false,
        author: Some(def.author.into()),
        portrait: def.recipe_id.into(),
        seed_offset: def.paper_seed,
        default_seam: 0,
        seam_angle_deg: def.seam_angle_deg.or_else(|| def.secondary.map(|_| 0.0)),
        rarity: Default::default(),
        is_true: false,
        is_golden: false,
        fusion_crest_ready: None,
        fusion_target: None,
        footer_label: None,
        mark: None,
        print_seed: 0,
        legendary_note: None,
        idea: to_rich_runs(def),
    }
}

fn dummy_scene() -> PortraitScene {
    PortraitScene {
        camera: Default::default(),
        composition: Default::default(),
        fill: 0.70,
        wire_primary: false,
        parts: Vec::new(),
        effects: Vec::new(),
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
    let recipes: RecipeCatalog = serde_json::from_str(
        &std::fs::read_to_string(root.join("cards/recipes.json")).expect("read recipes.json"),
    )
    .expect("parse recipes.json");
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

    let mut all_cards = starter_cards();
    let token_start = all_cards.len();
    all_cards.extend(TOKENS.map(token_card));

    // MODE 1: Single-card 6-print-mode variant explorer (top row 320x448, bottom row real tabletop 224x314)
    if let Some(card_id) = single_card {
        let def = all_cards
            .iter()
            .find(|c| c.recipe_id == card_id || c.name.to_lowercase() == card_id)
            .unwrap_or_else(|| panic!("unknown card '{card_id}'"));
        let spec = build_spec(def);
        let chrome = bake_unit_chrome_cached(
            &spec,
            &dummy_scene(),
            &palettes,
            &fonts,
            None,
            spec.seed_offset,
        );
        let base = forge_cat
            .cards
            .get(def.recipe_id)
            .cloned()
            .unwrap_or_else(|| {
                color_starter_chain(
                    def.primary.id(),
                    def.secondary.map(|s| s.id()),
                    spec.seam_angle_deg,
                )
            });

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
        let (tbl_w, tbl_h) = (224usize, 314usize);
        let pad = 18usize;
        let cols = variants.len();
        let sheet_w = cols * big_w + (cols + 1) * pad;
        let sheet_h = pad + big_h + pad + tbl_h + pad;
        let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
        // Warm dark walnut backdrop matching tabletop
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
            "Saved {} ({}×{}, 6 variants + 224×314 tabletop row)",
            out_path.display(),
            sheet_w,
            sheet_h
        );
        return;
    }

    // MODE 2: Color family or full roster contact sheet (at real tabletop 224x314 scale)
    let selected_units: Vec<&CardDef> = all_cards
        .iter()
        .enumerate()
        .filter(|(idx, c)| match filter.as_str() {
            "all" => true,
            "solar" | "gold" => {
                *idx < token_start && c.secondary.is_none() && c.primary == CardColor::Solar
            }
            "crimson" => {
                *idx < token_start && c.secondary.is_none() && c.primary == CardColor::Crimson
            }
            "cobalt" => {
                *idx < token_start && c.secondary.is_none() && c.primary == CardColor::Cobalt
            }
            "emerald" => {
                *idx < token_start && c.secondary.is_none() && c.primary == CardColor::Emerald
            }
            "violet" => {
                *idx < token_start && c.secondary.is_none() && c.primary == CardColor::Violet
            }
            "fusions" => *idx < token_start && c.secondary.is_some(),
            "tokens" => *idx >= token_start,
            "auras" => false,
            _ => true,
        })
        .map(|(_, c)| c)
        .collect();

    let selected_auras: Vec<&AuraDef> = AURAS
        .iter()
        .filter(|a| match filter.as_str() {
            "all" | "auras" => true,
            "solar" | "gold" => a.color == CardColor::Solar,
            "crimson" => a.color == CardColor::Crimson,
            "cobalt" => a.color == CardColor::Cobalt,
            "emerald" => a.color == CardColor::Emerald,
            "violet" => a.color == CardColor::Violet,
            _ => false,
        })
        .collect();

    let total = selected_units.len() + selected_auras.len();
    let cols = if total <= 6 { total.max(1) } else { 5 };
    let rows = total.div_ceil(cols);
    let (cw, ch, pad) = (224usize, 314usize, 16usize);
    let sheet_w = cols * cw + (cols + 1) * pad;
    let sheet_h = rows * ch + (rows + 1) * pad;
    let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
    for px in sheet.chunks_exact_mut(4) {
        px.copy_from_slice(&[20, 17, 15, 255]);
    }

    let mut slot = 0usize;
    for def in &selected_units {
        let spec = build_spec(def);
        let chrome = bake_unit_chrome_cached(
            &spec,
            &dummy_scene(),
            &palettes,
            &fonts,
            None,
            spec.seed_offset,
        );
        let mut card_rgba = chrome.base_rgba.clone();
        if let Some(chain) = forge_cat.cards.get(def.recipe_id) {
            let mut session = load_session(&tokens, &root, chain, None, None);
            let (portrait, _) = session.render_rgba(chain, 0.0);
            let _ = composite_unit_forge_into(&mut card_rgba, &chrome, portrait);
        } else if let Some(rec) = recipes.cards.get(def.recipe_id) {
            let _ = composite_unit_recipe_into(
                &mut card_rgba,
                &chrome,
                &spec,
                rec,
                &palettes,
                [0.0, 0.0],
                0.0,
            );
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
        slot += 1;
    }

    for adef in &selected_auras {
        let aid = adef.name.to_lowercase();
        let (glyph, scope, badge, subline) = match adef.kind {
            AuraKind::Lane => ("◈", "LANE AURA", "×2", "USES 1 CHARGE · STACKS"),
            AuraKind::Team => ("✦", "TEAM AURA", "✦", "TEAM-WIDE"),
        };
        let idea = rich_text::parse(adef.text)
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
                color: Some(adef.color.id().to_string()),
            })
            .collect();
        let spec = AuraCardSpec {
            id: aid.clone(),
            name: adef.name.to_uppercase(),
            glyph: glyph.into(),
            scope: scope.into(),
            badge: badge.into(),
            color: adef.color.id().into(),
            portrait: aid.clone(),
            seed_offset: 0.0,
            subline: Some(subline.into()),
            idea,
        };
        let achrome = bake_aura_chrome_cached(&spec, &palettes, &fonts, 0.0);
        let mut card_rgba = achrome.base_rgba.clone();
        if let Some(chain) = forge_cat.auras.get(&aid) {
            let mut session = load_session(&tokens, &root, chain, None, None);
            let (portrait, _) = session.render_rgba(chain, 0.0);
            let _ = composite_aura_forge_into(&mut card_rgba, &achrome, portrait);
        } else if let Some(rec) = recipes.auras.get(&aid)
            && let Ok(baked) = composite_aura_recipe(&achrome, &spec, rec, &palettes, [0.0, 0.0], 0.0)
        {
            card_rgba = baked;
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
        slot += 1;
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
