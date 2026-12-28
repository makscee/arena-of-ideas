use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Buy { offer: usize, place: usize },
    BuyAndFuse { offer: usize, into: usize },
    BuyAndStack { offer: usize, into: usize },
    Fuse { from: usize, into: usize },
    Stack { from: usize, into: usize },
    Seal,
    Cancel,
    SwapTrigger,
    MoveAbility { unit: usize, key: u32, to: Place },
    Reorder { from: usize, to: usize },
    Sell { unit: usize },
    Reroll,
    Freeze { offer: usize },
    StartFight,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub unit: Unit,
    pub frozen: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fusion {
    pub unit: usize,
    pub other: Unit,
    pub moved: Vec<u32>,
    before: Box<Run>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub seed: u32,
    pub rng: Rng,
    pub floor: usize,
    pub gold: u32,
    pub lives: u32,
    pub wins: u32,
    pub losses: u32,
    pub team: Vec<Unit>,
    pub offers: Vec<Option<Offer>>,
    pub opponent: Opponent,
    pub fusion: Option<Fusion>,
    pub over: bool,
    pub won: bool,
    next_id: u32,
}
