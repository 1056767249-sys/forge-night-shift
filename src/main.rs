//! Forge Night Shift · 熔炉夜班: an arena survivor for Gizlet OS handhelds.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where progress is kept (`./save` otherwise).
//! - `GIZLET_LANG`: `en` for English; Simplified Chinese otherwise.
//! - `GIZLET_FONT_DIR`: the Runtime's shared fonts (Gizlet Sans).
//! - `FORGE_FONT`: a TTF or OTF file to draw text with when there is no
//!   Gizlet Sans. Without a font that draws both English and Chinese the game
//!   falls back to English and raylib's own font.
//!
//! Arguments:
//! - `--version`: print the version and exit.
//! - `--capture <dir> --scene <name>`: draw one Store picture into `<dir>` and exit.
//! - `--music-wav <file>`: write the looped background tune to a WAV file and exit.

mod audio;
mod capture;
mod demo;
mod draw;
mod font;
mod fx;
mod gfx;
mod input;
mod intro;
mod perf;
mod sprites;
mod weapon_art;

use audio::{Audio, Sfx};
use forge_core::save::SaveData;
use forge_core::{Game, Intent, Lang, Phase, ARENA_H, ARENA_W, DT};
use fx::Fx;
use input::Controls;
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::path::{Path, PathBuf};

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");
const BACKDROP: u32 = 0x0E0B0A;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("forge-night-shift {version}");
        return;
    }
    if let Some(path) = value(&args, "--music-wav") {
        if let Err(error) = audio::write_music_wav(Path::new(&path)) {
            eprintln!("forge-night-shift: could not write {path}: {error}");
            std::process::exit(1);
        }
        return;
    }
    let capture_dir = value(&args, "--capture");
    let scene = value(&args, "--scene").unwrap_or_else(|| "title".to_string());
    let size = value(&args, "--size").and_then(|text| parse_size(&text));

    let (w, h) = match size {
        Some(size) => size,
        None if capture_dir.is_some() => capture::scene_size(&scene),
        None if KMS => (0, 0),
        None => (960, 720),
    };
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture_dir.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }
    unsafe {
        ffi::SetTraceLogLevel(if KMS { ffi::TraceLogLevel::LOG_INFO } else { ffi::TraceLogLevel::LOG_ERROR } as i32);
        ffi::SetConfigFlags(flags);
        ffi::InitWindow(w, h, c"Forge Night Shift".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("forge-night-shift: the display could not be opened");
            std::process::exit(1);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
    }

    // A font that cannot draw both languages would leave numbers invisible.
    let font = font::find(|data| gfx::font_has(data, &['熔', '炉']));
    if let Some(font) = font {
        gfx::set_font(font.data, font.extension);
    }
    gfx::prepare(1.0);
    // Bake every cached texture now, while no wave is running.
    draw::preload();
    let mut lang = Lang::from_code(&std::env::var("GIZLET_LANG").unwrap_or_default());
    if !gfx::has_font() {
        lang = Lang::En;
    }

    if let Some(dir) = capture_dir {
        capture::run(&dir, &scene, lang);
        unsafe { ffi::CloseWindow() };
        return;
    }

    let save_file = save_path();
    let mut game = Game::new(lang, seed(), load_save(&save_file));
    game.set_day(today());
    let mut controls = Controls::new();
    let mut fx = Fx::new();
    // The title screen plays a small self-running demo beside its menu.
    let mut demo = demo::Demo::new(2027);
    let audio_on = unsafe {
        ffi::InitAudioDevice();
        ffi::IsAudioDeviceReady()
    };
    let mut audio = Audio::new(audio_on);
    let start = unsafe { ffi::GetTime() };
    let mut clock = 0.0f32;
    // Button presses wait here until a simulation step takes them, so a press
    // is never dropped on a frame that runs no step.
    let mut pending = Intent::default();
    // The opening film plays over the frozen first wave.
    let mut film: Option<intro::Intro> = None;

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = unsafe { ffi::GetFrameTime() }.min(0.1);
        let now = unsafe { ffi::GetTime() } - start;
        let (intent, quit) = controls.read(now, dt);
        if quit {
            break;
        }
        pending.up |= intent.up;
        pending.down |= intent.down;
        pending.left |= intent.left;
        pending.right |= intent.right;
        pending.confirm |= intent.confirm;
        pending.back |= intent.back;
        pending.pause |= intent.pause;
        pending.move_x = intent.move_x;
        pending.move_y = intent.move_y;
        if film.is_none() && !KMS && game.phase == Phase::Wave && !game.paused && !unsafe { ffi::IsWindowFocused() } {
            pending.pause = true;
        }

        let cursor = game.cursor;
        if let Some(play) = film.as_mut() {
            // Any face button ends the film early and lets the shift begin.
            let skip = intent.confirm || intent.back || intent.pause;
            if play.update(dt, skip) {
                film = None;
                clock = 0.0;
                pending = Intent {
                    move_x: intent.move_x,
                    move_y: intent.move_y,
                    ..Intent::default()
                };
            }
        } else {
            clock += dt;
            // Never chase a stall with a burst of ticks: two steps a frame at
            // most, so a slow frame on the RK3326 cannot snowball into more
            // work and a longer stall.
            if clock > DT * 2.0 {
                clock = DT * 2.0;
            }
            while clock >= DT {
                let before = game.phase;
                let events = game.update(&pending);
                let at = game
                    .run
                    .as_ref()
                    .map_or((ARENA_W / 2.0, ARENA_H / 2.0), |run| (run.player.x, run.player.y));
                for event in &events {
                    fx.on_event(event, at.0, at.1);
                    if let Some((sfx, volume)) = audio::sfx_for(event) {
                        audio.play(sfx, volume);
                    }
                }
                pending = Intent {
                    move_x: pending.move_x,
                    move_y: pending.move_y,
                    ..Intent::default()
                };
                clock -= DT;
                if before != Phase::Wave
                    && game.phase == Phase::Wave
                    && game.run.as_ref().is_some_and(|run| run.wave == 1)
                {
                    film = Some(intro::Intro::new());
                    clock = 0.0;
                    break;
                }
            }
        }
        if game.cursor != cursor {
            audio.play(Sfx::Move, 0.5);
        }
        fx.update(dt);
        if film.is_none() && game.phase == Phase::Title {
            demo.update(dt);
        }
        audio.tick(dt, &game);
        if game.save_dirty {
            write_save(&save_file, &game.save_text());
            game.save_dirty = false;
        }

        let view = gfx::window_view();
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(gfx::rgb(BACKDROP));
        }
        if let Some(play) = film.as_ref() {
            intro::draw(&game, play, view);
        } else {
            draw::frame(&game, &fx, view, Some(&demo));
        }
        gfx::letterbox(view, gfx::rgb(BACKDROP));
        unsafe { ffi::EndDrawing() };
    }

    if audio_on {
        audio.shutdown();
        unsafe { ffi::CloseAudioDevice() };
    }
    unsafe { ffi::CloseWindow() };
}

fn value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (w, h) = text.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| time.as_nanos() as u64)
}

/// Today as a `YYYYMMDD` code, from the front-end clock. The rules stay pure;
/// only this file reads the device clock. Falls back to 0 (daily hidden) if
/// the clock is before the epoch.
fn today() -> u32 {
    let Ok(secs) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return 0;
    };
    let days = secs.as_secs() / 86_400;
    // Howard Hinnant's civil-from-days, for the proleptic Gregorian calendar.
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (year as u32) * 10_000 + (month as u32) * 100 + day as u32
}

fn save_path() -> PathBuf {
    let dir = std::env::var_os("GIZLET_SAVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("save"));
    dir.join("forge-night-shift.sav")
}

fn load_save(path: &Path) -> Option<SaveData> {
    let text = std::fs::read_to_string(path).ok()?;
    forge_core::save::decode(&text).ok()
}

/// Writes beside the save and moves it into place, so a power cut leaves the
/// old save rather than half a new one.
fn write_save(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temp = path.with_extension("tmp");
    if std::fs::write(&temp, text).is_ok() {
        let _ = std::fs::rename(&temp, path);
    }
}
