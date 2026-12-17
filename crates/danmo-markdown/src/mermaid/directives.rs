//! Shared style and click-link directives for Mermaid diagrams.

use std::collections::HashMap;

use egui::{Rect, Sense, Ui};

use super::{
    apply_node_style, merge_node_style, parse_click, parse_node_style, split_last_whitespace_pub,
    NodeStyle,
};

/// Parsed `click` / `classDef` / `class` / `style` directives for a diagram.
#[derive(Default)]
pub(crate) struct DiagramDirectives {
    clicks: Vec<(String, String)>,
    class_defs: Vec<(String, String)>,
    class_assignments: Vec<(Vec<String>, String)>,
    styles: Vec<(String, String)>,
}

impl DiagramDirectives {
    /// Consume one directive line. `Ok(true)` means the line was a valid
    /// directive, `Ok(false)` means it is a regular diagram line, and `Err`
    /// means the directive itself was malformed.
    pub(crate) fn intercept(&mut self, line: &str) -> Result<bool, ()> {
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = parse_click(rest).ok_or(())?;
            if self.clicks.iter().any(|(known, _)| *known == id) {
                return Err(());
            }
            self.clicks.push((id, url));
            return Ok(true);
        }
        if let Some(rest) = line.strip_prefix("classDef ") {
            let (name, raw) = take_directive_token(rest).ok_or(())?;
            if name.is_empty() || raw.trim().is_empty() {
                return Err(());
            }
            self.class_defs.push((name, raw.trim().to_owned()));
            return Ok(true);
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (ids, class_name) = split_last_whitespace_pub(rest).ok_or(())?;
            let ids = split_id_list(ids).ok_or(())?;
            let class_name = class_name.trim();
            if ids.is_empty() || class_name.is_empty() {
                return Err(());
            }
            self.class_assignments.push((ids, class_name.to_owned()));
            return Ok(true);
        }
        if let Some(rest) = line.strip_prefix("style ") {
            let (id, raw) = take_directive_token(rest).ok_or(())?;
            if id.is_empty() || raw.trim().is_empty() {
                return Err(());
            }
            self.styles.push((id, raw.trim().to_owned()));
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn resolve(
        &self,
        known: &[String],
    ) -> Option<(HashMap<String, String>, HashMap<String, NodeStyle>)> {
        self.resolve_with_classes(known, &[])
    }

    pub(crate) fn resolve_with_classes(
        &self,
        known: &[String],
        inline_classes: &[(String, String)],
    ) -> Option<(HashMap<String, String>, HashMap<String, NodeStyle>)> {
        let mut links = HashMap::new();
        for (id, url) in &self.clicks {
            if !known.iter().any(|candidate| candidate == id) {
                return None;
            }
            links.insert(id.clone(), url.clone());
        }
        let mut definitions: Vec<(String, NodeStyle)> = Vec::new();
        for (name, raw) in &self.class_defs {
            definitions.push((name.clone(), parse_node_style(raw)?));
        }
        let mut styles: HashMap<String, NodeStyle> = HashMap::new();
        let apply_class =
            |id: &str, class_name: &str, styles: &mut HashMap<String, NodeStyle>| -> Option<()> {
                if !known.iter().any(|candidate| candidate == id) {
                    return None;
                }
                let (_, defined) = definitions.iter().find(|(name, _)| name == class_name)?;
                let style = styles.entry(id.to_owned()).or_default();
                merge_node_style(style, defined);
                Some(())
            };
        for (ids, class_name) in &self.class_assignments {
            for id in ids {
                apply_class(id, class_name, &mut styles)?;
            }
        }
        for (id, class_name) in inline_classes {
            apply_class(id, class_name, &mut styles)?;
        }
        for (id, raw) in &self.styles {
            if !known.iter().any(|candidate| candidate == id) {
                return None;
            }
            let style = styles.entry(id.clone()).or_default();
            apply_node_style(style, raw)?;
        }
        Some((links, styles))
    }
}

fn take_directive_token(rest: &str) -> Option<(String, &str)> {
    let trimmed = rest.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if first == '"' || first == '\'' {
        let quote = first;
        let mut escaped = false;
        for (index, ch) in chars {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == quote {
                let token = trimmed[first.len_utf8()..index].to_owned();
                let rest = &trimmed[index + ch.len_utf8()..];
                return Some((token, rest.trim_start()));
            }
        }
        return None;
    }
    let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    Some((trimmed[..end].to_owned(), trimmed[end..].trim_start()))
}

fn split_id_list(text: &str) -> Option<Vec<String>> {
    let mut ids = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in text.chars() {
        if let Some(active) = quote {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == active {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            ',' => {
                let id = current.trim();
                if id.is_empty() {
                    return None;
                }
                ids.push(id.to_owned());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if quote.is_some() {
        return None;
    }
    let id = current.trim();
    if id.is_empty() {
        return None;
    }
    ids.push(id.to_owned());
    Some(ids)
}

/// Attach accessible link behavior to a painted diagram element.
pub(crate) fn link_interaction(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    url: &str,
    label: &str,
) -> bool {
    let response = ui
        .interact(
            rect,
            egui::Id::unique(("danmo-mermaid-link", ui.scope_id(), id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let shortcut = response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });
    if response.clicked() || shortcut {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url.to_owned()));
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Link, true, format!("{label}（{url}）"))
    });
    response.hovered() || response.has_focus()
}
