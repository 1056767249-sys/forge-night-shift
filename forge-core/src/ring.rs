//! Where the hovering weapons sit around the robot. Both the rules and the
//! drawing read the same placement, so a shot, beam, flame or flask leaves
//! from the very weapon its sprite is drawn on.

use crate::content::WeaponId;
use crate::sim::Run;
use std::f32::consts::TAU;

/// Most sprites the ring can hold: six carried weapons, saws taking several
/// slots each.
pub const MAX_HOVERS: usize = 32;

/// One hovering weapon sprite's placement for this frame.
#[derive(Clone, Copy, Debug)]
pub struct Hover {
    pub id: WeaponId,
    /// Index of the carried weapon this sprite belongs to (saw blades share one).
    pub owner: usize,
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub size: f32,
    pub glow: f32,
    pub dim: bool,
}

/// How far from the robot's middle a hovering weapon floats, in world units.
/// Hand tools hug the body; guns and thrown gear sit a little further out.
pub fn hover_radius(id: WeaponId) -> f32 {
    match id {
        WeaponId::Hammer | WeaponId::Wrench | WeaponId::Drill | WeaponId::Saw
        | WeaponId::Grinder => 43.0,
        WeaponId::Torch | WeaponId::Flamer | WeaponId::Nailgun | WeaponId::Rivet
        | WeaponId::SteamCannon | WeaponId::ArcWelder | WeaponId::Cryo
        | WeaponId::Tesla | WeaponId::Pulse | WeaponId::Beacon => 53.0,
        WeaponId::Rail | WeaponId::Harpoon | WeaponId::Molotov | WeaponId::Anvil => 61.0,
    }
}

pub fn is_melee(id: WeaponId) -> bool {
    matches!(id, WeaponId::Hammer | WeaponId::Wrench | WeaponId::Drill | WeaponId::Saw | WeaponId::Grinder)
}

/// Unit direction from (px, py) to the closest live slag within `max_range`.
fn aim_at(run: &Run, px: f32, py: f32, max_range: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32, f32)> = None;
    for enemy in &run.enemies {
        if enemy.dead {
            continue;
        }
        let (dx, dy) = (enemy.x - px, enemy.y - py);
        let distance = dx.hypot(dy) - enemy.radius;
        if distance > max_range {
            continue;
        }
        if best.map_or(true, |(nearest, _, _)| distance < nearest) {
            best = Some((distance, dx, dy));
        }
    }
    best.map(|(_, dx, dy)| {
        let length = dx.hypot(dy).max(1.0);
        (dx / length, dy / length)
    })
}

/// One carried weapon's hover placement. `kicked` forces the full recoil /
/// lunge pose, so a shot reports the exact spot its weapon is drawn at.
fn place_one(run: &Run, index: usize, kicked: bool) -> Option<Hover> {
    let weapon = run.player.weapons.get(index)?;
    if weapon.id == WeaponId::Saw {
        return None;
    }
    let (px, py) = (run.player.x, run.player.y);
    let count = run.player.weapons.len().max(1);
    let jammed = run.player.heat.is_jammed() || run.player.heat.is_overheated();
    let def = weapon.id.def();
    let time = run.elapsed;
    let size = 30.0 + weapon.level as f32 * 1.3;
    // Slow drift around the robot plus a private hover bob per weapon.
    let slot = TAU * index as f32 / count as f32;
    let drift = slot + 0.20 * (time * 0.7 + index as f32 * 0.9).sin();
    let base_r = hover_radius(weapon.id) + 2.5 * (time * 2.2 + index as f32 * 1.3).sin();
    // How much of the last shot is still "kicking" (1 at the shot, 0 by ready).
    let kick = if kicked {
        1.0
    } else if def.cooldown > 0.0 {
        (weapon.cd / def.cooldown).clamp(0.0, 1.0).powi(3)
    } else {
        0.0
    };
    let (rx, ry) = (drift.cos(), drift.sin());
    let radius = if is_melee(weapon.id) {
        base_r + kick * 13.0
    } else {
        base_r - kick * 7.0
    };
    let (x, y) = (px + rx * radius, py + ry * radius);
    // The weapon points at the closest slag from where it floats; with none
    // in reach it keeps its drift direction and swings a little as it scans.
    let aim = if jammed {
        None
    } else {
        aim_at(run, x, y, def.range.max(260.0))
    };
    let (ux, uy) = aim.unwrap_or((rx, ry));
    let rot = if is_melee(weapon.id) {
        let wobble = (time * 9.0 + index as f32 * 1.9).sin() * 7.0;
        uy.atan2(ux).to_degrees() + wobble
    } else {
        let scan = if aim.is_some() {
            0.0
        } else {
            (time * 1.8 + index as f32).sin() * 10.0
        };
        uy.atan2(ux).to_degrees() + scan
    };
    Some(Hover {
        id: weapon.id,
        owner: index,
        x,
        y,
        rot,
        size,
        glow: 0.10 + 0.22 * kick,
        dim: jammed,
    })
}

/// The hover placement of one carried weapon (not a saw blade), as it is
/// drawn this frame. `kicked` asks for the recoil pose right after firing.
pub fn hover(run: &Run, index: usize, kicked: bool) -> Option<Hover> {
    place_one(run, index, kicked)
}

/// Fills `out` with every hovering weapon sprite of the frame and returns how
/// many were written. Saws orbit on their own wider ring; every other weapon
/// keeps a drifting slot around the robot. `kicked` names the carried weapon
/// that has just fired, so its sprite shows the full recoil.
pub fn place(run: &Run, kicked: Option<usize>, out: &mut [Hover]) -> usize {
    let weapons = &run.player.weapons;
    let (px, py) = (run.player.x, run.player.y);
    let jammed = run.player.heat.is_jammed() || run.player.heat.is_overheated();
    let mut placed = 0;
    for (index, weapon) in weapons.iter().enumerate() {
        if placed >= out.len() {
            break;
        }
        if weapon.id == WeaponId::Saw {
            let blades = weapon.id.count_at(weapon.level);
            let reach = weapon.id.reach_at(weapon.level);
            for n in 0..blades {
                if placed >= out.len() {
                    break;
                }
                let angle = run.orbit + TAU * n as f32 / blades as f32;
                out[placed] = Hover {
                    id: weapon.id,
                    owner: index,
                    x: px + angle.cos() * reach,
                    y: py + angle.sin() * reach,
                    rot: (run.orbit * 260.0).to_degrees() + n as f32 * 37.0,
                    size: 32.0 + weapon.level as f32,
                    glow: 0.15,
                    dim: jammed,
                };
                placed += 1;
            }
            continue;
        }
        if let Some(slot) = place_one(run, index, kicked == Some(index)) {
            out[placed] = slot;
            placed += 1;
        }
    }
    placed
}
