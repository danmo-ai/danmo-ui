//! Mermaid timeline parsing and vertical layout.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Section(String),
    Period { period: String, events: Vec<String> },
}

#[derive(Clone, Debug, PartialEq)]
struct Timeline {
    title: Option<String>,
    rows: Vec<Row>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_PERIODS: usize = 16;
const MAX_EVENTS: usize = 32;

pub(crate) fn is_timeline(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("timeline"))
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let timeline = parse(source)?;
    if !timeline
        .rows
        .iter()
        .any(|row| matches!(row, Row::Period { .. }))
    {
        return None;
    }
    paint(ui, theme, &timeline);
    Some("timeline · 时间线布局")
}

fn paint(ui: &mut Ui, theme: &Theme, timeline: &Timeline) {
    let title_font = theme.font_id(TextRole::Nav);
    let period_font = theme.font_id(TextRole::Caption);
    let event_font = theme.small_font();
    let section_font = theme.font_id(TextRole::Caption);

    let title_galley = timeline.title.as_ref().map(|title| {
        ui.painter()
            .layout_no_wrap(title.clone(), title_font, theme.palette.label_primary)
    });
    let period_galleys: Vec<Option<Arc<egui::Galley>>> = timeline
        .rows
        .iter()
        .map(|row| match row {
            Row::Period { period, .. } => {
                let color = timeline
                    .styles
                    .get(period)
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                Some(
                    ui.painter()
                        .layout_no_wrap(period.clone(), period_font.clone(), color),
                )
            }
            Row::Section(_) => None,
        })
        .collect();
    let section_galleys: Vec<Option<Arc<egui::Galley>>> = timeline
        .rows
        .iter()
        .map(|row| match row {
            Row::Section(name) => {
                let color = timeline
                    .styles
                    .get(name)
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_secondary);
                Some(
                    ui.painter()
                        .layout_no_wrap(name.clone(), section_font.clone(), color),
                )
            }
            Row::Period { .. } => None,
        })
        .collect();
    let left_width = period_galleys
        .iter()
        .flatten()
        .map(|galley| galley.size().x + 24.0)
        .fold(88.0_f32, f32::max)
        .min(180.0);
    let available = ui.available_width().max(280.0);
    let total_width = available.min(820.0);
    let spine_x = left_width + 10.0;
    let card_x = spine_x + 20.0;
    let card_width = (total_width - card_x - 8.0).max(120.0);
    let title_height = title_galley.as_ref().map_or(0.0, |g| g.size().y + 10.0);

    enum PaintedRow<'a> {
        Section {
            key: String,
            galley: &'a Arc<egui::Galley>,
            height: f32,
        },
        Period {
            key: String,
            period: &'a Arc<egui::Galley>,
            event_keys: Vec<String>,
            events: Vec<Arc<egui::Galley>>,
            height: f32,
        },
    }
    let mut painted = Vec::with_capacity(timeline.rows.len());
    for (index, row) in timeline.rows.iter().enumerate() {
        match row {
            Row::Section(name) => {
                let galley = section_galleys[index].as_ref().expect("section galley");
                painted.push(PaintedRow::Section {
                    key: name.clone(),
                    galley,
                    height: (galley.size().y + 12.0).max(26.0),
                });
            }
            Row::Period {
                period: period_name,
                events,
            } => {
                let period = period_galleys[index].as_ref().expect("period galley");
                let event_galleys: Vec<_> = events
                    .iter()
                    .map(|event| {
                        let color = timeline
                            .styles
                            .get(event)
                            .and_then(|style| style.color)
                            .unwrap_or(theme.palette.label_primary);
                        ui.painter().layout(
                            event.clone(),
                            event_font.clone(),
                            color,
                            (card_width - 22.0).max(40.0),
                        )
                    })
                    .collect();
                let mut height = 0.0_f32;
                for (event_index, galley) in event_galleys.iter().enumerate() {
                    if event_index > 0 {
                        height += 8.0;
                    }
                    height += (galley.size().y + 14.0).max(28.0);
                }
                painted.push(PaintedRow::Period {
                    key: period_name.clone(),
                    period,
                    event_keys: events.clone(),
                    events: event_galleys,
                    height: height.max(28.0),
                });
            }
        }
    }
    let rows_height: f32 = painted
        .iter()
        .map(|row| match row {
            PaintedRow::Section { height, .. } => *height + 6.0,
            PaintedRow::Period { height, .. } => *height + 10.0,
        })
        .sum();
    let size = Vec2::new(total_width + 8.0, title_height + rows_height + 10.0);

    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let origin = rect.min + Vec2::new(4.0, 2.0);
    let painter = ui.painter();
    if let Some(galley) = &title_galley {
        painter.galley(origin, galley.clone(), theme.palette.label_primary);
    }
    let spine_x = origin.x + spine_x;
    let card_x = origin.x + card_x;
    let rows_top = origin.y + title_height;
    let spine_top = rows_top + 4.0;
    let spine_bottom = rows_top + rows_height.max(10.0);
    painter.line_segment(
        [
            Pos2::new(spine_x, spine_top),
            Pos2::new(spine_x, spine_bottom),
        ],
        Stroke::new(1.5, theme.palette.accent_border),
    );

    let mut y = rows_top;
    for (row_index, row) in painted.iter().enumerate() {
        match row {
            PaintedRow::Section {
                key,
                galley,
                height,
            } => {
                let style = timeline.styles.get(key);
                let band =
                    Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(total_width, *height));
                let highlighted = timeline.links.get(key).is_some_and(|url| {
                    link_interaction(ui, band, ("timeline-section", row_index), url, key)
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
                    Pos2::new(origin.x + 10.0, y + (*height - galley.size().y) / 2.0),
                    (*galley).clone(),
                    style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary),
                );
                y += *height + 6.0;
            }
            PaintedRow::Period {
                key,
                period,
                event_keys,
                events,
                height,
            } => {
                let period_style = timeline.styles.get(key);
                let first_card_height = events
                    .first()
                    .map(|galley| (galley.size().y + 14.0).max(28.0))
                    .unwrap_or(28.0);
                let anchor_y = y + first_card_height / 2.0;
                painter.circle_filled(Pos2::new(spine_x, anchor_y), 5.0, theme.palette.bg_page);
                painter.circle_filled(Pos2::new(spine_x, anchor_y), 4.0, theme.palette.accent);
                let period_x = (spine_x - 12.0 - period.size().x).max(origin.x);
                let period_rect = Rect::from_min_size(
                    Pos2::new(period_x, anchor_y - period.size().y / 2.0),
                    period.size(),
                );
                let period_highlighted = timeline.links.get(key).is_some_and(|url| {
                    link_interaction(ui, period_rect, ("timeline-period", row_index), url, key)
                });
                if period_highlighted {
                    painter.rect_filled(
                        period_rect.expand2(Vec2::new(4.0, 2.0)),
                        CornerRadius::same(3),
                        theme.palette.accent_tint,
                    );
                }
                painter.galley(
                    Pos2::new(period_x, anchor_y - period.size().y / 2.0),
                    (*period).clone(),
                    period_style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_primary),
                );
                let mut card_y = y;
                if events.is_empty() {
                    let card =
                        Rect::from_min_size(Pos2::new(card_x, card_y), Vec2::new(card_width, 28.0));
                    painter.rect_stroke(
                        card,
                        CornerRadius::same(4),
                        Stroke::new(1.0, theme.palette.border_subtle),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    for (event_index, galley) in events.iter().enumerate() {
                        let event_key = &event_keys[event_index];
                        let style = timeline.styles.get(event_key);
                        let card_height = (galley.size().y + 14.0).max(28.0);
                        let card = Rect::from_min_size(
                            Pos2::new(card_x, card_y),
                            Vec2::new(card_width, card_height),
                        );
                        let highlighted = timeline.links.get(event_key).is_some_and(|url| {
                            link_interaction(
                                ui,
                                card,
                                ("timeline-event", row_index, event_index),
                                url,
                                event_key,
                            )
                        });
                        let fill = style
                            .and_then(|style| style.fill)
                            .unwrap_or(if highlighted {
                                theme.palette.accent_tint
                            } else {
                                theme.palette.surface_inset
                            });
                        let stroke_color =
                            style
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
                        painter.rect_filled(card, CornerRadius::same(4), fill);
                        painter.rect_stroke(
                            card,
                            CornerRadius::same(4),
                            Stroke::new(stroke_width, stroke_color),
                            egui::StrokeKind::Inside,
                        );
                        let stripe = Rect::from_min_size(
                            Pos2::new(card.left(), card.top() + 4.0),
                            Vec2::new(2.0, (card_height - 8.0).max(0.0)),
                        );
                        painter.rect_filled(
                            stripe,
                            CornerRadius::same(1),
                            style
                                .and_then(|style| style.stroke)
                                .unwrap_or(theme.palette.accent),
                        );
                        painter.galley(
                            Pos2::new(card.left() + 11.0, card_y + 7.0),
                            galley.clone(),
                            style
                                .and_then(|style| style.color)
                                .unwrap_or(theme.palette.label_primary),
                        );
                        card_y += card_height + 8.0;
                    }
                }
                let _ = height;
                y += height + 10.0;
            }
        }
    }
}

fn parse(source: &str) -> Option<Timeline> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("timeline") {
        return None;
    }
    let mut title = None;
    let mut current_section: Option<String> = None;
    let mut rows: Vec<Row> = Vec::new();
    let mut periods = 0usize;
    let mut events_total = 0usize;
    let mut directives = DiagramDirectives::default();

    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let lower = line.to_ascii_lowercase();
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
            if current_section.as_deref() != Some(name) {
                current_section = Some(name.to_owned());
                rows.push(Row::Section(name.to_owned()));
            }
            continue;
        }
        if !line.contains(':') {
            return None;
        }
        let parts: Vec<&str> = line.split(':').map(str::trim).collect();
        let period = parts.first().copied().unwrap_or("");
        let events: Vec<String> = parts
            .iter()
            .skip(1)
            .filter(|event| !event.is_empty())
            .map(|event| (*event).to_owned())
            .collect();
        if period.is_empty() {
            let Some(Row::Period {
                events: existing, ..
            }) = rows.last_mut()
            else {
                return None;
            };
            events_total += events.len();
            if events_total > MAX_EVENTS {
                return None;
            }
            existing.extend(events);
            continue;
        }
        periods += 1;
        events_total += events.len();
        if periods > MAX_PERIODS || events_total > MAX_EVENTS {
            return None;
        }
        let _ = lower;
        rows.push(Row::Period {
            period: period.to_owned(),
            events,
        });
    }
    if periods == 0 {
        return None;
    }
    let mut known: Vec<String> = Vec::new();
    for row in &rows {
        match row {
            Row::Section(name) => known.push(name.clone()),
            Row::Period { period, events } => {
                known.push(period.clone());
                known.extend(events.iter().cloned());
            }
        }
    }
    let (links, styles) = directives.resolve(&known)?;
    Some(Timeline {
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
    fn parses_periods_events_sections_and_continuations() {
        let timeline = parse(
            "timeline
  title History
  section Early
  2002 : LinkedIn
  2004 : Facebook : Google
       : Instagram
  section Later
  2005 : YouTube",
        )
        .expect("parse");
        assert_eq!(timeline.title.as_deref(), Some("History"));
        assert_eq!(timeline.rows.len(), 5);
        assert!(matches!(&timeline.rows[0], Row::Section(name) if name == "Early"));
        assert!(matches!(&timeline.rows[2], Row::Period { events, .. } if events.len() == 3));
        assert!(matches!(&timeline.rows[4], Row::Period { period, .. } if period == "2005"));
    }

    #[test]
    fn parses_click_links_and_event_styles() {
        let timeline = parse(
            r#"timeline
  title History
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  2002 : LinkedIn
  2004 : Facebook
  class LinkedIn hot
  style Facebook fill:#eef,stroke-width:2px
  click LinkedIn "https://example.com/linkedin""#,
        )
        .expect("parse");
        assert_eq!(
            timeline.links.get("LinkedIn").map(String::as_str),
            Some("https://example.com/linkedin")
        );
        assert_eq!(
            timeline
                .styles
                .get("Facebook")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(timeline
            .styles
            .get("LinkedIn")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"timeline
  2002 : Event
  click missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_timeline() {
        assert!(parse(
            "timeline
  orphan line"
        )
        .is_none());
        assert!(parse(
            "timeline
  : no period"
        )
        .is_none());
        assert!(parse(
            "timeline
  title Only"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_timeline(
            "pie
 \"A\" : 1"
        ));
        assert!(is_timeline(
            "%% comment
timeline
  2002 : A"
        ));
    }
}
