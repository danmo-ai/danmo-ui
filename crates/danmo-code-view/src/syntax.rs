//! A small, allocation-conscious line tokenizer.
//!
//! This is intentionally not tree-sitter yet: it gives the code surface useful
//! colours without claiming incremental parsing. The public `Token` model is
//! the seam where tree-sitter will replace this implementation.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    Go,
    TypeScript,
    JavaScript,
    Python,
    Json,
    Toml,
    Yaml,
    Shell,
    Markdown,
    Plain,
}

impl Language {
    pub fn from_name(name: &str) -> Self {
        let name = name.trim().to_ascii_lowercase();
        match name.as_str() {
            "rust" | "rs" => Self::Rust,
            "go" | "golang" => Self::Go,
            "typescript" | "ts" | "tsx" => Self::TypeScript,
            "javascript" | "js" | "jsx" => Self::JavaScript,
            "python" | "py" => Self::Python,
            "json" => Self::Json,
            "toml" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "shell" | "sh" | "bash" | "zsh" => Self::Shell,
            "markdown" | "md" => Self::Markdown,
            _ => Self::Plain,
        }
    }

    pub fn from_path(path: impl AsRef<std::path::Path>) -> Self {
        let ext = path
            .as_ref()
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default();
        Self::from_name(ext)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Go => "Go",
            Self::TypeScript => "TypeScript",
            Self::JavaScript => "JavaScript",
            Self::Python => "Python",
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Yaml => "YAML",
            Self::Shell => "Shell",
            Self::Markdown => "Markdown",
            Self::Plain => "Text",
        }
    }

    fn line_comment(self) -> &'static [&'static str] {
        match self {
            Self::Rust | Self::Go | Self::TypeScript | Self::JavaScript => &["//"],
            Self::Python | Self::Toml | Self::Yaml | Self::Shell => &["#"],
            Self::Json => &[],
            Self::Markdown | Self::Plain => &[],
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            Self::Go => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "false",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "nil",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "true",
                "type",
                "var",
            ],
            Self::TypeScript | Self::JavaScript => &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "implements",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "private",
                "protected",
                "public",
                "readonly",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "yield",
            ],
            Self::Python => &[
                "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
                "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
                "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass",
                "raise", "return", "try", "while", "with", "yield",
            ],
            Self::Json => &["false", "null", "true"],
            Self::Toml => &["false", "true"],
            Self::Yaml => &["false", "null", "true"],
            Self::Shell => &[
                "case", "cd", "do", "done", "echo", "elif", "else", "esac", "export", "fi", "for",
                "function", "if", "in", "local", "return", "set", "source", "then", "while",
            ],
            Self::Markdown | Self::Plain => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    String,
    Number,
    Comment,
    Function,
    TypeName,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

/// Tokenize a single line. Multi-line strings and block comments are treated as
/// single-line token ranges (safe colouring, no semantic claim).
pub fn tokenize_line(line: &str, language: Language) -> Vec<Token> {
    let mut tokens = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    let comment_markers = language.line_comment();
    let keywords = language.keywords();

    while i < bytes.len() {
        let rest = &line[i..];

        let mut comment = false;
        for marker in comment_markers {
            if rest.starts_with(marker) {
                tokens.push(Token {
                    range: i..line.len(),
                    kind: TokenKind::Comment,
                });
                i = line.len();
                comment = true;
                break;
            }
        }
        if comment {
            break;
        }

        let ch = rest.chars().next().unwrap_or(' ');
        if ch == '"' || ch == '\'' || ch == '`' {
            let end = scan_string(line, i, ch);
            tokens.push(Token {
                range: i..end,
                kind: TokenKind::String,
            });
            i = end;
            continue;
        }

        if ch.is_ascii_digit() {
            let end = scan_number(line, i);
            tokens.push(Token {
                range: i..end,
                kind: TokenKind::Number,
            });
            i = end;
            continue;
        }

        if ch.is_alphabetic() || ch == '_' {
            let end = scan_ident(line, i);
            let word = &line[i..end];
            let kind = if keywords.contains(&word) {
                TokenKind::Keyword
            } else if next_non_space(line, end) == Some('(') {
                TokenKind::Function
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                TokenKind::TypeName
            } else {
                TokenKind::Plain
            };
            if kind != TokenKind::Plain {
                tokens.push(Token {
                    range: i..end,
                    kind,
                });
            }
            i = end;
            continue;
        }

        i += ch.len_utf8();
    }

    tokens
}

fn scan_string(line: &str, start: usize, quote: char) -> usize {
    let mut escaped = false;
    let index = start + quote.len_utf8();
    for (offset, ch) in line[index..].char_indices() {
        let position = index + offset;
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            return position + ch.len_utf8();
        }
    }
    line.len()
}

fn scan_number(line: &str, start: usize) -> usize {
    let mut end = start;
    for (offset, ch) in line[start..].char_indices() {
        let position = start + offset;
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | 'x' | 'X') {
            end = position + ch.len_utf8();
        } else {
            break;
        }
    }
    end.max(start + 1)
}

fn scan_ident(line: &str, start: usize) -> usize {
    let mut end = start;
    for (offset, ch) in line[start..].char_indices() {
        if ch.is_alphanumeric() || ch == '_' {
            end = start + offset + ch.len_utf8();
        } else {
            break;
        }
    }
    end.max(start + 1)
}

fn next_non_space(line: &str, from: usize) -> Option<char> {
    line[from..].chars().find(|ch| !ch.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str, language: Language) -> Vec<TokenKind> {
        tokenize_line(line, language)
            .into_iter()
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn rust_keywords_and_comments() {
        assert_eq!(
            kinds("pub fn main() {", Language::Rust),
            vec![TokenKind::Keyword, TokenKind::Keyword, TokenKind::Function]
        );
        assert_eq!(kinds("// 注释", Language::Rust), vec![TokenKind::Comment]);
    }

    #[test]
    fn strings_and_numbers() {
        assert_eq!(
            kinds("let x = \"hello\";", Language::Rust),
            vec![TokenKind::Keyword, TokenKind::String]
        );
        assert!(kinds("let x = 42;", Language::Rust).contains(&TokenKind::Number));
    }

    #[test]
    fn python_hash_comments() {
        assert_eq!(kinds("# 说明", Language::Python), vec![TokenKind::Comment]);
        assert_eq!(
            kinds("def run():", Language::Python),
            vec![TokenKind::Keyword, TokenKind::Function]
        );
    }

    #[test]
    fn utf8_boundaries_are_safe() {
        let line = "let 名字 = \"中文\";";
        let tokens = tokenize_line(line, Language::Rust);
        for token in tokens {
            assert!(line.is_char_boundary(token.range.start));
            assert!(line.is_char_boundary(token.range.end));
        }
    }

    #[test]
    fn function_detection() {
        assert!(kinds("open(1)", Language::TypeScript).contains(&TokenKind::Function));
        assert!(kinds("value", Language::TypeScript).is_empty());
    }
}
