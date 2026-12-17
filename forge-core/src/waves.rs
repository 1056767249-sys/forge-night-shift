//! Wave layout: how long a wave lasts, what pours in, and how tough it is.

use crate::content::{EnemyKind, ARENA_H, ARENA_W, LAST_WAVE};
use crate::rng::Rng;

/// The wave each kind of enemy first shows up in.
const INTRO: [(EnemyKind, u32); 8] = [
    (EnemyKind::Slag, 1),
    (EnemyKind::Cinder, 3),
    (EnemyKind::Spark, 5),
    (EnemyKind::Brute, 6),
    (EnemyKind::Molten, 8),
    (EnemyKind::Shield, 11),
    (EnemyKind::Splitter, 13),
    (EnemyKind::Ember, 15),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WaveDef {
    pub timed: bool,
    pub duration: f32,
    pub budget: f32,
    pub interval: f32,
    pub boss: bool,
}

pub fn wave_def(wave: u32) -> WaveDef {
    let wave = wave.clamp(1, LAST_WAVE);
    if wave == LAST_WAVE {
        return WaveDef {
            timed: false,
            duration: 0.0,
            budget: 90.0,
            interval: 2.0,
            boss: true,
        };
    }
    let w = wave as f32;
    WaveDef {
        timed: true,
        // Brotato-length waves: shorter and denser, so the arena never idles.
        duration: 24.0 + 3.0 * w,
        budget: 14.0 + 10.0 * w + 0.75 * w * w,
        interval: (0.95 - 0.035 * w).max(0.2),
        boss: false,
    }
}

/// Elites come on waves 4, 7, 10, 13, 16 and 19: bigger, tougher slag that
/// drops a heap of scrap and pushes the wave past "just hold still".
pub fn elite_count(wave: u32) -> u32 {
    let wave = wave.clamp(1, LAST_WAVE);
    if wave == LAST_WAVE || wave < 4 || wave % 3 != 1 {
        return 0;
    }
    1 + u32::from(wave >= 9) + u32::from(wave >= 15)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scale {
    pub hp: f32,
    pub touch: f32,
    pub drop: f32,
}

pub fn scale(wave: u32) -> Scale {
    let w = (wave.clamp(1, LAST_WAVE) - 1) as f32;
    Scale {
        hp: 1.0 + 0.18 * w + 0.012 * w * w,
        touch: 1.0 + 0.08 * w,
        drop: 1.0 + 0.05 * w,
    }
}

/// The kinds that can appear in a wave, with how likely each one is.
pub fn mix(wave: u32) -> Vec<(EnemyKind, f32)> {
    let wave = wave.clamp(1, LAST_WAVE);
    INTRO
        .iter()
        .filter(|(_, intro)| *intro <= wave)
        .map(|(kind, intro)| (*kind, 1.0 / (1.0 + 0.08 * (wave - intro) as f32)))
        .collect()
}

pub fn pick_kind(rng: &mut Rng, mix: &[(EnemyKind, f32)]) -> EnemyKind {
    let total: f32 = mix.iter().map(|(_, weight)| weight).sum();
    let mut roll = rng.unit() * total;
    for (kind, weight) in mix {
        roll -= weight;
        if roll <= 0.0 {
            return *kind;
        }
    }
    mix.last().map(|(kind, _)| *kind).unwrap_or(EnemyKind::Slag)
}

/// A point on the arena's edge, out of the player's sight.
pub fn spawn_point(rng: &mut Rng, px: f32, py: f32) -> (f32, f32) {
    const MARGIN: f32 = 40.0;
    const CLEAR: f32 = 360.0;
    for _ in 0..16 {
        let (x, y) = match rng.below(4) {
            0 => (rng.range(MARGIN, ARENA_W - MARGIN), MARGIN),
            1 => (rng.range(MARGIN, ARENA_W - MARGIN), ARENA_H - MARGIN),
            2 => (MARGIN, rng.range(MARGIN, ARENA_H - MARGIN)),
            _ => (ARENA_W - MARGIN, rng.range(MARGIN, ARENA_H - MARGIN)),
        };
        let dx = x - px;
        let dy = y - py;
        if dx * dx + dy * dy >= CLEAR * CLEAR {
            return (x, y);
        }
    }
    let x = if px < ARENA_W / 2.0 { ARENA_W - MARGIN } else { MARGIN };
    let y = if py < ARENA_H / 2.0 { ARENA_H - MARGIN } else { MARGIN };
    (x, y)
}

/// Where the boss walks in: the far side of the arena from the player.
pub fn boss_spawn_point(px: f32, py: f32) -> (f32, f32) {
    let x = if px < ARENA_W / 2.0 { ARENA_W * 0.75 } else { ARENA_W * 0.25 };
    let y = if py < ARENA_H / 2.0 { ARENA_H * 0.75 } else { ARENA_H * 0.25 };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wave_lasts_longer_and_brings_more() {
        let mut last = wave_def(1);
        for wave in 2..LAST_WAVE {
            let def = wave_def(wave);
            assert!(def.timed);
            assert!(def.duration > last.duration);
            assert!(def.budget > last.budget);
            assert!(def.interval <= last.interval);
            last = def;
        }
    }

    #[test]
    fn the_last_wave_is_the_boss() {
        let boss = wave_def(LAST_WAVE);
        assert!(boss.boss && !boss.timed);
        assert!(!wave_def(LAST_WAVE - 1).boss);
    }

    #[test]
    fn elite_waves_come_more_often_later_and_more_at_once() {
        let counts: Vec<u32> = (1..=LAST_WAVE).map(elite_count).collect();
        assert_eq!(
            counts,
            vec![0, 0, 0, 1, 0, 0, 1, 0, 0, 2, 0, 0, 2, 0, 0, 3, 0, 0, 3, 0]
        );
        assert_eq!(elite_count(LAST_WAVE), 0, "the boss wave is the boss alone");
    }

    #[test]
    fn a_run_is_a_quarter_hour_of_short_intense_waves() {
        let seconds: f32 = (1..LAST_WAVE).map(|wave| wave_def(wave).duration).sum();
        assert!(
            seconds >= 15.0 * 60.0 && seconds <= 25.0 * 60.0,
            "{seconds} seconds of waves"
        );
        assert!(wave_def(1).duration <= 35.0, "the first wave stays short");
    }

    #[test]
    fn each_wave_mixes_only_what_has_been_introduced() {
        for wave in 1..=LAST_WAVE {
            let mix = mix(wave);
            assert!(!mix.is_empty());
            for (kind, weight) in &mix {
                let intro = INTRO.iter().find(|(k, _)| k == kind).unwrap().1;
                assert!(intro <= wave, "{kind:?} in wave {wave}");
                assert!(*weight > 0.0);
            }
        }
    }

    #[test]
    fn picking_a_kind_stays_inside_the_mix() {
        let mut rng = Rng::new(7);
        let mix = mix(12);
        for _ in 0..200 {
            let kind = pick_kind(&mut rng, &mix);
            assert!(mix.iter().any(|(candidate, _)| *candidate == kind));
        }
    }

    #[test]
    fn enemies_spawn_inside_the_arena_and_away_from_the_player() {
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let px = rng.range(100.0, ARENA_W - 100.0);
            let py = rng.range(100.0, ARENA_H - 100.0);
            let (x, y) = spawn_point(&mut rng, px, py);
            assert!(x >= 0.0 && x <= ARENA_W && y >= 0.0 && y <= ARENA_H);
            let far = (x - px).hypot(y - py);
            assert!(far >= 360.0 || far > 300.0, "spawned {far} away");
        }
    }

    #[test]
    fn the_boss_walks_in_on_the_far_side() {
        let (x, y) = boss_spawn_point(100.0, 100.0);
        assert!(x > ARENA_W / 2.0 && y > ARENA_H / 2.0);
        let (x, y) = boss_spawn_point(ARENA_W - 100.0, ARENA_H - 100.0);
        assert!(x < ARENA_W / 2.0 && y < ARENA_H / 2.0);
    }
}
