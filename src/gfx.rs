//! Drawing on a 4:3 canvas scaled to the window, and text from atlases that
//! hold only the characters each size has drawn.
//!
//! Everything is drawn in canvas pixels inside a `Camera2D` that scales and
//! letterboxes the canvas, so the R36S's panel draws it 1:1, a 1024×768 panel
//! draws it larger, and a desktop window of any shape keeps the same layout.
//! Text atlases are rasterized at the window's pixel size for each text size,
//! so letters stay crisp at every scale.

use raylib_sys::{self as ffi, Camera2D, Color, Font, Rectangle, Vector2};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::{c_int, CString};
use std::cell::OnceCell;
use std::sync::OnceLock;

pub const W: f32 = 640.0;
pub const H: f32 = 480.0;

pub const fn rgb(hex: u32) -> Color {
    Color {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
        a: 255,
    }
}

pub fn fade(c: Color, a: f32) -> Color {
    Color {
        a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8,
        ..c
    }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
}

pub fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// ---- The view ----------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub cw: f32,
    pub ch: f32,
    pub ox: f32,
    pub oy: f32,
    pub zoom: f32,
    /// Window pixels per canvas pixel, for text atlases.
    pub px: f32,
}

impl View {
    /// The canvas letterboxed into a window of `sw` × `sh` pixels.
    pub fn fit(cw: f32, ch: f32, sw: f32, sh: f32, dpi: f32) -> View {
        let zoom = (sw / cw).min(sh / ch).max(0.05);
        View {
            cw,
            ch,
            ox: ((sw - cw * zoom) / 2.0).floor(),
            oy: ((sh - ch * zoom) / 2.0).floor(),
            zoom,
            px: zoom * dpi,
        }
    }

    /// The canvas placed in a window rectangle.
    pub fn inset(cw: f32, ch: f32, x: f32, y: f32, w: f32, h: f32, dpi: f32) -> View {
        let zoom = (w / cw).min(h / ch).max(0.05);
        View {
            cw,
            ch,
            ox: (x + (w - cw * zoom) / 2.0).floor(),
            oy: (y + (h - ch * zoom) / 2.0).floor(),
            zoom,
            px: zoom * dpi,
        }
    }

    pub fn camera(&self, shake: (f32, f32)) -> Camera2D {
        Camera2D {
            offset: v(self.ox + shake.0 * self.zoom, self.oy + shake.1 * self.zoom),
            target: v(0.0, 0.0),
            rotation: 0.0,
            zoom: self.zoom,
        }
    }

    /// The canvas rectangle in window pixels.
    pub fn window_rect(&self) -> (f32, f32, f32, f32) {
        (self.ox, self.oy, self.cw * self.zoom, self.ch * self.zoom)
    }
}

thread_local! {
    static CURRENT: RefCell<f32> = const { RefCell::new(1.0) };
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::default());
}

static FONT_DATA: OnceLock<Option<(&'static [u8], &'static str)>> = OnceLock::new();

/// Sets the font file the atlases are built from. Call once, before drawing.
pub fn set_font(data: Vec<u8>, extension: &'static str) {
    let leaked: &'static [u8] = Box::leak(data.into_boxed_slice());
    let _ = FONT_DATA.set(Some((leaked, extension)));
}

pub fn has_font() -> bool {
    FONT_DATA.get().is_some_and(|font| font.is_some())
}

/// Whether a font file holds a glyph for every printable ASCII character and
/// every one of `chars`. Reads the file itself, so it needs no window.
pub fn font_has(data: &[u8], chars: &[char]) -> bool {
    let mut cps: Vec<i32> = (32..127).collect();
    cps.extend(chars.iter().map(|&ch| ch as i32));
    let mut count: c_int = 0;
    unsafe {
        let glyphs = ffi::LoadFontData(
            data.as_ptr(),
            data.len() as c_int,
            16,
            cps.as_ptr(),
            cps.len() as c_int,
            ffi::FontType::FONT_DEFAULT as c_int,
            &mut count,
        );
        if glyphs.is_null() {
            return false;
        }
        let found: Vec<i32> = (0..count.max(0) as usize).map(|i| (*glyphs.add(i)).value).collect();
        ffi::UnloadFontData(glyphs, count);
        cps.iter().all(|cp| found.contains(cp))
    }
}

/// The drawing area in window pixels and the window pixels per point.
pub fn surface() -> (f32, f32, f32) {
    unsafe {
        if cfg!(target_os = "macos") {
            (ffi::GetRenderWidth() as f32, ffi::GetRenderHeight() as f32, 1.0)
        } else {
            (
                ffi::GetScreenWidth() as f32,
                ffi::GetScreenHeight() as f32,
                ffi::GetWindowScaleDPI().x.max(1.0),
            )
        }
    }
}

/// The canvas view of the whole window, letterboxed.
pub fn window_view() -> View {
    let (sw, sh, dpi) = surface();
    View::fit(W, H, sw, sh, dpi)
}

/// Starts drawing in canvas pixels.
pub fn begin(view: View) {
    CURRENT.with(|px| *px.borrow_mut() = view.px);
    FONTS.with(|fonts| fonts.borrow_mut().frame(view.px));
    canvas(view);
}

/// Back to canvas pixels after drawing through another camera.
pub fn canvas(view: View) {
    unsafe { ffi::BeginMode2D(view.camera((0.0, 0.0))) };
}

pub fn end() {
    unsafe { ffi::EndMode2D() };
}

/// Builds the text atlases for a window pixel scale, without starting a frame.
pub fn prepare(px: f32) {
    CURRENT.with(|current| *current.borrow_mut() = px);
    FONTS.with(|fonts| fonts.borrow_mut().frame(px));
}

/// Covers whatever lies outside the canvas, in window pixels.
pub fn letterbox(view: View, c: Color) {
    let (sw, sh, _) = surface();
    let (x, y, w, h) = view.window_rect();
    let r = |x: f32, y: f32, w: f32, h: f32| unsafe {
        if w > 0.0 && h > 0.0 {
            ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c);
        }
    };
    r(0.0, 0.0, x, sh);
    r(x + w, 0.0, sw - x - w, sh);
    r(0.0, 0.0, sw, y);
    r(0.0, y + h, sw, sh - y - h);
}

// ---- Shapes ------------------------------------------------------------

pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    unsafe { ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, c) }
}

fn segs(r: f32) -> i32 {
    ((r / 1.5) as i32).clamp(6, 24)
}

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if w <= 0.0 || h <= 0.0 || c.a == 0 {
        return;
    }
    let roundness = (2.0 * r / w.min(h)).min(1.0);
    unsafe {
        ffi::DrawRectangleRounded(Rectangle { x, y, width: w, height: h }, roundness, segs(r), c)
    }
}

pub fn rrect_lines(x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: Color) {
    if w <= thick || h <= thick || c.a == 0 {
        return;
    }
    let (x, y, w, h) = (x + thick / 2.0, y + thick / 2.0, w - thick, h - thick);
    let roundness = (2.0 * (r - thick / 2.0).max(0.5) / w.min(h)).min(1.0);
    unsafe {
        ffi::DrawRectangleRoundedLinesEx(
            Rectangle { x, y, width: w, height: h },
            roundness,
            segs(r),
            thick,
            c,
        )
    }
}

pub fn circle(x: f32, y: f32, r: f32, c: Color) {
    if r > 0.0 {
        unsafe { ffi::DrawCircleV(v(x, y), r, c) }
    }
}

#[allow(dead_code)]
pub fn circle_lines(x: f32, y: f32, r: f32, thick: f32, c: Color) {
    if r > 0.0 && thick > 0.0 {
        unsafe { ffi::DrawRing(v(x, y), (r - thick / 2.0).max(0.0), r + thick / 2.0, 0.0, 360.0, segs(r) * 2, c) }
    }
}

pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32, c: Color) {
    unsafe { ffi::DrawEllipseV(v(x, y), rx, ry, c) }
}

/// A ring between two radii, from `a0` to `a1` degrees (0 is right, clockwise on screen).
pub fn ring(x: f32, y: f32, r0: f32, r1: f32, a0: f32, a1: f32, c: Color) {
    if r1 > r0 {
        unsafe { ffi::DrawRing(v(x, y), r0, r1, a0, a1, segs(r1) * 2, c) }
    }
}

pub fn line(x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, c: Color) {
    unsafe { ffi::DrawLineEx(v(x1, y1), v(x2, y2), thick, c) }
}

/// A filled triangle in any winding.
pub fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (b, c) = if cross > 0.0 { (c, b) } else { (b, c) };
    unsafe { ffi::DrawTriangle(v(a.0, a.1), v(b.0, b.1), v(c.0, c.1), col) }
}

/// A regular polygon; `rotation` in degrees.
pub fn poly(x: f32, y: f32, sides: i32, r: f32, rotation: f32, c: Color) {
    if r > 0.0 {
        unsafe { ffi::DrawPoly(v(x, y), sides, r, rotation, c) }
    }
}

pub fn grad_v(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
    unsafe {
        ffi::DrawRectangleGradientEx(
            Rectangle { x, y, width: w, height: h },
            top,
            bottom,
            bottom,
            top,
        )
    }
}

/// A soft round light that fades to nothing at `r`.
///
/// raylib's `DrawCircleGradient` rasterises the gradient on the CPU for every
/// call. The game draws dozens of large glows every frame (floor, menu embers,
/// sparks, the player), which stutters on the handheld. Instead we rasterise
/// one white radial texture at startup and tint+scale it here: a single
/// textured quad per glow, with no per-pixel work on the device.
pub fn glow(x: f32, y: f32, r: f32, c: Color) {
    if r <= 0.0 {
        return;
    }
    let tex = glow_texture();
    let d = r * 2.0;
    unsafe { ffi::DrawTextureEx(tex, v(x - r, y - r), 0.0, d / GLOW_N as f32, c) }
}

const GLOW_N: i32 = 96;

thread_local! {
    static GLOW_TEX: OnceCell<ffi::Texture2D> = const { OnceCell::new() };
}

fn glow_texture() -> ffi::Texture2D {
    GLOW_TEX.with(|cell| {
        *cell.get_or_init(|| unsafe {
            let n = GLOW_N;
            let mut image = ffi::GenImageColor(n, n, Color { r: 255, g: 255, b: 255, a: 0 });
            let mid = (n - 1) as f32 / 2.0;
            for y in 0..n {
                for x in 0..n {
                    let dx = x as f32 - mid;
                    let dy = y as f32 - mid;
                    let t = (dx * dx + dy * dy).sqrt() / mid;
                    if t <= 1.0 {
                        let fall = (1.0 - t).powi(2);
                        let a = (fall * 255.0) as u8;
                        ffi::ImageDrawPixel(&mut image, x, y, Color { r: 255, g: 255, b: 255, a });
                    }
                }
            }
            let texture = ffi::LoadTextureFromImage(image);
            ffi::UnloadImage(image);
            ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            texture
        })
    })
}

/// Draws what `f` draws with additive blending, for light.
///
/// Switching the blend mode flushes raylib's render batch, so doing it once
/// per particle (hundreds of times a frame) stalls the handheld. Nested and
/// repeated calls share a single switch via this depth counter: only the
/// outermost call touches the GPU state.
pub fn additive(f: impl FnOnce()) {
    ADDITIVE_DEPTH.with(|depth| {
        let outer = depth.replace(depth.get() + 1) == 0;
        if outer {
            unsafe { ffi::BeginBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32) };
        }
        f();
        let now = depth.get() - 1;
        depth.set(now);
        if outer {
            unsafe { ffi::EndBlendMode() };
        }
    });
}

thread_local! {
    static ADDITIVE_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

// ---- Text --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Atlas {
    chars: BTreeSet<i32>,
    font: Option<Font>,
    dirty: bool,
}

#[derive(Default)]
struct Fonts {
    px: f32,
    atlases: HashMap<i32, Atlas>,
}

fn load(px: i32, chars: &BTreeSet<i32>) -> Option<Font> {
    let (data, extension) = FONT_DATA.get().and_then(|font| *font)?;
    let cps: Vec<i32> = chars.iter().copied().collect();
    let file_type = CString::new(extension).ok()?;
    unsafe {
        let font = ffi::LoadFontFromMemory(
            file_type.as_ptr(),
            data.as_ptr(),
            data.len() as i32,
            px,
            cps.as_ptr(),
            cps.len() as i32,
        );
        ffi::SetTextureFilter(font.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        Some(font)
    }
}

impl Fonts {
    fn frame(&mut self, px: f32) {
        if (px - self.px).abs() > 1e-3 {
            for atlas in self.atlases.values_mut() {
                if let Some(font) = atlas.font.take() {
                    unsafe { ffi::UnloadFont(font) };
                }
            }
            self.atlases.clear();
            self.px = px;
        }
        for (&px, atlas) in self.atlases.iter_mut() {
            if atlas.dirty {
                if let Some(font) = atlas.font.take() {
                    unsafe { ffi::UnloadFont(font) };
                }
                atlas.font = load(px, &atlas.chars);
                atlas.dirty = false;
            }
        }
    }

    fn size_key(&self, size: f32) -> i32 {
        ((size * self.px / 2.0).round() as i32 * 2).clamp(8, 240)
    }

    /// The font for a canvas text size holding `s`'s characters.
    fn get(&mut self, size: f32, s: &str) -> Option<Font> {
        if FONT_DATA.get().and_then(|font| *font).is_none() {
            return None;
        }
        let px = self.size_key(size);
        let atlas = self
            .atlases
            .entry(px)
            .or_insert_with(|| Atlas { chars: (32..127).collect(), font: None, dirty: false });
        for ch in s.chars() {
            if atlas.chars.insert(ch as i32) {
                atlas.dirty = true;
            }
        }
        // A new atlas loads at once; one that gained characters is rebuilt next
        // frame, since this frame's batch may still use its texture.
        if atlas.font.is_none() {
            atlas.font = load(px, &atlas.chars);
            atlas.dirty = false;
        }
        atlas.font
    }
}

fn current_font(size: f32, s: &str) -> Option<Font> {
    FONTS.with(|fonts| fonts.borrow_mut().get(size, s))
}

pub fn measure(s: &str, size: f32) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    match current_font(size, s) {
        Some(font) => unsafe { ffi::MeasureTextEx(font, c.as_ptr(), size, 0.0).x },
        None => unsafe { ffi::MeasureTextEx(ffi::GetFontDefault(), c.as_ptr(), size, 0.0).x },
    }
}

/// Draws `s` with its top at `y`. Returns its width.
pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color, align: Align) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    let font = current_font(size, s);
    unsafe {
        let font = font.unwrap_or_else(|| ffi::GetFontDefault());
        let w = ffi::MeasureTextEx(font, c.as_ptr(), size, 0.0).x;
        let x = match align {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        ffi::DrawTextEx(font, c.as_ptr(), v(x, y), size, 0.0, color);
        w
    }
}

/// Text with a solid outline, for titles and numbers over busy scenes.
pub fn text_outlined(
    s: &str,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
    outline: Color,
    thick: f32,
    align: Align,
) -> f32 {
    let d = thick;
    for (dx, dy) in [
        (-d, 0.0),
        (d, 0.0),
        (0.0, -d),
        (0.0, d),
        (-d * 0.7, -d * 0.7),
        (d * 0.7, -d * 0.7),
        (-d * 0.7, d * 0.7),
        (d * 0.7, d * 0.7),
    ] {
        text(s, x + dx, y + dy, size, outline, align);
    }
    text(s, x, y, size, color, align)
}

/// Text in a box `w` wide, broken at spaces (English) or between characters
/// (Chinese). Returns the height used.
pub fn text_wrapped(
    s: &str,
    x: f32,
    y: f32,
    w: f32,
    size: f32,
    line_h: f32,
    color: Color,
    align: Align,
) -> f32 {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let cjk = s.chars().any(|c| c as u32 >= 0x2E80);
    let pieces: Vec<String> = if cjk {
        s.chars().map(String::from).collect()
    } else {
        s.split(' ').map(|p| format!("{p} ")).collect()
    };
    for piece in pieces {
        let trial = format!("{cur}{piece}");
        if !cur.is_empty() && measure(trial.trim_end(), size) > w {
            lines.push(cur.trim_end().to_string());
            cur = piece.trim_start().to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.trim().is_empty() {
        lines.push(cur.trim_end().to_string());
    }
    let ax = match align {
        Align::Left => x,
        Align::Center => x + w / 2.0,
        Align::Right => x + w,
    };
    for (i, l) in lines.iter().enumerate() {
        text(l, ax, y + i as f32 * line_h, size, color, align);
    }
    lines.len() as f32 * line_h
}
