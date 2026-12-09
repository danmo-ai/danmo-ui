//! Ribbon pieces shared by the Office surfaces.
//!
//! A ribbon is a row of groups: icon buttons on top, the group's name under
//! them, a hairline between groups. It mirrors the native viewer's toolbar so
//! Word, Sheet and Slides read as one application.

use egui::{CornerRadius, RichText, Sense, Ui, Vec2};

use danmo_ui_core::Theme;

use crate::{theme, IconButton};

/// One ribbon group: `add` fills the button row, `label` names it underneath.
pub fn ribbon_group(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let theme = theme(ui.ctx());
    ribbong_group_with_theme(ui, &theme, label, add);
}

fn ribbong_group_with_theme(ui: &mut Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add(ui);
        });
        ui.add_space(1.0);
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new(label)
                    .size(9.0)
                    .color(theme.palette.label_quaternary),
            );
        });
    });
    ui.add_space(6.0);
    let (divider, _) = ui.allocate_exact_size(Vec2::new(1.0, 34.0), Sense::hover());
    ui.painter()
        .rect_filled(divider, CornerRadius::ZERO, theme.palette.border_hairline);
    ui.add_space(6.0);
}

/// A ribbon toggle: an icon button that shows whether its state is on.
pub fn ribbon_toggle(ui: &mut Ui, icon: danmo_ui_core::Icon, label: &str, on: bool) -> bool {
    IconButton::new(icon, label).selected(on).show(ui).clicked()
}

/// A ribbon action, disabled without losing its place in the group.
pub fn ribbon_action(ui: &mut Ui, icon: danmo_ui_core::Icon, label: &str, enabled: bool) -> bool {
    IconButton::new(icon, label)
        .enabled(enabled)
        .show(ui)
        .clicked()
}
