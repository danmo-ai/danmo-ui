//! Syntax-highlighted layout for Markdown fenced code blocks.

use danmo_code_view::highlight_lines;
use danmo_code_view::syntax::{Language, TokenKind};
use danmo_ui_core::Theme;
use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};

pub(crate) fn job(
    theme: &Theme,
    language: &str,
    text: &str,
    search: &str,
    search_lower: &str,
    current_match: Option<usize>,
    hits_before: usize,
) -> (LayoutJob, usize, bool) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let base = TextFormat {
        font_id: FontId::monospace(theme.typography.mono.size),
        color: theme.palette.label_secondary,
        line_height: Some(theme.typography.mono.line_height),
        ..Default::default()
    };
    if text.is_empty() {
        return (job, 0, false);
    }
    let language = Language::from_name(language);
    let syntax_lines = if language == Language::Plain {
        Vec::new()
    } else {
        highlight_lines(text, language)
    };
    let searching = !search.is_empty();
    let mut hits = 0usize;
    let mut contains_current = false;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let (body, ending) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        let tokens = syntax_lines.get(index).map(Vec::as_slice).unwrap_or(&[]);
        let matches = if searching {
            crate::find_ranges(body, search, search_lower)
        } else {
            Vec::new()
        };
        let mut boundaries = vec![0usize, body.len()];
        for token in tokens {
            let start = token.range.start.min(body.len());
            let end = token.range.end.min(body.len());
            if start < end && body.is_char_boundary(start) && body.is_char_boundary(end) {
                boundaries.push(start);
                boundaries.push(end);
            }
        }
        for (start, end) in &matches {
            if *start < *end
                && *end <= body.len()
                && body.is_char_boundary(*start)
                && body.is_char_boundary(*end)
            {
                boundaries.push(*start);
                boundaries.push(*end);
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let line_matches = matches.len();
        for pair in boundaries.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            if start >= end {
                continue;
            }
            let token_color = tokens
                .iter()
                .find(|token| token.range.start <= start && start < token.range.end)
                .map(|token| token_color(theme, token.kind))
                .unwrap_or(base.color);
            let match_index = matches
                .iter()
                .position(|(match_start, match_end)| *match_start <= start && start < *match_end);
            let mut format = base.clone();
            if let Some(match_index) = match_index {
                let is_current = current_match == Some(hits_before + hits + match_index);
                if is_current {
                    contains_current = true;
                }
                format.background = if is_current {
                    theme.palette.accent_tint_strong
                } else {
                    theme.palette.warning_surface
                };
                format.color = theme.palette.label_primary;
            } else {
                format.color = token_color;
            }
            job.append(&body[start..end], 0.0, format);
        }
        hits += line_matches;
        if !ending.is_empty() {
            job.append(ending, 0.0, base.clone());
        }
    }
    (job, hits, contains_current)
}

fn token_color(theme: &Theme, kind: TokenKind) -> Color32 {
    let syntax = &theme.palette.syntax;
    match kind {
        TokenKind::Plain => theme.palette.label_secondary,
        TokenKind::Keyword => syntax.keyword,
        TokenKind::String => syntax.string,
        TokenKind::Number => syntax.number,
        TokenKind::Comment => syntax.comment,
        TokenKind::Function => syntax.function,
        TokenKind::TypeName => syntax.type_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_tokens_use_theme_syntax_colors() {
        let theme = Theme::dark();
        let (job, _, _) = job(
            &theme,
            "rust",
            "let x = \"a\"; // hi\nfn f() {}\n",
            "",
            "",
            None,
            0,
        );
        let colors: Vec<Color32> = job
            .sections
            .iter()
            .map(|section| section.format.color)
            .collect();
        assert!(colors.contains(&theme.palette.syntax.keyword));
        assert!(colors.contains(&theme.palette.syntax.string));
        assert!(colors.contains(&theme.palette.syntax.comment));
    }

    #[test]
    fn search_highlights_tokens_and_counts_current_match() {
        let theme = Theme::dark();
        let (job, hits, contains_current) = job(
            &theme,
            "rust",
            "let alpha = 1;\nlet alpha = 2;\n",
            "alpha",
            "alpha",
            Some(1),
            0,
        );
        assert_eq!(hits, 2);
        assert!(contains_current);
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.background == theme.palette.accent_tint_strong));
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.background == theme.palette.warning_surface));
        let rebuilt: String = job
            .sections
            .iter()
            .map(|section| &job.text[section.byte_range.start.0..section.byte_range.end.0])
            .collect();
        assert_eq!(rebuilt, "let alpha = 1;\nlet alpha = 2;\n");
    }

    #[test]
    fn plain_language_stays_base_color() {
        let theme = Theme::light();
        let (job, _, _) = job(&theme, "text", "let x = 1;", "", "", None, 0);
        assert!(job
            .sections
            .iter()
            .all(|section| section.format.color == theme.palette.label_secondary));
    }

    #[test]
    fn handles_cjk_and_trailing_newlines() {
        let theme = Theme::dark();
        let (job, _, _) = job(
            &theme,
            "rust",
            "let 名字 = \"中文\";\n// 注释\n",
            "",
            "",
            None,
            0,
        );
        let text: String = job
            .sections
            .iter()
            .map(|section| &job.text[section.byte_range.start.0..section.byte_range.end.0])
            .collect();
        assert_eq!(text, "let 名字 = \"中文\";\n// 注释\n");
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.color == theme.palette.syntax.comment));
    }
}
