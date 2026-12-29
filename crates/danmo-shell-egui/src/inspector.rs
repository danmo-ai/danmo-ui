//! Right-hand inspector panel with collapsible sections and property rows.

use egui::{CornerRadius, CursorIcon, Response, Sense, Ui, Vec2};

use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{rich_text, ThemeExt};

/// Inspector header + body. The caller owns the panel itself, e.g.
/// `egui::SidePanel::right("inspector").show(ctx, |ui| Inspector::new(..).show(ui, ..))`.
pub struct Inspector<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
}

impl<'a> Inspector<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn show<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
        let theme = ui.danmo_theme();
        ui.add_space(2.0);
        ui.label(rich_text(
            &theme,
            TextRole::Title,
            theme.palette.label_primary,
            self.title,
        ));
        if let Some(subtitle) = self.subtitle {
            ui.add_space(2.0);
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_tertiary,
                subtitle,
            ));
        }
        ui.add_space(12.0);
        content(ui)
    }
}

/// A collapsible inspector section. Expansion state is stored per `id_salt`.
pub fn inspector_section<R>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    inspector_section_default(ui, id_salt, title, true, content)
}

/// Section with an explicit initial expansion; later toggles persist per id.
pub fn inspector_section_default<R>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    default_open: bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let theme = ui.danmo_theme();
    let id = ui.make_persistent_id(("danmo-inspector-section", id_salt));
    let mut open = ui
        .data(|data| data.get_temp::<bool>(id))
        .unwrap_or(default_open);

    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), danmo_ui_core::spec::row::HEIGHT),
        Sense::click(),
    );
    if response.clicked() {
        open = !open;
        ui.data_mut(|data| data.insert_temp(id, open));
    }
    let hover_t = danmo_ui_egui::motion::hover(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered(),
        theme.motion.hover,
    );
    if hover_t > 0.0 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(theme.radius.row),
            theme.palette.surface_inset.gamma_multiply(hover_t),
        );
    }
    if danmo_ui_egui::focus_ring_visible(ui, response.has_focus()) {
        danmo_ui_egui::paint::focus_ring_inside(
            ui.painter(),
            rect,
            CornerRadius::same(theme.radius.row),
            &theme,
        );
    }
    let turn =
        danmo_ui_egui::motion::toggle(ui.ctx(), id.with("chevron"), open, theme.motion.control);
    Icon::ChevronRight.paint_rotated(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + 9.0, rect.center().y),
            Vec2::splat(12.0),
        ),
        theme.palette.label_tertiary,
        turn * std::f32::consts::FRAC_PI_2,
    );
    let galley = ui.painter().layout_no_wrap(
        title.to_owned(),
        theme.font_id(TextRole::Caption),
        theme.palette.label_secondary,
    );
    ui.painter().galley(
        egui::Pos2::new(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        theme.palette.label_secondary,
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
    let _ = response.on_hover_cursor(CursorIcon::PointingHand);

    if open {
        ui.add_space(2.0);
        let inner = content(ui);
        ui.add_space(8.0);
        Some(inner)
    } else {
        None
    }
}

/// Label/value row for inspector metadata.
pub fn property(ui: &mut Ui, label: &str, value: &str) -> Response {
    danmo_ui_egui::layout::property_row(ui, label, value)
}

/// Alias with the inspector-specific name.
pub fn inspector_kv(ui: &mut Ui, label: &str, value: &str) -> Response {
    property(ui, label, value)
}

/// A list of label/value rows with a subtle separator between entries.
pub fn inspector_list(ui: &mut Ui, rows: &[(&str, &str)]) {
    let theme = ui.danmo_theme();
    for (index, (label, value)) in rows.iter().enumerate() {
        if index > 0 {
            let width = ui.available_width();
            let (rect, _) =
                ui.allocate_exact_size(egui::Vec2::new(width, 1.0), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                theme.palette.border_hairline,
            );
        }
        property(ui, label, value);
        ui.add_space(4.0);
    }
}

/// A tinted callout for a successful or risky state inside an inspector.
pub fn inspector_callout(ui: &mut Ui, tone: danmo_ui_egui::Tone, title: &str, body: &str) {
    let theme = ui.danmo_theme();
    let (fill, border, accent) = danmo_ui_egui::feedback::tone_colors(&theme, tone);
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, border.gamma_multiply(0.6)))
        .corner_radius(egui::CornerRadius::same(theme.radius.control))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(rich_text(&theme, TextRole::Caption, accent, title));
            ui.add_space(2.0);
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                body,
            ));
        });
}

/// A small status line with a coloured dot.
pub fn status_line(ui: &mut Ui, tone: danmo_ui_egui::Tone, label: &str, detail: &str) -> Response {
    let theme = ui.danmo_theme();
    ui.horizontal(|ui| {
        danmo_ui_egui::StatusDot::new(tone).show(ui);
        let response = ui.label(rich_text(
            &theme,
            TextRole::Caption,
            theme.palette.label_secondary,
            label,
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_tertiary,
                detail,
            ));
        });
        response
    })
    .inner
}

/// Muted empty-state text for an inspector section.
pub fn inspector_empty(ui: &mut Ui, message: &str) -> Response {
    let theme = ui.danmo_theme();
    ui.label(rich_text(
        &theme,
        TextRole::Caption,
        theme.palette.label_tertiary,
        message,
    ))
}

/// Vertical group with a tighter gap than the default spacing.
pub fn inspector_stack<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        add(ui)
    })
    .inner
}
