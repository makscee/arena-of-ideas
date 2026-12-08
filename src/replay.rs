//! The engine's trace as the board plays it (slice 4): beats, and the table they build.
//!
//! [`beats`] cuts a [`Battle`]'s events into beats the board plays one at a time: a round
//! start, fatigue, each strike with what it caused, each idea line that fires with what it did.
//! [`Table`] mirrors the board (stacks, HP/PWR, lane and team auras) by applying events, so
//! the Bevy side only reconciles its cards and overlays against it. Pure Rust, no Bevy.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::battle::{AuraScope, BattleEvent, Cause, Side, Trigger, UnitId, UnitRef};
use crate::layout::LANES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatKind {
    Round,
    Fatigue,
    Strike,
    Idea,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beat {
    pub kind: BeatKind,
    /// Indexes into the battle's events.
    pub range: Range<usize>,
}

/// Index of the first event after the `Placed` set-up.
pub fn setup_len(events: &[BattleEvent]) -> usize {
    events
        .iter()
        .position(|e| !matches!(e, BattleEvent::Placed { .. }))
        .unwrap_or(events.len())
}

/// Cuts the trace into beats. Each starts at a round start, fatigue, strike, fired idea line
/// or the end; whatever follows (damage, deaths, summons, auras) belongs to it.
pub fn beats(events: &[BattleEvent]) -> Vec<Beat> {
    let mut out: Vec<Beat> = Vec::new();
    for (i, e) in events.iter().enumerate().skip(setup_len(events)) {
        let kind = match e {
            BattleEvent::RoundStart { .. } => Some(BeatKind::Round),
            BattleEvent::Fatigue { .. } => Some(BeatKind::Fatigue),
            BattleEvent::Strike { .. } | BattleEvent::FaceStrike { .. } => Some(BeatKind::Strike),
            BattleEvent::Triggered { .. } => Some(BeatKind::Idea),
            BattleEvent::BattleEnd { .. } => Some(BeatKind::End),
            _ => None,
        };
        match (kind, out.last_mut()) {
            (Some(kind), _) => out.push(Beat {
                kind,
                range: i..i + 1,
            }),
            (None, Some(last)) => last.range.end = i + 1,
            // An event before any beat (a rally at start of battle): a beat of its own.
            (None, None) => out.push(Beat {
                kind: BeatKind::Idea,
                range: i..i + 1,
            }),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitView {
    pub side: Side,
    pub lane: usize,
    pub name: String,
    pub pwr: i32,
    pub hp: i32,
    pub base_pwr: i32,
    pub alive: bool,
    /// Set once the unit copied or inherited an idea: whose it was.
    pub copied_from: Option<String>,
    /// Exact source `UnitId` for a copied or inherited idea.
    pub copied_from_id: Option<UnitId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuraView {
    pub name: String,
    pub charges: Option<u32>,
    /// Charges before the last change, shown as `before → now` while it pops out.
    pub before: Option<u32>,
    /// Spent or ended: shown dimmed for the rest of the beat, then gone.
    pub spent: bool,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub round: u32,
    /// Per-fight Battle HP: [You, Enemy] (Pure Mode starts at 10/10).
    pub battle_hp: [i32; 2],
    /// Stacks, bottom → top: [You, Enemy][lane].
    pub stacks: [[Vec<UnitId>; LANES]; 2],
    pub units: BTreeMap<UnitId, UnitView>,
    pub lane_auras: [[Vec<AuraView>; LANES]; 2],
    pub team_auras: [Vec<AuraView>; 2],
}

impl Default for Table {
    fn default() -> Self {
        Self {
            round: 0,
            battle_hp: [crate::battle::STARTING_BATTLE_HP; 2],
            stacks: Default::default(),
            units: BTreeMap::new(),
            lane_auras: Default::default(),
            team_auras: Default::default(),
        }
    }
}

pub fn side_idx(side: Side) -> usize {
    match side {
        Side::You => 0,
        Side::Enemy => 1,
    }
}

impl Table {
    /// The board as the battle starts: the `Placed` units.
    pub fn new(events: &[BattleEvent]) -> Table {
        let mut t = Table::default();
        for e in &events[..setup_len(events)] {
            t.apply(e);
        }
        t
    }

    pub fn stack(&self, side: Side, lane: usize) -> &[UnitId] {
        &self.stacks[side_idx(side)][lane]
    }

    pub fn auras(&self, scope: AuraScope) -> &[AuraView] {
        match scope {
            AuraScope::Lane { side, lane } => &self.lane_auras[side_idx(side)][lane],
            AuraScope::Team { side } => &self.team_auras[side_idx(side)],
        }
    }

    fn auras_mut(&mut self, scope: AuraScope) -> &mut Vec<AuraView> {
        match scope {
            AuraScope::Lane { side, lane } => &mut self.lane_auras[side_idx(side)][lane],
            AuraScope::Team { side } => &mut self.team_auras[side_idx(side)],
        }
    }

    /// Where a living unit sits: (side, lane, depth from the top, 0 = the top).
    pub fn place_of(&self, id: UnitId) -> Option<(Side, usize, usize)> {
        for side in [Side::You, Side::Enemy] {
            for lane in 0..LANES {
                let stack = self.stack(side, lane);
                if let Some(h) = stack.iter().position(|&u| u == id) {
                    return Some((side, lane, stack.len() - 1 - h));
                }
            }
        }
        None
    }

    fn add_unit_at(&mut self, unit: &UnitRef, pwr: i32, hp: i32, height: Option<usize>) {
        self.units.insert(
            unit.id,
            UnitView {
                side: unit.side,
                lane: unit.lane,
                name: unit.name.clone(),
                pwr,
                hp,
                base_pwr: pwr,
                alive: true,
                copied_from: None,
                copied_from_id: None,
            },
        );
        let stack = &mut self.stacks[side_idx(unit.side)][unit.lane];
        match height {
            Some(h) if h < stack.len() => stack.insert(h, unit.id),
            _ => stack.push(unit.id),
        }
    }

    /// Drops auras that were spent or ended in an earlier beat.
    pub fn purge_spent(&mut self) {
        for row in &mut self.lane_auras {
            for lane in row {
                lane.retain(|a| !a.spent);
            }
        }
        for row in &mut self.team_auras {
            row.retain(|a| !a.spent);
        }
    }

    pub fn apply(&mut self, e: &BattleEvent) {
        use BattleEvent::*;
        match e {
            Placed { unit, pwr, hp } => self.add_unit_at(unit, *pwr, *hp, None),
            Summoned {
                unit,
                height,
                pwr,
                hp,
                inherited_from,
                inherited_from_id,
                ..
            } => {
                self.add_unit_at(unit, *pwr, *hp, Some(*height));
                if let Some(u) = self.units.get_mut(&unit.id) {
                    u.copied_from = inherited_from.clone();
                    u.copied_from_id = *inherited_from_id;
                }
            }
            RoundStart { round, .. } => self.round = *round,
            Damaged { unit, hp_after, .. } => {
                if let Some(u) = self.units.get_mut(&unit.id) {
                    u.hp = *hp_after;
                }
            }
            Died { unit, .. } => {
                if let Some(u) = self.units.get_mut(&unit.id) {
                    u.alive = false;
                    u.hp = 0;
                }
                for row in &mut self.stacks {
                    for stack in row {
                        stack.retain(|&id| id != unit.id);
                    }
                }
            }
            Buffed {
                unit,
                pwr_after,
                hp_after,
                ..
            } => {
                if let Some(u) = self.units.get_mut(&unit.id) {
                    u.pwr = *pwr_after;
                    u.hp = *hp_after;
                }
            }
            IdeaCopied {
                unit,
                from,
                from_id,
                ..
            } => {
                if let Some(u) = self.units.get_mut(&unit.id) {
                    u.copied_from = Some(from.clone());
                    u.copied_from_id = *from_id;
                }
            }
            AuraAdded {
                scope,
                aura,
                charges_before,
                charges_after,
            }
            | AuraUsed {
                scope,
                aura,
                charges_before,
                charges_after,
            } => {
                let auras = self.auras_mut(*scope);
                match auras.iter_mut().find(|a| &a.name == aura && !a.spent) {
                    Some(a) => {
                        a.before = *charges_before;
                        a.charges = *charges_after;
                    }
                    None => auras.push(AuraView {
                        name: aura.clone(),
                        charges: *charges_after,
                        before: *charges_before,
                        spent: false,
                    }),
                }
            }
            AuraSpent { scope, aura } | AuraEnded { scope, aura, .. } => {
                if let Some(a) = self
                    .auras_mut(*scope)
                    .iter_mut()
                    .find(|a| &a.name == aura && !a.spent)
                {
                    a.spent = true;
                }
            }
            FaceStrike {
                defender,
                hp_after,
                ..
            } => {
                self.battle_hp[side_idx(*defender)] = *hp_after;
            }
            FatigueFace { side, hp_after, .. }
            | PlayerDamaged { side, hp_after, .. }
            | PlayerHealed { side, hp_after, .. } => {
                self.battle_hp[side_idx(*side)] = *hp_after;
            }
            Fatigue { .. }
            | Strike { .. }
            | Prevented { .. }
            | SturdySurvived { .. }
            | SteppedUp { .. }
            | Triggered { .. }
            | ChainCapped { .. }
            | BattleEnd { .. } => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Beat Log copy
// ---------------------------------------------------------------------------------------------

/// What the Beat Log shows for one beat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatText {
    /// Right of the round, e.g. `YOU · LANE 1 STRIKE`.
    pub kicker: String,
    pub title: String,
    /// Up to two lines of what happened.
    pub detail: Vec<String>,
    /// The detail is damage (ember ink) rather than a note.
    pub hurt: bool,
    /// One line for the history under the current beat.
    pub summary: String,
}

pub fn trigger_label(t: Trigger) -> &'static str {
    match t {
        Trigger::Passive => "Passive",
        Trigger::StartOfBattle => "Start of battle",
        Trigger::StartOfRound => "Start of turn",
        Trigger::OnStrike => "On strike",
        Trigger::OnKill => "On kill",
        Trigger::OnFaceStrike => "On direct hit",
        Trigger::OnTakeDamage => "On damage",
        Trigger::OnDeath => "On death",
        Trigger::OnStepUp => "On step up",
        Trigger::AboveStrikes => "Above strikes",
        Trigger::LeftStrikes => "Left strikes",
        Trigger::RightStrikes => "Right strikes",
        Trigger::AllyDeath => "An ally died",
        Trigger::EnemyDeath => "An enemy died",
        Trigger::AnyDeath => "A unit died",
        Trigger::OnShieldBlock { .. } => "On Shield block",
        Trigger::OnThornsHit => "On Thorns hit",
        Trigger::OnFriendlyLaneAuraFired => "On lane aura",
        Trigger::OnArmorReduce => "On Armor reduce",
    }
}

fn charges(c: Option<u32>) -> String {
    c.map_or("∞".into(), |n| n.to_string())
}

/// A consequence line for the detail, or `None` for events the title already says.
fn consequence(e: &BattleEvent) -> Option<(String, bool)> {
    use BattleEvent::*;
    Some(match e {
        Damaged {
            unit,
            amount,
            hp_before,
            hp_after,
            cause,
        } => {
            let why = match cause {
                Cause::Thorns => " (thorns)",
                Cause::Fatigue => " (fatigue)",
                _ => "",
            };
            let end = if *hp_after == 0 {
                format!("{} falls", unit.name)
            } else {
                format!("HP {hp_before} → {hp_after}")
            };
            (format!("{amount} damage to {}{why} · {end}", unit.name), true)
        }
        SturdySurvived { unit, .. } => (format!("{} holds at 1 HP (STURDY)", unit.name), false),
        Prevented {
            aura, prevented, ..
        } => (format!("{aura} stops {prevented}"), false),
        Summoned {
            unit,
            pwr,
            hp,
            inherited_from,
            ..
        } => {
            let with = inherited_from
                .as_ref()
                .map_or(String::new(), |f| format!(" with {f}'s idea"));
            (
                format!("{pwr}/{hp} {} on lane {}{with}", unit.name, unit.lane + 1),
                false,
            )
        }
        AuraAdded {
            scope,
            aura,
            charges_after,
            ..
        } => {
            let n = charges_after.map_or(String::new(), |n| format!(" ×{n}"));
            let place = match scope {
                AuraScope::Lane { side, lane } => format!("{} lane {}", side.label(), lane + 1),
                AuraScope::Team { side } => format!("{} team", side.label()),
            };
            (format!("{aura}{n} to {place}"), false)
        }
        AuraUsed {
            aura,
            charges_before: Some(b),
            charges_after: Some(a),
            ..
        } => (format!("{aura} {b} → {a}"), false),
        AuraEnded { aura, owner, .. } => (format!("{aura} ends with {}", owner.name), false),
        Buffed {
            unit,
            pwr,
            hp,
            pwr_after,
            hp_after,
        } => {
            let gain = match (pwr, hp) {
                (p, 0) => format!("+{p} PWR"),
                (0, h) => format!("+{h} HP"),
                (p, h) => format!("+{p}/+{h}"),
            };
            (format!("{} {gain} → {pwr_after}/{hp_after}", unit.name), false)
        }
        IdeaCopied { unit, from, .. } => (format!("{} takes {from}'s idea", unit.name), false),
        ChainCapped { dropped, .. } => (format!("Chain limit: {dropped} more fizzle"), false),
        FatigueFace {
            side,
            amount,
            hp_before,
            hp_after,
        } => (
            format!(
                "{} Battle HP −{amount} ({hp_before} → {hp_after})",
                side.label()
            ),
            true,
        ),
        PlayerDamaged {
            side,
            amount,
            hp_before,
            hp_after,
            ..
        } => (
            format!(
                "{} Battle HP −{amount} ({hp_before} → {hp_after})",
                side.label()
            ),
            true,
        ),
        PlayerHealed {
            side,
            amount,
            hp_before,
            hp_after,
            ..
        } => (
            format!(
                "{} Battle HP +{amount} ({hp_before} → {hp_after})",
                side.label()
            ),
            false,
        ),
        SteppedUp { unit, .. } => (format!("{} steps up to front", unit.name), false),
        _ => return None,
    })
}

pub fn describe(events: &[BattleEvent], beat: &Beat) -> BeatText {
    let evs = &events[beat.range.clone()];
    let rest: Vec<(String, bool)> = evs[1..].iter().filter_map(consequence).collect();
    let hurt = rest.first().is_some_and(|(_, h)| *h);
    let detail: Vec<String> = rest.iter().take(2).map(|(s, _)| s.clone()).collect();
    match &evs[0] {
        BattleEvent::RoundStart { round, first } => BeatText {
            kicker: format!("{} FIRST", first.label().to_uppercase()),
            title: format!("Round {round}"),
            detail: if detail.is_empty() {
                vec![format!("{} moves first", first.label())]
            } else {
                detail
            },
            hurt: false,
            summary: format!("Round {round} · {} first", first.label()),
        },
        BattleEvent::Fatigue { level, .. } => BeatText {
            kicker: "FATIGUE".into(),
            title: format!("Fatigue {level}"),
            detail: vec![format!("Every front unit takes {level}")],
            hurt: true,
            summary: format!("Fatigue {level}"),
        },
        BattleEvent::Strike {
            attacker,
            target,
            damage,
        } => {
            let fell = evs.iter().any(
                |e| matches!(e, BattleEvent::Died { unit, .. } if unit.id == target.id),
            );
            let prevented_sum: i32 = evs
                .iter()
                .filter_map(|e| match e {
                    BattleEvent::Prevented { prevented, .. } => Some(*prevented),
                    _ => None,
                })
                .sum();
            let blocked = evs.iter().find_map(|e| match e {
                BattleEvent::Prevented { aura, .. } => Some(aura.clone()),
                _ => None,
            });
            let actual = (damage - prevented_sum).max(0);
            let mut summary = if actual == 0
                && blocked
                    .as_deref()
                    .is_some_and(|a| a.eq_ignore_ascii_case("Shield"))
            {
                format!("{} blocked by {} · Shield", attacker.name, target.name)
            } else {
                let mut s = format!("{} hits {} for {actual}", attacker.name, target.name);
                if let Some(a) = &blocked {
                    s.push_str(&format!(" · {a}"));
                }
                s
            };
            if fell {
                summary.push_str(", falls");
            }
            BeatText {
                kicker: format!(
                    "{} · LANE {} STRIKE",
                    attacker.side.label().to_uppercase(),
                    attacker.lane + 1
                ),
                title: format!("{} strikes {}", attacker.name, target.name),
                detail,
                hurt,
                summary,
            }
        }
        BattleEvent::FaceStrike {
            attacker,
            defender,
            damage,
            hp_before,
            hp_after,
        } => BeatText {
            kicker: format!(
                "{} · LANE {} DIRECT HIT",
                attacker.side.label().to_uppercase(),
                attacker.lane + 1
            ),
            title: format!("{} strikes {} HP", attacker.name, defender.label()),
            detail: vec![format!(
                "−{damage} Battle HP · {hp_before} → {hp_after}"
            )],
            hurt: true,
            summary: format!(
                "{} hits {} HP for {damage} ({hp_before}→{hp_after})",
                attacker.name,
                defender.label()
            ),
        },
        BattleEvent::Triggered { unit, trigger, .. } => BeatText {
            kicker: format!(
                "{} · LANE {} IDEA",
                unit.side.label().to_uppercase(),
                unit.lane + 1
            ),
            title: format!("{} · {}", unit.name, trigger_label(*trigger)),
            summary: match rest.first() {
                Some((s, _)) => format!("{}: {s}", unit.name),
                None => format!("{}: {}", unit.name, trigger_label(*trigger)),
            },
            detail: if detail.is_empty() {
                vec!["Nothing to do".into()]
            } else {
                detail
            },
            hurt,
        },
        BattleEvent::BattleEnd { outcome, round } => BeatText {
            kicker: String::new(),
            title: format!("{outcome:?}"),
            detail: vec![format!("after round {round}")],
            hurt: false,
            summary: format!("{outcome:?}"),
        },
        other => BeatText {
            kicker: String::new(),
            title: other.to_string(),
            detail,
            hurt,
            summary: other.to_string(),
        },
    }
}

/// An aura's charges as the pop-out shows them (`∞` for a lasting one).
pub fn charge_label(c: Option<u32>) -> String {
    charges(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{Team, fight};
    use crate::cards::foundation_cards;

    fn card(name: &str) -> crate::battle::UnitSpec {
        foundation_cards()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap()
            .unit_spec()
    }

    fn team(names: [Option<&str>; 5]) -> Team {
        names.map(|n| n.map(card))
    }

    #[test]
    fn beats_cover_every_event_after_setup_once() {
        let b = fight(
            &team([Some("Beastmaster"), Some("Knight"), Some("Captain"), Some("Dragon Egg"), Some("Necromancer")]),
            &team([Some("Dual Wielder"), Some("Lich"), Some("Necromancer"), Some("Knight"), None]),
        );
        let bs = beats(&b.events);
        let mut next = setup_len(&b.events);
        for beat in &bs {
            assert_eq!(beat.range.start, next);
            next = beat.range.end;
        }
        assert_eq!(next, b.events.len());
        assert_eq!(bs.last().unwrap().kind, BeatKind::End);
    }

    #[test]
    fn the_table_follows_stacks_and_auras() {
        let b = fight(
            &team([Some("Beastmaster"), Some("Knight"), None, None, None]),
            &team([Some("Dual Wielder"), None, None, None, None]),
        );
        let mut t = Table::new(&b.events);
        assert_eq!(t.stack(Side::You, 0).len(), 1);
        let bs = beats(&b.events);
        // Play up to round 1's first strike: the Wolf covers the Beastmaster, Shield is ×2.
        for beat in &bs {
            if beat.kind == BeatKind::Strike {
                break;
            }
            t.purge_spent();
            for e in &b.events[beat.range.clone()] {
                t.apply(e);
            }
        }
        let stack = t.stack(Side::You, 0);
        assert_eq!(stack.len(), 2);
        assert_eq!(t.units[stack.last().unwrap()].name, "Wolf");
        assert_eq!(t.place_of(stack[0]), Some((Side::You, 0, 1)));
        let shield = &t.auras(AuraScope::Lane { side: Side::You, lane: 1 })[0];
        assert_eq!((shield.name.as_str(), shield.charges), ("Shield", Some(2)));
    }

    #[test]
    fn spent_auras_dim_for_their_beat_then_go() {
        let mut t = Table::default();
        let scope = AuraScope::Lane { side: Side::You, lane: 0 };
        t.apply(&BattleEvent::AuraAdded {
            scope,
            aura: "Shield".into(),
            charges_before: Some(0),
            charges_after: Some(1),
        });
        t.apply(&BattleEvent::AuraUsed {
            scope,
            aura: "Shield".into(),
            charges_before: Some(1),
            charges_after: Some(0),
        });
        t.apply(&BattleEvent::AuraSpent {
            scope,
            aura: "Shield".into(),
        });
        let a = &t.auras(scope)[0];
        assert!(a.spent);
        assert_eq!((a.before, a.charges), (Some(1), Some(0)));
        t.purge_spent();
        assert!(t.auras(scope).is_empty());
    }

    #[test]
    fn a_strike_beat_reads_as_a_sentence() {
        let b = fight(
            &team([Some("Knight"), None, None, None, None]),
            &team([Some("Dual Wielder"), None, None, None, None]),
        );
        let bs = beats(&b.events);
        let first_enemy = bs
            .iter()
            .find(|beat| {
                matches!(&b.events[beat.range.start],
                BattleEvent::Strike { attacker, .. } if attacker.side == Side::Enemy)
            })
            .unwrap();
        let text = describe(&b.events, first_enemy);
        assert_eq!(text.title, "Dual Wielder strikes Knight");
        assert_eq!(text.kicker, "ENEMY · LANE 1 STRIKE");
        assert!(text.detail[0].starts_with("Shield stops 1"), "{:?}", text.detail);
    }
}
