//! Badges, notices, progress and spinners.

use std::borrow::Cow;

use egui::{
    Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{spec, Icon, TextRole, Theme};

use crate::{motion, paint, theme, ThemeExt};

/// Semantic tone shared by badges, notices and progress bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn tone_colors(theme: &Theme, tone: Tone) -> (Color32, Color32, Color32) {
    let p = &theme.palette;
    match tone {
        Tone::Neutral => (p.surface_inset, p.border_subtle, p.label_secondary),
        Tone::Accent => (p.accent_surface, p.accent_border, p.accent_text),
        Tone::Success => (p.success_surface, p.success_border, p.success),
        Tone::Warning => (p.warning_surface, p.warning_border, p.warning),
        Tone::Danger => (p.danger_surface, p.danger_border, p.danger),
    }
}

/// A small pill used for statuses, counts and labels.
#[derive(Clone, Debug)]
pub struct Badge<'a> {
    label: Cow<'a, str>,
    tone: Tone,
    icon: Option<Icon>,
    dot: bool,
    bordered: bool,
}

impl<'a> Badge<'a> {
    pub fn new(label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            icon: None,
            dot: false,
            bordered: true,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (_tone_bg, _border, tone_fg) = tone_colors(&theme, self.tone);
        // Tag: 16 pt tall, 2 pt corners, 4 pt side padding, 11/530.
        // Borderless semantic tags sit directly on the timeline: neutral ink,
        // transparent background and only the status dot / icon carrying tone.
        let semantic = self.tone != Tone::Neutral;
        let bg = if semantic && !self.bordered {
            Color32::TRANSPARENT
        } else {
            theme.palette.bg_elevated
        };
        let fg = if semantic {
            tone_fg
        } else {
            theme.palette.label_secondary
        };
        let text_fg = theme.palette.label_secondary;
        let border = theme.palette.border_subtle;
        let show_dot = self.dot || (semantic && self.icon.is_none());
        let font = theme.medium_font(spec::UI_MICRO.size);
        let galley = ui
            .painter()
            .layout_no_wrap(self.label.to_string(), font, text_fg);
        let dot_w = if show_dot { 6.0 + 4.0 } else { 0.0 };
        let icon_w = if self.icon.is_some() { 12.0 + 4.0 } else { 0.0 };
        let pad = 4.0;
        let width = pad * 2.0 + dot_w + icon_w + galley.size().x;
        let height = 16.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let radius = CornerRadius::same(2);
        let painter = ui.painter();
        painter.rect_filled(rect, radius, bg);
        if self.bordered {
            painter.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
        }
        let mut x = rect.left() + pad;
        if show_dot {
            painter.circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, fg);
            x += dot_w;
        }
        if let Some(icon) = self.icon {
            icon.paint(
                painter,
                Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(12.0)),
                fg,
            );
            x += icon_w;
        }
        painter.galley(
            Pos2::new(x, rect.center().y - galley.size().y / 2.0),
            galley,
            text_fg,
        );
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, self.label.as_ref()));
        response
    }
}

/// Small coloured dot with a soft halo.
pub struct StatusDot {
    tone: Tone,
    size: f32,
    halo: bool,
}

impl Default for StatusDot {
    fn default() -> Self {
        Self {
            tone: Tone::Neutral,
            size: 7.0,
            halo: true,
        }
    }
}

impl StatusDot {
    pub fn new(tone: Tone) -> Self {
        Self {
            tone,
            ..Default::default()
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn halo(mut self, halo: bool) -> Self {
        self.halo = halo;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = ui.danmo_theme();
        let (_, _, color) = tone_colors(&theme, self.tone);
        let extent = self.size + 6.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(extent), Sense::hover());
        let painter = ui.painter();
        if self.halo {
            painter.circle_filled(
                rect.center(),
                extent / 2.0,
                color.gamma_multiply(28.0 / 255.0),
            );
        }
        painter.circle_filled(rect.center(), self.size / 2.0, color);
        response
    }
}

/// A keyboard shortcut chip.
pub fn kbd(ui: &mut Ui, shortcut: impl Into<String>) -> Response {
    let theme = ui.danmo_theme();
    let text = shortcut.into();
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        theme.font_id(TextRole::MonoSmall),
        theme.palette.label_tertiary,
    );
    let width = galley.size().x + 10.0;
    let height = 18.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), theme.palette.surface_inset);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, theme.palette.border_subtle),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        theme.palette.label_tertiary,
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text.as_str()));
    response
}

/// Inline callout for info, warnings and errors.
#[derive(Clone, Debug)]
pub struct Notice<'a> {
    title: &'a str,
    body: Option<&'a str>,
    tone: Tone,
    icon: Option<Icon>,
}

impl<'a> Notice<'a> {
    pub fn info(title: &'a str) -> Self {
        Self {
            title,
            body: None,
            tone: Tone::Accent,
            icon: Some(Icon::Info),
        }
    }

    pub fn warning(title: &'a str) -> Self {
        Self {
            title,
            body: None,
            tone: Tone::Warning,
            icon: Some(Icon::Alert),
        }
    }

    pub fn danger(title: &'a str) -> Self {
        Self {
            title,
            body: None,
            tone: Tone::Danger,
            icon: Some(Icon::Alert),
        }
    }

    pub fn success(title: &'a str) -> Self {
        Self {
            title,
            body: None,
            tone: Tone::Success,
            icon: Some(Icon::Check),
        }
    }

    pub fn body(mut self, body: &'a str) -> Self {
        self.body = Some(body);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = ui.danmo_theme();
        let (bg, border, fg) = tone_colors(&theme, self.tone);
        let frame = egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(12, 10));
        let inner = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(icon) = self.icon {
                    icon.paint(
                        ui.painter(),
                        Rect::from_min_size(ui.cursor().min, Vec2::splat(16.0)),
                        fg,
                    );
                    ui.add_space(20.0);
                }
                ui.vertical(|ui| {
                    ui.label(
                        crate::rich_text(
                            &theme,
                            TextRole::Nav,
                            theme.palette.label_primary,
                            self.title,
                        )
                        .strong(),
                    );
                    if let Some(body) = self.body {
                        ui.add_space(2.0);
                        ui.label(crate::rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_secondary,
                            body,
                        ));
                    }
                });
            });
        });
        inner
            .response
            .widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, self.title));
        inner.response
    }
}

/// A slim progress bar. `fraction` is clamped to 0..=1.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    fraction: f32,
    tone: Tone,
    width: Option<f32>,
    height: f32,
}

impl Progress {
    pub fn new(fraction: f32) -> Self {
        Self {
            fraction,
            tone: Tone::Accent,
            width: None,
            height: 5.0,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (_, _, fg) = tone_colors(&theme, self.tone);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, self.height), Sense::hover());
        let radius = CornerRadius::same((self.height / 2.0).round() as u8);
        let fraction = motion::spring(
            ui.ctx(),
            response.id.with("progress-anim"),
            self.fraction.clamp(0.0, 1.0),
            danmo_ui_core::motion::SMOOTH,
        )
        .clamp(0.0, 1.0);
        let painter = ui.painter();
        painter.rect_filled(rect, radius, theme.palette.fill_secondary);
        if fraction > 0.0 {
            let filled =
                Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height()));
            painter.rect_filled(filled, radius, fg);
            paint::lit_top_for_theme(&theme, painter, filled, radius, theme.palette.elevation_lit);
        }
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::ProgressIndicator,
                true,
                format!("{:.0}%", fraction * 100.0),
            )
        });
        response
    }
}

/// A small animated spinner.
#[derive(Clone, Copy, Debug)]
pub struct Spinner {
    size: f32,
    color: Option<Color32>,
}

impl Default for Spinner {
    fn default() -> Self {
        Self {
            size: 16.0,
            color: None,
        }
    }
}

impl Spinner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let color = self.color.unwrap_or(theme.palette.label_secondary);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        spinner_at(ui, rect.center().x, rect.center().y, self.size, color);
        response
    }
}

/// Paint a spinner arc at a given centre (also used inside buttons).
pub(crate) fn spinner_at(ui: &Ui, cx: f32, cy: f32, size: f32, color: Color32) {
    let reduced = motion::reduce_motion(ui.ctx());
    let time = if reduced { 0.0 } else { ui.input(|i| i.time) };
    let width = (size / 16.0 * 2.0).clamp(1.25, 3.0);
    let radius = (size * 0.5 - width * 0.5).max(1.0);
    let center = Pos2::new(cx, cy);
    // The reference loader turns once every 900 ms with a third-ring arc over
    // a 20% track and round caps.
    let start = (time * (std::f64::consts::TAU / 0.9)) as f32;
    let sweep = std::f32::consts::TAU / 3.0;
    let segments = 32;
    let points: Vec<Pos2> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let angle = start + sweep * t;
            center + Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect();
    let painter = ui.painter();
    // A dim track makes the spinner readable on dark backgrounds.
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(width, color.gamma_multiply(0.2)),
    );
    painter.add(egui::Shape::line(points.clone(), Stroke::new(width, color)));
    let cap = width * 0.5;
    painter.circle_filled(points[0], cap, color);
    painter.circle_filled(*points.last().unwrap(), cap, color);
    if !reduced {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// A numeric notification badge anchored to the top-right corner of its content.
///
/// Values above `max` render as `"{max}+"`. The badge is decorative: the
/// content keeps its own accessible name.
pub struct CountBadge {
    value: u32,
    max: u32,
    hidden: bool,
    show_zero: bool,
    tone: Tone,
}

impl CountBadge {
    pub fn new(value: u32) -> Self {
        Self {
            value,
            max: 99,
            hidden: false,
            show_zero: false,
            tone: Tone::Danger,
        }
    }

    /// Largest value shown verbatim; anything above renders as `"{max}+"`.
    pub fn max(mut self, max: u32) -> Self {
        self.max = max.max(1);
        self
    }

    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Render `0` instead of hiding the badge (hidden by default).
    pub fn show_zero(mut self, show_zero: bool) -> Self {
        self.show_zero = show_zero;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Text shown inside the badge, if visible.
    pub fn label(&self) -> Option<String> {
        if self.hidden || (self.value == 0 && !self.show_zero) {
            return None;
        }
        Some(if self.value > self.max {
            format!("{}+", self.max)
        } else {
            self.value.to_string()
        })
    }

    /// Draw `content`, then overlay the badge on its top-right corner.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let inner = ui.scope(content);
        let Some(text) = self.label() else {
            return inner;
        };
        let theme = theme(ui.ctx());
        let (fill, fg) = match self.tone {
            Tone::Danger => (
                theme.palette.danger,
                theme.palette.ink_on(theme.palette.danger),
            ),
            Tone::Warning => (
                theme.palette.warning,
                theme.palette.ink_on(theme.palette.warning),
            ),
            Tone::Success => (
                theme.palette.success,
                theme.palette.ink_on(theme.palette.success),
            ),
            Tone::Accent => (theme.palette.accent_fill, theme.palette.label_on_accent),
            Tone::Neutral => (theme.palette.fill_tertiary, theme.palette.label_primary),
        };
        let font = theme.font_id(TextRole::Caption);
        let galley = ui.painter().layout_no_wrap(text, font, fg);
        let width = (galley.size().x + 10.0).max(18.0);
        let height = 18.0;
        let rect = inner.response.rect;
        let center = Pos2::new(rect.right() - width * 0.1, rect.top() + height * 0.1);
        let chip = Rect::from_center_size(center, Vec2::new(width, height));
        let painter = ui.painter().with_clip_rect(ui.clip_rect().expand(32.0));
        painter.rect_filled(
            chip.expand(2.0),
            CornerRadius::same(theme.radius.pill),
            theme.palette.bg_elevated,
        );
        painter.rect_filled(chip, CornerRadius::same(theme.radius.pill), fill);
        painter.galley(
            Pos2::new(
                chip.center().x - galley.size().x / 2.0,
                chip.center().y - galley.size().y / 2.0,
            ),
            galley,
            fg,
        );
        inner
    }
}

/// A compact `+N / −N` change count (rune's `DiffChanges` compact form).
pub struct DiffChanges {
    added: u32,
    removed: u32,
    compact: bool,
}

impl DiffChanges {
    pub fn new(added: u32, removed: u32) -> Self {
        Self {
            added,
            removed,
            compact: true,
        }
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (add_font, del_font): (egui::FontId, egui::FontId) = if self.compact {
            (theme.small_font(), theme.small_font())
        } else {
            (theme.font_id(TextRole::Mono), theme.font_id(TextRole::Mono))
        };
        let add = ui.painter().layout_no_wrap(
            format!("+{}", self.added),
            add_font,
            theme.palette.diff_add,
        );
        let del = ui.painter().layout_no_wrap(
            format!("−{}", self.removed),
            del_font,
            theme.palette.diff_del,
        );
        let gap = 8.0;
        let add_w = add.size().x;
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(add_w + gap + del.size().x, add.size().y.max(del.size().y)),
            Sense::hover(),
        );
        let painter = ui.painter();
        let y = rect.center().y - add.size().y / 2.0;
        painter.galley(egui::Pos2::new(rect.left(), y), add, theme.palette.diff_add);
        painter.galley(
            egui::Pos2::new(
                rect.left() + add_w + gap,
                rect.center().y - del.size().y / 2.0,
            ),
            del,
            theme.palette.diff_del,
        );
        response
    }
}

/// A compact circular progress ring (rune's `ProgressCircle`).
pub struct ProgressCircle {
    progress: f32,
    size: f32,
    width: f32,
}

impl ProgressCircle {
    pub fn new(progress: f32) -> Self {
        Self {
            progress: progress.clamp(0.0, 1.0),
            size: 14.0,
            width: 1.5,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        let progress = motion::spring(
            ui.ctx(),
            response.id.with("progress-anim"),
            self.progress,
            danmo_ui_core::motion::SMOOTH,
        )
        .clamp(0.0, 1.0);
        let center = rect.center();
        let radius = self.size / 2.0 - self.width / 2.0;
        let painter = ui.painter();
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(self.width, theme.palette.fill_quaternary),
        );
        if progress > 0.0 {
            let segments = 48;
            let sweep = std::f32::consts::TAU * progress;
            let points: Vec<egui::Pos2> = (0..=segments)
                .map(|i| {
                    let t = i as f32 / segments as f32;
                    let angle = -std::f32::consts::FRAC_PI_2 + sweep * t;
                    center + Vec2::new(angle.cos(), angle.sin()) * radius
                })
                .collect();
            painter.add(egui::Shape::line(
                points,
                Stroke::new(self.width, theme.palette.label_secondary),
            ));
        }
        response
    }
}

/// A shimmering line of text for streaming/loading states.
pub struct TextShimmer<'a> {
    text: &'a str,
    size: f32,
}

impl<'a> TextShimmer<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            size: spec::UI.size,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let reduced = motion::reduce_motion(ui.ctx());
        let alpha = if reduced {
            0.85
        } else {
            let time = ui.input(|i| i.time);
            0.725 + 0.275 * (time * 3.0).sin() as f32
        };
        let color = theme.palette.label_secondary.gamma_multiply(alpha);
        let galley =
            ui.painter()
                .layout_no_wrap(self.text.to_owned(), theme.medium_font(self.size), color);
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        ui.painter().galley(rect.min, galley, color);
        if !reduced {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        response
    }
}

#[cfg(test)]
mod count_badge_tests {
    use super::*;

    #[test]
    fn label_caps_at_max() {
        assert_eq!(CountBadge::new(3).label().as_deref(), Some("3"));
        assert_eq!(CountBadge::new(99).max(99).label().as_deref(), Some("99"));
        assert_eq!(CountBadge::new(100).max(99).label().as_deref(), Some("99+"));
        assert_eq!(CountBadge::new(5).hidden(true).label(), None);
        assert_eq!(CountBadge::new(0).label(), None);
        assert_eq!(
            CountBadge::new(0).show_zero(true).label().as_deref(),
            Some("0")
        );
    }
}
