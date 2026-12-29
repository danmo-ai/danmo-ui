//! Ribbon pieces shared by the Office surfaces.
//!
//! A ribbon is a single row of groups: icon buttons on top, the group's name
//! centred under them, and a hairline between groups. Every group uses the
//! same metrics so Word, Sheet and Slides keep one visual rhythm.
//!
//! The row is responsive: groups are first measured in an invisible pass, the
//! leading groups that fit render inline, and any remaining groups collapse
//! into a trailing "更多" menu. Narrow panes therefore never clip actions or
//! show a horizontal scrollbar.

use egui::{Align, CornerRadius, Layout, Sense, Ui, Vec2};

use danmo_ui_core::{spec, Icon, TextRole, Theme};

use crate::{menu_group_label, menu_separator, theme, IconButton, MenuButton};

/// The height every group's button row takes.
const ROW_H: f32 = spec::control::HEIGHT;
/// The height of the group caption under the buttons.
const CAPTION_H: f32 = spec::UI_MICRO.line_height;
const GROUP_GAP: f32 = 2.0;
const DIVIDER_GAP: f32 = 6.0;
/// Width of a hairline divider including its surrounding gaps.
const DIVIDER_W: f32 = DIVIDER_GAP * 2.0 + 1.0;
/// Width reserved for the overflow trigger (icon button + leading gap).
const OVERFLOW_W: f32 = 34.0;

/// Which rendering pass the ribbon is currently in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Invisible pass that records each group's natural width.
    Measure,
    /// The real, interactive row (leading groups only).
    Visible,
    /// The overflow menu popup (trailing groups only).
    Overflow,
}

#[derive(Clone, Copy)]
struct Item {
    /// `false` for a divider, `true` for a group.
    group: bool,
    width: f32,
}

#[derive(Clone)]
struct RibbonState {
    pass: Pass,
    /// Groups rendered inline before the overflow trigger.
    fit: usize,
    /// Measured items from the last measure pass.
    items: Vec<Item>,
    /// Groups consumed so far in the current pass.
    groups: usize,
}

impl Default for RibbonState {
    fn default() -> Self {
        Self {
            pass: Pass::Measure,
            fit: usize::MAX,
            items: Vec::new(),
            groups: 0,
        }
    }
}

fn state_id() -> egui::Id {
    egui::Id::unique("danmo-office-ribbon-state")
}

fn with_state<R>(ui: &Ui, f: impl FnOnce(&mut RibbonState) -> R) -> R {
    ui.data_mut(|data| {
        let state = data.get_temp_mut_or_insert_with(state_id(), RibbonState::default);
        f(state)
    })
}

/// Shared Office ribbon chrome.
///
/// `add` is invoked once per pass (measure, visible and, when needed, the
/// overflow menu), so it must be `FnMut`; it should only mutate document state
/// in response to clicks, which never fire in the invisible measure pass.
pub fn ribbon_bar(ui: &mut Ui, mut add: impl FnMut(&mut Ui)) {
    egui::Frame::new()
        .fill(egui::Color32::TRANSPARENT)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let budget = ui.available_width();

            // 1) Invisible measure pass: record each group's natural width.
            with_state(ui, |s| {
                s.pass = Pass::Measure;
                s.groups = 0;
                s.items.clear();
            });
            {
                let rect = egui::Rect::from_min_size(
                    ui.cursor().min,
                    Vec2::new(budget, ROW_H + GROUP_GAP + CAPTION_H),
                );
                let mut measure = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("office-ribbon-measure")
                        .max_rect(rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                measure.set_invisible();
                measure.spacing_mut().item_spacing.x = 0.0;
                add(&mut measure);
            }

            // 2) Decide how many leading groups fit alongside the overflow trigger.
            let (fit, overflow) = with_state(ui, |s| {
                let total: f32 = s.items.iter().map(|item| item.width).sum();
                let groups = s.items.iter().filter(|item| item.group).count();
                if total <= budget {
                    return (groups, false);
                }
                let mut used = 0.0;
                let mut fit = 0;
                for item in &s.items {
                    if fit > 0 && used + item.width + OVERFLOW_W > budget {
                        break;
                    }
                    used += item.width;
                    if item.group {
                        fit += 1;
                    }
                }
                (fit.max(1), true)
            });
            with_state(ui, |s| {
                s.fit = fit;
                s.pass = Pass::Visible;
                s.groups = 0;
            });

            // 3) Visible pass, then the overflow trigger when groups were dropped.
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                add(ui);
                if overflow {
                    ui.add_space(DIVIDER_GAP);
                    MenuButton::new("更多")
                        .icon(Icon::MoreHorizontal)
                        .icon_only(true)
                        .show(ui, |ui| {
                            with_state(ui, |s| {
                                s.pass = Pass::Overflow;
                                s.groups = 0;
                            });
                            add(ui);
                        });
                }
            });
        });
}

/// One ribbon group: `add` fills the button row, `label` names it underneath.
pub fn ribbon_group(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let theme = theme(ui.ctx());
    let (pass, ordinal, fit) = with_state(ui, |s| {
        let ordinal = s.groups;
        s.groups += 1;
        (s.pass, ordinal, s.fit)
    });
    match pass {
        Pass::Measure => {
            let width = paint_group(ui, &theme, label, add);
            with_state(ui, |s| s.items.push(Item { group: true, width }));
        }
        Pass::Visible => {
            if ordinal < fit {
                paint_group(ui, &theme, label, add);
            }
        }
        Pass::Overflow => {
            if ordinal >= fit {
                menu_group_label(ui, label);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GROUP_GAP;
                    add(ui);
                });
                ui.add_space(2.0);
            }
        }
    }
}

/// Render one group's button row + caption, returning its natural width.
fn paint_group(ui: &mut Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut Ui)) -> f32 {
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

    // Advance by a fixed height so groups keep one baseline regardless of the
    // height their contents report.
    ui.allocate_rect(
        egui::Rect::from_min_size(start, Vec2::new(width, ROW_H + GROUP_GAP + CAPTION_H)),
        Sense::hover(),
    );
    width
}

/// A hairline between groups; groups do not draw their own, so a ribbon never
/// ends with a trailing divider.
pub fn ribbon_divider(ui: &mut Ui) {
    let theme = theme(ui.ctx());
    let (pass, groups, fit) = with_state(ui, |s| (s.pass, s.groups, s.fit));
    match pass {
        Pass::Measure => {
            paint_divider(ui, &theme);
            with_state(ui, |s| {
                s.items.push(Item {
                    group: false,
                    width: DIVIDER_W,
                })
            });
        }
        Pass::Visible => {
            // Only between two inline groups; never right before the overflow trigger.
            if groups > 0 && groups < fit {
                paint_divider(ui, &theme);
            }
        }
        Pass::Overflow => {
            if groups > fit {
                menu_separator(ui);
            }
        }
    }
}

fn paint_divider(ui: &mut Ui, theme: &Theme) {
    ui.add_space(DIVIDER_GAP);
    let (divider, _) = ui.allocate_exact_size(
        Vec2::new(1.0, ROW_H + GROUP_GAP + CAPTION_H),
        Sense::hover(),
    );
    ui.painter().rect_filled(
        divider.shrink2(Vec2::new(0.0, 4.0)),
        CornerRadius::ZERO,
        theme.palette.separator,
    );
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
    // A toggled format keeps a filled backing so state is not colour alone.
    IconButton::new(icon, label)
        .variant(if on {
            crate::ButtonVariant::Secondary
        } else {
            crate::ButtonVariant::Ghost
        })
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
