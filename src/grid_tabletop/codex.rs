//! A separate render layer keeps the book above the tabletop without exposing
//! any unrevealed face. The existing detail panel still owns battle history.
use super::*;
use arena_card_render::{
    badges::{H, W},
    forge::{ForgeChain, ForgeSession},
    frame::{CachedUnitChrome, composite_unit_forge_into},
    grid::{GridCardSpec, bake_grid_chrome_cached},
};
use arena_of_ideas::codex::{PrintPair, collection};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

const PAGE: usize = 10;
const WIDTH: f32 = 640.;
const FRONT: Vec2 = Vec2::new(845., 540.);
const DETAIL: Vec2 = Vec2::new(433., 540.);
fn tile(i: usize) -> Vec2 {
    Vec2::new(
        960. + (i % 5) as f32 * 343. - 686.,
        326. + (i / 5) as f32 * 426.,
    )
}

#[derive(Resource, Default)]
pub(super) struct Book {
    open: bool,
    game: bool,
    query: String,
    typing: bool,
    color: usize,
    tier: usize,
    page: usize,
    selected: Option<usize>,
    golden: bool,
    prints: Vec<PrintPair>,
    detail: Option<DetailModalContent>,
    dirty: bool,
}

const COLORS: [&str; 6] = [
    "All colors",
    "solar",
    "crimson",
    "cobalt",
    "emerald",
    "violet",
];
const TIERS: [&str; 6] = ["All tiers", "I", "II", "III", "IV", "T"];
impl Book {
    fn filter(&mut self, state: &GridTableState) {
        let query = self.query.to_lowercase();
        let (color, tier) = (self.color, self.tier);
        self.load(self.game, state);
        self.prints.retain(|pair| {
            let p = &pair.base;
            (color == 0 || p.color.eq_ignore_ascii_case(COLORS[color]))
                && (tier == 0 || p.tier == TIERS[tier])
                && (p.name.to_lowercase().contains(&query)
                    || p.idea
                        .iter()
                        .chain(&pair.golden.idea)
                        .any(|r| r.t.to_lowercase().contains(&query)))
        });
    }
    fn load(&mut self, game: bool, state: &GridTableState) {
        self.game = game;
        self.prints = if game {
            state
                .run
                .catalog
                .cards
                .iter()
                .map(PrintPair::from_game)
                .collect()
        } else {
            collection()
        };
        self.page = 0;
        self.selected = None;
        self.golden = false;
        self.dirty = true;
    }
    fn center(&self) -> Vec2 {
        if self.open { FRONT } else { DETAIL }
    }
    fn showing(&self) -> bool {
        self.open || self.detail.is_some()
    }
}

pub(super) fn playing(book: Res<Book>) -> bool {
    !book.open
}

#[derive(Component)]
pub(super) struct Sheet;
#[derive(Component)]
pub(super) struct Tilt {
    center: Vec2,
    width: f32,
    current: Vec2,
    zoom: bool,
    worker: Option<Box<Worker>>,
}
impl Tilt {
    pub(super) fn new(center: Vec2, width: f32) -> Self {
        Self {
            center,
            width,
            current: Vec2::ZERO,
            zoom: false,
            worker: None,
        }
    }
}

fn cursor(win: &Window) -> Option<Vec2> {
    let size = Vec2::new(win.width(), win.height());
    Some((win.cursor_position()? - size * 0.5) / fit_scale(size) + Vec2::new(960., 540.))
}

pub(super) fn input(
    mut book: ResMut<Book>,
    mut input: MessageReader<bevy::input::keyboard::KeyboardInput>,
    state: Res<GridTableState>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    buttons: Query<(&GridButton, &Interaction), Changed<Interaction>>,
    forge: Res<crate::forge_ui::ForgeStudio>,
) {
    let typed = input
        .read()
        .filter(|e| e.state.is_pressed())
        .filter_map(|e| e.text.as_ref())
        .map(|t| t.as_str())
        .collect::<String>();
    if forge.open {
        return;
    }
    let p = windows
        .single()
        .ok()
        .and_then(cursor)
        .unwrap_or(Vec2::splat(-1000.));
    let click = mouse.just_pressed(MouseButton::Left);
    let at = |x, y, w| click && hit_rect(p, Vec2::new(x, y), w, 60.);
    let key = |k| keys.just_pressed(k);
    if !book.showing()
        && state.detail_modal.is_none()
        && !state.full_log_open
        && !state.verdict_open
        && !state.recall_held
        && state.drag.is_none()
        && (key(KeyCode::KeyB)
            || buttons
                .iter()
                .any(|(b, i)| *b == GridButton::Codex && *i == Interaction::Pressed))
    {
        book.open = true;
        book.query.clear();
        book.color = 0;
        book.tier = 0;
        book.typing = false;
        book.load(true, &state);
        return;
    }
    if !book.showing() {
        return;
    }
    if book.open && book.selected.is_none() {
        if book.typing {
            if key(KeyCode::Escape) || key(KeyCode::Enter) || click {
                book.typing = false;
                book.dirty = true;
                if !click {
                    return;
                }
            } else {
                if key(KeyCode::Backspace) {
                    book.query.pop();
                } else {
                    for c in typed.chars().filter(|c| !c.is_control()) {
                        if book.query.chars().count() < 18 {
                            book.query.push(c);
                        }
                    }
                }
                if !typed.is_empty() || key(KeyCode::Backspace) {
                    book.filter(&state);
                }
                return;
            }
        }
        if at(200., 1028., 345.) || key(KeyCode::Slash) {
            book.typing = true;
            book.dirty = true;
            return;
        }
        if at(1690., 1028., 185.) {
            book.color = (book.color + 1) % COLORS.len();
            book.filter(&state);
            return;
        }
        if at(1510., 53., 190.) {
            book.tier = (book.tier + 1) % TIERS.len();
            book.filter(&state);
            return;
        }
        if at(1855., 1028., 120.) {
            book.color = 0;
            book.tier = 0;
            book.query.clear();
            book.filter(&state);
            return;
        }
    }
    if book.open && (key(KeyCode::Escape) || key(KeyCode::KeyB) || at(1780., 53., 210.)) {
        if book.selected.take().is_none() || key(KeyCode::KeyB) {
            book.open = false;
        }
        book.dirty = true;
        return;
    }
    let zoom = book.selected.is_some() || !book.open;
    let c = book.center();
    if zoom
        && ((book.open && click && hit_rect(p, Vec2::new(1440., 540.), WIDTH, 795.))
            || key(KeyCode::KeyG)
            || at(c.x + 70., 1028., 420.)
            || (click && hit_rect(p, c + Vec2::new(408., 0.), 176., 702.)))
    {
        book.golden = !book.golden;
        book.dirty = true;
    }
    if !book.open {
        return;
    }
    if !zoom && (at(735., 53., 220.) || at(980., 53., 220.)) {
        book.game = at(980., 53., 220.);
        book.filter(&state);
        return;
    }
    if !zoom && (key(KeyCode::KeyG) || at(1240., 53., 220.)) {
        book.golden = !book.golden;
        book.dirty = true;
    }
    let dir = if key(KeyCode::ArrowRight) || at(1450., 1028., 200.) {
        1
    } else if key(KeyCode::ArrowLeft) || at(470., 1028., 200.) {
        -1
    } else {
        0
    };
    if dir != 0 {
        let n = book.prints.len();
        if n == 0 {
            return;
        }
        if let Some(i) = book.selected {
            let next = (i as i32 + dir).rem_euclid(n as i32) as usize;
            book.selected = Some(next);
            book.page = next / PAGE;
        } else {
            book.page = (book.page as i32 + dir).rem_euclid(n.div_ceil(PAGE) as i32) as usize;
        }
        book.dirty = true;
    } else if click && !zoom {
        for i in 0..PAGE {
            let index = book.page * PAGE + i;
            if index < book.prints.len() && hit_rect(p, tile(i), 309., 385.) {
                book.selected = Some(index);
                book.dirty = true;
                break;
            }
        }
    }
}

fn image(data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
fn label(
    root: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    text: &str,
    x: f32,
    y: f32,
    width: f32,
    title: bool,
) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(x - width / 2.),
            top: px(y - 28.),
            width: px(width),
            height: px(56),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            Text::new(text),
            TextLayout::new_with_justify(Justify::Center),
            fonts.font(
                if title {
                    &fonts.blackletter
                } else {
                    &fonts.serif_bold
                },
                if title { 44. } else { 22. },
            ),
            TextColor(if title { IVORY } else { BRASS_HI }),
            Pickable::IGNORE,
        ));
    });
}

#[derive(Component)]
pub(super) struct Focus {
    spec: GridCardSpec,
    recipe: String,
}

impl Focus {
    // Look up only the face currently bound to this mesh. Backs have no entry,
    // even when an upcoming flip already has its destination in the cache.
    fn displayed(
        texture: &Handle<Image>,
        cache: &GridTextureCache,
        catalog: &GridCatalog,
    ) -> Option<Self> {
        let (key, _) = cache.faces.iter().find(|(_, handle)| *handle == texture)?;
        let def = catalog.card(&key.id)?;
        Some(Self {
            spec: crate::card_ui::build_grid_card_spec(def, key.copies, key.warded, key.sealed),
            recipe: def
                .portrait_recipe
                .clone()
                .unwrap_or_else(|| def.id.clone()),
        })
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut commands: Commands,
    mut book: ResMut<Book>,
    state: Res<GridTableState>,
    art: Res<CardArtEngine>,
    fonts: Res<CardFonts>,
    meshes: Res<CardMeshes>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<CardSurfaceMaterial>>,
    old: Query<Entity, With<Sheet>>,
    camera: Single<Entity, With<TableCamera>>,
    stage: Single<Entity, (With<GridStage>, With<Node>)>,
    mut shells: Query<
        &mut Visibility,
        Or<(
            With<ShopShellRoot>,
            With<BattleShellRoot>,
            With<DynamicOverlayRoot>,
        )>,
    >,
    mut panel: Single<(&mut Node, &mut BackgroundColor), With<DetailModalRoot>>,
) {
    let detail = state.detail_modal.as_ref().filter(|d| {
        matches!(
            d,
            DetailModalContent::ShopCard(_) | DetailModalContent::BattleCard { .. }
        )
    });
    if detail != book.detail.as_ref() {
        book.detail = detail.cloned();
        book.dirty = true;
        let picked = match detail {
            Some(DetailModalContent::ShopCard(c)) => Some((c.card_id.clone(), c.copies >= 3)),
            Some(DetailModalContent::BattleCard { side, slot }) => state
                .picture()
                .and_then(|f| f.grids[side.idx()][*slot].as_ref())
                .filter(|c| c.face == CardFaceState::Revealed)
                .map(|c| (c.card_id.clone(), c.golden)),
            _ => None,
        };
        if let Some((id, golden)) = picked
            && let Some(def) = state.run.catalog.card(&id)
        {
            book.prints = vec![PrintPair::from_game(def)];
            book.selected = Some(0);
            book.golden = golden;
        } else {
            book.selected = None;
        }
    }
    if !book.dirty {
        return;
    }
    book.dirty = false;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let show = book.showing();
    commands
        .entity(*camera)
        .insert(RenderLayers::layer(usize::from(show)));
    for mut visibility in &mut shells {
        *visibility = if show {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    panel.0.padding.left = px(if book.detail.is_some() { 960. } else { 0. });
    panel.1.0 = if book.detail.is_some() {
        Color::NONE
    } else {
        SCRIM_BG
    };
    if !show {
        return;
    }
    commands.entity(*stage).with_children(|root| {
        root.spawn((
            Sheet,
            Node {
                position_type: PositionType::Absolute,
                width: px(DESIGN_W),
                height: px(DESIGN_H),
                ..default()
            },
            GlobalZIndex(36),
            Pickable::IGNORE,
        ))
        .with_children(|hud| {
            let text = |hud: &mut ChildSpawnerCommands, s: &str, x, y, w| {
                label(hud, &fonts, s, x, y, w, false)
            };
            if book.open {
                if book.selected.is_some() {
                    let labels = if book.golden {
                        ["Golden", "Base"]
                    } else {
                        ["Base", "Golden"]
                    };
                    for (x, name) in [480., 1440.].into_iter().zip(labels) {
                        text(hud, name, x, 97., 230.);
                    }
                }
                if let Some(idx) = book.selected
                    && book.game
                {
                    let pair = &book.prints[idx];
                    let terms = pair
                        .base
                        .idea
                        .iter()
                        .chain(&pair.golden.idea)
                        .map(|r| r.t.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase();
                    let mut y = 235.;
                    for &(term, description) in crate::blackletter_battle::GLOSSARY {
                        if terms.contains(&term.to_lowercase()) {
                            text(hud, term, 960., y, 240.);
                            text(hud, description, 960., y + 70., 275.);
                            y += 168.;
                            if y > 806. {
                                break;
                            }
                        }
                    }
                }
                label(
                    hud,
                    &fonts,
                    if book.game {
                        "Card Codex"
                    } else {
                        "Alternate designs"
                    },
                    212.,
                    53.,
                    410.,
                    true,
                );
                text(
                    hud,
                    if book.selected.is_some() {
                        "Back   Esc"
                    } else {
                        "Close   Esc"
                    },
                    1780.,
                    53.,
                    210.,
                );
                text(hud, "‹   Previous", 470., 1028., 200.);
                text(hud, "Next   ›", 1450., 1028., 200.);
                if book.selected.is_none() {
                    let search = if book.typing {
                        format!("{}|", book.query)
                    } else if book.query.is_empty() {
                        "Search   /".to_owned()
                    } else {
                        book.query.clone()
                    };
                    text(hud, &search, 200., 1028., 345.);
                    text(hud, COLORS[book.color], 1690., 1028., 185.);
                    text(hud, TIERS[book.tier], 1510., 53., 190.);
                    text(hud, "Reset", 1855., 1028., 120.);
                    if book.prints.is_empty() {
                        text(
                            hud,
                            "No matches. Reset filters to see all cards.",
                            960.,
                            540.,
                            760.,
                        );
                    }
                    if !book.query.is_empty() && book.game {
                        let term = book.query.to_lowercase();
                        if let Some((name, description)) = crate::blackletter_battle::GLOSSARY
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(&term))
                        {
                            text(hud, &format!("{name} · {description}"), 960., 961., 1150.);
                        }
                    }
                    text(
                        hud,
                        if book.game {
                            "Design gallery"
                        } else {
                            "◆  Designs"
                        },
                        735.,
                        53.,
                        220.,
                    );
                    text(
                        hud,
                        if book.game { "◆  In play" } else { "In play" },
                        980.,
                        53.,
                        220.,
                    );
                    text(
                        hud,
                        if book.golden {
                            "Show Base"
                        } else {
                            "Show Golden"
                        },
                        1240.,
                        53.,
                        220.,
                    );
                    text(
                        hud,
                        &format!(
                            "{}  /  {}",
                            if book.prints.is_empty() {
                                0
                            } else {
                                book.page + 1
                            },
                            book.prints.len().div_ceil(PAGE)
                        ),
                        960.,
                        1028.,
                        240.,
                    );
                }
            }
            if book.selected.is_some() {
                let x = book.center().x + 70.;
                text(
                    hud,
                    if book.open {
                        "Swap sides   G"
                    } else if book.golden {
                        "Golden    /    Show Base   G"
                    } else {
                        "Base    /    Show Golden   G"
                    },
                    x,
                    1028.,
                    680.,
                );
            }
        });
    });
    let mut spawn = |pair: &PrintPair,
                     golden: bool,
                     center: Vec2,
                     width: f32,
                     z: f32,
                     front: bool,
                     zoom: bool| {
        let spec = if golden { &pair.golden } else { &pair.base };
        let chrome = bake_grid_chrome_cached(spec, &art.palettes, &art.fonts(), 0.);
        let chain = &art.forge_catalog.cards[&pair.recipe];
        let mut session = art.make_forge_session(chain);
        let mut rgba = chrome.base_rgba.clone();
        composite_unit_forge_into(&mut rgba, &chrome, session.render_rgba(chain, 0.).0).unwrap();
        let texture = images.add(image(rgba));
        let mat = materials.add(CardSurfaceMaterial {
            state: Vec4::ZERO,
            fx: Vec4::new(0., golden as u8 as f32, 0., 0.),
            face_texture: texture,
        });
        let pos = to_world_at(center, z);
        let scale = width / PX_PER_UNIT / CARD_W * (CAM_Z - z) / CAM_Z;
        let mut entity = commands.spawn((
            Sheet,
            RenderLayers::layer(1),
            Mesh3d(meshes.card.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(pos.x, pos.y, z).with_scale(Vec3::new(
                scale,
                scale * H as f32 / W as f32 * CARD_W / CARD_H,
                scale,
            )),
        ));
        if front {
            entity.insert(Tilt {
                zoom,
                ..Tilt::new(center, width)
            });
            entity.insert(Focus {
                spec: spec.clone(),
                recipe: pair.recipe.clone(),
            });
        }
    };
    if let Some(i) = book.selected {
        let pair = &book.prints[i];
        let c = book.center();
        if book.open {
            spawn(
                pair,
                book.golden,
                Vec2::new(480., 540.),
                WIDTH,
                0.,
                true,
                true,
            );
            spawn(
                pair,
                !book.golden,
                Vec2::new(1440., 540.),
                WIDTH,
                0.,
                true,
                true,
            );
        } else {
            spawn(
                pair,
                !book.golden,
                c + Vec2::new(216., 0.),
                560.,
                -2.,
                false,
                true,
            );
            spawn(pair, book.golden, c, WIDTH, 0., true, true);
        }
    } else {
        for (i, pair) in book
            .prints
            .iter()
            .skip(book.page * PAGE)
            .take(PAGE)
            .enumerate()
        {
            spawn(pair, book.golden, tile(i), 309., 0., true, false);
        }
    }
}

struct Relief {
    session: ForgeSession,
    chain: ForgeChain,
    chrome: CachedUnitChrome,
}
impl Relief {
    fn render(mut self, tilt: Vec2) -> (Self, Vec<u8>) {
        let mut pixels = self.chrome.base_rgba.clone();
        let portrait = self
            .session
            .render_inspect_tilted_rgba(&self.chain, tilt.to_array(), 0.)
            .0;
        composite_unit_forge_into(&mut pixels, &self.chrome, portrait).unwrap();
        (self, pixels)
    }
}
// Each moving mesh owns its in-flight frame and its temporary GPU texture.
// Dropping it at rest cancels stale work and releases the Forge session.
struct Worker {
    rest: Handle<Image>,
    ready: Option<Relief>,
    task: Option<Task<(Relief, Vec<u8>)>>,
    last: Vec2,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn animate(
    time: Res<Time>,
    windows: Query<&Window>,
    state: Res<GridTableState>,
    book: Res<Book>,
    mut cards: Query<(
        &mut Tilt,
        &mut Transform,
        &MeshMaterial3d<CardSurfaceMaterial>,
        Option<&GridCardVisual>,
        Has<DragGhostVisual>,
        Option<&Focus>,
        Has<Sheet>,
    )>,
    mut materials: ResMut<Assets<CardSurfaceMaterial>>,
    mut images: ResMut<Assets<Image>>,
    art: Res<CardArtEngine>,
    cache: Res<GridTextureCache>,
) {
    let p = windows
        .single()
        .ok()
        .and_then(cursor)
        .unwrap_or(Vec2::splat(-5000.));
    let dt = time.delta_secs().max(0.001);
    for (mut t, mut tf, handle, table, ghost, focus, sheet) in &mut cards {
        if sheet != book.showing() {
            continue;
        }
        if let Some(v) = table
            && ((v.side.is_none() && state.deal_time.is_some())
                || state
                    .flips
                    .iter()
                    .any(|a| Some(a.side) == v.side && Some(a.slot) == v.slot))
        {
            continue;
        }
        let rel = (p - t.center) * Vec2::new(2., -2. * CARD_W / CARD_H) / t.width;
        let target = if state.reduced_motion {
            Vec2::ZERO
        } else if ghost {
            let velocity = (p - t.center) / dt;
            t.center = p;
            (Vec2::new(0.12, -0.10) + velocity * Vec2::new(0.00055, -0.00055))
                .clamp(Vec2::NEG_ONE, Vec2::ONE)
        } else if (sheet
            || (state.drag.is_none()
                && !state.full_log_open
                && state.detail_modal.is_none()
                && !state.verdict_open))
            && rel.abs().max_element() <= if t.zoom { 1.35 } else { 1. }
        {
            rel.clamp(Vec2::NEG_ONE, Vec2::ONE)
        } else {
            Vec2::ZERO
        };
        if !ghost && t.worker.is_none() && target == t.current {
            continue;
        }
        t.current = t.current.lerp(target, 1. - (-20. * dt).exp());
        if t.current.distance(target) < 0.002 {
            t.current = target;
        }
        let tilt = t.current;
        let angle = if t.zoom { 0.24 } else { 0.18 };
        tf.rotation = Quat::from_euler(
            EulerRot::YXZ,
            tilt.x * angle,
            -tilt.y * angle,
            if ghost { -0.04 } else { 0. },
        );
        let Some(mat) = materials.get_mut(&handle.0) else {
            continue;
        };
        mat.state.x = tilt.x;
        mat.state.y = tilt.y;
        if tilt == Vec2::ZERO {
            if let Some(worker) = t.worker.take() {
                mat.face_texture = worker.rest;
            }
            continue;
        }
        if t.worker.is_none() {
            let displayed;
            let focus = if let Some(focus) = focus {
                focus
            } else {
                let Some(face) = Focus::displayed(&mat.face_texture, &cache, &state.run.catalog)
                else {
                    continue;
                };
                displayed = face;
                &displayed
            };
            let Some(chain) = art.forge_chain_for(&focus.recipe) else {
                continue;
            };
            t.worker = Some(Box::new(Worker {
                rest: mat.face_texture.clone(),
                ready: Some(Relief {
                    session: art.make_forge_session(&chain),
                    chain,
                    chrome: bake_grid_chrome_cached(&focus.spec, &art.palettes, &art.fonts(), 0.),
                }),
                last: Vec2::ZERO,
                task: None,
            }));
        }
        let worker = t.worker.as_mut().unwrap();
        if let Some(task) = worker.task.as_mut()
            && let Some((renderer, pixels)) = block_on(future::poll_once(task))
        {
            if mat.face_texture == worker.rest {
                mat.face_texture = images.add(image(pixels));
            } else if let Some(texture) = images.get_mut(&mat.face_texture) {
                texture.data = Some(pixels);
            }
            worker.ready = Some(renderer);
            worker.task = None;
        }
        if worker.last.distance(tilt) > 0.012
            && let Some(renderer) = worker.ready.take()
        {
            worker.last = tilt;
            worker.task =
                Some(AsyncComputeTaskPool::get().spawn(async move { renderer.render(tilt) }));
        }
    }
}

/// Compare the texture data before projection. A rotating static quad must fail.
#[derive(SystemParam)]
pub(super) struct WalkFaces<'w, 's> {
    cards: Query<
        'w,
        's,
        (
            &'static Tilt,
            &'static MeshMaterial3d<CardSurfaceMaterial>,
            Has<Sheet>,
        ),
    >,
    materials: Res<'w, Assets<CardSurfaceMaterial>>,
    images: Res<'w, Assets<Image>>,
}

impl WalkFaces<'_, '_> {
    pub(super) fn check_hover(&self, sheet: bool) {
        let (tilt, handle, _) = self
            .cards
            .iter()
            .find(|(t, _, in_book)| *in_book == sheet && !t.zoom && t.current.length() > 0.4)
            .expect("walk must tilt a normal-size face");
        let rest = &tilt.worker.as_ref().expect("live relief").rest;
        let active = &self.materials.get(&handle.0).unwrap().face_texture;
        let before = self.images.get(rest).unwrap().data.as_ref().unwrap();
        let after = self.images.get(active).unwrap().data.as_ref().unwrap();
        let portrait = 110 * W * 4..350 * W * 4;
        assert!(
            before[portrait.clone()] != after[portrait],
            "tilted portrait is flat"
        );
        assert!(
            before[400 * W * 4..] == after[400 * W * 4..],
            "tilt moved the text"
        );
    }
}

pub(super) fn point(window: &mut Window, p: Vec2) {
    let size = Vec2::new(window.width(), window.height());
    window.set_cursor_position(Some(
        (p - Vec2::new(960., 540.)) * fit_scale(size) + size * 0.5,
    ));
}

/// Exercise the actual input path, including letterboxing and the rear-card hit area.
pub(super) fn walk(
    runner: &mut BlackletterWalkRunner,
    commands: &mut Commands,
    book: &Book,
    keys: &mut ButtonInput<KeyCode>,
    mouse: &mut ButtonInput<MouseButton>,
    window: &mut Window,
) {
    let mut capture = |name: &str| {
        let path = runner.output_dir.join(name);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        path
    };
    match runner.step {
        17 => keys.press(KeyCode::KeyB),
        18 => {
            keys.release(KeyCode::KeyB);
            assert!(
                book.open && book.game && book.prints.len() == GridCatalog::campaign().cards.len()
            );
            point(window, tile(1) + Vec2::new(124., -125.));
        }
        19 => {
            capture("10_codex.png");
        }
        20 => {
            point(window, tile(1));
            mouse.press(MouseButton::Left);
        }
        21 => {
            mouse.release(MouseButton::Left);
            assert_eq!(book.selected, Some(1));
            point(window, Vec2::new(700., 320.));
        }
        22 => {
            capture("11_tilt.png");
        }
        23 => {
            point(window, Vec2::new(1440., 540.));
            mouse.press(MouseButton::Left);
        }
        24 => {
            mouse.release(MouseButton::Left);
            assert!(book.golden);
            runner.final_capture = Some(capture("12_golden.png"));
        }
        25 => {
            eprintln!("blackletter_walk_ok: captures=13 settled=1 codex=in-play");
            runner.done_exit_frames = 6;
        }
        _ => unreachable!(),
    }
    runner.step += 1;
    runner.wait_frames = 12;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_displayed_face_can_start_relief() {
        let catalog = GridCatalog::starter();
        let card = catalog.card("purifier").unwrap();
        let art = CardArtEngine::load_default();
        let mut images = Assets::<Image>::default();
        let mut cache = GridTextureCache::default();
        let back = cache.back(&art, &mut images, card.color, true, false);
        let face = cache.face(&art, &mut images, card, 3, true, false);
        assert!(Focus::displayed(&back, &cache, &catalog).is_none());
        let shown = Focus::displayed(&face, &cache, &catalog).unwrap();
        assert_eq!(shown.spec.id, card.id);
        assert!(shown.spec.golden && shown.spec.warded);
        assert!(!shown.spec.sealed);
    }
}
