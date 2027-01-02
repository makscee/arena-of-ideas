//! Shared by the shop, the gallery shelf and the fight. Never consult a future opponent.
use super::{GOLD, ICE, LEFT, RIGHT, content, exact, short, text, tint};
use crate::kit::Event;
use bevy_egui::egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Team {
    Me,
    Ally,
    Foe,
    Either,
    Missing,
}

impl Team {
    pub fn ink(self, reverse: bool) -> Color32 {
        match self {
            Self::Either => GOLD,
            Self::Missing => ICE,
            _ => tint(if (self == Self::Foe) != reverse { RIGHT } else { LEFT }, Color32::WHITE, 0.25),
        }
    }

    pub fn badge(self, ability: &str) -> (String, Color32) {
        use Team::*;
        let hostile = matches!(ability, "shot" | "split" | "ricochet" | "bone" | "plague" | "bomb" | "expose" | "siphon" | "rob");
        let label = match (self, hostile) {
            (Me, true) => "warn self",
            (Ally, true) => "warn ally",
            (Me, _) => "own",
            (Ally, _) => "ally",
            (Foe, _) => "foe",
            (Either, _) => "either",
            (Missing, _) => "stopped",
        };
        let warn = hostile && matches!(self, Me | Ally);
        (content::ui(label).into(), if warn { GOLD } else { self.ink(false) })
    }
}

/// `whom` has already followed Same up *this branch* (rules::decides).
/// Source, even on a grandchild, always describes the original event.
/// The engine's default affinity is a shopping heuristic, not a guarantee.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipient<'a> {
    pub whom: &'a str,
    pub team: Team,
}

impl Recipient<'_> {
    /// Same after a random draw never rolls again. Front also keeps its first pick.
    pub fn inherited(mut self) -> Self {
        self.whom = match self.whom.rsplit(':').next() {
            Some("enemy") => "same-foe",
            Some("ally") => "same-ally",
            Some("front") => "same-front",
            _ => self.whom,
        };
        self
    }
}

/// A Source socket is unavailable at Battle Start. Switching target farther
/// down that branch cannot revive it. Shop and fight store different node types.
pub fn missing_source<'a, N>(trigger: &str, nodes: &'a [N], mut node: &'a N, edge: impl Fn(&'a N) -> (&'a str, usize)) -> bool {
    if trigger != "start" { return false; }
    for _ in 0..nodes.len() {
        let (whom, parent) = edge(node);
        if whom.rsplit(':').next() == Some("source") { return true; }
        let Some(next) = nodes.get(parent) else { break };
        node = next;
    }
    false
}

#[test]
fn no_source_stops_only_its_branch_even_after_a_new_target() {
    let path = [("start:enemy", usize::MAX), ("bomb:source", 0), ("self", 1), ("same-foe", 0)];
    let check = |trigger, i: usize| missing_source(trigger, &path, &path[i], |n| *n);
    assert!(!check("start", 0));
    assert!(check("start", 1));
    assert!(check("start", 2));
    assert!(!check("start", 3));
    assert!(!check("taken", 2));
}

pub fn recipient<'a>(trigger: &str, whom: &'a str, foe: bool) -> Recipient<'a> {
    use Team::*;
    let (whom, team) = match whom.rsplit(':').next().unwrap_or("") {
        "source" => match trigger {
            "start" => ("no-source", Missing),
            "strike" => ("self", Me),
            "dealt" => ("dealt:source", Ally),
            "taken" => ("taken:source", Either),
            "adebuff" | "edebuff" => ("debuff:source", Either),
            "adeath" | "edeath" => ("adeath:source", Either),
            // A Skeleton can be raised by Plague cast from either side.
            "asummon" | "esummon" => ("asummon:source", Either),
            _ => ("ashield:source", Either),
        },
        "self" => ("self", Me),
        "same" => match whom {
            "treant:same" | "reanimate:same" => (whom, Ally),
            _ => match trigger {
                "strike" => ("strike:same", Foe),
                "dealt" => ("dealt:same", Foe),
                "asummon" => ("asummon:same", Ally),
                "esummon" => ("esummon:same", Foe),
                "ashield" | "apower" => ("near-gain", Ally),
                "ahp" => ("ally-gain", Ally),
                "ehp" => ("foe-hp", Foe),
                "adebuff" => ("adebuff:same", Ally),
                "edebuff" => ("edebuff:same", Foe),
                "eshield" => ("foe-gain", Foe),
                _ => ("same", Either),
            },
        },
        _ => (whom, if foe { Foe } else { Ally }),
    };
    Recipient { whom, team }
}

/// Short, explicit condition on the detailed card. A failed arrow never retargets.
pub fn condition(whom: &str, ability: &str) -> &'static str {
    match ability {
        "siphon" => "help siphon",
        "break" => "help break",
        "bone" => "help bone",
        "treant" | "reanimate" => "help summon",
        _ if whom.ends_with(":source") => "help source",
        _ if whom.ends_with(":ally") => "help random",
        _ if whom.ends_with(":same") || whom.starts_with("same-") => "help same",
        _ => "",
    }
}

/// One account of the step for the climb, the annotation and the fired card.
/// Read the passed value, not damage (which can be doubled, split or blocked).
#[derive(Debug)]
pub struct Step {
    pub from: i64,
    pub level: i64,
    pub extra: Option<i64>,
    pub total: i64,
}

impl Step {
    pub fn read(e: &Event, version: u32) -> Self {
        let from = e.more["from"]["a"].as_i64().unwrap_or(0);
        let level = e.more["level"].as_i64().unwrap();
        let total = e.a.unwrap_or(0);
        let extra = match (version >= 2 && total > 0, e.more["ability"].as_str()) {
            (true, Some("break" | "siphon")) => e.more["targets"][0]["rob"].as_i64(),
            // The death is the *next* event. Here HP is still the sacrifice's current HP.
            (true, Some("bone")) => e.more.get("sacrifice").and_then(|id| e.after.get(id.as_str()?)).map(|s| s.hp),
            _ => None,
        };
        Self { from, level, extra, total }
    }

    pub fn plus(&self) -> String {
        match self.extra {
            Some(n) => format!("+{}+{}", self.level, short(n)),
            None => format!("+{}", self.level),
        }
    }

    pub fn equation(&self, count: i64) -> String {
        if count != 1 {
            return format!("{}+{} → {}", short(self.from), self.level, text(self.total, count));
        }
        let extra = self.extra.map_or_else(String::new, |v| format!("+{}", exact(v)));
        let op = if self.from + self.level + self.extra.unwrap_or(0) == self.total { "=" } else { "→" };
        format!("{}+{}{extra} {op} {}", exact(self.from), self.level, exact(self.total))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_alchemy::{self as al, Ability::*, Side::*, Trigger::*};

    #[test]
    fn climb_annotation_and_card_agree_with_logged_conversions() {
        let mut c = al::Content::load_trial(include_str!("../../../../alchemy/first-pool/frozen/weave-90.json")).unwrap();
        let unit = |id, trigger, ability, level, dir| al::Unit {
            id, trigger, nodes: vec![al::Node { key: id, ability, level, dir, parent: -1 }],
            looks: vec!["Balista".into()], p: 7, hp: 20, battles: 1,
        };
        for version in [2, 3] {
            c.rules_version = version;
            for (ability, gift, level, extra, total) in [
                (Break, Shield, 2, 2, 14),
                (Siphon, Vitality, 12, 12, 24),
                (Bone, Shield, 1, 20, 32),
                (Break, Vitality, 3, 0, 12),
            ] {
                let mut team = vec![unit(1, Strike, ability, 5, Right)];
                if ability == Bone { team.push(unit(2, Taken, Shield, 1, Up)); }
                let fight = al::fight(&c, &team, &[unit(3, Start, gift, level, Up)], 5, al::Log::Full);
                let node = fight.events.iter().find(|e| matches!(e.kind, al::EventKind::Node { ability: a, .. } if a == ability)).unwrap();
                let event: Event = serde_json::from_value(serde_json::to_value(node).unwrap()).unwrap();
                let step = Step::read(&event, version);
                assert_eq!(step.extra, Some(extra));
                assert_eq!(step.total, total);
                assert_eq!(step.plus(), format!("+5+{extra}"));
                assert_eq!(step.equation(1), format!("7+5+{extra} = {total}"));
            }
        }
    }

    #[test]
    fn fixed_source_and_same_are_distinct_even_below_a_fork() {
        use Team::*;
        for (trigger, same, source) in [
            ("strike", Foe, Me),
            ("dealt", Foe, Ally),
            ("ashield", Ally, Either),
            ("ehp", Foe, Either),
            ("adebuff", Ally, Either),
            ("edebuff", Foe, Either),
            ("eshield", Foe, Either),
            ("asummon", Ally, Either),
            ("esummon", Foe, Either),
        ] {
            assert_eq!(recipient(trigger, "same", false).team, same);
            assert_eq!(recipient(trigger, "bomb:source", false).team, source);
            assert_eq!(recipient(trigger, "treant:same", true).team, Ally);
            assert_eq!(recipient(trigger, "reanimate:same", true).team, Ally);
        }
        assert_eq!(recipient("start", "thorns:source", true).team, Missing);
        assert_eq!(recipient("adeath", "cleanse:source", true).team, Either);
        assert_eq!(recipient("edeath", "bomb:source", false).team, Either);
        assert_eq!(recipient("taken", "bomb:source", false).whom, "taken:source");
        assert_eq!(recipient("ahp", "thorns:source", false).whom, "ashield:source");
        assert_eq!(recipient("start", "start:enemy", true).inherited().whom, "same-foe");
        assert_eq!(recipient("adeath", "adeath:ally", false).inherited().whom, "same-ally");
        assert_eq!(recipient("taken", "shield:front", true).inherited().whom, "same-front");
    }
}
