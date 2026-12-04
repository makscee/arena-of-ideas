//! The 16:9 tabletop: walnut desk, 5×2 lane sockets, Pure Mode 12-round Shop + 10-card Hand +
//! unlimited `above`/`below` lane stacking + Awaken/Fusion/Discover, and beat-by-beat playback
//! of the battle engine's trace (`battle.rs` → `replay.rs`).

use std::collections::HashMap;

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::system::SystemParam,
    prelude::*,
};

use crate::{
    battle::{self, AuraScope, BattleEvent, Outcome, Side, StackedTeam, UnitId},
    card_ui::{CardArtEngine, CardFonts, CopiedIdea, RenderedCardFace},
    cards::{CardDef, TOKENS, summon_card, token_card},
    forge_ui::ForgeStudio,
    layout::{
        self, CAM_Z, ENEMY_ROW_Y, HAND_SCALE, HAND_Y, LANE_H, LANE_W, LANES, PREP_LANE_SCALE,
        PX_PER_UNIT, SHOP_SCALE, SHOP_Y, TRAY_SCALE, YOU_PREP_Y, YOU_ROW_Y, hand_x, in_sell_zone,
        lane_x, to_world, to_world_at, tray_x,
    },
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    presets::{self, PRESETS},
    pure_mode::{
        self, BUY_COST, DiscoverReason, MAX_HAND, MAX_ROUNDS, PitchPrompt, PureRun, SELL_VALUE,
        SHOP_SLOTS, build_discover, lookup_fusion, opponent_for_round, pure_card_defs,
        tier_cost, tier_num, unit_spec_for,
    },
    replay::{self, Beat, BeatKind, BeatText, Table, side_idx},
};

/// Card size in world units: one lane, 5:7.
pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

/// How far each buried (`below`) unit peeks downward beneath the card above it (design px).
pub const PEEK: f32 = 20.0;
pub const PEEK_PREP: f32 = 22.0;
/// Buried cards peeking below Top before collapsing under a clickable `+N below` cap.
pub const SHOWN_BURIED: usize = 2;
/// Most cards a fanned stack lays out at once (top first).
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
    /// Legacy Milestone 1 preset tray.
    Tray(usize),
    /// Pure Mode Gold Shop slot `0..5`.
    Shop(usize),
    /// Pure Mode 10-card Hand slot `0..10`.
    Hand(usize),
    /// One of the 5 lanes on `Side`.
    Lane(Side, usize),
}

pub fn row_y(side: Side) -> f32 {
    if side == Side::You { YOU_ROW_Y } else { ENEMY_ROW_Y }
}

impl Slot {
    pub fn design_pos(self, tray_count: usize, hand_count: usize, pure_prep: bool) -> Vec2 {
        match self {
            Slot::Tray(i) => Vec2::new(tray_x(i, tray_count), layout::MID_Y),
            Slot::Shop(i) => Vec2::new(lane_x(i), SHOP_Y),
            Slot::Hand(i) => Vec2::new(hand_x(i, hand_count.max(1)), HAND_Y),
            Slot::Lane(Side::You, lane) if pure_prep => Vec2::new(lane_x(lane), YOU_PREP_Y),
            Slot::Lane(side, lane) => Vec2::new(lane_x(lane), row_y(side)),
        }
    }

    fn scale(self, pure_prep: bool) -> f32 {
        match self {
            Slot::Tray(_) => TRAY_SCALE,
            Slot::Shop(_) => SHOP_SCALE,
            Slot::Hand(_) => HAND_SCALE,
            Slot::Lane(Side::You, _) if pure_prep => PREP_LANE_SCALE,
            Slot::Lane(..) => 1.0,
        }
    }
}

/// Drop target highlighted while dragging a card in Pure Mode Prep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    LaneAbove(usize),
    LaneBelow(usize),
    Hand,
    Sell,
    Fuse(Entity),
}

#[derive(Component)]
pub struct BoardCard {
    pub def: usize,
    pub side: Side,
    pub tray_slot: usize,
    pub slot: Slot,
    pub awoken: bool,
    pub pwr: i32,
    pub hp: i32,
    pub alive: bool,
    /// The engine unit this card shows while a battle is on the table.
    pub unit: Option<UnitId>,
    /// Summoned during the fight; gone again after the fight.
    pub summoned: bool,
    /// Shows a copied or inherited idea.
    pub copied: bool,
    copied_idea: Option<CopiedIdea>,
    pwr_buffed: bool,
    face_dirty: bool,
    art_generation: u64,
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
    shadow_entity: Entity,
    shadow_mat: Handle<ShadowMaterial>,
    face: RenderedCardFace,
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
    pub face: bool,
    pub damage: i32,
    pub t: f32,
}

pub const LANCE_SECS: f32 = 0.55;

#[derive(Resource)]
pub struct Board {
    pub defs: Vec<CardDef>,
    tokens: Vec<CardDef>,
    /// Pure Mode 12-round run state (active by default; deactivated if `--preset` is loaded).
    pub pure: PureRun,
    /// Active legacy playtest encounter preset (index into `presets::PRESETS`).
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
    /// A stack laid out across the middle to read every unit in it (works in Prep & Battle).
    pub fanned: Option<(Side, usize)>,
    pub dragging: Option<DragState>,
    pub drop_lane: Option<usize>,
    pub drop_target: Option<DropTarget>,
    pending_fuse: Option<(Entity, Entity)>,
    pending_awaken_checks: Vec<usize>,
    /// Pure Mode ordered player Hand (up to `MAX_HAND` = 10).
    pub you_hand: Vec<Entity>,
    /// Pure Mode ordered player lane stacks (bottom → top, unlimited depth).
    pub you_lanes: [Vec<Entity>; LANES],
    /// Pure Mode shop slot card entities.
    pub shop_entities: [Option<Entity>; SHOP_SLOTS],
    /// Enemy lane stacks during a fight (bottom → top).
    pub enemy_lanes: [Vec<Entity>; LANES],
    /// The fight's mirror, built up beat by beat.
    pub table: Table,
    pub pops: Vec<AuraPop>,
    pub lances: Vec<Lance>,
    battle: Option<battle::Battle>,
    beats: Vec<Beat>,
    units: HashMap<UnitId, Entity>,
    next_beat: usize,
    in_flight: Option<InFlight>,
    next_layer: u32,
    spawns: Vec<PendingSpawn>,
    ideas: Vec<(Entity, Option<CopiedIdea>)>,
}

pub const MAX_LIVES: u8 = pure_mode::STARTING_RUN_LIVES;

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
        let pure = PureRun::new(&defs, 0xA2E4_0027);
        Self {
            defs,
            tokens: TOKENS.iter().map(|&t| token_card(t)).collect(),
            pure,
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
            drop_target: None,
            pending_fuse: None,
            pending_awaken_checks: Vec::new(),
            you_hand: Vec::new(),
            you_lanes: Default::default(),
            shop_entities: [None; SHOP_SLOTS],
            enemy_lanes: Default::default(),
            table: Table::default(),
            pops: Vec::new(),
            lances: Vec::new(),
            battle: None,
            beats: Vec::new(),
            units: HashMap::new(),
            next_beat: 0,
            in_flight: None,
            next_layer: 0,
            spawns: Vec::new(),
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

    pub fn flash_hint(&mut self, text: impl Into<String>) {
        self.hint = Some((text.into(), 3.2));
    }

    /// A card def by the name the engine uses (strip leading `"★ "` or `"Awoken "` for Awoken names).
    pub fn def_named(&self, name: &str) -> Option<&CardDef> {
        let clean = name
            .strip_prefix("★ ")
            .or_else(|| name.strip_prefix("Awoken "))
            .unwrap_or(name);
        self.defs
            .iter()
            .chain(&self.tokens)
            .find(|d| d.name == clean)
    }

    pub fn in_fight(&self) -> bool {
        self.phase != Phase::Prep
    }

    pub fn pure_prep(&self) -> bool {
        self.pure.active && self.phase == Phase::Prep
    }

    pub fn modal_open(&self) -> bool {
        self.pure.active
            && (self.pure.discover.is_some()
                || self.pure.pitch.is_some()
                || self.pure.champion_open
                || self.pure.top3_open)
    }

    /// Active Tier Budget sum on your 5 lanes (Awoken keeps base Tier cost).
    pub fn board_budget_used(&self, cards: &Query<(Entity, &BoardCard)>) -> u32 {
        self.you_lanes
            .iter()
            .flatten()
            .filter_map(|&e| cards.get(e).ok())
            .map(|(_, c)| tier_cost(self.defs[c.def].tier))
            .sum()
    }

    /// Active Tier Budget sum (mutable-query variant).
    fn board_budget_used_mut(&self, cards: &Query<(Entity, &mut BoardCard)>) -> u32 {
        self.you_lanes
            .iter()
            .flatten()
            .filter_map(|&e| cards.get(e).ok())
            .map(|(_, c)| tier_cost(self.defs[c.def].tier))
            .sum()
    }

    /// Names of Awoken base cards currently owned by the player (Hand + Board).
    pub fn owned_awoken_names(&self, cards: &Query<(Entity, &BoardCard)>) -> Vec<&str> {
        self.you_hand
            .iter()
            .chain(self.you_lanes.iter().flatten())
            .filter_map(|&e| cards.get(e).ok())
            .filter(|(_, c)| c.awoken && !self.defs[c.def].is_combined())
            .map(|(_, c)| self.defs[c.def].name)
            .collect()
    }

    /// Stack depth of a lane right now (both Prep and Battle).
    pub fn lane_stack_len(&self, side: Side, lane: usize) -> usize {
        if self.in_fight() {
            self.table.stack(side, lane).len()
        } else if self.pure.active && side == Side::You {
            self.you_lanes[lane].len()
        } else {
            0
        }
    }

    /// Depth from top (0 = Top/Above) for an entity in your Prep lane stacks.
    pub fn prep_depth_of(&self, entity: Entity) -> Option<(usize, usize)> {
        for (lane, stack) in self.you_lanes.iter().enumerate() {
            if let Some(pos) = stack.iter().position(|&e| e == entity) {
                return Some((lane, stack.len() - 1 - pos));
            }
        }
        None
    }

    /// Current Battle HP `[You, Enemy]` (live from `Table` during fights, `10/10` in prep).
    pub fn current_battle_hp(&self) -> [i32; 2] {
        if self.in_fight() {
            self.table.battle_hp
        } else {
            self.pure.battle_hp
        }
    }
}

pub struct DragState {
    pub entity: Entity,
    grab_offset: Vec2,
    start_cursor: Vec2,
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

/// What the dock, shop, modals, keys, and CLI ask the board to do.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum BoardAction {
    Fight,
    TogglePause,
    Step,
    ToggleSpeed,
    Reset,
    /// Advance to the next round in Pure Mode (after a fight).
    NextRound,
    /// Start a fresh Round 1 Pure Mode run.
    NewRun,
    /// Buy a card from Pure Mode Shop slot `0..5` (3g).
    BuyShop(usize),
    /// Reroll the Pure Mode Shop (1g).
    RerollShop,
    /// Freeze or unfreeze the Pure Mode Shop (free).
    ToggleFreeze,
    /// Pick choice `0..3` from the Discover 1-of-3 reward modal.
    PickDiscover(usize),
    /// Toggle Today's Champion inspect overlay (available from Round 1).
    ToggleChampion,
    /// Toggle Top-3 Contenders overlay.
    ToggleTop3,
    /// Submit stub pitch for an undiscovered Awoken × Awoken pair.
    SubmitPitch,
    /// Close active overlays (Champion / Top 3 / Pitch).
    CloseModals,
    /// Loads a legacy Milestone 1 playtest encounter preset.
    LoadPreset(usize),
    /// Fills your lanes: in Pure Mode places Hand cards within Tier Budget; in presets uses tray.
    AutoPlace(Option<Vec<String>>),
    /// Fans out a stack (works in both Prep and Battle).
    Fan(Side, usize),
    /// Scripted CLI helpers for deterministic Pure Mode verification & captures.
    JumpRound(u32),
    DemoStack,
    DemoAwaken,
    DemoFuse { curated: bool },
    DemoCrown,
}

/// Everything needed to put a card on the table: shared meshes plus the asset stores.
#[derive(Resource, Clone)]
pub struct CardMeshes {
    card: Handle<Mesh>,
    shadow: Handle<Mesh>,
}

#[derive(SystemParam)]
pub struct CardSpawner<'w, 's> {
    pub commands: Commands<'w, 's>,
    asset_server: Res<'w, AssetServer>,
    art: Res<'w, CardArtEngine>,
    images: ResMut<'w, Assets<Image>>,
    surface_mats: ResMut<'w, Assets<CardSurfaceMaterial>>,
    shadow_mats: ResMut<'w, Assets<ShadowMaterial>>,
}

struct NewCard<'a> {
    def_idx: usize,
    def: &'a CardDef,
    side: Side,
    slot: Slot,
    tray_slot: usize,
    awoken: bool,
    copied: Option<&'a CopiedIdea>,
    layer: f32,
    pwr: i32,
    hp: i32,
    pure_prep: bool,
    hand_count: usize,
    /// Battle unit id bound to this card (pre-placed enemy ghost or mid-battle summon).
    unit: Option<UnitId>,
    /// True only for mid-battle summoned tokens (dropped from above, despawned after fight).
    is_summon: bool,
}

impl CardSpawner<'_, '_> {
    fn spawn(&mut self, meshes: &CardMeshes, c: NewCard) -> Entity {
        let def = c.def;
        let face = self.art.spawn_face(
            &mut self.images,
            def,
            c.pwr,
            c.hp,
            false,
            c.awoken,
            c.copied,
        );
        let is_dual = def.is_combined() || c.awoken;
        let surface_mat = self.surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::ZERO,
            face_texture: face.image.clone(),
        });
        let shadow_mat = self.shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.08, 0.58, 0.0, 0.0),
        });
        let home = to_world(c.slot.design_pos(TRAY_COUNT, c.hand_count, c.pure_prep));
        let base_scale = c.slot.scale(c.pure_prep);
        let (start_z, start_scale) = if c.is_summon {
            (DRAG_Z, 1.18)
        } else {
            (REST_Z + c.layer, base_scale)
        };
        let shadow_entity = self
            .commands
            .spawn((
                Mesh3d(meshes.shadow.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(home.x, home.y, SHADOW_Z),
            ))
            .id();
        self.commands
            .spawn((
                Mesh3d(meshes.card.clone()),
                MeshMaterial3d(surface_mat.clone()),
                Transform::from_xyz(home.x, home.y, REST_Z + c.layer)
                    .with_scale(Vec3::splat(base_scale)),
                BoardCard {
                    def: c.def_idx,
                    side: c.side,
                    tray_slot: c.tray_slot,
                    slot: c.slot,
                    awoken: c.awoken,
                    pwr: c.pwr,
                    hp: c.hp,
                    alive: true,
                    unit: c.unit,
                    summoned: c.is_summon,
                    copied: c.copied.is_some(),
                    copied_idea: c.copied.cloned(),
                    pwr_buffed: c.awoken,
                    face_dirty: false,
                    art_generation: self.art.reload_generation,
                    current_pos: home,
                    current_z: start_z,
                    current_scale: start_scale,
                    rest_layer: c.layer,
                    tilt: Vec2::ZERO,
                    energy: 0.0,
                    flash: 0.0,
                    shake: 0.0,
                    pulse: if c.is_summon { 1.0 } else { 0.0 },
                    smooth_velocity: Vec2::ZERO,
                    lunge: None,
                    is_dual,
                    surface_mat,
                    shadow_entity,
                    shadow_mat,
                    face,
                },
            ))
            .id()
    }
}

/// Cards in the legacy Milestone 1 prep tray (the Foundation set).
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
            let pos = to_world_at(Slot::Lane(side, lane).design_pos(0, 1, true), SOCKET_Z);
            let scale = if side == Side::You { PREP_LANE_SCALE } else { 1.0 };
            let vis = if side == Side::Enemy {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
            spawner.commands.spawn((
                Mesh3d(socket_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(scale)),
                vis,
                LaneSocket { side, lane, mat },
            ));
        }
    }

    let card_meshes = CardMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.28, CARD_H * 1.22)),
    };
    spawner.commands.insert_resource(card_meshes.clone());

    let defs = pure_card_defs();
    let mut board = Board::new(defs);
    spawn_shop_cards(&mut spawner, &card_meshes, &mut board);
    spawner.commands.insert_resource(board);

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

fn spawn_shop_cards(spawner: &mut CardSpawner, meshes: &CardMeshes, board: &mut Board) {
    let offers = board.pure.shop.clone();
    for (slot_idx, offer) in offers.iter().enumerate().take(SHOP_SLOTS) {
        if offer.sold {
            board.shop_entities[slot_idx] = None;
            continue;
        }
        let def = board.defs[offer.def_idx].clone();
        board.next_layer += 1;
        let entity = spawner.spawn(
            meshes,
            NewCard {
                def_idx: offer.def_idx,
                def: &def,
                side: Side::You,
                slot: Slot::Shop(slot_idx),
                tray_slot: slot_idx,
                awoken: false,
                copied: None,
                layer: board.next_layer as f32 * 0.002,
                pwr: def.pwr as i32,
                hp: def.hp as i32,
                pure_prep: true,
                hand_count: board.you_hand.len(),
                unit: None,
                is_summon: false,
            },
        );
        board.shop_entities[slot_idx] = Some(entity);
    }
}

fn despawn_shop_cards(
    spawner: &mut CardSpawner,
    board: &mut Board,
    cards: &Query<(Entity, &mut BoardCard)>,
) {
    for slot in &mut board.shop_entities {
        if let Some(entity) = slot.take() {
            if let Ok((_, card)) = cards.get(entity) {
                spawner.commands.entity(card.shadow_entity).despawn();
            }
            spawner.commands.entity(entity).despawn();
        }
    }
}

fn despawn_card_entity(
    spawner: &mut CardSpawner,
    entity: Entity,
    cards: &Query<(Entity, &mut BoardCard)>,
) {
    if let Ok((_, card)) = cards.get(entity) {
        spawner.commands.entity(card.shadow_entity).despawn();
    }
    spawner.commands.entity(entity).despawn();
}

fn sync_player_slots(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
    for (idx, &entity) in board.you_hand.iter().enumerate() {
        if let Ok((_, mut card)) = cards.get_mut(entity) {
            card.slot = Slot::Hand(idx);
        }
    }
    for (lane, stack) in board.you_lanes.iter().enumerate() {
        for &entity in stack {
            if let Ok((_, mut card)) = cards.get_mut(entity) {
                card.slot = Slot::Lane(Side::You, lane);
            }
        }
    }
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

fn world_to_design(world: Vec2) -> Vec2 {
    Vec2::new(
        world.x * PX_PER_UNIT + layout::DESIGN_W * 0.5,
        layout::DESIGN_H * 0.5 - world.y * PX_PER_UNIT,
    )
}

/// Your lane under a world point on the rest plane.
fn your_lane_at(world: Vec2, pure_prep: bool) -> Option<usize> {
    let scale = if pure_prep { PREP_LANE_SCALE } else { 1.0 };
    (0..LANES).find(|&lane| {
        let c = to_world(Slot::Lane(Side::You, lane).design_pos(0, 1, pure_prep));
        let d = (world - c).abs();
        d.x <= (LANE_W * scale * 0.5 + 20.0) / PX_PER_UNIT
            && d.y <= (LANE_H * scale * 0.5 + 52.0) / PX_PER_UNIT
    })
}

/// Determines the Pure Mode drop target for a dragged card at `world` on the rest plane.
fn compute_drop_target(
    board: &Board,
    cards: &Query<(Entity, &mut BoardCard)>,
    dragged: Entity,
    world: Vec2,
) -> DropTarget {
    let design = world_to_design(world);
    if in_sell_zone(design) {
        return DropTarget::Sell;
    }
    // Check Awoken + Awoken drag-to-fuse over any other owned Awoken card.
    if let Ok((_, dc)) = cards.get(dragged)
        && dc.awoken
        && !board.defs[dc.def].is_combined()
    {
        for &other in board.you_lanes.iter().flatten().chain(&board.you_hand) {
            if other == dragged {
                continue;
            }
            if let Ok((_, oc)) = cards.get(other)
                && oc.awoken
                && !board.defs[oc.def].is_combined()
            {
                let half = Vec2::new(CARD_W, CARD_H) * 0.45 * oc.current_scale.max(0.5);
                let d = (world - oc.current_pos).abs();
                if d.x <= half.x && d.y <= half.y {
                    return DropTarget::Fuse(other);
                }
            }
        }
    }
    if let Some(lane) = your_lane_at(world, true) {
        let has_other = board.you_lanes[lane].iter().any(|&e| e != dragged);
        if has_other && design.y > YOU_PREP_Y + 14.0 {
            return DropTarget::LaneBelow(lane);
        }
        return DropTarget::LaneAbove(lane);
    }
    DropTarget::Hand
}

#[allow(clippy::too_many_arguments)]
pub fn handle_board_input(
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    forge: Res<ForgeStudio>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
    mut actions: MessageWriter<BoardAction>,
) {
    if forge.open {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if board.modal_open() {
            actions.write(BoardAction::CloseModals);
        }
        board.inspected = None;
        board.fanned = None;
        return;
    }
    if board.pure.active {
        if keys.just_pressed(KeyCode::KeyC) {
            actions.write(BoardAction::ToggleChampion);
        }
        if keys.just_pressed(KeyCode::KeyT) {
            actions.write(BoardAction::ToggleTop3);
        }
        if board.phase == Phase::Prep && !board.modal_open() {
            if keys.just_pressed(KeyCode::KeyE) {
                actions.write(BoardAction::RerollShop);
            }
            if keys.just_pressed(KeyCode::KeyZ) {
                actions.write(BoardAction::ToggleFreeze);
            }
        }
    }
    if board.modal_open() {
        board.hovered = None;
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        actions.write(match board.phase {
            Phase::Prep => BoardAction::Fight,
            Phase::Battle => BoardAction::TogglePause,
            Phase::Done(_) if board.pure.active && !board.pure.run_over && board.pure.round < MAX_ROUNDS => {
                BoardAction::NextRound
            }
            Phase::Done(_) if board.pure.active => BoardAction::NewRun,
            Phase::Done(_) => BoardAction::Reset,
        });
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        actions.write(BoardAction::Step);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        if board.pure.active {
            actions.write(BoardAction::NewRun);
        } else {
            actions.write(BoardAction::Reset);
        }
    }
    if !board.pure.active {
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

    // Right-click a stacked lane in Prep or Battle to fan it.
    if mouse.just_pressed(MouseButton::Right)
        && let Some((entity, _, _)) = hit
        && let Ok((_, card)) = cards.get(entity)
        && let Slot::Lane(side, lane) = card.slot
        && board.lane_stack_len(side, lane) > 1
    {
        board.fanned = Some((side, lane));
        return;
    }

    if mouse.just_pressed(MouseButton::Left) {
        if let Some(inspected) = board.inspected.take()
            && (board.hovered == Some(inspected) || board.hovered.is_none() || board.fanned.is_none())
        {
            return;
        }
        if let Some(fan) = board.fanned {
            let in_fan = hit.and_then(|(e, _, _)| cards.get(e).ok()).is_some_and(|(e, c)| {
                if board.in_fight() {
                    c.unit
                        .and_then(|id| board.table.place_of(id))
                        .is_some_and(|(s, l, _)| (s, l) == fan)
                } else {
                    fan.0 == Side::You && board.you_lanes[fan.1].contains(&e)
                }
            });
            if in_fan {
                board.inspected = hit.map(|(e, _, _)| e);
            } else {
                board.fanned = None;
            }
            return;
        }
        if let Some((entity, _, pt)) = hit {
            // Clicking a Pure Mode Shop card buys it immediately.
            if board.pure_prep()
                && let Ok((_, c)) = cards.get(entity)
                && let Slot::Shop(slot_idx) = c.slot
            {
                actions.write(BoardAction::BuyShop(slot_idx));
                return;
            }
            let can_drag = board.phase == Phase::Prep
                && cards
                    .get(entity)
                    .is_ok_and(|(_, c)| c.side == Side::You && !matches!(c.slot, Slot::Shop(_)));
            if let Ok((_, mut card)) = cards.get_mut(entity) {
                if !can_drag {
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
    let mut drop_target = None;
    if let Some(drag_entity) = board.dragging.as_ref().map(|d| d.entity) {
        let mut carried_pos = None;
        if let Some(drag) = board.dragging.as_mut()
            && let Ok((_, mut card)) = cards.get_mut(drag_entity)
            && let Some(pt) = cursor_on_plane_z(camera, cam_gt, window, card.current_z)
        {
            if drag.draggable && (pt - drag.start_cursor).length() > 0.08 {
                drag.moved_far = true;
            }
            if drag.moved_far {
                card.current_pos = pt + drag.grab_offset;
                carried_pos = Some(card.current_pos);
            }
        }
        if let Some(pos) = carried_pos {
            if board.pure_prep() {
                let target = compute_drop_target(&board, &cards, drag_entity, pos);
                drop_lane = match target {
                    DropTarget::LaneAbove(l) | DropTarget::LaneBelow(l) => Some(l),
                    _ => None,
                };
                drop_target = Some(target);
            } else {
                drop_lane = your_lane_at(pos, false);
            }
        }
    }
    board.drop_lane = drop_lane;
    board.drop_target = drop_target;

    if mouse.just_released(MouseButton::Left) {
        if let Some(drag) = board.dragging.take() {
            if !drag.moved_far {
                board.inspected = Some(drag.entity);
            } else if board.pure_prep() {
                if let Some(target) = drop_target {
                    apply_pure_drop(&mut board, &mut cards, drag.entity, target);
                }
            } else {
                drop_card_legacy(&mut cards, drag.entity, drop_lane);
            }
        }
        board.drop_lane = None;
        board.drop_target = None;
    }
}

/// Drops a carried card in legacy Milestone 1 preset mode (swapping 1-per-lane).
fn drop_card_legacy(cards: &mut Query<(Entity, &mut BoardCard)>, entity: Entity, lane: Option<usize>) {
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
            _ => Slot::Tray(other_tray),
        };
        cards.get_mut(other).unwrap().1.slot = back;
    }
    cards.get_mut(entity).unwrap().1.slot = to;
}

/// Pure Mode drop handling: unlimited `above`/`below` lane stacking within Tier Budget,
/// free Hand↔Board moves, Sell (+1g), and Awoken+Awoken Fusion / Undiscovered-pair pitch.
fn apply_pure_drop(
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    entity: Entity,
    target: DropTarget,
) {
    match target {
        DropTarget::LaneAbove(lane) | DropTarget::LaneBelow(lane) => {
            let Ok((_, card)) = cards.get(entity) else {
                return;
            };
            let from_hand = board.you_hand.contains(&entity);
            let cost = tier_cost(board.defs[card.def].tier);
            if from_hand {
                let used = board.board_budget_used_mut(cards);
                if used + cost > board.pure.budget() {
                    board.flash_hint(format!(
                        "Over Tier Budget ({}★ > {}★) — move a card to Hand or wait for next round",
                        used + cost,
                        board.pure.budget()
                    ));
                    return;
                }
            }
            board.you_hand.retain(|&e| e != entity);
            for stack in &mut board.you_lanes {
                stack.retain(|&e| e != entity);
            }
            match target {
                DropTarget::LaneAbove(_) => board.you_lanes[lane].push(entity),
                DropTarget::LaneBelow(_) => {
                    if board.you_lanes[lane].is_empty() {
                        board.you_lanes[lane].push(entity);
                    } else {
                        let below_top = board.you_lanes[lane].len() - 1;
                        board.you_lanes[lane].insert(below_top, entity);
                    }
                }
                _ => unreachable!(),
            }
            sync_player_slots(board, cards);
        }
        DropTarget::Hand => {
            if board.you_hand.contains(&entity) {
                return;
            }
            if board.you_hand.len() >= MAX_HAND {
                board.flash_hint("Hand is full (10 / 10) — sell or place a card first");
                return;
            }
            for stack in &mut board.you_lanes {
                stack.retain(|&e| e != entity);
            }
            board.you_hand.push(entity);
            sync_player_slots(board, cards);
        }
        DropTarget::Sell => {
            // Mark alive = false and let `apply_board_actions` despawn cleanly this frame.
            if let Ok((_, mut card)) = cards.get_mut(entity) {
                let name = board.defs[card.def].name;
                board.you_hand.retain(|&e| e != entity);
                for stack in &mut board.you_lanes {
                    stack.retain(|&e| e != entity);
                }
                card.alive = false;
                card.slot = Slot::Tray(usize::MAX);
                board.pure.gold += SELL_VALUE;
                board.flash_hint(format!("Sold {name} for +{SELL_VALUE}g ({}g)", board.pure.gold));
                sync_player_slots(board, cards);
            }
        }
        DropTarget::Fuse(other) => {
            // Queue the fusion for `apply_board_actions` (runs next in the same frame!).
            board.pending_fuse = Some((entity, other));
        }
    }
}

fn card_visible(board: &Board, card: &BoardCard) -> bool {
    if !card.alive {
        return false;
    }
    match board.phase {
        Phase::Prep => {
            if board.pure.active {
                matches!(
                    card.slot,
                    Slot::Shop(_) | Slot::Hand(_) | Slot::Lane(Side::You, _)
                )
            } else {
                !matches!(card.slot, Slot::Shop(_) | Slot::Hand(_))
            }
        }
        _ => card.unit.is_some(),
    }
}

/// Checks if the player holds 3 non-Awoken copies of `def_idx` across Board + Hand.
/// If so, merges them into 1 Awoken card (doubled stats, base Tier cost) and opens a
/// `T + 1` Discover-1-of-3 reward modal!
fn check_awaken(
    spawner: &mut CardSpawner,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    def_idx: usize,
) -> bool {
    if board.defs[def_idx].is_combined() {
        return false;
    }
    let mut matches: Vec<Entity> = Vec::new();
    for &e in board.you_lanes.iter().flatten().chain(&board.you_hand) {
        if let Ok((_, c)) = cards.get(e)
            && c.alive
            && c.def == def_idx
            && !c.awoken
        {
            matches.push(e);
        }
    }
    if matches.len() < 3 {
        return false;
    }
    let keep = matches[0];
    let consume = [matches[1], matches[2]];
    for e in consume {
        board.you_hand.retain(|&x| x != e);
        for stack in &mut board.you_lanes {
            stack.retain(|&x| x != e);
        }
        despawn_card_entity(spawner, e, cards);
    }
    let def = board.defs[def_idx].clone();
    if let Ok((_, mut card)) = cards.get_mut(keep) {
        card.awoken = true;
        card.pwr = (def.pwr as i32) * 2;
        card.hp = (def.hp as i32) * 2;
        card.pwr_buffed = true;
        card.is_dual = true;
        card.pulse = 1.0;
        card.face_dirty = true;
    }
    sync_player_slots(board, cards);
    let from_tier = tier_num(def.tier);
    let target_tier = from_tier + 1;
    let prompt = build_discover(
        &board.defs,
        DiscoverReason::Awaken {
            card_name: def.name.into(),
            from_tier,
        },
        target_tier,
        &mut board.pure.rng,
    );
    board.pure.discover = Some(prompt);
    board.flash_hint(format!(
        "★ AWOKEN! {} ({}/{}, still {}★) · Discover a Tier {} card!",
        def.name,
        def.pwr * 2,
        def.hp * 2,
        tier_cost(def.tier),
        pure_mode::tier_roman(target_tier),
    ));
    true
}

fn spawn_owned_card(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    def_idx: usize,
    awoken: bool,
    target_lane: Option<usize>,
) -> Entity {
    let def = board.defs[def_idx].clone();
    let mult = if awoken { 2 } else { 1 };
    let slot = match target_lane {
        Some(lane) => Slot::Lane(Side::You, lane),
        None => Slot::Hand(board.you_hand.len()),
    };
    board.next_layer += 1;
    let entity = spawner.spawn(
        meshes,
        NewCard {
            def_idx,
            def: &def,
            side: Side::You,
            slot,
            tray_slot: 0,
            awoken,
            copied: None,
            layer: board.next_layer as f32 * 0.002,
            pwr: def.pwr as i32 * mult,
            hp: def.hp as i32 * mult,
            pure_prep: board.pure_prep(),
            hand_count: (board.you_hand.len() + 1).max(1),
            unit: None,
            is_summon: false,
        },
    );
    match target_lane {
        Some(lane) => board.you_lanes[lane].push(entity),
        None => board.you_hand.push(entity),
    }
    entity
}

fn try_fuse_pair(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    a: Entity,
    b: Entity,
) {
    let (Ok((_, ca)), Ok((_, cb))) = (cards.get(a), cards.get(b)) else {
        return;
    };
    if !ca.awoken || !cb.awoken {
        return;
    }
    let name_a = board.defs[ca.def].name.to_string();
    let name_b = board.defs[cb.def].name.to_string();
    let target_lane = board
        .you_lanes
        .iter()
        .position(|s| s.contains(&b));
    let Some(recipe) = lookup_fusion(&name_a, &name_b) else {
        board.pure.pitch = Some(PitchPrompt {
            parent_a: name_a.clone(),
            parent_b: name_b.clone(),
            pitched: false,
        });
        board.flash_hint(format!(
            "Undiscovered pair ({name_a} × {name_b}) — pitch this fusion!"
        ));
        return;
    };
    let Some(res_idx) = board.defs.iter().position(|d| d.name == recipe.result) else {
        return;
    };
    for e in [a, b] {
        board.you_hand.retain(|&x| x != e);
        for stack in &mut board.you_lanes {
            stack.retain(|&x| x != e);
        }
        despawn_card_entity(spawner, e, cards);
    }
    // Place fused card on target lane if within Tier Budget, otherwise cleanly into Hand.
    let res_cost = tier_cost(board.defs[res_idx].tier);
    let place_lane = target_lane.filter(|_| {
        board.board_budget_used_mut(cards) + res_cost <= board.pure.budget()
    });
    let fused = spawn_owned_card(spawner, meshes, board, res_idx, false, place_lane);
    if let Ok((_, mut fc)) = cards.get_mut(fused) {
        fc.pulse = 1.0;
    }
    sync_player_slots(board, cards);
    let prompt = build_discover(
        &board.defs,
        DiscoverReason::Fusion {
            card_name: recipe.result.into(),
            fusion_tier: recipe.result_tier,
        },
        recipe.result_tier,
        &mut board.pure.rng,
    );
    board.pure.discover = Some(prompt);
    board.flash_hint(format!(
        "✦ FUSED {} (Tier {})! Discover a Tier {} card!",
        recipe.result,
        pure_mode::tier_roman(recipe.result_tier),
        pure_mode::tier_roman(recipe.result_tier),
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn apply_board_actions(
    mut actions: MessageReader<BoardAction>,
    mut spawner: CardSpawner,
    meshes: Res<CardMeshes>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
) {
    // Clean up any cards sold via drag drop in `handle_board_input`.
    let dead_sold: Vec<(Entity, Entity)> = cards
        .iter()
        .filter(|(_, c)| !c.alive && c.slot == Slot::Tray(usize::MAX))
        .map(|(e, c)| (e, c.shadow_entity))
        .collect();
    for (e, s) in dead_sold {
        spawner.commands.entity(s).despawn();
        spawner.commands.entity(e).despawn();
    }

    // Process deferred Awaken checks & Awoken+Awoken fusions (runs after previous frame's
    // Commands::spawn flushed so newly spawned cards are live in `cards` query).
    let awaken_checks = std::mem::take(&mut board.pending_awaken_checks);
    for def_idx in awaken_checks {
        check_awaken(&mut spawner, &mut board, &mut cards, def_idx);
    }

    if let Some((a, b)) = board.pending_fuse.take() {
        try_fuse_pair(&mut spawner, &meshes, &mut board, &mut cards, a, b);
    }

    for action in actions.read().cloned().collect::<Vec<_>>() {
        match action {
            BoardAction::BuyShop(slot_idx) if board.pure_prep() => {
                if slot_idx >= board.pure.shop.len() || board.pure.shop[slot_idx].sold {
                    continue;
                }
                if board.pure.gold < BUY_COST {
                    let g = board.pure.gold;
                    board.flash_hint(format!("Need {BUY_COST}g to buy (have {g}g)"));
                    continue;
                }
                if board.you_hand.len() >= MAX_HAND {
                    board.flash_hint("Hand is full (10 / 10) — place or sell a card first");
                    continue;
                }
                let def_idx = board.pure.shop[slot_idx].def_idx;
                board.pure.gold -= BUY_COST;
                board.pure.shop[slot_idx].sold = true;
                if let Some(shop_ent) = board.shop_entities[slot_idx].take() {
                    despawn_card_entity(&mut spawner, shop_ent, &cards);
                }
                let name = board.defs[def_idx].name;
                spawn_owned_card(&mut spawner, &meshes, &mut board, def_idx, false, None);
                sync_player_slots(&mut board, &mut cards);
                board.pending_awaken_checks.push(def_idx);
                let g = board.pure.gold;
                board.flash_hint(format!("Bought {name} (−{BUY_COST}g · {g}g left)"));
            }
            BoardAction::RerollShop if board.pure_prep() => {
                let defs = board.defs.clone();
                if board.pure.reroll(&defs) {
                    despawn_shop_cards(&mut spawner, &mut board, &cards);
                    spawn_shop_cards(&mut spawner, &meshes, &mut board);
                    let g = board.pure.gold;
                    board.flash_hint(format!("Rerolled shop (−1g · {g}g left)"));
                } else {
                    board.flash_hint("Need 1g to reroll");
                }
            }
            BoardAction::ToggleFreeze if board.pure_prep() => {
                board.pure.toggle_freeze();
                let msg = if board.pure.frozen {
                    "Shop frozen (free) — preserved into next round"
                } else {
                    "Shop unfrozen"
                };
                board.flash_hint(msg);
            }
            BoardAction::PickDiscover(choice_idx) if board.pure.active => {
                let Some(prompt) = board.pure.discover.take() else {
                    continue;
                };
                let idx = choice_idx.min(2);
                let def_idx = prompt.choices[idx];
                if board.you_hand.len() >= MAX_HAND {
                    board.flash_hint("Hand full — reward skipped");
                    continue;
                }
                let name = board.defs[def_idx].name;
                spawn_owned_card(&mut spawner, &meshes, &mut board, def_idx, false, None);
                sync_player_slots(&mut board, &mut cards);
                board.pending_awaken_checks.push(def_idx);
                board.flash_hint(format!("Discovered {name} → added to Hand"));
            }
            BoardAction::ToggleChampion if board.pure.active => {
                board.pure.champion_open = !board.pure.champion_open;
                if board.pure.champion_open {
                    board.pure.top3_open = false;
                }
            }
            BoardAction::ToggleTop3 if board.pure.active => {
                board.pure.top3_open = !board.pure.top3_open;
                if board.pure.top3_open {
                    board.pure.champion_open = false;
                }
            }
            BoardAction::SubmitPitch if board.pure.active => {
                if let Some(pitch) = board.pure.pitch.as_mut() {
                    pitch.pitched = true;
                    let pair = (pitch.parent_a.clone(), pitch.parent_b.clone());
                    board.pure.pitches_logged.push(pair.clone());
                    board.flash_hint(format!(
                        "Pitch logged (stub): {} × {} — thank you!",
                        pair.0, pair.1
                    ));
                }
            }
            BoardAction::CloseModals => {
                board.pure.champion_open = false;
                board.pure.top3_open = false;
                board.pure.pitch = None;
            }
            BoardAction::NextRound if board.pure.active && matches!(board.phase, Phase::Done(_)) => {
                if board.pure.run_over {
                    new_pure_run(&mut spawner, &meshes, &mut board, &mut cards);
                } else {
                    advance_pure_round(&mut spawner, &meshes, &mut board, &mut cards);
                }
            }
            BoardAction::NewRun => {
                new_pure_run(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::AutoPlace(names) if board.phase == Phase::Prep => {
                if board.pure.active {
                    auto_place_pure(&mut board, &mut cards);
                } else {
                    auto_place_legacy(&mut board, &mut cards, names);
                }
            }
            BoardAction::Fight if board.phase == Phase::Prep => {
                if board.pure.active {
                    start_pure_fight(&mut spawner, &meshes, &mut board, &mut cards);
                } else {
                    start_legacy_fight(&mut board, &mut cards);
                }
            }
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
                if board.pure.active {
                    return_to_pure_prep(&mut spawner, &meshes, &mut board, &mut cards);
                } else {
                    reset_legacy(&mut spawner.commands, &mut board, &mut cards);
                }
            }
            BoardAction::LoadPreset(idx) if idx < PRESETS.len() => {
                load_preset(idx, &mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::Fan(side, lane) => {
                if board.lane_stack_len(side, lane) > 0 {
                    board.fanned = Some((side, lane));
                }
            }
            BoardAction::JumpRound(r) if board.pure.active => {
                return_to_pure_prep(&mut spawner, &meshes, &mut board, &mut cards);
                let defs = board.defs.clone();
                board.pure.jump_to_round(&defs, r);
                despawn_shop_cards(&mut spawner, &mut board, &cards);
                spawn_shop_cards(&mut spawner, &meshes, &mut board);
            }
            BoardAction::DemoStack => {
                setup_demo_stack(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::DemoAwaken => {
                setup_demo_awaken(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::DemoFuse { curated } => {
                setup_demo_fuse(&mut spawner, &meshes, &mut board, &mut cards, curated);
            }
            BoardAction::DemoCrown => {
                setup_demo_crown(&mut spawner, &meshes, &mut board, &mut cards);
            }
            _ => {}
        }
    }
}

fn auto_place_pure(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
    let hand = board.you_hand.clone();
    let mut lane = 0usize;
    for entity in hand {
        let Ok((_, card)) = cards.get(entity) else {
            continue;
        };
        let cost = tier_cost(board.defs[card.def].tier);
        if board.board_budget_used_mut(cards) + cost > board.pure.budget() {
            continue;
        }
        board.you_hand.retain(|&e| e != entity);
        board.you_lanes[lane % LANES].push(entity);
        lane += 1;
    }
    sync_player_slots(board, cards);
}

fn auto_place_legacy(
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    names: Option<Vec<String>>,
) {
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

fn clear_all_cards(
    spawner: &mut CardSpawner,
    board: &mut Board,
    cards: &Query<(Entity, &mut BoardCard)>,
) {
    for (entity, card) in cards.iter() {
        spawner.commands.entity(card.shadow_entity).despawn();
        spawner.commands.entity(entity).despawn();
    }
    board.you_hand.clear();
    board.you_lanes = Default::default();
    board.enemy_lanes = Default::default();
    board.shop_entities = [None; SHOP_SLOTS];
    board.units.clear();
    board.spawns.clear();
    board.ideas.clear();
}

fn new_pure_run(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    clear_all_cards(spawner, board, cards);
    let next_seed = board.pure.rng.wrapping_add(0x1337);
    let defs = board.defs.clone();
    board.pure = PureRun::new(&defs, next_seed);
    board.phase = Phase::Prep;
    board.lives = [MAX_LIVES; 2];
    board.battle = None;
    board.beats.clear();
    board.table = Table::default();
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.inspected = None;
    board.fanned = None;
    board.dragging = None;
    board.drop_lane = None;
    board.drop_target = None;
    spawn_shop_cards(spawner, meshes, board);
    board.flash_hint("New 12-Round Pure Mode run · 4g · 2★ Budget · 10 Battle HP · 3 Lives");
}

fn return_to_pure_prep(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    for (entity, mut card) in cards.iter_mut() {
        if card.summoned || card.side == Side::Enemy {
            spawner.commands.entity(card.shadow_entity).despawn();
            spawner.commands.entity(entity).despawn();
            continue;
        }
        let def = &board.defs[card.def];
        let mult = if card.awoken { 2 } else { 1 };
        let base_pwr = def.pwr as i32 * mult;
        let base_hp = def.hp as i32 * mult;
        card.alive = true;
        card.unit = None;
        card.lunge = None;
        card.flash = 0.0;
        card.pulse = 0.0;
        if card.copied {
            card.copied = false;
            card.copied_idea = None;
            card.face_dirty = true;
        }
        if card.hp != base_hp || card.pwr != base_pwr || card.pwr_buffed != card.awoken {
            card.hp = base_hp;
            card.pwr = base_pwr;
            card.pwr_buffed = card.awoken;
            card.face_dirty = true;
        }
    }
    board.enemy_lanes = Default::default();
    board.phase = Phase::Prep;
    board.battle = None;
    board.beats.clear();
    board.table = Table::default();
    board.pure.battle_hp = [pure_mode::STARTING_BATTLE_HP; 2];
    board.units.clear();
    board.spawns.clear();
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.inspected = None;
    board.fanned = None;
    if board.shop_entities.iter().all(|s| s.is_none()) {
        spawn_shop_cards(spawner, meshes, board);
    }
}

fn advance_pure_round(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    return_to_pure_prep(spawner, meshes, board, cards);
    let defs = board.defs.clone();
    if board.pure.advance_round(&defs) {
        despawn_shop_cards(spawner, board, cards);
        spawn_shop_cards(spawner, meshes, board);
        let note = if board.pure.round == MAX_ROUNDS {
            format!(
                "ROUND 12 CROWN FIGHT! {}g · {}★ Budget · Facing Today's Champion!",
                board.pure.gold,
                board.pure.budget()
            )
        } else {
            format!(
                "Round {} / {MAX_ROUNDS} · {}g · {}★ Budget · Shop T{}",
                board.pure.round,
                board.pure.gold,
                board.pure.budget(),
                board.pure.unlocked_tier()
            )
        };
        board.flash_hint(note);
    }
}

fn start_pure_fight(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    let mut you_team: StackedTeam = Default::default();
    for (lane, lane_team) in you_team.iter_mut().enumerate() {
        for &entity in &board.you_lanes[lane] {
            if let Ok((_, card)) = cards.get(entity) {
                lane_team.push(unit_spec_for(&board.defs[card.def], card.awoken));
            }
        }
    }
    if you_team.iter().all(|s| s.is_empty()) {
        board.flash_hint("Buy cards from the Shop and drag at least one into your lanes first");
        return;
    }

    // Run deterministic Pure Mode battle first so we have exact UnitIds before spawning enemy cards.
    let ghost = opponent_for_round(&board.defs, board.pure.round);
    let enemy_team = ghost.to_stacked_team(&board.defs);
    let fight = battle::fight_pure(&you_team, &enemy_team);
    board.table = Table::new(&fight.events);
    board.beats = replay::beats(&fight.events);
    board.units.clear();
    board.enemy_lanes = Default::default();

    // Collect Placed UnitIds per (side, lane) in bottom → top order.
    let mut placed_ids: [[Vec<UnitId>; LANES]; 2] = Default::default();
    for e in &fight.events[..replay::setup_len(&fight.events)] {
        if let BattleEvent::Placed { unit, .. } = e {
            placed_ids[side_idx(unit.side)][unit.lane].push(unit.id);
        }
    }

    // Bind your existing BoardCard entities to their battle UnitIds.
    for (lane, lane_ids) in placed_ids[0].iter().enumerate() {
        for (idx, &uid) in lane_ids.iter().enumerate() {
            if let Some(&entity) = board.you_lanes[lane].get(idx) {
                board.units.insert(uid, entity);
                if let Ok((_, mut c)) = cards.get_mut(entity) {
                    c.unit = Some(uid);
                }
            }
        }
    }

    // Reveal and spawn the Enemy ghost's cards directly with their assigned UnitIds (no deferred gap!).
    for (lane, ghost_lane) in ghost.lanes.iter().enumerate() {
        for (idx, gu) in ghost_lane.iter().enumerate() {
            let def = board.defs[gu.def_idx].clone();
            let mult = if gu.awoken { 2 } else { 1 };
            let uid = placed_ids[1][lane].get(idx).copied();
            board.next_layer += 1;
            let ent = spawner.spawn(
                meshes,
                NewCard {
                    def_idx: gu.def_idx,
                    def: &def,
                    side: Side::Enemy,
                    slot: Slot::Lane(Side::Enemy, lane),
                    tray_slot: 0,
                    awoken: gu.awoken,
                    copied: None,
                    layer: board.next_layer as f32 * 0.002,
                    pwr: def.pwr as i32 * mult,
                    hp: def.hp as i32 * mult,
                    pure_prep: false,
                    hand_count: 1,
                    unit: uid,
                    is_summon: false,
                },
            );
            if let Some(uid) = uid {
                board.units.insert(uid, ent);
            }
            board.enemy_lanes[lane].push(ent);
        }
    }

    board.battle = Some(fight);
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
    board.drop_lane = None;
    board.drop_target = None;
    board.pure.champion_open = false;
    board.pure.top3_open = false;
}

fn load_preset(
    idx: usize,
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    clear_all_cards(spawner, board, cards);
    board.pure.active = false;
    board.preset = idx;
    board.phase = Phase::Prep;
    board.lives = [MAX_LIVES; 2];
    board.battle = None;
    board.beats.clear();
    board.table = Table::default();
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.inspected = None;
    board.fanned = None;
    board.dragging = None;
    board.drop_lane = None;
    board.drop_target = None;

    let preset = &PRESETS[idx];
    for i in 0..TRAY_COUNT {
        let def = board.defs[i].clone();
        let lane = preset
            .you
            .iter()
            .position(|n| n.is_some_and(|name| name == def.name));
        let slot = match lane {
            Some(l) => Slot::Lane(Side::You, l),
            None => Slot::Tray(i),
        };
        spawner.spawn(
            meshes,
            NewCard {
                def_idx: i,
                def: &def,
                side: Side::You,
                slot,
                tray_slot: i,
                awoken: false,
                copied: None,
                layer: i as f32 * 0.003,
                pwr: def.pwr as i32,
                hp: def.hp as i32,
                pure_prep: false,
                hand_count: 1,
                unit: None,
                is_summon: false,
            },
        );
    }
    for (lane, name) in preset.enemy.iter().enumerate() {
        let Some(name) = name else { continue };
        let Some(def_idx) = board.defs.iter().position(|d| d.name == *name) else {
            continue;
        };
        let def = board.defs[def_idx].clone();
        board.next_layer += 1;
        spawner.spawn(
            meshes,
            NewCard {
                def_idx,
                def: &def,
                side: Side::Enemy,
                slot: Slot::Lane(Side::Enemy, lane),
                tray_slot: 0,
                awoken: false,
                copied: None,
                layer: board.next_layer as f32 * 0.003,
                pwr: def.pwr as i32,
                hp: def.hp as i32,
                pure_prep: false,
                hand_count: 1,
                unit: None,
                is_summon: false,
            },
        );
    }
}

fn start_legacy_fight(board: &mut Board, cards: &mut Query<(Entity, &mut BoardCard)>) {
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

// ---------------------------------------------------------------------------
// Scripted CLI demo builders (for headless m4 captures & automated walk)
// ---------------------------------------------------------------------------

fn def_by_name(defs: &[CardDef], name: &str) -> usize {
    defs.iter().position(|d| d.name == name).unwrap_or(0)
}

fn setup_demo_stack(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    let defs = board.defs.clone();
    board.pure.jump_to_round(&defs, 5); // 8g, 6★ budget, Shop T2
    despawn_shop_cards(spawner, board, cards);
    spawn_shop_cards(spawner, meshes, board);
    // Stack 4 cards in Lane 1 (bottom→top: Knight, Dragon Egg, Archer, Dual Wielder = 4★),
    // plus Captain (2★) in Lane 3 = 6★ total (exact Round 5 Tier Budget!).
    for name in ["Knight", "Dragon Egg", "Archer", "Dual Wielder"] {
        let idx = def_by_name(&board.defs, name);
        spawn_owned_card(spawner, meshes, board, idx, false, Some(0));
    }
    let cap = def_by_name(&board.defs, "Captain");
    spawn_owned_card(spawner, meshes, board, cap, false, Some(2));
    // Also place 3 cards in Hand to show Hand + Board together.
    for name in ["Reaper", "Beastmaster", "Mimic"] {
        let idx = def_by_name(&board.defs, name);
        spawn_owned_card(spawner, meshes, board, idx, false, None);
    }
    sync_player_slots(board, cards);
}

fn setup_demo_awaken(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    let k = def_by_name(&board.defs, "Knight");
    spawn_owned_card(spawner, meshes, board, k, false, Some(0));
    spawn_owned_card(spawner, meshes, board, k, false, None);
    spawn_owned_card(spawner, meshes, board, k, false, None);
    sync_player_slots(board, cards);
    // Checked next frame once Commands::spawn has flushed!
    board.pending_awaken_checks.push(k);
}

fn setup_demo_fuse(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    curated: bool,
) {
    new_pure_run(spawner, meshes, board, cards);
    let defs = board.defs.clone();
    board.pure.jump_to_round(&defs, 4); // 7g, 5★ budget
    despawn_shop_cards(spawner, board, cards);
    spawn_shop_cards(spawner, meshes, board);
    let a_name = "Knight";
    let b_name = if curated { "Archer" } else { "Dragon Egg" };
    let a = spawn_owned_card(spawner, meshes, board, def_by_name(&board.defs, a_name), true, Some(0));
    let b = spawn_owned_card(spawner, meshes, board, def_by_name(&board.defs, b_name), true, None);
    sync_player_slots(board, cards);
    // Resolved next frame once Commands::spawn has flushed!
    board.pending_fuse = Some((b, a));
}

fn setup_demo_crown(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    let defs = board.defs.clone();
    board.pure.jump_to_round(&defs, MAX_ROUNDS); // Round 12 Crown Fight, 10g, 12★ budget
    despawn_shop_cards(spawner, board, cards);
    spawn_shop_cards(spawner, meshes, board);
    // Build a 12★ counter-board exploiting Champion's open Lane 5:
    // Lane 1: Awoken Knight (1★) + Pack Leader (3★)
    // Lane 2: Awoken Captain (2★)
    // Lane 3: Vanguard Bow (2★)
    // Lane 4: Awoken Dual Wielder (1★) + Awoken Archer (1★)
    // Lane 5: Awoken Dual Wielder (1★) + Awoken Dual Wielder (1★) — straight unopposed face hits!
    let placements: [(usize, &str, bool); 8] = [
        (0, "Knight", true),
        (0, "Pack Leader", false),
        (1, "Captain", true),
        (2, "Vanguard Bow", false),
        (3, "Archer", true),
        (3, "Dual Wielder", true),
        (4, "Dual Wielder", true),
        (4, "Dual Wielder", true),
    ];
    for (lane, name, awoken) in placements {
        let idx = def_by_name(&board.defs, name);
        spawn_owned_card(spawner, meshes, board, idx, awoken, Some(lane));
    }
    sync_player_slots(board, cards);
}

// ---------------------------------------------------------------------------
// Battle playback
// ---------------------------------------------------------------------------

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
        BattleEvent::FaceStrike {
            attacker, defender, ..
        } => {
            let toward = to_world(Vec2::new(lane_x(attacker.lane), row_y(*defender)));
            if let Some(&a) = board.units.get(&attacker.id)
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

pub fn run_battle(
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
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
        land_beat(&mut board, flight.beat, &mut cards);
    }

    if flight.elapsed >= flight.dur {
        board.in_flight = None;
        if board.next_beat >= board.beats.len() {
            let outcome = board.battle.as_ref().map_or(Outcome::Draw, |b| b.outcome);
            board.phase = Phase::Done(outcome);
            if board.pure.active {
                if outcome == Outcome::Defeat {
                    board.lives[0] = board.lives[0].saturating_sub(1);
                    if board.lives[0] == 0 {
                        board.pure.run_over = true;
                    }
                } else if outcome == Outcome::Victory && board.pure.round == MAX_ROUNDS {
                    board.pure.champion_beaten = true;
                    let summary: Vec<String> = board
                        .you_lanes
                        .iter()
                        .filter_map(|s| s.last())
                        .filter_map(|&e| cards.get(e).ok())
                        .map(|(_, c)| {
                            let n = board.defs[c.def].name;
                            if c.awoken { format!("★{n}") } else { n.to_string() }
                        })
                        .collect();
                    board.pure.your_victory_summary = summary.join(" / ");
                    board.pure.top3_open = true;
                }
            } else {
                let loser = match outcome {
                    Outcome::Victory => Some(1),
                    Outcome::Defeat => Some(0),
                    Outcome::Draw => None,
                };
                if let Some(l) = loser {
                    board.lives[l] = board.lives[l].saturating_sub(1);
                }
            }
        }
    } else {
        board.in_flight = Some(flight);
    }
}

fn land_beat(
    board: &mut Board,
    beat_idx: usize,
    cards: &mut Query<(Entity, &mut BoardCard)>,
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
                let home = |u: &battle::UnitRef| Vec2::new(lane_x(u.lane), row_y(u.side));
                let stopped: i32 = blocked.iter().map(|b| b.2).sum();
                board.lances.push(Lance {
                    from: home(attacker),
                    to: home(target),
                    blocked: !blocked.is_empty(),
                    face: false,
                    damage: (damage - stopped).max(0),
                    t: 0.0,
                });
            }
            BattleEvent::FaceStrike {
                attacker,
                defender,
                damage,
                hp_after,
                ..
            } => {
                let from = Vec2::new(lane_x(attacker.lane), row_y(attacker.side));
                let to = Vec2::new(lane_x(attacker.lane), row_y(*defender));
                board.pure.battle_hp[side_idx(*defender)] = *hp_after;
                board.lances.push(Lance {
                    from,
                    to,
                    blocked: false,
                    face: true,
                    damage: *damage,
                    t: 0.0,
                });
            }
            BattleEvent::FatigueFace { side, hp_after, .. } => {
                board.pure.battle_hp[side_idx(*side)] = *hp_after;
            }
            BattleEvent::Damaged { unit, hp_after, .. } => {
                if let Some(&ent) = board.units.get(&unit.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.hp = *hp_after;
                    c.flash = 1.0;
                    c.shake = 1.0;
                    let base = board.base_pwr(&c);
                    mark_stats_dirty(&mut c, base);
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
                    let base = board.base_pwr(&c);
                    mark_stats_dirty(&mut c, base);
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
    fn base_pwr(&self, c: &BoardCard) -> i32 {
        c.unit
            .and_then(|id| self.table.units.get(&id))
            .map_or(
                self.defs[c.def].pwr as i32 * if c.awoken { 2 } else { 1 },
                |u| u.base_pwr,
            )
    }
}

fn mark_stats_dirty(card: &mut BoardCard, base_pwr: i32) {
    card.pwr_buffed = card.pwr > base_pwr || card.awoken;
    card.face_dirty = true;
}

/// Puts summoned units on the table as real cards, and queues copied-idea rebakes.
pub fn spawn_summons(
    mut spawner: CardSpawner,
    meshes: Res<CardMeshes>,
    mut board: ResMut<Board>,
    mut cards: Query<&mut BoardCard>,
) {
    for s in std::mem::take(&mut board.spawns) {
        board.next_layer += 1;
        let entity = spawner.spawn(
            &meshes,
            NewCard {
                def_idx: 0,
                def: &s.def,
                side: s.side,
                slot: Slot::Lane(s.side, s.lane),
                tray_slot: usize::MAX,
                awoken: false,
                copied: s.copied.as_ref(),
                layer: board.next_layer as f32 * 0.003,
                pwr: s.pwr,
                hp: s.hp,
                pure_prep: false,
                hand_count: 1,
                unit: Some(s.unit),
                is_summon: true,
            },
        );
        board.units.insert(s.unit, entity);
    }

    for (entity, copied) in std::mem::take(&mut board.ideas) {
        if let Ok(mut card) = cards.get_mut(entity) {
            card.copied_idea = copied;
            card.face_dirty = true;
        }
    }
}

fn reset_legacy(
    commands: &mut Commands,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    for (entity, mut card) in cards.iter_mut() {
        if card.summoned {
            for e in [entity, card.shadow_entity] {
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
            card.copied_idea = None;
            card.face_dirty = true;
        }
        if card.hp != def.hp as i32 || card.pwr != def.pwr as i32 || card.pwr_buffed {
            card.hp = def.hp as i32;
            card.pwr = def.pwr as i32;
            mark_stats_dirty(&mut card, def.pwr as i32);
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
    board.next_beat = 0;
    board.in_flight = None;
    board.playing = true;
    board.log.clear();
    board.pops.clear();
    board.lances.clear();
    board.inspected = None;
    board.fanned = None;
}

/// Lane → is a living card resting there right now ([You, Enemy]).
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

struct Rest {
    pos: Vec2,
    z: f32,
    scale: f32,
}

fn rest_of(board: &Board, entity: Entity, card: &BoardCard) -> Rest {
    let pure_prep = board.pure_prep();
    let hand_count = board.you_hand.len().max(1);
    let base = Rest {
        pos: card.slot.design_pos(TRAY_COUNT, hand_count, pure_prep),
        z: REST_Z + card.rest_layer,
        scale: card.slot.scale(pure_prep),
    };
    if !board.in_fight() {
        if pure_prep && let Some((lane, depth)) = board.prep_depth_of(entity) {
            if board.fanned == Some((Side::You, lane)) && depth < FAN_MAX {
                let n = board.you_lanes[lane].len().min(FAN_MAX);
                let span =
                    (layout::DESIGN_W - 2.0 * layout::GUTTER - 120.0).min(196.0 * (n as f32 - 1.0));
                let step = if n > 1 { span / (n as f32 - 1.0) } else { 0.0 };
                let x = layout::DESIGN_W * 0.5 - span * 0.5 + depth as f32 * step;
                return Rest {
                    pos: Vec2::new(x, layout::MID_Y),
                    z: FAN_Z - depth as f32 * 0.04,
                    scale: FAN_SCALE,
                };
            }
            let shown = depth.min(SHOWN_BURIED);
            return Rest {
                // Top (depth 0) sits above; buried cards cascade downward (`+PEEK_PREP`) and behind!
                pos: Vec2::new(lane_x(lane), YOU_PREP_Y + PEEK_PREP * shown as f32),
                z: REST_Z + card.rest_layer * 0.1 - BURIED_Z * depth as f32,
                scale: PREP_LANE_SCALE,
            };
        }
        return base;
    }
    let Some((side, lane, depth)) = card.unit.and_then(|id| board.table.place_of(id)) else {
        return base;
    };
    if board.fanned == Some((side, lane)) && depth < FAN_MAX {
        let n = board.table.stack(side, lane).len().min(FAN_MAX);
        let span = (layout::DESIGN_W - 2.0 * layout::GUTTER - 120.0).min(196.0 * (n as f32 - 1.0));
        let step = if n > 1 { span / (n as f32 - 1.0) } else { 0.0 };
        let x = layout::DESIGN_W * 0.5 - span * 0.5 + depth as f32 * step;
        return Rest {
            pos: Vec2::new(x, layout::MID_Y),
            z: FAN_Z - depth as f32 * 0.04,
            scale: FAN_SCALE,
        };
    }
    let shown = depth.min(SHOWN_BURIED);
    Rest {
        // Intuitive above/below peeking: Top sits above, buried cards peek downward (`+PEEK`) behind!
        pos: Vec2::new(lane_x(lane), row_y(side) + PEEK * shown as f32),
        z: REST_Z + card.rest_layer * 0.1 - BURIED_Z * depth as f32,
        scale: 1.0,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_cards(
    time: Res<Time>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    board: Res<Board>,
    mut art: ResMut<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cards: Query<(Entity, &mut BoardCard, &mut Transform, &mut Visibility)>,
    mut shadows: Query<(&mut Transform, &mut Visibility), (Without<BoardCard>, Without<LaneSocket>)>,
    mut sockets: Query<(&LaneSocket, &mut Transform, &mut Visibility), Without<BoardCard>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let dt = time.delta_secs().clamp(0.0005, 0.05);
    let elapsed = time.elapsed_secs();
    art.poll_hot_reload(dt);
    let art_gen = art.reload_generation;
    let pos_smooth = 1.0 - (-18.0 * dt).exp();
    let z_smooth = 1.0 - (-22.0 * dt).exp();
    let tilt_smooth = 1.0 - (-20.0 * dt).exp();
    let vel_smooth = 1.0 - (-18.0 * dt).exp();
    let cursor = windows.single().ok().zip(cam_q.single().ok());
    let mut portrait_budget = 2usize;

    for (entity, mut card, mut tf, mut vis) in &mut cards {
        let inspected = board.inspected == Some(entity);
        let dragged = board
            .dragging
            .as_ref()
            .is_some_and(|d| d.entity == entity && d.moved_far);
        let hovered = board.hovered == Some(entity) && board.phase == Phase::Prep;
        let in_play = card_visible(&board, &card);
        let gone = !card.alive || !in_play;
        let rest = rest_of(&board, entity, &card);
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
            if board.pure_prep() { PREP_LANE_SCALE } else { 1.0 }
        } else {
            rest.scale * if hovered { 1.06 } else { 1.0 } * (1.0 + card.pulse * 0.04)
        };

        if let Some(mut lunge) = card.lunge {
            lunge.t += dt * board.speed;
            let k = (lunge.t / lunge.dur).clamp(0.0, 1.0);
            let reach = (std::f32::consts::PI * k).sin();
            let toward = lunge.toward - home;
            let dist = toward.length().max(1e-3);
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
            0.85
        } else if card.awoken {
            0.45 + card.pulse * 0.55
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

        let need_rebake = card.face_dirty || card.art_generation != art_gen;
        if need_rebake {
            let def = if card.summoned {
                card.unit
                    .and_then(|id| board.table.units.get(&id))
                    .and_then(|u| board.def_named(&u.name))
            } else {
                board.defs.get(card.def)
            };
            if let Some(def) = def {
                let pwr = card.pwr;
                let hp = card.hp;
                let pwr_buffed = card.pwr_buffed;
                let awoken = card.awoken;
                let copied = card.copied_idea.clone();
                let tilt_arr = [card.tilt.x, card.tilt.y];
                art.rebake_face(
                    &mut card.face,
                    &mut images,
                    def,
                    pwr,
                    hp,
                    pwr_buffed,
                    awoken,
                    copied.as_ref(),
                    tilt_arr,
                    elapsed,
                );
            }
            card.face_dirty = false;
            card.art_generation = art_gen;
        } else if !hidden {
            let since = elapsed - card.face.last_render_t;
            let focus = inspected || hovered || dragged || fanned;
            let small = matches!(card.slot, Slot::Tray(_) | Slot::Hand(_) | Slot::Shop(_));
            let interval = if focus {
                1.0 / 30.0
            } else if small {
                1.0 / 6.0
            } else {
                1.0 / 16.0
            };
            if since >= interval && (focus || portrait_budget > 0) {
                let tilt_arr = [card.tilt.x, card.tilt.y];
                art.refresh_portrait(&mut card.face, &mut images, tilt_arr, elapsed);
                if !focus {
                    portrait_budget = portrait_budget.saturating_sub(1);
                }
            }
        }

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

    // Position and highlight sockets for Pure Mode Prep vs Battle.
    let pure_prep = board.pure_prep();
    for (socket, mut tf, mut vis) in &mut sockets {
        let show = !(pure_prep && socket.side == Side::Enemy);
        let want_vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want_vis {
            *vis = want_vis;
        }
        let target_pos = to_world_at(
            Slot::Lane(socket.side, socket.lane).design_pos(0, 1, pure_prep),
            SOCKET_Z,
        );
        let target_scale = if pure_prep && socket.side == Side::You {
            PREP_LANE_SCALE
        } else {
            1.0
        };
        tf.translation = target_pos.extend(SOCKET_Z);
        tf.scale = Vec3::splat(target_scale);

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

pub fn update_fps_text(
    diagnostics: Res<DiagnosticsStore>,
    mut query: Query<&mut Text, With<FpsText>>,
) {
    let Some(fps) = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
    else {
        return;
    };
    if let Ok(mut text) = query.single_mut() {
        text.0 = format!("{fps:.0} FPS");
    }
}
