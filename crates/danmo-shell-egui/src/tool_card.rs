//! Collapsible tool-call cards for Agent activity streams.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};

use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{ThemeExt, Tone};

/// Lifecycle of one tool call. Approval is a state, not a second boolean, so a
/// failed call cannot accidentally also look like it is waiting for approval.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolStatus {
    #[default]
    Pending,
    Running,
    AwaitingApproval,
    Completed,
    Error,
    Cancelled,
}

impl ToolStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "等待",
            Self::Running => "运行中",
            Self::AwaitingApproval => "等待审批",
            Self::Completed => "完成",
            Self::Error => "失败",
            Self::Cancelled => "已取消",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Self::Pending | Self::Cancelled => Tone::Neutral,
            Self::Running => Tone::Accent,
            Self::AwaitingApproval => Tone::Warning,
            Self::Completed => Tone::Success,
            Self::Error => Tone::Danger,
        }
    }
}

/// Result of rendering a [`ToolCard`].
pub struct ToolCardResult<R> {
    pub response: Response,
    pub open: bool,
    pub link_clicked: bool,
    pub body: Option<R>,
}

/// One tool call: status, name, optional summary, a collapsed result preview
/// and an expandable body. Open state is remembered per `id_salt`, which lets
/// a host append or reorder streaming calls without managing per-row UI state.
pub struct ToolCard<'a> {
    id_salt: &'a str,
    name: &'a str,
    icon: Option<Icon>,
    status: ToolStatus,
    summary: Option<&'a str>,
    preview: Option<&'a str>,
    status_label: Option<&'a str>,
    link_label: Option<&'a str>,
    default_open: bool,
}

impl<'a> ToolCard<'a> {
    pub fn new(id_salt: &'a str, name: &'a str) -> Self {
        Self {
            id_salt,
            name,
            icon: None,
            status: ToolStatus::Pending,
            summary: None,
            preview: None,
            status_label: None,
            link_label: None,
            default_open: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn status(mut self, status: ToolStatus) -> Self {
        self.status = status;
        self
    }

    pub fn summary(mut self, summary: &'a str) -> Self {
        self.summary = Some(summary);
        self
    }

    /// One-line result preview shown while collapsed.
    pub fn preview(mut self, preview: &'a str) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Replace the lifecycle label, e.g. a duration or "读取中".
    pub fn status_label(mut self, label: &'a str) -> Self {
        self.status_label = Some(label);
        self
    }

    /// Trailing action link, e.g. "查看文件" or "审批". It does not toggle the card.
    pub fn link(mut self, label: &'a str) -> Self {
        self.link_label = Some(label);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> ToolCardResult<R> {
        let theme = ui.danmo_theme();
        let palette = theme.palette;
        let id = ui.make_persistent_id(("danmo-tool-card", self.id_salt));
        let mut open = ui
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(self.default_open);

        let border = match self.status {
            ToolStatus::Error => palette.danger_border,
            ToolStatus::AwaitingApproval => palette.warning_border,
            ToolStatus::Running => palette.accent_border,
            _ => palette.border_subtle,
        };
        let frame = egui::Frame::new()
            .fill(palette.bg_base)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(10, 6));

        let inner = frame.show(ui, |ui| {
            let width = ui.available_width();
            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
            let painter = ui.painter();
            let status_text = self.status_label.unwrap_or_else(|| self.status.label());
            let tone = self.status.tone();
            let status_color = match tone {
                Tone::Neutral => palette.label_tertiary,
                Tone::Accent => palette.accent,
                Tone::Success => palette.success,
                Tone::Warning => palette.warning,
                Tone::Danger => palette.danger,
            };
            let status_galley = painter.layout_no_wrap(
                status_text.to_owned(),
                theme.font_id(TextRole::Caption),
                status_color,
            );
            let link_galley = self.link_label.map(|label| {
                painter.layout_no_wrap(
                    label.to_owned(),
                    theme.font_id(TextRole::Caption),
                    palette.accent,
                )
            });

            // Reserve the trailing action/status area before laying out the summary.
            let mut right = row_rect.right() - 2.0;
            let chevron_rect = egui::Rect::from_center_size(
                egui::Pos2::new(right - 6.0, row_rect.center().y),
                Vec2::splat(14.0),
            );
            right -= 20.0;
            let status_rect = egui::Rect::from_min_size(
                egui::Pos2::new(
                    right - status_galley.size().x,
                    row_rect.center().y - status_galley.size().y / 2.0,
                ),
                status_galley.size(),
            );
            right -= status_galley.size().x + 8.0;
            let link_rect = link_galley.as_ref().map(|galley| {
                let rect = egui::Rect::from_min_size(
                    egui::Pos2::new(
                        right - galley.size().x,
                        row_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.size(),
                );
                right -= galley.size().x + 8.0;
                rect
            });
            let content_right = right;

            let header = ui.interact(row_rect, id.with("header"), Sense::click());
            header.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, self.name));
            if header.hovered() {
                painter.rect_filled(
                    row_rect,
                    CornerRadius::same(theme.radius.button),
                    palette.surface_inset_hover,
                );
            }
            if header.has_focus() {
                painter.rect_stroke(
                    row_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(1.5, palette.focus_ring),
                    StrokeKind::Inside,
                );
            }

            let dot_color = match tone {
                Tone::Neutral => palette.label_tertiary,
                Tone::Accent => palette.accent,
                Tone::Success => palette.success,
                Tone::Warning => palette.warning,
                Tone::Danger => palette.danger,
            };
            let dot_center = egui::Pos2::new(row_rect.left() + 5.0, row_rect.center().y);
            painter.circle_filled(
                dot_center,
                4.5,
                danmo_ui_egui::core::with_alpha(dot_color, 32),
            );
            painter.circle_filled(dot_center, 3.0, dot_color);

            let mut x = row_rect.left() + 16.0;
            if let Some(icon) = self.icon {
                icon.paint(
                    painter,
                    egui::Rect::from_center_size(
                        egui::Pos2::new(x + 7.0, row_rect.center().y),
                        Vec2::splat(14.0),
                    ),
                    palette.label_tertiary,
                );
                x += 20.0;
            }
            let name_galley = painter.layout_no_wrap(
                self.name.to_owned(),
                theme.font_id(TextRole::MonoSmall),
                palette.label_primary,
            );
            painter.galley(
                egui::Pos2::new(x, row_rect.center().y - name_galley.size().y / 2.0),
                name_galley.clone(),
                palette.label_primary,
            );
            x += name_galley.size().x + 8.0;

            if !open {
                if let Some(summary) = self.summary {
                    let max_width = (content_right - x - 8.0).max(0.0);
                    if max_width > 8.0 {
                        let galley = truncated(
                            ui,
                            summary,
                            theme.font_id(TextRole::Caption),
                            palette.label_tertiary,
                            max_width,
                        );
                        painter.galley(
                            egui::Pos2::new(x, row_rect.center().y - galley.size().y / 2.0),
                            galley,
                            palette.label_tertiary,
                        );
                    }
                }
            }

            painter.galley(status_rect.min, status_galley, status_color);
            if let (Some(rect), Some(galley)) = (link_rect, link_galley.as_ref()) {
                painter.galley(rect.min, galley.clone(), palette.accent);
            }
            let chevron = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            chevron.paint(painter, chevron_rect, palette.label_quaternary);

            let link_response = link_rect.map(|rect| {
                let response = ui.interact(rect, id.with("link"), Sense::click());
                let label = self.link_label.unwrap_or_default();
                response.widget_info(|| WidgetInfo::labeled(egui::Role::Link, true, label));
                response.on_hover_cursor(CursorIcon::PointingHand)
            });
            let link_clicked = link_response
                .as_ref()
                .map(|response| response.clicked())
                .unwrap_or(false);

            if header.clicked() && !link_clicked {
                open = !open;
                ui.data_mut(|data| data.insert_temp(id, open));
            }

            if !open {
                if let Some(preview) = self.preview {
                    let (rect, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
                    let galley = truncated(
                        ui,
                        preview,
                        theme.font_id(TextRole::Caption),
                        palette.label_quaternary,
                        (rect.width() - 20.0).max(0.0),
                    );
                    ui.painter().galley(
                        egui::Pos2::new(
                            rect.left() + 20.0,
                            rect.center().y - galley.size().y / 2.0,
                        ),
                        galley,
                        palette.label_quaternary,
                    );
                }
            }

            let body_out = if open {
                ui.add_space(4.0);
                let width = ui.available_width();
                let (line, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
                ui.painter()
                    .rect_filled(line, CornerRadius::ZERO, palette.border_hairline);
                ui.add_space(6.0);
                Some(body(ui))
            } else {
                None
            };

            let mut response = header;
            if let Some(link_response) = link_response {
                response = response.union(link_response);
            }

            ToolCardResult {
                response,
                open,
                link_clicked,
                body: body_out,
            }
        });

        ui.add_space(8.0);
        inner.inner
    }
}

fn truncated(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}
