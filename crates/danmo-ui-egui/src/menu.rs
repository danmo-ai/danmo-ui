//! Menu button and themed menu items.

use egui::{Response, Ui};

use danmo_ui_core::{Icon, Keybinding};

use crate::{Button, ButtonVariant, ControlSize, IconButton};

pub struct MenuButton<'a> {
    label: &'a str,
    icon: Option<Icon>,
    width: f32,
    icon_only: bool,
}

impl<'a> MenuButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            width: 220.0,
            icon_only: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draw only the icon; the label stays its accessible name and tooltip.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> Response {
        let response = if self.icon_only {
            IconButton::new(self.icon.unwrap_or(Icon::MoreHorizontal), self.label)
                .size(ControlSize::Medium)
                .show(ui)
        } else {
            let mut button = Button::new(self.label)
                .variant(ButtonVariant::Secondary)
                .size(ControlSize::Small);
            if let Some(icon) = self.icon {
                button = button.icon(icon);
            }
            button.show(ui)
        };
        egui::Popup::menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                ui.set_min_width(self.width);
                add(ui);
            });
        response
    }
}

pub fn menu_button(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) -> Response {
    MenuButton::new(label).show(ui, add)
}

/// A menu row with optional icon and shortcut. Closes the menu when clicked.
pub fn menu_item(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    shortcut: Option<Keybinding>,
    enabled: bool,
) -> Response {
    let mut button = Button::new(label)
        .variant(ButtonVariant::Ghost)
        .size(ControlSize::Small)
        .full_width()
        .enabled(enabled);
    if let Some(icon) = icon {
        button = button.icon(icon);
    }
    if let Some(shortcut) = shortcut {
        button = button.shortcut(shortcut);
    }
    let response = button.show(ui);
    if response.clicked() {
        ui.close();
    }
    response
}

pub fn menu_separator(ui: &mut Ui) {
    ui.add_space(4.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        crate::theme(ui.ctx()).palette.border_hairline,
    );
    ui.add_space(4.0);
}
