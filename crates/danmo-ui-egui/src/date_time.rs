//! Date and date-time field with a compact calendar popup.

#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{CornerRadius, Key, Layout, Response, Sense, Stroke, TextEdit, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::{rich_text, theme, ControlSize, IconButton};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateTimeKind {
    #[default]
    Date,
    DateTime,
}

#[derive(Clone, Copy, Debug, Default)]
struct PickerState {
    open: bool,
    year: i32,
    month: u32,
}

/// A validated date (or date-time) field with a calendar popover.
pub struct DateTimeField<'a> {
    id_salt: &'a str,
    value: &'a mut String,
    kind: DateTimeKind,
    label: Option<&'a str>,
    width: f32,
}

impl<'a> DateTimeField<'a> {
    pub fn new(id_salt: &'a str, value: &'a mut String) -> Self {
        Self {
            id_salt,
            value,
            kind: DateTimeKind::Date,
            label: None,
            width: 150.0,
        }
    }

    pub fn with_time(mut self, with_time: bool) -> Self {
        self.kind = if with_time {
            DateTimeKind::DateTime
        } else {
            DateTimeKind::Date
        };
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(90.0);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let state_id = ui.make_persistent_id(("danmo-datetime", self.id_salt));
        let mut state = ui
            .data(|data| data.get_temp::<PickerState>(state_id))
            .unwrap_or_default();
        let was_open = state.open;

        let row = ui
            .horizontal(|ui| {
                if let Some(label) = self.label {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_secondary,
                        label,
                    ));
                }
                let edit = ui.add(
                    TextEdit::singleline(self.value)
                        .desired_width(self.width)
                        .hint_text(if self.kind == DateTimeKind::DateTime {
                            "YYYY-MM-DD HH:MM"
                        } else {
                            "YYYY-MM-DD"
                        })
                        .font(theme.font_id(TextRole::MonoSmall))
                        .text_color(theme.palette.label_primary),
                );
                if IconButton::new(Icon::Grid, "选择日期")
                    .size(ControlSize::Small)
                    .show(ui)
                    .clicked()
                {
                    state.open = !state.open;
                    if state.open {
                        let (year, month) = parse_date(self.value)
                            .map(|(y, m, _)| (y, m))
                            .unwrap_or_else(|| {
                                let (y, m, _) = today();
                                (y, m)
                            });
                        state.year = year;
                        state.month = month;
                    }
                }
                edit
            })
            .inner;

        let invalid = !self.value.trim().is_empty() && !self.is_valid();
        if invalid {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.danger,
                if self.kind == DateTimeKind::DateTime {
                    "格式：YYYY-MM-DD HH:MM"
                } else {
                    "格式：YYYY-MM-DD"
                },
            ));
        }

        if state.open {
            let popup_id = state_id.with("popup");
            let popup_pos = egui::Pos2::new(row.rect.left(), row.rect.bottom() + 4.0);
            let popup = egui::Area::new(popup_id)
                .order(egui::Order::Foreground)
                .fade_in(false)
                .fixed_pos(popup_pos)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(&ui.ctx().global_style())
                        .fill(theme.palette.bg_elevated)
                        .stroke(Stroke::new(1.0, theme.palette.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(236.0);
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 4.0);
                            let selected_date = parse_date(self.value);
                            let days = month_days(state.year, state.month);
                            let first = weekday(state.year, state.month, 1);
                            let mut picked = None;

                            ui.horizontal(|ui| {
                                if IconButton::new(Icon::ChevronLeft, "上个月")
                                    .size(ControlSize::Small)
                                    .show(ui)
                                    .clicked()
                                {
                                    step_month(&mut state, -1);
                                }
                                ui.with_layout(
                                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        ui.label(rich_text(
                                            &theme,
                                            TextRole::Nav,
                                            theme.palette.label_primary,
                                            format!("{} 年 {} 月", state.year, state.month),
                                        ));
                                    },
                                );
                                if IconButton::new(Icon::ChevronRight, "下个月")
                                    .size(ControlSize::Small)
                                    .show(ui)
                                    .clicked()
                                {
                                    step_month(&mut state, 1);
                                }
                            });
                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                for name in ["一", "二", "三", "四", "五", "六", "日"] {
                                    let (rect, _) = ui
                                        .allocate_exact_size(Vec2::new(30.0, 18.0), Sense::hover());
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        name,
                                        theme.font_id(TextRole::Caption),
                                        theme.palette.label_quaternary,
                                    );
                                }
                            });

                            for week in 0..6 {
                                ui.horizontal(|ui| {
                                    for index in 0..7 {
                                        let cell = week * 7 + index;
                                        let day = cell as i64 - first as i64 + 1;
                                        if day < 1 || day > days as i64 {
                                            ui.add_space(28.0);
                                            continue;
                                        }
                                        let day = day as u32;
                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(28.0, 26.0),
                                            Sense::click(),
                                        );
                                        let is_selected =
                                            selected_date == Some((state.year, state.month, day));
                                        let select_t = crate::motion::toggle(
                                            ui.ctx(),
                                            response.id.with("selected"),
                                            is_selected,
                                            theme.motion.control,
                                        );
                                        let hover_t = crate::motion::hover(
                                            ui.ctx(),
                                            response.id.with("hover"),
                                            response.hovered() && !is_selected,
                                            theme.motion.hover,
                                        );
                                        if is_selected || select_t > 0.0 {
                                            let fill = if is_selected {
                                                theme.palette.accent_fill
                                            } else {
                                                theme.palette.accent_fill.gamma_multiply(select_t)
                                            };
                                            ui.painter().rect_filled(
                                                rect,
                                                CornerRadius::same(theme.radius.button),
                                                fill,
                                            );
                                        }
                                        if hover_t > 0.0 {
                                            ui.painter().rect_filled(
                                                rect,
                                                CornerRadius::same(theme.radius.button),
                                                theme
                                                    .palette
                                                    .surface_inset_hover
                                                    .gamma_multiply(hover_t),
                                            );
                                        }
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            day.to_string(),
                                            theme.font_id(TextRole::Caption),
                                            if is_selected {
                                                theme.palette.label_on_accent
                                            } else {
                                                theme.palette.label_secondary
                                            },
                                        );
                                        let label = format!(
                                            "{:04}-{:02}-{:02}",
                                            state.year, state.month, day
                                        );
                                        response.widget_info(|| {
                                            WidgetInfo::selected(
                                                egui::Role::Button,
                                                true,
                                                is_selected,
                                                label.clone(),
                                            )
                                        });
                                        if response.clicked() {
                                            picked = Some((state.year, state.month, day));
                                        }
                                    }
                                });
                            }

                            if let Some((year, month, day)) = picked {
                                let date = format!("{year:04}-{month:02}-{day:02}");
                                *self.value = match self.kind {
                                    DateTimeKind::Date => date,
                                    DateTimeKind::DateTime => {
                                        let (hour, minute) =
                                            parse_time(self.value).unwrap_or((0, 0));
                                        format!("{date} {hour:02}:{minute:02}")
                                    }
                                };
                                state.open = false;
                            }
                        });
                });

            let popup_rect = popup.response.rect;
            let escape = ui.input(|input| input.key_pressed(Key::Escape));
            let clicked_outside = was_open
                && ui.input(|input| input.pointer.any_click())
                && ui.input(|input| {
                    input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| !popup_rect.contains(pos) && !row.rect.contains(pos))
                });
            if escape || clicked_outside {
                state.open = false;
            }
        }

        ui.data_mut(|data| data.insert_temp(state_id, state));
        row
    }

    fn is_valid(&self) -> bool {
        match self.kind {
            DateTimeKind::Date => parse_date(self.value).is_some(),
            DateTimeKind::DateTime => parse_datetime(self.value).is_some(),
        }
    }
}

fn step_month(state: &mut PickerState, delta: i32) {
    let mut month = state.month as i32 + delta;
    let mut year = state.year;
    while month < 1 {
        month += 12;
        year -= 1;
    }
    while month > 12 {
        month -= 12;
        year += 1;
    }
    state.year = year;
    state.month = month as u32;
}

/// Parse `YYYY-MM-DD`.
pub fn parse_date(text: &str) -> Option<(i32, u32, u32)> {
    let date = text.split_whitespace().next()?;
    let mut parts = date.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 || day > month_days(year, month) {
        return None;
    }
    Some((year, month, day))
}

/// Parse `HH:MM`.
pub fn parse_time(text: &str) -> Option<(u32, u32)> {
    let time = text.split_whitespace().find(|part| part.contains(':'))?;
    let mut parts = time.split(':');
    let hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return None;
    }
    Some((hour, minute))
}

/// Parse a full date-time.
pub fn parse_datetime(text: &str) -> Option<(i32, u32, u32, u32, u32)> {
    let (year, month, day) = parse_date(text)?;
    let (hour, minute) = parse_time(text)?;
    Some((year, month, day, hour, minute))
}

pub(crate) fn month_days(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 30,
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Monday-based weekday (0 = Monday) of the first day of a month.
fn weekday(year: i32, month: u32, day: u32) -> u32 {
    ((days_from_civil(year, month, day) + 3).rem_euclid(7)) as u32
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year } as i64;
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month = month as i64;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

#[cfg(not(target_arch = "wasm32"))]
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        (if month <= 2 { year + 1 } else { year }) as i32,
        month as u32,
        day as u32,
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn today() -> (i32, u32, u32) {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    civil_from_days(days)
}

/// `std::time::SystemTime` is not available on wasm32-unknown-unknown, and the
/// web demo always starts with an explicit value, so the fallback is only used
/// when a browser caller clears the field.
#[cfg(target_arch = "wasm32")]
fn today() -> (i32, u32, u32) {
    (1970, 1, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_rejects_dates() {
        assert_eq!(parse_date("2026-12-08"), Some((2026, 12, 8)));
        assert_eq!(parse_date("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_date("2025-02-29"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("08/12/2026"), None);
    }

    #[test]
    fn parses_times_and_datetimes() {
        assert_eq!(parse_time("09:30"), Some((9, 30)));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(
            parse_datetime("2026-12-08 09:30"),
            Some((2026, 12, 8, 9, 30))
        );
    }

    #[test]
    fn month_grid_math() {
        assert_eq!(month_days(2024, 2), 29);
        assert_eq!(month_days(2025, 2), 28);
        // 2026-12-01 is a Tuesday; Monday-based index 1.
        assert_eq!(weekday(2026, 12, 1), 1);
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 8)), (2026, 12, 8));
    }
}
