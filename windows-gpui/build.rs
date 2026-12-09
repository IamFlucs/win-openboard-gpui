//! Draws the app icon (three columns of cards on a dark rounded tile) into an .ico and embeds it
//! as resource 1, which is where GPUI's Windows backend loads the window icon from.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // SF Pro is embedded when its files are in fonts/ (a local build: Apple's license keeps them out
    // of the repository); without them the app uses the system UI font.
    println!("cargo:rustc-check-cfg=cfg(sf_font)");
    println!("cargo:rerun-if-changed=fonts");
    if Path::new("fonts/SF-Pro-Text-Regular.otf").exists() {
        println!("cargo:rustc-cfg=sf_font");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let ico = Path::new(&out).join("openboard.ico");
    std::fs::write(&ico, icon_file(&[16, 24, 32, 48, 64, 128, 256])).expect("write icon");
    let mut res = winresource::WindowsResource::new();
    res.set_icon_with_id(ico.to_str().expect("utf-8 path"), "1");
    res.set("ProductName", "OpenBoard");
    res.set("FileDescription", "OpenBoard");
    res.compile().expect("compile Windows resources");
}

/// RGBA pixels of the icon at `size` x `size`, 4x4 supersampled.
fn draw(size: usize) -> Vec<u8> {
    let scale = size as f32 / 64.0;
    let inside = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> bool {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return false;
        }
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    };
    let columns = [(16.0, 46.0), (28.0, 38.0), (40.0, 30.0)];
    let mut rgba = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) / 4.0) / scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / 4.0) / scale;
                    let mut c = [0f32; 4];
                    if inside(x, y, 3.0, 3.0, 61.0, 61.0, 14.0) {
                        c = [24.0, 24.0, 28.0, 255.0];
                        for (j, (cx, bottom)) in columns.iter().enumerate() {
                            if inside(x, y, cx - 4.5, 17.0, cx + 4.5, *bottom, 3.0) {
                                c = if j == 2 { [150.0, 140.0, 255.0, 255.0] } else { [255.0; 4] };
                            }
                        }
                    }
                    for k in 0..4 {
                        acc[k] += c[k] * if k < 3 { c[3] / 255.0 } else { 1.0 };
                    }
                }
            }
            let a = acc[3] / 16.0;
            let i = (py * size + px) * 4;
            for k in 0..3 {
                rgba[i + k] = if a > 0.0 { (acc[k] / 16.0 / (a / 255.0)).round().clamp(0.0, 255.0) as u8 } else { 0 };
            }
            rgba[i + 3] = a.round().clamp(0.0, 255.0) as u8;
        }
    }
    rgba
}

/// An .ico holding one 32-bit DIB per size.
fn icon_file(sizes: &[usize]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&n| {
            let rgba = draw(n);
            let mask_row = n.div_ceil(32) * 4;
            let mut dib = Vec::new();
            for v in [40u32, n as u32, (2 * n) as u32] {
                dib.extend_from_slice(&v.to_le_bytes());
            }
            dib.extend_from_slice(&1u16.to_le_bytes());
            dib.extend_from_slice(&32u16.to_le_bytes());
            dib.extend_from_slice(&0u32.to_le_bytes());
            dib.extend_from_slice(&((n * n * 4 + mask_row * n) as u32).to_le_bytes());
            dib.extend_from_slice(&[0u8; 16]);
            for y in (0..n).rev() {
                for x in 0..n {
                    let i = (y * n + x) * 4;
                    dib.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
                }
            }
            dib.extend(std::iter::repeat_n(0u8, mask_row * n));
            dib
        })
        .collect();
    let mut file = Vec::new();
    file.extend_from_slice(&[0, 0, 1, 0]);
    file.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (n, img) in sizes.iter().zip(&images) {
        let b = if *n >= 256 { 0 } else { *n as u8 };
        file.extend_from_slice(&[b, b, 0, 0]);
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&(img.len() as u32).to_le_bytes());
        file.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += img.len();
    }
    for img in images {
        file.extend(img);
    }
    file
}
