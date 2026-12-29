//! Buttons and icon buttons.

use egui::{Color32, CornerRadius, CursorIcon, Response, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{mix, over, spec, with_alpha, Icon, Keybinding, TestId, Theme};

use crate::paint::Interaction;
use crate::{motion, paint, theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Ghost,
    Danger,
    Link,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ControlSize {
    /// `(height, horizontal padding, corner radius, icon box)`.
    fn metrics(self) -> (f32, f32, u8, f32) {
        match self {
            Self::Small => (
                spec::control::HEIGHT_SMALL,
                spec::control::PAD_SMALL,
                spec::control::RADIUS_SMALL,
                spec::control::ICON,
            ),
            Self::Medium => (
                spec::control::HEIGHT,
                spec::control::PAD,
                spec::control::RADIUS,
                spec::control::ICON,
            ),
            Self::Large => (
                spec::control::HEIGHT_LARGE,
                spec::control::PAD_LARGE,
                spec::control::RADIUS_LARGE,
                spec::control::ICON,
            ),
        }
    }
}

/// Width taken by a leading spinner or icon, including its gap to the label.
/// Without one, the label keeps symmetric horizontal padding.
fn leading_width(has_leading: bool, has_label: bool, icon_size: f32) -> f32 {
    if has_leading {
        icon_size + if has_label { spec::control::GAP } else { 0.0 }
    } else {
        0.0
    }
}

/// Left edge of the button content group. A natural-width button starts at
/// the horizontal padding; `full_width` / `min_width` buttons center the
/// content instead of leaving the extra width on the right.
fn content_origin_x(left: f32, width: f32, natural_w: f32, pad_x: f32) -> f32 {
    left + pad_x + (width - natural_w).max(0.0) / 2.0
}

/// A themed text/icon button.
#[derive(Clone, Debug)]
pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    size: ControlSize,
    enabled: bool,
    selected: bool,
    loading: bool,
    full_width: bool,
    min_width: Option<f32>,
    tooltip: Option<&'a str>,
    capsule: bool,
    shortcut: Option<Keybinding>,
    test_id: Option<TestId>,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            enabled: true,
            selected: false,
            loading: false,
            full_width: false,
            min_width: None,
            tooltip: None,
            capsule: false,
            shortcut: None,
            test_id: None,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label).variant(ButtonVariant::Primary)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label).variant(ButtonVariant::Ghost)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(label).variant(ButtonVariant::Danger)
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    pub fn tooltip(mut self, tooltip: &'a str) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    pub fn shortcut(mut self, shortcut: Keybinding) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Fully rounded ends, for a standout action. The default is a rounded
    /// rectangle.
    pub fn capsule(mut self, capsule: bool) -> Self {
        self.capsule = capsule;
        self
    }

    pub fn test_id(mut self, id: TestId) -> Self {
        self.test_id = Some(id);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        match self.test_id {
            Some(id) => ui.push_id(id, |ui| self.show_inner(ui)).inner,
            None => self.show_inner(ui),
        }
    }

    fn show_inner(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let enabled = self.enabled && ui.is_enabled();
        let interactive = enabled && !self.loading;
        let (height, pad_x, radius, icon_size) = self.size.metrics();
        let font = theme.ui_font();
        let look = Look::resolve(ui, self.variant, self.selected, enabled);

        // Colors are resolved after allocation; lay text out with the final ink.
        let base = button_base(&theme, look);
        let text_color = base.ink(base.text, &theme, enabled);
        let (chip_fill, chip_text) = if look.variant == ButtonVariant::Primary {
            // Darken under the shortcut so white ink keeps its contrast.
            (palette.overlay_contrast_pressed, palette.label_contrast)
        } else if look.variant == ButtonVariant::Danger {
            (palette.surface_inset, palette.danger)
        } else {
            (palette.control_fill, palette.label_secondary)
        };
        let chip_text = base.ink(chip_text, &theme, enabled);

        let galley = if self.label.is_empty() {
            None
        } else {
            Some(
                ui.painter()
                    .layout_no_wrap(self.label.to_owned(), font, text_color),
            )
        };
        let shortcut_text = self.shortcut.map(|s| s.current_platform());
        let shortcut_galley = shortcut_text.as_ref().map(|text| {
            ui.painter().layout_no_wrap(
                text.clone(),
                theme.medium_font(spec::UI_MICRO.size),
                chip_text,
            )
        });
        let shortcut_chip = shortcut_galley
            .as_ref()
            .map(|g| Vec2::new(g.size().x + 9.0, spec::control::CHIP_HEIGHT));
        let shortcut_slot_w = shortcut_chip
            .as_ref()
            .map(|chip| chip.x + 8.0)
            .unwrap_or(0.0);

        let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let has_leading = self.loading || self.icon.is_some();
        let leading_w = leading_width(has_leading, !self.label.is_empty(), icon_size);
        let content_w = leading_w + text_w + shortcut_slot_w;
        let natural_w = content_w + pad_x * 2.0;
        let width = if self.full_width {
            ui.available_width()
        } else {
            natural_w.max(self.min_width.unwrap_or(0.0))
        };

        let sense = if interactive {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let enabled_response = response.clone();

        let state = Interaction::of(ui, &enabled_response, interactive, &theme);
        let selected_t = if enabled {
            motion::toggle(
                ui.ctx(),
                enabled_response.id.with("selected"),
                self.selected,
                theme.motion.control,
            )
        } else {
            f32::from(self.selected)
        };
        let radius = shape(ui, rect, radius, self.capsule);
        paint_surface(
            ui.painter(),
            rect,
            radius,
            &theme,
            look,
            enabled,
            state,
            selected_t,
        );
        let painter = ui.painter();
        if interactive && crate::focus::ring_visible(ui, enabled_response.has_focus()) {
            ring(ui, rect, radius, &theme);
        }

        let mut x = content_origin_x(rect.left(), rect.width(), natural_w, pad_x);
        if self.loading {
            crate::feedback::spinner_at(
                ui,
                x + icon_size / 2.0,
                rect.center().y,
                icon_size * 0.8,
                text_color,
            );
            x += leading_w;
        } else if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + icon_size / 2.0, rect.center().y),
                    Vec2::splat(icon_size),
                ),
                text_color,
            );
            x += leading_w;
        }

        if let Some(galley) = galley {
            let pos = egui::Pos2::new(x, rect.center().y - galley.size().y / 2.0);
            painter.galley(pos, galley, text_color);
        }

        if let (Some(galley), Some(chip_size)) = (shortcut_galley, shortcut_chip) {
            let chip_rect = egui::Rect::from_min_size(
                egui::Pos2::new(
                    rect.right() - pad_x - chip_size.x,
                    rect.center().y - chip_size.y / 2.0,
                ),
                chip_size,
            );
            painter.rect_filled(
                chip_rect,
                CornerRadius::same(theme.radius.xs),
                paint::enabled_or_dim(chip_fill, enabled),
            );
            painter.galley(
                egui::Pos2::new(
                    chip_rect.center().x - galley.size().x / 2.0,
                    chip_rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                chip_text,
            );
        }

        let mut response = enabled_response;
        if interactive {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if let Some(tooltip) = self.tooltip {
            // Themed tooltip (same frame, type and shortcut hint as every other
            // surface) instead of egui's unstyled hover text.
            response = crate::tooltip::Tooltip::new(tooltip).show(&response);
        }
        let label = if self.label.is_empty() {
            self.tooltip.unwrap_or("")
        } else {
            self.label
        };
        let selected = self.selected;
        response.widget_info(|| {
            if selected {
                WidgetInfo::selected(egui::Role::Button, interactive, selected, label)
            } else {
                WidgetInfo::labeled(egui::Role::Button, interactive, label)
            }
        });
        response
    }
}

/// An icon-only button. The label is required: it is the accessible name.
#[derive(Clone, Debug)]
pub struct IconButton<'a> {
    icon: Icon,
    label: &'a str,
    variant: ButtonVariant,
    size: ControlSize,
    enabled: bool,
    selected: bool,
    tooltip: Option<&'a str>,
    tooltip_above: bool,
    capsule: bool,
    shortcut: Option<Keybinding>,
    loading: bool,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self {
            icon,
            label,
            variant: ButtonVariant::Ghost,
            size: ControlSize::Medium,
            enabled: true,
            selected: false,
            tooltip: None,
            tooltip_above: false,
            capsule: false,
            shortcut: None,
            loading: false,
        }
    }

    /// Point the hover text above the button. Chrome that sits directly over a
    /// native child view (a web page) needs this: the child view paints above
    /// egui, so a tooltip below the control would be hidden behind the page.
    pub fn tooltip_above(mut self) -> Self {
        self.tooltip_above = true;
        self
    }

    /// Hover text when the accessible name is not what a pointer user should
    /// read (defaults to the label).
    pub fn tooltip(mut self, tooltip: &'a str) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// Keyboard hint shown after the tooltip text.
    pub fn shortcut(mut self, shortcut: Keybinding) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Fully rounded ends, for a standout action. The default is a rounded
    /// rectangle.
    pub fn capsule(mut self, capsule: bool) -> Self {
        self.capsule = capsule;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let interactive = enabled && !self.loading;
        let (height, _, radius, icon_size) = self.size.metrics();
        let size = height;
        let sense = if interactive {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
        let state = Interaction::of(ui, &response, interactive, &theme);
        let selected_t = if enabled {
            motion::toggle(
                ui.ctx(),
                response.id.with("selected"),
                self.selected,
                theme.motion.control,
            )
        } else {
            f32::from(self.selected)
        };
        let look = Look::resolve(ui, self.variant, self.selected, enabled);
        let radius = shape(ui, rect, radius, self.capsule);
        paint_surface(
            ui.painter(),
            rect,
            radius,
            &theme,
            look,
            enabled,
            state,
            selected_t,
        );
        if interactive && crate::focus::ring_visible(ui, response.has_focus()) {
            ring(ui, rect, radius, &theme);
        }
        let base = button_base(&theme, look);
        let ink = base.ink(base.text, &theme, enabled);
        if self.loading {
            crate::feedback::spinner_at(ui, rect.center().x, rect.center().y, icon_size * 0.8, ink);
        } else {
            self.icon.paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
                ink,
            );
        }

        let mut response = response;
        if interactive {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if enabled {
            let mut tooltip = crate::tooltip::Tooltip::new(self.tooltip.unwrap_or(self.label));
            if self.tooltip_above {
                tooltip = tooltip.above();
            }
            if let Some(shortcut) = self.shortcut {
                tooltip = tooltip.shortcut(shortcut);
            }
            response = tooltip.show(&response);
        }
        response.widget_info(|| {
            if self.selected {
                WidgetInfo::selected(egui::Role::Button, interactive, true, self.label)
            } else {
                WidgetInfo::labeled(egui::Role::Button, interactive, self.label)
            }
        });
        response
    }
}

fn shape(ui: &Ui, rect: egui::Rect, radius: u8, capsule: bool) -> CornerRadius {
    if capsule || crate::app_bar::in_toolbar_group(ui) {
        paint::capsule(rect)
    } else {
        CornerRadius::same(radius)
    }
}

fn ring(ui: &Ui, rect: egui::Rect, radius: CornerRadius, theme: &Theme) {
    if crate::app_bar::in_toolbar_group(ui) {
        paint::focus_ring_inside(ui.painter(), rect, radius, theme);
    } else {
        paint::focus_ring(ui.painter(), rect, radius, theme);
    }
}

/// The variant actually painted: disabled and inactive-window buttons drop
/// their accent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    variant: ButtonVariant,
    selected: bool,
    tinted: bool,
}

impl Look {
    fn resolve(ui: &Ui, variant: ButtonVariant, selected: bool, enabled: bool) -> Self {
        Self::new(variant, selected, enabled, crate::window_active(ui.ctx()))
    }

    fn new(variant: ButtonVariant, selected: bool, enabled: bool, active: bool) -> Self {
        let tinted = enabled && active;
        let variant = match variant {
            ButtonVariant::Primary if !tinted => ButtonVariant::Secondary,
            ButtonVariant::Danger if !enabled => ButtonVariant::Secondary,
            other => other,
        };
        Self {
            variant,
            selected,
            tinted,
        }
    }
}

/// Surface of a button variant in each interaction state.
struct ButtonBase {
    fill: Color32,
    hover: Color32,
    press: Color32,
    text: Color32,
}

impl ButtonBase {
    fn ink(&self, ink: Color32, theme: &Theme, enabled: bool) -> Color32 {
        if enabled {
            ink
        } else if self.fill.a() == 0 {
            paint::dim(ink)
        } else {
            paint::disabled_on(ink, self.fill, theme.palette.bg_page)
        }
    }
}

fn button_base(theme: &Theme, look: Look) -> ButtonBase {
    let p = &theme.palette;
    let ghost = |text| ButtonBase {
        fill: Color32::TRANSPARENT,
        hover: p.surface_inset,
        press: p.surface_inset_hover,
        text,
    };
    match look.variant {
        ButtonVariant::Primary => ButtonBase {
            fill: p.contrast,
            hover: over(p.overlay_contrast_hover, p.contrast),
            press: over(p.overlay_contrast_pressed, p.contrast),
            text: p.label_contrast,
        },
        ButtonVariant::Secondary => ButtonBase {
            fill: p.control_fill,
            hover: p.control_fill_hover,
            press: p.control_fill_pressed,
            text: if look.selected && look.tinted {
                p.accent_text
            } else {
                p.label_primary
            },
        },
        ButtonVariant::Ghost => ghost(if look.selected && look.tinted {
            p.accent_text
        } else if look.selected {
            p.label_primary
        } else {
            p.label_secondary
        }),
        ButtonVariant::Danger => ButtonBase {
            fill: p.danger_surface,
            hover: over(with_alpha(p.danger, 10), p.danger_surface),
            press: over(with_alpha(p.danger, 20), p.danger_surface),
            text: p.danger,
        },
        ButtonVariant::Link => ghost(p.accent_text),
    }
}

/// Paint the button surface. Hover and press cross-fade in one fill.
#[allow(clippy::too_many_arguments)]
fn paint_surface(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: CornerRadius,
    theme: &Theme,
    look: Look,
    enabled: bool,
    state: Interaction,
    selected_t: f32,
) {
    let p = &theme.palette;
    let base = button_base(theme, look);
    let mut fill = state.blend(base.fill, base.hover, base.press);
    // Ghost selection is the accent ink; secondary buttons take a wash.
    if selected_t > 0.0 && look.variant == ButtonVariant::Secondary {
        let wash = if look.tinted {
            state.blend(p.accent_tint, p.accent_tint_strong, p.accent_tint_strong)
        } else {
            p.selection_inactive
        };
        fill = mix(fill, wash, selected_t);
    }
    if !enabled {
        if fill.a() > 0 {
            painter.rect_filled(
                rect,
                radius,
                paint::disabled_on(fill, Color32::TRANSPARENT, p.bg_page),
            );
        }
        return;
    }
    let primary = look.variant == ButtonVariant::Primary;
    if primary && state.press < 0.5 {
        paint::near_shadow(painter, rect, radius, theme);
    }
    painter.rect_filled(rect, radius, fill);
    if primary {
        paint::lit_top_for_theme(
            theme,
            painter,
            rect,
            radius,
            paint::fade(p.elevation_lit, 1.0 - state.press),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_only_buttons_use_symmetric_padding() {
        let pad = spec::control::PAD;
        let text_w = 40.0;
        let leading = leading_width(false, true, spec::control::ICON);
        assert_eq!(leading, 0.0);
        let natural_w = leading + text_w + pad * 2.0;
        let x = content_origin_x(100.0, natural_w, natural_w, pad);
        assert_eq!(x, 100.0 + pad);
        assert_eq!(natural_w - (x - 100.0) - text_w, pad);
    }

    #[test]
    fn wider_buttons_center_their_content() {
        let pad = spec::control::PAD;
        let natural_w = 60.0;
        let width = 120.0;
        let x = content_origin_x(0.0, width, natural_w, pad);
        let content_w = natural_w - pad * 2.0;
        assert_eq!(x, width - x - content_w, "left and right padding match");
    }

    #[test]
    fn disabled_and_inactive_primary_buttons_turn_neutral() {
        for (enabled, active) in [(false, true), (true, false)] {
            let look = Look::new(ButtonVariant::Primary, false, enabled, active);
            assert_eq!(look.variant, ButtonVariant::Secondary);
        }
        let look = Look::new(ButtonVariant::Primary, false, true, true);
        assert_eq!(look.variant, ButtonVariant::Primary);
    }

    #[test]
    fn filled_buttons_keep_contrast_when_pressed() {
        for theme in [Theme::light(), Theme::dark()] {
            for variant in [
                ButtonVariant::Primary,
                ButtonVariant::Secondary,
                ButtonVariant::Danger,
            ] {
                let base = button_base(&theme, Look::new(variant, false, true, true));
                for fill in [base.fill, base.hover, base.press] {
                    let ratio = danmo_ui_core::contrast_ratio(
                        base.text,
                        over(fill, theme.palette.bg_group),
                    );
                    assert!(ratio >= 4.5, "{:?} {variant:?}: {ratio}", theme.mode);
                }
            }
        }
    }

    #[test]
    fn leading_icon_reserves_its_box_and_gap() {
        let icon = spec::control::ICON;
        assert_eq!(leading_width(true, true, icon), icon + spec::control::GAP);
        assert_eq!(leading_width(true, false, icon), icon);
    }
}
