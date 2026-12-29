//! Design tokens for the bundled system-blue theme.
//!
//! The theme is data: `assets/theme.json` holds the palette and one token map
//! per appearance. [`Theme::named`] resolves it into the [`Palette`] widgets
//! paint with; [`all_themes`] lists it for a picker, and [`ThemeInfo::swatch`]
//! gives the five-band preview.
//!
//! Typography, spacing, radii, elevation and motion stay owned here.

mod palette;
pub mod spec;
mod swatch;
mod tokens;

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, FontFamily, FontId};

pub use palette::{Palette, SyntaxPalette};
pub use swatch::ThemeSwatch;
pub use tokens::{ThemeInfo, DEFAULT_THEME_ID};

/// The default theme, as [`Theme::dark`] and [`Theme::light`] resolve it.
pub const DEFAULT_THEME: &str = DEFAULT_THEME_ID;

/// Named family for titles and other emphasised text, installed by
/// `danmo_ui_egui::install`. Without it, titles fall back to the proportional
/// family so a host that never installs fonts still renders text.
pub const HEADING_FAMILY: &str = "danmo-heading";

/// Named family for v2 设计规范's 530-weight UI text (buttons, labels, menu
/// rows). Inter's static 440 face cannot render 530, so the installer adds a
/// separate instance. Like the heading family it falls back to Proportional
/// until installed.
pub const MEDIUM_FAMILY: &str = "danmo-medium";

static HEADING_INSTALLED: AtomicBool = AtomicBool::new(false);
static MEDIUM_INSTALLED: AtomicBool = AtomicBool::new(false);

/// Record whether the heading family is available. Called by the font installer.
pub fn set_heading_family_installed(installed: bool) {
    HEADING_INSTALLED.store(installed, Ordering::Relaxed);
}

/// Record whether the 530-weight family is available. Called by the font
/// installer.
pub fn set_medium_family_installed(installed: bool) {
    MEDIUM_INSTALLED.store(installed, Ordering::Relaxed);
}

fn heading_family() -> FontFamily {
    if HEADING_INSTALLED.load(Ordering::Relaxed) {
        FontFamily::Name(HEADING_FAMILY.into())
    } else {
        FontFamily::Proportional
    }
}

fn medium_family() -> FontFamily {
    if MEDIUM_INSTALLED.load(Ordering::Relaxed) {
        FontFamily::Name(MEDIUM_FAMILY.into())
    } else {
        FontFamily::Proportional
    }
}

/// Every bundled theme, the default first.
pub fn all_themes() -> &'static [ThemeInfo] {
    tokens::all()
}

/// The theme with `id`, if it is bundled.
pub fn theme_info(id: &str) -> Option<&'static ThemeInfo> {
    tokens::find(id)
}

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

/// Semantic text roles. New code uses the same scale through [`spec`]; the
/// legacy roles below resolve to it so existing components stay in step.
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
            caption: spec::UI_MICRO,
            nav: spec::UI_MEDIUM,
            body: spec::UI,
            prose: spec::PROSE,
            title: spec::HEADING_LARGE,
            display: TextStyle {
                size: 20.0,
                line_height: 28.0,
                weight: 600,
            },
            mono: spec::MONO,
            mono_small: TextStyle {
                size: 12.0,
                line_height: 18.0,
                weight: 440,
            },
            regular: 440,
            medium: 530,
            semibold: 600,
            bold: 670,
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
            TextRole::Title | TextRole::Display => FontId::new(style.size, heading_family()),
            TextRole::Caption | TextRole::Nav => FontId::new(style.size, medium_family()),
            _ => FontId::proportional(style.size),
        }
    }

    /// The family used for emphasised text (bold spans, headings).
    pub fn heading_font(&self, size: f32) -> FontId {
        FontId::new(size, heading_family())
    }

    /// v2 设计规范's 530-weight UI face at `size`.
    pub fn medium_font(&self, size: f32) -> FontId {
        FontId::new(size, medium_family())
    }

    /// The standard 13 pt UI label/button face (`button-v2`, `menu-v2`).
    pub fn ui_font(&self) -> FontId {
        self.medium_font(spec::UI.size)
    }

    /// The 11 pt regular face for hints, descriptions and compact metadata
    /// (`Field` hint/error, checkbox/radio descriptions, toast copy).
    pub fn small_font(&self) -> FontId {
        FontId::proportional(spec::UI_MICRO.size)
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

/// Corner radii by role, all taken from [`spec::radius`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub xs: u8,
    pub button: u8,
    pub input: u8,
    /// Compact panels.
    pub control: u8,
    pub card: u8,
    pub menu: u8,
    pub pill: u8,
    /// List, tree and table rows.
    pub row: u8,
    pub dialog: u8,
}

impl Default for Radius {
    fn default() -> Self {
        use spec::radius as r;
        Self {
            xs: r::SMALL,
            button: r::CONTROL,
            input: r::CONTROL,
            control: r::ROW,
            card: r::CONTAINER,
            menu: r::CONTAINER,
            pill: r::PILL,
            row: r::ROW,
            dialog: r::DIALOG,
        }
    }
}

/// How far a surface sits above its surroundings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elevation {
    /// Knobs, segment thumbs, tooltips.
    Raised,
    /// Menus, popovers, toasts.
    Floating,
    /// Dialogs and the command palette.
    Modal,
}

/// The two shadow layers and the ring of one [`Elevation`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationStyle {
    pub near: egui::Shadow,
    pub far: egui::Shadow,
    pub ring: Color32,
}

impl Elevation {
    pub fn style(self, palette: &Palette) -> ElevationStyle {
        let shadow = |y: i8, blur: u8, color: Color32| egui::Shadow {
            offset: [0, y],
            blur,
            spread: 0,
            color,
        };
        let (near, far) = match self {
            Self::Raised => (
                shadow(1, 2, palette.shadow),
                shadow(1, 4, palette.shadow_far),
            ),
            Self::Floating => (
                shadow(1, 3, palette.shadow),
                shadow(8, 24, palette.shadow_far),
            ),
            Self::Modal => (
                shadow(2, 6, palette.shadow),
                shadow(16, 48, palette.shadow_far),
            ),
        };
        ElevationStyle {
            near,
            far,
            ring: palette.elevation_ring,
        }
    }
}

/// Motion durations (seconds). Widgets read these through `danmo_ui_egui::motion`;
/// springs live in `danmo_ui_core::motion`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub fast: f32,
    pub normal: f32,
    pub slow: f32,
    /// Hover enter/leave fades.
    pub hover: f32,
    /// Press-down feedback.
    pub press: f32,
    /// Overlay, popup, tooltip and dialog entrances.
    pub overlay: f32,
    /// Stateful controls: switch, checkbox, radio, tab selection.
    pub control: f32,
    /// Disclosure and collapse transitions.
    pub disclosure: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            fast: 0.10,
            normal: 0.16,
            slow: 0.24,
            hover: 0.10,
            press: 0.08,
            overlay: 0.14,
            control: 0.16,
            disclosure: 0.18,
        }
    }
}

/// A theme resolved for one appearance: which theme, which mode, and the palette
/// widgets paint with, plus the metrics that do not come from the theme file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Stable id from the bundled theme list (`oc-2`, `nord`, …).
    pub id: &'static str,
    pub name: &'static str,
    pub mode: ThemeMode,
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
    /// The default theme in dark appearance.
    pub fn dark() -> Self {
        Self::named(DEFAULT_THEME_ID, ThemeMode::Dark)
    }

    /// The default theme in light appearance.
    pub fn light() -> Self {
        Self::named(DEFAULT_THEME_ID, ThemeMode::Light)
    }

    /// The default theme in `mode`.
    pub fn for_mode(mode: ThemeMode) -> Self {
        Self::named(DEFAULT_THEME_ID, mode)
    }

    /// Theme `id` in `mode`; an unknown id falls back to the default theme.
    pub fn named(id: &str, mode: ThemeMode) -> Self {
        let info = tokens::find(id).unwrap_or_else(|| {
            tokens::find(DEFAULT_THEME_ID)
                .expect("danmo-ui-core: theme.json names no default theme")
        });
        Self {
            id: info.id,
            name: info.name,
            mode,
            palette: Palette::from_tokens(info.id, mode.is_dark()),
            typography: Typography::default(),
            spacing: Spacing::default(),
            radius: Radius::default(),
            motion: Motion::default(),
        }
    }

    /// Shadows and ring for `level` in this theme.
    pub fn elevation(&self, level: Elevation) -> ElevationStyle {
        level.style(&self.palette)
    }

    /// The same theme in the other appearance.
    pub fn toggled(self) -> Self {
        Self::named(self.id, self.mode.toggled())
    }

    /// v2 设计规范's 530-weight UI face at `size`.
    pub fn medium_font(&self, size: f32) -> FontId {
        self.typography.medium_font(size)
    }

    /// The standard 13 pt UI label/button face (`button-v2`, `menu-v2`).
    pub fn ui_font(&self) -> FontId {
        self.typography.ui_font()
    }

    /// The 11 pt regular face for hints, descriptions and compact metadata.
    pub fn small_font(&self) -> FontId {
        self.typography.small_font()
    }

    pub fn font_id(&self, role: TextRole) -> FontId {
        self.typography.font_id(role)
    }

    /// The emphasised face at `size` (titles, bold spans).
    pub fn heading_font(&self, size: f32) -> FontId {
        self.typography.heading_font(size)
    }

    pub fn text_style(&self, role: TextRole) -> TextStyle {
        self.typography.style(role)
    }

    /// Resolved token `name` (a Desktop CSS variable without `--`, e.g.
    /// `text-strong` or `background-bg-layer-02`), for surfaces that paint by
    /// name rather than through [`Palette`].
    pub fn token(&self, name: &str) -> Option<Color32> {
        tokens::token(self.id, self.mode.is_dark(), name)
    }

    /// Every resolved token of this theme and appearance, by name.
    pub fn tokens(&self) -> impl Iterator<Item = (&'static str, Color32)> + 'static {
        tokens::resolved(self.id, self.mode.is_dark())
            .iter()
            .map(|(name, color)| (name.as_str(), *color))
    }

    /// This theme's five-band picker swatch.
    pub fn swatch(&self) -> ThemeSwatch {
        swatch::resolve(self.id, self.mode.is_dark())
    }

    /// Alpha-composite a token over the page background.
    pub fn on_page(&self, color: Color32) -> Color32 {
        crate::color::over(color, self.palette.bg_page)
    }
}

impl ThemeInfo {
    /// This theme's five-band picker swatch.
    pub fn swatch(&self, dark: bool) -> ThemeSwatch {
        swatch::resolve(self.id, dark)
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
    fn every_bundled_theme_resolves_in_both_modes() {
        let list = all_themes();
        assert_eq!(list.len(), 1);
        for info in list {
            for mode in [ThemeMode::Dark, ThemeMode::Light] {
                let theme = Theme::named(info.id, mode);
                assert_eq!(theme.id, info.id);
                assert_eq!(theme.name, info.name);
                assert_eq!(theme.mode, mode);
                assert_eq!(
                    theme.palette.bg_page,
                    theme.token("background-bg-base").unwrap()
                );
            }
        }
    }

    #[test]
    fn unknown_theme_falls_back_to_default() {
        let theme = Theme::named("does-not-exist", ThemeMode::Dark);
        assert_eq!(theme.id, DEFAULT_THEME_ID);
        assert_eq!(theme.name, "系统蓝");
    }

    #[test]
    fn toggling_keeps_the_theme() {
        let theme = Theme::named("system-blue", ThemeMode::Dark);
        let light = theme.toggled();
        assert_eq!(light.id, "system-blue");
        assert_eq!(light.mode, ThemeMode::Light);
        assert_eq!(light.toggled(), theme);
    }

    #[test]
    fn radius_follows_the_spec_scale() {
        let radius = Theme::dark().radius;
        assert_eq!(radius.card, 12);
        assert_eq!(radius.dialog, 16);
        assert_eq!(radius.menu, spec::control::RADIUS_MENU);
        // The legacy JSON numbers stay readable and must agree with the scale.
        let number = |name| tokens::number(DEFAULT_THEME_ID, name);
        assert_eq!(number("radius-panel"), Some(radius.card as f32));
        assert_eq!(number("radius-row"), Some(radius.button as f32));
        assert_eq!(number("inset-shell"), Some(radius.control as f32));
        assert_eq!(radius.button, 6);
        assert_eq!(radius.control, 8);
        assert_eq!(radius.pill, u8::MAX);
    }
}
