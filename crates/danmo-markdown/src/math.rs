//! Lightweight TeX-to-Unicode conversion for Markdown inline and block math.
//!
//! The Markdown surface renders math with the same native text pipeline as
//! prose, so common TeX constructs are converted to readable Unicode:
//! superscripts / subscripts, fractions, roots, Greek letters, operators and
//! common function names. Unknown commands are preserved verbatim.

fn command_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" | "varpi" => "π",
        "rho" | "varrho" => "ρ",
        "sigma" | "varsigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "ast" => "∗",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "emptyset" | "varnothing" => "∅",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "forall" => "∀",
        "exists" => "∃",
        "neg" | "lnot" => "¬",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "rightarrow" | "to" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "iint" => "∬",
        "iiint" => "∭",
        "oint" => "∮",
        "ldots" | "dots" | "cdots" => "…",
        "vdots" => "⋮",
        "ddots" => "⋱",
        "angle" => "∠",
        "perp" => "⊥",
        "parallel" => "∥",
        "triangle" => "△",
        "degree" => "°",
        "circ" => "∘",
        "prime" => "′",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        _ => return None,
    })
}

fn superscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'f' => 'ᶠ',
        'g' => 'ᵍ',
        'h' => 'ʰ',
        'j' => 'ʲ',
        'k' => 'ᵏ',
        'l' => 'ˡ',
        'm' => 'ᵐ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        'r' => 'ʳ',
        's' => 'ˢ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        'z' => 'ᶻ',
        _ => return None,
    })
}

fn subscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        _ => return None,
    })
}

fn map_script(text: &str, marker: char) -> String {
    let mapper = if marker == '^' {
        superscript
    } else {
        subscript
    };
    let mut mapped = String::new();
    for ch in text.chars() {
        let Some(value) = mapper(ch) else {
            return format!("{marker}({text})");
        };
        mapped.push(value);
    }
    mapped
}

fn fraction(numerator: &str, denominator: &str) -> String {
    let unicode = match (numerator, denominator) {
        ("1", "2") => Some("½"),
        ("1", "3") => Some("⅓"),
        ("2", "3") => Some("⅔"),
        ("1", "4") => Some("¼"),
        ("3", "4") => Some("¾"),
        ("1", "5") => Some("⅕"),
        ("2", "5") => Some("⅖"),
        ("3", "5") => Some("⅗"),
        ("4", "5") => Some("⅘"),
        ("1", "6") => Some("⅙"),
        ("5", "6") => Some("⅚"),
        ("1", "8") => Some("⅛"),
        ("3", "8") => Some("⅜"),
        ("5", "8") => Some("⅝"),
        ("7", "8") => Some("⅞"),
        _ => None,
    };
    if let Some(value) = unicode {
        return value.to_owned();
    }
    let atom = |text: &str| {
        let simple = !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '.' | '′' | '″'));
        if simple {
            text.to_owned()
        } else {
            format!("({text})")
        }
    };
    format!("{}/{}", atom(numerator), atom(denominator))
}

fn parse_group(chars: &[char], index: &mut usize) -> String {
    skip_spaces(chars, index);
    if chars.get(*index) == Some(&'{') {
        *index += 1;
        let mut out = String::new();
        let mut depth = 1usize;
        while *index < chars.len() {
            let ch = chars[*index];
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    *index += 1;
                    break;
                }
            }
            out.push(ch);
            *index += 1;
        }
        let inner: Vec<char> = out.chars().collect();
        let mut position = 0usize;
        let mut converted = String::new();
        parse(&inner, &mut position, &mut converted);
        converted.trim().to_owned()
    } else {
        let mut out = String::new();
        parse_atom(chars, index, &mut out);
        out
    }
}

fn parse_raw_group(chars: &[char], index: &mut usize) -> String {
    skip_spaces(chars, index);
    if chars.get(*index) != Some(&'{') {
        return String::new();
    }
    *index += 1;
    let mut out = String::new();
    let mut depth = 1usize;
    while *index < chars.len() {
        let ch = chars[*index];
        *index += 1;
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
        out.push(ch);
    }
    out
}

fn skip_spaces(chars: &[char], index: &mut usize) {
    while chars.get(*index).is_some_and(|ch| ch.is_whitespace()) {
        *index += 1;
    }
}

fn parse_atom(chars: &[char], index: &mut usize, out: &mut String) {
    skip_spaces(chars, index);
    let Some(&ch) = chars.get(*index) else {
        return;
    };
    if ch == '{' {
        out.push_str(&parse_group(chars, index));
    } else if ch == '\\' {
        *index += 1;
        let mut name = String::new();
        while chars.get(*index).is_some_and(|ch| ch.is_alphabetic()) {
            name.push(chars[*index]);
            *index += 1;
        }
        if name.is_empty() {
            if let Some(next) = chars.get(*index) {
                out.push(*next);
                *index += 1;
            }
        } else {
            out.push_str(command_symbol(&name).unwrap_or(&format!("\\{name}")));
        }
    } else if ch == '^' || ch == '_' {
        *index += 1;
        out.push_str(&map_script(&parse_group(chars, index), ch));
    } else {
        out.push(ch);
        *index += 1;
    }
}

fn parse(chars: &[char], index: &mut usize, out: &mut String) {
    while *index < chars.len() {
        let ch = chars[*index];
        if ch.is_whitespace() {
            *index += 1;
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            continue;
        }
        if ch == '\\' {
            *index += 1;
            if chars.get(*index) == Some(&'\\') {
                *index += 1;
                out.push('\n');
                continue;
            }
            let mut name = String::new();
            while chars.get(*index).is_some_and(|ch| ch.is_alphabetic()) {
                name.push(chars[*index]);
                *index += 1;
            }
            if name.is_empty() {
                let Some(&symbol) = chars.get(*index) else {
                    break;
                };
                *index += 1;
                match symbol {
                    ',' | ';' | ':' | '!' | ' ' => {
                        if !out.ends_with(' ') {
                            out.push(' ');
                        }
                    }
                    '%' | '{' | '}' | '$' | '#' | '_' | '&' => out.push(symbol),
                    _ => out.push(symbol),
                }
                continue;
            }
            match name.as_str() {
                "frac" | "dfrac" | "tfrac" => {
                    let numerator = parse_group(chars, index);
                    let denominator = parse_group(chars, index);
                    out.push_str(&fraction(&numerator, &denominator));
                }
                "sqrt" => {
                    skip_spaces(chars, index);
                    let mut root = String::new();
                    if chars.get(*index) == Some(&'[') {
                        *index += 1;
                        let mut degree = String::new();
                        while *index < chars.len() && chars[*index] != ']' {
                            degree.push(chars[*index]);
                            *index += 1;
                        }
                        if chars.get(*index) == Some(&']') {
                            *index += 1;
                        }
                        let inner: Vec<char> = degree.chars().collect();
                        let mut position = 0usize;
                        let mut converted = String::new();
                        parse(&inner, &mut position, &mut converted);
                        root.push_str(&map_script(converted.trim(), '^'));
                    }
                    root.push('√');
                    let radicand = parse_group(chars, index);
                    let simple = radicand.chars().count() == 1
                        || radicand.chars().all(|ch| ch.is_alphanumeric());
                    if simple {
                        root.push_str(&radicand);
                    } else {
                        root.push('(');
                        root.push_str(&radicand);
                        root.push(')');
                    }
                    out.push_str(&root);
                }
                "text" | "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal" | "operatorname"
                | "mbox" => {
                    out.push_str(&parse_raw_group(chars, index));
                }
                "left" | "right" => {
                    skip_spaces(chars, index);
                    if let Some(&delimiter) = chars.get(*index) {
                        *index += 1;
                        if delimiter == '\\' {
                            if let Some(&escaped) = chars.get(*index) {
                                *index += 1;
                                if escaped != '.' {
                                    out.push(escaped);
                                }
                            }
                        } else if delimiter != '.' {
                            out.push(match delimiter {
                                'l' => '|',
                                'r' => '|',
                                other => other,
                            });
                        }
                    }
                }
                "quad" => out.push(' '),
                "qquad" => {
                    out.push(' ');
                    out.push(' ');
                }
                "displaystyle" | "textstyle" | "scriptstyle" | "limits" | "nolimits" | "begin"
                | "end" => {
                    if name == "begin" || name == "end" {
                        let _ = parse_raw_group(chars, index);
                    }
                }
                _ => {
                    if let Some(symbol) = command_symbol(&name) {
                        out.push_str(symbol);
                    } else if matches!(
                        name.as_str(),
                        "sin"
                            | "cos"
                            | "tan"
                            | "cot"
                            | "sec"
                            | "csc"
                            | "arcsin"
                            | "arccos"
                            | "arctan"
                            | "sinh"
                            | "cosh"
                            | "tanh"
                            | "log"
                            | "ln"
                            | "exp"
                            | "lim"
                            | "max"
                            | "min"
                            | "sup"
                            | "inf"
                            | "det"
                            | "gcd"
                            | "mod"
                    ) {
                        out.push_str(&name);
                    } else {
                        out.push('\\');
                        out.push_str(&name);
                    }
                }
            }
            continue;
        }
        match ch {
            '^' | '_' => {
                *index += 1;
                let script = parse_group(chars, index);
                out.push_str(&map_script(&script, ch));
            }
            '{' => {
                let group = parse_group(chars, index);
                out.push_str(&group);
            }
            '}' => {
                *index += 1;
            }
            '&' => {
                *index += 1;
            }
            '~' => {
                *index += 1;
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            _ => {
                out.push(ch);
                *index += 1;
            }
        }
    }
}

/// Convert common TeX math into readable Unicode text.
pub fn to_unicode(source: &str) -> String {
    let chars: Vec<char> = source.trim().chars().collect();
    let mut index = 0usize;
    let mut out = String::new();
    parse(&chars, &mut index, &mut out);
    let mut cleaned = String::with_capacity(out.len());
    let mut previous_space = false;
    for ch in out.trim().chars() {
        if ch == '\n' {
            while cleaned.ends_with(' ') {
                cleaned.pop();
            }
            cleaned.push('\n');
            previous_space = true;
            continue;
        }
        if ch == ' ' {
            if cleaned.is_empty() || cleaned.ends_with('\n') || previous_space {
                continue;
            }
            cleaned.push(' ');
            previous_space = true;
            continue;
        }
        cleaned.push(ch);
        previous_space = false;
    }
    cleaned.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::to_unicode;

    #[test]
    fn converts_scripts_and_fractions() {
        assert_eq!(to_unicode("E = mc^2"), "E = mc²");
        assert_eq!(to_unicode("x_i^2 + y^{n+1}"), "xᵢ² + yⁿ⁺¹");
        assert_eq!(
            to_unicode("\\frac{a}{b} + \\sqrt{x^2 + y^2} \\leq \\infty"),
            "a/b + √(x² + y²) ≤ ∞"
        );
        assert_eq!(to_unicode("\\frac{1}{2} + \\sqrt{2}"), "½ + √2");
        assert_eq!(to_unicode("\\alpha \\times \\beta_{ij}"), "α × βᵢⱼ");
    }

    #[test]
    fn converts_text_delimiters_unknown_commands_and_rows() {
        assert_eq!(to_unicode("\\text{速度} = \\frac{d}{t}"), "速度 = d/t");
        assert_eq!(to_unicode("\\left( x \\right)"), "( x )");
        assert_eq!(to_unicode("a \\, b \\quad c"), "a b c");
        assert_eq!(
            to_unicode("\\begin{matrix} a & b \\\\ c & d \\end{matrix}"),
            "a b\nc d"
        );
        assert_eq!(to_unicode("\\sin x + \\foo"), "sin x + \\foo");
    }
}
