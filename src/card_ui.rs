use bevy::{
    asset::RenderAssetUsages,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};

use crate::{
    cards::CardDef,
    materials::CardFrameMaterial,
    rich_text::{self, Style},
};

pub const CARD_TEX_W: u32 = 640;
pub const CARD_TEX_H: u32 = 896;

/// Aperture rectangle on the 640×896 face (matches `card_frame.wgsl`).
pub const PORT_CENTER_Y: f32 = 300.0;
pub const PORT_W: f32 = 524.0;
pub const PORT_H: f32 = 340.0;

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

/// Offscreen card-face camera. It renders while `frames_remaining > 0`
/// (fonts loading at startup, or a stat change), then parks so idle cost is zero.
#[derive(Component)]
pub struct CardFaceCamera {
    pub frames_remaining: u8,
}

impl CardFaceCamera {
    /// Re-renders the face for a few frames (after its text changed).
    pub fn wake(&mut self, camera: &mut Camera) {
        self.frames_remaining = 4;
        camera.is_active = true;
    }
}

/// Entities of one rendered face that change during a battle.
pub struct CardFace {
    pub image: Handle<Image>,
    pub camera: Entity,
    /// The face's UI root (despawned with a summoned card).
    pub root: Entity,
    pub hp_text: Entity,
    pub pwr_text: Entity,
    /// Emerald `▲` halo ring around PWR, shown while PWR is buffed.
    pub pwr_halo: Entity,
    /// Holds the idea text; its children are respawned when the idea is copied.
    pub idea_box: Entity,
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

const INK_DARK: Color = Color::srgb(0.11, 0.095, 0.08);
const INK_MUTED: Color = Color::srgb(0.72, 0.66, 0.56);
const BADGE_IVORY: Color = Color::srgb(0.98, 0.95, 0.88);
const BADGE_SHADOW: Color = Color::srgba(0.05, 0.03, 0.02, 0.7);
const EMBER: Color = Color::srgb(0.80, 0.31, 0.07);
const AMBER: Color = Color::srgb(0.70, 0.43, 0.04);
const COBALT_INDIGO: Color = Color::srgb(0.20, 0.25, 0.62);
const EMERALD_HALO: Color = Color::srgb(0.20, 0.78, 0.45);

fn absolute(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(width),
        height: Val::Px(height),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn badge_text(text: String, font: TextFont) -> impl Bundle {
    (
        Text::new(text),
        font,
        TextColor(BADGE_IVORY),
        TextShadow {
            offset: Vec2::new(0.0, 2.5),
            color: BADGE_SHADOW,
        },
    )
}

/// Spawns the card's idea text as native `TextSpan` runs (R4 rich text). A copied idea is
/// set in cobalt-indigo throughout, with a `↳ Copied from …` line under it.
pub fn spawn_idea_text(
    parent: &mut ChildSpawnerCommands,
    def: &CardDef,
    copied: Option<&CopiedIdea>,
    fonts: &CardFonts,
) {
    let body_size = if copied.is_some() { 38.0 } else { 42.0 };
    let accent = def.primary.accent_linear();
    let aura_ink = Color::linear_rgb(accent.x * 0.62, accent.y * 0.62, accent.z * 0.62);
    let source = copied.map_or(def.idea_text, |c| c.text.as_str());
    let runs = rich_text::parse(source);
    let ink = |c: Color| if copied.is_some() { COBALT_INDIGO } else { c };
    let body = body_size;

    parent
        .spawn((
            Text::default(),
            fonts.font(&fonts.serif_regular, body),
            TextColor(ink(INK_DARK)),
            TextLayout::new_with_justify(Justify::Center),
        ))
        .with_children(|text| {
            for run in runs {
                let (font, size, color) = match run.style {
                    Style::Plain => (&fonts.serif_regular, body, INK_DARK),
                    Style::Trigger => (&fonts.serif_bold, body, INK_DARK),
                    Style::Damage => (&fonts.serif_regular, body, EMBER),
                    Style::Power => (&fonts.serif_bold, body, AMBER),
                    Style::LaneAura | Style::TeamAura => (&fonts.serif_bold, body * 0.85, aura_ink),
                    Style::Copied => (&fonts.serif_regular, body * 0.92, COBALT_INDIGO),
                };
                let color = ink(color);
                if let Some(glyph) = run.style.glyph() {
                    // Glyph + narrow no-break space, so the mark never separates from its name.
                    text.spawn((
                        TextSpan::new(format!("{glyph}\u{202F}")),
                        fonts.font(&fonts.symbols, body * 0.72),
                        TextColor(color),
                    ));
                }
                text.spawn((
                    TextSpan::new(run.text),
                    fonts.font(font, size),
                    TextColor(color),
                ));
            }
            if let Some(c) = copied {
                text.spawn((
                    TextSpan::new("\n↳\u{202F}"),
                    fonts.font(&fonts.symbols, body * 0.66),
                    TextColor(COBALT_INDIGO),
                ));
                let how = if c.inherited { "Inherited from" } else { "Copied from" };
                text.spawn((
                    TextSpan::new(format!("{how} {}", c.from)),
                    fonts.font(&fonts.serif_regular, body * 0.8),
                    TextColor(COBALT_INDIGO),
                ));
            }
        });
}

/// Spawns an offscreen 640×896 render target + Bevy UI hierarchy for a single card face.
#[allow(clippy::too_many_arguments)]
pub fn spawn_card_face(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    frame_materials: &mut Assets<CardFrameMaterial>,
    fonts: &CardFonts,
    def: &CardDef,
    copied: Option<&CopiedIdea>,
    order: isize,
    initial_frames: u8,
) -> CardFace {
    let size = Extent3d {
        width: CARD_TEX_W,
        height: CARD_TEX_H,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let image_handle = images.add(image);

    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                order,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image_handle.clone().into()),
            CardFaceCamera {
                frames_remaining: initial_frames,
            },
        ))
        .id();

    let frame_mat = frame_materials.add(CardFrameMaterial {
        color_left: def.primary.ink_linear(),
        color_right: def.secondary.unwrap_or(def.primary).ink_linear(),
        accent: def.primary.accent_linear(),
        flags: Vec4::new(
            if def.is_combined() { 1.0 } else { 0.0 },
            def.primary.index(),
            def.paper_seed,
            0.0,
        ),
    });

    let mut hp_text = Entity::PLACEHOLDER;
    let mut pwr_text = Entity::PLACEHOLDER;
    let mut pwr_halo = Entity::PLACEHOLDER;
    let mut idea_box = Entity::PLACEHOLDER;
    let root = commands
        .spawn((
            UiTargetCamera(camera),
            Node {
                width: Val::Px(CARD_TEX_W as f32),
                height: Val::Px(CARD_TEX_H as f32),
                position_type: PositionType::Relative,
                ..default()
            },
            MaterialNode(frame_mat),
        ))
        .with_children(|root| {
            // Name, left in the header band
            root.spawn(Node {
                justify_content: JustifyContent::FlexStart,
                ..absolute(62.0, 36.0, 330.0, 80.0)
            })
            .with_child((
                Text::new(def.name),
                fonts.font(&fonts.serif_bold, 47.0),
                TextColor(INK_DARK),
            ));

            // PWR on the sword-diamond, HP on the heater shield (header right)
            // Buffed PWR: an emerald halo ring with a small ▲ (hidden until a buff lands).
            pwr_halo = root
                .spawn((
                    Node {
                        border: UiRect::all(Val::Px(6.0)),
                        border_radius: BorderRadius::all(Val::Percent(50.0)),
                        ..absolute(396.0, 21.0, 100.0, 100.0)
                    },
                    BorderColor::all(EMERALD_HALO),
                    BoxShadow::new(
                        EMERALD_HALO.with_alpha(0.55),
                        Val::Px(0.0),
                        Val::Px(0.0),
                        Val::Px(2.0),
                        Val::Px(10.0),
                    ),
                    Visibility::Hidden,
                ))
                .with_child((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(84.0),
                        ..default()
                    },
                    Text::new("▲"),
                    fonts.font(&fonts.symbols, 22.0),
                    TextColor(EMERALD_HALO),
                ))
                .id();
            root.spawn(absolute(401.0, 26.0, 90.0, 90.0))
                .with_children(|n| {
                    pwr_text = n
                        .spawn(badge_text(def.pwr.to_string(), fonts.font(&fonts.serif_bold, 46.0)))
                        .id();
                });
            root.spawn(absolute(508.0, 26.0, 90.0, 90.0))
                .with_children(|n| {
                    hp_text = n
                        .spawn(badge_text(def.hp.to_string(), fonts.font(&fonts.serif_bold, 46.0)))
                        .id();
                });

            // Tier crest numeral on the divider
            root.spawn(absolute(280.0, 470.0, 80.0, 72.0))
                .with_child(badge_text(def.tier.roman().to_string(), fonts.font(&fonts.serif_bold, 28.0)));

            // Fusion lineage either side of the crest: `MIMIC [III] NECROMANCER`
            if let Some((left, right)) = def.lineage.and_then(|l| l.split_once(" × ")) {
                for (x, name) in [(100.0, left), (360.0, right)] {
                    root.spawn(absolute(x, 490.0, 180.0, 32.0)).with_child((
                        Text::new(name),
                        fonts.font(&fonts.serif_bold, 19.0),
                        TextColor(Color::srgb(0.24, 0.19, 0.12)),
                    ));
                }
            }

            idea_box = root
                .spawn(absolute(74.0, 556.0, 492.0, 268.0))
                .with_children(|n| spawn_idea_text(n, def, copied, fonts))
                .id();

            // Creator credit in the gap of the bottom frame
            root.spawn(absolute(190.0, 856.0, 260.0, 30.0)).with_child((
                Text::new(def.author),
                fonts.font(&fonts.serif_regular, 20.0),
                TextColor(INK_MUTED),
            ));
        })
        .id();

    CardFace {
        image: image_handle,
        camera,
        root,
        hp_text,
        pwr_text,
        pwr_halo,
        idea_box,
    }
}

/// Parks offscreen card-face cameras once their frames have rendered.
pub fn park_rendered_card_cameras(mut q: Query<(&mut Camera, &mut CardFaceCamera)>) {
    for (mut cam, mut tracker) in &mut q {
        if tracker.frames_remaining > 0 {
            tracker.frames_remaining -= 1;
            if tracker.frames_remaining == 0 {
                cam.is_active = false;
            }
        }
    }
}

/// `UiScale` fits the overlay to the window but applies to every UI camera; card faces
/// cancel it through their image target's scale factor so they always lay out at 640×896.
pub fn card_target(image: Handle<Image>, ui_scale: f32) -> RenderTarget {
    RenderTarget::Image(ImageRenderTarget {
        handle: image,
        scale_factor: 1.0 / ui_scale,
    })
}
