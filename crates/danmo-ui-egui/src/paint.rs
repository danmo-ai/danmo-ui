//! Shared surface, state and focus painting for widgets.

use egui::{Color32, CornerRadius, Painter, Rect, Response, Shadow, Stroke, StrokeKind, Ui};

use danmo_ui_core::{mix, over, spec, Elevation, Theme};

use crate::motion;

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

/// Fully rounded ends for `rect`.
pub(crate) fn capsule(rect: Rect) -> CornerRadius {
    CornerRadius::same(
        (rect.width().min(rect.height()) / 2.0)
            .ceil()
            .clamp(0.0, 255.0) as u8,
    )
}

/// `radius` clamped to what `rect` can show, then grown or shrunk by `delta`.
pub(crate) fn offset_radius(rect: Rect, radius: CornerRadius, delta: f32) -> CornerRadius {
    let max = rect.width().min(rect.height()) / 2.0;
    let adjust = |r: u8| {
        if r == 0 {
            0
        } else {
            ((r as f32).min(max) + delta).round().clamp(0.0, 255.0) as u8
        }
    };
    CornerRadius {
        nw: adjust(radius.nw),
        ne: adjust(radius.ne),
        sw: adjust(radius.sw),
        se: adjust(radius.se),
    }
}

/// Paint the near drop shadow beneath a control.
pub(crate) fn near_shadow(painter: &Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
    let shadow = theme.elevation(Elevation::Raised).near;
    painter.add(shadow.as_shape(rect, offset_radius(rect, radius, 0.0)));
}

/// Paint both shadow layers of `level` beneath `rect`.
pub fn elevation_shadow(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &Theme,
    level: Elevation,
) {
    let style = theme.elevation(level);
    let radius = offset_radius(rect, radius, 0.0);
    painter.add(style.far.as_shape(rect, radius));
    painter.add(style.near.as_shape(rect, radius));
}

/// An opaque floating surface: popover fill, ring and shadow.
pub fn elevated_frame(theme: &Theme, level: Elevation, radius: u8) -> egui::Frame {
    let style = theme.elevation(level);
    egui::Frame::new()
        .fill(theme.palette.bg_popover)
        .stroke(Stroke::new(1.0, style.ring))
        .corner_radius(CornerRadius::same(radius))
        .shadow(style.far)
}

/// Show `frame` with the near shadow layer of `level` under its far shadow.
pub fn show_elevated<R>(
    ui: &mut Ui,
    frame: egui::Frame,
    theme: &Theme,
    level: Elevation,
    opacity: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let slot = ui.painter().add(egui::Shape::Noop);
    let inner = frame.show(ui, add);
    let mut near: Shadow = theme.elevation(level).near;
    near.color = fade(near.color, opacity);
    ui.painter().set(
        slot,
        near.as_shape(inner.response.rect, frame.corner_radius),
    );
    inner
}

/// The frame shared by menus and select popups.
pub(crate) fn popup_frame(theme: &Theme) -> egui::Frame {
    elevated_frame(theme, Elevation::Floating, spec::menu::RADIUS)
        .inner_margin(egui::Margin::same(spec::menu::INSET as i8))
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
        .rect_stroke(rect, radius, Stroke::new(0.5, color), StrokeKind::Inside);
}

/// A disabled control is painted at 50% opacity.
pub(crate) fn dim(color: Color32) -> Color32 {
    color.gamma_multiply(0.5)
}

/// `color`, dimmed when the control is disabled.
pub(crate) fn enabled_or_dim(color: Color32, enabled: bool) -> Color32 {
    if enabled {
        color
    } else {
        dim(color)
    }
}

/// `ink` painted on `fill` inside a disabled control. The pair is composited
/// first and faded once, so overlapping layers do not darken each other.
pub(crate) fn disabled_on(ink: Color32, fill: Color32, backdrop: Color32) -> Color32 {
    let surface = over(fill, backdrop);
    let group = over(ink, surface);
    mix(backdrop, group, 0.5)
}

/// Animated interaction state of one control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Interaction {
    pub hover: f32,
    pub press: f32,
}

impl Interaction {
    pub fn of(ui: &Ui, response: &Response, enabled: bool, theme: &Theme) -> Self {
        if !enabled {
            return Self::default();
        }
        let ctx = ui.ctx();
        Self {
            hover: motion::hover(
                ctx,
                response.id.with("hover"),
                response.hovered(),
                theme.motion.hover,
            ),
            press: motion::press(
                ctx,
                response.id.with("press"),
                response.is_pointer_button_down_on(),
                theme.motion.press,
            ),
        }
    }

    /// Cross-fade from `rest` through `hover` to `press`.
    pub fn blend(&self, rest: Color32, hover: Color32, press: Color32) -> Color32 {
        mix(mix(rest, hover, self.hover), press, self.press)
    }

    /// Fill of a neutral filled control.
    pub fn control_fill(&self, theme: &Theme) -> Color32 {
        let p = &theme.palette;
        self.blend(p.control_fill, p.control_fill_hover, p.control_fill_pressed)
    }

    /// Overlay of a ghost control or row.
    pub fn ghost_fill(&self, theme: &Theme) -> Color32 {
        let p = &theme.palette;
        self.blend(Color32::TRANSPARENT, p.surface_inset, p.surface_inset_hover)
    }
}

/// Keyboard focus ring outside `rect`, concentric with its corners.
pub fn focus_ring(painter: &Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
    let gap = spec::control::FOCUS_OFFSET;
    painter.rect_stroke(
        rect.expand(gap),
        offset_radius(rect, radius, gap),
        Stroke::new(spec::control::FOCUS_WIDTH, theme.palette.focus_ring),
        StrokeKind::Outside,
    );
}

/// Keyboard focus ring inside `rect`, for flush or clipped rows.
pub fn focus_ring_inside(painter: &Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(spec::control::FOCUS_WIDTH, theme.palette.focus_ring),
        StrokeKind::Inside,
    );
}

/// Soft halo around a focused text field.
pub(crate) fn focus_halo(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    color: Color32,
    t: f32,
) {
    if t <= 0.0 {
        return;
    }
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(spec::control::FOCUS_HALO, fade(color, 0.3 * t)),
        StrokeKind::Outside,
    );
}

/// Fill of a text field. `quiet` fields sit in a neutral wash.
pub(crate) fn field_fill(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &Theme,
    quiet: bool,
    enabled: bool,
    hover: f32,
) {
    let p = &theme.palette;
    let fill = if quiet {
        mix(p.control_fill, p.control_fill_hover, hover * 0.6)
    } else {
        p.bg_field
    };
    painter.rect_filled(rect, radius, enabled_or_dim(fill, enabled));
}

/// Border and focus halo of a text field.
#[allow(clippy::too_many_arguments)]
pub(crate) fn field_border(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &Theme,
    quiet: bool,
    enabled: bool,
    invalid: bool,
    hover: f32,
    focus: f32,
) {
    let p = &theme.palette;
    let rest = if quiet {
        Color32::TRANSPARENT
    } else {
        mix(p.border, p.border_strong, 0.5 + 0.5 * hover)
    };
    let accent = if invalid { p.danger } else { p.focus_ring };
    let color = if invalid {
        p.danger
    } else {
        mix(rest, accent, focus)
    };
    focus_halo(painter, rect, radius, accent, focus);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, enabled_or_dim(color, enabled)),
        StrokeKind::Inside,
    );
}

/// Solid accent fill under interaction.
pub(crate) fn accent_state(theme: &Theme, state: Interaction) -> Color32 {
    let p = &theme.palette;
    state.blend(
        p.accent_fill,
        over(p.overlay_contrast_hover, p.accent_fill),
        over(p.overlay_contrast_pressed, p.accent_fill),
    )
}

/// Paint the body of a checkbox or radio and return the ink for its mark.
/// Disabled controls stay neutral.
pub(crate) fn choice_body(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &Theme,
    state: Interaction,
    on: f32,
    enabled: bool,
) -> Color32 {
    let p = &theme.palette;
    if !enabled {
        let fill = disabled_on(p.control_fill_pressed, Color32::TRANSPARENT, p.bg_page);
        painter.rect_filled(rect, radius, fill);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, dim(p.border_strong)),
            StrokeKind::Inside,
        );
        return disabled_on(p.label_primary, p.control_fill_pressed, p.bg_page);
    }
    let on_fill = accent_state(theme, state);
    painter.rect_filled(rect, radius, mix(state.control_fill(theme), on_fill, on));
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, mix(p.border_strong, on_fill, on)),
        StrokeKind::Inside,
    );
    fade(p.label_on_accent, on)
}

/// Raised thumb of a segmented control or pill tabs.
pub(crate) fn segment_thumb(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &Theme,
    enabled: bool,
) {
    let p = &theme.palette;
    if enabled {
        near_shadow(painter, rect, radius, theme);
        painter.rect_filled(rect, radius, p.bg_segment);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(0.5, p.border_subtle),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(
            rect,
            radius,
            disabled_on(p.bg_segment, Color32::TRANSPARENT, p.bg_page),
        );
    }
}

/// Knob rectangle of a slider, growing slightly under the pointer.
pub(crate) fn slider_knob(center: egui::Pos2, hover: f32, press: f32) -> Rect {
    let grow = hover + press;
    Rect::from_center_size(
        center,
        egui::vec2(
            spec::choice::KNOB_WIDTH + grow,
            spec::choice::KNOB_HEIGHT + grow,
        ),
    )
}

/// Paint one run of a slider track.
pub(crate) fn slider_track(painter: &Painter, rect: Rect, color: Color32) {
    painter.rect_filled(rect, capsule(rect), color);
}

/// Colour of the filled run of a slider track.
pub(crate) fn slider_fill(theme: &Theme, press: f32, enabled: bool) -> Color32 {
    let p = &theme.palette;
    if enabled {
        mix(p.accent, p.accent_pressed, press)
    } else {
        p.control_fill_pressed
    }
}

/// The white knob of a switch or slider.
pub(crate) fn knob(painter: &Painter, rect: Rect, theme: &Theme, enabled: bool) {
    let radius = capsule(rect);
    let p = &theme.palette;
    if enabled {
        near_shadow(painter, rect, radius, theme);
        painter.rect_filled(rect, radius, p.switch_thumb);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(0.5, p.shadow),
            StrokeKind::Outside,
        );
    } else {
        painter.rect_filled(
            rect,
            radius,
            disabled_on(p.switch_thumb, p.track_fill, p.bg_page),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_radius_follows_the_offset() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 28.0));
        assert_eq!(
            offset_radius(rect, CornerRadius::same(6), 1.0),
            CornerRadius::same(7)
        );
        assert_eq!(
            offset_radius(rect, CornerRadius::same(255), 1.0),
            CornerRadius::same(15)
        );
        assert_eq!(
            offset_radius(rect, CornerRadius::ZERO, 1.0),
            CornerRadius::ZERO
        );
    }

    #[test]
    fn disabled_layers_fade_once() {
        let out = disabled_on(Color32::WHITE, Color32::BLACK, Color32::BLACK);
        assert!((out.r() as i32 - 128).abs() <= 1);
        assert_eq!(out.a(), 255);
    }

    #[test]
    fn press_overrides_hover() {
        let state = Interaction {
            hover: 1.0,
            press: 1.0,
        };
        assert_eq!(
            state.blend(Color32::BLACK, Color32::RED, Color32::WHITE),
            Color32::WHITE
        );
    }
}
