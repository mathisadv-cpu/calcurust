//! Dessine l'icône de l'application et l'intègre à l'exécutable Windows.

use image::{ImageFormat, Rgba, RgbaImage, imageops};
use std::{env, path::PathBuf};

/// Distance signée à un rectangle arrondi (négative à l'intérieur).
fn rounded(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - (hw - r);
    let dy = (y - cy).abs() - (hh - r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn draw() -> RgbaImage {
    RgbaImage::from_fn(1024, 1024, |px, py| {
        let (x, y) = (px as f32 / 1024.0, py as f32 / 1024.0);
        if rounded(x, y, 0.5, 0.5, 0.47, 0.47, 0.2) > 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        if rounded(x, y, 0.5, 0.27, 0.31, 0.1, 0.05) < 0.0 {
            return Rgba([255, 244, 236, 255]);
        }
        for row in 0..3 {
            for col in 0..3 {
                let (cx, cy) = (0.265 + col as f32 * 0.235, 0.49 + row as f32 * 0.165);
                if rounded(x, y, cx, cy, 0.075, 0.055, 0.035) < 0.0 {
                    return if col == 2 { Rgba([48, 22, 14, 255]) } else { Rgba([255, 214, 192, 255]) };
                }
            }
        }
        let t = y;
        let mix = |a: f32, b: f32| (a + (b - a) * t) as u8;
        Rgba([mix(232.0, 176.0), mix(104.0, 50.0), mix(58.0, 26.0), 255])
    })
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon = imageops::resize(&draw(), 256, 256, imageops::FilterType::Lanczos3);
    icon.save_with_format(out.join("icon.ico"), ImageFormat::Ico).unwrap();
    icon.save_with_format(out.join("icon.png"), ImageFormat::Png).unwrap();
    std::fs::write(out.join("icon.rgba"), icon.as_raw()).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(out.join("icon.ico").to_str().unwrap());
        res.set("ProductName", "Calcurust");
        res.set("FileDescription", "Calcurust");
        res.compile().unwrap();
    }
}
