//! Floor hazards: the workshop is not a flat, safe floor any more.
//!
//! A wave lays out two or three fixed hazards from its own seed, so a saved
//! run reloads the same arena. Lava scalds anything that stands in it, a
//! conveyor pushes everything standing on it, and a coolant spill slows the
//! robot but runs its gauge down faster. Nothing here draws or touches a
//! device; the front-end reads the same list to paint the floor.

use crate::content::{ARENA_H, ARENA_W};
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HazardKind {
    Lava,
    Conveyor,
    Coolant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hazard {
    pub kind: HazardKind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// Direction of the belt, as a unit vector. Zero for pools.
    pub dir: (f32, f32),
}

impl HazardKind {
    pub fn name_key(self) -> crate::text::Key {
        match self {
            HazardKind::Lava => crate::text::Key::HazardLava,
            HazardKind::Conveyor => crate::text::Key::HazardConveyor,
            HazardKind::Coolant => crate::text::Key::HazardCoolant,
        }
    }
}

/// How deep into the floor a hazard sits, for drawing order and hit tests.
/// Hazards never touch the middle of the arena, where a wave starts.
pub fn layout(seed: u64, wave: u32) -> Vec<Hazard> {
    let mut rng = Rng::new(seed ^ 0x4841_5A41_5244u64);
    let count = if wave < 3 { 1 } else if wave < 8 { 2 } else { 3 };
    let mut out = Vec::with_capacity(count);
    let kinds = [
        HazardKind::Lava,
        HazardKind::Conveyor,
        HazardKind::Coolant,
    ];
    for index in 0..count {
        let kind = kinds[(index + rng.below(kinds.len() as u32) as usize) % kinds.len()];
        // Ring around the safe middle: a quarter to just inside the edge.
        let angle = rng.unit() * std::f32::consts::TAU + index as f32 * 2.1;
        let distance = rng.range(250.0, 430.0);
        let mut x = ARENA_W / 2.0 + angle.cos() * distance;
        let mut y = ARENA_H / 2.0 + angle.sin() * distance * 0.8;
        let r = if kind == HazardKind::Conveyor { 100.0 } else { rng.range(66.0, 94.0) };
        x = x.clamp(r + 30.0, ARENA_W - r - 30.0);
        y = y.clamp(r + 30.0, ARENA_H - r - 30.0);
        let dir = if kind == HazardKind::Conveyor {
            let a = rng.unit() * std::f32::consts::TAU;
            (a.cos(), a.sin())
        } else {
            (0.0, 0.0)
        };
        out.push(Hazard { kind, x, y, r, dir });
    }
    out
}

/// Whether a point at (`x`, `y`) with the given body radius is on a hazard.
pub fn covers(hazard: &Hazard, x: f32, y: f32, radius: f32) -> bool {
    (x - hazard.x).hypot(y - hazard.y) < hazard.r + radius * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_lays_out_the_same_floor_every_time() {
        let a = layout(1234, 9);
        let b = layout(1234, 9);
        assert_eq!(a, b);
        assert_eq!(a.len(), 3);
        assert_ne!(a, layout(1235, 9));
    }

    #[test]
    fn hazards_stay_clear_of_the_spawn_point() {
        let (cx, cy) = (ARENA_W / 2.0, ARENA_H / 2.0);
        for wave in 1..20 {
            for hazard in layout(77, wave) {
                assert!(!covers(&hazard, cx, cy, 40.0), "a hazard covers the spawn");
                assert!(hazard.x > 0.0 && hazard.x < ARENA_W);
                assert!(hazard.y > 0.0 && hazard.y < ARENA_H);
            }
        }
    }

    #[test]
    fn belts_carry_a_direction() {
        for hazard in layout(31, 12) {
            if hazard.kind == HazardKind::Conveyor {
                assert!((hazard.dir.0.hypot(hazard.dir.1) - 1.0).abs() < 0.001);
            } else {
                assert_eq!(hazard.dir, (0.0, 0.0));
            }
        }
    }
}
