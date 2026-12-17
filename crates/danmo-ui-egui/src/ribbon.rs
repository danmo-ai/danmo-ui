//! Ribbon pieces shared by the Office surfaces.
//!
//! A ribbon is a horizontally scrollable row of groups: icon buttons on top,
//! the group's name centred under them, and a hairline between groups. Every
//! group uses the same metrics so Word, Sheet and Slides keep one visual rhythm.

use egui::{Align, CornerRadius, Layout, Sense, Ui, Vec2};

use danmo_ui_core::{spec, TextRole, Theme};

use crate::{theme, IconButton, MenuButton};

/// The height every group's button row takes.
const ROW_H: f32 = spec::control::HEIGHT;
/// The height of the group caption under the buttons.
const CAPTION_H: f32 = spec::UI_MICRO.line_height;
const GROUP_GAP: f32 = 2.0;
const DIVIDER_GAP: f32 = 6.0;

/// Shared Office ribbon chrome.
///
/// The complete set of editing actions remains available in narrow panes:
/// instead of clipping trailing groups, the ribbon scrolls horizontally and
/// shows the standard floating scrollbar when needed.
pub fn ribbon_bar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let theme = theme(ui.ctx());
    egui::Frame::new()
        .fill(theme.palette.bg_base)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(ui.scope_id().with("office-ribbon-scroll"))
                .max_height(ROW_H + GROUP_GAP + CAPTION_H)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        add(ui);
                    });
                });
        });
}

/// One ribbon group: `add` fills the button row, `label` names it underneath.
pub fn ribbon_group(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let theme = theme(ui.ctx());
    ribbon_group_with_theme(ui, &theme, label, add);
}

fn ribbon_group_with_theme(ui: &mut Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut Ui)) {
    let start = ui.cursor().min;
    let content_rect = egui::Rect::from_min_size(start, Vec2::new(ui.available_width(), ROW_H));
    let mut content = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    content.spacing_mut().item_spacing.x = GROUP_GAP;
    add(&mut content);

    let caption = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme.font_id(TextRole::Caption),
        theme.palette.label_tertiary,
    );
    let width = content.min_rect().width().max(caption.size().x);
    let caption_rect = egui::Rect::from_min_size(
        egui::Pos2::new(start.x, start.y + ROW_H + GROUP_GAP),
        Vec2::new(width, CAPTION_H),
    );
    let mut caption_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(caption_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    caption_ui.label(
        egui::RichText::new(label)
            .font(theme.font_id(TextRole::Caption))
            .color(theme.palette.label_tertiary),
    );

    // Advance by a fixed height. Using the content UI's available height here
    // feeds the ScrollArea's height back into the next frame and makes groups
    // drift downwards.
    ui.allocate_rect(
        egui::Rect::from_min_size(start, Vec2::new(width, ROW_H + GROUP_GAP + CAPTION_H)),
        Sense::hover(),
    );
}

/// A hairline between groups; groups do not draw their own, so a ribbon never
/// ends with a trailing divider.
pub fn ribbon_divider(ui: &mut Ui) {
    let theme = theme(ui.ctx());
    ui.add_space(DIVIDER_GAP);
    let (divider, _) = ui.allocate_exact_size(
        Vec2::new(1.0, ROW_H + GROUP_GAP + CAPTION_H),
        Sense::hover(),
    );
    ui.painter()
        .rect_filled(divider, CornerRadius::ZERO, theme.palette.border_hairline);
    ui.add_space(DIVIDER_GAP);
}

/// An icon-only menu trigger with the same geometry and tooltip behaviour as
/// every other ribbon action.
pub fn ribbon_menu(label: &str, icon: danmo_ui_core::Icon) -> MenuButton<'_> {
    MenuButton::new(label).icon(icon).icon_only(true)
}

/// A ribbon toggle: an icon button that shows whether its state is on.
pub fn ribbon_toggle(ui: &mut Ui, icon: danmo_ui_core::Icon, label: &str, on: bool) -> bool {
    ribbon_toggle_enabled(ui, icon, label, on, true)
}

/// A ribbon toggle with an explicit disabled state.
pub fn ribbon_toggle_enabled(
    ui: &mut Ui,
    icon: danmo_ui_core::Icon,
    label: &str,
    on: bool,
    enabled: bool,
) -> bool {
    IconButton::new(icon, label)
        .selected(on)
        .enabled(enabled)
        .show(ui)
        .clicked()
}

/// A ribbon action, disabled without losing its place in the group.
pub fn ribbon_action(ui: &mut Ui, icon: danmo_ui_core::Icon, label: &str, enabled: bool) -> bool {
    IconButton::new(icon, label)
        .enabled(enabled)
        .show(ui)
        .clicked()
}
