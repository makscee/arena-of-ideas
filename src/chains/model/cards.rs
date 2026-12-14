use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(usize)]
pub enum Id {
    Spark,
    Dynamo,
    Discharge,
    Guardian,
    Blacksmith,
    Wildfire,
    Well,
    Bolt,
    Seed,
    Orchard,
    Monument,
    Sculptor,
    Ember,
    Vine,
    Curse,
    Banner,
    Oak,
    Teacher,
    Barrier,
    Nova,
    Scout,
    Flint,
    Overdrive,
    Reckless,
    SunMirror,
    Fork,
    Bridge,
    Squire,
    Thief,
    Breaker,
    Equalizer,
    Investor,
    Parasite,
    Weaver,
    Capacitor,
    Finale,
    Hollow,
    Shunt,
    Alchemist,
    Overheat,
    Pact,
    Echo,
    Roots,
    Storm,
    Tribute,
    Abundance,
    Eclipse,
    Axis,
}
const ROSTER: [Id; 48] = [
    Id::Spark,
    Id::Dynamo,
    Id::Discharge,
    Id::Guardian,
    Id::Blacksmith,
    Id::Wildfire,
    Id::Well,
    Id::Bolt,
    Id::Seed,
    Id::Orchard,
    Id::Monument,
    Id::Sculptor,
    Id::Ember,
    Id::Vine,
    Id::Curse,
    Id::Banner,
    Id::Oak,
    Id::Teacher,
    Id::Barrier,
    Id::Nova,
    Id::Scout,
    Id::Flint,
    Id::Overdrive,
    Id::Reckless,
    Id::SunMirror,
    Id::Fork,
    Id::Bridge,
    Id::Squire,
    Id::Thief,
    Id::Breaker,
    Id::Equalizer,
    Id::Investor,
    Id::Parasite,
    Id::Weaver,
    Id::Capacitor,
    Id::Finale,
    Id::Hollow,
    Id::Shunt,
    Id::Alchemist,
    Id::Overheat,
    Id::Pact,
    Id::Echo,
    Id::Roots,
    Id::Storm,
    Id::Tribute,
    Id::Abundance,
    Id::Eclipse,
    Id::Axis,
];
#[derive(Clone, Copy, Debug)]
pub struct CardDef {
    pub id: Id,
    pub name: &'static str,
    pub family: &'static str,
    pub tier: u8,
    pub value: u32,
    pub rule: &'static str,
}

static CARDS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    let cards: Vec<_> = include_str!("../../../balance/pool/cards.md")
        .lines()
        .filter(|l| l.starts_with("| ") && l.as_bytes()[2].is_ascii_digit())
        .enumerate()
        .map(|(i, l)| {
            let cols: Vec<_> = l.split('|').map(str::trim).collect();
            let id = ROSTER[i];
            assert_eq!(format!("{id:?}"), cols[3].replace(' ', ""));
            CardDef {
                id,
                tier: cols[1].parse().unwrap(),
                family: cols[2],
                name: cols[3],
                value: cols[4].parse().unwrap(),
                rule: cols[5],
            }
        })
        .collect();
    assert_eq!(cards.len(), ROSTER.len());
    cards
});
impl Id {
    pub fn def(self) -> &'static CardDef {
        &CARDS[self as usize]
    }
    pub fn price(self) -> u32 {
        if self.def().tier > 2 { 4 } else { 3 }
    }
    pub fn playable(self) -> bool {
        true
    }
}

// trial.mjs ranks every name, even locked ones. Abundance and Tribute
// retained their old draw positions when the tiers were rearranged.
pub fn offers(seed: u64, round: u8) -> [Id; 6] {
    use Id::*;
    let mut state = (seed as u32).wrapping_mul(79817) ^ u32::from(round).wrapping_mul(90281);
    let mut draw = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state
    };
    draw();
    draw();
    let mut ranked = Vec::new();
    for id in ROSTER {
        if matches!(id, Abundance | Tribute) {
            continue;
        }
        ranked.push((draw(), id));
        if id == Overheat {
            ranked.push((draw(), Abundance));
        }
    }
    ranked.push((draw(), Tribute));
    ranked.retain(|(_, id)| id.def().tier <= round.div_ceil(2));
    ranked.sort_by_key(|row| row.0);
    let mut result = std::array::from_fn(|i| ranked[i].1);
    let qualifies = |&id: &Id| match round {
        1 | 3 => matches!(id, Spark | Ember | Flint | Scout | Breaker | Thief),
        7 => id.def().tier == 4,
        _ => true,
    };
    if !result.iter().any(qualifies) {
        result[5] = ranked.into_iter().map(|row| row.1).find(qualifies).unwrap();
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: Id,
    pub dir: Direction,
}

fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// Deterministic, bias-free pre-rolled cardinal directions for the six shop offers.
/// Each `(seed, round, slot)` uses its own SplitMix64 counter lane; taking the top
/// two bits splits `2^64` evenly into 4 directions with zero modulo bias.
pub fn offer_dirs(seed: u64, round: u8) -> [Direction; 6] {
    std::array::from_fn(|slot| {
        let lane = (u64::from(round) << 4) | (slot as u64 + 1);
        let mixed = splitmix64(seed.wrapping_add(lane.wrapping_mul(0x9e3779b97f4a7c15)));
        Direction::ALL[(mixed >> 62) as usize]
    })
}

pub fn shop_offers(seed: u64, round: u8) -> [Offer; 6] {
    let ids = offers(seed, round);
    let dirs = offer_dirs(seed, round);
    std::array::from_fn(|i| Offer {
        id: ids[i],
        dir: dirs[i],
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Up,
    #[default]
    Right,
    Down,
    Left,
}
impl Direction {
    pub const ALL: [Self; 4] = [Self::Up, Self::Right, Self::Down, Self::Left];
    pub fn clockwise(self) -> Self {
        Self::ALL[(self as usize + 1) % 4]
    }
    pub fn step(self, cell: usize) -> Option<usize> {
        match self {
            Self::Up => cell.checked_sub(4),
            Self::Right if cell % 4 < 3 => Some(cell + 1),
            Self::Down if cell < 8 => Some(cell + 4),
            Self::Left if !cell.is_multiple_of(4) => Some(cell - 1),
            _ => None,
        }
    }
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Right => "→",
            Self::Down => "↓",
            Self::Left => "←",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: Id,
    pub donor: Option<Id>,
    pub value: u32,
    pub dir: Direction,
}
impl Card {
    pub fn new(id: Id, dir: Direction) -> Self {
        Self {
            id,
            dir,
            donor: None,
            value: id.def().value,
        }
    }
    pub fn lines(self) -> impl Iterator<Item = Id> {
        std::iter::once(self.id).chain(self.donor)
    }
    pub fn has(self, id: Id) -> bool {
        self.id == id || self.donor == Some(id)
    }
    pub fn fuse(self, donor: Self) -> Option<Self> {
        (self.donor.is_none() && donor.donor.is_none()).then_some(Self {
            donor: Some(donor.id),
            value: self.value.midpoint(donor.value),
            ..self
        })
    }
}
pub type Board = [Option<Card>; 12];
pub const ENTRIES: [(usize, Direction); 3] = [
    (4, Direction::Right),
    (3, Direction::Down),
    (11, Direction::Up),
];
pub fn entry_count(round: u8) -> usize {
    1 + usize::from(round >= 3) + usize::from(round >= 5)
}
pub fn coord(i: usize) -> String {
    format!("{}{}", (b'A' + (i % 4) as u8) as char, i / 4 + 1)
}

pub fn roster() -> &'static [CardDef] {
    &CARDS
}
