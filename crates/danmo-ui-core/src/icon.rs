//! Dependency-free vector icons drawn with egui's painter.
//!
//! Icons are geometry, not a font, so they never depend on an asset download
//! and always match the theme stroke colour.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Icon {
    ChevronRight,
    ChevronDown,
    ChevronLeft,
    ChevronUp,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Plus,
    Minus,
    Close,
    Check,
    Search,
    Sliders,
    Sidebar,
    PanelRight,
    Folder,
    File,
    FileText,
    Image,
    Code,
    Edit,
    Terminal,
    GitBranch,
    Play,
    Stop,
    Send,
    Sparkles,
    Star,
    Users,
    Refresh,
    Copy,
    Download,
    Trash,
    Info,
    Alert,
    Sun,
    Moon,
    Palette,
    List,
    Grid,
    Apps,
    ExternalLink,
    Lock,
    Keyboard,
    MoreHorizontal,
    Command,
    Pointer,
    Paste,
    TextBox,
    Square,
    Circle,
    RoundedSquare,
    DiagonalLine,
    ActualSize,
    FitWindow,
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    FontColor,
    Link,
    WrapText,
    AlignLeft,
    AlignCenter,
    AlignRight,
}

impl Icon {
    /// Paint the icon centred in `rect`, using a 1.5px stroke scaled to the box.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let width = (rect.width().min(rect.height()) / 16.0 * 1.5).clamp(1.0, 2.5);
        painter_icon(self, painter, rect, Stroke::new(width, color), 0.0);
    }

    /// Paint with an explicit stroke.
    pub fn paint_with(self, painter: &Painter, rect: Rect, stroke: Stroke) {
        painter_icon(self, painter, rect, stroke, 0.0);
    }

    /// Paint the icon rotated clockwise by `radians` around its centre.
    ///
    /// Line, polyline and dot geometry rotates cleanly (chevrons, arrows,
    /// checks); box-based icons do not rotate their rects.
    pub fn paint_rotated(self, painter: &Painter, rect: Rect, color: Color32, radians: f32) {
        let width = (rect.width().min(rect.height()) / 16.0 * 1.5).clamp(1.0, 2.5);
        painter_icon(self, painter, rect, Stroke::new(width, color), radians);
    }
}

fn painter_icon(icon: Icon, painter: &Painter, rect: Rect, stroke: Stroke, rotation: f32) {
    let size = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(size / 2.0);
    let rot = egui::emath::Rot2::from_angle(rotation);
    let p = |x: f32, y: f32| {
        if rotation == 0.0 {
            origin + Vec2::new(x * size, y * size)
        } else {
            rect.center() + rot * Vec2::new((x - 0.5) * size, (y - 0.5) * size)
        }
    };
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], stroke);
    };
    let poly = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|(x, y)| p(*x, *y)).collect(),
            stroke,
        ));
    };
    let closed = |points: &[(f32, f32)]| {
        painter.add(Shape::closed_line(
            points.iter().map(|(x, y)| p(*x, *y)).collect(),
            stroke,
        ));
    };
    let boxed = |min: (f32, f32), max: (f32, f32), radius: f32| {
        painter.rect_stroke(
            Rect::from_min_max(p(min.0, min.1), p(max.0, max.1)),
            radius * size,
            stroke,
            StrokeKind::Inside,
        );
    };
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(p(x, y), r * size, stroke.color);
    };
    let glyph = |painter: &Painter, text: &str, size: f32, color: Color32| {
        painter.text(
            p(0.5, 0.5),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size * 0.9),
            color,
        );
    };

    match icon {
        Icon::ChevronRight => poly(&[(0.38, 0.18), (0.66, 0.5), (0.38, 0.82)]),
        Icon::ChevronLeft => poly(&[(0.62, 0.18), (0.34, 0.5), (0.62, 0.82)]),
        Icon::ChevronDown => poly(&[(0.18, 0.38), (0.5, 0.66), (0.82, 0.38)]),
        Icon::ChevronUp => poly(&[(0.18, 0.62), (0.5, 0.34), (0.82, 0.62)]),
        Icon::ArrowRight => {
            line((0.16, 0.5), (0.84, 0.5));
            poly(&[(0.6, 0.28), (0.84, 0.5), (0.6, 0.72)]);
        }
        Icon::ArrowUp => {
            line((0.5, 0.84), (0.5, 0.16));
            poly(&[(0.28, 0.4), (0.5, 0.16), (0.72, 0.4)]);
        }
        Icon::ArrowDown => {
            line((0.5, 0.16), (0.5, 0.84));
            poly(&[(0.28, 0.6), (0.5, 0.84), (0.72, 0.6)]);
        }
        Icon::Plus => {
            line((0.18, 0.5), (0.82, 0.5));
            line((0.5, 0.18), (0.5, 0.82));
        }
        Icon::Minus => line((0.18, 0.5), (0.82, 0.5)),
        Icon::Close => {
            line((0.22, 0.22), (0.78, 0.78));
            line((0.78, 0.22), (0.22, 0.78));
        }
        Icon::Check => poly(&[(0.16, 0.52), (0.4, 0.76), (0.84, 0.24)]),
        Icon::Search => {
            painter.circle_stroke(p(0.43, 0.43), 0.25 * size, stroke);
            line((0.62, 0.62), (0.85, 0.85));
        }
        Icon::Sliders => {
            line((0.14, 0.28), (0.86, 0.28));
            line((0.14, 0.5), (0.86, 0.5));
            line((0.14, 0.72), (0.86, 0.72));
            painter.circle_filled(p(0.34, 0.28), 0.08 * size, stroke.color);
            painter.circle_filled(p(0.66, 0.5), 0.08 * size, stroke.color);
            painter.circle_filled(p(0.44, 0.72), 0.08 * size, stroke.color);
        }
        Icon::Sidebar => {
            boxed((0.14, 0.2), (0.86, 0.8), 0.1);
            line((0.4, 0.2), (0.4, 0.8));
        }
        Icon::PanelRight => {
            boxed((0.14, 0.2), (0.86, 0.8), 0.1);
            line((0.6, 0.2), (0.6, 0.8));
        }
        Icon::Folder => closed(&[
            (0.12, 0.32),
            (0.4, 0.32),
            (0.48, 0.42),
            (0.88, 0.42),
            (0.88, 0.82),
            (0.12, 0.82),
        ]),
        Icon::File => {
            closed(&[
                (0.26, 0.12),
                (0.6, 0.12),
                (0.76, 0.3),
                (0.76, 0.88),
                (0.26, 0.88),
            ]);
            poly(&[(0.6, 0.12), (0.6, 0.3), (0.76, 0.3)]);
        }
        Icon::FileText => {
            closed(&[
                (0.26, 0.12),
                (0.6, 0.12),
                (0.76, 0.3),
                (0.76, 0.88),
                (0.26, 0.88),
            ]);
            poly(&[(0.6, 0.12), (0.6, 0.3), (0.76, 0.3)]);
            line((0.36, 0.48), (0.66, 0.48));
            line((0.36, 0.62), (0.66, 0.62));
            line((0.36, 0.76), (0.54, 0.76));
        }
        Icon::Image => {
            boxed((0.12, 0.18), (0.88, 0.82), 0.08);
            dot(0.34, 0.36, 0.05);
            poly(&[
                (0.18, 0.72),
                (0.4, 0.52),
                (0.55, 0.65),
                (0.68, 0.55),
                (0.84, 0.72),
            ]);
        }
        Icon::Code => {
            poly(&[(0.34, 0.3), (0.14, 0.5), (0.34, 0.7)]);
            poly(&[(0.66, 0.3), (0.86, 0.5), (0.66, 0.7)]);
            line((0.56, 0.2), (0.44, 0.8));
        }
        Icon::Edit => {
            poly(&[
                (0.18, 0.82),
                (0.22, 0.68),
                (0.68, 0.22),
                (0.78, 0.32),
                (0.32, 0.78),
                (0.18, 0.82),
            ]);
            line((0.6, 0.3), (0.7, 0.4));
        }
        Icon::Terminal => {
            boxed((0.12, 0.2), (0.88, 0.82), 0.1);
            poly(&[(0.26, 0.38), (0.38, 0.5), (0.26, 0.62)]);
            line((0.48, 0.64), (0.68, 0.64));
        }
        Icon::GitBranch => {
            painter.circle_stroke(p(0.3, 0.24), 0.1 * size, stroke);
            painter.circle_stroke(p(0.3, 0.76), 0.1 * size, stroke);
            painter.circle_stroke(p(0.72, 0.36), 0.1 * size, stroke);
            line((0.3, 0.34), (0.3, 0.66));
            poly(&[(0.72, 0.46), (0.72, 0.58), (0.4, 0.58), (0.4, 0.66)]);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(0.3, 0.16), p(0.82, 0.5), p(0.3, 0.84)],
                stroke.color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(p(0.26, 0.26), p(0.74, 0.74)),
                0.12 * size,
                stroke.color,
            );
        }
        Icon::Send => {
            closed(&[(0.1, 0.5), (0.9, 0.15), (0.65, 0.85), (0.45, 0.6)]);
            line((0.45, 0.6), (0.9, 0.15));
        }
        Icon::Sparkles => {
            painter.add(Shape::convex_polygon(
                vec![
                    p(0.5, 0.1),
                    p(0.6, 0.4),
                    p(0.9, 0.5),
                    p(0.6, 0.6),
                    p(0.5, 0.9),
                    p(0.4, 0.6),
                    p(0.1, 0.5),
                    p(0.4, 0.4),
                ],
                stroke.color,
                Stroke::NONE,
            ));
            dot(0.82, 0.18, 0.06);
        }
        Icon::Star => {
            closed(&[
                (0.5, 0.125),
                (0.575, 0.325),
                (0.79, 0.396),
                (0.625, 0.529),
                (0.675, 0.75),
                (0.5, 0.633),
                (0.325, 0.75),
                (0.375, 0.529),
                (0.208, 0.396),
                (0.425, 0.325),
            ]);
        }
        Icon::Users => {
            painter.circle_stroke(p(0.375, 0.29), 0.17 * size, stroke);
            poly(&[
                (0.125, 0.875),
                (0.125, 0.79),
                (0.25, 0.665),
                (0.5, 0.665),
                (0.625, 0.79),
                (0.625, 0.875),
            ]);
            painter.circle_stroke(p(0.68, 0.29), 0.15 * size, stroke);
            poly(&[(0.71, 0.665), (0.83, 0.7), (0.875, 0.79), (0.875, 0.875)]);
        }
        Icon::Refresh => {
            // Standard refresh-cw: two opposing arcs with corner arrowheads.
            let arc = |a0: f32, a1: f32| {
                let points: Vec<Pos2> = (0..=20)
                    .map(|i| {
                        let angle = a0 + (a1 - a0) * (i as f32 / 20.0);
                        p(0.5 + 0.375 * angle.cos(), 0.5 + 0.375 * angle.sin())
                    })
                    .collect();
                painter.add(Shape::line(points, stroke));
            };
            let pi = std::f32::consts::PI;
            arc(pi, 1.78 * pi);
            line((0.789, 0.26), (0.875, 0.333));
            poly(&[(0.875, 0.125), (0.875, 0.333), (0.667, 0.333)]);
            arc(0.0, 0.78 * pi);
            line((0.211, 0.74), (0.125, 0.667));
            poly(&[(0.333, 0.667), (0.125, 0.667), (0.125, 0.875)]);
        }
        Icon::Copy => {
            boxed((0.32, 0.14), (0.86, 0.68), 0.1);
            poly(&[
                (0.68, 0.78),
                (0.68, 0.86),
                (0.14, 0.86),
                (0.14, 0.34),
                (0.32, 0.34),
            ]);
        }
        Icon::Download => {
            line((0.5, 0.12), (0.5, 0.62));
            poly(&[(0.3, 0.42), (0.5, 0.62), (0.7, 0.42)]);
            poly(&[
                (0.14, 0.6),
                (0.14, 0.78),
                (0.14, 0.86),
                (0.86, 0.86),
                (0.86, 0.78),
                (0.86, 0.6),
            ]);
        }
        Icon::Trash => {
            line((0.16, 0.26), (0.84, 0.26));
            poly(&[(0.38, 0.26), (0.38, 0.14), (0.62, 0.14), (0.62, 0.26)]);
            poly(&[(0.24, 0.26), (0.3, 0.88), (0.7, 0.88), (0.76, 0.26)]);
        }
        Icon::Info => {
            painter.circle_stroke(p(0.5, 0.5), 0.36 * size, stroke);
            line((0.5, 0.44), (0.5, 0.7));
            dot(0.5, 0.3, 0.055);
        }
        Icon::Alert => {
            closed(&[(0.5, 0.14), (0.9, 0.84), (0.1, 0.84)]);
            line((0.5, 0.38), (0.5, 0.6));
            dot(0.5, 0.71, 0.05);
        }
        Icon::Sun => {
            painter.circle_stroke(p(0.5, 0.5), 0.19 * size, stroke);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::TAU / 8.0;
                line(
                    (0.5 + 0.3 * angle.cos(), 0.5 + 0.3 * angle.sin()),
                    (0.5 + 0.4 * angle.cos(), 0.5 + 0.4 * angle.sin()),
                );
            }
        }
        Icon::Moon => {
            // Contrast/theme glyph: a stroked disc with a filled half.
            painter.circle_stroke(p(0.5, 0.5), 0.34 * size, stroke);
            let mut half: Vec<Pos2> = Vec::with_capacity(20);
            half.push(p(0.5, 0.5));
            for i in 0..=16 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 / 16.0 * std::f32::consts::PI;
                half.push(p(0.5 + 0.32 * angle.cos(), 0.5 + 0.32 * angle.sin()));
            }
            painter.add(Shape::convex_polygon(half, stroke.color, Stroke::NONE));
        }
        Icon::Palette => {
            painter.circle_stroke(p(0.5, 0.5), 0.36 * size, stroke);
            for (x, y) in [(0.38, 0.34), (0.62, 0.34), (0.34, 0.6), (0.66, 0.62)] {
                dot(x, y, 0.06);
            }
        }
        Icon::List => {
            for (y, x) in [(0.28, 0.32), (0.5, 0.32), (0.72, 0.32)] {
                dot(0.2, y, 0.05);
                line((x, y), (0.84, y));
            }
        }
        Icon::Apps => {
            for (min, max) in [
                ((0.14, 0.14), (0.43, 0.43)),
                ((0.57, 0.14), (0.86, 0.43)),
                ((0.14, 0.57), (0.43, 0.86)),
                ((0.57, 0.57), (0.86, 0.86)),
            ] {
                painter.rect_filled(
                    Rect::from_min_max(p(min.0, min.1), p(max.0, max.1)),
                    0.055 * size,
                    stroke.color,
                );
            }
        }
        Icon::Grid => {
            boxed((0.14, 0.14), (0.46, 0.46), 0.08);
            boxed((0.54, 0.14), (0.86, 0.46), 0.08);
            boxed((0.14, 0.54), (0.46, 0.86), 0.08);
            boxed((0.54, 0.54), (0.86, 0.86), 0.08);
        }
        Icon::ExternalLink => {
            poly(&[(0.56, 0.18), (0.82, 0.18), (0.82, 0.44)]);
            line((0.82, 0.18), (0.5, 0.5));
            poly(&[
                (0.7, 0.56),
                (0.7, 0.84),
                (0.16, 0.84),
                (0.16, 0.3),
                (0.44, 0.3),
            ]);
        }
        Icon::Lock => {
            boxed((0.22, 0.46), (0.78, 0.86), 0.08);
            poly(&[
                (0.34, 0.46),
                (0.34, 0.32),
                (0.34, 0.18),
                (0.66, 0.18),
                (0.66, 0.32),
                (0.66, 0.46),
            ]);
            dot(0.5, 0.66, 0.045);
        }
        Icon::Keyboard => {
            boxed((0.1, 0.28), (0.9, 0.72), 0.12);
            for x in [0.24, 0.38, 0.52, 0.66, 0.8] {
                dot(x, 0.42, 0.035);
                dot(x, 0.58, 0.035);
            }
        }
        Icon::MoreHorizontal => {
            dot(0.2, 0.5, 0.055);
            dot(0.5, 0.5, 0.055);
            dot(0.8, 0.5, 0.055);
        }
        Icon::Command => {
            // ⌘ simplified as four loops.
            for (x, y) in [(0.22, 0.22), (0.78, 0.22), (0.22, 0.78), (0.78, 0.78)] {
                painter.circle_stroke(p(x, y), 0.1 * size, stroke);
            }
            line((0.3, 0.3), (0.7, 0.7));
            line((0.7, 0.3), (0.3, 0.7));
        }
        Icon::Pointer => {
            poly(&[
                (0.24, 0.14),
                (0.24, 0.78),
                (0.4, 0.62),
                (0.52, 0.88),
                (0.62, 0.82),
                (0.5, 0.58),
                (0.72, 0.56),
            ]);
        }
        Icon::Paste => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.18, 0.3), p(0.68, 0.88)),
                egui::CornerRadius::same((0.06 * size) as u8),
                stroke,
                StrokeKind::Inside,
            );
            poly(&[(0.36, 0.22), (0.72, 0.22)]);
            painter.rect_stroke(
                Rect::from_min_max(p(0.42, 0.14), p(0.86, 0.7)),
                egui::CornerRadius::same((0.06 * size) as u8),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::TextBox => {
            closed(&[(0.14, 0.22), (0.86, 0.22), (0.86, 0.78), (0.14, 0.78)]);
            line((0.26, 0.38), (0.74, 0.38));
            line((0.26, 0.52), (0.74, 0.52));
            line((0.26, 0.66), (0.56, 0.66));
        }
        Icon::Square => closed(&[(0.16, 0.16), (0.84, 0.16), (0.84, 0.84), (0.16, 0.84)]),
        Icon::Circle => {
            painter.circle_stroke(p(0.5, 0.5), 0.34 * size, stroke);
        }
        Icon::RoundedSquare => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.16), p(0.84, 0.84)),
                egui::CornerRadius::same((0.18 * size) as u8),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::DiagonalLine => line((0.2, 0.8), (0.8, 0.2)),
        Icon::ActualSize => {
            // Four corners pointing outward: return to 1:1 size.
            line((0.46, 0.46), (0.18, 0.18));
            poly(&[(0.36, 0.18), (0.18, 0.18), (0.18, 0.36)]);
            line((0.54, 0.46), (0.82, 0.18));
            poly(&[(0.64, 0.18), (0.82, 0.18), (0.82, 0.36)]);
            line((0.46, 0.54), (0.18, 0.82));
            poly(&[(0.18, 0.64), (0.18, 0.82), (0.36, 0.82)]);
            line((0.54, 0.54), (0.82, 0.82));
            poly(&[(0.64, 0.82), (0.82, 0.82), (0.82, 0.64)]);
        }
        Icon::FitWindow => {
            // Four corners pointing inward: fit the image to the viewport.
            line((0.18, 0.18), (0.42, 0.42));
            poly(&[(0.26, 0.42), (0.42, 0.42), (0.42, 0.26)]);
            line((0.82, 0.18), (0.58, 0.42));
            poly(&[(0.58, 0.26), (0.58, 0.42), (0.74, 0.42)]);
            line((0.18, 0.82), (0.42, 0.58));
            poly(&[(0.26, 0.58), (0.42, 0.58), (0.42, 0.74)]);
            line((0.82, 0.82), (0.58, 0.58));
            poly(&[(0.74, 0.58), (0.58, 0.58), (0.58, 0.74)]);
        }
        Icon::Undo => {
            poly(&[
                (0.3, 0.34),
                (0.62, 0.34),
                (0.8, 0.52),
                (0.62, 0.7),
                (0.3, 0.7),
            ]);
            poly(&[(0.3, 0.34), (0.4, 0.24)]);
            poly(&[(0.3, 0.34), (0.4, 0.44)]);
        }
        Icon::Redo => {
            poly(&[
                (0.7, 0.34),
                (0.38, 0.34),
                (0.2, 0.52),
                (0.38, 0.7),
                (0.7, 0.7),
            ]);
            poly(&[(0.7, 0.34), (0.6, 0.24)]);
            poly(&[(0.7, 0.34), (0.6, 0.44)]);
        }
        Icon::Bold => glyph(painter, "B", size, stroke.color),
        Icon::Italic => glyph(painter, "I", size, stroke.color),
        Icon::Underline => {
            glyph(painter, "U", size, stroke.color);
            line((0.3, 0.86), (0.7, 0.86));
        }
        Icon::Strikethrough => {
            glyph(painter, "S", size, stroke.color);
            line((0.24, 0.52), (0.76, 0.52));
        }
        Icon::FontColor => {
            glyph(painter, "A", size, stroke.color);
            line((0.28, 0.86), (0.72, 0.86));
        }
        Icon::Link => {
            poly(&[
                (0.46, 0.58),
                (0.36, 0.68),
                (0.24, 0.68),
                (0.14, 0.58),
                (0.14, 0.46),
                (0.3, 0.3),
                (0.42, 0.3),
            ]);
            poly(&[
                (0.54, 0.42),
                (0.64, 0.32),
                (0.76, 0.32),
                (0.86, 0.42),
                (0.86, 0.54),
                (0.7, 0.7),
                (0.58, 0.7),
            ]);
            line((0.38, 0.62), (0.62, 0.38));
        }
        Icon::WrapText => {
            line((0.14, 0.24), (0.86, 0.24));
            line((0.14, 0.46), (0.62, 0.46));
            poly(&[(0.62, 0.34), (0.62, 0.6), (0.8, 0.6)]);
            line((0.14, 0.74), (0.48, 0.74));
        }
        Icon::AlignLeft => {
            line((0.14, 0.28), (0.86, 0.28));
            line((0.14, 0.5), (0.6, 0.5));
            line((0.14, 0.72), (0.78, 0.72));
        }
        Icon::AlignCenter => {
            line((0.14, 0.28), (0.86, 0.28));
            line((0.27, 0.5), (0.73, 0.5));
            line((0.19, 0.72), (0.81, 0.72));
        }
        Icon::AlignRight => {
            line((0.14, 0.28), (0.86, 0.28));
            line((0.4, 0.5), (0.86, 0.5));
            line((0.22, 0.72), (0.86, 0.72));
        }
    }
}
