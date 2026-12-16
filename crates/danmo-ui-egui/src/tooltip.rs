//! Themed hover tooltips, following the reference compact tooltip.

use egui::{Response, RichText};

use danmo_ui_core::{spec, Keybinding};

use crate::theme;

/// Widest a tooltip grows before its text wraps.
const DEFAULT_MAX_WIDTH: f32 = 320.0;

/// Above the anchor first, then below when the tooltip would leave the screen.
const ABOVE_ALTERNATIVES: &[egui::RectAlign] =
    &[egui::RectAlign::TOP_START, egui::RectAlign::BOTTOM_START];

/// A tooltip attached to any `Response`.
///
/// The reference compact tooltip: 11 pt at 530, 4 pt above/below and 6 pt beside the
/// text, a compact surface and a short open delay.
pub struct Tooltip<'a> {
    text: &'a str,
    shortcut: Option<Keybinding>,
    max_width: f32,
    above: bool,
}

impl<'a> Tooltip<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            shortcut: None,
            max_width: DEFAULT_MAX_WIDTH,
            above: false,
        }
    }

    /// Point the tooltip above the anchor.
    ///
    /// Use it for chrome that sits directly over a native child view (a web page):
    /// the child view paints above egui, so a tooltip below the control would be
    /// hidden behind the page.
    pub fn above(mut self) -> Self {
        self.above = true;
        self
    }

    /// Show a keyboard hint after the text.
    pub fn shortcut(mut self, shortcut: Keybinding) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self
    }

    /// Show the tooltip while `response` is hovered.
    pub fn show(self, response: &Response) -> Response {
        let Self {
            text,
            shortcut,
            max_width,
            above,
        } = self;
        let theme = theme(&response.ctx);
        let palette = theme.palette;
        let frame = egui::Frame::new()
            .fill(palette.bg_base)
            .stroke(egui::Stroke::new(1.0, palette.elevation_ring))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin {
                left: 6,
                right: 6,
                top: 4,
                bottom: 4,
            })
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 16,
                spread: 0,
                color: palette.shadow_far,
            });
        let mut tip = egui::Tooltip::for_enabled(response);
        tip.popup = tip.popup.frame(frame).width(max_width).gap(4.0);
        if above {
            // Keep the preferred side, but let egui flip down when the top edge clips.
            tip.popup = tip
                .popup
                .align(egui::RectAlign::TOP_START)
                .align_alternatives(ABOVE_ALTERNATIVES);
        }
        let appear_id = response.id.with("tooltip-appear");
        if !response.hovered() && !response.has_focus() {
            crate::motion::forget(&response.ctx, appear_id);
        }
        let font = theme.medium_font(spec::UI_MICRO.size);
        tip.show(|ui| {
            let appear = crate::motion::appear(ui.ctx(), appear_id, crate::motion::HOVER_SECONDS);
            ui.set_opacity(appear);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new(text)
                    .font(font.clone())
                    .color(palette.label_primary),
            );
            if let Some(shortcut) = shortcut {
                ui.label(
                    RichText::new(shortcut.current_platform())
                        .font(font)
                        .color(palette.label_tertiary),
                );
            }
        });
        response.clone()
    }
}
