//! Ribbon pieces shared by the Office surfaces.
//!
//! A ribbon is a row of groups: icon buttons on top, the group's name centred
//! under them, a hairline between groups. Content rows share one height so the
//! icons of every group sit on the same line.

use egui::{Align, CornerRadius, Layout, RichText, Sense, Ui, Vec2};

use danmo_ui_core::Theme;

use crate::{theme, IconButton};

/// The height every group's button row takes.
const ROW_H: f32 = 28.0;
/// The height of the group caption under the buttons.
const CAPTION_H: f32 = 12.0;

/// One ribbon group: `add` fills the button row, `label` names it underneath.
pub fn ribbon_group(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let theme = theme(ui.ctx());
    ribbon_group_with_theme(ui, &theme, label, add);
}

fn ribbon_group_with_theme(ui: &mut Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        let content = ui
            .scope(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.set_min_height(ROW_H);
                    add(ui);
                });
            })
            .response
            .rect;
        ui.allocate_ui_with_layout(
            Vec2::new(content.width(), CAPTION_H),
            Layout::top_down(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(label)
                        .size(9.0)
                        .color(theme.palette.label_quaternary),
                );
            },
        );
    });
}

/// A hairline between groups; groups do not draw their own, so a ribbon never
/// ends with a trailing divider.
pub fn ribbon_divider(ui: &mut Ui) {
    let theme = theme(ui.ctx());
    ui.add_space(6.0);
    let (divider, _) = ui.allocate_exact_size(Vec2::new(1.0, ROW_H + CAPTION_H), Sense::hover());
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
