//! The widget-facing palette, mapped from 桌面端's semantic tokens.
//!
//! Every theme resolves to the same set of raw tokens; this module turns them
//! into the roles Danmo widgets paint with. Surfaces follow this ladder:
//! `bg_page` is the content canvas, `bg_elevated` is chrome (sidebar, title bar),
//! and `bg_base` is the raised control surface (inputs, menus, cards).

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
    /// A highlighted list/menu row: rune's `row_active` (alpha-light-10 in dark).
    pub row_active: Color32,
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

    /// Native graphical accent: icons, focus rings, selection and tint washes.
    pub accent: Color32,
    /// Accent-coloured text, independently tuned for legibility on surfaces.
    pub accent_text: Color32,
    /// Solid accent fill for selected source-list rows and similar surfaces.
    pub accent_fill: Color32,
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
    /// `--v2-elevation-*` far drop (floating/overlay reach further than raised).
    pub shadow_far: Color32,
    /// The 0.5px ring outside an elevated box (`alpha-light-16` dark / `alpha-dark-12` light).
    pub elevation_ring: Color32,
    /// Dark's lit top edge, a 0.5px copy of the box lifted above it (`alpha-light-6`).
    pub elevation_lit: Color32,

    pub code_bg: Color32,
    pub user_bubble: Color32,

    /// `button-v2` contrast: the filled primary button's surface and its ink.
    pub contrast: Color32,
    pub label_contrast: Color32,
    /// A low-alpha ink wash for chips painted on the contrast surface.
    pub contrast_chip: Color32,
    /// The switch thumb's fixed light grey (`grey-200` in both modes).
    pub switch_thumb: Color32,
    /// Overlay layers for a contrast fill (light overlays in dark themes).
    pub overlay_contrast_hover: Color32,
    pub overlay_contrast_pressed: Color32,

    /// Provider / avatar marks: Desktop's nine `avatar-bg-*` / `avatar-border-*`
    /// pairs (orange, yellow, cyan, green, red, pink, blue, purple, gray) and the
    /// shared `avatar-fg`. Theme-derived so marks follow the active palette.
    pub avatar_fg: Color32,
    pub avatars: [(Color32, Color32); 9],

    /// Diff ink: Desktop's `syntax-diff-add` / `syntax-diff-delete`, distinct
    /// from the state success/danger used for badges and notices.
    pub diff_add: Color32,
    pub diff_del: Color32,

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
        let accent_text = t("text-text-accent-ink").unwrap_or(accent);
        let accent_fill = t("background-bg-accent").unwrap_or(accent);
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
            row_active: if dark {
                t("alpha-light-10").unwrap_or(pressed)
            } else {
                hover
            },
            surface_selected: wash(accent, if dark { 51 } else { 31 }),
            fill_secondary: t("background-bg-button-neutral").unwrap_or(elevated),
            fill_tertiary: t("background-bg-layer-03").unwrap_or(elevated),
            fill_quaternary: t("background-bg-layer-04").unwrap_or(overlay),
            fill_muted: pressed,
            fill_control_hover: pressed,

            label_primary,
            label_secondary,
            label_tertiary,
            label_quaternary,
            label_disabled: wash(label_primary, 128),
            label_on_accent: t("text-text-on-accent").unwrap_or_else(|| {
                if relative_luminance(accent_fill) > 0.42 {
                    Color32::from_rgb(0x0b, 0x0b, 0x0c)
                } else {
                    Color32::WHITE
                }
            }),

            border,
            border_subtle: border_muted,
            border_strong: t("border-border-strong").unwrap_or(border),
            border_hairline: border_muted,
            separator: border_muted,

            accent,
            accent_text,
            accent_fill,
            accent_hover,
            accent_pressed,
            accent_tint: wash(accent, if dark { 51 } else { 31 }),
            accent_tint_strong: wash(accent, if dark { 71 } else { 51 }),
            accent_surface: wash(accent, if dark { 40 } else { 24 }),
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

            scrollbar_thumb: border,
            scrollbar_thumb_hover: t("border-border-strong").unwrap_or(border),
            scrim: t("overlay-simple-overlay-scrim").unwrap_or(Color32::TRANSPARENT),
            shadow: t(if dark {
                "alpha-dark-30"
            } else {
                "alpha-dark-8"
            })
            .unwrap_or(Color32::TRANSPARENT),
            shadow_far: t(if dark {
                "alpha-dark-30"
            } else {
                "alpha-dark-4"
            })
            .unwrap_or(Color32::TRANSPARENT),
            elevation_ring: t(if dark {
                "alpha-light-16"
            } else {
                "alpha-dark-12"
            })
            .unwrap_or(border),
            elevation_lit: t("alpha-light-6").unwrap_or(Color32::TRANSPARENT),

            code_bg: t("background-stronger").unwrap_or(hover),
            user_bubble: elevated,

            contrast: t("background-bg-contrast").unwrap_or(overlay),
            switch_thumb: t("grey-200").unwrap_or(if dark {
                Color32::from_rgb(0xdc, 0xdc, 0xdc)
            } else {
                Color32::WHITE
            }),
            label_contrast: t("text-text-contrast").unwrap_or(if dark {
                Color32::from_rgb(0x08, 0x08, 0x08)
            } else {
                Color32::WHITE
            }),
            contrast_chip: {
                let ink = t("text-text-contrast").unwrap_or(if dark {
                    Color32::from_rgb(0x08, 0x08, 0x08)
                } else {
                    Color32::WHITE
                });
                wash(ink, 34)
            },
            overlay_contrast_hover: t("overlay-simple-overlay-contrast-hover")
                .unwrap_or_else(|| wash(Color32::WHITE, 12)),
            overlay_contrast_pressed: t("overlay-simple-overlay-contrast-pressed")
                .unwrap_or_else(|| wash(Color32::WHITE, 24)),

            diff_add: t("syntax-diff-add").unwrap_or(ink),
            diff_del: t("syntax-diff-delete").unwrap_or(ink),
            avatar_fg: t("avatar-fg").unwrap_or(Color32::WHITE),
            avatars: [
                "orange", "yellow", "cyan", "green", "red", "pink", "blue", "purple", "gray",
            ]
            .map(|name| {
                (
                    t(&format!("avatar-bg-{name}")).unwrap_or(accent),
                    t(&format!("avatar-border-{name}")).unwrap_or(accent),
                )
            }),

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

    /// Legible ink (dark or white) to place on a solid semantic fill.
    pub fn ink_on(&self, fill: Color32) -> Color32 {
        if relative_luminance(fill) > 0.42 {
            Color32::from_rgb(0x0b, 0x0b, 0x0c)
        } else {
            Color32::WHITE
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
    use crate::color::contrast_ratio;
    use crate::theme::{Theme, ThemeMode};

    #[test]
    fn every_theme_builds_a_legible_palette() {
        for info in tokens::all() {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let theme = Theme::named(info.id, mode);
                let p = theme.palette;
                assert_eq!(p.label_primary.a(), 255, "{} label", info.id);
                assert_eq!(p.accent.a(), 255, "{} accent", info.id);
                assert_eq!(p.accent_text.a(), 255, "{} accent text", info.id);
                assert_eq!(p.accent_fill.a(), 255, "{} accent fill", info.id);
                assert_ne!(p.bg_page, p.label_primary, "{} surfaces", info.id);
                assert_ne!(p.accent, p.accent_tint, "{} accent tint", info.id);
            }
        }
    }

    #[test]
    fn system_blue_uses_apple_surfaces() {
        let light = Theme::named("system-blue", ThemeMode::Light).palette;
        let dark = Theme::named("system-blue", ThemeMode::Dark).palette;
        assert_eq!(light.bg_page, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(light.bg_base, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(light.bg_elevated, Color32::from_rgb(0xf5, 0xf5, 0xf7));
        assert_eq!(light.accent, Color32::from_rgb(0x00, 0x7a, 0xff));
        assert_eq!(light.accent_text, Color32::from_rgb(0x00, 0x66, 0xd6));
        assert_eq!(light.accent_fill, Color32::from_rgb(0x00, 0x66, 0xd6));
        assert_eq!(light.contrast, Color32::from_rgb(0x00, 0x66, 0xd6));
        assert_eq!(light.label_contrast, Color32::WHITE);
        assert_eq!(light.label_primary, Color32::from_rgb(0x1d, 0x1d, 0x1f));
        assert_eq!(light.label_secondary, Color32::from_rgb(0x6e, 0x6e, 0x73));
        assert_eq!(dark.bg_page, Color32::from_rgb(0x1c, 0x1c, 0x1e));
        assert_eq!(dark.bg_base, Color32::from_rgb(0x3a, 0x3a, 0x3c));
        assert_eq!(dark.bg_elevated, Color32::from_rgb(0x2c, 0x2c, 0x2e));
        assert_eq!(dark.accent, Color32::from_rgb(0x0a, 0x84, 0xff));
        assert_eq!(dark.accent_text, Color32::from_rgb(0x64, 0xaf, 0xff));
        assert_eq!(dark.accent_fill, Color32::from_rgb(0x00, 0x6e, 0xd6));
        assert_eq!(dark.contrast, Color32::from_rgb(0x00, 0x6e, 0xd6));
        assert_eq!(dark.label_contrast, Color32::WHITE);
        assert_eq!(dark.label_primary, Color32::from_rgb(0xf5, 0xf5, 0xf7));
        assert_eq!(dark.label_secondary, Color32::from_rgb(0xa8, 0xa8, 0xad));
        assert_eq!(dark.label_tertiary, Color32::from_rgb(0x63, 0x63, 0x66));
    }

    #[test]
    fn system_blue_text_and_solid_fills_meet_wcag_aa() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let p = Theme::named("system-blue", mode).palette;
            let surfaces = [
                ("page", p.bg_page),
                ("base", p.bg_base),
                ("elevated", p.bg_elevated),
            ];
            let text_roles = [
                ("primary", p.label_primary),
                ("secondary", p.label_secondary),
                ("accent_text", p.accent_text),
                ("danger", p.danger),
            ];

            for (surface_name, surface) in surfaces {
                for (role_name, ink) in text_roles {
                    let ratio = contrast_ratio(ink, surface);
                    assert!(
                        ratio >= 4.5,
                        "{mode:?} {role_name} on {surface_name}: {ratio:.3}:1"
                    );
                }
            }

            let primary_ratio = contrast_ratio(p.label_contrast, p.contrast);
            assert!(
                primary_ratio >= 4.5,
                "{mode:?} primary: {primary_ratio:.3}:1"
            );
            let accent_ratio = contrast_ratio(p.label_on_accent, p.accent_fill);
            assert!(
                accent_ratio >= 4.5,
                "{mode:?} label_on_accent: {accent_ratio:.3}:1"
            );
        }
    }

    #[test]
    fn default_theme_matches_system_blue() {
        let dark = Theme::named(tokens::DEFAULT_THEME_ID, ThemeMode::Dark).palette;
        let light = Theme::named(tokens::DEFAULT_THEME_ID, ThemeMode::Light).palette;
        assert_eq!(dark.bg_page, Color32::from_rgb(0x1c, 0x1c, 0x1e));
        assert_eq!(light.bg_page, Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(dark.accent, Color32::from_rgb(0x0a, 0x84, 0xff));
        assert_eq!(light.accent, Color32::from_rgb(0x00, 0x7a, 0xff));
        assert_eq!(light.bg_elevated, Color32::from_rgb(0xf5, 0xf5, 0xf7));
        assert_eq!(dark.bg_elevated, Color32::from_rgb(0x2c, 0x2c, 0x2e));
        assert!(dark.bg_page.r() < 40);
        assert!(light.bg_page.r() > 200);
    }

    #[test]
    fn accent_tints_keep_alpha() {
        let dark = Theme::dark().palette;
        let light = Theme::light().palette;
        assert_eq!(dark.accent_tint.a(), 51);
        assert_eq!(light.accent_tint.a(), 31);
        assert_eq!(dark.accent_tint_strong.a(), 71);
        assert_eq!(light.accent_tint_strong.a(), 51);
        assert_eq!(dark.accent_surface.a(), 40);
        assert_eq!(light.accent_surface.a(), 24);
        assert_eq!(dark.accent_border.a(), 71);
        assert_eq!(light.border_hairline, light.border_subtle);
        assert_eq!(dark.separator, dark.border_subtle);
    }
}
