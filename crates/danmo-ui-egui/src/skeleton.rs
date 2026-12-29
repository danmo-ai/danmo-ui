//! Loading placeholders.

use egui::{CornerRadius, Response, Sense, Ui, Vec2};

use crate::theme;

/// A pulsing placeholder block used while content loads.
pub struct Skeleton {
    width: Option<f32>,
    height: f32,
    radius: Option<u8>,
}

impl Skeleton {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: Some(width.max(0.0)),
            height: height.max(1.0),
            radius: None,
        }
    }

    /// A single line of placeholder text; uses the available width.
    pub fn text() -> Self {
        Self::new(0.0, 12.0).radius(danmo_ui_core::spec::radius::SMALL)
    }

    pub fn circle(size: f32) -> Self {
        let size = size.max(1.0);
        Self::new(size, size).radius((size / 2.0).round() as u8)
    }

    pub fn radius(mut self, radius: u8) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let width = self
            .width
            .filter(|w| *w > 0.0)
            .unwrap_or_else(|| ui.available_width());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, self.height), Sense::hover());
        let radius = CornerRadius::same(self.radius.unwrap_or(theme.radius.control));
        let reduced = crate::motion::reduce_motion(ui.ctx());
        // 1.0 -> 0.5 -> 1.0 over two seconds, all skeletons in phase.
        let alpha = if reduced {
            1.0
        } else {
            let time = ui.input(|input| input.time) as f32;
            0.75 + 0.25 * (time * std::f32::consts::TAU / 2.0).cos()
        };
        let color = theme.palette.fill_muted.gamma_multiply(alpha);
        ui.painter().rect_filled(rect, radius, color);
        if !reduced {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        response
    }
}
