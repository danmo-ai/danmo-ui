//! Mermaid user-journey parsing and vertical card layout.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{Icon, TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Section(String),
    Task {
        name: String,
        score: f32,
        actors: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Journey {
    title: Option<String>,
    rows: Vec<Row>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_TASKS: usize = 48;

pub(crate) fn is_journey(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("journey"))
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let journey = parse(source)?;
    if !journey
        .rows
        .iter()
        .any(|row| matches!(row, Row::Task { .. }))
    {
        return None;
    }
    paint(ui, theme, &journey);
    Some("journey · 旅程布局")
}

fn paint(ui: &mut Ui, theme: &Theme, journey: &Journey) {
    let title_font = theme.font_id(TextRole::Nav);
    let section_font = theme.font_id(TextRole::Caption);
    let task_font = theme.font_id(TextRole::Nav);
    let meta_font = theme.small_font();
    let title_galley = journey.title.as_ref().map(|title| {
        ui.painter()
            .layout_no_wrap(title.clone(), title_font, theme.palette.label_primary)
    });
    let total_width = ui.available_width().clamp(280.0, 820.0);
    let card_width = (total_width - 8.0).max(160.0);
    let title_height = title_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().y + 10.0);

    enum PaintedRow {
        Section {
            key: String,
            galley: Arc<egui::Galley>,
            height: f32,
        },
        Task {
            key: String,
            name: Arc<egui::Galley>,
            score: f32,
            score_text: String,
            actor_galley: Option<Arc<egui::Galley>>,
            height: f32,
        },
    }
    let mut painted = Vec::with_capacity(journey.rows.len());
    for row in &journey.rows {
        match row {
            Row::Section(name) => {
                let color = journey
                    .styles
                    .get(name)
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_secondary);
                let galley = ui
                    .painter()
                    .layout_no_wrap(name.clone(), section_font.clone(), color);
                let height = (galley.size().y + 12.0).max(26.0);
                painted.push(PaintedRow::Section {
                    key: name.clone(),
                    galley,
                    height,
                });
            }
            Row::Task {
                name,
                score,
                actors,
            } => {
                let color = journey
                    .styles
                    .get(name)
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                let name_galley = ui.painter().layout(
                    name.clone(),
                    task_font.clone(),
                    color,
                    (card_width - 96.0).max(60.0),
                );
                let actors_text = actors.join(", ");
                let actor_galley = if actors_text.is_empty() {
                    None
                } else {
                    Some(ui.painter().layout(
                        actors_text.clone(),
                        meta_font.clone(),
                        theme.palette.label_tertiary,
                        (card_width - 54.0).max(60.0),
                    ))
                };
                let score_text = format_score(*score);
                let mut height = 14.0 + name_galley.size().y;
                if let Some(galley) = &actor_galley {
                    height += 6.0 + galley.size().y;
                }
                height = height.max(48.0);
                painted.push(PaintedRow::Task {
                    key: name.clone(),
                    name: name_galley,
                    score: *score,
                    score_text,
                    actor_galley,
                    height,
                });
            }
        }
    }
    let rows_height: f32 = painted
        .iter()
        .map(|row| match row {
            PaintedRow::Section { height, .. } => *height + 8.0,
            PaintedRow::Task { height, .. } => *height + 8.0,
        })
        .sum();
    let size = Vec2::new(total_width + 8.0, title_height + rows_height + 8.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let origin = rect.min + Vec2::new(4.0, 2.0);
    let painter = ui.painter();
    if let Some(galley) = &title_galley {
        painter.galley(origin, galley.clone(), theme.palette.label_primary);
    }
    let mut y = origin.y + title_height;
    for (index, row) in painted.into_iter().enumerate() {
        match row {
            PaintedRow::Section {
                key,
                galley,
                height,
            } => {
                let style = journey.styles.get(&key);
                let band =
                    Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(total_width, height));
                let highlighted = journey.links.get(&key).is_some_and(|url| {
                    link_interaction(ui, band, ("journey-section", index), url, &key)
                });
                let fill = style
                    .and_then(|style| style.fill)
                    .unwrap_or(if highlighted {
                        theme.palette.accent_tint
                    } else {
                        theme.palette.surface_inset
                    });
                painter.rect_filled(band, CornerRadius::same(4), fill);
                painter.galley(
                    Pos2::new(origin.x + 10.0, y + (height - galley.size().y) / 2.0),
                    galley,
                    style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary),
                );
                y += height + 8.0;
            }
            PaintedRow::Task {
                key,
                name,
                score,
                score_text,
                actor_galley,
                height,
            } => {
                let style = journey.styles.get(&key);
                let card =
                    Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(card_width, height));
                let highlighted = journey.links.get(&key).is_some_and(|url| {
                    link_interaction(ui, card, ("journey-task", key.as_str()), url, &key)
                });
                let fill = style
                    .and_then(|style| style.fill)
                    .unwrap_or(if highlighted {
                        theme.palette.accent_tint
                    } else {
                        theme.palette.surface_inset
                    });
                let stroke_color = style
                    .and_then(|style| style.stroke)
                    .unwrap_or(if highlighted {
                        theme.palette.accent
                    } else {
                        theme.palette.border_subtle
                    });
                let stroke_width = style
                    .and_then(|style| style.stroke_width)
                    .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                    .clamp(0.5, 5.0);
                painter.rect_filled(card, CornerRadius::same(theme.radius.button), fill);
                painter.rect_stroke(
                    card,
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(stroke_width, stroke_color),
                    egui::StrokeKind::Inside,
                );
                let stripe = Rect::from_min_size(
                    Pos2::new(card.left(), card.top() + 6.0),
                    Vec2::new(2.0, (height - 12.0).max(0.0)),
                );
                painter.rect_filled(
                    stripe,
                    CornerRadius::same(1),
                    style
                        .and_then(|style| style.stroke)
                        .unwrap_or(theme.palette.accent),
                );
                painter.galley(
                    Pos2::new(card.left() + 12.0, card.top() + 8.0),
                    name.clone(),
                    style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_primary),
                );
                let dots = 5usize;
                let dot_gap = 8.0;
                let total_dots = dots as f32 * dot_gap;
                let score_x = card.right() - 12.0 - total_dots;
                let score_y = card.top() + 15.0;
                let filled = score.round().clamp(0.0, 5.0) as usize;
                for index in 0..dots {
                    let color = if index < filled {
                        theme.palette.accent
                    } else {
                        theme.palette.fill_quaternary
                    };
                    painter.circle_filled(
                        Pos2::new(score_x + index as f32 * dot_gap + 2.5, score_y),
                        2.5,
                        color,
                    );
                }
                let score_galley = painter.layout_no_wrap(
                    score_text,
                    meta_font.clone(),
                    theme.palette.label_tertiary,
                );
                painter.galley(
                    Pos2::new(
                        score_x - 6.0 - score_galley.size().x,
                        score_y - score_galley.size().y / 2.0,
                    ),
                    score_galley,
                    theme.palette.label_tertiary,
                );
                let content_bottom = card.top() + 8.0 + name.size().y;
                if let Some(galley) = actor_galley {
                    let actor_y = content_bottom + 6.0;
                    Icon::Users.paint(
                        painter,
                        Rect::from_center_size(
                            Pos2::new(card.left() + 19.0, actor_y + galley.size().y / 2.0),
                            Vec2::splat(12.0),
                        ),
                        theme.palette.label_tertiary,
                    );
                    painter.galley(
                        Pos2::new(card.left() + 30.0, actor_y),
                        galley,
                        theme.palette.label_tertiary,
                    );
                }
                let _ = content_bottom;
                y += height + 8.0;
            }
        }
    }
}

fn format_score(score: f32) -> String {
    if (score - score.round()).abs() < 1e-4 {
        format!("{}", score.round() as i32)
    } else {
        format!("{score:.1}")
    }
}

fn parse(source: &str) -> Option<Journey> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("journey") {
        return None;
    }
    let mut title = None;
    let mut rows: Vec<Row> = Vec::new();
    let mut tasks = 0usize;
    let mut directives = DiagramDirectives::default();
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        if let Some(rest) = line.strip_prefix("title ") {
            let rest = rest.trim();
            if title.is_none() && !rest.is_empty() {
                title = Some(rest.to_owned());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("section ") {
            let name = rest.trim();
            if name.is_empty() {
                return None;
            }
            rows.push(Row::Section(name.to_owned()));
            continue;
        }
        let parts: Vec<&str> = line.split(':').map(str::trim).collect();
        if parts.len() < 2 || parts[0].is_empty() {
            return None;
        }
        let score: f32 = parts[1].parse().ok()?;
        if !score.is_finite() || !(1.0..=5.0).contains(&score) {
            return None;
        }
        let actors: Vec<String> = parts
            .get(2)
            .map(|actors| {
                actors
                    .split(',')
                    .map(|actor| actor.trim().to_owned())
                    .filter(|actor| !actor.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        tasks += 1;
        if tasks > MAX_TASKS {
            return None;
        }
        rows.push(Row::Task {
            name: parts[0].to_owned(),
            score,
            actors,
        });
    }
    if tasks == 0 {
        return None;
    }
    let known: Vec<String> = rows
        .iter()
        .map(|row| match row {
            Row::Section(name) => name.clone(),
            Row::Task { name, .. } => name.clone(),
        })
        .collect();
    let (links, styles) = directives.resolve(&known)?;
    Some(Journey {
        title,
        rows,
        links,
        styles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_tasks_scores_and_actors() {
        let journey = parse(
            "journey
  title My day
  section Work
    Make tea: 5: Me
    Code: 3.5: Me, Cat
  section Home
    Sleep: 1: Me",
        )
        .expect("parse");
        assert_eq!(journey.title.as_deref(), Some("My day"));
        assert_eq!(journey.rows.len(), 5);
        assert!(matches!(&journey.rows[0], Row::Section(name) if name == "Work"));
        assert!(
            matches!(&journey.rows[2], Row::Task { score, actors, .. } if (*score - 3.5).abs() < 1e-4 && actors.len() == 2)
        );
    }

    #[test]
    fn parses_click_links_and_row_styles() {
        let journey = parse(
            r#"journey
  title Plan
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  section Work
    Make tea: 5: Me
    Code: 4: Me
  class Code hot
  style "Make tea" fill:#eef,stroke-width:2px
  click "Make tea" "https://example.com/tea""#,
        )
        .expect("parse");
        assert_eq!(
            journey.links.get("Make tea").map(String::as_str),
            Some("https://example.com/tea")
        );
        assert_eq!(
            journey
                .styles
                .get("Make tea")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(journey
            .styles
            .get("Code")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"journey
  Task: 3: Me
  click missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_journey() {
        assert!(parse(
            "journey
  Task: 9: Me"
        )
        .is_none());
        assert!(parse(
            "journey
  Task: nope: Me"
        )
        .is_none());
        assert!(parse(
            "journey
  orphan"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_journey(
            "pie
 \"A\" : 1"
        ));
        assert!(is_journey(
            "%% x
journey
  A: 3: Me"
        ));
    }
}
