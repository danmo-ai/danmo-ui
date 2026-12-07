//! Row-virtualized lists for large collections.

use egui::{ScrollArea, Ui};

/// Render only the visible rows of a fixed-height list.
pub fn virtual_list(
    ui: &mut Ui,
    id_salt: &str,
    row_height: f32,
    count: usize,
    mut add_row: impl FnMut(&mut Ui, usize),
) {
    ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_rows(ui, row_height, count, |ui, range| {
            for index in range {
                add_row(ui, index);
            }
        });
}
