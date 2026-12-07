//! Source highlighting.
//!
//! With the `tree-sitter` feature (default) the code surface parses the whole
//! document once and caches per-line token spans. Without it, or for languages
//! without a grammar, it falls back to the line tokenizer in `syntax.rs`.

use crate::syntax::{tokenize_line, Language, Token, TokenKind};

pub(crate) struct LineHighlights {
    pub lines: Vec<Vec<Token>>,
}

impl LineHighlights {
    pub fn tokens(&self, line: usize) -> &[Token] {
        self.lines.get(line).map(Vec::as_slice).unwrap_or(&[])
    }
}

pub(crate) fn highlight_source(source: &str, language: Language) -> LineHighlights {
    #[cfg(feature = "tree-sitter")]
    if let Some(highlights) = tree_sitter_highlights(source, language) {
        return highlights;
    }
    fallback_highlights(source, language)
}

fn fallback_highlights(source: &str, language: Language) -> LineHighlights {
    let lines = source
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            tokenize_line(line, language)
        })
        .collect();
    LineHighlights { lines }
}

#[cfg(feature = "tree-sitter")]
fn grammar(language: Language) -> Option<(&'static str, tree_sitter::Language)> {
    let (query, language) = match language {
        Language::Rust => (
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            tree_sitter::Language::new(tree_sitter_rust::LANGUAGE),
        ),
        Language::Go => (
            tree_sitter_go::HIGHLIGHTS_QUERY,
            tree_sitter::Language::new(tree_sitter_go::LANGUAGE),
        ),
        Language::TypeScript | Language::JavaScript => (
            tree_sitter_typescript::HIGHLIGHTS_QUERY,
            tree_sitter::Language::new(tree_sitter_typescript::LANGUAGE_TYPESCRIPT),
        ),
        Language::Python => (
            tree_sitter_python::HIGHLIGHTS_QUERY,
            tree_sitter::Language::new(tree_sitter_python::LANGUAGE),
        ),
        Language::Json => (
            tree_sitter_json::HIGHLIGHTS_QUERY,
            tree_sitter::Language::new(tree_sitter_json::LANGUAGE),
        ),
        _ => return None,
    };
    Some((query, language))
}

#[cfg(feature = "tree-sitter")]
fn tree_sitter_highlights(source: &str, language: Language) -> Option<LineHighlights> {
    use tree_sitter::{Parser, Query, QueryCursor};

    let (query_source, language) = grammar(language)?;
    let mut parser = Parser::new();
    parser.set_language(&language).ok()?;
    let tree = parser.parse(source, None)?;
    let query = Query::new(&language, query_source).ok()?;
    let mut cursor = QueryCursor::new();

    let mut lines: Vec<Vec<(usize, usize, TokenKind, u8)>> =
        vec![Vec::new(); source.split('\n').count()];
    let mut line_starts = vec![0usize];
    for (index, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            line_starts.push(index + 1);
        }
    }

    use tree_sitter::StreamingIterator;

    let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
    while let Some(matched) = matches.next() {
        for capture in matched.captures() {
            let Some(kind) = capture_kind(&query, capture.index) else {
                continue;
            };
            let priority = priority(kind);
            let range = capture.node.byte_range();
            let start_line = line_index(&line_starts, range.start);
            let end_line = line_index(&line_starts, range.end.saturating_sub(1));
            for line in start_line..=end_line.min(lines.len().saturating_sub(1)) {
                let line_start = line_starts[line];
                let line_end = line_starts
                    .get(line + 1)
                    .copied()
                    .unwrap_or(source.len())
                    .saturating_sub(1)
                    .max(line_start);
                let start = range.start.max(line_start);
                let end = range.end.min(line_end);
                if start < end {
                    lines[line].push((start - line_start, end - line_start, kind, priority));
                }
            }
        }
    }

    let lines = lines
        .into_iter()
        .map(|mut tokens| {
            tokens.sort_by(|a, b| a.0.cmp(&b.0).then(b.3.cmp(&a.3)));
            let mut merged: Vec<Token> = Vec::new();
            let mut cursor = 0usize;
            for (start, end, kind, _) in tokens {
                if end <= cursor {
                    continue;
                }
                let start = start.max(cursor);
                if start < end {
                    merged.push(Token {
                        range: start..end,
                        kind,
                    });
                    cursor = end;
                }
            }
            merged
        })
        .collect();
    Some(LineHighlights { lines })
}

#[cfg(feature = "tree-sitter")]
fn line_index(line_starts: &[usize], byte: usize) -> usize {
    line_starts
        .partition_point(|start| *start <= byte)
        .saturating_sub(1)
}

#[cfg(feature = "tree-sitter")]
fn capture_kind(query: &tree_sitter::Query, index: u32) -> Option<TokenKind> {
    let name = query.capture_names().get(index as usize).copied()?;
    let base = name.split('.').next().unwrap_or(name);
    match base {
        "keyword" => Some(TokenKind::Keyword),
        "string" => Some(TokenKind::String),
        "comment" => Some(TokenKind::Comment),
        "number" | "constant" => Some(TokenKind::Number),
        "function" => Some(TokenKind::Function),
        "type" => Some(TokenKind::TypeName),
        _ => None,
    }
}

#[cfg(feature = "tree-sitter")]
fn priority(kind: TokenKind) -> u8 {
    match kind {
        TokenKind::Comment => 100,
        TokenKind::String => 90,
        TokenKind::Keyword => 80,
        TokenKind::Number => 70,
        TokenKind::Function => 60,
        TokenKind::TypeName => 50,
        TokenKind::Plain => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_lines_cover_the_source() {
        let source = "fn main() {\n    let value = 42;\n}\n";
        let highlights = highlight_source(source, Language::Rust);
        assert_eq!(highlights.lines.len(), 4);
        assert!(highlights.lines[0]
            .iter()
            .any(|token| token.kind == TokenKind::Keyword));
    }

    #[test]
    fn unsupported_language_falls_back() {
        let highlights = highlight_source("plain text", Language::Plain);
        assert_eq!(highlights.lines.len(), 1);
    }
}
