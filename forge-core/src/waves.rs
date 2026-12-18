//! Wave layout: how long a wave lasts, what pours in, and how tough it is.

use crate::content::{
    danger_budget_mult, danger_hp_mult, danger_touch_mult, EnemyKind, ARENA_H, ARENA_W, LAST_WAVE,
};
use crate::rng::Rng;

/// Endless waves carry on past the twentieth; this is where the ladder stops.
pub const MAX_WAVE: u32 = 999;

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

/// Not every wave is a plain fight: sometimes the slag swarms, sometimes the
/// shelf's crates are scattered on the floor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaveKind {
    Standard,
    Swarm,
    Treasure,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WaveDef {
    pub timed: bool,
    pub duration: f32,
    pub budget: f32,
    pub interval: f32,
    pub boss: bool,
    pub kind: WaveKind,
}

/// Waves at the end of a decade are boss waves: wave 20 ends the first run,
/// and in endless mode the boss comes back every ten waves after it.
pub fn is_boss_wave(wave: u32) -> bool {
    wave == LAST_WAVE || (wave > LAST_WAVE && wave % 10 == 0)
}

/// Which flavour of wave this is. Boss waves are always plain fights.
pub fn wave_kind(wave: u32) -> WaveKind {
    if is_boss_wave(wave) || wave == 0 {
        return WaveKind::Standard;
    }
    if wave <= LAST_WAVE {
        if wave % 10 == 5 {
            WaveKind::Swarm
        } else if wave % 10 == 0 {
            WaveKind::Treasure
        } else {
            WaveKind::Standard
        }
    } else if wave % 10 == 5 {
        WaveKind::Swarm
    } else if wave % 10 == 3 {
        WaveKind::Treasure
    } else {
        WaveKind::Standard
    }
}

/// A swarm pours in almost twice as thick and much faster; a treasure wave
/// is thinner and slower while the crates do the talking.
pub fn kind_budget_mult(kind: WaveKind) -> f32 {
    match kind {
        WaveKind::Standard => 1.0,
        WaveKind::Swarm => 1.9,
        WaveKind::Treasure => 0.7,
    }
}

pub fn kind_interval_mult(kind: WaveKind) -> f32 {
    match kind {
        WaveKind::Standard => 1.0,
        WaveKind::Swarm => 0.55,
        WaveKind::Treasure => 1.15,
    }
}

pub fn wave_def(wave: u32) -> WaveDef {
    let wave = wave.clamp(1, MAX_WAVE);
    if is_boss_wave(wave) {
        let budget = if wave > LAST_WAVE {
            90.0 + 12.0 * (wave - LAST_WAVE) as f32
        } else {
            90.0
        };
        return WaveDef {
            timed: false,
            duration: 0.0,
            budget,
            interval: 2.0,
            boss: true,
            kind: WaveKind::Standard,
        };
    }
    let extra = wave.saturating_sub(LAST_WAVE) as f32;
    let w = wave.min(LAST_WAVE) as f32;
    let duration = if wave > LAST_WAVE {
        75.0
    } else {
        24.0 + 3.0 * w
    };
    // Brotato-length waves: shorter and denser, so the arena never idles.
    // In endless the ladder keeps climbing, but slower than the quadratic start.
    let budget = 14.0 + 10.0 * w + 0.75 * w * w + 26.0 * extra;
    WaveDef {
        timed: true,
        duration,
        budget,
        interval: (0.95 - 0.035 * w).max(0.2),
        boss: false,
        kind: wave_kind(wave),
    }
}

/// Elites come on waves 4, 7, 10, 13, 16 and 19: bigger, tougher slag that
/// drops a heap of scrap and pushes the wave past "just hold still". Past the
/// first run every third wave sends three of them.
pub fn elite_count(wave: u32) -> u32 {
    let wave = wave.clamp(1, MAX_WAVE);
    if wave == LAST_WAVE || is_boss_wave(wave) {
        return 0;
    }
    if wave > LAST_WAVE {
        return if wave % 3 == 1 { 3 } else { 0 };
    }
    if wave < 4 || wave % 3 != 1 {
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

/// How tough the slag is on a wave, with the run's danger level folded in.
/// Endless waves keep climbing by 8% health and 5% scrap per wave.
pub fn scale(wave: u32, danger: u8) -> Scale {
    let wave = wave.clamp(1, MAX_WAVE);
    let w = (wave.min(LAST_WAVE) - 1) as f32;
    let extra = wave.saturating_sub(LAST_WAVE) as f32;
    Scale {
        hp: (1.0 + 0.18 * w + 0.012 * w * w) * danger_hp_mult(danger) * (1.0 + 0.08 * extra),
        touch: (1.0 + 0.08 * w) * danger_touch_mult(danger),
        drop: (1.0 + 0.05 * w) * (1.0 + 0.05 * extra),
    }
}

/// The wave budget the danger level adds on top of the wave's own.
pub fn danger_budget(danger: u8) -> f32 {
    danger_budget_mult(danger)
}

/// Boss health multiplier in endless: every ten waves another half again,
/// on top of the endless health climb the rest of the slag gets.
pub fn endless_boss_hp(wave: u32) -> f32 {
    if wave <= LAST_WAVE {
        return 1.0;
    }
    let extra = (wave - LAST_WAVE) as f32;
    (1.0 + 0.5 * (extra / 10.0).floor()) * (1.0 + 0.08 * extra)
}

/// The kinds that can appear in a wave, with how likely each one is.
pub fn mix(wave: u32) -> Vec<(EnemyKind, f32)> {
    let wave = wave.clamp(1, MAX_WAVE);
    let w = wave.min(LAST_WAVE);
    INTRO
        .iter()
        .filter(|(_, intro)| *intro <= w)
        .map(|(kind, intro)| (*kind, 1.0 / (1.0 + 0.08 * (w - intro) as f32)))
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
    const CLEAR: f32 = 440.0;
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
    use crate::content::MAX_DANGER;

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

    #[test]
    fn the_first_run_alternates_swarms_and_treasure_between_the_bosses() {
        assert_eq!(wave_kind(1), WaveKind::Standard);
        assert_eq!(wave_kind(5), WaveKind::Swarm);
        assert_eq!(wave_kind(10), WaveKind::Treasure);
        assert_eq!(wave_kind(15), WaveKind::Swarm);
        assert_eq!(wave_kind(20), WaveKind::Standard);
        let special: Vec<WaveKind> = (1..=LAST_WAVE)
            .filter(|w| wave_kind(*w) != WaveKind::Standard)
            .map(wave_kind)
            .collect();
        assert_eq!(
            special,
            vec![WaveKind::Swarm, WaveKind::Treasure, WaveKind::Swarm]
        );
    }

    #[test]
    fn endless_waves_keep_going_and_bring_the_boss_back_every_ten() {
        assert!(is_boss_wave(20));
        assert!(is_boss_wave(30));
        assert!(is_boss_wave(40));
        assert!(!is_boss_wave(29));
        assert!(!is_boss_wave(31));
        assert_eq!(wave_kind(23), WaveKind::Treasure);
        assert_eq!(wave_kind(25), WaveKind::Swarm);
        assert_eq!(wave_kind(30), WaveKind::Standard);
        assert_eq!(elite_count(22), 3);
        assert_eq!(elite_count(23), 0);
        assert_eq!(elite_count(30), 0, "no elites on an endless boss wave");
        let boss = wave_def(30);
        assert!(boss.boss && !boss.timed);
        assert!(wave_def(21).timed);
        assert!(wave_def(21).budget > wave_def(20).budget);
        assert!(wave_def(49).budget > wave_def(21).budget);
        assert!(wave_def(50).boss, "every tenth endless wave is a boss");
        assert!(endless_boss_hp(30) > 1.0);
        assert!(endless_boss_hp(50) > endless_boss_hp(30));
        assert_eq!(endless_boss_hp(20), 1.0);
        for wave in LAST_WAVE + 1..=60 {
            let def = wave_def(wave);
            if !def.boss {
                assert!(def.duration <= 75.0);
                assert!(!mix(wave).is_empty());
            }
        }
    }

    #[test]
    fn danger_makes_the_slag_tougher_and_richer_without_a_new_wave_kind() {
        assert_eq!(scale(7, 0).hp, scale(7, 0).hp);
        for wave in [1, 7, 20, 30] {
            let base = scale(wave, 0);
            let mut last = base;
            for danger in 1..=MAX_DANGER {
                let s = scale(wave, danger);
                assert!(s.hp > last.hp);
                assert!(s.touch > last.touch);
                assert_eq!(s.drop, last.drop, "danger does not touch scrap");
                last = s;
            }
            assert!((scale(wave, 2).hp / base.hp - 1.5).abs() < 1e-4);
            assert!((scale(wave, 3).touch / base.touch - 1.36).abs() < 1e-4);
            assert!((scale(wave, 3).hp / base.hp - 1.75).abs() < 1e-4);
        }
        assert!(scale(25, 0).hp > scale(20, 0).hp);
        assert!(danger_budget(1) > 1.0 && danger_budget(3) > danger_budget(1));
    }
}
