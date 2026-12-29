//! Design specification metrics.
//!
//! The type scale and the 24 / 28 / 32 control heights started from the
//! project's Rust reference UI (MIT; see THIRD_PARTY_NOTICES.md). Radii,
//! elevation and component shapes follow the structure of macOS 27; see
//! `docs/design-research.md`. Components read these values instead of
//! inventing local sizes.
//!
//! Type is Inter at three real weights: 440 (body), 530 (UI labels, buttons)
//! and 600 (headings, sidebar selection). Sizes are 11 / 12 / 13 / 14 / 15 / 17.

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

    /// Small control radius.
    pub const RADIUS_SMALL: u8 = super::radius::CONTROL;
    /// Default control radius.
    pub const RADIUS: u8 = super::radius::CONTROL;
    /// Large control radius.
    pub const RADIUS_LARGE: u8 = super::radius::ROW;
    /// Dialog surface radius.
    pub const RADIUS_DIALOG: u8 = super::radius::DIALOG;
    /// Menu/select surface radius.
    pub const RADIUS_MENU: u8 = super::radius::CONTAINER;

    /// Focus outline width.
    pub const FOCUS_WIDTH: f32 = 2.0;
    /// Gap between a control and its outer focus outline.
    pub const FOCUS_OFFSET: f32 = 1.0;
    /// Width of the soft halo around a focused text field.
    pub const FOCUS_HALO: f32 = 3.0;
    /// Height of the shortcut chip inside a button.
    pub const CHIP_HEIGHT: f32 = 17.0;
}

/// The one radius scale. `Theme::radius` and every component read it.
pub mod radius {
    /// Hairline marks and underlines.
    pub const MARK: u8 = 1;
    /// Badges, keycaps, checkboxes and other small parts.
    pub const SMALL: u8 = 4;
    /// Buttons, fields and select triggers.
    pub const CONTROL: u8 = 6;
    /// List, tree and menu rows; large controls.
    pub const ROW: u8 = 8;
    /// Cards, menus, popovers and toasts.
    pub const CONTAINER: u8 = 12;
    /// Dialogs and the command palette.
    pub const DIALOG: u8 = 16;
    /// Fully rounded ends.
    pub const PILL: u8 = u8::MAX;

    /// Radius of a shape nested `inset` inside a container of radius `outer`,
    /// so both curves share a centre. Never below `min`.
    pub const fn concentric(outer: u8, inset: u8, min: u8) -> u8 {
        let inner = outer.saturating_sub(inset);
        if inner < min {
            min
        } else {
            inner
        }
    }
}

/// Text field geometry, shared with surfaces that overlay content on a field.
pub mod field {
    /// Horizontal inset of the text.
    pub const INSET_X: f32 = 8.0;
    /// Gap between a leading icon and the text.
    pub const ICON_GAP: f32 = 6.0;
    /// Side of the clear button.
    pub const CLEAR: f32 = 20.0;
    /// Extra horizontal inset in a capsule search field.
    pub const SEARCH_INSET_X: f32 = 10.0;
}

/// Checkbox, radio, switch and slider geometry.
pub mod choice {
    pub const BOX: f32 = 16.0;
    pub const SWITCH_WIDTH: f32 = 36.0;
    pub const SWITCH_HEIGHT: f32 = 20.0;
    pub const SWITCH_INSET: f32 = 2.0;
    pub const TRACK: f32 = 4.0;
    pub const KNOB_WIDTH: f32 = 20.0;
    pub const KNOB_HEIGHT: f32 = 16.0;
}

/// Menus and select popups.
pub mod menu {
    pub const INSET: u8 = 4;
    pub const RADIUS: u8 = super::radius::CONTAINER;
    pub const ROW_RADIUS: u8 = super::radius::concentric(RADIUS, INSET, super::radius::SMALL);
    pub const ROW_HEIGHT: f32 = 28.0;
    pub const PAD_X: f32 = 10.0;
    pub const GAP: f32 = 8.0;
    pub const MIN_WIDTH: f32 = 160.0;
}

/// Segmented controls and pill tabs.
pub mod segmented {
    pub const INSET: u8 = 2;
    pub const RADIUS: u8 = super::radius::ROW;
    pub const THUMB_RADIUS: u8 = super::radius::concentric(RADIUS, INSET, super::radius::SMALL);
}

/// Rows of lists, trees and tables.
pub mod row {
    pub const HEIGHT: f32 = 28.0;
    pub const HEIGHT_TWO_LINE: f32 = 44.0;
    pub const PAD_X: f32 = 8.0;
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
            Self::Large => (
                control::HEIGHT_LARGE,
                control::PAD_LARGE,
                control::RADIUS_LARGE,
            ),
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
    fn nested_corners_are_concentric() {
        assert_eq!(radius::concentric(12, 4, 4), 8);
        assert_eq!(radius::concentric(8, 6, 4), 4);
        assert_eq!(radius::concentric(2, 6, 0), 0);
        assert_eq!(menu::ROW_RADIUS, radius::ROW);
        assert_eq!(segmented::THUMB_RADIUS, radius::CONTROL);
    }

    #[test]
    fn control_sizes_keep_their_heights() {
        assert_eq!(ControlScale::Small.metrics(), (24.0, 9.0, 6));
        assert_eq!(ControlScale::Normal.metrics(), (28.0, 11.0, 6));
        assert_eq!(ControlScale::Large.metrics(), (32.0, 15.0, 8));
    }
}
