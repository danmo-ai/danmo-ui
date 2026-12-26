//! Menu button, context menu, grouped rows and themed menu items.
//!
//! Metrics follow the reference `MENU` look (`popover/mod.rs`):
//! 2 pt inset, 6 pt surface corners, 28 pt rows with 4 pt corners, 12 / 6
//! horizontal padding, an 8 pt gap and a 16 pt check column.

use egui::{
    Color32, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{spec, Icon, Keybinding, Theme};

use crate::{motion, paint, theme, Button, ButtonVariant, ControlSize, IconButton};

const MENU_MIN_W: f32 = 160.0;
const ROW_H: f32 = 28.0;
const PAD_L: f32 = 12.0;
const PAD_R: f32 = 6.0;
const GAP: f32 = 8.0;

fn menu_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(theme.palette.bg_base)
        .stroke(Stroke::new(1.0, theme.palette.elevation_ring))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(2))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 16,
            spread: 0,
            color: theme.palette.shadow_far,
        })
}

pub struct MenuButton<'a> {
    label: &'a str,
    icon: Option<Icon>,
    width: f32,
    icon_only: bool,
    tooltip_above: bool,
    enabled: bool,
}

impl<'a> MenuButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            width: MENU_MIN_W,
            icon_only: false,
            tooltip_above: false,
            enabled: true,
        }
    }

    /// Point the hover text above the button; see [`IconButton::tooltip_above`].
    pub fn tooltip_above(mut self) -> Self {
        self.tooltip_above = true;
        self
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

    /// Disable the trigger without changing its geometry.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> Response {
        let response = if self.icon_only {
            let mut button = IconButton::new(self.icon.unwrap_or(Icon::MoreHorizontal), self.label)
                .size(ControlSize::Medium)
                .enabled(self.enabled);
            if self.tooltip_above {
                button = button.tooltip_above();
            }
            button.show(ui)
        } else {
            let mut button = Button::new(self.label)
                .variant(ButtonVariant::Secondary)
                .size(ControlSize::Small)
                .enabled(self.enabled);
            if let Some(icon) = self.icon {
                button = button.icon(icon);
            }
            button.show(ui)
        };
        let theme = theme(ui.ctx());
        let popup_id = response.id.with("popup");
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let appear_id = popup_id.with("appear");
        if !open {
            motion::forget(ui.ctx(), appear_id);
        }
        if self.enabled && ui.is_enabled() {
            egui::Popup::menu(&response)
                .id(popup_id)
                .frame(menu_frame(&theme))
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .show(|ui| {
                    let appear = motion::appear(ui.ctx(), appear_id, theme.motion.overlay);
                    ui.set_opacity(appear);
                    ui.set_min_width(self.width);
                    add(ui);
                });
        }
        response
    }
}

pub fn menu_button(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) -> Response {
    MenuButton::new(label).show(ui, add)
}

/// A right-click context menu with the same surface and rows.
pub fn context_menu(response: &Response, add: impl FnOnce(&mut Ui)) -> Response {
    let theme = theme(&response.ctx);
    let popup_id = response.id.with("popup");
    let open = egui::Popup::is_id_open(&response.ctx, popup_id);
    let appear_id = popup_id.with("appear");
    if !open {
        motion::forget(&response.ctx, appear_id);
    }
    egui::Popup::context_menu(response)
        .id(popup_id)
        .frame(menu_frame(&theme))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            let appear = motion::appear(ui.ctx(), appear_id, theme.motion.overlay);
            ui.set_opacity(appear);
            ui.set_min_width(MENU_MIN_W);
            add(ui);
        });
    response.clone()
}

/// A menu row with optional icon, shortcut and a leading check/radio column.
pub fn menu_item(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    shortcut: Option<Keybinding>,
    enabled: bool,
) -> Response {
    menu_row(ui, label, icon, shortcut, enabled, false, None)
}

pub fn menu_item_danger(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    shortcut: Option<Keybinding>,
    enabled: bool,
) -> Response {
    menu_row(ui, label, icon, shortcut, enabled, true, None)
}

/// A checked menu row (radio/checkbox menu item).
pub fn menu_item_checked(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    shortcut: Option<Keybinding>,
    checked: bool,
    enabled: bool,
) -> Response {
    menu_row(ui, label, icon, shortcut, enabled, false, Some(checked))
}

/// A radio menu row: checked rows carry the check, unchecked rows keep no
/// check column (matching the reference `opt` rows).
pub fn menu_item_radio(
    ui: &mut Ui,
    label: &str,
    shortcut: Option<Keybinding>,
    checked: bool,
    enabled: bool,
) -> Response {
    menu_row(ui, label, None, shortcut, enabled, false, Some(checked))
}

fn menu_row(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    shortcut: Option<Keybinding>,
    enabled: bool,
    danger: bool,
    checked: Option<bool>,
) -> Response {
    let theme = theme(ui.ctx());
    let palette = theme.palette;
    let enabled = enabled && ui.is_enabled();
    let painter = ui.painter();
    let label_color = if !enabled {
        paint::dim(if danger {
            palette.danger
        } else {
            palette.label_primary
        })
    } else if danger {
        palette.danger
    } else {
        palette.label_primary
    };
    let label_galley = painter.layout_no_wrap(
        label.to_owned(),
        theme.font_id(danmo_ui_core::TextRole::Body),
        label_color,
    );
    let shortcut_text = shortcut.map(|binding| binding.current_platform());
    let shortcut_galley = shortcut_text.as_ref().map(|text| {
        painter.layout_no_wrap(
            text.clone(),
            theme.medium_font(spec::UI_MICRO.size),
            if enabled {
                palette.label_tertiary
            } else {
                paint::dim(palette.label_tertiary)
            },
        )
    });
    let icon_w = if icon.is_some() {
        spec::control::ICON + GAP
    } else {
        0.0
    };
    let shortcut_w = shortcut_galley
        .as_ref()
        .map(|g| GAP + g.size().x)
        .unwrap_or(0.0);
    let check_w = if checked == Some(true) {
        GAP + spec::control::ICON
    } else {
        0.0
    };
    let natural = PAD_L + icon_w + label_galley.size().x + shortcut_w + check_w + PAD_R;
    // Every row in one menu takes the width of the widest one, so the menu
    // shrink-wraps and the hover washes line up.
    let width_key = ui.make_persistent_id("danmo-menu-width");
    let stored = ui
        .data(|data| data.get_temp::<f32>(width_key))
        .unwrap_or(0.0);
    let width = natural.max(stored);
    ui.data_mut(|data| data.insert_temp(width_key, width));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW_H), sense);
    let painter = ui.painter();
    let radius = CornerRadius::same(4);

    let hover_t = if enabled {
        motion::hover(
            ui.ctx(),
            response.id.with("hover"),
            response.hovered(),
            theme.motion.hover,
        )
    } else {
        0.0
    };
    let press_t = if enabled {
        motion::press(
            ui.ctx(),
            response.id.with("press"),
            response.is_pointer_button_down_on(),
            theme.motion.press,
        )
    } else {
        0.0
    };
    if hover_t > 0.0 {
        painter.rect_filled(
            rect,
            radius,
            paint::fade(palette.row_active, hover_t * (1.0 - press_t)),
        );
    }
    if press_t > 0.0 {
        painter.rect_filled(
            rect,
            radius,
            paint::fade(palette.surface_inset_hover, press_t),
        );
    }
    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, palette.focus_ring),
            StrokeKind::Inside,
        );
    }

    let mut x = rect.left() + PAD_L;
    let mut right = rect.right() - PAD_R;
    if checked == Some(true) {
        right -= spec::control::ICON;
        Icon::Check.paint(
            painter,
            egui::Rect::from_center_size(
                egui::Pos2::new(right + spec::control::ICON / 2.0, rect.center().y),
                Vec2::splat(spec::control::ICON),
            ),
            if enabled {
                palette.label_primary
            } else {
                paint::dim(palette.label_primary)
            },
        );
        right -= GAP;
    }
    if let Some(galley) = &shortcut_galley {
        right -= galley.size().x;
        painter.galley(
            egui::Pos2::new(right, rect.center().y - galley.size().y / 2.0),
            galley.clone(),
            palette.label_tertiary,
        );
        right -= GAP;
    }
    let _ = right;
    if let Some(icon) = icon {
        icon.paint(
            painter,
            egui::Rect::from_center_size(
                egui::Pos2::new(x + spec::control::ICON / 2.0, rect.center().y),
                Vec2::splat(spec::control::ICON),
            ),
            if danger {
                label_color
            } else if enabled {
                palette.label_tertiary
            } else {
                paint::dim(palette.label_tertiary)
            },
        );
        x += icon_w;
    }
    painter.galley(
        egui::Pos2::new(x, rect.center().y - label_galley.size().y / 2.0),
        label_galley,
        label_color,
    );

    let mut response = response;
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    response.widget_info(|| {
        if let Some(checked) = checked {
            WidgetInfo::selected(egui::Role::Button, enabled, checked, label)
        } else {
            WidgetInfo::labeled(egui::Role::Button, enabled, label)
        }
    });
    if response.clicked() && enabled {
        ui.close();
    }
    response
}

/// A group label inside a menu: 28 pt row, 11/530, faint (group title).
pub fn menu_group_label(ui: &mut Ui, label: &str) {
    let theme = theme(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        theme.medium_font(spec::UI_MICRO.size),
        theme.palette.label_tertiary,
    );
    painter.galley(
        egui::Pos2::new(rect.left() + PAD_L, rect.center().y - galley.size().y / 2.0),
        galley,
        theme.palette.label_tertiary,
    );
}

pub fn menu_separator(ui: &mut Ui) {
    let theme = theme(ui.ctx());
    let width_key = ui.make_persistent_id("danmo-menu-width");
    let width = ui
        .data(|data| data.get_temp::<f32>(width_key))
        .unwrap_or(MENU_MIN_W)
        .max(MENU_MIN_W);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 4.0, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme.palette.border_subtle);
    ui.add_space(2.0);
}

/// Kept for callers that painted a custom row: a plain 28 pt line.
pub fn menu_hint(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let font = theme(ui.ctx()).small_font();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    ui.painter().galley(
        egui::Pos2::new(rect.left() + PAD_L, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response
}
