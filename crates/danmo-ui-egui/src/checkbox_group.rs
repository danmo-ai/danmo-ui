//! Checkbox group.

use egui::Ui;

use danmo_ui_core::TextRole;

use crate::{rich_text, theme, Checkbox};

pub struct CheckboxGroup<'a> {
    id_salt: &'a str,
    values: &'a mut [bool],
    labels: &'a [&'a str],
    horizontal: bool,
    label: Option<&'a str>,
    enabled: bool,
}

impl<'a> CheckboxGroup<'a> {
    pub fn new(id_salt: &'a str, values: &'a mut [bool], labels: &'a [&'a str]) -> Self {
        Self {
            id_salt,
            values,
            labels,
            horizontal: false,
            label: None,
            enabled: true,
        }
    }

    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Returns true when any checkbox changed.
    pub fn show(self, ui: &mut Ui) -> bool {
        let theme = theme(ui.ctx());
        if let Some(label) = self.label {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                label,
            ));
            ui.add_space(4.0);
        }
        let mut changed = false;
        let id_salt = self.id_salt;
        let mut draw = |ui: &mut Ui| {
            for (index, value) in self.values.iter_mut().enumerate() {
                let Some(label) = self.labels.get(index) else {
                    continue;
                };
                let response = ui
                    .push_id((id_salt, index), |ui| {
                        Checkbox::new(value, label).enabled(self.enabled).show(ui)
                    })
                    .inner;
                changed |= response.changed();
                if self.horizontal {
                    ui.add_space(12.0);
                }
            }
        };
        if self.horizontal {
            ui.horizontal(|ui| draw(ui));
        } else {
            ui.vertical(|ui| draw(ui));
        }
        changed
    }
}
