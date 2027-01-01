//! What the rules report, turned into things that move on screen: sparks,
//! rings, beams, floating numbers and the shake of the camera.

use crate::gfx::{self, rgb, Align};
use crate::perf;
use forge_core::text::{tr, Lang};
use forge_core::content::WeaponId;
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

#[derive(Clone, Copy, PartialEq)]
enum BeamKind {
    /// Jagged chain lightning (arc welder hops and a Sparky's arc crit).
    Arc,
    /// Hot short welding beam from the torch.
    Weld,
    /// Long piercing rail beam.
    Rail,
    /// Teal pulsed beam of the lab pulse rifle.
    Pulse,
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
    kind: BeamKind,
}

#[derive(Clone, Copy, PartialEq)]
enum FlameKind {
    /// Orange fire jet from the flamethrower.
    Fire,
    /// Billowing white steam from the steam cannon.
    Steam,
}

struct Flame {
    x: f32,
    y: f32,
    angle: f32,
    half: f32,
    range: f32,
    life: f32,
    max: f32,
    kind: FlameKind,
}

/// A patch of lingering fire left where a slag flask burst (cosmetic only).
struct Blaze {
    x: f32,
    y: f32,
    r: f32,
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
    blazes: Vec<Blaze>,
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
            blazes: Vec::new(),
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

    /// A cone of sparks thrown out from (x, y) along `angle` (± `spread`).
    fn spray(
        &mut self,
        x: f32,
        y: f32,
        count: usize,
        speed: f32,
        life: f32,
        size: f32,
        color: Color,
        glow: bool,
        angle: f32,
        spread: f32,
    ) {
        let count = perf::pick(count, (count * 2 / 3).max(1));
        let cap = perf::pick(MAX_PARTS, LOW_MAX_PARTS);
        for _ in 0..count {
            if self.parts.len() >= cap {
                return;
            }
            let a = angle + (self.unit() - 0.5) * 2.0 * spread;
            let quickness = 0.4 + 0.6 * self.unit();
            let life = life * (0.6 + 0.4 * self.unit());
            let width = size * (0.7 + 0.6 * self.unit());
            self.parts.push(Part {
                x,
                y,
                vx: a.cos() * speed * quickness,
                vy: a.sin() * speed * quickness,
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
            // Every weapon leaves its own mark at the muzzle: a bolt-gun
            // spark, a frost puff, quick nail smoke, a crackle of static or a
            // rope-taut ring for the harpoon gun.
            Event::Shoot { x, y, weapon } => match weapon {
                WeaponId::Rivet => {
                    self.burst(x, y, 3, 190.0, 0.15, 2.6, rgb(0xFFD08A), true);
                    self.burst(x, y, 2, 120.0, 0.18, 2.0, rgb(0xDDE7F0), false);
                }
                WeaponId::Cryo => {
                    self.burst(x, y, 5, 130.0, 0.24, 2.8, rgb(0xBFEFFF), true);
                    self.burst(x, y, 3, 80.0, 0.3, 2.4, rgb(0xFFFFFF), false);
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: 3.0,
                        r1: 15.0,
                        life: 0.18,
                        max: 0.18,
                        thick: 2.5,
                        color: rgb(0x8FE0FA),
                    });
                }
                WeaponId::Nailgun => {
                    self.burst(x, y, 2, 230.0, 0.1, 1.8, rgb(0xFFE08A), true);
                }
                WeaponId::Tesla => {
                    self.burst(x, y, 4, 175.0, 0.16, 2.2, rgb(0x9BE7FF), true);
                    self.burst(x, y, 2, 100.0, 0.14, 2.0, rgb(0xFFF3A8), true);
                }
                WeaponId::Harpoon => {
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: 3.0,
                        r1: 17.0,
                        life: 0.14,
                        max: 0.14,
                        thick: 2.5,
                        color: rgb(0xFFE9C6),
                    });
                    self.burst(x, y, 3, 160.0, 0.16, 2.4, rgb(0xFFC98A), true);
                }
                _ => self.burst(x, y, 2, 150.0, 0.14, 2.6, rgb(0xFFE08A), true),
            },
            // Hammer and grinder slam the floor: a warm shock ring for the
            // hammer, a cold steel ring and a fan of sparks for the grinder.
            Event::Slam { x, y, radius, weapon } => {
                let grinder = weapon == WeaponId::Grinder;
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.28,
                    r1: radius,
                    life: if grinder { 0.24 } else { 0.22 },
                    max: if grinder { 0.24 } else { 0.22 },
                    thick: if grinder { 12.0 } else { 10.0 },
                    color: if grinder { rgb(0xD9E2EA) } else { rgb(0xFFC27A) },
                });
                self.rings.push(Ring {
                    x,
                    y,
                    r0: radius * 0.1,
                    r1: radius * 0.58,
                    life: 0.15,
                    max: 0.15,
                    thick: 4.0,
                    color: rgb(0xFFFFFF),
                });
                self.burst(x, y, 10, 220.0, 0.3, 3.0, rgb(0xFFB35C), true);
                if grinder {
                    // grit and sparks grinding out along the rim
                    self.burst(x, y, 6, 160.0, 0.36, 3.0, rgb(0x9FB2C2), false);
                    for k in 0..4 {
                        let a = k as f32 * 1.57 + x * 0.07;
                        self.spray(x + a.cos() * radius * 0.5, y + a.sin() * radius * 0.5,
                            2, 260.0, 0.2, 1.9, rgb(0xFFE08A), true, a, 0.35);
                    }
                }
                self.shake = self.shake.max(if grinder { 4.0 } else { 3.5 });
            }
            // The pipe wrench sweeps a steel arc, with a bright glint at the tip.
            Event::Swing { x, y, angle, half, range, weapon: _ } => {
                self.slashes.push(Slash {
                    x,
                    y,
                    angle,
                    half,
                    range,
                    life: 0.16,
                    max: 0.16,
                    color: rgb(0xE8F1F8),
                });
                let (tx, ty) = (x + angle.cos() * range * 0.85, y + angle.sin() * range * 0.85);
                self.burst(tx, ty, 4, 160.0, 0.2, 2.6, rgb(0xFFE08A), true);
                self.shake = self.shake.max(1.2);
            },
            // Thrown gear lands differently: a slag flask leaves a crawling
            // fire, the beacon pings a cyan ring and the drop anvil hits like
            // a ton of bricks with a dust shockwave.
            Event::Blast { x, y, radius, weapon } => match weapon {
                Some(WeaponId::Molotov) => {
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.2,
                        r1: radius,
                        life: 0.3,
                        max: 0.3,
                        thick: 14.0,
                        color: rgb(0xFF8A3C),
                    });
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.1,
                        r1: radius * 0.68,
                        life: 0.2,
                        max: 0.2,
                        thick: 8.0,
                        color: rgb(0xFFD166),
                    });
                    let count = ((radius / 4.2) as usize).clamp(12, 32);
                    self.burst(x, y, count, 230.0, 0.45, 4.2, rgb(0xFF9A3C), true);
                    self.burst(x, y, count / 2, 120.0, 0.6, 4.0, rgb(0x5A3A2A), false);
                    self.burst(x, y, 8, 70.0, 0.75, 2.6, rgb(0xFFD166), true);
                    self.blazes.push(Blaze {
                        x,
                        y,
                        r: radius * 0.82,
                        life: 0.95,
                        max: 0.95,
                    });
                    self.shake = self.shake.max(4.2);
                }
                Some(WeaponId::Beacon) => {
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.12,
                        r1: radius,
                        life: 0.42,
                        max: 0.42,
                        thick: 6.0,
                        color: rgb(0x5FD6EC),
                    });
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.05,
                        r1: radius * 0.62,
                        life: 0.26,
                        max: 0.26,
                        thick: 4.0,
                        color: rgb(0xE8FAFF),
                    });
                    self.burst(x, y, 14, 150.0, 0.5, 2.6, rgb(0x9BE7FF), true);
                    self.burst(x, y, 6, 60.0, 0.85, 2.0, rgb(0xFFFFFF), true);
                    self.shake = self.shake.max(3.0);
                }
                Some(WeaponId::Anvil) => {
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.25,
                        r1: radius,
                        life: 0.36,
                        max: 0.36,
                        thick: 16.0,
                        color: rgb(0xE8D8C0),
                    });
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: radius * 0.1,
                        r1: radius * 0.7,
                        life: 0.24,
                        max: 0.24,
                        thick: 9.0,
                        color: rgb(0xFFF1DC),
                    });
                    let count = ((radius / 5.0) as usize).clamp(14, 30);
                    self.burst(x, y, count, 260.0, 0.5, 4.6, rgb(0xC9B49A), false);
                    self.burst(x, y, 12, 200.0, 0.4, 3.0, rgb(0xFFD166), true);
                    self.shake = self.shake.max(9.0);
                }
                _ => {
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
            },
            Event::Arc { x0, y0, x1, y1 } => {
                self.beams.push(Beam {
                    x0,
                    y0,
                    x1,
                    y1,
                    width: 5.5,
                    life: 0.12,
                    max: 0.12,
                    color: rgb(0x9BE7FF),
                    kind: BeamKind::Arc,
                });
                self.burst(x1, y1, 4, 160.0, 0.16, 2.4, rgb(0xBFE6FF), true);
                self.burst(x1, y1, 2, 90.0, 0.12, 2.0, rgb(0xFFF3A8), true);
            }
            Event::ArcCrit { x0, y0, x1, y1 } => {
                self.beams.push(Beam {
                    x0,
                    y0,
                    x1,
                    y1,
                    width: 6.5,
                    life: 0.15,
                    max: 0.15,
                    color: rgb(0xBFE6FF),
                    kind: BeamKind::Arc,
                });
                self.burst(x1, y1, 5, 170.0, 0.18, 2.4, rgb(0xBFE6FF), true);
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
            // The drill pulses steel rings and throws metal shavings.
            Event::Pulse { x, y, radius, weapon: _ } => {
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 12.0,
                    r1: radius,
                    life: 0.22,
                    max: 0.22,
                    thick: 9.0,
                    color: rgb(0xE8F1F8),
                });
                self.rings.push(Ring {
                    x,
                    y,
                    r0: 6.0,
                    r1: radius * 0.55,
                    life: 0.14,
                    max: 0.14,
                    thick: 4.0,
                    color: rgb(0xFFFFFF),
                });
                self.burst(x, y, 8, 220.0, 0.28, 2.4, rgb(0xFFD166), true);
                self.burst(x, y, 6, 150.0, 0.36, 2.8, rgb(0x9FB2C2), false);
                self.shake = self.shake.max(2.0);
            }
            // Torch, railgun and pulse rifle each have their own beam.
            Event::Beam { x0, y0, x1, y1, width, weapon } => {
                let kind = match weapon {
                    WeaponId::Torch => BeamKind::Weld,
                    WeaponId::Pulse => BeamKind::Pulse,
                    _ => BeamKind::Rail,
                };
                let color = match kind {
                    BeamKind::Weld => rgb(0xFFD27A),
                    BeamKind::Pulse => rgb(0x5FD6EC),
                    _ => rgb(0x9BE7FF),
                };
                let life = if kind == BeamKind::Weld { 0.11 } else { 0.1 };
                self.beams.push(Beam { x0, y0, x1, y1, width, life, max: life, color, kind });
                match kind {
                    BeamKind::Weld => {
                        // welding sparks spraying off the contact point
                        self.spray(x1, y1, 4, 150.0, 0.2, 2.2, rgb(0xFFE08A), true, (y1 - y0).atan2(x1 - x0), 0.9);
                    }
                    BeamKind::Rail => {
                        self.burst(x0, y0, 3, 140.0, 0.16, 2.2, rgb(0xC9E9FF), true);
                        self.burst(x1, y1, 3, 170.0, 0.18, 2.4, rgb(0x9BE7FF), true);
                    }
                    BeamKind::Pulse => {
                        self.rings.push(Ring {
                            x: x1,
                            y: y1,
                            r0: 4.0,
                            r1: 22.0,
                            life: 0.16,
                            max: 0.16,
                            thick: 3.0,
                            color: rgb(0x5FD6EC),
                        });
                        self.burst(x1, y1, 3, 140.0, 0.18, 2.2, rgb(0x9BE7FF), true);
                    }
                    BeamKind::Arc => {}
                }
            }
            // Flamethrower orange fire or steam-cannon white billows.
            Event::Flame { x, y, angle, half, range, weapon } => {
                let kind = if weapon == WeaponId::SteamCannon { FlameKind::Steam } else { FlameKind::Fire };
                self.flames.push(Flame { x, y, angle, half, range, life: 0.13, max: 0.13, kind });
            }
            // What a projectile leaves where it lands, by weapon.
            Event::Impact { x, y, weapon } => match weapon {
                WeaponId::Rivet => {
                    self.burst(x, y, 3, 180.0, 0.16, 2.2, rgb(0xFFD08A), true);
                    self.burst(x, y, 1, 110.0, 0.2, 2.0, rgb(0xDDE7F0), false);
                }
                WeaponId::Cryo => {
                    // frost splinters on contact
                    self.burst(x, y, 5, 150.0, 0.22, 2.4, rgb(0xBFEFFF), true);
                    self.burst(x, y, 3, 110.0, 0.3, 2.6, rgb(0xFFFFFF), false);
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: 3.0,
                        r1: 14.0,
                        life: 0.14,
                        max: 0.14,
                        thick: 2.0,
                        color: rgb(0x8FE0FA),
                    });
                }
                WeaponId::Nailgun => self.burst(x, y, 2, 150.0, 0.12, 1.8, rgb(0xFFE08A), true),
                WeaponId::Tesla => {
                    self.burst(x, y, 3, 160.0, 0.16, 2.0, rgb(0x9BE7FF), true);
                    self.burst(x, y, 2, 90.0, 0.14, 2.4, rgb(0xFFF3A8), true);
                }
                WeaponId::Harpoon => {
                    self.rings.push(Ring {
                        x,
                        y,
                        r0: 4.0,
                        r1: 18.0,
                        life: 0.14,
                        max: 0.14,
                        thick: 2.5,
                        color: rgb(0xFFE9C6),
                    });
                    self.burst(x, y, 4, 190.0, 0.2, 2.4, rgb(0xFFC98A), true);
                }
                _ => {}
            },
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
        for blaze in self.blazes.iter_mut() {
            blaze.life -= dt;
        }
        self.blazes.retain(|blaze| blaze.life > 0.0);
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
        !self.slashes.is_empty()
            || !self.flames.is_empty()
            || !self.beams.is_empty()
            || !self.blazes.is_empty()
            || self.parts.iter().any(|part| part.glow)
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
            match flame.kind {
                FlameKind::Fire => {
                    // A jet of small puffs: golden by the nozzle, deep orange at the tip.
                    for step in 1..=7 {
                        let t = step as f32 / 7.0;
                        let distance = flame.range * t;
                        let (x, y) = (flame.x + flame.angle.cos() * distance, flame.y + flame.angle.sin() * distance);
                        let radius = (distance * flame.half.tan() * 0.55).max(3.0);
                        let color = gfx::mix(rgb(0xFFD27A), rgb(0xFF5A1F), t);
                        gfx::circle(x, y, radius, gfx::fade(color, 0.16 * alpha));
                    }
                    // sparks riding the jet
                    for k in 0..3 {
                        let t = (self.time * 5.0 + k as f32 * 0.37).fract() * 0.9 + 0.1;
                        let distance = flame.range * t;
                        let wob = (self.time * 17.0 + k as f32 * 2.3).sin() * 5.0;
                        let (x, y) = (
                            flame.x + flame.angle.cos() * distance - flame.angle.sin() * wob,
                            flame.y + flame.angle.sin() * distance + flame.angle.cos() * wob,
                        );
                        gfx::circle(x, y, 2.2, gfx::fade(rgb(0xFFE08A), 0.8 * alpha * (1.0 - t * 0.5)));
                    }
                }
                FlameKind::Steam => {
                    // A billow of white steam: puffs grow as they slow and fade.
                    for step in 1..=8 {
                        let t = step as f32 / 8.0;
                        let distance = flame.range * t;
                        let wob = (distance * 0.11 + flame.angle * 7.0 + self.time * 6.0).sin() * 3.5;
                        let (x, y) = (
                            flame.x + flame.angle.cos() * distance - flame.angle.sin() * wob,
                            flame.y + flame.angle.sin() * distance + flame.angle.cos() * wob,
                        );
                        let radius = (distance * flame.half.tan() * 0.66).max(3.0);
                        let color = gfx::mix(rgb(0xFFFFFF), rgb(0xBFE6FF), t);
                        gfx::circle(x, y, radius, gfx::fade(color, 0.2 * alpha));
                    }
                }
            }
        }
        // Lingering fire where a slag flask burst: flickering tongues crawl
        // around the pool, shrinking as the blaze dies down.
        for blaze in &self.blazes {
            let t = (blaze.life / blaze.max).clamp(0.0, 1.0);
            for k in 0..9 {
                let a = k as f32 * 2.4 + blaze.x * 0.11;
                let rr = blaze.r * (0.2 + 0.66 * ((k as f32 * 1.7 + 0.6).sin() * 0.5 + 0.5));
                let fx_ = blaze.x + a.cos() * rr;
                let fy_ = blaze.y + a.sin() * rr * 0.8;
                let flick = 0.5 + 0.5 * ((self.time * 11.0 + k as f32 * 1.9).sin());
                let rad = (6.5 + 4.5 * flick) * (0.55 + 0.45 * t);
                let tongue = gfx::mix(rgb(0xFFD166), rgb(0xFF5A1F), (k as f32 * 0.37).fract());
                gfx::circle(fx_, fy_, rad, gfx::fade(tongue, 0.28 * t));
                gfx::circle(fx_, fy_ - rad * 0.3, rad * 0.45, gfx::fade(rgb(0xFFF3B0), 0.5 * t * flick));
            }
        }
        for beam in &self.beams {
            let alpha = beam.life / beam.max;
            match beam.kind {
                BeamKind::Arc => {
                    // Jittering zigzag lightning for the arc welder and crit arcs.
                    let (dx, dy) = (beam.x1 - beam.x0, beam.y1 - beam.y0);
                    let length = dx.hypot(dy).max(1.0);
                    let (nx, ny) = (-dy / length, dx / length);
                    let segments = 5;
                    let mut prev = (beam.x0, beam.y0);
                    for i in 1..=segments {
                        let t = i as f32 / segments as f32;
                        let amp = if i == segments {
                            0.0
                        } else {
                            (length * 0.07).min(10.0)
                                * ((i as f32 * 2.7 + beam.x0 * 0.13 + self.time * 31.0).sin() * 0.65
                                    + 0.35 * (i as f32 * 4.1 + beam.y0 * 0.11).cos())
                        };
                        let p = (beam.x0 + dx * t + nx * amp, beam.y0 + dy * t + ny * amp);
                        gfx::line(prev.0, prev.1, p.0, p.1, beam.width * 1.5, gfx::fade(beam.color, 0.32 * alpha));
                        gfx::line(prev.0, prev.1, p.0, p.1, beam.width * 0.5, gfx::fade(rgb(0xFFFFFF), 0.9 * alpha));
                        prev = p;
                    }
                }
                BeamKind::Weld => {
                    // Torch: warm orange glow, golden body, white hot core and
                    // weld beads skittering at the contact point.
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 1.5, gfx::fade(rgb(0xFF8A3C), 0.34 * alpha));
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.72, gfx::fade(rgb(0xFFE08A), 0.82 * alpha));
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.28, gfx::fade(rgb(0xFFFFFF), 0.95 * alpha));
                    let (nx, ny) = (
                        -(beam.y1 - beam.y0) / (beam.x1 - beam.x0).hypot(beam.y1 - beam.y0).max(1.0),
                        (beam.x1 - beam.x0) / (beam.x1 - beam.x0).hypot(beam.y1 - beam.y0).max(1.0),
                    );
                    for k in 0..3 {
                        let off = ((self.time * 23.0 + k as f32 * 2.1).sin()) * 7.0;
                        gfx::circle(beam.x1 + nx * off, beam.y1 + ny * off, 2.0, gfx::fade(rgb(0xFFF3A8), 0.9 * alpha));
                    }
                }
                BeamKind::Rail => {
                    // Railgun: wide cold afterimage, cyan sheath, white core.
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 2.0, gfx::fade(rgb(0x3F7FB0), 0.22 * alpha));
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.9, gfx::fade(beam.color, 0.6 * alpha));
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.3, gfx::fade(rgb(0xFFFFFF), 0.95 * alpha));
                }
                BeamKind::Pulse => {
                    // Pulse rifle: teal beam with travelling rings.
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 1.5, gfx::fade(rgb(0x2AA6BE), 0.3 * alpha));
                    gfx::line(beam.x0, beam.y0, beam.x1, beam.y1, beam.width * 0.42, gfx::fade(rgb(0xD8FAFF), 0.9 * alpha));
                    for k in 0..4 {
                        let t = (k as f32 + 0.5) / 4.0;
                        let bx = beam.x0 + (beam.x1 - beam.x0) * t;
                        let by = beam.y0 + (beam.y1 - beam.y0) * t;
                        gfx::ring(bx, by, 3.0, 5.5, 0.0, 360.0, gfx::fade(rgb(0x5FD6EC), 0.7 * alpha));
                    }
                }
            }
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
