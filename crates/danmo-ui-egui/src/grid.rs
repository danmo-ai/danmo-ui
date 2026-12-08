//! Responsive 24-column grid.
//!
//! `Row` lays columns out with a fixed gutter and wraps at 24 spans. Column
//! spans can change at the design-system breakpoints (`sm` 768, `md` 992,
//! `lg` 1200, `xl` 1920), matching the dq-ui grid.

use egui::{Pos2, Rect, Ui, UiBuilder, Vec2};

/// Column span with optional per-breakpoint overrides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColSpan {
    base: u8,
    sm: Option<u8>,
    md: Option<u8>,
    lg: Option<u8>,
    xl: Option<u8>,
}

impl ColSpan {
    pub const fn new(base: u8) -> Self {
        Self {
            base,
            sm: None,
            md: None,
            lg: None,
            xl: None,
        }
    }

    pub const fn sm(mut self, span: u8) -> Self {
        self.sm = Some(span);
        self
    }

    pub const fn md(mut self, span: u8) -> Self {
        self.md = Some(span);
        self
    }

    pub const fn lg(mut self, span: u8) -> Self {
        self.lg = Some(span);
        self
    }

    pub const fn xl(mut self, span: u8) -> Self {
        self.xl = Some(span);
        self
    }

    fn resolve(self, width: f32) -> u8 {
        let span = if width >= 1920.0 {
            self.xl
                .or(self.lg)
                .or(self.md)
                .or(self.sm)
                .unwrap_or(self.base)
        } else if width >= 1200.0 {
            self.lg.or(self.md).or(self.sm).unwrap_or(self.base)
        } else if width >= 992.0 {
            self.md.or(self.sm).unwrap_or(self.base)
        } else if width >= 768.0 {
            self.sm.unwrap_or(self.base)
        } else {
            self.base
        };
        span.clamp(1, 24)
    }
}

impl From<u8> for ColSpan {
    fn from(value: u8) -> Self {
        Self::new(value)
    }
}

/// A wrapping row of columns.
pub struct Row {
    gutter: f32,
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Row {
    pub fn new() -> Self {
        Self { gutter: 12.0 }
    }

    pub fn gutter(mut self, gutter: f32) -> Self {
        self.gutter = gutter.max(0.0);
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut RowUi<'_>) -> R) -> R {
        let width = ui.available_width().max(80.0);
        let start = ui.cursor().min;
        let available_height = ui.available_height().max(120.0);
        let gutters = 23.0 * self.gutter;
        let unit = ((width - gutters) / 24.0).max(4.0);
        let mut row = RowUi {
            ui,
            width,
            unit,
            gutter: self.gutter,
            start,
            available_height,
            x: start.x,
            y: start.y,
            line_span: 0,
            line_height: 0.0,
            bottom: start.y,
        };
        let value = add(&mut row);
        let height = (row.bottom - start.y).max(0.0);
        row.ui.allocate_space(Vec2::new(width, height));
        value
    }
}

/// Column placement context passed to [`Row::show`].
pub struct RowUi<'u> {
    ui: &'u mut Ui,
    width: f32,
    unit: f32,
    gutter: f32,
    start: Pos2,
    available_height: f32,
    x: f32,
    y: f32,
    line_span: u32,
    line_height: f32,
    bottom: f32,
}

impl RowUi<'_> {
    pub fn col<R>(&mut self, span: impl Into<ColSpan>, add: impl FnOnce(&mut Ui) -> R) -> R {
        let span = span.into().resolve(self.width) as u32;
        if self.line_span > 0 && self.line_span + span > 24 {
            self.y += self.line_height + self.gutter;
            self.x = self.start.x;
            self.line_span = 0;
            self.line_height = 0.0;
        }
        let column_width = self.unit * span as f32 + self.gutter * (span.saturating_sub(1)) as f32;
        let rect = Rect::from_min_size(
            Pos2::new(self.x, self.y),
            Vec2::new(column_width, self.available_height),
        );
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let value = add(&mut child);
        let used = child.min_rect().height().max(0.0);
        self.line_height = self.line_height.max(used);
        self.bottom = self.bottom.max(self.y + used);
        self.x += column_width + self.gutter;
        self.line_span += span;
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_resolve_per_breakpoint() {
        let span = ColSpan::new(24).sm(12).md(8).lg(6);
        assert_eq!(span.resolve(600.0), 24);
        assert_eq!(span.resolve(800.0), 12);
        assert_eq!(span.resolve(1000.0), 8);
        assert_eq!(span.resolve(1300.0), 6);
        assert_eq!(span.resolve(2000.0), 6);
    }

    #[test]
    fn spans_clamp_to_grid() {
        assert_eq!(ColSpan::new(0).resolve(500.0), 1);
        assert_eq!(ColSpan::new(99).resolve(500.0), 24);
    }
}
