//! Mermaid gantt chart parsing and rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Flags {
    done: bool,
    active: bool,
    crit: bool,
    milestone: bool,
}

#[derive(Clone, Debug)]
enum StartSpec {
    Date(f64),
    After(String),
}

#[derive(Clone, Debug)]
enum EndSpec {
    Duration(f64),
    Date(f64),
}

#[derive(Clone, Debug)]
struct RawTask {
    name: String,
    section: Option<String>,
    id: Option<String>,
    flags: Flags,
    start: StartSpec,
    end: EndSpec,
}

#[derive(Clone, Debug, PartialEq)]
struct Task {
    id: Option<String>,
    name: String,
    section: Option<String>,
    flags: Flags,
    start: f64,
    duration: f64,
}

struct Row {
    task: Option<usize>,
    section: Option<String>,
    height: f32,
}

#[derive(Clone, Debug)]
struct Gantt {
    title: Option<String>,
    tasks: Vec<Task>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_TASKS: usize = 60;

pub(crate) fn is_gantt(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("gantt"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let gantt = parse(source)?;
    if gantt.tasks.is_empty() {
        return None;
    }
    paint(ui, theme, &gantt);
    Some("gantt · 甘特图布局")
}

fn paint(ui: &mut Ui, theme: &Theme, gantt: &Gantt) {
    let title_font = theme.font_id(TextRole::Nav);
    let section_font = theme.font_id(TextRole::Caption);
    let task_font = theme.small_font();
    let axis_font = theme.small_font();

    let start = gantt
        .tasks
        .iter()
        .map(|task| task.start)
        .fold(f64::INFINITY, f64::min);
    let end = gantt
        .tasks
        .iter()
        .map(|task| task.start + task.duration)
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (end - start).max(1.0);

    let title_galley = gantt.title.as_ref().map(|title| {
        ui.painter()
            .layout_no_wrap(title.clone(), title_font, theme.palette.label_primary)
    });
    let task_galleys: Vec<_> = gantt
        .tasks
        .iter()
        .map(|task| {
            let color = task
                .id
                .as_ref()
                .and_then(|id| gantt.styles.get(id))
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_secondary);
            ui.painter()
                .layout_no_wrap(task.name.clone(), task_font.clone(), color)
        })
        .collect();
    let section_galleys: Vec<_> = gantt
        .tasks
        .iter()
        .map(|task| {
            task.section.as_ref().map(|name| {
                ui.painter().layout_no_wrap(
                    name.clone(),
                    section_font.clone(),
                    theme.palette.label_tertiary,
                )
            })
        })
        .collect();

    let mut label_width = 110.0_f32;
    for galley in &task_galleys {
        label_width = label_width.max(galley.size().x + 20.0);
    }
    for galley in section_galleys.iter().flatten() {
        label_width = label_width.max(galley.size().x + 24.0);
    }
    let label_width = label_width.min(240.0);

    let title_height = title_galley.as_ref().map_or(0.0, |g| g.size().y + 10.0);
    let axis_height = 22.0;
    let section_height = 24.0;
    let task_height = 28.0;
    let mut rows: Vec<Row> = Vec::new();
    let mut current_section: Option<Option<String>> = None;
    for (index, task) in gantt.tasks.iter().enumerate() {
        if current_section.as_ref() != Some(&task.section) {
            if let Some(name) = &task.section {
                rows.push(Row {
                    task: None,
                    section: Some(name.clone()),
                    height: section_height,
                });
            }
            current_section = Some(task.section.clone());
        }
        rows.push(Row {
            task: Some(index),
            section: None,
            height: task_height,
        });
    }
    let rows_height: f32 = rows.iter().map(|row| row.height).sum();

    let available = ui.available_width().max(360.0);
    let chart_width = (available - label_width - 28.0).clamp(240.0, 760.0);
    let chart_x_offset = label_width + 16.0;
    let total_width = chart_x_offset + chart_width + 8.0;
    let total_height = title_height + axis_height + rows_height + 10.0;
    let size = Vec2::new(total_width, total_height);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-gantt-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::new(4.0, 2.0);
            let painter = ui.painter();
            if let Some(galley) = &title_galley {
                painter.galley(origin, galley.clone(), theme.palette.label_primary);
            }
            let chart_x = origin.x + chart_x_offset;
            let axis_y = origin.y + title_height;
            let rows_top = axis_y + axis_height;

            let step = [1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 14.0, 21.0, 30.0, 60.0]
                .into_iter()
                .find(|step| span / step <= 8.0)
                .unwrap_or(90.0);
            let first_tick = start.floor() as i64;
            let last_tick = (start + span).ceil() as i64;
            let mut tick = first_tick;
            while tick <= last_tick + step as i64 {
                let x =
                    chart_x + ((tick as f64 - start) / span).clamp(0.0, 1.0) as f32 * chart_width;
                painter.line_segment(
                    [
                        Pos2::new(x, rows_top - 4.0),
                        Pos2::new(x, rows_top + rows_height),
                    ],
                    Stroke::new(1.0, theme.palette.border_subtle),
                );
                let (_, month, day) = civil_from_days(tick);
                let label = format!("{month:02}-{day:02}");
                let galley =
                    painter.layout_no_wrap(label, axis_font.clone(), theme.palette.label_tertiary);
                let label_x = (x - galley.size().x / 2.0)
                    .clamp(chart_x, chart_x + chart_width - galley.size().x);
                painter.galley(
                    Pos2::new(label_x, axis_y + 2.0),
                    galley,
                    theme.palette.label_tertiary,
                );
                tick += step as i64;
            }
            painter.line_segment(
                [
                    Pos2::new(origin.x, rows_top),
                    Pos2::new(origin.x + total_width - 8.0, rows_top),
                ],
                Stroke::new(1.0, theme.palette.border_subtle),
            );

            let label_clip = Rect::from_min_size(origin, Vec2::new(label_width, total_height));
            let label_painter = painter.with_clip_rect(label_clip);
            let mut y = rows_top;
            for row in &rows {
                if let Some(index) = row.task {
                    let task = &gantt.tasks[index];
                    let galley = &task_galleys[index];
                    label_painter.galley(
                        Pos2::new(origin.x + 4.0, y + (row.height - galley.size().y) / 2.0),
                        galley.clone(),
                        theme.palette.label_secondary,
                    );
                    let base_color = if task.flags.crit {
                        theme.palette.danger
                    } else if task.flags.done {
                        theme.palette.success
                    } else if task.flags.active {
                        theme.palette.accent_pressed
                    } else {
                        theme.palette.accent
                    };
                    let style = task.id.as_ref().and_then(|id| gantt.styles.get(id));
                    let color = style.and_then(|style| style.fill).unwrap_or(base_color);
                    let link = task
                        .id
                        .as_ref()
                        .and_then(|id| gantt.links.get(id).map(|url| (id, url)));
                    let x0 = chart_x + ((task.start - start) / span) as f32 * chart_width;
                    let x1 = chart_x
                        + ((task.start + task.duration - start) / span) as f32 * chart_width;
                    let diamond = task.flags.milestone || task.duration <= 0.0;
                    let center = Pos2::new(x0, y + row.height / 2.0);
                    let bar = Rect::from_min_max(
                        Pos2::new(x0, y + (row.height - 14.0) / 2.0),
                        Pos2::new(x1.max(x0 + 4.0), y + (row.height + 14.0) / 2.0),
                    );
                    let interact = if diamond {
                        Rect::from_center_size(center, Vec2::splat(18.0))
                    } else {
                        bar.expand(1.0)
                    };
                    let highlighted = link.is_some_and(|(id, url)| {
                        link_interaction(ui, interact, ("gantt", index), url, id)
                    });
                    let stroke_color =
                        style
                            .and_then(|style| style.stroke)
                            .unwrap_or(if highlighted {
                                theme.palette.accent
                            } else {
                                egui::Color32::TRANSPARENT
                            });
                    let stroke_width = style
                        .and_then(|style| style.stroke_width)
                        .unwrap_or(if highlighted { 1.6 } else { 1.0 })
                        .clamp(0.5, 5.0);
                    if diamond {
                        let radius = 7.0;
                        let stroke = if stroke_color == egui::Color32::TRANSPARENT {
                            Stroke::NONE
                        } else {
                            Stroke::new(stroke_width, stroke_color)
                        };
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(center.x, center.y - radius),
                                Pos2::new(center.x + radius, center.y),
                                Pos2::new(center.x, center.y + radius),
                                Pos2::new(center.x - radius, center.y),
                            ],
                            color,
                            stroke,
                        ));
                    } else {
                        painter.rect_filled(bar, CornerRadius::same(4), color);
                        let lit = Rect::from_min_size(bar.min, Vec2::new(bar.width(), 0.5));
                        painter.rect_filled(
                            lit,
                            CornerRadius::same(4),
                            theme.palette.elevation_lit,
                        );
                        if stroke_color != egui::Color32::TRANSPARENT {
                            painter.rect_stroke(
                                bar.expand(stroke_width / 2.0),
                                CornerRadius::same(5),
                                Stroke::new(stroke_width, stroke_color),
                                egui::StrokeKind::Middle,
                            );
                        }
                    }
                } else if let Some(name) = &row.section {
                    let band = Rect::from_min_size(
                        Pos2::new(origin.x, y),
                        Vec2::new(total_width - 8.0, row.height),
                    );
                    painter.rect_filled(band, CornerRadius::same(4), theme.palette.surface_inset);
                    let galley = painter.layout_no_wrap(
                        name.clone(),
                        section_font.clone(),
                        theme.palette.label_tertiary,
                    );
                    painter.galley(
                        Pos2::new(origin.x + 10.0, y + (row.height - galley.size().y) / 2.0),
                        galley,
                        theme.palette.label_tertiary,
                    );
                }
                y += row.height;
            }
        });
}

fn parse(source: &str) -> Option<Gantt> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header
        .split_whitespace()
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case("gantt"))
    {
        return None;
    }
    let mut title = None;
    let mut section: Option<String> = None;
    let mut raw: Vec<RawTask> = Vec::new();
    let mut directives = DiagramDirectives::default();

    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = line.strip_prefix("title ") {
            if title.is_none() && !rest.trim().is_empty() {
                title = Some(rest.trim().to_owned());
            }
            continue;
        }
        if lower.starts_with("dateformat") {
            let rest = line["dateformat".len()..].trim();
            if !rest.eq_ignore_ascii_case("YYYY-MM-DD") {
                return None;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("section ") {
            let name = rest.trim();
            if name.is_empty() {
                return None;
            }
            section = Some(name.to_owned());
            continue;
        }
        if lower.starts_with("axisformat ")
            || lower.starts_with("excludes ")
            || lower.starts_with("todaymarker")
            || lower.starts_with("tickinterval ")
            || lower.starts_with("weekday ")
            || lower.starts_with("displaymode ")
            || lower.starts_with("acctitle")
            || lower.starts_with("accdescr")
            || lower.starts_with("inclusiveenddates")
            || lower.starts_with("topaxis")
        {
            continue;
        }
        let (name, meta) = line.split_once(':')?;
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let mut flags = Flags::default();
        let mut id: Option<String> = None;
        let mut start: Option<StartSpec> = None;
        let mut end: Option<EndSpec> = None;
        for token in meta
            .split(',')
            .map(str::trim)
            .filter(|token| !token.is_empty())
        {
            let lower_token = token.to_ascii_lowercase();
            match lower_token.as_str() {
                "done" => flags.done = true,
                "active" => flags.active = true,
                "crit" => flags.crit = true,
                "milestone" => flags.milestone = true,
                _ => {
                    if start.is_none() {
                        if let Some(rest) = token.strip_prefix("after ") {
                            let dep = rest.trim();
                            if dep.is_empty() {
                                return None;
                            }
                            start = Some(StartSpec::After(dep.to_owned()));
                        } else if let Some(date) = parse_date(token) {
                            start = Some(StartSpec::Date(date));
                        } else if id.is_none()
                            && !token.contains(' ')
                            && parse_duration(token).is_none()
                        {
                            id = Some(token.to_owned());
                        } else {
                            return None;
                        }
                    } else if end.is_none() {
                        if let Some(days) = parse_duration(token) {
                            end = Some(EndSpec::Duration(days));
                        } else {
                            let date = parse_date(token)?;
                            end = Some(EndSpec::Date(date));
                        }
                    } else {
                        return None;
                    }
                }
            }
        }
        let start = start?;
        let end = match end {
            Some(end) => end,
            None if flags.milestone => EndSpec::Duration(0.0),
            None => return None,
        };
        if raw.len() >= MAX_TASKS {
            return None;
        }
        raw.push(RawTask {
            name: name.to_owned(),
            section: section.clone(),
            id,
            flags,
            start,
            end,
        });
    }
    let mut gantt = resolve(title, raw)?;
    let known: Vec<String> = gantt
        .tasks
        .iter()
        .filter_map(|task| task.id.clone())
        .collect();
    let (links, styles) = directives.resolve(&known)?;
    gantt.links = links;
    gantt.styles = styles;
    Some(gantt)
}

fn resolve(title: Option<String>, raw: Vec<RawTask>) -> Option<Gantt> {
    let mut tasks: Vec<Option<Task>> = vec![None; raw.len()];
    let mut resolved = vec![false; raw.len()];
    loop {
        let mut progressed = false;
        for (index, raw_task) in raw.iter().enumerate() {
            if resolved[index] {
                continue;
            }
            let start = match &raw_task.start {
                StartSpec::Date(day) => *day,
                StartSpec::After(dep) => {
                    let dep_index = raw
                        .iter()
                        .position(|task| task.id.as_deref() == Some(dep.as_str()))?;
                    if !resolved[dep_index] {
                        continue;
                    }
                    let dep_task = tasks[dep_index].as_ref()?;
                    dep_task.start + dep_task.duration
                }
            };
            let duration = match &raw_task.end {
                EndSpec::Duration(days) => *days,
                EndSpec::Date(end_date) => (*end_date - start).max(0.0),
            };
            tasks[index] = Some(Task {
                id: raw_task.id.clone(),
                name: raw_task.name.clone(),
                section: raw_task.section.clone(),
                flags: raw_task.flags,
                start,
                duration,
            });
            resolved[index] = true;
            progressed = true;
        }
        if !progressed {
            break;
        }
    }
    if resolved.iter().any(|done| !done) {
        return None;
    }
    Some(Gantt {
        title,
        tasks: tasks.into_iter().map(Option::unwrap).collect(),
        links: HashMap::new(),
        styles: HashMap::new(),
    })
}

fn parse_date(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.len() != 10 {
        return None;
    }
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    if day > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day) as f64)
}

fn parse_duration(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let split = text
        .find(|ch: char| ch.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let value: f64 = number.trim().parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let days = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "d" => value,
        "w" => value * 7.0,
        "h" => value / 24.0,
        "m" => value / (24.0 * 60.0),
        "s" => value / (24.0 * 3600.0),
        _ => return None,
    };
    Some(days)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month = month as i64;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        let day = days_from_civil(2026, 12, 1);
        assert_eq!(civil_from_days(day), (2026, 12, 1));
        assert_eq!(civil_from_days(day + 31), (2027, 1, 1));
        assert_eq!(parse_date("2026-12-01"), Some(day as f64));
        assert!(parse_date("2026-02-30").is_none());
        assert!(parse_date("2026-13-01").is_none());
        assert_eq!(parse_duration("3d"), Some(3.0));
        assert_eq!(parse_duration("2w"), Some(14.0));
        assert_eq!(parse_duration("12h"), Some(0.5));
        assert!(parse_duration("x").is_none());
    }

    #[test]
    fn parses_sections_flags_dependencies_and_milestones() {
        let gantt = parse(
            "gantt
  title Plan
  dateFormat YYYY-MM-DD
  section Design
  Wireframes :a1, 2026-12-01, 3d
  Review :crit, after a1, 2d
  section Build
  API :done, 2026-12-05, 2026-12-09
  Launch :milestone, m1, 2026-12-10, 0d",
        )
        .expect("parse");
        assert_eq!(gantt.title.as_deref(), Some("Plan"));
        assert_eq!(gantt.tasks.len(), 4);
        assert_eq!(gantt.tasks[0].section.as_deref(), Some("Design"));
        assert_eq!(
            gantt.tasks[1].start,
            gantt.tasks[0].start + gantt.tasks[0].duration
        );
        assert!(gantt.tasks[1].flags.crit);
        assert!(gantt.tasks[2].flags.done);
        assert_eq!(gantt.tasks[2].duration, 4.0);
        assert!(gantt.tasks[3].flags.milestone);
        assert_eq!(gantt.tasks[3].duration, 0.0);
    }

    #[test]
    fn parses_click_links_and_task_styles() {
        let gantt = parse(
            r#"gantt
 dateFormat YYYY-MM-DD
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 section Build
 API :api, 2026-12-01, 3d
 Launch :milestone, m1, 2026-12-05, 0d
 class api hot
 style m1 fill:#eef,stroke-width:2px
 click api "https://example.com/api""#,
        )
        .expect("parse");
        assert_eq!(
            gantt.links.get("api").map(String::as_str),
            Some("https://example.com/api")
        );
        assert_eq!(
            gantt.styles.get("m1").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(gantt
            .styles
            .get("api")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"gantt
 dateFormat YYYY-MM-DD
 API :api, 2026-12-01, 3d
 click missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_gantt_input() {
        assert!(parse(
            "gantt
 Task :2026-12-01"
        )
        .is_none());
        assert!(parse(
            "gantt
 Task :after missing, 2d"
        )
        .is_none());
        assert!(parse(
            "gantt
 dateFormat HH:mm
 Task :2026-12-01, 2d"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_gantt(
            "pie
 \"A\" : 1"
        ));
        assert!(is_gantt(
            "%% x
gantt
 Task :2026-12-01, 1d"
        ));
    }
}
