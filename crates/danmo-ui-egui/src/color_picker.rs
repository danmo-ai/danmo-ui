//! A compact colour picker: preview, hex input and optional swatches.

use egui::{Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2};

use danmo_ui_core::TextRole;

use crate::{rich_text, theme};

/// Hex input plus a system picker and preset swatches.
pub struct ColorPicker<'a> {
    id_salt: &'a str,
    color: &'a mut Color32,
    label: Option<&'a str>,
    swatches: &'a [Color32],
}

impl<'a> ColorPicker<'a> {
    pub fn new(id_salt: &'a str, color: &'a mut Color32) -> Self {
        Self {
            id_salt,
            color,
            label: None,
            swatches: &[],
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn swatches(mut self, swatches: &'a [Color32]) -> Self {
        self.swatches = swatches;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(("danmo-color-picker", self.id_salt));
        let stored = ui.data(|data| data.get_temp::<(Color32, String)>(id));
        let mut draft = match stored {
            Some((color, text)) if color == *self.color => text,
            _ => format_hex(*self.color),
        };
        let mut changed = false;

        let response = ui
            .horizontal(|ui| {
                if let Some(label) = self.label {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_secondary,
                        label,
                    ));
                }
                let preview = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover()).0;
                ui.painter().rect_filled(
                    preview,
                    CornerRadius::same(theme.radius.button),
                    *self.color,
                );
                ui.painter().rect_stroke(
                    preview,
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(1.0, theme.palette.border),
                    StrokeKind::Inside,
                );
                if ui
                    .color_edit_button_srgba(self.color)
                    .on_hover_text("打开颜色选择器")
                    .changed()
                {
                    changed = true;
                    draft = format_hex(*self.color);
                }
                let edit = ui.add(
                    TextEdit::singleline(&mut draft)
                        .desired_width(86.0)
                        .font(theme.font_id(TextRole::MonoSmall))
                        .text_color(theme.palette.label_primary)
                        .hint_text("#RRGGBB"),
                );
                if edit.changed() {
                    if let Some(color) = parse_hex(&draft) {
                        *self.color = color;
                        changed = true;
                    }
                }
                if !self.swatches.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for swatch in self.swatches {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(theme.radius.button),
                                *swatch,
                            );
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(theme.radius.button),
                                Stroke::new(
                                    if *self.color == *swatch { 2.0 } else { 1.0 },
                                    if *self.color == *swatch {
                                        theme.palette.accent
                                    } else {
                                        theme.palette.border
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            if response.clicked() {
                                *self.color = *swatch;
                                draft = format_hex(*swatch);
                                changed = true;
                            }
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    format_hex(*swatch),
                                )
                            });
                        }
                    });
                }
            })
            .response;

        ui.data_mut(|data| data.insert_temp(id, (*self.color, draft)));
        if changed {
            let mut response = response;
            response.mark_changed();
            return response;
        }
        response
    }
}

/// Format as `#RRGGBB`.
pub fn format_hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

/// Parse `#RRGGBB` or `RRGGBB`.
pub fn parse_hex(text: &str) -> Option<Color32> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    Some(Color32::from_rgb(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        let color = Color32::from_rgb(0x0a, 0x84, 0xff);
        assert_eq!(format_hex(color), "#0A84FF");
        assert_eq!(parse_hex("#0a84ff"), Some(color));
        assert_eq!(parse_hex("0A84FF"), Some(color));
        assert_eq!(parse_hex("#0a84f"), None);
        assert_eq!(parse_hex("xyzxyz"), None);
    }
}
