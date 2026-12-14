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
    "/usr/share/fonts/truetype/noto/NotoSansSC-Regular.otf",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    r"C:\Windows\Fonts\arial.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

/// The first font, in the order the sources are listed, that `usable` accepts.
pub fn find(usable: impl Fn(&[u8]) -> bool) -> Option<FontFile> {
    if let Some(dir) = std::env::var_os("GIZLET_FONT_DIR") {
        if let Some(file) = fonts_in(Path::new(&dir)).into_iter().find_map(|path| read(path, &usable)) {
            return Some(file);
        }
    }
    if let Some(path) = std::env::var_os("FORGE_FONT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            if let Some(file) = read(path, &usable) {
                return Some(file);
            }
        }
    }
    SYSTEM_FONTS
        .iter()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .find_map(|path| read(path, &usable))
}

/// The fonts in a directory, a regular or sans face first.
fn fonts_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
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
    found.sort_by_key(|path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        !(name.contains("regular") || name.contains("sans"))
    });
    found
}

fn read(path: PathBuf, usable: &impl Fn(&[u8]) -> bool) -> Option<FontFile> {
    let data = std::fs::read(&path).ok()?;
    if !usable(&data) {
        return None;
    }
    let extension = match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("otf") => ".otf",
        _ => ".ttf",
    };
    Some(FontFile { data, extension })
}
