//! Small surface and colour helpers shared by widgets.

use egui::{Color32, CornerRadius, Painter, Rect, Shadow};

use danmo_ui_core::Theme;

/// Scale a (premultiplied) colour's opacity by 0..1.
pub(crate) fn fade(color: Color32, t: f32) -> Color32 {
    if t <= 0.0 {
        Color32::TRANSPARENT
    } else if t >= 1.0 {
        color
    } else {
        color.gamma_multiply(t)
    }
}

/// Paint a near drop shadow (`--v2-elevation-*| near`) beneath a control.
pub(crate) fn near_shadow(painter: &Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
    near_shadow_color(painter, rect, radius, theme.palette.shadow);
}

pub(crate) fn near_shadow_color(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    color: Color32,
) {
    painter.add(
        Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color,
        }
        .as_shape(rect, radius),
    );
}

/// Paint the dark-theme 0.5 pt lit top edge along a raised or filled surface.
pub(crate) fn lit_top_for_theme(
    theme: &Theme,
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    color: Color32,
) {
    if theme.mode.is_dark() {
        lit_top(painter, rect, radius, color);
    }
}

pub(crate) fn lit_top(painter: &Painter, rect: Rect, radius: CornerRadius, color: Color32) {
    if color.a() == 0 {
        return;
    }
    let lit = Rect::from_min_max(
        egui::pos2(rect.left(), rect.top()),
        egui::pos2(rect.right(), rect.top() + 0.5),
    );
    painter
        .with_clip_rect(lit.expand2(egui::vec2(0.0, 1.0)))
        .rect_stroke(
            rect,
            radius,
            egui::Stroke::new(0.5, color),
            egui::StrokeKind::Inside,
        );
}

/// Paint a subtle inner top highlight band from `top` fading out over `extent`,
/// used as a sheen on small controls like switches and slider knobs.
pub(crate) fn sheen_for_theme(
    theme: &Theme,
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    top: Color32,
    extent: f32,
) {
    if theme.mode.is_dark() {
        sheen(painter, rect, radius, top, extent);
    }
}

pub(crate) fn sheen(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    top: Color32,
    extent: f32,
) {
    if top.a() == 0 || rect.height() <= 1.0 {
        return;
    }
    let height = extent.min(rect.height() * 0.5);
    let band = Rect::from_min_size(rect.min, egui::vec2(rect.width(), height));
    let corners = CornerRadius {
        nw: radius.nw,
        ne: radius.ne,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(band, corners, top.gamma_multiply(0.75));
}

/// A disabled control is painted at 50% opacity.
pub(crate) fn dim(color: Color32) -> Color32 {
    color.gamma_multiply(0.5)
}
