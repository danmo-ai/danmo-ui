//! Buttons and icon buttons.

use egui::{
    Color32, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{spec, Icon, Keybinding, TestId, Theme};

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
        let (height, pad_x, radius, icon_size) = self.size.metrics();
        // `button-v2` is 13/530 at every size.
        let font = theme.ui_font();

        // Colors are resolved after allocation; lay text out with the final ink.
        let paint = button_paint(&theme, self.variant, self.selected, false, false);
        let text_color = if enabled { paint.text } else { dim(paint.text) };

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
        let shortcut_w = shortcut_galley
            .as_ref()
            .map(|g| g.size().x + 10.0)
            .unwrap_or(0.0);

        let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let content_w = icon_size
            + if self.label.is_empty() {
                0.0
            } else {
                spec::control::GAP
            }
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
        let paint = button_paint(&theme, self.variant, self.selected, hovered, pressed);
        let radius = CornerRadius::same(radius);

        let painter = ui.painter();
        painter.rect_filled(
            rect,
            radius,
            if enabled { paint.fill } else { dim(paint.fill) },
        );
        if let Some(overlay) = paint.overlay {
            // Overlay layers composite over the neutral/contrast base, as the
            // CSS draws two stacked gradients.
            painter.rect_filled(rect, radius, if enabled { overlay } else { dim(overlay) });
        }
        if let Some(stroke) = paint.stroke {
            painter.rect_stroke(
                rect,
                radius,
                if enabled {
                    stroke
                } else {
                    Stroke::new(stroke.width, dim(stroke.color))
                },
                StrokeKind::Inside,
            );
        }
        if paint.lit_top && enabled {
            // Dark contrast buttons catch a 0.5 pt lit top edge.
            let lit = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top()),
                egui::pos2(rect.right(), rect.top() + 0.5),
            );
            painter.rect_filled(lit, radius, theme.palette.elevation_lit);
        }
        if enabled_response.has_focus() {
            painter.rect_stroke(
                rect.expand(spec::control::FOCUS_OFFSET),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, palette.focus_ring),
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
            x += icon_size
                + if self.label.is_empty() {
                    0.0
                } else {
                    spec::control::GAP
                };
        } else if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + icon_size / 2.0, rect.center().y),
                    Vec2::splat(icon_size),
                ),
                text_color,
            );
            x += icon_size
                + if self.label.is_empty() {
                    0.0
                } else {
                    spec::control::GAP
                };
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
    tooltip: Option<&'a str>,
    shortcut: Option<Keybinding>,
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
            shortcut: None,
        }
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

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let (height, _, radius, icon_size) = self.size.metrics();
        let size = height;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let paint = button_paint(&theme, self.variant, self.selected, hovered, pressed);
        let radius = CornerRadius::same(radius);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            radius,
            if enabled { paint.fill } else { dim(paint.fill) },
        );
        if let Some(overlay) = paint.overlay {
            painter.rect_filled(rect, radius, if enabled { overlay } else { dim(overlay) });
        }
        if let Some(stroke) = paint.stroke {
            painter.rect_stroke(
                rect,
                radius,
                if enabled {
                    stroke
                } else {
                    Stroke::new(stroke.width, dim(stroke.color))
                },
                StrokeKind::Inside,
            );
        }
        if paint.lit_top && enabled {
            let lit = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top()),
                egui::pos2(rect.right(), rect.top() + 0.5),
            );
            painter.rect_filled(lit, radius, theme.palette.elevation_lit);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(spec::control::FOCUS_OFFSET),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        }
        self.icon.paint(
            painter,
            egui::Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
            if enabled { paint.text } else { dim(paint.text) },
        );

        let mut response = response;
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if enabled {
            let mut tooltip = crate::tooltip::Tooltip::new(self.tooltip.unwrap_or(self.label));
            if let Some(shortcut) = self.shortcut {
                tooltip = tooltip.shortcut(shortcut);
            }
            response = tooltip.show(&response);
        }
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, self.label));
        response
    }
}

/// How a button paints in its current state, following button-v2.
struct ButtonPaint {
    fill: Color32,
    /// An overlay layer painted on the fill (the CSS stacks two gradients).
    overlay: Option<Color32>,
    stroke: Option<Stroke>,
    text: Color32,
    /// Dark contrast buttons catch a lit top edge.
    lit_top: bool,
}

/// button-v2 variants, in this workspace's names: Primary is the `contrast`
/// fill, Secondary the `neutral` surface, Ghost the `ghost-muted` control,
/// Danger the neutral surface with danger ink.
fn button_paint(
    theme: &Theme,
    variant: ButtonVariant,
    selected: bool,
    hovered: bool,
    pressed: bool,
) -> ButtonPaint {
    let p = &theme.palette;
    match variant {
        ButtonVariant::Primary => ButtonPaint {
            fill: p.contrast,
            overlay: if pressed {
                Some(p.overlay_contrast_pressed)
            } else if hovered {
                Some(p.overlay_contrast_hover)
            } else {
                None
            },
            stroke: Some(Stroke::new(1.0, p.elevation_ring)),
            text: p.label_contrast,
            lit_top: true,
        },
        ButtonVariant::Secondary => ButtonPaint {
            fill: p.fill_secondary,
            overlay: if selected {
                Some(p.accent_tint)
            } else if pressed {
                Some(p.surface_inset_hover)
            } else if hovered {
                Some(p.surface_inset)
            } else {
                None
            },
            stroke: Some(Stroke::new(1.0, p.elevation_ring)),
            text: p.label_primary,
            lit_top: false,
        },
        ButtonVariant::Ghost => ButtonPaint {
            fill: Color32::TRANSPARENT,
            overlay: if selected {
                Some(p.accent_tint)
            } else if pressed {
                Some(p.surface_inset_hover)
            } else if hovered {
                Some(p.surface_inset)
            } else {
                None
            },
            stroke: None,
            text: if selected {
                p.accent
            } else {
                p.label_secondary
            },
            lit_top: false,
        },
        ButtonVariant::Danger => ButtonPaint {
            fill: p.fill_secondary,
            overlay: if pressed {
                Some(p.surface_inset_hover)
            } else if hovered {
                Some(p.surface_inset)
            } else {
                None
            },
            stroke: Some(Stroke::new(1.0, p.elevation_ring)),
            text: p.danger,
            lit_top: false,
        },
        ButtonVariant::Link => ButtonPaint {
            fill: Color32::TRANSPARENT,
            overlay: if pressed || hovered {
                Some(p.surface_inset)
            } else {
                None
            },
            stroke: None,
            text: p.accent,
            lit_top: false,
        },
    }
}

/// A disabled control is the whole button at 50% opacity (button-v2).
fn dim(color: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * 0.5).round() as u8,
    )
}
