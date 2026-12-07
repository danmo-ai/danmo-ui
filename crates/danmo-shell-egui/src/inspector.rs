//! Right-hand inspector panel with collapsible sections and property rows.

use egui::{CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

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
    let theme = ui.danmo_theme();
    let id = ui.make_persistent_id(("danmo-inspector-section", id_salt));
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(true);

    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    if response.clicked() {
        open = !open;
        ui.data_mut(|data| data.insert_temp(id, open));
    }
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(theme.radius.button),
            theme.palette.surface_inset_hover,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(theme.radius.button),
            Stroke::new(1.5, theme.palette.focus_ring),
            StrokeKind::Inside,
        );
    }
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon.paint(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + 9.0, rect.center().y),
            Vec2::splat(12.0),
        ),
        theme.palette.label_tertiary,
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
