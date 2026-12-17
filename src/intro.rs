//! The opening cinematic: four painted panels sliding past like a strip of
//! film, telling how the night shift begins.
//!
//! 1. Night falls over the foundry and the robot walks up to the gate.
//! 2. Inside, the robot crosses the workshop floor past the conveyor.
//! 3. The furnace door cracks, bursts, and slag pours out.
//! 4. The robot takes its stand and the title lands.
//!
//! The intro never touches the rules. The first wave waits frozen behind it
//! until the strip runs out or the player presses confirm, back or pause.

use crate::gfx::{self, fade, mix, rgb, Align, View, H, W};
use crate::sprites;
use crate::weapon_art;
use forge_core::content::{Character, EnemyKind};
use forge_core::game::Game;
use forge_core::text::{tr, Key, Lang};
use raylib_sys as ffi;
use std::f32::consts::TAU;

/// Seconds the whole intro runs.
pub const DURATION: f32 = 14.0;
/// Seconds one panel takes to slide away to the next.
const SLIDE: f32 = 0.5;
/// Where each panel begins on the strip; the last entry is the end.
const CUTS: [f32; 5] = [0.0, 3.4, 6.8, 10.6, DURATION];
/// Seconds from the start of the third panel until the furnace bursts.
const BREACH: f32 = 1.55;
/// Height of the cinema bars in canvas pixels.
const BAR: f32 = 32.0;

const INK: u32 = 0x1A0E08;
const DIM: u32 = 0xA79B90;
const HOT: u32 = 0xE0662A;
const FLAME: u32 = 0xFF8A3C;
const GOLD: u32 = 0xFFD166;
const STEAM: u32 = 0xBFE6FF;
const WHITE: u32 = 0xFFFFFF;
const PANEL: u32 = 0x241D19;
const LINE: u32 = 0x4A3D34;

/// How far the intro has played.
pub struct Intro {
    time: f32,
}

impl Intro {
    pub fn new() -> Intro {
        Intro { time: 0.0 }
    }

    /// The intro frozen at `time`, for the Store captures.
    pub fn at(time: f32) -> Intro {
        Intro { time: time.clamp(0.0, DURATION) }
    }

    /// Advances the intro by `dt`. `skip` ends it at once. Returns true once
    /// the intro is over and the game should step again.
    pub fn update(&mut self, dt: f32, skip: bool) -> bool {
        if skip {
            self.time = DURATION;
            return true;
        }
        self.time = (self.time + dt).min(DURATION);
        self.time >= DURATION
    }
}

/// A small deterministic noise in 0..1.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

pub fn draw(game: &Game, intro: &Intro, view: View) {
    let t = intro.time;
    // Sets up the text atlases for this view; each panel opens its own camera.
    gfx::begin(view);
    gfx::end();

    let mut act = 0;
    while act + 1 < 4 && t >= CUTS[act + 1] {
        act += 1;
    }
    let p = if act + 1 < 4 {
        ((t - (CUTS[act + 1] - SLIDE / 2.0)) / SLIDE).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p > 0.0 {
        let ease = p * p * (3.0 - 2.0 * p);
        paint(game, act, t - CUTS[act], -ease * W, view);
        paint(game, act + 1, t - CUTS[act + 1], (1.0 - ease) * W, view);
    } else {
        paint(game, act, t - CUTS[act], 0.0, view);
    }

    // Overlays sit still while the panels slide.
    gfx::canvas(view);
    let lang = game.lang;

    // Cinema bars slide in for the first beat and away at the end.
    let bars = gfx::ease_out(t / 0.45)
        * (1.0 - gfx::ease_out((t - (DURATION - 0.55)) / 0.45).clamp(0.0, 1.0));
    let bar = BAR * bars.clamp(0.0, 1.0);
    if bar > 0.5 {
        gfx::rect(0.0, 0.0, W, bar, rgb(0x060505));
        gfx::rect(0.0, H - bar, W, bar, rgb(0x060505));
    }

    // The panel's caption fades in under the action and out before the cut.
    let start = CUTS[act] + 0.55;
    let end = CUTS[act + 1] - 0.45;
    if t > start && t < end {
        let a = ((t - start) / 0.35).clamp(0.0, 1.0) * ((end - t) / 0.35).clamp(0.0, 1.0);
        let key = [Key::IntroLine1, Key::IntroLine2, Key::IntroLine3, Key::IntroLine4][act];
        let line = tr(lang, key);
        let mut size = 15.0;
        while size > 11.0 && gfx::measure(line, size) > W - 100.0 {
            size -= 1.0;
        }
        // The caption lives in the bottom bar, like a subtitle.
        gfx::text_outlined(line, W / 2.0, H - BAR + 6.0, size, fade(rgb(0xFFF3E4), a), fade(rgb(INK), a), 2.0, Align::Center);
    }

    // How to leave early, tucked into the top bar.
    let hint = ((t - 0.6) / 0.4).clamp(0.0, 1.0) * ((DURATION - 0.8 - t) / 0.4).clamp(0.0, 1.0);
    if hint > 0.0 {
        gfx::text(tr(lang, Key::IntroSkip), W - 16.0, 8.0, 13.0, fade(rgb(0xE6DACF), 0.9 * hint), Align::Right);
    }

    // The furnace burst whites out the panel for a heartbeat.
    let burst = t - (CUTS[2] + BREACH);
    if burst >= 0.0 && burst < 0.55 {
        let k = 1.0 - burst / 0.55;
        gfx::rect(0.0, 0.0, W, H, fade(rgb(0xFFEBCB), k * k * 0.95));
    }

    // Fade up from black and back down into the first wave.
    let black = (1.0 - (t / 0.55).clamp(0.0, 1.0))
        .max(((t - (DURATION - 0.7)) / 0.7).clamp(0.0, 1.0));
    if black > 0.0 {
        gfx::rect(0.0, 0.0, W, H, fade(rgb(0x050404), black));
    }
    gfx::end();
}

/// Draws one panel in its own camera, shifted `dx` canvas pixels sideways.
fn paint(game: &Game, act: usize, local: f32, dx: f32, view: View) {
    let local = local.max(0.0);
    let (sx, sy) = if act == 2 { breach_shake(local) } else { (0.0, 0.0) };
    unsafe { ffi::BeginMode2D(view.camera((dx + sx, sy))) };
    match act {
        0 => act_night(game, local),
        1 => act_floor(game, local),
        2 => act_breach(game, local),
        _ => act_title(game, local),
    }
    gfx::end();
}

/// The small chapter label in a panel's top-left corner.
fn chapter(lang: Lang, key: Key) {
    gfx::line(48.0, 50.0, 66.0, 50.0, 2.0, fade(rgb(GOLD), 0.8));
    gfx::text(tr(lang, key), 74.0, 41.0, 12.5, fade(rgb(GOLD), 0.92), Align::Left);
}

// ---- Panel one: nightfall over the foundry -----------------------------

fn act_night(game: &Game, t: f32) {
    let lang = game.lang;
    gfx::grad_v(0.0, 0.0, W, H, rgb(0x070C1E), rgb(0x3C1C2C));

    // Stars.
    for i in 0..48u32 {
        let x = hash(i * 3 + 1) * W;
        let y = hash(i * 3 + 2) * 230.0;
        let speed = 1.0 + hash(i * 7 + 5) * 2.2;
        let a = 0.35 + 0.4 * (t * speed + hash(i + 11) * TAU).sin();
        gfx::circle(x, y, 0.8 + hash(i * 5 + 3) * 1.1, fade(rgb(0xD9E4FF), a.clamp(0.08, 0.9)));
    }

    // Moon.
    gfx::additive(|| {
        gfx::glow(522.0, 82.0, 112.0, fade(rgb(0xFFE6B0), 0.26));
    });
    gfx::circle(522.0, 82.0, 24.0, rgb(0xF7EACB));
    gfx::circle(531.0, 75.0, 4.5, rgb(0xE8D7B0));
    gfx::circle(514.0, 91.0, 3.2, rgb(0xE8D7B0));
    gfx::circle(518.0, 72.0, 2.2, rgb(0xE8D7B0));

    // Warm haze along the horizon, then the stacks and their smoke.
    gfx::additive(|| {
        gfx::glow(330.0, 300.0, 310.0, fade(rgb(0xFF7A2F), 0.20));
    });
    let stacks = [(116.0f32, 118.0f32, 26.0f32), (170.0, 160.0, 20.0), (488.0, 134.0, 22.0)];
    for (ci, &(cx, top, cw)) in stacks.iter().enumerate() {
        for k in 0..7u32 {
            let phase = (t * 0.30 + ci as f32 * 0.21 + k as f32 / 7.0) % 1.0;
            let sx = cx + cw * 0.55 + phase * 54.0 + (phase * 5.0 + ci as f32 * 1.7).sin() * 7.0;
            let sy = top - 6.0 - phase * 84.0;
            let r = 6.0 + phase * 17.0;
            gfx::circle(sx, sy, r, fade(rgb(0x40365A), 0.40 * (1.0 - phase)));
        }
        gfx::rect(cx, top, cw, 260.0 - top, rgb(0x120F1C));
        gfx::rect(cx - 3.0, top - 5.0, cw + 6.0, 8.0, rgb(0x1B1728));
        gfx::rect(cx, top + 26.0, cw, 5.0, rgb(0x2A2033));
    }

    // Sawtooth roof and the hall beneath it.
    let wall = rgb(0x14111F);
    for i in 0..6u32 {
        let x0 = 96.0 + i as f32 * 74.0;
        gfx::line(x0, 252.0, x0 + 40.0, 230.0, 9.0, wall);
        gfx::line(x0 + 40.0, 231.0, x0 + 40.0, 252.0, 7.0, wall);
    }
    gfx::rect(94.0, 250.0, 452.0, 162.0, wall);
    gfx::rect(94.0, 250.0, 452.0, 6.0, rgb(0x1D1930));

    // Windows: most are lit, a few have gone dark.
    for row in 0..2u32 {
        for col in 0..8u32 {
            let i = row * 8 + col;
            let x = 118.0 + col as f32 * 52.0;
            let y = 282.0 + row as f32 * 44.0;
            if hash(i * 13 + 7) > 0.32 {
                let flick = 0.82 + 0.18 * (t * (2.0 + hash(i) * 3.0) + hash(i + 3) * 6.0).sin();
                let c = fade(mix(rgb(0xFF9A3C), rgb(0xFFD27A), hash(i * 3 + 1)), flick);
                gfx::rrect(x, y, 38.0, 26.0, 3.0, c);
                gfx::additive(|| {
                    gfx::glow(x + 19.0, y + 13.0, 34.0, fade(rgb(0xFF9A3C), 0.20 * flick));
                });
                gfx::rect(x + 18.0, y, 2.0, 26.0, rgb(0x1A1420));
                gfx::rect(x, y + 12.0, 38.0, 2.0, rgb(0x1A1420));
            } else {
                gfx::rrect(x, y, 38.0, 26.0, 3.0, rgb(0x201A2E));
                gfx::rrect_lines(x, y, 38.0, 26.0, 3.0, 1.5, rgb(0x2C2540));
            }
        }
    }

    // The gate, with furnace light leaking out under it.
    gfx::rrect(292.0, 330.0, 64.0, 82.0, 6.0, rgb(0x1C1628));
    gfx::rrect_lines(292.0, 330.0, 64.0, 82.0, 6.0, 3.0, rgb(0x3C2E4A));
    gfx::additive(|| {
        gfx::glow(326.0, 382.0, 78.0, fade(rgb(0xFF8A3C), 0.36));
    });
    gfx::rect(322.0, 356.0, 8.0, 56.0, rgb(0xFFB44A));

    // Ground and the lit path from the gate.
    gfx::grad_v(0.0, 410.0, W, 70.0, rgb(0x1A1424), rgb(0x08070E));
    gfx::line(0.0, 411.0, W, 411.0, 2.0, rgb(0x2A2238));
    gfx::additive(|| {
        gfx::glow(324.0, 440.0, 96.0, fade(rgb(0xFF8A3C), 0.16));
    });

    // The robot walks from the left up to the gate.
    let p = (t / 3.15).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - p).powi(2);
    let rx = -38.0 + ease * 338.0;
    let moving = p < 1.0;
    let (frame, bob, tilt) = if moving {
        ([1, 0, 2, 0][((t * 9.0) as usize) % 4], -(t * 9.0).sin().abs() * 2.2, (t * 4.5).sin() * 3.0)
    } else {
        let blink = (t * 0.55).fract() < 0.14;
        (if blink { 3 } else { 0 }, (t * 2.6).sin() * 0.9, 0.0)
    };
    if moving {
        for k in 0..4u32 {
            let phase = (t * 2.6 + k as f32 * 0.25) % 1.0;
            gfx::circle(rx - 8.0 - phase * 22.0, 429.0 - phase * 4.0, 2.5 + phase * 3.0, fade(rgb(0x8A7B86), 0.25 * (1.0 - phase)));
        }
    }
    gfx::ellipse(rx, 430.0, 26.0 - bob * 1.5, 7.0, fade(rgb(0x000000), 0.45));
    gfx::additive(|| {
        gfx::glow(rx, 386.0 + bob, 64.0, fade(rgb(0xFFB44A), 0.20));
    });
    sprites::draw_anim_ex(sprites::player(game.character), frame, rx, 392.0 + bob, 78.0, tilt, 1.0, rgb(WHITE), 0.0);

    chapter(lang, Key::IntroAct1);
}

// ---- Panel two: crossing the workshop floor -----------------------------

fn act_floor(game: &Game, t: f32) {
    let lang = game.lang;
    // Brick wall.
    gfx::grad_v(-12.0, -12.0, W + 24.0, H + 24.0, rgb(0x2C1913), rgb(0x120C0B));
    for row in 0..16u32 {
        let y = 40.0 + row as f32 * 24.0;
        gfx::line(-10.0, y, W + 10.0, y, 1.5, fade(rgb(0x3F2A21), 0.55));
        for col in 0..17u32 {
            let x = col as f32 * 42.0 + if row % 2 == 0 { 0.0 } else { 21.0 };
            gfx::line(x, y, x, y + 24.0, 1.5, fade(rgb(0x3F2A21), 0.42));
        }
    }

    // Pipes along the wall and up the edges.
    gfx::rect(-10.0, 74.0, W + 20.0, 12.0, rgb(0x3A323C));
    gfx::rect(-10.0, 76.0, W + 20.0, 3.0, rgb(0x5B505C));
    for k in 0..6u32 {
        gfx::rect(34.0 + k as f32 * 116.0, 70.0, 10.0, 20.0, rgb(0x2A242C));
    }
    for x in [22.0f32, 610.0] {
        gfx::rect(x, 30.0, 16.0, 385.0, rgb(0x2E2730));
        gfx::rect(x + 3.0, 30.0, 3.0, 385.0, rgb(0x4C424F));
    }

    // Hanging lamps pooling warm light on the wall.
    for (li, lx) in [150.0f32, 320.0, 490.0].iter().enumerate() {
        let lx = *lx;
        let sway = (t * 1.3 + li as f32 * 1.7).sin() * 2.0;
        let flick = 0.86 + 0.14 * (t * (9.0 + li as f32 * 2.0) + li as f32 * 1.3).sin();
        gfx::line(lx, 34.0, lx + sway, 104.0, 2.0, rgb(0x141018));
        gfx::rrect(lx + sway - 13.0, 104.0, 26.0, 15.0, 5.0, rgb(0x2A222B));
        gfx::rect(lx + sway - 12.0, 116.0, 24.0, 3.0, rgb(0x51444F));
        gfx::circle(lx + sway, 122.0, 7.0, fade(rgb(0xFFE9B0), flick));
        gfx::additive(|| {
            gfx::glow(lx + sway, 128.0, 110.0, fade(rgb(0xFFAE4C), 0.20 * flick));
            gfx::glow(lx + sway, 210.0, 150.0, fade(rgb(0xFF8A3C), 0.10 * flick));
        });
    }

    // Two great gears turning on the wall.
    gear(96.0, 196.0, 58.0, t * 38.0, 0x6A4630, 0x2A1A15);
    gear(556.0, 170.0, 46.0, -t * 46.0 + 11.0, 0x4A3B46, 0x1D161D);

    // Steam puffing out of a valve on the right-hand pipe.
    gfx::rect(598.0, 326.0, 14.0, 8.0, rgb(0x3A323C));
    for k in 0..5u32 {
        let phase = (t * 0.55 + k as f32 * 0.2) % 1.0;
        gfx::circle(604.0 + phase * 26.0, 330.0 - phase * 70.0, 5.0 + phase * 12.0, fade(rgb(STEAM), 0.20 * (1.0 - phase)));
    }

    // Conveyor belt with crates and glowing ingots riding it.
    gfx::rect(-10.0, 348.0, W + 20.0, 20.0, rgb(0x231D28));
    gfx::rect(-10.0, 348.0, W + 20.0, 3.0, rgb(0x3A3240));
    let shift = (t * 80.0) % 30.0;
    for k in 0..24u32 {
        let x = k as f32 * 30.0 - shift;
        if (-10.0..W + 6.0).contains(&x) {
            gfx::rect(x, 355.0, 12.0, 9.0, rgb(0x4A3F4E));
        }
    }
    for k in 0..5u32 {
        let x = 40.0 + k as f32 * 152.0;
        gfx::rect(x, 368.0, 10.0, 44.0, rgb(0x1A141C));
        gfx::circle(x + 5.0, 386.0, 9.0, rgb(0x2A222C));
        gfx::circle(x + 5.0, 386.0, 3.0, rgb(0x4C424F));
    }
    for k in 0..5u32 {
        let x = ((k as f32 * 164.0 + t * 80.0) % (W + 120.0)) - 70.0;
        if k % 2 == 0 {
            gfx::rrect(x, 326.0, 30.0, 22.0, 3.0, rgb(0x9A6238));
            gfx::rrect_lines(x, 326.0, 30.0, 22.0, 3.0, 2.0, rgb(0x5E3A20));
            gfx::line(x + 4.0, 333.0, x + 26.0, 333.0, 2.0, rgb(0xC08A56));
        } else {
            gfx::additive(|| {
                gfx::glow(x + 13.0, 338.0, 30.0, fade(rgb(0xFF8A3C), 0.5));
            });
            gfx::rrect(x + 2.0, 330.0, 24.0, 18.0, 4.0, rgb(0xFFB15C));
            gfx::rrect(x + 6.0, 334.0, 12.0, 6.0, 2.0, rgb(0xFFE7AE));
        }
    }

    // Floor.
    gfx::grad_v(-10.0, 408.0, W + 20.0, 82.0, rgb(0x22181B), rgb(0x0B0809));
    gfx::line(-10.0, 409.0, W + 10.0, 409.0, 2.0, rgb(0x3A2A26));

    // The robot walks the floor toward the furnace side.
    let p = (t / 3.3).clamp(0.0, 1.0);
    let rx = 84.0 + p * 364.0;
    let moving = p < 1.0;
    let (frame, bob, tilt) = if moving {
        ([1, 0, 2, 0][((t * 9.0) as usize) % 4], -(t * 9.0).sin().abs() * 2.4, (t * 4.5).sin() * 3.0)
    } else {
        let blink = (t * 0.55).fract() < 0.14;
        (if blink { 3 } else { 0 }, (t * 2.6).sin() * 0.9, 0.0)
    };
    gfx::ellipse(rx, 438.0, 28.0, 7.5, fade(rgb(0x000000), 0.45));
    gfx::additive(|| {
        gfx::glow(rx, 398.0, 66.0, fade(rgb(0xFFB44A), 0.16));
    });
    sprites::draw_anim_ex(sprites::player(game.character), frame, rx, 398.0 + bob, 82.0, tilt, 1.0, rgb(WHITE), 0.0);

    chapter(lang, Key::IntroAct2);
}

fn gear(x: f32, y: f32, r: f32, deg: f32, body: u32, dark: u32) {
    let a = deg.to_radians();
    for k in 0..8 {
        let ang = a + k as f32 * TAU / 8.0;
        gfx::circle(x + ang.cos() * r, y + ang.sin() * r, r * 0.20, rgb(body));
    }
    gfx::circle(x, y, r, rgb(body));
    gfx::circle(x, y, r * 0.62, rgb(dark));
    for k in 0..3 {
        let ang = a + k as f32 * TAU / 3.0;
        gfx::line(x - ang.cos() * r * 0.62, y - ang.sin() * r * 0.62, x + ang.cos() * r * 0.62, y + ang.sin() * r * 0.62, r * 0.14, rgb(body));
    }
    gfx::circle(x, y, r * 0.22, rgb(body));
    gfx::circle(x, y, r * 0.09, rgb(dark));
}

// ---- Panel three: the furnace bursts -------------------------------------

fn breach_shake(t: f32) -> (f32, f32) {
    let after = t - BREACH;
    let amp = if after < 0.0 {
        let grow = (t / BREACH).clamp(0.0, 1.0);
        grow * grow * 3.0
    } else {
        6.0 * (-after * 3.0).exp()
    };
    ((t * 47.0).sin() * amp, (t * 39.0 + 0.8).sin() * amp * 0.6)
}

/// Cracks running out from the middle of the furnace door.
const CRACKS: [&[(f32, f32)]; 6] = [
    &[(0.0, 0.0), (-26.0, -34.0), (-40.0, -52.0), (-30.0, -78.0), (-52.0, -96.0)],
    &[(0.0, 0.0), (24.0, -18.0), (36.0, -46.0), (58.0, -58.0), (64.0, -84.0)],
    &[(0.0, 0.0), (-14.0, 30.0), (-34.0, 44.0), (-30.0, 74.0)],
    &[(0.0, 0.0), (30.0, 26.0), (44.0, 56.0), (68.0, 64.0)],
    &[(24.0, -18.0), (14.0, -42.0), (30.0, -62.0)],
    &[(-26.0, -34.0), (-8.0, -60.0), (-14.0, -84.0)],
];

/// The slag that pours out of the furnace: kind, delay, target x and y,
/// sprite diameter and a phase that keeps their hops out of step.
const POUR: [(EnemyKind, f32, f32, f32, f32, f32); 9] = [
    (EnemyKind::Slag, 0.18, 134.0, 420.0, 50.0, 0.0),
    (EnemyKind::Ember, 0.28, 190.0, 423.0, 50.0, 0.67),
    (EnemyKind::Cinder, 0.38, 246.0, 421.0, 48.0, 1.33),
    (EnemyKind::Shield, 0.48, 300.0, 423.0, 50.0, 2.0),
    (EnemyKind::Spark, 0.58, 358.0, 422.0, 42.0, 2.67),
    (EnemyKind::Molten, 0.68, 414.0, 421.0, 52.0, 3.33),
    (EnemyKind::Splitter, 0.78, 472.0, 423.0, 48.0, 4.0),
    (EnemyKind::Slag, 0.88, 528.0, 420.0, 46.0, 4.67),
    (EnemyKind::Brute, 1.02, 576.0, 415.0, 62.0, 5.33),
];

fn act_breach(game: &Game, t: f32) {
    let lang = game.lang;
    let after = t - BREACH;
    let heat = (t / BREACH).clamp(0.0, 1.0);
    let energy = if after < 0.0 {
        heat * heat * 0.35
    } else {
        0.55 + 0.45 * (-after * 1.5).exp()
    };

    // Back wall and floor, a little larger than the canvas so the shake
    // never opens a gap at the edge.
    gfx::grad_v(-16.0, -16.0, W + 32.0, H + 32.0, rgb(0x1D100E), rgb(0x090606));
    for row in 0..13u32 {
        let y = 40.0 + row as f32 * 26.0;
        gfx::line(-16.0, y, W + 16.0, y, 1.5, fade(rgb(0x2E1B16), 0.6));
    }
    gfx::grad_v(-16.0, 398.0, W + 32.0, 98.0, rgb(0x1C1210), rgb(0x080606));
    gfx::line(-16.0, 399.0, W + 16.0, 399.0, 2.0, rgb(0x33221D));

    // Light thrown on the wall and floor by the furnace.
    gfx::additive(|| {
        gfx::glow(320.0, 300.0, 240.0, fade(rgb(0xFF6A2A), 0.16 + 0.34 * energy));
        gfx::glow(320.0, 420.0, 220.0 + 40.0 * energy, fade(rgb(0xFF8A3C), 0.12 + 0.22 * energy));
    });

    // Stack and side ducts.
    gfx::rect(292.0, 84.0, 56.0, 76.0, rgb(0x241B19));
    gfx::rect(285.0, 78.0, 70.0, 12.0, rgb(0x352925));
    gfx::rect(292.0, 106.0, 56.0, 6.0, rgb(0x332722));
    gfx::rect(134.0, 214.0, 40.0, 26.0, rgb(0x241B19));
    gfx::rect(466.0, 214.0, 40.0, 26.0, rgb(0x241B19));
    gfx::rect(118.0, 206.0, 20.0, 42.0, rgb(0x352925));
    gfx::rect(502.0, 206.0, 20.0, 42.0, rgb(0x352925));

    // Smoke rolling out of the stack once the door gives way.
    if after > 0.0 {
        for k in 0..5u32 {
            let phase = (after * 0.5 + k as f32 * 0.2) % 1.0;
            gfx::circle(320.0 + (phase * 4.0 + k as f32).sin() * 8.0 + phase * 16.0, 78.0 - phase * 46.0, 8.0 + phase * 15.0, fade(rgb(0x3A3038), 0.36 * (1.0 - phase)));
        }
    }

    // The furnace body and its rivets.
    gfx::rrect(166.0, 150.0, 308.0, 262.0, 18.0, rgb(0x2B211E));
    gfx::rrect_lines(166.0, 150.0, 308.0, 262.0, 18.0, 4.0, rgb(0x4E3D34));
    for k in 0..14u32 {
        let u = (k / 2) as f32 / 6.0;
        let rx = 182.0 + u * 276.0;
        let ry = if k % 2 == 0 { 164.0 } else { 398.0 };
        let lit = ((t * 4.0 + k as f32 * 0.7).sin() * 0.5 + 0.5) * energy;
        gfx::circle(rx, ry, 3.2, mix(rgb(0x5A473D), rgb(0xFFB15C), lit * 0.7));
    }

    // The door: dark when shut, blazing with the Furnace Heart once open.
    let open = if after < 0.0 { 0.0 } else { (after / 0.22).clamp(0.0, 1.0) };
    let door = 1.0 - open;
    gfx::rrect(238.0, 212.0, 164.0, 200.0, 14.0, rgb(0x120B0A));
    if after >= 0.0 {
        gfx::rrect(238.0, 212.0, 164.0, 200.0, 14.0, rgb(0x3A1409));
        gfx::additive(|| {
            gfx::glow(320.0, 320.0, 150.0, fade(rgb(0xFF8A3C), 0.75));
            gfx::glow(320.0, 330.0, 80.0, fade(rgb(0xFFE08A), 0.65));
        });
        let bframe = [0, 1, 2, 3][((t * 7.0) as usize) % 4];
        let shake = (t * 53.0).sin() * 1.4;
        sprites::draw_anim_ex(
            sprites::enemy(EnemyKind::Boss),
            bframe,
            320.0 + shake,
            318.0 + (t * 6.0).sin() * 2.0,
            150.0,
            0.0,
            1.0 + 0.03 * (t * 7.0).sin(),
            rgb(WHITE),
            0.12,
        );
    }
    if door > 0.0 {
        let a = door;
        gfx::rrect(238.0, 212.0, 164.0, 200.0, 14.0, fade(rgb(0x241A17), a));
        gfx::rect(246.0, 250.0, 148.0, 10.0, fade(rgb(0x33261F), a));
        gfx::rect(246.0, 366.0, 148.0, 10.0, fade(rgb(0x33261F), a));
        gfx::rrect_lines(238.0, 212.0, 164.0, 200.0, 14.0, 4.0, fade(rgb(0x4A3A31), a));
        // Cracks spreading across the plate as the pressure builds.
        let glow_heat = heat * heat;
        if glow_heat > 0.05 {
            gfx::additive(|| {
                gfx::glow(320.0, 332.0, 20.0 + 80.0 * glow_heat, fade(rgb(0xFF8A3C), 0.65 * glow_heat));
            });
            for path in CRACKS {
                for pair in path.windows(2) {
                    let (x0, y0) = (320.0 + pair[0].0, 332.0 + pair[0].1);
                    let (x1, y1) = (320.0 + pair[1].0, 332.0 + pair[1].1);
                    gfx::line(x0, y0, x1, y1, 3.0, fade(mix(rgb(0x3A2A24), rgb(0xFFB15C), glow_heat), a));
                    gfx::line(x0, y0, x1, y1, 1.2, fade(rgb(0xFFF0C0), a * glow_heat));
                }
            }
            // Sparks spitting out of the cracks.
            for k in 0..12u32 {
                let phase = (t * (1.4 + hash(k) * 1.2) + hash(k + 5)) % 1.0;
                let ang = hash(k * 3 + 2) * TAU;
                let dist = 12.0 + phase * (30.0 + 76.0 * glow_heat);
                let x = 320.0 + ang.cos() * dist;
                let y = 332.0 + ang.sin() * dist * 1.1;
                gfx::glow(x, y, 4.5, fade(rgb(0xFFC46B), glow_heat * (1.0 - phase) * 0.95 * a));
            }
        }
    }
    gfx::rrect_lines(238.0, 212.0, 164.0, 200.0, 14.0, 4.0, rgb(0x55443A));

    // Debris and embers thrown out of the doorway.
    if after >= 0.0 {
        let fade_out = (1.0 - after / 0.95).clamp(0.0, 1.0);
        if fade_out > 0.0 {
            gfx::additive(|| {
                for k in 0..28u32 {
                    let ang = hash(k * 7 + 1) * TAU;
                    let speed = 110.0 + hash(k * 7 + 2) * 250.0;
                    let x = 320.0 + ang.cos() * speed * after;
                    let y = 330.0 + ang.sin() * speed * after + 220.0 * after * after;
                    let size = 4.0 + hash(k * 7 + 4) * 4.0;
                    let c = mix(rgb(0xFFE08A), rgb(0xFF8A3C), hash(k * 7 + 5));
                    gfx::glow(x, y, size, fade(c, fade_out * 0.9));
                }
            });
        }
    }

    // Slag pouring out of the broken furnace.
    for &(kind, delay, tx, ty, size, ph) in &POUR {
        let since = after - delay;
        if since < 0.0 {
            continue;
        }
        let k = (since / 0.62).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - k).powi(3);
        let x = 320.0 + (tx - 320.0) * ease;
        let y = 406.0 + (ty - 406.0) * ease - (1.0 - k) * 12.0;
        let hop = if k < 1.0 {
            (t * 16.0 + ph).sin().abs() * 7.0
        } else {
            (t * 6.5 + ph).sin().abs() * 4.0
        };
        gfx::ellipse(x, ty + size * 0.34, size * 0.30, size * 0.10, fade(rgb(0x000000), 0.25 + 0.2 * ease));
        let blink = (t * 0.5 + ph).fract() < 0.07;
        let frame = if blink && kind != EnemyKind::Spark {
            2
        } else {
            [0, 1, 0, 3][((t * 7.5 + ph * 1.3) as usize) % 4]
        };
        let tilt = (t * 5.0 + ph).sin() * 5.0;
        sprites::draw_anim_ex(sprites::enemy(kind), frame, x, y - hop, size, tilt, 1.0 + 0.04 * (t * 7.5 + ph).sin(), rgb(WHITE), 0.0);
    }

    // The robot watches the furnace, backs off, and ends up dazed.
    let (rx, frame, tilt, bob) = if after < 0.0 {
        let worried = heat * 2.0;
        (76.0, if (t * 0.6).fract() < 0.1 { 3 } else { 0 }, (t * 36.0).sin() * worried, (t * 2.8).sin() * 1.0)
    } else if after < 0.42 {
        let back = (after / 0.42).clamp(0.0, 1.0);
        (76.0 - back * 22.0, [1, 0, 2, 0][((t * 10.0) as usize) % 4], -6.0, -(t * 10.0).sin().abs() * 2.0)
    } else {
        (54.0, 4, (t * 17.0).sin() * 4.0, 0.8 * (t * 14.0).sin())
    };
    gfx::ellipse(rx, 446.0, 28.0, 7.0, fade(rgb(0x000000), 0.45));
    sprites::draw_anim_ex(sprites::player(game.character), frame, rx, 408.0 + bob, 84.0, tilt, 1.0, rgb(WHITE), 0.0);

    chapter(lang, Key::IntroAct3);
}

// ---- Panel four: title card ----------------------------------------------

fn act_title(game: &Game, t: f32) {
    let lang = game.lang;
    let ch: Character = game.character;
    let def = ch.def();

    // Warm stage with embers drifting up.
    gfx::grad_v(-12.0, -12.0, W + 24.0, H + 24.0, rgb(0x2A140D), rgb(0x0A0707));
    gfx::additive(|| {
        let pulse = 0.24 + 0.05 * (t * 2.2).sin();
        gfx::glow(236.0, 290.0, 250.0, fade(rgb(HOT), pulse));
        gfx::glow(236.0, 322.0, 130.0, fade(rgb(FLAME), 0.30));
        for i in 0..34u32 {
            let seed = i as f32 * 0.618;
            let speed = 22.0 + (i % 7) as f32 * 6.0;
            let x = 16.0 + (seed * 1.37).fract() * 608.0 + (t * 0.7 + seed * 3.0).sin() * 12.0;
            let y = H + 16.0 - (t * speed + seed * 46.0) % (H + 36.0);
            let size = 3.5 + (i % 4) as f32 * 2.2;
            gfx::glow(x, y, size, fade(rgb(0xFF9A4A), 0.55));
        }
    });
    gfx::grad_v(0.0, 368.0, W, 112.0, fade(rgb(0x1A0D0A), 0.0), fade(rgb(0x090606), 0.95));

    // Title, rule and tagline.
    let title = tr(lang, Key::GameTitle);
    let mut size = 52.0;
    while size > 30.0 && gfx::measure(title, size) > 540.0 {
        size -= 1.0;
    }
    gfx::text_outlined(title, W / 2.0, 60.0, size, rgb(FLAME), rgb(INK), 3.5, Align::Center);
    let rule_y = 60.0 + size + 14.0;
    gfx::line(W / 2.0 - 80.0, rule_y, W / 2.0 - 10.0, rule_y, 2.0, fade(rgb(GOLD), 0.65));
    gfx::line(W / 2.0 + 10.0, rule_y, W / 2.0 + 80.0, rule_y, 2.0, fade(rgb(GOLD), 0.65));
    gfx::circle(W / 2.0, rule_y, 3.2, rgb(GOLD));
    gfx::text(tr(lang, Key::GameTagline), W / 2.0, rule_y + 12.0, 16.0, rgb(DIM), Align::Center);

    // The weapons that ride with this robot, circling behind it.
    let weapons = def.weapons;
    let n = weapons.len().max(1);
    let orbit = |k: usize| -> (f32, f32) {
        let a = t * 1.4 + k as f32 * TAU / n as f32 + 3.61;
        (236.0 + a.cos() * 118.0, 300.0 + a.sin() * 30.0)
    };
    gfx::additive(|| {
        for k in 0..weapons.len() {
            let (wx, wy) = orbit(k);
            gfx::glow(wx, wy, 30.0, fade(rgb(GOLD), 0.28));
        }
    });
    for (k, id) in weapons.iter().enumerate() {
        let (wx, wy) = orbit(k);
        let deg = (t * 1.4 + k as f32 * TAU / n as f32 + 3.61) * 57.2958 + 90.0 + k as f32 * 40.0;
        sprites::draw_rot(weapon_art::sprite(*id), wx, wy, 44.0, deg, rgb(WHITE));
    }

    // The robot takes its stand, bouncing to a beat.
    let hop = (t * 3.2).sin().abs();
    let bob = -hop * 5.0;
    let tilt = (t * 1.7).sin() * 3.2;
    let frame = [1, 0, 2, 0][((t * 6.4) as usize) % 4];
    gfx::ellipse(236.0, 396.0, 58.0 - hop * 10.0, 12.0, fade(rgb(0x000000), 0.45));
    gfx::additive(|| {
        gfx::glow(236.0, 388.0, 118.0, fade(rgb(0xFF8A3C), 0.18));
    });
    sprites::draw_anim_ex(sprites::player(ch), frame, 236.0, 298.0 + bob, 180.0, tilt, 1.0 + 0.035 * hop, rgb(WHITE), 0.0);

    // Who is on shift tonight, on a small plaque to the right.
    let (px, py, pw, ph) = (392.0, 250.0, 220.0, 118.0);
    gfx::rrect(px, py, pw, ph, 10.0, fade(rgb(PANEL), 0.88));
    gfx::rrect_lines(px, py, pw, ph, 10.0, 2.0, rgb(LINE));
    gfx::text(tr(lang, def.name), px + pw / 2.0, py + 10.0, 20.0, rgb(GOLD), Align::Center);
    gfx::line(px + pw / 2.0 - 26.0, py + 40.0, px + pw / 2.0 + 26.0, py + 40.0, 1.5, rgb(LINE));
    gfx::text(tr(lang, ch.trait_name()), px + pw / 2.0, py + 47.0, 13.0, rgb(FLAME), Align::Center);
    gfx::text_wrapped(tr(lang, ch.trait_desc()), px + 12.0, py + 67.0, pw - 24.0, 11.5, 14.5, rgb(DIM), Align::Center);
}
