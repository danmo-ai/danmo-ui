//! An indented tree with persistent expansion state.

use std::collections::HashSet;

use egui::{CornerRadius, CursorIcon, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

#[derive(Clone, Debug, Default)]
pub struct TreeItem {
    pub id: String,
    pub label: String,
    pub icon: Option<Icon>,
    pub badge: Option<String>,
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            children: Vec::new(),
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
            row_height: 28.0,
            indent: 14.0,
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

    fn draw(
        &mut self,
        ui: &mut Ui,
        item: &TreeItem,
        depth: usize,
        selected: &mut Option<String>,
        clicked: &mut Option<String>,
    ) {
        let theme = theme(ui.ctx());
        let row_height = self.row_height;
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::click());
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

        let hovered = response.hovered();
        let is_selected = selected.as_deref() == Some(item.id.as_str());
        crate::layout::row_background(ui, rect, is_selected, hovered, &theme);

        let painter = ui.painter();
        let mut x = rect.left() + 8.0 + depth as f32 * self.indent;
        if has_children {
            let icon = if expanded {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            icon.paint(
                painter,
                egui::Rect::from_center_size(chevron_rect.center(), Vec2::splat(12.0)),
                theme.palette.label_tertiary,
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
                if is_selected {
                    theme.palette.accent
                } else {
                    theme.palette.label_tertiary
                },
            );
            x += 21.0;
        }
        let color = if is_selected {
            theme.palette.label_primary
        } else {
            theme.palette.label_secondary
        };
        let galley =
            ui.painter()
                .layout_no_wrap(item.label.clone(), theme.font_id(TextRole::Nav), color);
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
                theme.palette.label_tertiary,
            );
            let chip = egui::Rect::from_min_size(
                egui::Pos2::new(rect.right() - g.size().x - 18.0, rect.center().y - 8.0),
                Vec2::new(g.size().x + 10.0, 16.0),
            );
            ui.painter()
                .rect_filled(chip, CornerRadius::same(8), theme.palette.surface_inset);
            ui.painter().galley(
                egui::Pos2::new(
                    chip.center().x - g.size().x / 2.0,
                    chip.center().y - g.size().y / 2.0,
                ),
                g,
                theme.palette.label_tertiary,
            );
        }

        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::ListItem, true, is_selected, item.label.clone())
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

        if expanded {
            for child in &item.children {
                self.draw(ui, child, depth + 1, selected, clicked);
            }
        }
    }
}
