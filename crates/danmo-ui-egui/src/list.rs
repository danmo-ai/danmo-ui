//! Selection rows for sidebars, lists and pickers.

use egui::{CursorIcon, Response, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, Icon, TextRole};

use crate::avatar::{Avatar, AvatarKind, AvatarSize};
use crate::feedback::{tone_colors, Badge, Tone};
use crate::theme;

pub struct ListRow<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: Option<Icon>,
    avatar: Option<&'a str>,
    dot: Option<Tone>,
    trailing: Option<&'a str>,
    badge: Option<(&'a str, Tone)>,
    selected: bool,
    neutral_selected: bool,
    source_selected: bool,
    sidebar: bool,
    enabled: bool,
    indent: f32,
    live: bool,
}

impl<'a> ListRow<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            icon: None,
            avatar: None,
            dot: None,
            trailing: None,
            badge: None,
            selected: false,
            neutral_selected: false,
            source_selected: false,
            sidebar: false,
            enabled: true,
            indent: 0.0,
            live: false,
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

    /// A letter avatar before the title, for people / project / provider rows.
    pub fn avatar(mut self, name: &'a str) -> Self {
        self.avatar = Some(name);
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

    /// Use a neutral wash for selection instead of the accent tint.
    pub fn neutral_selected(mut self, neutral: bool) -> Self {
        self.neutral_selected = neutral;
        self
    }

    /// Focused source-list selection: solid accent fill and a contrasting label.
    pub fn source_selected(mut self, source: bool) -> Self {
        self.source_selected = source;
        self
    }

    /// Sidebar navigation row: accent-coloured icon and a semibold title when
    /// selected.
    pub fn sidebar(mut self, sidebar: bool) -> Self {
        self.sidebar = sidebar;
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

    /// The status dot breathes: the row stands for something still running.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let height = if self.subtitle.is_some() {
            spec::row::HEIGHT_TWO_LINE
        } else {
            spec::row::HEIGHT
        };
        let radius = egui::CornerRadius::same(theme.radius.row);
        let active = crate::window_active(ui.ctx());
        let width = ui.available_width();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let hovered = enabled && response.hovered();
        let source_on = self.source_selected && self.selected && enabled && active;
        if source_on {
            ui.painter()
                .rect_filled(rect, radius, theme.palette.accent_fill);
        } else if self.neutral_selected {
            crate::layout::neutral_row_background(
                ui,
                response.id,
                rect,
                self.selected && enabled,
                hovered,
                &theme,
            );
        } else {
            crate::layout::row_background(
                ui,
                response.id,
                rect,
                self.selected && enabled,
                hovered,
                &theme,
            );
        }
        let press_t = if enabled {
            crate::motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.is_pointer_button_down_on(),
                theme.motion.press,
            )
        } else {
            0.0
        };
        if source_on {
            let hover_t = crate::motion::hover(
                ui.ctx(),
                response.id.with("source-hover"),
                hovered,
                theme.motion.hover,
            );
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    rect,
                    radius,
                    crate::paint::fade(
                        theme.palette.overlay_contrast_hover,
                        hover_t * (1.0 - press_t),
                    ),
                );
            }
            if press_t > 0.0 {
                ui.painter().rect_filled(
                    rect,
                    radius,
                    crate::paint::fade(theme.palette.overlay_contrast_pressed, press_t),
                );
            }
        } else if press_t > 0.0 {
            ui.painter().rect_filled(
                rect,
                radius,
                crate::paint::fade(theme.palette.surface_inset_hover, press_t),
            );
        }
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            crate::paint::focus_ring_inside(ui.painter(), rect, radius, &theme);
        }
        let on_source = if source_on {
            theme.palette.label_on_accent
        } else {
            theme.palette.label_primary
        };
        let mut x = rect.left() + spec::row::PAD_X + self.indent;
        if let Some(name) = self.avatar {
            let tile = egui::Rect::from_center_size(
                egui::Pos2::new(x + 14.0, rect.center().y),
                egui::Vec2::splat(28.0),
            );
            let mut avatar_ui = ui.new_child(egui::UiBuilder::new().max_rect(tile).layout(
                egui::Layout::centered_and_justified(egui::Direction::TopDown),
            ));
            Avatar::new(name)
                .kind(AvatarKind::Org)
                .size(AvatarSize::Large)
                .decorative(true)
                .show(&mut avatar_ui);
            x += 36.0;
        }
        if let Some(tone) = self.dot {
            let (_, _, color) = tone_colors(&theme, tone);
            let center = egui::Pos2::new(x + 3.0, rect.center().y);
            if self.live {
                // Needs the Ui (it schedules repaints), so it paints before the
                // painter is borrowed for the rest of the row.
                crate::motion::pulse_dot(ui, center, color, 3.0);
            } else {
                ui.painter().circle_filled(center, 3.0, color);
            }
            x += 12.0;
        }
        let painter = ui.painter();
        if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(x + 8.0, rect.center().y),
                    Vec2::splat(if self.sidebar {
                        spec::control::ICON
                    } else {
                        15.0
                    }),
                ),
                if enabled {
                    if source_on {
                        on_source
                    } else if self.sidebar && active {
                        theme.palette.accent
                    } else if self.sidebar {
                        theme.palette.label_tertiary
                    } else if self.selected {
                        theme.palette.label_primary
                    } else {
                        theme.palette.label_tertiary
                    }
                } else {
                    crate::paint::dim(theme.palette.label_tertiary)
                },
            );
            x += 24.0;
        }

        // Reserve the right-hand badge / trailing first so the title can never
        // paint over them. Measure, then truncate the title to the leftover width.
        let mut right = rect.right() - spec::row::PAD_X;
        let badge_font = theme.font_id(TextRole::Caption);
        let badge = self.badge.map(|(label, tone)| {
            let badge = Badge::new(label).tone(tone);
            let size = badge.measure(painter, &theme);
            right -= size.x + 8.0;
            (badge, size)
        });
        let trailing_color = if source_on {
            on_source
        } else if self.selected {
            theme.palette.label_secondary
        } else {
            theme.palette.label_tertiary
        };
        let trailing_galley = self.trailing.map(|text| {
            let galley =
                painter.layout_no_wrap(text.to_owned(), badge_font.clone(), trailing_color);
            right -= galley.size().x + 8.0;
            galley
        });

        let title_color = if !enabled {
            crate::paint::dim(theme.palette.label_secondary)
        } else if source_on {
            on_source
        } else if self.sidebar && !active {
            theme.palette.label_secondary
        } else if self.selected || self.sidebar {
            theme.palette.label_primary
        } else {
            theme.palette.label_secondary
        };
        let title_font = if self.sidebar && self.selected {
            theme.heading_font(spec::UI.size)
        } else {
            theme.font_id(TextRole::Body)
        };
        let title_max = (right - x - 6.0).max(0.0);
        let title = truncate_galley(painter, self.title, &title_font, title_color, title_max);

        if let Some(subtitle) = self.subtitle {
            painter.galley(
                egui::Pos2::new(x, rect.center().y - title.size().y / 2.0 - 8.0),
                title,
                title_color,
            );
            let subtitle = truncate_galley(
                painter,
                subtitle,
                &theme.font_id(TextRole::Caption),
                trailing_color,
                title_max,
            );
            painter.galley(
                egui::Pos2::new(x, rect.center().y + 8.0 - subtitle.size().y / 2.0),
                subtitle,
                trailing_color,
            );
        } else {
            painter.galley(
                egui::Pos2::new(x, rect.center().y - title.size().y / 2.0),
                title,
                title_color,
            );
        }

        let mut right = rect.right() - spec::row::PAD_X;
        if let Some((badge, size)) = badge {
            let chip = egui::Rect::from_min_size(
                egui::Pos2::new(right - size.x, rect.center().y - size.y / 2.0),
                size,
            );
            if source_on {
                painter.rect_filled(
                    chip,
                    egui::CornerRadius::same(theme.radius.xs),
                    theme.palette.bg_popover,
                );
            }
            badge.paint_at(painter, chip, &theme);
            right = chip.left() - 8.0;
        }
        if let Some(galley) = trailing_galley {
            painter.galley(
                egui::Pos2::new(
                    right - galley.size().x,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                trailing_color,
            );
        }
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if response.clicked() {
            response.request_focus();
        }
        let selected = self.selected;
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::ListItem, enabled, selected, self.title)
        });
        response
    }
}

/// Lay out `text` on one line, ellipsizing to fit `max_width` so it never
/// overlaps a trailing timestamp / badge. Uses per-glyph advances (cheap) rather
/// than re-laying-out the whole string per character.
pub(crate) fn truncate_galley(
    painter: &egui::Painter,
    text: &str,
    font: &egui::FontId,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if full.size().x <= max_width || max_width <= 0.0 {
        return full;
    }
    let ell = '…';
    let ell_w = painter.ctx().fonts_mut(|f| f.glyph_width(font, ell));
    let mut used = 0.0;
    let mut count = 0usize;
    for ch in text.chars() {
        let w = painter.ctx().fonts_mut(|f| f.glyph_width(font, ch));
        if used + w + ell_w > max_width {
            break;
        }
        used += w;
        count += 1;
    }
    let truncated: String = text.chars().take(count).collect();
    painter.layout_no_wrap(format!("{truncated}{ell}"), font.clone(), color)
}
