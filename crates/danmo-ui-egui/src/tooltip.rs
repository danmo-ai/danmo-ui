//! Themed hover tooltips.

use egui::{Response, RichText};

use danmo_ui_core::{Keybinding, TextRole};

use crate::{rich_text, theme};

/// Widest a tooltip grows before its text wraps.
const DEFAULT_MAX_WIDTH: f32 = 320.0;

/// A themed tooltip attached to any `Response`.
///
/// Delay and placement come from egui's tooltip machinery; colours, typography
/// and the shortcut hint come from the active theme.
pub struct Tooltip<'a> {
    text: &'a str,
    shortcut: Option<Keybinding>,
    max_width: f32,
}

impl<'a> Tooltip<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            shortcut: None,
            max_width: DEFAULT_MAX_WIDTH,
        }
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
        } = self;
        response.clone().on_hover_ui(move |ui| {
            let theme = theme(ui.ctx());
            ui.set_max_width(max_width);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(rich_text(
                    &theme,
                    TextRole::Caption,
                    theme.palette.label_primary,
                    text,
                ));
                if let Some(shortcut) = shortcut {
                    ui.label(
                        RichText::new(shortcut.current_platform())
                            .font(theme.font_id(TextRole::MonoSmall))
                            .color(theme.palette.label_tertiary),
                    );
                }
            });
        })
    }
}
