//! Font installation.
//!
//! egui ships Latin-only default fonts. A Chinese-first desktop UI must always
//! have a CJK fallback, otherwise every label renders as tofu. We load a system
//! CJK font (never embedded, to keep the crate small) and append it to both the
//! proportional and monospace fallback chains.
//!
//! Latin UI text uses Inter (SIL OFL, embedded and subset). Titles and bold
//! spans use a second, heavier Inter face plus the system CJK face at its
//! semibold weight, so emphasis works in Chinese as well as Latin.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use danmo_ui_core::theme::{
    set_heading_family_installed, set_medium_family_installed, HEADING_FAMILY, MEDIUM_FAMILY,
};
use egui::epaint::text::{FontData, FontDefinitions};
use egui::{Context, FontFamily};
use ttf_parser::Face;

/// Environment override: `DANMO_UI_CJK_FONT=/path/to/font.ttc#2`.
pub const CJK_FONT_ENV: &str = "DANMO_UI_CJK_FONT";

const INTER_440: &[u8] = include_bytes!("../assets/fonts/Inter-440.ttf");
const INTER_530: &[u8] = include_bytes!("../assets/fonts/Inter-530.ttf");
const INTER_600: &[u8] = include_bytes!("../assets/fonts/Inter-600.ttf");
/// Monochrome emoji subset (Noto Emoji, SIL OFL; full emoji blocks, ~845KB).
/// egui's rasterizer cannot read
/// colour emoji fonts (sbix/CBDT/COLR), so a glyf-based face is the only way
/// ✅ / 🚀 render instead of tofu on every platform, wasm included.
const EMOJI_SUBSET: &[u8] = include_bytes!("../assets/fonts/NotoEmoji-Subset.ttf");

const INTER_KEY: &str = "danmo-inter";
const INTER_MEDIUM_KEY: &str = "danmo-inter-medium";
const INTER_HEADING_KEY: &str = "danmo-inter-heading";
const CJK_KEY: &str = "danmo-cjk";
const CJK_HEADING_KEY: &str = "danmo-cjk-heading";
const SYMBOLS_KEY: &str = "danmo-symbols";
const EMOJI_KEY: &str = "danmo-emoji";

struct CjkFonts {
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    body: u32,
    heading: Option<u32>,
}

/// Install the system CJK fallback and the bundled Latin faces. Returns the
/// CJK path that was loaded.
pub fn install_system_cjk_fonts(ctx: &Context) -> Option<PathBuf> {
    // The browser build has no filesystem to read system fonts from; the host
    // supplies one through `install_embedded_font`.
    if cfg!(target_arch = "wasm32") {
        ctx.set_fonts(latin_definitions());
        return None;
    }
    let cjk = load_cjk_fonts();
    let symbols = load_symbol_font();
    if cjk.is_none() && symbols.is_none() {
        eprintln!(
            "[danmo-ui] warning: no CJK or symbol system font found; Chinese text may render as tofu. \
             Set {CJK_FONT_ENV} to a .ttf/.ttc file."
        );
        // The bundled Latin fonts still improve the UI; keep them.
        ctx.set_fonts(latin_definitions());
        return None;
    }

    let mut fonts = FontDefinitions::default();
    add_latin(&mut fonts);

    if let Some(cjk) = &cjk {
        fonts.font_data.insert(
            CJK_KEY.to_owned(),
            Arc::new(font_data(&cjk.bytes, cjk.body)),
        );
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            push_font(&mut fonts, family, CJK_KEY);
        }
        if let Some(heading) = cjk.heading {
            fonts.font_data.insert(
                CJK_HEADING_KEY.to_owned(),
                Arc::new(font_data(&cjk.bytes, heading)),
            );
        }
    }

    if let Some((_, bytes, index)) = &symbols {
        let bytes = Arc::new(bytes.clone());
        fonts
            .font_data
            .insert(SYMBOLS_KEY.to_owned(), Arc::new(font_data(&bytes, *index)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            push_font(&mut fonts, family, SYMBOLS_KEY);
        }
    }

    // The heading and medium chains were built before the CJK keys existed;
    // rebuild them with the regional faces appended.
    rebuild_heading_family(&mut fonts, cjk.as_ref(), symbols.as_ref());
    rebuild_medium_family(&mut fonts, cjk.as_ref(), symbols.as_ref());

    set_heading_family_installed(true);
    set_medium_family_installed(true);
    ctx.set_fonts(fonts);
    cjk.as_ref().map(|cjk| cjk.path.clone())
}

/// An application-provided font face, used when the host has no system fonts
/// to read (the browser build).
pub struct EmbeddedFont<'a> {
    pub name: &'a str,
    pub bytes: Vec<u8>,
    pub index: u32,
}

/// Install application-provided CJK faces: one for body text and an optional
/// heavier one for headings and bold spans. `index` selects a face inside a
/// `.ttc` collection (0 for ordinary TTF/OTF files).
pub fn install_embedded_fonts(
    ctx: &Context,
    body: EmbeddedFont<'_>,
    heading: Option<EmbeddedFont<'_>>,
) {
    let mut fonts = FontDefinitions::default();
    add_latin(&mut fonts);
    let body_bytes = Arc::new(body.bytes);
    fonts.font_data.insert(
        body.name.to_owned(),
        Arc::new(font_data(&body_bytes, body.index)),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        push_font(&mut fonts, family, body.name);
    }
    let mut heading_name = None;
    if let Some(heading) = heading {
        let bytes = Arc::new(heading.bytes);
        fonts.font_data.insert(
            heading.name.to_owned(),
            Arc::new(font_data(&bytes, heading.index)),
        );
        heading_name = Some(heading.name.to_owned());
    }
    rebuild_heading_chain(&mut fonts, heading_name.as_deref(), Some(body.name), false);
    rebuild_medium_chain(&mut fonts, Some(body.name), false);
    set_heading_family_installed(true);
    set_medium_family_installed(true);
    ctx.set_fonts(fonts);
}

/// Install a single application-provided font as a CJK fallback.
pub fn install_embedded_font(ctx: &Context, name: &str, bytes: Vec<u8>, index: u32) {
    install_embedded_fonts(ctx, EmbeddedFont { name, bytes, index }, None);
}

fn latin_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    add_latin(&mut fonts);
    rebuild_heading_chain(&mut fonts, None, None, false);
    rebuild_medium_chain(&mut fonts, None, false);
    set_heading_family_installed(true);
    set_medium_family_installed(true);
    fonts
}

fn add_latin(fonts: &mut FontDefinitions) {
    fonts.font_data.insert(
        INTER_KEY.to_owned(),
        Arc::new(FontData::from_static(INTER_440)),
    );
    // Inter leads the proportional chain; Ubuntu and the emoji faces stay as
    // fallbacks for glyphs Inter does not cover.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, INTER_KEY.to_owned());
    fonts.font_data.insert(
        INTER_HEADING_KEY.to_owned(),
        Arc::new(FontData::from_static(INTER_600)),
    );
    fonts.font_data.insert(
        INTER_MEDIUM_KEY.to_owned(),
        Arc::new(FontData::from_static(INTER_530)),
    );
    fonts.font_data.insert(
        EMOJI_KEY.to_owned(),
        Arc::new(FontData::from_static(EMOJI_SUBSET)),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        push_font(fonts, family, EMOJI_KEY);
    }
}

fn rebuild_heading_family(
    fonts: &mut FontDefinitions,
    cjk: Option<&CjkFonts>,
    symbols: Option<&(PathBuf, Vec<u8>, u32)>,
) {
    let cjk_heading = fonts.font_data.contains_key(CJK_HEADING_KEY);
    rebuild_heading_chain(
        fonts,
        cjk_heading.then_some(CJK_HEADING_KEY),
        cjk.map(|_| CJK_KEY),
        symbols.is_some(),
    );
}

fn rebuild_medium_family(
    fonts: &mut FontDefinitions,
    cjk: Option<&CjkFonts>,
    symbols: Option<&(PathBuf, Vec<u8>, u32)>,
) {
    rebuild_medium_chain(fonts, cjk.map(|_| CJK_KEY), symbols.is_some());
}

/// The 530-weight chain: Inter's medium instance, the regular CJK face,
/// symbols and the emoji/latin fallbacks.
fn rebuild_medium_chain(fonts: &mut FontDefinitions, body: Option<&str>, symbols: bool) {
    let mut chain = vec![INTER_MEDIUM_KEY.to_owned()];
    if let Some(key) = body {
        chain.push(key.to_owned());
    }
    if symbols {
        chain.push(SYMBOLS_KEY.to_owned());
    }
    for fallback in ["NotoEmoji-Regular", "emoji-icon-font", "Ubuntu-Light"] {
        if fonts.font_data.contains_key(fallback) {
            chain.push(fallback.to_owned());
        }
    }
    chain.push(EMOJI_KEY.to_owned());
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM_FAMILY.into()), chain);
}

/// The heading chain: Inter 600, the CJK semibold face (if any), the regular
/// CJK face, symbols and the emoji/latin fallbacks.
fn rebuild_heading_chain(
    fonts: &mut FontDefinitions,
    heading: Option<&str>,
    body: Option<&str>,
    symbols: bool,
) {
    let mut chain = vec![INTER_HEADING_KEY.to_owned()];
    if let Some(key) = heading {
        chain.push(key.to_owned());
    }
    if let Some(key) = body {
        chain.push(key.to_owned());
    }
    if symbols {
        chain.push(SYMBOLS_KEY.to_owned());
    }
    for fallback in ["NotoEmoji-Regular", "emoji-icon-font", "Ubuntu-Light"] {
        if fonts.font_data.contains_key(fallback) {
            chain.push(fallback.to_owned());
        }
    }
    chain.push(EMOJI_KEY.to_owned());
    fonts
        .families
        .insert(FontFamily::Name(HEADING_FAMILY.into()), chain);
}

fn push_font(fonts: &mut FontDefinitions, family: FontFamily, key: &str) {
    let chain = fonts.families.entry(family).or_default();
    if !chain.iter().any(|existing| existing == key) {
        chain.push(key.to_owned());
    }
}

fn font_data(bytes: &Arc<Vec<u8>>, index: u32) -> FontData {
    FontData::from_blob(bytes.clone(), index)
}

fn load_symbol_font() -> Option<(PathBuf, Vec<u8>, u32)> {
    for (path, index) in symbol_candidates() {
        let path = PathBuf::from(path);
        if path.is_file() {
            if let Ok(bytes) = fs::read(&path) {
                return Some((path, bytes, *index));
            }
        }
    }
    None
}

fn symbol_candidates() -> &'static [(&'static str, u32)] {
    if cfg!(target_os = "macos") {
        &[
            ("/System/Library/Fonts/Apple Symbols.ttf", 0),
            ("/System/Library/Fonts/Supplemental/Apple Symbols.ttf", 0),
            ("/System/Library/Fonts/SFNS.ttf", 0),
        ]
    } else if cfg!(target_os = "windows") {
        &[
            ("C:\\Windows\\Fonts\\seguisym.ttf", 0),
            ("C:\\Windows\\Fonts\\seguiemj.ttf", 0),
        ]
    } else {
        &[
            ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
            (
                "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
                0,
            ),
            (
                "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
                0,
            ),
        ]
    }
}

fn load_cjk_fonts() -> Option<CjkFonts> {
    if let Ok(spec) = std::env::var(CJK_FONT_ENV) {
        let (path, index) = parse_override(&spec);
        if let Ok(bytes) = fs::read(&path) {
            return Some(CjkFonts {
                path,
                bytes: Arc::new(bytes),
                body: index,
                heading: None,
            });
        }
        eprintln!("[danmo-ui] {CJK_FONT_ENV}={spec} could not be read");
    }

    for (path, family) in cjk_candidates() {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let bytes = Arc::new(bytes);
        let Some(body) = pick_face(&bytes, family, 400) else {
            continue;
        };
        let heading = pick_face(&bytes, family, 600).filter(|heading| *heading != body);
        return Some(CjkFonts {
            path,
            bytes,
            body,
            heading,
        });
    }
    None
}

fn parse_override(spec: &str) -> (PathBuf, u32) {
    match spec.rsplit_once('#') {
        Some((path, index)) => (PathBuf::from(path), index.trim().parse().unwrap_or(0)),
        None => (PathBuf::from(spec), 0),
    }
}

/// Score a face inside a collection by family name, CJK coverage and weight.
///
/// Font collections do not keep a stable face order across OS versions; for
/// example PingFang puts mainland (SC) regular at a different index than the
/// other regional faces, and picking index 0 would render Traditional glyphs.
fn pick_face(bytes: &[u8], family: &str, weight: u16) -> Option<u32> {
    let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    let mut best: Option<(u32, u32, u16)> = None;
    for index in 0..count {
        let Ok(face) = Face::parse(bytes, index) else {
            continue;
        };
        if face.glyph_index('中').is_none() {
            continue;
        }
        let hint = family.to_lowercase();
        let name_rank = if face_names(&face)
            .iter()
            .any(|name| name.to_lowercase().contains(&hint))
        {
            0
        } else {
            1
        };
        let face_weight = face.weight().to_number();
        let weighted = match (name_rank, best) {
            (rank, Some((_, best_rank, best_weight))) => {
                rank < best_rank
                    || (rank == best_rank
                        && distance(face_weight, weight) < distance(best_weight, weight))
            }
            (_, None) => true,
        };
        if weighted {
            best = Some((index, name_rank, face_weight));
        }
    }
    best.map(|(index, _, _)| index)
}

fn distance(weight: u16, target: u16) -> u16 {
    weight.abs_diff(target)
}

fn face_names(face: &Face) -> Vec<String> {
    // Collect every family/full-name record: collections mix platforms and
    // localisations, and the first record is not always the regional family.
    face.names()
        .into_iter()
        .filter(|name| matches!(name.name_id, 1 | 4 | 16))
        .filter_map(|name| name.to_string())
        .collect()
}

fn cjk_candidates() -> Vec<(PathBuf, &'static str)> {
    if cfg!(target_os = "macos") {
        let mut paths = vec![
            (
                PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
                "PingFang SC",
            ),
            (
                PathBuf::from("/System/Library/Fonts/Hiragino Sans GB.ttc"),
                "Hiragino Sans GB",
            ),
            (
                PathBuf::from("/System/Library/Fonts/STHeiti Medium.ttc"),
                "Heiti SC",
            ),
            (
                PathBuf::from("/System/Library/Fonts/STHeiti Light.ttc"),
                "Heiti SC",
            ),
            (
                PathBuf::from("/Library/Fonts/Arial Unicode.ttf"),
                "Arial Unicode",
            ),
            (
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
                "Arial Unicode",
            ),
        ];
        // macOS 26 ships PingFang as a downloadable asset in a hashed folder,
        // not in /System/Library/Fonts. Look for it in the asset cache too.
        for path in pingfang_assets() {
            paths.insert(0, (path, "PingFang SC"));
        }
        paths
    } else if cfg!(target_os = "windows") {
        vec![
            (
                PathBuf::from("C:\\Windows\\Fonts\\msyh.ttc"),
                "Microsoft YaHei",
            ),
            (
                PathBuf::from("C:\\Windows\\Fonts\\msyh.ttf"),
                "Microsoft YaHei",
            ),
            (PathBuf::from("C:\\Windows\\Fonts\\simhei.ttf"), "SimHei"),
            (PathBuf::from("C:\\Windows\\Fonts\\simsun.ttc"), "SimSun"),
        ]
    } else {
        vec![
            (
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
                "Noto Sans CJK SC",
            ),
            (
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf"),
                "Noto Sans CJK SC",
            ),
            (
                PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc"),
                "Noto Sans CJK SC",
            ),
            (
                PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"),
                "WenQuanYi Micro Hei",
            ),
            (
                PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"),
                "WenQuanYi Zen Hei",
            ),
            (
                PathBuf::from("/usr/share/fonts/truetype/arphic/uming.ttc"),
                "AR PL UMing",
            ),
        ]
    }
}

#[cfg(target_os = "macos")]
fn pingfang_assets() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(roots) = fs::read_dir("/System/Library/AssetsV2") else {
        return found;
    };
    for root in roots.flatten() {
        if !root
            .file_name()
            .to_string_lossy()
            .starts_with("com_apple_MobileAsset_Font")
        {
            continue;
        }
        find_file(&root.path(), "PingFang.ttc", 4, &mut found);
    }
    found
}

#[cfg(not(target_os = "macos"))]
fn pingfang_assets() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(target_os = "macos")]
fn find_file(dir: &std::path::Path, name: &str, depth: usize, found: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_file(&path, name, depth - 1, found);
        } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
            found.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_glyphs_resolve_in_every_chain() {
        let ctx = egui::Context::default();
        install_system_cjk_fonts(&ctx);
        for family in [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name(danmo_ui_core::theme::MEDIUM_FAMILY.into()),
            FontFamily::Name(danmo_ui_core::theme::HEADING_FAMILY.into()),
        ] {
            let font = egui::FontId::new(13.0, family.clone());
            ctx.fonts_mut(|fonts| {
                for ch in [
                    '\u{2705}',
                    '\u{274C}',
                    '\u{1F680}',
                    '\u{1F4A1}',
                    '\u{26A0}',
                    '\u{1F536}',
                    '\u{1F916}',
                    '\u{1F7E2}',
                    '\u{1F1E8}',
                    '\u{2764}',
                ] {
                    assert!(fonts.has_glyph(&font, ch), "{family:?} missing {ch}");
                }
            });
        }
    }
}
