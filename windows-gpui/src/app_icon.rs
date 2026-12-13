//! The app icon, drawn in code like the WinUI port of OpenBoard (`AppIconArt.cs`, MIT): a rounded
//! white or black tile with one of ten glyphs, as PNG for the Settings tiles and applied to the
//! window (title bar and taskbar) through Win32.

use std::sync::Arc;

use gpui_kit::{Image, ImageFormat, Window};

use crate::settings::AppIconStyle;

enum Shape {
    /// x, y, w, h, corner radius, alpha, stroke (0 fills).
    Box(f64, f64, f64, f64, f64, f64, f64),
    /// x, y, radius, alpha, stroke.
    Disc(f64, f64, f64, f64, f64),
    /// points, width, alpha.
    Line(Vec<(f64, f64)>, f64, f64),
    /// x, y, radius, from°, to°, width, alpha.
    Arc(f64, f64, f64, f64, f64, f64, f64),
    /// The left half of a disc: x, y, radius, alpha.
    LeftHalf(f64, f64, f64, f64),
}

impl Shape {
    fn alpha(&self) -> f64 {
        match self {
            Shape::Box(.., a, _) => *a,
            Shape::Disc(_, _, _, a, _) => *a,
            Shape::Line(_, _, a) => *a,
            Shape::Arc(.., a) => *a,
            Shape::LeftHalf(_, _, _, a) => *a,
        }
    }
}

/// The glyph on a 100×100 grid.
fn glyph(style: AppIconStyle) -> Vec<Shape> {
    use Shape::*;
    let (full, soft) = (1.0, 0.5);
    match style {
        AppIconStyle::Columns => vec![Box(12., 12., 21., 76., 8., full, 0.), Box(39.5, 12., 21., 52., 8., full, 0.), Box(67., 12., 21., 30., 8., full, 0.)],
        AppIconStyle::Roadmap => vec![Box(10., 16., 46., 16., 8., full, 0.), Box(28., 42., 50., 16., 8., full, 0.), Box(50., 68., 40., 16., 8., soft, 0.)],
        AppIconStyle::Check => vec![Disc(50., 50., 38., full, 9.), Line(vec![(32., 51.), (45., 64.), (69., 38.)], 10., full)],
        AppIconStyle::Stack => vec![Box(24., 12., 52., 9., 4.5, 0.4, 0.), Box(16., 26., 68., 10., 5., 0.7, 0.), Box(8., 42., 84., 46., 11., full, 0.)],
        AppIconStyle::Cycle => {
            let a = (-70f64).to_radians();
            vec![Arc(50., 50., 34., -50., 250., 11., full), Disc(50. + 34. * a.cos(), 50. + 34. * a.sin(), 9., full, 0.)]
        }
        AppIconStyle::Forward => vec![Line(vec![(22., 22.), (48., 50.), (22., 78.)], 12., soft), Line(vec![(50., 22.), (76., 50.), (50., 78.)], 12., full)],
        AppIconStyle::Modules => vec![
            Box(16., 16., 28., 28., 8., full, 7.),
            Box(56., 16., 28., 28., 8., full, 7.),
            Box(16., 56., 28., 28., 8., full, 7.),
            Box(52.5, 52.5, 35., 35., 10., full, 0.),
        ],
        AppIconStyle::Progress => vec![Disc(50., 50., 37., full, 9.), LeftHalf(50., 50., 23., full)],
        AppIconStyle::Checklist => vec![
            Disc(20., 20., 9., full, 0.),
            Box(38., 14., 52., 12., 6., soft, 0.),
            Disc(20., 50., 9., full, 0.),
            Box(38., 44., 40., 12., 6., soft, 0.),
            Disc(20., 80., 7.5, full, 4.5),
            Box(38., 74., 52., 12., 6., full, 0.),
        ],
        AppIconStyle::Focus => vec![Disc(50., 50., 37., full, 9.), Disc(50., 50., 19., soft, 9.), Disc(50., 50., 7., full, 0.)],
    }
}

fn round_box(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64, r: f64) -> f64 {
    let qx = (px - (x + w / 2.)).abs() - (w / 2. - r);
    let qy = (py - (y + h / 2.)).abs() - (h / 2. - r);
    let outside = (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt();
    outside + qx.max(qy).min(0.) - r
}

fn segment(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    ((px - a.0 - t * dx).powi(2) + (py - a.1 - t * dy).powi(2)).sqrt()
}

fn distance(shape: &Shape, x: f64, y: f64) -> f64 {
    let hyp = |cx: f64, cy: f64| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
    match *shape {
        Shape::Box(bx, by, w, h, r, _, stroke) if stroke > 0. => round_box(x, y, bx, by, w, h, r).abs() - stroke / 2.,
        Shape::Box(bx, by, w, h, r, _, _) => round_box(x, y, bx, by, w, h, r),
        Shape::Disc(cx, cy, r, _, stroke) if stroke > 0. => (hyp(cx, cy) - r).abs() - stroke / 2.,
        Shape::Disc(cx, cy, r, _, _) => hyp(cx, cy) - r,
        Shape::Line(ref points, width, _) => points.windows(2).map(|p| segment(x, y, p[0], p[1])).fold(f64::MAX, f64::min) - width / 2.,
        Shape::Arc(cx, cy, r, from, to, width, _) => {
            let angle = (y - cy).atan2(x - cx).to_degrees();
            let relative = ((angle - from) % 360. + 360.) % 360.;
            let d = if relative <= to - from {
                (hyp(cx, cy) - r).abs()
            } else {
                let end = |deg: f64| (cx + r * deg.to_radians().cos(), cy + r * deg.to_radians().sin());
                let (a, b) = (end(from), end(to));
                hyp(a.0, a.1).min(hyp(b.0, b.1))
            };
            d - width / 2.
        }
        Shape::LeftHalf(cx, cy, r, _) => (hyp(cx, cy) - r).max(x - cx),
    }
}

/// The icon as RGBA pixels, `size`×`size`, the tile inset by `margin` of the side.
fn render(style: AppIconStyle, dark: bool, size: usize, margin: f64) -> Vec<u8> {
    let (top, bottom) = if dark { (0.16, 0.04) } else { (1.0, 0.91) };
    let ink = if dark { 1.0 } else { 0.06 };
    let shapes = glyph(style);
    let mut pixels = vec![0u8; size * size * 4];
    let s = size as f64;
    let tile = s * (1. - 2. * margin);
    let origin = s * margin;
    let radius = tile * 0.225;
    let glyph_side = tile * 0.58;
    let glyph_origin = origin + (tile - glyph_side) / 2.;
    let grid_per_pixel = 100. / glyph_side;
    for row in 0..size {
        for column in 0..size {
            let (px, py) = (column as f64 + 0.5, row as f64 + 0.5);
            let coverage = (0.5 - round_box(px, py, origin, origin, tile, tile, radius)).clamp(0., 1.);
            if coverage <= 0. {
                continue;
            }
            let mut gray = top + (bottom - top) * ((py - origin) / tile).clamp(0., 1.);
            let (gx, gy) = ((px - glyph_origin) * grid_per_pixel, (py - glyph_origin) * grid_per_pixel);
            for shape in &shapes {
                let c = (0.5 - distance(shape, gx, gy) / grid_per_pixel).clamp(0., 1.) * shape.alpha();
                gray += (ink - gray) * c;
            }
            let v = (gray.clamp(0., 1.) * 255.).round() as u8;
            let i = (row * size + column) * 4;
            pixels[i..i + 4].copy_from_slice(&[v, v, v, (coverage * 255.).round() as u8]);
        }
    }
    pixels
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// RGBA pixels as a PNG file. The image data goes in stored (uncompressed) deflate blocks: icons
/// are small, and no compression library is needed.
fn png(rgba: &[u8], size: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity(rgba.len() + size);
    for row in rgba.chunks(size * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&(size as u32).to_be_bytes());
    header.extend_from_slice(&(size as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    out
}

/// The icon as an image for the Settings window.
pub fn image(style: AppIconStyle, dark: bool, size: usize) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, png(&render(style, dark, size, 0.04), size)))
}

#[cfg(windows)]
mod win32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn CreateIconFromResourceEx(bits: *const u8, size: u32, icon: i32, version: u32, cx: i32, cy: i32, flags: u32) -> isize;
        pub fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    }
    pub const WM_SETICON: u32 = 0x0080;
}

/// Puts the icon on the window's title bar and taskbar button.
pub fn apply(window: &Window, style: AppIconStyle, dark: bool) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
        let hwnd = handle.hwnd.get();
        // Small (title bar) and big (taskbar, Alt+Tab); the tile fills small icons edge to edge.
        for (kind, size) in [(0usize, 16usize), (1, 32)] {
            let bytes = png(&render(style, dark, size * 2, if size <= 16 { 0.0 } else { 0.04 }), size * 2);
            // SAFETY: `bytes` is a whole PNG, which Windows accepts as an icon resource; the window
            // owns the icon from here on.
            unsafe {
                let icon = win32::CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 1, 0x0003_0000, size as i32, size as i32, 0);
                if icon != 0 {
                    win32::SendMessageW(hwnd, win32::WM_SETICON, kind, icon);
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, style, dark);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_has_its_signature_and_chunks() {
        let bytes = png(&render(AppIconStyle::Columns, false, 8, 0.0), 8);
        assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
    }
}
