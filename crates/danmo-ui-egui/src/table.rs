//! Row-virtualized data tables.

use egui::{CornerRadius, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use crate::theme;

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

    /// Render the table. `add` draws one cell into the provided `Ui`.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize, usize)) {
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let total_width = ui.available_width().max(80.0);
        let widths = column_widths(self.columns, total_width);

        if !self.columns.is_empty() {
            let (header_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_width, self.header_height), Sense::hover());
            let mut x = header_rect.left();
            for (column, width) in self.columns.iter().zip(&widths) {
                let cell = egui::Rect::from_min_size(
                    egui::Pos2::new(x, header_rect.top()),
                    Vec2::new(*width, self.header_height),
                );
                let clipped = ui
                    .painter()
                    .with_clip_rect(cell.shrink2(Vec2::new(6.0, 0.0)));
                let galley = clipped.layout_no_wrap(
                    column.title.to_owned(),
                    theme.font_id(TextRole::Caption),
                    palette.label_tertiary,
                );
                clipped.galley(
                    egui::Pos2::new(cell.left() + 6.0, cell.center().y - galley.size().y / 2.0),
                    galley,
                    palette.label_tertiary,
                );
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
        egui::ScrollArea::vertical()
            .id_salt(id_salt)
            .max_height(self.max_height)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, self.rows, |ui, range| {
                for row in range {
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), row_height),
                        Sense::click(),
                    );
                    let selected = selection
                        .as_deref()
                        .is_some_and(|value| *value == Some(row));
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(theme.radius.button),
                            palette.accent_tint,
                        );
                    } else if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(theme.radius.button),
                            palette.surface_inset_hover,
                        );
                    } else if striped && row % 2 == 1 {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(theme.radius.button),
                            palette.surface_inset,
                        );
                    }
                    let mut x = rect.left();
                    for (column, width) in widths.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            egui::Pos2::new(x, rect.top()),
                            Vec2::new(*width, row_height),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new().max_rect(cell.shrink2(Vec2::new(6.0, 0.0))),
                            |ui| add(ui, row, column),
                        );
                        x += *width;
                    }
                    let clicked = response.clicked();
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            egui::Role::ListItem,
                            true,
                            selected,
                            format!("第 {} 行", row + 1),
                        )
                    });
                    if clicked {
                        if let Some(selection) = selection.as_deref_mut() {
                            *selection = Some(row);
                        }
                    }
                }
            });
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
