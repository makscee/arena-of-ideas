//! Shared by Normal, Ability Chains and the opt-in constellation shop.
use bevy_egui::egui::{Pos2, Rect};

#[derive(Clone, Copy)]
pub struct HoverState<T> {
    pub target: T,
    pub since: f64,
}

impl<T: Copy + Eq> HoverState<T> {
    pub fn elapsed(state: &mut Option<Self>, target: T, now: f64) -> f64 {
        let start = state.get_or_insert(Self { target, since: now });
        if start.target != target {
            *start = Self { target, since: now };
        }
        now - start.since
    }
}

// Use occupied slot centres, so small vertical deviations don't change the drop.
pub fn nearest_slot(slots: &[(usize, Rect)], pointer: Pos2, len: usize) -> Option<usize> {
    slots
        .iter()
        .filter(|(i, _)| *i < len)
        .min_by(|(_, a), (_, b)| {
            (a.center().x - pointer.x)
                .abs()
                .total_cmp(&(b.center().x - pointer.x).abs())
        })
        .map(|&(i, _)| i)
}

/// Slot indices stay fixed. Only their displayed occupants move until release.
pub fn display_order(len: usize, drag: Option<(usize, usize)>) -> Vec<usize> {
    let mut order: Vec<_> = (0..len).collect();
    if let Some((from, to)) = drag {
        let moved = order.remove(from);
        order.insert(to.min(len - 1), moved);
    }
    order
}
