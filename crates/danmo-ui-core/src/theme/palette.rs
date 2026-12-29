//! The widget-facing palette, mapped from the theme's semantic tokens.
//!
//! Every appearance resolves to the same set of raw tokens; this module turns
//! them into the roles Danmo widgets paint with. Surfaces follow this ladder:
//! `bg_page` is the content canvas, `bg_group` groups content on it,
//! `bg_elevated` is chrome (sidebar, title bar), `bg_field` is an editable
//! field and `bg_popover` is a floating surface.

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
    /// Grouped content on the canvas: cards, form sections.
    pub bg_group: Color32,
    /// Editable text fields.
    pub bg_field: Color32,
    /// Floating surfaces: menus, popovers, dialogs, toasts.
    pub bg_popover: Color32,
    /// Opaque container behind a group of toolbar buttons.
    pub bg_toolbar_group: Color32,
    /// Raised thumb of segmented controls and pill tabs.
    pub bg_segment: Color32,

    /// Neutral ink washes for filled controls; they read on every surface.
    pub control_fill: Color32,
    pub control_fill_hover: Color32,
    pub control_fill_pressed: Color32,
    /// Unfilled part of sliders, progress bars and switches.
    pub track_fill: Color32,
    /// Selection in an inactive window or unfocused view.
    pub selection_inactive: Color32,
    /// Alternating table rows.
    pub row_alternate: Color32,
    /// Opaque find indicator; pair it with [`Palette::ink_on`].
    pub find_highlight: Color32,

    pub surface_inset: Color32,
    pub surface_inset_hover: Color32,
    /// A highlighted list row.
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
    pub label_placeholder: Color32,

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
    /// Far drop shadow (floating and modal surfaces reach further than raised).
    pub shadow_far: Color32,
    /// The ring around an elevated surface.
    pub elevation_ring: Color32,
    /// Dark's faint lit top edge.
    pub elevation_lit: Color32,

    pub code_bg: Color32,
    pub user_bubble: Color32,

    /// The filled primary button's surface and its ink.
    pub contrast: Color32,
    pub label_contrast: Color32,
    /// A low-alpha ink wash for chips painted on the contrast surface.
    pub contrast_chip: Color32,
    /// The white knob of switches and sliders.
    pub switch_thumb: Color32,
    /// Overlay layers for a contrast fill; they move away from the ink.
    pub overlay_contrast_hover: Color32,
    pub overlay_contrast_pressed: Color32,

    /// Provider / avatar marks: Desktop's nine `avatar-bg-*` / `avatar-border-*`
    /// pairs (orange, yellow, cyan, green, red, pink, blue, purple, gray) and the
    /// shared `avatar-fg`. Theme-derived so marks follow the active palette.
    pub avatar_fg: Color32,
    pub avatars: [(Color32, Color32); 9],

    /// Categorical chart series, each at least 3:1 against the canvas.
    pub chart_series: [Color32; 8],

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
    with_alpha(color, alpha)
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
        let label_quaternary = t("text-text-quaternary")
            .or_else(|| t("icon-icon-faint"))
            .unwrap_or(label_tertiary);
        let accent_tint =
            t("fill-accent-tint").unwrap_or_else(|| wash(accent, if dark { 51 } else { 31 }));
        let control_fill = t("fill-control").unwrap_or(pressed);

        Self {
            bg_page: page,
            bg_base: base,
            bg_elevated: elevated,
            bg_overlay: overlay,
            bg_group: t("background-bg-group").unwrap_or(base),
            bg_field: t("background-bg-field").unwrap_or(base),
            bg_popover: t("background-bg-popover").unwrap_or(base),
            bg_toolbar_group: t("background-bg-toolbar-group").unwrap_or(base),
            bg_segment: t("background-bg-segment").unwrap_or(if dark { overlay } else { base }),

            control_fill,
            control_fill_hover: t("fill-control-hover").unwrap_or(pressed),
            control_fill_pressed: t("fill-control-pressed").unwrap_or(pressed),
            track_fill: t("fill-track").unwrap_or(overlay),
            selection_inactive: t("fill-selection-inactive").unwrap_or(pressed),
            row_alternate: t("fill-row-alternate").unwrap_or(hover),
            find_highlight: t("highlight-find").unwrap_or(Color32::from_rgb(0xff, 0xcc, 0x00)),

            surface_inset: hover,
            surface_inset_hover: pressed,
            row_active: control_fill,
            surface_selected: accent_tint,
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
            label_placeholder: t("text-text-placeholder").unwrap_or(label_tertiary),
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
            accent_tint,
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

            scrollbar_thumb: t("scrollbar-thumb").unwrap_or(border),
            scrollbar_thumb_hover: t("scrollbar-thumb-hover")
                .or_else(|| t("border-border-strong"))
                .unwrap_or(border),
            scrim: t("overlay-simple-overlay-scrim").unwrap_or(Color32::TRANSPARENT),
            shadow: t("elevation-shadow-near").unwrap_or(Color32::TRANSPARENT),
            shadow_far: t("elevation-shadow-far").unwrap_or(Color32::TRANSPARENT),
            elevation_ring: t("elevation-ring").unwrap_or(border),
            elevation_lit: t("elevation-lit").unwrap_or(Color32::TRANSPARENT),

            code_bg: t("background-bg-code")
                .or_else(|| t("background-stronger"))
                .unwrap_or(hover),
            user_bubble: elevated,

            contrast: t("background-bg-contrast").unwrap_or(overlay),
            switch_thumb: t("background-bg-knob").unwrap_or(if dark {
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

            chart_series: std::array::from_fn(|i| {
                t(&format!("chart-series-{}", i + 1)).unwrap_or(accent)
            }),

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

    /// Translucent wash for find matches other than the current one.
    pub fn find_wash(&self) -> Color32 {
        let dark = relative_luminance(self.bg_page) < 0.5;
        wash(self.find_highlight, if dark { 56 } else { 90 })
    }

    /// `(background, ink)` behind a find match in themed text.
    pub fn find_colors(&self, current: bool) -> (Color32, Color32) {
        if current {
            (self.find_highlight, self.ink_on(self.find_highlight))
        } else {
            (self.find_wash(), self.label_primary)
        }
    }

    /// Colour for chart series `index`, cycling through the series.
    pub fn series(&self, index: usize) -> Color32 {
        self.chart_series[index % self.chart_series.len()]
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
    use crate::color::{contrast_ratio, over};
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

    fn modes() -> [(ThemeMode, Palette); 2] {
        [ThemeMode::Light, ThemeMode::Dark].map(|mode| (mode, Theme::for_mode(mode).palette))
    }

    fn surfaces(p: &Palette) -> [(&'static str, Color32); 6] {
        [
            ("page", p.bg_page),
            ("base", p.bg_base),
            ("group", p.bg_group),
            ("chrome", p.bg_elevated),
            ("field", p.bg_field),
            ("popover", p.bg_popover),
        ]
    }

    #[track_caller]
    fn assert_contrast(what: &str, ink: Color32, bg: Color32, min: f32) {
        let ratio = contrast_ratio(ink, bg);
        assert!(ratio >= min, "{what}: {ratio:.2}:1 < {min}:1");
    }

    #[test]
    fn system_blue_uses_macos_surfaces() {
        let [(_, light), (_, dark)] = modes();
        assert_eq!(light.bg_page, Color32::WHITE);
        assert_eq!(light.accent, Color32::from_rgb(0x00, 0x88, 0xff));
        assert_eq!(dark.accent, Color32::from_rgb(0x00, 0x91, 0xff));
        assert_eq!(dark.bg_page, Color32::from_gray(0x1e));
        assert!(dark.bg_page.r() < dark.bg_group.r());
        assert!(dark.bg_group.r() < dark.bg_elevated.r());
        assert!(dark.bg_elevated.r() < dark.bg_popover.r());
        assert!(light.bg_group.r() < light.bg_page.r());
        for (mode, p) in modes() {
            assert_eq!(p.contrast, p.accent_fill, "{mode:?}");
            for (name, surface) in surfaces(&p) {
                assert_eq!(surface.a(), 255, "{mode:?} {name} must be opaque");
            }
        }
    }

    #[test]
    fn text_roles_meet_contrast_on_every_surface() {
        for (mode, p) in modes() {
            for surface in [p.bg_page, p.bg_group] {
                assert_contrast("secondary", p.label_secondary, surface, 6.9);
            }
            for (surface_name, surface) in surfaces(&p) {
                for (role, ink) in [
                    ("primary", p.label_primary),
                    ("secondary", p.label_secondary),
                    ("tertiary", p.label_tertiary),
                    ("placeholder", p.label_placeholder),
                    ("accent_text", p.accent_text),
                    ("success", p.success),
                    ("warning", p.warning),
                    ("danger", p.danger),
                ] {
                    assert_contrast(
                        &format!("{mode:?} {role} on {surface_name}"),
                        ink,
                        surface,
                        4.5,
                    );
                }
            }
            assert_contrast("success wash", p.success, p.success_surface, 4.5);
            assert_contrast("warning wash", p.warning, p.warning_surface, 4.5);
            assert_contrast("danger wash", p.danger, p.danger_surface, 4.5);
        }
    }

    #[test]
    fn solid_fills_keep_contrast_through_interaction() {
        for (mode, p) in modes() {
            for fill in [
                p.contrast,
                over(p.overlay_contrast_hover, p.contrast),
                over(p.overlay_contrast_pressed, p.contrast),
            ] {
                assert_contrast(&format!("{mode:?} primary"), p.label_contrast, fill, 4.5);
                assert!(
                    contrast_ratio(p.label_contrast, fill)
                        >= contrast_ratio(p.label_contrast, p.contrast)
                );
            }
            assert_contrast("on accent", p.label_on_accent, p.accent_fill, 4.5);
            assert_contrast("find", p.ink_on(p.find_highlight), p.find_highlight, 4.5);
            for surface in [p.bg_page, p.code_bg] {
                assert_contrast(
                    "find wash",
                    p.label_primary,
                    over(p.find_wash(), surface),
                    4.5,
                );
            }
            for (fill, _) in p.avatars {
                assert_contrast("avatar", p.avatar_fg, fill, 4.5);
            }
        }
    }

    #[test]
    fn text_on_selected_and_filled_rows_stays_legible() {
        for (mode, p) in modes() {
            for (surface_name, surface) in surfaces(&p) {
                let what = format!("{mode:?} on {surface_name}");
                let selected = over(p.accent_tint, surface);
                assert_contrast(&what, p.label_primary, selected, 4.5);
                assert_contrast(&what, p.label_secondary, selected, 4.5);
                let inactive = over(p.selection_inactive, surface);
                assert_contrast(&what, p.label_primary, inactive, 4.5);
                assert_contrast(&what, p.label_secondary, inactive, 4.5);
                for fill in [p.control_fill, p.control_fill_hover, p.control_fill_pressed] {
                    assert_contrast(&what, p.label_primary, over(fill, surface), 4.5);
                }
            }
            for surface in [p.bg_page, p.bg_group, p.bg_elevated, p.bg_popover] {
                assert_contrast(
                    "accent on selection",
                    p.accent_text,
                    over(p.accent_tint, surface),
                    4.5,
                );
            }
            assert_contrast("segment", p.label_primary, p.bg_segment, 4.5);
        }
    }

    #[test]
    fn syntax_and_chart_colors_are_legible() {
        for (mode, p) in modes() {
            let s = p.syntax;
            for ink in [
                s.keyword,
                s.string,
                s.number,
                s.comment,
                s.function,
                s.type_name,
                p.diff_add,
                p.diff_del,
            ] {
                assert_contrast(&format!("{mode:?} syntax"), ink, p.code_bg, 4.5);
                assert_contrast(&format!("{mode:?} syntax"), ink, p.bg_page, 4.5);
            }
            for ink in p.chart_series {
                assert_contrast(&format!("{mode:?} chart"), ink, p.bg_group, 2.95);
            }
        }
    }

    #[test]
    fn accent_tints_keep_alpha() {
        let [(_, light), (_, dark)] = modes();
        assert_eq!(dark.accent_tint.a(), 56);
        assert_eq!(light.accent_tint.a(), 31);
        assert_eq!(dark.accent_tint_strong.a(), 71);
        assert_eq!(light.accent_tint_strong.a(), 51);
        assert_eq!(dark.accent_border.a(), 71);
        assert_eq!(light.border_hairline, light.border_subtle);
        assert_eq!(dark.separator, dark.border_subtle);
    }
}
