//! Every sound the game makes, synthesized when it starts. A device without
//! audio still plays: the sounds are simply never loaded.
//!
//! Besides the one-shot effects there is a looping workshop tune (see
//! `music_samples`) streamed through one `AudioStream`, fed a chunk at a time
//! from `Audio::tick` and nudged in volume and pitch by the mood of the game.

use forge_core::{Event, Game, Phase, WeaponId};
use raylib_sys::{self as ffi, Sound, Wave};
use std::ffi::c_void;

const RATE: u32 = 22_050;
/// Frames handed to the music stream at a time; matches the stream's buffer size.
const MUSIC_CHUNK: usize = 2048;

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

struct Music {
    stream: ffi::AudioStream,
    data: Vec<i16>,
    pos: usize,
}

pub struct Audio {
    sounds: Vec<Sound>,
    cool: Vec<u32>,
    music: Option<Music>,
    music_volume: f32,
    music_pitch: f32,
}

impl Audio {
    pub fn new(enabled: bool) -> Audio {
        let mut sounds = Vec::new();
        let mut music = None;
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
            let data = music_samples();
            unsafe {
                ffi::SetAudioStreamBufferSizeDefault(MUSIC_CHUNK as i32);
                let stream = ffi::LoadAudioStream(RATE, 16, 1);
                if ffi::IsAudioStreamValid(stream) {
                    ffi::SetAudioStreamVolume(stream, 0.0);
                    ffi::PlayAudioStream(stream);
                    music = Some(Music { stream, data, pos: 0 });
                }
            }
        }
        let mut audio = Audio {
            sounds,
            cool: vec![0; ALL.len()],
            music,
            music_volume: 0.0,
            music_pitch: 1.0,
        };
        audio.pump();
        audio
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

    /// One frame passes: effects cool down, the tune eases towards the mood of
    /// the moment and its stream is topped up.
    pub fn tick(&mut self, dt: f32, game: &Game) {
        for cool in self.cool.iter_mut() {
            *cool = cool.saturating_sub(1);
        }
        let Some(stream) = self.music.as_ref().map(|music| music.stream) else {
            return;
        };
        let (target_volume, target_pitch) = music_mood(game);
        let follow = 1.0 - (-dt * 3.0).exp();
        let volume = self.music_volume + (target_volume - self.music_volume) * follow;
        let pitch = self.music_pitch + (target_pitch - self.music_pitch) * follow;
        // Only touch the mixer when the value actually moves, so a settled
        // mood costs nothing.
        if (volume - self.music_volume).abs() > 0.0015 || (pitch - self.music_pitch).abs() > 0.0008
        {
            self.music_volume = volume;
            self.music_pitch = pitch;
            unsafe {
                ffi::SetAudioStreamVolume(stream, self.music_volume);
                ffi::SetAudioStreamPitch(stream, self.music_pitch);
            }
        }
        self.pump();
    }

    /// Feeds the stream every sub-buffer the mixer has finished with.
    fn pump(&mut self) {
        let Some(music) = self.music.as_mut() else {
            return;
        };
        let mut chunk = [0i16; MUSIC_CHUNK];
        for _ in 0..2 {
            if !unsafe { ffi::IsAudioStreamProcessed(music.stream) } {
                break;
            }
            let len = music.data.len();
            for slot in chunk.iter_mut() {
                *slot = music.data[music.pos];
                music.pos += 1;
                if music.pos == len {
                    music.pos = 0;
                }
            }
            unsafe {
                ffi::UpdateAudioStream(
                    music.stream,
                    chunk.as_ptr() as *const c_void,
                    MUSIC_CHUNK as i32,
                );
            }
        }
    }

    /// Frees the music stream; call before closing the audio device.
    pub fn shutdown(&mut self) {
        if let Some(music) = self.music.take() {
            unsafe {
                ffi::StopAudioStream(music.stream);
                ffi::UnloadAudioStream(music.stream);
            }
        }
    }
}

/// How loud and how high the workshop tune should sit right now.
fn music_mood(game: &Game) -> (f32, f32) {
    if game.paused {
        return (0.10, 0.78);
    }
    match game.phase {
        Phase::Wave => {
            let boss = game.run.as_ref().is_some_and(|run| run.def.boss);
            if boss {
                (0.52, 1.07)
            } else {
                (0.45, 1.0)
            }
        }
        Phase::Results => (0.40, 0.95),
        _ => (0.32, 0.97),
    }
}

/// The sound an event makes, and how loud.
pub fn sfx_for(event: &Event) -> Option<(Sfx, f32)> {
    Some(match event {
        Event::Shoot { weapon: WeaponId::Rivet, .. } => (Sfx::Shoot, 0.45),
        Event::Shoot { weapon: WeaponId::Torch, .. } => (Sfx::Beam, 0.4),
        Event::Shoot { weapon: WeaponId::Flamer, .. } => (Sfx::Flame, 0.4),
        Event::Shoot { weapon: WeaponId::Rail, .. } => (Sfx::Rail, 0.7),
        Event::Shoot { weapon: WeaponId::Wrench, .. } => (Sfx::Saw, 0.42),
        Event::Shoot { weapon: WeaponId::Nailgun, .. } => (Sfx::Shoot, 0.42),
        Event::Shoot { weapon: WeaponId::Harpoon, .. } => (Sfx::Rail, 0.55),
        Event::Shoot { weapon: WeaponId::Drill, .. } => (Sfx::Saw, 0.34),
        Event::Shoot { weapon: WeaponId::SteamCannon, .. } => (Sfx::Flame, 0.42),
        Event::Shoot { .. } => (Sfx::Saw, 0.3),
        Event::Slam { .. } => (Sfx::Slam, 0.8),
        Event::Swing { .. } => (Sfx::Saw, 0.4),
        Event::Blast { radius, .. } => (Sfx::Slam, if *radius > 100.0 { 0.9 } else { 0.62 }),
        Event::Arc { .. } => (Sfx::Beam, 0.42),
        Event::ArcCrit { .. } => (Sfx::Beam, 0.36),
        Event::Healed { .. } => (Sfx::Pickup, 0.55),
        Event::ItemFound { .. } => (Sfx::Unlock, 0.55),
        Event::Sold(_) => (Sfx::Buy, 0.5),
        Event::Replaced => (Sfx::Confirm, 0.55),
        Event::LockToggled => (Sfx::Confirm, 0.4),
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
        Event::Leech { .. } => (Sfx::Pickup, 0.45),
        Event::Dodged { .. } => (Sfx::Back, 0.35),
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
        Event::EnemyShot { .. } | Event::Impact { .. } => return None,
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

// ---- The workshop tune ---------------------------------------------------

/// Beats per minute of the looping background tune.
const MUSIC_BPM: f32 = 140.0;
/// Bars of four beats in one loop (32 bars, a little under a minute).
const MUSIC_BARS: usize = 32;

#[derive(Clone, Copy)]
enum Chord {
    C,
    Am,
    F,
    G,
}

impl Chord {
    /// Bass root: low enough to thump, high enough for the handheld speaker.
    fn bass(self) -> f32 {
        match self {
            Chord::C => 48.0,
            Chord::Am => 45.0,
            Chord::F => 41.0,
            Chord::G => 43.0,
        }
    }

    /// Six ascending arpeggio tones for the toy bells.
    fn arp(self) -> [f32; 6] {
        match self {
            Chord::C => [72.0, 76.0, 79.0, 84.0, 88.0, 91.0],
            Chord::Am => [69.0, 72.0, 76.0, 81.0, 84.0, 88.0],
            Chord::F => [72.0, 77.0, 81.0, 84.0, 89.0, 93.0],
            Chord::G => [71.0, 74.0, 79.0, 83.0, 86.0, 91.0],
        }
    }

    /// Three close chord tones for the off-beat toy organ.
    fn stab(self) -> [f32; 3] {
        match self {
            Chord::C => [60.0, 64.0, 67.0],
            Chord::Am => [57.0, 60.0, 64.0],
            Chord::F => [60.0, 65.0, 69.0],
            Chord::G => [59.0, 62.0, 67.0],
        }
    }
}

/// One chord a bar: A, A', B, A''.
const PROGRESSION: [Chord; MUSIC_BARS] = [
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
    Chord::C,
    Chord::Am,
    Chord::F,
    Chord::G,
];

/// Melody slots: eight eighth-notes a bar, each an index into the chord's
/// arpeggio, or -1 for a breath.
const MEL_A: [i8; 8] = [0, 1, 2, -1, 1, 2, 3, -1];
const MEL_A2: [i8; 8] = [2, 1, 0, -1, 1, 2, 3, 4];
const MEL_B: [i8; 8] = [0, 2, 1, 2, 3, -1, 4, 3];
const MEL_A3: [i8; 8] = [3, 2, 1, 0, 1, -1, 2, 1];

/// Bass steps a bar: (beat offset, semitones above the root, gain).
const BASS_A: [(f32, f32, f32); 6] = [
    (0.0, 0.0, 1.0),
    (0.5, 0.0, 0.55),
    (1.5, 7.0, 0.8),
    (2.0, 0.0, 0.95),
    (2.5, 12.0, 0.6),
    (3.5, 7.0, 0.75),
];
const BASS_B: [(f32, f32, f32); 7] = [
    (0.0, 0.0, 1.0),
    (0.5, 0.0, 0.55),
    (1.5, 7.0, 0.8),
    (2.0, 0.0, 0.95),
    (2.75, 12.0, 0.6),
    (3.25, 7.0, 0.6),
    (3.5, 0.0, 0.7),
];

/// Off-beat hammer clanks, in beats. The middle sections add a ratchet-tat.
const CLANK_A: [f32; 2] = [0.5, 2.5];
const CLANK_B: [f32; 4] = [0.5, 1.5, 2.5, 3.5];

const BASS_GAIN: f32 = 0.42;
const STAB_GAIN: f32 = 0.085;
const MEL_GAIN: f32 = 0.20;
const KICK_GAIN: f32 = 0.62;
const SNAP_GAIN: f32 = 0.30;
const HAT_GAIN: f32 = 0.26;
const CLANK_GAIN: f32 = 0.34;
const TICK_GAIN: f32 = 0.14;
const WHISTLE_GAIN: f32 = 0.20;

fn midi_hz(note: f32) -> f32 {
    440.0 * 2.0f32.powf((note - 69.0) / 12.0)
}

/// Mixes one voice into `buf` at `start` seconds, wrapping past the end so the
/// loop repeats without a seam. `voice` gets the time since the note began.
fn add_voice(
    buf: &mut [f32],
    rate: f32,
    start: f32,
    dur: f32,
    gain: f32,
    mut voice: impl FnMut(f32) -> f32,
) {
    let len = buf.len() as isize;
    let first = (start * rate).round() as isize;
    let frames = (dur * rate).round() as usize;
    for i in 0..frames {
        let at = (first + i as isize).rem_euclid(len) as usize;
        buf[at] += voice(i as f32 / rate) * gain;
    }
}

/// Round, bouncy bass: triangle plus a soft square for bite on small speakers.
fn bass_voice(t: f32, freq: f32, dur: f32) -> f32 {
    let w = std::f32::consts::TAU * freq * t;
    let tri = w.sin().asin() * (2.0 / std::f32::consts::PI);
    let round = (w.sin() * 4.0).tanh() * 0.5;
    let env =
        (1.0 - (-t / 0.006).exp()) * (-t / 0.15).exp() * ((dur - t) / 0.02).clamp(0.0, 1.0);
    (tri * 0.55 + w.sin() * 0.35 + round * 0.2) * env
}

/// Short off-beat chord stab, like a toy organ.
fn stab_voice(t: f32, freq: f32, dur: f32) -> f32 {
    let w = std::f32::consts::TAU * freq * t;
    let body = (w.sin() * 3.0).tanh() * 0.55 + (2.0 * w).sin() * 0.15 + w.sin() * 0.25;
    let env =
        (1.0 - (-t / 0.004).exp()) * (-t / 0.08).exp() * ((dur - t) / 0.02).clamp(0.0, 1.0);
    body * env
}

/// Toy bell / glockenspiel: a sine with quickly fading upper tines.
fn bell_voice(t: f32, freq: f32, dur: f32) -> f32 {
    let w = std::f32::consts::TAU * freq * t;
    let tine = w.sin()
        + (2.0 * w).sin() * 0.30 * (-t / 0.06).exp()
        + (3.0 * w).sin() * 0.12 * (-t / 0.03).exp();
    let env =
        (1.0 - (-t / 0.003).exp()) * (-t / 0.16).exp() * ((dur - t) / 0.02).clamp(0.0, 1.0);
    tine * env
}

/// A bouncy kick drum: a sine sliding from 156 Hz down to 46 Hz.
fn kick_voice(t: f32) -> f32 {
    let slide = 3.85 * (1.0 - (-t / 0.035).exp());
    let phase = std::f32::consts::TAU * (46.0 * t + slide);
    let env = (1.0 - (-t / 0.002).exp()) * (-t / 0.11).exp();
    (phase.sin() * 0.9 + (phase * 2.0).sin() * 0.12) * env
}

/// A hammer meeting an anvil: inharmonic ring, a metal tick and a soft thud.
fn clank_voice(t: f32, noise: &mut Noise) -> f32 {
    let mut ring = 0.0;
    for (freq, amp, tau) in [
        (760.0, 0.55, 0.075),
        (1190.0, 0.30, 0.050),
        (1890.0, 0.20, 0.030),
        (2710.0, 0.12, 0.018),
    ] {
        ring += (std::f32::consts::TAU * freq * t).sin() * amp * (-t / tau).exp();
    }
    let tick = noise.next() * 0.5 * (-t / 0.006).exp();
    let thud =
        (std::f32::consts::TAU * (170.0 - 300.0 * t).max(60.0) * t).sin() * 0.35 * (-t / 0.03).exp();
    (ring * 0.55 + tick + thud) * (1.0 - (-t / 0.0015).exp())
}

/// A bright hand-clap / rim click on two and four.
fn snap_voice(t: f32, noise: &mut Noise) -> f32 {
    let hiss = noise.next() * 0.62 * (-t / 0.05).exp();
    let body = (std::f32::consts::TAU * 205.0 * t).sin() * 0.45 * (-t / 0.04).exp();
    let rim = (std::f32::consts::TAU * 1150.0 * t).sin() * 0.20 * (-t / 0.012).exp();
    (hiss + body + rim) * (1.0 - (-t / 0.001).exp())
}

/// Steam hiss: noise thinned by a one-zero high-pass filter.
struct Hiss {
    noise: Noise,
    last: f32,
}

impl Hiss {
    fn next(&mut self, t: f32, tau: f32) -> f32 {
        let sample = self.noise.next();
        let thin = sample - self.last;
        self.last = sample;
        thin * 0.5 * (1.0 - (-t / 0.001).exp()) * (-t / tau).exp()
    }
}

/// A tiny ratchet click.
fn tick_voice(t: f32, noise: &mut Noise) -> f32 {
    let pong = (std::f32::consts::TAU * 2650.0 * t).sin() * 0.5 * (-t / 0.012).exp();
    let clack = noise.next() * 0.35 * (-t / 0.004).exp();
    (pong + clack) * (1.0 - (-t / 0.0008).exp())
}

/// The shift whistle: a breathy, slightly rising two-tone toot.
fn whistle_voice(t: f32, dur: f32, freq: f32, noise: &mut Noise) -> f32 {
    let bend = 1.0 + 0.05 * (t / dur);
    let w = std::f32::consts::TAU * freq * bend * t;
    let tone = w.sin() * 0.7 + (2.0 * w).sin() * 0.22 + (3.0 * w).sin() * 0.08;
    let breath = noise.next() * 0.10;
    let env = (t / 0.012).clamp(0.0, 1.0) * ((dur - t) / 0.035).clamp(0.0, 1.0);
    (tone * 0.5 + breath) * env
}

/// One loop of the background tune: a bouncy toy-factory band of round bass,
/// off-beat organ stabs, a bell arpeggio, hammer clanks, steam-hiss hats and a
/// shift whistle, synthesized into 22 kHz mono samples.
fn music_samples() -> Vec<i16> {
    let rate = RATE as f32;
    let beat = 60.0 / MUSIC_BPM;
    let bar = beat * 4.0;
    let total = (bar * MUSIC_BARS as f32 * rate).round() as usize;
    let mut mix = vec![0.0f32; total];
    let mut noise = Noise(0x51A7_0B0B);
    let mut hiss = Hiss {
        noise: Noise(0x9E37_79B9),
        last: 0.0,
    };

    for (bar_i, &chord) in PROGRESSION.iter().enumerate() {
        let section = bar_i / 8;
        let t0 = bar_i as f32 * bar;

        // Round bouncy bass.
        let bass_line: &[(f32, f32, f32)] = if section == 2 { &BASS_B } else { &BASS_A };
        for &(offset, semis, gain) in bass_line {
            let freq = midi_hz(chord.bass() + semis);
            let dur = beat * 0.44;
            let start = t0 + offset * beat;
            let level = BASS_GAIN * gain;
            add_voice(&mut mix, rate, start, dur, level, |t| {
                bass_voice(t, freq, dur)
            });
        }

        // Off-beat chord stabs, like a toy organ.
        let stab = chord.stab();
        for k in 0..4 {
            let start = t0 + (k as f32 + 0.5) * beat;
            let dur = beat * 0.30;
            for (i, &note) in stab.iter().enumerate() {
                let freq = midi_hz(note);
                let level = STAB_GAIN * [1.0, 0.82, 0.9][i];
                add_voice(&mut mix, rate, start, dur, level, |t| {
                    stab_voice(t, freq, dur)
                });
            }
        }

        // Bell arpeggio melody.
        let melody: &[i8; 8] = match section {
            0 => &MEL_A,
            1 => &MEL_A2,
            2 => &MEL_B,
            _ => &MEL_A3,
        };
        for (slot, &index) in melody.iter().enumerate() {
            if index < 0 {
                continue;
            }
            let freq = midi_hz(chord.arp()[index as usize]);
            let start = t0 + slot as f32 * 0.5 * beat;
            let dur = if slot == 7 { 0.30 } else { 0.24 };
            let level = MEL_GAIN * [1.0, 0.82, 0.9, 0.8][slot % 4];
            add_voice(&mut mix, rate, start, dur, level, |t| {
                bell_voice(t, freq, dur)
            });
        }

        // Kick: two on the floor, with a pickup before the next bar.
        let kicks: &[f32] = match section {
            0 => &[0.0, 2.0],
            1 | 3 => &[0.0, 2.0, 3.5],
            _ => &[0.0, 1.5, 3.5],
        };
        for &offset in kicks {
            let start = t0 + offset * beat;
            add_voice(&mut mix, rate, start, 0.24, KICK_GAIN, kick_voice);
        }

        // Snaps on two and four.
        for offset in [1.0f32, 3.0] {
            let start = t0 + offset * beat;
            add_voice(&mut mix, rate, start, 0.18, SNAP_GAIN, |t| {
                snap_voice(t, &mut noise)
            });
        }

        // Steam-hiss hats on the eighths, doubling to sixteenths when loud.
        for slot in 0..8 {
            let offset = slot as f32 * 0.5;
            let open = slot == 7 && section != 0;
            let tau = if open { 0.11 } else { 0.028 };
            let dur = if open { 0.26 } else { 0.07 };
            let level = HAT_GAIN * if slot % 2 == 0 { 0.95 } else { 0.62 };
            let start = t0 + offset * beat;
            add_voice(&mut mix, rate, start, dur, level, |t| hiss.next(t, tau));
            if section >= 2 {
                let start = t0 + (offset + 0.25) * beat;
                add_voice(&mut mix, rate, start, 0.05, level * 0.45, |t| {
                    hiss.next(t, 0.02)
                });
            }
        }

        // Hammer clanks on the anvil: the workshop's signature.
        let clanks: &[f32] = if section < 2 { &CLANK_A } else { &CLANK_B };
        for &offset in clanks {
            let start = t0 + offset * beat;
            add_voice(&mut mix, rate, start, 0.20, CLANK_GAIN, |t| {
                clank_voice(t, &mut noise)
            });
        }
        if section == 1 && bar_i % 2 == 1 {
            let start = t0 + 3.75 * beat;
            add_voice(&mut mix, rate, start, 0.16, CLANK_GAIN * 0.7, |t| {
                clank_voice(t, &mut noise)
            });
        }

        // Little ratchet ticks once the tune gets going.
        if section >= 1 {
            let ticks: &[f32] = if section == 2 { &[1.75, 3.75] } else { &[1.75] };
            for &offset in ticks {
                let start = t0 + offset * beat;
                add_voice(&mut mix, rate, start, 0.05, TICK_GAIN, |t| {
                    tick_voice(t, &mut noise)
                });
            }
        }
    }

    // Shift whistle: two toots closing the first and third sections.
    for &bar_i in &[7usize, 23] {
        let t0 = bar_i as f32 * bar;
        for &(offset, beats) in &[(3.0f32, 0.22f32), (3.3, 0.62)] {
            let dur = beats * beat;
            let start = t0 + offset * beat;
            add_voice(&mut mix, rate, start, dur, WHISTLE_GAIN, |t| {
                whistle_voice(t, dur, 880.0, &mut noise)
            });
        }
    }

    // Normalise to a comfortable peak and quantise.
    let peak = mix
        .iter()
        .fold(0.0f32, |top, sample| top.max(sample.abs()));
    let scale = if peak > 0.0 { 0.82 / peak } else { 0.0 };
    mix.iter()
        .map(|sample| (sample * scale * 32_767.0).clamp(-32_767.0, 32_767.0) as i16)
        .collect()
}

/// Writes the looped tune as a 16-bit mono WAV file, for checking the mix offline.
pub fn write_music_wav(path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    let data = music_samples();
    let bytes = data.len() as u32 * 2;
    let mut file = std::fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 2).to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for sample in data {
        file.write_all(&sample.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(part: &[i16]) -> f32 {
        let sum: f32 = part
            .iter()
            .map(|&s| (s as f32 / 32_767.0).powi(2))
            .sum();
        (sum / part.len() as f32).sqrt()
    }

    #[test]
    fn the_tune_is_a_full_loop_with_sound_in_every_section() {
        let data = music_samples();
        let beat = 60.0 / MUSIC_BPM;
        let expected = (beat * 4.0 * MUSIC_BARS as f32 * RATE as f32).round() as usize;
        assert_eq!(data.len(), expected);
        // Every quarter of the loop carries real level.
        let quarter = data.len() / 4;
        for (i, part) in data.chunks(quarter).enumerate() {
            let level = rms(part);
            assert!(level > 0.05, "quarter {i} is too quiet: rms {level}");
        }
        let peak = data.iter().map(|&s| s.abs() as i32).max().unwrap();
        assert!((20_000..=32_767).contains(&peak), "peak {peak}");
        // The overall level leaves room for sound effects on top.
        let overall = rms(&data);
        assert!(overall > 0.08 && overall < 0.30, "overall rms {overall}");
    }

    #[test]
    fn the_loop_has_no_seam() {
        let data = music_samples();
        let peak = data.iter().map(|&s| s.abs() as i32).max().unwrap() as f32;
        let seam = (data[0] as i32 - data[data.len() - 1] as i32).abs() as f32;
        assert!(seam < peak * 0.25, "seam step {seam} of peak {peak}");
    }
}
