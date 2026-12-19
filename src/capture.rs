//! The Store's pictures, rendered by the game itself.
//!
//! `forge-night-shift --capture <dir> --scene <name>` plays the game with a
//! simple robot at the controls until the scene is on screen, draws it, and
//! writes `<dir>/<name>.png`. The scene's window size is fixed by
//! [`scene_size`], so a screenshot is exactly what the Store asks for.

use crate::draw;
use crate::fx::Fx;
use crate::gfx::{self, rgb, Align, View, H, W};
use crate::intro::{self, Intro};
use crate::sprites;
use forge_core::content::{
    set_counts, set_tier, Build, Character, Stat, WeaponInst, ARENA_H, ARENA_W, LAST_WAVE,
};
use forge_core::game::{Game, Intent, Phase};
use forge_core::meta::Meta;
use forge_core::sim::{Carry, Run, WaveInput};
use forge_core::text::{tr, Key, Lang};
use forge_core::{ItemId, DT, WeaponId};
use raylib_sys as ffi;
use std::ffi::CString;
use std::path::Path;

const INK: u32 = 0x1A0E08;
const FLAME: u32 = 0xFF8A3C;
const HOT: u32 = 0xE0662A;
const GOLD: u32 = 0xFFD166;

/// The window size each scene is drawn at.
pub fn scene_size(scene: &str) -> (i32, i32) {
    match scene {
        "icon" => (512, 512),
        "cover" => (1920, 1080),
        _ => (1024, 768),
    }
}

/// Draws the scene in the window that is already open and writes
/// `<dir>/<scene>.png`. The window must be the size [`scene_size`] gives.
pub fn run(dir: &str, scene: &str, lang: Lang) {
    let (game, fx, frames) = setup(scene, lang);
    let film = intro_scene(scene);
    let _ = std::fs::create_dir_all(dir);
    eprintln!("forge-night-shift: {scene}: {}", describe(&game));
    let dir = Path::new(dir);
    for left in (0..frames).rev() {
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(rgb(0x0E0B0A));
            let (sw, sh, dpi) = gfx::surface();
            match scene {
                "icon" => icon(View::fit(512.0, 512.0, sw, sh, dpi)),
                "cover" => cover(&game, &fx, sw, sh, dpi),
                _ if film.is_some() => intro::draw(&game, film.as_ref().unwrap(), View::fit(W, H, sw, sh, dpi)),
                _ => draw::frame(&game, &fx, View::fit(W, H, sw, sh, dpi)),
            }
            if left == 0 {
                ffi::rlDrawRenderBatchActive();
                let image = ffi::LoadImageFromScreen();
                let path = dir.join(format!("{scene}.png"));
                let path = CString::new(path.to_string_lossy().as_bytes()).unwrap_or_default();
                ffi::ExportImage(image, path.as_ptr());
                ffi::UnloadImage(image);
            }
            ffi::EndDrawing();
        }
    }
}

/// Plays the game to the scene. Returns the game, its effects, and how many
/// frames to draw so the text atlases have settled.
pub fn setup(scene: &str, lang: Lang) -> (Game, Fx, u32) {
    let mut fx = Fx::new();
    let mut game = Game::new(lang, 2026, None);
    match scene {
        "title" => {
            game.meta = Meta {
                cores: 14,
                best_wave: 9,
                runs: 4,
                wins: 0,
                unlocked: [false; 5],
                ..Meta::default()
            };
            (game, fx, 4)
        }
        "character" => {
            game.meta = Meta {
                cores: 18,
                best_wave: 9,
                runs: 4,
                wins: 0,
                unlocked: [true, false, false, true, false],
                danger: 2,
                best_by_danger: [9, 7, 6, 0],
                ..Meta::default()
            };
            game.danger = 2;
            step(&mut game, &mut fx, &Intent { confirm: true, ..Intent::default() });
            (game, fx, 4)
        }
        "unlocks" => {
            game.meta = Meta {
                cores: 26,
                best_wave: 11,
                runs: 6,
                wins: 0,
                unlocked: [true, false, false, false, false],
                ..Meta::default()
            };
            step(&mut game, &mut fx, &Intent { down: true, ..Intent::default() });
            step(&mut game, &mut fx, &Intent { confirm: true, ..Intent::default() });
            (game, fx, 4)
        }
        "levelup" => {
            play(&mut game, &mut fx, |game| game.phase == Phase::LevelUp, 60.0);
            (game, fx, 4)
        }
        "shop" => {
            // Play on until a set bonus is live, so the picture shows the three
            // set chips with one of them lit.
            play(&mut game, &mut fx, |game| {
                game.phase == Phase::Shop
                    && game.next_wave >= 5
                    && game
                        .carry
                        .as_ref()
                        .is_some_and(|carry| set_counts(&carry.weapons).iter().any(|&n| set_tier(n) > 0))
            }, 60.0);
            // Leave the cursor on something still for sale, not the copy just bought.
            let focus = game.shop.as_ref().and_then(|shop| {
                let carry = game.carry.as_ref()?;
                (0..shop.offers.len())
                    .find(|&index| shop.can_buy(index, &carry.weapons, carry.materials).is_ok())
                    .or_else(|| (0..shop.offers.len()).find(|&index| !shop.offers[index].sold))
            });
            if let Some(index) = focus {
                game.cursor = index;
                // Lock the focused offer so the gold frame and tag are on show.
                step(&mut game, &mut fx, &Intent { right: true, ..Intent::default() });
            }
            (game, fx, 4)
        }
        "treasure" => {
            // Wave ten is a treasure wave: crates and a heart lie on the floor
            // from the first second, and the HUD names the wave type.
            play(&mut game, &mut fx, |game| {
                game.run
                    .as_ref()
                    .is_some_and(|run| run.wave == 10 && run.elapsed > 2.0)
            }, 60.0);
            (game, fx, 4)
        }
        "pause" => {
            play(&mut game, &mut fx, |game| {
                game.run
                    .as_ref()
                    .is_some_and(|run| run.wave >= 6 && run.elapsed > 6.0)
            }, 60.0);
            if let Some(run) = game.run.as_mut() {
                run.items = vec![
                    ItemId::Coil,
                    ItemId::Apron,
                    ItemId::Flask,
                    ItemId::Magnet,
                    ItemId::Gloves,
                    ItemId::Ledger,
                    ItemId::Coolant,
                    ItemId::Medal,
                ];
            }
            game.paused = true;
            (game, fx, 4)
        }
        "wave" | "cover" => {
            // Catch a busy beat: several slag closing in, the gauge warm and
            // the weapons live, so the crowd and the heat bar are both on show.
            play(&mut game, &mut fx, |game| {
                game.run.as_ref().is_some_and(|run| {
                    let near = run
                        .enemies
                        .iter()
                        .filter(|enemy| (enemy.x - run.player.x).hypot(enemy.y - run.player.y) < 230.0)
                        .count();
                    let heat = run.player.heat.value;
                    run.wave >= 6
                        && run.elapsed > 14.0
                        && near >= 4
                        && !run.player.heat.is_jammed()
                        && (35.0..=88.0).contains(&heat)
                })
            }, 60.0);
            (game, fx, 4)
        }
        "heat" => {
            play(&mut game, &mut fx, |game| {
                game.run.as_ref().is_some_and(|run| run.wave >= 6 && run.elapsed > 10.0)
            }, 60.0);
            // Hold the valve shut until the gauge is nearly full, then let go.
            play(&mut game, &mut fx, |game| {
                game.run
                    .as_ref()
                    .is_some_and(|run| run.player.heat.can_vent() && run.player.heat.value >= 82.0)
            }, 9_000.0);
            if let Some(run) = game.run.as_ref() {
                let input = wave_input(run, 9_000.0);
                for _ in 0..5 {
                    step_with(&mut game, &mut fx, &Intent { move_x: input.move_x, move_y: input.move_y, confirm: true, ..Intent::default() });
                }
            }
            (game, fx, 3)
        }
        "endless" => {
            // The victory screen that asks whether to carry on past wave 20.
            play(&mut game, &mut fx, |game| {
                game.phase == Phase::Results
                    && game.results.is_some_and(|results| results.choice)
            }, 60.0);
            (game, fx, 4)
        }
        "boss" => {
            let mut build = Build::default();
            for stat in [Stat::Damage, Stat::AttackSpeed, Stat::Crit, Stat::Armor, Stat::Cooling] {
                build.add(stat, 6);
            }
            let carry = Carry {
                hp: build.max_hp(Character::Apprentice.def().hp),
                materials: 120,
                build,
                weapons: [
                    WeaponId::Hammer,
                    WeaponId::Rivet,
                    WeaponId::Torch,
                    WeaponId::Flamer,
                    WeaponId::Saw,
                ]
                .into_iter()
                .map(|id| WeaponInst::new(id, 3))
                .collect(),
                items: Vec::new(),
                danger: 0,
            };
            let mut run = Run::new(31_337, LAST_WAVE, Character::Apprentice, carry);
            for _ in 0..60 * 24 {
                let input = wave_input(&run, 60.0);
                let events = run.step(input);
                feed(&mut fx, &events, (run.player.x, run.player.y));
                fx.update(DT);
                if run.state != forge_core::RunState::Running {
                    break;
                }
            }
            game.character = Character::Apprentice;
            game.next_wave = LAST_WAVE;
            game.phase = Phase::Wave;
            game.run = Some(run);
            (game, fx, 4)
        }
        _ => (game, fx, 4),
    }
}

/// The opening film frozen at a chosen beat, for the scenes that show it.
fn intro_scene(scene: &str) -> Option<Intro> {
    let time = match scene {
        "intro0" => 1.9,
        "intro1" => 5.1,
        "intro2" | "intro" => 9.75,
        "intro3" => 12.4,
        _ => return None,
    };
    Some(Intro::at(time))
}

/// What the picture shows, for the build log.
fn describe(game: &Game) -> String {
    match game.run.as_ref() {
        Some(run) => format!(
            "wave {} at {:.0}s, {} slag, heat {:.0}, {} weapons",
            run.wave,
            run.elapsed,
            run.enemies.len(),
            run.player.heat.value,
            run.player.weapons.len()
        ),
        None => format!("{:?}", game.phase),
    }
}

/// The icon: the little furnace robot itself — cyan goggles, glowing chest
/// furnace — lit from below against the night, inside half a heat gauge.
pub fn icon(view: View) {
    gfx::begin(view);
    // Night-blue workshop dark, so the orange robot and its fire read at
    // watch-face sizes.
    gfx::grad_v(0.0, 0.0, 512.0, 512.0, rgb(0x1B2A36), rgb(0x0A0D12));
    // Half a heat gauge sweeps round the robot like a warm halo.
    gfx::ring(256.0, 256.0, 224.0, 246.0, 0.0, 360.0, rgb(0x243440));
    gfx::ring(256.0, 256.0, 224.0, 246.0, -90.0, 140.0, rgb(FLAME));
    gfx::ring(256.0, 256.0, 228.0, 242.0, -86.0, 128.0, rgb(0xFFC46A));
    // Furnace light rising from under the robot, plus a soft ember halo.
    gfx::additive(|| {
        gfx::glow(256.0, 392.0, 280.0, gfx::fade(rgb(HOT), 0.5));
        gfx::glow(256.0, 300.0, 190.0, gfx::fade(rgb(0xFFB05A), 0.2));
        for (ex, ey, er, ea) in [
            (84.0, 176.0, 11.0, 0.85),
            (430.0, 150.0, 9.0, 0.75),
            (108.0, 392.0, 8.0, 0.7),
            (420.0, 372.0, 12.0, 0.8),
            (376.0, 92.0, 7.0, 0.65),
            (150.0, 96.0, 6.0, 0.6),
        ] {
            gfx::glow(ex, ey, er * 2.0, gfx::fade(rgb(0xFFC46A), ea));
            gfx::circle(ex, ey, er * 0.42, gfx::fade(rgb(0xFFF0C2), ea));
        }
    });
    // 32 px sprite drawn at 12× so every texel is a crisp square.
    gfx::ellipse(256.0, 446.0, 140.0, 21.0, gfx::fade(rgb(0x000000), 0.4));
    sprites::draw_anim(
        sprites::player(Character::Apprentice),
        0,
        256.0,
        264.0,
        384.0,
        rgb(0xFFFFFF),
        0.0,
    );
    gfx::end();
}

/// The cover: the title beside a live frame of the game, on a 16:9 canvas.
pub fn cover(game: &Game, fx: &Fx, sw: f32, sh: f32, dpi: f32) {
    let outer = View::fit(1920.0, 1080.0, sw, sh, dpi);
    let (x, y, w, h) = (700.0, 110.0, 1150.0, 862.5);
    let inner = View::inset(
        W,
        H,
        outer.ox + x * outer.zoom,
        outer.oy + y * outer.zoom,
        w * outer.zoom,
        h * outer.zoom,
        outer.px / outer.zoom,
    );
    gfx::begin(outer);
    draw::backdrop(fx.time, 1920.0, 1080.0);
    gfx::rrect(x - 14.0, y - 14.0, w + 28.0, h + 28.0, 22.0, rgb(0x0E0B0A));
    gfx::rrect_lines(x - 14.0, y - 14.0, w + 28.0, h + 28.0, 22.0, 6.0, rgb(HOT));
    gfx::end();

    // The arena is larger than the frame, so the frame is cut to its rectangle.
    let (clip_x, clip_y, clip_w, clip_h) = inner.window_rect();
    unsafe { ffi::BeginScissorMode(clip_x as i32, clip_y as i32, clip_w as i32, clip_h as i32) };
    draw::game_frame(game, fx, inner);
    unsafe { ffi::EndScissorMode() };

    gfx::begin(outer);
    let lang = game.lang;
    let other = if lang == Lang::En { Lang::Zh } else { Lang::En };
    // The Store wants the app's name in large type and no other text.
    let title = tr(lang, Key::GameTitle);
    let mut size = 76.0;
    while size > 40.0 && gfx::measure(title, size) > 560.0 {
        size -= 2.0;
    }
    gfx::text_outlined(title, 80.0, 320.0, size, rgb(FLAME), rgb(INK), 5.0, Align::Left);
    gfx::text(tr(other, Key::GameTitle), 84.0, 320.0 + size + 22.0, 36.0, rgb(GOLD), Align::Left);
    let gauge_y = 320.0 + size + 22.0 + 36.0 + 150.0;
    gfx::ring(160.0, gauge_y, 52.0, 66.0, -90.0, 270.0, rgb(0x3A2A22));
    gfx::ring(160.0, gauge_y, 52.0, 66.0, -90.0, 70.0, rgb(FLAME));
    gfx::circle(160.0, gauge_y, 30.0, rgb(0x596069));
    gfx::circle(160.0, gauge_y, 13.0, rgb(FLAME));
    gfx::end();
}

// ---- The robot at the controls ----------------------------------------

fn wave_input(run: &Run, vent_at: f32) -> WaveInput {
    let (px, py) = (run.player.x, run.player.y);
    let (mut ax, mut ay) = (0.0, 0.0);
    let mut close = 0;
    for enemy in &run.enemies {
        let dx = px - enemy.x;
        let dy = py - enemy.y;
        let distance = dx.hypot(dy).max(1.0);
        if distance < 240.0 {
            close += 1;
            let weight = (240.0 - distance) / 240.0;
            ax += dx / distance * weight;
            ay += dy / distance * weight;
        }
    }
    let (cx, cy) = (ARENA_W / 2.0 - px, ARENA_H / 2.0 - py);
    let centre = cx.hypot(cy).max(1.0);
    if centre > 250.0 {
        ax += cx / centre * 0.6;
        ay += cy / centre * 0.6;
    }
    let length = ax.hypot(ay);
    let (move_x, move_y) = if length < 0.05 {
        (0.0, 0.0)
    } else {
        (ax / length, ay / length)
    };
    let heat = &run.player.heat;
    WaveInput {
        move_x,
        move_y,
        vent: heat.can_vent() && heat.value >= vent_at && close >= 3,
    }
}

fn bot(game: &Game, vent_at: f32) -> Intent {
    let mut intent = Intent::default();
    match game.phase {
        Phase::Title | Phase::Character | Phase::LevelUp => intent.confirm = true,
        Phase::Results => {
            if game.results.is_some_and(|results| results.choice) {
                intent.back = true;
            } else {
                intent.confirm = true;
            }
        }
        Phase::Unlocks => intent.back = true,
        Phase::Wave => {
            if game.paused {
                intent.confirm = true;
            } else if let Some(run) = game.run.as_ref() {
                let input = wave_input(run, vent_at);
                intent.move_x = input.move_x;
                intent.move_y = input.move_y;
                intent.confirm = input.vent;
            }
        }
        Phase::Shop => {
            let (Some(shop), Some(carry)) = (game.shop.as_ref(), game.carry.as_ref()) else {
                return intent;
            };
            if game.pick != forge_core::Pick::None {
                intent.back = true;
                return intent;
            }
            let offers = shop.offers.len();
            let target = (0..offers)
                .find(|index| shop.can_buy(*index, &carry.weapons, carry.materials).is_ok())
                .unwrap_or(offers + 2);
            let rows = offers + 3;
            if game.cursor == target {
                intent.confirm = true;
            } else if (target + rows - game.cursor) % rows <= (game.cursor + rows - target) % rows {
                intent.down = true;
            } else {
                intent.up = true;
            }
        }
    }
    intent
}

fn feed(fx: &mut Fx, events: &[forge_core::Event], at: (f32, f32)) {
    for event in events {
        fx.on_event(event, at.0, at.1);
    }
}

fn step(game: &mut Game, fx: &mut Fx, intent: &Intent) {
    let at = game
        .run
        .as_ref()
        .map_or((ARENA_W / 2.0, ARENA_H / 2.0), |run| (run.player.x, run.player.y));
    let events = game.update(intent);
    feed(fx, &events, at);
}

fn step_with(game: &mut Game, fx: &mut Fx, intent: &Intent) {
    step(game, fx, intent);
    fx.update(DT);
}

/// Plays until `done` or the heat gets ahead of the robot. `vent_at` is the
/// gauge reading at which the robot vents; above 100 it never does.
fn play(game: &mut Game, fx: &mut Fx, done: impl Fn(&Game) -> bool, vent_at: f32) {
    for _ in 0..400_000 {
        if done(game) || game.phase == Phase::Results {
            return;
        }
        let intent = bot(game, vent_at);
        step_with(game, fx, &intent);
    }
}
