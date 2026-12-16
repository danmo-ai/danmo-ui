//! Overlay side drawer with scrim, slide animation and Escape dismissal.

use egui::{
    Align, Color32, Context, Id, Key, Layout, Margin, Order, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};

use danmo_ui_core::motion::SpringSpec;
use danmo_ui_core::{Icon, TextRole};

use crate::{rich_text, theme, ControlSize, IconButton};

const DEFAULT_WIDTH: f32 = 320.0;
const INNER_MARGIN: f32 = 14.0;

/// Which edge the drawer slides in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawerSide {
    Left,
    #[default]
    Right,
}

/// A themed overlay drawer.
///
/// The drawer covers the content area with an optional scrim, animates using the
/// theme's motion token and closes on Escape, scrim click or its close button.
/// Call it from the update loop, not from inside a scrolling page.
pub struct Drawer<'a> {
    id_salt: &'a str,
    open: &'a mut bool,
    side: DrawerSide,
    width: f32,
    title: Option<&'a str>,
    subtitle: Option<&'a str>,
    scrim: bool,
    close_on_escape: bool,
    bounds: Option<Rect>,
    motion: Option<SpringSpec>,
}

impl<'a> Drawer<'a> {
    pub fn new(id_salt: &'a str, open: &'a mut bool) -> Self {
        Self {
            id_salt,
            open,
            side: DrawerSide::Right,
            width: DEFAULT_WIDTH,
            title: None,
            subtitle: None,
            scrim: true,
            close_on_escape: true,
            bounds: None,
            motion: None,
        }
    }

    pub fn left(id_salt: &'a str, open: &'a mut bool) -> Self {
        Self::new(id_salt, open).side(DrawerSide::Left)
    }

    pub fn right(id_salt: &'a str, open: &'a mut bool) -> Self {
        Self::new(id_salt, open).side(DrawerSide::Right)
    }

    pub fn side(mut self, side: DrawerSide) -> Self {
        self.side = side;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn title(mut self, title: &'a str) -> Self {
        self.title = Some(title);
        self
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// Dim the content behind the drawer (default on).
    pub fn scrim(mut self, scrim: bool) -> Self {
        self.scrim = scrim;
        self
    }

    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /// Restrict the drawer to a sub-area, for example the content area below an
    /// app bar. Defaults to the whole window.
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Animate with a spring preset instead of the theme's duration curve.
    pub fn motion(mut self, motion: SpringSpec) -> Self {
        self.motion = Some(motion);
        self
    }

    /// Show the drawer and return its content output, or `None` when closed.
    pub fn show<R>(self, ctx: &Context, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let theme = theme(ctx);
        let anim = if crate::motion::reduce_motion(ctx) {
            if *self.open {
                1.0
            } else {
                0.0
            }
        } else if let Some(motion) = self.motion {
            crate::motion::spring_bool(
                ctx,
                Id::unique(self.id_salt).with("spring"),
                *self.open,
                motion,
            )
        } else {
            crate::motion::ease_bool(
                ctx,
                Id::unique(self.id_salt).with("anim"),
                *self.open,
                theme.motion.normal,
            )
        };
        if !*self.open && anim <= 0.0 {
            return None;
        }

        let screen = self.bounds.unwrap_or_else(|| ctx.content_rect());
        let width = self.width.clamp(200.0, screen.width());
        let slide = (1.0 - anim) * width;
        let left = match self.side {
            DrawerSide::Left => screen.left() - slide,
            DrawerSide::Right => screen.right() - width + slide,
        };
        let panel = Rect::from_min_size(
            Pos2::new(left, screen.top()),
            Vec2::new(width, screen.height()),
        );
        let escape = self.close_on_escape && ctx.input(|i| i.key_pressed(Key::Escape));

        let scrim_clicked = if self.scrim {
            let scrim_color = theme.palette.scrim;
            egui::Area::new(Id::unique(self.id_salt).with("scrim"))
                .order(Order::Foreground)
                .fixed_pos(screen.min)
                .interactable(true)
                .show(ctx, |ui| {
                    let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                    let alpha = (scrim_color.a() as f32 * anim).round() as u8;
                    let color = Color32::from_rgba_unmultiplied(
                        scrim_color.r(),
                        scrim_color.g(),
                        scrim_color.b(),
                        alpha,
                    );
                    ui.painter()
                        .rect_filled(rect, egui::CornerRadius::ZERO, color);
                    response.clicked()
                })
                .inner
        } else {
            false
        };

        let side = self.side;
        let title = self.title;
        let subtitle = self.subtitle;
        let (inner, close) = egui::Area::new(Id::unique(self.id_salt).with("panel"))
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .interactable(true)
            .show(ctx, move |ui| {
                ui.set_clip_rect(screen);
                let mut close = false;
                let shadow = egui::epaint::Shadow {
                    offset: match side {
                        DrawerSide::Left => [10, 0],
                        DrawerSide::Right => [-10, 0],
                    },
                    blur: 28,
                    spread: 0,
                    color: theme.palette.shadow,
                };
                let frame = egui::Frame::new()
                    .fill(theme.palette.bg_base)
                    .stroke(Stroke::new(1.0, theme.palette.elevation_ring))
                    .inner_margin(Margin::same(INNER_MARGIN.round() as i8))
                    .shadow(egui::epaint::Shadow {
                        color: theme.palette.shadow_far,
                        ..shadow
                    });
                let body = frame.show(ui, |ui| {
                    ui.set_width(width - INNER_MARGIN * 2.0);
                    ui.set_min_height(screen.height() - INNER_MARGIN * 2.0);
                    if title.is_some() || subtitle.is_some() {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                if let Some(title) = title {
                                    ui.label(rich_text(
                                        &theme,
                                        TextRole::Title,
                                        theme.palette.label_primary,
                                        title,
                                    ));
                                }
                                if let Some(subtitle) = subtitle {
                                    ui.add_space(2.0);
                                    ui.label(rich_text(
                                        &theme,
                                        TextRole::Caption,
                                        theme.palette.label_tertiary,
                                        subtitle,
                                    ));
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if IconButton::new(Icon::Close, "关闭抽屉")
                                    .size(ControlSize::Small)
                                    .show(ui)
                                    .clicked()
                                {
                                    close = true;
                                }
                            });
                        });
                        ui.add_space(12.0);
                    }
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, content)
                        .inner
                });
                (body.inner, close)
            })
            .inner;

        if scrim_clicked || close || escape {
            *self.open = false;
        }
        Some(inner)
    }
}
