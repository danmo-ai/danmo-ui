//! Themed hover tooltips, following the reference compact tooltip.

use egui::{Response, RichText};

use danmo_ui_core::Keybinding;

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
        let level = danmo_ui_core::Elevation::Raised;
        let frame = crate::paint::elevated_frame(&theme, level, theme.radius.control)
            .inner_margin(egui::Margin::symmetric(8, 4));
        let mut tip = egui::Tooltip::for_enabled(response);
        tip.popup = tip.popup.frame(egui::Frame::NONE).width(max_width).gap(4.0);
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
        let font = theme.small_font();
        tip.show(|ui| {
            let appear = crate::motion::appear(ui.ctx(), appear_id, theme.motion.hover);
            ui.set_opacity(appear);
            crate::paint::show_elevated(ui, frame, &theme, level, 1.0, |ui| {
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
        });
        response.clone()
    }
}
