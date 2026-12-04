//! The 16:9 tabletop: walnut desk, 5×2 lane sockets, Pure Mode 12-round Shop + 10-card Hand +
//! unlimited `above`/`below` lane stacking + Awaken/Fusion/Discover, and beat-by-beat playback
//! of the battle engine's trace (`battle.rs` → `replay.rs`).

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::system::SystemParam,
    prelude::*,
};

use crate::{
    PvpLaunchConfig,
    async_pvp::{
        AsyncArenaClient, ContenderRecord, ContendersResponse, CrownSubmitRequest, GhostSource,
        PinnedRunContext, PlayerBoardSnapshot, SubmitGhostRequest, TransportMode,
    },
    battle::{self, AuraScope, BattleEvent, Outcome, Side, UnitId},
    card_ui::{CardArtEngine, CardFonts, CopiedIdea, RenderedCardFace},
    cards::{CardDef, TOKENS, starter_run_catalog, summon_card, token_card},
    forge_ui::ForgeStudio,
    layout::{
        self, CAM_Z, ENEMY_ROW_Y, HAND_SCALE, HAND_Y, LANE_H, LANE_W, LANES, PREP_LANE_SCALE,
        PX_PER_UNIT, SHOP_SCALE, SHOP_Y, TRAY_SCALE, YOU_PREP_Y, YOU_ROW_Y, hand_x, in_sell_zone,
        lane_x, to_world, to_world_at, tray_x,
    },
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    presets::{self, PRESETS},
    pure_mode::{
        self, BUY_COST, GhostBoard, MAX_ROUNDS, PitchPrompt, SELL_VALUE, SHOP_SLOTS,
        ghost_board_from_snapshot, opponent_for_round, pure_card_defs,
    },
    replay::{self, Beat, BeatKind, BeatText, Table, side_idx},
    run::{
        self, BoardSnapshot, FusionOutcome, InstanceId, RunError, RunState, RunStatus,
        SnapshotCard, StackInsert,
    },
};

/// Card size in world units: one lane, 5:7.
pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

/// How far each buried (`below`) unit's header peeks upward above the card in front (design px).
pub const PEEK: f32 = 32.0;
pub const PEEK_PREP: f32 = 28.0;
/// Buried card headers shown peeking above the front card before collapsing into `+N more`.
pub const SHOWN_BURIED: usize = 2;
/// Most cards a fanned stack lays out at once (top first).
const FAN_MAX: usize = 9;

/// Depths: the desk sits well behind the rest plane so tilted cards never clip into it.
const DESK_Z: f32 = -0.80;
const SOCKET_Z: f32 = -0.792;
pub(crate) const SHADOW_Z: f32 = -0.784;
pub(crate) const REST_Z: f32 = 0.0;
const BURIED_Z: f32 = 0.05;
const HOVER_Z: f32 = 0.40;
const DRAG_Z: f32 = 1.10;
const LUNGE_Z: f32 = 0.75;
const FAN_Z: f32 = 2.4;
const FAN_SCALE: f32 = 0.74;
pub(crate) const INSPECT_Z: f32 = 5.0;
pub(crate) const INSPECT_SCALE: f32 = 1.9;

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
    /// Pure Mode `RunState` card instance identity (for Hand and Board cards).
    pub instance: Option<InstanceId>,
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

/// Tabletop-only Pure Mode overlay & UI state (all rules & economy live in `Board::run`).
#[derive(Debug, Clone)]
pub struct PureUiState {
    pub champion_open: bool,
    pub top3_open: bool,
    pub discover_open: bool,
    pub pitch: Option<PitchPrompt>,
    pub pitches_logged: Vec<(String, String)>,
    pub champion_beaten: bool,
    pub your_victory_summary: String,
    pub seed: u64,
}

impl Default for PureUiState {
    fn default() -> Self {
        Self {
            champion_open: false,
            top3_open: false,
            discover_open: false,
            pitch: None,
            pitches_logged: Vec::new(),
            champion_beaten: false,
            your_victory_summary: String::new(),
            seed: 0xA2E4_0027,
        }
    }
}

/// Live Async PvP session owned by [`Board`]: talks to `arena_server` when configured and
/// reachable, and transparently falls back to the deterministic local engine otherwise.
pub struct AsyncPvpSession {
    pub client: AsyncArenaClient,
    pub player_tag: String,
    pub run_counter: u64,
    pub pinned: PinnedRunContext,
    pub current_opponent: Option<GhostBoard>,
    pub last_ghost_source: Option<GhostSource>,
    pub contenders: ContendersResponse,
    pub your_contender: Option<ContenderRecord>,
    pub inspected_contender: usize,
}

impl AsyncPvpSession {
    pub fn new(config: &PvpLaunchConfig) -> Self {
        let catalog = starter_run_catalog();
        let client = match config.server_url.as_deref() {
            Some(url) => AsyncArenaClient::online_with_fallback(url, catalog.clone())
                .unwrap_or_else(|_| AsyncArenaClient::offline(catalog.clone()).expect("offline pvp")),
            None => AsyncArenaClient::offline(catalog.clone()).expect("offline pvp"),
        }
        .with_timeout(Duration::from_millis(1500));

        let run_counter = 1;
        let run_id = format!("run-{}-{run_counter}", crate::async_pvp::now_unix_secs());
        let pinned = client
            .start_run_pinned(&run_id)
            .expect("pinned run context from online or offline fallback");
        let contenders = client
            .get_contenders(Some(&pinned.day_key))
            .unwrap_or_else(|_| ContendersResponse {
                day_key: pinned.day_key.clone(),
                champion_id: pinned.champion_id.clone(),
                champion_beaten_today: false,
                total_contenders: 0,
                top3: Vec::new(),
            });

        Self {
            client,
            player_tag: config.player_tag.clone(),
            run_counter,
            pinned,
            current_opponent: None,
            last_ghost_source: None,
            contenders,
            your_contender: None,
            inspected_contender: 0,
        }
    }

    pub fn start_fresh_run(&mut self) {
        self.run_counter += 1;
        let run_id = format!(
            "run-{}-{}",
            crate::async_pvp::now_unix_secs(),
            self.run_counter
        );
        if let Ok(pinned) = self.client.start_run_pinned(&run_id) {
            self.pinned = pinned;
        }
        self.current_opponent = None;
        self.last_ghost_source = None;
        self.your_contender = None;
        self.inspected_contender = 0;
        self.refresh_contenders();
    }

    pub fn refresh_contenders(&mut self) {
        if let Ok(resp) = self.client.get_contenders(Some(&self.pinned.day_key)) {
            self.contenders = resp;
            if self.inspected_contender >= self.contenders.top3.len() {
                self.inspected_contender = 0;
            }
        }
    }

    pub fn pinned_champion_ghost(&self, defs: &[CardDef]) -> GhostBoard {
        let c = &self.pinned.champion;
        ghost_board_from_snapshot(
            defs,
            &c.board,
            c.player_tag.clone(),
            format!("{} · {}", c.reign_record, c.day_key),
        )
    }

    pub fn transport_mode(&self) -> TransportMode {
        self.client.last_transport()
    }
}

#[derive(Resource)]
pub struct Board {
    pub defs: Vec<CardDef>,
    tokens: Vec<CardDef>,
    /// True in Pure Mode (default); false when a legacy Milestone 1 `--preset` is loaded.
    pub pure_active: bool,
    /// Deterministic Pure Mode 12-round Run Engine (`src/run.rs` + `starter_run_catalog()`).
    pub run: RunState,
    /// Wired Async PvP client (online HTTP + transparent offline fallback), pinned Daily Champion,
    /// blind R1–R11 ghost matching, and live Top-3 Contenders pool.
    pub pvp: AsyncPvpSession,
    /// Pure Mode overlay visibility and pitch state.
    pub ui: PureUiState,
    /// Active legacy playtest encounter preset (index into `presets::PRESETS`).
    pub preset: usize,
    pub phase: Phase,
    pub playing: bool,
    pub speed: f32,
    /// Run lives: [You, Enemy].
    pub lives: [u8; 2],
    /// Post-battle lives/status from `RunState::fight_round` committed once replay finishes.
    pending_post_battle: Option<(u8, RunStatus)>,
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
    pending_drop: Option<(Entity, DropTarget)>,
    /// Live mapping from `RunState` instance IDs to Bevy `BoardCard` entities.
    instances: HashMap<InstanceId, Entity>,
    /// Pure Mode ordered player Hand (up to `MAX_HAND` = 10), mirrored from `run.hand()`.
    pub you_hand: Vec<Entity>,
    /// Pure Mode ordered player lane stacks (bottom → top, unlimited depth), mirrored from `run.board()`.
    pub you_lanes: [Vec<Entity>; LANES],
    /// Pure Mode shop slot card entities + their displayed `card_id`.
    pub shop_entities: [Option<(Entity, String)>; SHOP_SLOTS],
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
    fn new(defs: Vec<CardDef>, pvp_config: &PvpLaunchConfig) -> Self {
        let pvp = AsyncPvpSession::new(pvp_config);
        let ui = PureUiState {
            champion_beaten: pvp.contenders.champion_beaten_today,
            ..PureUiState::default()
        };
        let run = RunState::new(starter_run_catalog(), ui.seed);
        Self {
            defs,
            tokens: TOKENS.iter().map(|&t| token_card(t)).collect(),
            pure_active: true,
            run,
            pvp,
            ui,
            preset: 0,
            phase: Phase::Prep,
            playing: true,
            speed: 1.0,
            lives: [MAX_LIVES; 2],
            pending_post_battle: None,
            log: Vec::new(),
            hint: None,
            hovered: None,
            inspected: None,
            fanned: None,
            dragging: None,
            drop_lane: None,
            drop_target: None,
            pending_drop: None,
            instances: HashMap::new(),
            you_hand: Vec::new(),
            you_lanes: Default::default(),
            shop_entities: Default::default(),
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

    pub fn def_index_named(&self, name: &str) -> Option<usize> {
        self.defs.iter().position(|d| d.name == name)
    }

    pub fn in_fight(&self) -> bool {
        self.phase != Phase::Prep
    }

    pub fn pure_prep(&self) -> bool {
        self.pure_active && self.phase == Phase::Prep
    }

    pub fn discover_modal_visible(&self) -> bool {
        self.pure_active && self.ui.discover_open && self.run.current_discover().is_some()
    }

    pub fn modal_open(&self) -> bool {
        self.pure_active
            && (self.discover_modal_visible()
                || self.ui.pitch.is_some()
                || self.ui.champion_open
                || self.ui.top3_open)
    }

    pub fn run_over(&self) -> bool {
        self.run.status() == RunStatus::Defeated
    }

    /// Active Tier Budget sum on your 5 lanes (driven directly by `RunState`).
    pub fn board_budget_used(&self) -> u32 {
        self.run.board_budget_used()
    }

    /// Names of Awoken base cards currently owned by the player (Hand + Board), via `RunState`.
    pub fn owned_awoken_names(&self) -> Vec<&str> {
        self.run.owned_awoken_card_ids()
    }

    /// Stack depth of a lane right now (both Prep and Battle).
    pub fn lane_stack_len(&self, side: Side, lane: usize) -> usize {
        if self.in_fight() {
            self.table.stack(side, lane).len()
        } else if self.pure_active && side == Side::You {
            self.you_lanes[lane].len()
        } else {
            0
        }
    }

    /// Depth from top (0 = front striker) for an entity in your Prep lane stacks.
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
            [pure_mode::STARTING_BATTLE_HP; 2]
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
    /// Sets playback speed directly (used by `--fast` CLI screenshot captures).
    SetSpeed(u8),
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
    /// Reopen a deferred Discover 1-of-3 reward modal (e.g. after clearing Hand space).
    OpenDiscover,
    /// Toggle Today's Champion inspect overlay (available from Round 1).
    ToggleChampion,
    /// Toggle Top-3 Contenders overlay.
    ToggleTop3,
    /// Select a contender row (`0..3`) in the Top-3 Contenders modal to inspect its 5-lane board.
    InspectContender(usize),
    /// Submit stub pitch for an undiscovered Awoken × Awoken pair.
    SubmitPitch,
    /// Close active overlays (Champion / Top 3 / Pitch / defer Discover).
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
    DemoPartners,
    DemoFuse { curated: bool },
    DemoCrown,
}

/// Everything needed to put a card on the table: shared meshes plus the asset stores.
#[derive(Resource, Clone)]
pub struct CardMeshes {
    pub card: Handle<Mesh>,
    pub shadow: Handle<Mesh>,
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
    /// Pure Mode `RunState` card instance identity (for Hand/Board player cards).
    instance: Option<InstanceId>,
    /// Battle unit id bound to this card (pre-placed enemy ghost or mid-battle summon).
    unit: Option<UnitId>,
    /// True only for mid-battle summoned tokens (dropped from above, despawned after fight).
    is_summon: bool,
    /// Optional initial highlight pulse (e.g., freshly awakened or fused card).
    pulse: f32,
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
        let is_dual = def.is_combined();
        let surface_mat = self.surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::new(0.0, if c.awoken { 1.0 } else { 0.0 }, 0.0, 0.0),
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
                    instance: c.instance,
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
                    pulse: if c.is_summon { 1.0 } else { c.pulse },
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
    pvp_config: Option<Res<PvpLaunchConfig>>,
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
    let default_cfg = PvpLaunchConfig::default();
    let cfg = pvp_config.as_deref().unwrap_or(&default_cfg);
    let mut board = Board::new(defs, cfg);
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
    let offers = board.run.shop().to_vec();
    for (slot_idx, offer) in offers.iter().enumerate().take(SHOP_SLOTS) {
        if offer.sold {
            board.shop_entities[slot_idx] = None;
            continue;
        }
        let Some(def_idx) = board.def_index_named(&offer.card_id) else {
            board.shop_entities[slot_idx] = None;
            continue;
        };
        let def = board.defs[def_idx].clone();
        board.next_layer += 1;
        let entity = spawner.spawn(
            meshes,
            NewCard {
                def_idx,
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
                hand_count: board.run.hand().len(),
                instance: None,
                unit: None,
                is_summon: false,
                pulse: 0.0,
            },
        );
        board.shop_entities[slot_idx] = Some((entity, offer.card_id.clone()));
    }
}

fn despawn_shop_cards(
    spawner: &mut CardSpawner,
    board: &mut Board,
    cards: &Query<(Entity, &mut BoardCard)>,
) {
    for slot in &mut board.shop_entities {
        if let Some((entity, _)) = slot.take() {
            despawn_card_entity(spawner, entity, cards);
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

/// Reconciles all Pure Mode Bevy card entities (Hand, 5-lane stacks, and Shop) against
/// `board.run` (`RunState`), preserving live entity spring positions for surviving instances
/// and despawning consumed/sold cards cleanly in the same frame.
fn reconcile_run_entities(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    pulse_ids: &[InstanceId],
) {
    if !board.pure_active {
        return;
    }
    let mut keep_ids: HashSet<InstanceId> = HashSet::new();
    let hand_snapshot: Vec<run::CardInstance> = board.run.hand().to_vec();
    let board_snapshot: [Vec<run::CardInstance>; LANES] = board.run.board().clone();
    let hand_count = hand_snapshot.len().max(1);
    let pure_prep = board.pure_prep();

    let mut ensure_instance = |inst: &run::CardInstance,
                               slot: Slot,
                               board: &mut Board,
                               cards: &mut Query<(Entity, &mut BoardCard)>|
     -> Option<Entity> {
        keep_ids.insert(inst.id);
        let def_idx = board.def_index_named(&inst.card_id)?;
        let def = board.defs[def_idx].clone();
        let (pwr, hp) = def.stats_for(inst.awoken);
        let should_pulse = pulse_ids.contains(&inst.id);
        if let Some(&entity) = board.instances.get(&inst.id) {
            if let Ok((_, mut card)) = cards.get_mut(entity) {
                card.slot = slot;
                card.alive = true;
                if card.def != def_idx || card.awoken != inst.awoken {
                    card.def = def_idx;
                    card.awoken = inst.awoken;
                    card.pwr = pwr;
                    card.hp = hp;
                    card.pwr_buffed = inst.awoken;
                    card.is_dual = def.is_combined();
                    card.face_dirty = true;
                }
                if should_pulse {
                    card.pulse = 1.0;
                }
            }
            return Some(entity);
        }
        board.next_layer += 1;
        let entity = spawner.spawn(
            meshes,
            NewCard {
                def_idx,
                def: &def,
                side: Side::You,
                slot,
                tray_slot: 0,
                awoken: inst.awoken,
                copied: None,
                layer: board.next_layer as f32 * 0.002,
                pwr,
                hp,
                pure_prep,
                hand_count,
                instance: Some(inst.id),
                unit: None,
                is_summon: false,
                pulse: if should_pulse || inst.awoken || def.is_combined() {
                    1.0
                } else {
                    0.0
                },
            },
        );
        board.instances.insert(inst.id, entity);
        Some(entity)
    };

    let mut next_hand = Vec::with_capacity(hand_snapshot.len());
    for (idx, inst) in hand_snapshot.iter().enumerate() {
        if let Some(e) = ensure_instance(inst, Slot::Hand(idx), board, cards) {
            next_hand.push(e);
        }
    }
    let mut next_lanes: [Vec<Entity>; LANES] = Default::default();
    for (lane, stack) in board_snapshot.iter().enumerate() {
        for inst in stack {
            if let Some(e) = ensure_instance(inst, Slot::Lane(Side::You, lane), board, cards) {
                next_lanes[lane].push(e);
            }
        }
    }

    // Despawn any card instances no longer present in `RunState` (consumed by Awaken/Fusion or Sold).
    let stale: Vec<(InstanceId, Entity)> = board
        .instances
        .iter()
        .filter(|(id, _)| !keep_ids.contains(id))
        .map(|(&id, &e)| (id, e))
        .collect();
    for (id, entity) in stale {
        board.instances.remove(&id);
        despawn_card_entity(spawner, entity, cards);
    }

    board.you_hand = next_hand;
    board.you_lanes = next_lanes;

    // Reconcile shop card entities against `board.run.shop()`.
    let shop = board.run.shop().to_vec();
    for slot_idx in 0..SHOP_SLOTS {
        let want = shop
            .get(slot_idx)
            .filter(|s| !s.sold)
            .map(|s| s.card_id.as_str());
        let have = board.shop_entities[slot_idx]
            .as_ref()
            .map(|(_, id)| id.as_str());
        if want == have {
            continue;
        }
        if let Some((old_ent, _)) = board.shop_entities[slot_idx].take() {
            despawn_card_entity(spawner, old_ent, cards);
        }
        if let Some(card_id) = want
            && let Some(def_idx) = board.def_index_named(card_id)
        {
            let def = board.defs[def_idx].clone();
            board.next_layer += 1;
            let entity = spawner.spawn(
                meshes,
                NewCard {
                    def_idx,
                    def: &def,
                    side: Side::You,
                    slot: Slot::Shop(slot_idx),
                    tray_slot: slot_idx,
                    awoken: false,
                    copied: None,
                    layer: board.next_layer as f32 * 0.002,
                    pwr: def.pwr as i32,
                    hp: def.hp as i32,
                    pure_prep,
                    hand_count,
                    instance: None,
                    unit: None,
                    is_summon: false,
                    pulse: 0.0,
                },
            );
            board.shop_entities[slot_idx] = Some((entity, card_id.to_string()));
        }
    }
}

pub(crate) fn cursor_on_plane_z(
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
        let dx = (world.x - c.x).abs();
        let dy = world.y - c.y; // +y is up in world space (where buried headers peek upward)
        let half_x = (LANE_W * scale * 0.5 + 20.0) / PX_PER_UNIT;
        let half_y_down = (LANE_H * scale * 0.5 + 24.0) / PX_PER_UNIT;
        let half_y_up = (LANE_H * scale * 0.5 + if pure_prep { 68.0 } else { 52.0 }) / PX_PER_UNIT;
        dx <= half_x && dy >= -half_y_down && dy <= half_y_up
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
    if board.pure_active {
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
            Phase::Done(_)
                if board.pure_active && board.run.status() == RunStatus::InProgress =>
            {
                BoardAction::NextRound
            }
            Phase::Done(_) if board.pure_active => BoardAction::NewRun,
            Phase::Done(_) => BoardAction::Reset,
        });
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        actions.write(BoardAction::Step);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        if board.pure_active {
            actions.write(BoardAction::NewRun);
        } else {
            actions.write(BoardAction::Reset);
        }
    }
    if !board.pure_active {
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
                    // Handled synchronously in `apply_board_actions` later in this same frame.
                    board.pending_drop = Some((drag.entity, target));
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

/// Pure Mode drop handling driven by `RunState`: unlimited `above`/`below` lane stacking
/// within Tier Budget, free Hand↔Board moves, Sell (+1g), and Awoken+Awoken Fusion / Pitch hook.
fn execute_pure_drop(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    entity: Entity,
    target: DropTarget,
) {
    let Ok((_, card)) = cards.get(entity) else {
        return;
    };
    let Some(inst_id) = card.instance else {
        return;
    };
    let card_name = board.defs[card.def].name.to_string();
    match target {
        DropTarget::LaneAbove(lane) | DropTarget::LaneBelow(lane) => {
            let pos = match target {
                DropTarget::LaneAbove(_) => StackInsert::Top,
                DropTarget::LaneBelow(_) => {
                    let len = board.run.lane(lane).map_or(0, |s| s.len());
                    if len == 0 {
                        StackInsert::Top
                    } else {
                        StackInsert::Below(len - 1)
                    }
                }
                _ => unreachable!(),
            };
            let res = match board.run.find_instance(inst_id) {
                Some(run::CardLocation::Hand { .. }) => {
                    board.run.place_from_hand(inst_id, lane, pos)
                }
                Some(run::CardLocation::Board { .. }) => {
                    board.run.move_on_board(inst_id, lane, pos)
                }
                None => return,
            };
            match res {
                Ok(_) => reconcile_run_entities(spawner, meshes, board, cards, &[]),
                Err(RunError::OverTierBudget { used, cost, limit }) => {
                    board.flash_hint(format!(
                        "Over Tier Budget ({}★ > {limit}★) — move a card to Hand or wait for next round",
                        used + cost
                    ));
                }
                Err(e) => board.flash_hint(e.to_string()),
            }
        }
        DropTarget::Hand => {
            if matches!(board.run.find_instance(inst_id), Some(run::CardLocation::Hand { .. })) {
                return;
            }
            match board.run.return_to_hand(inst_id) {
                Ok(_) => reconcile_run_entities(spawner, meshes, board, cards, &[]),
                Err(RunError::HandFull { max }) => {
                    board.flash_hint(format!(
                        "Hand is full ({max} / {max}) — sell or place a card first"
                    ));
                }
                Err(e) => board.flash_hint(e.to_string()),
            }
        }
        DropTarget::Sell => match board.run.sell(inst_id) {
            Ok(gold) => {
                reconcile_run_entities(spawner, meshes, board, cards, &[]);
                board.flash_hint(format!("Sold {card_name} for +{SELL_VALUE}g ({gold}g)"));
            }
            Err(e) => board.flash_hint(e.to_string()),
        },
        DropTarget::Fuse(other) => {
            let Some(other_id) = cards.get(other).ok().and_then(|(_, c)| c.instance) else {
                return;
            };
            execute_fuse(spawner, meshes, board, cards, inst_id, other_id);
        }
    }
}

fn execute_fuse(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    a: InstanceId,
    b: InstanceId,
) {
    match board.run.fuse(a, b) {
        Ok(FusionOutcome::Fused {
            result_id,
            card_id,
            result_tier,
            discover,
            ..
        }) => {
            reconcile_run_entities(spawner, meshes, board, cards, &[result_id]);
            board.ui.discover_open = true;
            let bonus = if discover.bonus_gold > 0 {
                format!(" + {}g bonus", discover.bonus_gold)
            } else {
                String::new()
            };
            board.flash_hint(format!(
                "✦ FUSED {card_id} (Tier {})! Discover a Tier {} card{bonus}!",
                pure_mode::tier_roman(result_tier),
                pure_mode::tier_roman(discover.rolled_tier),
            ));
        }
        Ok(FusionOutcome::UndiscoveredPair { a, b }) => {
            board.ui.pitch = Some(PitchPrompt {
                parent_a: a.clone(),
                parent_b: b.clone(),
                pitched: false,
            });
            board.flash_hint(format!(
                "Undiscovered pair ({a} × {b}) — pitch this fusion!"
            ));
        }
        Err(e) => board.flash_hint(e.to_string()),
    }
}

fn card_visible(board: &Board, card: &BoardCard) -> bool {
    if !card.alive {
        return false;
    }
    match board.phase {
        Phase::Prep => {
            if board.pure_active {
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

#[allow(clippy::too_many_arguments)]
pub fn apply_board_actions(
    mut actions: MessageReader<BoardAction>,
    mut spawner: CardSpawner,
    meshes: Res<CardMeshes>,
    mut board: ResMut<Board>,
    mut cards: Query<(Entity, &mut BoardCard)>,
) {
    if let Some((entity, target)) = board.pending_drop.take() {
        execute_pure_drop(&mut spawner, &meshes, &mut board, &mut cards, entity, target);
    }

    for action in actions.read().cloned().collect::<Vec<_>>() {
        match action {
            BoardAction::BuyShop(slot_idx) if board.pure_prep() => {
                let card_name = board
                    .run
                    .shop()
                    .get(slot_idx)
                    .map(|s| s.card_id.clone())
                    .unwrap_or_default();
                match board.run.buy(slot_idx) {
                    Ok(outcome) => {
                        let pulse = outcome
                            .awakened
                            .as_ref()
                            .map(|a| vec![a.result_id])
                            .unwrap_or_default();
                        reconcile_run_entities(&mut spawner, &meshes, &mut board, &mut cards, &pulse);
                        if let Some(aw) = outcome.awakened {
                            board.ui.discover_open = true;
                            let def_info = board.def_named(&aw.card_id).map(|d| {
                                let (p, h) = d.stats_for(true);
                                (p, h, d.tier.num())
                            });
                            if let Some((p, h, t)) = def_info {
                                board.flash_hint(format!(
                                    "★ AWOKEN! {} ({p}/{h}, still {t}★) · Discover a Tier {} card!",
                                    aw.card_id,
                                    pure_mode::tier_roman(aw.discover.target_tier),
                                ));
                            }
                        } else {
                            let g = board.run.gold();
                            board.flash_hint(format!(
                                "Bought {card_name} (−{BUY_COST}g · {g}g left)"
                            ));
                        }
                    }
                    Err(RunError::InsufficientGold { have, need }) => {
                        board.flash_hint(format!("Need {need}g to buy (have {have}g)"));
                    }
                    Err(RunError::HandFull { max }) => {
                        board.flash_hint(format!(
                            "Hand is full ({max} / {max}) — place or sell a card first"
                        ));
                    }
                    Err(e) => board.flash_hint(e.to_string()),
                }
            }
            BoardAction::RerollShop if board.pure_prep() => match board.run.reroll() {
                Ok(()) => {
                    reconcile_run_entities(&mut spawner, &meshes, &mut board, &mut cards, &[]);
                    let g = board.run.gold();
                    board.flash_hint(format!("Rerolled shop (−1g · {g}g left)"));
                }
                Err(RunError::InsufficientGold { .. }) => {
                    board.flash_hint("Need 1g to reroll");
                }
                Err(e) => board.flash_hint(e.to_string()),
            },
            BoardAction::ToggleFreeze if board.pure_prep() => {
                if let Ok(frozen) = board.run.toggle_freeze_shop() {
                    let msg = if frozen {
                        "Shop frozen (free) — preserved into next round"
                    } else {
                        "Shop unfrozen"
                    };
                    board.flash_hint(msg);
                }
            }
            BoardAction::PickDiscover(choice_idx) if board.pure_active => {
                let picked_name = board
                    .run
                    .current_discover()
                    .and_then(|p| p.choices.get(choice_idx).cloned())
                    .unwrap_or_default();
                let bonus_gold = board
                    .run
                    .current_discover()
                    .map_or(0, |p| p.bonus_gold);
                match board.run.pick_discover(choice_idx) {
                    Ok(outcome) => {
                        let pulse = outcome
                            .awakened
                            .as_ref()
                            .map(|a| vec![a.result_id])
                            .unwrap_or_default();
                        reconcile_run_entities(&mut spawner, &meshes, &mut board, &mut cards, &pulse);
                        board.ui.discover_open = board.run.current_discover().is_some();
                        if let Some(aw) = outcome.awakened {
                            board.flash_hint(format!(
                                "★ CHAIN AWOKEN {}! Discover another reward!",
                                aw.card_id
                            ));
                        } else if bonus_gold > 0 {
                            board.flash_hint(format!(
                                "Discovered {picked_name} (+{bonus_gold}g bonus) → added to Hand"
                            ));
                        } else {
                            board.flash_hint(format!("Discovered {picked_name} → added to Hand"));
                        }
                    }
                    Err(RunError::HandFull { max }) => {
                        board.flash_hint(format!(
                            "Hand full ({max}/{max}) — Defer modal, place/sell a card, then Claim Reward"
                        ));
                    }
                    Err(e) => board.flash_hint(e.to_string()),
                }
            }
            BoardAction::OpenDiscover if board.pure_active => {
                if board.run.current_discover().is_some() {
                    board.ui.discover_open = true;
                    board.ui.champion_open = false;
                    board.ui.top3_open = false;
                }
            }
            BoardAction::ToggleChampion if board.pure_active => {
                board.ui.champion_open = !board.ui.champion_open;
                if board.ui.champion_open {
                    board.ui.top3_open = false;
                }
            }
            BoardAction::ToggleTop3 if board.pure_active => {
                board.ui.top3_open = !board.ui.top3_open;
                if board.ui.top3_open {
                    board.ui.champion_open = false;
                    board.pvp.refresh_contenders();
                    board.ui.champion_beaten = board.pvp.contenders.champion_beaten_today;
                }
            }
            BoardAction::InspectContender(idx) if board.pure_active => {
                if idx < board.pvp.contenders.top3.len() {
                    board.pvp.inspected_contender = idx;
                }
            }
            BoardAction::SubmitPitch if board.pure_active => {
                if let Some(pitch) = board.ui.pitch.as_mut() {
                    pitch.pitched = true;
                    let pair = (pitch.parent_a.clone(), pitch.parent_b.clone());
                    board.ui.pitches_logged.push(pair.clone());
                    board.flash_hint(format!(
                        "Pitch logged (stub): {} × {} — thank you!",
                        pair.0, pair.1
                    ));
                }
            }
            BoardAction::CloseModals => {
                board.ui.champion_open = false;
                board.ui.top3_open = false;
                board.ui.pitch = None;
                board.ui.discover_open = false;
            }
            BoardAction::NextRound
                if board.pure_active && matches!(board.phase, Phase::Done(_)) =>
            {
                if board.run.status() != RunStatus::InProgress {
                    new_pure_run(&mut spawner, &meshes, &mut board, &mut cards);
                } else {
                    advance_pure_round(&mut spawner, &meshes, &mut board, &mut cards);
                }
            }
            BoardAction::NewRun => {
                new_pure_run(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::AutoPlace(names) if board.phase == Phase::Prep => {
                if board.pure_active {
                    auto_place_pure(&mut spawner, &meshes, &mut board, &mut cards);
                } else {
                    auto_place_legacy(&mut board, &mut cards, names);
                }
            }
            BoardAction::Fight if board.phase == Phase::Prep => {
                if board.pure_active {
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
            BoardAction::SetSpeed(s) => {
                board.speed = (s as f32).clamp(1.0, 16.0);
            }
            BoardAction::Reset => {
                if board.pure_active {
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
            BoardAction::JumpRound(r) if board.pure_active => {
                return_to_pure_prep(&mut spawner, &meshes, &mut board, &mut cards);
                board.run.jump_to_round(r);
                despawn_shop_cards(&mut spawner, &mut board, &cards);
                reconcile_run_entities(&mut spawner, &meshes, &mut board, &mut cards, &[]);
            }
            BoardAction::DemoStack => {
                setup_demo_stack(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::DemoAwaken => {
                setup_demo_awaken(&mut spawner, &meshes, &mut board, &mut cards);
            }
            BoardAction::DemoPartners => {
                setup_demo_partners(&mut spawner, &meshes, &mut board, &mut cards);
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

fn auto_place_pure(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    let hand_ids: Vec<InstanceId> = board.run.hand().iter().map(|c| c.id).collect();
    let mut lane = 0usize;
    for id in hand_ids {
        if board
            .run
            .place_from_hand(id, lane % LANES, StackInsert::Top)
            .is_ok()
        {
            lane += 1;
        }
    }
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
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
    board.shop_entities = Default::default();
    board.instances.clear();
    board.units.clear();
    board.spawns.clear();
    board.ideas.clear();
    board.pending_drop = None;
    board.pending_post_battle = None;
}

fn new_pure_run(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    clear_all_cards(spawner, board, cards);
    let next_seed = board.ui.seed.wrapping_add(0x1337);
    board.pure_active = true;
    board.pvp.start_fresh_run();
    board.ui = PureUiState {
        seed: next_seed,
        champion_beaten: board.pvp.contenders.champion_beaten_today,
        ..PureUiState::default()
    };
    board.run = RunState::new(starter_run_catalog(), next_seed);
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
    board.flash_hint("New Pure Mode run · 4g · 2★ Budget · 3 Lives");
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
        let (base_pwr, base_hp) = def.stats_for(card.awoken);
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
    board.run.return_to_prep();
    board.enemy_lanes = Default::default();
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
    board.pending_post_battle = None;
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
    // Advance the authoritative RunState first (preserves frozen slots, climbs gold/budget, supports Crown rematch).
    let prev_round = board.run.round();
    if let Err(e) = board.run.advance_round() {
        board.flash_hint(e.to_string());
        return;
    }
    return_to_pure_prep(spawner, meshes, board, cards);
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
    let r = board.run.round();
    let note = if r == MAX_ROUNDS && prev_round == MAX_ROUNDS {
        format!(
            "CROWN REMATCH! {}g · {}★ Budget · {} Run Lives left",
            board.run.gold(),
            board.run.tier_budget(),
            board.run.lives(),
        )
    } else if r == MAX_ROUNDS {
        format!(
            "ROUND 12 CROWN FIGHT! {}g · {}★ Budget · Facing Today's Champion!",
            board.run.gold(),
            board.run.tier_budget()
        )
    } else {
        format!(
            "Round {r} / {MAX_ROUNDS} · {}g · {}★ Budget · Shop T{}",
            board.run.gold(),
            board.run.tier_budget(),
            board.run.unlocked_shop_tier()
        )
    };
    board.flash_hint(note);
}

fn start_pure_fight(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    if board.run.board().iter().all(|s| s.is_empty()) {
        board.flash_hint("Buy cards from the Shop and drag at least one into your lanes first");
        return;
    }

    // Build the validated PlayerBoardSnapshot for Async PvP ghost matching / submission.
    let round = board.run.round();
    let raw_snap = board.run.board_snapshot();
    let player_snap = PlayerBoardSnapshot::from_board_snapshot(
        &raw_snap,
        board.run.catalog(),
        board.pvp.player_tag.clone(),
    )
    .ok();

    // Fetch opponent via AsyncArenaClient:
    // - Round 12: locked 24h Daily Champion pinned at Round 1.
    // - Rounds 1–11: blind same-round ghost (matching Tier Budget), then submit our round board.
    let ghost = if board.run.is_crown_round() {
        board.pvp.last_ghost_source = None;
        board.pvp.pinned_champion_ghost(&board.defs)
    } else {
        let target_budget = player_snap.as_ref().map(|s| s.tier_budget_sum);
        let fight_seed = board.ui.seed ^ (u64::from(round).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let fetched = board.pvp.client.fetch_ghost(
            round,
            target_budget,
            Some(&board.pvp.player_tag),
            Some(&board.pvp.pinned.run_id),
            fight_seed,
        );
        if let Some(snap) = player_snap {
            let _ = board.pvp.client.submit_ghost(SubmitGhostRequest {
                run_id: Some(board.pvp.pinned.run_id.clone()),
                board: snap,
            });
        }
        match fetched {
            Ok(resp) => {
                board.pvp.last_ghost_source = Some(resp.ghost.source);
                let label = format!("Ghost · {}", resp.ghost.player_tag);
                let sub = format!(
                    "Blind Round {round} Ghost · {}★ Budget",
                    resp.ghost.board.tier_budget_sum
                );
                ghost_board_from_snapshot(&board.defs, &resp.ghost.board, label, sub)
            }
            Err(_) => {
                board.pvp.last_ghost_source = Some(GhostSource::SeededFallback);
                opponent_for_round(&board.defs, round)
            }
        }
    };
    board.pvp.current_opponent = Some(ghost.clone());
    let enemy_team = ghost.to_stacked_team(&board.defs);
    let report = match board.run.fight_round(&enemy_team) {
        Ok(r) => r,
        Err(e) => {
            board.flash_hint(e.to_string());
            return;
        }
    };
    let fight = report.battle;
    board.lives[0] = report.lives_before;
    board.pending_post_battle = Some((report.lives_after, report.status_after));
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
            let (pwr, hp) = def.stats_for(gu.awoken);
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
                    pwr,
                    hp,
                    pure_prep: false,
                    hand_count: 1,
                    instance: None,
                    unit: uid,
                    is_summon: false,
                    pulse: 0.0,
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
    board.ui.champion_open = false;
    board.ui.top3_open = false;
    board.ui.discover_open = false;
    board.hint = None;
}

fn load_preset(
    idx: usize,
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    clear_all_cards(spawner, board, cards);
    board.pure_active = false;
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
                instance: None,
                unit: None,
                is_summon: false,
                pulse: 0.0,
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
                instance: None,
                unit: None,
                is_summon: false,
                pulse: 0.0,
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
// Scripted CLI demo builders (driven cleanly through `RunState` + starter catalog)
// ---------------------------------------------------------------------------

fn grant_and_place(board: &mut Board, name: &str, awoken: bool, lane: Option<usize>) -> Option<InstanceId> {
    let outcome = board.run.grant_card(name, awoken).ok()?;
    let id = outcome.instance_id;
    if let Some(l) = lane {
        let _ = board.run.place_from_hand(id, l, StackInsert::Top);
    }
    Some(id)
}

fn setup_demo_stack(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    board.run.jump_to_round(5); // 8g, 6★ budget, Shop T2
    // Stack 4 cards in Lane 1 (bottom→top: Knight, Dragon Egg, Archer, Dual Wielder = 4★),
    // plus Captain (2★) in Lane 3 = 6★ total (exact Round 5 Tier Budget!).
    for name in ["Knight", "Dragon Egg", "Archer", "Dual Wielder"] {
        grant_and_place(board, name, false, Some(0));
    }
    grant_and_place(board, "Captain", false, Some(2));
    // Also place 3 cards in Hand to show Hand + Board together.
    for name in ["Reaper", "Beastmaster", "Mimic"] {
        grant_and_place(board, name, false, None);
    }
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
    board.flash_hint("Round 5 · 4-card Lane 1 stack · click +1 more or right-click to fan");
}

fn setup_demo_awaken(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    // Place 1 Knight on Lane 1, grant 2 more -> synchronous 3-copy Awaken + T2 Discover-1-of-3!
    grant_and_place(board, "Knight", false, Some(0));
    let _ = board.run.grant_card("Knight", false);
    if let Ok(outcome) = board.run.grant_card("Knight", false)
        && let Some(aw) = outcome.awakened
    {
        board.ui.discover_open = true;
        reconcile_run_entities(spawner, meshes, board, cards, &[aw.result_id]);
        board.flash_hint("3× Knight → ★ Knight (2× stats) · Pick 1-of-3 Tier II reward!");
        return;
    }
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
}

fn setup_demo_partners(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    board.run.jump_to_round(4); // 7g, 5★ budget
    // Owned Awoken Knight on Lane 1 + Awoken Squire on Lane 2, Awoken Archer (ready partner!) in Hand,
    // plus Archer & Druid in Shop to showcase Awoken gilt + Partner Hints in BOTH Shop and Hand!
    grant_and_place(board, "Knight", true, Some(0));
    grant_and_place(board, "Squire", true, Some(1));
    grant_and_place(board, "Archer", true, None);
    grant_and_place(board, "Druid", false, None);
    grant_and_place(board, "Hexer", false, None);
    board.run.set_shop_slot(0, "Archer");
    board.run.set_shop_slot(2, "Druid");
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
    board.flash_hint("★ Knight & ★ Squire on board · drag ★ Archer onto ★ Knight → Vanguard!");
}

fn setup_demo_fuse(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
    curated: bool,
) {
    new_pure_run(spawner, meshes, board, cards);
    board.run.jump_to_round(4); // 7g, 5★ budget
    let b_name = if curated { "Archer" } else { "Dragon Egg" };
    let Some(a_id) = grant_and_place(board, "Knight", true, Some(0)) else {
        return;
    };
    let Some(b_id) = grant_and_place(board, b_name, true, None) else {
        return;
    };
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
    execute_fuse(spawner, meshes, board, cards, b_id, a_id);
}

fn setup_demo_crown(
    spawner: &mut CardSpawner,
    meshes: &CardMeshes,
    board: &mut Board,
    cards: &mut Query<(Entity, &mut BoardCard)>,
) {
    new_pure_run(spawner, meshes, board, cards);
    // In offline demo mode, seed two real verified 12★ contenders via `submit_crown` so the
    // Crown Victory Top-3 modal showcases genuine pairwise round-robin rankings + inspectable boards.
    if board.pvp.transport_mode() != TransportMode::Online
        && !board.pvp.contenders.champion_beaten_today
    {
        let cat = board.run.catalog().clone();
        let day_key = board.pvp.pinned.day_key.clone();
        let champion_id = board.pvp.pinned.champion_id.clone();
        let sc = |id: &str, awoken: bool| SnapshotCard {
            card_id: id.to_string(),
            awoken,
        };
        let seed_contenders: [(&str, [Vec<SnapshotCard>; LANES]); 2] = [
            (
                "Warden Kael",
                [
                    vec![sc("Knight", true), sc("Pack Leader", false)],
                    vec![sc("Dual Wielder", true)],
                    vec![sc("Dual Wielder", true)],
                    vec![sc("Knight", true), sc("Pack Leader", false)],
                    vec![sc("Dual Wielder", true), sc("Archer", true)],
                ],
            ),
            (
                "Vespera",
                [
                    vec![sc("Knight", true), sc("Vanguard", false)],
                    vec![sc("Captain", true)],
                    vec![sc("Vanguard", false)],
                    vec![sc("Squire", true), sc("Dual Wielder", true)],
                    vec![
                        sc("Squire", true),
                        sc("Squire", true),
                        sc("Dual Wielder", true),
                    ],
                ],
            ),
        ];
        for (idx, (tag, lanes)) in seed_contenders.into_iter().enumerate() {
            let raw = BoardSnapshot {
                round: MAX_ROUNDS,
                lanes,
            };
            if let Ok(snap) = PlayerBoardSnapshot::from_board_snapshot(&raw, &cat, tag) {
                let _ = board.pvp.client.submit_crown(CrownSubmitRequest {
                    day_key: day_key.clone(),
                    champion_id: champion_id.clone(),
                    run_id: Some(format!("seed-contender-{idx}")),
                    board: snap,
                });
            }
        }
        board.pvp.refresh_contenders();
    }
    board.run.jump_to_round(MAX_ROUNDS); // Round 12 Crown Fight, 10g, 12★ budget
    // Build a 12★ counter-board using real Slice 2 cards & fusions exploiting Champion's open Lanes 4 & 5:
    // Lane 1: Awoken Knight (1★) + Pack Leader (3★) = 4★
    // Lane 2: Awoken Captain (2★) = 2★
    // Lane 3: Vanguard (2★) = 2★
    // Lane 4: Awoken Archer (1★) + Awoken Dual Wielder (1★) = 2★ (unopposed face hits!)
    // Lane 5: Awoken Dual Wielder (1★) + Awoken Dual Wielder (1★) = 2★ (unopposed face hits!)
    let placements: [(usize, &str, bool); 8] = [
        (0, "Knight", true),
        (0, "Pack Leader", false),
        (1, "Captain", true),
        (2, "Vanguard", false),
        (3, "Archer", true),
        (3, "Dual Wielder", true),
        (4, "Dual Wielder", true),
        (4, "Dual Wielder", true),
    ];
    for (lane, name, awoken) in placements {
        grant_and_place(board, name, awoken, Some(lane));
    }
    reconcile_run_entities(spawner, meshes, board, cards, &[]);
    let champ_name = board.pvp.pinned.champion.player_tag.clone();
    board.flash_hint(format!(
        "Round 12 Crown Fight · 12★ counter-board vs {champ_name}"
    ));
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
            if board.pure_active {
                if let Some((lives_after, status_after)) = board.pending_post_battle.take() {
                    board.lives[0] = lives_after;
                    if status_after == RunStatus::CrownVictory {
                        let raw_snap = board.run.board_snapshot();
                        if let Ok(player_snap) = PlayerBoardSnapshot::from_board_snapshot(
                            &raw_snap,
                            board.run.catalog(),
                            board.pvp.player_tag.clone(),
                        ) {
                            let req = CrownSubmitRequest {
                                day_key: board.pvp.pinned.day_key.clone(),
                                champion_id: board.pvp.pinned.champion_id.clone(),
                                run_id: Some(board.pvp.pinned.run_id.clone()),
                                board: player_snap,
                            };
                            if let Ok(resp) = board.pvp.client.submit_crown(req) {
                                board.ui.champion_beaten = resp.champion_beaten_today;
                                board.pvp.your_contender = resp.contender.clone();
                                if let Ok(contenders) =
                                    board.pvp.client.get_contenders(Some(&board.pvp.pinned.day_key))
                                {
                                    board.pvp.contenders = contenders;
                                } else {
                                    board.pvp.contenders.champion_beaten_today =
                                        resp.champion_beaten_today;
                                    board.pvp.contenders.top3 = resp.top3;
                                    board.pvp.contenders.total_contenders =
                                        board.pvp.contenders.total_contenders.max(
                                            board.pvp.contenders.top3.len(),
                                        );
                                }
                                if let Some(ref yours) = board.pvp.your_contender {
                                    if let Some(pos) = board
                                        .pvp
                                        .contenders
                                        .top3
                                        .iter()
                                        .position(|c| c.contender_id == yours.contender_id)
                                    {
                                        board.pvp.inspected_contender = pos;
                                    } else {
                                        board.pvp.inspected_contender = 0;
                                    }
                                }
                            }
                        }
                        board.ui.champion_beaten = true;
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
                        board.ui.your_victory_summary = summary.join(" / ");
                        board.ui.top3_open = true;
                    }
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
                ..
            } => {
                let from = Vec2::new(lane_x(attacker.lane), row_y(attacker.side));
                let to = Vec2::new(lane_x(attacker.lane), row_y(*defender));
                board.lances.push(Lance {
                    from,
                    to,
                    blocked: false,
                    face: true,
                    damage: *damage,
                    t: 0.0,
                });
            }
            BattleEvent::PlayerDamaged {
                side,
                amount,
                source,
                ..
            } => {
                let from = Vec2::new(lane_x(source.lane), row_y(source.side));
                let to = Vec2::new(lane_x(source.lane), row_y(*side));
                board.lances.push(Lance {
                    from,
                    to,
                    blocked: false,
                    face: true,
                    damage: *amount,
                    t: 0.0,
                });
                if let Some(&ent) = board.units.get(&source.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.pulse = c.pulse.max(0.8);
                }
            }
            BattleEvent::PlayerHealed { amount, source, .. } if *amount > 0 => {
                if let Some(&ent) = board.units.get(&source.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.pulse = c.pulse.max(0.8);
                }
            }
            BattleEvent::SteppedUp { unit, .. } => {
                if let Some(&ent) = board.units.get(&unit.id)
                    && let Ok((_, mut c)) = cards.get_mut(ent)
                {
                    c.pulse = c.pulse.max(0.75);
                }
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
            .map_or(self.defs[c.def].stats_for(c.awoken).0, |u| u.base_pwr)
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
                instance: None,
                unit: Some(s.unit),
                is_summon: true,
                pulse: 1.0,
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
                // Upward card-header peeking (Milestone 1): buried cards sit behind & upward so
                // their actual rendered Name + PWR/HP header bands stay visibly legible above Top.
                pos: Vec2::new(lane_x(lane), YOU_PREP_Y - PEEK_PREP * shown as f32),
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
        // Upward card-header peeking (Milestone 1): buried cards peek upward behind the front striker.
        pos: Vec2::new(lane_x(lane), row_y(side) - PEEK * shown as f32),
        z: REST_Z + card.rest_layer * 0.1 - BURIED_Z * depth as f32,
        scale: 1.0,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_cards(
    time: Res<Time>,
    windows: Query<&Window>,
    cam_q: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    forge: Res<ForgeStudio>,
    board: Res<Board>,
    mut art: ResMut<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cards: Query<(Entity, &mut BoardCard, &mut Transform, &mut Visibility)>,
    mut shadows: Query<
        (&mut Transform, &mut Visibility),
        (
            Without<BoardCard>,
            Without<LaneSocket>,
            Without<crate::forge_ui::Forge3dCard>,
            Without<crate::forge_ui::Forge3dShadow>,
        ),
    >,
    mut sockets: Query<(&LaneSocket, &mut Transform, &mut Visibility), Without<BoardCard>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    if forge.open {
        if forge.card_zoom {
            for (_, card, _, mut vis) in &mut cards {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
                if let Ok((_, mut svis)) = shadows.get_mut(card.shadow_entity)
                    && *svis != Visibility::Hidden
                {
                    *svis = Visibility::Hidden;
                }
            }
            for (_, _, mut vis) in &mut sockets {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
        return;
    }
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

    // Determine active curated Fusion Partner Hints for Shop, Hand, and Board cards during Prep.
    let pure_prep = board.pure_prep();
    let focused_awoken: Vec<String> = if pure_prep {
        let focus_ent = board
            .dragging
            .as_ref()
            .filter(|d| d.moved_far)
            .map(|d| d.entity)
            .or(board.hovered);
        let from_focus = focus_ent
            .and_then(|e| cards.get(e).ok())
            .filter(|(_, c, _, _)| c.awoken && !board.defs[c.def].is_combined())
            .map(|(_, c, _, _)| vec![board.defs[c.def].name.to_string()]);
        from_focus.unwrap_or_else(|| {
            board
                .run
                .owned_awoken_card_ids()
                .into_iter()
                .map(str::to_string)
                .collect()
        })
    } else {
        Vec::new()
    };
    let fuse_target_ent = match board.drop_target {
        Some(DropTarget::Fuse(other)) => Some(other),
        _ => None,
    };
    let hint_pulse = 0.65 + 0.35 * (elapsed * 4.5).sin().abs();

    for (entity, mut card, mut tf, mut vis) in &mut cards {
        let inspected = board.inspected == Some(entity);
        let dragged = board
            .dragging
            .as_ref()
            .is_some_and(|d| d.entity == entity && d.moved_far);
        let hovered = board.hovered == Some(entity) && board.phase == Phase::Prep;
        let is_partner_hint = pure_prep
            && !dragged
            && !board.defs[card.def].is_combined()
            && matches!(
                card.slot,
                Slot::Shop(_) | Slot::Hand(_) | Slot::Lane(Side::You, _)
            )
            && focused_awoken.iter().any(|aw_name| {
                board
                    .run
                    .catalog()
                    .lookup_fusion(aw_name, board.defs[card.def].name)
                    .is_some()
            });
        let is_fuse_target = fuse_target_ent == Some(entity);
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

        let goal_energy = if inspected || dragged || card.lunge.is_some() || fanned || is_fuse_target {
            1.0
        } else if hovered || is_partner_hint {
            0.85
        } else if card.awoken {
            0.55 + card.pulse * 0.45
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
            mat.fx = Vec4::new(
                card.flash,
                if card.awoken { 1.0 } else { 0.0 },
                if is_fuse_target {
                    1.0
                } else if is_partner_hint {
                    hint_pulse
                } else {
                    0.0
                },
                0.0,
            );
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
