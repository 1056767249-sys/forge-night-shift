//! What the rules report, turned into things that move on screen: sparks,
//! rings, beams, floating numbers and the shake of the camera.

use crate::gfx::{self, rgb, Align};
use crate::perf;
use forge_core::text::{tr, Lang};
use forge_core::{EnemyKind, Event};
use raylib_sys::Color;

const GOLD: u32 = 0xFFD166;

/// Sparks stop spawning at this many, so a crowd cannot sink the handheld.
const MAX_PARTS: usize = 520;
/// The RK3326 gets a smaller particle budget and fewer sparks per burst.
const LOW_MAX_PARTS: usize = 240;

struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    size: f32,
    color: Color,
    glow: bool,
}

struct Ring {
    x: f32,
    y: f32,
    r0: f32,
    r1: f32,
    life: f32,
    max: f32,
    thick: f32,
    color: Color,
}

struct Beam {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    width: f32,
    life: f32,
    max: f32,
    color: Color,
}

struct Flame {
    x: f32,
    y: f32,
    angle: f32,
    half: f32,
    range: f32,
    life: f32,
    max: f32,
}

struct Note {
    x: f32,
    y: f32,
    text: String,
    life: f32,
    max: f32,
    color: Color,
}

/// The bright arc a swinging tool (wrench, saw) sweeps through the air.
struct Slash {
    x: f32,
    y: f32,
    angle: f32,
    half: f32,
    range: f32,
    life: f32,
    max: f32,
    color: Color,
}

pub struct Fx {
    pub time: f32,
    shake: f32,
    /// Red wash over the screen after the robot is hit.
    pub hurt: f32,
    parts: Vec<Part>,
    rings: Vec<Ring>,
    beams: Vec<Beam>,
    flames: Vec<Flame>,
    slashes: Vec<Slash>,
    notes: Vec<Note>,
    seed: u32,
}

/// The body colour and the hot colour of each kind of slag.
pub fn enemy_colors(kind: EnemyKind) -> (Color, Color) {
    match kind {
        EnemyKind::Slag => (rgb(0x8C4A2F), rgb(0xFF9A4A)),
        EnemyKind::Cinder => (rgb(0xC9552B), rgb(0xFFC46B)),
        EnemyKind::Spark => (rgb(0xF2B33D), rgb(0xFFF1A8)),
        EnemyKind::Brute => (rgb(0x6E2B2B), rgb(0xFF6A3D)),
        EnemyKind::Molten => (rgb(0xE8642A), rgb(0xFFE08A)),
        EnemyKind::Shield => (rgb(0x6F7C8A), rgb(0xD6E2EE)),
        EnemyKind::Splitter => (rgb(0x7A4FB8), rgb(0xD9A6FF)),
        EnemyKind::Ember => (rgb(0x2F8F77), rgb(0x8FF5D2)),
        EnemyKind::Boss => (rgb(0x3A1C1C), rgb(0xFF5A2A)),
    }
}

impl Fx {
    pub fn new() -> Fx {
        Fx {
            time: 0.0,
            shake: 0.0,
            hurt: 0.0,
            parts: Vec::new(),
            rings: Vec::new(),
            beams: Vec::new(),
            flames: Vec::new(),
            slashes: Vec::new(),
            notes: Vec::new(),
            seed: 0x9E37_79B9,
        }
    }

    fn unit(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    fn burst(&mut self, x: f32, y: f32, count: usize, speed: f32, life: f32, size: f32, color: Color, glow: bool) {
        let count = perf::pick(count, (count * 2 / 3).max(1));
        let cap = perf::pick(MAX_PARTS, LOW_MAX_PARTS);
        for _ in 0..count {
            if self.parts.len() >= cap {
                return;
            }
            let angle = self.unit() * std::f32::consts::TAU;
            let quickness = 0.35 + 0.65 * self.unit();
            let life = life * (0.6 + 0.4 * self.unit());
            let width = size * (0.7 + 0.6 * self.unit());
            self.parts.push(Part {
                x,
                y,
                vx: angle.cos() * speed * quickness,
                vy: angle.sin() * speed * quickness,
                life,
                max: life,
                size: width,
                color,
                glow,
            });
        }
    }

    pub fn on_event(&mut self, event: &Event, px: f32, py: f32) {
        match *event {
            Event::Shoot { x, y, .. } => self.burst(x, y, 2, 150.0, 0.14, 2.6, rgb(0xFFE08A), true),
            Event::Slam { x, y, radius } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.3,
                    r1: radius,
                    life: 0.22,
                    max: 0.22,
                    thick: 10.0,
                    color: rgb(0xFFC27A),
                });
                self.burst(x, y, 10, 220.0, 0.3, 3.0, rgb(0xFFB35C), true);
                self.shake = self.shake.max(3.5);
            }
            Event::Swing { x, y, angle, half, range } => {
                self.slashes.push(Slash {
                    x,
                    y,
                    angle,
                    half,
                    range,
                    life: 0.16,
                    max: 0.16,
                    color: rgb(0xFFE08A),
                });
                let (tx, ty) = (x + angle.cos() * range * 0.85, y + angle.sin() * range * 0.85);
                self.burst(tx, ty, 4, 160.0, 0.2, 2.6, rgb(0xFFE08A), true);
                self.shake = self.shake.max(1.2);
            }
            Event::Blast { x, y, radius } => {
                let flicker = if radius > 100.0 { rgb(0xFFD166) } else { rgb(0xFF8A3C) };
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.2,
                    r1: radius,
                    life: 0.28,
                    max: 0.28,
                    thick: 14.0,
                    color: flicker,
                });
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.1,
                    r1: radius * 0.7,
                    life: 0.2,
                    max: 0.2,
                    thick: 8.0,
                    color: rgb(0xFFFFFF),
                });
                let count = ((radius / 4.5) as usize).clamp(10, 30);
                self.burst(x, y, count, 240.0, 0.42, 4.2, flicker, true);
                self.burst(x, y, count / 2, 130.0, 0.55, 4.5, rgb(0x5A3A2A), false);
                self.shake = self.shake.max((radius * 0.055).clamp(3.0, 8.0));
            }
            Event::Arc { x0, y0, x1, y1 } => {
                self.beams.push(Beam {
                    x0,
                    y0,
                    x1,
                    y1,
                    width: 5.5,
                    life: 0.11,
                    max: 0.11,
                    color: rgb(0x9BE7FF),
                });
                self.burst(x1, y1, 3, 150.0, 0.16, 2.2, rgb(0xBFE6FF), true);
            }
            Event::ArcCrit { x0, y0, x1, y1 } => {
                self.beams.push(Beam {
                    x0,
                    y0,
                    x1,
                    y1,
                    width: 6.5,
                    life: 0.14,
                    max: 0.14,
                    color: rgb(0xBFE6FF),
                });
                self.burst(x1, y1, 4, 170.0, 0.18, 2.4, rgb(0xBFE6FF), true);
            }
            Event::Healed { x, y, amount } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 8.0,
                    r1: 38.0,
                    life: 0.3,
                    max: 0.3,
                    thick: 4.0,
                    color: rgb(0xFF7A9A),
                });
                self.notes.push(Note {
                    x,
                    y: y - 10.0,
                    text: format!("+{}", amount.ceil() as i32),
                    life: 0.7,
                    max: 0.7,
                    color: rgb(0xFF7A9A),
                });
            }
            Event::ItemFound { x, y, item } => {
                let label = tr(Lang::En, item.def().name).to_string();
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 10.0,
                    r1: 58.0,
                    life: 0.42,
                    max: 0.42,
                    thick: 5.0,
                    color: rgb(GOLD),
                });
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 4.0,
                    r1: 32.0,
                    life: 0.3,
                    max: 0.3,
                    thick: 3.0,
                    color: rgb(0xFFFFFF),
                });
                self.burst(x, y, 14, 200.0, 0.45, 3.2, rgb(GOLD), true);
                self.notes.push(Note {
                    x: x + 8.0,
                    y: y - 16.0,
                    text: label,
                    life: 1.1,
                    max: 1.1,
                    color: rgb(GOLD),
                });
                self.shake = self.shake.max(2.0);
            }
            Event::Sold(refund) => self.notes.push(Note {
                x: px + 14.0,
                y: py - 24.0,
                text: format!("+{refund}"),
                life: 0.9,
                max: 0.9,
                color: rgb(GOLD),
            }),
            Event::Replaced => self.rings.push(Ring {
                x: px,
                y: py,
                r0: 8.0,
                r1: 40.0,
                life: 0.28,
                max: 0.28,
                thick: 4.0,
                color: rgb(GOLD),
            }),
            Event::Pulse { x, y, radius } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 12.0,
                    r1: radius,
                    life: 0.22,
                    max: 0.22,
                    thick: 10.0,
                    color: rgb(0xFFD166),
                });
                self.burst(x, y, 8, 190.0, 0.24, 3.0, rgb(0xFFE08A), true);
                self.shake = self.shake.max(1.6);
            }
            Event::Beam { x0, y0, x1, y1, width } => {
                let color = if width > 16.0 { rgb(0x9BE7FF) } else { rgb(0xFFE08A) };
                self.beams.push(Beam { x0, y0, x1, y1, width, life: 0.09, max: 0.09, color });
                self.burst(x1, y1, 3, 150.0, 0.18, 2.2, color, true);
            }
            Event::Flame { x, y, angle, half, range } => {
                self.flames.push(Flame { x, y, angle, half, range, life: 0.12, max: 0.12 });
            }
            Event::Hit { x, y, crit, .. } => {
                let (count, size, color) = if crit {
                    (4, 3.0, rgb(0xFFFFFF))
                } else {
                    (2, 2.0, rgb(0xFFB35C))
                };
                self.burst(x, y, count, 170.0, 0.2, size, color, true);
            }
            Event::Leech { x, y } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 6.0,
                    r1: 26.0,
                    life: 0.28,
                    max: 0.28,
                    thick: 3.0,
                    color: rgb(0x8FF5D2),
                });
                self.notes.push(Note {
                    x,
                    y: y - 4.0,
                    text: "+1".to_string(),
                    life: 0.5,
                    max: 0.5,
                    color: rgb(0x8FF5D2),
                });
            }
            Event::Dodged { x, y } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 10.0,
                    r1: 34.0,
                    life: 0.2,
                    max: 0.2,
                    thick: 3.0,
                    color: rgb(0xBFE6FF),
                });
                self.burst(x, y, 4, 120.0, 0.2, 2.2, rgb(0xBFE6FF), true);
            }
            Event::EnemyDied { x, y, kind } => {
                let (body, hot) = enemy_colors(kind);
                let radius = kind.def().radius;
                self.burst(x, y, (radius as usize).clamp(6, 26), 210.0, 0.45, 4.0, hot, true);
                self.burst(x, y, 6, 120.0, 0.6, 5.0, body, false);
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.5,
                    r1: radius * 2.2,
                    life: 0.25,
                    max: 0.25,
                    thick: 5.0,
                    color: hot,
                });
                self.shake = self.shake.max((radius / 8.0).min(8.0));
            }
            Event::EnemyShot { x, y } => self.rings.push(Ring {
                x,
                y,
                r0: 4.0,
                r1: 24.0,
                life: 0.2,
                max: 0.2,
                thick: 3.0,
                color: rgb(0xFF5C7A),
            }),
            Event::PlayerHurt(_) => {
                self.burst(px, py, 10, 240.0, 0.35, 3.5, rgb(0xFF5C7A), true);
                self.shake = self.shake.max(7.0);
                self.hurt = 0.25;
            }
            Event::Vent { heat, radius } => {
                self.rings.push(Ring {
                    x: px,
                    y: py,
                    r0: 20.0,
                    r1: radius,
                    life: 0.45,
                    max: 0.45,
                    thick: 16.0,
                    color: rgb(0xBFE6FF),
                });
                self.rings.push(Ring {
                    x: px,
                    y: py,
                    r0: 10.0,
                    r1: radius * 0.7,
                    life: 0.3,
                    max: 0.3,
                    thick: 8.0,
                    color: rgb(0xFFFFFF),
                });
                self.burst(px, py, 24 + (heat * 0.2) as usize, 300.0, 0.6, 4.0, rgb(0xBFE6FF), true);
                self.shake = self.shake.max(8.0);
            }
            Event::Overheat => self.shake = self.shake.max(6.0),
            Event::JamCleared => self.rings.push(Ring {
                x: px,
                y: py,
                r0: 8.0,
                r1: 46.0,
                life: 0.3,
                max: 0.3,
                thick: 4.0,
                color: rgb(0x8FF5D2),
            }),
            Event::Pickup(value) => self.notes.push(Note {
                x: px + 14.0,
                y: py - 18.0,
                text: format!("+{value}"),
                life: 0.7,
                max: 0.7,
                color: rgb(0xFFD166),
            }),
            Event::BossPhase(_) => {
                self.shake = self.shake.max(10.0);
                self.hurt = 0.15;
            }
            Event::Victory | Event::Defeat => self.shake = self.shake.max(6.0),
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.shake = (self.shake - dt * 22.0).max(0.0);
        self.hurt = (self.hurt - dt).max(0.0);
        for part in self.parts.iter_mut() {
            part.x += part.vx * dt;
            part.y += part.vy * dt;
            part.vx *= 0.92;
            part.vy *= 0.92;
            part.life -= dt;
        }
        self.parts.retain(|part| part.life > 0.0);
        for ring in self.rings.iter_mut() {
            ring.life -= dt;
        }
        self.rings.retain(|ring| ring.life > 0.0);
        for beam in self.beams.iter_mut() {
            beam.life -= dt;
        }
        self.beams.retain(|beam| beam.life > 0.0);
        for flame in self.flames.iter_mut() {
            flame.life -= dt;
        }
        self.flames.retain(|flame| flame.life > 0.0);
        for slash in self.slashes.iter_mut() {
            slash.life -= dt;
        }
        self.slashes.retain(|slash| slash.life > 0.0);
        for note in self.notes.iter_mut() {
            note.y -= 26.0 * dt;
            note.life -= dt;
        }
        self.notes.retain(|note| note.life > 0.0);
    }

    /// How far the camera is knocked off centre this frame, in canvas pixels.
    pub fn offset(&self) -> (f32, f32) {
        if self.shake < 0.05 {
            return (0.0, 0.0);
        }
        (
            (self.time * 83.0).sin() * self.shake,
            (self.time * 71.0).cos() * self.shake,
        )
    }

    /// The alpha-blended part of the effects: expanding rings and solid
    /// debris. Drawn before the world's single additive light pass.
    pub fn draw_alpha(&self) {
        for ring in &self.rings {
            let t = 1.0 - ring.life / ring.max;
            let radius = ring.r0 + (ring.r1 - ring.r0) * gfx::ease_out(t);
            let alpha = 1.0 - t;
            gfx::ring(ring.x, ring.y, radius - ring.thick * alpha, radius, 0.0, 360.0, gfx::fade(ring.color, alpha));
        }
        for part in &self.parts {
            if !part.glow {
                let alpha = part.life / part.max;
                gfx::circle(part.x, part.y, part.size * alpha, gfx::fade(part.color, alpha));
            }
        }
    }

    /// Whether there is anything for the additive pass to draw.
    pub fn has_light(&self) -> bool {
        !self.slashes.is_empty() || !self.flames.is_empty() || !self.beams.is_empty() || self.parts.iter().any(|part| part.glow)
    }

    /// The additive part of the effects: blade arcs, flame jets, beams and
    /// glowing sparks. Call inside the world's one `gfx::additive` block.
    pub fn draw_light(&self) {
        for slash in &self.slashes {
            let alpha = slash.life / slash.max;
            let sweep = (1.0 - alpha).clamp(0.0, 1.0);
            let center = slash.angle.to_degrees();
            let half = (slash.half.to_degrees() * (0.55 + 0.45 * sweep)).max(4.0);
            let reach = slash.range * (0.82 + 0.18 * sweep);
            gfx::ring(
                slash.x,
                slash.y,
                reach * 0.55,
                reach,
                center - half,
                center + half,
                gfx::fade(slash.color, 0.75 * alpha),
            );
            gfx::ring(
                slash.x,
                slash.y,
                reach * 0.92,
                reach,
                center - half,
                center + half,
                gfx::fade(rgb(0xFFFFFF), 0.7 * alpha),
            );
        }
        for flame in &self.flames {
            let alpha = flame.life / flame.max;
            // A jet of small puffs: golden by the nozzle, deep orange at the tip.
            for step in 1..=7 {
                let t = step as f32 / 7.0;
                let distance = flame.range * t;
                let (x, y) = (flame.x + flame.angle.cos() * distance, flame.y + flame.angle.sin() * distance);
                let radius = (distance * flame.half.tan() * 0.55).max(3.0);
                let color = gfx::mix(rgb(0xFFD27A), rgb(0xFF5A1F), t);
                gfx::circle(x, y, radius, gfx::fade(color, 0.16 * alpha));
            }
        }
        for beam in &self.beams {
            let alpha = beam.life / beam.max;
            gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 1.6, gfx::fade(beam.color, 0.4 * alpha));
            gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.45, gfx::fade(rgb(0xFFFFFF), 0.85 * alpha));
        }
        for part in &self.parts {
            if part.glow {
                let alpha = part.life / part.max;
                gfx::circle(part.x, part.y, part.size * (0.6 + 0.4 * alpha), gfx::fade(part.color, alpha));
            }
        }
    }

    /// Floating numbers sit on top, with their normal-blended outlines.
    pub fn draw_notes(&self) {
        for note in &self.notes {
            let alpha = (note.life / note.max).min(1.0);
            gfx::text_outlined(
                &note.text,
                note.x,
                note.y,
                13.0,
                gfx::fade(note.color, alpha),
                gfx::fade(rgb(0x1A120E), alpha),
                1.5,
                Align::Left,
            );
        }
    }
}
