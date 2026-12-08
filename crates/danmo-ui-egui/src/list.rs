//! Selection rows for sidebars, lists and pickers.

use egui::{CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::feedback::{tone_colors, Tone};
use crate::theme;

pub struct ListRow<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: Option<Icon>,
    dot: Option<Tone>,
    trailing: Option<&'a str>,
    badge: Option<(&'a str, Tone)>,
    selected: bool,
    enabled: bool,
    indent: f32,
}

impl<'a> ListRow<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            icon: None,
            dot: None,
            trailing: None,
            badge: None,
            selected: false,
            enabled: true,
            indent: 0.0,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A small status dot before the icon.
    pub fn dot(mut self, tone: Tone) -> Self {
        self.dot = Some(tone);
        self
    }

    pub fn trailing(mut self, trailing: &'a str) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn badge(mut self, label: &'a str, tone: Tone) -> Self {
        self.badge = Some((label, tone));
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let height = if self.subtitle.is_some() { 44.0 } else { 32.0 };
        let width = ui.available_width();
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let hovered = enabled && response.hovered();
        crate::layout::row_background(ui, rect, self.selected && enabled, hovered, &theme);
        let painter = ui.painter();
        let mut x = rect.left() + 8.0 + self.indent;
        if let Some(tone) = self.dot {
            let (_, _, color) = tone_colors(&theme, tone);
            painter.circle_filled(egui::Pos2::new(x + 3.0, rect.center().y), 3.0, color);
            x += 12.0;
        }
        if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + 8.0, rect.center().y),
                    Vec2::splat(15.0),
                ),
                if enabled {
                    if self.selected {
                        theme.palette.accent
                    } else {
                        theme.palette.label_tertiary
                    }
                } else {
                    theme.palette.label_disabled
                },
            );
            x += 24.0;
        }
        let title_color = if !enabled {
            theme.palette.label_disabled
        } else if self.selected {
            theme.palette.label_primary
        } else {
            theme.palette.label_secondary
        };
        let title = ui.painter().layout_no_wrap(
            self.title.to_owned(),
            theme.font_id(TextRole::Nav),
            title_color,
        );
        if let Some(subtitle) = self.subtitle {
            painter.galley(
                egui::Pos2::new(x, rect.center().y - title.size().y / 2.0 - 8.0),
                title,
                title_color,
            );
            let subtitle = ui.painter().layout_no_wrap(
                subtitle.to_owned(),
                theme.font_id(TextRole::Caption),
                theme.palette.label_tertiary,
            );
            painter.galley(
                egui::Pos2::new(x, rect.center().y + 8.0 - subtitle.size().y / 2.0),
                subtitle,
                theme.palette.label_tertiary,
            );
        } else {
            painter.galley(
                egui::Pos2::new(x, rect.center().y - title.size().y / 2.0),
                title,
                title_color,
            );
        }

        let mut right = rect.right() - 8.0;
        if let Some((label, tone)) = self.badge {
            let (bg, border, fg) = tone_colors(&theme, tone);
            let galley =
                ui.painter()
                    .layout_no_wrap(label.to_owned(), theme.font_id(TextRole::Caption), fg);
            let chip_w = galley.size().x + 12.0;
            let chip = egui::Rect::from_min_size(
                egui::Pos2::new(right - chip_w, rect.center().y - 9.0),
                Vec2::new(chip_w, 18.0),
            );
            painter.rect_filled(chip, egui::CornerRadius::same(9), bg);
            painter.rect_stroke(
                chip,
                egui::CornerRadius::same(9),
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            painter.galley(
                egui::Pos2::new(
                    chip.center().x - galley.size().x / 2.0,
                    chip.center().y - galley.size().y / 2.0,
                ),
                galley,
                fg,
            );
            right = chip.left() - 8.0;
        }
        if let Some(trailing) = self.trailing {
            let galley = ui.painter().layout_no_wrap(
                trailing.to_owned(),
                theme.font_id(TextRole::Caption),
                theme.palette.label_tertiary,
            );
            painter.galley(
                egui::Pos2::new(
                    right - galley.size().x,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                theme.palette.label_tertiary,
            );
        }
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        let selected = self.selected;
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::ListItem, enabled, selected, self.title)
        });
        response
    }
}
