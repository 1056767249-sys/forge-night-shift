//! Forge Night Shift · 熔炉夜班: an arena survivor for Gizlet OS handhelds.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where progress is kept (`./save` otherwise).
//! - `GIZLET_LANG`: `en` for English; Simplified Chinese otherwise.
//! - `GIZLET_FONT_DIR`: the Runtime's shared fonts (Gizlet Sans).
//! - `FORGE_FONT`: a TTF or OTF file to draw text with when there is no Gizlet Sans.

use raylib_sys::{self as ffi, ConfigFlags as F};

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("forge-night-shift {version}");
        return;
    }
    let (w, h) = if KMS { (0, 0) } else { (960, 720) };
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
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
    while !unsafe { ffi::WindowShouldClose() } {
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(ffi::Color { r: 20, g: 16, b: 14, a: 255 });
            let (sw, sh) = (ffi::GetScreenWidth(), ffi::GetScreenHeight());
            let unit = (sw as f32 / 640.0).min(sh as f32 / 480.0);
            let side = (120.0 * unit) as i32;
            ffi::DrawRectangle(
                sw / 2 - side / 2,
                sh / 2 - side / 2,
                side,
                side,
                ffi::Color { r: 224, g: 102, b: 42, a: 255 },
            );
            ffi::EndDrawing();
        }
    }
    unsafe { ffi::CloseWindow() };
}
