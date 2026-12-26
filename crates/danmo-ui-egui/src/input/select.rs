use egui::{Key, Modifiers, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use super::field::field_chrome;
use crate::{motion, paint, theme};

/// A labelled dropdown, following the reference select list and trigger
/// math (`popup/menu.rs`, `composer/mod.rs`).
pub struct Select<'a, T> {
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    label: Option<&'a str>,
    trigger_label: Option<&'a str>,
    width: f32,
    id_salt: &'a str,
    ghost: bool,
    enabled: bool,
}

impl<'a, T: Clone + PartialEq> Select<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            value,
            options,
            label: None,
            trigger_label: None,
            width: 280.0,
            id_salt,
            ghost: false,
            enabled: true,
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Keep the closed trigger compact when option labels carry extra detail.
    pub fn trigger_label(mut self, label: &'a str) -> Self {
        self.trigger_label = Some(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Borderless, low-chrome trigger for dense toolbars / composer trays,
    /// matching the reference 28 pt ghost pill.
    pub fn ghost(mut self, ghost: bool) -> Self {
        self.ghost = ghost;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let label = self.label;
        field_chrome(ui, &theme, label, None, None, None, false, |ui| {
            self.show_control(ui, &theme)
        })
    }

    fn show_control(&mut self, ui: &mut Ui, theme: &danmo_ui_core::Theme) -> Response {
        let p = &theme.palette;
        let enabled = self.enabled && ui.is_enabled();
        let current = self.trigger_label.unwrap_or_else(|| {
            self.options
                .iter()
                .find(|(value, _)| value == self.value)
                .map(|(_, label)| *label)
                .unwrap_or("—")
        });
        let mut changed = false;
        let inline = self.ghost;
        // The reference composer ghost: 28 tall, 6 corners, 11 / 7 in, 4 gap, 16 chevron.
        // The boxed form control uses the same shell as its 28 pt TextInput.
        let (height, radius, pad_l, pad_r, gap, chevron) = if inline {
            (28.0, 6, 11.0, 7.0, 4.0, 16.0)
        } else {
            (28.0, 6, 8.0, 6.0, 4.0, 20.0)
        };
        let font = theme.font_id(TextRole::Body);
        let text_color = if inline {
            p.label_secondary
        } else {
            p.label_primary
        };
        let text_color = if enabled {
            text_color
        } else {
            paint::dim(text_color)
        };
        let galley = ui
            .painter()
            .layout_no_wrap(current.to_owned(), font, text_color);
        let natural = pad_l + galley.size().x + gap + chevron + pad_r;
        let width = if inline {
            natural
        } else {
            self.width.max(natural)
        };
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let popup_id = ui.make_persistent_id((self.id_salt, "select-popup"));
        // Spec §2.6: every interactive control carries an accessible name; the
        // closed trigger reads its label, falling back to the selected value.
        let accessible_name = self.label.unwrap_or(current).to_owned();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, accessible_name.clone())
        });
        let selected_index = self
            .options
            .iter()
            .position(|(value, _)| value == self.value)
            .unwrap_or(0);
        if enabled && response.clicked() {
            response.request_focus();
        }
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(
                ui.ctx(),
                response.id.with("hover"),
                hovered,
                theme.motion.hover,
            )
        } else {
            0.0
        };
        let press_t = if enabled {
            motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.is_pointer_button_down_on(),
                theme.motion.press,
            )
        } else {
            0.0
        };
        let open_t = motion::ease_bool(ui.ctx(), popup_id.with("open"), open, theme.motion.overlay);
        let painter = ui.painter();
        let corners = egui::CornerRadius::same(radius);
        if inline {
            if hover_t > 0.0 {
                painter.rect_filled(
                    rect,
                    corners,
                    paint::fade(p.surface_inset, hover_t * (1.0 - open_t) * (1.0 - press_t)),
                );
            }
            if open_t > 0.0 {
                painter.rect_filled(rect, corners, paint::fade(p.surface_inset_hover, open_t));
            }
        } else {
            if enabled {
                paint::near_shadow(painter, rect, corners, theme);
            }
            painter.rect_filled(
                rect,
                corners,
                if enabled {
                    p.bg_base
                } else {
                    paint::dim(p.bg_base)
                },
            );
            if hover_t > 0.0 {
                painter.rect_filled(
                    rect,
                    corners,
                    paint::fade(p.surface_inset, hover_t * (1.0 - press_t)),
                );
            }
            if press_t > 0.0 {
                painter.rect_filled(rect, corners, paint::fade(p.surface_inset_hover, press_t));
            }
            if enabled {
                paint::lit_top_for_theme(theme, painter, rect, corners, p.elevation_lit);
            }
            painter.rect_stroke(
                rect,
                corners,
                Stroke::new(
                    1.0,
                    if enabled {
                        p.border_strong
                    } else {
                        paint::dim(p.border_strong)
                    },
                ),
                StrokeKind::Inside,
            );
        }
        let focus_t = motion::ease_bool(
            ui.ctx(),
            response.id.with("focus"),
            enabled && response.has_focus() && !open,
            theme.motion.fast,
        );
        if focus_t > 0.0 {
            painter.rect_stroke(
                rect,
                corners,
                Stroke::new(
                    if inline { 1.5 } else { 1.0 },
                    paint::fade(p.focus_ring, focus_t),
                ),
                StrokeKind::Inside,
            );
        }
        painter.galley(
            egui::Pos2::new(rect.left() + pad_l, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        let chevron_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.right() - pad_r - chevron / 2.0, rect.center().y),
            Vec2::splat(chevron),
        );
        Icon::ChevronDown.paint_rotated(
            painter,
            chevron_rect.shrink(if inline { 1.0 } else { 2.0 }),
            if enabled {
                crate::core::mix(p.label_secondary, p.label_primary, open_t)
            } else {
                paint::dim(p.label_secondary)
            },
            open_t * std::f32::consts::PI,
        );

        // The reference select content: layer-01, radius 8 (4 inset + 4 row), 4 in,
        // rows 2 apart, 28 tall, at most 192 tall, right-aligned to the trigger.
        let frame = egui::Frame::new()
            .fill(p.bg_base)
            .stroke(Stroke::new(1.0, p.elevation_ring))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(4))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 16,
                spread: 0,
                color: p.shadow_far,
            });
        let option_font = theme.font_id(TextRole::Body);
        let longest = self
            .options
            .iter()
            .map(|(_, label)| {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), option_font.clone(), p.label_primary)
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let popup_width = (longest + 12.0 + 24.0 + 14.0)
            .clamp(160.0, 360.0)
            .max(width);
        let appear_id = popup_id.with("appear");
        let pending_focus_key = popup_id.with("focus-pending");
        let mut refocus_trigger = false;
        if !open {
            motion::forget(ui.ctx(), appear_id);
            ui.data_mut(|data| data.insert_temp(pending_focus_key, true));
        }
        if !enabled && open {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        if enabled {
            egui::Popup::menu(&response)
                .id(popup_id)
                .width(popup_width)
                .gap(2.0)
                .align(egui::RectAlign::BOTTOM_END)
                .frame(frame)
                .show(|ui| {
                    let appear = motion::appear(ui.ctx(), appear_id, theme.motion.overlay);
                    ui.set_opacity(appear);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let len = self.options.len();
                    let pending_focus = ui
                        .data(|data| data.get_temp::<bool>(pending_focus_key))
                        .unwrap_or(false);
                    if pending_focus {
                        ui.data_mut(|data| data.insert_temp(pending_focus_key, false));
                    }
                    let jump = if len > 0 {
                        ui.input_mut(|input| {
                            if input.consume_key(Modifiers::NONE, Key::Home) {
                                Some(0usize)
                            } else if input.consume_key(Modifiers::NONE, Key::End) {
                                Some(len - 1)
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    };
                    let close_popup =
                        ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
                    let focus_index_id = popup_id.with("focus-index");
                    let previous_focus = ui.data(|data| data.get_temp::<usize>(focus_index_id));
                    let mut focused_now = None;
                    egui::ScrollArea::vertical()
                        .max_height(192.0)
                        .show(ui, |ui| {
                            for (index, (value, label)) in self.options.iter().enumerate() {
                                // Floating scrollbar overlays the right edge; keep rows clear.
                                let row_w = (ui.available_width() - 8.0).max(48.0);
                                let (_, row_rect) = ui.allocate_space(Vec2::new(row_w, 28.0));
                                let row_id =
                                    ui.make_persistent_id((self.id_salt, "select-option", index));
                                let row = ui.interact(row_rect, row_id, Sense::click());
                                if (pending_focus && index == selected_index) || jump == Some(index)
                                {
                                    row.request_focus();
                                    ui.scroll_to_rect(row_rect, Some(egui::Align::Center));
                                }
                                let row_hover = motion::hover(
                                    ui.ctx(),
                                    row.id.with("hover"),
                                    row.hovered(),
                                    theme.motion.hover,
                                );
                                let focused = row.has_focus();
                                if focused {
                                    focused_now = Some(index);
                                    if previous_focus != Some(index) {
                                        ui.scroll_to_rect(row_rect, Some(egui::Align::Center));
                                    }
                                }
                                if row_hover > 0.0 {
                                    ui.painter().rect_filled(
                                        row_rect,
                                        egui::CornerRadius::same(4),
                                        paint::fade(p.row_active, row_hover),
                                    );
                                }
                                if focused {
                                    ui.painter().rect_stroke(
                                        row_rect,
                                        egui::CornerRadius::same(4),
                                        Stroke::new(2.0, p.focus_ring),
                                        StrokeKind::Inside,
                                    );
                                }
                                let selected = value == self.value;
                                let row_galley = crate::list::truncate_galley(
                                    ui.painter(),
                                    label,
                                    &option_font,
                                    p.label_primary,
                                    (row_w - 12.0 - 24.0).max(24.0),
                                );
                                ui.painter().galley(
                                    egui::Pos2::new(
                                        row_rect.left() + 12.0,
                                        row_rect.center().y - row_galley.size().y / 2.0,
                                    ),
                                    row_galley,
                                    p.label_primary,
                                );
                                if selected {
                                    Icon::Check.paint(
                                        ui.painter(),
                                        egui::Rect::from_center_size(
                                            egui::Pos2::new(
                                                row_rect.right() - 6.0 - 8.0,
                                                row_rect.center().y,
                                            ),
                                            Vec2::splat(16.0),
                                        ),
                                        p.label_primary,
                                    );
                                }
                                row.widget_info(|| {
                                    WidgetInfo::selected(egui::Role::Button, true, selected, *label)
                                });
                                if row.clicked() {
                                    if !selected {
                                        *self.value = value.clone();
                                        changed = true;
                                    }
                                    refocus_trigger = true;
                                    ui.close();
                                }
                            }
                        });
                    if let Some(index) = focused_now {
                        ui.data_mut(|data| data.insert_temp(focus_index_id, index));
                    }
                    if close_popup {
                        refocus_trigger = true;
                        ui.close();
                    }
                });
        }
        if refocus_trigger {
            response.request_focus();
        }
        let mut response = response;
        response.widget_info(|| {
            let mut info = WidgetInfo::new(egui::Role::ComboBox);
            info.enabled = enabled;
            info.current_text_value = Some(current.to_owned());
            info
        });
        response = response.accessible_name(self.label.unwrap_or(current));
        if changed {
            response.mark_changed();
        }
        response
    }
}
