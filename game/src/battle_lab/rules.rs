//! The live shop rules of `lab/rules/`, called in the page as JSON. Nothing here knows how anything looks.
use super::kit::Battle;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ShopUnit {
    pub id: String,
    /// Every hero in it, the host first.
    pub looks: Vec<String>,
    /// Its houses. Units that share one cannot fuse.
    pub colors: Vec<String>,
    pub p: i64,
    pub hp: i64,
    pub trigger: String,
    /// What its number starts as: power, hp, shield, damage. None starts at zero.
    pub source: Option<String>,
    pub nodes: Vec<ShopNode>,
    pub spots: Vec<[i32; 2]>,
    /// Every direction of the trigger and of each ability.
    pub arrows: Vec<Arrow>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ShopNode {
    /// Stays the same through fusing and moving.
    pub key: String,
    pub ability: String,
    pub level: i64,
    pub parent: i32,
    pub dir: String,
    /// Whom it touches: self, ally, that-ally, front, enemy, that-enemy, other.
    pub who: String,
    pub side: String,
    /// The same in words, exactly as the rules say it.
    pub whom: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Arrow {
    /// Key of an ability, or "trigger".
    pub from: String,
    pub dir: String,
    pub at: [i32; 2],
    pub who: String,
    pub side: String,
    /// What the side is called on its own node.
    pub says: String,
    /// Whom that means here. Not the same words when it passes the target on.
    pub whom: String,
    /// Someone who only appears in the fight.
    pub fresh: bool,
    pub child: Option<String>,
    pub free: bool,
}
/// This ability wakes that unit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Link {
    pub from: String,
    pub node: String,
    pub to: String,
    pub trigger: String,
    /// Only if someone dies or gets hurt.
    pub maybe: bool,
}
/// Where an ability goes: onto a free arrow, or in front of another one.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum To {
    Arrow { from: String, dir: String },
    Before { before: String },
}
/// The scripted film: who is on the table when it begins.
#[derive(Deserialize, Clone, Debug)]
pub struct Lesson {
    pub team: Vec<ShopUnit>,
    pub offers: Vec<ShopUnit>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(catch)]
    fn labRules(name: &str, args: &str) -> Result<String, wasm_bindgen::JsValue>;
}
fn call<T: DeserializeOwned>(name: &str, args: impl Serialize) -> Option<T> {
    let args = serde_json::to_string(&args).ok()?;
    #[cfg(target_arch = "wasm32")]
    let out = match labRules(name, &args) {
        Ok(s) => s,
        Err(e) => {
            bevy::log::error!("LAB rules {name} threw {e:?}");
            return None;
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let out = {
        let _ = (name, args);
        String::from("null")
    };
    match serde_json::from_str::<Option<T>>(&out) {
        Ok(v) => v,
        Err(e) => {
            bevy::log::error!("LAB rules {name} answered nonsense: {e}");
            None
        }
    }
}
/// Names, lines and the few words about places. Read once.
#[derive(Deserialize, Default)]
pub struct Words {
    pub triggers: BTreeMap<String, [String; 2]>,
    pub abilities: BTreeMap<String, [String; 2]>,
    pub ui: BTreeMap<String, String>,
}
pub fn words() -> &'static Words {
    static W: OnceLock<Words> = OnceLock::new();
    W.get_or_init(|| call("words", ()).unwrap_or_default())
}
pub fn lesson() -> Lesson {
    call("lesson", ()).expect("lesson")
}
pub fn deal(seed: i64) -> Vec<ShopUnit> {
    call("deal", (seed,)).unwrap_or_default()
}
pub fn can_fuse(a: &ShopUnit, b: &ShopUnit) -> bool {
    call("canFuse", (a, b)).unwrap_or(false)
}
/// `a` keeps its place. The trigger is one of the two, and stays.
pub fn fuse(a: &ShopUnit, b: &ShopUnit, trigger: &str) -> Option<ShopUnit> {
    call("fuse", (a, b, trigger))
}
/// The same open fusion under its other trigger. `was` is how it last stood there, `moved` what the player has moved since.
pub fn swap(u: &ShopUnit, trigger: &str, was: &ShopUnit, moved: &[String]) -> Option<ShopUnit> {
    call("swap", (u, trigger, was, moved))
}
pub fn without(u: &ShopUnit, key: &str) -> Option<ShopUnit> {
    call("without", (u, key))
}
pub fn shift(u: &ShopUnit, key: &str, to: &To) -> Option<ShopUnit> {
    call("move", (u, key, to))
}
pub fn links(team: &[ShopUnit]) -> Vec<Link> {
    call("links", (team,)).unwrap_or_default()
}
pub fn foes(level: i64, seed: i64) -> Vec<ShopUnit> {
    call("foes", (level, seed)).unwrap_or_default()
}
pub fn battle(team: &[ShopUnit], foes: &[ShopUnit], seed: i64) -> Option<Battle> {
    call("battle", (team, foes, seed))
}
