//! Menu button, context menu, grouped rows and themed menu items.
//!
//! Metrics come from `spec::menu`. The popup surface is shared with `Select`.

use egui::{
    Color32, CornerRadius, CursorIcon, Id, Key, Modifiers, Rect, Response, Sense, Ui, Vec2,
    WidgetInfo,
};

use danmo_ui_core::{spec, Elevation, Icon, Keybinding, Theme};

use crate::{motion, paint, theme, Button, ButtonVariant, ControlSize, IconButton};

const MENU_MIN_W: f32 = spec::menu::MIN_WIDTH;
const ROW_H: f32 = spec::menu::ROW_HEIGHT;
const PAD: f32 = spec::menu::PAD_X;
const GAP: f32 = spec::menu::GAP;
const COLUMN: f32 = spec::control::ICON + GAP;

/// Leading columns shared by the rows of one menu.
#[derive(Clone, Default)]
struct Columns {
    pass: u64,
    group: usize,
    last_bottom: Option<f32>,
    /// Any checkable row in the menu.
    check: bool,
    /// Per group: whether any row has an icon.
    icons: Vec<bool>,
    /// Enabled rows that can take keyboard focus.
    items: Vec<Id>,
    /// Row under the pointer this pass.
    hovered: Option<Id>,
    /// What the previous pass found.
    seen_check: bool,
    seen_icons: Vec<bool>,
    seen_hovered: Option<Id>,
}

fn menu_scope_key() -> Id {
    Id::unique("danmo-active-menu")
}

fn with_columns<R>(ui: &Ui, f: impl FnOnce(&mut Columns) -> R) -> R {
    // Rows inside a ScrollArea or other child Ui still belong to the open menu.
    let key = ui
        .ctx()
        .data(|data| data.get_temp::<Id>(menu_scope_key()))
        .unwrap_or_else(|| ui.make_persistent_id("danmo-menu-columns"));
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|data| {
        let columns = data.get_temp_mut_or_default::<Columns>(key);
        if columns.pass != pass {
            columns.pass = pass;
            columns.group = 0;
            columns.last_bottom = None;
            columns.seen_check = std::mem::take(&mut columns.check);
            columns.seen_icons = std::mem::take(&mut columns.icons);
            columns.seen_hovered = columns.hovered.take();
            columns.items.clear();
        }
        f(columns)
    })
}

/// Allocate a menu row flush with the previous one.
fn allocate_row(ui: &mut Ui, size: Vec2, sense: Sense) -> (Rect, Response) {
    let spacing = ui.spacing().item_spacing.y;
    let top = ui.cursor().top();
    let flush = ui.layout().is_vertical()
        && with_columns(ui, |c| c.last_bottom)
            .is_some_and(|bottom| (top - bottom - spacing).abs() < 0.5);
    if flush && spacing > 0.0 {
        ui.add_space(-spacing);
    }
    let (rect, response) = ui.allocate_exact_size(size, sense);
    with_columns(ui, |c| c.last_bottom = Some(rect.bottom()));
    (rect, response)
}

fn next_group(ui: &Ui) {
    with_columns(ui, |c| {
        if c.icons.len() > c.group {
            c.group += 1;
        }
    });
}

/// Reserve `(check, icon)` columns for a row.
fn reserve_columns(ui: &Ui, check: bool, icon: bool) -> (bool, bool) {
    let (columns, grew) = with_columns(ui, |c| {
        let group = c.group;
        if c.icons.len() <= group {
            c.icons.resize(group + 1, false);
        }
        let seen_icon = c.seen_icons.get(group).copied().unwrap_or(false);
        let grew = (check && !c.seen_check) || (icon && !seen_icon);
        c.check |= check;
        c.icons[group] |= icon;
        ((c.check || c.seen_check, c.icons[group] || seen_icon), grew)
    });
    if grew {
        ui.ctx().request_discard("danmo menu columns");
    }
    columns
}

/// Ink for a popup row.
pub(crate) struct RowInk {
    pub label: Color32,
    pub muted: Color32,
}

/// Paint the highlight of a menu or select row and return its ink. Pointer
/// hover and keyboard focus share one solid accent highlight.
pub(crate) fn popup_row(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    theme: &Theme,
    enabled: bool,
    danger: bool,
    highlighted: bool,
) -> RowInk {
    let p = &theme.palette;
    if !enabled {
        return RowInk {
            label: paint::dim(p.label_primary),
            muted: paint::dim(p.label_tertiary),
        };
    }
    let radius = CornerRadius::same(spec::menu::ROW_RADIUS);
    if highlighted {
        let pressed = response.is_pointer_button_down_on();
        let (fill, ink) = if danger {
            (p.danger, p.ink_on(p.danger))
        } else {
            (p.accent_fill, p.label_on_accent)
        };
        let fill = if pressed && !danger {
            danmo_ui_core::over(p.overlay_contrast_pressed, fill)
        } else {
            fill
        };
        ui.painter().rect_filled(rect, radius, fill);
        return RowInk {
            label: ink,
            muted: ink,
        };
    }
    RowInk {
        label: if danger { p.danger } else { p.label_primary },
        muted: if danger { p.danger } else { p.label_tertiary },
    }
}

/// Paint the check mark in a row's leading column.
pub(crate) fn popup_check(ui: &Ui, rect: Rect, x: f32, color: Color32) {
    Icon::Check.paint(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(x + spec::control::ICON / 2.0, rect.center().y),
            Vec2::splat(spec::control::ICON),
        ),
        color,
    );
}

/// Show popup content inside the shared elevated surface.
pub(crate) fn popup_body<R>(
    ui: &mut Ui,
    theme: &Theme,
    appear_id: Id,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let appear = motion::appear(ui.ctx(), appear_id, theme.motion.overlay);
    ui.set_opacity(appear);
    paint::show_elevated(
        ui,
        paint::popup_frame(theme),
        theme,
        Elevation::Floating,
        1.0,
        add,
    )
    .inner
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
        let response = response;
        if self.enabled && ui.is_enabled() {
            egui::Popup::menu(&response)
                .id(popup_id)
                .frame(egui::Frame::NONE)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .show(|ui| {
                    popup_body(ui, &theme, appear_id, |ui| {
                        ui.set_min_width(self.width);
                        with_menu_scope(ui, popup_id, |ui| {
                            add(ui);
                            finish_menu_keyboard(ui, popup_id);
                        });
                    });
                });
        }
        let still_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        if open && !still_open {
            ui.ctx()
                .data_mut(|data| data.remove::<bool>(popup_id.with("kbd-open")));
            response.request_focus();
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
        .frame(egui::Frame::NONE)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            popup_body(ui, &theme, appear_id, |ui| {
                ui.set_min_width(MENU_MIN_W);
                with_menu_scope(ui, popup_id, |ui| {
                    add(ui);
                    finish_menu_keyboard(ui, popup_id);
                });
            });
        });
    let response = response.clone();
    let still_open = egui::Popup::is_id_open(&response.ctx, popup_id);
    if open && !still_open {
        response
            .ctx
            .data_mut(|data| data.remove::<bool>(popup_id.with("kbd-open")));
        response.request_focus();
    }
    response
}

fn with_menu_scope(ui: &mut Ui, menu_id: Id, add: impl FnOnce(&mut Ui)) {
    let key = menu_scope_key();
    let previous = ui.ctx().data(|data| data.get_temp::<Id>(key));
    ui.ctx().data_mut(|data| data.insert_temp(key, menu_id));
    add(ui);
    ui.ctx().data_mut(|data| match previous {
        Some(previous) => {
            data.insert_temp(key, previous);
        }
        None => {
            data.remove::<Id>(key);
        }
    });
}

/// Move keyboard focus inside an open menu. Select owns its own list keys.
fn finish_menu_keyboard(ui: &mut Ui, menu_id: Id) {
    let items = with_columns(ui, |columns| columns.items.clone());
    if items.is_empty() {
        return;
    }
    let open_key = menu_id.with("kbd-open");
    let just_opened = !ui
        .data(|data| data.get_temp::<bool>(open_key))
        .unwrap_or(false);
    ui.data_mut(|data| data.insert_temp(open_key, true));

    let jump = ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::Home) {
            Some(0)
        } else if input.consume_key(Modifiers::NONE, Key::End) {
            Some(items.len() - 1)
        } else {
            None
        }
    });
    if let Some(index) = jump {
        ui.memory_mut(|memory| memory.request_focus(items[index]));
        return;
    }
    if just_opened {
        ui.memory_mut(|memory| memory.request_focus(items[0]));
    }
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

/// A radio menu row. Every row of the menu reserves the leading check column.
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
    let enabled = enabled && ui.is_enabled();
    let (check_column, icon_column) = reserve_columns(ui, checked.is_some(), icon.is_some());
    let painter = ui.painter();
    let label_galley = painter.layout_no_wrap(
        label.to_owned(),
        theme.font_id(danmo_ui_core::TextRole::Body),
        Color32::PLACEHOLDER,
    );
    let shortcut_text = shortcut.map(|binding| binding.current_platform());
    let shortcut_galley = shortcut_text.as_ref().map(|text| {
        painter.layout_no_wrap(
            text.clone(),
            theme.medium_font(spec::UI_MICRO.size),
            Color32::PLACEHOLDER,
        )
    });
    let icon_w = if icon_column { COLUMN } else { 0.0 };
    let check_w = if check_column { COLUMN } else { 0.0 };
    let shortcut_w = shortcut_galley
        .as_ref()
        .map(|g| GAP * 2.0 + g.size().x)
        .unwrap_or(0.0);
    let natural = PAD * 2.0 + icon_w + label_galley.size().x + shortcut_w + check_w;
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
    let (rect, response) = allocate_row(ui, Vec2::new(width, ROW_H), sense);
    if enabled {
        with_columns(ui, |columns| columns.items.push(response.id));
    }
    if response.hovered() {
        with_columns(ui, |columns| columns.hovered = Some(response.id));
    }
    // One highlight at a time: the pointer wins over keyboard focus.
    let hovered = with_columns(ui, |columns| columns.seen_hovered);
    let highlighted = match hovered {
        Some(id) => response.id == id,
        None => response.has_focus(),
    };
    let ink = popup_row(ui, rect, &response, &theme, enabled, danger, highlighted);
    let painter = ui.painter();

    let mut x = rect.left() + PAD;
    if checked == Some(true) {
        popup_check(ui, rect, x, ink.label);
    }
    x += check_w;
    if let Some(icon) = icon {
        icon.paint(
            painter,
            Rect::from_center_size(
                egui::pos2(x + spec::control::ICON / 2.0, rect.center().y),
                Vec2::splat(spec::control::ICON),
            ),
            ink.muted,
        );
    }
    x += icon_w;
    if let Some(galley) = shortcut_galley {
        painter.galley(
            egui::pos2(
                rect.right() - PAD - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            ink.muted,
        );
    }
    painter.galley(
        egui::pos2(x, rect.center().y - label_galley.size().y / 2.0),
        label_galley,
        ink.label,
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
    next_group(ui);
    let (rect, _) = allocate_row(ui, Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        theme.medium_font(spec::UI_MICRO.size),
        theme.palette.label_tertiary,
    );
    painter.galley(
        egui::Pos2::new(rect.left() + PAD, rect.center().y - galley.size().y / 2.0),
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
    next_group(ui);
    let (rect, _) = allocate_row(ui, Vec2::new(width, 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(PAD),
        rect.center().y,
        egui::Stroke::new(1.0, theme.palette.separator),
    );
}

/// Kept for callers that painted a custom row: a plain 28 pt line.
pub fn menu_hint(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let font = theme(ui.ctx()).small_font();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    ui.painter().galley(
        egui::Pos2::new(rect.left() + PAD, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response
}
