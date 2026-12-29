//! Keycap chips, following the reference compact square keycap.

use egui::{Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::spec;

use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeycapTone {
    #[default]
    Neutral,
    Ghost,
    Selected,
}

/// One keycap: min 14×14, 2 pt corners, 11/530 uppercase.
pub struct Keycap<'a> {
    label: &'a str,
    tone: KeycapTone,
}

impl<'a> Keycap<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            tone: KeycapTone::Neutral,
        }
    }

    pub fn tone(mut self, tone: KeycapTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let p = &theme.palette;
        let galley = ui.painter().layout_no_wrap(
            self.label.to_uppercase(),
            theme.medium_font(spec::UI_MICRO.size),
            match self.tone {
                KeycapTone::Ghost => p.label_tertiary,
                KeycapTone::Selected => p.accent_text,
                KeycapTone::Neutral => p.label_secondary,
            },
        );
        let width = (galley.size().x + 4.0).max(14.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::hover());
        let radius = egui::CornerRadius::same(theme.radius.xs);
        let painter = ui.painter();
        match self.tone {
            KeycapTone::Neutral => {
                painter.rect_filled(rect, radius, p.control_fill);
            }
            KeycapTone::Ghost => {}
            KeycapTone::Selected => {
                painter.rect_filled(rect, radius, p.accent_tint);
                painter.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, p.accent_border),
                    StrokeKind::Inside,
                );
            }
        }
        let ink = match self.tone {
            KeycapTone::Ghost => p.label_tertiary,
            KeycapTone::Selected => p.accent_text,
            KeycapTone::Neutral => p.label_secondary,
        };
        painter.galley(
            egui::Pos2::new(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            ink,
        );
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, self.label));
        response
    }
}

/// A row of keycaps, 2 pt apart.
pub struct Keycaps<'a> {
    keys: &'a [&'a str],
    tone: KeycapTone,
}

impl<'a> Keycaps<'a> {
    pub fn new(keys: &'a [&'a str]) -> Self {
        Self {
            keys,
            tone: KeycapTone::Neutral,
        }
    }

    pub fn tone(mut self, tone: KeycapTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn show(self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for key in self.keys {
                Keycap::new(key).tone(self.tone).show(ui);
            }
        });
    }
}
