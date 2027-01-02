//! Constellation rules. All indices into teams and shops are zero based.
pub mod bot;
pub mod content;
pub mod fight;
pub mod puzzles;
pub mod run;
pub mod tower;
pub mod unit;
pub use bot::*;
pub use content::*;
pub use fight::*;
pub use run::*;
pub use tower::*;
pub use unit::*;

use serde::{Deserialize, Serialize};
/// Mulberry32, with the prototype's floor(random * length) in integer arithmetic.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rng(pub u32);
impl Rng {
    pub fn draw(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        t ^ (t >> 14)
    }
    pub fn index(&mut self, len: usize) -> usize {
        ((self.draw() as u64 * len as u64) >> 32) as usize
    }
}
pub type RulesResult<T> = Result<T, String>;
pub const CAP: u32 = 1_000_000_000;
pub(crate) fn add(x: u32, y: u32) -> u32 {
    x.saturating_add(y).min(CAP)
}
pub(crate) fn mul(x: u32, y: u32) -> u32 {
    x.saturating_mul(y).min(CAP)
}
