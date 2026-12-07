//! Small colour helpers shared by the design tokens.

use egui::Color32;

/// Return `color` with a new alpha (0-255).
pub const fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Linear interpolation in sRGB space. Good enough for UI tokens.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// Source-over compositing of `fg` on top of `bg`.
pub fn over(fg: Color32, bg: Color32) -> Color32 {
    if fg.a() == 255 {
        return fg;
    }
    if fg.a() == 0 {
        return bg;
    }
    let a = fg.a() as f32 / 255.0;
    let blend = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        blend(fg.r(), bg.r()),
        blend(fg.g(), bg.g()),
        blend(fg.b(), bg.b()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_endpoints_is_identity() {
        let a = Color32::from_rgb(10, 20, 30);
        let b = Color32::from_rgb(200, 100, 50);
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
    }

    #[test]
    fn opaque_over_returns_foreground() {
        let a = Color32::from_rgb(10, 20, 30);
        let b = Color32::from_rgb(200, 100, 50);
        assert_eq!(over(a, b), a);
    }
}
