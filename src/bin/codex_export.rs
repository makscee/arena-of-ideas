//! Static asset exporter for the Arena of Ideas 3×3 Chain Grid Web Codex (`makscee/games#53`).
//!
//! Exports every card in [`GridCatalog::starter()`] using zero-stat `640×896` card chrome
//! (`arena_card_render::grid`), reusing Portrait Forge v2 recipes from
//! `assets/cards/forge_recipes.json` and falling back to geometric color-sigil plates.
//!
//! For each card, writes:
//!   - `<out>/cards/<id>.png`        — resting Base `640×896` card face
//!   - `<out>/cards/<id>_golden.png` — Golden `640×896` card face
//!   - `<out>/masks/<id>.png`        — 1-channel `640×896` portrait aperture mask
//!   - `<out>/plates/<file>.png`     — 2.5D POM relief plate (when forged)
//!
//! Plus `<out>/codex.json` and `<out>/ui_tokens.json`.
//!
//! Usage:
//!   cargo run --bin codex_export -- --out web/codex/dist

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{
    ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession, apply_rarity_to_forge_chain,
};
use arena_card_render::frame::composite_unit_forge_into;
use arena_card_render::grid::{GridCardSpec, bake_grid_chrome_cached, render_sigil_plate};
use arena_card_render::schema::{CardRarity, PaletteFile, RichRun};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use serde::{Deserialize, Serialize};

use arena_of_ideas::grid_cards::{GridCardDef, GridCatalog};

#[derive(Debug, Default, Deserialize)]
struct ForgeCatalog {
    #[serde(default)]
    cards: HashMap<String, ForgeChain>,
}

#[derive(Debug, Serialize)]
struct CodexManifest {
    version: u32,
    card_width: usize,
    card_height: usize,
    portrait_width: usize,
    portrait_height: usize,
    total_roster: usize,
    cards: Vec<CodexEntry>,
}

#[derive(Debug, Serialize)]
struct CodexGolden {
    copy: String,
    face: String,
}

#[derive(Debug, Serialize)]
struct CodexEntry {
    id: String,
    kind: &'static str, // "card" | "token"
    name: String,
    color: String,
    tier: u8,
    tier_roman: String,
    is_shop_card: bool,
    has_forged_portrait: bool,
    base_copy: String,
    face: String,
    mask: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    plate: Option<String>,
    golden: CodexGolden,
    #[serde(skip_serializing_if = "Option::is_none")]
    chain: Option<ForgeChain>,
}

fn assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/palettes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn build_spec(def: &GridCardDef, golden: bool) -> GridCardSpec {
    GridCardSpec {
        id: def.id.clone(),
        name: def.name.clone(),
        color: def.color.id().to_string(),
        tier: if def.is_token {
            "T".to_string()
        } else {
            def.tier.roman().to_string()
        },
        copies: if golden { 3 } else { 1 },
        golden,
        warded: false,
        sealed: false,
        is_shop_card: def.is_shop_card,
        seed_offset: (def.id.len() as f32) * 1.37,
        print_seed: def
            .id
            .bytes()
            .fold(17u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64)),
        author: Some("3×3 Chain Grid".to_string()),
        idea: vec![RichRun {
            t: def.printed_copy(golden).to_string(),
            style: "plain".to_string(),
            color: Some(def.color.id().to_string()),
        }],
    }
}

fn make_forge_session(root: &Path, tokens: &UiTokens, chain: &ForgeChain) -> ForgeSession {
    let mut session = ForgeSession::new(tokens.clone());
    if let Some(rel) = chain.subject.mesh_path.as_deref() {
        let p = root.join(rel);
        if let Ok(bytes) = fs::read(&p)
            && let Ok(mesh) = ForgeMesh::from_glb_bytes(&bytes)
        {
            session.set_custom_mesh(mesh);
            return session;
        }
    }
    if let Some(rel) = chain.subject.plate_path.as_deref() {
        let p = root.join(rel);
        if let Ok(bytes) = fs::read(&p)
            && let Ok(plate) = ForgeReliefPlate::from_png_bytes(&bytes)
        {
            session.set_relief_plate(plate);
        }
    }
    session
}

fn write_rgba_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let file = File::create(path).unwrap_or_else(|e| panic!("create {}: {e}", path.display()));
    let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header().expect("write png header");
    writer.write_image_data(rgba).expect("write png data");
}

fn write_gray_png(path: &Path, w: u32, h: u32, gray: &[u8]) {
    let file = File::create(path).unwrap_or_else(|e| panic!("create {}: {e}", path.display()));
    let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header().expect("write mask png header");
    writer.write_image_data(gray).expect("write mask png data");
}

fn build_aperture_mask(d_port: &[f32], ax0: usize, ay0: usize, pw: usize, ph: usize) -> Vec<u8> {
    let mut mask = vec![0u8; CARD_W * CARD_H];
    for py in 0..ph {
        let row = (ay0 + py) * CARD_W;
        for px in 0..pw {
            let idx = row + ax0 + px;
            if d_port[idx] < 0.0 {
                mask[idx] = 255;
            }
        }
    }
    mask
}

fn copy_plate(
    root: &Path,
    plates_out: &Path,
    chain: &ForgeChain,
    copied: &mut HashSet<String>,
) -> Option<String> {
    let rel = chain.subject.plate_path.as_deref()?;
    let src = root.join(rel);
    if !src.is_file() {
        eprintln!("warning: missing relief plate {}", src.display());
        return None;
    }
    let fname = src.file_name()?.to_string_lossy().to_string();
    if copied.insert(fname.clone()) {
        fs::copy(&src, plates_out.join(&fname))
            .unwrap_or_else(|e| panic!("copy plate {}: {e}", src.display()));
    }
    Some(format!("plates/{fname}"))
}

fn parse_out_arg() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--out"
            && let Some(val) = args.next()
        {
            return PathBuf::from(val);
        }
    }
    PathBuf::from("web/codex/dist")
}

fn main() {
    let out_dir = parse_out_arg();
    let cards_dir = out_dir.join("cards");
    let masks_dir = out_dir.join("masks");
    let plates_dir = out_dir.join("plates");
    fs::create_dir_all(&cards_dir).expect("mkdir cards");
    fs::create_dir_all(&masks_dir).expect("mkdir masks");
    fs::create_dir_all(&plates_dir).expect("mkdir plates");

    let root = assets_root();
    let palettes: PaletteFile = serde_json::from_str(
        &fs::read_to_string(root.join("cards/palettes.json")).expect("read palettes.json"),
    )
    .expect("parse palettes.json");
    let forge_catalog: ForgeCatalog = serde_json::from_str(
        &fs::read_to_string(root.join("cards/forge_recipes.json"))
            .expect("read forge_recipes.json"),
    )
    .expect("parse forge_recipes.json");
    let tokens_json =
        fs::read_to_string(root.join("ui_tokens.json")).expect("read ui_tokens.json");
    let ui_tokens = UiTokens::from_json(&tokens_json).expect("parse ui_tokens.json");
    fs::write(out_dir.join("ui_tokens.json"), &tokens_json).expect("write ui_tokens.json");

    let bold_bytes = fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("read PTSerif-Bold.ttf");
    let reg_bytes =
        fs::read(root.join("fonts/PTSerif-Regular.ttf")).expect("read PTSerif-Regular.ttf");
    let sym_bytes =
        fs::read(root.join("fonts/DejaVuSans-Bold.ttf")).expect("read DejaVuSans-Bold.ttf");
    let fonts = FontPack::from_bytes(&bold_bytes, &reg_bytes, &sym_bytes).expect("valid fonts");

    let catalog = GridCatalog::starter();
    let total_roster = catalog.cards.len();

    let mut entries = Vec::with_capacity(total_roster);
    let mut copied_plates = HashSet::new();

    for def in &catalog.cards {
        let recipe_key = def.portrait_recipe.as_deref().or(Some(def.id.as_str()));
        let base_chain = recipe_key.and_then(|k| forge_catalog.cards.get(k)).cloned();

        let base_spec = build_spec(def, false);
        let base_chrome = bake_grid_chrome_cached(&base_spec, &palettes, &fonts, 0.0);
        let mut base_rgba = base_chrome.base_rgba.clone();

        let gold_spec = build_spec(def, true);
        let gold_chrome = bake_grid_chrome_cached(&gold_spec, &palettes, &fonts, 0.0);
        let mut gold_rgba = gold_chrome.base_rgba.clone();

        let (plate, has_forged_portrait) = if let Some(chain) = &base_chain {
            let mut session = make_forge_session(&root, &ui_tokens, chain);
            let portrait = session.render_rgba(chain, 0.0).0.to_vec();
            composite_unit_forge_into(&mut base_rgba, &base_chrome, &portrait)
                .expect("composite base portrait");

            let gchain = apply_rarity_to_forge_chain(chain, CardRarity::Legendary, gold_spec.print_seed);
            let mut gsession = make_forge_session(&root, &ui_tokens, &gchain);
            let gportrait = gsession.render_rgba(&gchain, 0.0).0.to_vec();
            composite_unit_forge_into(&mut gold_rgba, &gold_chrome, &gportrait)
                .expect("composite golden portrait");

            (copy_plate(&root, &plates_dir, chain, &mut copied_plates), true)
        } else {
            let base_plate = render_sigil_plate(def.color.id(), false, base_spec.seed_offset, &palettes);
            composite_unit_forge_into(&mut base_rgba, &base_chrome, &base_plate)
                .expect("composite base sigil");
            let gold_plate = render_sigil_plate(def.color.id(), true, gold_spec.seed_offset, &palettes);
            composite_unit_forge_into(&mut gold_rgba, &gold_chrome, &gold_plate)
                .expect("composite golden sigil");
            (None, false)
        };

        let face_rel = format!("cards/{}.png", def.id);
        write_rgba_png(&out_dir.join(&face_rel), CARD_W as u32, CARD_H as u32, &base_rgba);

        let gold_face_rel = format!("cards/{}_golden.png", def.id);
        write_rgba_png(&out_dir.join(&gold_face_rel), CARD_W as u32, CARD_H as u32, &gold_rgba);

        let mask = build_aperture_mask(&base_chrome.d_port, 62, 136, 516, 332);
        let mask_rel = format!("masks/{}.png", def.id);
        write_gray_png(&out_dir.join(&mask_rel), CARD_W as u32, CARD_H as u32, &mask);

        entries.push(CodexEntry {
            id: def.id.clone(),
            kind: if def.is_token { "token" } else { "card" },
            name: def.name.clone(),
            color: def.color.id().to_string(),
            tier: def.tier.num(),
            tier_roman: def.tier.roman().to_string(),
            is_shop_card: def.is_shop_card,
            has_forged_portrait,
            base_copy: def.base_copy.clone(),
            face: face_rel,
            mask: mask_rel,
            plate,
            golden: CodexGolden {
                copy: def.golden_copy.clone(),
                face: gold_face_rel,
            },
            chain: base_chain,
        });
    }

    let manifest = CodexManifest {
        version: 2,
        card_width: CARD_W,
        card_height: CARD_H,
        portrait_width: arena_card_render::forge::FORGE_W,
        portrait_height: arena_card_render::forge::FORGE_H,
        total_roster,
        cards: entries,
    };

    let manifest_json = serde_json::to_string_pretty(&manifest).expect("serialize codex.json");
    fs::write(out_dir.join("codex.json"), manifest_json).expect("write codex.json");

    println!(
        "Exported {} 3×3 Grid cards ({} total roster) into {}",
        manifest.cards.len(),
        total_roster,
        out_dir.display()
    );
}
