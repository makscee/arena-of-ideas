//! The 16:9 tabletop: walnut desk, 5×2 lane sockets, the prep tray, drag-to-lane,
//! and beat-by-beat playback of the stub battle (`walk.rs`).

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use crate::{
    card_ui::{
        CARD_TEX_H, CARD_TEX_W, CardFaceCamera, CardFonts, PORT_CENTER_Y, PORT_H, PORT_W,
        spawn_card_face,
    },
    cards::{CardDef, ENEMY_TEAM, foundation_cards},
    layout::{
        self, CAM_Z, ENEMY_ROW_Y, LANE_H, LANE_W, LANES, PX_PER_UNIT, TRAY_SCALE, YOU_ROW_Y,
        lane_x, to_world, to_world_at, tray_x,
    },
    materials::{
        CardFrameMaterial, CardSurfaceMaterial, DeskMaterial, PortraitMaterial, ShadowMaterial,
        SocketMaterial,
    },
    walk::{self, Battle, Fighter, Lineup, Outcome, Side},
};

/// Card size in world units: one lane, 5:7.
pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

/// Depths: the desk sits well behind the rest plane so tilted cards never clip into it.
const DESK_Z: f32 = -0.80;
const SOCKET_Z: f32 = -0.792;
const SHADOW_Z: f32 = -0.784;
const REST_Z: f32 = 0.0;
const HOVER_Z: f32 = 0.40;
const DRAG_Z: f32 = 1.10;
const LUNGE_Z: f32 = 0.75;
const INSPECT_Z: f32 = 5.0;
const INSPECT_SCALE: f32 = 1.9;

/// Seconds per beat at 1× speed, and when a strike lands within it.
const BEAT_SECS: f32 = 0.9;
const IMPACT_AT: f32 = 0.42;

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

impl Slot {
    pub fn design_pos(self, tray_count: usize) -> Vec2 {
        match self {
            Slot::Tray(i) => Vec2::new(tray_x(i, tray_count), layout::MID_Y),
            Slot::Lane(side, lane) => Vec2::new(
                lane_x(lane),
                if side == Side::You { YOU_ROW_Y } else { ENEMY_ROW_Y },
            ),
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
    pub hp: u8,
    pub alive: bool,
    current_pos: Vec2,
    current_z: f32,
    current_scale: f32,
    rest_layer: f32,
    tilt: Vec2,
    energy: f32,
    flash: f32,
    shake: f32,
    smooth_velocity: Vec2,
    lunge: Option<Lunge>,
    is_dual: bool,
    surface_mat: Handle<CardSurfaceMaterial>,
    portrait_mat: Handle<PortraitMaterial>,
    shadow_entity: Entity,
    shadow_mat: Handle<ShadowMaterial>,
    pub face_camera: Entity,
    pub hp_text: Entity,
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

/// One played beat, as the Beat Log shows it.
#[derive(Debug, Clone)]
pub struct LogLine {
    pub round: u32,
    pub side: Side,
    pub lane: usize,
    pub attacker: &'static str,
    pub target: &'static str,
    pub damage: u8,
    pub hp_before: u8,
    pub hp_after: u8,
}

#[derive(Resource)]
pub struct Board {
    pub defs: Vec<CardDef>,
    pub phase: Phase,
    pub playing: bool,
    pub speed: f32,
    /// Run lives: [You, Enemy].
    pub lives: [u8; 2],
    pub log: Vec<LogLine>,
    pub hint: Option<(String, f32)>,
    pub hovered: Option<Entity>,
    pub inspected: Option<Entity>,
    pub dragging: Option<DragState>,
    pub drop_lane: Option<usize>,
    battle: Option<Battle>,
    /// Lane → card for each side, frozen when the fight starts: [You, Enemy].
    fighters: [[Option<Entity>; LANES]; 2],
    next_beat: usize,
    in_flight: Option<InFlight>,
    next_layer: u32,
}

pub const MAX_LIVES: u8 = 3;

impl Board {
    fn new(defs: Vec<CardDef>) -> Self {
        Self {
            defs,
            phase: Phase::Prep,
            playing: true,
            speed: 1.0,
            lives: [MAX_LIVES; 2],
            log: Vec::new(),
            hint: None,
            hovered: None,
            inspected: None,
            dragging: None,
            drop_lane: None,
            battle: None,
            fighters: [[None; LANES]; 2],
            next_beat: 0,
            in_flight: None,
            next_layer: 0,
        }
    }

    pub fn beat_count(&self) -> (usize, usize) {
        (self.next_beat, self.battle.as_ref().map_or(0, |b| b.beats.len()))
    }

    pub fn beat_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    fn flash_hint(&mut self, text: &str) {
        self.hint = Some((text.to_string(), 2.5));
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
    landed: bool,
}

/// What the dock buttons and keys ask the board to do.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardAction {
    Fight,
    TogglePause,
    Step,
    ToggleSpeed,
    Reset,
    /// Fills your lanes from the tray in order (used by `--walk`).
    AutoPlace,
}

fn side_idx(side: Side) -> usize {
    match side {
        Side::You => 0,
        Side::Enemy => 1,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn setup_board(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut frame_mats: ResMut<Assets<CardFrameMaterial>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut portrait_mats: ResMut<Assets<PortraitMaterial>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts.clone());

    // Perspective camera looking straight down at the desk; `fit_stage` fits its FOV.
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: layout::fit_fov(Vec2::new(1600.0, 900.0)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TableCamera,
    ));

    let desk_px_per_unit = PX_PER_UNIT * CAM_Z / (CAM_Z - DESK_Z);
    commands.spawn((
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
            commands.spawn((
                Mesh3d(socket_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(pos.x, pos.y, SOCKET_Z),
                LaneSocket { side, lane, mat },
            ));
        }
    }

    let card_mesh = meshes.add(Rectangle::new(CARD_W, CARD_H));
    let shadow_mesh = meshes.add(Rectangle::new(CARD_W * 1.28, CARD_H * 1.22));
    // Portrait quad a little larger than the aperture so tilting never shows a gap.
    let port_mesh = meshes.add(Rectangle::new(
        CARD_W * (PORT_W + 20.0) / CARD_TEX_W as f32,
        CARD_H * (PORT_H + 20.0) / CARD_TEX_H as f32,
    ));
    let port_center_y = CARD_H * (0.5 - PORT_CENTER_Y / CARD_TEX_H as f32);

    let defs = foundation_cards();
    let tray_count = defs.len();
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
        let face = spawn_card_face(
            &mut commands,
            &mut images,
            &mut frame_mats,
            &fonts,
            def,
            -20 - n as isize,
        );
        let surface_mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if def.is_combined() { 1.0 } else { 0.0 }),
            fx: Vec4::ZERO,
            face_texture: face.image,
        });
        let portrait_mat = portrait_mats.add(PortraitMaterial {
            params: Vec4::ZERO,
            shader: asset_server.load(def.shader_path),
        });
        let shadow_mat = shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.08, 0.58, 0.0, 0.0),
        });
        let home = to_world(slot.design_pos(tray_count));
        let shadow_entity = commands
            .spawn((
                Mesh3d(shadow_mesh.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(home.x, home.y, SHADOW_Z),
            ))
            .id();
        let rest_layer = n as f32 * 0.003;
        commands
            .spawn((
                Mesh3d(card_mesh.clone()),
                MeshMaterial3d(surface_mat.clone()),
                Transform::from_xyz(home.x, home.y, REST_Z + rest_layer)
                    .with_scale(Vec3::splat(slot.scale())),
                BoardCard {
                    def: def_idx,
                    side,
                    tray_slot,
                    slot,
                    hp: def.hp,
                    alive: true,
                    current_pos: home,
                    current_z: REST_Z + rest_layer,
                    current_scale: slot.scale(),
                    rest_layer,
                    tilt: Vec2::ZERO,
                    energy: 0.0,
                    flash: 0.0,
                    shake: 0.0,
                    smooth_velocity: Vec2::ZERO,
                    lunge: None,
                    is_dual: def.is_combined(),
                    surface_mat,
                    portrait_mat: portrait_mat.clone(),
                    shadow_entity,
                    shadow_mat,
                    face_camera: face.camera,
                    hp_text: face.hp_text,
                },
            ))
            .with_children(|card| {
                // Live WGSL portrait recessed behind the beveled aperture for real parallax.
                card.spawn((
                    Mesh3d(port_mesh.clone()),
                    MeshMaterial3d(portrait_mat),
                    Transform::from_xyz(0.0, port_center_y, -0.022),
                ));
            });
    }

    commands.insert_resource(Board::new(defs));

    commands.spawn((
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
        if !card.alive || !card_visible(&board, card) {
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
        if let Some(inspected) = board.inspected {
            board.inspected = None;
            if board.hovered == Some(inspected) || board.hovered.is_none() {
                return;
            }
        }
        if let Some((entity, _, pt)) = hit {
            let can_drag = board.phase == Phase::Prep
                && cards.get(entity).is_ok_and(|(_, c)| c.side == Side::You);
            if let Ok((_, mut card)) = cards.get_mut(entity) {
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
            && let Some(pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z) {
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
    // Tray cards sit out of the fight.
    board.phase == Phase::Prep || matches!(card.slot, Slot::Lane(..))
}

#[allow(clippy::too_many_arguments)]
pub fn apply_board_actions(
    mut actions: MessageReader<BoardAction>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut texts: Query<&mut Text>,
    mut face_cams: Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    for action in actions.read() {
        match *action {
            BoardAction::AutoPlace if board.phase == Phase::Prep => {
                let mut mine: Vec<(Entity, usize)> = cards
                    .iter()
                    .filter(|(_, c)| c.side == Side::You)
                    .map(|(e, c)| (e, c.tray_slot))
                    .collect();
                mine.sort_by_key(|(_, t)| *t);
                for (i, (e, t)) in mine.into_iter().enumerate() {
                    cards.get_mut(e).unwrap().1.slot = if i < LANES {
                        Slot::Lane(Side::You, i)
                    } else {
                        Slot::Tray(t)
                    };
                }
            }
            BoardAction::Fight if board.phase == Phase::Prep => start_fight(&mut board, &cards),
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
                reset(&mut board, &mut cards, &mut texts, &mut face_cams);
            }
            _ => {}
        }
    }
}

fn start_fight(board: &mut Board, cards: &Query<(Entity, &mut BoardCard)>) {
    let mut fighters = [[None; LANES]; 2];
    let mut lineups: [Lineup; 2] = [[None; LANES]; 2];
    for (entity, card) in cards.iter() {
        if let Slot::Lane(side, lane) = card.slot {
            let def = &board.defs[card.def];
            fighters[side_idx(side)][lane] = Some(entity);
            lineups[side_idx(side)][lane] = Some(Fighter {
                card: card.def,
                pwr: def.pwr,
                hp: def.hp,
            });
        }
    }
    if lineups[0].iter().all(|f| f.is_none()) {
        board.flash_hint("Drag at least one card into your lanes first");
        return;
    }
    board.battle = Some(walk::simulate(lineups[0], lineups[1]));
    board.fighters = fighters;
    board.phase = Phase::Battle;
    board.playing = true;
    board.next_beat = 0;
    board.in_flight = None;
    board.log.clear();
    board.inspected = None;
    board.dragging = None;
}

fn launch_beat(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
    let Some(battle) = board.battle.as_ref() else {
        return;
    };
    let Some(beat) = battle.beats.get(board.next_beat) else {
        return;
    };
    let attacker = board.fighters[side_idx(beat.side)][beat.lane];
    let target = board.fighters[side_idx(beat.side.other())][beat.target_lane];
    let (Some(attacker), Some(target)) = (attacker, target) else {
        return;
    };
    let toward = cards.get(target).map(|(_, c)| c.current_pos).unwrap_or_default();
    if let Ok((_, mut a)) = cards.get_mut(attacker) {
        a.lunge = Some(Lunge {
            toward,
            t: 0.0,
            dur: BEAT_SECS * 0.62 / board.speed,
        });
    }
    board.in_flight = Some(InFlight {
        beat: board.next_beat,
        elapsed: 0.0,
        landed: false,
    });
    board.next_beat += 1;
}

pub fn run_battle(
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut texts: Query<&mut Text>,
    mut face_cams: Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    let dt = time.delta_secs().min(0.05);
    if let Some((_, left)) = board.hint.as_mut() {
        *left -= dt;
        if *left <= 0.0 {
            board.hint = None;
        }
    }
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

    let beat = board.battle.as_ref().unwrap().beats[flight.beat].clone();
    if !flight.landed && flight.elapsed >= BEAT_SECS * IMPACT_AT {
        flight.landed = true;
        let attacker = board.fighters[side_idx(beat.side)][beat.lane].unwrap();
        let target = board.fighters[side_idx(beat.side.other())][beat.target_lane].unwrap();
        let attacker_name = board.defs[cards.get(attacker).unwrap().1.def].name;
        let (_, mut t) = cards.get_mut(target).unwrap();
        t.hp = beat.hp_after;
        t.flash = 1.0;
        t.shake = 1.0;
        if beat.killed() {
            t.alive = false;
        }
        set_hp(&t, &mut texts, &mut face_cams);
        let target_name = board.defs[t.def].name;
        board.log.push(LogLine {
            round: beat.round,
            side: beat.side,
            lane: beat.lane,
            attacker: attacker_name,
            target: target_name,
            damage: beat.damage,
            hp_before: beat.hp_before,
            hp_after: beat.hp_after,
        });
    }

    if flight.elapsed >= BEAT_SECS {
        board.in_flight = None;
        let battle = board.battle.as_ref().unwrap();
        if board.next_beat >= battle.beats.len() {
            let outcome = battle.outcome;
            board.phase = Phase::Done(outcome);
            let loser = match outcome {
                Outcome::Victory => 1,
                Outcome::Defeat => 0,
            };
            board.lives[loser] = board.lives[loser].saturating_sub(1);
        }
    } else {
        board.in_flight = Some(flight);
    }
}

fn set_hp(
    card: &BoardCard,
    texts: &mut Query<&mut Text>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    if let Ok(mut text) = texts.get_mut(card.hp_text) {
        text.0 = card.hp.to_string();
    }
    if let Ok((mut cam, mut tracker)) = face_cams.get_mut(card.face_camera) {
        tracker.wake(&mut cam);
    }
}

fn reset(
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    texts: &mut Query<&mut Text>,
    face_cams: &mut Query<(&mut Camera, &mut CardFaceCamera)>,
) {
    for (_, mut card) in cards.iter_mut() {
        let full = board.defs[card.def].hp;
        card.alive = true;
        card.lunge = None;
        card.flash = 0.0;
        if card.hp != full {
            card.hp = full;
            set_hp(&card, texts, face_cams);
        }
    }
    if board.lives.contains(&0) {
        board.lives = [MAX_LIVES; 2];
    }
    board.phase = Phase::Prep;
    board.battle = None;
    board.fighters = [[None; LANES]; 2];
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.log.clear();
    board.inspected = None;
}

/// Lane → is a living card resting there right now ([You, Enemy]); a carried card
/// no longer holds its lane.
pub fn lane_occupancy(board: &Board, cards: &Query<(Entity, &BoardCard)>) -> [[bool; LANES]; 2] {
    let carried = board
        .dragging
        .as_ref()
        .filter(|d| d.moved_far)
        .map(|d| d.entity);
    let mut occ = [[false; LANES]; 2];
    for (entity, card) in cards {
        if let Slot::Lane(side, lane) = card.slot
            && card.alive && Some(entity) != carried {
                occ[side_idx(side)][lane] = true;
            }
    }
    occ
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
    let tray_count = board.defs.len();
    let cursor = windows.single().ok().zip(cam_q.single().ok());

    for (entity, mut card, mut tf, mut vis) in &mut cards {
        let inspected = board.inspected == Some(entity);
        let dragged = board
            .dragging
            .as_ref()
            .is_some_and(|d| d.entity == entity && d.moved_far);
        let hovered = board.hovered == Some(entity) && board.phase != Phase::Battle;
        let in_play = card_visible(&board, &card);
        let gone = !card.alive || !in_play;

        let home = to_world(card.slot.design_pos(tray_count));
        let mut goal_pos = if inspected { Vec2::ZERO } else { home };
        let mut goal_z = if inspected {
            INSPECT_Z
        } else if dragged {
            DRAG_Z
        } else if hovered {
            HOVER_Z
        } else {
            REST_Z + card.rest_layer
        };
        let mut goal_scale = if gone {
            0.0
        } else if inspected {
            INSPECT_SCALE
        } else if dragged {
            1.0
        } else {
            card.slot.scale() * if hovered { 1.04 } else { 1.0 }
        };

        // Strike lunge: out toward the target and back, lifted over the other cards.
        if let Some(mut lunge) = card.lunge {
            lunge.t += dt;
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

        let hidden = gone && card.current_scale < 0.03;
        *vis = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };

        let mut goal_tilt = Vec2::ZERO;
        if dragged {
            goal_tilt = (card.smooth_velocity * 0.032).clamp(Vec2::splat(-0.85), Vec2::splat(0.85));
        } else if (hovered || inspected)
            && let Some((w, (cam, gt))) = cursor
                && let Some(pt) = cursor_on_plane_z(cam, gt, w, card.current_z) {
                    let half = Vec2::new(CARD_W, CARD_H) * 0.5 * card.current_scale;
                    let rel = (pt - card.current_pos) / half;
                    if rel.x.abs() <= 1.35 && rel.y.abs() <= 1.35 {
                        goal_tilt = rel.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
                    }
                }
        card.tilt = card.tilt.lerp(goal_tilt, tilt_smooth);

        let goal_energy = if inspected || dragged || card.lunge.is_some() {
            1.0
        } else if hovered {
            0.8
        } else {
            0.0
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
            && (mat.params.z - hl).abs() > 1e-3 {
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
