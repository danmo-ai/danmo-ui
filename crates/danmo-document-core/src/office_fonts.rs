//! Shared BetterOffice font-pack discovery and process-wide default source.
//!
//! The font packs are shipped as application resources (not embedded in the
//! binaries). Every BetterOffice engine (Word, Slides, Sheet) opens its font
//! manager through `betteroffice_fonts::FontSource::default()`; installing
//! the external directory once here makes all engines share the same files.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use betteroffice_fonts::{
    set_default_font_source, BundledFontOptions, BundledFonts, FontPack, FontSource,
};

/// Environment overrides for the shared font-pack directory.
pub const FONT_DIR_ENVS: [&str; 2] = ["DANMO_OFFICE_FONT_DIR", "WORK_OFFICE_FONT_DIR"];

const LATIN_VERSION: &str = "0.4.2";
const CJK_VERSION: &str = "0.4.2";

fn has_packs(dir: &Path) -> bool {
    let cjk = dir.join("cjk").join(CJK_VERSION);
    dir.join("latin").join(LATIN_VERSION).is_dir()
        && (cjk.join("NotoSansSC-Regular.otf.zst").is_file()
            || cjk.join("NotoSerifSC-Regular.otf.zst").is_file())
}

/// Locate the shared font directory:
/// 1. `DANMO_OFFICE_FONT_DIR` / `WORK_OFFICE_FONT_DIR`;
/// 2. next to the executable (`fonts/`), macOS `../Resources/fonts`;
/// 3. the checked-in assets in danmo-ui (dev builds and tests).
pub fn font_dir() -> Option<PathBuf> {
    for var in FONT_DIR_ENVS {
        if let Some(value) = std::env::var_os(var) {
            let dir = PathBuf::from(value);
            if has_packs(&dir) {
                return Some(dir);
            }
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("fonts"));
            candidates.push(exe_dir.join("resources").join("fonts"));
            if let Some(parent) = exe_dir.parent() {
                candidates.push(parent.join("Resources").join("fonts"));
            }
        }
    }
    // Dev builds/tests: the checked-in assets next to this crate's workspace.
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../danmo-word/assets/fonts"));
    candidates.into_iter().find(|dir| has_packs(dir))
}

/// Build a BetterOffice font source backed by the shared external packs.
pub fn font_source() -> Result<FontSource, String> {
    let dir = font_dir().ok_or_else(|| {
        "Office 字体包未找到：请随应用部署 fonts 资源目录，或设置 DANMO_OFFICE_FONT_DIR".to_owned()
    })?;
    let packs = BundledFonts::new(BundledFontOptions {
        packs: vec![FontPack::Latin, FontPack::Cjk],
        base_url: Some(dir),
    })
    .map_err(|error| error.to_string())?;
    Ok(FontSource::Provider(Arc::new(packs)))
}

/// Install the shared external font source as BetterOffice's global default.
/// Safe to call repeatedly; the first successful call wins.
pub fn ensure_default_font_source() -> Result<(), String> {
    static INSTALLED: OnceLock<Result<(), String>> = OnceLock::new();
    INSTALLED
        .get_or_init(|| {
            let source = font_source()?;
            let _ = set_default_font_source(source);
            Ok(())
        })
        .clone()
}
