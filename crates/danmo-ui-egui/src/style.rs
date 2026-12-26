//! Translate design tokens into an `egui::Style`.

use egui::epaint::{CornerRadius, Margin, Shadow};
use egui::style::{Selection, WidgetVisuals};
use egui::{Stroke, Style, TextStyle, Vec2};

use danmo_ui_core::{TextRole, Theme};

pub fn make_style(theme: &Theme) -> Style {
    let mut style = Style {
        visuals: if theme.mode.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        },
        ..Default::default()
    };

    let p = &theme.palette;
    let radius = CornerRadius::same(theme.radius.button);

    let noninteractive = WidgetVisuals {
        bg_fill: p.bg_base,
        weak_bg_fill: p.bg_base,
        bg_stroke: Stroke::new(1.0, p.border_subtle),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, p.label_secondary),
        expansion: 0.0,
    };
    let inactive = WidgetVisuals {
        bg_fill: p.fill_secondary,
        weak_bg_fill: p.fill_secondary,
        bg_stroke: Stroke::new(1.0, p.border_subtle),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, p.label_primary),
        expansion: 0.0,
    };
    let hovered = WidgetVisuals {
        bg_fill: p.fill_tertiary,
        weak_bg_fill: p.fill_tertiary,
        bg_stroke: Stroke::new(1.0, p.border),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, p.label_primary),
        expansion: 1.0,
    };
    let active = WidgetVisuals {
        bg_fill: p.fill_quaternary,
        weak_bg_fill: p.fill_quaternary,
        bg_stroke: Stroke::new(1.0, p.border),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, p.label_primary),
        expansion: 0.0,
    };
    let open = WidgetVisuals {
        bg_fill: p.fill_tertiary,
        weak_bg_fill: p.fill_tertiary,
        bg_stroke: Stroke::new(1.0, p.border),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, p.label_primary),
        expansion: 0.0,
    };

    let visuals = &mut style.visuals;
    visuals.dark_mode = theme.mode.is_dark();
    visuals.override_text_color = Some(p.label_primary);
    visuals.weak_text_color = Some(p.label_tertiary);
    visuals.widgets.noninteractive = noninteractive;
    visuals.widgets.inactive = inactive;
    visuals.widgets.hovered = hovered;
    visuals.widgets.active = active;
    // Panel resize uses the resize cursor as its affordance; a full-height
    // highlight line reads as a stray separator across the workspace.
    visuals.widgets.hovered.fg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::NONE;
    visuals.widgets.open = open;
    visuals.selection = Selection {
        bg_fill: p.accent_tint_strong,
        stroke: Stroke::new(1.0, p.accent),
    };
    visuals.hyperlink_color = p.accent_text;
    visuals.faint_bg_color = p.surface_inset;
    visuals.extreme_bg_color = p.bg_base;
    visuals.text_edit_bg_color = Some(p.fill_secondary);
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.danger;
    visuals.window_fill = p.bg_elevated;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::same(theme.radius.card);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: p.shadow,
    };
    visuals.menu_corner_radius = CornerRadius::same(theme.radius.menu);
    visuals.panel_fill = p.bg_page;
    visuals.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: p.shadow,
    };
    visuals.window_highlight_topmost = false;

    style.spacing.item_spacing = Vec2::new(theme.spacing.sm, theme.spacing.sm);
    style.spacing.button_padding = Vec2::new(
        theme.spacing.control_padding_x,
        theme.spacing.control_padding_y,
    );
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.indent = 16.0;
    style.spacing.slider_width = 160.0;
    style.spacing.combo_width = 180.0;
    // Scrollbar style system: token-driven thumb colours and a 4 pt floating
    // pill in an 8 pt gutter. egui uses `bar_width` as both the hit target and
    // the hover width, so the visible thumb goes 4 -> 6 on hover rather than
    // changing colour only; it never grows to the old 10 pt.
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.floating_allocated_width = 2.0;
    style.spacing.scroll.handle_min_length = 24.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.spacing.scroll.content_margin = Margin::same(0);
    style.spacing.scroll.dormant_handle_opacity = 0.45;
    style.spacing.scroll.active_handle_opacity = 0.7;
    style.spacing.scroll.interact_handle_opacity = 1.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.0;

    // Scroll handles read `bg_fill`; custom widgets paint their own surfaces.
    visuals.widgets.inactive.bg_fill = p.scrollbar_thumb;
    visuals.widgets.hovered.bg_fill = p.scrollbar_thumb_hover;
    visuals.widgets.active.bg_fill = p.scrollbar_thumb_hover;

    style.text_styles = [
        (TextStyle::Small, theme.font_id(TextRole::Caption)),
        (TextStyle::Body, theme.font_id(TextRole::Body)),
        (TextStyle::Button, theme.font_id(TextRole::Nav)),
        (TextStyle::Heading, theme.font_id(TextRole::Title)),
        (TextStyle::Monospace, theme.font_id(TextRole::Mono)),
    ]
    .into();

    style.animation_time = theme.motion.normal;
    style.interaction.tooltip_delay = 0.35;
    style.interaction.selectable_labels = true;
    style
}

/// A subtle separator stroke.
pub fn hairline(theme: &Theme) -> Stroke {
    Stroke::new(1.0, theme.palette.border_hairline)
}

pub fn card_shadow(theme: &Theme) -> Shadow {
    Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: theme.palette.shadow,
    }
}
