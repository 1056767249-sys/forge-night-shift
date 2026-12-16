//! Every sound the game makes, synthesized when it starts. A device without
//! audio still plays: the sounds are simply never loaded.

use forge_core::{Event, WeaponId};
use raylib_sys::{self as ffi, Sound, Wave};
use std::ffi::c_void;

const RATE: u32 = 22_050;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Confirm,
    Back,
    Denied,
    Buy,
    Unlock,
    Shoot,
    Slam,
    Beam,
    Flame,
    Rail,
    Saw,
    Hit,
    Die,
    Hurt,
    Vent,
    Overheat,
    JamClear,
    Pickup,
    WaveStart,
    WaveClear,
    Victory,
    Defeat,
    Boss,
}

const ALL: [Sfx; 24] = [
    Sfx::Move,
    Sfx::Confirm,
    Sfx::Back,
    Sfx::Denied,
    Sfx::Buy,
    Sfx::Unlock,
    Sfx::Shoot,
    Sfx::Slam,
    Sfx::Beam,
    Sfx::Flame,
    Sfx::Rail,
    Sfx::Saw,
    Sfx::Hit,
    Sfx::Die,
    Sfx::Hurt,
    Sfx::Vent,
    Sfx::Overheat,
    Sfx::JamClear,
    Sfx::Pickup,
    Sfx::WaveStart,
    Sfx::WaveClear,
    Sfx::Victory,
    Sfx::Defeat,
    Sfx::Boss,
];

impl Sfx {
    /// Frames before the same sound may play again, so a crowd does not turn into noise.
    fn cooldown(self) -> u32 {
        match self {
            Sfx::Move | Sfx::Confirm | Sfx::Back => 2,
            Sfx::Hit | Sfx::Die | Sfx::Buy => 3,
            Sfx::Shoot | Sfx::Pickup => 4,
            Sfx::Beam | Sfx::Flame => 5,
            Sfx::Denied | Sfx::Slam | Sfx::Saw | Sfx::Unlock => 6,
            Sfx::Rail | Sfx::Hurt => 8,
            Sfx::Vent | Sfx::JamClear => 10,
            Sfx::Overheat => 20,
            Sfx::WaveStart | Sfx::WaveClear => 30,
            Sfx::Victory | Sfx::Defeat | Sfx::Boss => 60,
        }
    }
}

pub struct Audio {
    sounds: Vec<Sound>,
    cool: Vec<u32>,
}

impl Audio {
    pub fn new(enabled: bool) -> Audio {
        let mut sounds = Vec::new();
        if enabled {
            for sfx in ALL {
                let mut data = samples(sfx);
                let wave = Wave {
                    frameCount: data.len() as u32,
                    sampleRate: RATE,
                    sampleSize: 16,
                    channels: 1,
                    data: data.as_mut_ptr() as *mut c_void,
                };
                sounds.push(unsafe { ffi::LoadSoundFromWave(wave) });
            }
        }
        Audio {
            sounds,
            cool: vec![0; ALL.len()],
        }
    }

    pub fn play(&mut self, sfx: Sfx, volume: f32) {
        let index = sfx as usize;
        if self.sounds.is_empty() || self.cool[index] > 0 {
            return;
        }
        self.cool[index] = sfx.cooldown();
        let sound = self.sounds[index];
        unsafe {
            ffi::SetSoundVolume(sound, volume);
            ffi::PlaySound(sound);
        }
    }

    /// One frame passes.
    pub fn tick(&mut self) {
        for cool in self.cool.iter_mut() {
            *cool = cool.saturating_sub(1);
        }
    }
}

/// The sound an event makes, and how loud.
pub fn sfx_for(event: &Event) -> Option<(Sfx, f32)> {
    Some(match event {
        Event::Shoot(WeaponId::Rivet) => (Sfx::Shoot, 0.45),
        Event::Shoot(WeaponId::Torch) => (Sfx::Beam, 0.4),
        Event::Shoot(WeaponId::Flamer) => (Sfx::Flame, 0.4),
        Event::Shoot(WeaponId::Rail) => (Sfx::Rail, 0.7),
        Event::Shoot(WeaponId::Wrench) => (Sfx::Saw, 0.42),
        Event::Shoot(WeaponId::Nailgun) => (Sfx::Shoot, 0.42),
        Event::Shoot(WeaponId::Harpoon) => (Sfx::Rail, 0.55),
        Event::Shoot(WeaponId::Drill) => (Sfx::Saw, 0.34),
        Event::Shoot(WeaponId::SteamCannon) => (Sfx::Flame, 0.42),
        Event::Shoot(_) => (Sfx::Saw, 0.3),
        Event::Slam { .. } => (Sfx::Slam, 0.8),
        Event::Swing { .. } => (Sfx::Saw, 0.4),
        Event::Blast { radius, .. } => (Sfx::Slam, if *radius > 100.0 { 0.9 } else { 0.62 }),
        Event::Arc { .. } => (Sfx::Beam, 0.42),
        Event::Pulse { .. } => (Sfx::Saw, 0.36),
        Event::Beam { width, .. } => {
            if *width > 16.0 {
                (Sfx::Rail, 0.7)
            } else {
                (Sfx::Beam, 0.45)
            }
        }
        Event::Flame { .. } => (Sfx::Flame, 0.45),
        Event::Hit { crit, .. } => (Sfx::Hit, if *crit { 0.5 } else { 0.28 }),
        Event::EnemyDied { .. } => (Sfx::Die, 0.45),
        Event::PlayerHurt(_) => (Sfx::Hurt, 0.8),
        Event::Vent { .. } => (Sfx::Vent, 0.9),
        Event::Overheat => (Sfx::Overheat, 0.8),
        Event::JamCleared => (Sfx::JamClear, 0.5),
        Event::Pickup(_) => (Sfx::Pickup, 0.4),
        Event::BossPhase(_) => (Sfx::Boss, 0.9),
        Event::WaveStart(_) => (Sfx::WaveStart, 0.6),
        Event::WaveCleared(_) => (Sfx::WaveClear, 0.6),
        Event::Victory => (Sfx::Victory, 0.8),
        Event::Defeat => (Sfx::Defeat, 0.8),
        Event::Purchased | Event::Merged => (Sfx::Buy, 0.6),
        Event::Denied => (Sfx::Denied, 0.6),
        Event::StatPicked => (Sfx::Confirm, 0.6),
        Event::Unlock(_) => (Sfx::Unlock, 0.7),
        Event::EnemyShot { .. } => return None,
    })
}

// ---- Synthesis ---------------------------------------------------------

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

fn render(seconds: f32, mut sample: impl FnMut(f32, &mut Noise) -> f32) -> Vec<i16> {
    let count = (seconds * RATE as f32) as usize;
    let mut noise = Noise(0x2545_F491);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        out.push((sample(t, &mut noise).clamp(-1.0, 1.0) * 30_000.0) as i16);
    }
    out
}

/// How loud a sound still is at `t`: it falls from 1 to 0 over `seconds`.
fn env(t: f32, seconds: f32, power: f32) -> f32 {
    (1.0 - t / seconds).max(0.0).powf(power)
}

/// A sine whose pitch glides from `from` to `to` over `seconds`.
fn sweep(t: f32, from: f32, to: f32, seconds: f32) -> f32 {
    let phase = from * t + (to - from) * t * t / (2.0 * seconds);
    (phase * std::f32::consts::TAU).sin()
}

fn square(t: f32, from: f32, to: f32, seconds: f32) -> f32 {
    sweep(t, from, to, seconds).signum() * 0.6
}

/// The note of an arpeggio: one step every `step` seconds.
fn step_note(t: f32, notes: &[f32], step: f32) -> f32 {
    notes[((t / step) as usize).min(notes.len() - 1)]
}

fn samples(sfx: Sfx) -> Vec<i16> {
    match sfx {
        Sfx::Move => render(0.035, |t, _| sweep(t, 700.0, 620.0, 0.035) * env(t, 0.035, 2.0) * 0.35),
        Sfx::Confirm => render(0.10, |t, _| sweep(t, 620.0, 980.0, 0.10) * env(t, 0.10, 1.5) * 0.4),
        Sfx::Back => render(0.10, |t, _| sweep(t, 520.0, 320.0, 0.10) * env(t, 0.10, 1.5) * 0.4),
        Sfx::Denied => render(0.20, |t, _| square(t, 150.0, 130.0, 0.20) * env(t, 0.20, 1.0) * 0.4),
        Sfx::Buy => render(0.18, |t, _| {
            let f = if t < 0.07 { 880.0 } else { 1320.0 };
            sweep(t, f, f, 0.18) * env(t, 0.18, 1.2) * 0.4
        }),
        Sfx::Unlock => render(0.36, |t, _| {
            let f = step_note(t, &[660.0, 880.0, 1320.0], 0.12);
            sweep(t, f, f, 0.36) * env(t, 0.36, 1.0) * 0.4
        }),
        Sfx::Shoot => render(0.06, |t, n| {
            (square(t, 1300.0, 500.0, 0.06) * 0.25 + n.next() * 0.15) * env(t, 0.06, 2.0)
        }),
        Sfx::Slam => render(0.28, |t, n| {
            (sweep(t, 120.0, 45.0, 0.28) * 0.7 + n.next() * 0.35 * env(t, 0.10, 2.0)) * env(t, 0.28, 1.6)
        }),
        Sfx::Beam => render(0.07, |t, n| {
            (sweep(t, 1900.0, 1500.0, 0.07) * 0.18 + n.next() * 0.06) * env(t, 0.07, 1.5)
        }),
        Sfx::Flame => render(0.10, |t, n| n.next() * 0.22 * env(t, 0.10, 1.0)),
        Sfx::Rail => render(0.32, |t, n| {
            (sweep(t, 2200.0, 180.0, 0.32) * 0.45 + n.next() * 0.3 * env(t, 0.08, 2.0)) * env(t, 0.32, 1.8)
        }),
        Sfx::Saw => render(0.06, |t, n| {
            (square(t, 320.0, 360.0, 0.06) * 0.12 + n.next() * 0.05) * env(t, 0.06, 1.5)
        }),
        Sfx::Hit => render(0.04, |t, n| n.next() * 0.18 * env(t, 0.04, 2.0)),
        Sfx::Die => render(0.14, |t, n| {
            (sweep(t, 340.0, 110.0, 0.14) * 0.3 + n.next() * 0.25) * env(t, 0.14, 1.6)
        }),
        Sfx::Hurt => render(0.22, |t, n| {
            (square(t, 230.0, 90.0, 0.22) * 0.35 + n.next() * 0.25) * env(t, 0.22, 1.4)
        }),
        Sfx::Vent => render(0.55, |t, n| {
            n.next() * 0.45 * env(t, 0.55, 1.2) + sweep(t, 90.0, 35.0, 0.55) * 0.5 * env(t, 0.30, 2.0)
        }),
        Sfx::Overheat => render(0.45, |t, _| {
            let f = if (t * 9.0) as i32 % 2 == 0 { 880.0 } else { 620.0 };
            square(t, f, f, 0.45) * 0.35 * env(t, 0.45, 0.6)
        }),
        Sfx::JamClear => render(0.16, |t, _| sweep(t, 420.0, 840.0, 0.16) * env(t, 0.16, 1.5) * 0.35),
        Sfx::Pickup => render(0.06, |t, _| sweep(t, 1300.0, 1900.0, 0.06) * env(t, 0.06, 1.5) * 0.25),
        Sfx::WaveStart => render(0.45, |t, _| {
            (sweep(t, 220.0, 220.0, 0.45) + sweep(t, 330.0, 330.0, 0.45)) * 0.22 * env(t, 0.45, 0.8)
        }),
        Sfx::WaveClear => render(0.36, |t, _| {
            let f = step_note(t, &[660.0, 880.0, 990.0], 0.12);
            sweep(t, f, f, 0.36) * env(t, 0.36, 1.0) * 0.35
        }),
        Sfx::Victory => render(0.9, |t, _| {
            let f = step_note(t, &[523.0, 659.0, 784.0, 1047.0], 0.2);
            sweep(t, f, f, 0.9) * env(t, 0.9, 0.8) * 0.35
        }),
        Sfx::Defeat => render(0.8, |t, _| {
            let f = step_note(t, &[330.0, 262.0, 196.0, 147.0], 0.2);
            sweep(t, f, f, 0.8) * env(t, 0.8, 0.8) * 0.35
        }),
        Sfx::Boss => render(0.7, |t, n| {
            (sweep(t, 70.0, 50.0, 0.7) * 0.5 + n.next() * 0.2) * env(t, 0.7, 1.0)
        }),
    }
}
