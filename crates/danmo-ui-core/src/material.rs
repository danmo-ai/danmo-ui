//! Experimental translucent sidebar material.
//!
//! The material lets a limited share of the backdrop's brightness through and
//! keeps more of its colour, the way system sidebar materials do. Text drawn
//! on it is re-tuned against the worst surface the material can produce, so
//! readable text stays at 4.5:1 or better. Nothing here changes the default
//! opaque [`Theme`].

use egui::Color32;

use crate::color::{contrast_ratio, ensure_contrast, mix, over, relative_luminance, with_alpha};
use crate::theme::Theme;

/// Minimum contrast for icons and focus rings on the material.
pub const GRAPHIC_CONTRAST: f32 = 3.0;

/// Minimum contrast for readable text on the material.
pub const MIN_CONTRAST: f32 = 4.5;

/// A translucent sidebar surface derived from one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarMaterial {
    /// Opaque colour of the material with nothing showing through.
    pub base: Color32,
    /// Share of the backdrop's brightness that passes through (sRGB, 0..1).
    pub transmission: f32,
    /// Share of the backdrop's colour that passes through (0..1).
    pub chroma: f32,
    /// The surface closest to the text colour that [`Self::compose`] returns.
    pub limit: Color32,
    /// Gaussian blur radius, in points, for a host that blurs its own backdrop.
    pub blur_radius: f32,
    strength: f32,
    dark: bool,
}

impl SidebarMaterial {
    /// Default position of the strength control.
    pub const DEFAULT_STRENGTH: f32 = 0.7;

    /// `strength` runs from 0 (opaque) to 1 (the most backdrop allowed).
    pub fn new(theme: &Theme, strength: f32) -> Self {
        let strength = strength.clamp(0.0, 1.0);
        let dark = theme.mode.is_dark();
        let base = theme.palette.bg_elevated;
        let transmission = strength * if dark { 0.24 } else { 0.30 };
        let extreme = if dark { Color32::WHITE } else { Color32::BLACK };
        Self {
            base,
            transmission,
            chroma: strength * if dark { 0.7 } else { 0.4 },
            limit: mix(base, extreme, transmission),
            blur_radius: 28.0,
            strength,
            dark,
        }
    }

    /// The opaque surface seen through the material over `backdrop`.
    pub fn compose(&self, backdrop: Color32) -> Color32 {
        if self.strength <= 0.0 {
            return self.base;
        }
        let target = relative_luminance(mix(self.base, backdrop, self.transmission));
        let source = linear(backdrop);
        let source_l = luminance(source);
        let neutral = [target; 3];
        let mut out = neutral;
        if source_l > 1e-4 {
            // Carry the backdrop's hue over at the target brightness.
            let scale = target / source_l;
            let mut amount = self.chroma;
            for channel in source {
                let delta = channel * scale - target;
                if delta > 1e-6 {
                    amount = amount.min((1.0 - target) / delta);
                } else if delta < -1e-6 {
                    amount = amount.min(target / -delta);
                }
            }
            let amount = amount.max(0.0);
            out = source.map(|channel| target + (channel * scale - target) * amount);
        }
        let color = encode(out);
        // Rounding to 8 bits can step just past the limit.
        if self.within_limit(color) {
            color
        } else {
            self.limit
        }
    }

    fn within_limit(&self, color: Color32) -> bool {
        let (l, limit) = (relative_luminance(color), relative_luminance(self.limit));
        if self.dark {
            l <= limit
        } else {
            l >= limit
        }
    }

    /// Translucent fill to paint over a system material (macOS vibrancy,
    /// Windows Mica) that already limits the backdrop itself.
    pub fn native_tint(&self) -> Color32 {
        with_alpha(self.base, ((1.0 - self.strength) * 255.0).round() as u8)
    }

    /// `theme` with the inks used on this material re-tuned for legibility.
    pub fn theme(&self, theme: &Theme) -> Theme {
        if self.strength <= 0.0 {
            return *theme;
        }
        let mut out = *theme;
        let p = &mut out.palette;
        let limit = self.limit;
        // A small margin covers coloured surfaces of the same luminance.
        let fit = |ink: Color32, against: Color32, target: f32| {
            ensure_contrast(ink, against, target + 0.15)
        };
        let selected = |wash: Color32| over(wash, limit);
        let worst_row = [selected(p.accent_tint), selected(p.selection_inactive)]
            .into_iter()
            .min_by(|a, b| {
                let key = |c: &Color32| {
                    let l = relative_luminance(*c);
                    if self.dark {
                        -l
                    } else {
                        l
                    }
                };
                key(a).total_cmp(&key(b))
            })
            .unwrap_or(limit);
        let field = over(p.control_fill, limit);

        p.label_primary = fit(p.label_primary, worst_row, 7.0);
        p.label_secondary = fit(fit(p.label_secondary, limit, 5.5), worst_row, MIN_CONTRAST);
        // The search icon is tertiary ink on the field wash.
        p.label_tertiary = fit(
            fit(p.label_tertiary, limit, MIN_CONTRAST),
            field,
            MIN_CONTRAST,
        );
        p.label_quaternary = fit(p.label_quaternary, limit, 2.0);
        p.accent_text = fit(p.accent_text, limit, MIN_CONTRAST);
        // Sidebar icons keep the accent colour on plain and selected rows.
        let graphic = |ink: Color32| {
            [limit, worst_row, field]
                .into_iter()
                .fold(ink, |ink, surface| fit(ink, surface, GRAPHIC_CONTRAST))
        };
        p.accent = graphic(p.accent);
        p.focus_ring = graphic(p.focus_ring);
        p.label_placeholder = fit(p.label_placeholder, field, MIN_CONTRAST);
        p.success = fit(p.success, limit, MIN_CONTRAST);
        p.warning = fit(p.warning, limit, MIN_CONTRAST);
        p.danger = fit(p.danger, limit, MIN_CONTRAST);
        out
    }

    /// Lowest contrast of the three readable text roles over `surface`.
    pub fn min_text_contrast(theme: &Theme, surface: Color32) -> f32 {
        let p = &theme.palette;
        [p.label_primary, p.label_secondary, p.label_tertiary]
            .into_iter()
            .map(|ink| contrast_ratio(ink, surface))
            .fold(f32::INFINITY, f32::min)
    }
}

fn linear(color: Color32) -> [f32; 3] {
    let rgba = egui::Rgba::from(color);
    [rgba.r(), rgba.g(), rgba.b()]
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn encode([r, g, b]: [f32; 3]) -> Color32 {
    egui::Rgba::from_rgb(r, g, b).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backdrops() -> Vec<Color32> {
        let steps = [0u8, 64, 128, 192, 255];
        let mut out = Vec::new();
        for r in steps {
            for g in steps {
                for b in steps {
                    out.push(Color32::from_rgb(r, g, b));
                }
            }
        }
        out
    }

    #[test]
    fn text_stays_legible_over_any_backdrop() {
        for theme in [Theme::light(), Theme::dark()] {
            for strength in [0.25, SidebarMaterial::DEFAULT_STRENGTH, 1.0] {
                let material = SidebarMaterial::new(&theme, strength);
                let tuned = material.theme(&theme);
                let p = tuned.palette;
                for backdrop in backdrops() {
                    let surface = material.compose(backdrop);
                    let what = format!("{:?} {strength} {backdrop:?} -> {surface:?}", theme.mode);
                    let ratio = SidebarMaterial::min_text_contrast(&tuned, surface);
                    assert!(ratio >= MIN_CONTRAST, "{what}: {ratio}");
                    for wash in [p.accent_tint, p.selection_inactive] {
                        let row = over(wash, surface);
                        assert!(
                            contrast_ratio(p.label_primary, row) >= MIN_CONTRAST,
                            "{what}"
                        );
                        assert!(
                            contrast_ratio(p.label_secondary, row) >= MIN_CONTRAST,
                            "{what}"
                        );
                    }
                    let field = over(p.control_fill, surface);
                    assert!(
                        contrast_ratio(p.label_placeholder, field) >= MIN_CONTRAST,
                        "{what}"
                    );
                    assert!(
                        contrast_ratio(p.label_tertiary, field) >= MIN_CONTRAST,
                        "{what}"
                    );
                    for wash in [Color32::TRANSPARENT, p.accent_tint] {
                        let row = over(wash, surface);
                        assert!(contrast_ratio(p.accent, row) >= GRAPHIC_CONTRAST, "{what}");
                        assert!(
                            contrast_ratio(p.focus_ring, row) >= GRAPHIC_CONTRAST,
                            "{what}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn zero_strength_is_the_opaque_theme() {
        let theme = Theme::dark();
        let material = SidebarMaterial::new(&theme, 0.0);
        assert_eq!(material.compose(Color32::RED), theme.palette.bg_elevated);
        assert_eq!(material.native_tint(), theme.palette.bg_elevated);
        assert_eq!(material.theme(&theme), theme);
    }

    #[test]
    fn hue_survives_the_material() {
        for theme in [Theme::light(), Theme::dark()] {
            let material = SidebarMaterial::new(&theme, 1.0);
            let out = material.compose(Color32::from_rgb(30, 90, 220));
            assert!(out.b() > out.r() + 10, "{out:?}");
        }
    }
}
