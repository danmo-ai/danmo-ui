//! Two-column preference rows with dirty tracking.

use egui::{Response, Ui};

use danmo_ui_core::{TextRole, Theme};
use danmo_ui_egui::{rich_text, ThemeExt};

#[derive(Clone, Debug, Default)]
pub struct PrefFormState {
    pub dirty: bool,
}

pub struct PrefForm<'a> {
    state: &'a mut PrefFormState,
}

impl<'a> PrefForm<'a> {
    pub fn new(state: &'a mut PrefFormState) -> Self {
        Self { state }
    }

    /// Render the form. Returns `true` when any child control changed.
    pub fn show(self, ui: &mut Ui, content: impl FnOnce(&mut PrefSection<'_, '_>)) -> bool {
        let theme = ui.danmo_theme();
        let mut section = PrefSection {
            ui,
            theme,
            state: self.state,
            first: true,
        };
        content(&mut section);
        self.state.dirty
    }
}

pub struct PrefSection<'u, 'a> {
    ui: &'u mut Ui,
    theme: Theme,
    state: &'a mut PrefFormState,
    first: bool,
}

impl<'u, 'a> PrefSection<'u, 'a> {
    fn spacing(&mut self) {
        if self.first {
            self.first = false;
        } else {
            self.ui.add_space(10.0);
            let width = self.ui.available_width();
            let (rect, _) = self
                .ui
                .allocate_exact_size(egui::Vec2::new(width, 1.0), egui::Sense::hover());
            self.ui.painter().rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                self.theme.palette.border_hairline,
            );
            self.ui.add_space(10.0);
        }
    }

    /// A generic row with a title, optional description and a custom control.
    pub fn row(
        &mut self,
        title: &str,
        description: Option<&str>,
        add: impl FnOnce(&mut Ui) -> Response,
    ) -> &mut Self {
        self.spacing();
        let theme = self.theme;
        let label_width = (self.ui.available_width() * 0.42).clamp(140.0, 300.0);
        let response = self.ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::Vec2::new(label_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Nav,
                        theme.palette.label_primary,
                        title,
                    ));
                    if let Some(description) = description {
                        ui.add_space(2.0);
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_tertiary,
                            description,
                        ));
                    }
                },
            );
            ui.add_space(16.0);
            ui.allocate_ui_with_layout(
                egui::Vec2::new(ui.available_width(), 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| add(ui),
            )
            .inner
        });
        if response.inner.changed() {
            self.state.dirty = true;
        }
        self
    }

    pub fn text(
        &mut self,
        title: &str,
        description: Option<&str>,
        value: &mut String,
    ) -> &mut Self {
        self.row(title, description, |ui| {
            danmo_ui_egui::TextInput::new(value)
                .width(ui.available_width())
                .accessible_name(title)
                .show(ui)
        })
    }

    pub fn toggle(
        &mut self,
        title: &str,
        description: Option<&str>,
        value: &mut bool,
    ) -> &mut Self {
        self.row(title, description, |ui| {
            danmo_ui_egui::Switch::new(value, "").show(ui)
        })
    }

    pub fn checkbox(
        &mut self,
        title: &str,
        description: Option<&str>,
        value: &mut bool,
    ) -> &mut Self {
        self.row(title, description, |ui| {
            danmo_ui_egui::Checkbox::new(value, "启用").show(ui)
        })
    }
}

/// Standalone preference row helper for callers that don't need a full form.
pub fn pref_row(
    ui: &mut Ui,
    title: &str,
    description: Option<&str>,
    add: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let theme = ui.danmo_theme();
    ui.horizontal_top(|ui| {
        let label_width = (ui.available_width() * 0.42).clamp(140.0, 300.0);
        ui.allocate_ui_with_layout(
            egui::Vec2::new(label_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.label(rich_text(
                    &theme,
                    TextRole::Nav,
                    theme.palette.label_primary,
                    title,
                ));
                if let Some(description) = description {
                    ui.add_space(2.0);
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        description,
                    ));
                }
            },
        );
        ui.add_space(16.0);
        ui.allocate_ui_with_layout(
            egui::Vec2::new(ui.available_width(), 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| add(ui),
        )
        .inner
    })
    .inner
}

/// A titled surface grouping preference rows.
pub struct PrefPane<'a> {
    title: &'a str,
    description: Option<&'a str>,
}

impl<'a> PrefPane<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            description: None,
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let theme = ui.danmo_theme();
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(egui::CornerRadius::same(theme.radius.card))
            .inner_margin(egui::Margin::symmetric(16, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(rich_text(
                    &theme,
                    TextRole::Nav,
                    theme.palette.label_primary,
                    self.title,
                ));
                if let Some(description) = self.description {
                    ui.add_space(2.0);
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        description,
                    ));
                }
                ui.add_space(10.0);
                add(ui)
            })
            .inner
    }
}
