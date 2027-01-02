//! What a player reads and which colour things are. Names, lines and numbers come from the rules crate's content,
//! `ui.json` adds what only a screen needs.
use arena_alchemy as al;
use bevy_egui::egui::Color32;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicPtr, Ordering};

#[derive(Deserialize)]
struct Ui {
    /// In a line, and beside a node.
    whom: BTreeMap<String, [String; 2]>,
    /// How a line ends when every hit of something above does it again, by ability.
    every: BTreeMap<String, String>,
    /// Lines that read differently: `ability:us` on our own side, `ability:every` when something repeats it.
    lines: BTreeMap<String, String>,
    /// What clings to a unit, in a few words.
    on: BTreeMap<String, String>,
    ui: BTreeMap<String, String>,
    colours: BTreeMap<String, String>,
    guests: BTreeMap<String, String>,
}
struct All {
    rules: al::Content,
    ui: Ui,
    /// Name, line and colour by the key icons use.
    triggers: HashMap<String, (String, String, Option<[u8; 3]>)>,
    abilities: HashMap<String, (String, String, [u8; 3])>,
    looks: HashMap<String, [u8; 3]>,
}
/// Set once, and again whenever the gallery changes a number. What was there before stays, somebody may still read it.
static ALL: AtomicPtr<All> = AtomicPtr::new(std::ptr::null_mut());
fn put(a: All) -> &'static All {
    let a = Box::leak(Box::new(a));
    ALL.store(a, Ordering::Release);
    a
}

/// The word the data uses for an enum value.
pub fn key(v: impl serde::Serialize) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}
/// Reads the rules' data the page carries, or what was compiled in.
pub fn load(json: Option<&str>, trial: bool) {
    let rules = if trial {
        al::Content::load_trial(json.expect("trial needs content")).expect("invalid trial roster")
    } else {
        json.map(al::Content::load).transpose().expect("invalid roster").unwrap_or_default()
    };
    put(build(rules));
}
/// Other numbers from now on, if the rules can work with them.
pub fn change(json: &str) {
    match if rules().rules_version >= 2 { al::Content::load_trial(json) } else { al::Content::load(json) } {
        Ok(c) => drop(put(build(c))),
        Err(e) => bevy::log::error!("content: {e}"),
    }
}
fn build(rules: al::Content) -> All {
    let ui: Ui = serde_json::from_str(include_str!("ui.json")).expect("ui.json");
    let house = |c: al::Colour| ui.colours.get(&key(c)).map_or([0xf2; 3], |h| rgb(h));
    let triggers = rules.triggers.iter().map(|(t, d)| (key(t), (d.name.clone(), d.line.clone(), d.colour.map(house)))).collect();
    let abilities = rules.abilities.iter().map(|(a, d)| {
        let line = match (a, d.worth) {
            (al::Ability::Blessing | al::Ability::Grow, [1, den]) if den > 1 =>
                format!("{} (1/{})", d.line, den),
            _ => d.line.clone(),
        };
        (key(a), (d.name.clone(), line, house(d.colour)))
    }).collect();
    let looks = rules.heroes.iter().map(|h| (h.name.clone(), house(rules.abilities[&h.ability].colour))).chain(ui.guests.iter().map(|(n, h)| (n.clone(), rgb(h)))).collect();
    All { rules, triggers, abilities, looks, ui }
}
fn all() -> &'static All {
    // SAFETY: only ever null or a box that was leaked for good.
    unsafe { ALL.load(Ordering::Acquire).as_ref() }.unwrap_or_else(|| put(build(al::Content::default())))
}
pub fn rules() -> &'static al::Content {
    &all().rules
}
pub fn ui(key: &str) -> &'static str {
    all().ui.ui.get(key).map_or("", |s| s)
}
fn line_of(trigger: bool, key: &str) -> &'static str {
    let a = all();
    if trigger { a.triggers.get(key).map(|t| &t.1) } else { a.abilities.get(key).map(|t| &t.1) }.map_or("", |s| s)
}
pub fn name(trigger: bool, key: &str) -> String {
    let a = all();
    if trigger { a.triggers.get(key).map(|t| &t.0) } else { a.abilities.get(key).map(|t| &t.0) }.or(a.ui.ui.get(key)).cloned().unwrap_or(key.into())
}
/// `part:target` first, then the target alone, then the rules' own word.
fn whom(key: &str) -> Option<&'static [String; 2]> {
    let w = &all().ui.whom;
    w.get(key).or_else(|| w.get(key.rsplit(':').next()?))
}
/// A short line in three parts. The middle one is whom it touches. `how` is `us`, `every` or nothing.
pub fn line(trigger: bool, key: &str, to: &str, how: &str) -> [String; 3] {
    let line = all().ui.lines.get(&format!("{key}:{how}")).filter(|_| !trigger).map_or_else(|| line_of(trigger, key), |s| s);
    match line.split_once("{}") {
        Some((a, b)) => {
            let mut who = whom(to).map_or(to.to_string(), |w| w[0].clone());
            if a.is_empty() {
                who = who.chars().take(1).flat_map(char::to_uppercase).chain(who.chars().skip(1)).collect();
            }
            [a.into(), who, b.into()]
        }
        None => [line.into(), String::new(), String::new()],
    }
}
/// Which of its lines an ability needs.
pub fn how(foe: bool, every: &str) -> &'static str {
    if !every.is_empty() { "every" } else if foe { "" } else { "us" }
}
/// A hero's name as it is written.
pub fn called(look: &str) -> String {
    look.replace('_', " ")
}
/// 1 to 4. Guests that only a fight brings have none.
pub fn tier(look: &str) -> usize {
    rules().hero(look).map_or(0, |h| h.tier as usize)
}
/// As the tiers looked before: grey, green, blue, violet.
pub fn tier_ink(n: usize) -> Color32 {
    let c = [[0xa8, 0xb3, 0xc7], [0x3f, 0xdc, 0x8f], [0x5a, 0xa7, 0xff], [0xc0, 0x8c, 0xff]][n.clamp(1, 4) - 1];
    Color32::from_rgb(c[0], c[1], c[2])
}
pub fn roman(n: usize) -> &'static str {
    ["", "I", "II", "III", "IV"][n.min(4)]
}
/// What a trigger does to the number it takes over: how it is written, and whether that makes it more. Nothing for one that keeps it.
pub fn times(trigger: &str) -> Option<(String, bool)> {
    let [n, d] = all().rules.triggers.iter().find(|t| key(t.0) == trigger)?.1.mult;
    // "×0.5", "×2": as many digits as it needs.
    (n != d).then(|| (format!("×{}", (n as f32 / d as f32 * 100.).round() / 100.), n > d))
}
/// Where its number comes from, and what it does to it: "damage ×0.5".
pub fn number(trigger: &str) -> Option<(String, bool)> {
    let a = all();
    let from = a.rules.triggers.iter().find(|t| key(t.0) == trigger)?.1.source.map(|s| ui(&format!("from {}", key(s))))?;
    let (by, more) = times(trigger).unwrap_or_default();
    Some((format!("{from} {by}").trim().into(), more || by.is_empty()))
}
/// The end of that line when every hit of something above does it again.
pub fn every(ability: &str) -> &'static str {
    let e = &all().ui.every;
    e.get(ability).or(e.get("")).map_or("", |s| s)
}
/// Whether whom it touches depends on the side it hangs on.
pub fn aims(key: &str) -> bool {
    line_of(false, key).contains("{}")
}
/// What a shield, plague, bomb or expose does to whoever wears it.
pub fn on(key: &str) -> &'static str {
    all().ui.on.get(key).map_or("", |s| s)
}
/// One or two words beside a node.
pub fn side(says: &str) -> &'static str {
    whom(says).map_or("", |w| &w[1])
}

fn rgb(hex: &str) -> [u8; 3] {
    let v = u32::from_str_radix(hex, 16).unwrap_or(0xf2f2f2);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}
/// A trigger of one house wears its colour, every other that of its side.
pub fn trigger_ink(key: &str, side: Color32) -> Color32 {
    all().triggers.get(key).and_then(|t| t.2).map_or(side, bright)
}
pub fn ability_rgb(ability: &str) -> [u8; 3] {
    all().abilities.get(ability).map_or([0xf2; 3], |a| a.2)
}
pub fn look_rgb(look: &str) -> [u8; 3] {
    if look.starts_with("Enemy ") { return [255, 115, 137]; }
    if look.starts_with("Ally ") || look.starts_with("Offer ") { return [79, 224, 200]; }
    all().looks.get(look).copied().unwrap_or([0xea, 0x80, 0xfc])
}
pub fn house_rgb(house: &str) -> [u8; 3] {
    all().ui.colours.get(house).map_or([0xf2; 3], |h| rgb(h))
}
/// Family colours, lifted so they glow on black.
pub fn bright(c: [u8; 3]) -> Color32 {
    super::pen::tint(super::kit::color(c), Color32::WHITE, 0.16)
}
