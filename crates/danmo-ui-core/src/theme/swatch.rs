//! Five-band swatch for the bundled system-blue theme.
//!
//! The picker can preview the theme without reading its tokens.

use egui::Color32;

/// Five proportional bands of a theme swatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeSwatch {
    pub sidebar: Color32,
    pub stage: Color32,
    pub surface: Color32,
    pub primary: Color32,
    pub accent: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

const fn band(sidebar: u32, stage: u32, surface: u32, primary: u32, accent: u32) -> [u32; 5] {
    [sidebar, stage, surface, primary, accent]
}

fn swatch_from_hex(b: [u32; 5]) -> ThemeSwatch {
    ThemeSwatch {
        sidebar: rgb(b[0]),
        stage: rgb(b[1]),
        surface: rgb(b[2]),
        primary: rgb(b[3]),
        accent: rgb(b[4]),
    }
}

/// Precomputed dark and light bands for `system-blue`.
const SYSTEM_BLUE_DARK: [u32; 5] = band(0x2c2c2e, 0x3a3a3c, 0x1c1c1e, 0xf5f5f7, 0x0a84ff);
const SYSTEM_BLUE_LIGHT: [u32; 5] = band(0xf5f5f7, 0xffffff, 0xffffff, 0x1d1d1f, 0x007aff);

/// The swatch for the bundled theme in `dark` appearance.
///
/// `id` is accepted so callers can keep passing a theme id; unknown ids still
/// resolve to the system-blue bands.
pub fn resolve(_id: &str, dark: bool) -> ThemeSwatch {
    swatch_from_hex(if dark {
        SYSTEM_BLUE_DARK
    } else {
        SYSTEM_BLUE_LIGHT
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tokens;

    #[test]
    fn bundled_theme_has_a_swatch() {
        for info in tokens::all() {
            let light = resolve(info.id, false);
            let dark = resolve(info.id, true);
            assert_ne!(light.stage, dark.stage, "{}", info.id);
            assert_eq!(light.accent, Color32::from_rgb(0x00, 0x7a, 0xff));
            assert_eq!(dark.accent, Color32::from_rgb(0x0a, 0x84, 0xff));
        }
    }
}
