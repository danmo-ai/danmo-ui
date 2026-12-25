//! v2 design specification.
//!
//! The numbers here come from the project's Rust reference UI (MIT; see
//! THIRD_PARTY_NOTICES.md), the single visual reference for this workspace.
//! The reference ports the upstream design language, but its own constants and rendering
//! are authoritative here: do not adjust these values against the Web build.
//! Components should read them instead of inventing local sizes.
//!
//! Type is Inter at three real weights: 440 (body), 530 (UI labels, buttons,
//! menu rows) and the semibold heading face. Sizes are 11 / 12 / 13 / 14 / 17.

use super::TextStyle;

/// Standard UI copy: 13 on 20 at 440 (`body.css`).
pub const UI: TextStyle = TextStyle {
    size: 13.0,
    line_height: 20.0,
    weight: 440,
};

/// UI labels, buttons and menu rows: 13 on 20 at 530.
pub const UI_MEDIUM: TextStyle = TextStyle {
    size: 13.0,
    line_height: 20.0,
    weight: 530,
};

/// Compact labels: 13 on 16 at 530 (`--line-height-compact`).
pub const UI_COMPACT: TextStyle = TextStyle {
    size: 13.0,
    line_height: 16.0,
    weight: 530,
};

/// Small labels and meta: 12 on 18 at 440.
pub const UI_SMALL: TextStyle = TextStyle {
    size: 12.0,
    line_height: 18.0,
    weight: 440,
};

/// Tooltips, keycaps and group headers: 11 on 16 at 530, tracking 0.05.
pub const UI_MICRO: TextStyle = TextStyle {
    size: 11.0,
    line_height: 16.0,
    weight: 530,
};

/// Prose body: 14 on 22.4 at 440.
pub const PROSE: TextStyle = TextStyle {
    size: 14.0,
    line_height: 22.4,
    weight: 440,
};

/// The semibold heading step (h3): 13 on 20 at 600.
pub const HEADING_SMALL: TextStyle = TextStyle {
    size: 13.0,
    line_height: 20.0,
    weight: 600,
};

/// h2: 15 on 24 at 600.
pub const HEADING_MEDIUM: TextStyle = TextStyle {
    size: 15.0,
    line_height: 24.0,
    weight: 600,
};

/// h1: 17 on 24 at 600.
pub const HEADING_LARGE: TextStyle = TextStyle {
    size: 17.0,
    line_height: 24.0,
    weight: 600,
};

/// Code: 14 on 21 at 440.
pub const MONO: TextStyle = TextStyle {
    size: 14.0,
    line_height: 21.0,
    weight: 440,
};

/// Control geometry shared by buttons, fields and menu rows.
pub mod control {
    /// Small control height (`button-v2` small).
    pub const HEIGHT_SMALL: f32 = 24.0;
    /// Normal control height (`button-v2` normal).
    pub const HEIGHT: f32 = 28.0;
    /// Large control height (`button-v2` large).
    pub const HEIGHT_LARGE: f32 = 32.0;

    /// Small horizontal padding.
    pub const PAD_SMALL: f32 = 9.0;
    /// Normal horizontal padding.
    pub const PAD: f32 = 11.0;
    /// Large horizontal padding.
    pub const PAD_LARGE: f32 = 15.0;

    /// Gap between a button's icon and label.
    pub const GAP: f32 = 6.0;
    /// Default icon box.
    pub const ICON: f32 = 16.0;

    /// Small control radius (`button-v2` small).
    pub const RADIUS_SMALL: u8 = 4;
    /// Default control radius (`button-v2`).
    pub const RADIUS: u8 = 6;
    /// Dialog surface radius (`dialog-v2`).
    pub const RADIUS_DIALOG: u8 = 12;
    /// Menu/select surface radius (`menu-v2`).
    pub const RADIUS_MENU: u8 = 8;

    /// Focus outline width (`outline: 2px`).
    pub const FOCUS_WIDTH: f32 = 2.0;
    /// Focus outline offset.
    pub const FOCUS_OFFSET: f32 = 2.5;
}

/// Layout breakpoints. Decisions use the pane's available width, not the window title.
pub mod layout {
    /// Below this width a pane is a single column: side panes collapse or become drawers.
    pub const COMPACT: f32 = 768.0;
    /// Main column plus a collapsible auxiliary column.
    pub const SM: f32 = 768.0;
    /// Regular two- or three-column layout.
    pub const MD: f32 = 992.0;
    /// Wide layout. Prose still stays within the reading measure.
    pub const LG: f32 = 1200.0;
    /// Extra-wide layout. Content stays centred or width-capped.
    pub const XL: f32 = 1920.0;
}

/// A control size's `(height, horizontal padding, corner radius)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlScale {
    Small,
    Normal,
    Large,
}

impl ControlScale {
    pub const fn metrics(self) -> (f32, f32, u8) {
        match self {
            Self::Small => (
                control::HEIGHT_SMALL,
                control::PAD_SMALL,
                control::RADIUS_SMALL,
            ),
            Self::Normal => (control::HEIGHT, control::PAD, control::RADIUS),
            Self::Large => (control::HEIGHT_LARGE, control::PAD_LARGE, control::RADIUS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_steps_match_rune_v2() {
        assert_eq!(UI.size, 13.0);
        assert_eq!(UI_MEDIUM.weight, 530);
        assert_eq!(UI_COMPACT.line_height, 16.0);
        assert_eq!(UI_MICRO.size, 11.0);
        assert_eq!(PROSE.size, 14.0);
        assert_eq!(HEADING_LARGE.size, 17.0);
    }

    #[test]
    fn control_sizes_match_button_v2() {
        assert_eq!(ControlScale::Small.metrics(), (24.0, 9.0, 4));
        assert_eq!(ControlScale::Normal.metrics(), (28.0, 11.0, 6));
        assert_eq!(ControlScale::Large.metrics(), (32.0, 15.0, 6));
    }
}
