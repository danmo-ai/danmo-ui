//! Avatars and project badges, following rune's avatar tokens.

use egui::{Response, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::spec;

use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl AvatarSize {
    fn px(self) -> f32 {
        match self {
            Self::Small => 16.0,
            Self::Normal => 20.0,
            Self::Large => 28.0,
        }
    }

    fn radius(self, org: bool) -> u8 {
        if org {
            match self {
                Self::Small | Self::Normal => 4,
                Self::Large => 6,
            }
        } else {
            u8::MAX
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarKind {
    #[default]
    User,
    Org,
}

/// A letter avatar: round for people, rounded-square for projects/orgs.
pub struct Avatar<'a> {
    name: &'a str,
    size: AvatarSize,
    kind: AvatarKind,
    image: Option<&'a egui::TextureHandle>,
    color: Option<usize>,
    unread: bool,
    decorative: bool,
}

impl<'a> Avatar<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            size: AvatarSize::Normal,
            kind: AvatarKind::User,
            image: None,
            color: None,
            unread: false,
            decorative: false,
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn kind(mut self, kind: AvatarKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn image(mut self, image: &'a egui::TextureHandle) -> Self {
        self.image = Some(image);
        self
    }

    /// Force one of the nine avatar palettes.
    pub fn color(mut self, index: usize) -> Self {
        self.color = Some(index);
        self
    }

    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }

    /// Decorative avatars sit beside an accessible title and add no label.
    pub fn decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let p = &theme.palette;
        let size = self.size.px();
        let org = self.kind == AvatarKind::Org;
        let index = self.color.unwrap_or_else(|| color_index(self.name));
        let (bg, border) = p
            .avatars
            .get(index % p.avatars.len())
            .copied()
            .unwrap_or((p.bg_elevated, p.border));
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let radius = egui::CornerRadius::same(self.size.radius(org));
        let painter = ui.painter();
        painter.rect_filled(rect, radius, bg);
        // The 16% top light in rune's avatar surface.
        let lit = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top()),
            egui::pos2(rect.right(), rect.top() + size * 0.5),
        );
        painter.rect_filled(lit, radius, p.elevation_lit);
        if let Some(image) = self.image {
            painter.image(
                image.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            let initials = initials(self.name);
            let galley = painter.layout_no_wrap(
                initials,
                theme.medium_font(spec::UI_MICRO.size),
                p.avatar_fg,
            );
            painter.galley(
                egui::Pos2::new(
                    rect.center().x - galley.size().x / 2.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                p.avatar_fg,
            );
        }
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        if self.unread {
            let center = egui::Pos2::new(rect.right() - 1.0, rect.top() + 1.0);
            painter.circle_filled(center, 3.0, p.accent);
        }
        let label = if self.decorative { "" } else { self.name };
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, label));
        response
    }
}

fn color_index(name: &str) -> usize {
    name.bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize))
        % 9
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().filter(|w| !w.is_empty()) {
        if let Some(c) = word.chars().next() {
            out.extend(c.to_uppercase());
        }
        if out.chars().count() == 2 {
            break;
        }
    }
    if out.is_empty() {
        "?".to_owned()
    } else {
        out
    }
}
