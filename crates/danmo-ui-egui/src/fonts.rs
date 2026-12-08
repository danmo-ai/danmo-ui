//! Font installation.
//!
//! egui ships Latin-only default fonts. A Chinese-first desktop UI must always
//! have a CJK fallback, otherwise every label renders as tofu. We load a system
//! CJK font (never embedded, to keep the crate small) and append it to both the
//! proportional and monospace fallback chains.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use egui::epaint::text::{FontData, FontDefinitions};
use egui::{Context, FontFamily};

/// Environment override: `DANMO_UI_CJK_FONT=/path/to/font.ttc#2`.
pub const CJK_FONT_ENV: &str = "DANMO_UI_CJK_FONT";

/// Install a system CJK fallback. Returns the path that was loaded.
pub fn install_system_cjk_fonts(ctx: &Context) -> Option<PathBuf> {
    let cjk = load_cjk_font();
    let symbols = load_symbol_font();
    if cjk.is_none() && symbols.is_none() {
        eprintln!(
            "[danmo-ui] warning: no CJK or symbol system font found; Chinese text may render as tofu. \
             Set {CJK_FONT_ENV} to a .ttf/.ttc file."
        );
        return None;
    }

    let mut fonts = FontDefinitions::default();
    let mut loaded_path = None;

    if let Some((path, bytes, index)) = cjk {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        fonts
            .font_data
            .insert("danmo-cjk".to_owned(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("danmo-cjk".to_owned());
        }
        loaded_path = Some(path);
    }

    if let Some((_, bytes, index)) = symbols {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        fonts
            .font_data
            .insert("danmo-symbols".to_owned(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("danmo-symbols".to_owned());
        }
    }

    ctx.set_fonts(fonts);
    loaded_path
}

/// Install an application-provided font as a CJK fallback.
///
/// Used by the web demo, where no system font exists. `index` selects a face
/// inside a `.ttc` collection (0 for ordinary TTF/OTF files).
pub fn install_embedded_font(ctx: &Context, name: &str, bytes: Vec<u8>, index: u32) {
    let mut fonts = FontDefinitions::default();
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    fonts.font_data.insert(name.to_owned(), Arc::new(data));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push(name.to_owned());
    }
    ctx.set_fonts(fonts);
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

fn load_cjk_font() -> Option<(PathBuf, Vec<u8>, u32)> {
    if let Ok(spec) = std::env::var(CJK_FONT_ENV) {
        let (path, index) = parse_override(&spec);
        if let Ok(bytes) = fs::read(&path) {
            return Some((path, bytes, index));
        }
        eprintln!("[danmo-ui] {CJK_FONT_ENV}={spec} could not be read");
    }

    for (path, index) in candidates() {
        let path = PathBuf::from(path);
        if path.is_file() {
            if let Ok(bytes) = fs::read(&path) {
                return Some((path, bytes, *index));
            }
        }
    }
    None
}

fn parse_override(spec: &str) -> (PathBuf, u32) {
    match spec.rsplit_once('#') {
        Some((path, index)) => (PathBuf::from(path), index.trim().parse().unwrap_or(0)),
        None => (PathBuf::from(spec), 0),
    }
}

fn candidates() -> &'static [(&'static str, u32)] {
    if cfg!(target_os = "macos") {
        &[
            ("/System/Library/Fonts/PingFang.ttc", 0),
            ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
            ("/System/Library/Fonts/STHeiti Light.ttc", 0),
            ("/Library/Fonts/Arial Unicode.ttf", 0),
            ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
        ]
    } else if cfg!(target_os = "windows") {
        &[
            ("C:\\Windows\\Fonts\\msyh.ttc", 0),
            ("C:\\Windows\\Fonts\\msyh.ttf", 0),
            ("C:\\Windows\\Fonts\\simhei.ttf", 0),
            ("C:\\Windows\\Fonts\\simsun.ttc", 0),
        ]
    } else {
        &[
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
            (
                "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
                0,
            ),
            ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 2),
            ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
            ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
            ("/usr/share/fonts/truetype/arphic/uming.ttc", 0),
        ]
    }
}
