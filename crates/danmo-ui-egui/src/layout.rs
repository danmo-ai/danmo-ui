//! Structural layout: cards, section headers, toolbars, dividers and empty states.

use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{Icon, TextRole, Theme};

use crate::{rich_text, theme, ThemeExt};

/// Rounded workspace surface shared by AI productivity shells.
///
/// Product layouts choose their own columns and resizing; this type only owns
/// the themed card chrome, spacing and optional floating elevation.
#[derive(Clone, Copy, Debug)]
pub struct WorkspacePane {
    compact: bool,
    floating: bool,
    column: bool,
    border: bool,
    fill: Option<egui::Color32>,
    inner_margin: egui::Margin,
    outer_margin: egui::Margin,
}

impl WorkspacePane {
    pub fn new() -> Self {
        Self {
            compact: false,
            floating: false,
            column: false,
            border: true,
            fill: None,
            inner_margin: egui::Margin::symmetric(10, 8),
            outer_margin: egui::Margin::symmetric(8, 8),
        }
    }

    /// Narrow rail chrome with a smaller footprint.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Elevated surface for floating composers and other overlay controls.
    pub fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Full-bleed shell column. No card radius, outer gap, or boxed border.
    pub fn column(mut self, column: bool) -> Self {
        self.column = column;
        if column {
            self.border = false;
            self.outer_margin = egui::Margin::ZERO;
        }
        self
    }

    pub fn border(mut self, border: bool) -> Self {
        self.border = border;
        self
    }

    /// Override the surface fill (e.g. the composer's `layer-01` / `bg-base`).
    pub fn fill(mut self, fill: egui::Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn padding(mut self, horizontal: i8, vertical: i8) -> Self {
        self.inner_margin = egui::Margin::symmetric(horizontal, vertical);
        self
    }

    pub fn margin(mut self, horizontal: i8, vertical: i8) -> Self {
        self.outer_margin = egui::Margin::symmetric(horizontal, vertical);
        self
    }

    pub fn frame(self, theme: &Theme) -> egui::Frame {
        let mut frame = egui::Frame::new()
            .fill(self.fill.unwrap_or(if self.floating {
                theme.palette.bg_elevated
            } else {
                // The primary surface is Desktop's `background-bg-base` (white in
                // light, #161616 in dark); `layer-01` is a *raised* layer, so using
                // it here would paint every panel one notch grey.
                theme.palette.bg_page
            }))
            .corner_radius(CornerRadius::same(if self.column {
                0
            } else if self.compact {
                theme.radius.control
            } else {
                theme.radius.card
            }))
            .inner_margin(if self.compact {
                egui::Margin::symmetric(4, 10)
            } else {
                self.inner_margin
            })
            .outer_margin(if self.column {
                egui::Margin::ZERO
            } else if self.compact {
                egui::Margin::symmetric(4, 8)
            } else {
                self.outer_margin
            });
        if self.border {
            // Elevated surfaces carry the reference's 0.5px outer ring rather
            // than a plain hairline; flat cards keep the subtle border.
            frame = frame.stroke(Stroke::new(
                1.0,
                if self.floating {
                    theme.palette.elevation_ring
                } else {
                    theme.palette.border_hairline
                },
            ));
        }
        if self.floating {
            // `--v2-elevation-floating`: far drop at y=8 / blur=16.
            frame = frame.shadow(egui::Shadow {
                offset: [0, 8],
                blur: 16,
                spread: 0,
                color: theme.palette.shadow_far,
            });
        }
        frame
    }
}

impl Default for WorkspacePane {
    fn default() -> Self {
        Self::new()
    }
}

/// A titled surface grouping related content.
pub struct Card<'a> {
    title: Option<&'a str>,
    subtitle: Option<&'a str>,
    fill: Option<Color32>,
    border: bool,
    padding: f32,
    width: Option<f32>,
    min_height: Option<f32>,
}

impl<'a> Card<'a> {
    pub fn new() -> Self {
        Self {
            title: None,
            subtitle: None,
            fill: None,
            border: true,
            padding: 16.0,
            width: None,
            min_height: None,
        }
    }

    pub fn title(mut self, title: &'a str) -> Self {
        self.title = Some(title);
        self
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn border(mut self, border: bool) -> Self {
        self.border = border;
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Give grid cards a shared visual rhythm without forcing their content.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(height.max(0.0));
        self
    }

    pub fn show<R>(
        self,
        ui: &mut Ui,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let theme = theme(ui.ctx());
        let mut frame = egui::Frame::new()
            .fill(self.fill.unwrap_or(theme.palette.bg_base))
            .corner_radius(CornerRadius::same(theme.radius.card))
            .inner_margin(egui::Margin::same(self.padding.round() as i8));
        if self.border {
            frame = frame.stroke(Stroke::new(1.0, theme.palette.border_subtle));
        }
        frame.show(ui, |ui| {
            if let Some(width) = self.width {
                ui.set_width(width);
            } else {
                ui.set_width(ui.available_width());
            }
            if let Some(height) = self.min_height {
                ui.set_min_height(height);
            }
            if let Some(title) = self.title {
                ui.label(rich_text(
                    &theme,
                    TextRole::Title,
                    theme.palette.label_primary,
                    title,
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
            }
            content(ui)
        })
    }
}

impl Default for Card<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// Section heading with an optional description, used in settings and galleries.
pub fn section_header(ui: &mut Ui, title: &str, description: Option<&str>) -> Response {
    let theme = ui.danmo_theme();
    let response = ui.label(rich_text(
        &theme,
        TextRole::Title,
        theme.palette.label_primary,
        title,
    ));
    if let Some(description) = description {
        ui.add_space(2.0);
        ui.label(rich_text(
            &theme,
            TextRole::Caption,
            theme.palette.label_tertiary,
            description,
        ));
    }
    response
}

/// A hairline separator.
pub struct Divider {
    vertical_margin: f32,
}

impl Default for Divider {
    fn default() -> Self {
        Self {
            vertical_margin: 12.0,
        }
    }
}

impl Divider {
    pub fn spaced() -> Self {
        Self::default()
    }

    pub fn tight() -> Self {
        Self {
            vertical_margin: 4.0,
        }
    }

    pub fn margin(mut self, margin: f32) -> Self {
        self.vertical_margin = margin;
        self
    }

    pub fn show(self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        ui.add_space(self.vertical_margin);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, theme.palette.border_hairline);
        ui.add_space(self.vertical_margin);
    }
}

/// A horizontal action strip with a bottom hairline.
pub fn toolbar<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let theme = ui.danmo_theme();
    let inner = egui::Frame::new()
        .fill(theme.palette.bg_base)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| add(ui)).inner
        });
    let rect = inner.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::Pos2::new(rect.left(), rect.bottom() - 1.0),
            Vec2::new(rect.width(), 1.0),
        ),
        CornerRadius::ZERO,
        theme.palette.border_hairline,
    );
    inner
}

/// A centred empty/zero state with an optional action button.
pub struct EmptyState<'a> {
    icon: Icon,
    title: &'a str,
    description: Option<&'a str>,
    action: Option<&'a str>,
}

impl<'a> EmptyState<'a> {
    pub fn new(icon: Icon, title: &'a str) -> Self {
        Self {
            icon,
            title,
            description: None,
            action: None,
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn action(mut self, action: &'a str) -> Self {
        self.action = Some(action);
        self
    }

    /// Returns the action response when clicked.
    pub fn show(self, ui: &mut Ui) -> Option<Response> {
        let theme = ui.danmo_theme();
        let mut clicked = None;
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            self.icon.paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), Vec2::splat(28.0)),
                theme.palette.label_quaternary,
            );
            ui.add_space(10.0);
            ui.label(rich_text(
                &theme,
                TextRole::Nav,
                theme.palette.label_secondary,
                self.title,
            ));
            if let Some(description) = self.description {
                ui.add_space(4.0);
                ui.label(rich_text(
                    &theme,
                    TextRole::Caption,
                    theme.palette.label_tertiary,
                    description,
                ));
            }
            if let Some(action) = self.action {
                ui.add_space(12.0);
                clicked = Some(
                    crate::Button::new(action)
                        .variant(crate::ButtonVariant::Secondary)
                        .show(ui),
                );
            }
        });
        ui.add_space(24.0);
        clicked
    }
}

/// A text field with trailing actions on one row.
///
/// The actions are laid out first, flush right, and the field gets exactly the
/// width they leave. A field laid out first claims the whole row, which pushes
/// the actions out of the panel and makes a resizable panel grow to fit them.
///
/// The field must not draw its own label: put the label above the row.
pub fn field_row<R1, R2>(
    ui: &mut Ui,
    field: impl FnOnce(&mut Ui) -> R1,
    actions: impl FnOnce(&mut Ui) -> R2,
) -> (R1, R2) {
    let row_height = ui.spacing().interact_size.y + 14.0;
    let width = ui.available_width();
    let spacing = ui.spacing().item_spacing.x;
    let origin = ui.cursor().min;

    // Children are placed by hand (no cursor advance between them) so the two
    // halves share one row whatever the parent's layout is.
    let mut actions_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(origin, Vec2::new(width, row_height)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let actions_out = actions(&mut actions_ui);
    let used = actions_ui.min_rect().width();

    let field_width = (width - used - spacing).max(48.0);
    let mut field_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                origin,
                Vec2::new(field_width, row_height),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let field_out = field(&mut field_ui);

    ui.allocate_rect(
        Rect::from_min_size(origin, Vec2::new(width, row_height)),
        Sense::hover(),
    );
    (field_out, actions_out)
}
/// A vertical list of label/value pairs, used by inspector panels.
pub fn property_row(ui: &mut Ui, label: &str, value: &str) -> Response {
    let theme = ui.danmo_theme();
    let mut response = None;
    ui.horizontal(|ui| {
        ui.label(rich_text(
            &theme,
            TextRole::Caption,
            theme.palette.label_tertiary,
            label,
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Long paths must not be cut mid-glyph by the panel edge: ellipsize
            // inside the row and keep the full value one hover away.
            let text = rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                value,
            );
            let row = egui::Label::new(text)
                .truncate()
                .halign(egui::Align::RIGHT)
                .sense(Sense::hover());
            response = Some(ui.add(row).on_hover_text(value));
        });
    });
    response.unwrap_or_else(|| ui.response())
}

/// A clickable inline link-style action.
pub fn link_button(ui: &mut Ui, text: &str) -> Response {
    crate::Button::new(text)
        .variant(crate::ButtonVariant::Link)
        .size(crate::ControlSize::Small)
        .show(ui)
}

/// Paint a rounded highlight behind a rect (used by rows and lists).
pub(crate) fn row_background(
    ui: &Ui,
    id: egui::Id,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    theme: &Theme,
) {
    row_background_impl(ui, id, rect, selected, hovered, false, theme);
}

/// Neutral navigation selection: the reference uses a pressed row wash and
/// reserves accent colour for actual activity, not merely the current row.
pub(crate) fn neutral_row_background(
    ui: &Ui,
    id: egui::Id,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    theme: &Theme,
) {
    row_background_impl(ui, id, rect, selected, hovered, true, theme);
}

#[allow(clippy::too_many_arguments)]
fn row_background_impl(
    ui: &Ui,
    id: egui::Id,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    neutral: bool,
    theme: &Theme,
) {
    let radius = CornerRadius::same(theme.radius.button);
    let hover_t = crate::motion::hover(
        ui.ctx(),
        id.with("row-hover"),
        hovered && !selected,
        theme.motion.hover,
    );
    let select_t = crate::motion::toggle(
        ui.ctx(),
        id.with("row-selected"),
        selected,
        theme.motion.control,
    );
    let painter = ui.painter();
    if hover_t > 0.0 {
        painter.rect_filled(
            rect,
            radius,
            crate::paint::fade(theme.palette.surface_inset_hover, hover_t),
        );
    }
    if select_t > 0.0 {
        painter.rect_filled(
            rect,
            radius,
            crate::paint::fade(
                if neutral {
                    theme.palette.row_active
                } else {
                    theme.palette.accent_tint
                },
                select_t,
            ),
        );
        if neutral {
            return;
        }
        let bar = egui::Rect::from_min_size(
            egui::Pos2::new(rect.left(), rect.top() + 4.0),
            Vec2::new(2.0, rect.height() - 8.0),
        );
        painter.rect_filled(
            bar,
            CornerRadius::same(1),
            crate::paint::fade(theme.palette.accent, select_t),
        );
    }
}

/// Direction of a [`Stack`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackDirection {
    #[default]
    Row,
    Column,
}

/// A small layout helper that applies the theme-independent gap between children.
///
/// It is deliberately thin: egui layouts already handle alignment, this only
/// centralises the "space between items" decision so pages don't hand-set
/// `item_spacing` in every block.
pub struct Stack {
    direction: StackDirection,
    gap: f32,
    wrap: bool,
}

impl Default for Stack {
    fn default() -> Self {
        Self::row()
    }
}

impl Stack {
    pub fn row() -> Self {
        Self {
            direction: StackDirection::Row,
            gap: 8.0,
            wrap: false,
        }
    }

    pub fn column() -> Self {
        Self {
            direction: StackDirection::Column,
            gap: 8.0,
            wrap: false,
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    /// Wrap onto new lines (rows only).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let gap = self.gap;
        let set_gap = move |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
        };
        match self.direction {
            StackDirection::Row if self.wrap => ui.horizontal_wrapped(|ui| {
                set_gap(ui);
                add(ui)
            }),
            StackDirection::Row => ui.horizontal(|ui| {
                set_gap(ui);
                add(ui)
            }),
            StackDirection::Column => ui.vertical(|ui| {
                set_gap(ui);
                add(ui)
            }),
        }
    }
}

/// Paint the reference's dark-mode lit top edge: a 0.5px copy of the box lifted
/// half a point above it, so elevated surfaces catch a faint highlight.
pub fn elevation_lit_top(ui: &egui::Ui, rect: egui::Rect, radius: u8, theme: &Theme) {
    if !theme.mode.is_dark() {
        return;
    }
    let lit = theme.palette.elevation_lit;
    if lit.a() == 0 {
        return;
    }
    let r = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() - 0.5),
        egui::pos2(rect.right(), rect.top()),
    );
    ui.painter()
        .rect_filled(r, egui::CornerRadius::same(radius), lit);
}
