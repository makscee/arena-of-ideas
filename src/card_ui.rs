use bevy::{
    asset::RenderAssetUsages,
    camera::RenderTarget,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};

use crate::{cards::CardDef, materials::CardFrameMaterial};

pub const CARD_TEX_W: u32 = 640;
pub const CARD_TEX_H: u32 = 896;

#[derive(Resource, Clone)]
pub struct CardFonts {
    pub serif_regular: Handle<Font>,
    pub serif_bold: Handle<Font>,
}

/// Marker for offscreen card-face cameras; kept active briefly so fonts finish loading,
/// then parked cleanly so idle GPU cost is zero.
#[derive(Component)]
pub struct CardFaceCamera {
    pub frames_remaining: u8,
}

/// Spawns an offscreen 640×896 render target + Bevy UI hierarchy for a single card face,
/// returning the `Handle<Image>` sampled by the 3D card mesh.
pub fn spawn_card_face_texture(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    frame_materials: &mut Assets<CardFrameMaterial>,
    fonts: &CardFonts,
    def: &CardDef,
    order: isize,
) -> Handle<Image> {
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

    let cam_entity = commands
        .spawn((
            Camera2d,
            Camera {
                order,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image_handle.clone().into()),
            CardFaceCamera {
                frames_remaining: 45,
            },
        ))
        .id();

    let color_left = def.primary.ink_linear();
    let color_right = def.secondary.unwrap_or(def.primary).ink_linear();
    let frame_mat = frame_materials.add(CardFrameMaterial {
        color_left,
        color_right,
        accent: def.primary.accent_linear(),
        flags: Vec4::new(
            if def.is_combined() { 1.0 } else { 0.0 },
            def.primary.index(),
            def.paper_seed,
            0.0,
        ),
    });

    let ink_dark = Color::srgb(0.11, 0.095, 0.08);
    let ink_muted = Color::srgb(0.70, 0.65, 0.56);
    let badge_ivory = Color::srgb(0.97, 0.94, 0.87);
    let badge_shadow = Color::srgba(0.05, 0.03, 0.02, 0.65);

    commands
        .spawn((
            UiTargetCamera(cam_entity),
            Node {
                width: Val::Px(CARD_TEX_W as f32),
                height: Val::Px(CARD_TEX_H as f32),
                position_type: PositionType::Relative,
                ..default()
            },
            MaterialNode(frame_mat),
        ))
        .with_children(|root| {
            // 1. Header Title (left-aligned inside header band y: 42..120)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(64.0),
                    top: Val::Px(40.0),
                    width: Val::Px(430.0),
                    height: Val::Px(80.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.name),
                    TextFont {
                        font: fonts.serif_bold.clone(),
                        font_size: 50.0,
                        ..default()
                    },
                    TextColor(ink_dark),
                )],
            ));

            // 2. Top-Right Tier Roman Numeral (centered on octagon at 552, 81)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(502.0),
                    top: Val::Px(29.0),
                    width: Val::Px(100.0),
                    height: Val::Px(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.tier.roman()),
                    TextFont {
                        font: fonts.serif_bold.clone(),
                        font_size: 48.0,
                        ..default()
                    },
                    TextColor(badge_ivory),
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: badge_shadow,
                    },
                )],
            ));

            // 3. Combined card lineage on divider bar (y: 506..550) — omitted on mono-color cards
            if let Some(lineage) = def.lineage {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(150.0),
                        top: Val::Px(506.0),
                        width: Val::Px(340.0),
                        height: Val::Px(44.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    children![(
                        Text::new(lineage),
                        TextFont {
                            font: fonts.serif_bold.clone(),
                            font_size: 22.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.16, 0.13, 0.09)),
                    )],
                ));
            }

            // 4. Lower Idea Text Box — generous, mobile-legible human-readable mechanic
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(78.0),
                    top: Val::Px(572.0),
                    width: Val::Px(484.0),
                    height: Val::Px(204.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.idea_text),
                    TextFont {
                        font: fonts.serif_regular.clone(),
                        font_size: 40.0,
                        ..default()
                    },
                    TextLayout::new_with_justify(Justify::Center),
                    TextColor(ink_dark),
                )],
            ));

            // 5. Bottom-Left PWR Numeral (centered on amber sword-diamond at 92, 810)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(32.0),
                    top: Val::Px(746.0),
                    width: Val::Px(120.0),
                    height: Val::Px(120.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.pwr.to_string()),
                    TextFont {
                        font: fonts.serif_bold.clone(),
                        font_size: 66.0,
                        ..default()
                    },
                    TextColor(badge_ivory),
                    TextShadow {
                        offset: Vec2::new(0.0, 3.0),
                        color: badge_shadow,
                    },
                )],
            ));

            // 6. Bottom-Right HP Numeral (centered on ruby shield at 548, 810)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(488.0),
                    top: Val::Px(742.0),
                    width: Val::Px(120.0),
                    height: Val::Px(120.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.hp.to_string()),
                    TextFont {
                        font: fonts.serif_bold.clone(),
                        font_size: 66.0,
                        ..default()
                    },
                    TextColor(badge_ivory),
                    TextShadow {
                        offset: Vec2::new(0.0, 3.0),
                        color: badge_shadow,
                    },
                )],
            ));

            // 7. Bottom-Center Creator Credit (sits cleanly in interrupted brass footer)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(190.0),
                    top: Val::Px(847.0),
                    width: Val::Px(260.0),
                    height: Val::Px(34.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(def.author),
                    TextFont {
                        font: fonts.serif_regular.clone(),
                        font_size: 22.0,
                        ..default()
                    },
                    TextColor(ink_muted),
                )],
            ));
        });

    image_handle
}

/// Deactivates the offscreen card-face UI cameras once fonts & frame shader have rendered,
/// keeping runtime performance silky smooth.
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
