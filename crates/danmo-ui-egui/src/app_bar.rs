//! Top application bar: leading slot, title, subtitle and trailing actions.

use egui::{Align, Layout, Response, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::TextRole;

use crate::{rich_text, theme};

/// Default bar height, aligned with the gallery and web demo chrome.
pub const APP_BAR_HEIGHT: f32 = 52.0;

const HORIZONTAL_PADDING: f32 = 14.0;

/// A lazily built slot for leading or trailing controls.
type Slot<'a> = Option<Box<dyn FnOnce(&mut Ui) + 'a>>;

/// A full-width application bar.
///
/// The bar paints the page background and a hairline separator; it is designed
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
                Stroke::new(1.0, theme.palette.border_hairline),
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
                    ui.add_space(10.0);
                }
                ui.label(
                    rich_text(&theme, TextRole::Nav, theme.palette.label_primary, title).strong(),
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
