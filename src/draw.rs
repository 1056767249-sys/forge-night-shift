//! Everything on screen: the foundry floor, the robot, the slag, the HUD and
//! every menu. The rules decide what is true; this file only draws it.

use crate::demo::Demo;
use crate::fx::{enemy_colors, Fx};
use crate::gfx::{self, rgb, Align, View, H, W};
use crate::perf;
use crate::sprites;
use crate::weapon_art;
use forge_core::content::{
    set_counts, set_tier, Rarity, WeaponId, ARENA_H, ARENA_W, CHARACTERS, LAST_WAVE, MAX_DANGER,
    MAX_WEAPONS, MAX_WEAPON_LEVEL, PLAYER_RADIUS, UNLOCKS, WEAPON_SETS,
};
use forge_core::game::{Game, Phase, Pick, TitleItem};
use forge_core::hazards::{Hazard, HazardKind};
use forge_core::heat::{HEAT_MAX, VENT_MIN};
use forge_core::items::{self as item_rules, ItemGlyph};
use forge_core::ring;
use forge_core::shop::{repair_cost, BuyOutcome, OfferKind};
use forge_core::sim::{Enemy, Pickup, PickupKind, Run, EMERGE_TIME};
use forge_core::waves::WaveKind;
use forge_core::text::{tr, Key, Lang};
use raylib_sys::{self as ffi, Camera2D, Color};
use std::cell::OnceCell;
use std::f32::consts::{PI, TAU};

const PANEL: u32 = 0x241D19;
const PANEL_HI: u32 = 0x332A24;
const LINE: u32 = 0x4A3D34;
const TEXT: u32 = 0xF2E9E1;
const DIM: u32 = 0xA79B90;
const HOT: u32 = 0xE0662A;
const FLAME: u32 = 0xFF8A3C;
const GOLD: u32 = 0xFFD166;
const RED: u32 = 0xE5484D;
const STEAM: u32 = 0xBFE6FF;
const INK: u32 = 0x1A0E08;

/// Canvas pixels per world unit: the panel shows about 700 × 520 units of
/// floor, so the robot reads at nearly forty pixels on the R36S panel.
const WORLD: f32 = 0.92;

/// Draws whatever phase the game is in, in canvas pixels.
pub fn frame(game: &Game, fx: &Fx, view: View, demo: Option<&Demo>) {
    gfx::begin(view);
    match game.phase {
        Phase::Wave => {
            world(game, fx, view);
            gfx::canvas(view);
            hud(game, fx);
            if game.paused {
                pause_menu(game);
            }
        }
        Phase::Title => title(game, fx, view, demo),
        Phase::Character => character(game, fx),
        Phase::LevelUp => level_up(game, fx),
        Phase::Shop => shop(game, fx),
        Phase::Results => results(game, fx),
        Phase::Unlocks => unlocks(game, fx),
    }
    gfx::end();
}

/// The wave as it looks in `view`: the floor and everything on it, then the HUD.
pub fn game_frame(game: &Game, fx: &Fx, view: View) {
    gfx::begin(view);
    world(game, fx, view);
    gfx::canvas(view);
    hud(game, fx);
    gfx::end();
}

// ---- The wave ----------------------------------------------------------

fn world(game: &Game, fx: &Fx, view: View) {
    let Some(run) = game.run.as_ref() else {
        backdrop(fx.time, view.cw, view.ch);
        return;
    };
    let shake = fx.offset();
    let half_w = view.cw / 2.0 / WORLD;
    let half_h = view.ch / 2.0 / WORLD;
    let (px, py) = (run.player.x, run.player.y);
    let camera = Camera2D {
        offset: gfx::v(
            view.ox + (view.cw / 2.0 + shake.0) * view.zoom,
            view.oy + (view.ch / 2.0 + shake.1) * view.zoom,
        ),
        target: gfx::v(
            px.clamp(half_w, (ARENA_W - half_w).max(half_w)),
            py.clamp(half_h, (ARENA_H - half_h).max(half_h)),
        ),
        rotation: 0.0,
        zoom: WORLD * view.zoom,
    };
    unsafe { ffi::BeginMode2D(camera) };
    gfx::clear_lights();
    draw_field(run, fx);
    unsafe { ffi::EndMode2D() };
}

/// One run's floor and everything on it, drawn in whatever camera is set up.
/// Shared by the live wave and the little demo playing beside the title menu.
fn draw_field(run: &Run, fx: &Fx) {
    floor(fx.time);
    for hazard in &run.hazards {
        hazard_shape(hazard, fx.time);
    }
    for pickup in &run.pickups {
        pickup_shape(pickup, fx.time);
    }
    for enemy in &run.enemies {
        enemy_shape(enemy, fx.time);
    }
    player_shape(run, fx.time);
    weapon_ring(run);
    lobs(run);
    for bullet in &run.bullets {
        bullet_shape(bullet, fx.time);
    }
    for bullet in &run.enemy_bullets {
        gfx::circle(bullet.x, bullet.y, bullet.radius + 3.2, rgb(0x4A0F1E));
        gfx::circle(bullet.x, bullet.y, bullet.radius + 0.8, rgb(0xFF5C7A));
        gfx::circle(bullet.x - 1.0, bullet.y - 1.2, bullet.radius * 0.35, rgb(0xFFD9E2));
    }
    fx.draw_alpha();
    // One additive pass for the floor light, every glowing creature, the
    // player, hovering weapons and the effects, instead of one blend-mode
    // switch per light source.
    if gfx::has_lights() || fx.has_light() {
        gfx::additive(|| {
            gfx::flush_lights();
            fx.draw_light();
        });
    }
    fx.draw_notes();
}

/// Warms the cached textures (floor, backdrop, every creature frame and
/// weapon icon) before the first wave, so nothing uploads mid-fight.
pub fn preload() {
    let _ = floor_texture();
    let _ = backdrop_texture();
    sprites::preload();
}

// The foundry floor is static, so it is baked once into a texture. A frame
// then draws one quad instead of dozens of lines and gradient circles.
thread_local! {
    static FLOOR_TEX: OnceCell<ffi::Texture2D> = const { OnceCell::new() };
}

const FLOOR_TILE: i32 = 80;

fn floor_texture() -> ffi::Texture2D {
    FLOOR_TEX.with(|cell| {
        *cell.get_or_init(|| unsafe {
            let w = ARENA_W as i32;
            let h = ARENA_H as i32;
            let mut img = ffi::GenImageColor(w, h, rgb(0x1A1512));

            // Steel plates: alternating shade, seam, bevel and rivets.
            let tile = FLOOR_TILE;
            for gy in 0..(h / tile + 1) {
                for gx in 0..(w / tile + 1) {
                    let x = gx * tile;
                    let y = gy * tile;
                    let base = if (gx + gy) % 2 == 0 { rgb(0x221B17) } else { rgb(0x1E1815) };
                    ffi::ImageDrawRectangle(&mut img, x + 2, y + 2, tile - 4, tile - 4, base);
                    // top/left bevel highlight, bottom/right shadow
                    ffi::ImageDrawRectangle(&mut img, x + 2, y + 2, tile - 4, 2, rgb(0x2E251F));
                    ffi::ImageDrawRectangle(&mut img, x + 2, y + 2, 2, tile - 4, rgb(0x2E251F));
                    ffi::ImageDrawRectangle(&mut img, x + 2, y + tile - 4, tile - 4, 2, rgb(0x16110E));
                    ffi::ImageDrawRectangle(&mut img, x + tile - 4, y + 2, 2, tile - 4, rgb(0x16110E));
                    // rivets in each corner
                    for (rx, ry) in [(x + 8, y + 8), (x + tile - 8, y + 8), (x + 8, y + tile - 8), (x + tile - 8, y + tile - 8)] {
                        ffi::ImageDrawCircle(&mut img, rx, ry, 2, rgb(0x3A2E26));
                        ffi::ImageDrawCircle(&mut img, rx - 1, ry - 1, 1, rgb(0x504034));
                    }
                }
            }

            // Central furnace motif: concentric brass rings and a dark core.
            let (cx, cy) = (w / 2, h / 2);
            for (radius, color) in [
                (136i32, rgb(0x3A2A20)),
                (126, rgb(0x4A3526)),
                (88, rgb(0x3A2A20)),
                (80, rgb(0x4A3526)),
            ] {
                draw_ring_img(&mut img, cx, cy, radius, 4, color);
            }
            // radial ticks on the outer ring
            for n in 0..24 {
                let a = n as f32 * TAU / 24.0;
                let (s, c) = (a.sin(), a.cos());
                let (x0, y0) = (cx as f32 + s * 107.0, cy as f32 + c * 107.0);
                let (x1, y1) = (cx as f32 + s * 120.0, cy as f32 + c * 120.0);
                ffi::ImageDrawLineEx(&mut img, gfx::v(x0, y0), gfx::v(x1, y1), 3, rgb(0x3A2A20));
            }
            // warm scorch in the very centre
            for ring in (0..72).rev().step_by(5) {
                let t = ring as f32 / 72.0;
                let shade = gfx::mix(rgb(0x3A2015), rgb(0x1A1512), t);
                ffi::ImageDrawCircle(&mut img, cx, cy, ring, shade);
            }

            // Hazard-striped rim.
            let rim = 12;
            for x in (0..w).step_by(40) {
                let color = if (x / 40) % 2 == 0 { rgb(0x7A4322) } else { rgb(0x2A1B12) };
                ffi::ImageDrawRectangle(&mut img, x, 0, 40, rim, color);
                ffi::ImageDrawRectangle(&mut img, x, h - rim, 40, rim, color);
            }
            for y in (0..h).step_by(40) {
                let color = if (y / 40) % 2 == 0 { rgb(0x7A4322) } else { rgb(0x2A1B12) };
                ffi::ImageDrawRectangle(&mut img, 0, y, rim, 40, color);
                ffi::ImageDrawRectangle(&mut img, w - rim, y, rim, 40, color);
            }

            let texture = ffi::LoadTextureFromImage(img);
            ffi::UnloadImage(img);
            ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            texture
        })
    })
}

fn draw_ring_img(img: &mut ffi::Image, cx: i32, cy: i32, r: i32, thick: i32, color: Color) {
    // Cheap raster ring: four bounding bands; good enough for baked decoration.
    unsafe {
        ffi::ImageDrawCircle(img, cx, cy, r, color);
        ffi::ImageDrawCircle(img, cx, cy, r - thick, rgb(0x1A1512));
    }
}

fn floor(time: f32) {
    let tex = floor_texture();
    unsafe {
        ffi::DrawTexture(tex, 0, 0, gfx::rgb(0xFFFFFF));
    }
    // Only the furnace's slow breathing light stays dynamic.
    let (cx, cy) = (ARENA_W / 2.0, ARENA_H / 2.0);
    let pulse = 0.5 + 0.5 * (time * 1.6).sin();
    if !perf::is_low() {
        gfx::light(cx, cy, 180.0, gfx::fade(rgb(0xFF6A2A), 0.06 + 0.05 * pulse));
    }
}

/// A floor hazard: molten pools, driven belts and coolant spills. Kept low
/// contrast so the robot and slag still read on the small handheld panel,
/// with just a slow pulse of light on the high tier.
fn hazard_shape(hazard: &Hazard, time: f32) {
    let (x, y, r) = (hazard.x, hazard.y, hazard.r);
    match hazard.kind {
        HazardKind::Lava => {
            // Dark crust ring, then a molten core with a slow breathing glow.
            gfx::circle(x, y, r, rgb(0x2A1109));
            gfx::circle(x, y, r - 7.0, rgb(0x5A2010));
            gfx::circle(x, y, r - 15.0, rgb(0x8A3212));
            let pulse = 0.5 + 0.5 * (time * 2.1 + x * 0.02).sin();
            gfx::circle(x, y, r - 24.0, gfx::mix(rgb(0xB24313), rgb(0xE0662A), pulse));
            // A few crust cracks, fixed to the hazard so they do not swim.
            for i in 0..5 {
                let a = i as f32 * TAU / 5.0 + x * 0.01;
                let (dx, dy) = (a.cos(), a.sin());
                gfx::line(
                    x + dx * (r - 30.0),
                    y + dy * (r - 30.0),
                    x + dx * (r - 8.0),
                    y + dy * (r - 8.0),
                    3.0,
                    rgb(0x30160C),
                );
            }
            if !perf::is_low() {
                gfx::light(x, y, r * 1.15, gfx::fade(rgb(0xFF6A2A), 0.05 + 0.045 * pulse));
            }
        }
        HazardKind::Conveyor => {
            // Steel oval with an inner lane, then arrow chevrons scroll along
            // the belt direction to make the push direction unmistakable.
            gfx::circle(x, y, r, rgb(0x141519));
            gfx::circle_lines(x, y, r - 2.0, 5.0, rgb(0x4A5058));
            gfx::circle(x, y, r - 8.0, rgb(0x23262C));
            let (dx, dy) = hazard.dir;
            let nx = -dy; // perpendicular, for the width of each chevron
            let ny = dx;
            let scroll = (time * 46.0) % 40.0;
            for slot in -2..=2 {
                let along = slot as f32 * 40.0 + scroll - r;
                // Skip chevrons outside the round belt.
                if along.abs() > r - 18.0 || along < -r + 18.0 {
                    continue;
                }
                let (ax, ay) = (x + dx * along, y + dy * along);
                let tip = 12.0;
                let wing = 15.0;
                let (tx, ty) = (ax + dx * tip, ay + dy * tip);
                let (l1x, l1y) = (ax - dx * tip + nx * wing, ay - dy * tip + ny * wing);
                let (l2x, l2y) = (ax - dx * tip - nx * wing, ay - dy * tip - ny * wing);
                let c = gfx::fade(rgb(0xE0A94A), 0.85);
                gfx::line(l1x, l1y, tx, ty, 4.0, c);
                gfx::line(l2x, l2y, tx, ty, 4.0, c);
            }
        }
        HazardKind::Coolant => {
            // Cool blue-green pool, concentric ripple rings drifting slowly.
            gfx::circle(x, y, r, rgb(0x0B2226));
            gfx::circle(x, y, r - 6.0, rgb(0x12383C));
            let pulse = 0.5 + 0.5 * (time * 1.7 + y * 0.02).sin();
            gfx::circle(x, y, r - 14.0, gfx::mix(rgb(0x1A5559), rgb(0x2E8A86), pulse));
            for i in 0..3 {
                let rr = (r - 22.0) * (0.35 + 0.22 * i as f32) + pulse * 4.0;
                gfx::circle_lines(x, y, rr, 2.0, gfx::fade(rgb(0x9FE8DF), 0.35));
            }
            gfx::poly(x, y, 3, 6.0, -90.0, rgb(0xCFEFEA));
            if !perf::is_low() {
                gfx::light(x, y, r * 1.05, gfx::fade(rgb(0x6FE0D6), 0.045 + 0.03 * pulse));
            }
        }
    }
}

fn pickup_shape(pickup: &Pickup, time: f32) {
    if pickup.taken {
        return;
    }
    let (x, y) = (pickup.x, pickup.y);
    let bob = (time * 3.2 + x * 0.03).sin() * 1.9;
    match pickup.kind {
        PickupKind::Scrap => gfx::poly(x, y, 4, 6.6, 45.0, rgb(GOLD)),
        PickupKind::Heart => {
            let (hx, hy) = (x, y - 1.4 + bob);
            gfx::light(hx, hy, 18.0, gfx::fade(rgb(0xFF5C7A), 0.25));
            gfx::circle(hx - 3.8, hy - 2.4, 4.4, rgb(0xFF5C7A));
            gfx::circle(hx + 3.8, hy - 2.4, 4.4, rgb(0xFF5C7A));
            gfx::poly(hx, hy + 4.2, 4, 6.0, 45.0, rgb(0xFF5C7A));
            gfx::circle(hx - 4.8, hy - 3.6, 1.6, rgb(0xFFD9E2));
        }
        PickupKind::Crate => {
            let (cx, cy) = (x, y + bob);
            gfx::light(cx, cy, 24.0, gfx::fade(rgb(GOLD), 0.22));
            gfx::rrect(cx - 10.0, cy - 10.0, 20.0, 20.0, 3.5, rgb(0x8A5A2E));
            gfx::rrect_lines(cx - 10.0, cy - 10.0, 20.0, 20.0, 3.5, 2.0, rgb(GOLD));
            gfx::rect(cx - 10.0, cy - 1.8, 20.0, 3.6, rgb(0x4A2E16));
            gfx::rect(cx - 1.8, cy - 10.0, 3.6, 20.0, rgb(0x4A2E16));
            gfx::poly(cx, cy, 4, 3.6, 45.0, rgb(0xFFE08A));
        }
    }
}

/// A tiny pictograph for an item, drawn with the core shapes.
fn item_glyph(glyph: ItemGlyph, cx: f32, cy: f32, r: f32, color: Color) {
    match glyph {
        ItemGlyph::Bolt => gfx::poly(cx, cy, 3, r * 0.95, -90.0, color),
        ItemGlyph::Heart => {
            gfx::circle(cx - r * 0.36, cy - r * 0.12, r * 0.46, color);
            gfx::circle(cx + r * 0.36, cy - r * 0.12, r * 0.46, color);
            gfx::poly(cx, cy + r * 0.3, 4, r * 0.6, 45.0, color);
        }
        ItemGlyph::Boot => {
            gfx::rect(cx - r * 0.35, cy - r * 0.8, r * 0.5, r * 1.05, color);
            gfx::rect(cx - r * 0.35, cy + r * 0.25, r * 1.0, r * 0.45, color);
        }
        ItemGlyph::Flask => {
            gfx::rect(cx - r * 0.2, cy - r * 0.85, r * 0.4, r * 0.5, color);
            gfx::circle(cx, cy + r * 0.2, r * 0.6, color);
        }
        ItemGlyph::Shield => gfx::poly(cx, cy, 5, r * 0.9, -90.0, color),
        ItemGlyph::Gear => {
            gfx::ring(cx, cy, r * 0.5, r * 0.85, 0.0, 360.0, color);
            gfx::circle(cx, cy, r * 0.24, color);
        }
        ItemGlyph::Magnet => {
            gfx::poly(cx, cy, 3, r * 0.9, 90.0, color);
            gfx::circle(cx, cy - r * 0.22, r * 0.3, rgb(PANEL));
        }
        ItemGlyph::Fan => gfx::poly(cx, cy, 3, r * 0.9, 0.0, color),
        ItemGlyph::Coin => {
            gfx::circle(cx, cy, r * 0.72, color);
            gfx::ring(cx, cy, r * 0.42, r * 0.55, 0.0, 360.0, rgb(PANEL));
        }
        ItemGlyph::Star => {
            gfx::poly(cx, cy, 4, r * 0.92, 0.0, color);
            gfx::poly(cx, cy, 4, r * 0.45, 45.0, color);
        }
        ItemGlyph::Wrench => {
            gfx::line(cx - r * 0.6, cy + r * 0.6, cx + r * 0.45, cy - r * 0.45, r * 0.38, color);
            gfx::ring(cx + r * 0.5, cy - r * 0.5, r * 0.24, r * 0.54, 0.0, 300.0, color);
        }
        ItemGlyph::Scope => {
            gfx::ring(cx, cy, r * 0.5, r * 0.86, 0.0, 360.0, color);
            gfx::rect(cx - r * 0.9, cy - r * 0.1, r * 1.8, r * 0.2, color);
        }
    }
}

fn glyph_color(glyph: ItemGlyph) -> Color {
    match glyph {
        ItemGlyph::Bolt => rgb(GOLD),
        ItemGlyph::Heart => rgb(0xFF7A9A),
        ItemGlyph::Boot => rgb(0x9AD8FF),
        ItemGlyph::Flask => rgb(0x8FF5D2),
        ItemGlyph::Shield => rgb(STEAM),
        ItemGlyph::Gear => rgb(0xFFB35C),
        ItemGlyph::Magnet => rgb(FLAME),
        ItemGlyph::Fan => rgb(0x9BE7FF),
        ItemGlyph::Coin => rgb(GOLD),
        ItemGlyph::Star => rgb(0xFFE08A),
        ItemGlyph::Wrench => rgb(TEXT),
        ItemGlyph::Scope => rgb(0x8FF5D2),
    }
}

/// One creature's pose for this frame: which sprite frame to show, how far it
/// lifts off the floor, its tilt in degrees and its vertical squash.
struct Motion {
    frame: usize,
    bob: f32,
    tilt: f32,
    squash: f32,
}

/// The eight-beat creature dance: neutral, lean left, neutral, swell up,
/// neutral, lean right, neutral, settle. A blink lands on top of any beat.
const BEATS: [usize; 8] = [0, 1, 0, 4, 0, 3, 0, 5];

/// Picks the current beat frame from the eight-step loop unless the creature
/// is due for a blink (frame 2) right now.
fn cycle_frame(clock: f32, fps: f32, blink: bool) -> usize {
    if blink {
        2
    } else {
        BEATS[((clock * fps * 1.35) as i32).rem_euclid(8) as usize]
    }
}

/// Every slag creature moves in its own way: slimes squish and hop, cinders
/// bounce, sparks spin, brutes stomp, shields rock, splitters wobble and
/// embers drift. The beat comes from the game clock plus the enemy id so a
/// crowd never moves in lockstep.
fn enemy_motion(enemy: &Enemy, time: f32) -> Motion {
    use forge_core::EnemyKind::*;
    let id = enemy.id as f32;
    let t = time + id * 0.37;
    let r = enemy.radius;
    // A quick blink once every couple of seconds, staggered per creature.
    let blink = ((time * 0.43 + id * 0.29).fract()) < 0.06;
    match enemy.kind {
        Slag => {
            let s = (t * 6.2).sin();
            Motion {
                frame: cycle_frame(t, 6.0, blink),
                bob: -s.abs() * r * 0.16,
                tilt: (t * 3.1).sin() * 4.0,
                squash: 1.0 + s * 0.07,
            }
        }
        Cinder => {
            let s = (t * 7.4).sin();
            Motion {
                frame: cycle_frame(t, 8.0, blink),
                bob: -s.abs() * r * 0.32,
                tilt: (t * 4.1).sin() * 5.0,
                squash: 1.0 + 0.08 * (t * 7.4 + 1.1).sin(),
            }
        }
        Spark => {
            // A live spark never sits still: it spins and crackles.
            Motion {
                frame: [0, 1, 4, 0, 3, 5][((t * 13.0) as i32).rem_euclid(6) as usize],
                bob: (t * 5.6).sin() * r * 0.12,
                tilt: (t * 250.0) % 360.0,
                squash: 1.0 + 0.08 * (t * 11.0).sin(),
            }
        }
        Brute => {
            // Slow, heavy stomping, leaning from side to side.
            let stomp = (t * 4.4).sin();
            Motion {
                frame: cycle_frame(t, 4.5, blink),
                bob: -stomp.abs() * r * 0.14,
                tilt: (t * 2.2).sin() * 3.5,
                squash: 1.0 + 0.045 * (t * 8.8 + 0.7).sin(),
            }
        }
        Molten => {
            let s = (t * 3.3).sin();
            Motion {
                frame: cycle_frame(t, 4.0, blink),
                bob: -s * r * 0.06,
                tilt: (t * 1.7).sin() * 2.5,
                squash: 1.0 + 0.05 * s,
            }
        }
        Shield => {
            // Marches with a stiff rock, like a heavy tin toy.
            let s = (t * 5.2).sin();
            Motion {
                frame: cycle_frame(t, 5.0, blink),
                bob: -s.abs() * r * 0.09,
                tilt: (t * 2.6).sin() * 5.5,
                squash: 1.0 + 0.035 * (t * 10.4).sin(),
            }
        }
        Splitter => {
            // Trembles, about to burst.
            let s = (t * 6.8).sin();
            Motion {
                frame: cycle_frame(t, 7.0, blink),
                bob: -s.abs() * r * 0.12,
                tilt: s * 8.0,
                squash: 1.0 + 0.05 * (t * 6.8 + 0.8).sin(),
            }
        }
        Ember => {
            // Floats and sways like a little paper lantern.
            let s = (t * 2.6).sin();
            Motion {
                frame: cycle_frame(t, 4.0, blink),
                bob: s * r * 0.22,
                tilt: (t * 1.3).sin() * 3.5,
                squash: 1.0 + 0.04 * (t * 2.6 + 1.0).sin(),
            }
        }
        Boss => Motion { frame: 0, bob: 0.0, tilt: 0.0, squash: 1.0 },
    }
}

fn enemy_shape(enemy: &Enemy, time: f32) {
    if enemy.kind == forge_core::EnemyKind::Boss {
        boss_shape(enemy, time);
        return;
    }
    let (_, hot) = enemy_colors(enemy.kind);
    let (x, r) = (enemy.x, enemy.radius);
    let mut motion = enemy_motion(enemy, time);
    // Newly spawned slag pop up out of the floor, and a creature that just
    // attacked holds its lunge pose for a beat.
    let emerge = (enemy.age / EMERGE_TIME).clamp(0.0, 1.0);
    let pop = 1.0 - (1.0 - emerge) * (1.0 - emerge);
    if emerge < 1.0 {
        motion.frame = 6;
        motion.squash = 0.55 + 0.45 * pop + 0.10 * (emerge * PI).sin();
        motion.bob += (1.0 - pop) * r * 0.55;
    } else if enemy.lunge > 0.0 {
        motion.frame = 7;
    }
    let y = enemy.y + motion.bob;
    // Spark, molten slag and the two glowing creatures carry a small light.
    match enemy.kind {
        forge_core::EnemyKind::Spark | forge_core::EnemyKind::Molten => {
            let flicker = 0.5 + 0.5 * (time * 9.0 + enemy.id as f32).sin();
            gfx::light(x, y, r * perf::pick(2.3, 1.8), gfx::fade(hot, 0.24 + 0.12 * flicker));
        }
        forge_core::EnemyKind::Cinder => {
            let flicker = 0.5 + 0.5 * (time * 8.0 + enemy.id as f32).sin();
            gfx::light(x, y, r * perf::pick(1.9, 1.5), gfx::fade(hot, 0.16 + 0.1 * flicker));
        }
        forge_core::EnemyKind::Ember => {
            let breathe = 0.5 + 0.5 * (time * 2.6 + enemy.id as f32 * 0.7).sin();
            gfx::light(x, y, r * perf::pick(2.2, 1.8), gfx::fade(hot, 0.18 + 0.12 * breathe));
        }
        _ => {}
    }
    // Status effects: burning slag glow ember-orange, chilled slag frost-blue.
    if enemy.burn > 0.0 {
        let flicker = 0.6 + 0.4 * (time * 13.0 + enemy.id as f32 * 1.7).sin();
        gfx::light(x, y - r * 0.2, r * perf::pick(2.0, 1.6), gfx::fade(rgb(0xFF7A2A), 0.24 * flicker));
    }
    if enemy.chill > 0.0 {
        let flicker = 0.7 + 0.3 * (time * 9.0 + enemy.id as f32).sin();
        gfx::light(x, y, r * perf::pick(2.1, 1.7), gfx::fade(rgb(0x8FE0FA), 0.26 * flicker));
    }
    // A sprite is a little larger than the collision circle so the art reads.
    let d = r * 3.0 * (0.74 + 0.26 * pop);
    if enemy.elite {
        let pulse = 0.5 + 0.5 * (time * 5.0 + enemy.id as f32).sin();
        // Outside the sprite's own footprint (diameter 3r) so the gold hoop reads as a whole ring.
        if !perf::is_low() {
            gfx::light(x, y, r * 2.9, gfx::fade(rgb(GOLD), 0.2 + 0.16 * pulse));
        }
        gfx::ring(x, y, r * 1.62, r * 1.78, 0.0, 360.0, gfx::fade(rgb(GOLD), 0.78 + 0.22 * pulse));
        gfx::ring(x, y, r * 1.84, r * 1.92, 0.0, 360.0, gfx::fade(rgb(0xFFFFFF), 0.35 + 0.3 * pulse));
        // Two sparks chasing each other round the hoop.
        for k in 0..2 {
            let a = time * 3.2 + enemy.id as f32 + k as f32 * PI;
            gfx::light(x + a.cos() * r * 1.77, y + a.sin() * r * 1.77, 8.0, gfx::fade(rgb(0xFFFFFF), 0.75));
        }
    }
    sprites::draw_anim_ex(
        sprites::enemy(enemy.kind),
        motion.frame,
        x,
        y,
        d,
        motion.tilt,
        motion.squash,
        gfx::rgb(0xFFFFFF),
        enemy.flash,
    );
    // Embers rise off burning slag; pale ice shards orbit a chilled one.
    if enemy.burn > 0.0 {
        for k in 0..perf::pick(3u32, 2u32) {
            let seed = enemy.id as f32 * 1.9 + k as f32 * 3.3;
            let rise = (time * 2.6 + seed).fract();
            let ex = x + (seed * 1.7 + k as f32 * 5.0).sin() * r * 0.7;
            let ey = y - r * 0.5 - rise * r * 1.5;
            gfx::circle(ex, ey, 2.8 * (1.0 - rise * 0.6), gfx::fade(rgb(0xFFC24A), 0.85 * (1.0 - rise)));
            gfx::circle(ex, ey, 1.3 * (1.0 - rise * 0.6), gfx::fade(rgb(0xFFF3B0), 0.9 * (1.0 - rise)));
        }
    }
    if enemy.chill > 0.0 {
        for k in 0..2 {
            let a = time * 1.8 + k as f32 * PI + enemy.id as f32;
            let sx = x + a.cos() * r * 1.25;
            let sy = y + a.sin() * r * 0.8 - r * 0.1;
            gfx::poly(sx, sy, 4, 3.4, a.to_degrees() * 2.0, gfx::fade(rgb(0xDFF6FF), 0.9));
            gfx::circle(sx, sy, 1.3, rgb(0xFFFFFF));
        }
    }
}

/// Each projectile carries its own look: a steel bolt with a warm tail, an
/// ice splinter trailing frost, a thin hot nail, a crackling tesla orb or a
/// long harpoon with a rope trail.
fn bullet_shape(bullet: &forge_core::sim::Bullet, time: f32) {
    let speed = bullet.vx.hypot(bullet.vy).max(1.0);
    let (ux, uy) = (bullet.vx / speed, bullet.vy / speed);
    let (nx, ny) = (-uy, ux);
    let (x, y) = (bullet.x, bullet.y);
    let hot = if bullet.crit { rgb(0xFFFFFF) } else { rgb(0xFFE08A) };
    match bullet.weapon {
        WeaponId::Rivet => {
            gfx::line(x - ux * 20.0, y - uy * 20.0, x, y, 3.4, gfx::fade(rgb(0xFFB35C), 0.5));
            gfx::line(x - ux * 10.0, y - uy * 10.0, x, y, 2.2, gfx::fade(rgb(0xFFE08A), 0.8));
            gfx::circle(x, y, 3.6, if bullet.crit { rgb(0xFFFFFF) } else { rgb(0xE8F1F8) });
            gfx::circle(x - ux * 1.2, y - uy * 1.2, 1.9, hot);
        }
        WeaponId::Cryo => {
            gfx::line(x - ux * 26.0, y - uy * 26.0, x, y, 4.2, gfx::fade(rgb(0x8FE0FA), 0.32));
            gfx::line(x - ux * 13.0, y - uy * 13.0, x, y, 2.0, gfx::fade(rgb(0xE8FAFF), 0.8));
            let spin = (ux.atan2(uy)).to_degrees();
            gfx::poly(x, y, 4, 6.2, spin, if bullet.crit { rgb(0xFFFFFF) } else { rgb(0xBFF1FF) });
            gfx::poly(x, y, 4, 3.0, spin, rgb(0xFFFFFF));
            gfx::circle(x - nx * 3.2, y - ny * 3.2, 1.4, gfx::fade(rgb(0xFFFFFF), 0.85));
        }
        WeaponId::Nailgun => {
            gfx::line(x - ux * 16.0, y - uy * 16.0, x, y, 2.2, gfx::fade(rgb(0xFFD166), 0.6));
            gfx::circle(x, y, 2.8, hot);
            gfx::line(x, y, x + ux * 5.0, y + uy * 5.0, 1.4, rgb(0xFFFFFF));
        }
        WeaponId::Tesla => {
            gfx::circle(x, y, 7.0, gfx::fade(rgb(0x5FD6EC), 0.32));
            gfx::circle(x, y, 4.2, rgb(0x9BE7FF));
            gfx::circle(x, y, 2.2, rgb(0xFFFFFF));
            for k in 0..2 {
                let a = time * 43.0 + k as f32 * 1.7 + bullet.x * 0.1;
                let (jx, jy) = (nx * a.sin() * 4.8, ny * a.sin() * 4.8);
                gfx::line(
                    x - ux * 4.0 + jx,
                    y - uy * 4.0 + jy,
                    x + ux * 4.0 - jx,
                    y + uy * 4.0 - jy,
                    1.2,
                    gfx::fade(rgb(0xE8FAFF), 0.85),
                );
            }
        }
        WeaponId::Harpoon => {
            gfx::line(x - ux * 34.0, y - uy * 34.0, x - ux * 8.0, y - uy * 8.0, 2.4, gfx::fade(rgb(0xC9A46A), 0.55));
            gfx::line(x - ux * 16.0, y - uy * 16.0, x + ux * 2.0, y + uy * 2.0, 4.0, rgb(0xC9D6E2));
            gfx::line(x - ux * 16.0, y - uy * 16.0, x + ux * 2.0, y + uy * 2.0, 1.6, rgb(0xFFFFFF));
            gfx::poly(x + ux * 3.0, y + uy * 3.0, 3, 6.0, ux.atan2(uy).to_degrees(), rgb(0xFFE9C6));
            gfx::circle(x + ux * 5.0, y + uy * 5.0, 1.6, rgb(0xFFFFFF));
        }
        _ => {
            gfx::line(x - ux * 20.0, y - uy * 20.0, x, y, 3.4, gfx::fade(rgb(GOLD), 0.55));
            gfx::circle(x, y, bullet.radius, hot);
        }
    }
}

fn boss_shape(enemy: &Enemy, time: f32) {
    let (_, hot) = enemy_colors(enemy.kind);
    let rage = enemy.phase as f32;
    // The furnace heart beats faster and hits harder with every phase.
    let beat = 2.0 + rage * 1.6;
    let pulse = 0.5 + 0.5 * (time * beat).sin();
    let (x, r) = (enemy.x, enemy.radius);
    // From the second phase on the whole frame trembles with barely held fire.
    let quake = if enemy.phase >= 2 { 0.8 + 0.35 * rage } else { 0.0 };
    let jx = (time * 41.0).sin() * quake;
    let jy = (time * 33.0 + 1.3).sin() * quake * 0.6;
    let bob = (time * beat * 0.5).sin() * r * 0.03;
    let tilt = (time * 1.7).sin() * 1.4 + (time * 29.0).sin() * quake * 1.3;
    let emerge = (enemy.age / EMERGE_TIME).clamp(0.0, 1.0);
    let pop = 1.0 - (1.0 - emerge) * (1.0 - emerge);
    let squash = (1.0 + 0.045 * (time * beat).sin()) * (0.7 + 0.3 * pop);
    let y = enemy.y + bob + jy;
    gfx::light(x + jx, y, r * perf::pick(2.6, 2.2), gfx::fade(hot, 0.18 + 0.2 * pulse));
    // The furnace-heart keeps a pulsing core halo over its pixel face.
    gfx::ring(x + jx, y, r * 1.02, r * 1.12, 0.0, 360.0, gfx::fade(hot, 0.4 + 0.4 * pulse));
    // Embers spiralling up off its crown.
    for k in 0..perf::pick(6u32, 4u32) {
        let seed = k as f32 * 1.7;
        let rise = (time * (0.55 + 0.06 * (k % 3) as f32) + seed * 0.31).fract();
        let a = time * 1.3 + seed;
        let ex = x + jx + a.cos() * r * (1.15 - rise * 0.35);
        let ey = y - r * 0.95 - rise * r * 0.9 + a.sin() * 5.0;
        let life = (1.0 - rise).min(rise * 6.0).clamp(0.0, 1.0);
        gfx::light(ex, ey, 5.0 + 3.0 * life, gfx::fade(rgb(0xFFB35C), 0.6 * life));
    }
    let frame = [0, 1, 2, 3, 4, 5, 6, 7][((time * (5.0 + rage * 1.5)) as i32).rem_euclid(8) as usize];
    let d = r * 2.8 * (0.7 + 0.3 * pop);
    sprites::draw_anim_ex(
        sprites::enemy(forge_core::EnemyKind::Boss),
        frame,
        x + jx,
        y,
        d,
        tilt,
        squash,
        gfx::rgb(0xFFFFFF),
        enemy.flash,
    );
}

fn player_shape(run: &Run, time: f32) {
    let player = &run.player;
    let (x, y) = (player.x, player.y);
    let heat = player.heat.value / HEAT_MAX;
    let dazed = player.heat.is_jammed() || player.heat.is_overheated();
    let overdriven = player.heat.is_overdriven();
    let core = if dazed {
        rgb(RED)
    } else if overdriven {
        rgb(0xFFFFFF)
    } else {
        gfx::mix(rgb(0xFFB35C), rgb(0xFF4A2A), heat)
    };
    // Robot animation: a wince right after a hit, a stretched burst while the
    // steam vents, idle breathing with a blink, a waddling walk, excited hops
    // while overdriven and a dizzy shiver when the furnace jams.
    let (frame, bob, tilt, squash) = if player.hurt_anim > 0.0 {
        let k = (player.hurt_anim / 0.26).clamp(0.0, 1.0);
        (7, 0.8 * k, -player.facing.0 * 7.0 * k, 0.955 + 0.045 * (1.0 - k))
    } else if player.vent_anim > 0.0 {
        let k = (player.vent_anim / 0.30).clamp(0.0, 1.0);
        (6, -k * 1.6, 0.0, 1.0 + 0.08 * k)
    } else if dazed {
        (4, 0.6, (time * 31.0).sin() * 3.2, 0.965 + 0.01 * (time * 18.0).sin())
    } else if overdriven {
        let hop = (time * 12.0).sin();
        (
            [5, 1, 5, 0][((time * 12.0) as usize) % 4],
            -hop.abs() * 2.0,
            player.facing.0 * 5.0,
            1.0 + 0.06 * hop,
        )
    } else if player.moving {
        let step = (time * 9.0).sin();
        (
            [1, 0, 2, 0][((time * 9.0) as usize) % 4],
            -step.abs() * 1.4,
            player.facing.0 * 5.0,
            1.0 + 0.04 * step,
        )
    } else {
        let blink = (time * 0.42).fract() < 0.055;
        (
            if blink { 3 } else { 0 },
            (time * 2.4).sin() * 0.9,
            0.0,
            1.0 + 0.018 * (time * 2.4).sin(),
        )
    };
    // Ground shadow keeps the sprite planted in the foundry; it tightens as it hops.
    let body = PLAYER_RADIUS * 3.55;
    let shadow = body * 0.43 * (1.0 + bob * 0.03);
    gfx::ellipse(x, y + PLAYER_RADIUS * 1.28, shadow, PLAYER_RADIUS * 0.42, gfx::fade(rgb(0x000000), 0.35));
    if overdriven {
        let flicker = 0.35 + 0.15 * (time * 10.0).sin();
        gfx::light(x, y, perf::pick(44.0, 35.0), gfx::fade(rgb(FLAME), flicker));
    } else if heat > 0.3 && !dazed {
        gfx::light(x, y, 19.0 + 17.0 * heat, gfx::fade(core, 0.35 * heat));
    }
    let d = body;
    sprites::draw_anim_ex(
        sprites::player(run.character),
        frame,
        x,
        y + bob,
        d,
        tilt,
        squash,
        gfx::rgb(0xFFFFFF),
        0.0,
    );
    // A little puff of steam at the heels on every footfall.
    if player.moving && !dazed && !overdriven {
        let stride = (time * 9.0) % PI;
        if stride < 0.5 {
            let life = 1.0 - stride / 0.5;
            let side = if ((time * 9.0 / PI) as usize) % 2 == 0 { -1.0 } else { 1.0 };
            gfx::light(x + side * 9.0, y + PLAYER_RADIUS * 1.15, 5.0 + 3.6 * life, gfx::fade(rgb(0xFFE2B8), 0.3 * life));
        }
    }
    // Heat gauge lives on the robot: a ring that fills as the furnace heats.
    if heat > 0.02 {
        gfx::ring(x, y, PLAYER_RADIUS + 7.0, PLAYER_RADIUS + 10.0, -90.0, -90.0 + 360.0 * heat, core);
    }
    if dazed {
        gfx::ring(x, y, PLAYER_RADIUS + 11.0, PLAYER_RADIUS + 14.0, 0.0, 360.0, gfx::fade(rgb(RED), 0.6));
    }
}

/// The weapons the robot carries, floating around it like little sparks
/// hover off a welder: melee tools hug the body and lunge at a target, guns
/// and thrown gear kick back and swing round to aim. Saws keep their own
/// wider orbit, where their teeth actually bite.
fn weapon_ring(run: &Run) {
    let mut hovers = [ring::Hover {
        id: WeaponId::Hammer,
        owner: 0,
        x: 0.0,
        y: 0.0,
        rot: 0.0,
        size: 0.0,
        glow: 0.0,
        dim: true,
    }; ring::MAX_HOVERS];
    let placed = ring::place(run, None, &mut hovers);

    // Soft underglow, batched into one additive pass, then the icons on top.
    let active = &hovers[..placed];
    for hover in active {
        // The light tier only lights a tool that just kicked back, so idle
        // hovering weapons cost no fill.
        if !hover.dim && (!perf::is_low() || hover.glow > 0.14) {
            gfx::light(hover.x, hover.y, hover.size * 0.82, gfx::fade(rgb(0xFFB35C), hover.glow));
        }
    }
    for hover in active {
        let tint = if hover.dim { rgb(0x6E645E) } else { rgb(0xFFFFFF) };
        sprites::draw_rot(weapon_art::sprite(hover.id), hover.x, hover.y, hover.size, hover.rot, tint);
    }
}

/// Thrown gear in flight: a flask or anvil arcs toward its target while a
/// ring on the floor marks the blast it is about to make.
fn lobs(run: &Run) {
    for lob in &run.lobs {
        let p = (lob.t / lob.dur).clamp(0.0, 1.0);
        let x = lob.x0 + (lob.x1 - lob.x0) * p;
        let y = lob.y0 + (lob.y1 - lob.y0) * p;
        let distance = (lob.x1 - lob.x0).hypot(lob.y1 - lob.y0);
        let lift = (p * PI).sin() * (34.0 + distance * 0.2);
        // Landing marker takes the weapon's own colour: fire for the flask,
        // cyan for the beacon, pale steel for the anvil.
        let hot = match lob.weapon {
            WeaponId::Molotov => rgb(0xFF7A2F),
            WeaponId::Beacon => rgb(0x5FD6EC),
            WeaponId::Anvil => rgb(0xE8D8C0),
            _ => rgb(0xFFD166),
        };
        gfx::ring(
            lob.x1,
            lob.y1,
            lob.radius * (1.0 - 0.22 * p),
            lob.radius,
            0.0,
            360.0,
            gfx::fade(hot, 0.14 + 0.34 * p),
        );
        if lob.weapon == WeaponId::Anvil {
            // the anvil shows a second inner ring: it hits the whole circle
            gfx::ring(
                lob.x1,
                lob.y1,
                lob.radius * 0.55 * (1.0 - 0.22 * p),
                lob.radius * 0.55,
                0.0,
                360.0,
                gfx::fade(hot, 0.10 + 0.2 * p),
            );
        } else if lob.weapon == WeaponId::Beacon {
            // beacon pulses a crosshair tick as it falls
            let tick = 8.0 + 6.0 * p;
            gfx::line(lob.x1 - tick, lob.y1, lob.x1 + tick, lob.y1, 1.6, gfx::fade(hot, 0.5 + 0.4 * p));
            gfx::line(lob.x1, lob.y1 - tick, lob.x1, lob.y1 + tick, 1.6, gfx::fade(hot, 0.5 + 0.4 * p));
        }
        gfx::ellipse(x, y, 10.0 - 3.2 * p, 4.0, gfx::fade(rgb(0x000000), 0.35));
        sprites::draw_rot(
            weapon_art::sprite(lob.weapon),
            x,
            y - lift,
            30.0 + lob.radius * 0.045,
            p * 520.0,
            rgb(0xFFFFFF),
        );
        gfx::light(x, y - lift, 20.0, gfx::fade(hot, 0.25));
    }
}

// ---- The HUD -----------------------------------------------------------

fn hud(game: &Game, fx: &Fx) {
    let Some(run) = game.run.as_ref() else {
        return;
    };
    let lang = game.lang;
    let player = &run.player;
    if fx.hurt > 0.0 {
        gfx::rect(0.0, 0.0, W, H, gfx::fade(rgb(RED), fx.hurt * 1.3));
    }

    // Health and scrap.
    let hp = (player.hp / player.max_hp).clamp(0.0, 1.0);
    gfx::rrect(10.0, 10.0, 174.0, 18.0, 5.0, rgb(0x0E0B0A));
    gfx::rrect(12.0, 12.0, 170.0 * hp, 14.0, 4.0, rgb(RED));
    let hp_text = format!("{} / {}", player.hp.ceil() as i32, player.max_hp.round() as i32);
    gfx::text_outlined(&hp_text, 97.0, 12.0, 12.0, rgb(TEXT), rgb(INK), 1.5, Align::Center);
    scrap(player.materials, 12.0, 34.0, 14.0);

    // Wave and clock, or the boss's health.
    let title = if run.wave > LAST_WAVE {
        format!("{} {}  +{}", tr(lang, Key::HudWave), run.wave, run.danger)
    } else {
        format!("{} {}/{}", tr(lang, Key::HudWave), run.wave, LAST_WAVE)
    };
    gfx::text_outlined(&title, W / 2.0, 8.0, 16.0, rgb(TEXT), rgb(INK), 2.0, Align::Center);
    if let Some(boss) = run.boss() {
        let fraction = (boss.hp / boss.max_hp).clamp(0.0, 1.0);
        gfx::rrect(W / 2.0 - 133.0, 30.0, 266.0, 14.0, 5.0, rgb(0x0E0B0A));
        gfx::rrect(W / 2.0 - 131.0, 32.0, 262.0 * fraction, 10.0, 3.0, rgb(0xFF5A2A));
        gfx::text_outlined(tr(lang, Key::HudBoss), W / 2.0, 44.0, 11.0, rgb(TEXT), rgb(INK), 1.5, Align::Center);
    } else {
        let seconds = run.time_left.max(0.0).ceil() as i32;
        let clock = format!("{}:{:02}", seconds / 60, seconds % 60);
        gfx::text_outlined(&clock, W / 2.0, 28.0, 20.0, rgb(GOLD), rgb(INK), 2.0, Align::Center);
    }
    // What kind of night this is, and how hard the danger dial is turned.
    match run.def.kind {
        WaveKind::Swarm => {
            gfx::text_outlined(tr(lang, Key::HudSwarm), W / 2.0, 54.0, 12.0, rgb(FLAME), rgb(INK), 1.5, Align::Center);
        }
        WaveKind::Treasure => {
            gfx::text_outlined(tr(lang, Key::HudTreasure), W / 2.0, 54.0, 12.0, rgb(GOLD), rgb(INK), 1.5, Align::Center);
        }
        WaveKind::Standard => {
            let elites = forge_core::waves::elite_count(run.wave);
            if elites > 0 && run.boss().is_none() {
                let label = format!("{} x{elites}", tr(lang, Key::HudElite));
                gfx::text_outlined(&label, W / 2.0, 54.0, 12.0, rgb(GOLD), rgb(INK), 1.5, Align::Center);
            }
        }
    }
    if run.danger > 0 {
        let label = format!("{} D{}", tr(lang, Key::DangerLabel), run.danger);
        gfx::text_outlined(&label, 12.0, 54.0, 12.0, rgb(FLAME), rgb(INK), 1.5, Align::Left);
    }

    // Weapon slots.
    let size = 30.0;
    let gap = 4.0;
    let x0 = W - 10.0 - MAX_WEAPONS as f32 * (size + gap) + gap;
    for slot in 0..MAX_WEAPONS {
        let x = x0 + slot as f32 * (size + gap);
        gfx::rrect(x, 10.0, size, size, 5.0, rgb(PANEL));
        gfx::rrect_lines(x, 10.0, size, size, 5.0, 1.5, rgb(LINE));
        if let Some(weapon) = player.weapons.get(slot) {
            weapon_icon(weapon.id, x + size / 2.0, 10.0 + size / 2.0 - 2.0, 0.9, rgb(TEXT));
            for level in 0..MAX_WEAPON_LEVEL {
                let lit = level < weapon.level;
                gfx::rect(
                    x + 4.0 + level as f32 * 4.6,
                    10.0 + size - 5.0,
                    3.4,
                    3.0,
                    if lit { rgb(GOLD) } else { rgb(0x3A2F28) },
                );
            }
        }
    }

    // The bolts and bits bolted on, as little chips under the weapon slots.
    let items = &run.items;
    if !items.is_empty() {
        let (chip, gap) = (14.0, 2.0);
        let total = items.len() as f32 * (chip + gap) - gap;
        let x0 = (W - 12.0 - total).max(180.0);
        for (index, item) in items.iter().enumerate() {
            if x0 + (index as f32 + 1.0) * (chip + gap) > W - 8.0 {
                break;
            }
            let x = x0 + index as f32 * (chip + gap);
            let cy = 66.0;
            gfx::rrect(x, cy - chip / 2.0, chip, chip, 3.0, rgb(PANEL));
            gfx::rrect_lines(x, cy - chip / 2.0, chip, chip, 3.0, 1.0, rgb(LINE));
            let glyph = item.def().glyph;
            item_glyph(glyph, x + chip / 2.0, cy, 5.2, glyph_color(glyph));
        }
    }

    heat_gauge(lang, run, fx.time);
    if run.wave == 1 && run.elapsed < 14.0 {
        gfx::text_outlined(tr(lang, Key::HintMove), 12.0, 452.0, 13.0, rgb(DIM), rgb(INK), 1.5, Align::Left);
    }
}

fn heat_gauge(lang: Lang, run: &Run, time: f32) {
    let heat = &run.player.heat;
    let (x, y, w, h) = (170.0, 448.0, 300.0, 16.0);
    let fraction = (heat.value / HEAT_MAX).clamp(0.0, 1.0);
    let jammed = heat.is_jammed();
    let overheated = heat.is_overheated();
    let fill = if jammed || overheated {
        rgb(RED)
    } else if heat.is_overdriven() {
        rgb(0xFFFFFF)
    } else {
        gfx::mix(rgb(GOLD), rgb(0xFF4A2A), fraction)
    };
    gfx::rrect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 6.0, rgb(0x0E0B0A));
    gfx::rrect(x, y, w * fraction, h, 4.0, fill);
    if heat.is_overdriven() {
        let glow = 0.25 + 0.15 * (time * 12.0).sin();
        gfx::additive(|| gfx::rrect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 5.0, gfx::fade(rgb(FLAME), glow)));
    }
    let tick = x + w * VENT_MIN / HEAT_MAX;
    gfx::rect(tick - 1.0, y - 5.0, 2.0, h + 10.0, rgb(TEXT));
    gfx::text_outlined(tr(lang, Key::HudHeat), x - 8.0, y + 1.0, 13.0, rgb(DIM), rgb(INK), 1.5, Align::Right);

    let (label, color, blink) = if jammed {
        (tr(lang, Key::HudJammed), rgb(RED), true)
    } else if overheated {
        (tr(lang, Key::HudOverheated), rgb(RED), true)
    } else if heat.is_overdriven() {
        (tr(lang, Key::HudOverdrive), rgb(GOLD), false)
    } else if heat.can_vent() {
        (tr(lang, Key::HintVent), rgb(STEAM), true)
    } else if heat.vent_cd > 0.0 {
        (tr(lang, Key::HudVentCooling), rgb(DIM), false)
    } else {
        (tr(lang, Key::HudVentCharging), rgb(DIM), false)
    };
    if !blink || (time * 4.0).sin() > -0.3 {
        gfx::text_outlined(label, x + w / 2.0, y - 22.0, 14.0, color, rgb(INK), 1.5, Align::Center);
    }
}

fn scrap(amount: i32, x: f32, y: f32, size: f32) {
    gfx::poly(x + 5.0, y + size * 0.55, 4, size * 0.42, 45.0, rgb(GOLD));
    gfx::text_outlined(&amount.to_string(), x + size + 2.0, y, size, rgb(TEXT), rgb(INK), 1.5, Align::Left);
}

/// Draws a weapon's cute pixel icon centred on (cx, cy); `s` scales it and
/// `color`'s alpha lets the shop dim what the robot cannot afford.
fn weapon_icon(id: WeaponId, cx: f32, cy: f32, s: f32, color: Color) {
    let tint = Color { r: 255, g: 255, b: 255, a: color.a };
    sprites::draw_rot(weapon_art::sprite(id), cx, cy, 22.0 * s, 0.0, tint);
}

// ---- Menus -------------------------------------------------------------

/// The menu backdrop is static: the gradient and the huge furnace glow are
/// baked once into one texture, so a menu frame draws a single opaque quad
/// instead of a gradient quad plus a canvas-sized additive glow (overdraw
/// that cost the handheld real time every frame). Only the embers move.
const BACKDROP_W: i32 = 640;
const BACKDROP_H: i32 = 480;

thread_local! {
    static BACKDROP_TEX: OnceCell<ffi::Texture2D> = const { OnceCell::new() };
}

fn backdrop_texture() -> ffi::Texture2D {
    BACKDROP_TEX.with(|cell| {
        *cell.get_or_init(|| unsafe {
            let mut img = ffi::GenImageColor(BACKDROP_W, BACKDROP_H, rgb(0x0E0B0A));
            let top = rgb(0x1C1411);
            let bottom = rgb(0x0E0B0A);
            let glow = rgb(HOT);
            let (cx, cy) = (BACKDROP_W as f32 / 2.0, BACKDROP_H as f32 + 80.0);
            let radius = BACKDROP_W as f32 * 0.55;
            for y in 0..BACKDROP_H {
                let t = y as f32 / (BACKDROP_H - 1) as f32;
                let base = gfx::mix(top, bottom, t);
                for x in 0..BACKDROP_W {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let d = (dx * dx + dy * dy).sqrt() / radius;
                    let mut c = base;
                    if d < 1.0 {
                        let fall = (1.0 - d) * (1.0 - d);
                        let a = fall * 0.22;
                        c.r = (c.r as f32 + glow.r as f32 * a).min(255.0) as u8;
                        c.g = (c.g as f32 + glow.g as f32 * a).min(255.0) as u8;
                        c.b = (c.b as f32 + glow.b as f32 * a).min(255.0) as u8;
                    }
                    ffi::ImageDrawPixel(&mut img, x, y, c);
                }
            }
            let texture = ffi::LoadTextureFromImage(img);
            ffi::UnloadImage(img);
            ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            texture
        })
    })
}

/// The locker room behind every menu: a dark hall with embers drifting up.
pub fn backdrop(time: f32, cw: f32, ch: f32) {
    let texture = backdrop_texture();
    let source = ffi::Rectangle {
        x: 0.0,
        y: 0.0,
        width: BACKDROP_W as f32,
        height: BACKDROP_H as f32,
    };
    let dest = ffi::Rectangle {
        x: 0.0,
        y: 0.0,
        width: cw,
        height: ch,
    };
    unsafe {
        ffi::DrawTexturePro(
            texture,
            source,
            dest,
            gfx::v(0.0, 0.0),
            0.0,
            gfx::rgb(0xFFFFFF),
        );
    }
    let embers = perf::pick(26u32, 12);
    gfx::additive(|| {
        for i in 0..embers {
            let seed = i as f32 * 0.618;
            let speed = 12.0 + (i % 7) as f32 * 4.0;
            let x = (seed * 1.37).fract() * cw + (time * 0.6 + seed).sin() * 12.0;
            let y = ch + 20.0 - (time * speed + seed * 40.0) % (ch + 40.0);
            let size = 5.0 + (i % 3) as f32 * 2.5;
            gfx::glow(x, y, size, gfx::fade(rgb(0xFF7A2F), 0.5));
        }
    });
}

fn panel(x: f32, y: f32, w: f32, h: f32) {
    gfx::rrect(x, y, w, h, 10.0, gfx::fade(rgb(PANEL), 0.94));
    gfx::rrect_lines(x, y, w, h, 10.0, 2.0, rgb(LINE));
}

fn heading(lang: Lang, key: Key, y: f32) {
    gfx::text_outlined(tr(lang, key), W / 2.0, y, 26.0, rgb(FLAME), rgb(INK), 2.5, Align::Center);
}

fn footer_key(lang: Lang, key: Key) {
    gfx::text(tr(lang, key), W / 2.0, 456.0, 13.0, rgb(DIM), Align::Center);
}

fn footer(lang: Lang) {
    footer_key(lang, Key::HintMenu);
}

fn title(game: &Game, fx: &Fx, view: View, demo: Option<&Demo>) {
    backdrop(fx.time, W, H);
    let lang = game.lang;

    // ---- Left column: the title, the menu and the records ------------------
    const LX: f32 = 144.0; // centre of the menu column
    let title_text = tr(lang, Key::GameTitle);
    let mut title_size = 34.0;
    while title_size > 20.0 && gfx::measure(title_text, title_size) > 250.0 {
        title_size -= 1.0;
    }
    gfx::text_outlined(title_text, LX, 44.0, title_size, rgb(FLAME), rgb(INK), 2.5, Align::Center);
    gfx::text_wrapped(
        tr(lang, Key::GameTagline),
        LX - 126.0,
        92.0,
        252.0,
        12.5,
        16.5,
        rgb(DIM),
        Align::Center,
    );

    let items = game.title_items();
    for (index, item) in items.iter().enumerate() {
        let y = 170.0 + index as f32 * 42.0;
        let selected = index == game.cursor.min(items.len().saturating_sub(1));
        gfx::rrect(18.0, y - 7.0, 252.0, 34.0, 8.0, if selected { rgb(HOT) } else { rgb(PANEL) });
        gfx::rrect_lines(
            18.0,
            y - 7.0,
            252.0,
            34.0,
            8.0,
            1.5,
            if selected { rgb(GOLD) } else { rgb(LINE) },
        );
        let label = match item {
            TitleItem::Start => tr(lang, Key::MenuStart),
            TitleItem::Continue => tr(lang, Key::MenuContinue),
            TitleItem::Daily => tr(lang, Key::MenuDaily),
            TitleItem::Unlocks => tr(lang, Key::MenuUnlocks),
        };
        gfx::text(label, LX, y, 18.0, if selected { rgb(INK) } else { rgb(TEXT) }, Align::Center);
    }

    let line = format!(
        "{} {}     {} {}",
        tr(lang, Key::HudCores),
        game.meta.cores,
        tr(lang, Key::HudBest),
        game.meta.best_wave
    );
    gfx::text(&line, LX, 358.0, 14.0, rgb(GOLD), Align::Center);
    if let Some(_seed) = game.daily_seed() {
        let daily = format!(
            "{} {}   {} {}",
            tr(lang, Key::MenuDaily),
            forge_core::daily::label(game.daily_day),
            tr(lang, Key::ResultsDailyBest),
            game.daily_best()
        );
        gfx::text(&daily, LX, 382.0, 11.5, rgb(STEAM), Align::Center);
    }
    gfx::text(tr(lang, Key::HintMenu), LX, 450.0, 11.0, rgb(DIM), Align::Center);

    // ---- Right panel: the self-playing demo --------------------------------
    if let Some(demo) = demo {
        demo_panel(demo, lang, view, 292.0, 22.0, 336.0, 434.0);
    }
}

/// The demo panel on the right of the title screen: the little self-playing
/// run seen through its own clipped, zoomed camera, framed like a foundry
/// window with a pulsing "live" tag in the corner.
fn demo_panel(demo: &Demo, lang: Lang, view: View, x0: f32, y0: f32, w: f32, h: f32) {
    let run = demo.run();
    let fx = &demo.fx;
    // bezel behind the picture
    gfx::rrect(x0 - 5.0, y0 - 5.0, w + 10.0, h + 10.0, 10.0, rgb(PANEL));

    // the camera framing the demo robot inside the panel rectangle
    const ZOOM: f32 = 0.62;
    let half_w = w / 2.0 / ZOOM;
    let half_h = h / 2.0 / ZOOM;
    let (px, py) = (run.player.x, run.player.y);
    let camera = Camera2D {
        offset: gfx::v(
            view.ox + (x0 + w / 2.0) * view.zoom,
            view.oy + (y0 + h / 2.0) * view.zoom,
        ),
        target: gfx::v(
            px.clamp(half_w, (ARENA_W - half_w).max(half_w)),
            py.clamp(half_h, (ARENA_H - half_h).max(half_h)),
        ),
        rotation: 0.0,
        zoom: ZOOM * view.zoom,
    };

    // clip the world to the panel so it can never spill over the menu
    let clip_x = (view.ox + x0 * view.zoom).round() as i32;
    let clip_y = (view.oy + y0 * view.zoom).round() as i32;
    let clip_w = (w * view.zoom).round() as i32;
    let clip_h = (h * view.zoom).round() as i32;
    unsafe {
        ffi::BeginScissorMode(clip_x, clip_y, clip_w, clip_h);
        ffi::BeginMode2D(camera);
    }
    gfx::clear_lights();
    draw_field(run, fx);
    unsafe {
        ffi::EndMode2D();
        ffi::EndScissorMode();
    }
    // EndMode2D wipes the transform, so step back into canvas pixels before
    // drawing the bezel and tags on top.
    gfx::canvas(view);

    // frame drawn on top, so the rounded corners mask the clipped picture
    gfx::rrect_lines(x0 - 5.0, y0 - 5.0, w + 10.0, h + 10.0, 10.0, 3.0, rgb(HOT));

    // "live" pill in the top-left corner: a pulsing dot and the label
    let label = tr(lang, Key::MenuDemo);
    let lw = gfx::measure(label, 12.0);
    gfx::rrect(x0 + 8.0, y0 + 8.0, lw + 36.0, 22.0, 8.0, gfx::fade(rgb(INK), 0.74));
    gfx::rrect_lines(x0 + 8.0, y0 + 8.0, lw + 36.0, 22.0, 8.0, 1.0, gfx::fade(rgb(HOT), 0.8));
    let pulse = 0.5 + 0.5 * (fx.time * 3.4).sin();
    gfx::circle(x0 + 19.0, y0 + 19.0, 3.4 + 1.2 * pulse, gfx::fade(rgb(FLAME), 0.4 + 0.3 * pulse));
    gfx::circle(x0 + 19.0, y0 + 19.0, 3.0, rgb(FLAME));
    gfx::text(label, x0 + 28.0, y0 + 12.5, 12.0, rgb(TEXT), Align::Left);

    // the wave the demo is playing, top-right
    let wave = format!("{} {}", tr(lang, Key::HudWave), run.wave);
    let ww = gfx::measure(&wave, 12.0);
    gfx::rrect(x0 + w - ww - 26.0, y0 + 8.0, ww + 18.0, 22.0, 8.0, gfx::fade(rgb(INK), 0.74));
    gfx::text(&wave, x0 + w - 16.0, y0 + 12.5, 12.0, rgb(GOLD), Align::Right);
}

fn character(game: &Game, fx: &Fx) {
    backdrop(fx.time, W, H);
    let lang = game.lang;
    heading(lang, Key::PickCharacter, 12.0);
    // Danger picker: D0 through D3, with the best wave reached at each level.
    let label = format!("{}:", tr(lang, Key::DangerLabel));
    gfx::text(&label, 176.0, 55.0, 15.0, rgb(GOLD), Align::Right);
    for level in 0..=MAX_DANGER {
        let x = 190.0 + level as f32 * 52.0;
        let selected = level == game.danger;
        gfx::rrect(x, 47.0, 46.0, 30.0, 6.0, if selected { rgb(HOT) } else { rgb(PANEL) });
        gfx::rrect_lines(x, 47.0, 46.0, 30.0, 6.0, 2.0, if selected { rgb(GOLD) } else { rgb(LINE) });
        gfx::text(
            &format!("D{level}"),
            x + 23.0,
            53.0,
            15.0,
            if selected { rgb(INK) } else { rgb(TEXT) },
            Align::Center,
        );
    }
    let best = if game.daily_active {
        format!(
            "{} {}  {} {}",
            tr(lang, Key::MenuDaily),
            forge_core::daily::label(game.daily_day),
            tr(lang, Key::ResultsDailyBest),
            game.daily_best()
        )
    } else {
        format!(
            "{} D{}: {}",
            tr(lang, Key::HudBest),
            game.danger,
            game.meta.best_at(game.danger)
        )
    };
    gfx::text(&best, W - 24.0, 55.0, 14.0, rgb(DIM), Align::Right);

    // Eight robots now: four columns by two rows of compact cards, so every
    // crew member fits on the small handheld panel without a third row.
    let cols = 4;
    let gap = 8.0;
    let margin = 16.0;
    let w = (W - margin * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let h = 164.0;
    for (index, id) in CHARACTERS.iter().enumerate() {
        let def = id.def();
        let col = index % cols;
        let row = index / cols;
        let x = margin + col as f32 * (w + gap);
        let y = 84.0 + row as f32 * (h + gap);
        let selected = index == game.cursor.min(CHARACTERS.len().saturating_sub(1));
        let available = game.meta.character_available(*id);
        panel(x, y, w, h);
        if selected {
            gfx::rrect_lines(x, y, w, h, 10.0, 3.0, rgb(FLAME));
        }
        if available {
            gfx::text(tr(lang, def.name), x + w / 2.0, y + 3.0, 16.0, rgb(TEXT), Align::Center);
            gfx::text_wrapped(tr(lang, def.desc), x + 7.0, y + 22.0, w - 14.0, 10.0, 11.5, rgb(DIM), Align::Center);
            // The robot's own rule: its name and what it changes.
            gfx::text(tr(lang, id.trait_name()), x + w / 2.0, y + 63.0, 11.0, rgb(GOLD), Align::Center);
            gfx::text_wrapped(tr(lang, id.trait_desc()), x + 7.0, y + 76.0, w - 14.0, 9.5, 10.5, rgb(TEXT), Align::Center);
            // The robot itself, standing in the bottom-right corner: it
            // breathes and blinks, and the selected card waddles a step.
            let t = fx.time + index as f32 * 0.83;
            let bob = (t * 2.6).sin() * 1.3;
            let frame = if (t * 0.45).fract() < 0.06 {
                3
            } else if selected {
                [1, 0, 2, 0][((t * 5.0) as usize) % 4]
            } else {
                0
            };
            sprites::draw_anim(sprites::player(*id), frame, x + w - 25.0, y + h - 24.0 + bob, 42.0, gfx::rgb(0xFFFFFF), 0.0);
            let weapon = def.weapons[0];
            gfx::rrect(x + 8.0, y + h - 38.0, 28.0, 28.0, 6.0, rgb(PANEL_HI));
            weapon_icon(weapon, x + 22.0, y + h - 24.0, 0.85, rgb(TEXT));
            gfx::text(tr(lang, weapon.def().name), x + 41.0, y + h - 35.0, 10.0, rgb(GOLD), Align::Left);
            let stats = format!("HP {:.0}  x{:.2}", def.hp, def.cooling);
            gfx::text(&stats, x + 41.0, y + h - 20.0, 9.0, rgb(DIM), Align::Left);
        } else {
            gfx::text(tr(lang, def.name), x + w / 2.0, y + 3.0, 16.0, gfx::fade(rgb(TEXT), 0.45), Align::Center);
            // A dimmed silhouette of the robot, drifting behind the lock.
            let sway = (fx.time * 2.0 + index as f32 * 0.9).sin() * 1.4;
            sprites::draw_anim(sprites::player(*id), 0, x + w / 2.0, y + 74.0 + sway, 52.0, gfx::fade(rgb(0x8C7C76), 0.5), 0.0);
            gfx::text(tr(lang, Key::Locked), x + w / 2.0, y + 108.0, 16.0, rgb(DIM), Align::Center);
            let unlock = def.unlock.map_or(0, |unlock| unlock.def().cost);
            let line = format!("{} {}", tr(lang, Key::HudCores), unlock);
            gfx::text(&line, x + w / 2.0, y + 132.0, 13.0, rgb(GOLD), Align::Center);
        }
    }
    footer_key(lang, Key::HintCharacter);
}

fn rarity_color(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Common => rgb(0x9AA0A6),
        Rarity::Rare => rgb(0x4C9AFF),
        Rarity::Epic => rgb(0xB56BFF),
    }
}

fn level_up(game: &Game, fx: &Fx) {
    backdrop(fx.time, W, H);
    let lang = game.lang;
    heading(lang, Key::LevelUpTitle, 40.0);
    gfx::text(tr(lang, Key::LevelUpHint), W / 2.0, 82.0, 15.0, rgb(DIM), Align::Center);
    // Four cards normally, five for the Apprentice, so the row re-centres on
    // however many choices the robot is offered.
    let count = game.choices.len().max(1) as f32;
    let gap = 12.0;
    let w = ((W - 48.0 - gap * (count - 1.0)) / count).min(136.0);
    let x0 = (W - (w * count + gap * (count - 1.0))) / 2.0;
    for (index, choice) in game.choices.iter().enumerate() {
        let h = 236.0;
        let x = x0 + index as f32 * (w + gap);
        let y = 118.0;
        let selected = index == game.cursor.min(game.choices.len().saturating_sub(1));
        let color = rarity_color(choice.rarity);
        panel(x, y, w, h);
        gfx::rrect(x + 10.0, y + 10.0, w - 20.0, 6.0, 3.0, color);
        if selected {
            gfx::rrect_lines(x, y, w, h, 10.0, 3.0, rgb(FLAME));
        }
        let def = choice.stat.def();
        gfx::text_wrapped(tr(lang, def.name), x + 10.0, y + 30.0, w - 20.0, 18.0, 22.0, rgb(TEXT), Align::Center);
        gfx::text(tr(lang, choice.rarity.name()), x + w / 2.0, y + 84.0, 14.0, color, Align::Center);
        gfx::text_wrapped(tr(lang, def.desc), x + 12.0, y + 116.0, w - 24.0, 13.0, 18.0, rgb(DIM), Align::Center);
        let levels = format!("+{}", choice.rarity.levels());
        gfx::text(&levels, x + w / 2.0, y + h - 40.0, 26.0, color, Align::Center);
        if let Some(carry) = game.carry.as_ref() {
            let owned = format!("{} {}", tr(lang, Key::ShopLevel), carry.build.level(choice.stat));
            gfx::text(&owned, x + w / 2.0, y + h - 20.0, 12.0, rgb(DIM), Align::Center);
        }
    }
    footer(lang);
}

fn shop(game: &Game, fx: &Fx) {
    backdrop(fx.time, W, H);
    let lang = game.lang;
    let (Some(shop), Some(carry)) = (game.shop.as_ref(), game.carry.as_ref()) else {
        return;
    };
    heading(lang, Key::ShopTitle, 12.0);
    let max_hp = item_rules::max_hp(&carry.build, &carry.items, game.character.def().hp);
    let hp = format!("{} / {}", carry.hp.ceil() as i32, max_hp.round() as i32);
    gfx::rrect(24.0, 50.0, 124.0, 16.0, 5.0, rgb(0x0E0B0A));
    gfx::rrect(26.0, 52.0, 120.0 * (carry.hp / max_hp).clamp(0.0, 1.0), 12.0, 3.0, rgb(RED));
    gfx::text_outlined(&hp, 86.0, 51.0, 12.0, rgb(TEXT), rgb(INK), 1.5, Align::Center);
    scrap(carry.materials, 24.0, 70.0, 16.0);
    // All four gear sets and how many pieces the robot carries.
    let counts = set_counts(&carry.weapons);
    for (index, set) in WEAPON_SETS.iter().enumerate() {
        let cx = 154.0 + index as f32 * 60.0;
        let count = counts[set.index()];
        let active = set_tier(count) > 0;
        gfx::rrect(cx, 46.0, 56.0, 38.0, 7.0, rgb(PANEL));
        gfx::rrect_lines(cx, 46.0, 56.0, 38.0, 7.0, 1.5, if active { rgb(GOLD) } else { rgb(LINE) });
        gfx::text(
            tr(lang, set.name()),
            cx + 28.0,
            51.0,
            11.0,
            if active { rgb(TEXT) } else { rgb(DIM) },
            Align::Center,
        );
        gfx::text(
            &format!("x{count}"),
            cx + 28.0,
            66.0,
            12.0,
            if active { rgb(GOLD) } else if count > 0 { rgb(TEXT) } else { rgb(DIM) },
            Align::Center,
        );
    }
    let pick_slot = match game.pick {
        Pick::Sell | Pick::Swap(_) => Some(game.pick_cursor),
        Pick::None => None,
    };
    weapon_slots(&carry.weapons, 398.0, 48.0, pick_slot);

    let offers = shop.offers.len();
    for (index, offer) in shop.offers.iter().enumerate() {
        let (x, y, w, h) = (24.0, 96.0 + index as f32 * 50.0, 592.0, 44.0);
        let selected = game.cursor == index && game.pick == Pick::None;
        row(x, y, w, h, selected);
        if offer.locked {
            gfx::rrect_lines(x + 1.5, y + 1.5, w - 3.0, h - 3.0, 7.0, 2.0, rgb(GOLD));
        }
        let (name, sub, color) = match offer.kind {
            OfferKind::Weapon(id, level) => {
                let merges = shop.plan(index, &carry.weapons) == Ok(BuyOutcome::Merged);
                let sub = if merges {
                    format!("{} · {}", tr(lang, Key::ShopMerged), tr(lang, id.set().name()))
                } else {
                    format!(
                        "{} {} · {}",
                        tr(lang, Key::ShopLevel),
                        level,
                        tr(lang, id.set().name())
                    )
                };
                (tr(lang, id.def().name).to_string(), sub, rgb(TEXT))
            }
            OfferKind::Stat(stat, rarity) => {
                let sub = format!("{}  +{}", tr(lang, rarity.name()), rarity.levels());
                (tr(lang, stat.def().name).to_string(), sub, rarity_color(rarity))
            }
            OfferKind::Item(id) => {
                let def = id.def();
                (
                    tr(lang, def.name).to_string(),
                    tr(lang, def.desc).to_string(),
                    rgb(GOLD),
                )
            }
        };
        let dimmed = offer.sold || offer.price > carry.materials;
        let ink = if dimmed { gfx::fade(color, 0.45) } else { color };
        match offer.kind {
            OfferKind::Weapon(id, _) => weapon_icon(id, x + 26.0, y + h / 2.0, 1.0, ink),
            OfferKind::Stat(..) => gfx::poly(x + 26.0, y + h / 2.0, 4, 8.0, 45.0, ink),
            OfferKind::Item(id) => item_glyph(id.def().glyph, x + 26.0, y + h / 2.0, 11.0, ink),
        }
        gfx::text(&name, x + 52.0, y + 6.0, 17.0, ink, Align::Left);
        gfx::text(&sub, x + 52.0, y + 25.0, 12.0, if dimmed { gfx::fade(rgb(DIM), 0.6) } else { rgb(DIM) }, Align::Left);
        if offer.sold {
            gfx::text(tr(lang, Key::ShopSold), x + w - 16.0, y + 13.0, 15.0, rgb(DIM), Align::Right);
        } else {
            let price = offer.price.to_string();
            let affordable = offer.price <= carry.materials;
            let pcolor = if affordable { rgb(GOLD) } else { rgb(RED) };
            gfx::text(&price, x + w - 16.0, y + 13.0, 17.0, pcolor, Align::Right);
            if offer.locked {
                gfx::text(
                    tr(lang, Key::ShopLocked),
                    x + w - 16.0,
                    y + 28.0,
                    10.0,
                    if selected { rgb(INK) } else { rgb(GOLD) },
                    Align::Right,
                );
            }
        }
    }

    let actions = [
        (tr(lang, Key::ShopReroll).to_string(), shop.reroll_price(game.next_wave), false),
        (
            if shop.repaired { tr(lang, Key::ShopRepairDone).to_string() } else { tr(lang, Key::ShopRepair).to_string() },
            repair_cost(game.next_wave),
            shop.repaired || carry.hp >= max_hp,
        ),
        (tr(lang, Key::ShopNextWave).to_string(), 0, false),
    ];
    for (offset, (label, cost, done)) in actions.iter().enumerate() {
        let index = offers + offset;
        let (x, y, w, h) = (24.0, 96.0 + index as f32 * 50.0, 592.0, 44.0);
        if y + h > 448.0 {
            break;
        }
        let selected = game.cursor == index && game.pick == Pick::None;
        row(x, y, w, h, selected);
        let ink = if *done { gfx::fade(rgb(TEXT), 0.45) } else { rgb(TEXT) };
        gfx::text(label, x + 52.0, y + 12.0, 17.0, ink, Align::Left);
        if *cost > 0 {
            let affordable = *cost <= carry.materials && !*done;
            gfx::text(&cost.to_string(), x + w - 16.0, y + 12.0, 17.0, if affordable { rgb(GOLD) } else { rgb(RED) }, Align::Right);
        }
    }
    let hint = match game.pick {
        Pick::Sell => Key::HintPickSell,
        Pick::Swap(_) => Key::HintPickSwap,
        Pick::None => Key::HintShop,
    };
    footer_key(lang, hint);
}

fn row(x: f32, y: f32, w: f32, h: f32, selected: bool) {
    gfx::rrect(x, y, w, h, 8.0, if selected { rgb(HOT) } else { gfx::fade(rgb(PANEL), 0.94) });
    if selected {
        gfx::rrect_lines(x, y, w, h, 8.0, 2.5, rgb(GOLD));
    }
}

fn weapon_slots(weapons: &[forge_core::WeaponInst], x0: f32, y: f32, pick: Option<usize>) {
    let size = 34.0;
    let gap = 5.0;
    for slot in 0..MAX_WEAPONS {
        let x = x0 + slot as f32 * (size + gap);
        gfx::rrect(x, y, size, size, 6.0, rgb(PANEL));
        gfx::rrect_lines(x, y, size, size, 6.0, 1.5, rgb(LINE));
        if pick == Some(slot) {
            gfx::rrect(x, y, size, size, 6.0, gfx::fade(rgb(HOT), 0.4));
            gfx::rrect_lines(x - 2.0, y - 2.0, size + 4.0, size + 4.0, 8.0, 2.5, rgb(FLAME));
        }
        if let Some(weapon) = weapons.get(slot) {
            weapon_icon(weapon.id, x + size / 2.0, y + size / 2.0 - 2.0, 1.0, rgb(TEXT));
            for level in 0..MAX_WEAPON_LEVEL {
                let lit = level < weapon.level;
                gfx::rect(
                    x + 4.0 + level as f32 * 5.2,
                    y + size - 6.0,
                    4.0,
                    3.5,
                    if lit { rgb(GOLD) } else { rgb(0x3A2F28) },
                );
            }
        }
    }
}

fn results(game: &Game, fx: &Fx) {
    backdrop(fx.time, W, H);
    let lang = game.lang;
    let Some(results) = game.results else {
        return;
    };
    panel(160.0, 60.0, 320.0, 356.0);
    let (title, color) = if results.won {
        (tr(lang, Key::ResultsVictory), rgb(GOLD))
    } else {
        (tr(lang, Key::ResultsDefeat), rgb(FLAME))
    };
    gfx::text_outlined(title, W / 2.0, 80.0, 26.0, color, rgb(INK), 2.5, Align::Center);
    let best_label = if results.daily {
        tr(lang, Key::ResultsDailyBest)
    } else {
        tr(lang, Key::ResultsBest)
    };
    let lines = [
        (tr(lang, Key::ResultsWaves), results.waves.to_string()),
        (tr(lang, Key::ResultsKills), results.kills.to_string()),
        (tr(lang, Key::ResultsCores), format!("+{}", results.cores)),
        (best_label, results.best.to_string()),
        (tr(lang, Key::DangerLabel), format!("D{}", results.danger)),
    ];
    for (index, (label, value)) in lines.iter().enumerate() {
        let y = 136.0 + index as f32 * 36.0;
        gfx::text(label, 196.0, y, 16.0, rgb(DIM), Align::Left);
        gfx::text(value, 444.0, y, 20.0, rgb(TEXT), Align::Right);
    }
    if results.daily {
        let date = if game.daily_day == 0 {
            String::new()
        } else {
            format!("  {}", forge_core::daily::label(game.daily_day))
        };
        gfx::text(
            &format!("{}{date}", tr(lang, Key::ResultsDailyHint)),
            W / 2.0,
            302.0,
            12.0,
            rgb(STEAM),
            Align::Center,
        );
    }
    if results.choice {
        // Past the twentieth wave: keep the night shift going or call it done.
        let options = [tr(lang, Key::ResultsKeepGoing), tr(lang, Key::ResultsRetire)];
        gfx::text(tr(lang, Key::ResultsEndless), W / 2.0, 318.0, 12.0, rgb(STEAM), Align::Center);
        for (index, label) in options.iter().enumerate() {
            let (w, h) = (150.0, 32.0);
            let x = W / 2.0 - w - 8.0 + index as f32 * (w + 16.0);
            let y = 344.0;
            let selected = game.cursor == index;
            gfx::rrect(x, y, w, h, 7.0, if selected { rgb(HOT) } else { rgb(PANEL_HI) });
            gfx::rrect_lines(x, y, w, h, 7.0, if selected { 2.5 } else { 1.5 }, if selected { rgb(GOLD) } else { rgb(LINE) });
            gfx::text(label, x + w / 2.0, y + 7.0, 15.0, if selected { rgb(INK) } else { rgb(TEXT) }, Align::Center);
        }
    } else {
        gfx::text(tr(lang, Key::ResultsContinue), W / 2.0, 372.0, 15.0, rgb(STEAM), Align::Center);
    }
}

fn unlocks(game: &Game, fx: &Fx) {
    backdrop(fx.time, W, H);
    let lang = game.lang;
    heading(lang, Key::UnlocksTitle, 12.0);
    gfx::text(tr(lang, Key::UnlocksHint), 24.0, 46.0, 13.0, rgb(DIM), Align::Left);
    let cores = format!("{} {}", tr(lang, Key::HudCores), game.meta.cores);
    gfx::text(&cores, W - 24.0, 44.0, 17.0, rgb(GOLD), Align::Right);
    let (h, pitch) = (66.0, 74.0);
    for (index, id) in UNLOCKS.iter().enumerate() {
        let def = id.def();
        let (x, y, w) = (24.0, 68.0 + index as f32 * pitch, 592.0);
        row(x, y, w, h, game.cursor == index);
        let owned = game.meta.is_unlocked(*id);
        let ink = if owned { gfx::fade(rgb(TEXT), 0.6) } else { rgb(TEXT) };
        gfx::text(tr(lang, def.name), x + 20.0, y + 7.0, 18.0, ink, Align::Left);
        gfx::text_wrapped(tr(lang, def.desc), x + 20.0, y + 32.0, w - 200.0, 12.0, 15.0, rgb(DIM), Align::Left);
        if owned {
            gfx::text(tr(lang, Key::UnlockOwned), x + w - 18.0, y + 22.0, 16.0, rgb(0x7BD88F), Align::Right);
        } else {
            let affordable = game.meta.can_buy(*id);
            let label = format!("{} {}", tr(lang, Key::UnlockBuy), def.cost);
            gfx::text(&label, x + w - 18.0, y + 22.0, 17.0, if affordable { rgb(GOLD) } else { rgb(RED) }, Align::Right);
            if !affordable {
                gfx::text(tr(lang, Key::UnlockNotEnough), x + w - 18.0, y + 42.0, 12.0, rgb(DIM), Align::Right);
            }
        }
    }
    footer(lang);
}

fn pause_menu(game: &Game) {
    let lang = game.lang;
    gfx::rect(0.0, 0.0, W, H, gfx::fade(rgb(0x0E0B0A), 0.72));
    panel(90.0, 84.0, 460.0, 352.0);
    gfx::text(tr(lang, Key::Paused), W / 2.0, 96.0, 24.0, rgb(FLAME), Align::Center);
    let rows = [tr(lang, Key::MenuResume), tr(lang, Key::MenuAbandon)];
    for (index, label) in rows.iter().enumerate() {
        let y = 138.0 + index as f32 * 42.0;
        row(W / 2.0 - 100.0, y, 200.0, 34.0, game.cursor == index);
        gfx::text(label, W / 2.0, y + 8.0, 17.0, rgb(TEXT), Align::Center);
    }
    // The robot's build: every item bolted on so far, in five tidy columns.
    if let Some(run) = game.run.as_ref() {
        let (x0, y0) = (106.0, 244.0);
        let (cw, ch) = (88.0, 24.0);
        for (index, item) in run.items.iter().enumerate() {
            let col = index % 5;
            let row_i = index / 5;
            let x = x0 + col as f32 * cw;
            let y = y0 + row_i as f32 * ch;
            if y > 412.0 {
                break;
            }
            let def = item.def();
            item_glyph(def.glyph, x + 8.0, y + 10.0, 7.0, glyph_color(def.glyph));
            gfx::text(tr(lang, def.name), x + 20.0, y + 3.0, 10.0, rgb(TEXT), Align::Left);
        }
    }
}
