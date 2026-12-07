//! Design tokens. Values are aligned with the dq-ui macOS palette but owned and
//! versioned here; no CSS or Vue token pipeline is involved.

use egui::{Color32, FontId};

use crate::color::with_alpha;

/// Whether the theme is dark or light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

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

impl SyntaxPalette {
    pub fn dark() -> Self {
        Self {
            keyword: Color32::from_rgb(0xc6, 0x78, 0xdd),
            string: Color32::from_rgb(0x98, 0xc3, 0x79),
            number: Color32::from_rgb(0xd1, 0x9a, 0x66),
            comment: Color32::from_rgb(0x7f, 0x84, 0x8e),
            function: Color32::from_rgb(0x61, 0xaf, 0xef),
            type_name: Color32::from_rgb(0xe5, 0xc0, 0x7b),
        }
    }

    pub fn light() -> Self {
        Self {
            keyword: Color32::from_rgb(0xa6, 0x26, 0xa4),
            string: Color32::from_rgb(0x50, 0xa1, 0x4f),
            number: Color32::from_rgb(0x98, 0x68, 0x01),
            comment: Color32::from_rgb(0x8c, 0x8f, 0x96),
            function: Color32::from_rgb(0x40, 0x78, 0xf2),
            type_name: Color32::from_rgb(0xc1, 0x84, 0x01),
        }
    }
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg_page: Color32::from_rgb(0x12, 0x12, 0x14),
            bg_base: Color32::from_rgb(0x1c, 0x1c, 0x1e),
            bg_elevated: Color32::from_rgb(0x2c, 0x2c, 0x2e),
            bg_overlay: Color32::from_rgb(0x24, 0x24, 0x27),

            surface_inset: Color32::from_rgba_unmultiplied(255, 255, 255, 8),
            surface_inset_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 13),
            surface_selected: Color32::from_rgba_unmultiplied(10, 132, 255, 30),
            fill_secondary: Color32::from_rgb(0x2c, 0x2c, 0x2e),
            fill_tertiary: Color32::from_rgb(0x3a, 0x3a, 0x3c),
            fill_quaternary: Color32::from_rgb(0x48, 0x48, 0x4a),
            fill_muted: Color32::from_rgba_unmultiplied(120, 120, 128, 61),
            fill_control_hover: Color32::from_rgba_unmultiplied(120, 120, 128, 82),

            label_primary: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
            label_secondary: Color32::from_rgba_unmultiplied(255, 255, 255, 199),
            label_tertiary: Color32::from_rgba_unmultiplied(255, 255, 255, 140),
            label_quaternary: Color32::from_rgba_unmultiplied(255, 255, 255, 92),
            label_disabled: Color32::from_rgba_unmultiplied(255, 255, 255, 61),
            label_on_accent: Color32::WHITE,

            border: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            border_subtle: Color32::from_rgba_unmultiplied(255, 255, 255, 15),
            border_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 41),
            border_hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            separator: Color32::from_rgba_unmultiplied(84, 84, 88, 115),

            accent: Color32::from_rgb(0x0a, 0x84, 0xff),
            accent_hover: Color32::from_rgb(0x40, 0x9c, 0xff),
            accent_pressed: Color32::from_rgb(0x00, 0x6f, 0xd8),
            accent_tint: Color32::from_rgba_unmultiplied(10, 132, 255, 36),
            accent_tint_strong: Color32::from_rgba_unmultiplied(10, 132, 255, 56),
            accent_surface: Color32::from_rgba_unmultiplied(10, 132, 255, 20),
            accent_border: Color32::from_rgba_unmultiplied(10, 132, 255, 71),
            focus_ring: Color32::from_rgba_unmultiplied(10, 132, 255, 160),

            success: Color32::from_rgb(0x32, 0xd7, 0x4b),
            success_surface: Color32::from_rgba_unmultiplied(50, 215, 75, 26),
            success_border: Color32::from_rgba_unmultiplied(50, 215, 75, 71),
            warning: Color32::from_rgb(0xff, 0x9f, 0x0a),
            warning_surface: Color32::from_rgba_unmultiplied(255, 159, 10, 31),
            warning_border: Color32::from_rgba_unmultiplied(255, 159, 10, 56),
            danger: Color32::from_rgb(0xff, 0x45, 0x3a),
            danger_surface: Color32::from_rgba_unmultiplied(255, 69, 58, 31),
            danger_border: Color32::from_rgba_unmultiplied(255, 69, 58, 56),

            scrollbar_thumb: Color32::from_rgba_unmultiplied(255, 255, 255, 31),
            scrollbar_thumb_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 56),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 90),

            code_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            user_bubble: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            syntax: SyntaxPalette::dark(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg_page: Color32::from_rgb(0xe8, 0xe8, 0xed),
            bg_base: Color32::from_rgb(0xf2, 0xf2, 0xf7),
            bg_elevated: Color32::from_rgb(0xff, 0xff, 0xff),
            bg_overlay: Color32::from_rgb(0xff, 0xff, 0xff),

            surface_inset: Color32::from_rgba_unmultiplied(0, 0, 0, 5),
            surface_inset_hover: Color32::from_rgba_unmultiplied(0, 0, 0, 10),
            surface_selected: Color32::from_rgba_unmultiplied(0, 122, 255, 24),
            fill_secondary: Color32::from_rgb(0xf5, 0xf5, 0xf5),
            fill_tertiary: Color32::from_rgb(0xe8, 0xe8, 0xe8),
            fill_quaternary: Color32::from_rgb(0xdc, 0xdc, 0xdf),
            fill_muted: Color32::from_rgba_unmultiplied(120, 120, 128, 31),
            fill_control_hover: Color32::from_rgba_unmultiplied(120, 120, 128, 51),

            label_primary: Color32::from_rgb(0x11, 0x11, 0x11),
            label_secondary: Color32::from_rgb(0x33, 0x33, 0x33),
            label_tertiary: Color32::from_rgb(0x55, 0x55, 0x55),
            label_quaternary: Color32::from_rgb(0x8a, 0x8a, 0x8f),
            label_disabled: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            label_on_accent: Color32::WHITE,

            border: Color32::from_rgba_unmultiplied(0, 0, 0, 20),
            border_subtle: Color32::from_rgba_unmultiplied(0, 0, 0, 13),
            border_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 36),
            border_hairline: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            separator: Color32::from_rgba_unmultiplied(60, 60, 67, 74),

            accent: Color32::from_rgb(0x00, 0x7a, 0xff),
            accent_hover: Color32::from_rgb(0x33, 0x94, 0xff),
            accent_pressed: Color32::from_rgb(0x00, 0x62, 0xd0),
            accent_tint: Color32::from_rgba_unmultiplied(0, 122, 255, 30),
            accent_tint_strong: Color32::from_rgba_unmultiplied(0, 122, 255, 46),
            accent_surface: Color32::from_rgba_unmultiplied(0, 122, 255, 15),
            accent_border: Color32::from_rgba_unmultiplied(0, 122, 255, 64),
            focus_ring: Color32::from_rgba_unmultiplied(0, 122, 255, 140),

            success: Color32::from_rgb(0x34, 0xc7, 0x59),
            success_surface: Color32::from_rgba_unmultiplied(52, 199, 89, 23),
            success_border: Color32::from_rgba_unmultiplied(52, 199, 89, 64),
            warning: Color32::from_rgb(0xff, 0x95, 0x00),
            warning_surface: Color32::from_rgba_unmultiplied(255, 149, 0, 26),
            warning_border: Color32::from_rgba_unmultiplied(255, 149, 0, 56),
            danger: Color32::from_rgb(0xff, 0x3b, 0x30),
            danger_surface: Color32::from_rgba_unmultiplied(255, 59, 48, 23),
            danger_border: Color32::from_rgba_unmultiplied(255, 59, 48, 51),

            scrollbar_thumb: Color32::from_rgba_unmultiplied(0, 0, 0, 41),
            scrollbar_thumb_hover: Color32::from_rgba_unmultiplied(0, 0, 0, 71),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 80),
            shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 40),

            code_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 6),
            user_bubble: Color32::from_rgba_unmultiplied(0, 0, 0, 8),
            syntax: SyntaxPalette::light(),
        }
    }

    /// Resolve a translucent token against the page background, for cases where
    /// an opaque colour is required (window chrome, image rendering).
    pub fn flattened_bg(&self, color: Color32) -> Color32 {
        crate::color::over(color, self.bg_page)
    }

    pub fn muted_border(&self) -> Color32 {
        with_alpha(self.border, self.border.a())
    }
}

/// Semantic text roles from the design system. Four steps only; hierarchy is
/// expressed through weight and colour, not a ladder of font sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    Caption,
    Nav,
    Body,
    Prose,
    Title,
    Display,
    Mono,
    MonoSmall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub caption: TextStyle,
    pub nav: TextStyle,
    pub body: TextStyle,
    pub prose: TextStyle,
    pub title: TextStyle,
    pub display: TextStyle,
    pub mono: TextStyle,
    pub mono_small: TextStyle,
    pub regular: u16,
    pub medium: u16,
    pub semibold: u16,
    pub bold: u16,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            caption: TextStyle {
                size: 12.0,
                line_height: 17.0,
                weight: 400,
            },
            nav: TextStyle {
                size: 13.0,
                line_height: 19.0,
                weight: 500,
            },
            body: TextStyle {
                size: 14.0,
                line_height: 21.0,
                weight: 400,
            },
            prose: TextStyle {
                size: 14.0,
                line_height: 23.0,
                weight: 400,
            },
            title: TextStyle {
                size: 16.0,
                line_height: 23.0,
                weight: 600,
            },
            display: TextStyle {
                size: 20.0,
                line_height: 28.0,
                weight: 650,
            },
            mono: TextStyle {
                size: 13.0,
                line_height: 20.0,
                weight: 400,
            },
            mono_small: TextStyle {
                size: 12.0,
                line_height: 18.0,
                weight: 400,
            },
            regular: 400,
            medium: 500,
            semibold: 600,
            bold: 700,
        }
    }
}

impl Typography {
    pub fn style(&self, role: TextRole) -> TextStyle {
        match role {
            TextRole::Caption => self.caption,
            TextRole::Nav => self.nav,
            TextRole::Body => self.body,
            TextRole::Prose => self.prose,
            TextRole::Title => self.title,
            TextRole::Display => self.display,
            TextRole::Mono => self.mono,
            TextRole::MonoSmall => self.mono_small,
        }
    }

    pub fn font_id(&self, role: TextRole) -> FontId {
        let style = self.style(role);
        match role {
            TextRole::Mono | TextRole::MonoSmall => FontId::monospace(style.size),
            _ => FontId::proportional(style.size),
        }
    }

    /// Pixel size for an explicit weight, used by `RichText::family` callers.
    pub fn sized(&self, role: TextRole, size_delta: f32) -> FontId {
        let mut font = self.font_id(role);
        font.size = (font.size + size_delta).max(8.0);
        font
    }
}

/// Spacing scale (2 / 4 / 8 / 12 / 16 / 24 / 32 / 48).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub xxs: f32,
    pub xs: f32,
    pub sm: f32,
    pub ms: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
    /// Standard horizontal padding inside controls (not part of the 4pt grid name).
    pub control_padding_x: f32,
    /// Standard vertical padding inside controls.
    pub control_padding_y: f32,
    /// Reading measure for prose documents.
    pub reading_width: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            xxs: 2.0,
            xs: 4.0,
            sm: 8.0,
            ms: 12.0,
            md: 16.0,
            lg: 24.0,
            xl: 32.0,
            xxl: 48.0,
            control_padding_x: 10.0,
            control_padding_y: 6.0,
            reading_width: 760.0,
        }
    }
}

/// Corner radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub xs: u8,
    pub button: u8,
    pub input: u8,
    pub control: u8,
    pub card: u8,
    pub menu: u8,
    pub pill: u8,
}

impl Default for Radius {
    fn default() -> Self {
        Self {
            xs: 4,
            button: 6,
            input: 8,
            control: 10,
            card: 12,
            menu: 12,
            pill: 255,
        }
    }
}

/// Motion durations. Respect `ctx.style().animation_time` when animating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub fast: f32,
    pub normal: f32,
    pub slow: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            fast: 0.10,
            normal: 0.16,
            slow: 0.24,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub name: &'static str,
    pub palette: Palette,
    pub typography: Typography,
    pub spacing: Spacing,
    pub radius: Radius,
    pub motion: Motion,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            name: "Danmo Dark",
            palette: Palette::dark(),
            typography: Typography::default(),
            spacing: Spacing::default(),
            radius: Radius::default(),
            motion: Motion::default(),
        }
    }

    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            name: "Danmo Light",
            palette: Palette::light(),
            typography: Typography::default(),
            spacing: Spacing::default(),
            radius: Radius::default(),
            motion: Motion::default(),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn font_id(&self, role: TextRole) -> FontId {
        self.typography.font_id(role)
    }

    pub fn text_style(&self, role: TextRole) -> TextStyle {
        self.typography.style(role)
    }

    /// Alpha-composite a token over the page background.
    pub fn on_page(&self, color: Color32) -> Color32 {
        crate::color::over(color, self.palette.bg_page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_are_distinct() {
        assert_ne!(
            Theme::dark().palette.bg_page,
            Theme::light().palette.bg_page
        );
        assert!(Theme::dark().palette.bg_page.r() < 40);
        assert!(Theme::light().palette.bg_page.r() > 200);
    }

    #[test]
    fn text_roles_are_ordered() {
        let typo = Typography::default();
        assert!(typo.caption.size < typo.body.size);
        assert!(typo.body.size <= typo.title.size);
        assert!(typo.title.size < typo.display.size);
        assert!(typo.prose.line_height > typo.body.line_height);
    }

    #[test]
    fn toggling_mode_round_trips() {
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggled().toggled(), ThemeMode::Light);
    }
}
