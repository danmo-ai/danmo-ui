//! The widget-facing palette, mapped from OpenCode Desktop's semantic tokens.
//!
//! Every theme resolves to the same set of raw tokens; this module turns them
//! into the roles Danmo widgets paint with. Surfaces follow Desktop's layering:
//! the window is `background-bg-base`, and `layer-01`/`-02`/`-03` climb above it.

use egui::Color32;

use super::tokens;
use crate::color::{relative_luminance, with_alpha};

/// Semantic color roles. Every widget reads colors from here instead of
/// hard-coding hex values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg_page: Color32,
    pub bg_base: Color32,
    pub bg_elevated: Color32,
    pub bg_overlay: Color32,

    pub surface_inset: Color32,
    pub surface_inset_hover: Color32,
    pub surface_selected: Color32,
    pub fill_secondary: Color32,
    pub fill_tertiary: Color32,
    pub fill_quaternary: Color32,
    pub fill_muted: Color32,
    pub fill_control_hover: Color32,

    pub label_primary: Color32,
    pub label_secondary: Color32,
    pub label_tertiary: Color32,
    pub label_quaternary: Color32,
    pub label_disabled: Color32,
    pub label_on_accent: Color32,

    pub border: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub border_hairline: Color32,
    pub separator: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_tint: Color32,
    pub accent_tint_strong: Color32,
    pub accent_surface: Color32,
    pub accent_border: Color32,
    pub focus_ring: Color32,

    pub success: Color32,
    pub success_surface: Color32,
    pub success_border: Color32,
    pub warning: Color32,
    pub warning_surface: Color32,
    pub warning_border: Color32,
    pub danger: Color32,
    pub danger_surface: Color32,
    pub danger_border: Color32,

    pub scrollbar_thumb: Color32,
    pub scrollbar_thumb_hover: Color32,
    pub scrim: Color32,
    pub shadow: Color32,

    pub code_bg: Color32,
    pub user_bubble: Color32,

    pub syntax: SyntaxPalette,
}

/// Syntax colours owned by the design system so every editor surface agrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyntaxPalette {
    pub keyword: Color32,
    pub string: Color32,
    pub number: Color32,
    pub comment: Color32,
    pub function: Color32,
    pub type_name: Color32,
}

fn wash(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

impl Palette {
    /// Build the palette for theme `id` in `dark` appearance.
    pub(crate) fn from_tokens(id: &str, dark: bool) -> Self {
        let t = |name: &str| tokens::token(id, dark, name);
        let ink = t("text-text-base").unwrap_or(if dark { Color32::WHITE } else { Color32::BLACK });
        let page = t("background-bg-base").unwrap_or(if dark {
            Color32::from_rgb(0x16, 0x16, 0x16)
        } else {
            Color32::WHITE
        });
        let base = t("background-bg-layer-01").unwrap_or(page);
        let elevated = t("background-bg-layer-02").unwrap_or(base);
        let overlay = t("background-bg-layer-03").unwrap_or(elevated);
        let hover = t("overlay-simple-overlay-hover").unwrap_or(Color32::TRANSPARENT);
        let pressed = t("overlay-simple-overlay-pressed").unwrap_or(hover);
        let border = t("border-border-base").unwrap_or(hover);
        let border_muted = t("border-border-muted").unwrap_or(border);

        let accent = t("text-text-accent").unwrap_or(ink);
        let accent_hover = t("text-text-accent-hover").unwrap_or(accent);
        let pressed_anchor = crate::color::Oklch::from_color(accent);
        let accent_pressed = crate::color::Oklch {
            l: (pressed_anchor.l - 0.09).max(0.12),
            ..pressed_anchor
        }
        .to_color();

        let label_primary = ink;
        let label_secondary = t("text-text-muted").unwrap_or(label_primary);
        let label_tertiary = t("text-text-faint").unwrap_or(label_secondary);
        let label_quaternary = t("icon-icon-faint").unwrap_or(label_tertiary);

        Self {
            bg_page: page,
            bg_base: base,
            bg_elevated: elevated,
            bg_overlay: overlay,

            surface_inset: hover,
            surface_inset_hover: pressed,
            surface_selected: wash(accent, 30),
            fill_secondary: t("background-bg-button-neutral").unwrap_or(elevated),
            fill_tertiary: t("background-bg-layer-03").unwrap_or(elevated),
            fill_quaternary: t("background-bg-layer-04").unwrap_or(overlay),
            fill_muted: pressed,
            fill_control_hover: pressed,

            label_primary,
            label_secondary,
            label_tertiary,
            label_quaternary,
            label_disabled: wash(label_primary, 90),
            label_on_accent: if relative_luminance(accent) > 0.42 {
                Color32::from_rgb(0x0b, 0x0b, 0x0c)
            } else {
                Color32::WHITE
            },

            border,
            border_subtle: border_muted,
            border_strong: t("border-border-strong").unwrap_or(border),
            border_hairline: border,
            separator: t("border-border-strong").unwrap_or(border),

            accent,
            accent_hover,
            accent_pressed,
            accent_tint: wash(accent, 36),
            accent_tint_strong: wash(accent, 56),
            accent_surface: wash(accent, 20),
            accent_border: wash(accent, 71),
            focus_ring: t("border-border-focus").unwrap_or(accent),

            success: t("state-fg-success").unwrap_or(ink),
            success_surface: t("state-bg-success").unwrap_or(Color32::TRANSPARENT),
            success_border: t("state-border-success").unwrap_or(Color32::TRANSPARENT),
            warning: t("state-fg-warning").unwrap_or(ink),
            warning_surface: t("state-bg-warning").unwrap_or(Color32::TRANSPARENT),
            warning_border: t("state-border-warning").unwrap_or(Color32::TRANSPARENT),
            danger: t("state-fg-danger").unwrap_or(ink),
            danger_surface: t("state-bg-danger").unwrap_or(Color32::TRANSPARENT),
            danger_border: t("state-border-danger").unwrap_or(Color32::TRANSPARENT),

            scrollbar_thumb: border_muted,
            scrollbar_thumb_hover: t("border-border-strong").unwrap_or(border),
            scrim: t("overlay-simple-overlay-scrim").unwrap_or(Color32::TRANSPARENT),
            shadow: t(if dark {
                "alpha-dark-30"
            } else {
                "alpha-dark-8"
            })
            .unwrap_or(Color32::TRANSPARENT),

            code_bg: t("background-stronger").unwrap_or(hover),
            user_bubble: elevated,

            syntax: SyntaxPalette {
                keyword: t("syntax-keyword").unwrap_or(ink),
                string: t("syntax-string").unwrap_or(ink),
                number: t("syntax-constant").unwrap_or(ink),
                comment: t("syntax-comment").unwrap_or(label_tertiary),
                function: t("syntax-primitive").unwrap_or(accent),
                type_name: t("syntax-type").unwrap_or(ink),
            },
        }
    }

    /// Alpha-composite a token over the page background.
    pub fn flattened_bg(&self, color: Color32) -> Color32 {
        crate::color::over(color, self.bg_page)
    }

    pub fn muted_border(&self) -> Color32 {
        with_alpha(self.border, self.border.a())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, ThemeMode};

    #[test]
    fn every_theme_builds_a_legible_palette() {
        for info in tokens::all() {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let theme = Theme::named(info.id, mode);
                let p = theme.palette;
                assert_eq!(p.label_primary.a(), 255, "{} label", info.id);
                assert_eq!(p.accent.a(), 255, "{} accent", info.id);
                assert_ne!(p.bg_page, p.label_primary, "{} surfaces", info.id);
                assert_ne!(p.accent, p.accent_tint, "{} accent tint", info.id);
            }
        }
    }

    #[test]
    fn default_theme_matches_opencode() {
        let dark = Theme::named(tokens::DEFAULT_THEME_ID, ThemeMode::Dark).palette;
        let light = Theme::named(tokens::DEFAULT_THEME_ID, ThemeMode::Light).palette;
        assert_eq!(dark.bg_page, Color32::from_rgb(0x16, 0x16, 0x16));
        assert_eq!(light.bg_page, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(dark.accent, Color32::from_rgb(0xa2, 0xbc, 0xff));
        assert!(dark.bg_page.r() < 40);
        assert!(light.bg_page.r() > 200);
    }

    #[test]
    fn accent_tints_keep_alpha() {
        let p = Theme::dark().palette;
        assert_eq!(p.accent_tint.a(), 36);
        assert_eq!(p.accent_tint_strong.a(), 56);
        assert_eq!(p.accent_surface.a(), 20);
        assert_eq!(p.accent_border.a(), 71);
    }
}
