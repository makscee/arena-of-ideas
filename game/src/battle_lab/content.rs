//! `lab/content.json`: every name and line a player reads, and which house a hero or an ability belongs to.
use bevy_egui::egui::Color32;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Entry {
    name: String,
    /// `{}` is whom it touches.
    line: String,
    /// What it does while it sits on a unit.
    #[serde(default)]
    on: String,
}
#[derive(Deserialize)]
struct House {
    color: String,
    abilities: Vec<String>,
    heroes: BTreeMap<String, Vec<String>>,
}
#[derive(Deserialize)]
struct Content {
    triggers: BTreeMap<String, Entry>,
    abilities: BTreeMap<String, Entry>,
    /// In a line, and beside a node.
    whom: BTreeMap<String, [String; 2]>,
    ui: BTreeMap<String, String>,
    houses: BTreeMap<String, House>,
    guests: BTreeMap<String, String>,
}
fn content() -> &'static Content {
    static C: OnceLock<Content> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("../../../lab/content.json")).expect("content.json"))
}
fn entry(trigger: bool, key: &str) -> Option<&'static Entry> {
    let c = content();
    if trigger { &c.triggers } else { &c.abilities }.get(key)
}
pub fn ui(key: &str) -> &'static str {
    content().ui.get(key).map_or("", |s| s)
}
pub fn name(trigger: bool, key: &str) -> String {
    entry(trigger, key).map_or_else(|| content().ui.get(key).cloned().unwrap_or(key.into()), |e| e.name.clone())
}
/// A short line in three parts. The middle one is whom it touches.
pub fn line(trigger: bool, key: &str, whom: &str) -> [String; 3] {
    let Some(e) = entry(trigger, key) else { return Default::default() };
    match e.line.split_once("{}") {
        Some((a, b)) => [a.into(), content().whom.get(whom).map_or_else(|| if whom.is_empty() { ui("anyone") } else { whom }, |w| &w[0]).into(), b.into()],
        None => [e.line.clone(), String::new(), String::new()],
    }
}
/// Whether whom it touches depends on the side it hangs on.
pub fn aims(key: &str) -> bool {
    entry(false, key).is_some_and(|e| e.line.contains("{}"))
}
/// What a shield, plague, bomb or expose does to whoever wears it.
pub fn on(key: &str) -> &'static str {
    entry(false, key).map_or("", |e| &e.on)
}
/// One or two words beside a node.
pub fn side(says: &str) -> &'static str {
    content().whom.get(says).map_or("", |w| &w[1])
}

fn rgb(hex: &str) -> [u8; 3] {
    let v = u32::from_str_radix(hex, 16).unwrap_or(0xf2f2f2);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}
/// The game's own colour for each house. Triggers are near white.
pub fn ability_rgb(ability: &str) -> [u8; 3] {
    content().houses.values().find(|h| h.abilities.iter().any(|a| a == ability)).map_or([0xf2; 3], |h| rgb(&h.color))
}
pub fn look_rgb(look: &str) -> [u8; 3] {
    let c = content();
    let house = c.houses.values().find(|h| h.heroes.values().flatten().any(|n| n == look));
    house.map(|h| &h.color).or(c.guests.get(look)).map_or([0xea, 0x80, 0xfc], |h| rgb(h))
}
/// A house, by the name the rules give it.
pub fn house_rgb(house: &str) -> [u8; 3] {
    content().houses.get(house).map_or([0xf2; 3], |h| rgb(&h.color))
}
/// Every hero the rules can put on the table.
pub fn heroes() -> impl Iterator<Item = &'static String> {
    content().houses.values().flat_map(|h| h.heroes.values().flatten())
}
/// Family colours, lifted so they glow on black.
pub fn bright(c: [u8; 3]) -> Color32 {
    super::pen::tint(super::kit::color(c), Color32::WHITE, 0.16)
}
