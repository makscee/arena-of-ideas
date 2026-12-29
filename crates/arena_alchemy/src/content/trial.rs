//! Each trial version has a fixed rules table and a generated roster. Keep the v1 wire format
//! intact, including its required multipliers and optional experimental laws.
use super::*;
use serde_json::Value;
use std::sync::OnceLock;

const V2: &str = include_str!("../../../../alchemy/first-pool/rules.json");
const V3: &str = include_str!("../../../../alchemy/second-playtest/rules.json");

pub(super) fn legacy() -> u32 {
    1
}
pub(super) fn is_legacy(v: &u32) -> bool {
    *v == 1
}

impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Content::deserialize(d)
    }
}
impl Serialize for Content {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.rules_version == 1 {
            return Content::serialize(self, serializer);
        }
        // Strip the v1-only defaults supplied by the shared Rust types.
        let mut v = Content::serialize(self, serde_json::value::Serializer)
            .map_err(serde::ser::Error::custom)?;
        if self.law == Law::default() {
            v.as_object_mut().unwrap().remove("law");
        }
        for t in v["triggers"].as_object_mut().unwrap().values_mut() {
            let t = t.as_object_mut().unwrap();
            if t["mult"] == serde_json::json!([1, 1]) {
                t.remove("mult");
            }
            t.retain(|k, v| k == "source" || !v.is_null());
        }
        for a in v["abilities"].as_object_mut().unwrap().values_mut() {
            let a = a.as_object_mut().unwrap();
            if a["acts"].as_array().is_some_and(Vec::is_empty) {
                a.remove("acts");
            }
            if a["worth"] == serde_json::json!([1, 1]) {
                a.remove("worth");
            }
        }
        v.serialize(serializer)
    }
}

impl Content {
    pub(super) fn check_fields(&self, json: &str) -> RulesResult<()> {
        // A default is not evidence that the author omitted a field. In
        // particular even an explicit 1/1 multiplier is a stale v1 input.
        let raw: Value = serde_json::from_str(json).map_err(|e| format!("content: {e}"))?;
        if self.rules_version == 1 {
            for (name, t) in raw["triggers"].as_object().ok_or("missing triggers")? {
                if t.get("mult").is_none() {
                    return Err(format!("missing mult for {name} in v1"));
                }
            }
        } else if self.rules_version >= 2 && raw != serde_json::to_value(self).unwrap() {
            return Err("invalid trial fields (check mult, law, hear, acts and worth)".into());
        }
        Ok(())
    }

    pub(super) fn validate_trial(&self) -> RulesResult<()> {
        static FIRST: OnceLock<Content> = OnceLock::new();
        static SECOND: OnceLock<Content> = OnceLock::new();
        let (table, rules) = match self.rules_version {
            2 => (&FIRST, V2),
            3 => (&SECOND, V3),
            _ => unreachable!("checked by validate"),
        };
        let table = table.get_or_init(|| serde_json::from_str(rules).expect("trial rules table"));
        // Preserve archived v3 rosters without adding an observer
        // to their serialized rules or changing their tower fingerprints.
        let mut rules = self.clone();
        if self.rules_version == 3 && !rules.triggers.contains_key(&Trigger::Ehp) {
            rules.triggers.insert(Trigger::Ehp, table.triggers[&Trigger::Ehp].clone());
        }
        if self.rules_version == 3 && !rules.triggers.contains_key(&Trigger::Adebuff)
            && !rules.triggers.contains_key(&Trigger::Edebuff)
        {
            for trigger in [Trigger::Adebuff, Trigger::Edebuff] {
                rules.triggers.insert(trigger, table.triggers[&trigger].clone());
            }
        }
        // Archived v3 fights aimed this socket at the last victim. Compare
        // using today's table without changing the saved rule or fingerprint.
        if self.rules_version == 3
            && let Some(dealt) = rules.triggers.get_mut(&Trigger::Dealt)
            && dealt.sides.get(&Side::Up) == Some(&Target::Same)
        {
            dealt.sides.insert(Side::Up, Target::Enemy);
        }
        if rules.triggers != table.triggers {
            return Err("invalid trial triggers, reach, sides or restrictions".into());
        }
        if self.abilities != table.abilities {
            return Err("invalid trial abilities, colours or sides".into());
        }
        rules.heroes.clear();
        // The archived v3 reserve predates free draws. Keep its original
        // fingerprint and simulation while checking every other rule.
        if self.rules_version == 3 {
            rules.keep_life_on_draw = table.keep_life_on_draw;
        }
        if rules != *table {
            return Err("invalid trial words, economy or combat rules".into());
        }
        self.validate_heroes()
    }

    /// Check the ordinary event (friendly gifts, opposing hits). Real combat
    /// keeps the exact source even after friendly fire or a gift to the enemy.
    /// The player may rewire to either team after purchase.
    pub fn legal_starter(&self, h: &Hero) -> bool {
        let (Some(t), Some(a)) = (
            self.triggers.get(&h.trigger),
            self.abilities.get(&h.ability),
        ) else {
            return false;
        };
        let Some(&target) = t.sides.get(&h.side) else {
            return false;
        };
        if t.colour.is_some_and(|house| house != a.colour) {
            return false;
        }
        if self.rules_version >= 2 && h.ability == Ability::Reanimate && h.trigger == Trigger::Start
        {
            return false;
        }
        a.likes == Affinity::Any || a.likes == h.trigger.target_side(target)
    }

    /// FNV-1a 64 over compact UTF-8 JSON with recursively sorted keys and
    /// original array order. Independent of usize width and preserve_order.
    pub fn fingerprint(&self) -> String {
        let mut value = serde_json::to_value(self).expect("serializable content");
        value.sort_all_objects();
        let hash = value
            .to_string()
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        format!("{hash:016x}")
    }
}

impl Trigger {
    pub(crate) fn target_side(self, target: Target) -> Affinity {
        use Trigger::*;
        let enemy = match target {
            Target::Same => matches!(self, Strike | Dealt | Esummon | Eshield | Ehp | Edebuff),
            Target::Source => matches!(self, Taken | Adeath | Esummon | Eshield | Ehp | Adebuff),
            _ => target.foe(),
        };
        if enemy { Affinity::Foe } else { Affinity::Us }
    }
}
