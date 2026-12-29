//! Two-column preference rows with dirty tracking.

use egui::{Response, Ui};

use danmo_ui_core::{spec, TextRole, Theme};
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
            self.ui.add_space(2.0);
            let width = self.ui.available_width();
            let (rect, _) = self
                .ui
                .allocate_exact_size(egui::Vec2::new(width, 1.0), egui::Sense::hover());
            self.ui.painter().rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                self.theme.palette.border_hairline,
            );
            self.ui.add_space(2.0);
        }
    }

    /// A generic row with a title, optional description and a custom control.
    pub fn row(
        &mut self,
        title: &str,
        description: Option<&str>,
        add: impl FnOnce(&mut Ui) -> Response,
    ) -> &mut Self {
        self.row_aligned(title, description, false, add)
    }

    fn row_aligned(
        &mut self,
        title: &str,
        description: Option<&str>,
        trailing: bool,
        add: impl FnOnce(&mut Ui) -> Response,
    ) -> &mut Self {
        self.spacing();
        let response = pref_row_impl(self.ui, &self.theme, title, description, trailing, add);
        if response.changed() {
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
        self.row_aligned(title, description, true, |ui| {
            danmo_ui_egui::Switch::new(value, "")
                .accessible_name(title)
                .show(ui)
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
    pref_row_impl(ui, &theme, title, description, false, add)
}

fn pref_label(ui: &mut Ui, theme: &Theme, title: &str, description: Option<&str>) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(rich_text(
        theme,
        TextRole::Body,
        theme.palette.label_primary,
        title,
    ));
    if let Some(description) = description {
        ui.label(
            egui::RichText::new(description)
                .font(theme.small_font())
                .color(theme.palette.label_tertiary),
        );
    }
}

fn pref_row_impl(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    description: Option<&str>,
    trailing: bool,
    add: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let available = ui.available_width();
    let top_down = egui::Layout::top_down(egui::Align::Min);
    // Stack label over control when two columns no longer fit.
    if !trailing && available < 360.0 {
        return ui
            .vertical(|ui| {
                pref_label(ui, theme, title, description);
                add(ui)
            })
            .inner;
    }
    let label_width = if trailing {
        (available - spec::choice::SWITCH_WIDTH - 32.0).max(80.0)
    } else {
        (available * 0.42).clamp(140.0, 300.0)
    };
    ui.horizontal(|ui| {
        ui.set_min_height(spec::control::HEIGHT);
        ui.allocate_ui_with_layout(egui::Vec2::new(label_width, 0.0), top_down, |ui| {
            ui.set_width(label_width);
            pref_label(ui, theme, title, description);
        });
        if trailing {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
                .inner
        } else {
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(egui::Vec2::new(ui.available_width(), 0.0), top_down, add)
                .inner
        }
    })
    .inner
}

/// A grouped form section: the title sits above the grouped surface.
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
            .inner_margin(egui::Margin::symmetric(4, 0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    egui::RichText::new(self.title)
                        .font(theme.heading_font(spec::HEADING_SMALL.size))
                        .color(theme.palette.label_primary),
                );
                if let Some(description) = self.description {
                    ui.label(
                        egui::RichText::new(description)
                            .font(theme.small_font())
                            .color(theme.palette.label_tertiary),
                    );
                }
            });
        egui::Frame::new()
            .fill(theme.palette.bg_group)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(egui::CornerRadius::same(theme.radius.card))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
    }
}
