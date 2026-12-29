//! Theme data for the bundled system-blue palette.
//!
//! `assets/theme.json` is the only theme: a palette of raw colours plus one
//! token map per appearance. Tokens are either `#rrggbb[aa]` literals or keys
//! into the palette (`grey-1100`, `alpha-light-6`), resolved when first read.
//!
//! Alpha tokens keep their alpha and egui composites them in sRGB, which is the
//! file's `"blend": { "mode": "srgb" }`.

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::Color32;
use serde_json::{Map, Value};

/// The default theme's Danmo id: system blue on a neutral light/dark ladder.
pub const DEFAULT_THEME_ID: &str = "system-blue";

const THEME_JSON: &str = include_str!("../../assets/theme.json");

/// The bundled theme: its Danmo id, display name and position in [`all`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// Stable provenance id. For the bundled theme this matches [`Self::id`].
    pub source_id: &'static str,
    pub index: usize,
}

struct ThemeFile {
    palette: Map<String, Value>,
    /// Token maps, light then dark.
    tokens: [Map<String, Value>; 2],
    #[cfg(test)]
    numbers: Map<String, Value>,
    /// Resolved colours per appearance, read once.
    resolved: [OnceLock<HashMap<String, Color32>>; 2],
}

impl ThemeFile {
    fn resolved(&self, dark: bool) -> &HashMap<String, Color32> {
        self.resolved[usize::from(dark)].get_or_init(|| {
            // Palette variables (`alpha-dark-30`, `grey-300`, …) are colours a
            // theme's tokens may name directly, so they resolve alongside them.
            let mut map: HashMap<String, Color32> = self
                .palette
                .iter()
                .filter_map(|(name, value)| {
                    let value = value.as_str()?;
                    let color = resolve_value(value, &self.palette, 0)?;
                    Some((name.clone(), color))
                })
                .collect();
            for (name, value) in &self.tokens[usize::from(dark)] {
                let Some(value) = value.as_str() else {
                    continue;
                };
                if let Some(color) = resolve_value(value, &self.palette, 0) {
                    map.insert(name.clone(), color);
                }
            }
            map
        })
    }

    fn color(&self, dark: bool, name: &str) -> Option<Color32> {
        self.resolved(dark).get(name).copied()
    }
}

struct Data {
    infos: Vec<ThemeInfo>,
    files: Vec<ThemeFile>,
}

static DATA: OnceLock<Data> = OnceLock::new();

fn data() -> &'static Data {
    DATA.get_or_init(|| {
        let base: Value =
            serde_json::from_str(THEME_JSON).expect("danmo-ui-core: theme.json is not valid JSON");
        let palette = base
            .get("palette")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        #[cfg(test)]
        let numbers = base
            .get("numbers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let tokens = [
            base.get("light")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            base.get("dark")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        ];

        Data {
            infos: vec![ThemeInfo {
                id: DEFAULT_THEME_ID,
                name: "系统蓝",
                source_id: DEFAULT_THEME_ID,
                index: 0,
            }],
            files: vec![ThemeFile {
                palette,
                tokens,
                #[cfg(test)]
                numbers,
                resolved: [OnceLock::new(), OnceLock::new()],
            }],
        }
    })
}

/// Every bundled theme, the default first.
pub fn all() -> &'static [ThemeInfo] {
    &data().infos
}

/// The theme with `id`.
pub fn find(id: &str) -> Option<&'static ThemeInfo> {
    data().infos.iter().find(|info| info.id == id)
}

/// The index of `id` in [`all`], or the default's (0) for an unknown id.
pub fn index(id: &str) -> usize {
    find(id).map_or(0, |info| info.index)
}

/// Resolved token `name` of theme `id` in `dark` appearance.
pub fn token(id: &str, dark: bool, name: &str) -> Option<Color32> {
    data().files.get(index(id))?.color(dark, name)
}

/// Every resolved token of theme `id` in `dark` appearance.
pub fn resolved(id: &str, dark: bool) -> &'static HashMap<String, Color32> {
    data().files[index(id)].resolved(dark)
}

/// Metric `name` from the default theme's `numbers` block.
#[cfg(test)]
pub fn number(id: &str, name: &str) -> Option<f32> {
    data()
        .files
        .get(index(id))?
        .numbers
        .get(name)
        .and_then(Value::as_f64)
        .map(|value| value as f32)
}

fn resolve_value(value: &str, palette: &Map<String, Value>, depth: usize) -> Option<Color32> {
    if let Some(hex) = value.strip_prefix('#') {
        return parse_hex(hex);
    }
    if depth > 8 {
        return None;
    }
    palette
        .get(value)
        .and_then(Value::as_str)
        .and_then(|value| resolve_value(value, palette, depth + 1))
}

fn parse_hex(hex: &str) -> Option<Color32> {
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    let (r, g, b, a) = match hex.len() {
        6 | 8 => (byte(0)?, byte(2)?, byte(4)?, byte(6).unwrap_or(255)),
        _ => return None,
    };
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_is_the_only_bundled_theme() {
        let list = all();
        assert_eq!(list.len(), 1);
        assert_eq!(list.first().map(|info| info.id), Some(DEFAULT_THEME_ID));
        assert_eq!(list.first().map(|info| info.name), Some("系统蓝"));
        assert_eq!(list.first().map(|info| info.source_id), Some("system-blue"));
        assert!(find("system-blue").is_some());
        assert!(find("fog-teal").is_none());
    }

    #[test]
    fn ids_are_unique_and_indexed() {
        for (index, info) in all().iter().enumerate() {
            assert_eq!(info.index, index);
            assert_eq!(find(info.id).map(|found| found.index), Some(index));
            assert_eq!(all().iter().filter(|other| other.id == info.id).count(), 1);
        }
        assert_eq!(index("nope"), 0);
    }

    #[test]
    fn tokens_resolve_in_both_appearances() {
        for info in all() {
            for dark in [false, true] {
                let tokens = resolved(info.id, dark);
                assert!(
                    tokens.len() >= 120,
                    "{} has {} tokens",
                    info.id,
                    tokens.len()
                );
                for name in [
                    "background-bg-base",
                    "text-text-base",
                    "border-border-base",
                    "syntax-keyword",
                    "state-fg-danger",
                ] {
                    assert!(tokens.contains_key(name), "{} misses {name}", info.id);
                }
            }
            assert_ne!(
                token(info.id, false, "background-bg-base"),
                token(info.id, true, "background-bg-base"),
                "{} does not change between appearances",
                info.id
            );
        }
    }

    #[test]
    fn hex_and_palette_references_parse() {
        assert_eq!(
            parse_hex("0a84ff"),
            Some(Color32::from_rgb(0x0a, 0x84, 0xff))
        );
        assert_eq!(parse_hex("0000001a").map(|c| c.a()), Some(0x1a));
        assert_eq!(parse_hex("zz"), None);
        assert_eq!(
            token(DEFAULT_THEME_ID, false, "border-border-base").map(|c| c.a()),
            Some(0x1f)
        );
    }
}
