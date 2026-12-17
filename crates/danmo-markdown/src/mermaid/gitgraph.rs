//! Mermaid gitGraph parsing and lane rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommitType {
    Normal,
    Reverse,
    Highlight,
}

#[derive(Clone, Debug, PartialEq)]
struct ParentEdge {
    commit: usize,
    lane: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Commit {
    id: Option<String>,
    tag: Option<String>,
    kind: CommitType,
    lane: usize,
    parents: Vec<ParentEdge>,
}

#[derive(Clone, Debug, PartialEq)]
struct Branch {
    name: String,
    lane: usize,
    head: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
struct GitGraph {
    commits: Vec<Commit>,
    branches: Vec<Branch>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_BRANCHES: usize = 8;
const MAX_COMMITS: usize = 64;

pub(crate) fn is_git_graph(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("gitGraph"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let graph = parse(source)?;
    if graph.commits.is_empty() {
        return None;
    }
    paint(ui, theme, &graph);
    Some("gitGraph · 提交图布局")
}

fn palette(theme: &Theme) -> [egui::Color32; 8] {
    let p = &theme.palette;
    [
        p.accent,
        p.success,
        p.warning,
        p.syntax.type_name,
        p.syntax.keyword,
        p.syntax.function,
        p.danger,
        p.syntax.string,
    ]
}

fn paint(ui: &mut Ui, theme: &Theme, graph: &GitGraph) {
    let font = theme.font_id(TextRole::Caption);
    let meta_font = theme.small_font();
    let lane_height = 52.0;
    let spacing = 58.0;
    let top_padding = 14.0;
    let branch_galleys: Vec<_> = graph
        .branches
        .iter()
        .map(|branch| {
            ui.painter().layout_no_wrap(
                branch.name.clone(),
                font.clone(),
                theme.palette.label_secondary,
            )
        })
        .collect();
    let label_width = branch_galleys
        .iter()
        .map(|galley| galley.size().x + 26.0)
        .fold(72.0_f32, f32::max)
        .min(160.0);
    let chart_x = label_width + 8.0;
    let commit_start = chart_x + 24.0;
    let total_width = commit_start + graph.commits.len() as f32 * spacing + 36.0;
    let total_height = top_padding + graph.branches.len() as f32 * lane_height + 14.0;
    let colors = palette(theme);
    let size = Vec2::new(total_width, total_height);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-gitgraph-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::new(4.0, 2.0);
            let painter = ui.painter();
            let lane_y = |lane: usize| {
                origin.y + top_padding + lane as f32 * lane_height + lane_height / 2.0
            };
            let commit_x = |index: usize| origin.x + commit_start + index as f32 * spacing;

            for (lane, galley) in branch_galleys.iter().enumerate() {
                let y = lane_y(lane);
                let color = colors[lane % colors.len()];
                painter.circle_filled(Pos2::new(origin.x + 8.0, y), 4.0, color);
                let clip = painter.with_clip_rect(Rect::from_min_size(
                    Pos2::new(origin.x + 16.0, origin.y),
                    Vec2::new(label_width - 16.0, total_height),
                ));
                clip.galley(
                    Pos2::new(origin.x + 16.0, y - galley.size().y / 2.0),
                    galley.clone(),
                    theme.palette.label_secondary,
                );
            }

            for (index, commit) in graph.commits.iter().enumerate() {
                let child_x = commit_x(index);
                let child_y = lane_y(commit.lane);
                for edge in &commit.parents {
                    let parent_x = commit_x(edge.commit);
                    let parent_y = lane_y(graph.commits[edge.commit].lane);
                    let stroke = Stroke::new(1.6, colors[edge.lane % colors.len()]);
                    if (parent_y - child_y).abs() < 0.5 {
                        painter.line_segment(
                            [
                                Pos2::new(parent_x + 7.0, parent_y),
                                Pos2::new(child_x - 7.0, child_y),
                            ],
                            stroke,
                        );
                    } else {
                        let middle_x = parent_x + (child_x - parent_x) * 0.5;
                        painter.line_segment(
                            [
                                Pos2::new(parent_x + 7.0, parent_y),
                                Pos2::new(middle_x, parent_y),
                            ],
                            stroke,
                        );
                        painter.line_segment(
                            [Pos2::new(middle_x, parent_y), Pos2::new(middle_x, child_y)],
                            stroke,
                        );
                        painter.line_segment(
                            [
                                Pos2::new(middle_x, child_y),
                                Pos2::new(child_x - 7.0, child_y),
                            ],
                            stroke,
                        );
                    }
                }
            }

            for (index, commit) in graph.commits.iter().enumerate() {
                let center = Pos2::new(commit_x(index), lane_y(commit.lane));
                let base_color = colors[commit.lane % colors.len()];
                let style = commit.id.as_ref().and_then(|id| graph.styles.get(id));
                let color = style.and_then(|style| style.fill).unwrap_or(base_color);
                let stroke_color = style.and_then(|style| style.stroke).unwrap_or(base_color);
                let stroke_width = style
                    .and_then(|style| style.stroke_width)
                    .unwrap_or(1.6)
                    .clamp(0.5, 5.0);
                let interact_rect = Rect::from_center_size(
                    Pos2::new(center.x, center.y),
                    Vec2::new(spacing - 6.0, 42.0),
                );
                let highlighted = commit.id.as_ref().is_some_and(|id| {
                    graph.links.get(id).is_some_and(|url| {
                        link_interaction(ui, interact_rect, ("gitgraph", index), url, id)
                    })
                });
                match commit.kind {
                    CommitType::Normal => {
                        painter.circle_filled(center, 6.0, color);
                    }
                    CommitType::Reverse => {
                        painter.circle_filled(center, 6.0, theme.palette.bg_base);
                        painter.circle_stroke(center, 5.5, Stroke::new(stroke_width, stroke_color));
                    }
                    CommitType::Highlight => {
                        painter.circle_stroke(center, 8.5, Stroke::new(stroke_width, stroke_color));
                        painter.circle_filled(center, 5.0, color);
                    }
                }
                if highlighted {
                    painter.circle_stroke(center, 11.0, Stroke::new(1.0, theme.palette.accent));
                }
                let text_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_tertiary);
                if let Some(id) = &commit.id {
                    let galley = painter.layout_no_wrap(id.clone(), meta_font.clone(), text_color);
                    let clip = painter.with_clip_rect(Rect::from_min_max(
                        Pos2::new(center.x - spacing / 2.0, 0.0),
                        Pos2::new(center.x + spacing / 2.0, total_height),
                    ));
                    clip.galley(
                        Pos2::new(center.x - galley.size().x / 2.0, center.y - 21.0),
                        galley,
                        text_color,
                    );
                }
                if let Some(tag) = &commit.tag {
                    let galley = painter.layout_no_wrap(
                        tag.clone(),
                        meta_font.clone(),
                        style
                            .and_then(|style| style.color)
                            .unwrap_or(theme.palette.label_secondary),
                    );
                    let pill = Rect::from_center_size(
                        Pos2::new(center.x, center.y + 17.0),
                        Vec2::new(galley.size().x + 10.0, 16.0),
                    );
                    painter.rect_filled(pill, CornerRadius::same(4), theme.palette.surface_inset);
                    painter.rect_stroke(
                        pill,
                        CornerRadius::same(4),
                        Stroke::new(stroke_width, stroke_color),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(
                        Pos2::new(
                            center.x - galley.size().x / 2.0,
                            center.y + 17.0 - galley.size().y / 2.0,
                        ),
                        galley,
                        theme.palette.label_secondary,
                    );
                }
            }
        });
}

fn parse(source: &str) -> Option<GitGraph> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header
        .split_whitespace()
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case("gitGraph"))
    {
        return None;
    }
    let mut commits: Vec<Commit> = Vec::new();
    let mut branches: Vec<Branch> = vec![Branch {
        name: "main".to_owned(),
        lane: 0,
        head: None,
    }];
    let mut current = 0usize;
    let mut directives = DiagramDirectives::default();

    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("acctitle") || lower.starts_with("accdescr") {
            continue;
        }
        if line == "commit" || line.starts_with("commit ") {
            if commits.len() >= MAX_COMMITS {
                return None;
            }
            let rest = line["commit".len()..].trim();
            let (id, tag, kind) = parse_commit_args(rest)?;
            let lane = branches[current].lane;
            let parent = branches[current]
                .head
                .map(|commit| ParentEdge { commit, lane });
            let index = commits.len();
            commits.push(Commit {
                id,
                tag,
                kind,
                lane,
                parents: parent.into_iter().collect(),
            });
            branches[current].head = Some(index);
            continue;
        }
        if let Some(rest) = line.strip_prefix("branch ") {
            let name = rest.split_whitespace().next().unwrap_or("");
            if name.is_empty() || branches.iter().any(|branch| branch.name == name) {
                return None;
            }
            if branches.len() >= MAX_BRANCHES {
                return None;
            }
            let lane = branches.len();
            let head = branches[current].head;
            branches.push(Branch {
                name: name.to_owned(),
                lane,
                head,
            });
            current = lane;
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("checkout ")
            .or_else(|| line.strip_prefix("switch "))
        {
            let name = rest.split_whitespace().next().unwrap_or("");
            let index = branches.iter().position(|branch| branch.name == name)?;
            current = index;
            continue;
        }
        if let Some(rest) = line.strip_prefix("merge ") {
            let mut tokens = rest.split_whitespace();
            let name = tokens.next()?;
            let target = branches.iter().position(|branch| branch.name == name)?;
            let args = rest[name.len()..].trim();
            let (id, tag, kind) = parse_commit_args(args)?;
            let mut parents = Vec::new();
            let current_lane = branches[current].lane;
            if let Some(head) = branches[current].head {
                parents.push(ParentEdge {
                    commit: head,
                    lane: current_lane,
                });
            }
            if let Some(head) = branches[target].head {
                if branches[current].head != Some(head) {
                    parents.push(ParentEdge {
                        commit: head,
                        lane: branches[target].lane,
                    });
                }
            }
            if commits.len() >= MAX_COMMITS {
                return None;
            }
            let index = commits.len();
            commits.push(Commit {
                id,
                tag,
                kind,
                lane: current_lane,
                parents,
            });
            branches[current].head = Some(index);
            continue;
        }
        return None;
    }
    let known: Vec<String> = commits
        .iter()
        .filter_map(|commit| commit.id.clone())
        .collect();
    let (links, styles) = directives.resolve(&known)?;
    Some(GitGraph {
        commits,
        branches,
        links,
        styles,
    })
}

fn parse_commit_args(rest: &str) -> Option<(Option<String>, Option<String>, CommitType)> {
    let mut id = None;
    let mut tag = None;
    let mut kind = CommitType::Normal;
    let mut text = rest.trim();
    while !text.is_empty() {
        let colon = text.find(':')?;
        let key = text[..colon].trim().to_ascii_lowercase();
        let after = text[colon + 1..].trim_start();
        let (value, remainder) = if let Some(quoted) = after.strip_prefix('"') {
            let end = quoted.find('"')?;
            (&quoted[..end], quoted[end + 1..].trim_start())
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            (&after[..end], after[end..].trim_start())
        };
        match key.as_str() {
            "id" => id = Some(value.to_owned()),
            "tag" => tag = Some(value.to_owned()),
            "type" => {
                kind = match value.to_ascii_lowercase().as_str() {
                    "normal" => CommitType::Normal,
                    "reverse" => CommitType::Reverse,
                    "highlight" => CommitType::Highlight,
                    _ => return None,
                }
            }
            "msg" => {}
            _ => return None,
        }
        text = remainder;
    }
    Some((id, tag, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commits_branches_merges_and_styles() {
        let graph = parse(
            "gitGraph
  commit id: \"c0\" tag: \"v0\"
  branch develop
  commit id: \"d1\" type: HIGHLIGHT
  checkout main
  merge develop id: \"m1\" type: REVERSE
  commit",
        )
        .expect("parse");
        assert_eq!(graph.branches.len(), 2);
        assert_eq!(graph.commits.len(), 4);
        assert_eq!(graph.commits[0].id.as_deref(), Some("c0"));
        assert_eq!(graph.commits[0].tag.as_deref(), Some("v0"));
        assert_eq!(graph.commits[1].lane, 1);
        assert_eq!(graph.commits[1].kind, CommitType::Highlight);
        assert_eq!(graph.commits[1].parents.len(), 1);
        assert_eq!(graph.commits[2].parents.len(), 2);
        assert_eq!(graph.commits[2].kind, CommitType::Reverse);
        assert_eq!(graph.commits[3].parents.len(), 1);
        assert_eq!(graph.commits[3].parents[0].commit, 2);
    }

    #[test]
    fn parses_click_links_and_commit_styles() {
        let graph = parse(
            r#"gitGraph
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 commit id: "c0"
 commit id: "c1"
 class c0 hot
 style c1 fill:#eef,stroke-width:2px
 click c0 "https://example.com/c0""#,
        )
        .expect("parse");
        assert_eq!(
            graph.links.get("c0").map(String::as_str),
            Some("https://example.com/c0")
        );
        assert_eq!(
            graph.styles.get("c1").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(graph
            .styles
            .get("c0")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"gitGraph
 commit id: "c0"
 click missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_git_graph() {
        assert!(parse(
            "gitGraph
  checkout missing"
        )
        .is_none());
        assert!(parse(
            "gitGraph
  branch main"
        )
        .is_none());
        assert!(parse(
            "gitGraph
  commit type: BOGUS"
        )
        .is_none());
        assert!(parse(
            "gitGraph
  cherry-pick abc"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_git_graph(
            "pie
 \"A\" : 1"
        ));
        assert!(is_git_graph(
            "%% x
gitGraph
 commit"
        ));
    }
}
