//! The 16:9 tabletop: walnut desk, 5×2 lane sockets, the prep tray, drag-to-lane, and
//! beat-by-beat playback of the battle engine's trace (`battle.rs` → `replay.rs`).
//!
//! The board keeps a [`Table`] mirror of the fight. Each beat's events land on it at the
//! beat's impact; cards then reconcile against it: stacks (top card full size, two buried
//! headers peeking above), summoned cards, HP/PWR, copied ideas. Overlays (aura tabs and
//! pop-outs, team banners, strike lances) read the same table in `aura_ui.rs`.

use std::collections::HashMap;

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::system::SystemParam,
    prelude::*,
};

use crate::{
    battle::{self, AuraScope, BattleEvent, Outcome, Side, UnitId},
    card_ui::{
        CARD_TEX_H, CARD_TEX_W, CardFaceCamera, CardFonts, CopiedIdea, PORT_CENTER_Y, PORT_H,
        PORT_W, spawn_card_face, spawn_idea_text,
    },
    cards::{CardDef, ENEMY_TEAM, TOKENS, foundation_cards, summon_card, token_card},
    layout::{
        self, CAM_Z, ENEMY_ROW_Y, LANE_H, LANE_W, LANES, PX_PER_UNIT, TRAY_SCALE, YOU_ROW_Y,
        lane_x, to_world, to_world_at, tray_x,
    },
    materials::{
        CardFrameMaterial, CardSurfaceMaterial, DeskMaterial, PortraitMaterial, ShadowMaterial,
        SocketMaterial,
    },
    presets::{self, PRESETS},
    replay::{self, Beat, BeatKind, BeatText, Table, side_idx},
};

/// Card size in world units: one lane, 5:7.
pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

/// How far each buried unit's header peeks above the one in front (design px).
pub const PEEK: f32 = 32.0;
/// Buried headers shown per stack; deeper units hide behind them under a `+N more` cap.
pub const SHOWN_BURIED: usize = 2;
/// Most cards a fanned stack lays out at once (the top ones).
const FAN_MAX: usize = 9;

/// Depths: the desk sits well behind the rest plane so tilted cards never clip into it.
const DESK_Z: f32 = -0.80;
const SOCKET_Z: f32 = -0.792;
const SHADOW_Z: f32 = -0.784;
const REST_Z: f32 = 0.0;
const BURIED_Z: f32 = 0.05;
const HOVER_Z: f32 = 0.40;
const DRAG_Z: f32 = 1.10;
const LUNGE_Z: f32 = 0.75;
const FAN_Z: f32 = 2.4;
const FAN_SCALE: f32 = 0.74;
const INSPECT_Z: f32 = 5.0;
const INSPECT_SCALE: f32 = 1.9;

/// Seconds per beat at 1× speed, and when within it the beat lands.
const STRIKE_SECS: f32 = 0.9;
const STRIKE_IMPACT: f32 = 0.42;
const IDEA_SECS: f32 = 0.75;
const IDEA_LAND: f32 = 0.3;
const ROUND_SECS: f32 = 0.45;
const FATIGUE_SECS: f32 = 0.7;
/// How long a pop-out or a lifted banner stays after its beat lands.
pub const POP_SECS: f32 = 1.5;

#[derive(Component)]
pub struct TableCamera;

#[derive(Component)]
pub struct FpsText;

/// Where a card rests when nothing is moving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Tray(usize),
    Lane(Side, usize),
}

pub fn row_y(side: Side) -> f32 {
    if side == Side::You { YOU_ROW_Y } else { ENEMY_ROW_Y }
}

impl Slot {
    pub fn design_pos(self, tray_count: usize) -> Vec2 {
        match self {
            Slot::Tray(i) => Vec2::new(tray_x(i, tray_count), layout::MID_Y),
            Slot::Lane(side, lane) => Vec2::new(lane_x(lane), row_y(side)),
        }
    }

    fn scale(self) -> f32 {
        match self {
            Slot::Tray(_) => TRAY_SCALE,
            Slot::Lane(..) => 1.0,
        }
    }
}

#[derive(Component)]
pub struct BoardCard {
    pub def: usize,
    pub side: Side,
    pub tray_slot: usize,
    pub slot: Slot,
    pub pwr: i32,
    pub hp: i32,
    pub alive: bool,
    /// The engine unit this card shows while a battle is on the table.
    pub unit: Option<UnitId>,
    /// Summoned during the fight; gone again on Reset.
    pub summoned: bool,
    /// Shows a copied or inherited idea.
    pub copied: bool,
    current_pos: Vec2,
    current_z: f32,
    current_scale: f32,
    rest_layer: f32,
    tilt: Vec2,
    energy: f32,
    flash: f32,
    shake: f32,
    /// An idea line fired: a short lift and glow.
    pulse: f32,
    smooth_velocity: Vec2,
    lunge: Option<Lunge>,
    is_dual: bool,
    surface_mat: Handle<CardSurfaceMaterial>,
    portrait_mat: Handle<PortraitMaterial>,
    shadow_entity: Entity,
    shadow_mat: Handle<ShadowMaterial>,
    pub face_camera: Entity,
    face_root: Entity,
    pub hp_text: Entity,
    pwr_text: Entity,
    pwr_halo: Entity,
    idea_box: Entity,
}

#[derive(Clone, Copy)]
struct Lunge {
    toward: Vec2,
    t: f32,
    dur: f32,
}

#[derive(Component)]
pub struct LaneSocket {
    pub side: Side,
    pub lane: usize,
    mat: Handle<SocketMaterial>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Prep,
    Battle,
    Done(Outcome),
}

/// An aura popping out over its lane (or a team banner lifting) after a beat used it.
#[derive(Debug, Clone)]
pub struct AuraPop {
    pub scope: AuraScope,
    pub aura: String,
    pub before: Option<u32>,
    pub after: Option<u32>,
    pub spent: bool,
    /// Damage it stopped on this beat's strike (`BLOCKED n`).
    pub blocked: Option<i32>,
    pub ttl: f32,
}

/// A strike's lance from attacker to target (design px), and the flash where it lands.
#[derive(Debug, Clone)]
pub struct Lance {
    pub from: Vec2,
    pub to: Vec2,
    pub blocked: bool,
    pub damage: i32,
    pub t: f32,
}

pub const LANCE_SECS: f32 = 0.55;

#[derive(Resource)]
pub struct Board {
    pub defs: Vec<CardDef>,
    tokens: Vec<CardDef>,
    /// Active playtest encounter preset (index into `presets::PRESETS`).
    pub preset: usize,
    pub phase: Phase,
    pub playing: bool,
    pub speed: f32,
    /// Run lives: [You, Enemy].
    pub lives: [u8; 2],
    /// Played beats as the Beat Log tells them, newest last.
    pub log: Vec<BeatText>,
    pub hint: Option<(String, f32)>,
    pub hovered: Option<Entity>,
    pub inspected: Option<Entity>,
    /// A stack laid out across the middle to read every unit in it.
    pub fanned: Option<(Side, usize)>,
    pub dragging: Option<DragState>,
    pub drop_lane: Option<usize>,
    /// The fight's mirror, built up beat by beat.
    pub table: Table,
    pub pops: Vec<AuraPop>,
    pub lances: Vec<Lance>,
    battle: Option<battle::Battle>,
    beats: Vec<Beat>,
    units: HashMap<UnitId, Entity>,
    /// Lane → card for each side, frozen when the fight starts: [You, Enemy].
    fighters: [[Option<Entity>; LANES]; 2],
    next_beat: usize,
    in_flight: Option<InFlight>,
    next_layer: u32,
    next_face_order: isize,
    spawns: Vec<PendingSpawn>,
    enemy_spawns: Vec<(usize, usize)>,
    ideas: Vec<(Entity, Option<CopiedIdea>)>,
}

pub const MAX_LIVES: u8 = 3;

struct PendingSpawn {
    unit: UnitId,
    def: CardDef,
    side: Side,
    lane: usize,
    pwr: i32,
    hp: i32,
    copied: Option<CopiedIdea>,
}

impl Board {
    fn new(defs: Vec<CardDef>) -> Self {
        Self {
            defs,
            tokens: TOKENS.iter().map(|&t| token_card(t)).collect(),
            preset: 0,
            phase: Phase::Prep,
            playing: true,
            speed: 1.0,
            lives: [MAX_LIVES; 2],
            log: Vec::new(),
            hint: None,
            hovered: None,
            inspected: None,
            fanned: None,
            dragging: None,
            drop_lane: None,
            table: Table::default(),
            pops: Vec::new(),
            lances: Vec::new(),
            battle: None,
            beats: Vec::new(),
            units: HashMap::new(),
            fighters: [[None; LANES]; 2],
            next_beat: 0,
            in_flight: None,
            next_layer: 0,
            next_face_order: -200,
            spawns: Vec::new(),
            enemy_spawns: Vec::new(),
            ideas: Vec::new(),
        }
    }

    pub fn beat_count(&self) -> (usize, usize) {
        (self.next_beat, self.beats.len())
    }

    pub fn beat_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    /// The beat in flight has landed (its events are on the table).
    pub fn beat_landed(&self) -> bool {
        self.in_flight.is_some_and(|f| f.landed)
    }

    fn flash_hint(&mut self, text: &str) {
        self.hint = Some((text.to_string(), 2.5));
    }

    /// A card def by the name the engine uses (a foundation card or a token).
    fn def_named(&self, name: &str) -> Option<&CardDef> {
        self.defs.iter().chain(&self.tokens).find(|d| d.name == name)
    }

    pub fn in_fight(&self) -> bool {
        self.phase != Phase::Prep
    }
}

pub struct DragState {
    pub entity: Entity,
    grab_offset: Vec2,
    start_cursor: Vec2,
    /// Only your cards in prep move; anything else is a click to inspect.
    draggable: bool,
    moved_far: bool,
}

#[derive(Clone, Copy)]
struct InFlight {
    beat: usize,
    elapsed: f32,
    dur: f32,
    land_at: f32,
    landed: bool,
}

/// What the dock buttons and keys ask the board to do.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum BoardAction {
    Fight,
    TogglePause,
    Step,
    ToggleSpeed,
    Reset,
    /// Loads a playtest encounter preset (resets to prep with that preset's teams).
    LoadPreset(usize),
    /// Fills your lanes from the tray: the named cards in order, else the first five.
    AutoPlace(Option<Vec<String>>),
    /// Fans out a stack (used by `--fan` and clicking `+N more`).
    Fan(Side, usize),
}

/// Everything needed to put a card on the table: shared meshes plus the asset stores.
#[derive(Resource, Clone)]
pub struct CardMeshes {
    card: Handle<Mesh>,
    shadow: Handle<Mesh>,
    portrait: Handle<Mesh>,
}

#[derive(SystemParam)]
pub struct CardSpawner<'w, 's> {
    commands: Commands<'w, 's>,
    asset_server: Res<'w, AssetServer>,
    images: ResMut<'w, Assets<Image>>,
    frame_mats: ResMut<'w, Assets<CardFrameMaterial>>,
    surface_mats: ResMut<'w, Assets<CardSurfaceMaterial>>,
    portrait_mats: ResMut<'w, Assets<PortraitMaterial>>,
    shadow_mats: ResMut<'w, Assets<ShadowMaterial>>,
}

struct NewCard<'a> {
    def_idx: usize,
    def: &'a CardDef,
    side: Side,
    slot: Slot,
    tray_slot: usize,
    copied: Option<&'a CopiedIdea>,
    face_order: isize,
    initial_frames: u8,
    layer: f32,
    pwr: i32,
    hp: i32,
    /// A summon: tied to its engine unit, dropped onto its stack from above.
    summon: Option<UnitId>,
}

impl CardSpawner<'_, '_> {
    fn spawn(&mut self, meshes: &CardMeshes, fonts: &CardFonts, c: NewCard) -> Entity {
        let def = c.def;
        let face = spawn_card_face(
            &mut self.commands,
            &mut self.images,
            &mut self.frame_mats,
            fonts,
            def,
            c.copied,
            c.face_order,
            c.initial_frames,
        );
        let surface_mat = self.surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if def.is_combined() { 1.0 } else { 0.0 }),
            fx: Vec4::ZERO,
            face_texture: face.image,
        });
        let portrait_mat = self.portrait_mats.add(PortraitMaterial {
            params: Vec4::ZERO,
            shader: self.asset_server.load(def.shader_path),
        });
        let shadow_mat = self.shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.08, 0.58, 0.0, 0.0),
        });
        let home = to_world(c.slot.design_pos(TRAY_COUNT));
        let (start_z, start_scale) = match c.summon {
            Some(_) => (DRAG_Z, 1.18),
            None => (REST_Z + c.layer, c.slot.scale()),
        };
        let shadow_entity = self
            .commands
            .spawn((
                Mesh3d(meshes.shadow.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(home.x, home.y, SHADOW_Z),
            ))
            .id();
        let port_center_y = CARD_H * (0.5 - PORT_CENTER_Y / CARD_TEX_H as f32);
        self.commands
            .spawn((
                Mesh3d(meshes.card.clone()),
                MeshMaterial3d(surface_mat.clone()),
                Transform::from_xyz(home.x, home.y, REST_Z + c.layer)
                    .with_scale(Vec3::splat(c.slot.scale())),
                BoardCard {
                    def: c.def_idx,
                    side: c.side,
                    tray_slot: c.tray_slot,
                    slot: c.slot,
                    pwr: c.pwr,
                    hp: c.hp,
                    alive: true,
                    unit: c.summon,
                    summoned: c.summon.is_some(),
                    copied: c.copied.is_some(),
                    current_pos: home,
                    current_z: start_z,
                    current_scale: start_scale,
                    rest_layer: c.layer,
                    tilt: Vec2::ZERO,
                    energy: 0.0,
                    flash: 0.0,
                    shake: 0.0,
                    pulse: if c.summon.is_some() { 1.0 } else { 0.0 },
                    smooth_velocity: Vec2::ZERO,
                    lunge: None,
                    is_dual: def.is_combined(),
                    surface_mat,
                    portrait_mat: portrait_mat.clone(),
                    shadow_entity,
                    shadow_mat,
                    face_camera: face.camera,
                    face_root: face.root,
                    hp_text: face.hp_text,
                    pwr_text: face.pwr_text,
                    pwr_halo: face.pwr_halo,
                    idea_box: face.idea_box,
                },
            ))
            .with_children(|card| {
                // Live WGSL portrait recessed behind the beveled aperture for real parallax.
                card.spawn((
                    Mesh3d(meshes.portrait.clone()),
                    MeshMaterial3d(portrait_mat),
                    Transform::from_xyz(0.0, port_center_y, -0.022),
                ));
            })
            .id()
    }
}

/// Cards in the prep tray (the Foundation set).
const TRAY_COUNT: usize = 12;

#[allow(clippy::too_many_arguments)]
pub fn setup_board(
    mut spawner: CardSpawner,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let fonts = CardFonts {
        serif_regular: spawner.asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: spawner.asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: spawner.asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    spawner.commands.insert_resource(fonts.clone());

    // Perspective camera looking straight down at the desk; `fit_stage` fits its FOV.
    spawner.commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: layout::fit_fov(Vec2::new(1600.0, 900.0)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TableCamera,
    ));

    let desk_px_per_unit = PX_PER_UNIT * CAM_Z / (CAM_Z - DESK_Z);
    spawner.commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(40.0, 26.0))),
        MeshMaterial3d(desk_mats.add(DeskMaterial {
            params: Vec4::new(desk_px_per_unit, 0.0, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    // Recessed sockets under all ten lanes, placed so they line up with the rest plane.
    let socket_px = Vec2::new(LANE_W + 36.0, LANE_H + 36.0);
    let socket_depth = (CAM_Z - SOCKET_Z) / CAM_Z;
    let socket_mesh = meshes.add(Rectangle::new(
        socket_px.x / PX_PER_UNIT * socket_depth,
        socket_px.y / PX_PER_UNIT * socket_depth,
    ));
    for side in [Side::Enemy, Side::You] {
        for lane in 0..LANES {
            let mat = socket_mats.add(SocketMaterial {
                params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
            });
            let pos = to_world_at(Slot::Lane(side, lane).design_pos(0), SOCKET_Z);
            spawner.commands.spawn((
                Mesh3d(socket_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(pos.x, pos.y, SOCKET_Z),
                LaneSocket { side, lane, mat },
            ));
        }
    }

    let card_meshes = CardMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.28, CARD_H * 1.22)),
        // Portrait quad a little larger than the aperture so tilting never shows a gap.
        portrait: meshes.add(Rectangle::new(
            CARD_W * (PORT_W + 20.0) / CARD_TEX_W as f32,
            CARD_H * (PORT_H + 20.0) / CARD_TEX_H as f32,
        )),
    };
    spawner.commands.insert_resource(card_meshes.clone());

    let defs = foundation_cards();
    debug_assert_eq!(defs.len(), TRAY_COUNT);
    let mut spawns: Vec<(usize, Side, Slot, usize)> = (0..defs.len())
        .map(|i| (i, Side::You, Slot::Tray(i), i))
        .collect();
    for (lane, def) in ENEMY_TEAM.iter().enumerate() {
        if let Some(def) = def {
            spawns.push((*def, Side::Enemy, Slot::Lane(Side::Enemy, lane), 0));
        }
    }

    for (n, (def_idx, side, slot, tray_slot)) in spawns.into_iter().enumerate() {
        let def = &defs[def_idx];
        spawner.spawn(
            &card_meshes,
            &fonts,
            NewCard {
                def_idx,
                def,
                side,
                slot,
                tray_slot,
                copied: None,
                face_order: -20 - n as isize,
                initial_frames: 45,
                layer: n as f32 * 0.003,
                pwr: def.pwr as i32,
                hp: def.hp as i32,
                summon: None,
            },
        );
    }

    spawner.commands.insert_resource(Board::new(defs));

    spawner.commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            left: Val::Px(12.0),
            ..default()
        },
        children![(
            Text::new("-- FPS"),
            fonts.font(&fonts.serif_bold, 12.0),
            TextColor(Color::srgba(0.86, 0.81, 0.72, 0.45)),
            FpsText,
        )],
    ));
}

fn cursor_on_plane_z(
    camera: &Camera,
    cam_gt: &GlobalTransform,
    window: &Window,
    plane_z: f32,
) -> Option<Vec2> {
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(cam_gt, cursor).ok()?;
    if ray.direction.z.abs() < 1e-5 {
        return None;
    }
    let t = (plane_z - ray.origin.z) / ray.direction.z;
    if t <= 0.0 {
        return None;
    }
    Some((ray.origin + *ray.direction * t).truncate())
}

/// Your lane under a world point on the rest plane, with a little slack around each socket.
fn your_lane_at(world: Vec2) -> Option<usize> {
    (0..LANES).find(|&lane| {
        let c = to_world(Slot::Lane(Side::You, lane).design_pos(0));
        let d = (world - c).abs();
        d.x <= (LANE_W * 0.5 + 18.0) / PX_PER_UNIT && d.y <= (LANE_H * 0.5 + 40.0) / PX_PER_UNIT
    })
}

pub fn handle_board_input(
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut actions: MessageWriter<BoardAction>,
) {
    if keys.just_pressed(KeyCode::Space) {
        actions.write(match board.phase {
            Phase::Prep => BoardAction::Fight,
            _ => BoardAction::TogglePause,
        });
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        actions.write(BoardAction::Step);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        actions.write(BoardAction::Reset);
    }
    if keys.just_pressed(KeyCode::Escape) {
        board.inspected = None;
        board.fanned = None;
    }
    for (idx, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(key) && idx < PRESETS.len() {
            actions.write(BoardAction::LoadPreset(idx));
        }
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((camera, cam_gt)) = cam_q.single() else {
        return;
    };

    // Topmost living card under the cursor, tested at each card's own depth.
    let mut hit: Option<(Entity, f32, Vec2)> = None;
    for (entity, card) in &cards {
        if !card.alive || !card_visible(&board, card) || card.current_scale < 0.05 {
            continue;
        }
        let Some(pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z) else {
            continue;
        };
        let half = Vec2::new(CARD_W, CARD_H) * 0.5 * card.current_scale;
        let d = (pt - card.current_pos).abs();
        if d.x <= half.x && d.y <= half.y && hit.is_none_or(|(_, z, _)| card.current_z > z) {
            hit = Some((entity, card.current_z, pt));
        }
    }
    board.hovered = hit.map(|(e, _, _)| e);

    if mouse.just_pressed(MouseButton::Left) {
        // A click closes what is open: the inspected card, or the fan (a card in the fan
        // is inspected from there).
        if let Some(inspected) = board.inspected.take()
            && (board.hovered == Some(inspected) || board.hovered.is_none() || board.fanned.is_none())
        {
            return;
        }
        if let Some(fan) = board.fanned {
            let in_fan = hit
                .and_then(|(e, _, _)| cards.get(e).ok())
                .and_then(|(_, c)| c.unit)
                .and_then(|id| board.table.place_of(id))
                .is_some_and(|(s, l, _)| (s, l) == fan);
            if in_fan {
                board.inspected = hit.map(|(e, _, _)| e);
            } else {
                board.fanned = None;
            }
            return;
        }
        if let Some((entity, _, pt)) = hit {
            let can_drag = board.phase == Phase::Prep
                && cards.get(entity).is_ok_and(|(_, c)| c.side == Side::You);
            if let Ok((_, mut card)) = cards.get_mut(entity) {
                if !can_drag {
                    // In a fight, a stack of two or more fans out; one card is inspected.
                    let stack = card
                        .unit
                        .and_then(|id| board.table.place_of(id))
                        .map(|(s, l, _)| (s, l));
                    match stack {
                        Some((s, l)) if board.table.stack(s, l).len() > 1 => {
                            board.fanned = Some((s, l));
                            return;
                        }
                        _ => {}
                    }
                }
                board.next_layer += 1;
                card.rest_layer = board.next_layer as f32 * 0.003;
                board.dragging = Some(DragState {
                    entity,
                    grab_offset: (card.current_pos - pt) / card.current_scale,
                    start_cursor: pt,
                    draggable: can_drag,
                    moved_far: false,
                });
            }
        }
    }

    let mut drop_lane = None;
    if let Some(drag) = board.dragging.as_mut()
        && let Ok((_, mut card)) = cards.get_mut(drag.entity)
        && let Some(pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z)
    {
        if drag.draggable && (pt - drag.start_cursor).length() > 0.08 {
            drag.moved_far = true;
        }
        if drag.moved_far {
            // Full size while carried, so you see exactly what lands in the lane.
            card.current_pos = pt + drag.grab_offset;
            drop_lane = your_lane_at(card.current_pos);
        }
    }
    board.drop_lane = drop_lane;

    if mouse.just_released(MouseButton::Left) {
        if let Some(drag) = board.dragging.take() {
            if !drag.moved_far {
                board.inspected = Some(drag.entity);
            } else {
                drop_card(&mut cards, drag.entity, drop_lane);
            }
        }
        board.drop_lane = None;
    }
}

/// Drops a carried card into one of your lanes (swapping with whoever was there),
/// or back into its tray slot.
fn drop_card(cards: &mut Query<(Entity, &mut BoardCard)>, entity: Entity, lane: Option<usize>) {
    let Ok((_, dragged)) = cards.get(entity) else {
        return;
    };
    let from = dragged.slot;
    let own_tray = Slot::Tray(dragged.tray_slot);
    let Some(lane) = lane else {
        cards.get_mut(entity).unwrap().1.slot = own_tray;
        return;
    };
    let to = Slot::Lane(Side::You, lane);
    let occupant = cards
        .iter()
        .find(|(e, c)| *e != entity && c.slot == to)
        .map(|(e, c)| (e, c.tray_slot));
    if let Some((other, other_tray)) = occupant {
        let back = match from {
            Slot::Lane(..) => from,
            Slot::Tray(_) => Slot::Tray(other_tray),
        };
        cards.get_mut(other).unwrap().1.slot = back;
    }
    cards.get_mut(entity).unwrap().1.slot = to;
}

fn card_visible(board: &Board, card: &BoardCard) -> bool {
    // Tray cards sit out of the fight; in a fight only cards the engine knows play.
    match board.phase {
        Phase::Prep => true,
        _ => card.unit.is_some(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_board_actions(
    mut actions: MessageReader<BoardAction>,
    mut commands: Commands,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut texts: Query<&mut Text>,
    mut visibility: Query<&mut Visibility, Without<BoardCard>>,
    mut face_cams: Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    for action in actions.read() {
        match action.clone() {
            BoardAction::AutoPlace(names) if board.phase == Phase::Prep => {
                let mut mine: Vec<(Entity, usize, usize)> = cards
                    .iter()
                    .filter(|(_, c)| c.side == Side::You && !c.summoned)
                    .map(|(e, c)| (e, c.tray_slot, c.def))
                    .collect();
                mine.sort_by_key(|(_, t, _)| *t);
                let lane_of = |def: usize| -> Option<usize> {
                    match &names {
                        Some(names) => names
                            .iter()
                            .position(|n| n.eq_ignore_ascii_case(board.defs[def].name)),
                        None => None,
                    }
                };
                for (i, (e, t, def)) in mine.into_iter().enumerate() {
                    let lane = if names.is_some() {
                        lane_of(def)
                    } else {
                        (i < LANES).then_some(i)
                    };
                    cards.get_mut(e).unwrap().1.slot = match lane {
                        Some(l) if l < LANES => Slot::Lane(Side::You, l),
                        _ => Slot::Tray(t),
                    };
                }
            }
            BoardAction::Fight if board.phase == Phase::Prep => start_fight(&mut board, &mut cards),
            BoardAction::TogglePause if board.phase == Phase::Battle => {
                board.playing = !board.playing;
            }
            BoardAction::Step if board.phase == Phase::Battle => {
                board.playing = false;
                if board.in_flight.is_none() {
                    launch_beat(&mut board, &mut cards);
                }
            }
            BoardAction::ToggleSpeed => {
                board.speed = if board.speed > 1.5 { 1.0 } else { 2.0 };
            }
            BoardAction::Reset => {
                reset(
                    &mut commands,
                    &mut board,
                    &mut cards,
                    &mut texts,
                    &mut visibility,
                    &mut face_cams,
                );
            }
            BoardAction::LoadPreset(idx) if idx < PRESETS.len() => {
                load_preset(
                    idx,
                    &mut commands,
                    &mut board,
                    &mut cards,
                    &mut texts,
                    &mut visibility,
                    &mut face_cams,
                );
            }
            BoardAction::Fan(side, lane) if board.in_fight() => {
                if !board.table.stack(side, lane).is_empty() {
                    board.fanned = Some((side, lane));
                }
            }
            _ => {}
        }
    }
}

fn load_preset(
    idx: usize,
    commands: &mut Commands,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    texts: &mut Query<&mut Text>,
    visibility: &mut Query<&mut Visibility, Without<BoardCard>>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    reset(commands, board, cards, texts, visibility, face_cams);
    board.preset = idx;
    board.lives = [MAX_LIVES; 2];
    board.dragging = None;
    board.drop_lane = None;
    board.enemy_spawns.clear();

    let preset = &PRESETS[idx];

    // Despawn previous enemy cards; reset all of your cards to their tray slots first.
    for (entity, mut card) in cards.iter_mut() {
        if card.summoned {
            continue;
        }
        if card.side == Side::Enemy {
            for e in [entity, card.shadow_entity, card.face_camera, card.face_root] {
                commands.entity(e).despawn();
            }
            continue;
        }
        card.slot = Slot::Tray(card.tray_slot);
    }

    // Place your preset lineup (if any) into lanes 1–5.
    for (lane, name) in preset.you.iter().enumerate() {
        let Some(name) = name else { continue };
        let Some(def_idx) = board.defs.iter().position(|d| d.name == *name) else {
            continue;
        };
        if let Some((_, mut card)) = cards
            .iter_mut()
            .find(|(_, c)| c.side == Side::You && !c.summoned && c.def == def_idx)
        {
            card.slot = Slot::Lane(Side::You, lane);
        }
    }

    // Queue the preset's enemy lineup to spawn immediately in `spawn_summons`.
    for (lane, name) in preset.enemy.iter().enumerate() {
        let Some(name) = name else { continue };
        if let Some(def_idx) = board.defs.iter().position(|d| d.name == *name) {
            board.enemy_spawns.push((def_idx, lane));
        }
    }
}

fn start_fight(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
    let mut fighters = [[None; LANES]; 2];
    let mut teams: [battle::Team; 2] = Default::default();
    for (entity, card) in cards.iter() {
        if let Slot::Lane(side, lane) = card.slot {
            fighters[side_idx(side)][lane] = Some(entity);
            teams[side_idx(side)][lane] = Some(board.defs[card.def].unit_spec());
        }
    }
    if teams[0].iter().all(|f| f.is_none()) {
        board.flash_hint("Drag at least one card into your lanes first");
        return;
    }
    presets::apply_encounter_modifiers(board.preset, &mut teams);
    let fight = battle::fight(&teams[0], &teams[1]);
    board.table = Table::new(&fight.events);
    board.beats = replay::beats(&fight.events);
    board.units.clear();
    for e in &fight.events[..replay::setup_len(&fight.events)] {
        if let BattleEvent::Placed { unit, .. } = e
            && let Some(entity) = fighters[side_idx(unit.side)][unit.lane]
        {
            board.units.insert(unit.id, entity);
            if let Ok((_, mut c)) = cards.get_mut(entity) {
                c.unit = Some(unit.id);
            }
        }
    }
    board.battle = Some(fight);
    board.fighters = fighters;
    board.phase = Phase::Battle;
    board.playing = true;
    board.next_beat = 0;
    board.in_flight = None;
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.inspected = None;
    board.fanned = None;
    board.dragging = None;
}

fn launch_beat(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
    let Some(battle) = board.battle.as_ref() else {
        return;
    };
    let Some(beat) = board.beats.get(board.next_beat) else {
        return;
    };
    let speed = board.speed;
    let (dur, land_at) = match beat.kind {
        BeatKind::Strike => (STRIKE_SECS, STRIKE_SECS * STRIKE_IMPACT),
        BeatKind::Idea => (IDEA_SECS, IDEA_LAND),
        BeatKind::Round => (ROUND_SECS, 0.0),
        BeatKind::Fatigue => (FATIGUE_SECS, 0.25),
        BeatKind::End => (0.25, 0.0),
    };
    match &battle.events[beat.range.start] {
        BattleEvent::Strike {
            attacker, target, ..
        } => {
            let toward = board
                .units
                .get(&target.id)
                .and_then(|&t| cards.get(t).ok())
                .map(|(_, c)| c.current_pos);
            if let (Some(&a), Some(toward)) = (board.units.get(&attacker.id), toward)
                && let Ok((_, mut a)) = cards.get_mut(a)
            {
                a.lunge = Some(Lunge {
                    toward,
                    t: 0.0,
                    dur: STRIKE_SECS * 0.62 / speed,
                });
            }
        }
        BattleEvent::Triggered { unit, .. } => {
            if let Some(&e) = board.units.get(&unit.id)
                && let Ok((_, mut c)) = cards.get_mut(e)
            {
                c.pulse = 1.0;
            }
        }
        _ => {}
    }
    board.in_flight = Some(InFlight {
        beat: board.next_beat,
        elapsed: 0.0,
        dur,
        land_at,
        landed: false,
    });
    board.next_beat += 1;
}

#[allow(clippy::too_many_arguments)]
pub fn run_battle(
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut texts: Query<&mut Text>,
    mut visibility: Query<&mut Visibility, Without<BoardCard>>,
    mut face_cams: Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    let dt = time.delta_secs().min(0.05);
    if let Some((_, left)) = board.hint.as_mut() {
        *left -= dt;
        if *left <= 0.0 {
            board.hint = None;
        }
    }
    let fx_dt = dt * board.speed;
    board.pops.retain_mut(|p| {
        p.ttl -= fx_dt;
        p.ttl > 0.0
    });
    board.lances.retain_mut(|l| {
        l.t += fx_dt;
        l.t < LANCE_SECS
    });
    if board.phase != Phase::Battle {
        return;
    }

    if board.in_flight.is_none() && board.playing {
        launch_beat(&mut board, &mut cards);
    }
    let Some(mut flight) = board.in_flight else {
        return;
    };
    flight.elapsed += dt * board.speed;

    if !flight.landed && flight.elapsed >= flight.land_at {
        flight.landed = true;
        land_beat(
            &mut board,
            flight.beat,
            &mut cards,
            &mut texts,
            &mut visibility,
            &mut face_cams,
        );
    }

    if flight.elapsed >= flight.dur {
        board.in_flight = None;
        if board.next_beat >= board.beats.len() {
            let outcome = board.battle.as_ref().map_or(Outcome::Draw, |b| b.outcome);
            board.phase = Phase::Done(outcome);
            let loser = match outcome {
                Outcome::Victory => Some(1),
                Outcome::Defeat => Some(0),
                Outcome::Draw => None,
            };
            if let Some(l) = loser {
                board.lives[l] = board.lives[l].saturating_sub(1);
            }
        }
    } else {
        board.in_flight = Some(flight);
    }
}

/// Applies one beat's events to the table and the cards, and starts its effects.
fn land_beat(
    board: &mut Board,
    beat_idx: usize,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    texts: &mut Query<&mut Text>,
    visibility: &mut Query<&mut Visibility, Without<BoardCard>>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    let Some(battle) = board.battle.take() else {
        return;
    };
    let beat = board.beats[beat_idx].clone();
    let events = &battle.events[beat.range.clone()];
    board.table.purge_spent();
    let blocked: Vec<(AuraScope, String, i32)> = events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Prevented {
                scope,
                aura,
                prevented,
            } => Some((*scope, aura.clone(), *prevented)),
            _ => None,
        })
        .collect();

    for e in events {
        board.table.apply(e);
        match e {
            BattleEvent::Strike {
                attacker,
                target,
                damage,
            } => {
                // Between the two stacks' resting places (the attacker is mid-lunge).
                let home = |u: &battle::UnitRef| Vec2::new(lane_x(u.lane), row_y(u.side));
                let stopped: i32 = blocked.iter().map(|b| b.2).sum();
                board.lances.push(Lance {
                    from: home(attacker),
                    to: home(target),
                    blocked: !blocked.is_empty(),
                    damage: (damage - stopped).max(0),
                    t: 0.0,
                });
            }
            BattleEvent::Damaged { unit, hp_after, .. } => {
                if let Some(&ent) = board.units.get(&unit.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.hp = *hp_after;
                    c.flash = 1.0;
                    c.shake = 1.0;
                    set_stats(&c, texts, visibility, face_cams, board.base_pwr(&c));
                }
            }
            BattleEvent::Died { unit, .. } => {
                if let Some(&ent) = board.units.get(&unit.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.alive = false;
                }
            }
            BattleEvent::Buffed {
                unit,
                pwr_after,
                hp_after,
                ..
            } => {
                if let Some(&ent) = board.units.get(&unit.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.pwr = *pwr_after;
                    c.hp = *hp_after;
                    c.pulse = c.pulse.max(0.6);
                    set_stats(&c, texts, visibility, face_cams, board.base_pwr(&c));
                }
            }
            BattleEvent::Summoned {
                unit,
                pwr,
                hp,
                inherited_from,
                strikes,
                ..
            } => {
                let def = summon_card(&unit.name, *strikes)
                    .or_else(|| board.def_named(&unit.name).cloned());
                if let Some(def) = def {
                    let copied = inherited_from.as_ref().and_then(|from| {
                        board.def_named(from).map(|src| CopiedIdea {
                            text: src.idea_text.to_string(),
                            from: from.clone(),
                            inherited: true,
                        })
                    });
                    board.spawns.push(PendingSpawn {
                        unit: unit.id,
                        def,
                        side: unit.side,
                        lane: unit.lane,
                        pwr: *pwr,
                        hp: *hp,
                        copied,
                    });
                }
            }
            BattleEvent::IdeaCopied { unit, from, .. } => {
                if let (Some(&ent), Some(src)) = (board.units.get(&unit.id), board.def_named(from))
                {
                    let copied = CopiedIdea {
                        text: src.idea_text.to_string(),
                        from: from.clone(),
                        inherited: false,
                    };
                    board.ideas.push((ent, Some(copied)));
                    if let Ok((_, mut c)) = cards.get_mut(ent) {
                        c.copied = true;
                    }
                }
            }
            BattleEvent::AuraAdded { scope, aura, .. }
            | BattleEvent::AuraUsed { scope, aura, .. }
            | BattleEvent::AuraSpent { scope, aura }
            | BattleEvent::AuraEnded { scope, aura, .. } => {
                let view = board
                    .table
                    .auras(*scope)
                    .iter()
                    .rev()
                    .find(|a| &a.name == aura)
                    .cloned();
                let blocked = blocked
                    .iter()
                    .find(|b| b.0 == *scope && &b.1 == aura)
                    .map(|b| b.2);
                board.pops.retain(|p| !(p.scope == *scope && &p.aura == aura));
                board.pops.push(AuraPop {
                    scope: *scope,
                    aura: aura.clone(),
                    before: view.as_ref().and_then(|v| v.before),
                    after: view.as_ref().and_then(|v| v.charges),
                    spent: view.as_ref().is_none_or(|v| v.spent),
                    blocked,
                    ttl: POP_SECS + 0.6,
                });
            }
            BattleEvent::Fatigue { .. } => {
                for (_, mut c) in cards.iter_mut() {
                    if c.unit.is_some() && c.alive {
                        c.shake = 0.6;
                    }
                }
            }
            _ => {}
        }
    }
    board.log.push(replay::describe(&battle.events, &beat));
    board.battle = Some(battle);
}

impl Board {
    /// PWR before buffs: the engine's base for a unit in the fight, else the printed one.
    fn base_pwr(&self, c: &BoardCard) -> i32 {
        c.unit
            .and_then(|id| self.table.units.get(&id))
            .map_or(self.defs[c.def].pwr as i32, |u| u.base_pwr)
    }
}

/// Writes a card's HP and PWR onto its face (emerald halo while PWR is above its base).
fn set_stats(
    card: &BoardCard,
    texts: &mut Query<&mut Text>,
    visibility: &mut Query<&mut Visibility, Without<BoardCard>>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
    base_pwr: i32,
) {
    for (e, v) in [(card.hp_text, card.hp), (card.pwr_text, card.pwr)] {
        if let Ok(mut text) = texts.get_mut(e) {
            let s = v.to_string();
            if text.0 != s {
                text.0 = s;
            }
        }
    }
    if let Ok(mut vis) = visibility.get_mut(card.pwr_halo) {
        *vis = if card.pwr > base_pwr {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Ok((mut cam, mut tracker)) = face_cams.get_mut(card.face_camera) {
        tracker.wake(&mut cam);
    }
}

/// Puts summoned units and preset enemy lineups on the table as real cards, and re-renders copied ideas.
pub fn spawn_summons(
    mut spawner: CardSpawner,
    meshes: Res<CardMeshes>,
    fonts: Res<CardFonts>,
    mut board: ResMut<Board>,
    cards: Query<&BoardCard>,
    mut face_cams: Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    for (def_idx, lane) in std::mem::take(&mut board.enemy_spawns) {
        let Some(def) = board.defs.get(def_idx).cloned() else {
            continue;
        };
        board.next_face_order -= 1;
        board.next_layer += 1;
        spawner.spawn(
            &meshes,
            &fonts,
            NewCard {
                def_idx,
                def: &def,
                side: Side::Enemy,
                slot: Slot::Lane(Side::Enemy, lane),
                tray_slot: 0,
                copied: None,
                face_order: board.next_face_order,
                initial_frames: 30,
                layer: board.next_layer as f32 * 0.003,
                pwr: def.pwr as i32,
                hp: def.hp as i32,
                summon: None,
            },
        );
    }

    for s in std::mem::take(&mut board.spawns) {
        board.next_face_order -= 1;
        board.next_layer += 1;
        let entity = spawner.spawn(
            &meshes,
            &fonts,
            NewCard {
                def_idx: 0,
                def: &s.def,
                side: s.side,
                slot: Slot::Lane(s.side, s.lane),
                tray_slot: usize::MAX,
                copied: s.copied.as_ref(),
                face_order: board.next_face_order,
                initial_frames: 8,
                layer: board.next_layer as f32 * 0.003,
                pwr: s.pwr,
                hp: s.hp,
                summon: Some(s.unit),
            },
        );
        board.units.insert(s.unit, entity);
    }

    for (entity, copied) in std::mem::take(&mut board.ideas) {
        let Ok(card) = cards.get(entity) else {
            continue;
        };
        let def = if card.summoned {
            // A summoned card's def lives with the token list.
            card.unit
                .and_then(|id| board.table.units.get(&id))
                .and_then(|u| board.def_named(&u.name))
                .cloned()
        } else {
            board.defs.get(card.def).cloned()
        };
        let Some(def) = def else { continue };
        let fonts = fonts.clone();
        spawner
            .commands
            .entity(card.idea_box)
            .despawn_related::<Children>()
            .with_children(|n| spawn_idea_text(n, &def, copied.as_ref(), &fonts));
        if let Ok((mut cam, mut tracker)) = face_cams.get_mut(card.face_camera) {
            tracker.wake(&mut cam);
        }
    }
}

fn reset(
    commands: &mut Commands,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    texts: &mut Query<&mut Text>,
    visibility: &mut Query<&mut Visibility, Without<BoardCard>>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    for (entity, mut card) in cards.iter_mut() {
        if card.summoned {
            for e in [entity, card.shadow_entity, card.face_camera, card.face_root] {
                commands.entity(e).despawn();
            }
            continue;
        }
        let def = &board.defs[card.def];
        card.alive = true;
        card.unit = None;
        card.lunge = None;
        card.flash = 0.0;
        card.pulse = 0.0;
        if card.copied {
            card.copied = false;
            board.ideas.push((entity, None));
        }
        if card.hp != def.hp as i32 || card.pwr != def.pwr as i32 {
            card.hp = def.hp as i32;
            card.pwr = def.pwr as i32;
            set_stats(&card, texts, visibility, face_cams, def.pwr as i32);
        }
    }
    if board.lives.contains(&0) {
        board.lives = [MAX_LIVES; 2];
    }
    board.phase = Phase::Prep;
    board.battle = None;
    board.beats.clear();
    board.table = Table::default();
    board.units.clear();
    board.spawns.clear();
    board.fighters = [[None; LANES]; 2];
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.inspected = None;
    board.fanned = None;
}

/// Lane → is a living card resting there right now ([You, Enemy]); a carried card
/// no longer holds its lane.
pub fn lane_occupancy(board: &Board, cards: &Query<(Entity, &BoardCard)>) -> [[bool; LANES]; 2] {
    if board.in_fight() {
        return std::array::from_fn(|s| std::array::from_fn(|l| !board.table.stacks[s][l].is_empty()));
    }
    let carried = board
        .dragging
        .as_ref()
        .filter(|d| d.moved_far)
        .map(|d| d.entity);
    let mut occ = [[false; LANES]; 2];
    for (entity, card) in cards {
        if let Slot::Lane(side, lane) = card.slot
            && card.alive
            && Some(entity) != carried
        {
            occ[side_idx(side)][lane] = true;
        }
    }
    occ
}

/// Where a card belongs right now: design position, depth for stacking, scale, hidden.
struct Rest {
    pos: Vec2,
    z: f32,
    scale: f32,
}

fn rest_of(board: &Board, card: &BoardCard, tray_count: usize) -> Rest {
    let base = Rest {
        pos: card.slot.design_pos(tray_count),
        z: REST_Z + card.rest_layer,
        scale: card.slot.scale(),
    };
    if !board.in_fight() {
        return base;
    }
    let Some((side, lane, depth)) = card.unit.and_then(|id| board.table.place_of(id)) else {
        return base;
    };
    if board.fanned == Some((side, lane)) && depth < FAN_MAX {
        let n = board.table.stack(side, lane).len().min(FAN_MAX);
        let span = (layout::DESIGN_W - 2.0 * layout::GUTTER - 120.0).min(196.0 * (n as f32 - 1.0));
        let step = if n > 1 { span / (n as f32 - 1.0) } else { 0.0 };
        // Top unit on the left, the bottom of the stack on the right.
        let x = layout::DESIGN_W * 0.5 - span * 0.5 + depth as f32 * step;
        return Rest {
            pos: Vec2::new(x, layout::MID_Y),
            z: FAN_Z - depth as f32 * 0.04,
            scale: FAN_SCALE,
        };
    }
    let shown = depth.min(SHOWN_BURIED);
    Rest {
        pos: Vec2::new(lane_x(lane), row_y(side) - PEEK * shown as f32),
        z: REST_Z + card.rest_layer * 0.1 - BURIED_Z * depth as f32,
        scale: 1.0,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn animate_cards(
    time: Res<Time>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    board: Res<Board>,
    mut cards: Query<(Entity, &mut BoardCard, &mut Transform, &mut Visibility)>,
    mut shadows: Query<(&mut Transform, &mut Visibility), Without<BoardCard>>,
    sockets: Query<&LaneSocket>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut portrait_mats: ResMut<Assets<PortraitMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let dt = time.delta_secs().clamp(0.0005, 0.05);
    let elapsed = time.elapsed_secs();
    let pos_smooth = 1.0 - (-18.0 * dt).exp();
    let z_smooth = 1.0 - (-22.0 * dt).exp();
    let tilt_smooth = 1.0 - (-20.0 * dt).exp();
    let vel_smooth = 1.0 - (-18.0 * dt).exp();
    let tray_count = TRAY_COUNT;
    let cursor = windows.single().ok().zip(cam_q.single().ok());

    for (entity, mut card, mut tf, mut vis) in &mut cards {
        let inspected = board.inspected == Some(entity);
        let dragged = board
            .dragging
            .as_ref()
            .is_some_and(|d| d.entity == entity && d.moved_far);
        let hovered = board.hovered == Some(entity) && board.phase == Phase::Prep;
        let in_play = card_visible(&board, &card);
        let gone = !card.alive || !in_play;
        let rest = rest_of(&board, &card, tray_count);
        let fanned = rest.z >= FAN_Z - 1.0;

        let home = if fanned {
            to_world_at(rest.pos, rest.z)
        } else {
            to_world(rest.pos)
        };
        let mut goal_pos = if inspected { Vec2::ZERO } else { home };
        let mut goal_z = if inspected {
            INSPECT_Z
        } else if dragged {
            DRAG_Z
        } else if hovered {
            HOVER_Z
        } else {
            rest.z + card.pulse * 0.25
        };
        let mut goal_scale = if gone {
            0.0
        } else if inspected {
            INSPECT_SCALE
        } else if dragged {
            1.0
        } else {
            rest.scale * if hovered { 1.04 } else { 1.0 } * (1.0 + card.pulse * 0.04)
        };

        // Strike lunge: out toward the target and back, lifted over the other cards.
        if let Some(mut lunge) = card.lunge {
            lunge.t += dt * board.speed;
            let k = (lunge.t / lunge.dur).clamp(0.0, 1.0);
            let reach = (std::f32::consts::PI * k).sin();
            let toward = lunge.toward - home;
            let dist = toward.length().max(1e-3);
            // Stop short of the target so the cards meet edge to edge.
            let travel = (dist - CARD_H * 0.62).max(dist * 0.35);
            goal_pos = home + toward / dist * travel * reach;
            goal_z = LUNGE_Z * reach;
            goal_scale = 1.0 + 0.06 * reach;
            card.lunge = (k < 1.0).then_some(lunge);
        }

        let prev_pos = card.current_pos;
        if !dragged {
            let follow = if card.lunge.is_some() { 1.0 } else { pos_smooth };
            card.current_pos = card.current_pos.lerp(goal_pos, follow);
        }
        let raw_vel = (card.current_pos - prev_pos) / dt;
        card.smooth_velocity = card.smooth_velocity.lerp(raw_vel, vel_smooth);
        card.current_z += (goal_z - card.current_z) * z_smooth;
        card.current_scale += (goal_scale - card.current_scale) * z_smooth;
        card.flash = (card.flash - dt * 2.6).max(0.0);
        card.shake = (card.shake - dt * 4.0).max(0.0);
        card.pulse = (card.pulse - dt * 2.2 * board.speed).max(0.0);

        let hidden = gone && card.current_scale < 0.03;
        *vis = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };

        let mut goal_tilt = Vec2::ZERO;
        if dragged {
            goal_tilt = (card.smooth_velocity * 0.032).clamp(Vec2::splat(-0.85), Vec2::splat(0.85));
        } else if let Some(lunge) = card.lunge {
            // Tilt into the strike, leaning toward the target.
            let toward = (lunge.toward - home).normalize_or_zero();
            let k = (lunge.t / lunge.dur).clamp(0.0, 1.0);
            goal_tilt = toward * 0.8 * (std::f32::consts::PI * k).sin();
        } else if (hovered || inspected)
            && let Some((w, (cam, gt))) = cursor
            && let Some(pt) = cursor_on_plane_z(cam, gt, w, card.current_z)
        {
            let half = Vec2::new(CARD_W, CARD_H) * 0.5 * card.current_scale;
            let rel = (pt - card.current_pos) / half;
            if rel.x.abs() <= 1.35 && rel.y.abs() <= 1.35 {
                goal_tilt = rel.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
            }
        }
        card.tilt = card.tilt.lerp(goal_tilt, tilt_smooth);

        let goal_energy = if inspected || dragged || card.lunge.is_some() || fanned {
            1.0
        } else if hovered {
            0.8
        } else {
            card.pulse
        };
        card.energy += (goal_energy - card.energy) * (1.0 - (-12.0 * dt).exp());

        let shake = Vec2::new((elapsed * 70.0).sin(), (elapsed * 53.0).cos()) * card.shake * 0.045;
        let max_angle = if inspected { 0.24 } else { 0.21 };
        let idle = if inspected { (elapsed * 1.4).sin() * 0.03 } else { 0.0 };
        tf.translation = (card.current_pos + shake).extend(card.current_z + idle);
        tf.rotation = Quat::from_euler(
            EulerRot::YXZ,
            card.tilt.x * max_angle,
            -card.tilt.y * max_angle,
            0.0,
        );
        tf.scale = Vec3::splat(card.current_scale.max(0.0001));

        if let Some(mat) = surface_mats.get_mut(&card.surface_mat) {
            mat.state = Vec4::new(
                card.tilt.x,
                card.tilt.y,
                card.energy,
                if card.is_dual { 1.0 } else { 0.0 },
            );
            mat.fx.x = card.flash;
        }
        if let Some(pmat) = portrait_mats.get_mut(&card.portrait_mat) {
            pmat.params = Vec4::new(elapsed, card.energy, card.tilt.x, card.tilt.y);
        }

        // Shadow projected onto its depth along the camera ray, so it stays under the card.
        let lift = (card.current_z - REST_Z).max(0.0);
        let proj = (CAM_Z - SHADOW_Z) / (CAM_Z - card.current_z).max(1.0);
        if let Ok((mut stf, mut svis)) = shadows.get_mut(card.shadow_entity) {
            let offset = Vec2::new(0.05, -0.09) * (1.0 + lift * 0.55);
            stf.translation = (card.current_pos * proj + offset)
                .extend(SHADOW_Z + card.rest_layer * 0.01);
            stf.scale = Vec3::splat((card.current_scale * proj * (1.0 + lift * 0.04)).max(0.0001));
            *svis = if hidden {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
        if let Some(smat) = shadow_mats.get_mut(&card.shadow_mat) {
            let softness = (0.07 + lift * 0.035).min(0.24);
            let opacity = (0.62 - lift * 0.07).clamp(0.18, 0.62);
            smat.params = Vec4::new(softness, opacity, 0.0, 0.0);
        }
    }

    for socket in &sockets {
        let hl = if socket.side == Side::You && board.drop_lane == Some(socket.lane) {
            1.0
        } else {
            0.0
        };
        if let Some(mat) = socket_mats.get_mut(&socket.mat)
            && (mat.params.z - hl).abs() > 1e-3
        {
            mat.params.z += (hl - mat.params.z) * (1.0 - (-16.0 * dt).exp());
            if (mat.params.z - hl).abs() < 0.01 {
                mat.params.z = hl;
            }
        }
    }
}

pub fn update_fps_text(diagnostics: Res<DiagnosticsStore>, mut q: Query<&mut Text, With<FpsText>>) {
    let Ok(mut text) = q.single_mut() else {
        return;
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed());
    let ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed());
    if let (Some(fps), Some(ms)) = (fps, ms) {
        text.0 = format!("{fps:.0} FPS · {ms:.1} ms");
    }
}
