//! Framework-level primitives for the Danmo native design system.
//!
//! This crate owns design tokens, icons, commands, keybindings and test ids.
//! It deliberately does not know about any product domain.
//!
//! Themes are data: `theme.json` is embedded and resolved into [`Palette`].
//! [`all_themes`] lists the bundled system-blue theme for a picker.

pub mod color;
pub mod command;
pub mod icon;
pub mod keybinding;
pub mod material;
pub mod motion;
pub mod test_id;
pub mod theme;

pub use color::{
    contrast_ratio, ensure_contrast, mix, over, relative_luminance, with_alpha, Oklch,
};
pub use command::{Command, CommandId, CommandRegistry};
pub use icon::Icon;
pub use keybinding::{Keybinding, Platform};
pub use material::SidebarMaterial;
pub use motion::{SpringSpec, SpringState};
pub use test_id::TestId;
pub use theme::{
    all_themes, spec, theme_info, Elevation, ElevationStyle, Motion, Palette, Radius, Spacing,
    SyntaxPalette, TextRole, TextStyle, Theme, ThemeInfo, ThemeMode, ThemeSwatch, Typography,
    DEFAULT_THEME, DEFAULT_THEME_ID,
};

/// Everything most widgets and applications need.
pub mod prelude {
    pub use crate::{
        all_themes,
        command::{Command, CommandId, CommandRegistry},
        icon::Icon,
        keybinding::{Keybinding, Platform},
        test_id::TestId,
        theme::{Palette, TextRole, Theme, ThemeInfo, ThemeMode, ThemeSwatch},
    };
}
