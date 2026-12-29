//! Floating status chip: a compact pill for live process status above a work
//! surface. Content-hugging, never a full-width banner.

use egui::{
    Color32, CornerRadius, Margin, Response, RichText, Sense, Stroke, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{Icon, TextRole};

use crate::{motion, paint, theme};
use crate::{pulse_dot, Tone};

/// One status pill: tone dot (optionally pulsing) + label + optional meta and
/// chevron. Actionable chips read as buttons; pure status reads as a label.
pub struct StatusChip<'a> {
    label: &'a str,
    meta: Option<&'a str>,
    tone: Tone,
    pulse: bool,
    actionable: bool,
}

impl<'a> StatusChip<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            meta: None,
            tone: Tone::Accent,
            pulse: false,
            actionable: false,
        }
    }

    pub fn meta(mut self, meta: &'a str) -> Self {
        self.meta = Some(meta);
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn pulse(mut self, pulse: bool) -> Self {
        self.pulse = pulse;
        self
    }

    pub fn actionable(mut self, actionable: bool) -> Self {
        self.actionable = actionable;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let (_, _, fg) = crate::feedback::tone_colors(&theme, self.tone);
        let frame = paint::elevated_frame(
            &theme,
            danmo_ui_core::Elevation::Raised,
            theme.radius.control,
        )
        .inner_margin(Margin::symmetric(10, 6));
        let inner = frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (slot, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                if self.pulse {
                    pulse_dot(ui, slot.center(), fg, 3.0);
                } else {
                    ui.painter().circle_filled(slot.center(), 3.5, fg);
                }
                let galley = ui.painter().layout_no_wrap(
                    self.label.to_owned(),
                    theme.font_id(TextRole::Nav),
                    palette.label_primary,
                );
                let (slot, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(slot.min, galley, palette.label_primary);
                if let Some(meta) = self.meta.filter(|meta| !meta.is_empty()) {
                    ui.allocate_ui_with_layout(
                        Vec2::new(200.0, 16.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(meta)
                                        .font(theme.font_id(TextRole::Caption))
                                        .color(palette.label_tertiary),
                                )
                                .truncate(),
                            );
                        },
                    );
                }
                if self.actionable {
                    let (slot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    Icon::ChevronRight.paint(
                        ui.painter(),
                        egui::Rect::from_center_size(slot.center(), Vec2::splat(10.0)),
                        palette.label_tertiary,
                    );
                }
            });
        });
        let response = inner.response.interact(if self.actionable {
            Sense::click()
        } else {
            Sense::hover()
        });
        if self.actionable {
            let hover_t = motion::hover(
                ui.ctx(),
                response.id.with("hover"),
                response.hovered(),
                theme.motion.hover,
            );
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if hover_t > 0.0 {
                ui.painter().rect_stroke(
                    response.rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(1.0, paint::fade(palette.border_strong, hover_t)),
                    egui::StrokeKind::Inside,
                );
            }
            if crate::focus::ring_visible(ui, response.has_focus()) {
                paint::focus_ring(
                    ui.painter(),
                    response.rect,
                    CornerRadius::same(theme.radius.control),
                    &theme,
                );
            }
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, self.label));
        } else {
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, self.label));
        }
        let _ = Color32::TRANSPARENT;
        response
    }
}
