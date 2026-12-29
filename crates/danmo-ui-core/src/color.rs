//! Small colour helpers shared by the design tokens.

use egui::Color32;

/// OKLCH colour: perceptual lightness, chroma and hue (degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

impl Oklch {
    pub fn from_color(color: Color32) -> Self {
        let r = srgb_to_linear(color.r());
        let g = srgb_to_linear(color.g());
        let b = srgb_to_linear(color.b());

        let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b;
        let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s = 0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b;

        let l_ = l.cbrt();
        let m_ = m.cbrt();
        let s_ = s.cbrt();

        let ok_l = 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_;
        let ok_a = 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_;
        let ok_b = 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_;

        let mut h = ok_b.atan2(ok_a).to_degrees();
        if h < 0.0 {
            h += 360.0;
        }
        Self {
            l: ok_l,
            c: (ok_a * ok_a + ok_b * ok_b).sqrt(),
            h,
        }
    }

    pub fn to_color(self) -> Color32 {
        let [r, g, b] = self.to_linear();
        Color32::from_rgb(linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b))
    }

    /// Like [`Self::to_color`], but lowers chroma until the colour fits sRGB,
    /// so lightness and hue survive instead of drifting through clipping.
    pub fn to_color_in_gamut(self) -> Color32 {
        let mut candidate = self;
        while candidate.c > 0.0
            && candidate
                .to_linear()
                .iter()
                .any(|v| !(-0.002..=1.002).contains(v))
        {
            candidate.c = (candidate.c - 0.004).max(0.0);
        }
        candidate.to_color()
    }

    fn to_linear(self) -> [f32; 3] {
        let a = self.c * self.h.to_radians().cos();
        let b = self.c * self.h.to_radians().sin();

        let l_ = self.l + 0.396_337_78 * a + 0.215_803_76 * b;
        let m_ = self.l - 0.105_561_346 * a - 0.063_854_17 * b;
        let s_ = self.l - 0.089_484_18 * a - 1.291_485_5 * b;

        let l = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let s = s_ * s_ * s_;

        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }
}

/// Move `color`'s OKLCH lightness away from `against` until the pair reaches
/// `target` contrast. Hue is kept; a colour that already passes is unchanged.
pub fn ensure_contrast(color: Color32, against: Color32, target: f32) -> Color32 {
    if contrast_ratio(color, against) >= target {
        return color;
    }
    let lighten = contrast_ratio(Color32::WHITE, against) > contrast_ratio(Color32::BLACK, against);
    let mut candidate = Oklch::from_color(color);
    loop {
        candidate.l = (candidate.l + if lighten { 0.01 } else { -0.01 }).clamp(0.0, 1.0);
        let next = candidate.to_color_in_gamut();
        if contrast_ratio(next, against) >= target || candidate.l <= 0.0 || candidate.l >= 1.0 {
            return next;
        }
    }
}

/// Relative luminance of a colour (sRGB, 0..1).
pub fn relative_luminance(color: Color32) -> f32 {
    0.2126 * srgb_to_linear(color.r())
        + 0.7152 * srgb_to_linear(color.g())
        + 0.0722 * srgb_to_linear(color.b())
}

/// WCAG contrast ratio between two opaque colours (1:1 through 21:1).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let a = relative_luminance(a);
    let b = relative_luminance(b);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn srgb_to_linear(value: u8) -> f32 {
    let v = value as f32 / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> u8 {
    let v = value.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Return `color` with a new alpha (0-255), scaling its premultiplied RGB
/// channels so the hue and brightness stay consistent when composited.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    let old = color.a();
    if old == alpha {
        return color;
    }
    if old == 0 {
        return Color32::from_rgba_premultiplied(0, 0, 0, alpha);
    }
    let scale = |channel: u8| {
        ((channel as u32 * alpha as u32 + old as u32 / 2) / old as u32).min(255) as u8
    };
    Color32::from_rgba_premultiplied(scale(color.r()), scale(color.g()), scale(color.b()), alpha)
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

/// Source-over compositing of premultiplied `fg` on top of opaque `bg`.
pub fn over(fg: Color32, bg: Color32) -> Color32 {
    if fg.a() == 255 {
        return fg;
    }
    if fg.a() == 0 {
        return bg;
    }
    let a = fg.a() as f32 / 255.0;
    let blend = |f: u8, b: u8| (f as f32 + b as f32 * (1.0 - a)).round().min(255.0) as u8;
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
    fn with_alpha_scales_premultiplied_channels() {
        let opaque = Color32::from_rgb(200, 100, 50);
        let half = with_alpha(opaque, 128);
        assert_eq!(half.a(), 128);
        assert!(half.r() <= 100 && half.r() >= 99);
        assert!(half.g() <= 50 && half.g() >= 49);
        assert!(half.b() <= 25 && half.b() >= 24);
        assert_eq!(with_alpha(half, 128), half);
        assert_eq!(with_alpha(Color32::TRANSPARENT, 0), Color32::TRANSPARENT);
    }

    #[test]
    fn over_composites_premultiplied_channels() {
        let half_white = with_alpha(Color32::WHITE, 128);
        let mixed = over(half_white, Color32::BLACK);
        assert!((mixed.r() as i32 - 128).abs() <= 1, "{mixed:?}");
    }

    #[test]
    fn ensure_contrast_keeps_hue() {
        let blue = Color32::from_rgb(0x00, 0x88, 0xff);
        let fixed = ensure_contrast(blue, Color32::WHITE, 4.5);
        assert!(contrast_ratio(fixed, Color32::WHITE) >= 4.5);
        assert!((Oklch::from_color(fixed).h - Oklch::from_color(blue).h).abs() < 4.0);
        assert_eq!(
            ensure_contrast(Color32::BLACK, Color32::WHITE, 4.5),
            Color32::BLACK
        );
    }

    #[test]
    fn opaque_over_returns_foreground() {
        let a = Color32::from_rgb(10, 20, 30);
        let b = Color32::from_rgb(200, 100, 50);
        assert_eq!(over(a, b), a);
    }
}

#[cfg(test)]
mod seed_tests {
    use super::*;

    #[test]
    fn oklch_round_trips_common_colors() {
        for color in [
            Color32::from_rgb(0x0a, 0x84, 0xff),
            Color32::from_rgb(0xff, 0x9f, 0x0a),
            Color32::from_rgb(0x32, 0xd7, 0x4b),
            Color32::from_rgb(0x80, 0x80, 0x80),
        ] {
            let back = Oklch::from_color(color).to_color();
            assert!(
                (back.r() as i32 - color.r() as i32).abs() <= 2
                    && (back.g() as i32 - color.g() as i32).abs() <= 2
                    && (back.b() as i32 - color.b() as i32).abs() <= 2,
                "{color:?} -> {back:?}"
            );
        }
    }

    #[test]
    fn luminance_orders_black_white() {
        assert!(relative_luminance(Color32::WHITE) > relative_luminance(Color32::BLACK));
        assert!(relative_luminance(Color32::WHITE) > 0.9);
    }

    #[test]
    fn contrast_ratio_matches_wcag_reference_values() {
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.001);
        assert_eq!(contrast_ratio(Color32::WHITE, Color32::WHITE), 1.0);

        let apple_blue = Color32::from_rgb(0x00, 0x7a, 0xff);
        assert!((contrast_ratio(apple_blue, Color32::WHITE) - 4.017).abs() < 0.001);
        assert_eq!(
            contrast_ratio(apple_blue, Color32::WHITE),
            contrast_ratio(Color32::WHITE, apple_blue)
        );
    }
}
