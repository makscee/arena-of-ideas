//! Frozen Atomic 6-Phase Seat-Independent Combat Engine for Arena of Ideas
//! (`makscee/games#50` §2, Slice 1 `makscee/games#51`).
//!
//! Bevy-free deterministic simulator guaranteeing:
//! - `simulate(A, B)` mirrored == `simulate(B, A)` (0% seat-swap delta)
//! - `simulate(A, A)` == `Draw`
//! - Pre-Phase-1 `Mirror Trap` classification & cancellation
//! - Exact Phase 1 → Phase 2 (`2a..2g`) → Phase 3 (`3a..3c`) → Phase 4 → Phase 5 → Phase 6 order
//! - Single-card `BattleFrame` presentation (2 frames per 2-sided pair: preview then commit)
//! - Unconditional 60-beat cap preserving already-queued `War Horn` Echoes

use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::grid_cards::{
    Condition, EffectClause, GridCatalog, PlayerTarget, Primitive, SKELETON_TOKEN_ID, Scalar,
    SlotTarget, Target, Trigger,
};

pub const GRID_SLOTS: usize = 9;
pub const START_HP: i32 = 25;
pub const MAX_HP: i32 = 25;
pub const MAX_POISON: i32 = 8;
pub const REFLECT_THRESHOLD: i32 = 6;
pub const BEAT_CAP: usize = 60;

pub type CardUid = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    You,
    Enemy,
}

impl Side {
    pub const fn idx(self) -> usize {
        match self {
            Side::You => 0,
            Side::Enemy => 1,
        }
    }

    pub const fn other(self) -> Side {
        match self {
            Side::You => Side::Enemy,
            Side::Enemy => Side::You,
        }
    }

    pub const fn from_idx(idx: usize) -> Side {
        if idx == 0 { Side::You } else { Side::Enemy }
    }
}

/// Slot specification passed into [`simulate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSlotInput {
    pub card_id: String,
    pub golden: bool,
    pub warded: bool,
}

impl GridSlotInput {
    pub fn base(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            golden: false,
            warded: false,
        }
    }

    pub fn golden(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            golden: true,
            warded: false,
        }
    }

    pub fn with_ward(mut self) -> Self {
        self.warded = true;
        self
    }
}

/// 3×3 board input (`0..8`: TL, TM, TR, ML, CENTER, MR, BL, BM, BR).
pub type GridBoardInput = [Option<GridSlotInput>; GRID_SLOTS];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardFaceState {
    FaceDown,
    Revealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReflectKind {
    Half,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatCard {
    pub uid: CardUid,
    pub card_id: String,
    pub golden: bool,
    pub face: CardFaceState,
    pub sealed: bool,
    pub warded: bool,
    pub has_revealed: bool,
    pub trap_rehid_once: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraveyardEntry {
    pub card_id: String,
    pub golden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerVitals {
    pub hp: i32,
    pub shield: i32,
    pub poison: i32,
    pub skip_next_poison_decay: bool,
    pub pending_echoes: u8,
    pub reflect: Option<ReflectKind>,
    pub total_hp_damage_dealt: i32,
}

impl Default for PlayerVitals {
    fn default() -> Self {
        Self {
            hp: START_HP,
            shield: 0,
            poison: 0,
            skip_next_poison_decay: false,
            pending_echoes: 0,
            reflect: None,
            total_hp_damage_dealt: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BattleOutcome {
    YouWin,
    EnemyWin,
    Draw,
}

impl BattleOutcome {
    pub const fn mirrored(self) -> Self {
        match self {
            BattleOutcome::YouWin => BattleOutcome::EnemyWin,
            BattleOutcome::EnemyWin => BattleOutcome::YouWin,
            BattleOutcome::Draw => BattleOutcome::Draw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BeatOrigin {
    Sweep,
    Echo,
    Rewind,
    CapDrain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameKind {
    /// Initial all-face-down battle state before Pair 1.
    Start,
    /// Frame 1 of a 2-sided Pair: spotlights You's card with pending chips; committed HP unchanged.
    Preview,
    /// Commits atomic Phase 1–6 state (Frame 2 of a 2-sided Pair, or only frame of a 1-sided Pair).
    Commit,
    /// End-of-cascade simultaneous final halving Poison tick.
    FinalPoison,
}

/// Complete visual presentation snapshot for one scrubbing beat in the tabletop UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleFrame {
    pub index: usize,
    pub pair_number: usize,
    pub kind: FrameKind,
    pub origin: BeatOrigin,
    pub active_side: Option<Side>,
    pub active_slot: Option<usize>,
    pub active_card_id: Option<String>,
    pub vitals: [PlayerVitals; 2],
    pub grids: [[Option<CombatCard>; GRID_SLOTS]; 2],
    pub pending_echo_slots: [Vec<usize>; 2],
    pub pending_rewind_slots: [Vec<usize>; 2],
    pub preview_chips: Vec<String>,
    pub log: Vec<String>,
}

/// Complete deterministic trace of a simulated 3×3 battle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleTrace {
    pub outcome: BattleOutcome,
    pub final_vitals: [PlayerVitals; 2],
    pub final_grids: [[Option<CombatCard>; GRID_SLOTS]; 2],
    pub pairs_resolved: usize,
    pub cap_triggered: bool,
    pub frames: Vec<BattleFrame>,
}

/// Fixed neighbor order everywhere: `Above → Left → Right → Below`.
pub fn neighbors(slot: usize) -> Vec<usize> {
    let row = slot / 3;
    let col = slot % 3;
    let mut out = Vec::with_capacity(4);
    if row > 0 {
        out.push(slot - 3);
    }
    if col > 0 {
        out.push(slot - 1);
    }
    if col < 2 {
        out.push(slot + 1);
    }
    if row < 2 {
        out.push(slot + 3);
    }
    out
}

pub const fn is_center(slot: usize) -> bool {
    slot == 4
}

pub const fn is_corner(slot: usize) -> bool {
    matches!(slot, 0 | 2 | 6 | 8)
}

pub const fn slot_name(slot: usize) -> &'static str {
    match slot {
        0 => "TL",
        1 => "TM",
        2 => "TR",
        3 => "ML",
        4 => "CENTER",
        5 => "MR",
        6 => "BL",
        7 => "BM",
        8 => "BR",
        _ => "?",
    }
}

const fn ceil_div2(n: i32) -> i32 {
    if n <= 0 { 0 } else { (n + 1) / 2 }
}

#[derive(Debug, Clone, Copy)]
struct QueuedTrigger {
    slot: usize,
    uid: CardUid,
}

#[derive(Debug, Clone)]
struct PairSnapshot {
    vitals: [PlayerVitals; 2],
    grids: [[Option<CombatCard>; GRID_SLOTS]; 2],
}

#[derive(Debug, Clone)]
struct ActiveActor {
    side: usize,
    slot: usize,
    uid: CardUid,
    card_id: String,
    /// Expanded `OnReveal` clauses (Base-only if `Echo`).
    clauses: Vec<EffectClause>,
    /// Result of `CopyRevealedOpposite` expansion, if present.
    expansion_succeeded: Option<bool>,
    /// Result of Phase 2 root action (Destroy / Seal / Swap), if executed.
    phase2_succeeded: Option<bool>,
    /// Number of targets destroyed by this actor in Phase 2 (for `DestroyedCount`).
    destroyed_count: i32,
    /// Whether this actor's normal `OnReveal` was canceled because it was a sprung Mirror Trap.
    canceled_as_sprung_trap: bool,
}

#[derive(Debug, Clone)]
struct SprungTrap {
    owner_side: usize,
    slot: usize,
    uid: CardUid,
    clauses: Vec<EffectClause>,
}

struct BattleState<'a> {
    catalog: &'a GridCatalog,
    vitals: [PlayerVitals; 2],
    grids: [[Option<CombatCard>; GRID_SLOTS]; 2],
    graveyards: [Vec<GraveyardEntry>; 2],
    next_local_uid: [u64; 2],
    source_flips: HashSet<(CardUid, CardUid)>,
    echo_queue: [VecDeque<QueuedTrigger>; 2],
    rewind_queue: [VecDeque<QueuedTrigger>; 2],
    frames: Vec<BattleFrame>,
    pairs_resolved: usize,
    sweep_pairs: usize,
    cap_triggered: bool,
}

impl<'a> BattleState<'a> {
    fn new(catalog: &'a GridCatalog, you: &GridBoardInput, enemy: &GridBoardInput) -> Self {
        let mut next_local_uid = [1u64, 1u64];
        let mut build_grid = |side: usize, input: &GridBoardInput| {
            let mut grid: [Option<CombatCard>; GRID_SLOTS] = Default::default();
            for (slot, maybe) in input.iter().enumerate() {
                if let Some(inp) = maybe {
                    let uid = (side as u64) * 1_000_000 + next_local_uid[side];
                    next_local_uid[side] += 1;
                    grid[slot] = Some(CombatCard {
                        uid,
                        card_id: inp.card_id.clone(),
                        golden: inp.golden,
                        face: CardFaceState::FaceDown,
                        sealed: false,
                        warded: inp.warded,
                        has_revealed: false,
                        trap_rehid_once: false,
                    });
                }
            }
            grid
        };
        let grids = [build_grid(0, you), build_grid(1, enemy)];
        let vitals = [PlayerVitals::default(), PlayerVitals::default()];
        let start_frame = BattleFrame {
            index: 0,
            pair_number: 0,
            kind: FrameKind::Start,
            origin: BeatOrigin::Sweep,
            active_side: None,
            active_slot: None,
            active_card_id: None,
            vitals: vitals.clone(),
            grids: grids.clone(),
            pending_echo_slots: [Vec::new(), Vec::new()],
            pending_rewind_slots: [Vec::new(), Vec::new()],
            preview_chips: Vec::new(),
            log: vec!["Battle begins: all cards start face-down.".to_string()],
        };
        Self {
            catalog,
            vitals,
            grids,
            graveyards: [Vec::new(), Vec::new()],
            next_local_uid,
            source_flips: HashSet::new(),
            echo_queue: [VecDeque::new(), VecDeque::new()],
            rewind_queue: [VecDeque::new(), VecDeque::new()],
            frames: vec![start_frame],
            pairs_resolved: 0,
            sweep_pairs: 0,
            cap_triggered: false,
        }
    }

    fn alloc_uid(&mut self, side: usize) -> CardUid {
        let uid = (side as u64) * 1_000_000 + self.next_local_uid[side];
        self.next_local_uid[side] += 1;
        uid
    }

    fn is_ko(&self) -> bool {
        self.vitals[0].hp <= 0 || self.vitals[1].hp <= 0
    }

    fn snapshot(&self) -> PairSnapshot {
        PairSnapshot {
            vitals: self.vitals.clone(),
            grids: self.grids.clone(),
        }
    }

    fn pending_slots_snapshot(&self) -> ([Vec<usize>; 2], [Vec<usize>; 2]) {
        let e = [
            self.echo_queue[0].iter().map(|q| q.slot).collect(),
            self.echo_queue[1].iter().map(|q| q.slot).collect(),
        ];
        let r = [
            self.rewind_queue[0].iter().map(|q| q.slot).collect(),
            self.rewind_queue[1].iter().map(|q| q.slot).collect(),
        ];
        (e, r)
    }

    fn pop_valid_trigger(
        &mut self,
        side: usize,
        is_echo: bool,
        cancel_logs: &mut Vec<String>,
    ) -> Option<QueuedTrigger> {
        let queue = if is_echo {
            &mut self.echo_queue[side]
        } else {
            &mut self.rewind_queue[side]
        };
        while let Some(qt) = queue.pop_front() {
            if let Some(card) = &self.grids[side][qt.slot]
                && card.uid == qt.uid
            {
                if card.sealed {
                    if !is_echo {
                        // Friendly rewind targeting a Sealed card removes the Seal instead of firing.
                        if let Some(c) = &mut self.grids[side][qt.slot] {
                            c.sealed = false;
                        }
                        cancel_logs.push(format!(
                            "{:?} {} unsealed by rewind instead of firing.",
                            Side::from_idx(side),
                            slot_name(qt.slot)
                        ));
                    } else {
                        cancel_logs.push(format!(
                            "{:?} {} echo canceled (Sealed).",
                            Side::from_idx(side),
                            slot_name(qt.slot)
                        ));
                    }
                    continue;
                }
                return Some(qt);
            }
            cancel_logs.push(format!(
                "{:?} {} queued {} canceled (missing/moved).",
                Side::from_idx(side),
                slot_name(qt.slot),
                if is_echo { "echo" } else { "rewind" }
            ));
        }
        None
    }

    fn next_unsealed_facedown(&self, side: usize) -> Option<(usize, CardUid)> {
        for slot in 0..GRID_SLOTS {
            if let Some(card) = &self.grids[side][slot]
                && card.face == CardFaceState::FaceDown
                && !card.sealed
            {
                return Some((slot, card.uid));
            }
        }
        None
    }

    fn run(mut self) -> BattleTrace {
        while !self.is_ko() {
            // Priority 1: War Horn Echo queue
            if !self.echo_queue[0].is_empty() || !self.echo_queue[1].is_empty() {
                let mut logs = Vec::new();
                let y = self.pop_valid_trigger(0, true, &mut logs);
                let e = self.pop_valid_trigger(1, true, &mut logs);
                if y.is_some() || e.is_some() {
                    self.resolve_pair(
                        [y.map(|q| q.slot), e.map(|q| q.slot)],
                        BeatOrigin::Echo,
                        false,
                        false,
                        logs,
                    );
                    if self.check_cap_and_drain() {
                        break;
                    }
                }
                continue;
            }

            // Priority 2: Clockmaker Rewind queue
            if !self.rewind_queue[0].is_empty() || !self.rewind_queue[1].is_empty() {
                let mut logs = Vec::new();
                let y = self.pop_valid_trigger(0, false, &mut logs);
                let e = self.pop_valid_trigger(1, false, &mut logs);
                if y.is_some() || e.is_some() {
                    self.resolve_pair(
                        [y.map(|q| q.slot), e.map(|q| q.slot)],
                        BeatOrigin::Rewind,
                        false,
                        false,
                        logs,
                    );
                    if self.check_cap_and_drain() {
                        break;
                    }
                }
                continue;
            }

            // Priority 3: Top-left sweep (0..=8)
            let y = self.next_unsealed_facedown(0).map(|(s, _)| s);
            let e = self.next_unsealed_facedown(1).map(|(s, _)| s);
            if y.is_none() && e.is_none() {
                break;
            }
            self.sweep_pairs += 1;
            let is_opening = self.sweep_pairs == 1;
            self.resolve_pair([y, e], BeatOrigin::Sweep, is_opening, false, Vec::new());
            if self.check_cap_and_drain() {
                break;
            }
        }

        // End-of-cascade final halving Poison tick (when finishing without KO).
        if !self.is_ko() {
            self.apply_final_poison_tick();
        }

        let outcome = compute_outcome(&self.vitals);
        BattleTrace {
            outcome,
            final_vitals: self.vitals,
            final_grids: self.grids,
            pairs_resolved: self.pairs_resolved,
            cap_triggered: self.cap_triggered,
            frames: self.frames,
        }
    }

    /// Unconditional 60-beat cap checked after every completed atomic Pair (§2.4).
    /// Returns `true` if cap triggered and drain completed (caller exits main loop).
    fn check_cap_and_drain(&mut self) -> bool {
        if self.is_ko() || self.cap_triggered || self.frames.len() < BEAT_CAP {
            return false;
        }
        self.cap_triggered = true;

        // (1) Resolve already-queued War Horn Echoes (no new trigger generation).
        while !self.is_ko() && (!self.echo_queue[0].is_empty() || !self.echo_queue[1].is_empty()) {
            let mut logs = vec!["60-beat cap: draining queued War Horn Echo.".to_string()];
            let y = self.pop_valid_trigger(0, true, &mut logs);
            let e = self.pop_valid_trigger(1, true, &mut logs);
            if y.is_some() || e.is_some() {
                self.resolve_pair(
                    [y.map(|q| q.slot), e.map(|q| q.slot)],
                    BeatOrigin::Echo,
                    false,
                    true,
                    logs,
                );
            }
        }

        // (2) Discard remaining Clockmaker rewinds & freeze existing unsealed FaceDown instances.
        self.rewind_queue[0].clear();
        self.rewind_queue[1].clear();
        if self.is_ko() {
            return true;
        }

        let mut frozen: [VecDeque<(usize, CardUid)>; 2] = [VecDeque::new(), VecDeque::new()];
        for (side, q) in frozen.iter_mut().enumerate() {
            for slot in 0..GRID_SLOTS {
                if let Some(card) = &self.grids[side][slot]
                    && card.face == CardFaceState::FaceDown
                    && !card.sealed
                {
                    q.push_back((slot, card.uid));
                }
            }
        }

        while !self.is_ko() && (!frozen[0].is_empty() || !frozen[1].is_empty()) {
            let mut pick = [None; 2];
            for (side, slot_out) in pick.iter_mut().enumerate() {
                while let Some((slot, uid)) = frozen[side].pop_front() {
                    if let Some(card) = &self.grids[side][slot]
                        && card.uid == uid
                        && card.face == CardFaceState::FaceDown
                        && !card.sealed
                    {
                        *slot_out = Some(slot);
                        break;
                    }
                }
            }
            if pick[0].is_some() || pick[1].is_some() {
                self.resolve_pair(
                    pick,
                    BeatOrigin::CapDrain,
                    false,
                    true,
                    vec!["60-beat cap: resolving frozen FaceDown card directly.".to_string()],
                );
            }
        }

        // (3) Caller runs 1 final simultaneous halving Poison tick when !is_ko().
        true
    }

    fn apply_final_poison_tick(&mut self) {
        if self.vitals[0].poison <= 0 && self.vitals[1].poison <= 0 {
            return;
        }
        let mut logs = Vec::new();
        let snap = [self.vitals[0].poison, self.vitals[1].poison];
        let skip = [
            self.vitals[0].skip_next_poison_decay,
            self.vitals[1].skip_next_poison_decay,
        ];
        for side in 0..2 {
            let p = snap[side];
            if p > 0 {
                let actual = p.min(self.vitals[side].hp);
                self.vitals[side].hp = (self.vitals[side].hp - p).max(0);
                self.vitals[1 - side].total_hp_damage_dealt += actual;
                if skip[side] {
                    self.vitals[side].skip_next_poison_decay = false;
                } else {
                    self.vitals[side].poison = p - ceil_div2(p);
                }
                logs.push(format!(
                    "Final Poison tick: {:?} takes {p} dmg (Poison → {}).",
                    Side::from_idx(side),
                    self.vitals[side].poison
                ));
            }
        }
        let (pending_echo_slots, pending_rewind_slots) = self.pending_slots_snapshot();
        self.frames.push(BattleFrame {
            index: self.frames.len(),
            pair_number: self.pairs_resolved,
            kind: FrameKind::FinalPoison,
            origin: BeatOrigin::Sweep,
            active_side: None,
            active_slot: None,
            active_card_id: None,
            vitals: self.vitals.clone(),
            grids: self.grids.clone(),
            pending_echo_slots,
            pending_rewind_slots,
            preview_chips: Vec::new(),
            log: logs,
        });
    }

    fn build_actor(
        &self,
        snap: &PairSnapshot,
        side: usize,
        slot: usize,
        origin: BeatOrigin,
        is_opening: bool,
    ) -> Option<ActiveActor> {
        let card = snap.grids[side][slot].as_ref()?;
        let def = self.catalog.card(&card.card_id)?;
        let use_golden = card.golden && origin != BeatOrigin::Echo;
        let raw_clauses = def.clauses(use_golden);

        let mut expanded = Vec::new();
        let mut expansion_succeeded: Option<bool> = None;

        for clause in raw_clauses {
            if clause.trigger != Trigger::OnReveal {
                continue;
            }
            if let Primitive::CopyRevealedOpposite { times, base_only } = clause.primitive {
                if !eval_snapshot_condition(&clause.condition, snap, side, slot, origin, is_opening) {
                    continue;
                }
                let opp = 1 - side;
                let mut copied_any = false;
                if let Some(opp_card) = &snap.grids[opp][slot]
                    && opp_card.face == CardFaceState::Revealed
                    && let Some(opp_def) = self.catalog.card(&opp_card.card_id)
                    && !opp_def.tags.no_copy
                {
                    let opp_golden = !base_only && opp_card.golden;
                    let copyable: Vec<EffectClause> = opp_def
                        .clauses(opp_golden)
                        .iter()
                        .filter(|c| {
                            c.trigger == Trigger::OnReveal
                                && !matches!(c.primitive, Primitive::CopyRevealedOpposite { .. })
                                && !(c.primitive == Primitive::SwapOpposite
                                    && c.condition == Condition::FirstRevealOfCard)
                        })
                        .cloned()
                        .collect();
                    if !copyable.is_empty() {
                        copied_any = true;
                        for _ in 0..times {
                            expanded.extend(copyable.iter().cloned());
                        }
                    }
                }
                expansion_succeeded = Some(copied_any);
            } else if expansion_succeeded == Some(true)
                && matches!(
                    &clause.condition,
                    Condition::Not(inner) if matches!(inner.as_ref(), Condition::IfPreviousSucceeded)
                )
            {
                // CopyRevealedOpposite succeeded: omit its fallback clause so a copied Phase-2
                // clause failing (e.g., copied Blood Altar with empty Below) never triggers Mimic's
                // "else deal 3/6 dmg" fallback.
            } else {
                expanded.push(clause.clone());
            }
        }

        Some(ActiveActor {
            side,
            slot,
            uid: card.uid,
            card_id: card.card_id.clone(),
            clauses: expanded,
            expansion_succeeded,
            phase2_succeeded: None,
            destroyed_count: 0,
            canceled_as_sprung_trap: false,
        })
    }

    fn resolve_pair(
        &mut self,
        slots: [Option<usize>; 2],
        origin: BeatOrigin,
        is_opening: bool,
        suppress_phase6_triggers: bool,
        mut logs: Vec<String>,
    ) {
        self.pairs_resolved += 1;
        let pair_num = self.pairs_resolved;
        let snap = self.snapshot();

        // 1–2. Build actors & expand CopyRevealedOpposite against PairSnapshot.
        let mut actors: [Option<ActiveActor>; 2] = [
            slots[0].and_then(|sl| self.build_actor(&snap, 0, sl, origin, is_opening)),
            slots[1].and_then(|sl| self.build_actor(&snap, 1, sl, origin, is_opening)),
        ];

        // 3. Pre-Phase-1 Trap Classification (§2.3 & §2.4).
        let mut sprung_traps: Vec<SprungTrap> = Vec::new();
        let mut sprung_coords: HashSet<(usize, usize)> = HashSet::new();

        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if !is_hostile_primitive(clause.primitive) {
                    continue;
                }
                if !eval_clause_condition(
                    &clause.condition,
                    &snap,
                    actor,
                    origin,
                    is_opening,
                    false,
                ) {
                    continue;
                }
                let targets = resolve_slot_targets(&snap, actor.side, actor.slot, clause.target);
                for (t_side, t_slot) in targets {
                    // Hostile action ONLY when source.snapshot_controller != target.snapshot_controller
                    if t_side == actor.side {
                        continue;
                    }
                    if let Some(t_card) = &snap.grids[t_side][t_slot]
                        && t_card.face == CardFaceState::FaceDown
                        && !t_card.sealed
                        && let Some(t_def) = self.catalog.card(&t_card.card_id)
                    {
                        let trap_clauses: Vec<EffectClause> = t_def
                            .clauses(t_card.golden)
                            .iter()
                            .filter(|c| c.trigger == Trigger::OnHostileTargetWhileFaceDown)
                            .cloned()
                            .collect();
                        let cancels = trap_clauses.iter().any(|c| c.flags.cancels_hostile_action);
                        if cancels && sprung_coords.insert((t_side, t_slot)) {
                            sprung_traps.push(SprungTrap {
                                owner_side: t_side,
                                slot: t_slot,
                                uid: t_card.uid,
                                clauses: trap_clauses,
                            });
                            logs.push(format!(
                                "{:?} {} Mirror Trap sprung before Phase 1!",
                                Side::from_idx(t_side),
                                slot_name(t_slot)
                            ));
                        }
                    }
                }
            }
        }

        // Cancel normal OnReveal clauses for any actor whose card was classified as a sprung Trap.
        for (side, actor_opt) in actors.iter_mut().enumerate() {
            if let Some(actor) = actor_opt
                && sprung_coords.contains(&(side, actor.slot))
            {
                actor.canceled_as_sprung_trap = true;
                actor.clauses.clear();
            }
        }

        // Determine Poison-ticking status per side (§2.2).
        let mut ticks_poison = [false; 2];
        for side in 0..2 {
            if let Some(actor) = &actors[side] {
                ticks_poison[side] = !actor.canceled_as_sprung_trap
                    && matches!(origin, BeatOrigin::Sweep | BeatOrigin::Rewind | BeatOrigin::CapDrain);
            }
        }

        // Emit Frame 1 (Preview) before mutating committed vitals if this is a 2-sided Pair.
        let is_two_sided = actors[0].is_some() && actors[1].is_some();
        if is_two_sided {
            let y_actor = actors[0].as_ref().expect("two-sided has You actor");
            let mut preview_grids = snap.grids.clone();
            if let Some(c) = &mut preview_grids[0][y_actor.slot] {
                c.face = CardFaceState::Revealed;
            }
            let preview_chips = build_preview_chips(y_actor, &snap, origin, is_opening);
            let (pending_echo_slots, pending_rewind_slots) = self.pending_slots_snapshot();
            self.frames.push(BattleFrame {
                index: self.frames.len(),
                pair_number: pair_num,
                kind: FrameKind::Preview,
                origin,
                active_side: Some(Side::You),
                active_slot: Some(y_actor.slot),
                active_card_id: Some(y_actor.card_id.clone()),
                vitals: snap.vitals.clone(),
                grids: preview_grids,
                pending_echo_slots,
                pending_rewind_slots,
                preview_chips,
                log: vec![format!(
                    "You preview {} at {}.",
                    y_actor.card_id,
                    slot_name(y_actor.slot)
                )],
            });
        }

        // Flip non-sprung active cards face-up & mark has_revealed (except Echo leaves has_revealed true).
        for (side, actor_opt) in actors.iter().enumerate() {
            if let Some(actor) = actor_opt
                && !actor.canceled_as_sprung_trap
                && let Some(c) = &mut self.grids[side][actor.slot]
            {
                c.face = CardFaceState::Revealed;
                if origin != BeatOrigin::Echo {
                    c.has_revealed = true;
                }
            }
        }

        // ================= PHASE 1: Self-Setup =================
        let mut cleansed_this_pair = [0i32; 2];
        let mut self_phase1_shield = [0i32; 2];

        // 1a. CleansePoison first so CleansedPoison scalars in Phase 1 read cleansed_this_pair.
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if clause.primitive == Primitive::CleansePoison
                    && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false)
                {
                    let amount = eval_scalar(clause.scalar, &snap, actor, 0, 0);
                    let target_side = resolve_player_side(actor.side, clause.target);
                    let avail = (snap.vitals[target_side].poison - cleansed_this_pair[target_side]).max(0);
                    let cleansed = amount.max(0).min(avail);
                    cleansed_this_pair[target_side] += cleansed;
                }
            }
        }

        // 1b. GainShield, GrantWard, GrantReflect
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false) {
                    continue;
                }
                match clause.primitive {
                    Primitive::GainShield => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let val = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        if val > 0 {
                            self.vitals[target_side].shield += val;
                            if target_side == actor.side {
                                self_phase1_shield[actor.side] += val;
                            }
                        }
                    }
                    Primitive::GrantWard => {
                        let targets = resolve_slot_targets(&snap, actor.side, actor.slot, clause.target);
                        for (t_side, t_slot) in targets {
                            if let Some(c) = &mut self.grids[t_side][t_slot] {
                                c.warded = true;
                            }
                        }
                    }
                    Primitive::GrantReflect { full } => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        self.vitals[target_side].reflect = Some(if full {
                            ReflectKind::Full
                        } else {
                            ReflectKind::Half
                        });
                    }
                    _ => {}
                }
            }
        }

        // ================= PHASE 2: Hostile Board & Traps (2a → 2g) =================
        // (2a) Sprung Mirror Trap markers: flip sprung Traps to Revealed.
        for trap in &sprung_traps {
            if let Some(c) = &mut self.grids[trap.owner_side][trap.slot]
                && c.uid == trap.uid
            {
                c.face = CardFaceState::Revealed;
                c.has_revealed = true;
            }
        }

        // (2b) BreakWard (clears Phase-1 & pre-existing Wards on target slots).
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if clause.primitive == Primitive::BreakWard
                    && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false)
                {
                    let targets = resolve_slot_targets(&snap, actor.side, actor.slot, clause.target);
                    for (t_side, t_slot) in targets {
                        if let Some(c) = &mut self.grids[t_side][t_slot] {
                            c.warded = false;
                        }
                    }
                }
            }
        }

        // (2c) Ward check + (2d) Destroy (simultaneous across both sides).
        let mut destroyed_uids: HashSet<CardUid> = HashSet::new();
        let mut ward_consumed_in_2d: Vec<(usize, usize)> = Vec::new();
        let mut to_destroy: Vec<(usize, usize, usize)> = Vec::new(); // (actor_side, t_side, t_slot)

        for (side, actor_opt) in actors.iter_mut().enumerate() {
            if let Some(actor) = actor_opt {
                let mut had_destroy_clause = false;
                let mut local_targets = Vec::new();
                for clause in &actor.clauses {
                    if clause.primitive != Primitive::Destroy
                        || !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false)
                    {
                        continue;
                    }
                    had_destroy_clause = true;
                    let targets = resolve_slot_targets_live(&self.grids, self.catalog, actor.side, actor.slot, clause.target);
                    for (t_side, t_slot) in targets {
                        let hostile = t_side != actor.side;
                        if hostile && sprung_coords.contains(&(t_side, t_slot)) {
                            // Blocked by sprung Mirror Trap (2a).
                            continue;
                        }
                        if let Some(t_card) = &self.grids[t_side][t_slot] {
                            if hostile && t_card.warded && !clause.flags.pierces_ward {
                                ward_consumed_in_2d.push((t_side, t_slot));
                            } else {
                                local_targets.push((side, t_side, t_slot));
                            }
                        }
                    }
                }
                if had_destroy_clause && local_targets.is_empty() {
                    actor.phase2_succeeded = Some(false);
                } else {
                    to_destroy.extend(local_targets);
                }
            }
        }

        for (t_side, t_slot) in ward_consumed_in_2d {
            if let Some(c) = &mut self.grids[t_side][t_slot] {
                c.warded = false;
            }
        }

        // Credit every actor that simultaneously qualified to destroy `(t_side, t_slot)`,
        // then remove each unique slot once and push graveyard entries in deterministic
        // slot order (`0..GRID_SLOTS`) so graveyard top is 100% seat-independent for `Lich`.
        let mut destroyed_by_side: [Vec<(usize, GraveyardEntry)>; 2] = [Vec::new(), Vec::new()];
        let mut removed_slots: HashSet<(usize, usize)> = HashSet::new();
        for (actor_side, t_side, t_slot) in to_destroy {
            let slot_removed_now = if removed_slots.insert((t_side, t_slot)) {
                if let Some(removed) = self.grids[t_side][t_slot].take() {
                    destroyed_uids.insert(removed.uid);
                    destroyed_by_side[t_side].push((
                        t_slot,
                        GraveyardEntry {
                            card_id: removed.card_id,
                            golden: removed.golden,
                        },
                    ));
                    true
                } else {
                    false
                }
            } else {
                true
            };
            if slot_removed_now
                && let Some(a) = &mut actors[actor_side]
            {
                a.destroyed_count += 1;
                a.phase2_succeeded = Some(true);
            }
        }
        for (t_side, entries) in destroyed_by_side.iter_mut().enumerate() {
            entries.sort_by_key(|(slot, _)| *slot);
            for (_, entry) in entries.drain(..) {
                self.graveyards[t_side].push(entry);
            }
        }

        // (2e) Seal + StealWard (simultaneous across both sides).
        let mut sealed_uids: HashSet<CardUid> = HashSet::new();
        let mut ward_consumed_in_2e: Vec<(usize, usize)> = Vec::new();
        let mut to_seal: Vec<(usize, usize, usize, bool)> = Vec::new(); // (actor_side, t_side, t_slot, steal_ward)

        for (side, actor_opt) in actors.iter_mut().enumerate() {
            if let Some(actor) = actor_opt {
                let has_steal_ward = actor.clauses.iter().any(|c| {
                    c.primitive == Primitive::StealWard
                        && eval_clause_condition(&c.condition, &snap, actor, origin, is_opening, false)
                });
                let mut had_seal_clause = false;
                let mut local_seals = Vec::new();
                for clause in &actor.clauses {
                    if clause.primitive != Primitive::Seal
                        || !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false)
                    {
                        continue;
                    }
                    had_seal_clause = true;
                    let targets = resolve_slot_targets_live(&self.grids, self.catalog, actor.side, actor.slot, clause.target);
                    for (t_side, t_slot) in targets {
                        let hostile = t_side != actor.side;
                        if hostile && sprung_coords.contains(&(t_side, t_slot)) {
                            continue;
                        }
                        if let Some(t_card) = &self.grids[t_side][t_slot] {
                            if hostile && t_card.warded && !clause.flags.pierces_ward {
                                ward_consumed_in_2e.push((t_side, t_slot));
                            } else {
                                local_seals.push((side, t_side, t_slot, has_steal_ward));
                            }
                        }
                    }
                }
                if had_seal_clause {
                    if local_seals.is_empty() {
                        actor.phase2_succeeded = Some(false);
                    } else {
                        to_seal.extend(local_seals);
                    }
                }
            }
        }

        for (t_side, t_slot) in ward_consumed_in_2e {
            if let Some(c) = &mut self.grids[t_side][t_slot] {
                c.warded = false;
            }
        }

        let mut stolen_ward_recipients: Vec<(usize, usize)> = Vec::new();
        for (actor_side, t_side, t_slot, steal_ward) in to_seal {
            if let Some(c) = &mut self.grids[t_side][t_slot] {
                let stole = steal_ward && c.warded;
                if stole {
                    c.warded = false;
                    if let Some(a) = &actors[actor_side] {
                        stolen_ward_recipients.push((actor_side, a.slot));
                    }
                }
                c.sealed = true;
                sealed_uids.insert(c.uid);
                if let Some(a) = &mut actors[actor_side] {
                    a.phase2_succeeded = Some(true);
                }
            }
        }
        for (r_side, r_slot) in stolen_ward_recipients {
            if let Some(c) = &mut self.grids[r_side][r_slot] {
                c.warded = true;
            }
        }

        // (2f) SwapOpposite (surviving unsealed slots only).
        let mut swap_requests: [Option<(usize, bool)>; 2] = [None, None]; // Some((slot, pierces_ward))
        for side in 0..2 {
            if let Some(actor) = &actors[side] {
                for clause in &actor.clauses {
                    if clause.primitive == Primitive::SwapOpposite
                        && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, false)
                    {
                        // Destroyed or Sealed swapping card cancels its SwapOpposite cleanly!
                        if destroyed_uids.contains(&actor.uid) || sealed_uids.contains(&actor.uid) {
                            logs.push(format!(
                                "{:?} {} SwapOpposite canceled (Destroyed or Sealed in Phase 2).",
                                Side::from_idx(side),
                                slot_name(actor.slot)
                            ));
                            continue;
                        }
                        if sprung_coords.contains(&(1 - side, actor.slot)) {
                            continue;
                        }
                        swap_requests[side] = Some((actor.slot, clause.flags.pierces_ward));
                    }
                }
            }
        }

        match (swap_requests[0], swap_requests[1]) {
            (Some((sl0, p0)), Some((sl1, p1))) if sl0 == sl1 => {
                // Mutual opposite swap (e.g., two Plague Rats on the same slot): swap once cleanly!
                let blocked_by_1 = self.grids[1][sl0].as_ref().is_some_and(|c| c.warded && !p0);
                let blocked_by_0 = self.grids[0][sl0].as_ref().is_some_and(|c| c.warded && !p1);
                if blocked_by_1
                    && let Some(c) = &mut self.grids[1][sl0]
                {
                    c.warded = false;
                }
                if blocked_by_0
                    && let Some(c) = &mut self.grids[0][sl0]
                {
                    c.warded = false;
                }
                if !blocked_by_0 && !blocked_by_1 {
                    let mut c0 = self.grids[0][sl0].take();
                    let mut c1 = self.grids[1][sl0].take();
                    if let Some(c) = &mut c0 {
                        c.face = CardFaceState::FaceDown;
                        c.has_revealed = true;
                    }
                    if let Some(c) = &mut c1 {
                        c.face = CardFaceState::FaceDown;
                        c.has_revealed = true;
                    }
                    self.grids[1][sl0] = c0;
                    self.grids[0][sl0] = c1;
                    if let Some(a) = &mut actors[0] {
                        a.phase2_succeeded = Some(true);
                    }
                    if let Some(a) = &mut actors[1] {
                        a.phase2_succeeded = Some(true);
                    }
                }
            }
            _ => {
                for (side, req) in swap_requests.into_iter().enumerate() {
                    if let Some((slot, pierces)) = req {
                        let opp = 1 - side;
                        if let Some(opp_card) = &mut self.grids[opp][slot]
                            && opp_card.warded
                            && !pierces
                        {
                            opp_card.warded = false;
                            if let Some(a) = &mut actors[side] {
                                a.phase2_succeeded = Some(false);
                            }
                            continue;
                        }
                        let mut mover = self.grids[side][slot].take();
                        let stolen = self.grids[opp][slot].take();
                        if let Some(m) = &mut mover {
                            m.face = CardFaceState::FaceDown;
                            m.has_revealed = true;
                        }
                        self.grids[opp][slot] = mover;
                        self.grids[side][slot] = stolen;
                        if let Some(a) = &mut actors[side] {
                            a.phase2_succeeded = Some(true);
                        }
                    }
                }
            }
        }

        // (2g) RehideTrapOnce
        for trap in &sprung_traps {
            let has_rehide = trap
                .clauses
                .iter()
                .any(|c| c.primitive == Primitive::RehideTrapOnce);
            if has_rehide
                && !destroyed_uids.contains(&trap.uid)
                && !sealed_uids.contains(&trap.uid)
                && let Some(c) = &mut self.grids[trap.owner_side][trap.slot]
                && c.uid == trap.uid
                && !c.trap_rehid_once
            {
                c.face = CardFaceState::FaceDown;
                c.trap_rehid_once = true;
            }
        }

        // ================= PHASE 3: Shield Strip/Steal, Damage, Reflect & Self-Shield Debit =================
        // (3a) StripShield & StealShield simultaneously from Phase-1 Shield.
        let shield_pre_3a = [self.vitals[0].shield, self.vitals[1].shield];
        let mut strip_on = [0i32; 2];
        let mut steal_on = [0i32; 2];

        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true) {
                    continue;
                }
                match clause.primitive {
                    Primitive::StripShield => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let amt = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        strip_on[target_side] += amt.max(0);
                    }
                    Primitive::StealShield => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let amt = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        steal_on[target_side] += amt.max(0);
                    }
                    _ => {}
                }
            }
        }

        let mut stolen_gain = [0i32; 2];
        for target_side in 0..2 {
            let avail = shield_pre_3a[target_side];
            let stolen = steal_on[target_side].min(avail);
            let total_removed = (steal_on[target_side] + strip_on[target_side]).min(avail);
            self.vitals[target_side].shield = (avail - total_removed).max(0);
            stolen_gain[1 - target_side] += stolen;
        }
        for (side, &gain) in stolen_gain.iter().enumerate() {
            self.vitals[side].shield += gain;
        }

        // (3b) Simultaneous incoming Damage (including Sprung Trap damage) & Reflect.
        // incoming_hits[defender] = Vec<raw_dmg> from (1 - defender).
        let mut incoming_hits: [Vec<i32>; 2] = [Vec::new(), Vec::new()];
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if clause.primitive == Primitive::DealDamage
                    && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true)
                {
                    let target_side = resolve_player_side(actor.side, clause.target);
                    let raw = eval_scalar(
                        clause.scalar,
                        &snap,
                        actor,
                        cleansed_this_pair[actor.side],
                        self_phase1_shield[actor.side],
                    );
                    if raw > 0 {
                        incoming_hits[target_side].push(raw);
                    }
                }
            }
        }
        for trap in &sprung_traps {
            for clause in &trap.clauses {
                if clause.primitive == Primitive::DealDamage {
                    let target_side = resolve_player_side(trap.owner_side, clause.target);
                    if let Scalar::Const(raw) = clause.scalar
                        && raw > 0
                    {
                        incoming_hits[target_side].push(raw);
                    }
                }
            }
        }

        // Resolve primary hits simultaneously against remaining Shield & compute Reflect.
        let mut reflected_hits: [Vec<i32>; 2] = [Vec::new(), Vec::new()];
        for (defender, hits) in incoming_hits.iter().enumerate() {
            let attacker = 1 - defender;
            for &raw in hits {
                if raw >= REFLECT_THRESHOLD
                    && let Some(rk) = self.vitals[defender].reflect.take()
                {
                    let refl = match rk {
                        ReflectKind::Half => ceil_div2(raw),
                        ReflectKind::Full => raw,
                    };
                    reflected_hits[attacker].push(refl);
                }
                let blocked = raw.min(self.vitals[defender].shield);
                self.vitals[defender].shield -= blocked;
                let overflow = raw - blocked;
                if overflow > 0 {
                    let actual = overflow.min(self.vitals[defender].hp);
                    self.vitals[defender].hp = (self.vitals[defender].hp - overflow).max(0);
                    self.vitals[attacker].total_hp_damage_dealt += actual;
                }
            }
        }

        // Resolve reflected damage simultaneously against remaining Shield (never re-reflects).
        for (defender, hits) in reflected_hits.iter().enumerate() {
            let attacker = 1 - defender;
            for &raw in hits {
                let blocked = raw.min(self.vitals[defender].shield);
                self.vitals[defender].shield -= blocked;
                let overflow = raw - blocked;
                if overflow > 0 {
                    let actual = overflow.min(self.vitals[defender].hp);
                    self.vitals[defender].hp = (self.vitals[defender].hp - overflow).max(0);
                    self.vitals[attacker].total_hp_damage_dealt += actual;
                }
            }
        }

        let hit_zero = [self.vitals[0].hp == 0, self.vitals[1].hp == 0];

        // (3c) Post-defense self-Shield debit (`SpendHalfShield`).
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if clause.primitive == Primitive::SpendHalfShield
                    && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true)
                {
                    let target_side = resolve_player_side(actor.side, clause.target);
                    let spend = ceil_div2(self.vitals[target_side].shield);
                    self.vitals[target_side].shield = (self.vitals[target_side].shield - spend).max(0);
                }
            }
        }

        // ================= PHASE 4: Simultaneous Healing (0 HP Lock) =================
        let mut heal_totals = [0i32; 2];
        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if clause.primitive == Primitive::Heal
                    && eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true)
                {
                    let target_side = resolve_player_side(actor.side, clause.target);
                    let amt = eval_scalar(
                        clause.scalar,
                        &snap,
                        actor,
                        cleansed_this_pair[actor.side],
                        self_phase1_shield[actor.side],
                    );
                    if amt > 0 {
                        heal_totals[target_side] += amt;
                    }
                }
            }
        }
        for side in 0..2 {
            if !hit_zero[side] && heal_totals[side] > 0 {
                self.vitals[side].hp = (self.vitals[side].hp + heal_totals[side]).min(MAX_HP);
            }
        }

        // ================= PHASE 5: Halving Poison Tick, Decay, Transfer & Merge =================
        let mut new_poison = [0i32; 2];
        let mut skip_decay_applied = [false; 2];

        for actor in actors.iter().flatten() {
            for clause in &actor.clauses {
                if !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true) {
                    continue;
                }
                match clause.primitive {
                    Primitive::ApplyPoison => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let amt = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        new_poison[target_side] += amt.max(0);
                    }
                    Primitive::DoublePoisonCapped => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let amt = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        new_poison[target_side] += amt.max(0);
                    }
                    Primitive::SkipNextPoisonDecay => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        skip_decay_applied[target_side] = true;
                    }
                    Primitive::TransferPoison => {
                        let target_side = resolve_player_side(actor.side, clause.target);
                        let amt = eval_scalar(
                            clause.scalar,
                            &snap,
                            actor,
                            cleansed_this_pair[actor.side],
                            self_phase1_shield[actor.side],
                        );
                        if amt > 0 {
                            new_poison[target_side] += ceil_div2(amt);
                        }
                    }
                    _ => {}
                }
            }
        }

        for side in 0..2 {
            let surviving_old = (snap.vitals[side].poison - cleansed_this_pair[side]).max(0);
            if ticks_poison[side] {
                if surviving_old > 0 {
                    let actual = surviving_old.min(self.vitals[side].hp);
                    self.vitals[side].hp = (self.vitals[side].hp - surviving_old).max(0);
                    self.vitals[1 - side].total_hp_damage_dealt += actual;
                }
                let decayed_old = if snap.vitals[side].skip_next_poison_decay {
                    self.vitals[side].skip_next_poison_decay = false;
                    surviving_old
                } else {
                    surviving_old - ceil_div2(surviving_old)
                };
                self.vitals[side].poison = (decayed_old + new_poison[side]).min(MAX_POISON);
            } else {
                self.vitals[side].poison = (surviving_old + new_poison[side]).min(MAX_POISON);
            }
            if skip_decay_applied[side] {
                self.vitals[side].skip_next_poison_decay = true;
            }
        }

        // ================= PHASE 6: Summons, Resurrections, Flips, Queue & KO =================
        if !suppress_phase6_triggers {
            for (side, actor_opt) in actors.iter().enumerate() {
                if let Some(actor) = actor_opt {
                    for clause in &actor.clauses {
                        if !eval_clause_condition(&clause.condition, &snap, actor, origin, is_opening, true) {
                            continue;
                        }
                        match clause.primitive {
                            Primitive::SummonToken { warded } => {
                                let targets = resolve_slot_targets_live(
                                    &self.grids,
                                    self.catalog,
                                    actor.side,
                                    actor.slot,
                                    clause.target,
                                );
                                for (t_side, t_slot) in targets {
                                    if self.grids[t_side][t_slot].is_none() {
                                        let uid = self.alloc_uid(t_side);
                                        self.grids[t_side][t_slot] = Some(CombatCard {
                                            uid,
                                            card_id: SKELETON_TOKEN_ID.to_string(),
                                            golden: warded,
                                            face: CardFaceState::FaceDown,
                                            sealed: false,
                                            warded,
                                            has_revealed: false,
                                            trap_rehid_once: false,
                                        });
                                    }
                                }
                            }
                            Primitive::Resurrect => {
                                let targets = resolve_slot_targets_live(
                                    &self.grids,
                                    self.catalog,
                                    actor.side,
                                    actor.slot,
                                    clause.target,
                                );
                                for (t_side, t_slot) in targets {
                                    if self.grids[t_side][t_slot].is_some() {
                                        continue;
                                    }
                                    // Pop most recently destroyed entry without `no_resurrect`.
                                    let entry = pop_resurrectable(&mut self.graveyards[t_side], self.catalog);
                                    if let Some(e) = entry {
                                        let uid = self.alloc_uid(t_side);
                                        self.grids[t_side][t_slot] = Some(CombatCard {
                                            uid,
                                            card_id: e.card_id,
                                            golden: e.golden,
                                            face: CardFaceState::FaceDown,
                                            sealed: false,
                                            warded: false,
                                            has_revealed: false,
                                            trap_rehid_once: false,
                                        });
                                    }
                                }
                            }
                            Primitive::FlipFaceDown => {
                                let targets = resolve_slot_targets_live(
                                    &self.grids,
                                    self.catalog,
                                    actor.side,
                                    actor.slot,
                                    clause.target,
                                );
                                for (t_side, t_slot) in targets {
                                    if let Some(c) = &mut self.grids[t_side][t_slot] {
                                        if c.sealed {
                                            // Friendly flip targeting Sealed removes the Seal instead of flipping.
                                            c.sealed = false;
                                        } else if c.face == CardFaceState::Revealed
                                            && self.source_flips.insert((actor.uid, c.uid))
                                        {
                                            c.face = CardFaceState::FaceDown;
                                        }
                                    }
                                }
                            }
                            Primitive::ImmediateReveal => {
                                let targets = resolve_slot_targets_live(
                                    &self.grids,
                                    self.catalog,
                                    actor.side,
                                    actor.slot,
                                    clause.target,
                                );
                                for (t_side, t_slot) in targets {
                                    if let Some(c) = &mut self.grids[t_side][t_slot] {
                                        if c.sealed {
                                            // Friendly rewind targeting Sealed removes the Seal instead of firing.
                                            c.sealed = false;
                                        } else if self.source_flips.insert((actor.uid, c.uid)) {
                                            self.rewind_queue[t_side].push_back(QueuedTrigger {
                                                slot: t_slot,
                                                uid: c.uid,
                                            });
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }

                    // Consume pre-existing pending_echoes on non-Echo reveals (Sweep / Rewind).
                    if origin != BeatOrigin::Echo && !actor.canceled_as_sprung_trap {
                        if snap.vitals[side].pending_echoes > 0 {
                            self.vitals[side].pending_echoes = 0;
                            self.echo_queue[side].push_back(QueuedTrigger {
                                slot: actor.slot,
                                uid: actor.uid,
                            });
                        }
                        // SetNextEcho (non-stacking: pending_echoes = 1; never created on Echoes).
                        let sets_echo = actor.clauses.iter().any(|c| {
                            c.primitive == Primitive::SetNextEcho
                                && eval_clause_condition(&c.condition, &snap, actor, origin, is_opening, true)
                        });
                        if sets_echo {
                            self.vitals[side].pending_echoes = 1;
                        }
                    }
                }
            }
        }

        // Emit Commit BattleFrame (Frame 2 of a 2-sided Pair, or only frame of a 1-sided Pair).
        let commit_actor = actors[1].as_ref().or(actors[0].as_ref());
        let (pending_echo_slots, pending_rewind_slots) = self.pending_slots_snapshot();
        if let Some(ca) = commit_actor {
            logs.push(format!(
                "Pair {pair_num} commit ({:?} {} at {}): You {}HP/{}SH/{}PSN vs Enemy {}HP/{}SH/{}PSN.",
                Side::from_idx(ca.side),
                ca.card_id,
                slot_name(ca.slot),
                self.vitals[0].hp,
                self.vitals[0].shield,
                self.vitals[0].poison,
                self.vitals[1].hp,
                self.vitals[1].shield,
                self.vitals[1].poison,
            ));
        }
        self.frames.push(BattleFrame {
            index: self.frames.len(),
            pair_number: pair_num,
            kind: FrameKind::Commit,
            origin,
            active_side: commit_actor.map(|a| Side::from_idx(a.side)),
            active_slot: commit_actor.map(|a| a.slot),
            active_card_id: commit_actor.map(|a| a.card_id.clone()),
            vitals: self.vitals.clone(),
            grids: self.grids.clone(),
            pending_echo_slots,
            pending_rewind_slots,
            preview_chips: Vec::new(),
            log: logs,
        });
    }
}

fn pop_resurrectable(graveyard: &mut Vec<GraveyardEntry>, catalog: &GridCatalog) -> Option<GraveyardEntry> {
    while let Some(entry) = graveyard.pop() {
        let forbidden = catalog
            .card(&entry.card_id)
            .is_some_and(|d| d.tags.no_resurrect);
        if !forbidden {
            return Some(entry);
        }
    }
    None
}

fn is_hostile_primitive(p: Primitive) -> bool {
    matches!(
        p,
        Primitive::Destroy | Primitive::Seal | Primitive::SwapOpposite
    )
}

fn resolve_player_side(controller: usize, target: Target) -> usize {
    match target {
        Target::Player(PlayerTarget::Controller) => controller,
        Target::Player(PlayerTarget::Foe) => 1 - controller,
        Target::Slot(_) => controller,
    }
}

fn eval_snapshot_condition(
    cond: &Condition,
    snap: &PairSnapshot,
    side: usize,
    slot: usize,
    origin: BeatOrigin,
    is_opening: bool,
) -> bool {
    let opp = 1 - side;
    match cond {
        Condition::Always => true,
        Condition::Not(inner) => !eval_snapshot_condition(inner, snap, side, slot, origin, is_opening),
        Condition::InCenter => is_center(slot),
        Condition::InCorner => is_corner(slot),
        Condition::IsOpeningPair => origin != BeatOrigin::Echo && is_opening,
        Condition::EnemyZeroShield => snap.vitals[opp].shield == 0,
        Condition::EnemyZeroPoison => snap.vitals[opp].poison == 0,
        Condition::OppositeRevealed => snap.grids[opp][slot]
            .as_ref()
            .is_some_and(|c| c.face == CardFaceState::Revealed),
        Condition::OppositeEmpty => snap.grids[opp][slot].is_none(),
        Condition::FirstRevealOfCard => {
            origin != BeatOrigin::Echo
                && snap.grids[side][slot]
                    .as_ref()
                    .is_some_and(|c| !c.has_revealed)
        }
        Condition::IfPreviousSucceeded => false,
    }
}

fn eval_clause_condition(
    cond: &Condition,
    snap: &PairSnapshot,
    actor: &ActiveActor,
    origin: BeatOrigin,
    is_opening: bool,
    after_phase2: bool,
) -> bool {
    match cond {
        Condition::IfPreviousSucceeded => {
            if after_phase2 && let Some(p2) = actor.phase2_succeeded {
                return p2;
            }
            actor.expansion_succeeded.unwrap_or(false)
        }
        Condition::Not(inner) if matches!(inner.as_ref(), Condition::IfPreviousSucceeded) => {
            !eval_clause_condition(inner, snap, actor, origin, is_opening, after_phase2)
        }
        _ => eval_snapshot_condition(cond, snap, actor.side, actor.slot, origin, is_opening),
    }
}

fn eval_scalar(
    scalar: Scalar,
    snap: &PairSnapshot,
    actor: &ActiveActor,
    cleansed_poison: i32,
    self_phase1_shield: i32,
) -> i32 {
    let opp = 1 - actor.side;
    match scalar {
        Scalar::Const(n) => n,
        Scalar::PerEmptyAdjacent { base, step, cap } => {
            let empty_adj = neighbors(actor.slot)
                .into_iter()
                .filter(|&n| snap.grids[actor.side][n].is_none())
                .count() as i32;
            (base + step * empty_adj).min(cap)
        }
        Scalar::ControllerShield {
            ratio,
            cap,
            projected,
        } => {
            let sh = if projected {
                snap.vitals[actor.side].shield + self_phase1_shield
            } else {
                snap.vitals[actor.side].shield
            };
            ((sh as f32 * ratio).floor() as i32).clamp(0, cap)
        }
        Scalar::DestroyedCount(mult) => actor.destroyed_count * mult,
        Scalar::CleansedPoison { base, step } => base + step * cleansed_poison,
        Scalar::EnemyPoisonCapped(cap) => snap.vitals[opp].poison.min(cap),
        Scalar::HalfOrFullLastHit => 1,
    }
}

fn resolve_slot_targets(
    snap: &PairSnapshot,
    side: usize,
    slot: usize,
    target: Target,
) -> Vec<(usize, usize)> {
    resolve_slot_targets_from_grids(&snap.grids, None, side, slot, target)
}

fn resolve_slot_targets_live(
    grids: &[[Option<CombatCard>; GRID_SLOTS]; 2],
    catalog: &GridCatalog,
    side: usize,
    slot: usize,
    target: Target,
) -> Vec<(usize, usize)> {
    resolve_slot_targets_from_grids(grids, Some(catalog), side, slot, target)
}

fn resolve_slot_targets_from_grids(
    grids: &[[Option<CombatCard>; GRID_SLOTS]; 2],
    catalog: Option<&GridCatalog>,
    side: usize,
    slot: usize,
    target: Target,
) -> Vec<(usize, usize)> {
    let opp = 1 - side;
    let Target::Slot(st) = target else {
        return Vec::new();
    };
    let row = slot / 3;
    let col = slot % 3;
    match st {
        SlotTarget::SelfSlot => vec![(side, slot)],
        SlotTarget::Opposite => vec![(opp, slot)],
        SlotTarget::Above => {
            if row > 0 {
                vec![(side, slot - 3)]
            } else {
                Vec::new()
            }
        }
        SlotTarget::Below => {
            if row < 2 {
                vec![(side, slot + 3)]
            } else {
                Vec::new()
            }
        }
        SlotTarget::Left => {
            if col > 0 {
                vec![(side, slot - 1)]
            } else {
                Vec::new()
            }
        }
        SlotTarget::AdjacentAllies => neighbors(slot)
            .into_iter()
            .filter(|&n| grids[side][n].is_some())
            .map(|n| (side, n))
            .collect(),
        SlotTarget::RevealedAdjacent(max_n) => neighbors(slot)
            .into_iter()
            .filter(|&n| {
                grids[side][n]
                    .as_ref()
                    .is_some_and(|c| c.face == CardFaceState::Revealed || c.sealed)
            })
            .take(max_n as usize)
            .map(|n| (side, n))
            .collect(),
        SlotTarget::RowAndColumn => (0..GRID_SLOTS)
            .filter(|&i| (i / 3 == row || i % 3 == col) && grids[side][i].is_some())
            .map(|i| (side, i))
            .collect(),
        SlotTarget::OppositeColumn => [col, col + 3, col + 6]
            .into_iter()
            .map(|i| (opp, i))
            .collect(),
        SlotTarget::OppositePlusFirstAdjacent => {
            let mut out = vec![(opp, slot)];
            if let Some(adj) = neighbors(slot)
                .into_iter()
                .find(|&n| grids[opp][n].is_some())
            {
                out.push((opp, adj));
            }
            out
        }
        SlotTarget::EmptyAdjacent => neighbors(slot)
            .into_iter()
            .filter(|&n| grids[side][n].is_none())
            .map(|n| (side, n))
            .collect(),
        SlotTarget::FirstEmptyAdjacent => neighbors(slot)
            .into_iter()
            .find(|&n| grids[side][n].is_none())
            .map(|n| vec![(side, n)])
            .unwrap_or_default(),
        SlotTarget::EmptySlotsGridOrder(max_n) => (0..GRID_SLOTS)
            .filter(|&i| grids[side][i].is_none())
            .take(max_n as usize)
            .map(|i| (side, i))
            .collect(),
        SlotTarget::FriendlyTokens(max_n) => (0..GRID_SLOTS)
            .filter(|&i| {
                grids[side][i].as_ref().is_some_and(|c| {
                    catalog.map_or(c.card_id == SKELETON_TOKEN_ID, |cat| {
                        cat.card(&c.card_id).is_some_and(|d| d.is_token)
                    })
                })
            })
            .take(max_n as usize)
            .map(|i| (side, i))
            .collect(),
    }
}

fn build_preview_chips(
    actor: &ActiveActor,
    snap: &PairSnapshot,
    origin: BeatOrigin,
    is_opening: bool,
) -> Vec<String> {
    if actor.canceled_as_sprung_trap {
        return vec!["TRAP SPRUNG".to_string()];
    }
    let mut chips = Vec::new();
    for clause in &actor.clauses {
        if !eval_clause_condition(&clause.condition, snap, actor, origin, is_opening, false) {
            continue;
        }
        let val = eval_scalar(clause.scalar, snap, actor, 0, 0);
        match clause.primitive {
            Primitive::GainShield => chips.push(format!("+{val} SH")),
            Primitive::DealDamage => chips.push(format!("{val} DMG")),
            Primitive::Heal => chips.push(format!("+{val} HP")),
            Primitive::ApplyPoison => chips.push(format!("+{val} PSN")),
            Primitive::GrantWard => chips.push("WARD".to_string()),
            Primitive::Destroy => chips.push("DESTROY".to_string()),
            Primitive::Seal => chips.push("SEAL".to_string()),
            Primitive::SwapOpposite => chips.push("SWAP".to_string()),
            Primitive::SetNextEcho => chips.push("ECHO NEXT".to_string()),
            _ => {}
        }
    }
    chips
}

fn compute_outcome(vitals: &[PlayerVitals; 2]) -> BattleOutcome {
    match (vitals[0].hp <= 0, vitals[1].hp <= 0) {
        (true, true) => BattleOutcome::Draw,
        (true, false) => BattleOutcome::EnemyWin,
        (false, true) => BattleOutcome::YouWin,
        (false, false) => match vitals[0].hp.cmp(&vitals[1].hp) {
            std::cmp::Ordering::Greater => BattleOutcome::YouWin,
            std::cmp::Ordering::Less => BattleOutcome::EnemyWin,
            std::cmp::Ordering::Equal => match vitals[0]
                .total_hp_damage_dealt
                .cmp(&vitals[1].total_hp_damage_dealt)
            {
                std::cmp::Ordering::Greater => BattleOutcome::YouWin,
                std::cmp::Ordering::Less => BattleOutcome::EnemyWin,
                std::cmp::Ordering::Equal => BattleOutcome::Draw,
            },
        },
    }
}

/// Simulates a complete 3×3 Flip-Reveal Chain Grid battle deterministically.
pub fn simulate(
    catalog: &GridCatalog,
    you: &GridBoardInput,
    enemy: &GridBoardInput,
) -> BattleTrace {
    BattleState::new(catalog, you, enemy).run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_cards::{CardTags, ClauseFlags, GridCardDef, GridColor, GridTier};

    fn empty_board() -> GridBoardInput {
        Default::default()
    }

    fn board_with(entries: &[(usize, GridSlotInput)]) -> GridBoardInput {
        let mut b = empty_board();
        for (slot, item) in entries {
            b[*slot] = Some(item.clone());
        }
        b
    }

    /// Builds a synthetic catalog containing all starter walk cards plus synthetic fixtures
    /// exercising every combat primitive & edge case for Slice 1 unit tests.
    fn synthetic_catalog() -> GridCatalog {
        use Condition::*;
        use GridColor::*;
        use GridTier::*;
        use PlayerTarget::*;
        use Primitive::*;
        use Scalar::*;
        use SlotTarget::*;
        use Target::*;
        use Trigger::*;

        let mut cards = GridCatalog::starter().cards;
        let mut set_clauses = |id: &str, base: Vec<EffectClause>, golden: Vec<EffectClause>| {
            let c = cards.iter_mut().find(|c| c.id == id).expect("card exists");
            c.base_clauses = base;
            c.golden_clauses = golden;
        };

        // Bastion
        set_clauses(
            "bastion",
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(3)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(AdjacentAllies), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(9)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(RowAndColumn), Const(1)),
            ],
        );

        // Assassin
        set_clauses(
            "assassin",
            vec![
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), Destroy, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, OppositeEmpty, DealDamage, Player(Foe), Const(4)),
            ],
            vec![
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), Destroy, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), DealDamage, Player(Foe), Const(7)),
                EffectClause::new(OnReveal, OppositeEmpty, DealDamage, Player(Foe), Const(12)),
            ],
        );

        // Necromancer
        set_clauses(
            "necromancer",
            vec![EffectClause::new(
                OnReveal,
                Always,
                SummonToken { warded: false },
                Slot(EmptyAdjacent),
                Const(2),
            )],
            vec![EffectClause::new(
                OnReveal,
                Always,
                SummonToken { warded: true },
                Slot(EmptyAdjacent),
                Const(3),
            )],
        );

        // Soul Furnace
        set_clauses(
            "soul_furnace",
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(FriendlyTokens(3)), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), DestroyedCount(3)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(FriendlyTokens(4)), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), DestroyedCount(4)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, Heal, Player(Controller), DestroyedCount(2)),
            ],
        );

        // Blood Altar (friendly Destroy below -> damage & heal)
        set_clauses(
            "blood_altar",
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(Below), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), Const(7)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, Heal, Player(Controller), Const(3)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(Below), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), Const(14)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, Heal, Player(Controller), Const(6)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, FlipFaceDown, Slot(Above), Const(1)),
            ],
        );

        // Thorn Wall
        set_clauses(
            "thorn_wall",
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(4)),
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(2)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GrantReflect { full: false },
                    Player(Controller),
                    HalfOrFullLastHit,
                ),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(10)),
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(99)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GrantReflect { full: true },
                    Player(Controller),
                    HalfOrFullLastHit,
                ),
            ],
        );

        // War Horn
        set_clauses(
            "war_horn",
            vec![EffectClause::new(OnReveal, Always, SetNextEcho, Player(Controller), Const(1))],
            vec![
                EffectClause::new(OnReveal, Always, SetNextEcho, Player(Controller), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(8)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(SelfSlot), Const(1)),
            ],
        );

        // Plague Rat
        set_clauses(
            "plague_rat",
            vec![
                EffectClause::new(OnReveal, FirstRevealOfCard, SwapOpposite, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Condition::not(FirstRevealOfCard), ApplyPoison, Player(Controller), Const(4)),
            ],
            vec![
                EffectClause::new(OnReveal, FirstRevealOfCard, SwapOpposite, Slot(Opposite), Const(1))
                    .with_flags(ClauseFlags::pierces_ward()),
                EffectClause::new(OnReveal, FirstRevealOfCard, ApplyPoison, Player(Foe), Const(3)),
                EffectClause::new(OnReveal, Condition::not(FirstRevealOfCard), ApplyPoison, Player(Controller), Const(7)),
            ],
        );

        // Inquisitor
        set_clauses(
            "inquisitor",
            vec![
                EffectClause::new(OnReveal, Always, StripShield, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, Always, BreakWard, Slot(OppositeColumn), Const(1)),
                EffectClause::new(OnReveal, Always, Seal, Slot(Opposite), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, StripShield, Player(Foe), Const(99)),
                EffectClause::new(OnReveal, Always, BreakWard, Slot(OppositeColumn), Const(1)),
                EffectClause::new(OnReveal, Always, Seal, Slot(OppositePlusFirstAdjacent), Const(1)),
            ],
        );

        // Mimic
        set_clauses(
            "mimic",
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    CopyRevealedOpposite { times: 1, base_only: false },
                    Slot(Opposite),
                    Const(1),
                ),
                EffectClause::new(
                    OnReveal,
                    Condition::not(IfPreviousSucceeded),
                    DealDamage,
                    Player(Foe),
                    Const(3),
                ),
            ],
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    CopyRevealedOpposite { times: 2, base_only: true },
                    Slot(Opposite),
                    Const(1),
                ),
                EffectClause::new(
                    OnReveal,
                    Condition::not(IfPreviousSucceeded),
                    DealDamage,
                    Player(Foe),
                    Const(6),
                ),
            ],
        );

        // Lich
        set_clauses(
            "lich",
            vec![EffectClause::new(
                OnReveal,
                Always,
                Resurrect,
                Slot(FirstEmptyAdjacent),
                Const(1),
            )],
            vec![EffectClause::new(
                OnReveal,
                Always,
                Resurrect,
                Slot(EmptySlotsGridOrder(3)),
                Const(3),
            )],
        );

        // Clockmaker
        set_clauses(
            "clockmaker",
            vec![EffectClause::new(
                OnReveal,
                Always,
                ImmediateReveal,
                Slot(Left),
                Const(1),
            )],
            vec![EffectClause::new(
                OnReveal,
                Always,
                ImmediateReveal,
                Slot(AdjacentAllies),
                Const(1),
            )],
        );

        // Aegis Pulse
        set_clauses(
            "aegis_pulse",
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    DealDamage,
                    Player(Foe),
                    ControllerShield { ratio: 1.0, cap: 12, projected: false },
                ),
                EffectClause::new(OnReveal, Always, SpendHalfShield, Player(Controller), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(4)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    DealDamage,
                    Player(Foe),
                    ControllerShield { ratio: 1.0, cap: 18, projected: true },
                ),
            ],
        );

        // Synthetic looper card for testing the unconditional 60-beat cap (summons face-down skeleton + heals 25).
        cards.push(GridCardDef {
            id: "synth_cap_driver".into(),
            name: "Cap Driver".into(),
            tier: I,
            color: Solar,
            is_token: false,
            is_shop_card: false,
            portrait_recipe: None,
            tags: CardTags::default(),
            base_copy: "Test cap driver".into(),
            golden_copy: "Test cap driver".into(),
            base_clauses: vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(20)),
                EffectClause::new(OnReveal, Always, Heal, Player(Controller), Const(25)),
                EffectClause::new(OnReveal, Always, SetNextEcho, Player(Controller), Const(1)),
                EffectClause::new(OnReveal, Always, ImmediateReveal, Slot(AdjacentAllies), Const(1)),
            ],
            golden_clauses: vec![],
        });

        // Synthetic 0-dmg warded filler for clean Poison/Echo tests
        cards.push(GridCardDef {
            id: "synth_ping".into(),
            name: "Synth Ping".into(),
            tier: I,
            color: Crimson,
            is_token: false,
            is_shop_card: false,
            portrait_recipe: None,
            tags: CardTags::default(),
            base_copy: "Deal 1 dmg.".into(),
            golden_copy: "Deal 5 dmg.".into(),
            base_clauses: vec![EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(1))],
            golden_clauses: vec![EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(5))],
        });

        // Synthetic poison injector (applies 8 Poison directly)
        cards.push(GridCardDef {
            id: "synth_mega_poison".into(),
            name: "Mega Poison".into(),
            tier: I,
            color: Emerald,
            is_token: false,
            is_shop_card: false,
            portrait_recipe: None,
            tags: CardTags::default(),
            base_copy: "Apply 8 Poison.".into(),
            golden_copy: "Apply 8 Poison.".into(),
            base_clauses: vec![EffectClause::new(OnReveal, Always, ApplyPoison, Player(Foe), Const(8))],
            golden_clauses: vec![EffectClause::new(OnReveal, Always, ApplyPoison, Player(Foe), Const(8))],
        });

        GridCatalog::from_cards(cards)
    }

    fn assert_symmetry(cat: &GridCatalog, a: &GridBoardInput, b: &GridBoardInput, label: &str) {
        let ab = simulate(cat, a, b);
        let ba = simulate(cat, b, a);
        assert_eq!(
            ab.outcome.mirrored(),
            ba.outcome,
            "{label}: outcome not mirrored (AB={:?}, BA={:?})",
            ab.outcome,
            ba.outcome
        );
        assert_eq!(ab.final_vitals[0], ba.final_vitals[1], "{label}: vitals[0] != mirrored vitals[1]");
        assert_eq!(ab.final_vitals[1], ba.final_vitals[0], "{label}: vitals[1] != mirrored vitals[0]");
        assert_eq!(ab.pairs_resolved, ba.pairs_resolved, "{label}: pairs_resolved mismatch");
        assert_eq!(ab.frames.len(), ba.frames.len(), "{label}: frame count mismatch");

        let aa = simulate(cat, a, a);
        assert_eq!(aa.outcome, BattleOutcome::Draw, "{label}: A vs A must Draw");
        assert_eq!(aa.final_vitals[0], aa.final_vitals[1], "{label}: A vs A vitals must match");

        let bb = simulate(cat, b, b);
        assert_eq!(bb.outcome, BattleOutcome::Draw, "{label}: B vs B must Draw");
        assert_eq!(bb.final_vitals[0], bb.final_vitals[1], "{label}: B vs B vitals must match");
    }

    #[test]
    fn seat_symmetry_and_mirror_draws_hold_across_matchups() {
        let cat = synthetic_catalog();

        // 1. Vampire vs Venom Vial
        let vamp = board_with(&[
            (0, GridSlotInput::base("vampire")),
            (4, GridSlotInput::golden("vampire")),
        ]);
        let vial = board_with(&[
            (0, GridSlotInput::base("venom_vial")),
            (4, GridSlotInput::golden("venom_vial")),
        ]);
        assert_symmetry(&cat, &vamp, &vial, "Vampire vs Venom Vial");

        // 2. Sun Idol vs Pyromancer
        let sun = board_with(&[
            (4, GridSlotInput::base("sun_idol")),
            (8, GridSlotInput::golden("sun_idol")),
        ]);
        let pyro = board_with(&[
            (0, GridSlotInput::base("pyromancer")),
            (2, GridSlotInput::golden("pyromancer")),
        ]);
        assert_symmetry(&cat, &sun, &pyro, "Sun Idol vs Pyromancer");

        // 3. Bastion vs Assassin
        let bastion = board_with(&[
            (1, GridSlotInput::base("bastion")),
            (4, GridSlotInput::base("sun_idol")),
            (7, GridSlotInput::base("pyromancer")),
        ]);
        let assassin = board_with(&[
            (0, GridSlotInput::base("assassin")),
            (4, GridSlotInput::base("assassin")),
            (7, GridSlotInput::golden("assassin")),
        ]);
        assert_symmetry(&cat, &bastion, &assassin, "Bastion vs Assassin");
    }

    #[test]
    fn friendly_destroy_ignores_friendly_ward_and_friendly_mirror_trap() {
        let cat = synthetic_catalog();

        // Pattern A: Golden Necromancer (Center) summons Warded Skeletons at 1,3,5,7;
        // Soul Furnace (slot 8) destroys 3 Warded friendly Skeletons and deals 9 dmg!
        let necro_furnace = board_with(&[
            (4, GridSlotInput::golden("necromancer")),
            (8, GridSlotInput::base("soul_furnace")),
        ]);
        let empty = empty_board();
        let trace = simulate(&cat, &necro_furnace, &empty);
        // Necro summons 4 Warded Skeletons at 1,3,5,7; sweep reveals 1,3,5,7 (4 * 3 = 12 dmg) BEFORE slot 8,
        // wait: slot 4 reveals first -> summons at 1,3,5,7 -> next sweep picks 1, 3, 5, 7 (all < 8!) ->
        // all 4 Skeletons are still on board as Revealed tokens when slot 8 Soul Furnace reveals!
        // Soul Furnace destroys 3 of the 4 Warded Skeletons (ignoring their Ward!) -> +9 dmg = 21 total dmg!
        assert_eq!(
            trace.final_vitals[1].hp,
            START_HP - 21,
            "4 Golden Skeletons (12) + Soul Furnace burning 3 Warded Skeletons (9) = 21 dmg"
        );
        let remaining_tokens = trace.final_grids[0]
            .iter()
            .flatten()
            .filter(|c| c.card_id == SKELETON_TOKEN_ID)
            .count();
        assert_eq!(remaining_tokens, 1, "3 of 4 Warded Skeletons destroyed by friendly Soul Furnace");

        // Pattern B: Blood Altar (slot 1) destroys friendly FaceDown Mirror Trap below it (slot 4)
        // WITHOUT springing the friendly Mirror Trap!
        let altar_trap = board_with(&[
            (1, GridSlotInput::base("blood_altar")),
            (4, GridSlotInput::base("mirror_trap").with_ward()),
        ]);
        let trace2 = simulate(&cat, &altar_trap, &empty);
        // Blood Altar destroys friendly Warded FaceDown Mirror Trap -> deals 7 dmg (not 6 trap dmg, and Trap is gone so no +3 Shield).
        assert_eq!(trace2.final_vitals[1].hp, START_HP - 7);
        assert_eq!(trace2.final_vitals[0].shield, 0, "destroyed friendly Trap never reveals");
        assert!(trace2.final_grids[0][4].is_none(), "friendly Mirror Trap was destroyed");
    }

    #[test]
    fn numeric_partial_poison_cleanse_and_non_ticking_cleanse() {
        let cat = synthetic_catalog();

        // Pair 1: Enemy applies 8 Poison to You (does NOT tick in Pair 1).
        // Pair 2: You reveal Thorn Wall (+3 Shield, cleanse 2 Poison -> surviving_old = 6).
        // Ticking reveal: You take 6 Poison damage (ignoring Shield!), decay 6 - ceil(6/2) = 3.
        // End-of-cascade final tick: You take 3 Poison damage, decay 3 - ceil(3/2) = 1.
        // Total HP lost by You = 6 + 3 = 9 -> 16 HP, 8 Shield untouched (5 Sun Idol + 3 Thorn Wall), 1 Poison left.
        let you = board_with(&[
            (0, GridSlotInput::base("sun_idol")),
            (1, GridSlotInput::base("thorn_wall")),
        ]);
        let enemy = board_with(&[(0, GridSlotInput::base("synth_mega_poison"))]);
        let trace = simulate(&cat, &you, &enemy);
        assert_eq!(trace.final_vitals[0].hp, START_HP - 9, "6 (Pair 2) + 3 (Final) = 9 Poison dmg");
        assert_eq!(trace.final_vitals[0].shield, 9, "Poison ignores Shield (5 Sun Idol + 4 synthetic Thorn Wall)");
        assert_eq!(trace.final_vitals[0].poison, 1, "8 - 2 = 6 -> 3 -> 1");

        // Non-ticking Poison cleanse on War Horn Echo:
        // Pair 1: You War Horn (slot 0), Enemy Mega Poison (slot 0) -> You have 8 Poison.
        // Pair 2 (Sweep): You Thorn Wall (slot 1) -> ticks 6 dmg (8-2=6 -> decays to 3), queues Echo!
        // Pair 3 (Echo): Thorn Wall echoes (Base) -> non-ticking! Cleanses 2 from 3 -> leaves 1 Poison, ZERO Poison dmg & NO decay!
        // Final tick: 1 Poison dmg -> decays to 0. Total HP lost = 6 + 1 = 7 -> 18 HP!
        let you_echo = board_with(&[
            (0, GridSlotInput::base("war_horn")),
            (1, GridSlotInput::base("thorn_wall")),
        ]);
        let trace_echo = simulate(&cat, &you_echo, &enemy);
        assert_eq!(
            trace_echo.final_vitals[0].hp,
            START_HP - 7,
            "Echo cleanses 2 from 3 -> 1 with NO tick/decay; only Pair 2 (6) + Final (1) = 7 dmg"
        );
        assert_eq!(trace_echo.final_vitals[0].poison, 0);
    }

    #[test]
    fn trap_before_phase_1_cancels_reveal_shield_and_blocks_hostile() {
        let cat = synthetic_catalog();

        // Aligned Pair 1: You Assassin (slot 0) vs Enemy FaceDown Mirror Trap (slot 0).
        // Pre-Phase-1 Trap classification cancels Enemy Mirror Trap's OnReveal (+5 Shield & 2 dmg),
        // blocks Assassin's Destroy, and deals 7 Trap damage to You!
        let you = board_with(&[(0, GridSlotInput::base("assassin"))]);
        let enemy = board_with(&[(0, GridSlotInput::base("mirror_trap"))]);
        let trace = simulate(&cat, &you, &enemy);
        assert_eq!(trace.final_vitals[1].shield, 0, "sprung Mirror Trap must NEVER gain Reveal Shield");
        assert_eq!(trace.final_vitals[0].hp, START_HP - 7, "Mirror Trap deals 7 dmg");
        assert!(trace.final_grids[1][0].is_some(), "Mirror Trap survived blocked Destroy");
        assert_eq!(
            trace.final_grids[1][0].as_ref().unwrap().face,
            CardFaceState::Revealed,
            "Base Mirror Trap flips Revealed"
        );

        // Golden Mirror Trap re-hides once (Phase 2g) and deals 12!
        let enemy_gold = board_with(&[(0, GridSlotInput::golden("mirror_trap"))]);
        let trace_g = simulate(&cat, &you, &enemy_gold);
        // After Pair 1, Golden Mirror Trap re-hid FaceDown, so Pair 2 sweeps it cleanly (+9 Shield & 5 dmg)!
        assert_eq!(trace_g.final_vitals[0].hp, START_HP - 12 - 5);
        assert_eq!(trace_g.final_vitals[1].shield, 9, "re-hidden Golden Trap reveals on Pair 2 for +9 SH");
    }

    #[test]
    fn phase_2_ordering_break_ward_then_ward_destroy_seal_swap() {
        let cat = synthetic_catalog();

        // 1. Inquisitor (BreakWard OppositeColumn -> Seal Opposite) breaks Bastion's Phase-1 Ward AND Seals slot 0!
        let you_inq = board_with(&[(0, GridSlotInput::base("inquisitor"))]);
        let enemy_ward = board_with(&[(0, GridSlotInput::base("sun_idol").with_ward())]);
        let t1 = simulate(&cat, &you_inq, &enemy_ward);
        assert!(
            t1.final_grids[1][0].as_ref().is_some_and(|c| c.sealed && !c.warded),
            "BreakWard (2b) strips Ward before Seal (2e)"
        );

        // 2. Simultaneous Destroy cancels opponent's SwapOpposite on aligned Pair!
        // You Assassin (slot 0) vs Enemy Plague Rat (slot 0):
        // Assassin destroys Plague Rat in 2d -> Plague Rat's SwapOpposite in 2f is canceled!
        let you_ass = board_with(&[(0, GridSlotInput::base("assassin"))]);
        let enemy_rat = board_with(&[(0, GridSlotInput::base("plague_rat"))]);
        let t2 = simulate(&cat, &you_ass, &enemy_rat);
        assert!(t2.final_grids[1][0].is_none(), "Plague Rat destroyed in 2d");
        assert_eq!(
            t2.final_grids[0][0].as_ref().map(|c| c.card_id.as_str()),
            Some("assassin"),
            "Destroyed Plague Rat must NOT swap with Assassin"
        );

        // 3. Simultaneous Seal cancels opponent's SwapOpposite on aligned Pair!
        let t3 = simulate(&cat, &you_inq, &enemy_rat);
        assert!(
            t3.final_grids[1][0].as_ref().is_some_and(|c| c.card_id == "plague_rat" && c.sealed),
            "Sealed Plague Rat stays on Enemy grid; SwapOpposite canceled"
        );
        assert_eq!(
            t3.final_grids[0][0].as_ref().map(|c| c.card_id.as_str()),
            Some("inquisitor")
        );
    }

    #[test]
    fn war_horn_base_effect_echo_non_stacking_and_non_ticking_poison() {
        let cat = synthetic_catalog();

        // Two War Horns in a row do NOT stack (pending_echoes stays 1, never 2).
        // Next card is Golden Synth Ping (Base = 1 dmg, Golden = 5 dmg):
        // Primary reveal deals 5 dmg, single Base Echo deals 1 dmg (NOT 5, NOT 2 echoes) -> total 6 dmg!
        let you = board_with(&[
            (0, GridSlotInput::base("war_horn")),
            (1, GridSlotInput::golden("war_horn")),
            (2, GridSlotInput::golden("synth_ping")),
        ]);
        let enemy = empty_board();
        let trace = simulate(&cat, &you, &enemy);
        assert_eq!(
            trace.final_vitals[1].hp,
            START_HP - 6,
            "Golden Ping (5) + 1 Base Echo (1) = 6 dmg (non-stacking, Base-only Echo)"
        );
    }

    #[test]
    fn no_copy_and_no_resurrect_tags_are_enforced() {
        let cat = synthetic_catalog();

        // 1. Mimic opposite Revealed Mimic (no_copy = true) falls back to 3 dmg (synthetic Mimic) instead of copying.
        // Pair 1: Enemy reveals Mimic at slot 4 (3 dmg), You reveal Sun Idol at slot 0 (+5 SH).
        // Pair 2: You reveal Mimic at slot 4 opposite Enemy's Revealed Mimic -> no_copy prevents copy -> fallback 3 dmg!
        let you = board_with(&[
            (0, GridSlotInput::base("sun_idol")),
            (4, GridSlotInput::base("mimic")),
        ]);
        let enemy = board_with(&[(4, GridSlotInput::base("mimic"))]);
        let t_copy = simulate(&cat, &you, &enemy);
        assert_eq!(
            t_copy.final_vitals[1].hp,
            START_HP - 3,
            "Mimic vs Revealed Mimic (no_copy) triggers fallback 3 dmg"
        );

        // 2. Lich (no_resurrect = true) destroyed, then a second Lich reveals -> must NOT resurrect Lich!
        // Pair 1: You Lich at slot 0 vs Enemy Assassin at slot 0 (destroys You's Lich -> enters graveyard).
        // Pair 2: You Lich at slot 4 tries to Resurrect from graveyard -> skips Lich (no_resurrect) -> grid stays empty at adj!
        let you_lich = board_with(&[
            (0, GridSlotInput::base("lich")),
            (4, GridSlotInput::base("lich")),
        ]);
        let enemy_ass = board_with(&[(0, GridSlotInput::base("assassin"))]);
        let t_res = simulate(&cat, &you_lich, &enemy_ass);
        assert!(t_res.final_grids[0][1].is_none(), "no_resurrect Lich was not resurrected into adj slot");
    }

    #[test]
    fn unconditional_60_beat_cap_preserves_queued_echoes_and_terminates() {
        let cat = synthetic_catalog();

        // Build a 3x3 board full of synth_cap_driver + clockmakers that would generate > 60 frames
        // via War Horn Echoes & Clockmaker Rewinds + 2-sided preview/commit pairs (each 2-sided pair = 2 frames).
        let mut board_a = empty_board();
        let mut board_b = empty_board();
        for slot in 0..GRID_SLOTS {
            board_a[slot] = Some(GridSlotInput::base("synth_cap_driver"));
            board_b[slot] = Some(GridSlotInput::base("synth_cap_driver"));
        }
        // Place a Golden Synth Ping at slot 8 on board_a? Keep identical first to verify symmetry too!
        let trace = simulate(&cat, &board_a, &board_b);
        assert!(trace.cap_triggered, "high-chain board must trigger unconditional 60-beat cap");
        assert_eq!(trace.outcome, BattleOutcome::Draw, "symmetric cap-drain battle must Draw");
        // Verify cap drain ran queued echoes cleanly (at least one Echo frame after index 60).
        let post_cap_echoes = trace
            .frames
            .iter()
            .skip(BEAT_CAP)
            .filter(|f| f.origin == BeatOrigin::Echo)
            .count();
        assert!(
            post_cap_echoes >= 1,
            "unconditional 60-beat cap must preserve and resolve already-queued War Horn Echoes"
        );
    }

    #[test]
    fn spend_half_shield_runs_after_defense_in_phase_3c() {
        let cat = synthetic_catalog();

        // Pair 1: You Sun Idol in Center (+9 SH), Enemy Sun Idol in slot 0 (+5 SH).
        // Pair 2: You Aegis Pulse (slot 8) vs Enemy Pyromancer in Corner (slot 2, 6 dmg).
        // Aegis Pulse deals 9 dmg (snapshot Shield = 9) AND its 9 Shield defends Enemy's 6 dmg in Phase 3b
        // (taking 0 HP dmg, 3 SH left!), then Phase 3c spends half of remaining 3 Shield (ceil(3/2)=2 -> 1 SH left).
        let you = board_with(&[
            (4, GridSlotInput::base("sun_idol")),
            (8, GridSlotInput::base("aegis_pulse")),
        ]);
        let enemy = board_with(&[
            (0, GridSlotInput::base("sun_idol")),
            (2, GridSlotInput::base("pyromancer")),
        ]);
        let trace = simulate(&cat, &you, &enemy);
        assert_eq!(trace.final_vitals[0].hp, START_HP, "Aegis Pulse Shield defended Pyromancer BEFORE Phase 3c debit");
        assert_eq!(trace.final_vitals[0].shield, 1, "Phase 3c spent ceil(3/2)=2 of remaining 3 Shield");
        assert_eq!(trace.final_vitals[1].hp, START_HP - 4, "Enemy had 5 Shield vs 9 Aegis Pulse dmg -> 4 HP lost");
    }

    #[test]
    fn two_sided_pair_emits_preview_then_commit_and_one_sided_emits_commit() {
        let cat = synthetic_catalog();
        let you = board_with(&[
            (0, GridSlotInput::base("pyromancer")),
            (4, GridSlotInput::base("sun_idol")),
        ]);
        let enemy = board_with(&[(0, GridSlotInput::base("vampire"))]);
        let trace = simulate(&cat, &you, &enemy);

        // Frame 0: Start
        assert_eq!(trace.frames[0].kind, FrameKind::Start);
        // Pair 1 (2-sided): Frame 1 = Preview (committed HP unchanged!), Frame 2 = Commit
        assert_eq!(trace.frames[1].kind, FrameKind::Preview);
        assert_eq!(trace.frames[1].vitals[0].hp, START_HP);
        assert_eq!(trace.frames[1].vitals[1].hp, START_HP);
        assert_eq!(trace.frames[2].kind, FrameKind::Commit);
        assert_eq!(trace.frames[2].vitals[1].hp, START_HP - 6 + 3); // Pyro 6, Vampire 3+3 (0 SH)
        // Pair 2 (1-sided You Sun Idol): Frame 3 = Commit immediately
        assert_eq!(trace.frames[3].kind, FrameKind::Commit);
        assert_eq!(trace.frames[3].active_side, Some(Side::You));
        assert_eq!(trace.frames[3].vitals[0].shield, 9);
    }

    #[test]
    fn simultaneous_hostile_and_friendly_destroy_preserves_seat_symmetry_and_graveyard_order() {
        let cat = GridCatalog::starter();

        // Case 1: Hostile Assassin destroys Enemy's slot 0 (Blood Altar) in the same Phase 2d where
        // Enemy's Blood Altar destroys Enemy's slot 3 (Mimic); Lich later pops top of Enemy graveyard.
        // Must produce identical mirrored results regardless of which side is seat 0 vs seat 1!
        let a = board_with(&[(0, GridSlotInput::base("assassin"))]);
        let b = board_with(&[
            (0, GridSlotInput::base("blood_altar")),
            (3, GridSlotInput::base("mimic")),
            (7, GridSlotInput::base("lich")),
        ]);
        let ab = simulate(&cat, &a, &b);
        let ba = simulate(&cat, &b, &a);
        assert_eq!(ab.outcome.mirrored(), ba.outcome);
        assert_eq!(ab.final_vitals[0], ba.final_vitals[1]);
        assert_eq!(ab.final_vitals[1], ba.final_vitals[0]);
        assert_eq!(ab.pairs_resolved, ba.pairs_resolved);
        assert_eq!(ab.frames.len(), ba.frames.len());

        // Case 2: Hostile Assassin at slot 3 and Enemy's Blood Altar at slot 0 BOTH target Enemy's slot 3
        // in the exact same Phase 2d — both must be credited symmetrically!
        let c = board_with(&[(3, GridSlotInput::base("assassin"))]);
        let d = board_with(&[
            (0, GridSlotInput::base("blood_altar")),
            (3, GridSlotInput::base("sun_idol")),
        ]);
        let cd = simulate(&cat, &c, &d);
        let dc = simulate(&cat, &d, &c);
        assert_eq!(cd.outcome.mirrored(), dc.outcome);
        assert_eq!(cd.final_vitals[0], dc.final_vitals[1]);
        assert_eq!(cd.final_vitals[1], dc.final_vitals[0]);
        assert_eq!(cd.pairs_resolved, dc.pairs_resolved);
        assert_eq!(cd.frames.len(), dc.frames.len());
    }
}
