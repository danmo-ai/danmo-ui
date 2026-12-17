use egui::{Sense, Ui, Vec2};

use danmo_ui_core::{spec, Icon};

use crate::theme;

/// A v2 form field: a 13/530 label, the control, and an 11/440 hint or
/// error line, 8 pt apart (`field-v2.css`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Field<'a> {
    label: Option<&'a str>,
    hint: Option<&'a str>,
    error: Option<&'a str>,
    info: Option<&'a str>,
    required: bool,
}

impl<'a> Field<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// A helper line shown when there is no error.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Replaces the hint and marks the control invalid.
    pub fn error(mut self, error: &'a str) -> Self {
        self.error = Some(error);
        self
    }

    /// An info glyph after the label, with a tooltip.
    pub fn info(mut self, info: &'a str) -> Self {
        self.info = Some(info);
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
        let theme = theme(ui.ctx());
        field_chrome(
            ui,
            &theme,
            self.label,
            self.hint,
            self.error,
            self.info,
            self.required,
            content,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn field_chrome<R>(
    ui: &mut Ui,
    theme: &danmo_ui_core::Theme,
    label: Option<&str>,
    hint: Option<&str>,
    error: Option<&str>,
    info: Option<&str>,
    required: bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    if label.is_none() && hint.is_none() && error.is_none() && info.is_none() && !required {
        return content(ui);
    }
    let mut out = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if label.is_some() || info.is_some() || required {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(label) = label {
                    ui.label(
                        egui::RichText::new(label)
                            .font(theme.medium_font(spec::UI.size))
                            .color(theme.palette.label_primary),
                    );
                }
                if required {
                    ui.label(
                        egui::RichText::new("*")
                            .font(theme.medium_font(spec::UI.size))
                            .color(theme.palette.danger),
                    );
                }
                if let Some(info) = info {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    Icon::Info.paint(ui.painter(), rect.shrink(2.0), theme.palette.label_tertiary);
                    crate::tooltip::Tooltip::new(info).show(&response);
                }
            });
            ui.add_space(8.0);
        }
        out = Some(content(ui));
        if let Some(error) = error {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(error)
                    .font(theme.small_font())
                    .color(theme.palette.danger),
            );
        } else if let Some(hint) = hint {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(hint)
                    .font(theme.small_font())
                    .color(theme.palette.label_secondary),
            );
        }
    });
    out.expect("field content")
}
