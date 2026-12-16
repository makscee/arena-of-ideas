//! Export Blackletter faces, per-variant aperture masks and relief plates for both collections.
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession};
use arena_card_render::frame::composite_unit_forge_into;
use arena_card_render::grid::bake_grid_chrome_cached;
use arena_card_render::schema::PaletteFile;
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use serde::{Deserialize, Serialize};

use arena_print_tools::{
    codex::{PrintPair, collection},
    grid_cards::GridCatalog,
};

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
    mask: String,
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
    playable: bool,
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
    let tokens_json = fs::read_to_string(root.join("ui_tokens.json")).expect("read ui_tokens.json");
    let ui_tokens = UiTokens::from_json(&tokens_json).expect("parse ui_tokens.json");
    fs::write(out_dir.join("ui_tokens.json"), &tokens_json).expect("write ui_tokens.json");

    let bold_bytes = fs::read(root.join("fonts/PTSerif-Bold.ttf")).expect("read PTSerif-Bold.ttf");
    let reg_bytes =
        fs::read(root.join("fonts/PTSerif-Regular.ttf")).expect("read PTSerif-Regular.ttf");
    let sym_bytes =
        fs::read(root.join("fonts/DejaVuSans-Bold.ttf")).expect("read DejaVuSans-Bold.ttf");
    let fonts = FontPack::from_bytes(&bold_bytes, &reg_bytes, &sym_bytes).expect("valid fonts");

    let mut entries = Vec::new();
    let mut copied_plates = HashSet::new();
    let roster = collection().into_iter().map(|p| (false, p));
    let game = GridCatalog::starter();
    for (playable, pair) in roster.chain(game.cards.iter().map(|d| (true, PrintPair::from_game(d))))
    {
        let def = &pair.base;
        let id = if playable {
            format!("game-{}", def.id)
        } else {
            def.id.clone()
        };
        let chain = &forge_catalog.cards[&pair.recipe];
        let mut session = make_forge_session(&root, &ui_tokens, chain);
        let portrait = session.render_rgba(chain, 0.).0;
        let mut variants = [&pair.base, &pair.golden]
            .map(|spec| {
                let suffix = if spec.golden { "_golden" } else { "" };
                let chrome = bake_grid_chrome_cached(spec, &palettes, &fonts, 0.);
                let mut rgba = chrome.base_rgba.clone();
                composite_unit_forge_into(&mut rgba, &chrome, portrait).unwrap();
                let face = format!("cards/{id}{suffix}.png");
                let mask = format!("masks/{id}{suffix}.png");
                write_rgba_png(&out_dir.join(&face), CARD_W as u32, CARD_H as u32, &rgba);
                // Keep the uncomposited ink under translucent ornaments. The WebGL
                // fragment mixes it with the moving plate exactly once.
                let mut aperture = chrome.base_rgba;
                for (px, a) in aperture.chunks_exact_mut(4).zip(chrome.d_port) {
                    px[3] = (-a * 255.).round() as u8;
                    if px[3] == 0 {
                        px.fill(0);
                    }
                }
                write_rgba_png(
                    &out_dir.join(&mask),
                    CARD_W as u32,
                    CARD_H as u32,
                    &aperture,
                );
                CodexGolden {
                    face,
                    mask,
                    copy: spec.idea[0].t.clone(),
                }
            })
            .into_iter();
        let base = variants.next().unwrap();
        entries.push(CodexEntry {
            id,
            playable,
            kind: if def.tier == "T" { "token" } else { "card" },
            name: def.name.clone(),
            color: def.color.clone(),
            tier: match def.tier.as_str() {
                "I" => 1,
                "II" => 2,
                "III" => 3,
                "IV" => 4,
                _ => 0,
            },
            tier_roman: def.tier.clone(),
            has_forged_portrait: true,
            base_copy: base.copy,
            face: base.face,
            mask: base.mask,
            plate: Some(
                copy_plate(&root, &plates_dir, chain, &mut copied_plates).expect("missing plate"),
            ),
            golden: variants.next().unwrap(),
            chain: Some(chain.clone()),
        });
    }
    let total_roster = entries.len();
    let manifest = CodexManifest {
        version: 3,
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
