//! Intermediate pictures of a simultaneous exchange. Never mutate the combat trace.
use super::*;
use crate::grid_combat::{BlockReason, ResolvedEvent, ResolvedEventKind::*};
use std::collections::VecDeque;

pub(crate) struct Sequence {
    pub frame: BattleFrame,
    events: VecDeque<ResolvedEvent>,
    pub elapsed: f32,
    pub hit: bool,
    pub overflow: bool,
}
pub(crate) const IMPACT: f32 = 0.44;
impl Sequence {
    fn new(before: &BattleFrame, after: &BattleFrame) -> Option<Self> {
        let mut events = VecDeque::new();
        let mut mutual = false;
        for e in &after.events {
            match e.kind {
                CardsSwapped { mutual: true, .. } if std::mem::replace(&mut mutual, true) => {
                    continue;
                }
                DamageDealt {
                    shield_absorbed,
                    hp_lost,
                    raw,
                    reflected,
                    from_trap,
                } if shield_absorbed > 0 && hp_lost > 0 => {
                    events.push_back(ResolvedEvent {
                        kind: DamageDealt {
                            shield_absorbed,
                            hp_lost: 0,
                            raw,
                            reflected,
                            from_trap,
                        },
                        ..e.clone()
                    });
                    events.push_back(ResolvedEvent {
                        kind: DamageDealt {
                            shield_absorbed: 0,
                            hp_lost,
                            raw,
                            reflected,
                            from_trap,
                        },
                        ..e.clone()
                    });
                }
                ShieldGained { amount: 0 }
                | ShieldStripped { effective: 0, .. }
                | PoisonCleansed { effective: 0, .. }
                | WardGranted {
                    already_warded: true,
                }
                | Healed { effective: 0, .. }
                | PoisonApplied { effective: 0, .. }
                | PoisonDecaySkipped => continue,
                _ => events.push_back(e.clone()),
            }
        }
        if events.is_empty() {
            return None;
        }
        // The engine reserves reflection before damage. Show the bounce after impact.
        let mut deferred = Vec::new();
        events.retain(|e| {
            if matches!(e.kind, TrapRehid | ReflectTriggered { .. }) {
                deferred.push(e.clone());
                false
            } else {
                true
            }
        });
        for e in deferred {
            if matches!(e.kind, ReflectTriggered { .. })
                && let Some(i) = events.iter().position(|hit| {
                    matches!(
                        hit.kind,
                        DamageDealt {
                            reflected: true,
                            ..
                        }
                    ) && hit.source.side == e.source.side
                })
            {
                events.insert(i, e);
            } else {
                events.push_back(e);
            }
        }
        let mut frame = before.clone();
        frame.index = after.index;
        frame.pair_number = after.pair_number;
        frame.kind = after.kind;
        frame.origin = after.origin;
        frame.actors = after.actors.clone();
        frame.beat_causes = after.beat_causes.clone();
        frame.next_active_slots = [None, None];
        frame.events.clear();
        for a in frame.actors.iter().flatten() {
            if let Some(c) = &mut frame.grids[a.side.idx()][a.slot]
                && c.uid == a.uid
            {
                c.face = CardFaceState::Revealed;
            }
        }
        Some(Self {
            frame,
            events,
            elapsed: 0.,
            hit: false,
            overflow: false,
        })
    }
    pub fn current(&self) -> &ResolvedEvent {
        &self.events[0]
    }
    fn apply(&mut self, after: &BattleFrame) {
        let e = self.current().clone();
        let (s, slot) = match e.target {
            EventTarget::Player(s) => (s.idx(), None),
            EventTarget::Slot { side, slot, .. } => (side.idx(), Some(slot)),
        };
        let v = &mut self.frame.vitals[s];
        match e.kind {
            DamageDealt {
                hp_lost,
                shield_absorbed,
                ..
            } => {
                v.shield -= shield_absorbed;
                v.hp -= hp_lost;
            }
            ShieldSpent { amount } => v.shield -= amount,
            ShieldGained { amount } => v.shield += amount,
            ShieldStripped { effective, .. } => v.shield -= effective,
            ShieldStolen { effective, .. } => {
                v.shield -= effective;
                self.frame.vitals[e.source.side.idx()].shield += effective;
            }
            Healed { effective, .. } => v.hp += effective,
            PoisonCleansed { effective, .. } => v.poison -= effective,
            PoisonApplied { effective, .. } => v.poison += effective,
            PoisonTicked {
                hp_lost,
                remaining_poison,
                ..
            } => {
                v.hp -= hp_lost;
                v.poison = remaining_poison;
            }
            ReflectGranted { kind } => v.reflect = Some(kind),
            ReflectTriggered { .. } => self.frame.vitals[e.source.side.idx()].reflect = None,
            _ => {
                if let Some(i) = slot {
                    let c = &mut self.frame.grids[s][i];
                    match e.kind {
                        CardDestroyed { .. } => *c = None,
                        CardSealed { .. } => {
                            if let Some(c) = c {
                                c.sealed = true;
                            }
                        }
                        WardGranted { .. } => {
                            if let Some(c) = c {
                                c.warded = true;
                            }
                        }
                        WardBroken
                        | ActionBlocked {
                            reason: BlockReason::WardConsumed,
                            ..
                        } => {
                            if let Some(c) = c {
                                c.warded = false;
                            }
                        }
                        CardsSwapped { .. } => {
                            *c = after.grids[s][i].clone();
                            if let Some(j) = e.source.slot {
                                self.frame.grids[e.source.side.idx()][j] =
                                    after.grids[e.source.side.idx()][j].clone();
                            }
                        }
                        TrapRehid
                        | TokenSummoned { .. }
                        | CardResurrected { .. }
                        | CardFlippedFaceDown { .. }
                        | RewindQueued { .. } => *c = after.grids[s][i].clone(),
                        _ => {}
                    }
                }
            }
        }
        self.frame.events.push(e);
    }
    pub fn label(&self) -> (String, Color) {
        let (label, col) = match self.current().kind {
            DamageDealt {
                shield_absorbed: n, ..
            } if n > 0 => (format!("−{n} Shield"), SHIELD_BLUE),
            DamageDealt { hp_lost: 0, .. } => ("Blocked".into(), BRASS_HI),
            DamageDealt { hp_lost: n, .. } => (format!("−{n} HP"), CRIMSON_LIFE),
            ShieldGained { amount: n } => (format!("+{n} Shield"), SHIELD_BLUE),
            ShieldStripped { effective: n, .. } | ShieldSpent { amount: n } => {
                (format!("−{n} Shield"), SHIELD_BLUE)
            }
            ShieldStolen { effective: n, .. } => (format!("−{n} stolen"), SHIELD_BLUE),
            Healed { effective: n, .. } => (format!("+{n} HP"), EMERALD),
            PoisonApplied { effective: n, .. } => (format!("+{n} Poison"), POISON_GREEN),
            PoisonCleansed { effective: n, .. } => (format!("−{n} Poison"), EMERALD),
            PoisonTicked { hp_lost: 0, .. } => ("No HP loss".into(), POISON_GREEN),
            PoisonTicked { hp_lost: n, .. } => (format!("−{n} HP"), POISON_GREEN),
            TrapSprung { .. } => ("Trap!".into(), TRAP_MAGENTA),
            TrapRehid => ("Hidden".into(), TRAP_MAGENTA),
            WardGranted { .. } => ("+ Ward".into(), SOLAR),
            WardBroken => ("Ward broken".into(), SOLAR),
            ReflectGranted { .. } => ("+ Reflect".into(), SOLAR),
            ReflectTriggered { .. } => ("Reflected".into(), SOLAR),
            ActionBlocked { reason, .. } => (
                match reason {
                    BlockReason::WardConsumed => "Ward blocked",
                    BlockReason::MirrorTrap => "Trap blocked",
                    _ => "Cancelled",
                }
                .into(),
                BRASS_HI,
            ),
            CardDestroyed { .. } => ("Destroyed".into(), CRIMSON_LIFE),
            CardSealed { .. } => ("Sealed".into(), VIOLET),
            CardsSwapped { .. } => ("Swapped".into(), VIOLET),
            TokenSummoned { .. } => ("Summoned".into(), EMERALD),
            CardResurrected { .. } => ("Revived".into(), EMERALD),
            RewindQueued {
                unsealed_instead: true,
            }
            | CardFlippedFaceDown {
                unsealed_instead: true,
            } => ("Unsealed".into(), VIOLET),
            RewindQueued { .. } | CardFlippedFaceDown { .. } => ("Re-flip".into(), VIOLET),
            CopiedEffect { .. } => ("Copied".into(), SHIELD_BLUE),
            EchoArmed => ("Echo ready".into(), SOLAR),
            EchoQueued { .. } => ("Echo".into(), SOLAR),
            QueuedTriggerCanceled { .. } => ("Cancelled".into(), BRASS_HI),
            ActionFailed { .. } => ("No effect".into(), PALE_TEXT),
            CapTriggered => ("Limit reached".into(), PALE_TEXT),
            PoisonDecaySkipped => ("Poison held".into(), POISON_GREEN),
        };
        (label, col)
    }
}
impl GridTableState {
    pub fn picture(&self) -> Option<&BattleFrame> {
        self.sequence
            .as_ref()
            .map(|q| &q.frame)
            .or_else(|| self.battle.as_ref()?.frames.get(self.frame_idx))
    }
    pub fn play_next(&mut self) {
        let i = self.frame_idx + 1;
        if let Some(b) = &self.battle
            && let Some(next) = b.frames.get(i)
            && matches!(next.kind, FrameKind::Commit | FrameKind::FinalPoison)
            && let Some(q) = Sequence::new(&b.frames[i - 1], next)
        {
            self.sequence = Some(q);
            self.dirty = true;
        } else {
            self.set_frame(i);
        }
    }
    pub fn tick_action(&mut self, dt: f32) {
        let Some(q) = &mut self.sequence else { return };
        q.elapsed += dt;
        if !q.hit && q.elapsed >= IMPACT {
            q.apply(&self.battle.as_ref().unwrap().frames[self.frame_idx + 1]);
            q.hit = true;
            self.dirty = true;
        }
        let lethal = matches!(q.current().kind, DamageDealt { .. } | PoisonTicked { .. })
            && q.frame.vitals.iter().any(|v| v.hp <= 0);
        let setup = matches!(
            q.current().kind,
            WardGranted { .. }
                | WardBroken
                | EchoArmed
                | EchoQueued { .. }
                | ReflectGranted { .. }
                | TokenSummoned { .. }
        );
        if q.elapsed
            >= if lethal {
                1.35
            } else if setup {
                0.70
            } else {
                0.94
            }
        {
            let previous = q.events.pop_front().unwrap();
            q.overflow = matches!(previous.kind,DamageDealt{shield_absorbed:n,..} if n>0)
                && q.events.front().is_some_and(|e| {
                    matches!(
                        e.kind,
                        DamageDealt {
                            shield_absorbed: 0,
                            ..
                        }
                    ) && e.source == previous.source
                        && e.target == previous.target
                });
            if q.events.is_empty() {
                self.set_frame(self.frame_idx + 1);
                self.prev_frame_idx = None;
            } else {
                q.elapsed = if q.overflow { 0.29 } else { 0. };
                q.hit = false;
            }
            self.dirty = true;
        }
    }
}

#[derive(Component)]
pub(crate) enum Motion {
    Spark(Vec2, Vec2, f32),
    Number,
    Trail(f32, f32),
}
pub(super) fn animate(
    state: Res<GridTableState>,
    mut nodes: Query<(&Motion, &mut Node, &mut UiTransform, &mut Visibility)>,
) {
    let Some(q) = &state.sequence else { return };
    for (m, mut n, mut tf, mut vis) in &mut nodes {
        match *m {
            Motion::Spark(a, b, lag) => {
                let t = (q.elapsed - 0.15 - lag) / 0.29;
                *vis = if (0.0..=1.).contains(&t) && !state.reduced_motion {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                let p =
                    a.lerp(b, t.clamp(0., 1.)) - Vec2::Y * 42. * (t * std::f32::consts::PI).sin();
                tf.translation = Val2::px(p.x, p.y);
            }
            Motion::Number if !state.reduced_motion => {
                let t = ((q.elapsed - IMPACT) / 0.5).clamp(0., 1.);
                tf.translation = Val2::px(0., -23. * t);
                tf.scale = Vec2::splat(1. + 0.16 * (1. - t * 5.).max(0.));
            }
            Motion::Trail(a, b) => {
                n.width = percent(a + (b - a) * ((q.elapsed - IMPACT - 0.1) / 0.35).clamp(0., 1.))
            }
            _ => {}
        }
    }
}

pub(super) fn overlay(
    ov: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
    q: &Sequence,
) {
    let e = q.current();
    let src = beam_origin_pos(&q.frame, e.source.side, e.source.slot);
    let dst = beam_target_pos(&e.target);
    let (label, col) = q.label();
    for side in [Side::You, Side::Enemy] {
        for i in 0..9 {
            if q.frame.grids[side.idx()][i].is_none() {
                continue;
            }
            let c = battle_grid_slot_center(side, i);
            let active = e.source.side == side && e.source.slot == Some(i);
            let target = matches!(e.target,EventTarget::Slot{side:s,slot,..} if s==side&&slot==i);
            let ink = if target { col } else { BRASS_HI };
            ov.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(c.x - 114.),
                    top: px(c.y - BATTLE_CARD_H / 2.),
                    width: px(228.),
                    height: px(BATTLE_CARD_H),
                    border: UiRect::all(px(if active || target { 4. } else { 0. })),
                    ..default()
                },
                BackgroundColor(if active || target {
                    Color::NONE
                } else {
                    Color::srgba(0.01, 0.01, 0.04, 0.48)
                }),
                BorderColor::all(ink),
                GlobalZIndex(16),
                Pickable::IGNORE,
            ));
        }
    }
    if !q.hit && !q.overflow && !state.reduced_motion && src.distance(dst) > 8. {
        for i in 0..6 {
            let size = 25. - 3. * i as f32;
            ov.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-size / 2.),
                    top: px(-size / 2.),
                    width: px(size),
                    height: px(size),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(if i == 0 { IVORY } else { col }),
                BoxShadow::new(col, px(0.), px(0.), px(2.), px(14.)),
                Motion::Spark(src, dst, i as f32 * 0.015),
                GlobalZIndex(24),
                Pickable::IGNORE,
            ));
        }
    }
    if q.hit && !state.reduced_motion {
        let count = match e.kind {
            WardBroken
            | ShieldStripped { .. }
            | DamageDealt {
                shield_absorbed: 1..,
                ..
            } => 10,
            Healed { .. } | PoisonApplied { .. } | PoisonTicked { .. } => 5,
            _ => 0,
        };
        for i in 0..count {
            let a = std::f32::consts::TAU * i as f32 / count as f32;
            let d = Vec2::new(a.cos(), a.sin());
            let center = Vec2::new(dst.x, dst.y.max(90.));
            ov.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(10.),
                    height: px(10.),
                    border_radius: BorderRadius::all(px(if count == 5 { 5. } else { 1. })),
                    ..default()
                },
                BackgroundColor(col),
                Motion::Spark(center + d * 48., center + d * 116., IMPACT - 0.15),
                GlobalZIndex(24),
                Pickable::IGNORE,
            ));
        }
    }
    if q.hit || (!q.overflow && matches!(e.target, EventTarget::Player(_))) {
        let txt = if q.hit {
            label
        } else {
            match e.target {
                EventTarget::Player(Side::You) => "▼ You".into(),
                _ => {
                    if state.is_champion_battle {
                        "▼ Champion".into()
                    } else {
                        "▼ Opponent".into()
                    }
                }
            }
        };
        ov.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(dst.x.clamp(155., 1765.) - 150.),
                top: px((dst.y - 30.).max(62.)),
                width: px(300.),
                height: px(70.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(14.)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.06, 0.96)),
            GlobalZIndex(25),
            Motion::Number,
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            spawn_sym_text(
                p,
                &txt,
                fonts,
                if q.hit { 40. } else { 25. },
                col,
                true,
                false,
            )
        });
    }
}

pub(super) fn sound(
    state: Res<GridTableState>,
    mut commands: Commands,
    mut tones: ResMut<Assets<Pitch>>,
    mut played: Local<bool>,
) {
    let hit = state.sequence.as_ref().is_some_and(|q| q.hit);
    if hit && !*played && state.sound {
        let q = state.sequence.as_ref().unwrap();
        let hz = match q.current().kind {
            DamageDealt {
                shield_absorbed: n, ..
            } if n > 0 => 440.,
            DamageDealt { .. } if q.frame.vitals.iter().any(|v| v.hp <= 0) => 65.,
            DamageDealt { .. } => 110.,
            PoisonTicked { .. } | PoisonApplied { .. } => 165.,
            Healed { .. } => 660.,
            ShieldGained { .. } | WardGranted { .. } => 523.,
            _ => 330.,
        };
        commands.spawn((
            AudioPlayer(tones.add(Pitch::new(hz, std::time::Duration::from_millis(95)))),
            PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(0.08)),
        ));
    }
    *played = hit;
}
pub(super) fn type_size(
    state: Res<GridTableState>,
    windows: Query<&Window>,
    mut text: Query<&mut TextFont, Added<TextFont>>,
) {
    let compact = windows.single().is_ok_and(|w| w.width() < 1100.);
    for mut t in &mut text {
        if state.large_type || compact {
            t.font_size = (t.font_size * if state.large_type { 1.19 } else { 1.12 })
                .max(if state.large_type { 20. } else { 19. })
                .min(t.font_size.max(26.));
        }
    }
}

/// Move the actual tabletop meshes. Recompute from the socket, so pausing and
/// rebuilding the UI mid-flight cannot accumulate drift.
pub(super) fn card_motion(
    state: Res<GridTableState>,
    mut cards: Query<(&GridCardVisual, &mut Transform), With<codex::Tilt>>,
) {
    let Some(q) = &state.sequence else { return };
    if state.reduced_motion {
        return;
    }
    let e = q.current();
    let t = (q.elapsed / IMPACT).clamp(0., 1.);
    let pulse = (std::f32::consts::PI * t).sin();
    for (card, mut tf) in &mut cards {
        let (Some(s), Some(i)) = (card.side, card.slot) else {
            continue;
        };
        let source = e.source.side == s && e.source.slot == Some(i);
        let target = matches!(e.target,EventTarget::Slot{side,slot,..} if s==side&&slot==i);
        if !source && !target {
            continue;
        }
        let mut p = battle_grid_slot_center(s, i);
        let dst = beam_target_pos(&e.target);
        let src = beam_origin_pos(&q.frame, e.source.side, e.source.slot);
        if matches!(e.kind, CardsSwapped { .. }) && !q.hit {
            if let (Some(j), EventTarget::Slot { side, slot, .. }) = (e.source.slot, &e.target) {
                let other = if source {
                    battle_grid_slot_center(*side, *slot)
                } else {
                    battle_grid_slot_center(e.source.side, j)
                };
                p = p.lerp(other, t) + Vec2::Y * pulse * if source { 54. } else { -54. };
            }
        } else if source && !q.overflow {
            p += ((dst - src).normalize_or_zero() * 24. - Vec2::Y * 11.) * pulse;
            tf.rotation = Quat::from_rotation_x(-0.15 * pulse);
        }
        if target {
            match e.kind {
                CardDestroyed { .. } => tf.rotation = Quat::from_rotation_y(t * FRAC_PI_2),
                TrapRehid | CardFlippedFaceDown { .. } => {
                    tf.rotation = Quat::from_rotation_y(if q.hit {
                        -(1. - ((q.elapsed - IMPACT) / 0.28).min(1.)) * FRAC_PI_2
                    } else {
                        t * FRAC_PI_2
                    })
                }
                TokenSummoned { .. } | CardResurrected { .. } if q.hit => {
                    p.y -= 65. * (1. - ((q.elapsed - IMPACT) / 0.36).min(1.)).powi(2)
                }
                WardBroken | CardSealed { .. } | ActionBlocked { .. } if q.hit => {
                    let u = ((q.elapsed - IMPACT) / 0.3).min(1.);
                    p.x += 11. * (1. - u) * (u * 22.).sin();
                }
                _ => {}
            }
        }
        let pos = to_world_at(p, tf.translation.z);
        tf.translation.x = pos.x;
        tf.translation.y = pos.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intermediate_values_converge_for_starter_matchups() {
        let catalog = GridCatalog::starter();
        let roster = catalog.shop_cards();
        for seed in 0..72 {
            let board = |k: usize| {
                std::array::from_fn(|i| {
                    let card = &roster[(seed + k + i * (k + 1)) % roster.len()].id;
                    Some(if (seed + i + k).is_multiple_of(3) {
                        GridSlotInput::golden(card)
                    } else {
                        GridSlotInput::base(card)
                    })
                })
            };
            let trace = simulate(&catalog, &board(1), &board(4));
            for pair in trace.frames.windows(2) {
                let after = &pair[1];
                if !matches!(after.kind, FrameKind::Commit | FrameKind::FinalPoison) {
                    continue;
                }
                let Some(mut q) = Sequence::new(&pair[0], after) else {
                    continue;
                };
                assert_eq!(q.frame.vitals, pair[0].vitals);
                assert!(q.frame.next_active_slots.iter().all(Option::is_none));
                while !q.events.is_empty() {
                    q.apply(after);
                    q.events.pop_front();
                    assert!(
                        q.frame
                            .vitals
                            .iter()
                            .all(|v| v.hp >= 0 && v.poison >= 0 && v.shield >= 0)
                    );
                }
                for (a, b) in q.frame.vitals.iter().zip(&after.vitals) {
                    assert_eq!(
                        (a.hp, a.shield, a.poison),
                        (b.hp, b.shield, b.poison),
                        "seed {seed}, pair {} {:?}",
                        after.pair_number,
                        after.events
                    );
                }
            }
        }
    }
}
