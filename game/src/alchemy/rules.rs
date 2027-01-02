//! The rules crate as the screens see it: units and links with the keys that icons and words go by.
use super::content::{key, rules};
use super::kit::Battle;
use arena_alchemy as al;
pub use al::Place as To;

/// A unit ready to draw. `raw` is the one the rules know.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopUnit {
    pub id: String,
    /// Every hero in it, the host first.
    pub looks: Vec<String>,
    /// Its colours. Units that share one cannot fuse.
    pub colors: Vec<String>,
    pub p: i64,
    pub hp: i64,
    pub trigger: String,
    pub nodes: Vec<ShopNode>,
    pub spots: Vec<[i32; 2]>,
    /// Every direction of the trigger and of each ability.
    pub arrows: Vec<Arrow>,
    pub raw: al::Unit,
}
impl ShopUnit {
    /// Its abilities in the order they fire: everything on one branch before the next.
    pub fn chain(&self) -> Vec<&ShopNode> {
        fn walk<'a>(u: &'a ShopUnit, parent: i32, out: &mut Vec<&'a ShopNode>) {
            for (i, n) in u.nodes.iter().enumerate().filter(|(_, n)| n.parent == parent) {
                out.push(n);
                walk(u, i as i32, out);
            }
        }
        let mut out = vec![];
        walk(self, -1, &mut out);
        out
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct ShopNode {
    /// Stays the same through fusing and moving.
    pub key: String,
    pub ability: String,
    pub level: i64,
    pub parent: i32,
    pub dir: String,
    /// Whom it touches: self, ally, front and so on.
    pub who: String,
    pub foe: bool,
    /// The same, with the part that decides it in front: `taken:that-enemy`.
    pub whom: String,
    /// The ability above whose every hit does it again. Empty when nothing does.
    pub every: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    /// Key of an ability, or "t".
    pub from: String,
    pub dir: String,
    pub at: [i32; 2],
    pub foe: bool,
    /// What the side is called on its own node.
    pub says: String,
    pub free: bool,
}
/// This ability wakes that unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub from: String,
    pub node: String,
    pub to: String,
    pub trigger: String,
    /// Only if someone dies or gets hurt.
    pub maybe: bool,
}
/// What two units would do if one is dropped on the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meet {
    Fuse,
    /// The ability that grows, as a node key.
    Stack(u32),
    /// They share a colour.
    Colour,
    /// One of them has not fought yet: the host, the visitor.
    Green(bool, bool),
    /// Too many abilities together.
    Full,
}

fn spot(s: &al::Spot) -> [i32; 2] {
    [s[0] as i32, s[1] as i32]
}
/// The part whose side decides whom this one touches, with the target's own word.
fn decides(c: &al::Content, u: &al::Unit, mut parent: i8, mut dir: al::Side, reach: &al::Reach) -> String {
    if reach.who == al::Target::Other && reach.side == al::Affinity::Us {
        return "split:other-ally".into();
    }
    loop {
        let part = if parent < 0 { key(u.trigger) } else { key(u.nodes[parent as usize].ability) };
        let to = u.sides(c, parent)[&dir];
        if parent < 0 || to != al::Target::Same || matches!(part.as_str(), "treant" | "reanimate") {
            return format!("{part}:{}", to.word());
        }
        (parent, dir) = (u.nodes[parent as usize].parent, u.nodes[parent as usize].dir);
    }
}
pub fn view(u: &al::Unit) -> ShopUnit {
    view_in(rules(), u)
}
pub fn view_in(c: &al::Content, u: &al::Unit) -> ShopUnit {
    let v = u.view(c);
    let index = |k: Option<u32>| k.map_or(-1, |k| u.nodes.iter().position(|n| n.key == k).unwrap() as i8);
    ShopUnit {
        id: u.id.to_string(),
        looks: v.looks,
        colors: v.colors.iter().map(key).collect(),
        p: v.p as i64,
        hp: v.hp as i64,
        trigger: if u.nodes.is_empty() { String::new() } else { key(v.trigger) },
        nodes: v.nodes.iter().enumerate().map(|(i, n)| ShopNode {
            key: n.node.key.to_string(),
            ability: key(n.node.ability),
            level: n.node.level as i64,
            parent: n.node.parent as i32,
            dir: key(n.node.dir),
            who: n.reach.who.word().into(),
            foe: n.reach.side == al::Affinity::Foe,
            whom: decides(c, u, n.node.parent, n.node.dir, &n.reach),
            every: u.repeated_by_in(c, i).and_then(|k| u.nodes.iter().find(|n| n.key == k)).map_or(String::new(), |n| key(n.ability)),
        }).collect(),
        spots: v.spots.iter().map(spot).collect(),
        arrows: v.arrows.iter().filter(|_| !u.nodes.is_empty()).map(|a| Arrow {
            from: a.from.map_or("t".into(), |k| k.to_string()),
            dir: key(a.dir),
            at: spot(&a.at),
            foe: a.reach.side == al::Affinity::Foe,
            says: if a.reach.same { "same".into() } else { decides(c, u, index(a.from), a.dir, &a.reach) },
            free: a.free,
        }).collect(),
        raw: u.clone(),
    }
}
pub fn meet(host: &ShopUnit, guest: &ShopUnit) -> Meet {
    let (c, a, b) = (rules(), &host.raw, &guest.raw);
    if al::stack(a, b).is_ok() {
        return Meet::Stack(a.nodes.iter().find(|n| n.ability == b.nodes[0].ability).unwrap().key);
    }
    if al::can_fuse(c, a, b) {
        return Meet::Fuse;
    }
    if host.colors.iter().any(|x| guest.colors.contains(x)) {
        Meet::Colour
    } else if a.nodes.len() + b.nodes.len() > c.max_abilities {
        Meet::Full
    } else {
        Meet::Green(a.battles == 0, b.battles == 0)
    }
}
/// The fusion under the host's trigger and under the visitor's.
pub fn fuse(host: &ShopUnit, guest: &ShopUnit) -> Option<[ShopUnit; 2]> {
    let one = |t| al::fuse(rules(), &host.raw, &guest.raw, t).ok().map(|u| view(&u));
    Some([one(host.raw.trigger)?, one(guest.raw.trigger)?])
}
pub fn stack(host: &ShopUnit, guest: &ShopUnit) -> Option<ShopUnit> {
    al::stack(&host.raw, &guest.raw).ok().map(|u| view(&u))
}
pub fn without(u: &ShopUnit, node: u32) -> Option<ShopUnit> {
    u.raw.without(rules(), node).ok().map(|u| view(&u))
}
pub fn shift(u: &ShopUnit, node: u32, to: To) -> Option<ShopUnit> {
    u.raw.move_ability(rules(), node, to).ok().map(|u| view(&u))
}
pub fn links(c: &al::Content, team: &[al::Unit]) -> Vec<Link> {
    al::links(c, team).into_iter().map(|l| Link { from: l.from.to_string(), node: l.node.to_string(), to: l.to.to_string(), trigger: key(l.trigger), maybe: l.maybe }).collect()
}
/// The fight's log as the score reads it.
#[cfg(test)]
pub fn battle(f: &al::Fight, teams: [&[al::Unit]; 2]) -> Battle {
    battle_in(rules(), f, teams)
}
pub fn battle_in(c: &al::Content, f: &al::Fight, teams: [&[al::Unit]; 2]) -> Battle {
    let mut b: Battle = serde_json::from_value(serde_json::to_value(f).expect("fight")).expect("fight log");
    for e in &mut b.events {
        // Fatigue lands like any other slam.
        if e.kind == "fatigue" {
            e.kind = "slam".into();
            e.more.insert("kind".into(), "fatigue".into());
        }
    }
    let raw = teams.iter().flat_map(|t| t.iter());
    for (u, r) in b.units.iter_mut().zip(raw) {
        if r.looks.first().is_some_and(String::is_empty) {
            u.look = super::puzzles::label(&u.id);
            u.looks = vec![u.look.clone()];
            if u.nodes.is_empty() { u.trigger = None; }
        }
        for (n, v) in u.nodes.iter_mut().zip(view_in(c, r).nodes) {
            n.whom = v.whom;
            n.every = v.every;
            n.side = if v.foe { "foe" } else { "us" }.into();
        }
    }
    b
}

#[test]
fn split_second_target_agrees_on_the_arrow_card_and_rope() {
    use al::{Affinity, Side, Target, Trigger};
    let c = rules();
    let hero = |name, id| al::make(c, id, c.hero(name).unwrap());
    for (dir, side, label, trigger) in [
        (Side::Up, Affinity::Us, "second ally", Trigger::Ashield),
        (Side::Right, Affinity::Foe, "second foe", Trigger::Eshield),
    ] {
        let mut gaffer = hero("Gaffer", 1);
        let mut keeper = hero("Keeper", 2);
        gaffer.battles = 1;
        keeper.battles = 1;
        let gaffer = gaffer.move_ability(c, 1, To::Arrow { from: None, dir }).unwrap();
        let fused = al::fuse(c, &gaffer, &keeper, gaffer.trigger).unwrap();
        let unit = fused.move_ability(c, 2, To::Arrow { from: Some(1), dir: Side::Right }).unwrap();
        let reach = unit.reach(c, 0, Side::Right);
        assert_eq!((reach.who, reach.side), (Target::Other, side));
        let shop = view(&unit);
        let arrow = shop.arrows.iter().find(|a| a.from == "1" && a.dir == "R").unwrap();
        assert_eq!(super::content::side(&arrow.says), label);
        assert_eq!(super::content::line(false, "shield", &shop.nodes[1].whom, "")[1], label);
        let team = [unit, hero("Guardian", 3), hero("Protector", 4)];
        let wakes: Vec<_> = al::links(c, &team).into_iter().filter(|l| l.node == 2).map(|l| l.trigger).collect();
        assert_eq!(wakes, [trigger]);
    }
}
