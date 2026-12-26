//! Buttons and icon buttons.

use egui::{
    Color32, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{spec, Icon, Keybinding, TestId, Theme};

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
    /// `(height, horizontal padding, corner radius, icon box)` from
    /// `button-v2.css` (24/28/32 tall; 9/11/15 in; 4/6/6 corners).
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
                spec::control::RADIUS,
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
        // `button-v2` is 13/530 at every size.
        let font = theme.ui_font();

        // Colors are resolved after allocation; lay text out with the final ink.
        let base = button_base(&theme, self.variant, self.selected);
        let text_color = if enabled {
            base.text
        } else {
            paint::dim(base.text)
        };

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
                if enabled {
                    palette.label_tertiary
                } else {
                    palette.label_disabled
                },
            )
        });
        let shortcut_chip = shortcut_galley
            .as_ref()
            .map(|g| Vec2::new(g.size().x + 9.0, 17.0));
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

        let hovered = interactive && enabled_response.hovered();
        let pressed = interactive && enabled_response.is_pointer_button_down_on();
        let hover_t = if interactive {
            motion::hover(
                ui.ctx(),
                enabled_response.id.with("hover"),
                hovered,
                theme.motion.hover,
            )
        } else {
            0.0
        };
        let press_t = if interactive {
            motion::press(
                ui.ctx(),
                enabled_response.id.with("press"),
                pressed,
                theme.motion.press,
            )
        } else {
            0.0
        };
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
        let radius = CornerRadius::same(radius);
        paint_surface(
            ui.painter(),
            rect,
            radius,
            &theme,
            self.variant,
            self.selected,
            enabled,
            hover_t,
            press_t,
            selected_t,
        );
        let painter = ui.painter();
        if interactive && crate::focus::ring_visible(ui, enabled_response.has_focus()) {
            painter.rect_stroke(
                rect.expand(spec::control::FOCUS_OFFSET),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, palette.focus_ring),
                StrokeKind::Outside,
            );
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
            let on_accent = self.variant == ButtonVariant::Primary && enabled;
            let chip_fill = if on_accent {
                palette.contrast_chip
            } else {
                palette.surface_inset
            };
            // A muted grey key on the accent fill is nearly invisible; keep the
            // shortcut legible while still reading as secondary information.
            let chip_text = if on_accent {
                palette.label_contrast.gamma_multiply(0.78)
            } else {
                palette.label_tertiary
            };
            painter.rect_filled(chip_rect, CornerRadius::same(4), chip_fill);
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
        let hovered = interactive && response.hovered();
        let pressed = interactive && response.is_pointer_button_down_on();
        let hover_t = if interactive {
            motion::hover(
                ui.ctx(),
                response.id.with("hover"),
                hovered,
                theme.motion.hover,
            )
        } else {
            0.0
        };
        let press_t = if interactive {
            motion::press(
                ui.ctx(),
                response.id.with("press"),
                pressed,
                theme.motion.press,
            )
        } else {
            0.0
        };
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
        let radius = CornerRadius::same(radius);
        paint_surface(
            ui.painter(),
            rect,
            radius,
            &theme,
            self.variant,
            self.selected,
            enabled,
            hover_t,
            press_t,
            selected_t,
        );
        let painter = ui.painter();
        if interactive && crate::focus::ring_visible(ui, response.has_focus()) {
            painter.rect_stroke(
                rect.expand(spec::control::FOCUS_OFFSET),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        }
        let ink = button_base(&theme, self.variant, self.selected).text;
        if self.loading {
            crate::feedback::spinner_at(
                ui,
                rect.center().x,
                rect.center().y,
                icon_size * 0.8,
                if enabled { ink } else { paint::dim(ink) },
            );
        } else {
            self.icon.paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
                if enabled { ink } else { paint::dim(ink) },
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

/// Static surface of a button variant, before hover/press overlays.
struct ButtonBase {
    fill: Color32,
    stroke: Option<Stroke>,
    text: Color32,
    /// Dark contrast buttons catch a lit top edge.
    lit_top: bool,
    /// Raised surfaces catch a near drop shadow.
    shadow: bool,
}

/// button-v2 variants, in this workspace's names: Primary is the `contrast`
/// fill, Secondary the `neutral` surface, Ghost the `ghost-muted` control,
/// Danger the neutral surface with danger ink.
fn button_base(theme: &Theme, variant: ButtonVariant, selected: bool) -> ButtonBase {
    let p = &theme.palette;
    match variant {
        ButtonVariant::Primary => ButtonBase {
            fill: p.contrast,
            stroke: Some(Stroke::new(1.0, p.elevation_ring)),
            text: p.label_contrast,
            lit_top: true,
            shadow: true,
        },
        ButtonVariant::Secondary => ButtonBase {
            fill: p.fill_secondary,
            stroke: Some(Stroke::new(1.0, p.border_strong)),
            text: p.label_primary,
            lit_top: false,
            shadow: false,
        },
        ButtonVariant::Ghost => ButtonBase {
            fill: Color32::TRANSPARENT,
            stroke: None,
            text: if selected {
                p.accent_text
            } else {
                p.label_secondary
            },
            lit_top: false,
            shadow: false,
        },
        ButtonVariant::Danger => ButtonBase {
            fill: p.fill_secondary,
            stroke: Some(Stroke::new(1.0, p.border_strong)),
            text: p.danger,
            lit_top: false,
            shadow: false,
        },
        ButtonVariant::Link => ButtonBase {
            fill: Color32::TRANSPARENT,
            stroke: None,
            text: p.accent_text,
            lit_top: false,
            shadow: false,
        },
    }
}

/// Hover and press overlays for a variant (selected tint is drawn separately).
fn button_overlay(theme: &Theme, variant: ButtonVariant, pressed: bool) -> Color32 {
    let p = &theme.palette;
    match variant {
        ButtonVariant::Primary => {
            if pressed {
                p.overlay_contrast_pressed
            } else {
                p.overlay_contrast_hover
            }
        }
        ButtonVariant::Secondary | ButtonVariant::Ghost | ButtonVariant::Danger => {
            if pressed {
                p.surface_inset_hover
            } else {
                p.surface_inset
            }
        }
        ButtonVariant::Link => {
            if pressed {
                p.surface_inset_hover
            } else {
                p.surface_inset
            }
        }
    }
}

/// Paint the button surface with eased hover/press overlays and elevation.
#[allow(clippy::too_many_arguments)]
fn paint_surface(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: CornerRadius,
    theme: &Theme,
    variant: ButtonVariant,
    selected: bool,
    enabled: bool,
    hover_t: f32,
    press_t: f32,
    selected_t: f32,
) {
    let base = button_base(theme, variant, selected);
    let palette = &theme.palette;
    let dim_fill = |color: Color32| if enabled { color } else { paint::dim(color) };
    if base.shadow && enabled {
        // Keep the hit box fixed while the surface settles under pressure.
        let depth = (0.8 + 0.2 * hover_t) * (1.0 - press_t);
        paint::near_shadow_color(painter, rect, radius, paint::fade(palette.shadow, depth));
    }
    painter.rect_filled(rect, radius, dim_fill(base.fill));
    // Ghost selection is the accent ink. A tinted block on a toolbar reads as
    // a separate chip; secondary buttons keep the accent wash.
    if selected_t > 0.0 && matches!(variant, ButtonVariant::Secondary) {
        painter.rect_filled(
            rect,
            radius,
            paint::fade(dim_fill(palette.accent_tint), selected_t),
        );
    }
    // Hover washes in, press deepens it; the two cross-fade instead of
    // stacking so the pressed intensity matches the reference.
    if enabled && hover_t > 0.0 {
        let hover = button_overlay(theme, variant, false);
        let alpha = hover_t * (1.0 - press_t);
        if alpha > 0.0 {
            painter.rect_filled(rect, radius, paint::fade(hover, alpha));
        }
    }
    if enabled && press_t > 0.0 {
        let pressed = button_overlay(theme, variant, true);
        painter.rect_filled(rect, radius, paint::fade(pressed, press_t));
    }
    if let Some(stroke) = base.stroke {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(
                stroke.width,
                if enabled {
                    stroke.color
                } else {
                    paint::dim(stroke.color)
                },
            ),
            StrokeKind::Inside,
        );
    }
    if base.lit_top && enabled {
        paint::lit_top_for_theme(
            theme,
            painter,
            rect,
            radius,
            paint::fade(palette.elevation_lit, 1.0 - press_t),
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
    fn leading_icon_reserves_its_box_and_gap() {
        let icon = spec::control::ICON;
        assert_eq!(leading_width(true, true, icon), icon + spec::control::GAP);
        assert_eq!(leading_width(true, false, icon), icon);
    }
}
