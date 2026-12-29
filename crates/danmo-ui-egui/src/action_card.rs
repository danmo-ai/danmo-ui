//! Action card: an icon, title, description and one action.

use egui::{CornerRadius, Response, Stroke, Ui};

use danmo_ui_core::{Icon, TextRole};

use crate::{rich_text, theme, Button, ButtonVariant, ControlSize};

pub struct ActionCard<'a> {
    icon: Icon,
    title: &'a str,
    description: Option<&'a str>,
    action: Option<&'a str>,
    selected: bool,
    width: Option<f32>,
}

impl<'a> ActionCard<'a> {
    pub fn new(icon: Icon, title: &'a str) -> Self {
        Self {
            icon,
            title,
            description: None,
            action: None,
            selected: false,
            width: None,
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn action(mut self, action: &'a str) -> Self {
        self.action = Some(action);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Returns the action button response when one is configured.
    pub fn show(self, ui: &mut Ui) -> Option<Response> {
        let theme = theme(ui.ctx());
        let width = self.width.unwrap_or_else(|| ui.available_width());
        ui.allocate_ui_with_layout(
            egui::Vec2::new(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let mut frame = egui::Frame::new()
                    .fill(theme.palette.bg_group)
                    .stroke(Stroke::new(
                        1.0,
                        if self.selected {
                            theme.palette.accent_border
                        } else {
                            theme.palette.border_subtle
                        },
                    ))
                    .corner_radius(CornerRadius::same(theme.radius.card))
                    .inner_margin(egui::Margin::same(16));
                if self.selected {
                    frame = frame.fill(danmo_ui_core::over(
                        theme.palette.accent_surface,
                        theme.palette.bg_group,
                    ));
                }
                frame
                    .show(ui, |ui| {
                        ui.set_width((width - 32.0).max(80.0));
                        self.icon.paint(
                            ui.painter(),
                            egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::splat(18.0)),
                            theme.palette.accent,
                        );
                        ui.add_space(24.0);
                        ui.label(rich_text(
                            &theme,
                            TextRole::Nav,
                            theme.palette.label_primary,
                            self.title,
                        ));
                        if let Some(description) = self.description {
                            ui.add_space(4.0);
                            ui.label(rich_text(
                                &theme,
                                TextRole::Caption,
                                if self.selected {
                                    theme.palette.label_secondary
                                } else {
                                    theme.palette.label_tertiary
                                },
                                description,
                            ));
                        }
                        let action = self.action.map(|action| {
                            ui.add_space(12.0);
                            Button::new(action)
                                .variant(ButtonVariant::Secondary)
                                .size(ControlSize::Small)
                                .show(ui)
                        });
                        action
                    })
                    .inner
            },
        )
        .inner
    }
}
