//! Row-virtualized lists for large collections.

use std::ops::Range;

use egui::{ScrollArea, Ui};

/// Visible row range for a fixed row pitch.
pub fn row_pitch_range(offset: f32, viewport: f32, row_pitch: f32, count: usize) -> Range<usize> {
    if row_pitch <= 0.0 || count == 0 {
        return 0..0;
    }
    let offset = offset.max(0.0);
    let first = (offset / row_pitch).floor() as usize;
    let last = ((offset + viewport.max(0.0)) / row_pitch).ceil() as usize + 1;
    first.min(count)..last.min(count)
}

/// Render only the visible rows of a fixed-pitch list.
///
/// The content height is expressed as `count * row_pitch`; only the window
/// returned by [`row_pitch_range`] is laid out, which keeps scrolling stable
/// for very large lists.
pub fn virtual_list(
    ui: &mut Ui,
    id_salt: &str,
    row_pitch: f32,
    count: usize,
    mut add_row: impl FnMut(&mut Ui, usize),
) {
    let row_pitch = row_pitch.max(1.0);
    ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let range = row_pitch_range(viewport.min.y, viewport.height(), row_pitch, count);
            ui.add_space(range.start as f32 * row_pitch);
            for index in range.clone() {
                add_row(ui, index);
            }
            ui.add_space(count.saturating_sub(range.end) as f32 * row_pitch);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_ranges_cover_the_viewport() {
        assert_eq!(row_pitch_range(0.0, 100.0, 20.0, 1000), 0..6);
        assert_eq!(row_pitch_range(50.0, 100.0, 20.0, 1000), 2..9);
        assert_eq!(row_pitch_range(0.0, 100.0, 20.0, 3), 0..3);
        assert_eq!(row_pitch_range(10_000.0, 100.0, 20.0, 10), 10..10);
    }
}
