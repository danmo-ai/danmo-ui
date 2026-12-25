//! Theme data, ported from 桌面端's theme system.
//!
//! `assets/theme.json` is the default theme: a palette of raw colours
//! plus one token map per appearance. `assets/themes.json` holds every bundled
//! theme as a pair of token maps laid over the default, so a theme only names
//! the tokens it changes. Tokens are either `#rrggbb[aa]` literals or keys into
//! the palette (`grey-1100`, `alpha-light-6`), resolved when first read.
//!
//! Alpha tokens keep their alpha and egui composites them in sRGB, which is the
//! default file's `"blend": { "mode": "srgb" }`.

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::Color32;
use serde_json::{Map, Value};

/// The default theme's Danmo id: system blue on a neutral light/dark ladder.
pub const DEFAULT_THEME_ID: &str = "system-blue";

/// The default theme's id in the bundled files.
const SOURCE_DEFAULT_ID: &str = "system-blue";

const THEME_JSON: &str = include_str!("../../assets/theme.json");
const THEMES_JSON: &str = include_str!("../../assets/themes.json");

/// Desktop's theme ids renamed by what each palette actually paints.
///
/// The bundled files keep Desktop's ids so they can be updated verbatim; this
/// table is the single place Danmo gives a theme its own colour-based id and
/// display name (no product or editor brands in the picker).
const RENAMES: &[(&str, &str, &str)] = &[
    ("oc-2", "graphite-blue", "石墨蓝"),
    ("alabaster", "frost-blue", "霜白蓝"),
    ("amoled", "true-black-purple", "纯黑紫"),
    ("aura", "midnight-purple", "暗夜紫"),
    ("ayu", "deep-sea-cyan", "深海青"),
    ("carbonfox", "charcoal-blue", "碳灰蓝"),
    ("catppuccin", "mist-violet", "雾紫蓝"),
    ("catppuccin-frappe", "grey-violet", "灰紫蓝"),
    ("catppuccin-macchiato", "slate-violet", "岩紫蓝"),
    ("cobalt2", "cobalt-blue", "钴蓝"),
    ("cursor", "neutral-teal", "素灰青"),
    ("cyberdream", "ink-blue", "墨蓝"),
    ("dracula", "dusk-violet", "夜紫"),
    ("dune", "sand-amber", "沙金"),
    ("eink", "ink-grey", "水墨灰"),
    ("espresso", "coffee-brown", "咖啡棕"),
    ("everforest", "moss-green", "苔绿"),
    ("flexoki", "soot-blue", "炭墨蓝"),
    ("github", "cold-night-blue", "冷夜蓝"),
    ("gruvbox", "warm-olive", "暖褐绿"),
    ("kanagawa", "indigo-grey", "靛青"),
    ("lucent-orng", "ember-orange", "暖橙"),
    ("material", "blue-grey-cyan", "青石灰"),
    ("matrix", "terminal-green", "终端绿"),
    ("mercury", "silver-blue", "水银蓝"),
    ("modus", "polar-blue", "极夜蓝"),
    ("monokai", "olive-violet", "橄榄紫"),
    ("nightowl", "navy-blue", "海军蓝"),
    ("nord", "fog-teal", "雾灰青"),
    ("one-dark", "slate-blue", "石板蓝"),
    ("onedarkpro", "slate-cyan", "石板青"),
    ("orng", "obsidian-orange", "曜石橙"),
    ("osaka-jade", "jade-aqua", "翡翠青"),
    ("oxocarbon", "carbon-blue", "碳黑蓝"),
    ("palenight", "dusk-blue", "暮蓝"),
    ("poimandres", "deep-pool-mint", "深潭薄荷"),
    ("rosepine", "plum-teal", "暮紫青"),
    ("sakura", "cherry-pink", "樱粉"),
    ("shadesofpurple", "violet", "紫罗兰"),
    ("solarized", "tide-purple", "暗潮紫"),
    ("synthwave84", "neon-cyan", "霓虹青"),
    ("tokyonight", "night-blue", "夜蓝"),
    ("vercel", "obsidian-blue", "曜石蓝"),
    ("vesper", "warm-sand", "暖砂"),
    ("vscode", "neutral-blue", "中性蓝"),
    ("witchhazel", "lilac-mist", "紫雾"),
    ("zenburn", "warm-grey-teal", "暖灰青"),
    ("system-blue", "system-blue", "系统蓝"),
];

fn renamed(source_id: &str) -> Option<(&'static str, &'static str)> {
    RENAMES
        .iter()
        .find(|(source, _, _)| *source == source_id)
        .map(|(_, id, name)| (*id, *name))
}

/// One bundled theme: its Danmo id, colour-based name, upstream id and position
/// in [`all`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// The id in Desktop's `themes.json`, for provenance.
    pub source_id: &'static str,
    pub index: usize,
}

struct ThemeFile {
    palette: Map<String, Value>,
    /// Fully overlaid token maps, light then dark.
    tokens: [Map<String, Value>; 2],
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

/// A parsed theme entry: id, name, and its overlaid light and dark token maps.
type ParsedTheme = (String, String, [Map<String, Value>; 2]);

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
        let numbers = base
            .get("numbers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let base_tokens = [
            base.get("light")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            base.get("dark")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        ];

        let entries: Vec<Value> = serde_json::from_str(THEMES_JSON)
            .expect("danmo-ui-core: themes.json is not valid JSON");
        let mut parsed: Vec<ParsedTheme> = entries
            .into_iter()
            .filter_map(|entry| {
                let id = entry.get("id")?.as_str()?.to_owned();
                let name = entry.get("name")?.as_str()?.to_owned();
                let overlay = |mode: &str| {
                    let mut tokens = base_tokens[usize::from(mode == "dark")].clone();
                    if let Some(map) = entry.get(mode).and_then(Value::as_object) {
                        tokens.extend(map.iter().map(|(key, value)| (key.clone(), value.clone())));
                    }
                    tokens
                };
                Some((id, name, [overlay("light"), overlay("dark")]))
            })
            .collect();

        // The default theme comes first, as Desktop's picker lists it.
        parsed.sort_by_key(|(id, _, _)| usize::from(id != SOURCE_DEFAULT_ID));

        let mut infos = Vec::with_capacity(parsed.len());
        let mut files = Vec::with_capacity(parsed.len());
        for (index, (source_id, source_name, tokens)) in parsed.into_iter().enumerate() {
            let (id, name) =
                renamed(&source_id).unwrap_or((source_id.as_str(), source_name.as_str()));
            // Bundled for the life of the process: `Theme` stays `Copy`.
            let id: &'static str = Box::leak(id.to_owned().into_boxed_str());
            let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
            let source_id: &'static str = Box::leak(source_id.into_boxed_str());
            infos.push(ThemeInfo {
                id,
                name,
                source_id,
                index,
            });
            files.push(ThemeFile {
                palette: palette.clone(),
                tokens,
                numbers: numbers.clone(),
                resolved: [OnceLock::new(), OnceLock::new()],
            });
        }
        Data { infos, files }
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
    fn default_theme_is_first() {
        let list = all();
        assert_eq!(list.first().map(|info| info.id), Some(DEFAULT_THEME_ID));
        assert_eq!(list.first().map(|info| info.name), Some("系统蓝"));
        assert_eq!(list.first().map(|info| info.source_id), Some("system-blue"));
        assert_eq!(list.len(), 48);
        assert!(find("system-blue").is_some());
    }

    #[test]
    fn no_brand_names_reach_the_picker() {
        let brands = [
            concat!("open", "code"),
            "github",
            "vercel",
            "cursor",
            "vscode",
            "nord",
            "dracula",
            "catppuccin",
            "tokyonight",
            "monokai",
            "solarized",
            "gruvbox",
            "material",
            "ayu",
            "flexoki",
            "poimandres",
            "kanagawa",
            "sakura",
            "matrix",
        ];
        for info in all() {
            for brand in brands {
                assert!(
                    !info.id.to_lowercase().contains(brand),
                    "{} still carries {brand}",
                    info.id
                );
                assert!(!info.name.to_lowercase().contains(brand));
            }
        }
    }

    #[test]
    fn every_theme_has_a_unique_colour_name() {
        for info in all() {
            assert!(
                renamed(info.source_id).is_some(),
                "{} has no colour name",
                info.source_id
            );
            assert_eq!(
                all().iter().filter(|other| other.name == info.name).count(),
                1,
                "{} is not unique",
                info.name
            );
        }
    }

    #[test]
    fn ids_are_unique_and_indexed() {
        for (index, info) in all().iter().enumerate() {
            assert_eq!(info.index, index);
            assert_eq!(find(info.id).map(|found| found.index), Some(index));
            assert!(all().iter().filter(|other| other.id == info.id).count() == 1);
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
