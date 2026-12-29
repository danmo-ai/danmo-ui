//! An indented tree with persistent expansion state.

use std::collections::HashSet;

use egui::{CornerRadius, CursorIcon, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

#[derive(Clone, Debug)]
pub struct TreeItem {
    pub id: String,
    pub label: String,
    pub icon: Option<Icon>,
    pub badge: Option<String>,
    pub children: Vec<TreeItem>,
    pub enabled: bool,
}

impl Default for TreeItem {
    fn default() -> Self {
        Self::new("", "")
    }
}

impl TreeItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            children: Vec::new(),
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: impl ToString) -> Self {
        self.badge = Some(badge.to_string());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn child(mut self, child: TreeItem) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children.extend(children);
        self
    }
}

/// Expansion state for [`TreeItem`]s.
#[derive(Clone, Debug)]
pub struct TreeState {
    expanded: HashSet<String>,
    pub row_height: f32,
    pub indent: f32,
}

impl Default for TreeState {
    fn default() -> Self {
        Self {
            expanded: HashSet::new(),
            row_height: danmo_ui_core::spec::row::HEIGHT,
            indent: 21.5,
        }
    }
}

impl TreeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn expand(&mut self, id: impl Into<String>) -> &mut Self {
        self.expanded.insert(id.into());
        self
    }

    pub fn expand_all(&mut self, items: &[TreeItem]) -> &mut Self {
        for item in items {
            if !item.children.is_empty() {
                self.expanded.insert(item.id.clone());
                self.expand_all(&item.children);
            }
        }
        self
    }

    pub fn collapse_all(&mut self) -> &mut Self {
        self.expanded.clear();
        self
    }

    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    /// Show the tree. Returns the id that was just selected, if any.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        items: &[TreeItem],
        selected: &mut Option<String>,
    ) -> Option<String> {
        let mut clicked = None;
        for item in items {
            self.draw(ui, item, 0, selected, &mut clicked);
        }
        clicked
    }

    /// Show only the rows in the viewport. Use this for large trees; the
    /// expansion state and row height match [`TreeState::show`].
    pub fn show_virtual(
        &mut self,
        ui: &mut Ui,
        items: &[TreeItem],
        selected: &mut Option<String>,
        max_height: f32,
    ) -> Option<String> {
        let mut rows = Vec::new();
        flatten_visible(items, &self.expanded, 0, &mut rows);
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt("danmo-tree-virtual")
            .max_height(max_height)
            .auto_shrink([false, false])
            .show_rows(ui, self.row_height, rows.len(), |ui, range| {
                for &(item, depth) in &rows[range] {
                    self.draw_row(ui, item, depth, selected, &mut clicked);
                }
            });
        clicked
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        item: &TreeItem,
        depth: usize,
        selected: &mut Option<String>,
        clicked: &mut Option<String>,
    ) {
        self.draw_row(ui, item, depth, selected, clicked);
        if self.expanded.contains(&item.id) {
            for child in &item.children {
                self.draw(ui, child, depth + 1, selected, clicked);
            }
        }
    }

    fn draw_row(
        &mut self,
        ui: &mut Ui,
        item: &TreeItem,
        depth: usize,
        selected: &mut Option<String>,
        clicked: &mut Option<String>,
    ) {
        let theme = theme(ui.ctx());
        let enabled = item.enabled && ui.is_enabled();
        let row_height = self.row_height;
        let width = ui.available_width();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_height), sense);
        let has_children = !item.children.is_empty();
        let expanded = self.expanded.contains(&item.id);
        let chevron_rect = egui::Rect::from_center_size(
            egui::Pos2::new(
                rect.left() + 8.0 + depth as f32 * self.indent + 7.0,
                rect.center().y,
            ),
            Vec2::splat(18.0),
        );
        let chevron_click = response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|pos| chevron_rect.contains(pos));

        let hovered = enabled && response.hovered();
        let press_t = if enabled {
            crate::motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.is_pointer_button_down_on(),
                theme.motion.press,
            )
        } else {
            0.0
        };
        let kbd_pending = ui.make_persistent_id("danmo-tree-kbd-pending");
        let pending = ui
            .data(|data| data.get_temp::<bool>(kbd_pending))
            .unwrap_or(false);
        let focused = enabled && response.has_focus();
        if response.clicked() {
            response.request_focus();
        }
        if focused && pending {
            ui.data_mut(|data| data.insert_temp(kbd_pending, false));
            *selected = Some(item.id.clone());
            *clicked = Some(item.id.clone());
        }
        if focused {
            let (left, right, vertical) = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::ArrowLeft),
                    input.key_pressed(egui::Key::ArrowRight),
                    input.key_pressed(egui::Key::ArrowUp)
                        || input.key_pressed(egui::Key::ArrowDown),
                )
            });
            if vertical {
                ui.data_mut(|data| data.insert_temp(kbd_pending, true));
            }
            if left && has_children && expanded {
                self.expanded.remove(&item.id);
            } else if right && has_children && !expanded {
                self.expanded.insert(item.id.clone());
            }
        }
        let is_selected = selected.as_deref() == Some(item.id.as_str());
        crate::layout::row_background(ui, response.id, rect, is_selected, hovered, &theme);
        if press_t > 0.0 {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme.radius.row),
                crate::paint::fade(theme.palette.surface_inset_hover, press_t),
            );
        }
        if crate::focus::ring_visible(ui, focused) {
            crate::paint::focus_ring_inside(
                ui.painter(),
                rect,
                CornerRadius::same(theme.radius.row),
                &theme,
            );
        }

        let painter = ui.painter();
        let mut x = rect.left() + 8.0 + depth as f32 * self.indent;
        if has_children {
            let turn = if enabled {
                crate::motion::toggle(
                    ui.ctx(),
                    response.id.with("chevron"),
                    expanded,
                    theme.motion.control,
                )
            } else {
                f32::from(expanded)
            };
            Icon::ChevronRight.paint_rotated(
                painter,
                egui::Rect::from_center_size(chevron_rect.center(), Vec2::splat(12.0)),
                if enabled {
                    theme.palette.label_tertiary
                } else {
                    crate::paint::dim(theme.palette.label_tertiary)
                },
                turn * std::f32::consts::FRAC_PI_2,
            );
        }
        x += 20.0;
        if let Some(icon) = item.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + 7.0, rect.center().y),
                    Vec2::splat(14.0),
                ),
                if !enabled {
                    crate::paint::dim(theme.palette.label_tertiary)
                } else if is_selected {
                    theme.palette.label_primary
                } else {
                    theme.palette.label_tertiary
                },
            );
            x += 21.0;
        }
        let color = if !enabled {
            crate::paint::dim(theme.palette.label_secondary)
        } else if is_selected {
            theme.palette.label_primary
        } else {
            theme.palette.label_secondary
        };
        let label_max = (rect.right() - 8.0 - x).max(0.0);
        let galley = crate::list::truncate_galley(
            ui.painter(),
            &item.label,
            &theme.font_id(TextRole::Body),
            color,
            label_max,
        );
        let painter = painter.with_clip_rect(rect.shrink(2.0));
        painter.galley(
            egui::Pos2::new(x, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
        if let Some(badge) = &item.badge {
            let g = ui.painter().layout_no_wrap(
                badge.clone(),
                theme.font_id(TextRole::Caption),
                theme.palette.label_secondary,
            );
            let chip = egui::Rect::from_min_size(
                egui::Pos2::new(rect.right() - g.size().x - 18.0, rect.center().y - 8.0),
                Vec2::new(g.size().x + 10.0, 16.0),
            );
            ui.painter().rect_filled(
                chip,
                crate::paint::capsule(chip),
                theme.palette.control_fill,
            );
            ui.painter().galley(
                egui::Pos2::new(
                    chip.center().x - g.size().x / 2.0,
                    chip.center().y - g.size().y / 2.0,
                ),
                g,
                theme.palette.label_secondary,
            );
        }

        let response = if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        response.widget_info(|| {
            WidgetInfo::selected(
                egui::Role::ListItem,
                enabled,
                is_selected,
                item.label.clone(),
            )
        });

        if has_children && chevron_click {
            if expanded {
                self.expanded.remove(&item.id);
            } else {
                self.expanded.insert(item.id.clone());
            }
        } else if response.clicked() {
            *selected = Some(item.id.clone());
            *clicked = Some(item.id.clone());
        }
    }
}

/// Flatten expanded nodes into visible rows, preserving depth-first order.
fn flatten_visible<'a>(
    items: &'a [TreeItem],
    expanded: &HashSet<String>,
    depth: usize,
    out: &mut Vec<(&'a TreeItem, usize)>,
) {
    for item in items {
        out.push((item, depth));
        if expanded.contains(&item.id) {
            flatten_visible(&item.children, expanded, depth + 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<TreeItem> {
        vec![
            TreeItem::new("a", "a")
                .child(TreeItem::new("a1", "a1"))
                .child(TreeItem::new("a2", "a2").child(TreeItem::new("a2x", "a2x"))),
            TreeItem::new("b", "b"),
        ]
    }

    #[test]
    fn flatten_respects_expansion() {
        let items = sample();
        let mut expanded = HashSet::new();
        expanded.insert("a".to_owned());

        let mut rows = Vec::new();
        flatten_visible(&items, &expanded, 0, &mut rows);
        let ids: Vec<_> = rows
            .iter()
            .map(|(item, depth)| (item.id.as_str(), *depth))
            .collect();
        assert_eq!(ids, vec![("a", 0), ("a1", 1), ("a2", 1), ("b", 0)]);

        expanded.insert("a2".to_owned());
        let mut rows = Vec::new();
        flatten_visible(&items, &expanded, 0, &mut rows);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[3].0.id, "a2x");
        assert_eq!(rows[3].1, 2);
    }
}
