//! Buttons and icon buttons.

use egui::{
    Color32, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{Icon, Keybinding, TestId, TextRole, Theme};

use crate::theme;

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
    fn metrics(self) -> (f32, f32, TextRole, f32) {
        match self {
            Self::Small => (24.0, 8.0, TextRole::Nav, 13.0),
            Self::Medium => (28.0, 10.0, TextRole::Nav, 14.0),
            Self::Large => (34.0, 14.0, TextRole::Body, 16.0),
        }
    }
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
        let (height, pad_x, role, icon_size) = self.size.metrics();
        let font = theme.font_id(role);
        let text_color = button_text_color(&theme, self.variant, enabled, self.selected);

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
                theme.font_id(TextRole::MonoSmall),
                if enabled {
                    palette.label_tertiary
                } else {
                    palette.label_disabled
                },
            )
        });
        let shortcut_w = shortcut_galley
            .as_ref()
            .map(|g| g.size().x + 10.0)
            .unwrap_or(0.0);

        let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let content_w = icon_size
            + if self.label.is_empty() { 0.0 } else { 6.0 }
            + text_w
            + if shortcut_galley.is_some() {
                8.0 + shortcut_w
            } else {
                0.0
            };
        let natural_w = content_w + pad_x * 2.0;
        let width = if self.full_width {
            ui.available_width()
        } else {
            natural_w.max(self.min_width.unwrap_or(0.0))
        };

        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let enabled_response = response.clone();

        let hovered = enabled && enabled_response.hovered();
        let pressed = enabled && enabled_response.is_pointer_button_down_on();
        let (fill, border) = button_colors(
            &theme,
            self.variant,
            enabled,
            self.selected,
            hovered,
            pressed,
        );
        let radius = CornerRadius::same(theme.radius.button);

        let painter = ui.painter();
        painter.rect_filled(rect, radius, fill);
        if let Some(stroke) = border {
            painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
        }
        if enabled_response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.5),
                radius,
                Stroke::new(1.5, palette.focus_ring),
                StrokeKind::Outside,
            );
        }

        let mut x = rect.left() + pad_x;
        if self.loading {
            crate::feedback::spinner_at(
                ui,
                rect.left() + pad_x + icon_size / 2.0,
                rect.center().y,
                icon_size * 0.8,
                text_color,
            );
            x += icon_size + if self.label.is_empty() { 0.0 } else { 6.0 };
        } else if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + icon_size / 2.0, rect.center().y),
                    Vec2::splat(icon_size),
                ),
                text_color,
            );
            x += icon_size + if self.label.is_empty() { 0.0 } else { 6.0 };
        }

        if let Some(galley) = galley {
            let pos = egui::Pos2::new(x, rect.center().y - galley.size().y / 2.0);
            painter.galley(pos, galley, text_color);
        }

        if let Some(galley) = shortcut_galley {
            let chip_w = galley.size().x + 9.0;
            let chip_h = 17.0;
            let chip_rect = egui::Rect::from_min_size(
                egui::Pos2::new(
                    rect.right() - pad_x - chip_w,
                    rect.center().y - chip_h / 2.0,
                ),
                Vec2::new(chip_w, chip_h),
            );
            let on_accent = self.variant == ButtonVariant::Primary && enabled;
            let chip_fill = if on_accent {
                Color32::from_rgba_unmultiplied(255, 255, 255, 34)
            } else {
                palette.surface_inset
            };
            // A muted grey key on the accent fill is nearly invisible; keep the
            // shortcut legible while still reading as secondary information.
            let chip_text = if on_accent {
                palette.label_on_accent.gamma_multiply(0.78)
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

        if enabled_response.has_focus() {
            ui.ctx().request_repaint();
        }

        let mut response = enabled_response;
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if let Some(tooltip) = self.tooltip {
            response = response.on_hover_text(tooltip);
        }
        let label = if self.label.is_empty() {
            self.tooltip.unwrap_or("")
        } else {
            self.label
        };
        let selected = self.selected;
        response.widget_info(|| {
            if selected {
                WidgetInfo::selected(egui::Role::Button, enabled, selected, label)
            } else {
                WidgetInfo::labeled(egui::Role::Button, enabled, label)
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
        }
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

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let (height, _, _, icon_size) = self.size.metrics();
        let size = height;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let (fill, border) = button_colors(
            &theme,
            self.variant,
            enabled,
            self.selected,
            hovered,
            pressed,
        );
        let radius = CornerRadius::same(theme.radius.button);
        let painter = ui.painter();
        painter.rect_filled(rect, radius, fill);
        if let Some(stroke) = border {
            painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.5),
                radius,
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        }
        self.icon.paint(
            painter,
            egui::Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
            button_text_color(&theme, self.variant, enabled, self.selected),
        );

        let mut response = response;
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        response = response.on_hover_text(self.label);
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, self.label));
        response
    }
}

fn button_text_color(
    theme: &Theme,
    variant: ButtonVariant,
    enabled: bool,
    selected: bool,
) -> Color32 {
    let p = &theme.palette;
    if !enabled {
        return p.label_disabled;
    }
    match variant {
        ButtonVariant::Primary => p.label_on_accent,
        ButtonVariant::Secondary => p.label_primary,
        ButtonVariant::Ghost => {
            if selected {
                p.accent
            } else {
                p.label_secondary
            }
        }
        ButtonVariant::Danger => p.danger,
        ButtonVariant::Link => p.accent,
    }
}

fn button_colors(
    theme: &Theme,
    variant: ButtonVariant,
    enabled: bool,
    selected: bool,
    hovered: bool,
    pressed: bool,
) -> (Color32, Option<Stroke>) {
    let p = &theme.palette;
    if !enabled {
        return match variant {
            ButtonVariant::Primary => (p.fill_tertiary, None),
            ButtonVariant::Ghost | ButtonVariant::Link => (Color32::TRANSPARENT, None),
            _ => (p.fill_secondary, Some(Stroke::new(1.0, p.border_subtle))),
        };
    }
    match variant {
        ButtonVariant::Primary => {
            let fill = if pressed {
                p.accent_pressed
            } else if hovered {
                p.accent_hover
            } else {
                p.accent
            };
            (fill, None)
        }
        ButtonVariant::Secondary => {
            let fill = if selected {
                if pressed {
                    p.accent_tint_strong
                } else {
                    p.accent_tint
                }
            } else if pressed {
                p.fill_quaternary
            } else if hovered {
                p.fill_tertiary
            } else {
                p.fill_secondary
            };
            let border = if selected {
                Stroke::new(1.0, p.accent_border)
            } else {
                Stroke::new(1.0, p.border_subtle)
            };
            (fill, Some(border))
        }
        ButtonVariant::Ghost => {
            let fill = if selected {
                if pressed {
                    p.accent_tint_strong
                } else {
                    p.accent_tint
                }
            } else if pressed {
                p.fill_secondary
            } else if hovered {
                p.surface_inset_hover
            } else {
                Color32::TRANSPARENT
            };
            (fill, None)
        }
        ButtonVariant::Danger => {
            let fill = if pressed {
                Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 56)
            } else if hovered {
                Color32::from_rgba_unmultiplied(p.danger.r(), p.danger.g(), p.danger.b(), 44)
            } else {
                p.danger_surface
            };
            (fill, Some(Stroke::new(1.0, p.danger_border)))
        }
        ButtonVariant::Link => {
            let fill = if pressed || hovered {
                p.surface_inset
            } else {
                Color32::TRANSPARENT
            };
            (fill, None)
        }
    }
}
