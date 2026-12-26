//! Row-virtualized data tables.

use egui::{CornerRadius, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::{motion, paint, theme};

/// One table column.
#[derive(Clone, Debug)]
pub struct TableColumn<'a> {
    pub title: &'a str,
    pub width: Option<f32>,
}

impl<'a> TableColumn<'a> {
    pub fn new(title: &'a str) -> Self {
        Self { title, width: None }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(24.0));
        self
    }
}

/// A fixed-row-height table that only renders the visible window.
///
/// Cell content is display-only; row clicks are handled by the table itself.
pub struct Table<'a> {
    id_salt: &'a str,
    columns: &'a [TableColumn<'a>],
    rows: usize,
    row_height: f32,
    header_height: f32,
    max_height: f32,
    striped: bool,
    selection: Option<&'a mut Option<usize>>,
    sort: Option<&'a mut Option<(usize, bool)>>,
    min_width: f32,
    enabled: bool,
}

impl<'a> Table<'a> {
    pub fn new(id_salt: &'a str, columns: &'a [TableColumn<'a>], rows: usize) -> Self {
        Self {
            id_salt,
            columns,
            rows,
            row_height: 28.0,
            header_height: 28.0,
            max_height: 320.0,
            striped: true,
            selection: None,
            sort: None,
            min_width: 0.0,
            enabled: true,
        }
    }

    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.max(16.0);
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height.max(self.row_height * 2.0);
        self
    }

    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    pub fn selection(mut self, selection: &'a mut Option<usize>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Clickable column headers. The value is `(column, ascending)`; clicking
    /// the active column flips direction, another column starts ascending.
    pub fn sort(mut self, sort: &'a mut Option<(usize, bool)>) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Minimum total width. Wider tables scroll horizontally instead of
    /// squeezing every column below readability.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width.max(0.0);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Render the table. `add` draws one cell into the provided `Ui`.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize, usize)) {
        let available = ui.available_width().max(80.0);
        let total_width = available.max(self.min_width);
        let horizontal = total_width > available + 0.5;
        let id_salt = self.id_salt;
        let body = |ui: &mut Ui| self.show_inner(ui, total_width, &mut add);
        if horizontal {
            egui::ScrollArea::horizontal()
                .id_salt((id_salt, "h"))
                .auto_shrink([false, true])
                .show(ui, body);
        } else {
            body(ui);
        }
    }

    fn show_inner(
        self,
        ui: &mut Ui,
        total_width: f32,
        add: &mut impl FnMut(&mut Ui, usize, usize),
    ) {
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let enabled = self.enabled && ui.is_enabled();
        let widths = column_widths(self.columns, total_width);

        if !self.columns.is_empty() {
            let mut sort = self.sort;
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_width, self.header_height), Sense::hover());
            let mut x = header_rect.left();
            for (index, (column, width)) in self.columns.iter().zip(&widths).enumerate() {
                let cell = egui::Rect::from_min_size(
                    egui::Pos2::new(x, header_rect.top()),
                    Vec2::new(*width, self.header_height),
                );
                let sense = if enabled && sort.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let response =
                    ui.interact(cell, ui.scope_id().with(("table-header", index)), sense);
                let hover_t = motion::hover(
                    ui.ctx(),
                    response.id.with("hover"),
                    enabled && sort.is_some() && response.hovered(),
                    theme.motion.hover,
                );
                if hover_t > 0.0 {
                    ui.painter().rect_filled(
                        cell,
                        CornerRadius::same(theme.radius.button),
                        paint::fade(palette.surface_inset_hover, hover_t),
                    );
                }
                let sorted = match sort.as_deref() {
                    Some(Some((active, asc))) if *active == index => Some(*asc),
                    _ => None,
                };
                let clipped = ui
                    .painter()
                    .with_clip_rect(cell.shrink2(Vec2::new(6.0, 0.0)));
                let galley = clipped.layout_no_wrap(
                    column.title.to_owned(),
                    theme.font_id(TextRole::Caption),
                    if enabled {
                        palette.label_tertiary
                    } else {
                        paint::dim(palette.label_tertiary)
                    },
                );
                clipped.galley(
                    egui::Pos2::new(cell.left() + 6.0, cell.center().y - galley.size().y / 2.0),
                    galley,
                    palette.label_tertiary,
                );
                if let Some(ascending) = sorted {
                    let turn = motion::toggle(
                        ui.ctx(),
                        response.id.with("sort-turn"),
                        ascending,
                        theme.motion.control,
                    );
                    Icon::ChevronDown.paint_rotated(
                        &clipped,
                        egui::Rect::from_center_size(
                            egui::Pos2::new(cell.right() - 12.0, cell.center().y),
                            Vec2::splat(12.0),
                        ),
                        palette.label_secondary,
                        turn * std::f32::consts::PI,
                    );
                }
                if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
                    ui.painter().rect_stroke(
                        cell.shrink(1.0),
                        CornerRadius::same(theme.radius.button),
                        Stroke::new(2.0, palette.focus_ring),
                        StrokeKind::Inside,
                    );
                }
                response.widget_info(|| {
                    let mut info = match sorted {
                        Some(_) => WidgetInfo::selected(
                            egui::Role::ColumnHeader,
                            enabled,
                            true,
                            column.title,
                        ),
                        None => {
                            WidgetInfo::labeled(egui::Role::ColumnHeader, enabled, column.title)
                        }
                    };
                    if let Some(ascending) = sorted {
                        info.current_text_value =
                            Some(if ascending { "升序" } else { "降序" }.to_owned());
                    }
                    info
                });
                if let Some(sort) = sort.as_deref_mut() {
                    if response.clicked() {
                        response.request_focus();
                        *sort = Some(next_sort(*sort, index));
                    }
                }
                x += *width;
            }
            ui.painter().hline(
                header_rect.x_range(),
                header_rect.bottom() - 0.5,
                egui::Stroke::new(1.0, palette.border_hairline),
            );
        }

        let mut selection = self.selection;
        let striped = self.striped;
        let row_height = self.row_height;
        let id_salt = self.id_salt;
        let kbd_pending = ui.make_persistent_id((id_salt, "row-kbd-pending"));
        egui::ScrollArea::vertical()
            .id_salt(id_salt)
            .max_height(self.max_height)
            .auto_shrink([false, true])
            .show_rows(ui, row_height, self.rows, |ui, range| {
                for row in range {
                    let sense = if enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(total_width, row_height), sense);
                    let selected = selection
                        .as_deref()
                        .is_some_and(|value| *value == Some(row));
                    let focused = enabled && response.has_focus();
                    let pending = ui
                        .data(|data| data.get_temp::<bool>(kbd_pending))
                        .unwrap_or(false);
                    let mut keyboard_selected = false;
                    if focused && pending {
                        ui.data_mut(|data| data.insert_temp(kbd_pending, false));
                        keyboard_selected = true;
                    }
                    if focused
                        && ui.input(|input| {
                            input.key_pressed(egui::Key::ArrowUp)
                                || input.key_pressed(egui::Key::ArrowDown)
                        })
                    {
                        ui.data_mut(|data| data.insert_temp(kbd_pending, true));
                    }
                    if crate::focus::ring_visible(ui, focused) {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(theme.radius.button),
                            Stroke::new(2.0, palette.focus_ring),
                            StrokeKind::Inside,
                        );
                    }
                    let radius = CornerRadius::same(theme.radius.button);
                    if striped && row % 2 == 1 && !selected {
                        ui.painter()
                            .rect_filled(rect, radius, palette.surface_inset);
                    }
                    if selected {
                        let select_t = if enabled {
                            motion::toggle(
                                ui.ctx(),
                                response.id.with("selected"),
                                true,
                                theme.motion.control,
                            )
                        } else {
                            1.0
                        };
                        ui.painter().rect_filled(
                            rect,
                            radius,
                            paint::fade(
                                if enabled {
                                    palette.accent_tint
                                } else {
                                    paint::dim(palette.accent_tint)
                                },
                                select_t,
                            ),
                        );
                    } else {
                        let hover_t = motion::hover(
                            ui.ctx(),
                            response.id.with("hover"),
                            enabled && response.hovered(),
                            theme.motion.hover,
                        );
                        if hover_t > 0.0 {
                            ui.painter().rect_filled(
                                rect,
                                radius,
                                paint::fade(palette.surface_inset_hover, hover_t),
                            );
                        }
                    }
                    let mut x = rect.left();
                    for (column, width) in widths.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            egui::Pos2::new(x, rect.top()),
                            Vec2::new(*width, row_height),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new().max_rect(cell.shrink2(Vec2::new(6.0, 0.0))),
                            |ui| {
                                ui.add_enabled_ui(enabled, |ui| add(ui, row, column));
                            },
                        );
                        x += *width;
                    }
                    let clicked = response.clicked();
                    if clicked {
                        response.request_focus();
                    }
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            egui::Role::ListItem,
                            enabled,
                            selected || keyboard_selected,
                            format!("第 {} 行", row + 1),
                        )
                    });
                    if clicked || keyboard_selected {
                        if let Some(selection) = selection.as_deref_mut() {
                            *selection = Some(row);
                        }
                    }
                }
            });
    }
}

/// Header click cycle: same column flips direction, a new column starts asc.
fn next_sort(current: Option<(usize, bool)>, column: usize) -> (usize, bool) {
    match current {
        Some((active, ascending)) if active == column => (column, !ascending),
        _ => (column, true),
    }
}

fn column_widths(columns: &[TableColumn<'_>], total: f32) -> Vec<f32> {
    let fixed: f32 = columns.iter().filter_map(|column| column.width).sum();
    let flexible = columns
        .iter()
        .filter(|column| column.width.is_none())
        .count();
    let each = if flexible > 0 {
        ((total - fixed) / flexible as f32).max(24.0)
    } else {
        0.0
    };
    columns
        .iter()
        .map(|column| column.width.unwrap_or(each))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_clicks_cycle_sort_direction() {
        assert_eq!(next_sort(None, 2), (2, true));
        assert_eq!(next_sort(Some((2, true)), 2), (2, false));
        assert_eq!(next_sort(Some((2, false)), 2), (2, true));
        assert_eq!(next_sort(Some((2, false)), 1), (1, true));
    }

    #[test]
    fn flexible_columns_share_the_remaining_width() {
        let columns = [
            TableColumn::new("key").width(150.0),
            TableColumn::new("a"),
            TableColumn::new("b"),
        ];
        let widths = column_widths(&columns, 450.0);
        assert_eq!(widths, vec![150.0, 150.0, 150.0]);
    }
}
