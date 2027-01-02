//! The attract-mode demo that plays beside the title menu.
//!
//! The title screen shows a small self-playing run on its right: the robot
//! walks the foundry floor, its six weapons fire on their own, slag pours in
//! and the vents go off, all driven by the same rules and effects as a real
//! run. Nothing here touches the save file or the player's progress.

use crate::fx::Fx;
use forge_core::content::{Build, Character, Stat, WeaponId, WeaponInst, ARENA_H, ARENA_W};
use forge_core::hazards::HazardKind;
use forge_core::sim::{Carry, Run, RunState, WaveInput};
use forge_core::DT;

/// The waves the demo cycles through: each has a different mix of slag and a
/// fresh hazard layout, so the panel never looks the same for long.
const DEMO_WAVES: [u32; 4] = [12, 9, 14, 8];
/// How long one demo loop plays before it starts over on the next seed.
const LOOP_TIME: f32 = 26.0;
/// How much of the run plays before the first title frame is drawn, so the
/// panel opens on a busy scene instead of an empty floor.
const OPENING: f32 = 3.0;

pub struct Demo {
    run: Run,
    pub fx: Fx,
    clock: f32,
    seed: u64,
    round: u32,
}

impl Demo {
    pub fn new(seed: u64) -> Demo {
        let mut demo = Demo {
            run: demo_run(seed, 0),
            fx: Fx::new(),
            clock: 0.0,
            seed,
            round: 0,
        };
        demo.advance(OPENING);
        demo
    }

    pub fn run(&self) -> &Run {
        &self.run
    }

    /// Plays the demo forward by `seconds`, for the screenshot scenes.
    pub fn advance(&mut self, seconds: f32) {
        let mut left = seconds;
        while left > 0.0 {
            let step = left.min(DT);
            self.update(step);
            left -= step;
        }
    }

    /// Plays on until a lively beat (a crowd near the robot, weapons firing,
    /// the gauge warm), at most `seconds` — for the title screenshot.
    pub fn until_lively(&mut self, seconds: f32) {
        let mut left = seconds;
        while left > 0.0 {
            self.update(DT);
            left -= DT;
            let run = &self.run;
            let near = run
                .enemies
                .iter()
                .filter(|enemy| {
                    !enemy.dead && (enemy.x - run.player.x).hypot(enemy.y - run.player.y) < 230.0
                })
                .count();
            let heat = run.player.heat.value;
            if run.enemies.len() >= 8 && near >= 5 && (30.0..=92.0).contains(&heat) && run.elapsed > 4.0 {
                break;
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.fx.update(dt);
        self.clock += dt;
        // Never chase a stalled frame with a burst of steps.
        if self.clock > DT * 3.0 {
            self.clock = DT * 3.0;
        }
        while self.clock >= DT {
            self.clock -= DT;
            self.step();
        }
    }

    fn step(&mut self) {
        let input = self.steer();
        let events = self.run.step(input);
        let at = (self.run.player.x, self.run.player.y);
        for event in &events {
            self.fx.on_event(event, at.0, at.1);
        }
        if self.run.state != RunState::Running || self.run.elapsed > LOOP_TIME {
            self.restart();
        }
    }

    fn restart(&mut self) {
        self.round = self.round.wrapping_add(1);
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.round as u64);
        self.run = demo_run(self.seed, self.round);
        self.fx = Fx::new();
        self.clock = 0.0;
    }

    /// A simple dodging autopilot: slide away from the nearest slag and from
    /// lava, drift back toward the middle and vent when the gauge is hot and
    /// something is close.
    fn steer(&self) -> WaveInput {
        let run = &self.run;
        let (px, py) = (run.player.x, run.player.y);
        let (mut mx, mut my) = (0.0f32, 0.0f32);
        let mut nearest = f32::MAX;
        for enemy in &run.enemies {
            if enemy.dead {
                continue;
            }
            let (dx, dy) = (px - enemy.x, py - enemy.y);
            let d = dx.hypot(dy).max(1.0);
            nearest = nearest.min(d);
            if d < 215.0 {
                let push = (215.0 - d) / 215.0;
                mx += dx / d * push;
                my += dy / d * push;
            }
        }
        for hazard in &run.hazards {
            if hazard.kind != HazardKind::Lava {
                continue;
            }
            let (dx, dy) = (px - hazard.x, py - hazard.y);
            let d = dx.hypot(dy).max(1.0);
            let reach = hazard.r + 38.0;
            if d < reach {
                let push = (reach - d) / reach;
                mx += dx / d * push * 1.6;
                my += dy / d * push * 1.6;
            }
        }
        // Stay near the middle of the arena so the camera has room to show the crowd.
        mx += (ARENA_W / 2.0 - px) / ARENA_W * 1.3;
        my += (ARENA_H / 2.0 - py) / ARENA_H * 1.3;
        // A slow orbit keeps the robot walking when the floor is clear.
        let t = run.elapsed;
        mx += (t * 0.55).cos() * 0.35;
        my += (t * 0.55).sin() * 0.35;
        let len = mx.hypot(my);
        if len > 1.0 {
            mx /= len;
            my /= len;
        }
        let heat = run.player.heat.value;
        let vent = run.player.heat.can_vent()
            && (heat >= 62.0 || (heat >= 30.0 && nearest < 72.0));
        WaveInput {
            move_x: mx,
            move_y: my,
            vent,
        }
    }
}

/// A sturdy demo loadout: a melee slam, rivets, a welding beam, a flame jet,
/// an ice lance and spinning saws — one of each weapon effect.
fn demo_run(seed: u64, round: u32) -> Run {
    let mut build = Build::default();
    for stat in [
        Stat::MaxHp,
        Stat::MaxHp,
        Stat::Armor,
        Stat::Damage,
        Stat::AttackSpeed,
        Stat::Cooling,
    ] {
        build.add(stat, 6);
    }
    let weapons: Vec<WeaponInst> = [
        WeaponId::Hammer,
        WeaponId::Rivet,
        WeaponId::Torch,
        WeaponId::Flamer,
        WeaponId::Cryo,
        WeaponId::Saw,
    ]
    .into_iter()
    .map(|id| WeaponInst::new(id, 2))
    .collect();
    let carry = Carry {
        hp: build.max_hp(Character::Apprentice.def().hp),
        materials: 0,
        build,
        weapons,
        items: Vec::new(),
        danger: 0,
    };
    let wave = DEMO_WAVES[(round as usize) % DEMO_WAVES.len()];
    Run::new(seed, wave, Character::Apprentice, carry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_demo_plays_itself_and_loops_onto_a_fresh_floor() {
        let mut demo = Demo::new(11);
        assert_eq!(demo.run().wave, DEMO_WAVES[0]);
        demo.advance(5.0);
        assert!(demo.run().elapsed > 5.0, "the demo clock runs");
        assert!(demo.run().kills > 0, "the autopilot melts something");
        // Play far past one loop: the demo must restart instead of stopping.
        demo.advance(40.0);
        assert!(demo.run().elapsed < LOOP_TIME + 1.0, "the demo restarted");
        assert_ne!(demo.run().wave, DEMO_WAVES[0], "the next round moves on");
    }
}
