//! Static asset exporter for the Arena of Ideas Web Codex (`arena.makscee.ru/codex`).
//!
//! Exports ONLY cards and auras that have a finished Portrait Forge recipe in
//! `assets/cards/forge_recipes.json` (ignoring legacy procedural recipes).
//!
//! For each card, writes:
//!   - `<out>/cards/<id>.png`        — resting 640×896 card face (for grid + instant inspect)
//!   - `<out>/cards/<id>_awoken.png` — Awoken 640×896 card face (for base cards with Awoken form)
//!   - `<out>/masks/<id>.png`        — 1-channel 640×896 portrait aperture mask (for GPU compositing)
//!   - `<out>/plates/<file>.png`     — 2.5D POM relief plate (for live WASM tilt parallax)
//!
//! Plus `<out>/codex.json` and `<out>/ui_tokens.json`.
//!
//! Usage:
//!   cargo run --bin codex_export -- --out web/codex/dist

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use arena_card_render::aura::{bake_aura_chrome_cached, composite_aura_forge_into};
use arena_card_render::badges::{H as CARD_H, W as CARD_W};
use arena_card_render::forge::{ForgeChain, ForgeMesh, ForgeReliefPlate, ForgeSession};
use arena_card_render::frame::{bake_unit_chrome_cached, composite_unit_forge_into};
use arena_card_render::schema::{AuraCardSpec, PaletteFile, PortraitScene, RichRun, UnitCardSpec};
use arena_card_render::text::FontPack;
use arena_card_render::theme::UiTokens;
use serde::{Deserialize, Serialize};

use arena_of_ideas::cards::{
    AURAS, AuraDef, AuraKind, CardDef, TOKENS, starter_cards, token_card,
};
use arena_of_ideas::rich_text::{self, Style};

#[derive(Debug, Default, Deserialize)]
struct ForgeCatalog {
    #[serde(default)]
    cards: HashMap<String, ForgeChain>,
    #[serde(default)]
    auras: HashMap<String, ForgeChain>,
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
struct CodexAwoken {
    pwr: u8,
    hp: u8,
    idea_plain: String,
    face: String,
}

#[derive(Debug, Serialize)]
struct CodexEntry {
    id: String,
    kind: &'static str, // "unit" | "fusion" | "token" | "aura"
    #[serde(skip_serializing_if = "Option::is_none")]
    aura_kind: Option<&'static str>, // "lane" | "team"
    name: String,
    color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    secondary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier_roman: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pwr: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hp: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lineage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    idea_plain: String,
    face: String,
    mask: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    plate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    awoken: Option<CodexAwoken>,
    chain: ForgeChain,
}

fn assets_root() -> PathBuf {
    let local = PathBuf::from("assets");
    if local.join("cards/palettes.json").is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn to_rich_runs(def: &CardDef, awoken: bool) -> Vec<RichRun> {
    let parsed = rich_text::parse(def.idea_text_for(awoken));
    let mut out = Vec::with_capacity(parsed.len() + 1);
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
            style: style.to_string(),
            color: Some(def.primary.id().to_string()),
        });
    }
    if awoken {
        out.push(RichRun {
            t: format!("\n★ AWOKEN · {}★ tier cost", def.tier.num()),
            style: "power".to_string(),
            color: Some("solar".to_string()),
        });
    }
    out
}

fn plain_text(markup: &str) -> String {
    rich_text::parse(markup)
        .into_iter()
        .map(|r| match r.style.glyph() {
            Some(g) => format!("{g} {}", r.text),
            None => r.text,
        })
        .collect::<Vec<_>>()
        .join("")
}

fn build_unit_spec(def: &CardDef, awoken: bool) -> UnitCardSpec {
    let (pwr, hp) = def.stats_for(awoken);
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
    UnitCardSpec {
        id: def.recipe_id.to_string(),
        name,
        color: def.primary.id().to_string(),
        secondary: def.secondary.map(|c| c.id().to_string()),
        lineage,
        tier: def.tier.roman().to_string(),
        pwr: pwr.clamp(0, 99) as u8,
        hp: hp.clamp(0, 99) as u8,
        pwr_buffed: awoken,
        author: Some(def.author.to_string()),
        portrait: def.recipe_id.to_string(),
        seed_offset: def.paper_seed,
        default_seam: 0,
        seam_angle_deg,
        rarity: Default::default(),
        is_true: awoken,
        is_golden: false,
        fusion_crest_ready: None,
        fusion_target: None,
        footer_label: None,
        mark: None,
        print_seed: 0,
        legendary_note: None,
        idea: to_rich_runs(def, awoken),
    }
}

fn build_aura_spec(def: &AuraDef) -> AuraCardSpec {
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
    AuraCardSpec {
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

    let all_starter = starter_cards();
    let all_tokens: Vec<CardDef> = TOKENS.iter().copied().map(token_card).collect();
    let total_roster = all_starter.len() + all_tokens.len() + AURAS.len();

    let mut entries = Vec::new();
    let mut copied_plates = HashSet::new();
    let dummy = dummy_scene();

    // 1. Units & Curated Fusions with Forge recipes
    for (def, kind) in all_starter
        .iter()
        .map(|d| (d, if d.is_combined() { "fusion" } else { "unit" }))
        .chain(all_tokens.iter().map(|d| (d, "token")))
    {
        let Some(chain) = forge_catalog.cards.get(def.recipe_id) else {
            continue;
        };
        let mut session = make_forge_session(&root, &ui_tokens, chain);
        let portrait = session.render_rgba(chain, 0.0).0.to_vec();

        let spec = build_unit_spec(def, false);
        let chrome = bake_unit_chrome_cached(&spec, &dummy, &palettes, &fonts, None, 0.0);
        let mut rgba = chrome.base_rgba.clone();
        composite_unit_forge_into(&mut rgba, &chrome, &portrait).expect("composite unit");

        let face_rel = format!("cards/{}.png", def.recipe_id);
        write_rgba_png(&out_dir.join(&face_rel), CARD_W as u32, CARD_H as u32, &rgba);

        let mask = build_aperture_mask(&chrome.d_port, 62, 136, 516, 332);
        let mask_rel = format!("masks/{}.png", def.recipe_id);
        write_gray_png(&out_dir.join(&mask_rel), CARD_W as u32, CARD_H as u32, &mask);

        let awoken = def.awoken.map(|aw| {
            let aw_spec = build_unit_spec(def, true);
            let aw_chrome = bake_unit_chrome_cached(&aw_spec, &dummy, &palettes, &fonts, None, 0.0);
            let mut aw_rgba = aw_chrome.base_rgba.clone();
            composite_unit_forge_into(&mut aw_rgba, &aw_chrome, &portrait)
                .expect("composite awoken unit");
            let aw_face_rel = format!("cards/{}_awoken.png", def.recipe_id);
            write_rgba_png(
                &out_dir.join(&aw_face_rel),
                CARD_W as u32,
                CARD_H as u32,
                &aw_rgba,
            );
            CodexAwoken {
                pwr: aw.pwr,
                hp: aw.hp,
                idea_plain: plain_text(aw.idea_text),
                face: aw_face_rel,
            }
        });

        let plate = copy_plate(&root, &plates_dir, chain, &mut copied_plates);
        entries.push(CodexEntry {
            id: def.recipe_id.to_string(),
            kind,
            aura_kind: None,
            name: def.name.to_string(),
            color: def.primary.id().to_string(),
            secondary: def.secondary.map(|c| c.id().to_string()),
            tier: Some(def.tier.num()),
            tier_roman: Some(def.tier.roman().to_string()),
            pwr: Some(def.pwr),
            hp: Some(def.hp),
            lineage: def.lineage.map(|s| s.to_string()),
            author: Some(def.author.to_string()),
            idea_plain: plain_text(def.idea_text),
            face: face_rel,
            mask: mask_rel,
            plate,
            awoken,
            chain: chain.clone(),
        });
    }

    // 2. Auras with Forge recipes
    for def in &AURAS {
        let key = def.name.to_lowercase();
        let Some(chain) = forge_catalog.auras.get(&key) else {
            continue;
        };
        let mut session = make_forge_session(&root, &ui_tokens, chain);
        let portrait = session.render_rgba(chain, 0.0).0.to_vec();

        let spec = build_aura_spec(def);
        let chrome = bake_aura_chrome_cached(&spec, &palettes, &fonts, 0.0);
        let mut rgba = chrome.base_rgba.clone();
        composite_aura_forge_into(&mut rgba, &chrome, &portrait).expect("composite aura");

        let id = format!("aura_{key}");
        let face_rel = format!("cards/{id}.png");
        write_rgba_png(&out_dir.join(&face_rel), CARD_W as u32, CARD_H as u32, &rgba);

        let mask = build_aperture_mask(&chrome.d_port, 80, 158, 480, 348);
        let mask_rel = format!("masks/{id}.png");
        write_gray_png(&out_dir.join(&mask_rel), CARD_W as u32, CARD_H as u32, &mask);

        let plate = copy_plate(&root, &plates_dir, chain, &mut copied_plates);
        entries.push(CodexEntry {
            id,
            kind: "aura",
            aura_kind: Some(match def.kind {
                AuraKind::Lane => "lane",
                AuraKind::Team => "team",
            }),
            name: def.name.to_string(),
            color: def.color.id().to_string(),
            secondary: None,
            tier: None,
            tier_roman: None,
            pwr: None,
            hp: None,
            lineage: None,
            author: None,
            idea_plain: plain_text(def.text),
            face: face_rel,
            mask: mask_rel,
            plate,
            awoken: None,
            chain: chain.clone(),
        });
    }

    let manifest = CodexManifest {
        version: 1,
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
        "Exported {} forged cards ({} total roster) into {}",
        manifest.cards.len(),
        total_roster,
        out_dir.display()
    );
}
