//! Finding the font the game draws with.
//!
//! On Gizlet OS the Runtime's shared font directory is named by
//! `GIZLET_FONT_DIR`. On a desktop `FORGE_FONT` names a TTF or OTF file;
//! otherwise a few well-known system fonts are tried. A collection (`.ttc`)
//! is skipped: raylib reads a single font face from one file.

use std::path::{Path, PathBuf};

pub struct FontFile {
    pub data: Vec<u8>,
    pub extension: &'static str,
}

/// System fonts worth trying on a desktop, Chinese-capable ones first.
const SYSTEM_FONTS: &[&str] = &[
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\msyh.ttf",
    r"C:\Windows\Fonts\Deng.ttf",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSC-Regular.otf",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    r"C:\Windows\Fonts\arial.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

pub fn find() -> Option<FontFile> {
    if let Some(dir) = std::env::var_os("GIZLET_FONT_DIR") {
        if let Some(file) = first_font_in(Path::new(&dir)) {
            return read(file);
        }
    }
    if let Some(path) = std::env::var_os("FORGE_FONT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return read(path);
        }
    }
    for path in SYSTEM_FONTS {
        let path = PathBuf::from(path);
        if path.is_file() {
            return read(path);
        }
    }
    None
}

fn first_font_in(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                Some("ttf") | Some("otf")
            )
        })
        .collect();
    found.sort();
    // A regular or sans face reads better than a display face.
    found
        .iter()
        .find(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            name.contains("regular") || name.contains("sans")
        })
        .or_else(|| found.first())
        .cloned()
}

fn read(path: PathBuf) -> Option<FontFile> {
    let data = std::fs::read(&path).ok()?;
    let extension = match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("otf") => ".otf",
        _ => ".ttf",
    };
    Some(FontFile { data, extension })
}
