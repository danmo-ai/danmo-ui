//! Procedural wallpapers that stand in for the desktop behind the window.

use danmo_ui_core::SidebarMaterial;
use egui::{Color32, ColorImage};

const WIDTH: usize = 640;
const HEIGHT: usize = 420;
/// The blurred copy is computed at a quarter of the resolution.
const SHRINK: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wallpaper {
    Dusk,
    Lagoon,
    Meadow,
    Stripes,
    Black,
    White,
}

impl Wallpaper {
    pub const ALL: [(Wallpaper, &'static str); 6] = [
        (Wallpaper::Dusk, "晚霞"),
        (Wallpaper::Lagoon, "海湾"),
        (Wallpaper::Meadow, "草坡"),
        (Wallpaper::Stripes, "条纹"),
        (Wallpaper::Black, "纯黑"),
        (Wallpaper::White, "纯白"),
    ];

    fn pixel(self, x: f32, y: f32) -> [f32; 3] {
        match self {
            Wallpaper::Dusk => hills(
                x,
                y,
                [[0.98, 0.72, 0.42], [0.93, 0.42, 0.45], [0.45, 0.25, 0.62]],
                [[0.80, 0.30, 0.42], [0.52, 0.20, 0.50], [0.22, 0.14, 0.38]],
                (0.30, 0.36),
            ),
            Wallpaper::Lagoon => hills(
                x,
                y,
                [[0.55, 0.90, 0.92], [0.20, 0.62, 0.90], [0.16, 0.32, 0.80]],
                [[0.10, 0.70, 0.75], [0.08, 0.45, 0.78], [0.10, 0.20, 0.55]],
                (0.18, 0.28),
            ),
            Wallpaper::Meadow => hills(
                x,
                y,
                [[0.95, 0.93, 0.70], [0.62, 0.85, 0.72], [0.35, 0.68, 0.80]],
                [[0.55, 0.75, 0.30], [0.22, 0.58, 0.35], [0.08, 0.36, 0.30]],
                (0.36, 0.30),
            ),
            Wallpaper::Stripes => {
                let palette = [
                    [0.95, 0.25, 0.25],
                    [0.98, 0.98, 0.98],
                    [0.10, 0.45, 0.95],
                    [0.08, 0.08, 0.10],
                    [0.98, 0.75, 0.10],
                    [0.15, 0.70, 0.45],
                ];
                palette[((x * 9.0 + y * 5.0) as usize) % palette.len()]
            }
            Wallpaper::Black => [0.0; 3],
            Wallpaper::White => [1.0; 3],
        }
    }
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// A sky gradient with a sun and three layered ridges.
fn hills(x: f32, y: f32, sky: [[f32; 3]; 3], land: [[f32; 3]; 3], sun: (f32, f32)) -> [f32; 3] {
    let t = (1.0 - y / 0.7 + x * 0.25).clamp(0.0, 1.0);
    let mut color = if t < 0.5 {
        lerp(sky[0], sky[1], t * 2.0)
    } else {
        lerp(sky[1], sky[2], t * 2.0 - 1.0)
    };
    let d = (((x - sun.0) * 1.5).powi(2) + (y - sun.1).powi(2)).sqrt();
    color = lerp(color, [1.0, 0.97, 0.88], (1.0 - d / 0.35).max(0.0) * 0.6);
    if d < 0.07 {
        color = [1.0, 0.97, 0.9];
    }
    for (i, layer) in land.into_iter().enumerate() {
        let k = i as f32;
        let ridge = 0.40
            + k * 0.17
            + 0.10 * (x * (4.0 + k * 1.7) + k * 2.1).sin()
            + 0.03 * (x * 11.0 + k).sin();
        if y > ridge {
            let shade = layer.map(|c| c * 0.7);
            color = lerp(layer, shade, (y - ridge) / 0.35);
        }
    }
    color
}

fn to_color(rgb: [f32; 3]) -> Color32 {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// A wallpaper and its blurred, downsampled copy.
pub struct Backdrop {
    pub sharp: ColorImage,
    blurred: Vec<Color32>,
}

impl Backdrop {
    /// `blur` is the blur radius as a fraction of the wallpaper's width.
    pub fn new(wallpaper: Wallpaper, blur: f32) -> Self {
        let pixels: Vec<[f32; 3]> = (0..WIDTH * HEIGHT)
            .map(|i| {
                let x = (i % WIDTH) as f32 / WIDTH as f32;
                let y = (i / WIDTH) as f32 / HEIGHT as f32;
                wallpaper.pixel(x, y)
            })
            .collect();
        let (w, h) = (WIDTH / SHRINK, HEIGHT / SHRINK);
        let mut small = vec![[0.0f32; 3]; w * h];
        for (i, cell) in small.iter_mut().enumerate() {
            let (cx, cy) = ((i % w) * SHRINK, (i / w) * SHRINK);
            for dy in 0..SHRINK {
                for dx in 0..SHRINK {
                    let p = pixels[(cy + dy) * WIDTH + cx + dx];
                    for c in 0..3 {
                        cell[c] += p[c] / (SHRINK * SHRINK) as f32;
                    }
                }
            }
        }
        // Three box passes approximate a Gaussian.
        let radius = ((blur * w as f32).round() as usize).max(1);
        for _ in 0..3 {
            small = box_pass(&small, w, h, radius, false);
            small = box_pass(&small, w, h, radius, true);
        }
        Self {
            sharp: ColorImage::new([WIDTH, HEIGHT], pixels.into_iter().map(to_color).collect()),
            blurred: small.into_iter().map(to_color).collect(),
        }
    }

    /// The blurred wallpaper as seen through `material`.
    pub fn through(&self, material: &SidebarMaterial) -> ColorImage {
        ColorImage::new(
            [WIDTH / SHRINK, HEIGHT / SHRINK],
            self.blurred.iter().map(|c| material.compose(*c)).collect(),
        )
    }
}

fn box_pass(src: &[[f32; 3]], w: usize, h: usize, r: usize, vertical: bool) -> Vec<[f32; 3]> {
    let (lines, len) = if vertical { (w, h) } else { (h, w) };
    let index = |line: usize, i: usize| if vertical { i * w + line } else { line * w + i };
    let mut out = vec![[0.0; 3]; src.len()];
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        let at = |i: isize| src[index(line, i.clamp(0, len as isize - 1) as usize)];
        let r = r as isize;
        let mut sum = [0.0f32; 3];
        for i in -r..=r {
            let p = at(i);
            (0..3).for_each(|c| sum[c] += p[c]);
        }
        for i in 0..len {
            out[index(line, i)] = sum.map(|s| s * norm);
            let (add, sub) = (at(i as isize + r + 1), at(i as isize - r));
            (0..3).for_each(|c| sum[c] += add[c] - sub[c]);
        }
    }
    out
}
