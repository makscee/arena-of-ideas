//! Truthful, human-readable battle playback presentation helpers (`makscee/games#56`).
//!
//! Pure-Rust, Bevy-free module consuming [`BattleTrace`] and [`ResolvedEvent`]s directly:
//! - Plain human language for beats, events, and queues (zero raw `card_id`s or `{:?}` debug text)
//! - Cursor-strict accumulating chronicle that rewinds deterministically and hides future beats
//! - Resolved beams derived solely from `frame.events` (never reconstructed from printed clauses)
//! - Playback-first card battle records & Shield source breakdowns
//! - Explicit win/loss/draw Verdict with exact reason, life consequence, next action, and factual
//!   decisive exchange jump (no invented counterfactuals)
//! - Adaptive beat pacing (brief opening look, quick simple beats, roomy traps/echoes/swings)
//! - Separate pre-fight snapshot of the player's own original lineup for hold-to-recall

use crate::grid_cards::GridCatalog;
use crate::grid_combat::{
    ActionFailKind, BattleFrame, BattleOutcome, BattleTrace, BeatOrigin, BlockReason,
    CardFaceState, CardUid, CombatCard, EventTarget, FailReason, FrameKind, GRID_SLOTS,
    HostileActionKind, MAX_HP, PlayerVitals, QueueCancelReason, ReflectKind, ResolvedEvent,
    ResolvedEventKind, Side, slot_name,
};
use crate::grid_run::{
    GridRunState, MAX_GOLD_CARRYOVER, R8_MAX_ATTEMPTS, R8_MAX_DRAW_REPLAYS,
    R8_RETRY_STIPEND, base_allowance,
};

/// A single ordered registry drives the compact rows, expanded list, and history.
/// Unimplemented counters stay at zero until combat owns a corresponding field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEffectKind {
    Shield,
    Regeneration,
    Mana,
    Reflect,
    Poison,
    Weakness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEffectGroup {
    Buff,
    Debuff,
}

impl StatusEffectGroup {
    pub fn title(self) -> &'static str {
        match self {
            Self::Buff => "Buffs",
            Self::Debuff => "Debuffs",
        }
    }
}

impl StatusEffectKind {
    pub const ALL: [Self; 6] = [
        Self::Shield,
        Self::Regeneration,
        Self::Mana,
        Self::Reflect,
        Self::Poison,
        Self::Weakness,
    ];

    pub fn group(self) -> StatusEffectGroup {
        match self {
            Self::Shield | Self::Regeneration | Self::Mana | Self::Reflect => {
                StatusEffectGroup::Buff
            }
            Self::Poison | Self::Weakness => StatusEffectGroup::Debuff,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Shield => "Shield",
            Self::Regeneration => "Regeneration",
            Self::Mana => "Mana",
            Self::Reflect => "Reflect",
            Self::Poison => "Poison",
            Self::Weakness => "Weakness",
        }
    }

    pub fn description(self) -> String {
        match self {
            Self::Shield => "Absorbs direct damage before it reaches HP. Poison bypasses Shield.".into(),
            Self::Regeneration => "Restores HP over time, up to maximum HP.".into(),
            Self::Mana => "Stored power for effects that spend Mana.".into(),
            Self::Reflect => format!("Returns half (rounded up) or all of the next hit of {} or more damage. The original hit still lands.", crate::grid_combat::REFLECT_THRESHOLD),
            Self::Poison => "Deals its count directly to HP on a normal reveal or re-flip and once at battle end. Normally halves after each tick, rounding down.".into(),
            Self::Weakness => "Reduces damage dealt.".into(),
        }
    }

    pub fn read(self, v: &PlayerVitals) -> StatusEffectEntry {
        let value = match self {
            Self::Shield => v.shield,
            Self::Poison => v.poison,
            Self::Reflect => match v.reflect {
                None => 0,
                Some(ReflectKind::Half) => 1,
                Some(ReflectKind::Full) => 2,
            },
            Self::Regeneration | Self::Mana | Self::Weakness => 0,
        };
        StatusEffectEntry { kind: self, value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusEffectEntry {
    pub kind: StatusEffectKind,
    pub value: i32,
}

impl StatusEffectEntry {
    pub fn display_value(self) -> String {
        match (self.kind, self.value) {
            (StatusEffectKind::Reflect, 1) => "½".into(),
            (StatusEffectKind::Reflect, 2) => "Full".into(),
            _ => self.value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VitalsView {
    pub hp: i32,
    pub max_hp: i32,
    pub hp_delta: i32,
    pub effects: Vec<StatusEffectEntry>,
}

impl VitalsView {
    pub fn from_frame(frame: &BattleFrame, previous: Option<&BattleFrame>, side: Side) -> Self {
        let v = &frame.vitals[side.idx()];
        let hp_delta = match frame.kind {
            FrameKind::Commit | FrameKind::FinalPoison => {
                previous.map_or(0, |p| v.hp - p.vitals[side.idx()].hp)
            }
            _ => 0,
        };
        let effects = StatusEffectKind::ALL
            .into_iter()
            .map(|k| k.read(v))
            .filter(|e| e.value > 0)
            .collect();
        Self {
            hp: v.hp,
            max_hp: MAX_HP,
            hp_delta,
            effects,
        }
    }

    pub fn fraction(&self) -> f32 {
        (self.hp as f32 / self.max_hp.max(1) as f32).clamp(0.0, 1.0)
    }

    pub fn group(&self, group: StatusEffectGroup) -> impl Iterator<Item = StatusEffectEntry> + '_ {
        self.effects
            .iter()
            .copied()
            .filter(move |e| e.kind.group() == group && e.value > 0)
    }

    pub fn compact(&self, group: StatusEffectGroup) -> (Vec<StatusEffectEntry>, usize) {
        let mut entries: Vec<_> = self.group(group).collect();
        let hidden = if entries.len() > 3 {
            entries.len() - 2
        } else {
            0
        };
        entries.truncate(entries.len() - hidden);
        (entries, hidden)
    }

    /// Dedicated gallery fixture. Never called by the live frame adapter.
    pub fn crowded_for_capture(mut self) -> Self {
        self.effects = StatusEffectKind::ALL
            .into_iter()
            .map(|kind| StatusEffectEntry { kind, value: 1 })
            .collect();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectHistoryPoint {
    pub frame_index: usize,
    pub label: String,
    pub effect: StatusEffectEntry,
}

pub fn effect_history(
    trace: &BattleTrace,
    cursor: usize,
    side: Side,
    kind: StatusEffectKind,
) -> Vec<EffectHistoryPoint> {
    trace
        .frames
        .iter()
        .take(cursor.saturating_add(1))
        .filter_map(|frame| {
            let label = match frame.kind {
                FrameKind::Preview => return None,
                FrameKind::Start => "Start".into(),
                FrameKind::Commit => format!("#{}", frame.pair_number),
                FrameKind::FinalPoison => "End".into(),
            };
            Some(EffectHistoryPoint {
                frame_index: frame.index,
                label,
                effect: kind.read(&frame.vitals[side.idx()]),
            })
        })
        .collect()
}

/// Match the pre-fight slot by UID, even for two identical cards that changed places.
/// A summoned card must never inherit the stack formerly occupying its slot.
pub fn revealed_copies(
    start: &BattleFrame,
    lineup: &[Option<OriginalLineupCard>; GRID_SLOTS],
    card: &CombatCard,
) -> Option<u8> {
    if card.face != CardFaceState::Revealed {
        return None;
    }
    if card.golden {
        return Some(3);
    }
    let original = start.grids[Side::You.idx()]
        .iter()
        .position(|c| c.as_ref().is_some_and(|c| c.uid == card.uid))
        .and_then(|slot| lineup[slot].as_ref());
    Some(original.map_or(1, |c| c.copies.clamp(1, 2)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeSide {
    pub title: String,
    pub repeat: &'static str,
    pub detail: String,
    pub waiting: bool,
}

/// Compact result for one recorded action in the exchange or the battle journal.
pub fn exchange_event(catalog: &GridCatalog, ev: &ResolvedEvent, champion: bool) -> String {
    use ResolvedEventKind::*;
    let target = match ev.target {
        EventTarget::Player(side) => side_name(side, champion).to_owned(),
        EventTarget::Slot { slot, .. } => format!("slot #{}", slot + 1),
    };
    match ev.kind {
        DamageDealt {
            raw,
            shield_absorbed,
            reflected,
            from_trap,
            ..
        } => {
            let source = if from_trap {
                "trap "
            } else if reflected {
                "reflected "
            } else {
                ""
            };
            let mut line = format!("{raw} {source}damage to {target}");
            if shield_absorbed > 0 {
                line.push_str(&format!(" ({shield_absorbed} absorbed)"));
            }
            line
        }
        TrapSprung { blocked_action, .. } => {
            format!("Trap blocked {}", hostile_verb(blocked_action))
        }
        TrapRehid => "Re-hid".into(),
        ShieldGained { amount } => format!("+{amount} Shield"),
        WardBroken => format!("Broke Ward on {target}"),
        CardsSwapped { .. } => format!("Swapped with {target}"),
        TokenSummoned { .. } => format!("Summoned face-down in {target}"),
        CardResurrected { .. } => format!("Revived face-down in {target}"),
        CardSealed { .. } => format!("Sealed {target}"),
        CardDestroyed { .. } => format!("Destroyed card in {target}"),
        WardGranted { already_warded } => if already_warded {
            format!("Ward already on {target}")
        } else {
            format!("Granted Ward to {target}")
        },
        Healed { effective, .. } => format!("Restored {effective} HP"),
        PoisonCleansed { effective, .. } => format!("Cleansed {effective} Poison"),
        EchoArmed => "Armed Echo".into(),
        EchoQueued { .. } => "Queued Echo".into(),
        RewindQueued { unsealed_instead: false } => format!("Queued re-flip of {target}"),
        ShieldStripped { effective, .. } => format!("Stripped {effective} Shield"),
        ShieldStolen { effective, .. } => format!("Stole {effective} Shield"),
        ShieldSpent { amount } => format!("Spent {amount} Shield"),
        PoisonApplied { effective, .. } => format!("+{effective} Poison to {target}"),
        PoisonTicked { hp_lost, .. } => format!("Poison cost {target} {hp_lost} HP"),
        ActionFailed {
            action: ActionFailKind::BreakWard,
            reason: FailReason::NoWardPresent,
        } => "No Ward to break".into(),
        ActionBlocked { action, reason } => {
            let why = match reason {
                BlockReason::MirrorTrap => "Trap",
                BlockReason::WardConsumed => "Ward",
                BlockReason::SourceDestroyedOrSealed => "lost source",
            };
            format!("{} blocked by {why}", hostile_verb(action))
        }
        _ => format_event(catalog, ev, champion),
    }
}

/// A vacancy has no actor on either side. A one-sided reveal leaves the other side waiting.
/// The engine skips vacant sweep positions, so never infer a slot from the pair number.
pub fn exchange_side(
    catalog: &GridCatalog,
    frame: &BattleFrame,
    side: Side,
    champion: bool,
) -> ExchangeSide {
    let i = side.idx();
    let actor = frame.actors[i].as_ref();
    let mut result = ExchangeSide {
        title: String::new(),
        repeat: "",
        detail: String::new(),
        waiting: false,
    };
    match frame.kind {
        FrameKind::Start => {
            result.title = format!("{} HP", frame.vitals[i].hp);
            result.detail = "All cards face down".into();
        }
        FrameKind::FinalPoison => {
            result.title = "Final Poison".into();
            result.detail = frame
                .events
                .iter()
                .find_map(|e| match e.kind {
                    ResolvedEventKind::PoisonTicked { hp_lost, .. }
                        if e.target == EventTarget::Player(side) =>
                    {
                        Some(format!("Poison dealt {hp_lost} damage"))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| "No Poison damage".into());
        }
        FrameKind::Preview | FrameKind::Commit => {
            if let Some(a) = actor {
                result.title = card_display_name(catalog, &a.card_id, a.golden);
                result.repeat = match frame.origin {
                    BeatOrigin::Echo => " · Echo",
                    BeatOrigin::Rewind => " · Re-flip",
                    _ => "",
                };
            } else {
                result.waiting = true;
                result.title = if frame.actors.iter().all(Option::is_none) {
                    "✧"
                } else {
                    "—"
                }
                .into();
            }
            if frame.kind == FrameKind::Preview {
                result.detail = frame.pending_intents[i].join(" · ");
            } else {
                let events: Vec<_> = frame
                    .events
                    .iter()
                    .filter(|e| e.source.side == side)
                    .map(|e| exchange_event(catalog, e, champion))
                    .collect();
                let mut shown = events.len();
                while shown > 1
                    && events[..shown]
                        .iter()
                        .map(|s| s.chars().count())
                        .sum::<usize>()
                        > 148
                {
                    shown -= 1;
                }
                result.detail = events[..shown].join(" · ");
                if shown < events.len() {
                    result
                        .detail
                        .push_str(&format!("  +{} more", events.len() - shown));
                }
            }
            if result.detail.is_empty() {
                result.detail = if result.waiting {
                    "No reveal"
                } else if frame.kind == FrameKind::Preview {
                    "Pending"
                } else {
                    "No effect"
                }
                .into();
            }
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Human Language Formatters
// ---------------------------------------------------------------------------

pub const fn side_name(side: Side, is_champion: bool) -> &'static str {
    match (side, is_champion) {
        (Side::You, _) => "You",
        (Side::Enemy, true) => "Champion",
        (Side::Enemy, false) => "Opponent",
    }
}

pub const fn side_possessive(side: Side, is_champion: bool) -> &'static str {
    match (side, is_champion) {
        (Side::You, _) => "Your",
        (Side::Enemy, true) => "Champion's",
        (Side::Enemy, false) => "Opponent's",
    }
}

pub fn card_display_name(catalog: &GridCatalog, card_id: &str, golden: bool) -> String {
    let base = catalog
        .card(card_id)
        .map_or(card_id, |def| def.name.as_str());
    if golden {
        format!("Golden {base}")
    } else {
        base.to_string()
    }
}

pub fn slot_human(slot: usize) -> String {
    format!("#{} ({})", slot + 1, slot_name(slot))
}

pub const fn origin_human(origin: BeatOrigin) -> &'static str {
    match origin {
        BeatOrigin::Sweep => "Sweep",
        BeatOrigin::Echo => "Echo",
        BeatOrigin::Rewind => "Rewind",
        BeatOrigin::CapDrain => "Cap Drain",
    }
}

fn hostile_verb(kind: HostileActionKind) -> &'static str {
    match kind {
        HostileActionKind::Destroy => "Destroy",
        HostileActionKind::Seal => "Seal",
        HostileActionKind::SwapOpposite => "Swap",
    }
}

fn format_source_label(catalog: &GridCatalog, ev: &ResolvedEvent, is_champion: bool) -> String {
    match (&ev.source.card_id, ev.source.slot) {
        (Some(cid), Some(slot)) => format!(
            "{} {} (#{})",
            side_possessive(ev.source.side, is_champion),
            card_display_name(catalog, cid, ev.source.golden),
            slot + 1
        ),
        (Some(cid), None) => format!(
            "{} {}",
            side_possessive(ev.source.side, is_champion),
            card_display_name(catalog, cid, ev.source.golden)
        ),
        (None, Some(slot)) => format!(
            "{} slot #{}",
            side_possessive(ev.source.side, is_champion),
            slot + 1
        ),
        (None, None) => side_name(ev.source.side, is_champion).to_string(),
    }
}

fn format_target_label(catalog: &GridCatalog, target: &EventTarget, is_champion: bool) -> String {
    match target {
        EventTarget::Player(side) => side_name(*side, is_champion).to_string(),
        EventTarget::Slot {
            side,
            slot,
            card_id,
            golden,
            revealed,
        } => {
            if *revealed
                && let Some(cid) = card_id
            {
                format!(
                    "{} {} (#{})",
                    side_possessive(*side, is_champion),
                    card_display_name(catalog, cid, *golden),
                    slot + 1
                )
            } else if card_id.is_some() {
                format!(
                    "{} face-down card (#{})",
                    side_possessive(*side, is_champion),
                    slot + 1
                )
            } else {
                format!(
                    "{} empty slot #{}",
                    side_possessive(*side, is_champion),
                    slot + 1
                )
            }
        }
    }
}

/// Formats one truthful [`ResolvedEvent`] into plain human language without leaking hidden cards.
pub fn format_event(catalog: &GridCatalog, ev: &ResolvedEvent, is_champion: bool) -> String {
    let src = format_source_label(catalog, ev, is_champion);
    let dst = format_target_label(catalog, &ev.target, is_champion);
    match &ev.kind {
        ResolvedEventKind::CopiedEffect {
            copied_card_id,
            copied_golden,
            times,
        } => {
            let copied = card_display_name(catalog, copied_card_id, *copied_golden);
            if *times > 1 {
                format!("{src} copied {copied} ×{times}.")
            } else {
                format!("{src} copied {copied}.")
            }
        }
        ResolvedEventKind::TrapSprung {
            blocked_action, ..
        } => {
            format!(
                "{src} sprung! Blocked {} from {dst}.",
                hostile_verb(*blocked_action)
            )
        }
        ResolvedEventKind::TrapRehid => {
            format!("{src} re-hid face-down.")
        }
        ResolvedEventKind::PoisonCleansed {
            requested,
            effective,
        } => {
            if *effective > 0 {
                format!("{src} cleansed {effective} Poison from {dst}.")
            } else {
                format!("{src} tried to cleanse {requested} Poison (none present).")
            }
        }
        ResolvedEventKind::ShieldGained { amount } => {
            format!("{src} gained +{amount} Shield.")
        }
        ResolvedEventKind::WardGranted { already_warded } => {
            if *already_warded {
                format!("{src} refreshed Ward on {dst}.")
            } else {
                format!("{src} granted Ward to {dst}.")
            }
        }
        ResolvedEventKind::ReflectGranted { kind } => {
            let label = match kind {
                ReflectKind::Half => "Reflect ½",
                ReflectKind::Full => "Reflect Full",
            };
            format!(
                "{src} armed {label} ({}+ hit).",
                crate::grid_combat::REFLECT_THRESHOLD
            )
        }
        ResolvedEventKind::WardBroken => {
            format!("{src} broke Ward on {dst}.")
        }
        ResolvedEventKind::ActionBlocked { action, reason } => match reason {
            BlockReason::WardConsumed => {
                format!("{src}'s {} broke Ward on {dst} instead.", hostile_verb(*action))
            }
            BlockReason::MirrorTrap => {
                format!("{src}'s {} on {dst} was blocked by Mirror Trap.", hostile_verb(*action))
            }
            BlockReason::SourceDestroyedOrSealed => {
                format!("{src}'s {} was canceled (destroyed or sealed first).", hostile_verb(*action))
            }
        },
        ResolvedEventKind::CardDestroyed {
            hostile,
            target_had_committed_action,
        } => {
            if *target_had_committed_action {
                format!(
                    "{src} destroyed {dst} — its committed reveal still resolved."
                )
            } else if *hostile {
                format!("{src} destroyed {dst}.")
            } else {
                format!("{src} sacrificed {dst}.")
            }
        }
        ResolvedEventKind::CardSealed {
            pierces_ward,
            stole_ward,
            target_had_committed_action,
            ..
        } => {
            let mut extra = Vec::new();
            if *stole_ward {
                extra.push("stole Ward");
            } else if *pierces_ward {
                extra.push("pierced Ward");
            }
            if *target_had_committed_action {
                extra.push("committed reveal still resolved; future triggers blocked");
            }
            if extra.is_empty() {
                format!("{src} sealed {dst}.")
            } else {
                format!("{src} sealed {dst} ({}).", extra.join("; "))
            }
        }
        ResolvedEventKind::CardsSwapped {
            pierces_ward,
            mutual,
        } => {
            if *mutual {
                format!("{src} mutually swapped positions with {dst} (face-down).")
            } else if *pierces_ward {
                format!("{src} pierced Ward and swapped with {dst} (face-down).")
            } else {
                format!("{src} swapped positions with {dst} (face-down).")
            }
        }
        ResolvedEventKind::ShieldStripped {
            requested,
            effective,
        } => {
            if *effective > 0 {
                format!("{src} stripped {effective} Shield from {dst}.")
            } else if *requested >= 99 {
                format!("{src} found no Shield to strip on {dst}.")
            } else {
                format!("{src} found no Shield to strip on {dst} (up to {requested}).")
            }
        }
        ResolvedEventKind::ShieldStolen {
            requested,
            effective,
        } => {
            if *effective > 0 {
                format!("{src} stole {effective} Shield from {dst}.")
            } else {
                format!("{src} found no Shield to steal from {dst} (up to {requested}).")
            }
        }
        ResolvedEventKind::DamageDealt {
            raw,
            shield_absorbed,
            hp_lost,
            reflected,
            from_trap,
        } => {
            let kind_word = if *reflected {
                "reflected damage"
            } else if *from_trap {
                "trap damage"
            } else {
                "damage"
            };
            let breakdown = match (*shield_absorbed, *hp_lost) {
                (0, hp) => format!("{hp} HP lost"),
                (sh, 0) => format!("all {sh} absorbed by Shield"),
                (sh, hp) => format!("{sh} absorbed by Shield, {hp} HP lost"),
            };
            format!("{src} dealt {raw} {kind_word} to {dst} ({breakdown}).")
        }
        ResolvedEventKind::ReflectTriggered {
            kind,
            incoming_raw,
            reflected_raw,
        } => {
            let rk = match kind {
                ReflectKind::Half => "Reflect ½",
                ReflectKind::Full => "Reflect Full",
            };
            format!("{src}'s {rk} triggered on {incoming_raw} dmg → reflected {reflected_raw} to {dst}.")
        }
        ResolvedEventKind::ShieldSpent { amount } => {
            format!("{src} spent {amount} Shield.")
        }
        ResolvedEventKind::Healed {
            requested,
            effective,
            blocked_by_ko,
            capped_at_max,
        } => {
            if *blocked_by_ko {
                format!("{src} heal (+{requested} HP) blocked — already knocked out at 0 HP.")
            } else if *effective == 0 && *capped_at_max {
                format!("{src} heal (+{requested} HP) had no effect (already at {MAX_HP} HP).")
            } else if *capped_at_max {
                format!(
                    "{src} healed {dst} for +{effective} HP (capped at {MAX_HP} from +{requested})."
                )
            } else {
                format!("{src} healed {dst} for +{effective} HP.")
            }
        }
        ResolvedEventKind::PoisonApplied {
            requested,
            effective,
            capped,
            doubled,
            transferred,
        } => {
            let verb = if *transferred {
                "transferred"
            } else if *doubled {
                "doubled Poison by"
            } else {
                "applied"
            };
            if *capped && *effective == 0 {
                format!("{src} {verb} +{requested} Poison on {dst} (already capped at 8).")
            } else if *capped {
                format!("{src} {verb} +{effective} Poison on {dst} (capped at 8 from +{requested}).")
            } else {
                format!("{src} {verb} +{effective} Poison to {dst}.")
            }
        }
        ResolvedEventKind::PoisonDecaySkipped => {
            format!("{src} locked {dst}'s next Poison tick (skips decay).")
        }
        ResolvedEventKind::PoisonTicked {
            damage,
            hp_lost,
            remaining_poison,
            decay_skipped,
            is_final,
        } => {
            let prefix = if *is_final { "Final Poison" } else { "Poison" };
            let decay_note = if *decay_skipped {
                format!("decay skipped, stays {remaining_poison}")
            } else {
                format!("decays to {remaining_poison}")
            };
            format!("{prefix} dealt {damage} to {dst} ({hp_lost} HP lost; {decay_note}).")
        }
        ResolvedEventKind::TokenSummoned { card_id, warded } => {
            let nm = card_display_name(catalog, card_id, *warded);
            if *warded {
                format!("{src} summoned Warded {nm} face-down at {dst}.")
            } else {
                format!("{src} summoned {nm} face-down at {dst}.")
            }
        }
        ResolvedEventKind::CardResurrected { card_id, golden } => {
            let nm = card_display_name(catalog, card_id, *golden);
            let slot_txt = match &ev.target {
                EventTarget::Slot { slot, .. } => format!("#{}", slot + 1),
                EventTarget::Player(_) => dst,
            };
            format!("{src} revived {nm} face-down into slot {slot_txt}.")
        }
        ResolvedEventKind::CardFlippedFaceDown { unsealed_instead } => {
            if *unsealed_instead {
                format!("{src} unsealed {dst} instead of flipping it down.")
            } else {
                format!("{src} flipped {dst} face-down to trigger again.")
            }
        }
        ResolvedEventKind::RewindQueued { unsealed_instead } => {
            if *unsealed_instead {
                format!("{src} unsealed {dst} instead of rewinding it.")
            } else {
                format!("{src} queued a Rewind on {dst}.")
            }
        }
        ResolvedEventKind::EchoArmed => {
            format!("{src} armed Echo for the next reveal.")
        }
        ResolvedEventKind::EchoQueued {
            cause_slot,
            cause_card_id,
        } => {
            let cause = match (cause_card_id.as_deref(), cause_slot) {
                (Some(cid), Some(sl)) => {
                    format!(" from {} (#{})", card_display_name(catalog, cid, false), sl + 1)
                }
                _ => String::new(),
            };
            format!("{dst} queued a base Echo{cause}.")
        }
        ResolvedEventKind::QueuedTriggerCanceled { is_echo, reason } => {
            let kind_word = if *is_echo { "Echo" } else { "Rewind" };
            match reason {
                QueueCancelReason::UnsealedInstead => {
                    format!("Queued {kind_word} unsealed {dst} instead of firing.")
                }
                QueueCancelReason::Sealed => {
                    format!("Queued {kind_word} on {dst} was canceled (Sealed).")
                }
                QueueCancelReason::MissingOrMoved => {
                    format!("Queued {kind_word} at {dst} was canceled (card gone).")
                }
            }
        }
        ResolvedEventKind::ActionFailed { action, reason } => {
            let act = match action {
                ActionFailKind::CopyOpposite => "Copy opposite",
                ActionFailKind::Destroy => "Destroy",
                ActionFailKind::Seal => "Seal",
                ActionFailKind::SwapOpposite => "Swap",
                ActionFailKind::SummonToken => "Summon",
                ActionFailKind::Resurrect => "Revive",
                ActionFailKind::FlipFaceDown => "Flip face-down",
                ActionFailKind::ImmediateReveal => "Rewind",
                ActionFailKind::BreakWard => "Break Ward",
                ActionFailKind::CleansePoison => "Cleanse",
                ActionFailKind::StripShield => "Strip Shield",
                ActionFailKind::StealShield => "Steal Shield",
            };
            let why = match reason {
                FailReason::NoTarget => "no valid target",
                FailReason::TargetFaceDown => "opposite card still face-down",
                FailReason::TargetCannotBeCopied => "target cannot be copied",
                FailReason::EmptyGraveyard => "graveyard is empty",
                FailReason::NoEmptySlot => "no empty adjacent slot",
                FailReason::NoWardPresent => "no Ward to break",
                FailReason::NoShieldPresent => "no Shield to remove",
                FailReason::NoPoisonPresent => "no Poison to cleanse",
                FailReason::AlreadyFlippedBySource => "already flipped by this card",
                FailReason::AlreadyFaceDown => "target is already face-down",
            };
            format!("{src}'s {act} missed ({why}).")
        }
        ResolvedEventKind::CapTriggered => {
            "60-beat limit reached — draining remaining reveals directly.".to_string()
        }
    }
}

pub fn frame_headline(
    catalog: &GridCatalog,
    frame: &BattleFrame,
    is_champion: bool,
) -> String {
    match frame.kind {
        FrameKind::Start => "Opening Look · All cards face-down".to_string(),
        FrameKind::FinalPoison => "Final Poison Tick · End of Cascade".to_string(),
        FrameKind::Preview | FrameKind::Commit => {
            let phase_word = if frame.kind == FrameKind::Preview {
                "Reveal (Pending)"
            } else {
                "Resolution"
            };
            let origin_tag = match frame.origin {
                BeatOrigin::Sweep => format!("Pair {}", frame.pair_number),
                BeatOrigin::Echo => {
                    let cause_note = frame
                        .beat_causes
                        .iter()
                        .flatten()
                        .next()
                        .map(|c| {
                            format!(
                                " via {} #{}",
                                card_display_name(catalog, &c.source_card_id, c.source_golden),
                                c.source_slot + 1
                            )
                        })
                        .unwrap_or_default();
                    format!("Echo{} · Pair {}", cause_note, frame.pair_number)
                }
                BeatOrigin::Rewind => {
                    let cause_note = frame
                        .beat_causes
                        .iter()
                        .flatten()
                        .next()
                        .map(|c| {
                            format!(
                                " via {} #{}",
                                card_display_name(catalog, &c.source_card_id, c.source_golden),
                                c.source_slot + 1
                            )
                        })
                        .unwrap_or_default();
                    format!("Rewind{} · Pair {}", cause_note, frame.pair_number)
                }
                BeatOrigin::CapDrain => format!("Cap Drain · Pair {}", frame.pair_number),
            };
            let pair_cards = match (&frame.actors[0], &frame.actors[1]) {
                (Some(y), Some(e)) => format!(
                    "{} (#{}) vs {} (#{})",
                    card_display_name(catalog, &y.card_id, y.golden),
                    y.slot + 1,
                    card_display_name(catalog, &e.card_id, e.golden),
                    e.slot + 1
                ),
                (Some(y), None) => format!(
                    "Your {} (#{})",
                    card_display_name(catalog, &y.card_id, y.golden),
                    y.slot + 1
                ),
                (None, Some(e)) => format!(
                    "{} {} (#{})",
                    side_possessive(Side::Enemy, is_champion),
                    card_display_name(catalog, &e.card_id, e.golden),
                    e.slot + 1
                ),
                (None, None) => "Board step".to_string(),
            };
            format!("{origin_tag} · {phase_word} — {pair_cards}")
        }
    }
}

pub fn frame_subheadline(
    catalog: &GridCatalog,
    frame: &BattleFrame,
    is_champion: bool,
) -> String {
    match frame.kind {
        FrameKind::Start => {
            let next_str = format_next_positions(frame, is_champion);
            if next_str.is_empty() {
                "All cards start face-down behind colored backs.".to_string()
            } else {
                format!("{next_str} · Hold R to view your starting lineup")
            }
        }
        FrameKind::Preview => {
            let mut parts = Vec::new();
            if !frame.pending_intents[0].is_empty() {
                parts.push(format!("You intend: {}", frame.pending_intents[0].join(", ")));
            }
            if !frame.pending_intents[1].is_empty() {
                parts.push(format!(
                    "{} intends: {}",
                    side_name(Side::Enemy, is_champion),
                    frame.pending_intents[1].join(", ")
                ));
            }
            if parts.is_empty() {
                "Simultaneous reveal — vitals uncommitted.".to_string()
            } else {
                parts.join("  |  ")
            }
        }
        FrameKind::Commit | FrameKind::FinalPoison => {
            // Prioritize dramatic resolved events first (trap, block, reflect, damage, destroy/seal).
            if let Some(ev) = frame.events.iter().find(|e| {
                matches!(
                    e.kind,
                    ResolvedEventKind::TrapSprung { .. }
                        | ResolvedEventKind::ReflectTriggered { .. }
                        | ResolvedEventKind::ActionBlocked { .. }
                )
            }) {
                return format_event(catalog, ev, is_champion);
            }
            if let Some(ev) = frame.events.iter().find(|e| {
                matches!(
                    e.kind,
                    ResolvedEventKind::DamageDealt { hp_lost, .. } if hp_lost > 0
                )
            }) {
                return format_event(catalog, ev, is_champion);
            }
            if let Some(ev) = frame.events.first() {
                return format_event(catalog, ev, is_champion);
            }
            "Resolved with no board changes.".to_string()
        }
    }
}

pub fn format_next_positions(frame: &BattleFrame, is_champion: bool) -> String {
    let fmt_one = |side: Side, hint: Option<crate::grid_combat::NextSlotHint>| -> Option<String> {
        let h = hint?;
        let tag = match h.origin {
            BeatOrigin::Sweep => format!("{} #{}", side_name(side, is_champion), h.slot + 1),
            BeatOrigin::Echo => format!("{} #{} (Echo)", side_name(side, is_champion), h.slot + 1),
            BeatOrigin::Rewind => {
                format!("{} #{} (Rewind)", side_name(side, is_champion), h.slot + 1)
            }
            BeatOrigin::CapDrain => format!("{} #{}", side_name(side, is_champion), h.slot + 1),
        };
        Some(tag)
    };
    let mut out = Vec::new();
    if let Some(s) = fmt_one(Side::You, frame.next_active_slots[0]) {
        out.push(s);
    }
    if let Some(s) = fmt_one(Side::Enemy, frame.next_active_slots[1]) {
        out.push(s);
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("Next up: {}", out.join(" & "))
    }
}

pub fn format_queue_strip(frame: &BattleFrame, is_champion: bool) -> String {
    let fmt_slots = |v: &[usize]| -> String {
        if v.is_empty() {
            "none".to_string()
        } else {
            v.iter()
                .map(|&s| format!("#{}", s + 1))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let next = format_next_positions(frame, is_champion);
    let has_queues = !frame.pending_echo_slots[0].is_empty()
        || !frame.pending_echo_slots[1].is_empty()
        || !frame.pending_rewind_slots[0].is_empty()
        || !frame.pending_rewind_slots[1].is_empty();
    if !has_queues {
        if frame.kind == FrameKind::Preview {
            "Simultaneous reveal — vitals uncommitted · Resolving next".to_string()
        } else if next.is_empty() {
            "Cascade complete · No remaining reveals".to_string()
        } else {
            format!("{next}  ·  No queued Echoes or Rewinds")
        }
    } else {
        let foe = side_name(Side::Enemy, is_champion);
        format!(
            "Echo: You [{}] / {foe} [{}]  ·  Rewind: You [{}] / {foe} [{}]",
            fmt_slots(&frame.pending_echo_slots[0]),
            fmt_slots(&frame.pending_echo_slots[1]),
            fmt_slots(&frame.pending_rewind_slots[0]),
            fmt_slots(&frame.pending_rewind_slots[1]),
        )
    }
}

// ---------------------------------------------------------------------------
// Cursor-Strict Accumulating Chronicle (Rewinds Deterministically, Hides Future)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleEntry {
    pub frame_index: usize,
    pub pair_number: usize,
    pub kind: FrameKind,
    pub origin: BeatOrigin,
    pub has_trap: bool,
    pub headline: String,
    pub lines: Vec<String>,
}

/// Builds the full battle chronicle strictly through `cursor` (`0..=cursor`).
/// Scrubbing backward removes future entries deterministically and hides the future.
pub fn build_chronicle_through(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    cursor: usize,
    is_champion: bool,
) -> Vec<ChronicleEntry> {
    if trace.frames.is_empty() {
        return Vec::new();
    }
    let end = cursor.min(trace.frames.len() - 1);
    let mut entries = Vec::new();
    for frame in &trace.frames[0..=end] {
        // Past Preview frames are superseded by their Commit frame so pending intents never
        // impersonate resolved outcomes; ONLY show Preview when the cursor is currently ON it!
        if frame.kind == FrameKind::Preview && frame.index < end {
            continue;
        }
        let has_trap = frame
            .events
            .iter()
            .any(|e| matches!(e.kind, ResolvedEventKind::TrapSprung { .. }));
        let headline = frame_headline(catalog, frame, is_champion);
        let lines = match frame.kind {
            FrameKind::Start => {
                vec!["All cards start face-down behind colored backs.".to_string()]
            }
            FrameKind::Preview => {
                let mut out = Vec::new();
                if !frame.pending_intents[0].is_empty() {
                    out.push(format!(
                        "[Pending] You: {}",
                        frame.pending_intents[0].join(" · ")
                    ));
                }
                if !frame.pending_intents[1].is_empty() {
                    out.push(format!(
                        "[Pending] {}: {}",
                        side_name(Side::Enemy, is_champion),
                        frame.pending_intents[1].join(" · ")
                    ));
                }
                if out.is_empty() {
                    out.push("[Pending] Simultaneous reveal — vitals uncommitted.".to_string());
                }
                out
            }
            FrameKind::Commit | FrameKind::FinalPoison => {
                if frame.events.is_empty() {
                    vec!["No board or vital changes.".to_string()]
                } else {
                    frame
                        .events
                        .iter()
                        .map(|ev| format_event(catalog, ev, is_champion))
                        .collect()
                }
            }
        };
        entries.push(ChronicleEntry {
            frame_index: frame.index,
            pair_number: frame.pair_number,
            kind: frame.kind,
            origin: frame.origin,
            has_trap,
            headline,
            lines,
        });
    }
    entries
}

/// Returns the most recent `max_lines` human-readable event lines accumulated through `cursor`.
pub fn recent_chronicle_lines(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    cursor: usize,
    is_champion: bool,
    max_lines: usize,
) -> Vec<String> {
    let entries = build_chronicle_through(catalog, trace, cursor, is_champion);
    let mut flat = Vec::new();
    for entry in entries {
        for line in entry.lines {
            let prefix = if entry.pair_number > 0 {
                format!("P{}: ", entry.pair_number)
            } else {
                String::new()
            };
            flat.push(format!("{prefix}{line}"));
        }
    }
    let start = flat.len().saturating_sub(max_lines);
    flat[start..].to_vec()
}

// ---------------------------------------------------------------------------
// Resolved Beams (Derived Strictly from `frame.events` — Zero Clause Reconstruction)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamStyle {
    Damage,
    TrapDamage,
    ReflectDamage,
    Shield,
    Heal,
    Poison,
    HostileSuccess,
    HostileBlocked,
    Support,
    SummonOrQueue,
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackBeam {
    pub from_side: Side,
    pub from_slot: Option<usize>,
    pub target: EventTarget,
    pub style: BeamStyle,
    pub label: String,
    pub dashed: bool,
}

/// Computes truthful directional beams directly from `frame.events`.
/// On `Preview` frames, returns empty (pending intents are shown as pending badges, never solid hit beams).
pub fn compute_resolved_beams(frame: &BattleFrame) -> Vec<PlaybackBeam> {
    if !matches!(frame.kind, FrameKind::Commit | FrameKind::FinalPoison) {
        return Vec::new();
    }
    let mut beams = Vec::new();
    for ev in &frame.events {
        let beam = match &ev.kind {
            ResolvedEventKind::DamageDealt {
                raw,
                shield_absorbed,
                hp_lost,
                reflected,
                from_trap,
            } => {
                let label = match (*shield_absorbed, *hp_lost) {
                    (0, hp) => format!("-{hp} HP"),
                    (sh, 0) => format!("{sh} SH blocked"),
                    (sh, hp) => format!("{raw} ({sh} SH, -{hp} HP)"),
                };
                let style = if *reflected {
                    BeamStyle::ReflectDamage
                } else if *from_trap {
                    BeamStyle::TrapDamage
                } else {
                    BeamStyle::Damage
                };
                Some(PlaybackBeam {
                    from_side: ev.source.side,
                    from_slot: ev.source.slot,
                    target: ev.target.clone(),
                    style,
                    label,
                    dashed: false,
                })
            }
            ResolvedEventKind::TrapSprung { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::TrapDamage,
                label: "TRAP SPRUNG".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::ActionBlocked { reason, .. } => {
                let lbl = match reason {
                    BlockReason::WardConsumed => "WARD BLOCKED",
                    BlockReason::MirrorTrap => "BLOCKED BY TRAP",
                    BlockReason::SourceDestroyedOrSealed => "CANCELED",
                };
                Some(PlaybackBeam {
                    from_side: ev.source.side,
                    from_slot: ev.source.slot,
                    target: ev.target.clone(),
                    style: BeamStyle::HostileBlocked,
                    label: lbl.to_string(),
                    dashed: true,
                })
            }
            ResolvedEventKind::CardDestroyed { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::HostileSuccess,
                label: "DESTROYED".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::CardSealed { stole_ward, .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::HostileSuccess,
                label: if *stole_ward {
                    "SEALED + WARD".to_string()
                } else {
                    "SEALED".to_string()
                },
                dashed: false,
            }),
            ResolvedEventKind::CardsSwapped { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::HostileSuccess,
                label: "SWAPPED".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::WardBroken => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::HostileBlocked,
                label: "WARD BROKEN".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::ShieldGained { amount } if *amount > 0 => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::Shield,
                label: format!("+{amount} SH"),
                dashed: false,
            }),
            ResolvedEventKind::ShieldStripped { effective, .. } if *effective > 0 => {
                Some(PlaybackBeam {
                    from_side: ev.source.side,
                    from_slot: ev.source.slot,
                    target: ev.target.clone(),
                    style: BeamStyle::Shield,
                    label: format!("-{effective} SH"),
                    dashed: false,
                })
            }
            ResolvedEventKind::ShieldStolen { effective, .. } if *effective > 0 => {
                Some(PlaybackBeam {
                    from_side: ev.source.side,
                    from_slot: ev.source.slot,
                    target: ev.target.clone(),
                    style: BeamStyle::Shield,
                    label: format!("STOLE {effective} SH"),
                    dashed: false,
                })
            }
            ResolvedEventKind::Healed { effective, .. } if *effective > 0 => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::Heal,
                label: format!("+{effective} HP"),
                dashed: false,
            }),
            ResolvedEventKind::PoisonApplied { effective, .. } if *effective > 0 => {
                Some(PlaybackBeam {
                    from_side: ev.source.side,
                    from_slot: ev.source.slot,
                    target: ev.target.clone(),
                    style: BeamStyle::Poison,
                    label: format!("+{effective} PSN"),
                    dashed: false,
                })
            }
            ResolvedEventKind::WardGranted { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::Support,
                label: "WARD".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::TokenSummoned { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::SummonOrQueue,
                label: "SUMMON".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::CardResurrected { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::SummonOrQueue,
                label: "REVIVED".to_string(),
                dashed: false,
            }),
            ResolvedEventKind::CardFlippedFaceDown { unsealed_instead } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::SummonOrQueue,
                label: if *unsealed_instead {
                    "UNSEALED".to_string()
                } else {
                    "FLIP DOWN".to_string()
                },
                dashed: false,
            }),
            ResolvedEventKind::RewindQueued { unsealed_instead } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::SummonOrQueue,
                label: if *unsealed_instead {
                    "UNSEALED".to_string()
                } else {
                    "REWIND".to_string()
                },
                dashed: false,
            }),
            ResolvedEventKind::CopiedEffect { .. } => Some(PlaybackBeam {
                from_side: ev.source.side,
                from_slot: ev.source.slot,
                target: ev.target.clone(),
                style: BeamStyle::Copy,
                label: "COPIED".to_string(),
                dashed: false,
            }),
            _ => None,
        };
        if let Some(b) = beam {
            beams.push(b);
        }
    }
    beams
}

// ---------------------------------------------------------------------------
// Playback Inspector & Shield Sources (Cursor-Strict)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardBattleRecord {
    pub card_id: String,
    pub golden: bool,
    pub side: Side,
    pub slot: usize,
    pub uid: CardUid,
    pub status_tags: Vec<String>,
    pub pending_now: Vec<String>,
    pub effects_through_cursor: Vec<String>,
}

/// Builds a battle-first inspection record for a revealed card (strictly through `cursor`).
/// Returns `None` for any face-down unrevealed card so hidden identities can never leak.
pub fn inspect_card_in_battle(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    cursor: usize,
    side: Side,
    slot: usize,
    is_champion: bool,
) -> Option<CardBattleRecord> {
    let frame = trace.frames.get(cursor)?;
    let card = frame.grids[side.idx()].get(slot)?.as_ref()?;
    if card.face != CardFaceState::Revealed {
        return None;
    }
    let (uid, card_id, golden) = (card.uid, card.card_id.clone(), card.golden);
    let mut status_tags = Vec::new();
    if card.warded {
        status_tags.push("Warded".to_string());
    }
    if card.sealed {
        status_tags.push("Sealed".to_string());
    }
    if status_tags.is_empty() {
        status_tags.push("Revealed".to_string());
    }

    let pending_now = if frame.kind == FrameKind::Preview
        && frame.actors[side.idx()]
            .as_ref()
            .is_some_and(|a| a.uid == uid)
    {
        frame.pending_intents[side.idx()].clone()
    } else {
        Vec::new()
    };

    let mut effects = Vec::new();
    for past in &trace.frames[0..=cursor] {
        for ev in &past.events {
            if ev.source.uid == Some(uid) {
                let prefix = if past.pair_number > 0 {
                    format!("P{}: ", past.pair_number)
                } else {
                    String::new()
                };
                effects.push(format!("{prefix}{}", format_event(catalog, ev, is_champion)));
            }
        }
    }

    Some(CardBattleRecord {
        card_id,
        golden,
        side,
        slot,
        uid,
        status_tags,
        pending_now,
        effects_through_cursor: effects,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldSourceLine {
    pub label: String,
    pub amount: i32,
    pub stolen: bool,
    pub pair_number: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldBreakdown {
    pub side: Side,
    pub current_shield: i32,
    pub total_gained: i32,
    pub total_consumed: i32,
    pub sources: Vec<ShieldSourceLine>,
}

pub fn inspect_shield_sources(
    catalog: &GridCatalog,
    frame: &BattleFrame,
    side: Side,
) -> ShieldBreakdown {
    let idx = side.idx();
    let mut sources = Vec::new();
    let mut total_gained = 0;
    for contrib in &frame.shield_sources[idx] {
        total_gained += contrib.amount;
        let nm = card_display_name(catalog, &contrib.card_id, contrib.golden);
        let slot_txt = contrib
            .slot
            .map(|s| format!(" (#{})", s + 1))
            .unwrap_or_default();
        let verb = if contrib.stolen { "stole" } else { "gained" };
        sources.push(ShieldSourceLine {
            label: format!("P{}: {nm}{slot_txt} {verb} +{}", contrib.pair_number, contrib.amount),
            amount: contrib.amount,
            stolen: contrib.stolen,
            pair_number: contrib.pair_number,
        });
    }
    ShieldBreakdown {
        side,
        current_shield: frame.vitals[idx].shield,
        total_gained,
        total_consumed: frame.shield_consumed[idx],
        sources,
    }
}

// ---------------------------------------------------------------------------
// Explicit Verdict & Decisive Exchange (Zero Invented Counterfactuals)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WinReason {
    DoubleKo {
        by_final_poison: bool,
    },
    Ko {
        winner: Side,
        by_final_poison: bool,
    },
    RemainingHp {
        you_hp: i32,
        enemy_hp: i32,
        after_final_poison: bool,
    },
    DamageTiebreak {
        tied_hp: i32,
        you_dmg: i32,
        enemy_dmg: i32,
    },
    ExactTie {
        tied_hp: i32,
        tied_dmg: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisiveExchange {
    pub frame_index: usize,
    pub pair_number: usize,
    pub headline: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleVerdict {
    pub outcome: BattleOutcome,
    pub title: String,
    pub reason: WinReason,
    pub reason_text: String,
    pub score_line: String,
    pub life_consequence: String,
    pub next_action_label: String,
    pub next_action_detail: String,
    pub decisive_exchange: Option<DecisiveExchange>,
}

/// Only Continue may consume the trace. Skip and all replay navigation remain read-only.
pub fn settle_once(
    run: &mut GridRunState,
    battle: &mut Option<BattleTrace>,
    settled: &mut bool,
) -> bool {
    if *settled {
        return false;
    }
    let Some(trace) = battle.take() else {
        return false;
    };
    *settled = true;
    run.finish_battle_to_next_shop(trace.outcome);
    true
}

pub fn compute_verdict(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    run: &GridRunState,
    is_champion: bool,
) -> BattleVerdict {
    let foe = side_name(Side::Enemy, is_champion);
    let yv = &trace.final_vitals[0];
    let ev = &trace.final_vitals[1];
    let had_final_poison = trace
        .frames
        .last()
        .is_some_and(|f| f.kind == FrameKind::FinalPoison);

    let title = match trace.outcome {
        BattleOutcome::YouWin => {
            if is_champion {
                "CHAMPION DEFEATED".to_string()
            } else {
                "VICTORY".to_string()
            }
        }
        BattleOutcome::EnemyWin => "DEFEAT".to_string(),
        BattleOutcome::Draw => "DRAW".to_string(),
    };

    let (reason, reason_text) = match (yv.hp <= 0, ev.hp <= 0) {
        (true, true) => (
            WinReason::DoubleKo {
                by_final_poison: had_final_poison,
            },
            if had_final_poison {
                "Both sides fell to 0 HP on the final Poison tick.".to_string()
            } else {
                "Both sides were knocked out at 0 HP simultaneously.".to_string()
            },
        ),
        (true, false) => (
            WinReason::Ko {
                winner: Side::Enemy,
                by_final_poison: had_final_poison,
            },
            if had_final_poison {
                format!("You fell to 0 HP on the final Poison tick ({foe} finished at {} HP).", ev.hp)
            } else {
                format!("Knocked out at 0 HP ({foe} finished at {} HP).", ev.hp)
            },
        ),
        (false, true) => (
            WinReason::Ko {
                winner: Side::You,
                by_final_poison: had_final_poison,
            },
            if had_final_poison {
                format!("{foe} fell to 0 HP on the final Poison tick (You finished at {} HP).", yv.hp)
            } else {
                format!("{foe} knocked out at 0 HP (You finished at {} HP).", yv.hp)
            },
        ),
        (false, false) => match yv.hp.cmp(&ev.hp) {
            std::cmp::Ordering::Greater | std::cmp::Ordering::Less => {
                let tail = if had_final_poison {
                    " after the final Poison tick"
                } else {
                    ""
                };
                let winner_str = if yv.hp > ev.hp { "You" } else { foe };
                (
                    WinReason::RemainingHp {
                        you_hp: yv.hp,
                        enemy_hp: ev.hp,
                        after_final_poison: had_final_poison,
                    },
                    format!(
                        "All reveals finished{tail} — {winner_str} won on remaining HP ({} vs {}).",
                        yv.hp, ev.hp
                    ),
                )
            }
            std::cmp::Ordering::Equal => match yv.total_hp_damage_dealt.cmp(&ev.total_hp_damage_dealt) {
                std::cmp::Ordering::Greater | std::cmp::Ordering::Less => {
                    let winner_str = if yv.total_hp_damage_dealt > ev.total_hp_damage_dealt {
                        "You"
                    } else {
                        foe
                    };
                    (
                        WinReason::DamageTiebreak {
                            tied_hp: yv.hp,
                            you_dmg: yv.total_hp_damage_dealt,
                            enemy_dmg: ev.total_hp_damage_dealt,
                        },
                        format!(
                            "HP tied at {}–{} — {winner_str} won the HP-damage tiebreak ({} vs {} HP dmg dealt).",
                            yv.hp, ev.hp, yv.total_hp_damage_dealt, ev.total_hp_damage_dealt
                        ),
                    )
                }
                std::cmp::Ordering::Equal => (
                    WinReason::ExactTie {
                        tied_hp: yv.hp,
                        tied_dmg: yv.total_hp_damage_dealt,
                    },
                    format!(
                        "Exact tie — both finished at {} HP with {} HP damage dealt.",
                        yv.hp, yv.total_hp_damage_dealt
                    ),
                ),
            },
        },
    };

    let score_line = format!(
        "You {} HP ({} SH, {} dmg dealt)  vs  {foe} {} HP ({} SH, {} dmg dealt)",
        yv.hp, yv.shield, yv.total_hp_damage_dealt, ev.hp, ev.shield, ev.total_hp_damage_dealt
    );

    let (life_consequence, next_action_label, mut next_action_detail) =
        compute_run_consequence(run, trace.outcome);

    // Shop-start cards can change the total after carryover and catch-up. Project the
    // real shop pass on a copy so rewind and Verdict never advance the live RNG.
    let mut projected = run.clone();
    projected.finish_battle_to_next_shop(trace.outcome);
    if projected.status == crate::grid_run::RunStatus::InProgress
        && projected.shop_bonus_gold_earned > 0
    {
        next_action_detail = format!(
            "{}g before shop effects + {}g from cards = {}g available.",
            projected.gold - projected.shop_bonus_gold_earned,
            projected.shop_bonus_gold_earned,
            projected.gold
        );
    }
    let decisive_exchange = find_decisive_exchange(catalog, trace, is_champion);

    BattleVerdict {
        outcome: trace.outcome,
        title,
        reason,
        reason_text,
        score_line,
        life_consequence,
        next_action_label,
        next_action_detail,
        decisive_exchange,
    }
}

fn compute_run_consequence(
    run: &GridRunState,
    outcome: BattleOutcome,
) -> (String, String, String) {
    let carry = run.gold.min(MAX_GOLD_CARRYOVER);
    if run.round < run.final_round {
        match outcome {
            BattleOutcome::YouWin => {
                let next_round = run.round + 1;
                let next_gold = carry + base_allowance(next_round);
                (
                    format!("Lives unchanged ({}/3).", run.lives),
                    format!("Continue to Round {next_round} Shop"),
                    format!("Next shop starts with {next_gold}g ({}g base + {carry}g carryover).", base_allowance(next_round)),
                )
            }
            BattleOutcome::Draw => {
                let next_round = run.round + 1;
                let next_gold = carry + base_allowance(next_round);
                (
                    format!("Lives unchanged ({}/3) · no catch-up gold on a draw.", run.lives),
                    format!("Continue to Round {next_round} Shop"),
                    format!("Next shop starts with {next_gold}g ({}g base + {carry}g carryover).", base_allowance(next_round)),
                )
            }
            BattleOutcome::EnemyWin => {
                let next_lives = (run.lives - 1).max(0);
                if next_lives == 0 {
                    (
                        "Lost final Life (0/3) — run defeated.".to_string(),
                        "Continue to Run Summary".to_string(),
                        "0 lives remaining; continuing ends this run.".to_string(),
                    )
                } else {
                    let next_round = run.round + 1;
                    let next_gold = carry + base_allowance(next_round) + 1;
                    (
                        format!("-1 Life ({next_lives}/3 remaining) · +1g catch-up next shop."),
                        format!("Continue to Round {next_round} Shop"),
                        format!("Next shop starts with {next_gold}g ({}g base + 1g catch-up + {carry}g carryover).", base_allowance(next_round)),
                    )
                }
            }
        }
    } else {
        // Round 8 (Today's Visible Champion)
        let next_attempt = run.r8_attempts + 1;
        match outcome {
            BattleOutcome::YouWin => (
                format!("Lives remaining: {}/3 · Cleared on attempt {next_attempt}/{R8_MAX_ATTEMPTS}.", run.lives),
                "Continue to Victory Summary".to_string(),
                "Champion defeated — run complete!".to_string(),
            ),
            BattleOutcome::EnemyWin => {
                let next_lives = (run.lives - 1).max(0);
                if next_attempt >= R8_MAX_ATTEMPTS {
                    (
                        format!("-1 Life ({next_lives}/3) · Final Champion attempt {next_attempt}/{R8_MAX_ATTEMPTS} used."),
                        "Continue to Run Summary".to_string(),
                        "Failed Clear — all 3 Champion attempts used.".to_string(),
                    )
                } else if next_lives == 0 {
                    (
                        "Lost final Life (0/3) — run defeated.".to_string(),
                        "Continue to Run Summary".to_string(),
                        "0 lives remaining; continuing ends this run.".to_string(),
                    )
                } else {
                    let next_gold = carry + R8_RETRY_STIPEND + 1;
                    (
                        format!("-1 Life ({next_lives}/3) · Attempt {next_attempt}/{R8_MAX_ATTEMPTS} used · +1g catch-up."),
                        format!("Continue to Counter-Tune Shop (Attempt {}/{R8_MAX_ATTEMPTS})", next_attempt + 1),
                        format!("Counter-tune with {next_gold}g ({R8_RETRY_STIPEND}g retry + 1g catch-up + {carry}g carryover)."),
                    )
                }
            }
            BattleOutcome::Draw => {
                let next_draws = run.r8_draws + 1;
                if next_attempt >= R8_MAX_ATTEMPTS || next_draws > R8_MAX_DRAW_REPLAYS {
                    (
                        format!("Lives unchanged ({}/3) · Draw replay limit reached.", run.lives),
                        "Continue to Run Summary".to_string(),
                        "Failed Clear — no Champion attempts remaining.".to_string(),
                    )
                } else {
                    let next_gold = carry + R8_RETRY_STIPEND;
                    (
                        format!("Lives unchanged ({}/3) · Draw replay used ({next_draws}/{R8_MAX_DRAW_REPLAYS}).", run.lives),
                        format!("Continue to Counter-Tune Shop (Attempt {}/{R8_MAX_ATTEMPTS})", next_attempt + 1),
                        format!("Counter-tune with {next_gold}g ({R8_RETRY_STIPEND}g retry + {carry}g carryover)."),
                    )
                }
            }
        }
    }
}

/// Finds the single most impactful actual beat in the trace (factual only; zero counterfactuals).
pub fn find_decisive_exchange(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    is_champion: bool,
) -> Option<DecisiveExchange> {
    let mut best: Option<(i32, usize)> = None;
    let mut prev_commit_vitals = trace.frames.first()?.vitals.clone();

    for frame in &trace.frames {
        if !matches!(frame.kind, FrameKind::Commit | FrameKind::FinalPoison) {
            continue;
        }
        let y_hp_delta = frame.vitals[0].hp - prev_commit_vitals[0].hp;
        let e_hp_delta = frame.vitals[1].hp - prev_commit_vitals[1].hp;
        let y_sh_delta = frame.vitals[0].shield - prev_commit_vitals[0].shield;
        let e_sh_delta = frame.vitals[1].shield - prev_commit_vitals[1].shield;

        // Net swing from You's perspective (positive favors You, negative favors Enemy).
        let hp_swing_you = y_hp_delta - e_hp_delta;
        let sh_swing_you = y_sh_delta - e_sh_delta;

        let aligned_hp = match trace.outcome {
            BattleOutcome::YouWin => hp_swing_you.max(0),
            BattleOutcome::EnemyWin => (-hp_swing_you).max(0),
            BattleOutcome::Draw => hp_swing_you.abs(),
        };
        let aligned_sh = match trace.outcome {
            BattleOutcome::YouWin => sh_swing_you.max(0),
            BattleOutcome::EnemyWin => (-sh_swing_you).max(0),
            BattleOutcome::Draw => sh_swing_you.abs(),
        };

        let mut score = aligned_hp * 4 + aligned_sh;
        let has_trap = frame
            .events
            .iter()
            .any(|e| matches!(e.kind, ResolvedEventKind::TrapSprung { .. }));
        let has_reflect = frame
            .events
            .iter()
            .any(|e| matches!(e.kind, ResolvedEventKind::ReflectTriggered { .. }));
        let has_block = frame
            .events
            .iter()
            .any(|e| matches!(e.kind, ResolvedEventKind::ActionBlocked { .. }));
        let caused_ko = (frame.vitals[0].hp == 0 && prev_commit_vitals[0].hp > 0)
            || (frame.vitals[1].hp == 0 && prev_commit_vitals[1].hp > 0);

        if has_trap {
            score += 18;
        }
        if has_reflect {
            score += 14;
        }
        if has_block {
            score += 6;
        }
        if caused_ko {
            score += 16;
        }
        if frame.kind == FrameKind::FinalPoison && (y_hp_delta != 0 || e_hp_delta != 0) {
            score += 10;
        }

        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, frame.index));
        }
        prev_commit_vitals = frame.vitals.clone();
    }

    let (_, idx) = best?;
    let frame = trace.frames.get(idx)?;
    let headline = frame_headline(catalog, frame, is_champion);
    let summary_lines: Vec<String> = frame
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                ResolvedEventKind::TrapSprung { .. }
                    | ResolvedEventKind::ReflectTriggered { .. }
                    | ResolvedEventKind::DamageDealt { .. }
                    | ResolvedEventKind::ActionBlocked { .. }
            ) || matches!(e.kind, ResolvedEventKind::ShieldGained { amount } if amount >= 8)
                || matches!(e.kind, ResolvedEventKind::Healed { effective, .. } if effective >= 4)
                || matches!(e.kind, ResolvedEventKind::PoisonTicked { hp_lost, .. } if hp_lost > 0)
        })
        .take(2)
        .map(|ev| format_event(catalog, ev, is_champion))
        .collect();
    let summary = if summary_lines.is_empty() {
        frame_subheadline(catalog, frame, is_champion)
    } else {
        summary_lines.join(" ")
    };

    Some(DecisiveExchange {
        frame_index: frame.index,
        pair_number: frame.pair_number,
        headline,
        summary,
    })
}

// ---------------------------------------------------------------------------
// Adaptive Beat Pacing
// ---------------------------------------------------------------------------

/// Computes how long autoplay dwells on `frame` before advancing.
/// Keeps simple beats quick while giving traps, interruptions, echoes, rewinds, and big swings room.
pub fn frame_duration_secs(
    frame: &BattleFrame,
    prev_frame: Option<&BattleFrame>,
    speed_fast: bool,
) -> f32 {
    let base = match frame.kind {
        FrameKind::Start => 0.90,
        FrameKind::Preview => {
            let high_stakes = frame.actors.iter().flatten().any(|a| a.canceled_as_sprung_trap)
                || matches!(frame.origin, BeatOrigin::Echo | BeatOrigin::Rewind)
                || frame.pending_intents.iter().flatten().any(|s| {
                    s.contains("Destroy")
                        || s.contains("Seal")
                        || s.contains("Swap")
                        || s.contains("trap")
                        || s.contains("Copies")
                });
            if high_stakes { 0.95 } else { 0.68 }
        }
        FrameKind::FinalPoison => 1.35,
        FrameKind::Commit => {
            let has_trap = frame
                .events
                .iter()
                .any(|e| matches!(e.kind, ResolvedEventKind::TrapSprung { .. }));
            let has_interrupt_or_reflect = frame.events.iter().any(|e| {
                matches!(
                    e.kind,
                    ResolvedEventKind::ActionBlocked { .. }
                        | ResolvedEventKind::ReflectTriggered { .. }
                        | ResolvedEventKind::CardDestroyed {
                            target_had_committed_action: true,
                            ..
                        }
                        | ResolvedEventKind::CardSealed {
                            target_had_committed_action: true,
                            ..
                        }
                        | ResolvedEventKind::CardsSwapped { .. }
                )
            });
            let is_queue_beat = matches!(frame.origin, BeatOrigin::Echo | BeatOrigin::Rewind);
            let big_swing = prev_frame.is_some_and(|pf| {
                let hp_delta = (frame.vitals[0].hp - pf.vitals[0].hp).abs()
                    + (frame.vitals[1].hp - pf.vitals[1].hp).abs();
                let sh_delta = (frame.vitals[0].shield - pf.vitals[0].shield).abs()
                    + (frame.vitals[1].shield - pf.vitals[1].shield).abs();
                hp_delta >= 8 || sh_delta >= 12
            });
            let hit_ko = frame.vitals[0].hp == 0 || frame.vitals[1].hp == 0;

            if has_trap || hit_ko {
                1.65
            } else if has_interrupt_or_reflect || is_queue_beat || big_swing {
                1.40
            } else if frame.events.len() >= 4 {
                1.10
            } else {
                0.82
            }
        }
    };
    if speed_fast { base * 0.5 } else { base }
}

// ---------------------------------------------------------------------------
// Pre-Fight Original Lineup Snapshot (Hold-to-Recall)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalLineupCard {
    pub slot: usize,
    pub card_id: String,
    pub copies: u8,
    pub warded: bool,
}

/// Captures ONLY the player's own pre-fight lineup from `run.grid` before battle mutations.
/// Completely separate from live combat grids — never leaks swapped opponent cards or hidden enemies.
pub fn snapshot_player_lineup(run: &GridRunState) -> [Option<OriginalLineupCard>; GRID_SLOTS] {
    let mut out: [Option<OriginalLineupCard>; GRID_SLOTS] = Default::default();
    for (slot, maybe) in run.grid.iter().enumerate() {
        if let Some(owned) = maybe {
            out[slot] = Some(OriginalLineupCard {
                slot,
                card_id: owned.card_id.clone(),
                copies: owned.copies,
                warded: owned.next_battle_ward,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_combat::{GridBoardInput, GridSlotInput, simulate};

    fn champion_board_e694e2968() -> GridBoardInput {
        crate::async_pvp::default_tabletop_champion_board()
    }

    fn reproducer_player_board() -> GridBoardInput {
        let mut b: GridBoardInput = Default::default();
        b[0] = Some(GridSlotInput::base("assassin"));
        b[1] = Some(GridSlotInput::golden("tax_shrine"));
        b[2] = Some(GridSlotInput::golden("inquisitor"));
        b[3] = Some(GridSlotInput::base("soul_crucible")); // Lv.2 = base combat stats
        b[4] = Some(GridSlotInput::base("witch"));
        b[5] = Some(GridSlotInput::base("war_horn"));
        b[6] = Some(GridSlotInput::base("pyromancer"));
        b[7] = Some(GridSlotInput::base("pyromancer"));
        b[8] = Some(GridSlotInput::golden("mimic").with_ward());
        b
    }

    #[test]
    fn reproducer_vs_champion_matches_exact_numbers_and_truthful_events() {
        let cat = GridCatalog::starter();
        let you = reproducer_player_board();
        let champ = champion_board_e694e2968();
        let trace = simulate(&cat, &you, &champ);

        // Unchanged combat rules: Loss 0–24
        assert_eq!(trace.outcome, BattleOutcome::EnemyWin);
        assert_eq!(trace.final_vitals[0].hp, 0);
        assert_eq!(trace.final_vitals[1].hp, 24);

        // Seat-swap symmetry preserved 100%
        let mirrored = simulate(&cat, &champ, &you);
        assert_eq!(mirrored.outcome, BattleOutcome::YouWin);
        assert_eq!(mirrored.final_vitals[0].hp, 24);
        assert_eq!(mirrored.final_vitals[1].hp, 0);
        assert_eq!(trace.frames.len(), mirrored.frames.len());

        // Pair 3 springs Golden Mirror Trap for 12, 10 absorbed, 2 HP lost
        let p3_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 3 && f.kind == FrameKind::Commit)
            .expect("Pair 3 commit exists");
        assert!(p3_commit.events.iter().any(|e| matches!(
            e.kind,
            ResolvedEventKind::TrapSprung { .. }
        )));
        assert!(p3_commit.events.iter().any(|e| matches!(
            e.kind,
            ResolvedEventKind::DamageDealt {
                raw: 12,
                shield_absorbed: 10,
                hp_lost: 2,
                from_trap: true,
                reflected: false
            }
        )));
        let trap = exchange_side(&cat, p3_commit, Side::Enemy, true);
        assert!(trap.detail.contains("12 trap damage to You (10 absorbed)"));
        assert!(trap.detail.contains("Re-hid"));
        // Both active cards tracked simultaneously on Preview and Commit
        let p3_preview = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 3 && f.kind == FrameKind::Preview)
            .expect("Pair 3 preview exists");
        assert!(p3_preview.actors[0].is_some() && p3_preview.actors[1].is_some());
        assert!(p3_commit.actors[0].is_some() && p3_commit.actors[1].is_some());

        // Champion reaches 31 Shield during the fight & Shield ledger balances on every frame
        let max_champ_shield = trace
            .frames
            .iter()
            .map(|f| f.vitals[1].shield)
            .max()
            .unwrap_or(0);
        assert_eq!(max_champ_shield, 31, "Champion must reach 31 Shield");

        for frame in &trace.frames {
            for side in [Side::You, Side::Enemy] {
                let bd = inspect_shield_sources(&cat, frame, side);
                assert_eq!(
                    bd.total_gained - bd.total_consumed,
                    bd.current_shield,
                    "Shield ledger mismatch at frame {} for {:?}",
                    frame.index,
                    side
                );
            }
        }

        // Chronicle accumulates through cursor, rewinds deterministically, hides future
        let c_early = build_chronicle_through(&cat, &trace, 2, true);
        let c_mid = build_chronicle_through(&cat, &trace, p3_commit.index, true);
        let c_late = build_chronicle_through(&cat, &trace, trace.frames.len() - 1, true);
        assert!(c_early.len() < c_mid.len());
        assert!(c_mid.len() < c_late.len());
        assert!(
            !c_early
                .iter()
                .flat_map(|e| e.lines.iter())
                .any(|l| l.contains("Mirror Trap")),
            "Early chronicle must not leak Pair 3 Mirror Trap"
        );
        assert_eq!(build_chronicle_through(&cat, &trace, 2, true), c_early);

        // Verdict names KO loss, life consequence, and real decisive exchange
        let mut run = GridRunState::new(cat.clone(), 1);
        run.round = crate::grid_run::MAX_ROUNDS;
        let verdict = compute_verdict(&cat, &trace, &run, true);
        assert_eq!(verdict.outcome, BattleOutcome::EnemyWin);
        assert!(matches!(
            verdict.reason,
            WinReason::Ko {
                winner: Side::Enemy,
                by_final_poison: false
            }
        ));
        assert!(verdict.decisive_exchange.is_some());

        // Adaptive pacing gives trap beat more room than simple beat
        let p2_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 2 && f.kind == FrameKind::Commit)
            .expect("Pair 2 commit");
        let p2_prev = trace.frames.get(p2_commit.index - 1);
        let p3_prev = trace.frames.get(p3_commit.index - 1);
        assert!(
            frame_duration_secs(p3_commit, p3_prev, false)
                > frame_duration_secs(p2_commit, p2_prev, false),
            "Trap beat must dwell longer than a simple shield/ward beat"
        );
    }

    #[test]
    fn reproducer_swap_3_and_6_yields_10_to_6_win() {
        let cat = GridCatalog::starter();
        let mut you = reproducer_player_board();
        // Swap slot 3 (index 2: Golden Inquisitor) and slot 6 (index 5: War Horn)
        you.swap(2, 5);
        let champ = champion_board_e694e2968();
        let trace = simulate(&cat, &you, &champ);

        assert_eq!(trace.outcome, BattleOutcome::YouWin);
        assert_eq!(trace.final_vitals[0].hp, 10);
        assert_eq!(trace.final_vitals[1].hp, 6);

        let mut run = GridRunState::new(cat.clone(), 1);
        run.round = crate::grid_run::MAX_ROUNDS;
        let verdict = compute_verdict(&cat, &trace, &run, true);
        assert_eq!(verdict.outcome, BattleOutcome::YouWin);
        assert!(matches!(
            verdict.reason,
            WinReason::RemainingHp {
                you_hp: 10,
                enemy_hp: 6,
                ..
            }
        ));
        assert!(verdict.decisive_exchange.is_some());
    }

    #[test]
    fn recall_snapshot_never_leaks_swapped_opponent_or_hidden_enemy() {
        let cat = GridCatalog::starter();
        let mut run = GridRunState::new(cat.clone(), 42);
        run.grid[0] = Some(crate::grid_run::OwnedCard::new("sun_idol"));
        let snap = snapshot_player_lineup(&run);
        assert_eq!(snap[0].as_ref().unwrap().card_id, "sun_idol");
        assert!(snap[1].is_none());

        // Simulate Enemy Plague Rat swapping into Your slot 0 face-down on Pair 1
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("plague_rat"));
        let trace = run.fight(&enemy);

        // On Pair 1 Commit, live grid holds swapped opponent Plague Rat face-down on Your side,
        // while recall snapshot holds ONLY your original Sun Idol.
        let p1_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 1 && f.kind == FrameKind::Commit)
            .expect("Pair 1 commit");
        assert_eq!(
            p1_commit.grids[0][0].as_ref().unwrap().card_id,
            "plague_rat",
            "Live grid holds swapped opponent card face-down"
        );
        assert_eq!(
            p1_commit.grids[0][0].as_ref().unwrap().face,
            CardFaceState::FaceDown
        );
        assert_eq!(
            snap[0].as_ref().unwrap().card_id,
            "sun_idol",
            "Recall snapshot must never leak transferred opponent card"
        );
        // Inspecting the face-down transferred card on live grid returns None
        assert!(
            inspect_card_in_battle(&cat, &trace, p1_commit.index, Side::You, 0, false).is_none(),
            "Face-down transferred card must not leak on live grid inspection"
        );
    }

    #[test]
    fn simultaneous_destroy_and_seal_record_committed_action_and_hide_facedown_targets() {
        let cat = GridCatalog::starter();
        let mut you: GridBoardInput = Default::default();
        you[0] = Some(GridSlotInput::base("assassin"));
        you[1] = Some(GridSlotInput::base("witch"));
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("pyromancer"));
        enemy[1] = Some(GridSlotInput::base("sun_idol"));
        let trace = simulate(&cat, &you, &enemy);

        // Pair 1: Assassin destroys Pyromancer while Pyromancer also acts this pair
        let p1_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 1 && f.kind == FrameKind::Commit)
            .unwrap();
        let destroy_ev = p1_commit
            .events
            .iter()
            .find(|e| matches!(e.kind, ResolvedEventKind::CardDestroyed { .. }))
            .expect("Destroy event emitted");
        assert!(matches!(
            destroy_ev.kind,
            ResolvedEventKind::CardDestroyed {
                hostile: true,
                target_had_committed_action: true
            }
        ));
        let txt = format_event(&cat, destroy_ev, false);
        assert!(txt.contains("committed reveal still resolved"), "got: {txt}");

        // Pair 2: Witch seals Sun Idol while Sun Idol also acts this pair
        let p2_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 2 && f.kind == FrameKind::Commit)
            .unwrap();
        let seal_ev = p2_commit
            .events
            .iter()
            .find(|e| matches!(e.kind, ResolvedEventKind::CardSealed { .. }))
            .expect("Seal event emitted");
        assert!(matches!(
            seal_ev.kind,
            ResolvedEventKind::CardSealed {
                hostile: true,
                target_had_committed_action: true,
                ..
            }
        ));
        let seal_txt = format_event(&cat, seal_ev, false);
        assert!(
            seal_txt.contains("committed reveal still resolved"),
            "got: {seal_txt}"
        );

        // Preview frame emits zero solid resolved beams
        let p1_preview = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 1 && f.kind == FrameKind::Preview)
            .unwrap();
        assert!(compute_resolved_beams(p1_preview).is_empty());
        assert!(!compute_resolved_beams(p1_commit).is_empty());
    }

    #[test]
    fn echo_and_rewind_record_causes_and_failed_targets_never_reconstruct_clauses() {
        let cat = GridCatalog::starter();
        let mut you: GridBoardInput = Default::default();
        you[0] = Some(GridSlotInput::base("war_horn"));
        you[1] = Some(GridSlotInput::base("blood_altar")); // empty Below -> failed Destroy!
        you[2] = Some(GridSlotInput::base("clockmaker")); // rewinds slot 1 (Left)
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("sun_idol"));
        let trace = simulate(&cat, &you, &enemy);

        // Blood Altar at slot 1 had empty Below -> ActionFailed(Destroy, NoTarget) and NO Damage beam!
        let p2_commit = trace
            .frames
            .iter()
            .find(|f| f.pair_number == 2 && f.kind == FrameKind::Commit)
            .unwrap();
        assert!(p2_commit.events.iter().any(|e| matches!(
            e.kind,
            ResolvedEventKind::ActionFailed {
                action: ActionFailKind::Destroy,
                reason: FailReason::NoTarget
            }
        )));
        assert!(
            !compute_resolved_beams(p2_commit)
                .iter()
                .any(|b| b.style == BeamStyle::Damage),
            "Failed Blood Altar must NOT draw a damage beam from its printed clause"
        );

        // Echo frame carries beat_cause pointing to War Horn at slot 0
        let echo_frame = trace
            .frames
            .iter()
            .find(|f| f.origin == BeatOrigin::Echo && f.kind == FrameKind::Commit)
            .expect("Echo frame emitted");
        let echo_cause = echo_frame.beat_causes[0]
            .as_ref()
            .expect("Echo cause recorded");
        assert_eq!(echo_cause.source_card_id, "war_horn");
        assert_eq!(echo_cause.source_slot, 0);

        // Rewind frame carries beat_cause pointing to Clockmaker at slot 2
        let rewind_frame = trace
            .frames
            .iter()
            .find(|f| f.origin == BeatOrigin::Rewind && f.kind == FrameKind::Commit)
            .expect("Rewind frame emitted");
        let rewind_cause = rewind_frame.beat_causes[0]
            .as_ref()
            .expect("Rewind cause recorded");
        assert_eq!(rewind_cause.source_card_id, "clockmaker");
        assert_eq!(rewind_cause.source_slot, 2);
    }

    #[test]
    fn verdict_distinguishes_final_poison_ko_damage_tiebreak_and_exact_tie() {
        let cat = GridCatalog::starter();
        let run = GridRunState::new(cat.clone(), 9);

        // 1. Exact tie (mirror)
        let mut a: GridBoardInput = Default::default();
        a[0] = Some(GridSlotInput::base("pyromancer"));
        let tie_trace = simulate(&cat, &a, &a);
        let tie_v = compute_verdict(&cat, &tie_trace, &run, false);
        assert_eq!(tie_v.outcome, BattleOutcome::Draw);
        assert!(matches!(tie_v.reason, WinReason::ExactTie { .. }));

        // 2. Final Poison tick included in reason
        let mut p_you: GridBoardInput = Default::default();
        p_you[0] = Some(GridSlotInput::base("venom_vial"));
        let mut p_enemy: GridBoardInput = Default::default();
        p_enemy[0] = Some(GridSlotInput::base("sun_idol"));
        let psn_trace = simulate(&cat, &p_you, &p_enemy);
        let psn_v = compute_verdict(&cat, &psn_trace, &run, false);
        assert_eq!(psn_v.outcome, BattleOutcome::YouWin);
        assert!(matches!(
            psn_v.reason,
            WinReason::RemainingHp {
                after_final_poison: true,
                ..
            }
        ));
        assert!(psn_v.reason_text.contains("final Poison"));

        // 3. Face-down target never leaks hidden card name in format_event
        let ev = ResolvedEvent {
            source: crate::grid_combat::EventSource {
                side: Side::You,
                slot: Some(2),
                card_id: Some("inquisitor".into()),
                golden: false,
                uid: Some(1),
            },
            target: EventTarget::Slot {
                side: Side::Enemy,
                slot: 5,
                card_id: Some("secret_boss_card".into()),
                golden: true,
                revealed: false,
            },
            kind: ResolvedEventKind::WardBroken,
        };
        let rendered = format_event(&cat, &ev, false);
        assert!(!rendered.contains("secret_boss_card"));
        assert!(rendered.contains("face-down card (#6)"));
    }
    #[test]
    fn header_scales_and_compacts_only_positive_counters() {
        use StatusEffectGroup::*;
        use StatusEffectKind::*;
        let cat = GridCatalog::starter();
        let mut frame = simulate(&cat, &Default::default(), &Default::default())
            .frames
            .remove(0);
        let mut view = VitalsView::from_frame(&frame, None, Side::You);
        assert_eq!(view.max_hp, MAX_HP);
        assert!(view.effects.is_empty());
        for max in [25, 30] {
            view.max_hp = max;
            view.hp = max * 3 / 5;
            assert!((view.fraction() - 0.6).abs() < 0.001);
            view.hp = -1;
            assert_eq!(view.fraction(), 0.0);
            view.hp = max + 1;
            assert_eq!(view.fraction(), 1.0);
        }
        let v = &mut frame.vitals[0];
        v.shield = 4;
        v.poison = 2;
        v.reflect = Some(ReflectKind::Half);
        for kind in [Regeneration, Mana, Weakness] {
            assert_eq!(kind.read(v).value, 0);
        }
        assert_eq!(Reflect.read(v).display_value(), "½");
        v.reflect = Some(ReflectKind::Full);
        let live = VitalsView::from_frame(&frame, None, Side::You);
        assert_eq!(live.compact(Buff).0[1].display_value(), "Full");
        assert_eq!(live.compact(Debuff).0[0].kind, Poison);
        assert_eq!(live.effects.len(), 3);
        let mut gallery = live.crowded_for_capture();
        assert_eq!(gallery.group(Buff).count(), 4);
        let (shown, overflow) = gallery.compact(Buff);
        assert_eq!((shown.len(), overflow), (2, 2));
        gallery.effects[0].value = 0;
        assert_eq!(gallery.compact(Buff).0.len(), 3);
        assert_eq!(gallery.compact(Buff).1, 0);
    }

    #[test]
    fn history_rewinds_to_commits_and_preview_never_applies_pending_changes() {
        let cat = GridCatalog::starter();
        let trace = simulate(
            &cat,
            &reproducer_player_board(),
            &champion_board_e694e2968(),
        );
        for (cursor, frame) in trace.frames.iter().enumerate().rev() {
            let history = effect_history(&trace, cursor, Side::Enemy, StatusEffectKind::Shield);
            assert_eq!(history[0].label, "Start");
            assert_eq!(
                history.len(),
                trace.frames[..=cursor]
                    .iter()
                    .filter(|f| f.kind != FrameKind::Preview)
                    .count()
            );
            for point in history {
                assert!(point.frame_index <= cursor);
                assert_eq!(
                    point.effect.value,
                    trace.frames[point.frame_index].vitals[1].shield
                );
            }
            if frame.kind == FrameKind::Preview {
                let prev = &trace.frames[cursor - 1];
                let view = VitalsView::from_frame(frame, Some(prev), Side::You);
                assert_eq!((view.hp, view.hp_delta), (prev.vitals[0].hp, 0));
                assert!(compute_resolved_beams(frame).is_empty());
                assert_eq!(
                    effect_history(&trace, cursor, Side::You, StatusEffectKind::Poison),
                    effect_history(&trace, cursor - 1, Side::You, StatusEffectKind::Poison)
                );
            }
        }
    }

    #[test]
    fn sparse_one_sided_and_repeated_exchanges_use_actors_not_pair_numbers() {
        let cat = GridCatalog::starter();
        let mut board: GridBoardInput = Default::default();
        board[8] = Some(GridSlotInput::base("pyromancer"));
        let mut trace = simulate(&cat, &board, &Default::default());
        let f = &mut trace.frames[1];
        f.pair_number = 45;
        let idle = exchange_side(&cat, f, Side::Enemy, false);
        assert!(idle.waiting);
        assert_eq!(idle.title, "—");
        for (origin, tag) in [
            (BeatOrigin::Rewind, " · Re-flip"),
            (BeatOrigin::Echo, " · Echo"),
        ] {
            f.origin = origin;
            let act = exchange_side(&cat, f, Side::You, false);
            assert_eq!(act.repeat, tag);
            assert!(act.detail.contains("damage"));
            assert_eq!(exchange_side(&cat, f, Side::Enemy, false).repeat, "");
        }
        f.actors = [None, None];
        f.events.clear();
        assert_eq!(exchange_side(&cat, f, Side::You, false).title, "✧");
    }

    #[test]
    fn inspect_rejects_rehidden_actor_and_stacks_follow_identity() {
        let cat = GridCatalog::starter();
        let mut board: GridBoardInput = Default::default();
        board[0] = Some(GridSlotInput::base("pyromancer"));
        board[1] = board[0].clone();
        let mut trace = simulate(&cat, &board, &Default::default());
        let mut lineup: [Option<OriginalLineupCard>; GRID_SLOTS] = Default::default();
        lineup[0] = Some(OriginalLineupCard {
            slot: 0,
            card_id: "pyromancer".into(),
            copies: 2,
            warded: false,
        });
        assert!(inspect_card_in_battle(&cat, &trace, 0, Side::You, 0, false).is_none());
        assert!(inspect_card_in_battle(&cat, &trace, 1, Side::You, 0, false).is_some());
        trace.frames[1].grids[0][0].as_mut().unwrap().face = CardFaceState::FaceDown;
        assert!(inspect_card_in_battle(&cat, &trace, 1, Side::You, 0, false).is_none());
        let start = &trace.frames[0];
        let mut card = start.grids[0][0].clone().unwrap();
        assert_eq!(revealed_copies(start, &lineup, &card), None);
        card.face = CardFaceState::Revealed;
        assert_eq!(revealed_copies(start, &lineup, &card), Some(2));
        card.uid = start.grids[0][1].as_ref().unwrap().uid;
        assert_eq!(revealed_copies(start, &lineup, &card), Some(1));
        card.golden = true;
        assert_eq!(revealed_copies(start, &lineup, &card), Some(3));
    }

    #[test]
    fn verdict_is_read_only_and_continue_consumes_the_trace_once() {
        let mut run = GridRunState::new(GridCatalog::starter(), 42);
        run.grid[0] = Some(crate::grid_run::OwnedCard {
            card_id: "tax_shrine".into(),
            copies: 1,
            bag_copies: 1,
            next_battle_ward: false,
        });
        let mut battle = Some(simulate(
            &run.catalog,
            &Default::default(),
            &champion_board_e694e2968(),
        ));
        let mut settled = false;
        let snapshot = (run.round, run.lives, run.gold, run.rng_state);
        let verdict = compute_verdict(&run.catalog, battle.as_ref().unwrap(), &run, false);
        assert_eq!(snapshot, (run.round, run.lives, run.gold, run.rng_state));
        assert!(settle_once(&mut run, &mut battle, &mut settled));
        assert!(run.shop_bonus_gold_earned > 0);
        assert!(
            verdict
                .next_action_detail
                .contains(&format!("{}g available", run.gold))
        );
        let after = (run.round, run.lives, run.gold, run.rng_state);
        assert!(!settle_once(&mut run, &mut battle, &mut settled));
        assert_eq!(after, (run.round, run.lives, run.gold, run.rng_state));
    }
}
