//! Top application bar and the toolbar groups that sit in it.

use egui::{Align, Layout, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, Elevation, TextRole};

use crate::{paint, rich_text, theme};

/// Default bar height, aligned with the gallery and web demo chrome.
pub const APP_BAR_HEIGHT: f32 = 52.0;

const HORIZONTAL_PADDING: f32 = 12.0;
const GROUP_TAG: &str = "danmo-toolbar-group";

/// A lazily built slot for leading or trailing controls.
type Slot<'a> = Option<Box<dyn FnOnce(&mut Ui) + 'a>>;

/// A full-width application bar.
///
/// The bar paints the chrome surface and a hard bottom edge; it is designed
/// to sit either inside a top panel with zero margins or directly at the top of
/// a page.
pub struct AppBar<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    height: f32,
    border: bool,
    leading: Slot<'a>,
    actions: Slot<'a>,
}

impl<'a> AppBar<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            height: APP_BAR_HEIGHT,
            border: true,
            leading: None,
            actions: None,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(24.0);
        self
    }

    /// Draw the bottom hairline separator (default on).
    pub fn border(mut self, border: bool) -> Self {
        self.border = border;
        self
    }

    /// Widgets before the title, usually a back button or a sidebar toggle.
    pub fn leading(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.leading = Some(Box::new(add));
        self
    }

    /// Widgets at the trailing edge, laid out right to left.
    pub fn actions(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.actions = Some(Box::new(add));
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, self.height), Sense::hover());

        let painter = ui.painter();
        painter.rect_filled(rect, egui::CornerRadius::ZERO, theme.palette.bg_elevated);
        if self.border {
            painter.hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, theme.palette.border),
            );
        }

        let Self {
            title,
            subtitle,
            leading,
            actions,
            ..
        } = self;
        let inner = rect.shrink2(Vec2::new(HORIZONTAL_PADDING, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), move |ui| {
            ui.horizontal_centered(|ui| {
                if let Some(add) = leading {
                    add(ui);
                    ui.add_space(theme.spacing.xs);
                }
                let ink = if crate::window_active(ui.ctx()) {
                    theme.palette.label_primary
                } else {
                    theme.palette.label_tertiary
                };
                ui.label(
                    egui::RichText::new(title)
                        .font(theme.heading_font(spec::HEADING_SMALL.size))
                        .color(ink),
                );
                if let Some(subtitle) = subtitle {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_quaternary,
                        "/",
                    ));
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        subtitle,
                    ));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(add) = actions {
                        add(ui);
                    }
                });
            });
        });

        response
    }
}

/// Whether `ui` is inside a [`ToolbarGroup`] on the same layer.
pub(crate) fn in_toolbar_group(ui: &Ui) -> bool {
    for node in ui.stack().iter() {
        if node.tags().contains(GROUP_TAG) {
            return true;
        }
        if node.is_area_ui() {
            return false;
        }
    }
    false
}

/// Related icon buttons sharing one opaque capsule. Buttons inside take the
/// capsule shape. Keep text buttons and the primary action outside groups.
pub struct ToolbarGroup<'a> {
    label: &'a str,
}

impl<'a> ToolbarGroup<'a> {
    /// `label` is the group's accessible name.
    pub fn new(label: &'a str) -> Self {
        Self { label }
    }

    /// Lay out the group's buttons in the direction of the surrounding row.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let theme = theme(ui.ctx());
        let layout = if ui.layout().prefer_right_to_left() {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        let slot = ui.painter().add(egui::Shape::Noop);
        let inset = spec::segmented::INSET;
        let height = spec::control::HEIGHT + 2.0 * inset as f32;
        let mut outer = ui.available_rect_before_wrap();
        outer = egui::Rect::from_center_size(outer.center(), Vec2::new(outer.width(), height));
        if !ui.layout().is_horizontal() {
            outer = egui::Rect::from_min_size(
                ui.available_rect_before_wrap().min,
                Vec2::new(outer.width(), height),
            );
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(outer.shrink(inset as f32))
                .layout(layout)
                .ui_stack_info(egui::UiStackInfo::default().with_tag(GROUP_TAG)),
        );
        child.spacing_mut().item_spacing.x = inset as f32;
        let inner = add(&mut child);
        let rect = child.min_rect().expand(inset as f32);
        let response = ui.allocate_rect(rect, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Group, true, self.label));

        let radius = paint::capsule(rect);
        let style = theme.elevation(Elevation::Raised);
        let mut shadow = style.near;
        shadow.color = paint::fade(shadow.color, 0.6);
        ui.painter().set(
            slot,
            egui::Shape::Vec(vec![
                shadow.as_shape(rect, radius).into(),
                egui::epaint::RectShape::new(
                    rect,
                    radius,
                    theme.palette.bg_toolbar_group,
                    Stroke::new(1.0, theme.palette.border),
                    StrokeKind::Inside,
                )
                .into(),
            ]),
        );
        egui::InnerResponse::new(inner, response)
    }
}
